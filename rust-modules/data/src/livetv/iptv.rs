//! Pure parsing for imported IPTV sources. Callers own fetching, persistence, and source IDs.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fmt,
};

const INPUT_BYTES: usize = 16 * 1024 * 1024;
const CHANNEL_LIMIT: usize = 20_000;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub number: Option<String>,
    pub logo: Option<String>,
    pub group: Option<String>,
    pub stream_url: String,
    pub tvg_id: Option<String>,
    pub tvg_name: Option<String>,
}

#[derive(Clone, Default)]
pub struct Playlist {
    pub channels: Vec<Channel>,
    pub epg_url: Option<String>,
    pub skipped: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseError {
    TooLarge,
    InvalidUrl,
    InvalidPlaylist,
    InvalidResponse,
    Authentication,
    NoChannels,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLarge => "The source list is too large",
            Self::InvalidUrl => "Enter a valid HTTP or HTTPS source URL",
            Self::InvalidPlaylist => "This is not an extended M3U channel list",
            Self::InvalidResponse => "The Xtream source returned an invalid channel list",
            Self::Authentication => "The Xtream source rejected the credentials",
            Self::NoChannels => "The source contained no playable channels",
        })
    }
}

impl std::error::Error for ParseError {}

fn http_parts(url: &str) -> Option<(&str, &str, &str)> {
    let (scheme, rest) = url.split_once("://")?;
    if !matches!(scheme, "http" | "https")
        || url
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return None;
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest.get(..end)?;
    if host.is_empty() || host.contains('@') {
        return None;
    }
    Some((scheme, host, &rest[end..]))
}

/// Resolve a URI reference using the playlist's URL after redirects.
fn resolve(base: &str, reference: &str) -> Option<String> {
    let reference = reference.trim();
    if reference.is_empty()
        || reference
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return None;
    }
    let (scheme, host, base_path) = http_parts(base)?;
    if reference.contains("://") {
        return http_parts(reference).map(|_| reference.to_owned());
    }
    if reference.starts_with("//") {
        let url = format!("{scheme}:{reference}");
        http_parts(&url)?;
        return Some(url);
    }
    // A colon before the first slash is a scheme, not a relative stream path.
    if reference
        .split(['/', '?', '#'])
        .next()
        .is_some_and(|first| first.contains(':'))
    {
        return None;
    }
    let end = reference.find(['?', '#']).unwrap_or(reference.len());
    let (path, suffix) = reference.split_at(end);
    let base_path = base_path.split(['?', '#']).next().unwrap_or("");
    let path = if path.starts_with('/') {
        path.to_owned()
    } else if path.is_empty() {
        base_path.to_owned()
    } else {
        let directory = base_path.rsplit_once('/').map_or("", |(dir, _)| dir);
        format!("{directory}/{path}")
    };
    let mut parts = Vec::new();
    for part in path.split('/').skip(1) {
        match part {
            "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let mut normalized = parts.join("/");
    if (path.ends_with("/.") || path.ends_with("/..")) && !normalized.ends_with('/') {
        normalized.push('/');
    }
    Some(format!("{scheme}://{host}/{normalized}{suffix}"))
}

/// Read attributes without interpreting commas inside quoted values as title separators.
fn split_title(line: &str) -> Option<(&str, &str)> {
    let mut quoted = false;
    let mut escaped = false;
    for (index, c) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            ',' if !quoted => return Some((&line[..index], line[index + 1..].trim())),
            _ => {}
        }
    }
    None
}

fn attributes(mut s: &str) -> HashMap<&str, String> {
    let mut attrs = HashMap::new();
    loop {
        s = s.trim_start();
        let end = s
            .find(|c: char| c.is_whitespace() || c == '=')
            .unwrap_or(s.len());
        let (key, rest) = s.split_at(end);
        let Some(value) = rest.trim_start().strip_prefix('=') else {
            s = rest;
            if s.is_empty() {
                break;
            }
            continue;
        };
        let value = value.trim_start();
        if let Some(input) = value.strip_prefix('"') {
            let mut escaped = false;
            let mut parsed = String::new();
            let mut close = None;
            for (index, c) in input.char_indices() {
                if escaped {
                    if !matches!(c, '"' | '\\') {
                        parsed.push('\\');
                    }
                    parsed.push(c);
                    escaped = false;
                } else {
                    match c {
                        '\\' => escaped = true,
                        '"' => {
                            close = Some(index);
                            break;
                        }
                        c => parsed.push(c),
                    }
                }
            }
            let Some(close) = close else { break };
            attrs.insert(key, parsed);
            s = &input[close + 1..];
        } else {
            let end = value.find(char::is_whitespace).unwrap_or(value.len());
            let (value, rest) = value.split_at(end);
            attrs.insert(key, value.to_owned());
            s = rest;
        }
    }
    attrs
}

fn nonblank(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

fn stable_id(stream: &str) -> String {
    // FNV-1a is stable across process launches and architectures.
    let hash = stream.bytes().fold(0xcbf29ce484222325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("{hash:016x}")
}

pub fn parse_m3u(text: &str, playlist_url: &str) -> Result<Playlist, ParseError> {
    if text.len() > INPUT_BYTES {
        return Err(ParseError::TooLarge);
    }
    if http_parts(playlist_url).is_none() {
        return Err(ParseError::InvalidUrl);
    }
    let mut lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    let header = lines.next().ok_or(ParseError::InvalidPlaylist)?;
    let fields = header
        .strip_prefix("#EXTM3U")
        .ok_or(ParseError::InvalidPlaylist)?;
    if !fields.is_empty() && !fields.starts_with(char::is_whitespace) {
        return Err(ParseError::InvalidPlaylist);
    }
    let header = attributes(fields);
    let epg_url = ["x-tvg-url", "url-tvg", "tvg-url"].iter().find_map(|key| {
        header
            .get(key)
            .and_then(|value| value.split(',').find_map(|url| resolve(playlist_url, url)))
    });
    let mut playlist = Playlist {
        epg_url,
        ..Playlist::default()
    };
    let mut pending = None;
    let mut streams = HashSet::new();
    for line in lines {
        if line.starts_with("#EXT-X-") {
            return Err(ParseError::InvalidPlaylist);
        }
        if let Some(info) = line.strip_prefix("#EXTINF:") {
            playlist.skipped += usize::from(pending.take().is_some());
            pending = split_title(info).map(|(fields, title)| (attributes(fields), title));
            playlist.skipped += usize::from(pending.is_none());
            continue;
        }
        if let Some(group) = line.strip_prefix("#EXTGRP:") {
            if let Some((attrs, _)) = pending.as_mut() {
                attrs
                    .entry("group-title")
                    .or_insert_with(|| group.trim().to_owned());
            }
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let Some((attrs, title)) = pending.take() else {
            playlist.skipped += 1;
            continue;
        };
        let get = |key| attrs.get(key).and_then(|value| nonblank(value));
        let Some(stream_url) = resolve(playlist_url, line) else {
            playlist.skipped += 1;
            continue;
        };
        let tvg_name = get("tvg-name");
        let Some(name) = nonblank(title).or_else(|| tvg_name.clone()) else {
            playlist.skipped += 1;
            continue;
        };
        if !streams.insert(stream_url.clone()) {
            playlist.skipped += 1;
            continue;
        }
        if playlist.channels.len() == CHANNEL_LIMIT {
            return Err(ParseError::TooLarge);
        }
        playlist.channels.push(Channel {
            id: stable_id(&stream_url),
            name,
            number: get("tvg-chno").or_else(|| get("channel-number")),
            logo: get("tvg-logo").and_then(|logo| resolve(playlist_url, &logo)),
            group: get("group-title"),
            stream_url,
            tvg_id: get("tvg-id"),
            tvg_name,
        });
    }
    playlist.skipped += usize::from(pending.is_some());
    if playlist.channels.is_empty() {
        return Err(ParseError::NoChannels);
    }
    Ok(playlist)
}

fn pct(value: &str) -> String {
    let mut output = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            output.push(char::from(byte));
        } else {
            use fmt::Write;
            let _ = write!(output, "%{byte:02X}");
        }
    }
    output
}

fn xtream_base(base_url: &str) -> Result<&str, ParseError> {
    http_parts(base_url).ok_or(ParseError::InvalidUrl)?;
    if base_url.contains(['?', '#']) {
        return Err(ParseError::InvalidUrl);
    }
    Ok(base_url.trim_end_matches('/'))
}

pub fn xtream_request_urls(
    base_url: &str,
    username: &str,
    password: &str,
) -> Result<(String, String), ParseError> {
    let base = xtream_base(base_url)?;
    let endpoint = format!(
        "{base}/player_api.php?username={}&password={}",
        pct(username),
        pct(password)
    );
    Ok((
        format!("{endpoint}&action=get_live_streams"),
        format!("{endpoint}&action=get_live_categories"),
    ))
}

fn xtream_rows(text: &str) -> Result<Vec<Value>, ParseError> {
    if text.len() > INPUT_BYTES {
        return Err(ParseError::TooLarge);
    }
    let value: Value = serde_json::from_str(text).map_err(|_| ParseError::InvalidResponse)?;
    if let Value::Array(rows) = value {
        return Ok(rows);
    }
    let user_info = value.get("user_info").unwrap_or(&value);
    let refused = user_info.get("auth") == Some(&Value::Bool(false))
        || field(user_info, "auth").is_some_and(|s| s == "0");
    Err(if refused {
        ParseError::Authentication
    } else {
        ParseError::InvalidResponse
    })
}

fn field(row: &Value, key: &str) -> Option<String> {
    match row.get(key)? {
        Value::String(value) => nonblank(value),
        Value::Number(value) => Some(value.to_string()),
        _ => None,
    }
}

pub fn parse_xtream(
    streams_json: &str,
    categories_json: &str,
    base_url: &str,
    username: &str,
    password: &str,
) -> Result<Playlist, ParseError> {
    let base = xtream_base(base_url)?;
    let username = pct(username);
    let password = pct(password);
    let streams = xtream_rows(streams_json)?;
    let groups: HashMap<_, _> = xtream_rows(categories_json)?
        .iter()
        .filter_map(|row| Some((field(row, "category_id")?, field(row, "category_name")?)))
        .collect();
    let mut playlist = Playlist {
        epg_url: Some(format!(
            "{base}/xmltv.php?username={username}&password={password}"
        )),
        ..Playlist::default()
    };
    let mut ids = HashSet::new();
    for row in streams {
        let Some(id) =
            field(&row, "stream_id").filter(|id| id.bytes().all(|byte| byte.is_ascii_digit()))
        else {
            playlist.skipped += 1;
            continue;
        };
        let Some(name) = field(&row, "name") else {
            playlist.skipped += 1;
            continue;
        };
        if !ids.insert(id.clone()) {
            playlist.skipped += 1;
            continue;
        }
        if playlist.channels.len() == CHANNEL_LIMIT {
            return Err(ParseError::TooLarge);
        }
        let stream_url = field(&row, "direct_source")
            .and_then(|url| resolve(&format!("{base}/"), &url))
            .unwrap_or_else(|| format!("{base}/live/{username}/{password}/{id}.m3u8"));
        playlist.channels.push(Channel {
            id,
            name,
            number: field(&row, "num"),
            logo: field(&row, "stream_icon").and_then(|logo| resolve(&format!("{base}/"), &logo)),
            group: field(&row, "category_id").and_then(|id| groups.get(&id).cloned()),
            stream_url,
            tvg_id: field(&row, "epg_channel_id"),
            tvg_name: None,
        });
    }
    if playlist.channels.is_empty() {
        return Err(ParseError::NoChannels);
    }
    Ok(playlist)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bom_crlf_quoted_commas_and_relative_paths() {
        let input = "\u{feff}#EXTM3U x-tvg-url=\"../epg.xml\"\r\n                     #EXTINF:-1 tvg-id=\"news\" tvg-name=\"News HD\" group-title=\"News, World\" tvg-chno=\"12\" tvg-logo=\"/logos/n.png\",News #12 📺\r\n                     #EXTVLCOPT:http-user-agent=Example\r\n                     ../live/news.m3u8?token=example\r\n";
        let list = parse_m3u(input, "https://example.test/iptv/source/main.m3u").unwrap();
        let channel = &list.channels[0];
        assert_eq!(channel.name, "News #12 📺");
        assert_eq!(channel.group.as_deref(), Some("News, World"));
        assert_eq!(channel.number.as_deref(), Some("12"));
        assert_eq!(channel.tvg_id.as_deref(), Some("news"));
        assert_eq!(channel.tvg_name.as_deref(), Some("News HD"));
        assert_eq!(
            channel.logo.as_deref(),
            Some("https://example.test/logos/n.png")
        );
        assert_eq!(
            channel.stream_url,
            "https://example.test/iptv/live/news.m3u8?token=example"
        );
        assert_eq!(
            list.epg_url.as_deref(),
            Some("https://example.test/iptv/epg.xml")
        );
        assert_eq!(list.skipped, 0);
    }

    #[test]
    fn duplicate_and_incomplete_rows_do_not_hide_valid_ts_channels() {
        let input = "#EXTM3U\n#EXTINF:-1,Missing\n#EXTINF:-1,First\n#EXTGRP:Public\n                     a.ts\n#EXTINF:-1,Duplicate\na.ts\n#EXTINF:-1,Invalid\nfile:///etc/passwd\n                     #EXTINF:-1,Missing last";
        let list = parse_m3u(input, "https://example.test/").unwrap();
        assert_eq!(list.channels.len(), 1);
        assert_eq!(list.channels[0].group.as_deref(), Some("Public"));
        assert_eq!(list.skipped, 4);
        assert_eq!(
            list.channels[0].id,
            parse_m3u("#EXTM3U\n#EXTINF:-1,Renamed\na.ts", "https://example.test/")
                .unwrap()
                .channels[0]
                .id
        );
    }

    #[test]
    fn rejects_an_hls_media_playlist_and_invalid_base_url() {
        assert!(matches!(
            parse_m3u(
                "#EXTM3U\n#EXT-X-VERSION:3\n#EXTINF:5,\nsegment.ts",
                "https://example.test/"
            ),
            Err(ParseError::InvalidPlaylist)
        ));
        assert!(matches!(
            parse_m3u("#EXTM3U", "file:///tmp/a"),
            Err(ParseError::InvalidUrl)
        ));
    }

    #[test]
    fn xtream_groups_partial_rows_and_encodes_credentials() {
        let sources = r#"[{"stream_id":1,"name":"News","category_id":2,"epg_channel_id":"n"},
                           {"stream_id":"1","name":"Duplicate"}, {"stream_id":2}]"#;
        let categories = r#"[{"category_id":"2","category_name":"Public"}]"#;
        let list = parse_xtream(
            sources,
            categories,
            "https://example.test/media/",
            "a/b",
            "p&?",
        )
        .unwrap();
        assert_eq!(list.channels.len(), 1);
        assert_eq!(list.skipped, 2);
        let channel = &list.channels[0];
        assert_eq!(channel.group.as_deref(), Some("Public"));
        assert_eq!(channel.tvg_id.as_deref(), Some("n"));
        assert_eq!(
            channel.stream_url,
            "https://example.test/media/live/a%2Fb/p%26%3F/1.m3u8"
        );
        assert_eq!(
            list.epg_url.as_deref(),
            Some("https://example.test/media/xmltv.php?username=a%2Fb&password=p%26%3F")
        );
        assert_eq!(xtream_request_urls("https://example.test/", "a&b", "p?").unwrap().0,
            "https://example.test/player_api.php?username=a%26b&password=p%3F&action=get_live_streams");
    }

    #[test]
    fn xtream_auth_errors_are_distinct_from_malformed_json() {
        for value in ["0", "\"0\"", "false"] {
            let input = format!(r#"{{"user_info":{{"auth":{value}}}}}"#);
            assert!(matches!(
                xtream_rows(&input),
                Err(ParseError::Authentication)
            ));
        }
        assert!(matches!(xtream_rows("{"), Err(ParseError::InvalidResponse)));
    }
}
