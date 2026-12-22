//! Job execution: download into a per-job temp dir, verify, then move to the
//! final location honoring folder structure, filename template and the
//! existing-file policy.

use crate::engine::{DownloadRequest, Engine, EngineError, Progress, StopReason, StopSignal};
use crate::format::{channel_folder_name, render_filename, sanitize_folder_name};
use crate::i18n::{tr, trf};
use crate::store::{exe_dir, resolve_path_in, resolve_save_dir, AppPaths};
use crate::types::{
    ErrorKind, ExistingPolicy, FolderStructure, Job, JobStatus, MediaKind, Settings, VideoInfo,
};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct JobOutcome {
    pub status: JobStatus,
    pub output_path: Option<PathBuf>,
    pub file_size: Option<i64>,
    pub error: Option<EngineError>,
    pub info: Option<VideoInfo>,
}

impl JobOutcome {
    fn failed(error: EngineError) -> Self {
        Self {
            status: JobStatus::Failed,
            output_path: None,
            file_size: None,
            error: Some(error),
            info: None,
        }
    }
}

/// The temp directory used for a job. The default (both fields empty) is
/// the app-data temp root — no PC-specific path is stored or shown. A
/// user-specified relative temp folder is resolved against the exe folder,
/// same as the save folder, not the working directory.
pub fn job_temp_dir(paths: &AppPaths, settings: &Settings, job: &Job) -> PathBuf {
    if !settings.temp_dir.trim().is_empty() {
        return resolve_path_in(&settings.temp_dir, &exe_dir()).join(&job.id);
    }
    if !job.temp_dir.trim().is_empty() {
        return resolve_path_in(&job.temp_dir, &exe_dir());
    }
    paths.temp_root.join(&job.id)
}

fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            trf(
                "core.save_folder_create_failed",
                &[
                    ("path", parent.display().to_string()),
                    ("error", e.to_string()),
                ],
            )
        })?;
    }
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(_) => {
            // Cross-volume: copy + delete.
            std::fs::copy(from, to).map_err(|e| {
                trf(
                    "core.file_move_failed",
                    &[
                        ("from", from.display().to_string()),
                        ("to", to.display().to_string()),
                        ("error", e.to_string()),
                    ],
                )
            })?;
            let _ = std::fs::remove_file(from);
            Ok(())
        }
    }
}

fn unique_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let parent = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    for i in 1..10000 {
        let candidate = parent.join(format!("{} ({}){}", stem, i, ext));
        if !candidate.exists() {
            return candidate;
        }
    }
    parent.join(format!(
        "{} ({}){}",
        stem,
        crate::types::generate_id("copy"),
        ext
    ))
}

/// Sidecar final name: replace the temp stem (video id) with the final stem,
/// keeping suffixes like `.ja.srt` or `.jpg`.
fn sidecar_final_path(sidecar: &Path, main_temp: &Path, final_main: &Path) -> PathBuf {
    let sidecar_name = sidecar
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let main_stem = main_temp
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let final_stem = final_main
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let suffix = sidecar_name
        .strip_prefix(&main_stem)
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            sidecar
                .extension()
                .map(|e| format!(".{}", e.to_string_lossy()))
                .unwrap_or_default()
        });
    let parent = final_main
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_default();
    parent.join(format!("{}{}", final_stem, suffix))
}

/// Resolve (final_dir, base_name) for a job from metadata, applying folder
/// structure and filename template. Shared by the pre-download existing
/// check and the post-download move so both compute identical paths.
fn resolve_final_location(
    job: &Job,
    settings: &Settings,
    save_dir: &Path,
    info: Option<&VideoInfo>,
) -> (PathBuf, String) {
    let title = info
        .map(|i| i.title.clone())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| job.title.clone());
    let channel = info
        .map(|i| i.channel.clone())
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| job.channel.clone());
    let upload_date = info.and_then(|i| i.upload_date.clone());
    let video_id = info
        .map(|i| i.id.clone())
        .filter(|id| !id.is_empty())
        .or_else(|| job.video_id.clone())
        .unwrap_or_default();
    let resolution = match job.format.kind {
        MediaKind::Audio => None,
        MediaKind::Video => {
            let from_info = info.and_then(|i| {
                let cap = job.format.max_height.unwrap_or(u32::MAX);
                i.formats
                    .iter()
                    .filter_map(|f| f.height)
                    .filter(|h| *h <= cap)
                    .max()
                    .or_else(|| i.max_height())
            });
            from_info
                .or(job.format.max_height)
                .map(|h| format!("{}p", h))
        }
    };
    let codec = match job.format.kind {
        MediaKind::Audio => {
            if job.format.audio_codec == crate::types::AudioCodec::Any {
                None
            } else {
                Some(job.format.audio_codec.label().to_string())
            }
        }
        MediaKind::Video => {
            if job.format.video_codec == crate::types::VideoCodec::Any {
                None
            } else {
                Some(job.format.video_codec.label().to_string())
            }
        }
    };
    let template = if job.filename_template.trim().is_empty() {
        settings.filename_template.clone()
    } else {
        job.filename_template.clone()
    };
    let base_name = render_filename(
        &template,
        &title,
        &channel,
        upload_date.as_deref(),
        &video_id,
        resolution.as_deref(),
        codec.as_deref(),
    );
    let mut final_dir = save_dir.to_path_buf();
    // Channel/playlist grouping folder (v1.1.0) wins over the generic
    // folder-structure setting; single videos only group when enabled.
    let handle = info
        .map(|i| i.channel_handle.clone())
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| job.channel_handle.clone());
    let channel_id = info.map(|i| i.channel_id.clone()).unwrap_or_default();
    if let Some(group) = job.group_folder.as_deref().filter(|g| !g.trim().is_empty()) {
        final_dir = final_dir.join(sanitize_folder_name(group));
        return (final_dir, base_name);
    }
    if settings.group_single_by_channel {
        final_dir = final_dir.join(channel_folder_name(
            settings.folder_name_mode,
            &channel,
            &handle,
            &channel_id,
        ));
        return (final_dir, base_name);
    }
    match job.folder_structure {
        FolderStructure::Flat => {}
        FolderStructure::ByChannel => {
            final_dir = final_dir.join(channel_folder_name(
                settings.folder_name_mode,
                &channel,
                &handle,
                &channel_id,
            ));
        }
        FolderStructure::ByChannelYear => {
            let name =
                channel_folder_name(settings.folder_name_mode, &channel, &handle, &channel_id);
            let year = upload_date
                .as_deref()
                .filter(|d| d.len() >= 4)
                .map(|d| d[0..4].to_string())
                .unwrap_or_else(|| chrono::Utc::now().format("%Y").to_string());
            final_dir = final_dir.join(name).join(year);
        }
    }
    (final_dir, base_name)
}

pub fn execute_job(
    paths: &AppPaths,
    settings: &Settings,
    job: &Job,
    engine: &dyn Engine,
    progress_cb: &dyn Fn(Progress),
    stop: &StopSignal,
) -> JobOutcome {
    if let Err(e) = crate::url::validate_youtube_url(&job.url) {
        return JobOutcome::failed(EngineError::new(ErrorKind::Unknown, e));
    }
    // Job-level folder wins over the settings folder; either may be the
    // relative initial default (`downloads`) or another relative path, so
    // resolve against the exe folder here — the single point every entry
    // path (GUI, CLI, channel/periodic expansion, native inbox) funnels
    // through. Empty means unset and also resolves to `downloads`. The
    // final folder is created below (`create_dir_all`) before the move.
    let save_dir_raw = if !job.save_dir.trim().is_empty() {
        job.save_dir.as_str()
    } else {
        settings.save_dir.as_str()
    };
    let save_dir = resolve_save_dir(save_dir_raw);
    if stop.is_stopped() {
        return JobOutcome {
            status: match stop.reason() {
                Some(StopReason::Pause) => JobStatus::Paused,
                _ => JobStatus::Cancelled,
            },
            output_path: None,
            file_size: None,
            error: None,
            info: None,
        };
    }

    // Existing-file Skip policy: check before downloading so we do not
    // re-download a file that is already in the save folder. A failed
    // info fetch never blocks the download itself.
    if job.existing_policy == ExistingPolicy::Skip {
        if let Ok(info) = engine.fetch_info(&job.url) {
            if !info.title.is_empty() {
                let (final_dir, base_name) =
                    resolve_final_location(job, settings, &save_dir, Some(&info));
                let candidate_exts: Vec<&str> = match job.format.container.extension() {
                    Some(ext) => vec![ext],
                    None => vec!["mp4", "mkv", "webm", "m4a", "opus", "ogg", "flac", "mp3"],
                };
                for ext in candidate_exts {
                    let candidate = final_dir.join(format!("{}.{}", base_name, ext));
                    if let Ok(meta) = std::fs::metadata(&candidate) {
                        if meta.is_file() && meta.len() > 0 {
                            return JobOutcome {
                                status: JobStatus::Skipped,
                                output_path: Some(candidate),
                                file_size: Some(meta.len() as i64),
                                error: None,
                                info: Some(info),
                            };
                        }
                    }
                }
            }
        }
    }

    let temp_dir = job_temp_dir(paths, settings, job);
    if let Err(e) = std::fs::create_dir_all(&temp_dir) {
        return JobOutcome::failed(EngineError::new(
            ErrorKind::SavePath,
            trf(
                "core.temp_folder_create_failed",
                &[
                    ("path", temp_dir.display().to_string()),
                    ("error", e.to_string()),
                ],
            ),
        ));
    }

    let request = DownloadRequest {
        url: job.url.clone(),
        format: job.format.clone(),
        auto: settings.auto_setting,
        temp_dir: temp_dir.clone(),
        fragment_parallel: settings.fragment_parallel,
        retries: settings.retries,
        download_subtitles: settings.download_subtitles,
        subtitle_langs: settings.subtitle_langs.clone(),
        download_thumbnail: settings.download_thumbnail,
        embed_metadata: settings.embed_metadata,
        ffmpeg_path: crate::engine_manager::detect_ffmpeg(&settings.ffmpeg_path),
        live_from_start: settings.live_from_start,
    };

    let outcome = match engine.download(&request, progress_cb, stop) {
        Ok(o) => o,
        Err(e) => {
            // Keep partial files in the temp dir for resume.
            let status = if e.kind == ErrorKind::Cancelled || stop.is_stopped() {
                match stop.reason() {
                    Some(StopReason::Pause) => JobStatus::Paused,
                    _ => JobStatus::Cancelled,
                }
            } else {
                JobStatus::Failed
            };
            return JobOutcome {
                status,
                output_path: None,
                file_size: None,
                error: Some(e),
                info: None,
            };
        }
    };

    let info = outcome.info.clone();
    let main_size = std::fs::metadata(&outcome.main_file)
        .map(|m| m.len())
        .unwrap_or(0);
    if !outcome.main_file.exists() || main_size == 0 {
        return JobOutcome {
            status: JobStatus::Failed,
            output_path: None,
            file_size: None,
            error: Some(EngineError::new(
                ErrorKind::Unknown,
                tr("core.downloaded_file_empty"),
            )),
            info,
        };
    }

    let (final_dir, base_name) = resolve_final_location(job, settings, &save_dir, info.as_ref());
    let ext = outcome
        .main_file
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();

    if let Err(e) = std::fs::create_dir_all(&final_dir) {
        return JobOutcome {
            status: JobStatus::Failed,
            output_path: None,
            file_size: None,
            error: Some(EngineError::new(
                ErrorKind::SavePath,
                trf(
                    "core.save_folder_create_failed",
                    &[
                        ("path", final_dir.display().to_string()),
                        ("error", e.to_string()),
                    ],
                ),
            )),
            info,
        };
    }

    let file_name = if ext.is_empty() {
        base_name.clone()
    } else {
        format!("{}.{}", base_name, ext)
    };
    let mut final_path = final_dir.join(&file_name);

    if final_path.exists() {
        match job.existing_policy {
            ExistingPolicy::Skip => {
                let size = std::fs::metadata(&final_path).map(|m| m.len() as i64).ok();
                let _ = std::fs::remove_dir_all(&temp_dir);
                return JobOutcome {
                    status: JobStatus::Skipped,
                    output_path: Some(final_path),
                    file_size: size,
                    error: None,
                    info,
                };
            }
            ExistingPolicy::Rename => {
                final_path = unique_path(&final_path);
            }
            ExistingPolicy::Overwrite => {}
        }
    }

    // Move main file (with backup/restore when overwriting).
    let backup_path = if final_path.exists() {
        let backup = final_dir.join(format!(".{}.bak-{}", file_name, std::process::id()));
        match std::fs::rename(&final_path, &backup) {
            Ok(()) => Some(backup),
            Err(_) => None,
        }
    } else {
        None
    };
    if let Err(e) = move_file(&outcome.main_file, &final_path) {
        if let Some(backup) = &backup_path {
            let _ = std::fs::rename(backup, &final_path);
        }
        return JobOutcome {
            status: JobStatus::Failed,
            output_path: None,
            file_size: None,
            error: Some(EngineError::new(ErrorKind::SavePath, e)),
            info,
        };
    }
    if let Some(backup) = &backup_path {
        let _ = std::fs::remove_file(backup);
    }

    // Move sidecars next to the main file.
    for sidecar in &outcome.sidecars {
        let mut target = sidecar_final_path(sidecar, &outcome.main_file, &final_path);
        if target.exists() {
            match job.existing_policy {
                ExistingPolicy::Skip => continue,
                ExistingPolicy::Rename => target = unique_path(&target),
                ExistingPolicy::Overwrite => {
                    let _ = std::fs::remove_file(&target);
                }
            }
        }
        let _ = move_file(sidecar, &target);
    }

    let file_size = std::fs::metadata(&final_path).map(|m| m.len() as i64).ok();
    let _ = std::fs::remove_dir_all(&temp_dir);
    JobOutcome {
        status: JobStatus::Completed,
        output_path: Some(final_path),
        file_size,
        error: None,
        info,
    }
}
