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

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct AudioSource {
    pub part: String,
    pub url: String,
    pub track: i32,
}

struct RegisteredAudio {
    source: std::sync::Arc<AudioSource>,
    offset_ms: i64,
    alignment: std::sync::Arc<AudioAlignmentState>,
}

struct AudioRegistry {
    next: i32,
    by_source: std::collections::HashMap<std::sync::Arc<AudioSource>, i32>,
    by_handle: std::collections::BTreeMap<i32, RegisteredAudio>,
}

static AUDIO_SOURCES: std::sync::LazyLock<std::sync::Mutex<AudioRegistry>> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(AudioRegistry {
        next: AUDIO_HANDLE_BASE,
        by_source: Default::default(),
        by_handle: Default::default(),
    }));

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AudioAlignment {
    #[default]
    Waiting,
    Listening,
    NoMatch,
    Applied(i64),
}

#[derive(Default)]
pub struct AudioAlignmentState(std::sync::Mutex<AudioAlignment>);

impl AudioAlignmentState {
    pub fn read(&self) -> AudioAlignment {
        *self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn transition(&self, from: AudioAlignment, to: AudioAlignment) -> bool {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if *state != from { return false; }
        *state = to;
        true
    }
}

pub fn audio_alignment(handle: i32) -> Option<std::sync::Arc<AudioAlignmentState>> {
    AUDIO_SOURCES.lock().ok()?.by_handle.get(&handle)
        .map(|entry| entry.alignment.clone())
}

pub fn register_audio(source: AudioSource) -> Option<i32> {
    let mut state = AUDIO_SOURCES.lock().ok()?;
    if let Some(handle) = state.by_source.get(&source) {
        return Some(*handle);
    }
    // Keep issued handles stable for the open menu. Never recycle a live track.
    if state.by_handle.len() >= 512 {
        let old = state.by_handle.iter()
            .find(|(_, entry)| entry.source.part != source.part).map(|(&id, _)| id)?;
        let entry = state.by_handle.remove(&old)?;
        state.by_source.remove(&entry.source);
    }
    let handle = state.next;
    state.next = handle.checked_add(1)?;
    let source = std::sync::Arc::new(source);
    state.by_source.insert(source.clone(), handle);
    state.by_handle.insert(handle, RegisteredAudio { source, offset_ms: 0, alignment: Default::default() });
    Some(handle)
}

pub fn resolve_audio(handle: i32, origin: &str, path: &str) -> Option<AudioSource> {
    if get()?.origin != origin { return None; }
    let part = path.split('?').next()?;
    AUDIO_SOURCES.lock().ok()?.by_handle.get(&handle)
        .filter(|entry| entry.source.part == part)
        .map(|entry| (*entry.source).clone())
}

pub const AUDIO_OFFSET_LIMIT_MS: i64 = 30_000;

pub fn audio_offset_ms(handle: i32) -> i64 {
    AUDIO_SOURCES.lock().ok().and_then(|state| {
        state.by_handle.get(&handle).map(|entry| entry.offset_ms)
    }).unwrap_or_default()
}

pub fn set_audio_offset_ms(handle: i32, offset_ms: i64) {
    if let Ok(mut state) = AUDIO_SOURCES.lock() {
        if let Some(entry) = state.by_handle.get_mut(&handle) {
            entry.offset_ms = offset_ms.clamp(-AUDIO_OFFSET_LIMIT_MS, AUDIO_OFFSET_LIMIT_MS);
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
        set_audio_offset_ms(handle, 10_000);
        assert_eq!(audio_offset_ms(handle), 10_000);
        set_audio_offset_ms(handle, -40_000);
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
