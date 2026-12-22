//! YouTube URL validation and id extraction. Only YouTube hosts are accepted.

use crate::i18n::tr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UrlKind {
    Video { id: String },
    Channel,
    Playlist { id: String },
    Other,
}

pub fn is_valid_video_id(id: &str) -> bool {
    (6..=20).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub fn is_valid_channel_id(id: &str) -> bool {
    (6..=64).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

struct Parsed {
    scheme: String,
    host: String,
    path: String,
    query: String,
}

fn parse_url(url: &str) -> Result<Parsed, String> {
    let url = url.trim();
    if url.is_empty() {
        return Err(tr("core.url_empty"));
    }
    if url.chars().any(|c| c.is_control() || c == ' ') {
        return Err(tr("core.url_invalid_chars"));
    }
    let (scheme, rest) = url
        .split_once("://")
        .ok_or_else(|| tr("core.url_malformed"))?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "https" && scheme != "http" {
        return Err(tr("core.url_http_only"));
    }
    let (authority, tail) = match rest.find(['/', '?', '#']) {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    if authority.contains('@') {
        return Err(tr("core.url_credentials"));
    }
    let host = authority
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if host.is_empty() {
        return Err(tr("core.url_no_host"));
    }
    let tail = tail.split('#').next().unwrap_or("");
    let (path, query) = match tail.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (tail.to_string(), String::new()),
    };
    Ok(Parsed {
        scheme,
        host,
        path,
        query,
    })
}

fn is_youtube_host(host: &str) -> bool {
    host == "youtube.com"
        || host.ends_with(".youtube.com")
        || host == "youtu.be"
        || host.ends_with(".youtu.be")
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(percent_decode(v));
            }
        } else if pair == key {
            return Some(String::new());
        }
    }
    None
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && (bytes[i + 1] as char).is_ascii_hexdigit()
            && (bytes[i + 2] as char).is_ascii_hexdigit()
        {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("0");
            out.push(u8::from_str_radix(hex, 16).unwrap_or(b'%'));
            i += 3;
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn path_segments(path: &str) -> Vec<String> {
    path.split('/')
        .filter(|s| !s.is_empty())
        .map(percent_decode)
        .collect()
}

fn kind_of(parsed: &Parsed) -> Result<UrlKind, String> {
    if !is_youtube_host(&parsed.host) {
        return Err(tr("core.url_not_youtube"));
    }
    let segments = path_segments(&parsed.path);
    if parsed.host == "youtu.be" || parsed.host.ends_with(".youtu.be") {
        if let Some(id) = segments.first() {
            if is_valid_video_id(id) {
                return Ok(UrlKind::Video { id: id.clone() });
            }
            return Err(tr("core.url_bad_video_id"));
        }
        return Ok(UrlKind::Other);
    }
    match segments.first().map(|s| s.as_str()) {
        Some("watch") => {
            if let Some(id) = query_param(&parsed.query, "v") {
                if is_valid_video_id(&id) {
                    return Ok(UrlKind::Video { id });
                }
                return Err(tr("core.url_bad_video_id"));
            }
            Err(tr("core.url_no_video_id"))
        }
        Some("shorts") | Some("live") | Some("embed") | Some("v") => match segments.get(1) {
            Some(id) if is_valid_video_id(id) => Ok(UrlKind::Video { id: id.clone() }),
            _ => Err(tr("core.url_bad_video_id")),
        },
        Some("playlist") => match query_param(&parsed.query, "list") {
            Some(id) if is_valid_playlist_id(&id) => Ok(UrlKind::Playlist { id }),
            Some(_) => Err(tr("core.url_bad_playlist_id")),
            _ => Ok(UrlKind::Other),
        },
        Some(seg) if seg.starts_with('@') && seg.len() > 1 => Ok(UrlKind::Channel),
        Some("channel") => match segments.get(1) {
            Some(id) if is_valid_channel_id(id) => Ok(UrlKind::Channel),
            _ => Err(tr("core.url_bad_channel_id")),
        },
        Some("c") | Some("user") => {
            if segments.get(1).map(|s| !s.is_empty()).unwrap_or(false) {
                Ok(UrlKind::Channel)
            } else {
                Ok(UrlKind::Other)
            }
        }
        _ => {
            // A watch URL can also carry a playlist; a bare list= is a playlist.
            if let Some(id) = query_param(&parsed.query, "list") {
                if is_valid_playlist_id(&id) {
                    return Ok(UrlKind::Playlist { id });
                }
            }
            Ok(UrlKind::Other)
        }
    }
}

/// Validate a URL as a YouTube URL and classify it.
/// http is accepted (treated the same as https); other schemes/hosts are rejected.
pub fn validate_youtube_url(url: &str) -> Result<UrlKind, String> {
    let parsed = parse_url(url)?;
    kind_of(&parsed)
}

/// Like `validate_youtube_url` but requires https (native messaging rule).
pub fn validate_youtube_url_https(url: &str) -> Result<UrlKind, String> {
    let parsed = parse_url(url)?;
    if parsed.scheme != "https" {
        return Err(tr("core.url_https_youtube_only"));
    }
    kind_of(&parsed)
}

pub fn extract_video_id(url: &str) -> Option<String> {
    match validate_youtube_url(url) {
        Ok(UrlKind::Video { id }) => Some(id),
        _ => None,
    }
}

pub fn is_channel_url(url: &str) -> bool {
    matches!(validate_youtube_url(url), Ok(UrlKind::Channel))
}

pub fn extract_channel_id(url: &str) -> Option<String> {
    let parsed = parse_url(url).ok()?;
    if !is_youtube_host(&parsed.host) {
        return None;
    }
    let segments = path_segments(&parsed.path);
    if segments.first().map(|s| s.as_str()) == Some("channel") {
        let id = segments.get(1)?;
        if is_valid_channel_id(id) {
            return Some(id.clone());
        }
    }
    None
}

/// A human-readable channel name guess from the URL (@handle etc.).
pub fn channel_display_name(url: &str) -> Option<String> {
    let parsed = parse_url(url).ok()?;
    if !is_youtube_host(&parsed.host) {
        return None;
    }
    let segments = path_segments(&parsed.path);
    match segments.first().map(|s| s.as_str()) {
        Some(seg) if seg.starts_with('@') => Some(seg.to_string()),
        Some("c") | Some("user") => segments.get(1).cloned(),
        Some("channel") => segments.get(1).cloned(),
        _ => None,
    }
}

const CHANNEL_TABS: [&str; 8] = [
    "videos",
    "shorts",
    "streams",
    "playlists",
    "community",
    "channels",
    "about",
    "featured",
];

/// Normalize a channel URL to its `/videos` tab when no tab is present,
/// so channel listing returns uploaded videos rather than the home tab.
pub fn normalize_channel_videos_url(url: &str) -> String {
    let trimmed = url.trim().trim_end_matches('/');
    if !is_channel_url(trimmed) {
        return trimmed.to_string();
    }
    if let Ok(parsed) = parse_url(trimmed) {
        let segments = path_segments(&parsed.path);
        if let Some(last) = segments.last() {
            if CHANNEL_TABS.contains(&last.as_str()) {
                return trimmed.to_string();
            }
        }
    }
    // Strip any query before appending the tab.
    let base = trimmed.split('?').next().unwrap_or(trimmed);
    format!("{}/videos", base.trim_end_matches('/'))
}

/// Canonical watch URL for a video id.
pub fn watch_url(video_id: &str) -> String {
    format!("https://www.youtube.com/watch?v={}", video_id)
}

/// Normalize a channel URL for duplicate comparison.
pub fn normalize_channel_url_key(url: &str) -> String {
    let trimmed = url.trim().trim_end_matches('/');
    let base = trimmed.split('?').next().unwrap_or(trimmed);
    let mut key = base.trim_end_matches('/').to_ascii_lowercase();
    for tab in CHANNEL_TABS {
        let suffix = format!("/{}", tab);
        if key.ends_with(&suffix) {
            key.truncate(key.len() - suffix.len());
            break;
        }
    }
    key
}

/// Playlist ids: PL..., UU..., OL..., RD..., or the special lists
/// (WL = Watch Later, LL = Liked videos, etc.).
pub fn is_valid_playlist_id(id: &str) -> bool {
    (2..=64).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Extract a playlist id from any YouTube URL carrying `list=`
/// (playlist page or watch page inside a playlist).
pub fn extract_playlist_id(url: &str) -> Option<String> {
    let parsed = parse_url(url).ok()?;
    if !is_youtube_host(&parsed.host) {
        return None;
    }
    let id = query_param(&parsed.query, "list")?;
    if is_valid_playlist_id(&id) {
        Some(id)
    } else {
        None
    }
}

pub fn is_playlist_url(url: &str) -> bool {
    matches!(validate_youtube_url(url), Ok(UrlKind::Playlist { .. }))
}

/// Canonical playlist URL for a playlist id.
pub fn playlist_url(playlist_id: &str) -> String {
    format!("https://www.youtube.com/playlist?list={}", playlist_id)
}

/// Normalize any playlist-carrying URL to the canonical playlist page URL.
pub fn normalize_playlist_url(url: &str) -> String {
    match extract_playlist_id(url) {
        Some(id) => playlist_url(&id),
        None => url.trim().to_string(),
    }
}

/// Normalize a registration URL for duplicate comparison (channel or playlist).
pub fn normalize_registration_url_key(url: &str) -> String {
    if let Some(id) = extract_playlist_id(url) {
        if is_playlist_url(url) {
            return format!("playlist:{}", id);
        }
    }
    normalize_channel_url_key(url)
}

/// Channel base URL without tab suffix (for /shorts, /streams tabs).
pub fn channel_base_url(url: &str) -> Option<String> {
    if !is_channel_url(url) {
        return None;
    }
    let trimmed = url.trim().trim_end_matches('/');
    let base = trimmed.split('?').next().unwrap_or(trimmed);
    let mut base = base.trim_end_matches('/').to_string();
    for tab in CHANNEL_TABS {
        let suffix = format!("/{}", tab);
        if base.to_ascii_lowercase().ends_with(&suffix) {
            base.truncate(base.len() - suffix.len());
            break;
        }
    }
    Some(base)
}
