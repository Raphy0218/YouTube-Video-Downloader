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
    if is_bare_channel_id(url.trim()) {
        return Some(url.trim().to_string());
    }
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
    if let Ok(normalized) = normalize_channel_input(url) {
        if normalized != url.trim() {
            return channel_display_name(&normalized);
        }
    }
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
    let owned;
    let trimmed = match normalize_channel_input(url) {
        Ok(n) => {
            owned = n;
            owned.trim_end_matches('/')
        }
        Err(_) => url.trim().trim_end_matches('/'),
    };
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

/// Normalize a channel URL for duplicate comparison. Bare shorthand
/// (`@handle`, `handle`, `UC...`) and full URLs map to the same key:
/// `channel:<id>` for id form, `handle:<lowercased decoded handle>`
/// for handle form.
pub fn normalize_channel_url_key(url: &str) -> String {
    if let Ok(normalized) = normalize_channel_input(url) {
        if let Some(id) = extract_channel_id(&normalized) {
            return format!("channel:{}", id);
        }
        if let Some(name) = channel_display_name(&normalized) {
            if let Some(handle) = name.strip_prefix('@') {
                return format!("handle:{}", handle.to_lowercase());
            }
            return format!("name:{}", name.to_lowercase());
        }
        return normalized.to_lowercase();
    }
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
    let owned = normalize_channel_input(url).ok()?;
    if !is_channel_url(&owned) {
        return None;
    }
    let trimmed = owned.trim().trim_end_matches('/');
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

// ---------- Bare channel input (@handle / handle / UC... id) ----------

/// A bare channel id: `UC` + 22 chars of [A-Za-z0-9_-] (24 total).
pub fn is_bare_channel_id(s: &str) -> bool {
    s.len() == 24
        && s.starts_with("UC")
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn is_playlist_id_like(s: &str) -> bool {
    // PL/UU/OL/RD-prefixed ids are playlists, never handles.
    s.len() >= 12
        && ["PL", "UU", "OL", "RD"].iter().any(|p| s.starts_with(p))
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// YouTube handle body (without `@`): 3..=30 chars, letters/digits
/// (including Unicode letters such as Japanese) plus `.`, `_`, `-`.
/// Must not start or end with `.`.
pub fn is_valid_handle(handle: &str) -> bool {
    let count = handle.chars().count();
    (3..=30).contains(&count)
        && !handle.starts_with('.')
        && !handle.ends_with('.')
        && handle
            .chars()
            .all(|c| c.is_alphanumeric() || c == '.' || c == '_' || c == '-')
}

fn percent_encode_segment(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'@') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

/// Canonical channel URL for a handle (decoded form kept for display/save;
/// percent-encoding is applied only where a URL is handed to the engine
/// via `encode_channel_url_for_engine`).
pub fn channel_handle_url(handle: &str) -> String {
    format!("https://www.youtube.com/@{}", handle)
}

/// Canonical channel URL for a UC... channel id.
pub fn channel_id_url(id: &str) -> String {
    format!("https://www.youtube.com/channel/{}", id)
}

/// Percent-encode non-ASCII path segments so the engine receives a plain
/// ASCII URL even when the stored/displayed URL carries a Unicode handle.
pub fn encode_channel_url_for_engine(url: &str) -> String {
    if url.is_ascii() {
        return url.to_string();
    }
    match url.split_once("://") {
        Some((scheme, rest)) => match rest.find('/') {
            Some(i) => {
                let (host, path) = rest.split_at(i);
                let encoded: Vec<String> = path.split('/').map(percent_encode_segment).collect();
                format!("{}://{}{}", scheme, host, encoded.join("/"))
            }
            None => url.to_string(),
        },
        None => url.to_string(),
    }
}

/// Normalize a channel input to a canonical channel URL. Accepts a full
/// channel URL, `@handle`, a bare `handle`, and a bare `UC...` channel id.
/// Percent-encoded handles are decoded; the returned URL carries the
/// decoded handle. Anything else is an error with a readable reason.
pub fn normalize_channel_input(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(tr("core.url_empty"));
    }
    // Full URL (with or without scheme for youtube hosts).
    let url_candidate: Option<String> = if trimmed.contains("://") {
        Some(trimmed.to_string())
    } else {
        let lower = trimmed.to_ascii_lowercase();
        ["www.youtube.com/", "youtube.com/", "m.youtube.com/"]
            .iter()
            .find(|p| lower.starts_with(**p))
            .map(|_| format!("https://{}", trimmed))
    };
    if let Some(url) = url_candidate {
        return match validate_youtube_url(&url) {
            Ok(UrlKind::Channel) => Ok(canonical_channel_url(&url)),
            Ok(_) => Err(tr("core.channel_input_invalid")),
            Err(e) => Err(e),
        };
    }
    if trimmed.chars().any(|c| c.is_control() || c == ' ') {
        return Err(tr("core.channel_input_invalid"));
    }
    // Bare UC... channel id.
    if is_bare_channel_id(trimmed) {
        return Ok(channel_id_url(trimmed));
    }
    // @handle or bare handle (percent-encoded input decoded first).
    let decoded = percent_decode(trimmed);
    let handle = decoded.strip_prefix('@').unwrap_or(&decoded);
    if is_playlist_id_like(handle) && !decoded.starts_with('@') {
        return Err(tr("core.channel_input_playlist_like"));
    }
    if is_valid_handle(handle) {
        return Ok(channel_handle_url(handle));
    }
    Err(tr("core.channel_input_invalid"))
}

/// Canonical form of an already-valid channel URL: decoded handle,
/// no query, tab suffix kept. `/c/` and `/user/` forms are kept as-is
/// (decoded), `/channel/UC...` keeps the id.
fn canonical_channel_url(url: &str) -> String {
    let Ok(parsed) = parse_url(url) else {
        return url.trim().to_string();
    };
    let segments = path_segments(&parsed.path);
    match segments.first().map(|s| s.as_str()) {
        Some(seg) if seg.starts_with('@') && seg.len() > 1 => {
            let mut out = channel_handle_url(&seg[1..]);
            if let Some(tab) = segments.get(1) {
                if CHANNEL_TABS.contains(&tab.as_str()) {
                    out.push('/');
                    out.push_str(tab);
                }
            }
            out
        }
        Some("channel") => match segments.get(1) {
            Some(id) => {
                let mut out = channel_id_url(id);
                if let Some(tab) = segments.get(2) {
                    if CHANNEL_TABS.contains(&tab.as_str()) {
                        out.push('/');
                        out.push_str(tab);
                    }
                }
                out
            }
            None => url.trim().to_string(),
        },
        _ => {
            // /c/Name, /user/Name: keep, decoded, query stripped.
            let base = url.trim().split('?').next().unwrap_or(url.trim());
            percent_decode(base.trim_end_matches('/'))
        }
    }
}

/// Unambiguous bare channel shorthand for the download URL field:
/// `@handle` and bare `UC...` id always mean a channel. A bare handle
/// without `@` is only taken as a channel when it cannot be a video id
/// (11 chars) or a playlist id; in a channel-only field use
/// `normalize_channel_input` instead, which accepts every handle.
pub fn normalize_channel_shorthand(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.contains("://") {
        return None;
    }
    if is_bare_channel_id(trimmed) {
        return Some(channel_id_url(trimmed));
    }
    let decoded = percent_decode(trimmed);
    if let Some(handle) = decoded.strip_prefix('@') {
        if is_valid_handle(handle) {
            return Some(channel_handle_url(handle));
        }
        return None;
    }
    if decoded.chars().count() == 11
        && decoded
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return None; // could be a video id
    }
    if is_playlist_id_like(&decoded) {
        return None;
    }
    if is_valid_handle(&decoded) {
        return Some(channel_handle_url(&decoded));
    }
    None
}

/// Whether an existing registration (url + known channel_id) is the same
/// channel as a newly entered (already normalized) channel URL. Matches
/// on normalized URL key, on channel id, and on handle, so `@handle`,
/// `handle`, the handle URL and — once the id is known from a fetch —
/// the `UC...` id form all dedupe to one registration.
pub fn same_channel_registration(
    existing_url: &str,
    existing_channel_id: Option<&str>,
    new_url: &str,
) -> bool {
    if normalize_registration_url_key(existing_url) == normalize_registration_url_key(new_url) {
        return true;
    }
    let new_id = extract_channel_id(new_url);
    if let (Some(a), Some(b)) = (existing_channel_id, new_id.as_deref()) {
        if a == b {
            return true;
        }
    }
    if let Some(existing_id) = extract_channel_id(existing_url) {
        if Some(existing_id.as_str()) == new_id.as_deref() && new_id.is_some() {
            return true;
        }
        if Some(existing_id.as_str()) == existing_channel_id && new_id.is_some() {
            // existing url carries the id; handled above
        }
    }
    false
}
