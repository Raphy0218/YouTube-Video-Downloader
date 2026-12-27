//! App data locations and atomic JSON stores.

use crate::i18n::trf;
use crate::types::{ChannelRegistration, HistoryEntry, Job, JobStatus, Settings};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone, PartialEq)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub settings_file: PathBuf,
    pub queue_file: PathBuf,
    pub history_file: PathBuf,
    pub channels_file: PathBuf,
    pub archive_file: PathBuf,
    pub processed_file: PathBuf,
    pub engines_dir: PathBuf,
    pub inbox_dir: PathBuf,
    pub responses_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub temp_root: PathBuf,
    pub heartbeat_file: PathBuf,
}

impl AppPaths {
    pub fn discover() -> AppPaths {
        if let Ok(dir) = std::env::var("YVD_DATA_DIR") {
            if !dir.trim().is_empty() {
                return AppPaths::from_data_dir(PathBuf::from(dir));
            }
        }
        #[cfg(windows)]
        let base = std::env::var("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."));
        #[cfg(not(windows))]
        let base = std::env::var("HOME")
            .map(|h| PathBuf::from(h).join(".local").join("share"))
            .unwrap_or_else(|_| PathBuf::from("."));
        AppPaths::from_data_dir(base.join("YouTubeVideoDownloader"))
    }

    pub fn from_data_dir(data_dir: PathBuf) -> AppPaths {
        AppPaths {
            settings_file: data_dir.join("settings.json"),
            queue_file: data_dir.join("queue.json"),
            history_file: data_dir.join("history.json"),
            channels_file: data_dir.join("channels.json"),
            archive_file: data_dir.join("archive.json"),
            processed_file: data_dir.join("processed-requests.json"),
            engines_dir: data_dir.join("engines"),
            inbox_dir: data_dir.join("inbox"),
            responses_dir: data_dir.join("responses"),
            logs_dir: data_dir.join("logs"),
            temp_root: data_dir.join("temp"),
            heartbeat_file: data_dir.join("app-heartbeat.json"),
            data_dir,
        }
    }

    pub fn ensure_dirs(&self) -> Result<(), String> {
        for dir in [
            &self.data_dir,
            &self.engines_dir,
            &self.inbox_dir,
            &self.responses_dir,
            &self.logs_dir,
            &self.temp_root,
        ] {
            std::fs::create_dir_all(dir).map_err(|e| {
                trf(
                    "core.folder_create_failed",
                    &[
                        ("path", dir.display().to_string()),
                        ("error", e.to_string()),
                    ],
                )
            })?;
        }
        Ok(())
    }

    pub fn native_host_manifest_dir(&self) -> PathBuf {
        self.data_dir.join("native-host")
    }

    pub fn show_request_file(&self) -> PathBuf {
        self.data_dir.join("show.request")
    }
}

/// Initial/default save folder, stored and shown exactly like this.
///
/// It is deliberately a plain relative path: it embeds no user profile or
/// other PC-specific location, so a distributed copy behaves the same on
/// anyone's PC. At runtime it is resolved against the executable's folder
/// (see [`resolve_save_dir`]), i.e. downloads land in a `downloads` folder
/// next to the exe unless the user picks another folder.
pub const DEFAULT_SAVE_DIR: &str = "downloads";

/// Directory containing the running executable (`.` if it cannot be
/// determined). Relative save/temp folders are resolved against this, never
/// against the process working directory, which depends on how the app was
/// launched (shortcut, task scheduler, browser native host, ...).
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Resolve a stored folder path against `base_dir`: absolute paths are used
/// as-is, relative paths are joined onto `base_dir`.
pub fn resolve_path_in(path: &str, base_dir: &Path) -> PathBuf {
    let path = PathBuf::from(path.trim());
    if path.is_absolute() {
        path
    } else {
        base_dir.join(path)
    }
}

/// Resolve a save folder against `base_dir`. An empty (unset) value means
/// the initial default, [`DEFAULT_SAVE_DIR`].
pub fn resolve_save_dir_in(save_dir: &str, base_dir: &Path) -> PathBuf {
    if save_dir.trim().is_empty() {
        base_dir.join(DEFAULT_SAVE_DIR)
    } else {
        resolve_path_in(save_dir, base_dir)
    }
}

/// Resolve a save folder for actual use: relative values (including the
/// initial `downloads` default) are taken relative to the exe folder,
/// absolute values (a folder the user explicitly picked) are unchanged.
pub fn resolve_save_dir(save_dir: &str) -> PathBuf {
    resolve_save_dir_in(save_dir, &exe_dir())
}

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Write bytes atomically: temp file in the same directory + rename.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| {
                trf(
                    "core.folder_create_failed",
                    &[
                        ("path", parent.display().to_string()),
                        ("error", e.to_string()),
                    ],
                )
            })?;
        }
    }
    let counter = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "data".to_string());
    let tmp = path.with_file_name(format!(
        ".{}.tmp-{}-{}",
        file_name,
        std::process::id(),
        counter
    ));
    {
        let mut file = std::fs::File::create(&tmp).map_err(|e| {
            trf(
                "core.temp_file_create_failed",
                &[
                    ("path", tmp.display().to_string()),
                    ("error", e.to_string()),
                ],
            )
        })?;
        file.write_all(bytes).map_err(|e| {
            trf(
                "core.file_write_failed",
                &[
                    ("path", tmp.display().to_string()),
                    ("error", e.to_string()),
                ],
            )
        })?;
        // Flush to the physical disk before the rename: after a freeze or
        // power loss the renamed file must never be zero-filled or torn.
        file.sync_all().map_err(|e| {
            trf(
                "core.file_write_failed",
                &[
                    ("path", tmp.display().to_string()),
                    ("error", e.to_string()),
                ],
            )
        })?;
    }
    match replace_file_write_through(&tmp, path) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(trf(
                "core.file_save_failed",
                &[
                    ("path", path.display().to_string()),
                    ("error", e.to_string()),
                ],
            ))
        }
    }
}

pub fn atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|e| trf("core.json_convert_failed", &[("error", e.to_string())]))?;
    atomic_write(path, text.as_bytes())
}

/// Replace `path` with `tmp` (same directory), flushing the rename itself
/// to disk on Windows (MoveFileExW + MOVEFILE_WRITE_THROUGH) so a freeze
/// cannot resurrect a torn/zero-filled destination.
fn replace_file_write_through(tmp: &Path, path: &Path) -> Result<(), std::io::Error> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        extern "system" {
            fn MoveFileExW(existing: *const u16, new_name: *const u16, flags: u32) -> i32;
        }
        const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
        const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
        let from: Vec<u16> = tmp.as_os_str().encode_wide().chain([0]).collect();
        let to: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let ok = unsafe {
            MoveFileExW(
                from.as_ptr(),
                to.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok != 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    }
    #[cfg(not(windows))]
    {
        std::fs::rename(tmp, path)?;
        if let Some(parent) = path.parent() {
            if let Ok(dir) = std::fs::File::open(parent) {
                let _ = dir.sync_all();
            }
        }
        Ok(())
    }
}

/// Last-good backup path for a store file: `queue.json` -> `queue.json.bak`.
pub fn backup_path(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "data".to_string());
    name.push_str(".bak");
    path.with_file_name(name)
}

fn parse_json_bytes<T: DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    let text = std::str::from_utf8(bytes).ok()?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.trim().is_empty() || text.contains('\0') {
        return None;
    }
    serde_json::from_str::<T>(text).ok()
}

fn is_empty_json_array(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes)
        .map(|t| t.trim() == "[]")
        .unwrap_or(false)
}

fn is_nonempty_json_array(bytes: &[u8]) -> bool {
    match serde_json::from_slice::<serde_json::Value>(bytes) {
        Ok(serde_json::Value::Array(items)) => !items.is_empty(),
        _ => false,
    }
}

/// Crash-safe JSON save for accumulated user data (settings / queue /
/// history / channel registrations / archive / processed):
///
/// 1. If the current file is valid JSON, copy it to `<name>.bak` first
///    (last-good backup, itself written atomically + fsynced).
/// 2. Write the new value via temp file + fsync + write-through replace.
/// 3. Refuse to overwrite with an empty array when the current file is
///    missing/corrupt but a non-empty `.bak` exists: that state means a
///    load failed, not that the user intentionally cleared the list
///    (intentional clears happen while the current file is still valid).
pub fn save_json_crash_safe<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|e| trf("core.json_convert_failed", &[("error", e.to_string())]))?;
    let new_bytes = text.as_bytes();
    let bak = backup_path(path);
    match std::fs::read(path) {
        Ok(current) => {
            if parse_json_bytes::<serde_json::Value>(&current).is_some() {
                if current != new_bytes || !bak.exists() {
                    atomic_write(&bak, &current)?;
                }
            } else if is_empty_json_array(new_bytes) {
                if let Ok(bak_bytes) = std::fs::read(&bak) {
                    if is_nonempty_json_array(&bak_bytes) {
                        return Err(trf(
                            "core.file_save_failed",
                            &[
                                ("path", path.display().to_string()),
                                ("error", "refusing empty overwrite; backup kept".to_string()),
                            ],
                        ));
                    }
                }
            }
        }
        Err(_) => {
            if is_empty_json_array(new_bytes) {
                if let Ok(bak_bytes) = std::fs::read(&bak) {
                    if is_nonempty_json_array(&bak_bytes) {
                        return Err(trf(
                            "core.file_save_failed",
                            &[
                                ("path", path.display().to_string()),
                                ("error", "refusing empty overwrite; backup kept".to_string()),
                            ],
                        ));
                    }
                }
            }
        }
    }
    atomic_write(path, new_bytes)?;
    if !bak.exists() {
        // First-ever save: seed the backup so even a freeze right after
        // this save is recoverable.
        atomic_write(&bak, new_bytes)?;
    }
    Ok(())
}

/// Load JSON with crash recovery:
///
/// - Valid main file: return it.
/// - Missing main file: restore from `<name>.bak` if that parses.
/// - Corrupt / empty / zero-filled main file: quarantine it as
///   `<name>.corrupt-<unix>-<n>` (never silently overwritten), then
///   restore from `<name>.bak` if that parses.
/// - Otherwise return `default` so the app always starts.
pub fn load_json_or_default<T: DeserializeOwned + Default>(path: &Path) -> T {
    match std::fs::read(path) {
        Ok(bytes) => {
            if let Some(value) = parse_json_bytes::<T>(&bytes) {
                return value;
            }
            quarantine_corrupt(path);
            recover_from_backup::<T>(path).unwrap_or_default()
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            recover_from_backup::<T>(path).unwrap_or_default()
        }
        Err(_) => {
            if path.exists() {
                quarantine_corrupt(path);
            }
            recover_from_backup::<T>(path).unwrap_or_default()
        }
    }
}

fn recover_from_backup<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let bak = backup_path(path);
    let bytes = std::fs::read(&bak).ok()?;
    let value = parse_json_bytes::<T>(&bytes)?;
    // Restore the main file from the last-good backup so the next save
    // starts from recovered data, not from an empty default.
    let _ = atomic_write(path, &bytes);
    Some(value)
}

fn quarantine_corrupt(path: &Path) {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "data".to_string());
    for i in 0..100 {
        let target = path.with_file_name(format!("{}.corrupt-{}-{}", file_name, stamp, i));
        if !target.exists() {
            let _ = std::fs::rename(path, target);
            return;
        }
    }
}

#[derive(Debug, Clone)]
pub struct Store {
    pub paths: AppPaths,
}

impl Store {
    pub fn new(paths: AppPaths) -> Store {
        Store { paths }
    }

    pub fn load_settings(&self) -> Settings {
        let mut settings: Settings = load_json_or_default(&self.paths.settings_file);
        // An empty save_dir means "never chosen" (fresh install or an old
        // settings.json): surface the relative initial default so the UI
        // shows `downloads` and the next save persists that, not a
        // PC-specific absolute path. A folder the user actually picked is
        // left exactly as stored.
        settings.normalize_save_dir();
        settings
    }
    pub fn save_settings(&self, settings: &Settings) -> Result<(), String> {
        save_json_crash_safe(&self.paths.settings_file, settings)
    }

    /// Load the queue; jobs left in Running state (app closed mid-download)
    /// come back as Paused so they can be resumed.
    pub fn load_queue(&self) -> Vec<Job> {
        let mut queue: Vec<Job> = load_json_or_default(&self.paths.queue_file);
        for job in &mut queue {
            if job.status == JobStatus::Running {
                job.status = JobStatus::Paused;
                job.speed_text.clear();
                job.eta_text.clear();
            }
        }
        queue
    }
    pub fn save_queue(&self, queue: &[Job]) -> Result<(), String> {
        save_json_crash_safe(&self.paths.queue_file, &queue)
    }

    pub fn load_history(&self) -> Vec<HistoryEntry> {
        load_json_or_default(&self.paths.history_file)
    }
    pub fn save_history(&self, history: &[HistoryEntry]) -> Result<(), String> {
        save_json_crash_safe(&self.paths.history_file, &history)
    }

    pub fn load_channels(&self) -> Vec<ChannelRegistration> {
        load_json_or_default(&self.paths.channels_file)
    }
    pub fn save_channels(&self, channels: &[ChannelRegistration]) -> Result<(), String> {
        save_json_crash_safe(&self.paths.channels_file, &channels)
    }

    pub fn load_archive(&self) -> HashSet<String> {
        let ids: Vec<String> = load_json_or_default(&self.paths.archive_file);
        ids.into_iter().collect()
    }
    pub fn save_archive(&self, archive: &HashSet<String>) -> Result<(), String> {
        let mut ids: Vec<&String> = archive.iter().collect();
        ids.sort();
        save_json_crash_safe(&self.paths.archive_file, &ids)
    }

    pub fn load_processed(&self) -> Vec<String> {
        let mut ids: Vec<String> = load_json_or_default(&self.paths.processed_file);
        cap_processed(&mut ids);
        ids
    }
    pub fn save_processed(&self, processed: &[String]) -> Result<(), String> {
        let mut ids = processed.to_vec();
        cap_processed(&mut ids);
        save_json_crash_safe(&self.paths.processed_file, &ids)
    }
}

pub const PROCESSED_CAP: usize = 500;

pub fn cap_processed(ids: &mut Vec<String>) {
    if ids.len() > PROCESSED_CAP {
        let excess = ids.len() - PROCESSED_CAP;
        ids.drain(0..excess);
    }
}

/// Append a timestamped line to logs/app.log. Never log secrets.
pub fn log_line(paths: &AppPaths, msg: &str) {
    let _ = std::fs::create_dir_all(&paths.logs_dir);
    log_line_file(&paths.logs_dir.join("app.log"), msg);
}

pub fn log_line_file(path: &Path, msg: &str) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "[{}] {}", crate::types::now_rfc3339(), msg);
    }
}
