//! Native Messaging host for Chrome / Firefox.
//!
//! Reads one length-prefixed JSON message, validates it strictly, drops it
//! into the app inbox, launches the GUI if it is not running (except for
//! GET_APP_STATUS, which must never launch the app), waits for the app's
//! response file, and replies. Nothing from the message is ever executed;
//! the only program this host may launch is the sibling GUI executable.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};
use yvd_core::*;

const MAX_MESSAGE_BYTES: u32 = 1024 * 1024;
const HEARTBEAT_FRESH_SECS: u64 = 6;
const RESPONSE_TIMEOUT_SECS: u64 = 20;

fn log(paths: &AppPaths, msg: &str) {
    log_line_file(&paths.logs_dir.join("native-host.log"), msg);
}

fn read_message() -> Option<Vec<u8>> {
    let mut stdin = std::io::stdin().lock();
    let mut len_buf = [0u8; 4];
    if stdin.read_exact(&mut len_buf).is_err() {
        return None;
    }
    let len = u32::from_le_bytes(len_buf);
    if len == 0 || len > MAX_MESSAGE_BYTES {
        return None;
    }
    let mut buf = vec![0u8; len as usize];
    if stdin.read_exact(&mut buf).is_err() {
        return None;
    }
    Some(buf)
}

fn write_message(response: &NativeResponse) {
    let text = serde_json::to_string(response).unwrap_or_else(|_| {
        // Built via serde_json so the localized message is escaped safely.
        serde_json::json!({
            "request_id": "unknown",
            "status": "error",
            "message": tr("native.internal_error"),
            "app_running": false,
            "app_version": APP_VERSION,
            "queue_active": 0,
            "queue_total": 0,
        })
        .to_string()
    });
    let bytes = text.as_bytes();
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(&(bytes.len() as u32).to_le_bytes());
    let _ = stdout.write_all(bytes);
    let _ = stdout.flush();
}

fn app_is_running(paths: &AppPaths) -> bool {
    let modified = match std::fs::metadata(&paths.heartbeat_file).and_then(|m| m.modified()) {
        Ok(t) => t,
        Err(_) => return false,
    };
    match SystemTime::now().duration_since(modified) {
        Ok(age) => age.as_secs() <= HEARTBEAT_FRESH_SECS,
        // Clock skew: a heartbeat "from the future" still means it exists.
        Err(_) => true,
    }
}

fn gui_exe_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    for name in ["YouTubeVideoDownloader.exe", "YouTubeVideoDownloader"] {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn launch_gui(paths: &AppPaths) -> bool {
    let gui = match gui_exe_path() {
        Some(p) => p,
        None => {
            log(paths, "GUI exe not found next to native host");
            return false;
        }
    };
    let mut command = std::process::Command::new(&gui);
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        command.creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS);
    }
    match command.spawn() {
        Ok(_) => {
            log(paths, "launched GUI");
            true
        }
        Err(e) => {
            log(paths, &format!("failed to launch GUI: {}", e));
            false
        }
    }
}

fn main() {
    let paths = AppPaths::discover();
    let _ = paths.ensure_dirs();
    // Respond in the app's configured display language.
    set_global_language(Store::new(paths.clone()).load_settings().language);

    let raw = match read_message() {
        Some(bytes) => bytes,
        None => {
            log(&paths, "no readable message on stdin");
            return;
        }
    };

    // Echo request_id when parseable, even if the request is invalid.
    let parsed_value: Option<serde_json::Value> = serde_json::from_slice(&raw).ok();
    let echoed_id = parsed_value
        .as_ref()
        .and_then(|v| v.get("request_id"))
        .and_then(|v| v.as_str())
        .filter(|s| {
            (1..=128).contains(&s.len())
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
        .unwrap_or("unknown")
        .to_string();

    let request: NativeRequest = match serde_json::from_slice(&raw) {
        Ok(req) => req,
        Err(e) => {
            log(&paths, &format!("invalid JSON message: {}", e));
            write_message(&NativeResponse::error(
                &echoed_id,
                tr("native.bad_request_format"),
            ));
            return;
        }
    };

    if let Err(e) = validate_request(&request) {
        log(
            &paths,
            &format!(
                "rejected request {} ({}): {}",
                request.request_id, request.operation, e
            ),
        );
        write_message(&NativeResponse::error(&echoed_id, e));
        return;
    }

    log(
        &paths,
        &format!("request {} {}", request.request_id, request.operation),
    );

    let running = app_is_running(&paths);

    // Status checks must not launch the app.
    if request.operation == OP_GET_APP_STATUS && !running {
        let mut response =
            NativeResponse::new(&request.request_id, "ok", tr("native.app_not_running"));
        response.app_running = false;
        write_message(&response);
        return;
    }

    if let Err(e) = write_inbox(&paths, &request) {
        log(&paths, &format!("failed to write inbox: {}", e));
        write_message(&NativeResponse::error(
            &request.request_id,
            tr("native.inbox_write_failed"),
        ));
        return;
    }

    let mut launched = false;
    if !running {
        launched = launch_gui(&paths);
    }

    // Poll for the app's response.
    let deadline = Instant::now() + Duration::from_secs(RESPONSE_TIMEOUT_SECS);
    loop {
        if let Some(response) = read_response(&paths, &request.request_id) {
            remove_response(&paths, &request.request_id);
            write_message(&response);
            return;
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }

    // Timeout: leave the inbox file so the app can process it on next start
    // (duplicate request_ids are filtered by the app).
    if !running && !launched {
        let mut response = NativeResponse::new(
            &request.request_id,
            "app_not_running",
            tr("native.app_launch_failed"),
        );
        response.app_running = false;
        write_message(&response);
    } else if !app_is_running(&paths) {
        let mut response = NativeResponse::new(
            &request.request_id,
            "app_not_running",
            tr("native.app_start_unconfirmed"),
        );
        response.app_running = false;
        write_message(&response);
    } else {
        let mut response =
            NativeResponse::error(&request.request_id, tr("native.response_timeout"));
        response.app_running = true;
        write_message(&response);
    }
}
