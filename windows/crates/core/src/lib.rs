//! YouTube Video Downloader core library.
//!
//! All logic shared by the GUI, CLI and native-messaging host: settings and
//! queue persistence, format planning, the yt-dlp engine wrapper, engine
//! updates with rollback, native-messaging handling and scheduling.
//!
//! Compliance: lawful use only. No DRM or access-control bypass. Login
//! cookies are the user's own, used only locally by the engine, and native
//! messages can never specify commands, paths or engine options.

pub mod auth;
pub mod engine;
pub mod engine_manager;
pub mod format;
pub mod i18n;
pub mod native;
pub mod registration;
pub mod runner;
pub mod scheduler;
pub mod store;
pub mod types;
pub mod url;

pub use auth::AuthConfig;
pub use engine::{
    extract_handle, merge_entries, parse_video_info, should_retry_without_auth, DownloadOutcome,
    DownloadRequest, Engine, EngineError, Progress, StopReason, StopSignal, YtDlpEngine,
};
pub use engine_manager::{
    detect_ffmpeg, engine_file_name, parse_sha256sums, sha256_bytes, sha256_file, version_is_newer,
    EngineManager, EngineSlot, EngineSlotInfo, EngineStatus, UpdateInfo,
};
pub use format::{
    build_format_selector, channel_folder_name, choose_format_auto, compatibility,
    playlist_folder_name, render_filename, sanitize_filename, sanitize_folder_name, AutoChoice,
    FormatPlan,
};
pub use i18n::{
    global_translations, is_supported_locale, locale_info, map_locale_name, set_global_language,
    tr, trf, LanguageSetting, LocaleInfo, Translations, LOCALE_EN, LOCALE_JA, SUPPORTED_LOCALES,
};
pub use native::{
    expand_channel_jobs, expand_collection_jobs, handle_native_request, read_inbox, read_response,
    remove_inbox, remove_response, validate_request, write_inbox, write_response, AppState,
    ChannelExpansion, NativeHandling, NativeRequest, NativeResponse, OP_DOWNLOAD_CHANNEL,
    OP_DOWNLOAD_PLAYLIST, OP_DOWNLOAD_VIDEO, OP_GET_APP_STATUS, OP_GET_JOB_STATUS,
    OP_REGISTER_CHANNEL, OP_REGISTER_PLAYLIST,
};
pub use registration::{
    native_host_status, register_native_host, unregister_native_host, NativeHostStatus,
};
pub use runner::{execute_job, job_temp_dir, JobOutcome};
pub use scheduler::{due_registrations, mark_checked, next_check_time};
pub use store::{
    atomic_write, atomic_write_json, backup_path, cap_processed, exe_dir, load_json_or_default,
    log_line, log_line_file, resolve_path_in, resolve_save_dir, resolve_save_dir_in,
    save_json_crash_safe, AppPaths, Store, DEFAULT_SAVE_DIR, PROCESSED_CAP,
};
pub use types::{
    classify_engine_error, format_summary, format_summary_localized, generate_id, now_rfc3339,
    AudioCodec, AudioQuality, AuthMode, ChannelEntry, ChannelRegistration, CollectionInfo,
    Container, CookieBrowser, EngineChannel, ErrorKind, ExistingPolicy, FolderNameMode,
    FolderStructure, FormatInfo, FormatSettings, HdrPreference, HistoryEntry, Job, JobSource,
    JobStatus, MediaKind, RegistrationKind, Settings, ThemeChoice, UiMode, VideoCodec, VideoInfo,
    APP_VERSION, CHROME_EXTENSION_ID, FIREFOX_EXTENSION_ID, HOST_NAME,
};
pub use url::{
    channel_base_url, channel_display_name, channel_handle_url, channel_id_url,
    encode_channel_url_for_engine, extract_channel_id, extract_playlist_id, extract_video_id,
    is_bare_channel_id, is_channel_url, is_playlist_url, is_valid_channel_id, is_valid_handle,
    is_valid_playlist_id, is_valid_video_id, normalize_channel_input, normalize_channel_shorthand,
    normalize_channel_url_key, normalize_channel_videos_url, normalize_playlist_url,
    normalize_registration_url_key, playlist_url, same_channel_registration, validate_youtube_url,
    validate_youtube_url_https, watch_url, UrlKind,
};

#[cfg(test)]
mod tests;
