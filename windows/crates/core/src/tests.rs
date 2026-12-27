use crate::*;
use std::collections::HashSet;
use std::path::PathBuf;

fn temp_paths(name: &str) -> AppPaths {
    let dir = std::env::temp_dir().join(format!(
        "yvd-test-{}-{}-{}",
        name,
        std::process::id(),
        generate_id("t")
    ));
    let paths = AppPaths::from_data_dir(dir);
    paths.ensure_dirs().unwrap();
    paths
}

fn fmt_video() -> FormatSettings {
    FormatSettings::default()
}

// ---------- URL validation ----------

#[test]
fn url_watch_and_short_forms() {
    assert_eq!(
        extract_video_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
        Some("dQw4w9WgXcQ".to_string())
    );
    assert_eq!(
        extract_video_id("https://youtu.be/dQw4w9WgXcQ?t=10"),
        Some("dQw4w9WgXcQ".to_string())
    );
    assert_eq!(
        extract_video_id("https://www.youtube.com/shorts/abcDEF123_-"),
        Some("abcDEF123_-".to_string())
    );
    assert_eq!(
        extract_video_id("https://m.youtube.com/watch?v=dQw4w9WgXcQ&list=PLx"),
        Some("dQw4w9WgXcQ".to_string())
    );
    assert_eq!(
        extract_video_id("http://youtube.com/live/dQw4w9WgXcQ"),
        Some("dQw4w9WgXcQ".to_string())
    );
}

#[test]
fn url_rejects_non_youtube_and_bad() {
    assert!(validate_youtube_url("https://example.com/watch?v=dQw4w9WgXcQ").is_err());
    assert!(validate_youtube_url("https://youtube.com.evil.example/watch?v=dQw4w9WgXcQ").is_err());
    assert!(validate_youtube_url("javascript:alert(1)").is_err());
    assert!(validate_youtube_url("https://www.youtube.com/watch?v=!!").is_err());
    assert!(validate_youtube_url("https://user:pass@www.youtube.com/watch?v=dQw4w9WgXcQ").is_err());
    assert!(validate_youtube_url("").is_err());
    assert!(validate_youtube_url_https("http://www.youtube.com/watch?v=dQw4w9WgXcQ").is_err());
}

#[test]
fn url_channel_detection() {
    assert!(is_channel_url("https://www.youtube.com/@somehandle"));
    assert!(is_channel_url("https://www.youtube.com/@somehandle/videos"));
    assert!(is_channel_url(
        "https://www.youtube.com/channel/UC1234567890abcdefghij"
    ));
    assert!(is_channel_url("https://www.youtube.com/c/SomeChannel"));
    assert!(is_channel_url("https://www.youtube.com/user/SomeUser"));
    assert!(!is_channel_url(
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
    ));
    assert_eq!(
        normalize_channel_videos_url("https://www.youtube.com/@handle"),
        "https://www.youtube.com/@handle/videos"
    );
    assert_eq!(
        normalize_channel_videos_url("https://www.youtube.com/@handle/streams"),
        "https://www.youtube.com/@handle/streams"
    );
    assert!(matches!(
        validate_youtube_url("https://www.youtube.com/playlist?list=PL123456"),
        Ok(UrlKind::Playlist { .. })
    ));
}

// ---------- Compatibility ----------

#[test]
fn compatibility_matrix() {
    // MP4
    assert!(compatibility(
        Container::Mp4,
        VideoCodec::H264,
        AudioCodec::Aac,
        MediaKind::Video
    )
    .is_ok());
    assert!(compatibility(
        Container::Mp4,
        VideoCodec::Av1,
        AudioCodec::Any,
        MediaKind::Video
    )
    .is_ok());
    assert!(compatibility(
        Container::Mp4,
        VideoCodec::Vp9,
        AudioCodec::Any,
        MediaKind::Video
    )
    .is_err());
    assert!(compatibility(
        Container::Mp4,
        VideoCodec::Any,
        AudioCodec::Opus,
        MediaKind::Video
    )
    .is_err());
    // WebM
    assert!(compatibility(
        Container::Webm,
        VideoCodec::Vp9,
        AudioCodec::Opus,
        MediaKind::Video
    )
    .is_ok());
    assert!(compatibility(
        Container::Webm,
        VideoCodec::H264,
        AudioCodec::Any,
        MediaKind::Video
    )
    .is_err());
    assert!(compatibility(
        Container::Webm,
        VideoCodec::Any,
        AudioCodec::Aac,
        MediaKind::Video
    )
    .is_err());
    // MKV / Original: everything
    assert!(compatibility(
        Container::Mkv,
        VideoCodec::Vp9,
        AudioCodec::Flac,
        MediaKind::Video
    )
    .is_ok());
    assert!(compatibility(
        Container::Original,
        VideoCodec::Hevc,
        AudioCodec::Vorbis,
        MediaKind::Video
    )
    .is_ok());
    // Audio kind ignores container
    assert!(compatibility(
        Container::Mp4,
        VideoCodec::Vp9,
        AudioCodec::Opus,
        MediaKind::Audio
    )
    .is_ok());
    // Error messages are Japanese explanations
    let err = compatibility(
        Container::Mp4,
        VideoCodec::Vp9,
        AudioCodec::Any,
        MediaKind::Video,
    )
    .unwrap_err();
    assert!(err.contains("MP4"));
}

// ---------- Format selector ----------

#[test]
fn selector_default_video() {
    let plan = build_format_selector(&fmt_video(), false);
    // MP4 container constrains codecs to mux-compatible ones.
    assert!(
        plan.selector
            .starts_with("bv*[vcodec~='^(avc1|hev1|hvc1|av01)']+ba[acodec^=mp4a]"),
        "{}",
        plan.selector
    );
    assert!(plan.selector.ends_with("/b"), "{}", plan.selector);
    assert_eq!(plan.merge_output_format.as_deref(), Some("mp4"));
    assert_eq!(plan.extract_audio_format, None);
}

#[test]
fn selector_height_and_fps_cap() {
    let mut fmt = fmt_video();
    fmt.max_height = Some(1080);
    fmt.max_fps = Some(30);
    let plan = build_format_selector(&fmt, false);
    assert!(
        plan.selector.contains(
            "bv*[height<=1080][fps<=30][vcodec~='^(avc1|hev1|hvc1|av01)']+ba[acodec^=mp4a]"
        ),
        "{}",
        plan.selector
    );
    assert!(
        plan.selector.contains("b[height<=1080]"),
        "{}",
        plan.selector
    );
    assert!(plan.selector.ends_with("bv*+ba/b"), "{}", plan.selector);
}

#[test]
fn selector_codecs() {
    let mut fmt = fmt_video();
    fmt.container = Container::Webm;
    fmt.video_codec = VideoCodec::Vp9;
    fmt.audio_codec = AudioCodec::Opus;
    let plan = build_format_selector(&fmt, false);
    assert!(plan.selector.contains("[vcodec^=vp]"), "{}", plan.selector);
    assert!(
        plan.selector.contains("ba[acodec^=opus]"),
        "{}",
        plan.selector
    );
    assert_eq!(plan.merge_output_format.as_deref(), Some("webm"));
    // Relaxation eventually drops codec constraints.
    assert!(plan.selector.contains("/bv*+ba/b"), "{}", plan.selector);
}

#[test]
fn selector_hdr_modes() {
    let mut fmt = fmt_video();
    fmt.hdr = HdrPreference::Only;
    let plan = build_format_selector(&fmt, false);
    assert!(
        plan.selector
            .starts_with("bv*[vcodec~='^(avc1|hev1|hvc1|av01)'][dynamic_range=HDR]+ba"),
        "{}",
        plan.selector
    );

    fmt.hdr = HdrPreference::Prefer;
    let plan = build_format_selector(&fmt, false);
    assert!(
        plan.selector.contains("[dynamic_range=HDR]"),
        "{}",
        plan.selector
    );
    // HDR alternatives come before plain ones.
    let hdr_pos = plan.selector.find("HDR").unwrap();
    let plain_pos = plan.selector.find("/bv*[").unwrap();
    assert!(hdr_pos < plain_pos);

    fmt.hdr = HdrPreference::SdrOnly;
    let plan = build_format_selector(&fmt, false);
    assert!(
        plan.selector.contains("[dynamic_range=SDR]"),
        "{}",
        plan.selector
    );
    assert!(
        !plan.selector.contains("dynamic_range=HDR"),
        "{}",
        plan.selector
    );
}

#[test]
fn selector_audio_extraction() {
    let mut fmt = fmt_video();
    fmt.kind = MediaKind::Audio;
    fmt.audio_codec = AudioCodec::Aac;
    let plan = build_format_selector(&fmt, false);
    assert!(
        plan.selector.starts_with("ba[acodec^=mp4a]"),
        "{}",
        plan.selector
    );
    assert_eq!(plan.extract_audio_format.as_deref(), Some("m4a"));
    assert_eq!(plan.merge_output_format, None);

    fmt.audio_codec = AudioCodec::Flac;
    let plan = build_format_selector(&fmt, false);
    assert_eq!(plan.extract_audio_format.as_deref(), Some("flac"));

    fmt.audio_codec = AudioCodec::Any;
    let plan = build_format_selector(&fmt, false);
    assert_eq!(plan.extract_audio_format, None);
    assert!(plan.selector.starts_with("ba"), "{}", plan.selector);
}

#[test]
fn selector_audio_quality_cap() {
    let mut fmt = fmt_video();
    fmt.kind = MediaKind::Audio;
    fmt.audio_quality = AudioQuality::Medium;
    let plan = build_format_selector(&fmt, false);
    assert!(plan.selector.contains("[abr<=128]"), "{}", plan.selector);
    assert!(plan.selector.ends_with("/b"), "{}", plan.selector);
}

#[test]
fn selector_original_container_no_merge() {
    let mut fmt = fmt_video();
    fmt.container = Container::Original;
    let plan = build_format_selector(&fmt, false);
    assert_eq!(plan.merge_output_format, None);
}

#[test]
fn choose_auto_picks_under_cap() {
    let formats = vec![
        FormatInfo {
            format_id: "137".into(),
            ext: "mp4".into(),
            height: Some(1080),
            vcodec: Some("avc1.640028".into()),
            acodec: Some("none".into()),
            ..Default::default()
        },
        FormatInfo {
            format_id: "248".into(),
            ext: "webm".into(),
            height: Some(1080),
            vcodec: Some("vp09.00.51.08".into()),
            acodec: Some("none".into()),
            ..Default::default()
        },
        FormatInfo {
            format_id: "313".into(),
            ext: "webm".into(),
            height: Some(2160),
            vcodec: Some("vp09.00.51.08".into()),
            acodec: Some("none".into()),
            ..Default::default()
        },
        FormatInfo {
            format_id: "140".into(),
            ext: "m4a".into(),
            vcodec: Some("none".into()),
            acodec: Some("mp4a.40.2".into()),
            abr: Some(128.0),
            ..Default::default()
        },
    ];
    let mut baseline = fmt_video();
    baseline.max_height = Some(1080);
    baseline.video_codec = VideoCodec::H264;
    let choice = choose_format_auto(&formats, &baseline).unwrap();
    assert_eq!(choice.video_format_id.as_deref(), Some("137"));
    assert_eq!(choice.audio_format_id.as_deref(), Some("140"));
    assert!(choose_format_auto(&[], &baseline).is_none());
}

// ---------- Filename ----------

#[test]
fn filename_render_and_sanitize() {
    let name = render_filename(
        "{title} [{id}]",
        "テスト: 動画/タイトル?",
        "チャンネル",
        Some("20251216"),
        "abc123XYZ_-",
        Some("1080p"),
        Some("AV1"),
    );
    assert_eq!(name, "テスト_ 動画_タイトル_ [abc123XYZ_-]");

    let name = render_filename(
        "{date} {channel} - {title} {resolution}",
        "題名",
        "ch",
        Some("20251216"),
        "id123456",
        Some("720p"),
        None,
    );
    assert_eq!(name, "2025-12-16 ch - 題名 720p");

    assert_eq!(sanitize_filename("CON"), "CON_");
    assert_eq!(sanitize_filename("nul.txt"), "nul.txt_");
    // Empty names fall back to the localized "Untitled" (無題 in ja_jp).
    assert_eq!(sanitize_filename("  ...  "), tr("common.untitled"));
    assert_eq!(sanitize_filename("a<b>c|d\"e"), "a_b_c_d_e");
    let long = "あ".repeat(300);
    assert!(sanitize_filename(&long).chars().count() <= 180);
    assert_eq!(sanitize_filename("name...   "), "name");
}

// ---------- Error classification ----------

#[test]
fn error_classification_samples() {
    assert_eq!(
        classify_engine_error("ERROR: [youtube] x: Sign in to confirm your age"),
        ErrorKind::Auth
    );
    assert_eq!(
        classify_engine_error("ERROR: Requested format is not available"),
        ErrorKind::NoFormat
    );
    assert_eq!(
        classify_engine_error("ERROR: Unable to extract player response; please update yt-dlp"),
        ErrorKind::EngineIncompatible
    );
    assert_eq!(
        classify_engine_error("ERROR: HTTP Error 503: Service Unavailable"),
        ErrorKind::Server
    );
    assert_eq!(
        classify_engine_error("ERROR: [Errno 28] No space left on device"),
        ErrorKind::DiskFull
    );
    assert_eq!(
        classify_engine_error(
            "ERROR: You have requested merging of multiple formats but ffmpeg is not installed"
        ),
        ErrorKind::Dependency
    );
    assert_eq!(
        classify_engine_error("ERROR: unable to download video data: <urlopen error timed out>"),
        ErrorKind::Network
    );
    assert_eq!(
        classify_engine_error("ERROR: [Errno 13] Permission denied: '/root/x.mp4'"),
        ErrorKind::SavePath
    );
    assert_eq!(
        classify_engine_error("something entirely different"),
        ErrorKind::Unknown
    );
    assert!(ErrorKind::Network.is_retryable());
    assert!(!ErrorKind::Auth.is_retryable());
}

// ---------- Store ----------

#[test]
fn store_roundtrip_and_running_to_paused() {
    let paths = temp_paths("store");
    let store = Store::new(paths.clone());
    let settings = Settings {
        save_dir: "/tmp/videos".to_string(),
        ..Settings::default()
    };
    store.save_settings(&settings).unwrap();
    assert_eq!(store.load_settings().save_dir, "/tmp/videos");

    let mut job = Job::new_video(
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        FormatSettings::default(),
        &settings,
        JobSource::Manual,
    );
    job.status = JobStatus::Running;
    store.save_queue(&[job]).unwrap();
    let loaded = store.load_queue();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].status, JobStatus::Paused);
    assert_eq!(loaded[0].video_id.as_deref(), Some("dQw4w9WgXcQ"));

    let mut archive = HashSet::new();
    archive.insert("dQw4w9WgXcQ".to_string());
    store.save_archive(&archive).unwrap();
    assert!(store.load_archive().contains("dQw4w9WgXcQ"));

    let processed: Vec<String> = (0..600).map(|i| format!("req-{}", i)).collect();
    store.save_processed(&processed).unwrap();
    assert_eq!(store.load_processed().len(), PROCESSED_CAP);
    let _ = std::fs::remove_dir_all(&paths.data_dir);
}

#[test]
fn store_corrupt_file_quarantined() {
    let paths = temp_paths("corrupt");
    std::fs::write(&paths.settings_file, "{not json").unwrap();
    let store = Store::new(paths.clone());
    let settings = store.load_settings();
    assert_eq!(settings.filename_template, "{title} [{id}]");
    // Corrupt bytes are quarantined, never silently overwritten.
    let quarantined = std::fs::read_dir(&paths.data_dir)
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().contains(".corrupt-"));
    assert!(quarantined);
    let _ = std::fs::remove_dir_all(&paths.data_dir);
}

#[test]
fn store_zero_filled_queue_recovers_from_bak() {
    // Freeze scenario: queue saved twice (so .bak holds the previous good
    // state), then the main file is zero-filled as after a hard freeze.
    let paths = temp_paths("zero-fill");
    let store = Store::new(paths.clone());
    let settings = Settings::default();
    let job = Job::new_video(
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        FormatSettings::default(),
        &settings,
        JobSource::Manual,
    );
    store.save_queue(&[job]).unwrap();
    let mut queue = store.load_queue();
    queue[0].title = "kept".to_string();
    store.save_queue(&queue).unwrap();
    assert!(crate::store::backup_path(&paths.queue_file).exists());
    // Simulate freeze damage: zero-filled main file.
    std::fs::write(&paths.queue_file, vec![0u8; 4096]).unwrap();
    let recovered = store.load_queue();
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].video_id.as_deref(), Some("dQw4w9WgXcQ"));
    // Main file restored from backup and parses again.
    assert_eq!(store.load_queue().len(), 1);
    // Corrupt bytes quarantined for inspection.
    let quarantined = std::fs::read_dir(&paths.data_dir)
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().contains(".corrupt-"));
    assert!(quarantined);
    let _ = std::fs::remove_dir_all(&paths.data_dir);
}

#[test]
fn store_truncated_channels_recovers_and_empty_overwrite_refused() {
    let paths = temp_paths("truncated");
    let store = Store::new(paths.clone());
    let settings = Settings::default();
    let reg = ChannelRegistration::new("https://www.youtube.com/@example".to_string(), &settings);
    store.save_channels(&[reg]).unwrap();
    let channels = store.load_channels();
    store.save_channels(&channels).unwrap();
    // Truncated (torn) main file.
    let bytes = std::fs::read(&paths.channels_file).unwrap();
    std::fs::write(&paths.channels_file, &bytes[..bytes.len() / 2]).unwrap();
    // An empty save in this state must be refused, backup kept.
    assert!(store.save_channels(&[]).is_err());
    assert_eq!(store.load_channels().len(), 1);
    // Intentional clear while the main file is valid still works.
    store.save_channels(&[]).unwrap();
    assert_eq!(store.load_channels().len(), 0);
    let _ = std::fs::remove_dir_all(&paths.data_dir);
}

#[test]
fn store_missing_main_recovers_from_bak() {
    let paths = temp_paths("missing-main");
    let store = Store::new(paths.clone());
    let mut history = vec![HistoryEntry {
        job_id: "h1".to_string(),
        ..HistoryEntry::default()
    }];
    store.save_history(&history).unwrap();
    history[0].title = "t".to_string();
    store.save_history(&history).unwrap();
    std::fs::remove_file(&paths.history_file).unwrap();
    assert_eq!(store.load_history().len(), 1);
    assert!(paths.history_file.exists());
    let _ = std::fs::remove_dir_all(&paths.data_dir);
}

// ---------- Native messaging ----------

fn native_req(operation: &str, url: Option<&str>) -> NativeRequest {
    NativeRequest {
        request_id: generate_id("req"),
        operation: operation.to_string(),
        url: url.map(|u| u.to_string()),
        source_browser: Some("chrome".to_string()),
        preset_id: Some("default".to_string()),
        timestamp: Some(1734300000000),
        ..Default::default()
    }
}

#[test]
fn native_validation_valid() {
    assert!(validate_request(&native_req(
        OP_DOWNLOAD_VIDEO,
        Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
    ))
    .is_ok());
    assert!(validate_request(&native_req(
        OP_REGISTER_CHANNEL,
        Some("https://www.youtube.com/@handle")
    ))
    .is_ok());
    assert!(validate_request(&native_req(OP_GET_APP_STATUS, None)).is_ok());
}

#[test]
fn native_validation_invalid() {
    // Non-YouTube URL
    assert!(validate_request(&native_req(
        OP_DOWNLOAD_VIDEO,
        Some("https://example.com/watch?v=dQw4w9WgXcQ")
    ))
    .is_err());
    // http (not https) via native messaging
    assert!(validate_request(&native_req(
        OP_DOWNLOAD_VIDEO,
        Some("http://www.youtube.com/watch?v=dQw4w9WgXcQ")
    ))
    .is_err());
    // Channel op with a video URL
    assert!(validate_request(&native_req(
        OP_DOWNLOAD_CHANNEL,
        Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
    ))
    .is_err());
    // Unknown operation
    assert!(validate_request(&native_req("RUN_COMMAND", None)).is_err());
    // Bad request_id charset / length
    let mut req = native_req(OP_GET_APP_STATUS, None);
    req.request_id = "../evil".to_string();
    assert!(validate_request(&req).is_err());
    req.request_id = "short".to_string();
    assert!(validate_request(&req).is_err());
    // Bad video_id
    let mut req = native_req(
        OP_DOWNLOAD_VIDEO,
        Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
    );
    req.video_id = Some("bad id!".to_string());
    assert!(validate_request(&req).is_err());
    // Mismatched video_id
    req.video_id = Some("aaaaaaaaaaa".to_string());
    assert!(validate_request(&req).is_err());
    // Bad browser
    let mut req = native_req(OP_GET_APP_STATUS, None);
    req.source_browser = Some("curl".to_string());
    assert!(validate_request(&req).is_err());
}

#[test]
fn native_handle_download_and_duplicate() {
    let mut state = AppState::default();
    let req = native_req(
        OP_DOWNLOAD_VIDEO,
        Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
    );
    let handling = handle_native_request(&req, &mut state);
    assert_eq!(handling.response.status, "queued");
    assert!(handling.response.job_id.is_some());
    assert_eq!(state.queue.len(), 1);

    // Same request_id again -> duplicate, no side effects.
    let handling = handle_native_request(&req, &mut state);
    assert_eq!(handling.response.status, "duplicate");
    assert_eq!(state.queue.len(), 1);

    // New request for same video while queued -> duplicate.
    let req2 = native_req(OP_DOWNLOAD_VIDEO, Some("https://youtu.be/dQw4w9WgXcQ"));
    let handling = handle_native_request(&req2, &mut state);
    assert_eq!(handling.response.status, "duplicate");
    assert_eq!(state.queue.len(), 1);

    // Archived video -> duplicate even with empty queue.
    state.queue.clear();
    state.archive.insert("dQw4w9WgXcQ".to_string());
    let req3 = native_req(
        OP_DOWNLOAD_VIDEO,
        Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ"),
    );
    let handling = handle_native_request(&req3, &mut state);
    assert_eq!(handling.response.status, "duplicate");
    assert!(state.queue.is_empty());
}

#[test]
fn native_handle_register_and_expand() {
    let mut state = AppState::default();
    let req = native_req(OP_REGISTER_CHANNEL, Some("https://www.youtube.com/@handle"));
    let handling = handle_native_request(&req, &mut state);
    assert_eq!(handling.response.status, "started");
    assert_eq!(state.channels.len(), 1);
    let expansion = handling.expand_channel.expect("expansion");
    assert!(expansion.registration_id.is_some());

    // Registering again updates instead of duplicating.
    let req2 = native_req(
        OP_REGISTER_CHANNEL,
        Some("https://www.youtube.com/@handle/videos"),
    );
    let handling = handle_native_request(&req2, &mut state);
    assert_eq!(handling.response.status, "started");
    assert_eq!(state.channels.len(), 1);

    // Expand: archived and already-queued entries are skipped.
    state.archive.insert("archived001".to_string());
    let entries = vec![
        ChannelEntry {
            video_id: "archived001".into(),
            title: "old".into(),
            url: watch_url("archived001"),
            duration_secs: None,
            ..Default::default()
        },
        ChannelEntry {
            video_id: "newvideo001".into(),
            title: "new".into(),
            url: watch_url("newvideo001"),
            duration_secs: Some(60.0),
            ..Default::default()
        },
        ChannelEntry {
            video_id: "newvideo001".into(),
            title: "dup".into(),
            url: watch_url("newvideo001"),
            duration_secs: None,
            ..Default::default()
        },
    ];
    let added = expand_channel_jobs(
        &entries,
        &mut state,
        JobSource::Periodic,
        expansion.registration_id.as_deref(),
    );
    assert_eq!(added, 1);
    assert_eq!(state.queue.len(), 1);
    // Expanding again adds nothing.
    let added = expand_channel_jobs(
        &entries,
        &mut state,
        JobSource::Periodic,
        expansion.registration_id.as_deref(),
    );
    assert_eq!(added, 0);
}

#[test]
fn native_inbox_roundtrip() {
    let paths = temp_paths("inbox");
    let req = native_req(OP_GET_APP_STATUS, None);
    write_inbox(&paths, &req).unwrap();
    let inbox = read_inbox(&paths);
    assert_eq!(inbox.len(), 1);
    assert_eq!(inbox[0].request_id, req.request_id);
    let response = NativeResponse::new(&req.request_id, "ok", "ok");
    write_response(&paths, &response).unwrap();
    assert_eq!(read_response(&paths, &req.request_id).unwrap().status, "ok");
    remove_inbox(&paths, &req.request_id).unwrap();
    assert!(read_inbox(&paths).is_empty());
    let _ = std::fs::remove_dir_all(&paths.data_dir);
}

// ---------- Scheduler ----------

#[test]
fn scheduler_due_logic() {
    let now = chrono::Utc::now();
    let never = ChannelRegistration {
        id: "never".into(),
        ..ChannelRegistration::default()
    };
    let future = ChannelRegistration {
        id: "future".into(),
        next_check_at: Some(
            (now + chrono::Duration::hours(5)).to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        ),
        ..ChannelRegistration::default()
    };
    let past = ChannelRegistration {
        id: "past".into(),
        next_check_at: Some(
            (now - chrono::Duration::hours(1)).to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        ),
        ..ChannelRegistration::default()
    };
    let disabled = ChannelRegistration {
        id: "disabled".into(),
        enabled: false,
        ..ChannelRegistration::default()
    };
    let due = due_registrations(&[never, future, past, disabled], now);
    assert_eq!(due, vec!["never".to_string(), "past".to_string()]);
    assert_eq!(next_check_time(24, now) - now, chrono::Duration::hours(24));
    assert_eq!(next_check_time(0, now) - now, chrono::Duration::hours(1));
}

// ---------- Engine manager ----------

fn write_fake_engine(dir: &std::path::Path, name: &str, content: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, content).unwrap();
    path
}

#[test]
fn engine_install_rotation_and_rollback() {
    let paths = temp_paths("engine");
    let manager = EngineManager::new(paths.clone());
    let src_dir = paths.data_dir.join("src");
    let v1 = write_fake_engine(&src_dir, "engine-v1", "fake engine v1");
    let v2 = write_fake_engine(&src_dir, "engine-v2", "fake engine v2");
    let checker_v1 = |_: &std::path::Path| Ok("2025.01.01".to_string());
    let checker_v2 = |_: &std::path::Path| Ok("2025.02.02".to_string());

    let version = manager
        .install_engine_file(&v1, None, EngineSlot::Current, &checker_v1)
        .unwrap();
    assert_eq!(version, "2025.01.01");
    let version = manager
        .install_engine_file(&v2, None, EngineSlot::Current, &checker_v2)
        .unwrap();
    assert_eq!(version, "2025.02.02");

    // Previous slot holds v1.
    let status = manager.detect();
    assert_eq!(
        status.previous.as_ref().and_then(|i| i.version.clone()),
        Some("2025.01.01".to_string())
    );
    assert_eq!(
        std::fs::read_to_string(manager.slot_path(EngineSlot::Previous)).unwrap(),
        "fake engine v1"
    );

    // Rollback swaps back to v1 (checker in rollback runs the fake file,
    // which fails, so it falls back to the cached version.txt).
    let version = manager.rollback().unwrap();
    assert_eq!(version, "2025.01.01");
    assert_eq!(
        std::fs::read_to_string(manager.slot_path(EngineSlot::Current)).unwrap(),
        "fake engine v1"
    );
    let _ = std::fs::remove_dir_all(&paths.data_dir);
}

#[test]
fn engine_install_hash_mismatch_rejected() {
    let paths = temp_paths("engine-hash");
    let manager = EngineManager::new(paths.clone());
    let src = write_fake_engine(&paths.data_dir.join("src"), "engine", "content");
    let wrong_hash = "0".repeat(64);
    let result = manager.install_engine_file(&src, Some(&wrong_hash), EngineSlot::Current, &|_| {
        Ok("1.0".to_string())
    });
    assert!(result.is_err());
    assert!(!manager.slot_path(EngineSlot::Current).exists());

    let correct = sha256_file(&src).unwrap();
    let version = manager
        .install_engine_file(&src, Some(&correct), EngineSlot::Current, &|_| {
            Ok("1.0".to_string())
        })
        .unwrap();
    assert_eq!(version, "1.0");
    let _ = std::fs::remove_dir_all(&paths.data_dir);
}

#[test]
fn engine_install_checker_failure_rolls_back() {
    let paths = temp_paths("engine-check");
    let manager = EngineManager::new(paths.clone());
    let src_dir = paths.data_dir.join("src");
    let good = write_fake_engine(&src_dir, "good", "good engine");
    let bad = write_fake_engine(&src_dir, "bad", "bad engine");
    manager
        .install_engine_file(&good, None, EngineSlot::Current, &|_| {
            Ok("2025.01.01".to_string())
        })
        .unwrap();
    let result = manager.install_engine_file(&bad, None, EngineSlot::Current, &|_| {
        Err("起動できません".to_string())
    });
    assert!(result.is_err());
    // Current engine untouched.
    assert_eq!(
        std::fs::read_to_string(manager.slot_path(EngineSlot::Current)).unwrap(),
        "good engine"
    );
    let _ = std::fs::remove_dir_all(&paths.data_dir);
}

#[test]
fn sha256sums_parsing_and_version_compare() {
    let sums = "abc123  yt-dlp_linux\n\
                0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  yt-dlp.exe\n";
    assert_eq!(
        parse_sha256sums(sums, "yt-dlp.exe").as_deref(),
        Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
    );
    assert!(parse_sha256sums(sums, "missing.exe").is_none());
    assert!(version_is_newer("2025.12.08", "2025.11.12"));
    assert!(!version_is_newer("2025.11.12", "2025.12.08"));
    assert!(!version_is_newer("2025.12.08", "2025.12.08"));
}

// ---------- Runner with a fake engine ----------

struct FakeEngine {
    fail: bool,
}

impl Engine for FakeEngine {
    fn name(&self) -> &'static str {
        "fake"
    }
    fn version(&self) -> Result<String, String> {
        Ok("0.0.1".to_string())
    }
    fn fetch_info(&self, _url: &str) -> Result<VideoInfo, EngineError> {
        Ok(VideoInfo::default())
    }
    fn list_channel(&self, _url: &str, _limit: usize) -> Result<Vec<ChannelEntry>, EngineError> {
        Ok(Vec::new())
    }
    fn download(
        &self,
        req: &DownloadRequest,
        progress: &dyn Fn(Progress),
        _stop: &StopSignal,
    ) -> Result<DownloadOutcome, EngineError> {
        if self.fail {
            // Leave a partial file behind.
            std::fs::write(req.temp_dir.join("dQw4w9WgXcQ.mp4.part"), b"partial").unwrap();
            return Err(EngineError::new(ErrorKind::Network, "接続できません"));
        }
        progress(Progress {
            percent: 50.0,
            ..Default::default()
        });
        let main = req.temp_dir.join("dQw4w9WgXcQ.mp4");
        std::fs::write(&main, b"fake video bytes").unwrap();
        let sub = req.temp_dir.join("dQw4w9WgXcQ.ja.srt");
        std::fs::write(&sub, b"subtitle").unwrap();
        Ok(DownloadOutcome {
            main_file: main,
            sidecars: vec![sub],
            info: Some(VideoInfo {
                id: "dQw4w9WgXcQ".into(),
                title: "テスト動画".into(),
                channel: "テストチャンネル".into(),
                upload_date: Some("20251216".into()),
                ..Default::default()
            }),
        })
    }
}

#[test]
fn execute_job_moves_to_final_path() {
    let paths = temp_paths("runner");
    let save_dir = paths.data_dir.join("videos");
    let settings = Settings {
        save_dir: save_dir.to_string_lossy().into_owned(),
        ..Settings::default()
    };
    let mut job = Job::new_video(
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        FormatSettings::default(),
        &settings,
        JobSource::Manual,
    );
    job.folder_structure = FolderStructure::ByChannelYear;
    let outcome = execute_job(
        &paths,
        &settings,
        &job,
        &FakeEngine { fail: false },
        &|_| {},
        &StopSignal::new(),
    );
    assert_eq!(outcome.status, JobStatus::Completed);
    let output = outcome.output_path.expect("output");
    assert!(output.exists());
    assert!(output.to_string_lossy().contains("テストチャンネル"));
    assert!(output.to_string_lossy().contains("2025"));
    // Sidecar moved with renamed stem.
    let sidecar = output.with_file_name(format!(
        "{}.ja.srt",
        output.file_stem().unwrap().to_string_lossy()
    ));
    assert!(sidecar.exists(), "sidecar missing: {}", sidecar.display());
    // Temp cleaned on success.
    assert!(!job_temp_dir(&paths, &settings, &job).exists());
    let _ = std::fs::remove_dir_all(&paths.data_dir);
}

#[test]
fn execute_job_existing_skip_and_rename() {
    let paths = temp_paths("runner-existing");
    let save_dir = paths.data_dir.join("videos");
    let settings = Settings {
        save_dir: save_dir.to_string_lossy().into_owned(),
        ..Settings::default()
    };
    let job = Job::new_video(
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        FormatSettings::default(),
        &settings,
        JobSource::Manual,
    );
    let first = execute_job(
        &paths,
        &settings,
        &job,
        &FakeEngine { fail: false },
        &|_| {},
        &StopSignal::new(),
    );
    assert_eq!(first.status, JobStatus::Completed);

    // Skip policy (default).
    let second = execute_job(
        &paths,
        &settings,
        &job,
        &FakeEngine { fail: false },
        &|_| {},
        &StopSignal::new(),
    );
    assert_eq!(second.status, JobStatus::Skipped);

    // Rename policy.
    let mut job2 = job.clone();
    job2.existing_policy = ExistingPolicy::Rename;
    let third = execute_job(
        &paths,
        &settings,
        &job2,
        &FakeEngine { fail: false },
        &|_| {},
        &StopSignal::new(),
    );
    assert_eq!(third.status, JobStatus::Completed);
    assert!(third.output_path.unwrap().to_string_lossy().contains("(1)"));
    let _ = std::fs::remove_dir_all(&paths.data_dir);
}

#[test]
fn execute_job_failure_keeps_partial() {
    let paths = temp_paths("runner-fail");
    let settings = Settings {
        save_dir: paths.data_dir.join("videos").to_string_lossy().into_owned(),
        ..Settings::default()
    };
    let job = Job::new_video(
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        FormatSettings::default(),
        &settings,
        JobSource::Manual,
    );
    let outcome = execute_job(
        &paths,
        &settings,
        &job,
        &FakeEngine { fail: true },
        &|_| {},
        &StopSignal::new(),
    );
    assert_eq!(outcome.status, JobStatus::Failed);
    assert_eq!(
        outcome.error.as_ref().map(|e| e.kind),
        Some(ErrorKind::Network)
    );
    // Partial kept for resume.
    assert!(job_temp_dir(&paths, &settings, &job)
        .join("dQw4w9WgXcQ.mp4.part")
        .exists());
    let _ = std::fs::remove_dir_all(&paths.data_dir);
}

#[test]
fn settings_defaults_match_contract() {
    let s = Settings::default();
    assert_eq!(s.filename_template, "{title} [{id}]");
    assert_eq!(s.concurrent_downloads, 2);
    assert_eq!(s.fragment_parallel, 4);
    assert_eq!(s.retries, 3);
    assert_eq!(s.subtitle_langs, "ja,en");
    assert!(s.embed_metadata);
    assert_eq!(s.periodic_default_interval_hours, 24);
    // Initial save folder: plain relative `downloads`, no PC-specific path.
    assert_eq!(s.save_dir, "downloads");
    assert_eq!(s.save_dir, DEFAULT_SAVE_DIR);
    let f = FormatSettings::default();
    assert_eq!(f.kind, MediaKind::Video);
    assert_eq!(f.container, Container::Mp4);
}

// ---------- Save folder default / relative resolution ----------

#[test]
fn resolve_save_dir_relative_absolute_and_empty() {
    let base = PathBuf::from("/opt/app");
    // The initial default and any relative folder join the exe folder.
    assert_eq!(
        resolve_save_dir_in(DEFAULT_SAVE_DIR, &base),
        base.join("downloads")
    );
    assert_eq!(
        resolve_save_dir_in("downloads", &base),
        base.join("downloads")
    );
    assert_eq!(
        resolve_save_dir_in("media/videos", &base),
        base.join("media").join("videos")
    );
    // Unset (empty / whitespace) also means the initial default.
    assert_eq!(resolve_save_dir_in("", &base), base.join("downloads"));
    assert_eq!(resolve_save_dir_in("  ", &base), base.join("downloads"));
    // Absolute paths (a folder the user picked) are used unchanged.
    let absolute = if cfg!(windows) {
        PathBuf::from(r"D:\Videos\mine")
    } else {
        PathBuf::from("/tmp/videos")
    };
    assert_eq!(
        resolve_save_dir_in(&absolute.to_string_lossy(), &base),
        absolute
    );
    // resolve_save_dir resolves against the actual exe folder.
    assert_eq!(resolve_save_dir("downloads"), exe_dir().join("downloads"));
}

#[test]
fn load_settings_normalizes_only_unset_save_dir() {
    let paths = temp_paths("save-dir-default");
    let store = Store::new(paths.clone());
    // No settings.json yet: initial default, shown as plain `downloads`.
    assert_eq!(store.load_settings().save_dir, "downloads");
    // Saved empty (unset in an older settings.json): same default.
    let unset = Settings {
        save_dir: String::new(),
        ..Settings::default()
    };
    store.save_settings(&unset).unwrap();
    assert_eq!(store.load_settings().save_dir, "downloads");
    // A folder the user specified is never rewritten, absolute or relative.
    for chosen in ["/tmp/videos", "my downloads"] {
        let settings = Settings {
            save_dir: chosen.to_string(),
            ..Settings::default()
        };
        store.save_settings(&settings).unwrap();
        assert_eq!(store.load_settings().save_dir, chosen);
    }
    let _ = std::fs::remove_dir_all(&paths.data_dir);
}

#[test]
fn execute_job_creates_relative_save_dir_next_to_exe() {
    let paths = temp_paths("runner-relative");
    // Unique relative folder so the test does not touch a real `downloads`.
    let rel = format!("yvd-test-downloads-{}", generate_id("t"));
    let settings = Settings {
        save_dir: rel.clone(),
        ..Settings::default()
    };
    let job = Job::new_video(
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        FormatSettings::default(),
        &settings,
        JobSource::Manual,
    );
    assert_eq!(job.save_dir, rel);
    let outcome = execute_job(
        &paths,
        &settings,
        &job,
        &FakeEngine { fail: false },
        &|_| {},
        &StopSignal::new(),
    );
    assert_eq!(outcome.status, JobStatus::Completed);
    let output = outcome.output_path.expect("output");
    // Resolved against the exe folder (not the working directory) and the
    // folder was created on first download.
    assert_eq!(output.parent(), Some(exe_dir().join(&rel).as_path()));
    assert!(output.exists());
    let _ = std::fs::remove_dir_all(exe_dir().join(&rel));
    let _ = std::fs::remove_dir_all(&paths.data_dir);
}

#[test]
fn job_temp_dir_relative_resolves_next_to_exe() {
    let paths = temp_paths("temp-relative");
    let settings = Settings {
        temp_dir: "rel-temp".to_string(),
        ..Settings::default()
    };
    let job = Job::default();
    assert_eq!(
        job_temp_dir(&paths, &settings, &job),
        exe_dir().join("rel-temp").join(&job.id)
    );
    // Default temp (unset) stays under the app-data temp root.
    let settings = Settings::default();
    assert_eq!(
        job_temp_dir(&paths, &settings, &job),
        paths.temp_root.join(&job.id)
    );
    let _ = std::fs::remove_dir_all(&paths.data_dir);
}

// ---------- v1.1.0: login / playlist / folder grouping ----------

#[test]
fn url_playlist_forms() {
    assert_eq!(
        validate_youtube_url("https://www.youtube.com/playlist?list=PLabcDEF123_-"),
        Ok(UrlKind::Playlist {
            id: "PLabcDEF123_-".to_string()
        })
    );
    assert!(is_playlist_url(
        "https://www.youtube.com/playlist?list=UUabcDEF123"
    ));
    // Watch URL inside a playlist is a video, but carries the playlist id.
    assert_eq!(
        extract_playlist_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PLxyz123"),
        Some("PLxyz123".to_string())
    );
    assert!(!is_playlist_url(
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PLxyz123"
    ));
    assert_eq!(
        normalize_playlist_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PLxyz123"),
        "https://www.youtube.com/playlist?list=PLxyz123"
    );
    assert!(validate_youtube_url("https://www.youtube.com/playlist?list=!!bad!!").is_err());
    assert_eq!(
        normalize_registration_url_key("https://www.youtube.com/playlist?list=PLxyz123"),
        "playlist:PLxyz123"
    );
}

#[test]
fn folder_name_modes_and_sanitize() {
    assert_eq!(
        channel_folder_name(FolderNameMode::ChannelName, "My Channel", "@mych", "UC123"),
        "My Channel"
    );
    assert_eq!(
        channel_folder_name(FolderNameMode::Handle, "My Channel", "@mych", "UC123"),
        "@mych"
    );
    assert_eq!(
        channel_folder_name(FolderNameMode::Handle, "My Channel", "mych", "UC123"),
        "@mych"
    );
    // Fallbacks: handle missing -> channel name; both missing -> id.
    assert_eq!(
        channel_folder_name(FolderNameMode::Handle, "My Channel", "", "UC123"),
        "My Channel"
    );
    assert_eq!(
        channel_folder_name(FolderNameMode::ChannelName, "", "", "UC123"),
        "UC123"
    );
    assert_eq!(
        playlist_folder_name("My / List: 2026", "PL123"),
        "My _ List_ 2026"
    );
    assert_eq!(playlist_folder_name("", "PL123"), "PL123");
    assert_eq!(sanitize_folder_name("CON"), "CON_");
    assert_eq!(sanitize_folder_name("name..."), "name");
    assert!(sanitize_folder_name(&"a".repeat(200)).chars().count() <= 80);
    assert_eq!(sanitize_folder_name(""), "");
}

#[test]
fn auth_config_args_and_validation() {
    let none = AuthConfig::default();
    assert!(none.engine_args().is_empty());
    assert!(none.validate().is_ok());

    let browser = AuthConfig {
        mode: AuthMode::Browser,
        cookies_file_path: String::new(),
        cookies_browser: CookieBrowser::Firefox,
    };
    assert_eq!(
        browser.engine_args(),
        vec!["--cookies-from-browser".to_string(), "firefox".to_string()]
    );
    assert!(browser.validate().is_ok());

    let missing = AuthConfig {
        mode: AuthMode::CookiesFile,
        cookies_file_path: "/definitely/not/here/cookies.txt".to_string(),
        cookies_browser: CookieBrowser::Chrome,
    };
    assert!(missing.validate().is_err());
    assert_eq!(missing.engine_args()[0], "--cookies");

    let unset = AuthConfig {
        mode: AuthMode::CookiesFile,
        ..AuthConfig::default()
    };
    assert!(unset.validate().is_err());

    // Existing file passes; contents are never read by the app.
    let dir = std::env::temp_dir().join(generate_id("yvd-cookies"));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("cookies.txt");
    std::fs::write(&file, "# Netscape HTTP Cookie File\n").unwrap();
    let ok = AuthConfig {
        mode: AuthMode::CookiesFile,
        cookies_file_path: file.to_string_lossy().into_owned(),
        cookies_browser: CookieBrowser::Chrome,
    };
    assert!(ok.validate().is_ok());
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(
        CookieBrowser::from_yt_dlp_name("brave"),
        Some(CookieBrowser::Brave)
    );
    assert_eq!(CookieBrowser::from_yt_dlp_name("netscape"), None);
}

#[test]
fn settings_and_registration_backward_compat() {
    // Old settings.json without v1.1.0 fields loads with defaults.
    let old = r#"{"save_dir":"downloads","mode":"simple"}"#;
    let settings: Settings = serde_json::from_str(old).unwrap();
    assert_eq!(settings.auth_mode, AuthMode::None);
    assert_eq!(settings.folder_name_mode, FolderNameMode::ChannelName);
    assert!(!settings.group_single_by_channel);

    // Old channel registration without kind defaults to Channel.
    let old_reg = r#"{"id":"r1","name":"@ch","url":"https://www.youtube.com/@ch"}"#;
    let reg: ChannelRegistration = serde_json::from_str(old_reg).unwrap();
    assert_eq!(reg.kind, RegistrationKind::Channel);
    assert_eq!(reg.playlist_id, None);

    // New playlist registration round-trips.
    let reg = ChannelRegistration::new(
        "https://www.youtube.com/playlist?list=PLxyz123",
        &Settings::default(),
    );
    assert_eq!(reg.kind, RegistrationKind::Playlist);
    assert_eq!(reg.playlist_id.as_deref(), Some("PLxyz123"));
}

#[test]
fn native_playlist_ops_and_group_folder() {
    let mut state = AppState::default();
    let mut req = native_req(
        OP_REGISTER_PLAYLIST,
        Some("https://www.youtube.com/playlist?list=PLxyz123"),
    );
    req.playlist_id = Some("PLxyz123".to_string());
    let handling = handle_native_request(&req, &mut state);
    assert_eq!(handling.response.status, "started");
    assert_eq!(state.channels.len(), 1);
    assert_eq!(state.channels[0].kind, RegistrationKind::Playlist);
    let rid = handling.expand_channel.unwrap().registration_id.unwrap();

    // Mismatched playlist id is rejected.
    let mut bad = native_req(
        OP_DOWNLOAD_PLAYLIST,
        Some("https://www.youtube.com/playlist?list=PLxyz123"),
    );
    bad.playlist_id = Some("PLother999".to_string());
    assert!(validate_request(&bad).is_err());

    let collection = CollectionInfo {
        kind: RegistrationKind::Playlist,
        id: "PLxyz123".to_string(),
        title: "My List".to_string(),
        channel: "Chan".to_string(),
        channel_handle: "@chan".to_string(),
        entries: vec![ChannelEntry {
            video_id: "newvideo001".into(),
            title: "song".into(),
            url: watch_url("newvideo001"),
            ..Default::default()
        }],
    };
    let added = expand_collection_jobs(&collection, &mut state, JobSource::Periodic, Some(&rid));
    assert_eq!(added, 1);
    assert_eq!(state.queue[0].group_folder.as_deref(), Some("My List"));
    assert_eq!(state.channels[0].name, "My List");

    // Channel collection groups by handle when so configured.
    state.settings.folder_name_mode = FolderNameMode::Handle;
    let collection = CollectionInfo {
        kind: RegistrationKind::Channel,
        id: "UC123".to_string(),
        title: "Chan Name - Videos".to_string(),
        channel: "Chan Name".to_string(),
        channel_handle: "@chan".to_string(),
        entries: vec![ChannelEntry {
            video_id: "newvideo002".into(),
            title: "v".into(),
            url: watch_url("newvideo002"),
            ..Default::default()
        }],
    };
    let added = expand_collection_jobs(&collection, &mut state, JobSource::Channel, None);
    assert_eq!(added, 1);
    assert_eq!(state.queue[1].group_folder.as_deref(), Some("@chan"));
}

#[test]
fn shorts_live_urls_and_merge_dedupe() {
    assert_eq!(
        extract_video_id("https://www.youtube.com/shorts/abcDEF123_-"),
        Some("abcDEF123_-".to_string())
    );
    assert_eq!(
        extract_video_id("https://www.youtube.com/live/abcDEF123_-"),
        Some("abcDEF123_-".to_string())
    );
    assert_eq!(
        channel_base_url("https://www.youtube.com/@chan/shorts").as_deref(),
        Some("https://www.youtube.com/@chan")
    );
    assert_eq!(
        channel_base_url("https://www.youtube.com/@chan/streams").as_deref(),
        Some("https://www.youtube.com/@chan")
    );
    let mut entries = vec![ChannelEntry {
        video_id: "aaaaaaaaaaa".into(),
        ..Default::default()
    }];
    merge_entries(
        &mut entries,
        vec![
            ChannelEntry {
                video_id: "aaaaaaaaaaa".into(),
                ..Default::default()
            },
            ChannelEntry {
                video_id: "bbbbbbbbbbb".into(),
                live_status: "was_live".into(),
                ..Default::default()
            },
        ],
    );
    assert_eq!(entries.len(), 2);
    // Upcoming entries are skipped by expansion; archives are kept.
    let mut state = AppState::default();
    let collection = CollectionInfo {
        kind: RegistrationKind::Channel,
        entries: vec![
            ChannelEntry {
                video_id: "upcoming001".into(),
                url: watch_url("upcoming001"),
                live_status: "is_upcoming".into(),
                ..Default::default()
            },
            ChannelEntry {
                video_id: "archive0001".into(),
                url: watch_url("archive0001"),
                live_status: "was_live".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    assert_eq!(
        expand_collection_jobs(&collection, &mut state, JobSource::Channel, None),
        1
    );
    assert_eq!(state.queue[0].video_id.as_deref(), Some("archive0001"));
    // Settings defaults for shorts/streams/live.
    let settings = Settings::default();
    assert!(settings.channel_include_shorts);
    assert!(settings.channel_include_streams);
    assert!(settings.live_from_start);
}

// ---------- v1.1.1: login format fallback ----------

#[test]
fn selector_av1_original_falls_back() {
    // User settings from the v1.1.0 failure report: container original,
    // AV1 preferred, auto off. AV1 must be tried first, but the chain
    // must relax to any codec so a video without AV1 still downloads.
    let mut fmt = fmt_video();
    fmt.container = Container::Original;
    fmt.video_codec = VideoCodec::Av1;
    fmt.audio_codec = AudioCodec::Any;
    fmt.max_height = None;
    fmt.max_fps = None;
    let plan = build_format_selector(&fmt, false);
    assert!(
        plan.selector.starts_with("bv*[vcodec^=av01]+ba/"),
        "{}",
        plan.selector
    );
    assert!(plan.selector.contains("/bv*+ba/b"), "{}", plan.selector);
    assert_eq!(plan.merge_output_format, None);
}

#[test]
fn retry_without_auth_only_for_no_format_with_login() {
    assert!(should_retry_without_auth(ErrorKind::NoFormat, true));
    assert!(!should_retry_without_auth(ErrorKind::NoFormat, false));
    assert!(!should_retry_without_auth(ErrorKind::Auth, true));
    assert!(!should_retry_without_auth(ErrorKind::Network, true));
    assert!(!should_retry_without_auth(ErrorKind::Cancelled, true));
}

// ---------- Bare channel input (v1.3.0) ----------

#[test]
fn channel_input_shorthand_forms() {
    let id = "UCiDRVWSA3-PtECNtpxy6V7g";
    assert_eq!(
        normalize_channel_input("@somehandle").unwrap(),
        "https://www.youtube.com/@somehandle"
    );
    assert_eq!(
        normalize_channel_input("somehandle").unwrap(),
        "https://www.youtube.com/@somehandle"
    );
    assert_eq!(
        normalize_channel_input(id).unwrap(),
        format!("https://www.youtube.com/channel/{}", id)
    );
    // Whitespace trimmed.
    assert_eq!(
        normalize_channel_input("  @somehandle  ").unwrap(),
        "https://www.youtube.com/@somehandle"
    );
    assert_eq!(
        normalize_channel_input(&format!("\t{} ", id)).unwrap(),
        format!("https://www.youtube.com/channel/{}", id)
    );
    // Full URLs canonicalized (query dropped, tab kept).
    assert_eq!(
        normalize_channel_input("https://www.youtube.com/@somehandle?si=x").unwrap(),
        "https://www.youtube.com/@somehandle"
    );
    assert_eq!(
        normalize_channel_input("https://www.youtube.com/@somehandle/videos").unwrap(),
        "https://www.youtube.com/@somehandle/videos"
    );
    assert_eq!(
        normalize_channel_input(&format!("https://www.youtube.com/channel/{}", id)).unwrap(),
        format!("https://www.youtube.com/channel/{}", id)
    );
    // Scheme-less youtube host.
    assert_eq!(
        normalize_channel_input("www.youtube.com/@somehandle").unwrap(),
        "https://www.youtube.com/@somehandle"
    );
    // Dots/underscores/hyphens in handles.
    assert_eq!(
        normalize_channel_input("@some.handle_1-x").unwrap(),
        "https://www.youtube.com/@some.handle_1-x"
    );
}

#[test]
fn channel_input_unicode_handle() {
    // Japanese handle, raw and percent-encoded, stored decoded.
    assert_eq!(
        normalize_channel_input("@日本語チャンネル").unwrap(),
        "https://www.youtube.com/@日本語チャンネル"
    );
    assert_eq!(
        normalize_channel_input(
            "%E6%97%A5%E6%9C%AC%E8%AA%9E%E3%83%81%E3%83%A3%E3%83%B3%E3%83%8D%E3%83%AB"
        )
        .unwrap(),
        "https://www.youtube.com/@日本語チャンネル"
    );
    assert_eq!(
        normalize_channel_input(
            "https://www.youtube.com/@%E6%97%A5%E6%9C%AC%E8%AA%9E%E3%83%81%E3%83%A3%E3%83%B3%E3%83%8D%E3%83%AB"
        )
        .unwrap(),
        "https://www.youtube.com/@日本語チャンネル"
    );
    // Engine-bound URL is percent-encoded.
    assert_eq!(
        encode_channel_url_for_engine("https://www.youtube.com/@日本語チャンネル/videos"),
        "https://www.youtube.com/@%E6%97%A5%E6%9C%AC%E8%AA%9E%E3%83%81%E3%83%A3%E3%83%B3%E3%83%8D%E3%83%AB/videos"
    );
    assert_eq!(
        normalize_channel_videos_url("@日本語チャンネル"),
        "https://www.youtube.com/@日本語チャンネル/videos"
    );
}

#[test]
fn channel_input_rejects_bad() {
    for bad in [
        "",
        "   ",
        "@",
        "@ab",
        "ab",
        "has space",
        "@has space",
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        "https://www.youtube.com/playlist?list=PL1234567890abcdef",
        "https://example.com/@somehandle",
        "PL1234567890abcdefghij", // playlist id like
        "UU1234567890abcdefghij",
        ".dotstart",
        "dotend.",
        "slash/handle",
        "query?handle",
    ] {
        assert!(
            normalize_channel_input(bad).is_err(),
            "should reject: {:?}",
            bad
        );
    }
}

#[test]
fn channel_shorthand_ambiguity() {
    // @handle and UC id are unambiguous channels anywhere.
    assert!(normalize_channel_shorthand("@somehandle").is_some());
    assert!(normalize_channel_shorthand("UCiDRVWSA3-PtECNtpxy6V7g").is_some());
    // Bare handle that cannot be a video id is a channel.
    assert!(normalize_channel_shorthand("somehandle").is_some());
    // 11-char bare token could be a video id: not auto-claimed, but a
    // channel-only field still accepts it as a handle.
    assert!(normalize_channel_shorthand("dQw4w9WgXcQ").is_none());
    assert_eq!(
        normalize_channel_input("dQw4w9WgXcQ").unwrap(),
        "https://www.youtube.com/@dQw4w9WgXcQ"
    );
    // Playlist-id-like bare token is not claimed as a channel.
    assert!(normalize_channel_shorthand("PL1234567890abcdefghij").is_none());
    // URLs are handled by the URL classifier, not shorthand.
    assert!(normalize_channel_shorthand("https://www.youtube.com/@somehandle").is_none());
}

#[test]
fn channel_registration_dedupe_forms() {
    // @handle / bare handle / URL all share one key (case-insensitive).
    let k = normalize_registration_url_key("https://www.youtube.com/@SomeHandle");
    assert_eq!(k, normalize_registration_url_key("@somehandle"));
    assert_eq!(k, normalize_registration_url_key("SOMEHANDLE"));
    assert_eq!(
        k,
        normalize_registration_url_key("https://www.youtube.com/@somehandle/videos")
    );
    // UC id form shares a key across URL/bare.
    let id = "UCiDRVWSA3-PtECNtpxy6V7g";
    assert_eq!(
        normalize_registration_url_key(id),
        normalize_registration_url_key(&format!("https://www.youtube.com/channel/{}", id))
    );
    // Once the fetched channel_id is known, handle form and id form match.
    assert!(same_channel_registration(
        "https://www.youtube.com/@somehandle",
        Some(id),
        &format!("https://www.youtube.com/channel/{}", id)
    ));
    assert!(!same_channel_registration(
        "https://www.youtube.com/@somehandle",
        None,
        &format!("https://www.youtube.com/channel/{}", id)
    ));
    assert!(!same_channel_registration(
        "https://www.youtube.com/@otherhandle",
        Some("UCaaaaaaaaaaaaaaaaaaaaaa"),
        &format!("https://www.youtube.com/channel/{}", id)
    ));
    // Registration stores the canonical URL and id.
    let reg = ChannelRegistration::new("@somehandle", &Settings::default());
    assert_eq!(reg.url, "https://www.youtube.com/@somehandle");
    assert_eq!(reg.name, "@somehandle");
    let reg = ChannelRegistration::new(id, &Settings::default());
    assert_eq!(reg.url, format!("https://www.youtube.com/channel/{}", id));
    assert_eq!(reg.channel_id.as_deref(), Some(id));
}
