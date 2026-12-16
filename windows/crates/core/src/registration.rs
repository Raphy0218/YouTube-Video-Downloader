//! Native-messaging host registration (Windows registry + manifests).

#[cfg_attr(not(windows), allow(unused_imports))]
use crate::i18n::{tr, trf};
#[cfg(windows)]
use crate::store::atomic_write_json;
use crate::store::AppPaths;
use crate::types::HOST_NAME;
#[cfg(windows)]
use crate::types::{CHROME_EXTENSION_ID, FIREFOX_EXTENSION_ID};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct NativeHostStatus {
    pub chrome_registered: bool,
    pub firefox_registered: bool,
    pub manifest_dir: PathBuf,
}

#[derive(Serialize)]
#[cfg_attr(not(windows), allow(dead_code))]
struct ChromeManifest {
    name: String,
    description: String,
    path: String,
    #[serde(rename = "type")]
    kind: String,
    allowed_origins: Vec<String>,
}

#[derive(Serialize)]
#[cfg_attr(not(windows), allow(dead_code))]
struct FirefoxManifest {
    name: String,
    description: String,
    path: String,
    #[serde(rename = "type")]
    kind: String,
    allowed_extensions: Vec<String>,
}

#[cfg_attr(not(windows), allow(dead_code))]
fn chrome_manifest_path(paths: &AppPaths) -> PathBuf {
    paths
        .native_host_manifest_dir()
        .join(format!("{}-chrome.json", HOST_NAME))
}

#[cfg_attr(not(windows), allow(dead_code))]
fn firefox_manifest_path(paths: &AppPaths) -> PathBuf {
    paths
        .native_host_manifest_dir()
        .join(format!("{}-firefox.json", HOST_NAME))
}

#[cfg(windows)]
fn reg_add(key: &str, value: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = std::process::Command::new("reg.exe")
        .args(["add", key, "/ve", "/t", "REG_SZ", "/d", value, "/f"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| {
            trf(
                "core.registry_register_run_failed",
                &[("error", e.to_string())],
            )
        })?;
    if output.status.success() {
        Ok(())
    } else {
        Err(trf(
            "core.registry_register_failed",
            &[(
                "error",
                String::from_utf8_lossy(&output.stderr).trim().to_string(),
            )],
        ))
    }
}

#[cfg(windows)]
fn reg_delete(key: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = std::process::Command::new("reg.exe")
        .args(["delete", key, "/f"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| {
            trf(
                "core.registry_delete_run_failed",
                &[("error", e.to_string())],
            )
        })?;
    if output.status.success() {
        Ok(())
    } else {
        // Missing key is fine when unregistering.
        let stderr = String::from_utf8_lossy(&output.stderr).to_lowercase();
        if stderr.contains("unable to find") || stderr.contains("見つかりません") {
            Ok(())
        } else {
            Err(trf(
                "core.registry_delete_failed",
                &[(
                    "error",
                    String::from_utf8_lossy(&output.stderr).trim().to_string(),
                )],
            ))
        }
    }
}

#[cfg(windows)]
fn reg_query_exists(key: &str) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("reg.exe")
        .args(["query", key, "/ve"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg_attr(not(windows), allow(dead_code))]
const CHROME_KEY: &str =
    r"HKCU\Software\Google\Chrome\NativeMessagingHosts\com.rafy.youtube_video_downloader";
#[cfg_attr(not(windows), allow(dead_code))]
const FIREFOX_KEY: &str =
    r"HKCU\Software\Mozilla\NativeMessagingHosts\com.rafy.youtube_video_downloader";

/// Write Chrome/Firefox host manifests and register them in HKCU.
/// Returns human-readable progress messages.
#[allow(clippy::needless_return)]
pub fn register_native_host(host_exe: &Path, paths: &AppPaths) -> Result<Vec<String>, String> {
    #[cfg(not(windows))]
    {
        let _ = (host_exe, paths);
        return Err(tr("core.register_windows_only"));
    }
    #[cfg(windows)]
    {
        if !host_exe.is_file() {
            return Err(trf(
                "core.host_program_not_found",
                &[("path", host_exe.display().to_string())],
            ));
        }
        let host_path = std::fs::canonicalize(host_exe).unwrap_or_else(|_| host_exe.to_path_buf());
        // Strip the \\?\ prefix canonicalize adds on Windows; browsers
        // accept plain paths.
        let host_path_str = host_path.to_string_lossy().into_owned();
        let host_path_str = host_path_str
            .strip_prefix(r"\\?\")
            .unwrap_or(&host_path_str)
            .to_string();
        let manifest_dir = paths.native_host_manifest_dir();
        std::fs::create_dir_all(&manifest_dir).map_err(|e| {
            trf(
                "core.manifest_folder_create_failed",
                &[("error", e.to_string())],
            )
        })?;

        let chrome_manifest = ChromeManifest {
            name: HOST_NAME.to_string(),
            description: tr("core.manifest_description"),
            path: host_path_str.clone(),
            kind: "stdio".to_string(),
            allowed_origins: vec![format!("chrome-extension://{}/", CHROME_EXTENSION_ID)],
        };
        let firefox_manifest = FirefoxManifest {
            name: HOST_NAME.to_string(),
            description: tr("core.manifest_description"),
            path: host_path_str,
            kind: "stdio".to_string(),
            allowed_extensions: vec![FIREFOX_EXTENSION_ID.to_string()],
        };
        let chrome_path = chrome_manifest_path(paths);
        let firefox_path = firefox_manifest_path(paths);
        atomic_write_json(&chrome_path, &chrome_manifest)?;
        atomic_write_json(&firefox_path, &firefox_manifest)?;

        let mut messages = Vec::new();
        reg_add(CHROME_KEY, &chrome_path.to_string_lossy())?;
        messages.push(tr("core.chrome_registered_msg"));
        reg_add(FIREFOX_KEY, &firefox_path.to_string_lossy())?;
        messages.push(tr("core.firefox_registered_msg"));
        Ok(messages)
    }
}

#[allow(clippy::needless_return)]
pub fn unregister_native_host(paths: &AppPaths) -> Result<Vec<String>, String> {
    #[cfg(not(windows))]
    {
        let _ = paths;
        return Err(tr("core.unregister_windows_only"));
    }
    #[cfg(windows)]
    {
        let mut messages = Vec::new();
        reg_delete(CHROME_KEY)?;
        messages.push(tr("core.chrome_unregistered_msg"));
        reg_delete(FIREFOX_KEY)?;
        messages.push(tr("core.firefox_unregistered_msg"));
        let _ = std::fs::remove_file(chrome_manifest_path(paths));
        let _ = std::fs::remove_file(firefox_manifest_path(paths));
        Ok(messages)
    }
}

pub fn native_host_status(paths: &AppPaths) -> NativeHostStatus {
    #[cfg(windows)]
    {
        NativeHostStatus {
            chrome_registered: chrome_manifest_path(paths).is_file()
                && reg_query_exists(CHROME_KEY),
            firefox_registered: firefox_manifest_path(paths).is_file()
                && reg_query_exists(FIREFOX_KEY),
            manifest_dir: paths.native_host_manifest_dir(),
        }
    }
    #[cfg(not(windows))]
    {
        NativeHostStatus {
            chrome_registered: false,
            firefox_registered: false,
            manifest_dir: paths.native_host_manifest_dir(),
        }
    }
}
