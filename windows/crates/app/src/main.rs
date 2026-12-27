//! YouTube Video Downloader GUI (egui/eframe).
//!
//! Original implementation. Layout spirit (simple/detail toggle, big start
//! button) is inspired by common downloader UX; no copied assets/branding.
//! Lawful use only: login cookies are the user's own and stay on this PC;
//! no DRM/access-control bypass.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use yvd_core::*;

mod text_display;
use text_display::display_text;

/// Display-layer translation: egui has no bidi reordering or Arabic
/// joining, so every string handed to the UI goes through
/// [`display_text`] (visual order). LTR strings pass through unchanged.
/// Strings that are composed into a larger translated string (format
/// summaries, error kinds) must use the raw core functions instead, or
/// they would be reordered twice.
fn tr(key: &str) -> String {
    display_text(&yvd_core::tr(key))
}
fn trf(key: &str, args: &[(&str, String)]) -> String {
    display_text(&yvd_core::trf(key, args))
}

// ---------------------------------------------------------------------------
// Labels (app-side so the UI does not depend on core label() coverage)
// ---------------------------------------------------------------------------

fn container_label(c: Container) -> String {
    display_text(&container_label_raw(c))
}
fn container_label_raw(c: Container) -> String {
    match c {
        Container::Mp4 => "MP4".to_string(),
        Container::Mkv => "MKV".to_string(),
        Container::Webm => "WebM".to_string(),
        Container::Original => yvd_core::tr("opt.container_original"),
    }
}
fn vcodec_label(v: VideoCodec) -> String {
    display_text(&vcodec_label_raw(v))
}
fn vcodec_label_raw(v: VideoCodec) -> String {
    match v {
        VideoCodec::Any => yvd_core::tr("opt.auto_unspecified"),
        VideoCodec::Av1 => "AV1".to_string(),
        VideoCodec::Vp9 => "VP9".to_string(),
        VideoCodec::H264 => "H.264 (AVC)".to_string(),
        VideoCodec::Hevc => "H.265 (HEVC)".to_string(),
    }
}
fn acodec_label(a: AudioCodec) -> String {
    display_text(&acodec_label_raw(a))
}
fn acodec_label_raw(a: AudioCodec) -> String {
    match a {
        AudioCodec::Any => yvd_core::tr("opt.auto_unspecified"),
        AudioCodec::Opus => "Opus".to_string(),
        AudioCodec::Aac => "AAC".to_string(),
        AudioCodec::Flac => "FLAC".to_string(),
        AudioCodec::Vorbis => "Vorbis".to_string(),
    }
}
fn hdr_label(h: HdrPreference) -> String {
    match h {
        HdrPreference::Any => tr("opt.hdr_any"),
        HdrPreference::Prefer => tr("opt.hdr_prefer"),
        HdrPreference::Only => tr("opt.hdr_only"),
        HdrPreference::SdrOnly => tr("opt.hdr_sdr_only"),
    }
}
fn audio_quality_label(q: AudioQuality) -> String {
    display_text(&audio_quality_label_raw(q))
}
fn audio_quality_label_raw(q: AudioQuality) -> String {
    match q {
        AudioQuality::Best => yvd_core::tr("opt.aq_best"),
        AudioQuality::High => yvd_core::tr("opt.aq_high"),
        AudioQuality::Medium => yvd_core::tr("opt.aq_medium"),
        AudioQuality::Low => yvd_core::tr("opt.aq_low"),
    }
}
fn folder_label(f: FolderStructure) -> String {
    match f {
        FolderStructure::Flat => tr("opt.folder_flat"),
        FolderStructure::ByChannel => tr("opt.folder_by_channel"),
        FolderStructure::ByChannelYear => tr("opt.folder_by_channel_year"),
    }
}
fn auth_mode_label(m: AuthMode) -> String {
    display_text(&m.label())
}
fn cookie_browser_label(b: CookieBrowser) -> String {
    display_text(&b.label())
}
fn folder_name_mode_label(m: FolderNameMode) -> String {
    display_text(&m.label())
}
fn existing_label(e: ExistingPolicy) -> String {
    match e {
        ExistingPolicy::Skip => tr("opt.existing_skip"),
        ExistingPolicy::Overwrite => tr("opt.existing_overwrite"),
        ExistingPolicy::Rename => tr("opt.existing_rename"),
    }
}
fn channel_label(c: EngineChannel) -> String {
    match c {
        EngineChannel::Stable => tr("opt.engine_stable"),
        EngineChannel::Experimental => tr("opt.engine_experimental"),
    }
}
fn status_label(s: JobStatus) -> String {
    match s {
        JobStatus::Queued => tr("status.queued"),
        JobStatus::Running => tr("status.running"),
        JobStatus::Paused => tr("status.paused"),
        JobStatus::Completed => tr("status.completed"),
        JobStatus::Failed => tr("status.failed"),
        JobStatus::Cancelled => tr("status.cancelled"),
        JobStatus::Skipped => tr("status.skipped"),
        JobStatus::Duplicate => tr("status.duplicate"),
    }
}
fn source_label(s: JobSource) -> String {
    match s {
        JobSource::Manual => tr("source.manual"),
        JobSource::Browser => tr("source.browser"),
        JobSource::Channel => tr("source.channel"),
        JobSource::Periodic => tr("source.periodic"),
        JobSource::Cli => tr("source.cli"),
    }
}
fn error_kind_label(k: ErrorKind) -> String {
    match k {
        ErrorKind::Network => yvd_core::tr("error_kind.network"),
        ErrorKind::Server => yvd_core::tr("error_kind.server"),
        ErrorKind::NoFormat => yvd_core::tr("error_kind.no_format"),
        ErrorKind::EngineIncompatible => yvd_core::tr("error_kind.engine_incompatible"),
        ErrorKind::Auth => yvd_core::tr("error_kind.auth"),
        ErrorKind::SavePath => yvd_core::tr("error_kind.save_path"),
        ErrorKind::DiskFull => yvd_core::tr("error_kind.disk_full"),
        ErrorKind::Dependency => yvd_core::tr("error_kind.dependency"),
        ErrorKind::Cancelled => yvd_core::tr("error_kind.cancelled"),
        ErrorKind::Unknown => yvd_core::tr("error_kind.unknown"),
    }
}
/// Logical-order summary: composed into translated strings (which are
/// display-transformed as a whole) and stored in history, so it must
/// NOT be display-transformed here.
fn format_summary(f: &FormatSettings) -> String {
    match f.kind {
        MediaKind::Audio => yvd_core::trf(
            "fmt.audio_summary",
            &[
                ("codec", acodec_label_raw(f.audio_codec)),
                ("quality", audio_quality_label_raw(f.audio_quality)),
            ],
        ),
        MediaKind::Video => {
            let res = f
                .max_height
                .map(|h| yvd_core::trf("fmt.res_up_to", &[("height", h.to_string())]))
                .unwrap_or_else(|| yvd_core::tr("fmt.best_quality"));
            yvd_core::trf(
                "fmt.video_summary",
                &[
                    ("container", container_label_raw(f.container)),
                    ("codec", vcodec_label_raw(f.video_codec)),
                    ("resolution", res),
                ],
            )
        }
    }
}
fn fmt_duration(secs: Option<f64>) -> String {
    match secs {
        None => tr("common.unknown"),
        Some(s) => {
            let s = s.max(0.0) as u64;
            let (h, m, sec) = (s / 3600, (s % 3600) / 60, s % 60);
            if h > 0 {
                format!("{h}:{m:02}:{sec:02}")
            } else {
                format!("{m}:{sec:02}")
            }
        }
    }
}
fn fmt_bytes(n: Option<i64>) -> String {
    match n {
        None => "-".to_string(),
        Some(b) if b < 1024 => format!("{b} B"),
        Some(b) if b < 1024 * 1024 => format!("{:.1} KB", b as f64 / 1024.0),
        Some(b) if b < 1024 * 1024 * 1024 => format!("{:.1} MB", b as f64 / 1048576.0),
        Some(b) => format!("{:.2} GB", b as f64 / 1073741824.0),
    }
}
fn fmt_rfc3339_local(s: &Option<String>) -> String {
    match s {
        None => tr("common.not_run_yet"),
        Some(v) => match chrono::DateTime::parse_from_rfc3339(v) {
            Ok(dt) => dt
                .with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string(),
            Err(_) => v.clone(),
        },
    }
}
fn now_rfc3339() -> String {
    chrono::Utc::now().to_rfc3339()
}
/// Social links shown at the bottom of the left navigation.
const GITHUB_URL: &str = "https://github.com/Raphy0218/YouTube-Video-Downloader";
const HUGGINGFACE_URL: &str = "https://huggingface.co/Raphy0218/YouTube-Video-Downloader";
const KOFI_URL: &str = "https://ko-fi.com/raphymain";

/// Load the bundled social icon textures (transparent PNGs; they read fine
/// on both the dark and light themes).
fn load_social_textures(ctx: &egui::Context) -> [egui::TextureHandle; 3] {
    let load = |name: &str, bytes: &[u8]| {
        let img = image::load_from_memory(bytes)
            .expect("bundled social icon PNG must decode")
            .to_rgba8();
        let (w, h) = img.dimensions();
        let color = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &img);
        ctx.load_texture(name, color, egui::TextureOptions::LINEAR)
    };
    [
        load(
            "social-github",
            include_bytes!(concat!(env!("OUT_DIR"), "/social-github.png")),
        ),
        load(
            "social-huggingface",
            include_bytes!(concat!(env!("OUT_DIR"), "/social-huggingface.png")),
        ),
        load(
            "social-kofi",
            include_bytes!(concat!(env!("OUT_DIR"), "/social-kofi.png")),
        ),
    ]
}

/// Open a URL in the default browser.
fn open_url(url: &str) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

// ---------------------------------------------------------------------------
// UI state types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Download,
    Channel,
    Periodic,
    Queue,
    History,
    Engine,
    Browser,
    Settings,
}
impl Tab {
    fn label(self) -> String {
        match self {
            Tab::Download => tr("nav.download"),
            Tab::Channel => tr("nav.channel"),
            Tab::Periodic => tr("nav.periodic"),
            Tab::Queue => tr("nav.queue"),
            Tab::History => tr("nav.history"),
            Tab::Engine => tr("nav.engine"),
            Tab::Browser => tr("nav.browser"),
            // Always English, regardless of locale (by design).
            Tab::Settings => "Settings".to_string(),
        }
    }
    fn from_env(s: &str) -> Option<Tab> {
        match s.to_ascii_lowercase().as_str() {
            "download" => Some(Tab::Download),
            "channel" => Some(Tab::Channel),
            "periodic" => Some(Tab::Periodic),
            "queue" => Some(Tab::Queue),
            "history" => Some(Tab::History),
            "engine" => Some(Tab::Engine),
            "browser" => Some(Tab::Browser),
            "settings" => Some(Tab::Settings),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TargetKind {
    Video,
    Channel,
    Periodic,
    Playlist,
    PlaylistPeriodic,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsCategory {
    General,
    Login,
    Download,
    Quality,
    Save,
    Engine,
    AutoUpdate,
    Periodic,
    Browser,
    History,
    Diagnostics,
}
impl SettingsCategory {
    fn label(self) -> String {
        match self {
            SettingsCategory::General => tr("settings_cat.general"),
            SettingsCategory::Login => tr("settings_cat.login"),
            SettingsCategory::Download => tr("settings_cat.download"),
            SettingsCategory::Quality => tr("settings_cat.quality"),
            SettingsCategory::Save => tr("settings_cat.save"),
            SettingsCategory::Engine => tr("settings_cat.engine"),
            SettingsCategory::AutoUpdate => tr("settings_cat.auto_update"),
            SettingsCategory::Periodic => tr("settings_cat.periodic"),
            SettingsCategory::Browser => tr("settings_cat.browser"),
            SettingsCategory::History => tr("settings_cat.history"),
            SettingsCategory::Diagnostics => tr("settings_cat.diagnostics"),
        }
    }
    const ALL: [SettingsCategory; 11] = [
        SettingsCategory::General,
        SettingsCategory::Login,
        SettingsCategory::Download,
        SettingsCategory::Quality,
        SettingsCategory::Save,
        SettingsCategory::Engine,
        SettingsCategory::AutoUpdate,
        SettingsCategory::Periodic,
        SettingsCategory::Browser,
        SettingsCategory::History,
        SettingsCategory::Diagnostics,
    ];
}

enum Msg {
    Info {
        url: String,
        result: Result<VideoInfo, String>,
        thumb: Option<(usize, usize, Vec<u8>)>,
    },
    ChannelPreview(Result<CollectionInfo, String>),
    JobProgress {
        id: String,
        percent: f32,
        speed: String,
        eta: String,
        stage: String,
    },
    JobDone {
        id: String,
        outcome: JobOutcome,
    },
    EngineCheck(Result<UpdateInfo, String>),
    EngineAction {
        label: String,
        result: Result<String, String>,
    },
    Expand {
        collection: CollectionInfo,
        source: JobSource,
        registration_id: Option<String>,
        label: String,
    },
    ExpandError {
        message: String,
        registration_id: Option<String>,
    },
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

struct App {
    paths: AppPaths,
    store: Store,
    state: AppState,
    history: Vec<HistoryEntry>,
    tab: Tab,
    settings_category: SettingsCategory,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    running: HashMap<String, Arc<StopSignal>>,
    queue_visible_limit: usize,
    dirty: bool,
    last_save: Instant,
    message: String,
    applied_theme: Option<ThemeChoice>,
    fonts_locale: Option<String>,
    i18n: Translations,
    social_textures: Option<[egui::TextureHandle; 3]>,

    // download screen
    url: String,
    url_changed_at: Option<Instant>,
    last_url_len: usize,
    fetched_url: String,
    target: TargetKind,
    info: Option<VideoInfo>,
    info_loading: bool,
    info_error: Option<String>,
    thumb_texture: Option<egui::TextureHandle>,
    pending_thumb: Option<(usize, usize, Vec<u8>)>,

    // channel screen
    channel_url: String,
    channel_collection: Option<CollectionInfo>,
    channel_entries: Vec<(ChannelEntry, bool)>,
    channel_loading: bool,
    channel_error: Option<String>,
    exclude_downloaded: bool,

    // periodic screen
    periodic_kind: RegistrationKind,
    periodic_url: String,
    periodic_name: String,
    periodic_interval: u32,
    periodic_enabled: bool,
    expanding_regs: HashSet<String>,

    // engine / browser
    engine_status: Option<EngineStatus>,
    ffmpeg: Option<PathBuf>,
    engine_busy: Option<String>,
    engine_message: String,
    pending_engine_update: bool,
    browser_status: Option<NativeHostStatus>,
    browser_message: String,

    last_heartbeat: Instant,
    last_inbox_poll: Instant,
    last_scheduler: Instant,
}

impl App {
    fn new(paths: AppPaths) -> App {
        let store = Store {
            paths: paths.clone(),
        };
        // load_settings normalizes an unset save folder to the relative
        // initial default (`downloads`, exe-adjacent at runtime); a folder
        // the user picked is shown exactly as saved.
        let mut settings = store.load_settings();
        if let Ok(m) = std::env::var("YVD_START_MODE") {
            match m.to_ascii_lowercase().as_str() {
                "simple" => settings.mode = UiMode::Simple,
                "detail" => settings.mode = UiMode::Detail,
                _ => {}
            }
        }
        // Apply the saved display language before anything renders or
        // generates user-visible text (core errors included).
        set_global_language(settings.language);
        let i18n = Translations::load(settings.language);
        let tab = std::env::var("YVD_START_TAB")
            .ok()
            .and_then(|s| Tab::from_env(&s))
            .unwrap_or(Tab::Download);
        let queue = store.load_queue();
        let channels = store.load_channels();
        let archive = store.load_archive();
        let processed = store.load_processed();
        let history = store.load_history();
        let state = AppState {
            settings,
            queue,
            channels,
            archive,
            processed,
        };
        let (tx, rx) = channel();
        let mut app = App {
            paths,
            store,
            state,
            history,
            tab,
            settings_category: match std::env::var("YVD_START_SETTINGS")
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str()
            {
                "login" => SettingsCategory::Login,
                "save" => SettingsCategory::Save,
                _ => SettingsCategory::General,
            },
            tx,
            rx,
            running: HashMap::new(),
            queue_visible_limit: 50,
            dirty: true,
            last_save: Instant::now(),
            message: String::new(),
            applied_theme: None,
            fonts_locale: None,
            i18n,
            social_textures: None,
            url: String::new(),
            url_changed_at: None,
            last_url_len: 0,
            fetched_url: String::new(),
            target: TargetKind::Video,
            info: None,
            info_loading: false,
            info_error: None,
            thumb_texture: None,
            pending_thumb: None,
            channel_url: String::new(),
            channel_collection: None,
            channel_entries: Vec::new(),
            channel_loading: false,
            channel_error: None,
            exclude_downloaded: true,
            periodic_kind: RegistrationKind::Channel,
            periodic_url: String::new(),
            periodic_name: String::new(),
            periodic_interval: 24,
            periodic_enabled: true,
            expanding_regs: HashSet::new(),
            engine_status: None,
            ffmpeg: None,
            engine_busy: None,
            engine_message: String::new(),
            pending_engine_update: false,
            browser_status: None,
            browser_message: String::new(),
            last_heartbeat: Instant::now() - Duration::from_secs(10),
            last_inbox_poll: Instant::now() - Duration::from_secs(10),
            last_scheduler: Instant::now(),
        };
        app.periodic_interval = app.state.settings.periodic_default_interval_hours;
        app.first_run_setup();
        app.refresh_engine_status();
        app.refresh_ffmpeg();
        app.browser_status = Some(native_host_status(&app.paths));
        if app.state.settings.auto_engine_check {
            app.spawn_engine_check();
        }
        app.pump_queue();
        app
    }

    fn first_run_setup(&mut self) {
        // Ensure bundled engine (sibling `engines/` folder) is installed.
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let bundled = dir.join("engines");
                if bundled.is_dir() {
                    let mgr = EngineManager {
                        paths: self.paths.clone(),
                    };
                    match mgr.ensure_initial_engine(&bundled) {
                        Ok(Some(p)) => {
                            self.message =
                                trf("msg.engine_prepared", &[("path", p.display().to_string())]);
                        }
                        Ok(None) => {}
                        Err(e) => {
                            self.message =
                                trf("msg.engine_prepare_failed", &[("error", e.to_string())]);
                        }
                    }
                }
            }
        }
    }

    fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Switch the display language immediately and persist it.
    fn apply_language(&mut self, setting: LanguageSetting) {
        self.state.settings.language = setting;
        set_global_language(setting);
        self.i18n = Translations::load(setting);
        self.mark_dirty();
        self.persist();
    }

    fn persist(&mut self) {
        let _ = self.store.save_settings(&self.state.settings);
        let _ = self.store.save_queue(&self.state.queue);
        let _ = self.store.save_channels(&self.state.channels);
        let _ = self.store.save_history(&self.history);
        let _ = self.store.save_archive(&self.state.archive);
        let _ = self.store.save_processed(&self.state.processed);
        self.dirty = false;
        self.last_save = Instant::now();
    }

    fn refresh_engine_status(&mut self) {
        let mgr = EngineManager {
            paths: self.paths.clone(),
        };
        self.engine_status = Some(mgr.detect());
    }

    fn refresh_ffmpeg(&mut self) {
        self.ffmpeg = detect_ffmpeg(&self.state.settings.ffmpeg_path);
    }

    fn engine_path(&self) -> Option<PathBuf> {
        self.engine_status
            .as_ref()
            .and_then(|s| s.active_path.clone())
    }

    fn engine_version_text(&self) -> String {
        match &self.engine_status {
            None => tr("engine.version_checking"),
            Some(st) => {
                if let Some(cur) = &st.current {
                    if let Some(v) = &cur.version {
                        return v.clone();
                    }
                }
                if st.active_path.is_some() {
                    tr("engine.version_detected_unknown")
                } else {
                    tr("engine.version_not_detected")
                }
            }
        }
    }

    fn set_message(&mut self, msg: impl Into<String>) {
        self.message = msg.into();
        log_line(&self.paths, &self.message);
    }

    // -- background spawns ---------------------------------------------------

    fn spawn_info_fetch(&mut self, url: String) {
        let Some(engine_path) = self.engine_path() else {
            self.info_error = Some(tr("msg.engine_not_found_info"));
            return;
        };
        self.info_loading = true;
        self.info_error = None;
        self.fetched_url = url.clone();
        let settings_snapshot = self.state.settings.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let engine = YtDlpEngine::with_settings(engine_path, &settings_snapshot);
            let result = engine.fetch_info(&url).map_err(|e| {
                trf(
                    "msg.error_with_kind",
                    &[("kind", error_kind_label(e.kind)), ("message", e.message)],
                )
            });
            let thumb = match &result {
                Ok(info) => info.thumbnail_url.as_deref().and_then(fetch_thumbnail_rgba),
                Err(_) => None,
            };
            let _ = tx.send(Msg::Info { url, result, thumb });
        });
    }

    fn spawn_channel_preview(&mut self) {
        let raw = self.channel_url.trim().to_string();
        // Channel shorthand (@handle / handle / UC... id) is normalized;
        // a playlist URL is kept as-is.
        let url = if is_playlist_url(&raw) {
            raw
        } else {
            match normalize_channel_input(&raw) {
                Ok(n) => {
                    self.channel_url = n.clone();
                    n
                }
                Err(e) => {
                    self.channel_error = Some(display_text(&e));
                    return;
                }
            }
        };
        let Some(engine_path) = self.engine_path() else {
            self.channel_error = Some(tr("msg.engine_not_found_short"));
            return;
        };
        self.channel_loading = true;
        self.channel_error = None;
        let settings_snapshot = self.state.settings.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let engine = YtDlpEngine::with_settings(engine_path, &settings_snapshot);
            let result = engine.list_collection(&url, 200).map_err(|e| {
                trf(
                    "msg.error_with_kind",
                    &[("kind", error_kind_label(e.kind)), ("message", e.message)],
                )
            });
            let _ = tx.send(Msg::ChannelPreview(result));
        });
    }

    fn spawn_expand(
        &mut self,
        url: String,
        source: JobSource,
        registration_id: Option<String>,
        label: String,
    ) {
        if let Some(rid) = &registration_id {
            if !self.expanding_regs.insert(rid.clone()) {
                return; // already expanding this registration
            }
        }
        let Some(engine_path) = self.engine_path() else {
            if let Some(rid) = &registration_id {
                self.expanding_regs.remove(rid);
            }
            self.set_message(tr("msg.engine_not_found_channel"));
            return;
        };
        let settings_snapshot = self.state.settings.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let engine = YtDlpEngine::with_settings(engine_path, &settings_snapshot);
            match engine.list_collection(&url, 500) {
                Ok(collection) => {
                    let _ = tx.send(Msg::Expand {
                        collection,
                        source,
                        registration_id,
                        label,
                    });
                }
                Err(e) => {
                    let _ = tx.send(Msg::ExpandError {
                        message: trf(
                            "msg.error_with_kind",
                            &[("kind", error_kind_label(e.kind)), ("message", e.message)],
                        ),
                        registration_id,
                    });
                }
            }
        });
    }

    fn spawn_engine_check(&mut self) {
        if self.engine_busy.is_some() {
            return;
        }
        self.engine_busy = Some(tr("msg.engine_checking_update"));
        let paths = self.paths.clone();
        let ch = self.state.settings.engine_channel;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mgr = EngineManager { paths };
            let _ = tx.send(Msg::EngineCheck(mgr.check_update(ch)));
        });
    }

    fn spawn_engine_action(&mut self, label: String, action: EngineAction) {
        if self.engine_busy.is_some() {
            return;
        }
        self.engine_busy = Some(trf(
            "msg.engine_action_running",
            &[("label", label.clone())],
        ));
        let paths = self.paths.clone();
        let ch = self.state.settings.engine_channel;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mgr = EngineManager { paths };
            let result = match action {
                EngineAction::Update => mgr.apply_update(ch),
                EngineAction::Rollback => mgr.rollback(),
                EngineAction::Promote => mgr.promote_experimental(),
            };
            let _ = tx.send(Msg::EngineAction { label, result });
        });
    }

    // -- download queue ------------------------------------------------------

    fn pump_queue(&mut self) {
        let limit = self.state.settings.concurrent_downloads.max(1) as usize;
        loop {
            if self.running.len() >= limit {
                break;
            }
            // Highest priority first, then oldest.
            let mut best: Option<usize> = None;
            for (i, job) in self.state.queue.iter().enumerate() {
                if job.status != JobStatus::Queued {
                    continue;
                }
                match best {
                    None => best = Some(i),
                    Some(b) => {
                        let bj = &self.state.queue[b];
                        if job.priority > bj.priority
                            || (job.priority == bj.priority && job.created_at < bj.created_at)
                        {
                            best = Some(i);
                        }
                    }
                }
            }
            let Some(idx) = best else { break };
            let Some(engine_path) = self.engine_path() else {
                // No engine: fail queued jobs with a clear reason.
                let job = &mut self.state.queue[idx];
                job.status = JobStatus::Failed;
                job.error_kind = Some(ErrorKind::Dependency);
                job.error = Some(tr("msg.engine_not_found_queue"));
                job.finished_at = Some(now_rfc3339());
                self.mark_dirty();
                continue;
            };
            let job = &mut self.state.queue[idx];
            job.status = JobStatus::Running;
            job.started_at = Some(now_rfc3339());
            job.error = None;
            job.error_kind = None;
            let job_clone = job.clone();
            let job_id = job.id.clone();
            let stop = Arc::new(StopSignal::new());
            self.running.insert(job_id.clone(), stop.clone());
            let paths = self.paths.clone();
            let settings = self.state.settings.clone();
            let settings_snapshot = settings.clone();
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let engine = YtDlpEngine::with_settings(engine_path, &settings_snapshot);
                let tx2 = tx.clone();
                let jid = job_id.clone();
                let progress = move |p: Progress| {
                    let _ = tx2.send(Msg::JobProgress {
                        id: jid.clone(),
                        percent: p.percent,
                        speed: p.speed_text,
                        eta: p.eta_text,
                        stage: p.stage_text,
                    });
                };
                let outcome = execute_job(&paths, &settings, &job_clone, &engine, &progress, &stop);
                let _ = tx.send(Msg::JobDone {
                    id: job_id,
                    outcome,
                });
            });
            self.mark_dirty();
        }
        // Deferred engine update once nothing is running.
        if self.running.is_empty() && self.pending_engine_update && self.engine_busy.is_none() {
            self.pending_engine_update = false;
            self.spawn_engine_action(tr("msg.engine_update_label"), EngineAction::Update);
        }
    }
}

#[derive(Clone, Copy)]
enum EngineAction {
    Update,
    Rollback,
    Promote,
}

fn fetch_thumbnail_rgba(url: &str) -> Option<(usize, usize, Vec<u8>)> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .ok()?;
    let bytes = client.get(url).send().ok()?.bytes().ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    let img = img.thumbnail(480, 270).to_rgba8();
    let (w, h) = (img.width() as usize, img.height() as usize);
    Some((w, h, img.into_raw()))
}

fn open_in_explorer(path: &Path) {
    #[cfg(windows)]
    {
        if path.is_file() {
            let _ = std::process::Command::new("explorer.exe")
                .arg(format!("/select,{}", path.display()))
                .spawn();
        } else {
            let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
        }
    }
    #[cfg(not(windows))]
    {
        let target = if path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path
        };
        let _ = std::process::Command::new("xdg-open").arg(target).spawn();
    }
}

impl App {
    fn handle_messages(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Info { url, result, thumb } => {
                    self.info_loading = false;
                    if url == self.fetched_url {
                        match result {
                            Ok(info) => {
                                self.info = Some(info);
                                self.info_error = None;
                                self.pending_thumb = thumb;
                                self.thumb_texture = None;
                            }
                            Err(e) => {
                                self.info_error = Some(e);
                            }
                        }
                    }
                }
                Msg::ChannelPreview(result) => {
                    self.channel_loading = false;
                    match result {
                        Ok(collection) => {
                            let archive = &self.state.archive;
                            self.channel_entries = collection
                                .entries
                                .iter()
                                .map(|e| {
                                    let checked = !archive.contains(&e.video_id);
                                    (e.clone(), checked)
                                })
                                .collect();
                            self.channel_collection = Some(collection);
                            self.set_message(trf(
                                "msg.channel_fetched",
                                &[("count", self.channel_entries.len().to_string())],
                            ));
                        }
                        Err(e) => self.channel_error = Some(e),
                    }
                }
                Msg::JobProgress {
                    id,
                    percent,
                    speed,
                    eta,
                    stage,
                } => {
                    if let Some(job) = self.state.queue.iter_mut().find(|j| j.id == id) {
                        if percent.is_finite() {
                            job.progress_percent = percent.clamp(0.0, 100.0);
                        }
                        if !speed.is_empty() {
                            job.speed_text = speed;
                        }
                        if !eta.is_empty() {
                            job.eta_text = eta;
                        }
                        // NOTE: stage text (e.g. ダウンロード中) must not
                        // overwrite the job title; it is transient status.
                        let _ = &stage;
                    }
                }
                Msg::JobDone { id, outcome } => self.on_job_done(id, outcome),
                Msg::EngineCheck(result) => {
                    self.engine_busy = None;
                    match result {
                        Ok(info) => {
                            if info.update_available {
                                self.engine_message = trf(
                                    "msg.engine_update_available",
                                    &[
                                        ("latest", info.latest_version.clone()),
                                        (
                                            "current",
                                            info.current_version
                                                .clone()
                                                .unwrap_or_else(|| tr("common.unknown")),
                                        ),
                                    ],
                                );
                                if self.state.settings.auto_engine_update {
                                    if self.running.is_empty() {
                                        self.spawn_engine_action(
                                            tr("msg.engine_update_label"),
                                            EngineAction::Update,
                                        );
                                    } else {
                                        self.pending_engine_update = true;
                                        self.engine_message
                                            .push_str(&tr("msg.engine_update_after_downloads"));
                                    }
                                }
                            } else {
                                self.engine_message = trf(
                                    "msg.engine_up_to_date",
                                    &[("version", info.latest_version.clone())],
                                );
                            }
                        }
                        Err(e) => {
                            self.engine_message =
                                trf("msg.engine_check_failed", &[("error", e.to_string())]);
                        }
                    }
                }
                Msg::EngineAction { label, result } => {
                    self.engine_busy = None;
                    match result {
                        Ok(version) => {
                            self.engine_message = trf(
                                "msg.engine_action_done",
                                &[("label", label.clone()), ("version", version.clone())],
                            );
                            self.set_message(self.engine_message.clone());
                        }
                        Err(e) => {
                            self.engine_message = trf(
                                "msg.engine_action_failed",
                                &[("label", label.clone()), ("error", e.to_string())],
                            );
                            self.set_message(self.engine_message.clone());
                        }
                    }
                    self.refresh_engine_status();
                    self.refresh_ffmpeg();
                }
                Msg::Expand {
                    collection,
                    source,
                    registration_id,
                    label,
                } => {
                    if let Some(rid) = &registration_id {
                        self.expanding_regs.remove(rid);
                    }
                    let fetched = collection.entries.len();
                    let count = expand_collection_jobs(
                        &collection,
                        &mut self.state,
                        source,
                        registration_id.as_deref(),
                    );
                    if let Some(rid) = &registration_id {
                        let now = chrono::Utc::now();
                        if let Some(reg) = self.state.channels.iter_mut().find(|c| &c.id == rid) {
                            reg.last_checked_at = Some(now.to_rfc3339());
                            reg.next_check_at =
                                Some(next_check_time(reg.interval_hours, now).to_rfc3339());
                            if count > 0 {
                                reg.last_downloaded_at = Some(now.to_rfc3339());
                            }
                        }
                    }
                    self.set_message(trf(
                        "msg.expand_added",
                        &[
                            ("label", label.clone()),
                            ("count", count.to_string()),
                            ("fetched", fetched.to_string()),
                        ],
                    ));
                    self.mark_dirty();
                    self.pump_queue();
                }
                Msg::ExpandError {
                    message,
                    registration_id,
                } => {
                    if let Some(rid) = &registration_id {
                        self.expanding_regs.remove(rid);
                        // Push next check forward so we do not retry every tick.
                        let now = chrono::Utc::now();
                        if let Some(reg) = self.state.channels.iter_mut().find(|c| &c.id == rid) {
                            reg.last_checked_at = Some(now.to_rfc3339());
                            reg.next_check_at =
                                Some(next_check_time(reg.interval_hours, now).to_rfc3339());
                        }
                        self.mark_dirty();
                    }
                    self.set_message(trf(
                        "msg.channel_fetch_failed",
                        &[("message", message.clone())],
                    ));
                }
            }
        }
    }

    fn on_job_done(&mut self, id: String, outcome: JobOutcome) {
        self.running.remove(&id);
        let engine_version = self.engine_version_text();
        let mut history_entry: Option<HistoryEntry> = None;
        if let Some(job) = self.state.queue.iter_mut().find(|j| j.id == id) {
            job.status = outcome.status;
            job.finished_at = Some(now_rfc3339());
            job.speed_text.clear();
            job.eta_text.clear();
            if let Some(info) = &outcome.info {
                if job.title.is_empty()
                    || job.title == job.url
                    || job.video_id.as_deref() == Some(job.title.as_str())
                {
                    job.title = info.title.clone();
                }
                if job.channel.is_empty() {
                    job.channel = info.channel.clone();
                }
                if job.video_id.is_none() {
                    job.video_id = Some(info.id.clone());
                }
            }
            match outcome.status {
                JobStatus::Completed => {
                    job.progress_percent = 100.0;
                    job.error = None;
                    job.error_kind = None;
                    job.output_path = outcome
                        .output_path
                        .as_ref()
                        .map(|p| p.to_string_lossy().into_owned());
                    if let Some(vid) = job.video_id.clone() {
                        self.state.archive.insert(vid);
                    }
                    history_entry = Some(HistoryEntry {
                        job_id: job.id.clone(),
                        title: job.title.clone(),
                        url: job.url.clone(),
                        video_id: job.video_id.clone(),
                        channel: job.channel.clone(),
                        started_at: job.started_at.clone(),
                        finished_at: job.finished_at.clone(),
                        engine_name: "yt-dlp".to_string(),
                        engine_version: engine_version.clone(),
                        format_summary: format_summary(&job.format),
                        resolution: job.format.max_height.map(|h| format!("{h}p")),
                        output_path: job.output_path.clone(),
                        file_size: outcome.file_size,
                        result: tr("status.completed"),
                    });
                }
                JobStatus::Failed => {
                    if let Some(err) = &outcome.error {
                        job.error_kind = Some(err.kind);
                        job.error = Some(err.message.clone());
                    }
                    history_entry = Some(HistoryEntry {
                        job_id: job.id.clone(),
                        title: job.title.clone(),
                        url: job.url.clone(),
                        video_id: job.video_id.clone(),
                        channel: job.channel.clone(),
                        started_at: job.started_at.clone(),
                        finished_at: job.finished_at.clone(),
                        engine_name: "yt-dlp".to_string(),
                        engine_version: engine_version.clone(),
                        format_summary: format_summary(&job.format),
                        resolution: job.format.max_height.map(|h| format!("{h}p")),
                        output_path: None,
                        file_size: None,
                        result: tr("status.failed"),
                    });
                }
                JobStatus::Paused | JobStatus::Cancelled => {
                    if let Some(err) = &outcome.error {
                        job.error_kind = Some(err.kind);
                        job.error = Some(err.message.clone());
                    }
                }
                JobStatus::Skipped | JobStatus::Duplicate => {
                    if let Some(vid) = job.video_id.clone() {
                        self.state.archive.insert(vid);
                    }
                    job.output_path = outcome
                        .output_path
                        .as_ref()
                        .map(|p| p.to_string_lossy().into_owned());
                }
                JobStatus::Queued | JobStatus::Running => {}
            }
        }
        if let Some(entry) = history_entry {
            self.history.push(entry);
        }
        self.mark_dirty();
        self.pump_queue();
    }

    /// Periodic machinery: heartbeat, inbox, scheduler, persistence.
    fn tick(&mut self, ctx: &egui::Context) {
        // Heartbeat ~2s (single instance + native host liveness).
        if self.last_heartbeat.elapsed() >= Duration::from_secs(2) {
            self.last_heartbeat = Instant::now();
            let body = format!(
                "{{\"pid\":{},\"updated_at\":\"{}\"}}",
                std::process::id(),
                now_rfc3339()
            );
            let _ = std::fs::write(&self.paths.heartbeat_file, body);
        }
        // show.request from a second instance.
        let show_req = self.paths.data_dir.join("show.request");
        if show_req.exists() {
            let _ = std::fs::remove_file(&show_req);
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        // Inbox polling ~500ms.
        if self.last_inbox_poll.elapsed() >= Duration::from_millis(500) {
            self.last_inbox_poll = Instant::now();
            self.poll_inbox();
        }
        // Scheduler tick 60s.
        if self.last_scheduler.elapsed() >= Duration::from_secs(60) {
            self.last_scheduler = Instant::now();
            let due = due_registrations(&self.state.channels, chrono::Utc::now());
            for rid in due {
                if let Some(reg) = self.state.channels.iter().find(|c| c.id == rid).cloned() {
                    let label = if reg.name.is_empty() {
                        tr("msg.periodic_label")
                    } else {
                        trf("msg.periodic_label_named", &[("name", reg.name.clone())])
                    };
                    self.spawn_expand(reg.url.clone(), JobSource::Periodic, Some(rid), label);
                }
            }
        }
        // Auto info fetch after URL input settles (paste support).
        if let Some(changed) = self.url_changed_at {
            if changed.elapsed() >= Duration::from_millis(800) {
                self.url_changed_at = None;
                let url = self.url.trim().to_string();
                if !url.is_empty()
                    && url != self.fetched_url
                    && matches!(validate_youtube_url(&url), Ok(UrlKind::Video { .. }))
                {
                    self.spawn_info_fetch(url);
                }
            }
        }
        // Debounced persistence.
        if self.dirty && self.last_save.elapsed() >= Duration::from_millis(800) {
            self.persist();
        }
    }

    fn poll_inbox(&mut self) {
        let requests = read_inbox(&self.paths);
        if requests.is_empty() {
            return;
        }
        for req in requests {
            let request_id = req.request_id.clone();
            let handling = handle_native_request(&req, &mut self.state);
            let _ = write_response(&self.paths, &handling.response);
            let _ = remove_inbox(&self.paths, &request_id);
            if let Some(expand) = handling.expand_channel {
                self.spawn_expand(
                    expand.url,
                    expand.source,
                    expand.registration_id,
                    tr("msg.browser_label"),
                );
            }
        }
        self.mark_dirty();
        self.persist();
        self.pump_queue();
    }

    // -- job actions -----------------------------------------------------------

    fn job_action_pause(&mut self, id: &str) {
        if let Some(stop) = self.running.get(id) {
            stop.stop(StopReason::Pause);
            self.set_message(tr("msg.pause_requested"));
        }
    }
    fn job_action_cancel(&mut self, id: &str) {
        if let Some(stop) = self.running.get(id) {
            stop.stop(StopReason::Cancel);
            self.set_message(tr("msg.cancel_requested"));
        } else if let Some(job) = self.state.queue.iter_mut().find(|j| j.id == id) {
            job.status = JobStatus::Cancelled;
            job.finished_at = Some(now_rfc3339());
            self.mark_dirty();
        }
    }
    fn job_action_resume(&mut self, id: &str) {
        if let Some(job) = self.state.queue.iter_mut().find(|j| j.id == id) {
            job.status = JobStatus::Queued;
            job.error = None;
            job.error_kind = None;
            job.finished_at = None;
            self.mark_dirty();
        }
        self.pump_queue();
    }
    fn job_action_priority(&mut self, id: &str, delta: i64) {
        if let Some(job) = self.state.queue.iter_mut().find(|j| j.id == id) {
            job.priority += delta;
            self.mark_dirty();
        }
    }
    fn job_action_remove(&mut self, id: &str) {
        if self.running.contains_key(id) {
            return;
        }
        self.state.queue.retain(|j| j.id != id);
        self.mark_dirty();
    }
    fn job_action_delete_temp(&mut self, id: &str) {
        // Same resolution the runner used (settings temp folder wins,
        // relative values are exe-adjacent).
        let temp = self
            .state
            .queue
            .iter()
            .find(|j| j.id == id)
            .map(|j| job_temp_dir(&self.paths, &self.state.settings, j));
        if let Some(dir) = temp {
            match std::fs::remove_dir_all(&dir) {
                Ok(()) => self.set_message(trf(
                    "msg.temp_deleted",
                    &[("path", dir.display().to_string())],
                )),
                Err(e) => {
                    self.set_message(trf("msg.temp_delete_failed", &[("error", e.to_string())]))
                }
            }
            if let Some(job) = self.state.queue.iter_mut().find(|j| j.id == id) {
                job.progress_percent = 0.0;
            }
            self.mark_dirty();
        }
    }
}

// ---------------------------------------------------------------------------
// Shared controls
// ---------------------------------------------------------------------------

/// ComboBox with optional per-option disabling + Japanese reason tooltip.
/// Returns true when the value changed.
fn combo<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    id: &str,
    current: &mut T,
    options: &[(T, String, Option<String>)], // (value, label, disabled_reason)
) -> bool {
    let selected_text = options
        .iter()
        .find(|(v, _, _)| v == current)
        .map(|(_, l, _)| l.clone())
        .unwrap_or_default();
    let mut changed = false;
    egui::ComboBox::from_id_salt(id)
        .selected_text(selected_text)
        .width(220.0)
        .show_ui(ui, |ui| {
            for (value, label, reason) in options {
                let enabled = reason.is_none();
                let resp = ui.add_enabled(
                    enabled,
                    egui::Button::selectable(*current == *value, label.as_str()),
                );
                let resp = match reason {
                    Some(r) => resp.on_disabled_hover_text(r.as_str()),
                    None => resp,
                };
                if resp.clicked() && *current != *value {
                    *current = *value;
                    changed = true;
                    ui.close();
                }
            }
        });
    changed
}

fn simple_options<T: Copy>(
    values: &[T],
    label: fn(T) -> String,
) -> Vec<(T, String, Option<String>)> {
    values.iter().map(|v| (*v, label(*v), None)).collect()
}

fn labeled(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.add_sized([190.0, 20.0], egui::Label::new(label));
        add(ui);
    });
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(4.0, 18.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 2.0, accent());
        ui.label(egui::RichText::new(title).strong().size(15.0));
    });
    ui.add_space(4.0);
}

/// Card container: rounded, bordered, faint fill. Works in both themes
/// because every color comes from the active visuals.
fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let visuals = ui.visuals().clone();
    egui::Frame::new()
        .fill(visuals.faint_bg_color)
        .stroke(egui::Stroke::new(
            1.0_f32,
            visuals.widgets.noninteractive.bg_stroke.color,
        ))
        .corner_radius(10)
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    ui.add_space(10.0);
}

/// Card heading with an optional numbered accent pill (1/2/3 steps).
fn card_title(ui: &mut egui::Ui, step: Option<&str>, title: &str) {
    ui.horizontal(|ui| {
        if let Some(step) = step {
            egui::Frame::new()
                .fill(accent())
                .corner_radius(9)
                .inner_margin(egui::Margin::symmetric(7, 1))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(step)
                            .strong()
                            .small()
                            .color(egui::Color32::WHITE),
                    );
                });
        }
        ui.label(egui::RichText::new(title).strong().size(15.0));
    });
    ui.add_space(6.0);
}

/// Small pill badge: tinted fill + colored text (status / counts).
fn badge(ui: &mut egui::Ui, text: &str, color: egui::Color32) {
    egui::Frame::new()
        .fill(egui::Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            if ui.visuals().dark_mode { 44 } else { 30 },
        ))
        .stroke(egui::Stroke::new(
            1.0_f32,
            egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 110),
        ))
        .corner_radius(9)
        .inner_margin(egui::Margin::symmetric(7, 1))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).small().strong().color(color));
        });
}

fn ok_color() -> egui::Color32 {
    egui::Color32::from_rgb(46, 160, 84)
}
fn warn_color() -> egui::Color32 {
    egui::Color32::from_rgb(196, 138, 20)
}
fn error_color() -> egui::Color32 {
    // Distinct from the brand accent: deeper, less saturated red.
    egui::Color32::from_rgb(204, 62, 48)
}

fn quality_options() -> [(Option<u32>, String); 8] {
    [
        (None, tr("opt.quality_best")),
        (Some(2160), tr("opt.quality_up_to_4k")),
        (
            Some(1440),
            trf("opt.quality_up_to", &[("height", "1440".to_string())]),
        ),
        (
            Some(1080),
            trf("opt.quality_up_to", &[("height", "1080".to_string())]),
        ),
        (
            Some(720),
            trf("opt.quality_up_to", &[("height", "720".to_string())]),
        ),
        (
            Some(480),
            trf("opt.quality_up_to", &[("height", "480".to_string())]),
        ),
        (
            Some(360),
            trf("opt.quality_up_to", &[("height", "360".to_string())]),
        ),
        (
            Some(240),
            trf("opt.quality_up_to", &[("height", "240".to_string())]),
        ),
    ]
}

impl App {
    /// Format controls shared by detail panel and settings.
    /// `full` shows every spec field; otherwise the simple subset.
    fn format_controls(&mut self, ui: &mut egui::Ui, id_prefix: &str, full: bool) {
        let mut changed = false;
        // Borrow settings mutably through a raw split: work on a clone, write back.
        let mut s = self.state.settings.clone();
        let f = &mut s.format;

        // Kind segmented control
        ui.horizontal(|ui| {
            ui.add_sized([190.0, 20.0], egui::Label::new(tr("format.kind")));
            if ui
                .selectable_value(&mut f.kind, MediaKind::Video, tr("format.kind_video"))
                .changed()
            {
                changed = true;
            }
            if ui
                .selectable_value(&mut f.kind, MediaKind::Audio, tr("format.kind_audio"))
                .changed()
            {
                changed = true;
            }
        });

        if f.kind == MediaKind::Video {
            // Container (disabled if incompatible with chosen codecs)
            let containers = [
                Container::Mp4,
                Container::Mkv,
                Container::Webm,
                Container::Original,
            ];
            let opts: Vec<_> = containers
                .iter()
                .map(|c| {
                    let reason = compatibility(*c, f.video_codec, f.audio_codec, f.kind).err();
                    (*c, container_label(*c), reason)
                })
                .collect();
            labeled(ui, &tr("format.container"), |ui| {
                if combo(
                    ui,
                    &format!("{id_prefix}-container"),
                    &mut f.container,
                    &opts,
                ) {
                    changed = true;
                }
            });
            // Quality
            let qopts: Vec<(Option<u32>, String, Option<String>)> = quality_options()
                .iter()
                .map(|(v, l)| (*v, l.clone(), None))
                .collect();
            labeled(ui, &tr("format.quality"), |ui| {
                if combo(
                    ui,
                    &format!("{id_prefix}-quality"),
                    &mut f.max_height,
                    &qopts,
                ) {
                    changed = true;
                }
            });
        }

        if full {
            if f.kind == MediaKind::Video {
                let vcodecs = [
                    VideoCodec::Any,
                    VideoCodec::Av1,
                    VideoCodec::Vp9,
                    VideoCodec::H264,
                    VideoCodec::Hevc,
                ];
                let opts: Vec<_> = vcodecs
                    .iter()
                    .map(|v| {
                        let reason = compatibility(f.container, *v, f.audio_codec, f.kind).err();
                        (*v, vcodec_label(*v), reason)
                    })
                    .collect();
                labeled(ui, &tr("format.video_codec"), |ui| {
                    if combo(
                        ui,
                        &format!("{id_prefix}-vcodec"),
                        &mut f.video_codec,
                        &opts,
                    ) {
                        changed = true;
                    }
                });
                let fps_opts: Vec<(Option<u32>, String, Option<String>)> = [
                    (None, tr("opt.fps_any")),
                    (Some(60), trf("opt.fps_up_to", &[("fps", "60".to_string())])),
                    (Some(30), trf("opt.fps_up_to", &[("fps", "30".to_string())])),
                    (Some(24), trf("opt.fps_up_to", &[("fps", "24".to_string())])),
                ]
                .into_iter()
                .map(|(v, l)| (v, l, None))
                .collect();
                labeled(ui, &tr("format.framerate"), |ui| {
                    if combo(ui, &format!("{id_prefix}-fps"), &mut f.max_fps, &fps_opts) {
                        changed = true;
                    }
                });
                labeled(ui, &tr("format.hdr"), |ui| {
                    if combo(
                        ui,
                        &format!("{id_prefix}-hdr"),
                        &mut f.hdr,
                        &simple_options(
                            &[
                                HdrPreference::Any,
                                HdrPreference::Prefer,
                                HdrPreference::Only,
                                HdrPreference::SdrOnly,
                            ],
                            hdr_label,
                        ),
                    ) {
                        changed = true;
                    }
                });
            }
            let acodecs = [
                AudioCodec::Any,
                AudioCodec::Opus,
                AudioCodec::Aac,
                AudioCodec::Flac,
                AudioCodec::Vorbis,
            ];
            let opts: Vec<_> = acodecs
                .iter()
                .map(|a| {
                    let reason = compatibility(f.container, f.video_codec, *a, f.kind).err();
                    (*a, acodec_label(*a), reason)
                })
                .collect();
            labeled(ui, &tr("format.audio_codec"), |ui| {
                if combo(
                    ui,
                    &format!("{id_prefix}-acodec"),
                    &mut f.audio_codec,
                    &opts,
                ) {
                    changed = true;
                }
            });
            labeled(ui, &tr("format.audio_quality"), |ui| {
                if combo(
                    ui,
                    &format!("{id_prefix}-aq"),
                    &mut f.audio_quality,
                    &simple_options(
                        &[
                            AudioQuality::Best,
                            AudioQuality::High,
                            AudioQuality::Medium,
                            AudioQuality::Low,
                        ],
                        audio_quality_label,
                    ),
                ) {
                    changed = true;
                }
            });
            // Compatibility reason for the current combination.
            if let Err(reason) = compatibility(f.container, f.video_codec, f.audio_codec, f.kind) {
                ui.colored_label(
                    error_color(),
                    trf("format.incompatible", &[("reason", reason.clone())]),
                );
            }
            ui.add_space(4.0);
            if ui
                .checkbox(&mut s.download_subtitles, tr("format.download_subtitles"))
                .changed()
            {
                changed = true;
            }
            if s.download_subtitles {
                labeled(ui, &tr("format.subtitle_langs"), |ui| {
                    if ui.text_edit_singleline(&mut s.subtitle_langs).changed() {
                        changed = true;
                    }
                });
            }
            if ui
                .checkbox(&mut s.download_thumbnail, tr("format.download_thumbnail"))
                .changed()
            {
                changed = true;
            }
            if ui
                .checkbox(&mut s.embed_metadata, tr("format.embed_metadata"))
                .changed()
            {
                changed = true;
            }
        }

        if changed {
            self.state.settings = s;
            self.mark_dirty();
        }
    }

    /// Detail-mode extra fields (parallelism, naming, policies...).
    fn detail_extra_controls(&mut self, ui: &mut egui::Ui, id_prefix: &str) {
        let mut s = self.state.settings.clone();
        let mut changed = false;
        labeled(ui, &tr("detail.concurrent"), |ui| {
            if ui
                .add(egui::DragValue::new(&mut s.concurrent_downloads).range(1..=8))
                .changed()
            {
                changed = true;
            }
        });
        labeled(ui, &tr("detail.fragment_parallel"), |ui| {
            if ui
                .add(egui::DragValue::new(&mut s.fragment_parallel).range(1..=16))
                .changed()
            {
                changed = true;
            }
        });
        labeled(ui, &tr("detail.retries"), |ui| {
            if ui
                .add(egui::DragValue::new(&mut s.retries).range(0..=20))
                .changed()
            {
                changed = true;
            }
        });
        labeled(ui, &tr("detail.filename_template"), |ui| {
            if ui
                .add_sized(
                    [320.0, 20.0],
                    egui::TextEdit::singleline(&mut s.filename_template),
                )
                .changed()
            {
                changed = true;
            }
            ui.label("{title} {channel} {date} {id} {resolution} {codec}");
        });
        labeled(ui, &tr("detail.folder_structure"), |ui| {
            if combo(
                ui,
                &format!("{id_prefix}-folder"),
                &mut s.folder_structure,
                &simple_options(
                    &[
                        FolderStructure::Flat,
                        FolderStructure::ByChannel,
                        FolderStructure::ByChannelYear,
                    ],
                    folder_label,
                ),
            ) {
                changed = true;
            }
        });
        labeled(ui, &tr("detail.existing_policy"), |ui| {
            if combo(
                ui,
                &format!("{id_prefix}-existing"),
                &mut s.existing_policy,
                &simple_options(
                    &[
                        ExistingPolicy::Skip,
                        ExistingPolicy::Overwrite,
                        ExistingPolicy::Rename,
                    ],
                    existing_label,
                ),
            ) {
                changed = true;
            }
        });
        labeled(ui, &tr("detail.temp_dir"), |ui| {
            if ui
                .add_sized([320.0, 20.0], egui::TextEdit::singleline(&mut s.temp_dir))
                .changed()
            {
                changed = true;
            }
            if ui.button(tr("common.browse")).clicked() {
                let mut dlg = rfd::FileDialog::new();
                if !s.temp_dir.trim().is_empty() {
                    let cur = resolve_path_in(&s.temp_dir, &exe_dir());
                    if cur.is_dir() {
                        dlg = dlg.set_directory(&cur);
                    }
                }
                if let Some(dir) = dlg.pick_folder() {
                    s.temp_dir = dir.to_string_lossy().into_owned();
                    changed = true;
                }
            }
        });
        if changed {
            self.state.settings = s;
            self.mark_dirty();
            self.pump_queue();
        }
    }

    fn save_dir_control(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add_sized([190.0, 20.0], egui::Label::new(tr("detail.save_dir")));
            let mut dir = self.state.settings.save_dir.clone();
            if ui
                .add_sized([420.0, 20.0], egui::TextEdit::singleline(&mut dir))
                .changed()
            {
                self.state.settings.save_dir = dir;
                self.mark_dirty();
            }
            if ui.button(tr("common.browse")).clicked() {
                let mut dlg = rfd::FileDialog::new();
                // Start from where the current value actually points
                // (relative values are exe-adjacent), if it exists yet.
                let cur = resolve_save_dir(&self.state.settings.save_dir);
                if cur.is_dir() {
                    dlg = dlg.set_directory(&cur);
                }
                if let Some(picked) = dlg.pick_folder() {
                    self.state.settings.save_dir = picked.to_string_lossy().into_owned();
                    self.mark_dirty();
                }
            }
            if ui.button(tr("common.open")).clicked() {
                let dir = resolve_save_dir(&self.state.settings.save_dir);
                let _ = std::fs::create_dir_all(&dir);
                open_in_explorer(&dir);
            }
        });
    }
}

impl App {
    /// Queue rows, reused on the download and queue screens.
    fn queue_rows(&mut self, ui: &mut egui::Ui) {
        if self.state.queue.is_empty() {
            ui.label(tr("queue.empty"));
            return;
        }
        // Display order: running, queued (priority desc), paused, then finished (newest first).
        let mut order: Vec<usize> = (0..self.state.queue.len()).collect();
        let queue = &self.state.queue;
        order.sort_by(|&a, &b| {
            let (ja, jb) = (&queue[a], &queue[b]);
            fn rank(s: JobStatus) -> u8 {
                match s {
                    JobStatus::Running => 0,
                    JobStatus::Queued => 1,
                    JobStatus::Paused => 2,
                    _ => 3,
                }
            }
            rank(ja.status)
                .cmp(&rank(jb.status))
                .then(jb.priority.cmp(&ja.priority))
                .then(ja.created_at.cmp(&jb.created_at))
        });
        // Cap rendered rows: laying out hundreds of job cards every frame
        // made the whole app crawl. Running/queued jobs sort first, so the
        // cap hides only finished history unless the user expands it.
        let total = order.len();
        let shown = total.min(self.queue_visible_limit);
        let jobs: Vec<Job> = order[..shown]
            .iter()
            .map(|&i| self.state.queue[i].clone())
            .collect();
        for job in jobs {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    badge(ui, &status_label(job.status), status_color(job.status));
                    let title = if job.title.is_empty() {
                        job.url.clone()
                    } else {
                        job.title.clone()
                    };
                    ui.label(egui::RichText::new(display_text(&title)).strong());
                });
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(source_label(job.source)).weak().small());
                    if !job.channel.is_empty() {
                        ui.label(egui::RichText::new(&job.channel).weak().small());
                    }
                });
                ui.label(
                    egui::RichText::new(trf(
                        "queue.row_meta",
                        &[
                            ("summary", format_summary(&job.format)),
                            ("priority", job.priority.to_string()),
                            ("url", job.url.clone()),
                        ],
                    ))
                    .small()
                    .weak(),
                );
                if matches!(
                    job.status,
                    JobStatus::Running | JobStatus::Paused | JobStatus::Queued
                ) {
                    let mut text = format!("{:.1}%", job.progress_percent);
                    if !job.speed_text.is_empty() {
                        text.push_str(&format!("  {}", job.speed_text));
                    }
                    if !job.eta_text.is_empty() {
                        text.push_str(&format!(
                            "  {}",
                            trf("queue.remaining", &[("eta", job.eta_text.clone())])
                        ));
                    }
                    ui.add(
                        egui::ProgressBar::new(job.progress_percent / 100.0)
                            .text(text)
                            .fill(status_color(job.status))
                            .desired_width(ui.available_width()),
                    );
                }
                if let Some(kind) = job.error_kind {
                    if job.status == JobStatus::Failed {
                        ui.colored_label(
                            error_color(),
                            display_text(&format!(
                                "{}: {}",
                                error_kind_label(kind),
                                job.error.as_deref().unwrap_or("")
                            )),
                        );
                    }
                } else if let Some(err) = &job.error {
                    if job.status == JobStatus::Failed {
                        ui.colored_label(error_color(), err);
                    }
                }
                if let Some(out) = &job.output_path {
                    ui.label(egui::RichText::new(out).small().weak());
                }
                ui.horizontal(|ui| match job.status {
                    JobStatus::Running => {
                        if ui.button(tr("queue.pause")).clicked() {
                            self.job_action_pause(&job.id);
                        }
                        if ui.button(tr("common.cancel")).clicked() {
                            self.job_action_cancel(&job.id);
                        }
                    }
                    JobStatus::Queued => {
                        if ui.button(tr("queue.priority_up")).clicked() {
                            self.job_action_priority(&job.id, 1);
                        }
                        if ui.button(tr("queue.priority_down")).clicked() {
                            self.job_action_priority(&job.id, -1);
                        }
                        if ui.button(tr("common.cancel")).clicked() {
                            self.job_action_cancel(&job.id);
                        }
                        if ui.button(tr("common.delete")).clicked() {
                            self.job_action_remove(&job.id);
                        }
                    }
                    JobStatus::Paused => {
                        if ui.button(tr("queue.resume")).clicked() {
                            self.job_action_resume(&job.id);
                        }
                        if ui.button(tr("common.cancel")).clicked() {
                            self.job_action_cancel(&job.id);
                        }
                        if ui.button(tr("queue.delete_temp")).clicked() {
                            self.job_action_delete_temp(&job.id);
                        }
                        if ui.button(tr("common.delete")).clicked() {
                            self.job_action_remove(&job.id);
                        }
                    }
                    JobStatus::Failed | JobStatus::Cancelled => {
                        if ui.button(tr("queue.retry")).clicked() {
                            self.job_action_resume(&job.id);
                        }
                        if ui.button(tr("queue.delete_temp")).clicked() {
                            self.job_action_delete_temp(&job.id);
                        }
                        if ui.button(tr("common.delete")).clicked() {
                            self.job_action_remove(&job.id);
                        }
                    }
                    JobStatus::Completed | JobStatus::Skipped | JobStatus::Duplicate => {
                        if let Some(out) = &job.output_path {
                            if ui.button(tr("queue.open_save_folder")).clicked() {
                                open_in_explorer(Path::new(out));
                            }
                        }
                        if ui.button(tr("common.delete")).clicked() {
                            self.job_action_remove(&job.id);
                        }
                    }
                });
            });
        }
        if shown < total {
            let remaining = total - shown;
            if ui
                .button(trf("queue.show_more", &[("count", remaining.to_string())]))
                .clicked()
            {
                self.queue_visible_limit += 100;
            }
        }
    }

    // -- download screen -------------------------------------------------------

    /// Fixed bottom action bar on the download screen: big start button,
    /// compatibility error beside it. Always reachable without scrolling.
    fn ui_start_action(&mut self, ui: &mut egui::Ui) {
        let compat_err = compatibility(
            self.state.settings.format.container,
            self.state.settings.format.video_codec,
            self.state.settings.format.audio_codec,
            self.state.settings.format.kind,
        )
        .err();
        let start_label = match self.target {
            TargetKind::Video => tr("download.start_video"),
            TargetKind::Channel => tr("download.start_channel"),
            TargetKind::Periodic => tr("download.start_periodic"),
            TargetKind::Playlist => tr("download.start_playlist"),
            TargetKind::PlaylistPeriodic => tr("download.start_playlist_periodic"),
        };
        ui.horizontal(|ui| {
            let btn = egui::Button::new(
                egui::RichText::new(start_label)
                    .size(17.0)
                    .strong()
                    .color(egui::Color32::WHITE),
            )
            .fill(accent())
            .corner_radius(9)
            .min_size(egui::vec2(360.0, 42.0));
            if ui.add_enabled(compat_err.is_none(), btn).clicked() {
                self.start_download();
            }
            if let Some(reason) = compat_err {
                ui.colored_label(
                    error_color(),
                    trf("download.cannot_start", &[("reason", reason.clone())]),
                );
            }
        });
    }

    fn ui_download(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            card_title(ui, Some("1"), &tr("download.url_section"));
            let resp = ui.add_sized(
                [ui.available_width(), 28.0],
                egui::TextEdit::singleline(&mut self.url).hint_text(tr("download.url_hint")),
            );
            if resp.changed() {
                let new_len = self.url.chars().count();
                let pasted = new_len > self.last_url_len + 5;
                self.last_url_len = new_len;
                self.url_changed_at = Some(Instant::now());
                if pasted {
                    match validate_youtube_url(self.url.trim()) {
                        Ok(UrlKind::Channel) => self.target = TargetKind::Channel,
                        Ok(UrlKind::Playlist { .. }) => self.target = TargetKind::Playlist,
                        Ok(UrlKind::Video { .. }) => self.target = TargetKind::Video,
                        _ => {
                            // Bare @handle / handle / UC... id pasted:
                            // treat as a channel.
                            if normalize_channel_shorthand(self.url.trim()).is_some() {
                                self.target = TargetKind::Channel;
                            }
                        }
                    }
                }
            }
            ui.horizontal(|ui| {
                // Auto-detected URL kind badge.
                let url = self.url.trim();
                if !url.is_empty() {
                    let shorthand_channel = normalize_channel_shorthand(url).is_some()
                        || (matches!(self.target, TargetKind::Channel | TargetKind::Periodic)
                            && normalize_channel_input(url).is_ok());
                    if shorthand_channel {
                        badge(ui, &tr("download.badge_channel"), accent());
                    } else {
                        match validate_youtube_url(url) {
                            Ok(UrlKind::Video { .. }) => {
                                badge(ui, &tr("download.badge_video"), accent());
                            }
                            Ok(UrlKind::Channel) => {
                                badge(ui, &tr("download.badge_channel"), accent());
                            }
                            Ok(UrlKind::Playlist { .. }) => {
                                badge(ui, &tr("download.badge_playlist"), accent());
                            }
                            Ok(UrlKind::Other) => {
                                badge(ui, &tr("download.badge_unknown"), warn_color());
                            }
                            Err(e) => {
                                ui.colored_label(error_color(), e);
                            }
                        }
                    }
                }
                if ui
                    .add_enabled(
                        !self.info_loading,
                        egui::Button::new(tr("download.fetch_info")),
                    )
                    .clicked()
                {
                    let url = self.url.trim().to_string();
                    match validate_youtube_url(&url) {
                        Ok(_) => self.spawn_info_fetch(url),
                        Err(e) => match normalize_channel_shorthand(&url) {
                            Some(n) => self.spawn_info_fetch(n),
                            None => self.info_error = Some(e),
                        },
                    }
                }
                if self.info_loading {
                    ui.spinner();
                    ui.label(tr("download.fetching_info"));
                }
            });
            if let Some(err) = &self.info_error {
                ui.colored_label(error_color(), err);
            }

            // Target kind selector (used when starting).
            ui.horizontal(|ui| {
                ui.add_sized([190.0, 20.0], egui::Label::new(tr("download.target")));
                ui.selectable_value(
                    &mut self.target,
                    TargetKind::Video,
                    tr("download.target_video"),
                );
                ui.selectable_value(
                    &mut self.target,
                    TargetKind::Channel,
                    tr("download.target_channel"),
                );
                ui.selectable_value(
                    &mut self.target,
                    TargetKind::Periodic,
                    tr("download.target_periodic"),
                );
                ui.selectable_value(
                    &mut self.target,
                    TargetKind::Playlist,
                    tr("download.target_playlist"),
                );
                ui.selectable_value(
                    &mut self.target,
                    TargetKind::PlaylistPeriodic,
                    tr("download.target_playlist_periodic"),
                );
            });
        });

        // Info card.
        if let Some(info) = self.info.clone() {
            card(ui, |ui| {
                card_title(ui, None, &tr("download.info_section"));
                ui.horizontal(|ui| {
                    if let Some(tex) = &self.thumb_texture {
                        ui.image((tex.id(), egui::vec2(240.0, 135.0)));
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(display_text(&info.title))
                                .strong()
                                .size(16.0),
                        );
                        ui.label(trf(
                            "download.info_channel",
                            &[("channel", info.channel.clone())],
                        ));
                        ui.label(trf(
                            "download.info_meta",
                            &[
                                ("duration", fmt_duration(info.duration_secs)),
                                (
                                    "date",
                                    info.upload_date
                                        .clone()
                                        .unwrap_or_else(|| tr("common.unknown")),
                                ),
                                (
                                    "views",
                                    info.view_count
                                        .map(|v| v.to_string())
                                        .unwrap_or_else(|| tr("common.unknown")),
                                ),
                            ],
                        ));
                        if info.is_live {
                            badge(ui, &tr("download.live_now"), accent());
                        }
                        let max_h = info.formats.iter().filter_map(|f| f.height).max();
                        let hdr = info.formats.iter().any(|f| {
                            f.dynamic_range
                                .as_deref()
                                .map(|d| d.to_ascii_uppercase().contains("HDR"))
                                .unwrap_or(false)
                        });
                        ui.label(trf(
                            "download.info_formats",
                            &[
                                ("count", info.formats.len().to_string()),
                                (
                                    "resolution",
                                    max_h
                                        .map(|h| trf("fmt.height_p", &[("height", h.to_string())]))
                                        .unwrap_or_else(|| tr("common.unknown")),
                                ),
                                (
                                    "hdr",
                                    if hdr {
                                        tr("common.present")
                                    } else {
                                        tr("common.absent")
                                    },
                                ),
                                (
                                    "subtitles",
                                    if info.subtitle_langs.is_empty() {
                                        tr("common.none")
                                    } else {
                                        info.subtitle_langs.join(", ")
                                    },
                                ),
                            ],
                        ));
                        if self.state.settings.auto_setting {
                            let baseline = self
                                .state
                                .settings
                                .auto_baseline
                                .clone()
                                .unwrap_or_else(|| self.state.settings.format.clone());
                            if let Some(choice) = choose_format_auto(&info.formats, &baseline) {
                                ui.label(trf(
                                    "download.auto_choice",
                                    &[("summary", choice.summary.clone())],
                                ));
                            }
                        }
                    });
                });
            });
        }

        card(ui, |ui| {
            card_title(ui, Some("2"), &tr("download.settings_section"));
            self.format_controls(ui, "dl", false);

            // Auto-setting switch (snapshots baseline when turned ON).
            ui.horizontal(|ui| {
                ui.add_sized([190.0, 20.0], egui::Label::new(tr("download.auto_setting")));
                let mut auto = self.state.settings.auto_setting;
                if ui
                    .checkbox(&mut auto, tr("download.auto_setting_check"))
                    .changed()
                {
                    self.state.settings.auto_setting = auto;
                    if auto {
                        self.state.settings.auto_baseline =
                            Some(self.state.settings.format.clone());
                        self.set_message(tr("msg.auto_setting_enabled"));
                    }
                    self.mark_dirty();
                }
            });
            if self.state.settings.auto_setting {
                if let Some(base) = &self.state.settings.auto_baseline {
                    ui.label(
                        egui::RichText::new(trf(
                            "download.auto_baseline",
                            &[("summary", format_summary(base))],
                        ))
                        .weak()
                        .small(),
                    );
                }
            }

            if self.state.settings.mode == UiMode::Detail {
                section(ui, &tr("download.detail_section"));
                self.format_controls(ui, "dl-detail", true);
                self.detail_extra_controls(ui, "dl-detail");
            }
        });

        card(ui, |ui| {
            card_title(ui, Some("3"), &tr("settings_cat.save"));
            self.save_dir_control(ui);
        });

        section(ui, &tr("download.queue_section"));
        self.queue_rows(ui);
    }

    fn start_download(&mut self) {
        let raw_url = self.url.trim().to_string();
        if raw_url.is_empty() {
            self.set_message(tr("msg.enter_url"));
            return;
        }
        // Channel targets accept bare shorthand (@handle / handle /
        // UC... id); an unambiguous shorthand also switches a video
        // target to channel. Video/playlist inputs are unchanged.
        let url = match self.target {
            TargetKind::Channel | TargetKind::Periodic => match normalize_channel_input(&raw_url) {
                Ok(n) => {
                    self.url = n.clone();
                    n
                }
                Err(e) => {
                    self.set_message(display_text(&e));
                    return;
                }
            },
            TargetKind::Video => match normalize_channel_shorthand(&raw_url) {
                Some(n) if raw_url.starts_with('@') || is_bare_channel_id(&raw_url) => {
                    self.target = TargetKind::Channel;
                    self.url = n.clone();
                    n
                }
                _ => raw_url,
            },
            _ => raw_url,
        };
        if let Err(e) = validate_youtube_url(&url) {
            self.set_message(e);
            return;
        }
        // A cleared field means unset: fall back to the relative initial
        // default instead of blocking (and show it in the field again).
        if self.state.settings.save_dir.trim().is_empty() {
            self.state.settings.normalize_save_dir();
            self.mark_dirty();
        }
        match self.target {
            TargetKind::Video => {
                // Duplicate active job check.
                let vid = extract_video_id(&url);
                if let Some(vid) = &vid {
                    if self.state.queue.iter().any(|j| {
                        j.video_id.as_deref() == Some(vid.as_str())
                            && matches!(j.status, JobStatus::Queued | JobStatus::Running)
                    }) {
                        self.set_message(tr("msg.already_queued"));
                        return;
                    }
                }
                let mut job = Job::new_video(
                    &url,
                    self.state.settings.format.clone(),
                    &self.state.settings,
                    JobSource::Manual,
                );
                if let Some(info) = &self.info {
                    if self.fetched_url == url {
                        job.title = info.title.clone();
                        job.channel = info.channel.clone();
                        job.channel_handle = info.channel_handle.clone();
                        job.video_id = Some(info.id.clone());
                    }
                }
                if job.video_id.is_none() {
                    job.video_id = vid;
                }
                self.state.queue.push(job);
                self.set_message(tr("msg.added_to_queue"));
                self.mark_dirty();
                self.pump_queue();
            }
            TargetKind::Channel => {
                self.set_message(tr("msg.fetching_channel_list"));
                self.spawn_expand(url, JobSource::Channel, None, tr("msg.channel_bulk_label"));
            }
            TargetKind::Periodic => {
                let rid = self.register_periodic(
                    &url,
                    "",
                    self.state.settings.periodic_default_interval_hours,
                    true,
                );
                self.set_message(tr("msg.periodic_registered_starting"));
                self.spawn_expand(
                    url,
                    JobSource::Periodic,
                    Some(rid),
                    tr("msg.periodic_label"),
                );
            }
            TargetKind::Playlist => {
                self.set_message(tr("msg.fetching_playlist_list"));
                self.spawn_expand(url, JobSource::Channel, None, tr("msg.playlist_bulk_label"));
            }
            TargetKind::PlaylistPeriodic => {
                let rid = self.register_periodic(
                    &url,
                    "",
                    self.state.settings.periodic_default_interval_hours,
                    true,
                );
                self.set_message(tr("msg.periodic_registered_starting"));
                self.spawn_expand(
                    url,
                    JobSource::Periodic,
                    Some(rid),
                    tr("msg.periodic_label"),
                );
            }
        }
    }

    /// Create or update a periodic registration; returns its id.
    fn register_periodic(
        &mut self,
        url: &str,
        name: &str,
        interval_hours: u32,
        enabled: bool,
    ) -> String {
        // Store the canonical URL even when shorthand was entered.
        let normalized;
        let url = if is_playlist_url(url) {
            url
        } else {
            match normalize_channel_input(url) {
                Ok(n) => {
                    normalized = n;
                    &normalized
                }
                Err(_) => url,
            }
        };
        let key = normalize_registration_url_key(url);
        if let Some(reg) = self.state.channels.iter_mut().find(|c| {
            normalize_registration_url_key(&c.url) == key
                || same_channel_registration(&c.url, c.channel_id.as_deref(), url)
        }) {
            reg.interval_hours = interval_hours;
            reg.enabled = enabled;
            reg.format = self.state.settings.format.clone();
            reg.save_dir = self.state.settings.save_dir.clone();
            if !name.is_empty() {
                reg.name = name.to_string();
            }
            let id = reg.id.clone();
            self.mark_dirty();
            return id;
        }
        let now = chrono::Utc::now();
        let mut reg = ChannelRegistration::new(url.to_string(), &self.state.settings);
        if !name.is_empty() {
            reg.name = name.to_string();
        }
        reg.interval_hours = interval_hours;
        reg.enabled = enabled;
        reg.next_check_at = Some(next_check_time(interval_hours, now).to_rfc3339());
        reg.save_dir = self.state.settings.save_dir.clone();
        reg.format = self.state.settings.format.clone();
        let id = reg.id.clone();
        self.state.channels.push(reg);
        self.mark_dirty();
        id
    }
}

fn accent() -> egui::Color32 {
    egui::Color32::from_rgb(230, 33, 23)
}
fn status_color(s: JobStatus) -> egui::Color32 {
    match s {
        JobStatus::Running => egui::Color32::from_rgb(52, 152, 219),
        JobStatus::Queued => warn_color(),
        JobStatus::Paused => egui::Color32::from_rgb(140, 140, 140),
        JobStatus::Completed => ok_color(),
        JobStatus::Failed => error_color(),
        _ => egui::Color32::from_rgb(140, 140, 140),
    }
}

impl App {
    fn ui_channel(&mut self, ui: &mut egui::Ui) {
        let is_playlist = is_playlist_url(self.channel_url.trim());
        if is_playlist {
            section(ui, &tr("channel.playlist_title"));
            ui.label(tr("channel.playlist_description"));
        } else {
            section(ui, &tr("channel.title"));
            ui.label(tr("channel.description"));
        }
        ui.add_sized(
            [ui.available_width(), 28.0],
            egui::TextEdit::singleline(&mut self.channel_url).hint_text(tr("channel.input_hint")),
        );
        if let Some(collection) = &self.channel_collection {
            if !collection.title.is_empty() {
                ui.label(
                    egui::RichText::new(display_text(&collection.title))
                        .strong()
                        .size(15.0),
                );
            }
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !self.channel_loading,
                    egui::Button::new(tr("channel.fetch_list")),
                )
                .clicked()
            {
                self.spawn_channel_preview();
            }
            if self.channel_loading {
                ui.spinner();
                ui.label(tr("channel.fetching"));
            }
            ui.checkbox(
                &mut self.exclude_downloaded,
                tr("channel.exclude_downloaded"),
            );
            if ui.button(tr("channel.select_all")).clicked() {
                for (entry, checked) in &mut self.channel_entries {
                    if !(self.exclude_downloaded && self.state.archive.contains(&entry.video_id)) {
                        *checked = true;
                    }
                }
            }
            if ui.button(tr("channel.select_none")).clicked() {
                for (_, checked) in &mut self.channel_entries {
                    *checked = false;
                }
            }
        });
        if let Some(err) = &self.channel_error {
            ui.colored_label(error_color(), err);
        }
        let visible: Vec<usize> = self
            .channel_entries
            .iter()
            .enumerate()
            .filter(|(_, (e, _))| {
                !(self.exclude_downloaded && self.state.archive.contains(&e.video_id))
            })
            .map(|(i, _)| i)
            .collect();
        let selected_count = self
            .channel_entries
            .iter()
            .filter(|(e, c)| {
                *c && !(self.exclude_downloaded && self.state.archive.contains(&e.video_id))
            })
            .count();
        ui.label(trf(
            "channel.counts",
            &[
                ("total", self.channel_entries.len().to_string()),
                ("visible", visible.len().to_string()),
                ("selected", selected_count.to_string()),
                ("downloaded", self.state.archive.len().to_string()),
            ],
        ));
        let row_height = 24.0;
        egui::ScrollArea::vertical()
            .max_height((ui.available_height() - 90.0).max(160.0))
            .show_rows(ui, row_height, visible.len(), |ui, range| {
                for vi in range {
                    let idx = visible[vi];
                    let (entry, checked) = &mut self.channel_entries[idx];
                    ui.horizontal(|ui| {
                        ui.checkbox(checked, "");
                        ui.label(display_text(&format!(
                            "{}  ({})",
                            entry.title,
                            fmt_duration(entry.duration_secs)
                        )));
                        if self.state.archive.contains(&entry.video_id) {
                            ui.label(
                                egui::RichText::new(tr("channel.downloaded_badge"))
                                    .weak()
                                    .small(),
                            );
                        }
                    });
                }
            });
        ui.add_space(6.0);
        let btn = egui::Button::new(
            egui::RichText::new(trf(
                "channel.download_selected",
                &[("count", selected_count.to_string())],
            ))
            .strong()
            .color(egui::Color32::WHITE),
        )
        .fill(accent())
        .min_size(egui::vec2(300.0, 38.0));
        if ui.add_enabled(selected_count > 0, btn).clicked() {
            let entries: Vec<ChannelEntry> = self
                .channel_entries
                .iter()
                .filter(|(e, c)| {
                    *c && !(self.exclude_downloaded && self.state.archive.contains(&e.video_id))
                })
                .map(|(e, _)| e.clone())
                .collect();
            let mut collection = self.channel_collection.clone().unwrap_or_default();
            collection.entries = entries;
            let count =
                expand_collection_jobs(&collection, &mut self.state, JobSource::Channel, None);
            self.set_message(trf(
                "msg.channel_added_count",
                &[("count", count.to_string())],
            ));
            self.mark_dirty();
            self.pump_queue();
            self.tab = Tab::Queue;
        }
    }

    fn ui_periodic(&mut self, ui: &mut egui::Ui) {
        section(ui, &tr("periodic.title"));
        ui.label(tr("periodic.description"));
        labeled(ui, &tr("periodic.kind"), |ui| {
            ui.selectable_value(
                &mut self.periodic_kind,
                RegistrationKind::Channel,
                tr("enum.registration_kind.channel"),
            );
            ui.selectable_value(
                &mut self.periodic_kind,
                RegistrationKind::Playlist,
                tr("enum.registration_kind.playlist"),
            );
        });
        labeled(
            ui,
            &if self.periodic_kind == RegistrationKind::Playlist {
                tr("periodic.playlist_url")
            } else {
                tr("periodic.channel_url")
            },
            |ui| {
                ui.add_sized(
                    [420.0, 20.0],
                    egui::TextEdit::singleline(&mut self.periodic_url).hint_text(
                        if self.periodic_kind == RegistrationKind::Playlist {
                            "https://www.youtube.com/playlist?list=PL...".to_string()
                        } else {
                            tr("periodic.channel_input_hint")
                        },
                    ),
                );
            },
        );
        labeled(ui, &tr("periodic.name_optional"), |ui| {
            ui.add_sized(
                [320.0, 20.0],
                egui::TextEdit::singleline(&mut self.periodic_name),
            );
        });
        labeled(ui, &tr("periodic.interval"), |ui| {
            let opts: Vec<(u32, String, Option<String>)> = [1u32, 3, 6, 12, 24, 72, 168]
                .iter()
                .map(|h| {
                    let label = if *h >= 24 {
                        trf("opt.interval_days", &[("days", (h / 24).to_string())])
                    } else {
                        trf("opt.interval_hours", &[("hours", h.to_string())])
                    };
                    (*h, label, None)
                })
                .collect();
            combo(ui, "periodic-interval", &mut self.periodic_interval, &opts);
        });
        ui.horizontal(|ui| {
            ui.add_sized([190.0, 20.0], egui::Label::new(tr("periodic.enabled")));
            ui.checkbox(&mut self.periodic_enabled, tr("periodic.enable_check"));
        });
        if ui.button(tr("periodic.register")).clicked() {
            let raw_url = self.periodic_url.trim().to_string();
            // Channel kind accepts bare shorthand; playlist is unchanged.
            let normalized = match self.periodic_kind {
                RegistrationKind::Channel => normalize_channel_input(&raw_url),
                RegistrationKind::Playlist => {
                    if is_playlist_url(&raw_url) {
                        Ok(raw_url.clone())
                    } else {
                        Err(yvd_core::tr("core.native_not_playlist_url"))
                    }
                }
            };
            match normalized {
                Ok(url) => {
                    let name = self.periodic_name.clone();
                    let rid = self.register_periodic(
                        &url,
                        &name,
                        self.periodic_interval,
                        self.periodic_enabled,
                    );
                    self.set_message(tr("msg.periodic_registered_checking"));
                    self.spawn_expand(
                        url,
                        JobSource::Periodic,
                        Some(rid),
                        tr("msg.periodic_label"),
                    );
                    self.periodic_url.clear();
                    self.periodic_name.clear();
                }
                Err(e) => self.set_message(display_text(&e)),
            }
        }

        section(ui, &tr("periodic.registered_section"));
        if self.state.channels.is_empty() {
            ui.label(tr("periodic.no_registrations"));
            return;
        }
        let regs = self.state.channels.clone();
        for reg in regs {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    badge(
                        ui,
                        &display_text(&reg.kind.label()),
                        egui::Color32::from_rgb(52, 152, 219),
                    );
                    ui.label(egui::RichText::new(display_text(&reg.name)).strong());
                    let mut enabled = reg.enabled;
                    if ui.checkbox(&mut enabled, tr("periodic.enabled")).changed() {
                        if let Some(r) = self.state.channels.iter_mut().find(|c| c.id == reg.id) {
                            r.enabled = enabled;
                        }
                        self.mark_dirty();
                    }
                });
                ui.label(egui::RichText::new(&reg.url).small().weak());
                ui.label(trf(
                    "periodic.reg_meta",
                    &[
                        ("hours", reg.interval_hours.to_string()),
                        ("last", fmt_rfc3339_local(&reg.last_checked_at)),
                        ("next", fmt_rfc3339_local(&reg.next_check_at)),
                        ("downloaded", fmt_rfc3339_local(&reg.last_downloaded_at)),
                    ],
                ));
                ui.label(
                    egui::RichText::new(trf(
                        "periodic.reg_format",
                        &[
                            ("summary", format_summary(&reg.format)),
                            ("dir", reg.save_dir.clone()),
                        ],
                    ))
                    .small()
                    .weak(),
                );
                ui.horizontal(|ui| {
                    let busy = self.expanding_regs.contains(&reg.id);
                    if ui
                        .add_enabled(!busy, egui::Button::new(tr("periodic.check_now")))
                        .clicked()
                    {
                        self.spawn_expand(
                            reg.url.clone(),
                            JobSource::Periodic,
                            Some(reg.id.clone()),
                            tr("msg.periodic_label"),
                        );
                    }
                    if busy {
                        ui.spinner();
                        ui.label(tr("periodic.checking"));
                    }
                    if ui.button(tr("common.delete")).clicked() {
                        self.state.channels.retain(|c| c.id != reg.id);
                        self.mark_dirty();
                        self.set_message(tr("msg.periodic_deleted"));
                    }
                });
            });
        }
    }

    fn ui_queue(&mut self, ui: &mut egui::Ui) {
        section(ui, &tr("queue.title"));
        ui.horizontal(|ui| {
            let (mut q, mut r, mut done, mut failed) = (0, 0, 0, 0);
            for j in &self.state.queue {
                match j.status {
                    JobStatus::Queued => q += 1,
                    JobStatus::Running => r += 1,
                    JobStatus::Completed => done += 1,
                    JobStatus::Failed => failed += 1,
                    _ => {}
                }
            }
            badge(
                ui,
                &format!("{} {}", tr("status.running"), r),
                status_color(JobStatus::Running),
            );
            badge(
                ui,
                &format!("{} {}", tr("status.queued"), q),
                status_color(JobStatus::Queued),
            );
            badge(
                ui,
                &format!("{} {}", tr("status.completed"), done),
                status_color(JobStatus::Completed),
            );
            badge(
                ui,
                &format!("{} {}", tr("status.failed"), failed),
                status_color(JobStatus::Failed),
            );
            ui.label(trf(
                "queue.counts",
                &[
                    ("running", r.to_string()),
                    ("queued", q.to_string()),
                    ("done", done.to_string()),
                    ("failed", failed.to_string()),
                ],
            ));
            if ui.button(tr("queue.clear_finished")).clicked() {
                self.state.queue.retain(|j| {
                    matches!(
                        j.status,
                        JobStatus::Queued | JobStatus::Running | JobStatus::Paused
                    )
                });
                self.mark_dirty();
            }
        });
        ui.add_space(6.0);
        self.queue_rows(ui);
    }

    fn ui_history(&mut self, ui: &mut egui::Ui) {
        section(ui, &tr("history.title"));
        ui.horizontal(|ui| {
            ui.label(trf(
                "common.count_items",
                &[("count", self.history.len().to_string())],
            ));
            if ui.button(tr("history.delete_all")).clicked() {
                self.history.clear();
                self.mark_dirty();
                self.set_message(tr("msg.history_deleted"));
            }
            if ui.button(tr("history.open_save_folder")).clicked() {
                let dir = resolve_save_dir(&self.state.settings.save_dir);
                let _ = std::fs::create_dir_all(&dir);
                open_in_explorer(&dir);
            }
        });
        ui.add_space(6.0);
        if self.history.is_empty() {
            ui.label(tr("history.empty"));
            return;
        }
        let total = self.history.len();
        let row_height = 52.0;
        egui::ScrollArea::vertical()
            .max_height((ui.available_height() - 20.0).max(160.0))
            .show_rows(ui, row_height, total, |ui, range| {
                for i in range {
                    let e = &self.history[total - 1 - i];
                    ui.horizontal(|ui| {
                        badge(ui, &e.result, egui::Color32::from_rgb(52, 152, 219));
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(display_text(&e.title)).strong());
                            ui.label(
                                egui::RichText::new(display_text(&format!(
                                    "{} / {} / {} / {}",
                                    fmt_rfc3339_local(&e.finished_at),
                                    e.channel,
                                    e.format_summary,
                                    fmt_bytes(e.file_size)
                                )))
                                .small()
                                .weak(),
                            );
                        });
                        if let Some(out) = &e.output_path {
                            if ui.button(tr("history.open_folder")).clicked() {
                                open_in_explorer(Path::new(out));
                            }
                        }
                    });
                    ui.separator();
                }
            });
    }
}

impl App {
    fn ui_engine(&mut self, ui: &mut egui::Ui) {
        section(ui, &tr("engine.title"));
        ui.label(tr("engine.description"));
        ui.add_space(4.0);
        if let Some(st) = &self.engine_status {
            let row = |ui: &mut egui::Ui, name: &str, slot: &Option<EngineSlotInfo>| {
                labeled(ui, name, |ui| match slot {
                    Some(info) => {
                        ui.label(trf(
                            "engine.slot_value",
                            &[
                                (
                                    "version",
                                    info.version
                                        .clone()
                                        .unwrap_or_else(|| tr("engine.version_unknown")),
                                ),
                                ("path", info.path.display().to_string()),
                            ],
                        ));
                    }
                    None => {
                        ui.label(tr("common.none"));
                    }
                });
            };
            row(ui, &tr("engine.current"), &st.current);
            row(ui, &tr("engine.previous"), &st.previous);
            row(ui, &tr("engine.experimental"), &st.experimental);
            labeled(ui, &tr("engine.path_engine"), |ui| {
                match &st.path_fallback {
                    Some(p) => {
                        ui.label(p.display().to_string());
                    }
                    None => {
                        ui.label(tr("common.none"));
                    }
                }
            });
        } else {
            ui.label(tr("engine.loading_info"));
        }
        if self.engine_path().is_none() {
            ui.colored_label(error_color(), tr("engine.not_found_hint"));
        }
        ui.add_space(6.0);
        labeled(ui, &tr("engine.update_channel"), |ui| {
            let mut ch = self.state.settings.engine_channel;
            if combo(
                ui,
                "engine-channel",
                &mut ch,
                &simple_options(
                    &[EngineChannel::Stable, EngineChannel::Experimental],
                    channel_label,
                ),
            ) {
                self.state.settings.engine_channel = ch;
                self.mark_dirty();
            }
        });
        let busy = self.engine_busy.is_some();
        let running = !self.running.is_empty();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!busy, egui::Button::new(tr("engine.check_update")))
                .clicked()
            {
                self.spawn_engine_check();
            }
            if ui
                .add_enabled(
                    !busy && !running,
                    egui::Button::new(tr("engine.update_now")),
                )
                .on_disabled_hover_text(if running {
                    tr("engine.cannot_update_while_downloading")
                } else {
                    tr("engine.busy")
                })
                .clicked()
            {
                self.spawn_engine_action(tr("msg.engine_update_label"), EngineAction::Update);
            }
            let has_prev = self
                .engine_status
                .as_ref()
                .map(|s| s.previous.is_some())
                .unwrap_or(false);
            if ui
                .add_enabled(
                    !busy && !running && has_prev,
                    egui::Button::new(tr("engine.rollback")),
                )
                .clicked()
            {
                self.spawn_engine_action(tr("msg.engine_rollback_label"), EngineAction::Rollback);
            }
            let has_exp = self
                .engine_status
                .as_ref()
                .map(|s| s.experimental.is_some())
                .unwrap_or(false);
            if ui
                .add_enabled(
                    !busy && !running && has_exp,
                    egui::Button::new(tr("engine.promote")),
                )
                .clicked()
            {
                self.spawn_engine_action(tr("msg.engine_promote_label"), EngineAction::Promote);
            }
            if ui.button(tr("common.redetect")).clicked() {
                self.refresh_engine_status();
                self.refresh_ffmpeg();
            }
        });
        if let Some(busy_text) = &self.engine_busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(busy_text);
            });
        }
        if !self.engine_message.is_empty() {
            ui.label(&self.engine_message);
        }
        ui.add_space(4.0);
        let mut auto_check = self.state.settings.auto_engine_check;
        if ui
            .checkbox(&mut auto_check, tr("engine.auto_check"))
            .changed()
        {
            self.state.settings.auto_engine_check = auto_check;
            self.mark_dirty();
        }
        let mut auto_update = self.state.settings.auto_engine_update;
        if ui
            .checkbox(&mut auto_update, tr("engine.auto_update_long"))
            .changed()
        {
            self.state.settings.auto_engine_update = auto_update;
            self.mark_dirty();
        }

        section(ui, &tr("common.ffmpeg"));
        match &self.ffmpeg {
            Some(p) => {
                ui.label(trf(
                    "engine.ffmpeg_detected",
                    &[("path", p.display().to_string())],
                ));
            }
            None => {
                ui.colored_label(warn_color(), tr("engine.ffmpeg_missing"));
                ui.label(tr("engine.ffmpeg_install_hint"));
            }
        }
        labeled(ui, &tr("engine.ffmpeg_path"), |ui| {
            let mut p = self.state.settings.ffmpeg_path.clone();
            if ui
                .add_sized([380.0, 20.0], egui::TextEdit::singleline(&mut p))
                .changed()
            {
                self.state.settings.ffmpeg_path = p;
                self.mark_dirty();
            }
            if ui.button(tr("common.browse")).clicked() {
                if let Some(f) = rfd::FileDialog::new()
                    .add_filter(tr("engine.executable_filter"), &["exe"])
                    .pick_file()
                {
                    self.state.settings.ffmpeg_path = f.to_string_lossy().into_owned();
                    self.mark_dirty();
                    self.refresh_ffmpeg();
                }
            }
            if ui.button(tr("common.redetect")).clicked() {
                self.refresh_ffmpeg();
            }
        });
    }

    fn ui_browser(&mut self, ui: &mut egui::Ui) {
        section(ui, &tr("browser.title"));
        ui.label(tr("browser.description"));
        ui.add_space(4.0);
        if let Some(st) = &self.browser_status {
            labeled(ui, &tr("common.chrome"), |ui| {
                if st.chrome_registered {
                    ui.colored_label(ok_color(), tr("common.registered"));
                } else {
                    ui.colored_label(warn_color(), tr("common.unregistered"));
                }
            });
            labeled(ui, &tr("common.firefox"), |ui| {
                if st.firefox_registered {
                    ui.colored_label(ok_color(), tr("common.registered"));
                } else {
                    ui.colored_label(warn_color(), tr("common.unregistered"));
                }
            });
            labeled(ui, &tr("browser.manifest_dir"), |ui| {
                ui.label(st.manifest_dir.display().to_string());
            });
        }
        ui.label(tr("browser.hkcu_note"));
        ui.horizontal(|ui| {
            if ui.button(tr("browser.register")).clicked() {
                let host_exe = native_host_exe_path();
                match register_native_host(&host_exe, &self.paths) {
                    Ok(lines) => {
                        self.browser_message = lines.join("\n");
                        self.set_message(tr("msg.browser_registered"));
                    }
                    Err(e) => {
                        self.browser_message =
                            trf("msg.browser_register_failed", &[("error", e.to_string())]);
                    }
                }
                self.browser_status = Some(native_host_status(&self.paths));
            }
            if ui.button(tr("browser.unregister")).clicked() {
                match unregister_native_host(&self.paths) {
                    Ok(lines) => {
                        self.browser_message = lines.join("\n");
                        self.set_message(tr("msg.browser_unregistered"));
                    }
                    Err(e) => {
                        self.browser_message =
                            trf("msg.browser_unregister_failed", &[("error", e.to_string())]);
                    }
                }
                self.browser_status = Some(native_host_status(&self.paths));
            }
            if ui.button(tr("browser.recheck")).clicked() {
                self.browser_status = Some(native_host_status(&self.paths));
            }
        });
        if !self.browser_message.is_empty() {
            ui.label(&self.browser_message);
        }

        section(ui, &tr("browser.install_steps"));
        let (chrome_dir, firefox_dir) = extension_dirs();
        let version = version_folder_name();
        ui.label(egui::RichText::new(tr("common.chrome")).strong());
        ui.label(trf(
            "browser.chrome_steps",
            &[
                ("path", chrome_dir.display().to_string()),
                ("version", version.clone()),
            ],
        ));
        ui.add_space(4.0);
        ui.label(egui::RichText::new(tr("common.firefox")).strong());
        ui.label(trf(
            "browser.firefox_steps",
            &[
                ("path", firefox_dir.display().to_string()),
                ("version", version.clone()),
            ],
        ));
        ui.add_space(4.0);
        ui.label(tr("browser.how_it_works"));
    }
}

fn native_host_exe_path() -> PathBuf {
    let name = if cfg!(windows) {
        "YouTubeVideoDownloaderNativeHost.exe"
    } else {
        "YouTubeVideoDownloaderNativeHost"
    };
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(name)))
        .unwrap_or_else(|| PathBuf::from(name))
}

/// Version folder name derived from the running exe's parent folder
/// (e.g. "v2" in <root>/Windows/v2/<exe>, or "Github v1" in
/// <root>/Windows/Github v1/<exe>), so the browser-linkage guidance
/// points at the sibling Chrome/<same name> and Firefox/<same name>
/// folders across versioned deliveries. Any non-empty folder name is
/// used as-is; only a missing/unreadable exe path falls back.
fn version_folder_name() -> String {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(name) = exe
            .parent()
            .and_then(|d| d.file_name())
            .and_then(|n| n.to_str())
        {
            if !name.trim().is_empty() {
                return name.to_string();
            }
        }
    }
    "Github v1".to_string()
}

/// Extension folders relative to the app layout:
/// <root>/Windows/<version>/<exe>, <root>/Chrome/<version>,
/// <root>/Firefox/<version>
fn extension_dirs() -> (PathBuf, PathBuf) {
    let version = version_folder_name();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let root = dir.join("..").join("..");
            return (
                root.join("Chrome").join(&version),
                root.join("Firefox").join(&version),
            );
        }
    }
    (
        PathBuf::from(format!(r"..\..\Chrome\{version}")),
        PathBuf::from(format!(r"..\..\Firefox\{version}")),
    )
}

impl App {
    fn ui_settings(&mut self, ui: &mut egui::Ui) {
        section(ui, "Settings");
        ui.horizontal(|ui| {
            if ui.button(tr("settings.export_json")).clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("youtube-video-downloader-settings.json")
                    .add_filter(tr("settings.json_filter"), &["json"])
                    .save_file()
                {
                    match serde_json::to_string_pretty(&self.state.settings) {
                        Ok(text) => match yvd_core::atomic_write(&path, text.as_bytes()) {
                            Ok(()) => self.set_message(trf(
                                "msg.settings_saved",
                                &[("path", path.display().to_string())],
                            )),
                            Err(e) => self.set_message(trf(
                                "msg.settings_save_failed",
                                &[("error", e.to_string())],
                            )),
                        },
                        Err(e) => self.set_message(trf(
                            "msg.settings_convert_failed",
                            &[("error", e.to_string())],
                        )),
                    }
                }
            }
            if ui.button(tr("settings.import_json")).clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter(tr("settings.json_filter"), &["json"])
                    .pick_file()
                {
                    match std::fs::read_to_string(&path)
                        .map_err(|e| e.to_string())
                        .and_then(|t| {
                            serde_json::from_str::<Settings>(&t).map_err(|e| e.to_string())
                        }) {
                        Ok(mut imported) => {
                            // Keep the lawful-use acknowledgement from this install.
                            imported.lawful_notice_acknowledged =
                                self.state.settings.lawful_notice_acknowledged;
                            // An imported empty save folder means unset:
                            // use the relative initial default, same as load.
                            imported.normalize_save_dir();
                            self.state.settings = imported;
                            let language = self.state.settings.language;
                            set_global_language(language);
                            self.i18n = Translations::load(language);
                            self.applied_theme = None;
                            self.refresh_ffmpeg();
                            self.mark_dirty();
                            self.set_message(tr("msg.settings_imported"));
                        }
                        Err(e) => self.set_message(trf(
                            "msg.settings_import_failed",
                            &[("error", e.to_string())],
                        )),
                    }
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(190.0);
                for cat in SettingsCategory::ALL {
                    let resp = ui.add_sized(
                        [ui.available_width(), 32.0],
                        egui::Button::selectable(self.settings_category == cat, cat.label()),
                    );
                    if resp.clicked() {
                        self.settings_category = cat;
                    }
                    ui.add_space(2.0);
                }
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 8.0).max(320.0));
                egui::ScrollArea::vertical()
                    .max_height((ui.available_height() - 10.0).max(200.0))
                    .show(ui, |ui| {
                        card(ui, |ui| {
                            self.ui_settings_category(ui);
                        });
                    });
            });
        });
    }

    fn ui_settings_category(&mut self, ui: &mut egui::Ui) {
        match self.settings_category {
            SettingsCategory::General => {
                section(ui, &tr("settings_cat.general"));
                // Language selector: the label is always exactly "Language"
                // (English) so it can be found in any locale. Options are
                // System language, then 日本語, then speaker-count order
                // with native names. Applies immediately and persists.
                labeled(ui, "Language", |ui| {
                    let current = self.state.settings.language;
                    let display = |setting: LanguageSetting| match setting {
                        LanguageSetting::System => tr("settings.system_language"),
                        LanguageSetting::Locale(code) => locale_info(code)
                            .map(|info| display_text(info.native_name))
                            .unwrap_or_else(|| code.to_string()),
                    };
                    let mut chosen: Option<LanguageSetting> = None;
                    egui::ComboBox::from_id_salt("settings-language")
                        .selected_text(display(current))
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            for option in LanguageSetting::all_options() {
                                if ui
                                    .selectable_label(current == option, display(option))
                                    .clicked()
                                {
                                    chosen = Some(option);
                                }
                            }
                        });
                    if let Some(setting) = chosen {
                        if setting != current {
                            self.apply_language(setting);
                        }
                    }
                });
                ui.label(
                    egui::RichText::new(tr("settings.language_hint"))
                        .weak()
                        .small(),
                );
                labeled(ui, &tr("settings.display_mode"), |ui| {
                    let mut mode = self.state.settings.mode;
                    if ui
                        .selectable_value(&mut mode, UiMode::Simple, tr("mode.simple"))
                        .changed()
                        || ui
                            .selectable_value(&mut mode, UiMode::Detail, tr("mode.detail"))
                            .changed()
                    {
                        self.state.settings.mode = mode;
                        self.mark_dirty();
                    }
                });
                labeled(ui, &tr("settings.theme"), |ui| {
                    let mut theme = self.state.settings.theme;
                    if ui
                        .selectable_value(&mut theme, ThemeChoice::Dark, tr("theme.dark"))
                        .changed()
                        || ui
                            .selectable_value(&mut theme, ThemeChoice::Light, tr("theme.light"))
                            .changed()
                    {
                        self.state.settings.theme = theme;
                        self.mark_dirty();
                    }
                });
                ui.add_space(6.0);
                ui.label(egui::RichText::new(tr("lawful.title")).strong());
                ui.label(tr("lawful.notice"));
                ui.add_space(6.0);
                if ui.button(tr("settings.open_data_folder")).clicked() {
                    open_in_explorer(&self.paths.data_dir);
                }
            }
            SettingsCategory::Login => {
                section(ui, &tr("login.title"));
                ui.label(tr("login.description"));
                ui.add_space(4.0);
                labeled(ui, &tr("login.method"), |ui| {
                    let mut v = self.state.settings.auth_mode;
                    if combo(
                        ui,
                        "settings-auth-mode",
                        &mut v,
                        &simple_options(
                            &[AuthMode::None, AuthMode::CookiesFile, AuthMode::Browser],
                            auth_mode_label,
                        ),
                    ) {
                        self.state.settings.auth_mode = v;
                        self.mark_dirty();
                    }
                });
                match self.state.settings.auth_mode {
                    AuthMode::CookiesFile => {
                        labeled(ui, &tr("login.cookies_file"), |ui| {
                            let mut path = self.state.settings.cookies_file_path.clone();
                            if ui
                                .add_sized([360.0, 20.0], egui::TextEdit::singleline(&mut path))
                                .changed()
                            {
                                self.state.settings.cookies_file_path = path;
                                self.mark_dirty();
                            }
                            if ui.button(tr("common.browse")).clicked() {
                                if let Some(picked) = rfd::FileDialog::new()
                                    .add_filter("cookies.txt", &["txt"])
                                    .pick_file()
                                {
                                    self.state.settings.cookies_file_path =
                                        picked.to_string_lossy().into_owned();
                                    self.mark_dirty();
                                }
                            }
                        });
                    }
                    AuthMode::Browser => {
                        labeled(ui, &tr("login.browser"), |ui| {
                            let mut v = self.state.settings.cookies_browser;
                            if combo(
                                ui,
                                "settings-cookies-browser",
                                &mut v,
                                &simple_options(CookieBrowser::all(), cookie_browser_label),
                            ) {
                                self.state.settings.cookies_browser = v;
                                self.mark_dirty();
                            }
                        });
                    }
                    AuthMode::None => {}
                }
                labeled(ui, &tr("login.status"), |ui| {
                    ui.label(AuthConfig::from_settings(&self.state.settings).status_text());
                });
                ui.add_space(6.0);
                ui.label(tr("login.howto"));
                ui.add_space(4.0);
                ui.label(egui::RichText::new(tr("login.note")).color(warn_color()));
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(tr("login.no_password_note"))
                        .weak()
                        .small(),
                );
            }
            SettingsCategory::Download => {
                section(ui, &tr("settings_cat.download"));
                ui.horizontal(|ui| {
                    ui.add_sized([190.0, 20.0], egui::Label::new(""));
                    let mut v = self.state.settings.channel_include_shorts;
                    if ui.checkbox(&mut v, tr("settings.include_shorts")).changed() {
                        self.state.settings.channel_include_shorts = v;
                        self.mark_dirty();
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_sized([190.0, 20.0], egui::Label::new(""));
                    let mut v = self.state.settings.channel_include_streams;
                    if ui
                        .checkbox(&mut v, tr("settings.include_streams"))
                        .changed()
                    {
                        self.state.settings.channel_include_streams = v;
                        self.mark_dirty();
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_sized([190.0, 20.0], egui::Label::new(""));
                    let mut v = self.state.settings.live_from_start;
                    if ui
                        .checkbox(&mut v, tr("settings.live_from_start"))
                        .changed()
                    {
                        self.state.settings.live_from_start = v;
                        self.mark_dirty();
                    }
                });
                ui.label(egui::RichText::new(tr("settings.live_note")).weak().small());
                self.detail_extra_controls(ui, "settings-dl");
            }
            SettingsCategory::Quality => {
                section(ui, &tr("settings_cat.quality"));
                self.format_controls(ui, "settings-quality", true);
                ui.horizontal(|ui| {
                    ui.add_sized([190.0, 20.0], egui::Label::new(tr("download.auto_setting")));
                    let mut auto = self.state.settings.auto_setting;
                    if ui
                        .checkbox(&mut auto, tr("download.auto_setting_check"))
                        .changed()
                    {
                        self.state.settings.auto_setting = auto;
                        if auto {
                            self.state.settings.auto_baseline =
                                Some(self.state.settings.format.clone());
                        }
                        self.mark_dirty();
                    }
                });
            }
            SettingsCategory::Save => {
                section(ui, &tr("settings_cat.save"));
                self.save_dir_control(ui);
                labeled(ui, &tr("detail.folder_structure"), |ui| {
                    let mut v = self.state.settings.folder_structure;
                    if combo(
                        ui,
                        "settings-folder",
                        &mut v,
                        &simple_options(
                            &[
                                FolderStructure::Flat,
                                FolderStructure::ByChannel,
                                FolderStructure::ByChannelYear,
                            ],
                            folder_label,
                        ),
                    ) {
                        self.state.settings.folder_structure = v;
                        self.mark_dirty();
                    }
                });
                labeled(ui, &tr("settings.folder_name_mode"), |ui| {
                    let mut v = self.state.settings.folder_name_mode;
                    if combo(
                        ui,
                        "settings-folder-name-mode",
                        &mut v,
                        &simple_options(
                            &[FolderNameMode::ChannelName, FolderNameMode::Handle],
                            folder_name_mode_label,
                        ),
                    ) {
                        self.state.settings.folder_name_mode = v;
                        self.mark_dirty();
                    }
                });
                ui.horizontal(|ui| {
                    ui.add_sized([190.0, 20.0], egui::Label::new(""));
                    let mut group = self.state.settings.group_single_by_channel;
                    if ui
                        .checkbox(&mut group, tr("settings.group_single"))
                        .changed()
                    {
                        self.state.settings.group_single_by_channel = group;
                        self.mark_dirty();
                    }
                });
                ui.label(
                    egui::RichText::new(tr("settings.group_note"))
                        .weak()
                        .small(),
                );
                labeled(ui, &tr("detail.filename_template"), |ui| {
                    let mut t = self.state.settings.filename_template.clone();
                    if ui
                        .add_sized([320.0, 20.0], egui::TextEdit::singleline(&mut t))
                        .changed()
                    {
                        self.state.settings.filename_template = t;
                        self.mark_dirty();
                    }
                });
                let preview = render_filename(
                    &self.state.settings.filename_template,
                    &tr("common.sample_title"),
                    &tr("common.sample_channel"),
                    Some("20261216"),
                    "dQw4w9WgXcQ",
                    Some("1080p"),
                    Some("avc1"),
                );
                ui.label(
                    egui::RichText::new(trf(
                        "settings.filename_preview",
                        &[("preview", preview.clone())],
                    ))
                    .weak()
                    .small(),
                );
                ui.label(
                    egui::RichText::new(tr("settings.template_tokens_hint"))
                        .weak()
                        .small(),
                );
            }
            SettingsCategory::Engine => {
                section(ui, &tr("settings_cat.engine"));
                labeled(ui, &tr("engine.current"), |ui| {
                    ui.label(self.engine_version_text());
                });
                labeled(ui, &tr("common.ffmpeg"), |ui| match &self.ffmpeg {
                    Some(p) => {
                        ui.label(p.display().to_string());
                    }
                    None => {
                        ui.label(tr("common.not_detected"));
                    }
                });
                labeled(ui, &tr("settings.ffmpeg_path_auto"), |ui| {
                    let mut p = self.state.settings.ffmpeg_path.clone();
                    if ui
                        .add_sized([360.0, 20.0], egui::TextEdit::singleline(&mut p))
                        .changed()
                    {
                        self.state.settings.ffmpeg_path = p;
                        self.mark_dirty();
                    }
                    if ui.button(tr("common.redetect")).clicked() {
                        self.refresh_ffmpeg();
                    }
                });
                if ui.button(tr("settings.open_engine_tab")).clicked() {
                    self.tab = Tab::Engine;
                }
            }
            SettingsCategory::AutoUpdate => {
                section(ui, &tr("settings_cat.auto_update"));
                labeled(ui, &tr("engine.update_channel"), |ui| {
                    let mut ch = self.state.settings.engine_channel;
                    if combo(
                        ui,
                        "settings-engine-channel",
                        &mut ch,
                        &simple_options(
                            &[EngineChannel::Stable, EngineChannel::Experimental],
                            channel_label,
                        ),
                    ) {
                        self.state.settings.engine_channel = ch;
                        self.mark_dirty();
                    }
                });
                let mut auto_check = self.state.settings.auto_engine_check;
                if ui
                    .checkbox(&mut auto_check, tr("settings.auto_update_check"))
                    .changed()
                {
                    self.state.settings.auto_engine_check = auto_check;
                    self.mark_dirty();
                }
                let mut auto_update = self.state.settings.auto_engine_update;
                if ui
                    .checkbox(&mut auto_update, tr("settings.auto_update"))
                    .changed()
                {
                    self.state.settings.auto_engine_update = auto_update;
                    self.mark_dirty();
                }
                ui.label(tr("settings.update_note"));
            }
            SettingsCategory::Periodic => {
                section(ui, &tr("periodic.title"));
                labeled(ui, &tr("settings.default_interval"), |ui| {
                    let mut v = self.state.settings.periodic_default_interval_hours;
                    let opts: Vec<(u32, String, Option<String>)> = [1u32, 3, 6, 12, 24, 72, 168]
                        .iter()
                        .map(|h| {
                            let label = if *h >= 24 {
                                trf("opt.interval_days", &[("days", (h / 24).to_string())])
                            } else {
                                trf("opt.interval_hours", &[("hours", h.to_string())])
                            };
                            (*h, label, None)
                        })
                        .collect();
                    if combo(ui, "settings-periodic-interval", &mut v, &opts) {
                        self.state.settings.periodic_default_interval_hours = v;
                        self.periodic_interval = v;
                        self.mark_dirty();
                    }
                });
                ui.label(trf(
                    "settings.registered_channels",
                    &[("count", self.state.channels.len().to_string())],
                ));
                if ui.button(tr("settings.open_periodic_tab")).clicked() {
                    self.tab = Tab::Periodic;
                }
            }
            SettingsCategory::Browser => {
                section(ui, &tr("browser.title"));
                if let Some(st) = &self.browser_status {
                    labeled(ui, &tr("common.chrome"), |ui| {
                        ui.label(if st.chrome_registered {
                            tr("common.registered")
                        } else {
                            tr("common.unregistered")
                        });
                    });
                    labeled(ui, &tr("common.firefox"), |ui| {
                        ui.label(if st.firefox_registered {
                            tr("common.registered")
                        } else {
                            tr("common.unregistered")
                        });
                    });
                }
                if ui.button(tr("settings.open_browser_tab")).clicked() {
                    self.tab = Tab::Browser;
                }
            }
            SettingsCategory::History => {
                section(ui, &tr("settings_cat.history"));
                ui.label(trf(
                    "settings.history_count",
                    &[("count", self.history.len().to_string())],
                ));
                ui.label(trf(
                    "settings.archive_count",
                    &[("count", self.state.archive.len().to_string())],
                ));
                if ui.button(tr("history.delete_all")).clicked() {
                    self.history.clear();
                    self.mark_dirty();
                }
                if ui.button(tr("settings.open_history_tab")).clicked() {
                    self.tab = Tab::History;
                }
            }
            SettingsCategory::Diagnostics => {
                section(ui, &tr("settings_cat.diagnostics"));
                labeled(ui, &tr("settings.app_version"), |ui| {
                    ui.label(env!("CARGO_PKG_VERSION"));
                });
                labeled(ui, &tr("settings.engine_version"), |ui| {
                    ui.label(self.engine_version_text());
                });
                labeled(ui, &tr("common.ffmpeg"), |ui| match &self.ffmpeg {
                    Some(p) => {
                        ui.label(p.display().to_string());
                    }
                    None => {
                        ui.label(tr("common.not_detected"));
                    }
                });
                labeled(ui, &tr("settings.data_folder"), |ui| {
                    ui.label(self.paths.data_dir.display().to_string());
                });
                labeled(ui, &tr("settings.engine_folder"), |ui| {
                    ui.label(self.paths.engines_dir.display().to_string());
                });
                labeled(ui, &tr("settings.temp_folder"), |ui| {
                    ui.label(self.paths.temp_root.display().to_string());
                });
                labeled(ui, &tr("settings.log_folder"), |ui| {
                    ui.label(self.paths.logs_dir.display().to_string());
                });
                ui.horizontal(|ui| {
                    if ui.button(tr("settings.open_data_folder")).clicked() {
                        open_in_explorer(&self.paths.data_dir);
                    }
                    if ui.button(tr("settings.open_log_folder")).clicked() {
                        let _ = std::fs::create_dir_all(&self.paths.logs_dir);
                        open_in_explorer(&self.paths.logs_dir);
                    }
                });
                ui.add_space(6.0);
                ui.label(egui::RichText::new(tr("lawful.title")).strong());
                ui.label(tr("lawful.notice"));
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Frame
// ---------------------------------------------------------------------------

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_messages();
        self.tick(ctx);
        if self.social_textures.is_none() {
            self.social_textures = Some(load_social_textures(ctx));
        }
        if let Some((w, h, rgba)) = self.pending_thumb.take() {
            let image = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
            self.thumb_texture =
                Some(ctx.load_texture("thumbnail", image, egui::TextureOptions::LINEAR));
        }
        // Font fallback order depends on the display locale (see
        // install_fonts); reinstall when the language changes.
        if self.fonts_locale.as_deref() != Some(self.i18n.locale()) {
            self.fonts_locale = Some(self.i18n.locale().to_string());
            install_fonts(ctx, self.i18n.locale());
        }
        // Theme
        if self.applied_theme != Some(self.state.settings.theme) {
            self.applied_theme = Some(self.state.settings.theme);
            apply_theme(ctx, self.state.settings.theme);
        }

        // Top bar: title + simple/detail toggle (always visible) + engine dot.
        egui::TopBottomPanel::top("topbar").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                egui::Frame::new()
                    .fill(accent())
                    .corner_radius(7)
                    .inner_margin(egui::Margin::symmetric(9, 3))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("\u{25b6}")
                                .strong()
                                .color(egui::Color32::WHITE),
                        );
                    });
                ui.label(
                    egui::RichText::new("YouTube Video Downloader")
                        .strong()
                        .size(17.0),
                );
                ui.label(
                    egui::RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                        .small()
                        .weak(),
                );
                ui.add_space(16.0);
                let mut mode = self.state.settings.mode;
                let before = mode;
                egui::Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        ui.visuals().widgets.noninteractive.bg_stroke.color,
                    ))
                    .corner_radius(9)
                    .inner_margin(egui::Margin::symmetric(4, 2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut mode, UiMode::Simple, tr("mode.simple"));
                            ui.selectable_value(&mut mode, UiMode::Detail, tr("mode.detail"));
                        });
                    });
                if mode != before {
                    self.state.settings.mode = mode;
                    self.mark_dirty();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if self.engine_path().is_some() {
                        ui.colored_label(
                            ok_color(),
                            trf(
                                "topbar.engine_ok",
                                &[("version", self.engine_version_text())],
                            ),
                        );
                    } else {
                        ui.colored_label(error_color(), tr("topbar.engine_missing"));
                    }
                });
            });
            ui.add_space(4.0);
        });

        // Bottom status bar.
        egui::TopBottomPanel::bottom("statusbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let (mut q, mut r, mut done, mut failed) = (0, 0, 0, 0);
                for j in &self.state.queue {
                    match j.status {
                        JobStatus::Queued => q += 1,
                        JobStatus::Running => r += 1,
                        JobStatus::Completed => done += 1,
                        JobStatus::Failed => failed += 1,
                        _ => {}
                    }
                }
                ui.label(trf(
                    "statusbar.summary",
                    &[
                        ("engine", self.engine_version_text()),
                        (
                            "ffmpeg",
                            if self.ffmpeg.is_some() {
                                tr("common.present")
                            } else {
                                tr("common.absent")
                            },
                        ),
                        ("running", r.to_string()),
                        ("queued", q.to_string()),
                        ("done", done.to_string()),
                        ("failed", failed.to_string()),
                    ],
                ));
                if !self.message.is_empty() {
                    ui.separator();
                    ui.label(egui::RichText::new(&self.message).weak());
                }
                // Current locale, unobtrusive on the right.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(self.i18n.locale().to_string())
                            .small()
                            .color(ui.visuals().weak_text_color()),
                    );
                });
            });
        });

        // Fixed action bar (download tab only), above the status bar.
        if self.tab == Tab::Download {
            egui::TopBottomPanel::bottom("actionbar").show(ctx, |ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    // Align with the central panel, past the sidebar.
                    ui.add_space(216.0);
                    self.ui_start_action(ui);
                });
                ui.add_space(6.0);
            });
        }

        // Left navigation: category list with count badges; engine/login
        // status and social icons pinned at the bottom.
        egui::SidePanel::left("nav")
            .resizable(false)
            .exact_width(200.0)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                let queue_active = self
                    .state
                    .queue
                    .iter()
                    .filter(|j| {
                        matches!(
                            j.status,
                            JobStatus::Running | JobStatus::Queued | JobStatus::Paused
                        )
                    })
                    .count();
                for tab in [
                    Tab::Download,
                    Tab::Channel,
                    Tab::Periodic,
                    Tab::Queue,
                    Tab::History,
                    Tab::Engine,
                    Tab::Browser,
                    Tab::Settings,
                ] {
                    let count = match tab {
                        Tab::Queue => queue_active,
                        Tab::Periodic => self.state.channels.len(),
                        Tab::History => self.history.len(),
                        Tab::Channel => self.channel_entries.len(),
                        _ => 0,
                    };
                    let selected = self.tab == tab;
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 38.0),
                        egui::Sense::click(),
                    );
                    if ui.is_rect_visible(rect) {
                        let visuals = ui.visuals().clone();
                        let fill = if selected {
                            egui::Color32::from_rgba_unmultiplied(
                                230,
                                33,
                                23,
                                if visuals.dark_mode { 52 } else { 30 },
                            )
                        } else if resp.hovered() {
                            visuals.widgets.hovered.weak_bg_fill
                        } else {
                            egui::Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(rect, 8.0, fill);
                        if selected {
                            let bar = egui::Rect::from_min_size(
                                rect.min + egui::vec2(0.0, 7.0),
                                egui::vec2(4.0, rect.height() - 14.0),
                            );
                            ui.painter().rect_filled(bar, 2.0, accent());
                        }
                        ui.painter().text(
                            rect.min + egui::vec2(16.0, rect.height() / 2.0),
                            egui::Align2::LEFT_CENTER,
                            tab.label(),
                            egui::FontId::proportional(14.5),
                            if selected {
                                visuals.text_color()
                            } else {
                                visuals.weak_text_color()
                            },
                        );
                        if count > 0 {
                            let text = count.to_string();
                            let font = egui::FontId::proportional(11.5);
                            let galley = ui.painter().layout_no_wrap(
                                text.clone(),
                                font.clone(),
                                egui::Color32::WHITE,
                            );
                            let pill = egui::Rect::from_center_size(
                                egui::pos2(
                                    rect.max.x - 14.0 - galley.size().x / 2.0,
                                    rect.center().y,
                                ),
                                egui::vec2(galley.size().x + 14.0, 19.0),
                            );
                            ui.painter().rect_filled(
                                pill,
                                9.5,
                                if tab == Tab::Queue && queue_active > 0 {
                                    accent()
                                } else {
                                    visuals.widgets.inactive.bg_fill
                                },
                            );
                            ui.painter().text(
                                pill.center(),
                                egui::Align2::CENTER_CENTER,
                                text,
                                font,
                                if tab == Tab::Queue && queue_active > 0 {
                                    egui::Color32::WHITE
                                } else {
                                    visuals.weak_text_color()
                                },
                            );
                        }
                    }
                    if resp.clicked() {
                        self.tab = tab;
                        if tab == Tab::Engine {
                            self.refresh_engine_status();
                            self.refresh_ffmpeg();
                        }
                        if tab == Tab::Browser {
                            self.browser_status = Some(native_host_status(&self.paths));
                        }
                    }
                    ui.add_space(2.0);
                }
                // Bottom block: engine + login status, then social icons.
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(8.0);
                    if let Some(textures) = &self.social_textures {
                        ui.horizontal(|ui| {
                            for (tex, key, url) in [
                                (&textures[0], "social.github", GITHUB_URL),
                                (&textures[1], "social.huggingface", HUGGINGFACE_URL),
                                (&textures[2], "social.kofi_support", KOFI_URL),
                            ] {
                                let btn = egui::Button::image((tex.id(), egui::vec2(26.0, 26.0)))
                                    .fill(egui::Color32::TRANSPARENT)
                                    .stroke(egui::Stroke::NONE);
                                if ui.add(btn).on_hover_text(tr(key)).clicked() {
                                    open_url(url);
                                }
                            }
                        });
                    }
                    ui.add_space(6.0);
                    let auth = AuthConfig::from_settings(&self.state.settings);
                    ui.label(egui::RichText::new(auth.status_text()).small().color(
                        if auth.is_enabled() {
                            ok_color()
                        } else {
                            ui.visuals().weak_text_color()
                        },
                    ));
                    if self.engine_path().is_some() {
                        ui.colored_label(
                            ok_color(),
                            egui::RichText::new(trf(
                                "topbar.engine_ok",
                                &[("version", self.engine_version_text())],
                            ))
                            .small(),
                        );
                    } else {
                        ui.colored_label(
                            error_color(),
                            egui::RichText::new(tr("topbar.engine_missing")).small(),
                        );
                    }
                    ui.separator();
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(if self.state.settings.theme == ThemeChoice::Dark {
                        egui::Color32::from_rgb(15, 15, 15)
                    } else {
                        egui::Color32::from_rgb(249, 249, 249)
                    })
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ctx, |ui| {
                // ffmpeg-missing banner.
                if self.ffmpeg.is_none() {
                    egui::Frame::group(ui.style())
                        .fill(egui::Color32::from_rgba_unmultiplied(220, 160, 40, 36))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(tr("banner.ffmpeg_missing"));
                                if ui.button(tr("banner.go_engine_tab")).clicked() {
                                    self.tab = Tab::Engine;
                                }
                            });
                        });
                    ui.add_space(6.0);
                }
                match self.tab {
                    Tab::Channel => self.ui_channel(ui),
                    Tab::History => self.ui_history(ui),
                    Tab::Settings => self.ui_settings(ui),
                    _ => {
                        egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                            Tab::Download => self.ui_download(ui),
                            Tab::Periodic => self.ui_periodic(ui),
                            Tab::Queue => self.ui_queue(ui),
                            Tab::Engine => self.ui_engine(ui),
                            Tab::Browser => self.ui_browser(ui),
                            _ => {}
                        });
                    }
                }
            });

        // First-run lawful-use notice modal.
        if !self.state.settings.lawful_notice_acknowledged {
            egui::Modal::new(egui::Id::new("lawful-notice")).show(ctx, |ui| {
                ui.set_width(560.0);
                ui.label(egui::RichText::new(tr("lawful.title")).strong().size(17.0));
                ui.add_space(8.0);
                ui.label(tr("lawful.notice"));
                ui.add_space(12.0);
                let btn = egui::Button::new(
                    egui::RichText::new(tr("lawful.ack_button"))
                        .strong()
                        .color(egui::Color32::WHITE),
                )
                .fill(accent())
                .min_size(egui::vec2(340.0, 40.0));
                if ui.add(btn).clicked() {
                    self.state.settings.lawful_notice_acknowledged = true;
                    self.mark_dirty();
                    self.persist();
                }
            });
        }

        // Repaint fast only while something is actually moving; when idle
        // a 1s tick is enough for heartbeat/inbox/scheduler and keeps CPU
        // near zero instead of redrawing the whole window twice a second.
        let active = !self.running.is_empty()
            || self.info_loading
            || self.channel_loading
            || !self.expanding_regs.is_empty()
            || self.engine_busy.is_some();
        ctx.request_repaint_after(Duration::from_millis(if active { 250 } else { 1000 }));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist();
        let _ = std::fs::remove_file(&self.paths.heartbeat_file);
    }
}

fn apply_theme(ctx: &egui::Context, theme: ThemeChoice) {
    // Design tokens, defined for both themes so the dark/light toggle
    // keeps working with the same layout. Accent is YouTube-style red;
    // semantic colors (ok/warn/error) stay distinguishable from it.
    let dark = theme == ThemeChoice::Dark;
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    let (bg, panel, card, border, text, weak, input) = if dark {
        (
            egui::Color32::from_rgb(15, 15, 15),
            egui::Color32::from_rgb(24, 24, 24),
            egui::Color32::from_rgb(33, 33, 33),
            egui::Color32::from_rgb(52, 52, 52),
            egui::Color32::from_rgb(241, 241, 241),
            egui::Color32::from_rgb(170, 170, 170),
            egui::Color32::from_rgb(18, 18, 18),
        )
    } else {
        (
            egui::Color32::from_rgb(249, 249, 249),
            egui::Color32::WHITE,
            egui::Color32::WHITE,
            egui::Color32::from_rgb(224, 224, 224),
            egui::Color32::from_rgb(15, 15, 15),
            egui::Color32::from_rgb(96, 96, 96),
            egui::Color32::WHITE,
        )
    };
    visuals.window_fill = panel;
    visuals.panel_fill = panel;
    visuals.faint_bg_color = card;
    visuals.extreme_bg_color = input;
    visuals.code_bg_color = card;
    visuals.override_text_color = Some(text);
    visuals.weak_text_color = Some(weak);
    visuals.window_stroke = egui::Stroke::new(1.0_f32, border);
    visuals.window_corner_radius = egui::CornerRadius::same(10);
    visuals.menu_corner_radius = egui::CornerRadius::same(8);
    let _ = bg;
    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.corner_radius = egui::CornerRadius::same(7);
        w.fg_stroke = egui::Stroke::new(1.0_f32, text);
    }
    visuals.widgets.noninteractive.bg_fill = card;
    visuals.widgets.noninteractive.weak_bg_fill = card;
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, border);
    visuals.widgets.inactive.bg_fill = if dark {
        egui::Color32::from_rgb(44, 44, 44)
    } else {
        egui::Color32::from_rgb(240, 240, 240)
    };
    visuals.widgets.inactive.weak_bg_fill = visuals.widgets.inactive.bg_fill;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, border);
    visuals.widgets.hovered.bg_fill = if dark {
        egui::Color32::from_rgb(58, 58, 58)
    } else {
        egui::Color32::from_rgb(230, 230, 230)
    };
    visuals.widgets.hovered.weak_bg_fill = visuals.widgets.hovered.bg_fill;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, border);
    visuals.widgets.active.bg_fill = accent();
    visuals.widgets.active.weak_bg_fill =
        egui::Color32::from_rgba_unmultiplied(230, 33, 23, if dark { 70 } else { 36 });
    // NOTE: egui derives strong-text color from widgets.active.fg_stroke,
    // so it must stay the theme text color (not white) or headings vanish
    // in the light theme. Accent buttons set white text explicitly.
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, text);
    visuals.widgets.open.bg_fill = visuals.widgets.hovered.bg_fill;
    visuals.selection.bg_fill =
        egui::Color32::from_rgba_unmultiplied(230, 33, 23, if dark { 90 } else { 56 });
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, accent());
    visuals.hyperlink_color = accent();
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.interact_size.y = 26.0;
        use egui::{FontFamily, FontId, TextStyle};
        style
            .text_styles
            .insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
        style.text_styles.insert(
            TextStyle::Button,
            FontId::new(14.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        );
        style.text_styles.insert(
            TextStyle::Heading,
            FontId::new(20.0, FontFamily::Proportional),
        );
    });
}

/// Windows system fonts (registered name, file name) covering the 48
/// supported locales. TTCs use their first face. No bundled font:
/// everything is referenced from the OS fonts folder.
///
/// Order matters more than coverage: egui picks the FIRST font that has
/// a glyph. Japanese fonts carry full-width Cyrillic/Greek/Hangul-ish
/// glyphs, so putting Yu Gothic first made Russian/Ukrainian/Greek UI
/// text render with huge letter spacing, and Chinese text fell through
/// to a mix of Japanese kanji and YaHei. The chain therefore starts
/// with Segoe UI (Latin/Cyrillic/Greek/Hebrew/Arabic at normal widths),
/// then the current locale's script font, then the rest as fallback
/// for mixed content such as video titles.
///
/// Exception: Japanese UI. With Segoe UI first, Latin/digits/symbols in
/// mixed Japanese text (channel names, URLs, dates, "AV1", counts) were
/// claimed by Segoe UI while kana/kanji came from Yu Gothic, so the two
/// fonts' baselines and sizes visibly clashed on every mixed line. For
/// ja_jp, Yu Gothic therefore leads the chain and also serves the
/// Latin/digits/symbols, keeping one font per line. Its full-width
/// Cyrillic/Greek only matters for foreign titles shown in Japanese UI,
/// which is the lesser evil; other locales keep Segoe UI first.
const SYSTEM_FONTS: &[(&str, &str)] = &[
    ("segoe-ui", "segoeui.ttf"),     // Latin, Cyrillic, Greek, Hebrew, Arabic
    ("YuGothic", "YuGothM.ttc"),     // Japanese
    ("ms-yahei", "msyh.ttc"),        // Chinese (Simplified)
    ("ms-jhenghei", "msjh.ttc"),     // Chinese (Traditional)
    ("malgun-gothic", "malgun.ttf"), // Korean
    ("nirmala-ui", "Nirmala.ttc"),   // Devanagari, Bengali, Tamil, Telugu,
    // Kannada, Malayalam, Gujarati, Odia and other Indic scripts
    ("leelawadee-ui", "LeelawUI.ttf"), // Thai
    ("ebrima", "ebrima.ttf"),          // Ethiopic (Amharic)
    ("myanmar-text", "mmrtext.ttf"),   // Burmese
    ("tahoma", "tahoma.ttf"),          // Arabic/Hebrew/Thai backup
    ("arial", "arial.ttf"),            // Latin/Cyrillic/Greek/Hebrew backup
    ("Meiryo", "meiryo.ttc"),          // Japanese backup
    ("javanese-text", "javatext.ttf"), // Javanese
    ("tai-le", "taile.ttf"),           // Tai Le
    ("gadugi", "gadugi.ttf"),          // Cherokee, Canadian Aboriginal
    ("sylfaen", "sylfaen.ttf"),        // Armenian, Georgian
];

/// The script font that must come right after Segoe UI for a locale, so
/// its characters are not claimed by another script's font first.
fn locale_primary_font(locale: &str) -> Option<&'static str> {
    match locale {
        "ja_jp" => Some("YuGothic"),
        "zh_cn" => Some("ms-yahei"),
        "zh_tw" => Some("ms-jhenghei"),
        "ko_kr" => Some("malgun-gothic"),
        "hi_in" | "mr_in" | "bn_bd" | "te_in" | "ta_in" | "gu_in" | "kn_in" | "ml_in" | "or_in" => {
            Some("nirmala-ui")
        }
        "th_th" => Some("leelawadee-ui"),
        "am_et" => Some("ebrima"),
        "my_mm" => Some("myanmar-text"),
        // Latin, Cyrillic, Greek, Hebrew and Arabic locales are served
        // by Segoe UI at the head of the chain.
        _ => None,
    }
}

/// Font fallback order for `locale` (see SYSTEM_FONTS comment).
fn font_order(locale: &str) -> Vec<&'static str> {
    // Japanese UI: Yu Gothic first so Latin/digits/symbols share the
    // Japanese font's baseline and size instead of Segoe UI's.
    let mut order: Vec<&str> = if locale == "ja_jp" {
        vec!["YuGothic", "segoe-ui"]
    } else {
        vec!["segoe-ui"]
    };
    if let Some(primary) = locale_primary_font(locale) {
        if !order.contains(&primary) {
            order.push(primary);
        }
    }
    for (name, _) in SYSTEM_FONTS {
        if !order.contains(name) {
            order.push(name);
        }
    }
    order
}

/// Install the font fallback chain ordered for `locale`. Called on the
/// first frame and whenever the display language changes.
fn install_fonts(ctx: &egui::Context, locale: &str) {
    let order = font_order(locale);
    let mut candidates: Vec<(&str, PathBuf)> = Vec::new();
    if let Ok(windir) = std::env::var("WINDIR") {
        let fonts = Path::new(&windir).join("Fonts");
        for name in &order {
            if let Some((_, file)) = SYSTEM_FONTS.iter().find(|(n, _)| n == name) {
                candidates.push((name, fonts.join(file)));
            }
        }
    }
    // Linux dev fallback (harmless on Windows).
    candidates.push((
        "NotoSansCJK",
        PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
    ));
    let mut definitions = egui::FontDefinitions::default();
    let mut loaded: Vec<String> = Vec::new();
    for (name, path) in candidates {
        if loaded.iter().any(|n| n == name) {
            continue;
        }
        if let Ok(bytes) = std::fs::read(&path) {
            if bytes.is_empty() {
                continue;
            }
            definitions.font_data.insert(
                name.to_string(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            loaded.push(name.to_string());
        }
    }
    if loaded.is_empty() {
        return;
    }
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        let list = definitions.families.entry(family).or_default();
        for (i, name) in loaded.iter().enumerate() {
            list.insert(i, name.clone());
        }
    }
    ctx.set_fonts(definitions);
}

fn load_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/icon.png"));
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = (img.width(), img.height());
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn main() {
    let paths = AppPaths::discover();
    let _ = paths.ensure_dirs();

    // Single instance: a fresh heartbeat means another instance is alive.
    if let Ok(meta) = std::fs::metadata(&paths.heartbeat_file) {
        if let Ok(modified) = meta.modified() {
            if modified.elapsed().map(|d| d.as_secs() < 6).unwrap_or(false) {
                let _ = std::fs::write(paths.data_dir.join("show.request"), b"show");
                return;
            }
        }
    }
    // Write an initial heartbeat immediately so a racing second launch exits.
    let _ = std::fs::write(
        &paths.heartbeat_file,
        format!("{{\"pid\":{}}}", std::process::id()),
    );

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("YouTube Video Downloader")
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([900.0, 600.0]);
    if let Some(icon) = load_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(
        "YouTube Video Downloader",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx, "ja_jp");
            Ok(Box::new(App::new(paths)) as Box<dyn eframe::App>)
        }),
    );
    if let Err(e) = result {
        eprintln!("failed to start GUI: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod font_order_tests {
    use super::font_order;

    #[test]
    fn japanese_ui_uses_yu_gothic_first() {
        // Latin/digits/symbols must share the Japanese font so mixed
        // lines do not clash in baseline/size.
        let order = font_order("ja_jp");
        assert_eq!(order[0], "YuGothic");
        assert_eq!(order[1], "segoe-ui");
    }

    #[test]
    fn other_locales_keep_segoe_ui_first() {
        // Cyrillic/Greek spacing and Chinese glyph fixes from v1.2.1
        // depend on Segoe UI leading outside Japanese UI.
        for locale in [
            "ru_ru", "uk_ua", "el_gr", "zh_cn", "zh_tw", "ko_kr", "he_il", "ar_sa", "en_us",
        ] {
            assert_eq!(font_order(locale)[0], "segoe-ui", "{locale}");
        }
        assert_eq!(font_order("zh_cn")[1], "ms-yahei");
        assert_eq!(font_order("ko_kr")[1], "malgun-gothic");
    }

    #[test]
    fn order_covers_all_system_fonts_once() {
        for locale in ["ja_jp", "ru_ru", "hi_in"] {
            let order = font_order(locale);
            assert_eq!(order.len(), super::SYSTEM_FONTS.len(), "{locale}");
            let mut sorted = order.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), order.len(), "{locale}");
        }
    }
}
