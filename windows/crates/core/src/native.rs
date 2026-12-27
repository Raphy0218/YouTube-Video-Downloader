//! Native-messaging request/response types, strict validation, the
//! inbox/response file transport, and request handling against AppState.
//!
//! The extension can never specify commands, file paths or engine options;
//! only an operation and a YouTube URL are accepted.

use crate::format::{channel_folder_name, playlist_folder_name};
use crate::i18n::{tr, trf};
use crate::store::{atomic_write_json, cap_processed, AppPaths};
use crate::types::{
    now_rfc3339, ChannelEntry, ChannelRegistration, CollectionInfo, Job, JobSource,
    RegistrationKind, Settings, APP_VERSION,
};
use crate::url::{
    extract_playlist_id, extract_video_id, is_valid_channel_id, is_valid_playlist_id,
    is_valid_video_id, normalize_registration_url_key, validate_youtube_url_https, watch_url,
    UrlKind,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::PathBuf;

pub const OP_DOWNLOAD_VIDEO: &str = "DOWNLOAD_VIDEO";
pub const OP_DOWNLOAD_CHANNEL: &str = "DOWNLOAD_CHANNEL";
pub const OP_REGISTER_CHANNEL: &str = "REGISTER_CHANNEL";
pub const OP_DOWNLOAD_PLAYLIST: &str = "DOWNLOAD_PLAYLIST";
pub const OP_REGISTER_PLAYLIST: &str = "REGISTER_PLAYLIST";
pub const OP_GET_APP_STATUS: &str = "GET_APP_STATUS";
pub const OP_GET_JOB_STATUS: &str = "GET_JOB_STATUS";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NativeRequest {
    pub request_id: String,
    pub operation: String,
    pub url: Option<String>,
    pub video_id: Option<String>,
    pub channel_id: Option<String>,
    pub playlist_id: Option<String>,
    pub job_id: Option<String>,
    pub source_browser: Option<String>,
    pub preset_id: Option<String>,
    pub timestamp: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NativeResponse {
    pub request_id: String,
    pub status: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job_id: Option<String>,
    pub app_running: bool,
    pub app_version: String,
    pub queue_active: usize,
    pub queue_total: usize,
}

impl Default for NativeResponse {
    fn default() -> Self {
        Self {
            request_id: String::new(),
            status: "error".to_string(),
            message: String::new(),
            job_id: None,
            app_running: false,
            app_version: APP_VERSION.to_string(),
            queue_active: 0,
            queue_total: 0,
        }
    }
}

impl NativeResponse {
    pub fn new(request_id: &str, status: &str, message: impl Into<String>) -> Self {
        Self {
            request_id: request_id.to_string(),
            status: status.to_string(),
            message: message.into(),
            ..NativeResponse::default()
        }
    }
    pub fn error(request_id: &str, message: impl Into<String>) -> Self {
        Self::new(request_id, "error", message)
    }
}

fn valid_id_chars(s: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&s.len())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Strict validation of a native-messaging request.
pub fn validate_request(req: &NativeRequest) -> Result<(), String> {
    if !valid_id_chars(&req.request_id, 8, 128) {
        return Err(tr("core.native_bad_request_id"));
    }
    let known_ops = [
        OP_DOWNLOAD_VIDEO,
        OP_DOWNLOAD_CHANNEL,
        OP_REGISTER_CHANNEL,
        OP_DOWNLOAD_PLAYLIST,
        OP_REGISTER_PLAYLIST,
        OP_GET_APP_STATUS,
        OP_GET_JOB_STATUS,
    ];
    if !known_ops.contains(&req.operation.as_str()) {
        return Err(trf(
            "core.native_unsupported_operation",
            &[("operation", req.operation.clone())],
        ));
    }
    if let Some(browser) = &req.source_browser {
        if browser != "chrome" && browser != "firefox" {
            return Err(tr("core.native_bad_source_browser"));
        }
    }
    if let Some(video_id) = &req.video_id {
        if !is_valid_video_id(video_id) {
            return Err(tr("core.native_bad_video_id"));
        }
    }
    if let Some(channel_id) = &req.channel_id {
        if !is_valid_channel_id(channel_id) {
            return Err(tr("core.native_bad_channel_id"));
        }
    }
    if let Some(playlist_id) = &req.playlist_id {
        if !is_valid_playlist_id(playlist_id) {
            return Err(tr("core.native_bad_playlist_id"));
        }
    }
    if let Some(job_id) = &req.job_id {
        if !valid_id_chars(job_id, 1, 128) {
            return Err(tr("core.native_bad_job_id"));
        }
    }
    if let Some(preset) = &req.preset_id {
        if preset.len() > 64 {
            return Err(tr("core.native_preset_id_too_long"));
        }
    }
    if let Some(ts) = req.timestamp {
        if ts < 0 {
            return Err(tr("core.native_bad_timestamp"));
        }
    }

    let url = req
        .url
        .as_deref()
        .map(|u| u.trim())
        .filter(|u| !u.is_empty());
    match req.operation.as_str() {
        OP_DOWNLOAD_VIDEO => {
            let url = url.ok_or_else(|| tr("core.native_video_url_required"))?;
            match validate_youtube_url_https(url)? {
                UrlKind::Video { id } => {
                    if let Some(vid) = &req.video_id {
                        if vid != &id {
                            return Err(tr("core.native_url_video_id_mismatch"));
                        }
                    }
                    Ok(())
                }
                _ => Err(tr("core.native_not_video_url")),
            }
        }
        OP_DOWNLOAD_CHANNEL | OP_REGISTER_CHANNEL => {
            let url = url.ok_or_else(|| tr("core.native_channel_url_required"))?;
            match validate_youtube_url_https(url)? {
                UrlKind::Channel => Ok(()),
                _ => Err(tr("core.native_not_channel_url")),
            }
        }
        OP_DOWNLOAD_PLAYLIST | OP_REGISTER_PLAYLIST => {
            let url = url.ok_or_else(|| tr("core.native_playlist_url_required"))?;
            match validate_youtube_url_https(url)? {
                UrlKind::Playlist { id } => {
                    if let Some(pid) = &req.playlist_id {
                        if pid != &id {
                            return Err(tr("core.native_url_playlist_id_mismatch"));
                        }
                    }
                    Ok(())
                }
                _ => Err(tr("core.native_not_playlist_url")),
            }
        }
        OP_GET_JOB_STATUS => {
            if let Some(url) = url {
                validate_youtube_url_https(url)?;
            }
            Ok(())
        }
        _ => {
            // GET_APP_STATUS: url optional, but must be YouTube if present.
            if let Some(url) = url {
                validate_youtube_url_https(url)?;
            }
            Ok(())
        }
    }
}

fn inbox_file(paths: &AppPaths, request_id: &str) -> Option<PathBuf> {
    if valid_id_chars(request_id, 1, 128) {
        Some(paths.inbox_dir.join(format!("{}.json", request_id)))
    } else {
        None
    }
}

fn response_file(paths: &AppPaths, request_id: &str) -> Option<PathBuf> {
    if valid_id_chars(request_id, 1, 128) {
        Some(paths.responses_dir.join(format!("{}.json", request_id)))
    } else {
        None
    }
}

pub fn write_inbox(paths: &AppPaths, req: &NativeRequest) -> Result<(), String> {
    let path =
        inbox_file(paths, &req.request_id).ok_or_else(|| tr("core.native_bad_request_id"))?;
    atomic_write_json(&path, req)
}

/// Read all pending inbox requests (sorted by file name). Corrupt files are
/// skipped so one bad file cannot block the queue.
pub fn read_inbox(paths: &AppPaths) -> Vec<NativeRequest> {
    let mut files: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&paths.inbox_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().map(|e| e == "json").unwrap_or(false) {
                files.push(path);
            }
        }
    }
    files.sort();
    let mut requests = Vec::new();
    for file in files {
        if let Ok(text) = std::fs::read_to_string(&file) {
            if let Ok(req) = serde_json::from_str::<NativeRequest>(&text) {
                requests.push(req);
            }
        }
    }
    requests
}

pub fn remove_inbox(paths: &AppPaths, request_id: &str) -> Result<(), String> {
    if let Some(path) = inbox_file(paths, request_id) {
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(trf(
                "core.native_inbox_delete_failed",
                &[("error", e.to_string())],
            )),
        }
    } else {
        Ok(())
    }
}

pub fn write_response(paths: &AppPaths, response: &NativeResponse) -> Result<(), String> {
    let path = response_file(paths, &response.request_id)
        .ok_or_else(|| tr("core.native_bad_request_id"))?;
    atomic_write_json(&path, response)
}

pub fn read_response(paths: &AppPaths, request_id: &str) -> Option<NativeResponse> {
    let path = response_file(paths, request_id)?;
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn remove_response(paths: &AppPaths, request_id: &str) {
    if let Some(path) = response_file(paths, request_id) {
        let _ = std::fs::remove_file(path);
    }
}

/// Application state the native-request handler operates on.
#[derive(Debug, Clone, Default)]
pub struct AppState {
    pub settings: Settings,
    pub queue: Vec<Job>,
    pub channels: Vec<ChannelRegistration>,
    pub archive: HashSet<String>,
    pub processed: Vec<String>,
}

impl AppState {
    pub fn queue_active(&self) -> usize {
        self.queue.iter().filter(|j| j.status.is_active()).count()
    }
}

#[derive(Debug, Clone)]
pub struct ChannelExpansion {
    pub url: String,
    pub registration_id: Option<String>,
    pub source: JobSource,
}

#[derive(Debug, Clone)]
pub struct NativeHandling {
    pub response: NativeResponse,
    pub expand_channel: Option<ChannelExpansion>,
}

fn fill_counts(response: &mut NativeResponse, state: &AppState) {
    response.app_running = true;
    response.app_version = APP_VERSION.to_string();
    response.queue_active = state.queue_active();
    response.queue_total = state.queue.len();
}

/// Handle one validated native request against the app state.
/// Channel downloads/registrations return a `ChannelExpansion` for the
/// caller to enumerate in the background (then call `expand_channel_jobs`).
pub fn handle_native_request(req: &NativeRequest, state: &mut AppState) -> NativeHandling {
    if state.processed.iter().any(|id| id == &req.request_id) {
        let mut response = NativeResponse::new(
            &req.request_id,
            "duplicate",
            tr("core.native_already_processed"),
        );
        fill_counts(&mut response, state);
        return NativeHandling {
            response,
            expand_channel: None,
        };
    }
    if let Err(e) = validate_request(req) {
        // Mark as processed so a bad request is not retried forever.
        state.processed.push(req.request_id.clone());
        cap_processed(&mut state.processed);
        let mut response = NativeResponse::error(&req.request_id, e);
        fill_counts(&mut response, state);
        return NativeHandling {
            response,
            expand_channel: None,
        };
    }
    state.processed.push(req.request_id.clone());
    cap_processed(&mut state.processed);

    let mut expand_channel = None;
    let mut response = match req.operation.as_str() {
        OP_DOWNLOAD_VIDEO => {
            let url = req.url.clone().unwrap_or_default();
            let video_id = req.video_id.clone().or_else(|| extract_video_id(&url));
            let duplicate = match &video_id {
                Some(id) => {
                    state.archive.contains(id)
                        || state.queue.iter().any(|j| {
                            j.status.is_active() && j.video_id.as_deref() == Some(id.as_str())
                        })
                }
                None => false,
            };
            if duplicate {
                NativeResponse::new(
                    &req.request_id,
                    "duplicate",
                    tr("core.native_already_queued"),
                )
            } else {
                let job = Job::new_video(
                    url,
                    state.settings.effective_format(),
                    &state.settings,
                    JobSource::Browser,
                );
                let job_id = job.id.clone();
                state.queue.push(job);
                let mut r = NativeResponse::new(
                    &req.request_id,
                    "queued",
                    tr("core.native_added_to_queue"),
                );
                r.job_id = Some(job_id);
                r
            }
        }
        OP_DOWNLOAD_CHANNEL | OP_DOWNLOAD_PLAYLIST => {
            let url = req.url.clone().unwrap_or_default();
            let playlist = req.operation == OP_DOWNLOAD_PLAYLIST;
            expand_channel = Some(ChannelExpansion {
                url,
                registration_id: None,
                source: JobSource::Browser,
            });
            NativeResponse::new(
                &req.request_id,
                "queued",
                if playlist {
                    tr("core.native_playlist_expanding")
                } else {
                    tr("core.native_channel_expanding")
                },
            )
        }
        OP_REGISTER_CHANNEL | OP_REGISTER_PLAYLIST => {
            let url = req.url.clone().unwrap_or_default();
            let key = normalize_registration_url_key(&url);
            let now = chrono::Utc::now();
            let existing = state.channels.iter_mut().find(|c| {
                normalize_registration_url_key(&c.url) == key
                    || crate::url::same_channel_registration(&c.url, c.channel_id.as_deref(), &url)
                    || (req.channel_id.is_some()
                        && c.channel_id.is_some()
                        && c.channel_id == req.channel_id)
                    || (req.playlist_id.is_some()
                        && c.playlist_id.is_some()
                        && c.playlist_id == req.playlist_id)
            });
            let registration_id = match existing {
                Some(reg) => {
                    reg.enabled = true;
                    reg.last_checked_at = Some(now_rfc3339());
                    reg.next_check_at = Some(
                        crate::scheduler::next_check_time(reg.interval_hours, now)
                            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
                    );
                    reg.id.clone()
                }
                None => {
                    let mut reg = ChannelRegistration::new(url.clone(), &state.settings);
                    if let Some(cid) = &req.channel_id {
                        reg.channel_id = Some(cid.clone());
                    }
                    if reg.playlist_id.is_none() {
                        reg.playlist_id = req
                            .playlist_id
                            .clone()
                            .or_else(|| extract_playlist_id(&url));
                    }
                    reg.last_checked_at = Some(now_rfc3339());
                    reg.next_check_at = Some(
                        crate::scheduler::next_check_time(reg.interval_hours, now)
                            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
                    );
                    let id = reg.id.clone();
                    state.channels.push(reg);
                    id
                }
            };
            expand_channel = Some(ChannelExpansion {
                url,
                registration_id: Some(registration_id),
                source: JobSource::Periodic,
            });
            NativeResponse::new(
                &req.request_id,
                "started",
                tr("core.native_periodic_registered"),
            )
        }
        OP_GET_JOB_STATUS => {
            let found = state.queue.iter().find(|j| {
                (req.job_id.is_some() && Some(&j.id) == req.job_id.as_ref())
                    || (req.video_id.is_some() && j.video_id == req.video_id)
                    || (req.url.is_some()
                        && extract_video_id(req.url.as_deref().unwrap_or(""))
                            .map(|id| j.video_id.as_deref() == Some(id.as_str()))
                            .unwrap_or(false))
            });
            match found {
                Some(job) => {
                    let mut r = NativeResponse::new(
                        &req.request_id,
                        "ok",
                        trf("core.native_job_status", &[("status", job.status.label())]),
                    );
                    r.job_id = Some(job.id.clone());
                    r
                }
                None => NativeResponse::error(&req.request_id, tr("core.native_job_not_found")),
            }
        }
        _ => NativeResponse::new(&req.request_id, "ok", tr("core.native_app_running")),
    };
    fill_counts(&mut response, state);
    NativeHandling {
        response,
        expand_channel,
    }
}

/// Enqueue channel entries that are neither archived nor already active in
/// the queue. Returns how many jobs were added.
pub fn expand_channel_jobs(
    entries: &[ChannelEntry],
    state: &mut AppState,
    source: JobSource,
    registration_id: Option<&str>,
) -> usize {
    let registration =
        registration_id.and_then(|id| state.channels.iter().find(|c| c.id == id).cloned());
    let collection = CollectionInfo {
        kind: registration
            .as_ref()
            .map(|r| r.kind)
            .unwrap_or(RegistrationKind::Channel),
        id: registration
            .as_ref()
            .and_then(|r| r.playlist_id.clone().or_else(|| r.channel_id.clone()))
            .unwrap_or_default(),
        title: registration
            .as_ref()
            .map(|r| r.name.clone())
            .unwrap_or_default(),
        channel: String::new(),
        channel_handle: String::new(),
        entries: entries.to_vec(),
    };
    expand_collection_jobs(&collection, state, source, registration_id)
}

/// Enqueue collection (channel/playlist) entries, assigning each job its
/// grouping folder: channel folder (handle or channel name per settings)
/// or playlist folder (playlist title).
pub fn expand_collection_jobs(
    collection: &CollectionInfo,
    state: &mut AppState,
    source: JobSource,
    registration_id: Option<&str>,
) -> usize {
    let registration =
        registration_id.and_then(|id| state.channels.iter().find(|c| c.id == id).cloned());
    // Fill in a playlist registration's display name once known.
    if let Some(id) = registration_id {
        if let Some(reg) = state.channels.iter_mut().find(|c| c.id == id) {
            if !collection.title.trim().is_empty()
                && (reg.name.trim().is_empty() || reg.name == reg.url)
            {
                reg.name = collection.title.clone();
            }
            if reg.playlist_id.is_none() && collection.kind == RegistrationKind::Playlist {
                reg.playlist_id = Some(collection.id.clone());
            }
            // Remember the fetched channel id so a later UC...-form
            // registration dedupes against this handle-form one.
            if collection.kind == RegistrationKind::Channel
                && crate::url::is_bare_channel_id(&collection.id)
            {
                reg.channel_id = Some(collection.id.clone());
            }
        }
    }
    let group_folder = match collection.kind {
        RegistrationKind::Playlist => {
            let title = if !collection.title.trim().is_empty() {
                collection.title.clone()
            } else {
                registration
                    .as_ref()
                    .map(|r| r.name.clone())
                    .unwrap_or_default()
            };
            playlist_folder_name(&title, &collection.id)
        }
        RegistrationKind::Channel => {
            let name = if !collection.channel.trim().is_empty() {
                collection.channel.clone()
            } else if !collection.title.trim().is_empty() {
                // Channel listing title is like "Channel Name - Videos".
                collection
                    .title
                    .rsplit_once(" - ")
                    .map(|(n, _)| n.to_string())
                    .unwrap_or_else(|| collection.title.clone())
            } else {
                registration
                    .as_ref()
                    .map(|r| r.name.clone())
                    .unwrap_or_default()
            };
            channel_folder_name(
                state.settings.folder_name_mode,
                &name,
                &collection.channel_handle,
                &collection.id,
            )
        }
    };
    let mut added = 0usize;
    let mut seen: HashSet<String> = HashSet::new();
    for entry in &collection.entries {
        let video_id = if !entry.video_id.is_empty() {
            entry.video_id.clone()
        } else {
            match extract_video_id(&entry.url) {
                Some(id) => id,
                None => continue,
            }
        };
        if !seen.insert(video_id.clone()) {
            continue;
        }
        // Upcoming premieres/lives cannot be downloaded yet; periodic
        // checks will pick them up once they start or finish.
        if entry.live_status == "is_upcoming" {
            continue;
        }
        if state.archive.contains(&video_id) {
            continue;
        }
        if state
            .queue
            .iter()
            .any(|j| j.status.is_active() && j.video_id.as_deref() == Some(video_id.as_str()))
        {
            continue;
        }
        let url = if extract_video_id(&entry.url).is_some() {
            entry.url.clone()
        } else {
            watch_url(&video_id)
        };
        let format = registration
            .as_ref()
            .map(|r| r.format.clone())
            .unwrap_or_else(|| state.settings.effective_format());
        let mut job = Job::new_video(url, format, &state.settings, source);
        job.video_id = Some(video_id);
        job.title = entry.title.clone();
        job.channel = if !entry.channel.is_empty() {
            entry.channel.clone()
        } else {
            collection.channel.clone()
        };
        job.channel_handle = if !entry.channel_handle.is_empty() {
            entry.channel_handle.clone()
        } else {
            collection.channel_handle.clone()
        };
        job.group_folder = Some(group_folder.clone());
        if let Some(reg) = &registration {
            if job.channel.is_empty() && reg.kind == RegistrationKind::Channel {
                job.channel = reg.name.clone();
            }
            if !reg.save_dir.trim().is_empty() {
                job.save_dir = reg.save_dir.clone();
            }
        }
        state.queue.push(job);
        added += 1;
    }
    if added > 0 {
        if let Some(id) = registration_id {
            if let Some(reg) = state.channels.iter_mut().find(|c| c.id == id) {
                reg.last_downloaded_at = Some(now_rfc3339());
            }
        }
    }
    added
}
