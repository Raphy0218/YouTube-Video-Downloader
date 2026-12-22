//! Format compatibility, yt-dlp format-selector planning, auto choice and
//! filename rendering.

use crate::i18n::{tr, trf};
use crate::types::{
    AudioCodec, Container, FormatInfo, FormatSettings, HdrPreference, MediaKind, VideoCodec,
};

/// Check whether a container/codec combination can be merged without
/// re-encoding. Err carries a localized explanation for the UI.
pub fn compatibility(
    container: Container,
    video_codec: VideoCodec,
    audio_codec: AudioCodec,
    kind: MediaKind,
) -> Result<(), String> {
    if kind == MediaKind::Audio {
        // Container choice does not apply to audio-only downloads.
        return Ok(());
    }
    let video_ok = match container {
        Container::Mp4 => matches!(
            video_codec,
            VideoCodec::Any | VideoCodec::H264 | VideoCodec::Hevc | VideoCodec::Av1
        ),
        Container::Mkv | Container::Original => true,
        Container::Webm => matches!(
            video_codec,
            VideoCodec::Any | VideoCodec::Vp9 | VideoCodec::Av1
        ),
    };
    if !video_ok {
        return Err(trf(
            "core.compat_video",
            &[
                ("codec", video_codec.label()),
                ("container", container.label()),
                (
                    "alternatives",
                    if container == Container::Mp4 {
                        "MKV / WebM".to_string()
                    } else {
                        "MP4 / MKV".to_string()
                    },
                ),
            ],
        ));
    }
    let audio_ok = match container {
        Container::Mp4 => matches!(audio_codec, AudioCodec::Any | AudioCodec::Aac),
        Container::Mkv | Container::Original => true,
        Container::Webm => matches!(
            audio_codec,
            AudioCodec::Any | AudioCodec::Opus | AudioCodec::Vorbis
        ),
    };
    if !audio_ok {
        return Err(trf(
            "core.compat_audio",
            &[
                ("codec", audio_codec.label()),
                ("container", container.label()),
                (
                    "alternative",
                    if container == Container::Mp4 {
                        tr("core.compat_or_aac")
                    } else {
                        tr("core.compat_or_opus")
                    },
                ),
            ],
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct FormatPlan {
    pub selector: String,
    pub merge_output_format: Option<String>,
    pub extract_audio_format: Option<String>,
    pub notes: Vec<String>,
}

/// Container-compatible codec constraint for the selector, so relaxation
/// never produces a combination that cannot be muxed into the chosen
/// container (e.g. VP9+Opus into MP4).
fn container_video_filter(container: Container) -> Option<&'static str> {
    match container {
        Container::Mp4 => Some("[vcodec~='^(avc1|hev1|hvc1|av01)']"),
        Container::Webm => Some("[vcodec~='^(vp09|vp9|av01)']"),
        Container::Mkv | Container::Original => None,
    }
}

fn container_audio_filter(container: Container) -> Option<&'static str> {
    match container {
        Container::Mp4 => Some("[acodec^=mp4a]"),
        Container::Webm => Some("[acodec~='^(opus|vorbis)']"),
        Container::Mkv | Container::Original => None,
    }
}

fn video_filter(
    fmt: &FormatSettings,
    use_height: bool,
    use_fps: bool,
    use_codec: bool,
    hdr: Option<&str>,
) -> String {
    let mut f = String::new();
    if use_height {
        if let Some(h) = fmt.max_height {
            f.push_str(&format!("[height<={}]", h));
        }
    }
    if use_fps {
        if let Some(fps) = fmt.max_fps {
            f.push_str(&format!("[fps<={}]", fps));
        }
    }
    if use_codec {
        if let Some(prefix) = fmt.video_codec.filter_prefix() {
            f.push_str(&format!("[vcodec^={}]", prefix));
        } else if let Some(cf) = container_video_filter(fmt.container) {
            f.push_str(cf);
        }
    } else if let Some(cf) = container_video_filter(fmt.container) {
        // Even when relaxing the user's codec choice, keep the container
        // compatibility constraint.
        f.push_str(cf);
    }
    if let Some(range) = hdr {
        f.push_str(&format!("[dynamic_range={}]", range));
    }
    f
}

fn audio_filter(fmt: &FormatSettings, use_codec: bool, use_cap: bool) -> String {
    let mut f = String::new();
    let container_constrain = fmt.kind == MediaKind::Video;
    if use_codec {
        if let Some(prefix) = fmt.audio_codec.filter_prefix() {
            f.push_str(&format!("[acodec^={}]", prefix));
        } else if container_constrain {
            if let Some(cf) = container_audio_filter(fmt.container) {
                f.push_str(cf);
            }
        }
    } else if container_constrain {
        if let Some(cf) = container_audio_filter(fmt.container) {
            f.push_str(cf);
        }
    }
    if use_cap {
        if let Some(cap) = fmt.audio_quality.abr_cap() {
            f.push_str(&format!("[abr<={}]", cap));
        }
    }
    f
}

/// Build the yt-dlp format selector for the requested settings.
///
/// The selector is a progressive-relaxation chain: the exact request first,
/// then progressively dropping the audio-codec, video-codec, fps and height
/// constraints, ending in `bv*+ba/b` so a download still succeeds when the
/// exact combination is not offered. No re-encoding is ever requested for
/// video (merge container only); audio extraction only converts when a
/// specific audio codec was chosen.
pub fn build_format_selector(fmt: &FormatSettings, auto: bool) -> FormatPlan {
    let mut notes = Vec::new();
    if auto {
        notes.push(tr("core.note_auto"));
    }
    match fmt.kind {
        MediaKind::Audio => {
            let mut alts: Vec<String> = Vec::new();
            let full = format!("ba{}", audio_filter(fmt, true, true));
            alts.push(full);
            if fmt.audio_codec != AudioCodec::Any {
                alts.push(format!("ba{}", audio_filter(fmt, false, true)));
            }
            if fmt.audio_quality.abr_cap().is_some() {
                alts.push("ba".to_string());
            }
            alts.push("ba/b".to_string());
            // Deduplicate while keeping order; final element already ends /b.
            let mut seen = Vec::new();
            for a in alts {
                if !seen.contains(&a) {
                    seen.push(a);
                }
            }
            let selector = if seen.last().map(|s| s.as_str()) == Some("ba/b") {
                let mut parts = seen[..seen.len() - 1].to_vec();
                parts.push("ba".to_string());
                parts.push("b".to_string());
                let mut dedup: Vec<String> = Vec::new();
                for p in parts {
                    if !dedup.contains(&p) {
                        dedup.push(p);
                    }
                }
                dedup.join("/")
            } else {
                seen.join("/")
            };
            let extract = fmt.audio_codec.extract_format().map(|s| s.to_string());
            if extract.is_some() {
                notes.push(trf(
                    "core.note_audio_convert",
                    &[("codec", fmt.audio_codec.label())],
                ));
            } else {
                notes.push(tr("core.note_audio_original"));
            }
            FormatPlan {
                selector,
                merge_output_format: None,
                extract_audio_format: extract,
                notes,
            }
        }
        MediaKind::Video => {
            // (use_height, use_fps, use_video_codec, use_audio_codec, use_abr_cap)
            let levels: [(bool, bool, bool, bool, bool); 6] = [
                (true, true, true, true, true),
                (true, true, true, false, false),
                (true, true, false, false, false),
                (true, false, false, false, false),
                (false, false, false, false, false),
                (false, false, false, false, false),
            ];
            let build_alt = |level: usize, hdr: Option<&str>| -> String {
                let (h, fps, vc, ac, cap) = levels[level.min(levels.len() - 1)];
                format!(
                    "bv*{}+ba{}",
                    video_filter(fmt, h, fps, vc, hdr),
                    audio_filter(fmt, ac, cap)
                )
            };
            let mut alts: Vec<String> = Vec::new();
            let push = |alts: &mut Vec<String>, alt: String| {
                if !alts.contains(&alt) {
                    alts.push(alt);
                }
            };
            match fmt.hdr {
                HdrPreference::Any => {
                    for level in 0..4 {
                        push(&mut alts, build_alt(level, None));
                    }
                }
                HdrPreference::Prefer => {
                    notes.push(tr("core.note_hdr_prefer"));
                    push(&mut alts, build_alt(0, Some("HDR")));
                    push(&mut alts, build_alt(2, Some("HDR")));
                    for level in 0..4 {
                        push(&mut alts, build_alt(level, None));
                    }
                }
                HdrPreference::Only => {
                    notes.push(tr("core.note_hdr_only").to_string());
                    for level in [0usize, 2, 3] {
                        push(&mut alts, build_alt(level, Some("HDR")));
                    }
                    push(&mut alts, "bv*[dynamic_range=HDR]+ba".to_string());
                }
                HdrPreference::SdrOnly => {
                    notes.push(tr("core.note_sdr_only"));
                    for level in [0usize, 2, 3] {
                        push(&mut alts, build_alt(level, Some("SDR")));
                    }
                    push(&mut alts, "bv*[dynamic_range=SDR]+ba".to_string());
                }
            }
            // Progressive (single-file) fallback respecting the height cap,
            // then the universal fallback.
            if let Some(h) = fmt.max_height {
                push(&mut alts, format!("b[height<={}]", h));
            }
            push(&mut alts, "bv*+ba".to_string());
            push(&mut alts, "b".to_string());
            let selector = alts.join("/");
            let merge = fmt.container.extension().map(|s| s.to_string());
            if let Some(ext) = &merge {
                notes.push(trf(
                    "core.note_merge_container",
                    &[("container", ext.to_uppercase())],
                ));
            } else {
                notes.push(tr("core.note_container_original"));
            }
            if fmt.max_height.is_some() || fmt.max_fps.is_some() {
                notes.push(tr("core.note_closest_format").to_string());
            }
            FormatPlan {
                selector,
                merge_output_format: merge,
                extract_audio_format: None,
                notes,
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutoChoice {
    pub video_format_id: Option<String>,
    pub audio_format_id: Option<String>,
    pub summary: String,
}

fn codec_matches_video(codec: VideoCodec, vcodec: &str) -> bool {
    let v = vcodec.to_lowercase();
    match codec {
        VideoCodec::Any => true,
        VideoCodec::Av1 => v.starts_with("av01") || v.contains("av1"),
        VideoCodec::Vp9 => v.starts_with("vp"),
        VideoCodec::H264 => v.starts_with("avc") || v.contains("h264"),
        VideoCodec::Hevc => v.starts_with("hev") || v.starts_with("hvc") || v.contains("hevc"),
    }
}

fn codec_matches_audio(codec: AudioCodec, acodec: &str) -> bool {
    let a = acodec.to_lowercase();
    match codec {
        AudioCodec::Any => true,
        AudioCodec::Opus => a.starts_with("opus"),
        AudioCodec::Aac => a.starts_with("mp4a") || a.contains("aac"),
        AudioCodec::Flac => a.starts_with("flac"),
        AudioCodec::Vorbis => a.starts_with("vorbis"),
    }
}

fn video_score(f: &FormatInfo, baseline: &FormatSettings) -> f64 {
    let mut score = 0.0;
    let height = f.height.unwrap_or(0) as f64;
    match baseline.max_height {
        Some(cap) => {
            if height <= cap as f64 {
                // Prefer the largest height at or under the cap.
                score += 1000.0 + height;
            } else {
                score += 1000.0 - (height - cap as f64);
            }
        }
        None => score += height,
    }
    if let Some(cap) = baseline.max_fps {
        let fps = f.fps.unwrap_or(0.0);
        if fps <= cap as f64 + 0.5 {
            score += 50.0;
        } else {
            score -= 50.0;
        }
    }
    if let Some(v) = &f.vcodec {
        if codec_matches_video(baseline.video_codec, v) {
            score += 200.0;
        }
    }
    match baseline.hdr {
        HdrPreference::Prefer | HdrPreference::Only => {
            if f.is_hdr() {
                score += 300.0;
            }
        }
        HdrPreference::SdrOnly => {
            if f.is_hdr() {
                score -= 300.0;
            }
        }
        HdrPreference::Any => {}
    }
    if let Some(ext) = baseline.container.extension() {
        if f.ext.eq_ignore_ascii_case(ext) {
            score += 20.0;
        }
    }
    if baseline.kind == MediaKind::Video {
        if let Some(v) = &f.vcodec {
            let v = v.to_lowercase();
            let compatible = match baseline.container {
                Container::Mp4 => {
                    v.starts_with("avc")
                        || v.starts_with("hev")
                        || v.starts_with("hvc")
                        || v.starts_with("av01")
                }
                Container::Webm => v.starts_with("vp") || v.starts_with("av01"),
                Container::Mkv | Container::Original => true,
            };
            score += if compatible { 10000.0 } else { -10000.0 };
        }
    }
    score += f.tbr.unwrap_or(0.0) / 10000.0;
    score
}

fn audio_score(f: &FormatInfo, baseline: &FormatSettings) -> f64 {
    let mut score = 0.0;
    let abr = f.abr.or(f.tbr).unwrap_or(0.0);
    match baseline.audio_quality.abr_cap() {
        Some(cap) => {
            if abr <= cap as f64 + 1.0 {
                score += 1000.0 + abr;
            } else {
                score += 1000.0 - (abr - cap as f64);
            }
        }
        None => score += abr,
    }
    if let Some(a) = &f.acodec {
        if codec_matches_audio(baseline.audio_codec, a) {
            score += 200.0;
        }
        if baseline.kind == MediaKind::Video {
            let a = a.to_lowercase();
            let compatible = match baseline.container {
                Container::Mp4 => a.starts_with("mp4a"),
                Container::Webm => a.starts_with("opus") || a.starts_with("vorbis"),
                Container::Mkv | Container::Original => true,
            };
            score += if compatible { 10000.0 } else { -10000.0 };
        }
    }
    score
}

/// Pick the available formats closest to the auto-setting baseline.
/// Used for display; the actual download uses the selector chain.
pub fn choose_format_auto(formats: &[FormatInfo], baseline: &FormatSettings) -> Option<AutoChoice> {
    if formats.is_empty() {
        return None;
    }
    let best_audio = formats
        .iter()
        .filter(|f| f.has_audio() && !f.has_video())
        .max_by(|a, b| {
            audio_score(a, baseline)
                .partial_cmp(&audio_score(b, baseline))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    if baseline.kind == MediaKind::Audio {
        let audio = best_audio.or_else(|| formats.iter().find(|f| f.has_audio()))?;
        let abr = audio
            .abr
            .or(audio.tbr)
            .map(|v| format!(" {:.0}kbps", v))
            .unwrap_or_default();
        return Some(AutoChoice {
            video_format_id: None,
            audio_format_id: Some(audio.format_id.clone()),
            summary: trf(
                "core.auto_audio_summary",
                &[
                    ("codec", audio.acodec.clone().unwrap_or_default()),
                    ("ext", audio.ext.clone()),
                    ("abr", abr),
                ],
            ),
        });
    }
    let best_video = formats.iter().filter(|f| f.has_video()).max_by(|a, b| {
        video_score(a, baseline)
            .partial_cmp(&video_score(b, baseline))
            .unwrap_or(std::cmp::Ordering::Equal)
    })?;
    let resolution = match (best_video.width, best_video.height) {
        (Some(w), Some(h)) => format!("{}x{}", w, h),
        (_, Some(h)) => format!("{}p", h),
        _ => tr("core.auto_resolution_unknown"),
    };
    let hdr = if best_video.is_hdr() { " HDR" } else { "" };
    let audio_part = match best_audio {
        Some(a) => trf(
            "core.auto_audio_part",
            &[("codec", a.acodec.clone().unwrap_or_else(|| a.ext.clone()))],
        ),
        None => String::new(),
    };
    Some(AutoChoice {
        video_format_id: Some(best_video.format_id.clone()),
        audio_format_id: best_audio.map(|a| a.format_id.clone()),
        summary: trf(
            "core.auto_video_summary",
            &[
                ("resolution", resolution),
                ("codec", best_video.vcodec.clone().unwrap_or_default()),
                ("ext", best_video.ext.clone()),
                ("hdr", hdr.to_string()),
                ("audio", audio_part),
            ],
        ),
    })
}

const RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Make a string safe as a Windows file name (no extension handling).
pub fn sanitize_filename(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => out.push('_'),
            c if (c as u32) < 0x20 || (c as u32) == 0x7f => out.push('_'),
            c => out.push(c),
        }
    }
    // Collapse runs of whitespace to a single space.
    let mut collapsed = String::with_capacity(out.len());
    let mut last_space = false;
    for c in out.chars() {
        if c == ' ' || c == '\t' {
            if !last_space {
                collapsed.push(' ');
            }
            last_space = true;
        } else {
            collapsed.push(c);
            last_space = false;
        }
    }
    let mut result = collapsed.trim_matches(|c| c == ' ' || c == '.').to_string();
    // Windows reserved device names (also with an extension).
    let stem = result
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    if RESERVED_NAMES.contains(&stem.as_str()) {
        result = format!("{}_", result);
    }
    // Length cap (~180 chars) to stay well under path limits.
    if result.chars().count() > 180 {
        result = result.chars().take(180).collect();
        result = result.trim_matches(|c| c == ' ' || c == '.').to_string();
    }
    if result.is_empty() {
        tr("common.untitled")
    } else {
        result
    }
}

/// Render a filename template. Tokens: {title} {channel} {date} {id}
/// {resolution} {codec}. `upload_date` is YYYYMMDD; rendered as YYYY-MM-DD.
pub fn render_filename(
    template: &str,
    title: &str,
    channel: &str,
    upload_date: Option<&str>,
    video_id: &str,
    resolution: Option<&str>,
    codec: Option<&str>,
) -> String {
    let date = match upload_date {
        Some(d) if d.len() == 8 && d.chars().all(|c| c.is_ascii_digit()) => {
            format!("{}-{}-{}", &d[0..4], &d[4..6], &d[6..8])
        }
        Some(d) => d.to_string(),
        None => String::new(),
    };
    let untitled = tr("common.untitled");
    let title = if title.trim().is_empty() {
        untitled.as_str()
    } else {
        title
    };
    let rendered = template
        .replace("{title}", title)
        .replace("{channel}", channel)
        .replace("{date}", &date)
        .replace("{id}", video_id)
        .replace("{resolution}", resolution.unwrap_or(""))
        .replace("{codec}", codec.unwrap_or(""));
    sanitize_filename(&rendered)
}

/// Maximum length (chars) for a grouping folder name, so deep save paths
/// stay well under Windows path limits.
pub const MAX_FOLDER_NAME_CHARS: usize = 80;

/// Make a string safe as a single Windows folder name: invalid characters
/// replaced, trailing dots/spaces trimmed, reserved names escaped, length
/// capped. Returns an empty string when nothing usable remains (callers
/// then fall back to an id).
pub fn sanitize_folder_name(name: &str) -> String {
    let cleaned = sanitize_filename(name);
    if cleaned == tr("common.untitled") && name.trim().is_empty() {
        return String::new();
    }
    let mut result: String = cleaned.chars().take(MAX_FOLDER_NAME_CHARS).collect();
    result = result.trim_matches(|c| c == ' ' || c == '.').to_string();
    result
}

/// Folder name for a channel, honoring the handle/channel-name setting.
/// Falls back: chosen name -> other name -> channel id -> localized
/// "unknown channel".
pub fn channel_folder_name(
    mode: crate::types::FolderNameMode,
    channel_name: &str,
    channel_handle: &str,
    channel_id: &str,
) -> String {
    use crate::types::FolderNameMode;
    let handle = channel_handle.trim();
    let handle = if handle.is_empty() {
        String::new()
    } else if handle.starts_with('@') {
        handle.to_string()
    } else {
        format!("@{}", handle)
    };
    let (first, second) = match mode {
        FolderNameMode::Handle => (handle.as_str(), channel_name),
        FolderNameMode::ChannelName => (channel_name, handle.as_str()),
    };
    for candidate in [first, second, channel_id] {
        let name = sanitize_folder_name(candidate);
        if !name.is_empty() {
            return name;
        }
    }
    sanitize_folder_name(&tr("core.unknown_channel"))
}

/// Folder name for a playlist: playlist title, falling back to playlist id.
pub fn playlist_folder_name(playlist_title: &str, playlist_id: &str) -> String {
    let name = sanitize_folder_name(playlist_title);
    if !name.is_empty() {
        return name;
    }
    let name = sanitize_folder_name(playlist_id);
    if !name.is_empty() {
        return name;
    }
    sanitize_folder_name(&tr("core.unknown_playlist"))
}
