//! Optional, bounded observation of audio packets for subtitle sync. No
//! analyzer output enters the playback queue.

use crate::ff_pcm::PcmDecoder;
use plx_media_codecs::ffi::{
    av_packet_clone, av_packet_free, avcodec_parameters_alloc, avcodec_parameters_copy,
    avcodec_parameters_free, AVCodecParameters, AVPacket,
};
use plx_playback_contract::demux::{AudioActivity, AudioAnalysis};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{
    mpsc::{self, SyncSender},
    Arc,
};
use std::time::Duration;

const FRAMES_PER_WINDOW: usize = 2_400; // 50 ms of interleaved 48 kHz stereo
const MAX_PACKET_BYTES: i32 = 128 * 1024;
const MAX_QUEUED_BYTES: usize = 1024 * 1024;

struct Parameters(*mut AVCodecParameters);

// The FFmpeg allocation is private and moves to the worker.
unsafe impl Send for Parameters {}

impl Drop for Parameters {
    fn drop(&mut self) {
        unsafe { avcodec_parameters_free(&mut self.0) };
    }
}

struct Packet {
    raw: *mut AVPacket,
    pts: i64,
    bytes: usize,
    queued: Arc<AtomicUsize>,
}

// The library owns the reference. The playback packet is never passed to the
// decoder thread, and the clone's metadata has only this one owner.
unsafe impl Send for Packet {}

impl Drop for Packet {
    fn drop(&mut self) {
        unsafe { av_packet_free(&mut self.raw) };
        self.queued.fetch_sub(self.bytes, Relaxed);
    }
}

pub(super) struct Probe {
    tx: SyncSender<Packet>,
    queued: Arc<AtomicUsize>,
}

impl Probe {
    pub(super) unsafe fn start(
        par: *const AVCodecParameters,
        output: AudioAnalysis,
    ) -> Option<Self> {
        let mut level = Level::default();
        Self::start_with(par, "subtitle speech analysis", move |pts, pcm| level.push(pts, pcm, &output))
    }

    pub(super) unsafe fn start_with(
        par: *const AVCodecParameters,
        name: &'static str,
        mut consume: impl FnMut(i64, &[u8]) -> bool + Send + 'static,
    ) -> Option<Self> {
        if par.is_null() || !(0..=64 * 1024).contains(&(*par).extradata_size) {
            return None;
        }
        let copy = Parameters(avcodec_parameters_alloc());
        if copy.0.is_null() || avcodec_parameters_copy(copy.0, par) < 0 {
            return None;
        }
        let (tx, rx) = mpsc::sync_channel::<Packet>(192);
        plx_base::task::spawn(name, move || {
            plx_base::task::yield_to_frame_thread();
            let decoder = unsafe { PcmDecoder::open_analysis(copy.0) };
            drop(copy);
            let Ok(mut decoder) = decoder else { return };
            while let Ok(packet) = rx.recv_timeout(Duration::from_secs(12)) {
                let Ok((pts, pcm)) = (unsafe { decoder.decode(packet.raw, packet.pts) }) else {
                    break;
                };
                if !consume(pts, pcm) {
                    break;
                }
            }
        })
        .map(|_| Self {
            tx,
            queued: Arc::new(AtomicUsize::new(0)),
        })
    }

    pub(super) unsafe fn offer(&self, packet: *const AVPacket, pts: i64) -> bool {
        let size = (*packet).size;
        if pts < 0 || !(1..=MAX_PACKET_BYTES).contains(&size) {
            return false;
        }
        let bytes = size as usize;
        if self.queued.load(Relaxed) + bytes > MAX_QUEUED_BYTES {
            return false;
        }
        let raw = av_packet_clone(packet);
        if raw.is_null() {
            return false;
        }
        self.queued.fetch_add(bytes, Relaxed);
        self.tx
            .try_send(Packet {
                raw,
                pts,
                bytes,
                queued: self.queued.clone(),
            })
            .is_ok()
    }
}

#[derive(Default)]
struct Level {
    anchor_ns: Option<i64>,
    frames: i64,
    window: usize,
    bass: f32,
    band: f32,
    power: f32,
    band_power: f32,
}

impl Level {
    fn push(&mut self, pts_ns: i64, pcm: &[u8], output: &AudioAnalysis) -> bool {
        if pcm.is_empty() {
            return true;
        }
        let anchor = *self.anchor_ns.get_or_insert(pts_ns);
        if pts_ns.abs_diff(anchor + self.frames * 1_000_000_000 / 48_000) > 150_000_000 {
            return false;
        }
        for frame in pcm.chunks_exact(4) {
            let left = f32::from(i16::from_le_bytes([frame[0], frame[1]]));
            let right = f32::from(i16::from_le_bytes([frame[2], frame[3]]));
            let x = (left + right) / 65_536.0;
            // Speech band, using two inexpensive one-pole filters.
            self.bass += 0.038 * (x - self.bass);
            self.band += 0.36 * (x - self.bass - self.band);
            self.power += x * x;
            self.band_power += self.band * self.band;
            self.frames += 1;
            self.window += 1;
            if self.window == FRAMES_PER_WINDOW {
                let start_ns = anchor + (self.frames - self.window as i64) * 1_000_000_000 / 48_000;
                let activity = AudioActivity {
                    start_ms: start_ns / 1_000_000,
                    band_power: self.band_power / FRAMES_PER_WINDOW as f32,
                    full_power: self.power / FRAMES_PER_WINDOW as f32,
                };
                if output.try_send(activity).is_err() {
                    return false;
                }
                self.window = 0;
                self.power = 0.0;
                self.band_power = 0.0;
            }
        }
        true
    }
}
