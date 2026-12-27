//! YouTube Video Downloader CLI.
//!
//! Localized help (48 languages via `--lang`), exit codes: 0 = success,
//! 1 = runtime error, 2 = usage error.

use std::path::PathBuf;
use std::process::ExitCode;
use yvd_core::*;

struct Context {
    paths: AppPaths,
    store: Store,
    settings: Settings,
    /// Login override from --cookies / --cookies-from-browser.
    /// When absent, the saved Settings login configuration is used.
    auth_override: Option<AuthConfig>,
}

impl Context {
    fn load(language: Option<LanguageSetting>) -> Result<Context, String> {
        let paths = AppPaths::discover();
        paths.ensure_dirs()?;
        let store = Store::new(paths.clone());
        // load_settings normalizes an unset save folder to the relative
        // initial default (`downloads`, resolved exe-adjacent when a job
        // runs); a user-picked folder is used exactly as saved.
        let settings = store.load_settings();
        // --lang wins; otherwise the saved setting (default System).
        set_global_language(language.unwrap_or(settings.language));
        // First run: install the bundled engine if present.
        let manager = EngineManager::new(paths.clone());
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let _ = manager.ensure_initial_engine(&dir.join("engines"));
            }
        }
        Ok(Context {
            paths,
            store,
            settings,
            auth_override: None,
        })
    }

    fn auth(&self) -> AuthConfig {
        self.auth_override
            .clone()
            .unwrap_or_else(|| AuthConfig::from_settings(&self.settings))
    }

    fn engine(&self) -> Result<YtDlpEngine, String> {
        let mut engine = EngineManager::new(self.paths.clone())
            .active_engine()
            .ok_or_else(|| tr("cli.engine_not_found"))?;
        engine.auth = self.auth();
        engine.include_shorts = self.settings.channel_include_shorts;
        engine.include_streams = self.settings.channel_include_streams;
        Ok(engine)
    }

    fn engine_version(&self) -> String {
        let manager = EngineManager::new(self.paths.clone());
        let status = manager.detect();
        status
            .current
            .as_ref()
            .and_then(|i| i.version.clone())
            .or_else(|| {
                status
                    .active_path
                    .as_ref()
                    .and_then(|p| YtDlpEngine::new(p.clone()).version().ok())
            })
            .unwrap_or_else(|| tr("common.unknown"))
    }
}

fn polite_delay() {
    let ms: u64 = std::env::var("YVD_POLITE_DELAY_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2000);
    if ms > 0 {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

/// Run one queued job to completion, recording queue/history/archive.
/// Returns the final status.
fn run_job(ctx: &Context, job_id: &str) -> Result<JobStatus, String> {
    let engine = ctx.engine()?;
    let mut queue = ctx.store.load_queue();
    let index = queue
        .iter()
        .position(|j| j.id == job_id)
        .ok_or_else(|| tr("cli.job_not_found"))?;
    queue[index].status = JobStatus::Running;
    queue[index].started_at = Some(now_rfc3339());
    queue[index].error = None;
    queue[index].error_kind = None;
    let job = queue[index].clone();
    ctx.store.save_queue(&queue)?;

    println!(
        "{}",
        trf(
            "cli.download_start",
            &[("title", job.display_title().to_string())]
        )
    );
    let last_percent = std::sync::Mutex::new(-1i32);
    let progress_cb = |p: Progress| {
        let percent = p.percent as i32;
        if let Ok(mut last) = last_percent.lock() {
            if percent != *last {
                *last = percent;
                println!(
                    "  {}% {} {} {}",
                    percent, p.speed_text, p.eta_text, p.stage_text
                );
            }
        }
    };
    let outcome = execute_job(
        &ctx.paths,
        &ctx.settings,
        &job,
        &engine,
        &progress_cb,
        &StopSignal::new(),
    );

    // Record results.
    let mut queue = ctx.store.load_queue();
    let mut history = ctx.store.load_history();
    let mut archive = ctx.store.load_archive();
    let finished_at = now_rfc3339();
    if let Some(stored) = queue.iter_mut().find(|j| j.id == job_id) {
        stored.status = outcome.status;
        stored.finished_at = Some(finished_at.clone());
        stored.progress_percent = if outcome.status == JobStatus::Completed {
            100.0
        } else {
            stored.progress_percent
        };
        stored.speed_text.clear();
        stored.eta_text.clear();
        if let Some(info) = &outcome.info {
            if !info.title.is_empty() {
                stored.title = info.title.clone();
            }
            if !info.channel.is_empty() {
                stored.channel = info.channel.clone();
            }
            if stored.video_id.is_none() && !info.id.is_empty() {
                stored.video_id = Some(info.id.clone());
            }
        }
        stored.output_path = outcome
            .output_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned());
        match &outcome.error {
            Some(e) => {
                stored.error = Some(e.message.clone());
                stored.error_kind = Some(e.kind);
            }
            None => {
                stored.error = None;
                stored.error_kind = None;
            }
        }
    }
    let stored = queue.iter().find(|j| j.id == job_id).cloned();
    if matches!(outcome.status, JobStatus::Completed | JobStatus::Skipped) {
        if let Some(video_id) = stored
            .as_ref()
            .and_then(|j| j.video_id.clone())
            .or_else(|| outcome.info.as_ref().map(|i| i.id.clone()))
        {
            if !video_id.is_empty() {
                archive.insert(video_id);
            }
        }
    }
    if let Some(stored) = stored {
        history.push(HistoryEntry {
            job_id: stored.id.clone(),
            title: stored.title.clone(),
            url: stored.url.clone(),
            video_id: stored.video_id.clone(),
            channel: stored.channel.clone(),
            started_at: stored.started_at.clone(),
            finished_at: Some(finished_at),
            engine_name: engine.name().to_string(),
            engine_version: ctx.engine_version(),
            format_summary: format_summary(&stored.format),
            resolution: stored
                .format
                .max_height
                .map(|h| trf("fmt.height_up_to_label", &[("height", h.to_string())])),
            output_path: stored.output_path.clone(),
            file_size: outcome.file_size,
            result: outcome.status.label().to_string(),
        });
    }
    ctx.store.save_queue(&queue)?;
    ctx.store.save_history(&history)?;
    ctx.store.save_archive(&archive)?;

    match outcome.status {
        JobStatus::Completed => {
            println!(
                "{}",
                trf(
                    "cli.completed_path",
                    &[(
                        "path",
                        outcome
                            .output_path
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_default(),
                    )],
                )
            );
        }
        JobStatus::Skipped => println!("{}", tr("cli.skipped_exists")),
        _ => {
            if let Some(e) = &outcome.error {
                eprintln!(
                    "{}",
                    trf(
                        "cli.failed_kind",
                        &[("kind", e.kind.label()), ("message", e.message.clone())]
                    )
                );
            }
        }
    }
    Ok(outcome.status)
}

/// Enqueue + run all currently-queued jobs with the given ids, sequentially.
fn run_jobs(ctx: &Context, job_ids: &[String]) -> (usize, usize) {
    let mut ok = 0usize;
    let mut failed = 0usize;
    for (i, job_id) in job_ids.iter().enumerate() {
        if i > 0 {
            polite_delay();
        }
        match run_job(ctx, job_id) {
            Ok(JobStatus::Completed) | Ok(JobStatus::Skipped) => ok += 1,
            _ => failed += 1,
        }
    }
    (ok, failed)
}

fn cmd_status(ctx: &Context) -> Result<(), String> {
    let manager = EngineManager::new(ctx.paths.clone());
    let status = manager.detect();
    let slot_text = |info: &Option<EngineSlotInfo>| match info {
        Some(i) => trf(
            "engine.slot_value",
            &[
                (
                    "version",
                    i.version.clone().unwrap_or_else(|| tr("common.unknown")),
                ),
                ("path", i.path.display().to_string()),
            ],
        ),
        None => tr("common.none"),
    };
    println!(
        "{}",
        trf(
            "cli.status_data_folder",
            &[("path", ctx.paths.data_dir.display().to_string())]
        )
    );
    println!(
        "{}",
        trf(
            "cli.status_save_dir",
            &[("path", ctx.settings.save_dir.clone())]
        )
    );
    println!("Login: {}", ctx.auth().status_text());
    println!(
        "{}",
        trf(
            "cli.status_engine_current",
            &[("value", slot_text(&status.current))]
        )
    );
    println!(
        "{}",
        trf(
            "cli.status_engine_previous",
            &[("value", slot_text(&status.previous))]
        )
    );
    println!(
        "{}",
        trf(
            "cli.status_engine_experimental",
            &[("value", slot_text(&status.experimental))]
        )
    );
    println!(
        "{}",
        trf(
            "cli.status_engine_path",
            &[(
                "value",
                status
                    .path_fallback
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| tr("common.none")),
            )],
        )
    );
    println!(
        "{}",
        trf(
            "cli.status_ffmpeg",
            &[(
                "value",
                detect_ffmpeg(&ctx.settings.ffmpeg_path)
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| tr("cli.ffmpeg_not_found")),
            )],
        )
    );
    let queue = ctx.store.load_queue();
    let active = queue.iter().filter(|j| j.status.is_active()).count();
    println!(
        "{}",
        trf(
            "cli.status_queue",
            &[
                ("total", queue.len().to_string()),
                ("active", active.to_string())
            ]
        )
    );
    println!(
        "{}",
        trf(
            "cli.status_periodic_channels",
            &[("count", ctx.store.load_channels().len().to_string())]
        )
    );
    println!(
        "{}",
        trf(
            "cli.status_archive",
            &[("count", ctx.store.load_archive().len().to_string())]
        )
    );
    let host = native_host_status(&ctx.paths);
    println!(
        "{}",
        trf(
            "cli.status_browser",
            &[
                (
                    "chrome",
                    if host.chrome_registered {
                        tr("common.registered")
                    } else {
                        tr("common.unregistered")
                    },
                ),
                (
                    "firefox",
                    if host.firefox_registered {
                        tr("common.registered")
                    } else {
                        tr("common.unregistered")
                    },
                ),
            ],
        )
    );
    Ok(())
}

fn cmd_info(ctx: &Context, url: &str) -> Result<(), String> {
    // Bare channel shorthand (@handle / UC... id) is accepted too.
    let normalized;
    let url = match validate_youtube_url(url) {
        Ok(_) => url,
        Err(e) => match normalize_channel_shorthand(url) {
            Some(n) => {
                normalized = n;
                &normalized
            }
            None => return Err(e),
        },
    };
    let engine = ctx.engine()?;
    let info = engine.fetch_info(url).map_err(|e| {
        trf(
            "msg.error_with_kind",
            &[("kind", e.kind.label()), ("message", e.message)],
        )
    })?;
    println!(
        "{}",
        trf("cli.info_title", &[("title", info.title.clone())])
    );
    println!(
        "{}",
        trf("cli.info_channel", &[("channel", info.channel.clone())])
    );
    println!("{}", trf("cli.info_video_id", &[("id", info.id.clone())]));
    if let Some(date) = &info.upload_date {
        println!("{}", trf("cli.info_upload_date", &[("date", date.clone())]));
    }
    if let Some(duration) = info.duration_secs {
        println!(
            "{}",
            trf(
                "cli.info_duration",
                &[("seconds", (duration as i64).to_string())]
            )
        );
    }
    if let Some(height) = info.max_height() {
        println!(
            "{}",
            trf("cli.info_max_resolution", &[("height", height.to_string())])
        );
    }
    println!(
        "{}",
        trf(
            "cli.info_hdr",
            &[(
                "value",
                if info.has_hdr() {
                    tr("common.present")
                } else {
                    tr("common.absent")
                }
            )]
        )
    );
    println!(
        "{}",
        trf(
            "cli.info_format_count",
            &[("count", info.formats.len().to_string())]
        )
    );
    if !info.subtitle_langs.is_empty() {
        println!(
            "{}",
            trf(
                "cli.info_subtitles",
                &[("langs", info.subtitle_langs.join(", "))]
            )
        );
    }
    if let Some(choice) = choose_format_auto(&info.formats, &ctx.settings.effective_format()) {
        println!(
            "{}",
            trf(
                "cli.info_auto_choice",
                &[("summary", choice.summary.clone())]
            )
        );
    }
    Ok(())
}

fn parse_container(s: &str) -> Result<Container, String> {
    match s.to_lowercase().as_str() {
        "mp4" => Ok(Container::Mp4),
        "mkv" => Ok(Container::Mkv),
        "webm" => Ok(Container::Webm),
        "original" => Ok(Container::Original),
        other => Err(trf(
            "cli.unsupported_container",
            &[("value", other.to_string())],
        )),
    }
}

fn cmd_download(ctx: &Context, args: &[String]) -> Result<JobStatus, String> {
    let url = args.first().ok_or_else(|| tr("cli.url_required"))?;
    match validate_youtube_url(url)? {
        UrlKind::Video { .. } => {}
        _ => return Err(tr("cli.video_url_required")),
    }
    let mut format = ctx.settings.effective_format();
    let mut save_dir: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--audio" => format.kind = MediaKind::Audio,
            "--height" => {
                i += 1;
                let value = args.get(i).ok_or_else(|| tr("cli.height_value_required"))?;
                format.max_height = Some(
                    value
                        .parse::<u32>()
                        .map_err(|_| tr("cli.height_must_be_number"))?,
                );
            }
            "--container" => {
                i += 1;
                let value = args
                    .get(i)
                    .ok_or_else(|| tr("cli.container_value_required"))?;
                format.container = parse_container(value)?;
            }
            "--save-dir" => {
                i += 1;
                save_dir = Some(
                    args.get(i)
                        .ok_or_else(|| tr("cli.save_dir_value_required"))?
                        .clone(),
                );
            }
            other => return Err(trf("cli.unknown_option", &[("option", other.to_string())])),
        }
        i += 1;
    }
    compatibility(
        format.container,
        format.video_codec,
        format.audio_codec,
        format.kind,
    )?;
    let mut job = Job::new_video(url.clone(), format, &ctx.settings, JobSource::Cli);
    if let Some(dir) = save_dir {
        job.save_dir = dir;
    }
    let job_id = job.id.clone();
    let mut queue = ctx.store.load_queue();
    queue.push(job);
    ctx.store.save_queue(&queue)?;
    run_job(ctx, &job_id)
}

fn cmd_channel(ctx: &Context, args: &[String]) -> Result<(), String> {
    cmd_collection(ctx, args, RegistrationKind::Channel)
}

fn cmd_playlist(ctx: &Context, args: &[String]) -> Result<(), String> {
    cmd_collection(ctx, args, RegistrationKind::Playlist)
}

fn cmd_collection(ctx: &Context, args: &[String], kind: RegistrationKind) -> Result<(), String> {
    let playlist = kind == RegistrationKind::Playlist;
    let url = args.first().ok_or_else(|| {
        if playlist {
            tr("cli.playlist_url_required")
        } else {
            tr("cli.channel_url_required")
        }
    })?;
    // Channel kind accepts bare shorthand (@handle / handle / UC... id).
    let normalized_url;
    let url: &str = if playlist {
        if !is_playlist_url(url) {
            return Err(tr("cli.playlist_url_required"));
        }
        url
    } else {
        normalized_url = normalize_channel_input(url)?;
        &normalized_url
    };
    let mut limit = 30usize;
    let mut yes = false;
    let mut include_shorts: Option<bool> = None;
    let mut include_streams: Option<bool> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--limit" => {
                i += 1;
                limit = args
                    .get(i)
                    .ok_or_else(|| tr("cli.limit_value_required"))?
                    .parse::<usize>()
                    .map_err(|_| tr("cli.limit_must_be_number"))?;
            }
            "--yes" => yes = true,
            "--shorts" => include_shorts = Some(true),
            "--no-shorts" => include_shorts = Some(false),
            "--streams" => include_streams = Some(true),
            "--no-streams" => include_streams = Some(false),
            other => return Err(trf("cli.unknown_option", &[("option", other.to_string())])),
        }
        i += 1;
    }
    let mut engine = ctx.engine()?;
    if let Some(v) = include_shorts {
        engine.include_shorts = v;
    }
    if let Some(v) = include_streams {
        engine.include_streams = v;
    }
    let collection = engine.list_collection(url, limit).map_err(|e| {
        trf(
            "msg.error_with_kind",
            &[("kind", e.kind.label()), ("message", e.message)],
        )
    })?;
    let entries = &collection.entries;
    let archive = ctx.store.load_archive();
    if !collection.title.is_empty() {
        println!("{}", collection.title);
    }
    println!(
        "{}",
        trf(
            if playlist {
                "cli.playlist_found_count"
            } else {
                "cli.channel_found_count"
            },
            &[("count", entries.len().to_string())]
        )
    );
    for (index, entry) in entries.iter().enumerate() {
        let mark = if archive.contains(&entry.video_id) {
            tr("cli.downloaded_mark")
        } else {
            String::new()
        };
        println!("{:>3}. {}{}", index + 1, entry.title, mark);
    }
    if !yes {
        println!("{}", tr("cli.channel_yes_hint"));
        return Ok(());
    }
    let mut state = AppState {
        settings: ctx.settings.clone(),
        queue: ctx.store.load_queue(),
        channels: ctx.store.load_channels(),
        archive,
        processed: ctx.store.load_processed(),
    };
    let before: Vec<String> = state.queue.iter().map(|j| j.id.clone()).collect();
    let added = expand_collection_jobs(&collection, &mut state, JobSource::Cli, None);
    let new_ids: Vec<String> = state
        .queue
        .iter()
        .map(|j| j.id.clone())
        .filter(|id| !before.contains(id))
        .collect();
    ctx.store.save_queue(&state.queue)?;
    println!(
        "{}",
        trf(
            if playlist {
                "cli.playlist_downloading_count"
            } else {
                "cli.channel_downloading_count"
            },
            &[("count", added.to_string())]
        )
    );
    let (ok, failed) = run_jobs(ctx, &new_ids);
    println!(
        "{}",
        trf(
            "cli.done_failed_counts",
            &[("ok", ok.to_string()), ("failed", failed.to_string())]
        )
    );
    if failed > 0 {
        return Err(trf(
            "cli.downloads_failed_count",
            &[("count", failed.to_string())],
        ));
    }
    Ok(())
}

fn cmd_register_channel(ctx: &Context, args: &[String]) -> Result<(), String> {
    cmd_register(ctx, args, RegistrationKind::Channel)
}

fn cmd_register_playlist(ctx: &Context, args: &[String]) -> Result<(), String> {
    cmd_register(ctx, args, RegistrationKind::Playlist)
}

fn cmd_register(ctx: &Context, args: &[String], kind: RegistrationKind) -> Result<(), String> {
    let playlist = kind == RegistrationKind::Playlist;
    let url = args.first().ok_or_else(|| {
        if playlist {
            tr("cli.playlist_url_required")
        } else {
            tr("cli.channel_url_required")
        }
    })?;
    let normalized_url;
    let url: &str = if playlist {
        if !is_playlist_url(url) {
            return Err(tr("cli.playlist_url_required"));
        }
        url
    } else {
        normalized_url = normalize_channel_input(url)?;
        &normalized_url
    };
    let mut interval: Option<u32> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--interval-hours" => {
                i += 1;
                interval = Some(
                    args.get(i)
                        .ok_or_else(|| tr("cli.interval_value_required"))?
                        .parse::<u32>()
                        .map_err(|_| tr("cli.interval_must_be_number"))?,
                );
            }
            other => return Err(trf("cli.unknown_option", &[("option", other.to_string())])),
        }
        i += 1;
    }
    let mut channels = ctx.store.load_channels();
    let key = normalize_registration_url_key(url);
    if let Some(existing) = channels.iter_mut().find(|c| {
        normalize_registration_url_key(&c.url) == key
            || same_channel_registration(&c.url, c.channel_id.as_deref(), url)
    }) {
        existing.enabled = true;
        if let Some(hours) = interval {
            existing.interval_hours = hours.max(1);
        }
        println!(
            "{}",
            trf(
                "cli.existing_registration_enabled",
                &[("url", existing.url.clone())]
            )
        );
    } else {
        let mut reg = ChannelRegistration::new(url.to_string(), &ctx.settings);
        if let Some(hours) = interval {
            reg.interval_hours = hours.max(1);
        }
        println!(
            "{}",
            trf(
                if playlist {
                    "cli.registered_playlist"
                } else {
                    "cli.registered_periodic"
                },
                &[
                    ("url", reg.url.clone()),
                    ("hours", reg.interval_hours.to_string()),
                ],
            )
        );
        channels.push(reg);
    }
    ctx.store.save_channels(&channels)?;
    Ok(())
}

fn cmd_check_scheduled(ctx: &Context) -> Result<(), String> {
    let engine = ctx.engine()?;
    let now = chrono::Utc::now();
    let mut channels = ctx.store.load_channels();
    let due = due_registrations(&channels, now);
    if due.is_empty() {
        println!("{}", tr("cli.no_due_channels"));
        return Ok(());
    }
    let mut total_ok = 0usize;
    let mut total_failed = 0usize;
    for reg_id in &due {
        let reg = match channels.iter().find(|c| &c.id == reg_id).cloned() {
            Some(r) => r,
            None => continue,
        };
        println!(
            "{}",
            trf(
                if reg.kind == RegistrationKind::Playlist {
                    "cli.checking_playlist"
                } else {
                    "cli.checking_channel"
                },
                &[(
                    "name",
                    if reg.name.is_empty() {
                        reg.url.clone()
                    } else {
                        reg.name.clone()
                    },
                )],
            )
        );
        match engine.list_collection(&reg.url, 50) {
            Ok(collection) => {
                let mut state = AppState {
                    settings: ctx.settings.clone(),
                    queue: ctx.store.load_queue(),
                    channels: channels.clone(),
                    archive: ctx.store.load_archive(),
                    processed: ctx.store.load_processed(),
                };
                let before: Vec<String> = state.queue.iter().map(|j| j.id.clone()).collect();
                let added = expand_collection_jobs(
                    &collection,
                    &mut state,
                    JobSource::Periodic,
                    Some(&reg.id),
                );
                let new_ids: Vec<String> = state
                    .queue
                    .iter()
                    .map(|j| j.id.clone())
                    .filter(|id| !before.contains(id))
                    .collect();
                ctx.store.save_queue(&state.queue)?;
                channels = state.channels;
                println!(
                    "{}",
                    trf("cli.new_videos_count", &[("count", added.to_string())])
                );
                let (ok, failed) = run_jobs(ctx, &new_ids);
                total_ok += ok;
                total_failed += failed;
            }
            Err(e) => {
                eprintln!(
                    "{}",
                    trf(
                        "cli.fetch_failed_kind",
                        &[("kind", e.kind.label()), ("message", e.message.clone())]
                    )
                );
                total_failed += 1;
            }
        }
        if let Some(stored) = channels.iter_mut().find(|c| &c.id == reg_id) {
            mark_checked(stored, chrono::Utc::now());
        }
        ctx.store.save_channels(&channels)?;
        polite_delay();
    }
    println!(
        "{}",
        trf(
            "cli.done_failed_counts",
            &[
                ("ok", total_ok.to_string()),
                ("failed", total_failed.to_string())
            ]
        )
    );
    if total_failed > 0 {
        return Err(trf(
            "cli.failed_count",
            &[("count", total_failed.to_string())],
        ));
    }
    Ok(())
}

fn cmd_queue(ctx: &Context) -> Result<(), String> {
    let queue = ctx.store.load_queue();
    if queue.is_empty() {
        println!("{}", tr("cli.queue_empty"));
        return Ok(());
    }
    for job in &queue {
        println!(
            "[{}] {} ({:.0}%) {}",
            job.status.label(),
            job.display_title(),
            job.progress_percent,
            job.url
        );
        if let Some(error) = &job.error {
            println!("{}", trf("cli.queue_error", &[("error", error.clone())]));
        }
    }
    Ok(())
}

fn cmd_history(ctx: &Context) -> Result<(), String> {
    let history = ctx.store.load_history();
    if history.is_empty() {
        println!("{}", tr("cli.history_empty"));
        return Ok(());
    }
    for entry in history.iter().rev().take(50) {
        println!(
            "[{}] {} {}",
            entry.result,
            entry.title,
            entry.finished_at.clone().unwrap_or_default()
        );
        if let Some(path) = &entry.output_path {
            println!("    {}", path);
        }
    }
    Ok(())
}

fn cmd_engine(ctx: &Context, args: &[String]) -> Result<(), String> {
    let sub = args.first().map(|s| s.as_str()).unwrap_or("");
    let experimental = args.iter().any(|a| a == "--experimental");
    let channel = if experimental {
        EngineChannel::Experimental
    } else {
        EngineChannel::Stable
    };
    let manager = EngineManager::new(ctx.paths.clone());
    match sub {
        "version" => {
            let status = manager.detect();
            match &status.active_path {
                Some(path) => {
                    let version = YtDlpEngine::new(path.clone())
                        .version()
                        .unwrap_or_else(|_| tr("common.unknown"));
                    println!("yt-dlp {} ({})", version, path.display());
                    Ok(())
                }
                None => Err(tr("cli.engine_not_found_short")),
            }
        }
        "check-update" => {
            let info = manager.check_update(channel)?;
            println!(
                "{}",
                trf("cli.engine_channel", &[("channel", channel.label())])
            );
            println!(
                "{}",
                trf(
                    "cli.engine_current",
                    &[(
                        "version",
                        info.current_version.unwrap_or_else(|| tr("common.none")),
                    )],
                )
            );
            println!(
                "{}",
                trf(
                    "cli.engine_latest",
                    &[("version", info.latest_version.clone())]
                )
            );
            println!(
                "{}",
                if info.update_available {
                    tr("cli.engine_update_available")
                } else {
                    tr("cli.engine_up_to_date")
                }
            );
            Ok(())
        }
        "update" => {
            println!(
                "{}",
                trf("cli.engine_updating", &[("channel", channel.label())])
            );
            let version = manager.apply_update(channel)?;
            println!(
                "{}",
                trf("cli.engine_updated_to", &[("version", version.clone())])
            );
            Ok(())
        }
        "rollback" => {
            let version = manager.rollback()?;
            println!(
                "{}",
                trf("cli.engine_rolled_back_to", &[("version", version.clone())])
            );
            Ok(())
        }
        "promote-experimental" => {
            let version = manager.promote_experimental()?;
            println!(
                "{}",
                trf("cli.engine_promoted", &[("version", version.clone())])
            );
            Ok(())
        }
        _ => Err(tr("cli.engine_usage")),
    }
}

fn sibling_exe(name: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    [dir.join(format!("{}.exe", name)), dir.join(name)]
        .into_iter()
        .find(|candidate| candidate.is_file())
}

fn cmd_register_native_host(ctx: &Context) -> Result<(), String> {
    let host =
        sibling_exe("YouTubeVideoDownloaderNativeHost").ok_or_else(|| tr("cli.host_not_found"))?;
    let messages = register_native_host(&host, &ctx.paths)?;
    for message in messages {
        println!("{}", message);
    }
    Ok(())
}

fn cmd_process_inbox(ctx: &Context) -> Result<(), String> {
    let requests = read_inbox(&ctx.paths);
    if requests.is_empty() {
        println!("{}", tr("cli.inbox_empty"));
        return Ok(());
    }
    let mut state = AppState {
        settings: ctx.settings.clone(),
        queue: ctx.store.load_queue(),
        channels: ctx.store.load_channels(),
        archive: ctx.store.load_archive(),
        processed: ctx.store.load_processed(),
    };
    for req in &requests {
        let handling = handle_native_request(req, &mut state);
        let mut response = handling.response;
        if let Some(expansion) = handling.expand_channel {
            match ctx.engine().and_then(|engine| {
                engine.list_collection(&expansion.url, 500).map_err(|e| {
                    trf(
                        "msg.error_with_kind",
                        &[("kind", e.kind.label()), ("message", e.message)],
                    )
                })
            }) {
                Ok(collection) => {
                    let added = expand_collection_jobs(
                        &collection,
                        &mut state,
                        expansion.source,
                        expansion.registration_id.as_deref(),
                    );
                    response.message = trf(
                        "cli.inbox_added_suffix",
                        &[
                            ("message", response.message.clone()),
                            ("count", added.to_string()),
                        ],
                    );
                    response.queue_active = state.queue_active();
                    response.queue_total = state.queue.len();
                }
                Err(e) => {
                    response = NativeResponse::error(
                        &req.request_id,
                        trf("cli.channel_fetch_failed", &[("error", e.clone())]),
                    );
                    response.app_running = true;
                    response.queue_active = state.queue_active();
                    response.queue_total = state.queue.len();
                }
            }
        }
        write_response(&ctx.paths, &response)?;
        remove_inbox(&ctx.paths, &req.request_id)?;
        println!("[{}] {}", response.status, response.message);
    }
    ctx.store.save_queue(&state.queue)?;
    ctx.store.save_channels(&state.channels)?;
    ctx.store.save_processed(&state.processed)?;
    Ok(())
}

/// Extract the global `--lang <value>` / `--lang=<value>` option from
/// anywhere in the argument list. Returns (language, remaining args).
/// An invalid value is a usage error (exit code 2).
fn extract_lang(args: Vec<String>) -> Result<(Option<LanguageSetting>, Vec<String>), (String, u8)> {
    let mut language: Option<LanguageSetting> = None;
    let mut rest: Vec<String> = Vec::new();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        let value = if arg == "--lang" {
            match iter.next() {
                Some(v) => Some(v),
                None => {
                    let message = tr("cli.lang_value_required");
                    eprintln!("{message}");
                    return Err((message, 2));
                }
            }
        } else if let Some(v) = arg.strip_prefix("--lang=") {
            Some(v.to_string())
        } else {
            rest.push(arg);
            None
        };
        if let Some(value) = value {
            match LanguageSetting::parse(&value) {
                Some(setting) => language = Some(setting),
                None => {
                    let message = trf("cli.invalid_lang", &[("value", value.clone())]);
                    eprintln!("{message}");
                    return Err((message, 2));
                }
            }
        }
    }
    Ok((language, rest))
}

/// Extract global login options `--cookies <path>` /
/// `--cookies-from-browser <name>` (also `=` forms) from anywhere.
/// They override the saved Settings login for this run only; nothing is
/// persisted and cookie contents are never read here.
fn extract_auth(args: Vec<String>) -> Result<(Option<AuthConfig>, Vec<String>), (String, u8)> {
    let mut auth: Option<AuthConfig> = None;
    let mut rest: Vec<String> = Vec::new();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        let (kind, value) = if arg == "--cookies" {
            ("file", iter.next())
        } else if let Some(v) = arg.strip_prefix("--cookies=") {
            ("file", Some(v.to_string()))
        } else if arg == "--cookies-from-browser" {
            ("browser", iter.next())
        } else if let Some(v) = arg.strip_prefix("--cookies-from-browser=") {
            ("browser", Some(v.to_string()))
        } else {
            rest.push(arg);
            continue;
        };
        let value = match value {
            Some(v) if !v.is_empty() => v,
            _ => {
                let message = format!("{arg}: value required");
                eprintln!("{message}");
                return Err((message, 2));
            }
        };
        auth = Some(if kind == "file" {
            AuthConfig {
                mode: AuthMode::CookiesFile,
                cookies_file_path: value,
                cookies_browser: CookieBrowser::Chrome,
            }
        } else {
            match CookieBrowser::from_yt_dlp_name(&value) {
                Some(browser) => AuthConfig {
                    mode: AuthMode::Browser,
                    cookies_file_path: String::new(),
                    cookies_browser: browser,
                },
                None => {
                    let message = format!(
                        "unsupported browser: {value} (chrome/firefox/edge/brave/chromium/opera/vivaldi/whale)"
                    );
                    eprintln!("{message}");
                    return Err((message, 2));
                }
            }
        });
    }
    Ok((auth, rest))
}

fn run() -> Result<(), (String, u8)> {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    // Default language for early messages (help / usage errors): the saved
    // setting if present, otherwise System. --lang overrides it below.
    let saved_language = Store::new(AppPaths::discover()).load_settings().language;
    set_global_language(saved_language);
    let (language, args) = extract_lang(raw_args)?;
    let (auth_override, args) = extract_auth(args)?;
    if let Some(setting) = language {
        set_global_language(setting);
    }
    let command = args.first().map(|s| s.as_str()).unwrap_or("help");
    match command {
        "help" | "--help" | "-h" => {
            print!("{}", tr("cli.help"));
            println!("  playlist <url> [--limit N] [--yes]");
            println!("  register-playlist <url> [--interval-hours N]");
            println!(
                "  --cookies <path> | --cookies-from-browser <name>  (login; overrides Settings)"
            );
            return Ok(());
        }
        _ => {}
    }
    let mut ctx = Context::load(language).map_err(|e| (e, 1))?;
    ctx.auth_override = auth_override;
    let rest: Vec<String> = args.iter().skip(1).cloned().collect();
    let result: Result<(), String> = match command {
        "status" => cmd_status(&ctx),
        "info" => match rest.first() {
            Some(url) => cmd_info(&ctx, url),
            None => Err(tr("cli.url_required")),
        },
        "download" => match cmd_download(&ctx, &rest) {
            Ok(JobStatus::Completed) | Ok(JobStatus::Skipped) => Ok(()),
            Ok(status) => Err(trf(
                "cli.download_not_completed",
                &[("status", status.label())],
            )),
            Err(e) => Err(e),
        },
        "channel" => cmd_channel(&ctx, &rest),
        "playlist" => cmd_playlist(&ctx, &rest),
        "register-channel" => cmd_register_channel(&ctx, &rest),
        "register-playlist" => cmd_register_playlist(&ctx, &rest),
        "check-scheduled" => cmd_check_scheduled(&ctx),
        "queue" => cmd_queue(&ctx),
        "history" => cmd_history(&ctx),
        "engine" => cmd_engine(&ctx, &rest),
        "register-native-host" => cmd_register_native_host(&ctx),
        "unregister-native-host" => unregister_native_host(&ctx.paths).map(|messages| {
            for message in messages {
                println!("{}", message);
            }
        }),
        "process-inbox" => cmd_process_inbox(&ctx),
        other => {
            eprintln!(
                "{}\n",
                trf("cli.unknown_command", &[("command", other.to_string())])
            );
            print!("{}", tr("cli.help"));
            return Err((
                trf(
                    "cli.unknown_command_short",
                    &[("command", other.to_string())],
                ),
                2,
            ));
        }
    };
    result.map_err(|e| (e, 1))
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::from(0),
        Err((message, code)) => {
            if code != 2 {
                eprintln!(
                    "{}",
                    trf("cli.error_prefix", &[("message", message.clone())])
                );
            }
            ExitCode::from(code)
        }
    }
}
