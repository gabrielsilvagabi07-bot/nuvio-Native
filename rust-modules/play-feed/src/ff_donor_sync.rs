//! Estimate a constant offset from transients shared by two audio tracks.
use crate::ff_pcm::PcmDecoder;
use plx_media_codecs::ffi::{
    av_packet_unref, av_read_frame, stream_codecpar, AVFormatContext, AVPacket,
};
use plx_media_codecs::subtitle_extract::pts_ns_opt;
use std::time::{Duration, Instant};

const WINDOW_MS: i64 = 20;
const SAMPLE_WINDOWS: usize = 800;
const SEARCH_RADIUS_MS: i64 = 5_000;
const SAMPLE_BYTES_BUDGET: i64 = 96 * 1024 * 1024;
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
    let limit = SEARCH_RADIUS_MS / WINDOW_MS;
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
    (offset.abs() <= SEARCH_RADIUS_MS).then_some(offset)
}

pub(super) struct SampleInput {
    pub format: *mut AVFormatContext,
    pub index: i32,
    pub origin_ns: i64,
}

impl SampleInput {
    unsafe fn sample(
        self,
        packet: *mut AVPacket,
        position_ns: i64,
        deadline: Instant,
        remaining_bytes: &mut i64,
        cancelled: &impl Fn() -> bool,
    ) -> Option<Envelope> {
        let stream = *(*self.format).streams.add(self.index as usize);
        let mut decoder = PcmDecoder::open_analysis(stream_codecpar(stream)).ok()?;
        let mut envelope = Envelope::default();
        // Decode even before the target so the codec can warm up after the keyframe seek.
        while Instant::now() < deadline && *remaining_bytes > 0 && !cancelled() {
            if av_read_frame(self.format, packet) < 0 {
                break;
            }
            *remaining_bytes -= i64::from((*packet).size.max(1));
            let pts = ((*packet).stream_index == self.index)
                .then(|| pts_ns_opt(packet, stream))
                .flatten()
                .map(|pts| pts.saturating_sub(self.origin_ns));
            let decoded = pts.map(|pts| decoder.decode(packet, pts));
            av_packet_unref(packet);
            if let Some(result) = decoded {
                let (pts, pcm) = result.ok()?;
                if pts >= position_ns && !envelope.listen(pts, pcm) {
                    break;
                }
            }
        }
        (envelope.peaks.len() == SAMPLE_WINDOWS).then_some(envelope)
    }
}

/// Inspect both sources before publishing the first playback packet. The caller
/// owns the demux contexts and rewinds them to the playback position afterward.
pub(super) unsafe fn measure(
    reference: SampleInput,
    donor: SampleInput,
    packet: *mut AVPacket,
    position_ns: i64,
    cancelled: impl Fn() -> bool,
) -> Option<i64> {
    let deadline = Instant::now() + Duration::from_secs(12);
    let mut remaining = SAMPLE_BYTES_BUDGET;
    let reference = reference.sample(packet, position_ns, deadline, &mut remaining, &cancelled)?;
    let donor = donor.sample(packet, position_ns, deadline, &mut remaining, &cancelled)?;
    let origin_delta = (reference.start_ns.unwrap_or(0) - donor.start_ns.unwrap_or(0)) / 1_000_000;
    estimate(&reference.peaks, &donor.peaks, origin_delta)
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
