//! **The in-process server the app talks to instead of Plex** (NuvioNative). Set once at boot by
//! the app's `nuvio` module after it starts the PMS shim on loopback; read by the three seams that
//! otherwise name an external server: the primary PMS origin, the token that authorises it, and
//! the plex.tv base the account calls go to. Unset (tests, a controlled replay boot) leaves every
//! seam exactly as upstream wrote it.

use std::sync::OnceLock;

#[derive(Clone, Debug)]
pub struct LocalServer {
    /// `http://127.0.0.1:<port>` — always plain HTTP to a literal loopback address.
    pub origin: String,
    /// The token the shim was started with. Not a secret (loopback only); never logged anyway.
    pub token: String,
    /// Identity returned by this exact in-process server.
    pub machine_id: String,
}

static SLOT: OnceLock<LocalServer> = OnceLock::new();

/// Install the local server. First call wins; returns false if one was already installed.
pub fn set(origin: String, token: String, machine_id: String) -> bool {
    SLOT.set(LocalServer { origin, token, machine_id }).is_ok()
}

pub fn get() -> Option<&'static LocalServer> {
    SLOT.get()
}

// A secondary track is scoped to one primary Part. Handles are process-local and never reused,
// so an old menu cannot resolve to a newer title after eviction.
pub const AUDIO_STREAM_ID_OFFSET: i64 = 1 << 50;
pub const AUDIO_HANDLE_BASE: i32 = 1 << 28;

#[derive(Clone, PartialEq)]
pub struct AudioSource {
    pub part: String,
    pub url: String,
    pub track: i32,
}

static AUDIO_SOURCES: std::sync::Mutex<(i32, std::collections::VecDeque<(i32, AudioSource, i64)>)> =
    std::sync::Mutex::new((AUDIO_HANDLE_BASE, std::collections::VecDeque::new()));

pub fn register_audio(source: AudioSource) -> Option<i32> {
    let mut state = AUDIO_SOURCES.lock().ok()?;
    if let Some((handle, _, _)) = state.1.iter().find(|(_, saved, _)| saved == &source) {
        return Some(*handle);
    }
    let handle = state.0;
    state.0 = handle.checked_add(1)?;
    if state.1.len() >= 512 {
        if let Some(old) = state.1.iter().position(|(_, saved, _)| saved.part != source.part) {
            state.1.remove(old);
        }
    }
    state.1.push_back((handle, source, 0));
    Some(handle)
}

pub fn resolve_audio(handle: i32, origin: &str, path: &str) -> Option<AudioSource> {
    if get()?.origin != origin { return None; }
    let part = path.split('?').next()?;
    AUDIO_SOURCES.lock().ok()?.1.iter()
        .find(|(id, source, _)| *id == handle && source.part == part)
        .map(|(_, source, _)| source.clone())
}

pub const AUDIO_OFFSET_LIMIT_MS: i64 = 5_000;

pub fn audio_offset_ms(handle: i32) -> i64 {
    AUDIO_SOURCES.lock().ok().and_then(|state| {
        state.1.iter().find(|(id, _, _)| *id == handle).map(|(_, _, offset)| *offset)
    }).unwrap_or_default()
}

pub fn set_audio_offset_ms(handle: i32, offset_ms: i64) {
    if let Ok(mut state) = AUDIO_SOURCES.lock() {
        if let Some((_, _, offset)) = state.1.iter_mut().find(|(id, _, _)| *id == handle) {
            *offset = offset_ms.clamp(-AUDIO_OFFSET_LIMIT_MS, AUDIO_OFFSET_LIMIT_MS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_audio_handles_are_scoped_to_the_primary_part() {
        let origin = "http://127.0.0.1:12345";
        assert!(set(origin.into(), String::new(), String::new()));
        let source = AudioSource {
            part: "/library/parts/7/0/file.mkv".into(),
            url: "https://example.com/donor.mkv".into(),
            track: 1,
        };
        let handle = register_audio(source.clone()).unwrap();
        assert_eq!(register_audio(source.clone()), Some(handle));
        assert_eq!(audio_offset_ms(handle), 0);
        set_audio_offset_ms(handle, 250);
        assert_eq!(audio_offset_ms(handle), 250);
        assert_eq!(register_audio(source.clone()), Some(handle));
        assert_eq!(audio_offset_ms(handle), 250);
        set_audio_offset_ms(handle, -10_000);
        assert_eq!(audio_offset_ms(handle), -AUDIO_OFFSET_LIMIT_MS);
        assert!(resolve_audio(handle, origin, &source.part) == Some(source.clone()));
        assert!(resolve_audio(handle, origin, &format!("{}?token=example", source.part)).is_some());
        assert!(resolve_audio(handle, origin, "/library/parts/8/0/file.mkv").is_none());
        assert!(resolve_audio(handle, "https://example.com", &source.part).is_none());
    }
}

/// Addon request metadata scoped to the exact media URL and its initial request.
#[derive(Clone, Default)]
pub struct MediaHeaders {
    pub referer: Option<std::ffi::CString>,
    pub user_agent: Option<std::ffi::CString>,
}

static MEDIA_HEADERS: std::sync::Mutex<std::collections::VecDeque<(String, MediaHeaders)>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());

pub fn register_media_headers(url: &str, headers: MediaHeaders) {
    if let Ok(mut entries) = MEDIA_HEADERS.lock() {
        entries.retain(|(key, _)| key != url);
        if headers.referer.is_none() && headers.user_agent.is_none() { return; }
        if entries.len() >= 256 { entries.pop_front(); }
        entries.push_back((url.to_owned(), headers));
    }
}

pub fn media_headers(url: &str) -> Option<MediaHeaders> {
    MEDIA_HEADERS.lock().ok()?.iter().rev()
        .find_map(|(key, headers)| (key == url).then(|| headers.clone()))
}
