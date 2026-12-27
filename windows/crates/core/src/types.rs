//! Core data types shared by the GUI, CLI and native host.

use crate::i18n::{tr, LanguageSetting, Translations};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

pub const APP_VERSION: &str = "1.3.0";
pub const HOST_NAME: &str = "com.rafy.youtube_video_downloader";
pub const CHROME_EXTENSION_ID: &str = "hkjaellboaemdohlfoiefimopbmgemnf";
pub const FIREFOX_EXTENSION_ID: &str = "youtube-video-downloader@rafy.local";

pub fn now_rfc3339() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

static ID_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Generate a reasonably unique id (timestamp + counter + time-derived hex).
pub fn generate_id(prefix: &str) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let counter = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    let mix = now.as_nanos().wrapping_mul(0x9e3779b97f4a7c15)
        ^ ((std::process::id() as u128) << 32)
        ^ (counter as u128);
    format!(
        "{}-{}-{:04x}-{:08x}",
        prefix,
        now.as_millis(),
        counter & 0xffff,
        (mix & 0xffff_ffff) as u32
    )
}

macro_rules! labeled_enum {
    ($name:ident, $default:ident, $(($variant:ident, $label:expr)),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name {
            $($variant),+
        }
        impl Default for $name {
            fn default() -> Self { Self::$default }
        }
        impl $name {
            /// Locale key for this variant's label.
            pub fn label_key(&self) -> &'static str {
                match self {
                    $(Self::$variant => $label),+
                }
            }
            /// Label in the current (global) locale.
            pub fn label(&self) -> String {
                tr(self.label_key())
            }
            /// Label in an explicit translation table.
            pub fn label_in(&self, translations: &Translations) -> String {
                translations.t(self.label_key())
            }
            pub fn all() -> &'static [Self] {
                &[$(Self::$variant),+]
            }
        }
    };
}

labeled_enum!(
    UiMode,
    Simple,
    (Simple, "enum.ui_mode.simple"),
    (Detail, "enum.ui_mode.detail")
);
labeled_enum!(
    ThemeChoice,
    Dark,
    (Dark, "enum.theme.dark"),
    (Light, "enum.theme.light")
);
labeled_enum!(
    MediaKind,
    Video,
    (Video, "enum.media_kind.video"),
    (Audio, "enum.media_kind.audio")
);
labeled_enum!(
    Container,
    Mp4,
    (Mp4, "enum.container.mp4"),
    (Mkv, "enum.container.mkv"),
    (Webm, "enum.container.webm"),
    (Original, "enum.container.original")
);
labeled_enum!(
    VideoCodec,
    Any,
    (Any, "enum.video_codec.any"),
    (Av1, "enum.video_codec.av1"),
    (Vp9, "enum.video_codec.vp9"),
    (H264, "enum.video_codec.h264"),
    (Hevc, "enum.video_codec.hevc")
);
labeled_enum!(
    AudioCodec,
    Any,
    (Any, "enum.audio_codec.any"),
    (Opus, "enum.audio_codec.opus"),
    (Aac, "enum.audio_codec.aac"),
    (Flac, "enum.audio_codec.flac"),
    (Vorbis, "enum.audio_codec.vorbis")
);
labeled_enum!(
    HdrPreference,
    Any,
    (Any, "enum.hdr.any"),
    (Prefer, "enum.hdr.prefer"),
    (Only, "enum.hdr.only"),
    (SdrOnly, "enum.hdr.sdr_only")
);
labeled_enum!(
    AudioQuality,
    Best,
    (Best, "enum.audio_quality.best"),
    (High, "enum.audio_quality.high"),
    (Medium, "enum.audio_quality.medium"),
    (Low, "enum.audio_quality.low")
);
labeled_enum!(
    FolderStructure,
    Flat,
    (Flat, "enum.folder.flat"),
    (ByChannel, "enum.folder.by_channel"),
    (ByChannelYear, "enum.folder.by_channel_year")
);
labeled_enum!(
    AuthMode,
    None,
    (None, "enum.auth_mode.none"),
    (CookiesFile, "enum.auth_mode.cookies_file"),
    (Browser, "enum.auth_mode.browser")
);
labeled_enum!(
    CookieBrowser,
    Chrome,
    (Chrome, "enum.cookie_browser.chrome"),
    (Firefox, "enum.cookie_browser.firefox"),
    (Edge, "enum.cookie_browser.edge"),
    (Brave, "enum.cookie_browser.brave"),
    (Chromium, "enum.cookie_browser.chromium"),
    (Opera, "enum.cookie_browser.opera"),
    (Vivaldi, "enum.cookie_browser.vivaldi"),
    (Whale, "enum.cookie_browser.whale")
);
labeled_enum!(
    FolderNameMode,
    ChannelName,
    (ChannelName, "enum.folder_name.channel_name"),
    (Handle, "enum.folder_name.handle")
);
labeled_enum!(
    RegistrationKind,
    Channel,
    (Channel, "enum.registration_kind.channel"),
    (Playlist, "enum.registration_kind.playlist")
);
labeled_enum!(
    ExistingPolicy,
    Skip,
    (Skip, "enum.existing.skip"),
    (Overwrite, "enum.existing.overwrite"),
    (Rename, "enum.existing.rename")
);
labeled_enum!(
    EngineChannel,
    Stable,
    (Stable, "enum.engine_channel.stable"),
    (Experimental, "enum.engine_channel.experimental")
);
labeled_enum!(
    JobStatus,
    Queued,
    (Queued, "enum.job_status.queued"),
    (Running, "enum.job_status.running"),
    (Paused, "enum.job_status.paused"),
    (Completed, "enum.job_status.completed"),
    (Failed, "enum.job_status.failed"),
    (Cancelled, "enum.job_status.cancelled"),
    (Skipped, "enum.job_status.skipped"),
    (Duplicate, "enum.job_status.duplicate")
);
labeled_enum!(
    JobSource,
    Manual,
    (Manual, "enum.job_source.manual"),
    (Browser, "enum.job_source.browser"),
    (Channel, "enum.job_source.channel"),
    (Periodic, "enum.job_source.periodic"),
    (Cli, "enum.job_source.cli")
);
labeled_enum!(
    ErrorKind,
    Unknown,
    (Network, "enum.error_kind.network"),
    (Server, "enum.error_kind.server"),
    (NoFormat, "enum.error_kind.no_format"),
    (EngineIncompatible, "enum.error_kind.engine_incompatible"),
    (Auth, "enum.error_kind.auth"),
    (SavePath, "enum.error_kind.save_path"),
    (DiskFull, "enum.error_kind.disk_full"),
    (Dependency, "enum.error_kind.dependency"),
    (Cancelled, "enum.error_kind.cancelled"),
    (Unknown, "enum.error_kind.unknown")
);

impl CookieBrowser {
    /// Name accepted by yt-dlp `--cookies-from-browser`.
    pub fn yt_dlp_name(&self) -> &'static str {
        match self {
            CookieBrowser::Chrome => "chrome",
            CookieBrowser::Firefox => "firefox",
            CookieBrowser::Edge => "edge",
            CookieBrowser::Brave => "brave",
            CookieBrowser::Chromium => "chromium",
            CookieBrowser::Opera => "opera",
            CookieBrowser::Vivaldi => "vivaldi",
            CookieBrowser::Whale => "whale",
        }
    }
    pub fn from_yt_dlp_name(name: &str) -> Option<Self> {
        Self::all()
            .iter()
            .copied()
            .find(|b| b.yt_dlp_name() == name.trim().to_ascii_lowercase())
    }
}

impl Container {
    pub fn extension(&self) -> Option<&'static str> {
        match self {
            Container::Mp4 => Some("mp4"),
            Container::Mkv => Some("mkv"),
            Container::Webm => Some("webm"),
            Container::Original => None,
        }
    }
}

impl VideoCodec {
    /// yt-dlp `vcodec` filter prefix for this codec.
    pub fn filter_prefix(&self) -> Option<&'static str> {
        match self {
            VideoCodec::Any => None,
            VideoCodec::Av1 => Some("av01"),
            // YouTube reports VP9 as both "vp9" and "vp09.xx"; "vp" catches both.
            VideoCodec::Vp9 => Some("vp"),
            VideoCodec::H264 => Some("avc1"),
            VideoCodec::Hevc => Some("hev"),
        }
    }
}

impl AudioCodec {
    /// yt-dlp `acodec` filter prefix for this codec.
    pub fn filter_prefix(&self) -> Option<&'static str> {
        match self {
            AudioCodec::Any => None,
            AudioCodec::Opus => Some("opus"),
            AudioCodec::Aac => Some("mp4a"),
            AudioCodec::Flac => Some("flac"),
            AudioCodec::Vorbis => Some("vorbis"),
        }
    }
    /// Extension used when extracting audio to this codec.
    pub fn extract_format(&self) -> Option<&'static str> {
        match self {
            AudioCodec::Any => None,
            AudioCodec::Opus => Some("opus"),
            AudioCodec::Aac => Some("m4a"),
            AudioCodec::Flac => Some("flac"),
            AudioCodec::Vorbis => Some("vorbis"),
        }
    }
}

impl AudioQuality {
    /// Average-bitrate cap in kbps, if any.
    pub fn abr_cap(&self) -> Option<u32> {
        match self {
            AudioQuality::Best => None,
            AudioQuality::High => Some(192),
            AudioQuality::Medium => Some(128),
            AudioQuality::Low => Some(64),
        }
    }
}

impl JobStatus {
    pub fn is_active(&self) -> bool {
        matches!(
            self,
            JobStatus::Queued | JobStatus::Running | JobStatus::Paused
        )
    }
    pub fn is_finished(&self) -> bool {
        !self.is_active()
    }
}

impl ErrorKind {
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            ErrorKind::Network | ErrorKind::Server | ErrorKind::Unknown
        )
    }
}

/// Classify engine (yt-dlp) stderr text into a spec error category.
pub fn classify_engine_error(stderr: &str) -> ErrorKind {
    let s = stderr.to_lowercase();
    let has = |pats: &[&str]| pats.iter().any(|p| s.contains(p));
    if has(&[
        "cancelled",
        "canceled",
        "interrupted by user",
        "keyboardinterrupt",
        "一時停止",
        "キャンセルされました",
    ]) {
        return ErrorKind::Cancelled;
    }
    if has(&[
        "no space left",
        "disk full",
        "not enough space",
        "空き容量",
        "容量不足",
    ]) {
        return ErrorKind::DiskFull;
    }
    if has(&[
        "ffmpeg is not installed",
        "ffmpeg not found",
        "ffprobe not found",
        "ffmpeg: command not found",
        "postprocessing: ffmpeg",
        "you have requested merging of multiple formats but ffmpeg is not installed",
    ]) {
        return ErrorKind::Dependency;
    }
    if has(&[
        "permission denied",
        "read-only file system",
        "unable to open for writing",
        "invalid argument: '",
        "the system cannot find the path",
        "filename too long",
        "file name too long",
        "保存先",
    ]) {
        return ErrorKind::SavePath;
    }
    if has(&[
        "sign in to confirm",
        "login required",
        "please sign in",
        "private video",
        "this video is private",
        "members-only",
        "members only",
        "join this channel",
        "confirm your age",
        "age-restricted",
        "age restricted",
        "this video may be inappropriate",
        "account terminated",
        "認証",
    ]) {
        return ErrorKind::Auth;
    }
    if has(&[
        "requested format is not available",
        "requested format not available",
        "no video formats found",
        "format is not available",
        "no formats found",
    ]) {
        return ErrorKind::NoFormat;
    }
    if has(&[
        "unsupported url",
        "unable to extract",
        "signature extraction failed",
        "nsig extraction failed",
        "please update yt-dlp",
        "please update youtube-dl",
        "failed to extract any player response",
        "player response",
        "extractor error",
        "incompatible",
    ]) {
        return ErrorKind::EngineIncompatible;
    }
    if has(&[
        "timed out",
        "timeout",
        "connection reset",
        "connection refused",
        "connection aborted",
        "network is unreachable",
        "name or service not known",
        "getaddrinfo failed",
        "temporary failure in name resolution",
        "eof occurred",
        "ssl",
        "certificate verify failed",
        "remote end closed connection",
        "urlopen error",
        "ネットワーク",
    ]) {
        return ErrorKind::Network;
    }
    if has(&[
        "http error 5",
        "http error 403",
        "http error 404",
        "http error 429",
        "too many requests",
        "video unavailable",
        "this video is no longer available",
        "this video has been removed",
        "server error",
        "service unavailable",
        "bad gateway",
    ]) {
        return ErrorKind::Server;
    }
    ErrorKind::Unknown
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FormatSettings {
    pub kind: MediaKind,
    pub container: Container,
    pub video_codec: VideoCodec,
    pub audio_codec: AudioCodec,
    pub max_height: Option<u32>,
    pub max_fps: Option<u32>,
    pub hdr: HdrPreference,
    pub audio_quality: AudioQuality,
}

impl Default for FormatSettings {
    fn default() -> Self {
        Self {
            kind: MediaKind::Video,
            container: Container::Mp4,
            video_codec: VideoCodec::Any,
            audio_codec: AudioCodec::Any,
            max_height: None,
            max_fps: None,
            hdr: HdrPreference::Any,
            audio_quality: AudioQuality::Best,
        }
    }
}

/// Short summary of a format choice, for history / queue display,
/// in the current (global) locale.
pub fn format_summary(fmt: &FormatSettings) -> String {
    format_summary_localized(fmt, &crate::i18n::global_translations())
}

/// Short summary of a format choice in an explicit translation table.
pub fn format_summary_localized(fmt: &FormatSettings, translations: &Translations) -> String {
    match fmt.kind {
        MediaKind::Audio => {
            let codec = if fmt.audio_codec == AudioCodec::Any {
                translations.t("fmt.original_audio")
            } else {
                fmt.audio_codec.label_in(translations)
            };
            translations.tf(
                "fmt.core_audio_summary",
                &[
                    ("codec", codec),
                    ("quality", fmt.audio_quality.label_in(translations)),
                ],
            )
        }
        MediaKind::Video => {
            let height = match fmt.max_height {
                Some(h) => translations.tf("fmt.height_up_to", &[("height", h.to_string())]),
                None => translations.t("fmt.best_quality"),
            };
            let mut parts = vec![
                translations.t("enum.media_kind.video"),
                fmt.container.label_in(translations),
                height,
            ];
            if fmt.video_codec != VideoCodec::Any {
                parts.push(fmt.video_codec.label_in(translations));
            }
            if fmt.audio_codec != AudioCodec::Any {
                parts.push(fmt.audio_codec.label_in(translations));
            }
            if fmt.hdr != HdrPreference::Any {
                parts.push(fmt.hdr.label_in(translations));
            }
            parts.join(" / ")
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Display language ("system" or a locale code). Missing in old
    /// settings.json files; `#[serde(default)]` on the struct makes it
    /// default to System.
    pub language: LanguageSetting,
    pub mode: UiMode,
    pub theme: ThemeChoice,
    pub format: FormatSettings,
    pub auto_setting: bool,
    pub auto_baseline: Option<FormatSettings>,
    /// Save folder as stored/shown. The initial default is the relative
    /// `downloads` (see `store::DEFAULT_SAVE_DIR`), resolved against the
    /// exe folder at runtime; a folder picked by the user is typically an
    /// absolute path and is used as-is. Empty means unset and is normalized
    /// to the default on load.
    pub save_dir: String,
    pub folder_structure: FolderStructure,
    pub filename_template: String,
    pub existing_policy: ExistingPolicy,
    pub concurrent_downloads: u32,
    pub fragment_parallel: u32,
    pub retries: u32,
    pub temp_dir: String,
    pub ffmpeg_path: String,
    pub engine_channel: EngineChannel,
    pub auto_engine_check: bool,
    pub auto_engine_update: bool,
    pub download_subtitles: bool,
    pub subtitle_langs: String,
    pub download_thumbnail: bool,
    pub embed_metadata: bool,
    pub periodic_default_interval_hours: u32,
    pub lawful_notice_acknowledged: bool,
    /// Login (cookies) settings. Added in v1.1.0; old settings files
    /// default to no login. Cookie contents are never stored here — only
    /// the chosen method and, for a cookies.txt, its file path.
    pub auth_mode: AuthMode,
    pub cookies_file_path: String,
    pub cookies_browser: CookieBrowser,
    /// Folder naming for channel/playlist grouping (v1.1.0).
    pub folder_name_mode: FolderNameMode,
    /// Also put single-video downloads into a channel folder (v1.1.0).
    pub group_single_by_channel: bool,
    /// Include the channel /shorts tab in channel bulk/periodic (v1.1.0).
    pub channel_include_shorts: bool,
    /// Include the channel /streams tab (live archives) (v1.1.0).
    pub channel_include_streams: bool,
    /// Download ongoing live streams from the start (v1.1.0).
    pub live_from_start: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: LanguageSetting::System,
            mode: UiMode::Simple,
            theme: ThemeChoice::Dark,
            format: FormatSettings::default(),
            auto_setting: false,
            auto_baseline: None,
            save_dir: crate::store::DEFAULT_SAVE_DIR.to_string(),
            folder_structure: FolderStructure::Flat,
            filename_template: "{title} [{id}]".to_string(),
            existing_policy: ExistingPolicy::Skip,
            concurrent_downloads: 2,
            fragment_parallel: 4,
            retries: 3,
            temp_dir: String::new(),
            ffmpeg_path: String::new(),
            engine_channel: EngineChannel::Stable,
            auto_engine_check: true,
            auto_engine_update: true,
            download_subtitles: false,
            subtitle_langs: "ja,en".to_string(),
            download_thumbnail: false,
            embed_metadata: true,
            periodic_default_interval_hours: 24,
            lawful_notice_acknowledged: false,
            auth_mode: AuthMode::None,
            cookies_file_path: String::new(),
            cookies_browser: CookieBrowser::Chrome,
            folder_name_mode: FolderNameMode::ChannelName,
            group_single_by_channel: false,
            channel_include_shorts: true,
            channel_include_streams: true,
            live_from_start: true,
        }
    }
}

impl Settings {
    /// Replace an unset (empty) save folder with the relative initial
    /// default. A non-empty value — relative or absolute — is a folder the
    /// user chose and is never rewritten.
    pub fn normalize_save_dir(&mut self) {
        if self.save_dir.trim().is_empty() {
            self.save_dir = crate::store::DEFAULT_SAVE_DIR.to_string();
        }
    }

    /// The format settings actually used for a new job (auto baseline wins
    /// when auto-setting is on and a baseline has been recorded).
    pub fn effective_format(&self) -> FormatSettings {
        if self.auto_setting {
            if let Some(baseline) = &self.auto_baseline {
                return baseline.clone();
            }
        }
        self.format.clone()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FormatInfo {
    pub format_id: String,
    pub ext: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub vcodec: Option<String>,
    pub acodec: Option<String>,
    pub abr: Option<f64>,
    pub tbr: Option<f64>,
    pub filesize: Option<i64>,
    pub dynamic_range: Option<String>,
    pub format_note: Option<String>,
}

impl FormatInfo {
    pub fn has_video(&self) -> bool {
        matches!(&self.vcodec, Some(v) if !v.is_empty() && v != "none")
    }
    pub fn has_audio(&self) -> bool {
        matches!(&self.acodec, Some(a) if !a.is_empty() && a != "none")
    }
    pub fn is_hdr(&self) -> bool {
        matches!(&self.dynamic_range, Some(d) if d.to_uppercase().contains("HDR"))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VideoInfo {
    pub id: String,
    pub title: String,
    pub channel: String,
    pub channel_id: String,
    /// "@handle" when the engine reports one (empty otherwise).
    pub channel_handle: String,
    pub upload_date: Option<String>,
    pub duration_secs: Option<f64>,
    pub thumbnail_url: Option<String>,
    pub view_count: Option<i64>,
    pub is_live: bool,
    /// yt-dlp live_status: is_live / was_live / is_upcoming / post_live...
    pub live_status: String,
    pub formats: Vec<FormatInfo>,
    pub subtitle_langs: Vec<String>,
}

impl VideoInfo {
    pub fn max_height(&self) -> Option<u32> {
        self.formats.iter().filter_map(|f| f.height).max()
    }
    pub fn has_hdr(&self) -> bool {
        self.formats.iter().any(|f| f.is_hdr())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChannelEntry {
    pub video_id: String,
    pub title: String,
    pub url: String,
    pub duration_secs: Option<f64>,
    pub channel: String,
    pub channel_handle: String,
    pub live_status: String,
}

/// A listed collection: a channel's videos or a playlist's videos.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CollectionInfo {
    pub kind: RegistrationKind,
    /// Channel id or playlist id (may be empty if unknown).
    pub id: String,
    /// Channel name or playlist title.
    pub title: String,
    pub channel: String,
    pub channel_handle: String,
    pub entries: Vec<ChannelEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Job {
    pub id: String,
    pub url: String,
    pub video_id: Option<String>,
    pub title: String,
    pub channel: String,
    pub format: FormatSettings,
    pub save_dir: String,
    pub filename_template: String,
    pub folder_structure: FolderStructure,
    pub existing_policy: ExistingPolicy,
    pub status: JobStatus,
    pub progress_percent: f32,
    pub speed_text: String,
    pub eta_text: String,
    pub error: Option<String>,
    pub error_kind: Option<ErrorKind>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub output_path: Option<String>,
    pub priority: i64,
    pub source: JobSource,
    pub temp_dir: String,
    /// Channel "@handle" if known (folder naming).
    pub channel_handle: String,
    /// Precomputed grouping folder name (channel or playlist folder).
    /// When set, the file is saved under save_dir/<group_folder>/.
    pub group_folder: Option<String>,
}

impl Default for Job {
    fn default() -> Self {
        Self {
            id: generate_id("job"),
            url: String::new(),
            video_id: None,
            title: String::new(),
            channel: String::new(),
            format: FormatSettings::default(),
            save_dir: String::new(),
            filename_template: "{title} [{id}]".to_string(),
            folder_structure: FolderStructure::Flat,
            existing_policy: ExistingPolicy::Skip,
            status: JobStatus::Queued,
            progress_percent: 0.0,
            speed_text: String::new(),
            eta_text: String::new(),
            error: None,
            error_kind: None,
            created_at: now_rfc3339(),
            started_at: None,
            finished_at: None,
            output_path: None,
            priority: 0,
            source: JobSource::Manual,
            temp_dir: String::new(),
            channel_handle: String::new(),
            group_folder: None,
        }
    }
}

impl Job {
    pub fn new_video(
        url: impl Into<String>,
        format: FormatSettings,
        settings: &Settings,
        source: JobSource,
    ) -> Job {
        let url = url.into();
        let video_id = crate::url::extract_video_id(&url);
        Job {
            id: generate_id("job"),
            url,
            video_id,
            format,
            save_dir: settings.save_dir.clone(),
            filename_template: settings.filename_template.clone(),
            folder_structure: settings.folder_structure,
            existing_policy: settings.existing_policy,
            source,
            ..Job::default()
        }
    }

    pub fn display_title(&self) -> &str {
        if !self.title.is_empty() {
            &self.title
        } else if let Some(id) = &self.video_id {
            id
        } else {
            &self.url
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HistoryEntry {
    pub job_id: String,
    pub title: String,
    pub url: String,
    pub video_id: Option<String>,
    pub channel: String,
    pub started_at: Option<String>,
    pub finished_at: Option<String>,
    pub engine_name: String,
    pub engine_version: String,
    pub format_summary: String,
    pub resolution: Option<String>,
    pub output_path: Option<String>,
    pub file_size: Option<i64>,
    pub result: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChannelRegistration {
    pub id: String,
    /// Channel or playlist (v1.1.0; old data defaults to Channel).
    pub kind: RegistrationKind,
    pub playlist_id: Option<String>,
    pub name: String,
    pub url: String,
    pub channel_id: Option<String>,
    pub interval_hours: u32,
    pub enabled: bool,
    pub last_checked_at: Option<String>,
    pub next_check_at: Option<String>,
    pub last_downloaded_at: Option<String>,
    pub save_dir: String,
    pub format: FormatSettings,
    pub created_at: String,
}

impl Default for ChannelRegistration {
    fn default() -> Self {
        Self {
            id: generate_id("channel"),
            kind: RegistrationKind::Channel,
            playlist_id: None,
            name: String::new(),
            url: String::new(),
            channel_id: None,
            interval_hours: 24,
            enabled: true,
            last_checked_at: None,
            next_check_at: None,
            last_downloaded_at: None,
            save_dir: String::new(),
            format: FormatSettings::default(),
            created_at: now_rfc3339(),
        }
    }
}

impl ChannelRegistration {
    pub fn new(url: impl Into<String>, settings: &Settings) -> Self {
        let url = url.into();
        // Bare channel shorthand (@handle / handle / UC... id) is stored
        // as the canonical channel URL; playlist URLs pass through.
        let url = crate::url::normalize_channel_input(&url).unwrap_or(url);
        let playlist_id = crate::url::extract_playlist_id(&url);
        let kind = if playlist_id.is_some()
            && matches!(
                crate::url::validate_youtube_url(&url),
                Ok(crate::url::UrlKind::Playlist { .. })
            ) {
            RegistrationKind::Playlist
        } else {
            RegistrationKind::Channel
        };
        let channel_id = crate::url::extract_channel_id(&url);
        let name = if kind == RegistrationKind::Playlist {
            String::new()
        } else {
            crate::url::channel_display_name(&url).unwrap_or_default()
        };
        Self {
            url,
            kind,
            playlist_id,
            channel_id,
            name,
            interval_hours: settings.periodic_default_interval_hours.max(1),
            save_dir: settings.save_dir.clone(),
            format: settings.effective_format(),
            ..ChannelRegistration::default()
        }
    }
}
