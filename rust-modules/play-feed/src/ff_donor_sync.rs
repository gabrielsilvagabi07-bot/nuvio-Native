//! Estimate a constant offset from transients shared by two audio tracks.
use crate::ff_audio_sync::Probe;
use plx_base::local_server::{AudioAlignment, AudioAlignmentState, AUDIO_OFFSET_LIMIT_MS};
use plx_media_codecs::ffi::{AVCodecParameters, AVPacket};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const WINDOW_MS: i64 = 20;
const SAMPLE_WINDOWS: usize = 800;
type Bands = [f32; 3];

/// Three power envelopes at 20 ms resolution. Differences in these envelopes
/// emphasize attacks such as music beats and effects over steady dialogue.
#[derive(Default)]
struct Envelope {
    start_ns: Option<i64>,
    frames: i64,
    sum: f32,
    low: f32,
    mid: f32,
    power: Bands,
    previous: Option<Bands>,
    peaks: Vec<Bands>,
}

impl Envelope {
    fn listen(&mut self, pts: i64, pcm: &[u8]) -> bool {
        if pcm.is_empty() {
            return true;
        }
        let start = *self.start_ns.get_or_insert(pts);
        if pts.abs_diff(start + self.frames * 1_000_000_000 / 48_000) > 120_000_000 {
            return false;
        }
        for frame in pcm.chunks_exact(4) {
            let l = f32::from(i16::from_le_bytes([frame[0], frame[1]]));
            let r = f32::from(i16::from_le_bytes([frame[2], frame[3]]));
            self.sum += (l + r) / (6.0 * 65_536.0);
            self.frames += 1;
            if self.frames % 6 != 0 {
                continue;
            }
            // At 8 kHz, these two one-pole filters split bass, mids and treble.
            self.low += 0.16 * (self.sum - self.low);
            self.mid += 0.66 * (self.sum - self.mid);
            for (power, band) in
                self.power
                    .iter_mut()
                    .zip([self.low, self.mid - self.low, self.sum - self.mid])
            {
                *power += band * band;
            }
            self.sum = 0.0;
            if self.frames % 960 != 0 {
                continue;
            }
            let power = self.power;
            self.power = [0.0; 3];
            let previous = self.previous.replace(power).unwrap_or(power);
            self.peaks.push(std::array::from_fn(|i| {
                ((power[i] - previous[i]) / (power[i] + previous[i] + 0.0001)).max(0.0)
            }));
            if self.peaks.len() == SAMPLE_WINDOWS {
                return false;
            }
        }
        true
    }
}

fn estimate(reference: &[Bands], donor: &[Bands], origin_delta_ms: i64) -> Option<i64> {
    let limit = AUDIO_OFFSET_LIMIT_MS / WINDOW_MS;
    let base = origin_delta_ms.div_euclid(WINDOW_MS);
    let mut scores = Vec::with_capacity((2 * limit + 1) as usize);
    for shift in base - limit..=base + limit {
        let begin = 0.max(-shift) as usize;
        let end = (reference.len() as i64).min(donor.len() as i64 - shift);
        if end - (begin as i64) < 320 {
            continue;
        }
        let end = end as usize;
        let middle = begin + (end - begin) / 2;
        let score = |start: usize, stop: usize| {
            let mut xy = 0.0_f32;
            let mut xx = 0.0_f32;
            let mut yy = 0.0_f32;
            let offset = (start as i64 + shift) as usize;
            for (a, b) in reference[start..stop].iter().zip(&donor[offset..]) {
                for k in 0..3 {
                    xy += a[k] * b[k];
                    xx += a[k] * a[k];
                    yy += b[k] * b[k];
                }
            }
            if xx.min(yy) < 2.0 {
                0.0
            } else {
                xy / (xx * yy).sqrt()
            }
        };
        scores.push((shift, score(begin, middle), score(middle, end)));
    }
    let (shift, first, second) = *scores
        .iter()
        .max_by(|a, b| (a.1 + a.2).total_cmp(&(b.1 + b.2)))?;
    if first.min(second) < 0.53
        || scores.iter().any(|(other, a, b)| {
            shift.abs_diff(*other) > 4 && (*a > first - 0.06 || *b > second - 0.06)
        })
    {
        return None;
    }
    let offset = origin_delta_ms - shift * WINDOW_MS;
    (offset.abs() <= AUDIO_OFFSET_LIMIT_MS).then_some(offset)
}

#[derive(Default)]
struct Pair {
    cancelled: bool,
    samples: [Option<Envelope>; 2],
}

struct Capture {
    pair: Arc<Mutex<Pair>>,
    result: Arc<AudioAlignmentState>,
    envelope: Envelope,
    track: usize,
}

impl Capture {
    fn listen(&mut self, pts: i64, pcm: &[u8]) -> bool {
        self.envelope.listen(pts, pcm)
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        let mut pair = self.pair.lock().unwrap_or_else(|e| e.into_inner());
        if pair.cancelled {
            return;
        }
        if self.envelope.peaks.len() != SAMPLE_WINDOWS {
            self.result
                .transition(AudioAlignment::Listening, AudioAlignment::NoMatch);
            return;
        }
        pair.samples[self.track] = Some(std::mem::take(&mut self.envelope));
        if pair.samples.iter().any(Option::is_none) {
            return;
        }
        let [Some(reference), Some(donor)] = std::mem::take(&mut pair.samples) else {
            return;
        };
        drop(pair);
        let origin_delta =
            (reference.start_ns.unwrap_or(0) - donor.start_ns.unwrap_or(0)) / 1_000_000;
        let answer = estimate(&reference.peaks, &donor.peaks, origin_delta)
            .map_or(AudioAlignment::NoMatch, AudioAlignment::Suggested);
        let pair = self.pair.lock().unwrap_or_else(|e| e.into_inner());
        if !pair.cancelled {
            self.result.transition(AudioAlignment::Listening, answer);
        }
    }
}

pub(super) struct DonorSync {
    pair: Arc<Mutex<Pair>>,
    result: Arc<AudioAlignmentState>,
    probes: [Option<Probe>; 2],
    deadline: Instant,
}

impl DonorSync {
    pub(super) unsafe fn start(
        handle: i32,
        reference: *const AVCodecParameters,
        donor: *const AVCodecParameters,
    ) -> Option<Self> {
        let result = plx_base::local_server::audio_alignment(handle)?;
        if !result.transition(AudioAlignment::Waiting, AudioAlignment::Listening) {
            return None;
        }
        let pair = Arc::new(Mutex::new(Pair::default()));
        let parameters = [reference, donor];
        let probes = std::array::from_fn(|track| {
            let mut capture = Capture {
                pair: Arc::clone(&pair),
                result: Arc::clone(&result),
                envelope: Envelope::default(),
                track,
            };
            Probe::start_with(
                parameters[track],
                "donor audio alignment",
                move |pts, pcm| capture.listen(pts, pcm),
            )
        });
        Some(Self {
            pair,
            result,
            probes,
            deadline: Instant::now() + Duration::from_secs(45),
        })
    }

    pub(super) unsafe fn offer(&mut self, donor: bool, packet: *const AVPacket, pts: i64) -> bool {
        if Instant::now() >= self.deadline {
            self.result
                .transition(AudioAlignment::Listening, AudioAlignment::NoMatch);
            return false;
        }
        let index = usize::from(donor);
        if let Some(probe) = &self.probes[index] {
            if pts >= 0 && !probe.offer(packet, pts) {
                self.probes[index] = None;
            }
        }
        self.result.read() == AudioAlignment::Listening
    }
}

impl Drop for DonorSync {
    fn drop(&mut self) {
        let mut pair = self.pair.lock().unwrap_or_else(|e| e.into_inner());
        pair.cancelled = true;
        self.result
            .transition(AudioAlignment::Listening, AudioAlignment::Waiting);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peaks(len: usize) -> Vec<Bands> {
        let mut seed = 0x85ab3421_u32;
        (0..len)
            .map(|_| {
                std::array::from_fn(|_| {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    if seed % 7 == 0 {
                        0.8
                    } else {
                        0.0
                    }
                })
            })
            .collect()
    }

    #[test]
    fn finds_both_signs_of_delay_with_a_different_signal_level() {
        let signal = peaks(900);
        let quieter = |samples: &[Bands]| {
            samples
                .iter()
                .map(|bands| bands.map(|x| x * 0.5))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            estimate(&signal[..800], &quieter(&signal[23..823]), 0),
            Some(460)
        );
        assert_eq!(
            estimate(&signal[23..823], &quieter(&signal[..800]), 0),
            Some(-460)
        );
        assert_eq!(
            estimate(&signal[..800], &quieter(&signal[23..823]), -11),
            Some(449)
        );
    }

    #[test]
    fn recovers_a_trimmed_pcm_mix_with_different_dialogue() {
        let accents = peaks(830);
        let listen = |start: usize, dubbed: bool| {
            let mut envelope = Envelope::default();
            for (i, bands) in accents[start..start + 800].iter().enumerate() {
                let mut pcm = Vec::with_capacity(960 * 4);
                for sample in 0..960 {
                    let t = sample as f32 / 48_000.0;
                    let effects: f32 = bands
                        .iter()
                        .zip([100.0, 600.0, 2_800.0])
                        .map(|(gain, hz)| gain * (std::f32::consts::TAU * hz * t).sin())
                        .sum();
                    let voice_hz = if dubbed { 340.0 } else { 220.0 };
                    let voice = (std::f32::consts::TAU * voice_hz * t).sin() * 0.06;
                    let value = ((effects + voice) * 8_000.0) as i16;
                    pcm.extend_from_slice(&value.to_le_bytes());
                    pcm.extend_from_slice(&value.to_le_bytes());
                }
                assert_eq!(envelope.listen(i as i64 * 20_000_000, &pcm), i < 799);
            }
            envelope.peaks
        };
        assert_eq!(estimate(&listen(0, false), &listen(30, true), 0), Some(600));
    }

    #[test]
    fn refuses_silence_ambiguous_beats_and_a_cut_between_windows() {
        assert_eq!(estimate(&[[0.0; 3]; 800], &[[0.0; 3]; 800], 0), None);
        let rhythm: Vec<_> = (0..800)
            .map(|i| [if i % 20 == 0 { 1.0 } else { 0.0 }; 3])
            .collect();
        assert_eq!(estimate(&rhythm, &rhythm, 0), None);
        let signal = peaks(850);
        let donor: Vec<_> = signal[..400]
            .iter()
            .chain(&signal[430..830])
            .copied()
            .collect();
        assert_eq!(estimate(&signal[..800], &donor, 0), None);
    }
}
