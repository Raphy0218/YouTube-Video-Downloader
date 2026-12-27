//! Engine slots (current / previous / experimental), GitHub release updates
//! with SHA-256 verification, rotation and auto-rollback, ffmpeg detection.

use crate::engine::{Engine, YtDlpEngine};
use crate::i18n::{tr, trf};
use crate::store::{atomic_write, AppPaths};
use crate::types::EngineChannel;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineSlot {
    Current,
    Previous,
    Experimental,
}

impl EngineSlot {
    pub fn dir_name(&self) -> &'static str {
        match self {
            EngineSlot::Current => "current",
            EngineSlot::Previous => "previous",
            EngineSlot::Experimental => "experimental",
        }
    }
    pub fn label(&self) -> String {
        match self {
            EngineSlot::Current => tr("core.slot_current"),
            EngineSlot::Previous => tr("core.slot_previous"),
            EngineSlot::Experimental => tr("core.slot_experimental"),
        }
    }
}

pub fn engine_file_name() -> &'static str {
    if cfg!(windows) {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    }
}

#[derive(Debug, Clone)]
pub struct EngineSlotInfo {
    pub path: PathBuf,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct EngineStatus {
    pub current: Option<EngineSlotInfo>,
    pub previous: Option<EngineSlotInfo>,
    pub experimental: Option<EngineSlotInfo>,
    pub path_fallback: Option<PathBuf>,
    pub active_path: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub channel: EngineChannel,
    pub latest_version: String,
    pub current_version: Option<String>,
    pub update_available: bool,
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|e| {
        trf(
            "core.file_open_failed",
            &[
                ("path", path.display().to_string()),
                ("error", e.to_string()),
            ],
        )
    })?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| {
            trf(
                "core.file_read_failed",
                &[
                    ("path", path.display().to_string()),
                    ("error", e.to_string()),
                ],
            )
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn make_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path) {
            let mut perms = meta.permissions();
            perms.set_mode(perms.mode() | 0o755);
            let _ = std::fs::set_permissions(path, perms);
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

fn find_on_path(file_names: &[&str]) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in file_names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Detect ffmpeg: explicit settings path, well-known Windows locations, PATH.
pub fn detect_ffmpeg(settings_path: &str) -> Option<PathBuf> {
    let trimmed = settings_path.trim();
    if !trimmed.is_empty() {
        let p = PathBuf::from(trimmed);
        if p.is_file() {
            return Some(p);
        }
        if p.is_dir() {
            for name in ["ffmpeg.exe", "ffmpeg"] {
                let candidate = p.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
                let candidate = p.join("bin").join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    #[cfg(windows)]
    {
        for candidate in [
            r"C:\ffmpeg\bin\ffmpeg.exe",
            r"C:\ffmpeg\ffmpeg.exe",
            r"C:\Program Files\ffmpeg\bin\ffmpeg.exe",
        ] {
            let p = PathBuf::from(candidate);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    find_on_path(&["ffmpeg.exe", "ffmpeg"])
}

#[derive(Debug, Clone)]
pub struct EngineManager {
    pub paths: AppPaths,
}

impl EngineManager {
    pub fn new(paths: AppPaths) -> Self {
        Self { paths }
    }

    pub fn slot_dir(&self, slot: EngineSlot) -> PathBuf {
        self.paths.engines_dir.join(slot.dir_name())
    }

    pub fn slot_path(&self, slot: EngineSlot) -> PathBuf {
        self.slot_dir(slot).join(engine_file_name())
    }

    fn slot_info(&self, slot: EngineSlot) -> Option<EngineSlotInfo> {
        let path = self.slot_path(slot);
        if !path.is_file() {
            return None;
        }
        let version_file = self.slot_dir(slot).join("version.txt");
        let cached = std::fs::read_to_string(&version_file)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let version = match cached {
            Some(v) => Some(v),
            None => {
                let detected = YtDlpEngine::new(path.clone()).version().ok();
                if let Some(v) = &detected {
                    let _ = atomic_write(&version_file, v.as_bytes());
                }
                detected
            }
        };
        Some(EngineSlotInfo { path, version })
    }

    pub fn detect(&self) -> EngineStatus {
        let current = self.slot_info(EngineSlot::Current);
        let previous = self.slot_info(EngineSlot::Previous);
        let experimental = self.slot_info(EngineSlot::Experimental);
        let path_fallback = find_on_path(&["yt-dlp.exe", "yt-dlp"]);
        let active_path = current
            .as_ref()
            .map(|i| i.path.clone())
            .or_else(|| experimental.as_ref().map(|i| i.path.clone()))
            .or_else(|| path_fallback.clone());
        EngineStatus {
            current,
            previous,
            experimental,
            path_fallback,
            active_path,
        }
    }

    /// Active engine instance, if any engine is available.
    pub fn active_engine(&self) -> Option<YtDlpEngine> {
        self.detect().active_path.map(YtDlpEngine::new)
    }

    pub fn detect_ffmpeg(&self, settings_path: &str) -> Option<PathBuf> {
        detect_ffmpeg(settings_path)
    }

    /// Copy a bundled engine into the current slot on first run.
    pub fn ensure_initial_engine(
        &self,
        bundled_engines_dir: &Path,
    ) -> Result<Option<PathBuf>, String> {
        let current = self.slot_path(EngineSlot::Current);
        if current.is_file() {
            return Ok(Some(current));
        }
        let mut source: Option<PathBuf> = None;
        for name in [engine_file_name(), "yt-dlp.exe", "yt-dlp"] {
            let candidate = bundled_engines_dir.join(name);
            if candidate.is_file() {
                source = Some(candidate);
                break;
            }
        }
        let source = match source {
            Some(s) => s,
            None => return Ok(self.detect().active_path),
        };
        let slot_dir = self.slot_dir(EngineSlot::Current);
        std::fs::create_dir_all(&slot_dir).map_err(|e| {
            trf(
                "core.engine_folder_create_failed",
                &[("error", e.to_string())],
            )
        })?;
        let tmp = slot_dir.join(format!(".installing-{}", std::process::id()));
        std::fs::copy(&source, &tmp).map_err(|e| {
            trf(
                "core.bundled_engine_copy_failed",
                &[("error", e.to_string())],
            )
        })?;
        make_executable(&tmp);
        std::fs::rename(&tmp, &current).map_err(|e| {
            trf(
                "core.bundled_engine_place_failed",
                &[("error", e.to_string())],
            )
        })?;
        make_executable(&current);
        if let Ok(version) = YtDlpEngine::new(current.clone()).version() {
            let _ = atomic_write(&slot_dir.join("version.txt"), version.as_bytes());
        }
        Ok(Some(current))
    }

    fn repo_for(channel: EngineChannel) -> &'static str {
        match channel {
            EngineChannel::Stable => "yt-dlp/yt-dlp",
            EngineChannel::Experimental => "yt-dlp/yt-dlp-nightly-builds",
        }
    }

    fn http_client() -> Result<reqwest::blocking::Client, String> {
        reqwest::blocking::Client::builder()
            .user_agent(format!(
                "YouTubeVideoDownloader/{}",
                crate::types::APP_VERSION
            ))
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .map_err(|e| trf("core.network_prepare_failed", &[("error", e.to_string())]))
    }

    fn fetch_latest_release(channel: EngineChannel) -> Result<serde_json::Value, String> {
        let url = format!(
            "https://api.github.com/repos/{}/releases/latest",
            Self::repo_for(channel)
        );
        let client = Self::http_client()?;
        let response = client
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .send()
            .map_err(|e| trf("core.update_info_fetch_failed", &[("error", e.to_string())]))?;
        if !response.status().is_success() {
            return Err(trf(
                "core.update_info_http_failed",
                &[("status", response.status().to_string())],
            ));
        }
        response
            .json::<serde_json::Value>()
            .map_err(|e| trf("core.update_info_parse_failed", &[("error", e.to_string())]))
    }

    pub fn check_update(&self, channel: EngineChannel) -> Result<UpdateInfo, String> {
        let release = Self::fetch_latest_release(channel)?;
        let latest = release
            .get("tag_name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .trim_start_matches('v')
            .to_string();
        if latest.is_empty() {
            return Err(tr("core.latest_version_unreadable"));
        }
        let status = self.detect();
        let current_version = match channel {
            EngineChannel::Stable => status.current.as_ref().and_then(|i| i.version.clone()),
            EngineChannel::Experimental => status
                .experimental
                .as_ref()
                .and_then(|i| i.version.clone())
                .or_else(|| status.current.as_ref().and_then(|i| i.version.clone())),
        };
        let update_available = match &current_version {
            None => true,
            Some(current) => version_is_newer(&latest, current),
        };
        Ok(UpdateInfo {
            channel,
            latest_version: latest,
            current_version,
            update_available,
        })
    }

    /// Download the latest engine for the channel, verify its SHA-256
    /// against the release's SHA2-256SUMS, install with rotation and
    /// health check, rolling back automatically on failure.
    pub fn apply_update(&self, channel: EngineChannel) -> Result<String, String> {
        let release = Self::fetch_latest_release(channel)?;
        let assets = release
            .get("assets")
            .and_then(|a| a.as_array())
            .cloned()
            .unwrap_or_default();
        let asset_url = |name: &str| -> Option<String> {
            assets.iter().find_map(|asset| {
                if asset.get("name").and_then(|n| n.as_str()) == Some(name) {
                    asset
                        .get("browser_download_url")
                        .and_then(|u| u.as_str())
                        .map(|s| s.to_string())
                } else {
                    None
                }
            })
        };
        // Windows asset is yt-dlp.exe; other platforms use the plain binary.
        let asset_name = engine_file_name();
        let engine_url = asset_url(asset_name)
            .or_else(|| asset_url("yt-dlp.exe"))
            .ok_or_else(|| tr("core.release_no_engine_file"))?;
        let sums_url = asset_url("SHA2-256SUMS").ok_or_else(|| tr("core.release_no_checksum"))?;

        let client = Self::http_client()?;
        let sums_text = client
            .get(&sums_url)
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|e| trf("core.checksum_download_failed", &[("error", e.to_string())]))?
            .text()
            .map_err(|e| trf("core.checksum_read_failed", &[("error", e.to_string())]))?;
        let expected = parse_sha256sums(&sums_text, asset_name)
            .or_else(|| parse_sha256sums(&sums_text, "yt-dlp.exe"))
            .ok_or_else(|| tr("core.checksum_no_engine_entry"))?;

        let bytes = client
            .get(&engine_url)
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|e| trf("core.engine_download_failed", &[("error", e.to_string())]))?
            .bytes()
            .map_err(|e| trf("core.engine_download_failed", &[("error", e.to_string())]))?;

        let download_dir = self.paths.engines_dir.join("downloads");
        std::fs::create_dir_all(&download_dir).map_err(|e| {
            trf(
                "core.download_folder_create_failed",
                &[("error", e.to_string())],
            )
        })?;
        let downloaded = download_dir.join(format!("engine-{}-{}", std::process::id(), asset_name));
        atomic_write(&downloaded, &bytes)
            .map_err(|e| trf("core.engine_save_failed", &[("error", e.to_string())]))?;

        let slot = match channel {
            EngineChannel::Stable => EngineSlot::Current,
            EngineChannel::Experimental => EngineSlot::Experimental,
        };
        let result = self.install_engine_file(&downloaded, Some(&expected), slot, &|path| {
            YtDlpEngine::new(path.to_path_buf()).version()
        });
        let _ = std::fs::remove_file(&downloaded);
        result
    }

    /// Testable core of engine installation: optional hash verification,
    /// rotation of current -> previous (when installing to Current), atomic
    /// rename from a temp file in the slot dir, health check via `checker`,
    /// and full restore of the previous state if the checker fails.
    /// Returns the new engine version reported by the checker.
    pub fn install_engine_file(
        &self,
        source: &Path,
        expected_sha256: Option<&str>,
        slot: EngineSlot,
        checker: &dyn Fn(&Path) -> Result<String, String>,
    ) -> Result<String, String> {
        if !source.is_file() {
            return Err(trf(
                "core.engine_file_not_found",
                &[("path", source.display().to_string())],
            ));
        }
        if let Some(expected) = expected_sha256 {
            let actual = sha256_file(source)?;
            if !actual.eq_ignore_ascii_case(expected.trim()) {
                return Err(tr("core.engine_checksum_mismatch"));
            }
        }
        let slot_dir = self.slot_dir(slot);
        std::fs::create_dir_all(&slot_dir).map_err(|e| {
            trf(
                "core.engine_folder_create_failed",
                &[("error", e.to_string())],
            )
        })?;
        let tmp_name = if cfg!(windows) {
            format!("yt-dlp.installing-{}.exe", std::process::id())
        } else {
            format!("yt-dlp.installing-{}", std::process::id())
        };
        let tmp = slot_dir.join(tmp_name);
        std::fs::copy(source, &tmp)
            .map_err(|e| trf("core.engine_copy_failed", &[("error", e.to_string())]))?;
        make_executable(&tmp);

        // Health-check the candidate before touching the installed engine.
        let version = match checker(&tmp) {
            Ok(v) => v,
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(trf(
                    "core.new_engine_check_failed_kept",
                    &[("error", e.to_string())],
                ));
            }
        };

        let target = self.slot_path(slot);
        // Back up / rotate the existing engine.
        let mut backup: Option<PathBuf> = None;
        if target.is_file() {
            if slot == EngineSlot::Current {
                let prev_dir = self.slot_dir(EngineSlot::Previous);
                std::fs::create_dir_all(&prev_dir).map_err(|e| {
                    trf(
                        "core.engine_folder_create_failed",
                        &[("error", e.to_string())],
                    )
                })?;
                let prev_path = self.slot_path(EngineSlot::Previous);
                let _ = std::fs::remove_file(&prev_path);
                std::fs::rename(&target, &prev_path).map_err(|e| {
                    let _ = std::fs::remove_file(&tmp);
                    trf(
                        "core.current_engine_backup_failed",
                        &[("error", e.to_string())],
                    )
                })?;
                // Rotate the cached version too.
                let cur_version = slot_dir.join("version.txt");
                let prev_version = prev_dir.join("version.txt");
                if cur_version.is_file() {
                    let _ = std::fs::remove_file(&prev_version);
                    let _ = std::fs::rename(&cur_version, &prev_version);
                } else {
                    let _ = std::fs::remove_file(&prev_version);
                }
                backup = Some(prev_path);
            } else {
                let backup_path = slot_dir.join(format!(
                    ".backup-{}-{}",
                    std::process::id(),
                    engine_file_name()
                ));
                let _ = std::fs::remove_file(&backup_path);
                std::fs::rename(&target, &backup_path).map_err(|e| {
                    let _ = std::fs::remove_file(&tmp);
                    trf(
                        "core.current_engine_backup_failed",
                        &[("error", e.to_string())],
                    )
                })?;
                backup = Some(backup_path);
            }
        }

        if let Err(e) = std::fs::rename(&tmp, &target) {
            // Restore the previous engine.
            if let Some(backup_path) = &backup {
                let _ = std::fs::rename(backup_path, &target);
            }
            let _ = std::fs::remove_file(&tmp);
            return Err(trf("core.engine_place_failed", &[("error", e.to_string())]));
        }
        make_executable(&target);

        // Final health check on the installed path; roll back on failure.
        match checker(&target) {
            Ok(final_version) => {
                let _ = atomic_write(&slot_dir.join("version.txt"), final_version.as_bytes());
                if slot != EngineSlot::Current {
                    if let Some(backup_path) = &backup {
                        let _ = std::fs::remove_file(backup_path);
                    }
                }
                Ok(final_version)
            }
            Err(e) => {
                let _ = std::fs::remove_file(&target);
                if let Some(backup_path) = &backup {
                    let _ = std::fs::rename(backup_path, &target);
                    // Restore cached version of the rolled-back engine.
                    if slot == EngineSlot::Current {
                        let prev_version = self.slot_dir(EngineSlot::Previous).join("version.txt");
                        if prev_version.is_file() {
                            let _ = std::fs::copy(&prev_version, slot_dir.join("version.txt"));
                        }
                    }
                }
                let _ = version;
                Err(trf(
                    "core.new_engine_check_failed_restored",
                    &[("error", e.to_string())],
                ))
            }
        }
    }

    /// Swap current <-> previous. Returns the version now current.
    pub fn rollback(&self) -> Result<String, String> {
        let current = self.slot_path(EngineSlot::Current);
        let previous = self.slot_path(EngineSlot::Previous);
        if !previous.is_file() {
            return Err(tr("core.no_previous_engine"));
        }
        let current_dir = self.slot_dir(EngineSlot::Current);
        let previous_dir = self.slot_dir(EngineSlot::Previous);
        std::fs::create_dir_all(&current_dir).map_err(|e| {
            trf(
                "core.engine_folder_create_failed",
                &[("error", e.to_string())],
            )
        })?;
        if current.is_file() {
            let swap = current_dir.join(format!(".swap-{}", std::process::id()));
            let _ = std::fs::remove_file(&swap);
            std::fs::rename(&current, &swap)
                .map_err(|e| trf("core.engine_swap_failed", &[("error", e.to_string())]))?;
            if let Err(e) = std::fs::rename(&previous, &current) {
                let _ = std::fs::rename(&swap, &current);
                return Err(trf("core.engine_swap_failed", &[("error", e.to_string())]));
            }
            std::fs::rename(&swap, &previous)
                .map_err(|e| trf("core.engine_swap_failed", &[("error", e.to_string())]))?;
            // Swap cached versions.
            let cur_v = current_dir.join("version.txt");
            let prev_v = previous_dir.join("version.txt");
            let swap_v = current_dir.join(".version-swap");
            let had_cur = cur_v.is_file();
            let had_prev = prev_v.is_file();
            if had_cur {
                let _ = std::fs::rename(&cur_v, &swap_v);
            }
            if had_prev {
                let _ = std::fs::rename(&prev_v, &cur_v);
            }
            if had_cur {
                let _ = std::fs::rename(&swap_v, &prev_v);
            }
        } else {
            std::fs::rename(&previous, &current)
                .map_err(|e| trf("core.engine_restore_failed", &[("error", e.to_string())]))?;
            let prev_v = previous_dir.join("version.txt");
            if prev_v.is_file() {
                let _ = std::fs::rename(&prev_v, current_dir.join("version.txt"));
            }
        }
        make_executable(&current);
        let version = YtDlpEngine::new(current.clone())
            .version()
            .or_else(|_| {
                std::fs::read_to_string(current_dir.join("version.txt"))
                    .map(|s| s.trim().to_string())
            })
            .unwrap_or_default();
        if !version.is_empty() {
            let _ = atomic_write(&current_dir.join("version.txt"), version.as_bytes());
            Ok(version)
        } else {
            Ok(tr("common.unknown"))
        }
    }

    /// Promote the experimental engine to current (rotating current to
    /// previous). Returns the promoted version.
    pub fn promote_experimental(&self) -> Result<String, String> {
        let experimental = self.slot_path(EngineSlot::Experimental);
        if !experimental.is_file() {
            return Err(tr("core.no_experimental_engine"));
        }
        self.install_engine_file(&experimental, None, EngineSlot::Current, &|path| {
            YtDlpEngine::new(path.to_path_buf()).version()
        })
    }
}

/// Parse a SHA2-256SUMS file and return the hash for `asset_name`.
pub fn parse_sha256sums(text: &str, asset_name: &str) -> Option<String> {
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        if name == asset_name && hash.len() == 64 {
            return Some(hash.to_string());
        }
    }
    None
}

/// Compare dotted/date version strings (e.g. 2025.12.08, nightly tags).
pub fn version_is_newer(latest: &str, current: &str) -> bool {
    let parse = |v: &str| -> Vec<u64> {
        v.trim()
            .trim_start_matches('v')
            .split(|c: char| !c.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .map(|s| s.parse::<u64>().unwrap_or(0))
            .collect()
    };
    let a = parse(latest);
    let b = parse(current);
    if a.is_empty() || b.is_empty() {
        return latest != current;
    }
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}
