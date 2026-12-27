//! Download engine abstraction and the yt-dlp implementation.
//!
//! Compliance: the engine is only ever invoked with a validated YouTube URL
//! and fixed option sets built here. Login cookies (the user's own, via
//! `auth::AuthConfig`) are passed only to the local engine process; no DRM /
//! access-control bypass is attempted, and the engine is never elevated.

use crate::auth::AuthConfig;
use crate::format::build_format_selector;
use crate::i18n::{tr, trf};
use crate::types::{
    classify_engine_error, ChannelEntry, CollectionInfo, ErrorKind, FormatInfo, FormatSettings,
    RegistrationKind, VideoInfo,
};
use crate::url::{
    extract_playlist_id, is_playlist_url, normalize_channel_videos_url, normalize_playlist_url,
    watch_url,
};
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct EngineError {
    pub kind: ErrorKind,
    pub message: String,
}

impl EngineError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.kind.label(), self.message)
    }
}
impl std::error::Error for EngineError {}

#[derive(Debug, Clone)]
pub struct DownloadRequest {
    pub url: String,
    pub format: FormatSettings,
    pub auto: bool,
    pub temp_dir: PathBuf,
    pub fragment_parallel: u32,
    pub retries: u32,
    pub download_subtitles: bool,
    pub subtitle_langs: String,
    pub download_thumbnail: bool,
    pub embed_metadata: bool,
    pub ffmpeg_path: Option<PathBuf>,
    pub live_from_start: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Progress {
    pub percent: f32,
    pub speed_text: String,
    pub eta_text: String,
    pub stage_text: String,
}

#[derive(Debug, Clone)]
pub struct DownloadOutcome {
    pub main_file: PathBuf,
    pub sidecars: Vec<PathBuf>,
    pub info: Option<VideoInfo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    Pause,
    Cancel,
}

#[derive(Debug, Clone, Default)]
pub struct StopSignal {
    stopped: Arc<AtomicBool>,
    reason: Arc<Mutex<Option<StopReason>>>,
}

impl StopSignal {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn stop(&self, reason: StopReason) {
        if let Ok(mut r) = self.reason.lock() {
            *r = Some(reason);
        }
        self.stopped.store(true, Ordering::SeqCst);
    }
    pub fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }
    pub fn reason(&self) -> Option<StopReason> {
        self.reason.lock().ok().and_then(|r| *r)
    }
    pub fn reset(&self) {
        if let Ok(mut r) = self.reason.lock() {
            *r = None;
        }
        self.stopped.store(false, Ordering::SeqCst);
    }
}

pub trait Engine: Send + Sync {
    fn name(&self) -> &'static str;
    fn version(&self) -> Result<String, String>;
    fn health_check(&self) -> Result<String, String> {
        self.version()
    }
    fn fetch_info(&self, url: &str) -> Result<VideoInfo, EngineError>;
    fn list_channel(&self, url: &str, limit: usize) -> Result<Vec<ChannelEntry>, EngineError>;
    /// List a channel or playlist, with collection metadata (title/handle).
    fn list_collection(&self, url: &str, limit: usize) -> Result<CollectionInfo, EngineError> {
        Ok(CollectionInfo {
            entries: self.list_channel(url, limit)?,
            ..CollectionInfo::default()
        })
    }
    fn download(
        &self,
        req: &DownloadRequest,
        progress: &dyn Fn(Progress),
        stop: &StopSignal,
    ) -> Result<DownloadOutcome, EngineError>;
}

#[derive(Debug, Clone)]
pub struct YtDlpEngine {
    pub exe_path: PathBuf,
    pub auth: AuthConfig,
    pub include_shorts: bool,
    pub include_streams: bool,
}

/// With login cookies, YouTube sometimes returns no downloadable formats
/// at all for a video (PO-token/SABR restriction on the logged-in web
/// client), which surfaces as "Requested format is not available" even
/// though the selector already falls back to `bv*+ba/b`. The same video
/// usually downloads anonymously (the pre-login behaviour), so a
/// NoFormat failure with auth enabled is retried once without cookies.
/// Members-only/age-restricted videos still fail anonymously, in which
/// case the original error is reported.
pub fn should_retry_without_auth(kind: ErrorKind, auth_enabled: bool) -> bool {
    auth_enabled && kind == ErrorKind::NoFormat
}

impl YtDlpEngine {
    pub fn new(exe_path: PathBuf) -> Self {
        Self {
            exe_path,
            auth: AuthConfig::default(),
            include_shorts: true,
            include_streams: true,
        }
    }

    pub fn with_auth(exe_path: PathBuf, auth: AuthConfig) -> Self {
        Self {
            exe_path,
            auth,
            include_shorts: true,
            include_streams: true,
        }
    }

    pub fn with_settings(exe_path: PathBuf, settings: &crate::types::Settings) -> Self {
        Self {
            exe_path,
            auth: AuthConfig::from_settings(settings),
            include_shorts: settings.channel_include_shorts,
            include_streams: settings.channel_include_streams,
        }
    }

    fn list_collection_once(&self, url: &str, limit: usize) -> Result<CollectionInfo, EngineError> {
        let playlist = is_playlist_url(url);
        let normalized = crate::url::encode_channel_url_for_engine(&if playlist {
            normalize_playlist_url(url)
        } else {
            normalize_channel_videos_url(url)
        });
        let limit_str = limit.max(1).to_string();
        let stdout = self.run_capture(&[
            "--flat-playlist",
            "--dump-single-json",
            "--no-warnings",
            "--no-progress",
            "--playlist-end",
            &limit_str,
            &normalized,
        ])?;
        let value: Value = serde_json::from_str(&stdout).map_err(|e| {
            EngineError::new(
                ErrorKind::EngineIncompatible,
                trf(
                    "core.channel_info_parse_failed",
                    &[("error", e.to_string())],
                ),
            )
        })?;
        let collection_channel = json_str(&value, "channel")
            .or_else(|| json_str(&value, "uploader"))
            .unwrap_or_default();
        let collection_handle = extract_handle(&value);
        let mut entries = Vec::new();
        if let Some(arr) = value.get("entries").and_then(|e| e.as_array()) {
            for entry in arr {
                let video_id = json_str(entry, "id").unwrap_or_default();
                if video_id.is_empty() {
                    continue;
                }
                // Skip nested playlists/tabs (no duration and a playlist URL).
                let entry_url = json_str(entry, "webpage_url")
                    .or_else(|| json_str(entry, "url"))
                    .unwrap_or_else(|| watch_url(&video_id));
                if !crate::url::is_valid_video_id(&video_id)
                    && crate::url::extract_video_id(&entry_url).is_none()
                {
                    continue;
                }
                let url = if crate::url::extract_video_id(&entry_url).is_some() {
                    entry_url
                } else {
                    watch_url(&video_id)
                };
                let entry_handle = extract_handle(entry);
                entries.push(ChannelEntry {
                    video_id,
                    title: json_str(entry, "title").unwrap_or_default(),
                    url,
                    duration_secs: json_f64(entry, "duration"),
                    channel: json_str(entry, "channel")
                        .or_else(|| json_str(entry, "uploader"))
                        .unwrap_or_else(|| collection_channel.clone()),
                    channel_handle: if entry_handle.is_empty() {
                        collection_handle.clone()
                    } else {
                        entry_handle
                    },
                    live_status: json_str(entry, "live_status").unwrap_or_default(),
                });
            }
        }
        Ok(CollectionInfo {
            kind: if playlist {
                RegistrationKind::Playlist
            } else {
                RegistrationKind::Channel
            },
            id: if playlist {
                extract_playlist_id(url)
                    .or_else(|| json_str(&value, "id"))
                    .unwrap_or_default()
            } else {
                json_str(&value, "channel_id")
                    .or_else(|| json_str(&value, "id"))
                    .unwrap_or_default()
            },
            title: json_str(&value, "title").unwrap_or_default(),
            channel: collection_channel,
            channel_handle: collection_handle,
            entries,
        })
    }

    /// Login arguments, validated (missing cookies file = early error).
    fn auth_args(&self) -> Result<Vec<String>, EngineError> {
        self.auth
            .validate()
            .map_err(|e| EngineError::new(ErrorKind::Auth, e))?;
        Ok(self.auth.engine_args())
    }

    fn base_command(&self) -> Command {
        let mut cmd = Command::new(&self.exe_path);
        cmd.stdin(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        cmd
    }

    fn run_capture(&self, args: &[&str]) -> Result<String, EngineError> {
        match self.run_capture_with_auth(args, true) {
            Err(e) if should_retry_without_auth(e.kind, self.auth.is_enabled()) => {
                match self.run_capture_with_auth(args, false) {
                    Ok(out) => Ok(out),
                    Err(_) => Err(e),
                }
            }
            other => other,
        }
    }

    fn run_capture_with_auth(&self, args: &[&str], use_auth: bool) -> Result<String, EngineError> {
        let auth = if use_auth {
            self.auth_args()?
        } else {
            Vec::new()
        };
        let output = self
            .base_command()
            .args(&auth)
            .args(args)
            .output()
            .map_err(|e| spawn_error(&self.exe_path, e))?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
            let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
            let combined = if stderr.trim().is_empty() {
                stdout
            } else {
                format!("{}\n{}", stderr, stdout)
            };
            Err(engine_failure(&combined))
        }
    }
}

fn spawn_error(exe: &Path, e: std::io::Error) -> EngineError {
    if e.kind() == std::io::ErrorKind::NotFound {
        EngineError::new(
            ErrorKind::Dependency,
            trf(
                "core.engine_not_found",
                &[("path", exe.display().to_string())],
            ),
        )
    } else {
        EngineError::new(
            ErrorKind::Dependency,
            trf("core.engine_start_failed", &[("error", e.to_string())]),
        )
    }
}

fn engine_failure(stderr: &str) -> EngineError {
    let kind = classify_engine_error(stderr);
    let message = summarize_stderr(stderr);
    EngineError::new(kind, message)
}

fn summarize_stderr(stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();
    let picked: Vec<&str> = lines
        .iter()
        .filter(|l| l.to_lowercase().contains("error"))
        .cloned()
        .collect();
    let text = if !picked.is_empty() {
        picked.join(" / ")
    } else if let Some(last) = lines.last() {
        last.to_string()
    } else {
        tr("core.engine_exited_error")
    };
    let mut text = text.replace("ERROR: ", "").replace("ERROR:", "");
    if text.chars().count() > 500 {
        text = text.chars().take(500).collect();
    }
    text
}

fn json_str(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(|x| x.as_str()).map(|s| s.to_string())
}
fn json_f64(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(|x| x.as_f64())
}
fn json_i64(v: &Value, key: &str) -> Option<i64> {
    v.get(key).and_then(|x| x.as_i64())
}
fn json_u32(v: &Value, key: &str) -> Option<u32> {
    v.get(key)
        .and_then(|x| x.as_u64())
        .and_then(|n| u32::try_from(n).ok())
}

/// "@handle" from yt-dlp JSON (uploader_id / channel_url / uploader_url).
pub fn extract_handle(v: &Value) -> String {
    if let Some(id) = json_str(v, "uploader_id") {
        if id.starts_with('@') && id.len() > 1 {
            return id;
        }
    }
    for key in ["channel_url", "uploader_url"] {
        if let Some(url) = json_str(v, key) {
            for segment in url.split('/') {
                let segment = segment.split('?').next().unwrap_or("");
                if segment.starts_with('@') && segment.len() > 1 {
                    return segment.to_string();
                }
            }
        }
    }
    String::new()
}

pub fn parse_video_info(v: &Value) -> VideoInfo {
    let formats = v
        .get("formats")
        .and_then(|f| f.as_array())
        .map(|arr| {
            arr.iter()
                .map(|f| FormatInfo {
                    format_id: json_str(f, "format_id").unwrap_or_default(),
                    ext: json_str(f, "ext").unwrap_or_default(),
                    width: json_u32(f, "width"),
                    height: json_u32(f, "height"),
                    fps: json_f64(f, "fps"),
                    vcodec: json_str(f, "vcodec"),
                    acodec: json_str(f, "acodec"),
                    abr: json_f64(f, "abr"),
                    tbr: json_f64(f, "tbr"),
                    filesize: json_i64(f, "filesize").or_else(|| json_i64(f, "filesize_approx")),
                    dynamic_range: json_str(f, "dynamic_range"),
                    format_note: json_str(f, "format_note"),
                })
                .collect()
        })
        .unwrap_or_default();
    let subtitle_langs = v
        .get("subtitles")
        .and_then(|s| s.as_object())
        .map(|obj| obj.keys().cloned().collect())
        .unwrap_or_default();
    let is_live = v.get("is_live").and_then(|x| x.as_bool()).unwrap_or(false)
        || json_str(v, "live_status").as_deref() == Some("is_live");
    VideoInfo {
        id: json_str(v, "id").unwrap_or_default(),
        title: json_str(v, "title").unwrap_or_default(),
        channel: json_str(v, "channel")
            .or_else(|| json_str(v, "uploader"))
            .unwrap_or_default(),
        channel_id: json_str(v, "channel_id").unwrap_or_default(),
        channel_handle: extract_handle(v),
        upload_date: json_str(v, "upload_date"),
        duration_secs: json_f64(v, "duration"),
        thumbnail_url: json_str(v, "thumbnail"),
        view_count: json_i64(v, "view_count"),
        is_live,
        live_status: json_str(v, "live_status").unwrap_or_default(),
        formats,
        subtitle_langs,
    }
}

const SUBTITLE_EXTS: [&str; 6] = ["srt", "vtt", "ass", "ssa", "ttml", "srv3"];
const IMAGE_EXTS: [&str; 5] = ["jpg", "jpeg", "png", "webp", "gif"];

fn file_ext_lower(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

fn parse_progress_line(line: &str) -> Option<Progress> {
    // PROGRESS:<percent>|<speed>|<eta>|<status>
    let rest = line.strip_prefix("PROGRESS:")?;
    let mut parts = rest.split('|');
    let percent_raw = parts.next().unwrap_or("").trim().trim_end_matches('%');
    let percent: f32 = percent_raw.parse().unwrap_or(0.0);
    let speed = parts.next().unwrap_or("").trim().to_string();
    let eta = parts.next().unwrap_or("").trim().to_string();
    let status = parts.next().unwrap_or("").trim().to_string();
    Some(Progress {
        percent: percent.clamp(0.0, 100.0),
        speed_text: if speed == "Unknown" || speed == "NA" {
            String::new()
        } else {
            speed
        },
        eta_text: if eta == "Unknown" || eta == "NA" {
            String::new()
        } else {
            eta
        },
        stage_text: if status == "finished" {
            tr("core.stage_finishing")
        } else {
            tr("core.stage_downloading")
        },
    })
}

/// Merge extra entries into `entries`, skipping duplicate video ids.
pub fn merge_entries(entries: &mut Vec<ChannelEntry>, extra: Vec<ChannelEntry>) {
    let mut seen: std::collections::HashSet<String> =
        entries.iter().map(|e| e.video_id.clone()).collect();
    for entry in extra {
        if seen.insert(entry.video_id.clone()) {
            entries.push(entry);
        }
    }
}

impl Engine for YtDlpEngine {
    fn name(&self) -> &'static str {
        "yt-dlp"
    }

    fn version(&self) -> Result<String, String> {
        let output = self.base_command().arg("--version").output().map_err(|e| {
            trf(
                "core.engine_start_failed_path",
                &[
                    ("path", self.exe_path.display().to_string()),
                    ("error", e.to_string()),
                ],
            )
        })?;
        if !output.status.success() {
            return Err(trf(
                "core.engine_version_failed",
                &[(
                    "error",
                    String::from_utf8_lossy(&output.stderr).trim().to_string(),
                )],
            ));
        }
        let version = String::from_utf8_lossy(&output.stdout)
            .trim()
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if version.is_empty() {
            Err(tr("core.engine_version_empty"))
        } else {
            Ok(version)
        }
    }

    fn fetch_info(&self, url: &str) -> Result<VideoInfo, EngineError> {
        let encoded = crate::url::encode_channel_url_for_engine(url);
        let stdout = self.run_capture(&[
            "--dump-single-json",
            "--no-playlist",
            "--no-warnings",
            "--no-progress",
            &encoded,
        ])?;
        let value: Value = serde_json::from_str(&stdout).map_err(|e| {
            EngineError::new(
                ErrorKind::EngineIncompatible,
                trf("core.video_info_parse_failed", &[("error", e.to_string())]),
            )
        })?;
        Ok(parse_video_info(&value))
    }

    fn list_channel(&self, url: &str, limit: usize) -> Result<Vec<ChannelEntry>, EngineError> {
        Ok(self.list_collection(url, limit)?.entries)
    }

    fn list_collection(&self, url: &str, limit: usize) -> Result<CollectionInfo, EngineError> {
        let mut collection = self.list_collection_once(url, limit)?;
        // Channel bulk/periodic also covers the /shorts and /streams tabs
        // (deduplicated by video id; a missing tab never fails the listing).
        if collection.kind == RegistrationKind::Channel
            && (self.include_shorts || self.include_streams)
        {
            let base = crate::url::channel_base_url(url);
            if let Some(base) = base {
                let mut tabs: Vec<&str> = Vec::new();
                if self.include_shorts {
                    tabs.push("shorts");
                }
                if self.include_streams {
                    tabs.push("streams");
                }
                for tab in tabs {
                    let tab_url = format!("{}/{}", base, tab);
                    if let Ok(extra) = self.list_collection_once(&tab_url, limit) {
                        merge_entries(&mut collection.entries, extra.entries);
                    }
                }
                // Limit applies per tab; merged list may exceed it.
            }
        }
        Ok(collection)
    }

    fn download(
        &self,
        req: &DownloadRequest,
        progress: &dyn Fn(Progress),
        stop: &StopSignal,
    ) -> Result<DownloadOutcome, EngineError> {
        match self.download_attempt(req, progress, stop, true) {
            Err(e)
                if should_retry_without_auth(e.kind, self.auth.is_enabled())
                    && !stop.is_stopped() =>
            {
                progress(Progress {
                    percent: 0.0,
                    speed_text: String::new(),
                    eta_text: String::new(),
                    stage_text: tr("core.stage_retry_without_login"),
                });
                match self.download_attempt(req, progress, stop, false) {
                    Ok(outcome) => Ok(outcome),
                    Err(_) => Err(e),
                }
            }
            other => other,
        }
    }
}

impl YtDlpEngine {
    fn download_attempt(
        &self,
        req: &DownloadRequest,
        progress: &dyn Fn(Progress),
        stop: &StopSignal,
        use_auth: bool,
    ) -> Result<DownloadOutcome, EngineError> {
        std::fs::create_dir_all(&req.temp_dir).map_err(|e| {
            EngineError::new(
                ErrorKind::SavePath,
                trf(
                    "core.temp_folder_create_failed",
                    &[
                        ("path", req.temp_dir.display().to_string()),
                        ("error", e.to_string()),
                    ],
                ),
            )
        })?;
        let plan = build_format_selector(&req.format, req.auto);
        let output_template = req
            .temp_dir
            .join("%(id)s.%(ext)s")
            .to_string_lossy()
            .into_owned();
        let retries = req.retries.to_string();
        let fragments = req.fragment_parallel.max(1).to_string();

        let mut args: Vec<String> = vec![
            "--newline".into(),
            "--progress".into(),
            "--progress-template".into(),
            "download:PROGRESS:%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s|%(progress.status)s".into(),
            "--no-playlist".into(),
            "--continue".into(),
            "--retries".into(),
            retries.clone(),
            "--fragment-retries".into(),
            retries,
            "-N".into(),
            fragments,
            "-f".into(),
            plan.selector.clone(),
            "-o".into(),
            output_template,
            "--write-info-json".into(),
            "--no-warnings".into(),
        ];
        if let Some(merge) = &plan.merge_output_format {
            args.push("--merge-output-format".into());
            args.push(merge.clone());
        }
        if let Some(extract) = &plan.extract_audio_format {
            args.push("-x".into());
            args.push("--audio-format".into());
            args.push(extract.clone());
            args.push("--audio-quality".into());
            args.push("0".into());
        }
        if let Some(ffmpeg) = &req.ffmpeg_path {
            args.push("--ffmpeg-location".into());
            args.push(ffmpeg.to_string_lossy().into_owned());
        }
        if req.download_subtitles || req.download_thumbnail {
            // Sidecar (subtitle/thumbnail) failures must not fail the main
            // download; a missing main file is still detected afterwards.
            args.push("--ignore-errors".into());
        }
        if req.download_subtitles {
            args.push("--write-subs".into());
            args.push("--write-auto-subs".into());
            let langs = if req.subtitle_langs.trim().is_empty() {
                "ja,en".to_string()
            } else {
                req.subtitle_langs.clone()
            };
            args.push("--sub-langs".into());
            args.push(langs);
        }
        if req.download_thumbnail {
            args.push("--write-thumbnail".into());
        }
        if req.embed_metadata {
            args.push("--embed-metadata".into());
        }
        if req.live_from_start {
            args.push("--live-from-start".into());
        }
        if use_auth {
            args.extend(self.auth_args()?);
        }
        args.push(req.url.clone());

        let mut child: Child = self
            .base_command()
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| spawn_error(&self.exe_path, e))?;

        let stderr_tail = Arc::new(Mutex::new(Vec::<String>::new()));
        let stderr_thread = child.stderr.take().map(|stderr| {
            let tail = Arc::clone(&stderr_tail);
            std::thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    {
                        if let Ok(mut buf) = tail.lock() {
                            buf.push(line);
                            if buf.len() > 200 {
                                buf.remove(0);
                            }
                        }
                    }
                }
            })
        });
        let stdout_lines = Arc::new(Mutex::new(Vec::<String>::new()));
        let stdout_thread = child.stdout.take().map(|stdout| {
            let lines = Arc::clone(&stdout_lines);
            std::thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(Result::ok) {
                    {
                        if let Ok(mut buf) = lines.lock() {
                            // The poller drains processed lines and caps
                            // the buffer; see the forwarding loop below.
                            buf.push(line);
                        }
                    }
                }
            })
        });

        let mut seen_lines = 0usize;
        let status = loop {
            // Forward any new progress lines.
            if let Ok(buf) = stdout_lines.lock() {
                for line in buf.iter().skip(seen_lines) {
                    if let Some(p) = parse_progress_line(line.trim()) {
                        progress(p);
                    } else if line.contains("[Merger]") || line.contains("[ExtractAudio]") {
                        progress(Progress {
                            percent: 100.0,
                            speed_text: String::new(),
                            eta_text: String::new(),
                            stage_text: tr("core.stage_merging"),
                        });
                    }
                }
                seen_lines = buf.len();
            }
            // Cap retained stdout: progress lines arrive constantly during
            // a download and only the tail is needed for error reporting.
            if let Ok(mut buf) = stdout_lines.lock() {
                if buf.len() > 400 {
                    let drop = buf.len() - 200;
                    buf.drain(..drop);
                    seen_lines = seen_lines.saturating_sub(drop);
                }
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => {
                    if stop.is_stopped() {
                        let _ = child.kill();
                        let status = child.wait().map_err(|e| {
                            EngineError::new(
                                ErrorKind::Unknown,
                                trf("core.engine_wait_failed", &[("error", e.to_string())]),
                            )
                        })?;
                        if let Some(t) = stderr_thread {
                            let _ = t.join();
                        }
                        if let Some(t) = stdout_thread {
                            let _ = t.join();
                        }
                        let message = match stop.reason() {
                            Some(StopReason::Pause) => tr("core.paused"),
                            _ => tr("core.cancelled"),
                        };
                        let _ = status;
                        return Err(EngineError::new(ErrorKind::Cancelled, message));
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => {
                    return Err(EngineError::new(
                        ErrorKind::Unknown,
                        trf("core.engine_status_failed", &[("error", e.to_string())]),
                    ));
                }
            }
        };
        if let Some(t) = stderr_thread {
            let _ = t.join();
        }
        if let Some(t) = stdout_thread {
            let _ = t.join();
        }

        if !status.success() {
            let stderr = stderr_tail
                .lock()
                .map(|buf| buf.join("\n"))
                .unwrap_or_default();
            // Some yt-dlp errors are printed to stdout.
            let stdout = stdout_lines
                .lock()
                .map(|buf| buf.join("\n"))
                .unwrap_or_default();
            let combined = if stderr.trim().is_empty() {
                stdout
            } else {
                format!("{}\n{}", stderr, stdout)
            };
            return Err(engine_failure(&combined));
        }

        // Collect results from the temp dir.
        let mut main_candidates: Vec<PathBuf> = Vec::new();
        let mut sidecars: Vec<PathBuf> = Vec::new();
        let mut info: Option<VideoInfo> = None;
        let entries = std::fs::read_dir(&req.temp_dir).map_err(|e| {
            EngineError::new(
                ErrorKind::SavePath,
                trf(
                    "core.temp_folder_read_failed",
                    &[
                        ("path", req.temp_dir.display().to_string()),
                        ("error", e.to_string()),
                    ],
                ),
            )
        })?;
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if name.ends_with(".part") || name.ends_with(".ytdl") || name.ends_with(".tmp") {
                continue;
            }
            if name.ends_with(".info.json") {
                if let Ok(text) = std::fs::read_to_string(&path) {
                    if let Ok(value) = serde_json::from_str::<Value>(&text) {
                        info = Some(parse_video_info(&value));
                    }
                }
                let _ = std::fs::remove_file(&path);
                continue;
            }
            let ext = file_ext_lower(&path);
            if SUBTITLE_EXTS.contains(&ext.as_str())
                || (req.download_thumbnail && IMAGE_EXTS.contains(&ext.as_str()))
            {
                sidecars.push(path);
            } else {
                main_candidates.push(path);
            }
        }
        // The main file is the largest media file in the temp dir.
        main_candidates.sort_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0));
        let main_file = main_candidates.pop().ok_or_else(|| {
            EngineError::new(ErrorKind::Unknown, tr("core.downloaded_file_not_found"))
        })?;
        // Any leftover media files (should not happen) become sidecars so
        // nothing is silently lost.
        sidecars.extend(main_candidates);
        progress(Progress {
            percent: 100.0,
            speed_text: String::new(),
            eta_text: String::new(),
            stage_text: tr("core.stage_completed"),
        });
        Ok(DownloadOutcome {
            main_file,
            sidecars,
            info,
        })
    }
}
