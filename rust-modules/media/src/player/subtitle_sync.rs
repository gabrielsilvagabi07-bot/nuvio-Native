//! Timing alignment for an external subtitle against dialogue already read from
//! the video. Like Legacy AutoSync, compare intervals across languages and
//! require a distinct peak with agreement across regions. This version uses
//! a bounded reference window from text or speech activity.

use super::ass::Event;
use super::ass_script::ScriptIndex;
use std::sync::Arc;

mod speech;
mod timeline;
pub use timeline::TimeMap;

const WINDOW_MS: i64 = 90_000;
const MIN_WINDOW_MS: i64 = 42_000;
const MAX_CUES: usize = 8_000;
const MAX_SCRIPT_BYTES: usize = 2 * 1024 * 1024;
const BIN_MS: i64 = 50;
const RADIUS: i64 = super::SUBTITLE_OFFSET_LATEST_MS / BIN_MS;
const MIN_CUES: usize = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Idle,
    Working,
    NeedsReference,
    ManualOffset,
    NoMatch,
    Aligned,
    Applied(i64),
    Mapped(TimeMap),
}

#[derive(Clone, Copy)]
pub(super) struct Interval {
    pub start: i64,
    pub end: i64,
}

impl Interval {
    /// Skip common signs, credits, drawings, and isolated sound descriptions.
    /// Bounds also exclude malformed dates and pathological long events.
    pub fn dialogue(start: i64, end: i64, text: &str) -> Option<Self> {
        if !(0..=28_800_000).contains(&start)
            || end > 28_800_000
            || !(200..=15_000).contains(&end.saturating_sub(start))
            || text.contains(['♪', '♫'])
        {
            return None;
        }
        if text.contains(r"\pos(")
            || text.contains(r"\move(")
            || text.contains(r"\an4")
            || text.contains(r"\an5")
            || text.contains(r"\an6")
            || text.contains(r"\an7")
            || text.contains(r"\an8")
            || text.contains(r"\an9")
            || text.contains(r"\p1")
            || text.contains(r"\p2")
        {
            return None;
        }
        let text = text.trim();
        let is_description = (text.starts_with('[') && text.ends_with(']'))
            || (text.starts_with('(') && text.ends_with(')'));
        (!is_description && text.chars().filter(|c| c.is_alphanumeric()).take(3).count() == 3)
            .then_some(Self { start, end })
    }
}

pub(super) fn analyze(script: &Arc<[u8]>, events: &[Event], playhead_ms: i64) -> Status {
    if script.len() > MAX_SCRIPT_BYTES || events.len() >= MAX_CUES {
        return Status::NoMatch;
    }
    let mut reference: Vec<_> = events
        .iter()
        .filter_map(|cue| {
            if cue.start_ms < playhead_ms.saturating_sub(WINDOW_MS)
                || cue.start_ms > playhead_ms.saturating_add(15_000)
            {
                return None;
            }
            let text = std::str::from_utf8(&cue.payload)
                .ok()?
                .splitn(9, ',')
                .nth(8)?;
            Interval::dialogue(
                cue.start_ms,
                cue.start_ms.saturating_add(cue.duration_ms),
                text,
            )
        })
        .collect();
    reference.sort_unstable_by_key(|cue| (cue.start, cue.end));
    reference.dedup_by_key(|cue| (cue.start, cue.end));
    if reference.len() < MIN_CUES
        || reference.last().unwrap().start - reference[0].start < MIN_WINDOW_MS
    {
        return Status::NeedsReference;
    }
    align(script, &reference, false)
}

pub(super) fn analyze_speech(
    script: &Arc<[u8]>,
    levels: &[plx_playback_contract::demux::AudioActivity],
) -> Status {
    let Some(reference) = speech::intervals(levels) else {
        return Status::NeedsReference;
    };
    align(script, &reference, true)
}

fn align(script: &Arc<[u8]>, reference: &[Interval], speech: bool) -> Status {
    if script.len() > MAX_SCRIPT_BYTES || reference.len() < MIN_CUES {
        return Status::NeedsReference;
    }
    let Some(target) = ScriptIndex::dialogue_intervals(script, MAX_CUES) else {
        return Status::NoMatch;
    };
    match offset(reference, &target, speech) {
        Some(ms) if ms.abs() < 150 => Status::Aligned,
        Some(ms) => Status::Applied(ms),
        None => timeline::fit(reference, &target).map_or(Status::NoMatch, Status::Mapped),
    }
}

fn activity(cues: &[Interval], origin: i64, bins: usize) -> Vec<u64> {
    let mut words = vec![0u64; bins.div_ceil(64) + 1];
    for cue in cues {
        // Quantize at the centre of each bin, instead of expanding short cues.
        let bin = |time: i64| {
            (time - origin + BIN_MS / 2 - 1)
                .div_euclid(BIN_MS)
                .clamp(0, bins as i64) as usize
        };
        for i in bin(cue.start)..bin(cue.end) {
            words[i / 64] |= 1 << (i % 64);
        }
    }
    words
}

fn word_at(words: &[u64], bit: usize) -> u64 {
    let shift = bit % 64;
    let low = words[bit / 64] >> shift;
    if shift == 0 {
        low
    } else {
        low | (words[bit / 64 + 1] << (64 - shift))
    }
}

fn score(reference: &[u64], target: &[u64], segment: usize, length: usize, lag: i64) -> f64 {
    let mut overlap = 0;
    let mut activity = 0;
    for i in (segment..segment + length).step_by(64) {
        let bits = (segment + length - i).min(64);
        let mask = u64::MAX >> (64 - bits);
        let a = word_at(reference, i) & mask;
        let b = word_at(target, (i as i64 + RADIUS - lag) as usize) & mask;
        overlap += (a & b).count_ones();
        activity += a.count_ones() + b.count_ones();
    }
    if activity == 0 {
        0.0
    } else {
        2.0 * f64::from(overlap) / f64::from(activity)
    }
}

fn offset(reference: &[Interval], target: &[Interval], speech: bool) -> Option<i64> {
    // Trim the edges of the retained window, which may start/end mid-dialogue.
    let start = reference.first()?.start + 1_000;
    let end = reference.last()?.start - 1_000;
    let bins = usize::try_from((end - start) / BIN_MS).ok()?;
    if bins < 3 || bins > (WINDOW_MS / BIN_MS) as usize + 300 {
        return None;
    }
    let parts = [0, bins / 3, 2 * bins / 3, bins];
    // Three populated regions must support the same clock correction.
    if parts.windows(2).any(|p| {
        reference
            .iter()
            .filter(|q| {
                (start + p[0] as i64 * BIN_MS..start + p[1] as i64 * BIN_MS).contains(&q.start)
            })
            .count()
            < 4
    }) {
        return None;
    }
    let a = activity(reference, start, bins);
    let b = activity(target, start - RADIUS * BIN_MS, bins + 2 * RADIUS as usize);
    let scores: Vec<f64> = (-RADIUS..=RADIUS)
        .map(|lag| score(&a, &b, 0, bins, lag))
        .collect();
    let (winner, &best) = scores
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))?;
    let lag = winner as i64 - RADIUS;
    let (required, margin, local_min) = if speech {
        (0.67, 0.12, 0.57)
    } else {
        (0.78, 0.08, 0.71)
    };
    if best < required
        || lag.abs() == RADIUS
        || scores
            .iter()
            .enumerate()
            .any(|(i, &s)| i.abs_diff(winner) >= 30 && best - s < margin)
    {
        return None;
    }
    if parts.windows(2).any(|p| {
        let region = |candidate| score(&a, &b, p[0], p[1] - p[0], candidate);
        let shared = region(lag);
        shared < local_min
            || (-14..=14).any(|delta: i64| {
                delta.abs() >= 5
                    && (lag + delta).abs() <= RADIUS
                    && region(lag + delta) - shared > 0.055
            })
    }) {
        return None;
    }
    // Prefer the original timing when the match barely improves it.
    if lag.abs() >= 3 && best - scores[RADIUS as usize] < 0.025 {
        return Some(0);
    }
    Some(lag * BIN_MS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dialogue() -> Vec<Interval> {
        let mut rng = 111_979u32;
        let mut start = 7_000;
        (0..45)
            .map(|_| {
                rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let end = start + 400 + (i64::from(rng >> 16) % 16) * 50;
                let interval = Interval { start, end };
                start = end + 350 + (i64::from(rng & 65_535) % 21) * 50;
                interval
            })
            .collect()
    }

    fn shifted(cues: &[Interval], delay: i64) -> Vec<Interval> {
        cues.iter()
            .map(|cue| Interval {
                start: cue.start - delay,
                end: cue.end - delay,
            })
            .collect()
    }

    #[test]
    fn accepts_constant_delay_and_advance_but_not_large_or_ambiguous_offsets() {
        let cues = dialogue();
        for ms in [-5_500, 0, 2_350] {
            assert_eq!(offset(&cues, &shifted(&cues, ms), false), Some(ms));
        }
        let repeated: Vec<_> = (0..50)
            .map(|i| Interval {
                start: 5_000 + i * 1_800,
                end: 5_650 + i * 1_800,
            })
            .collect();
        assert_eq!(offset(&repeated, &shifted(&repeated, 1_200), false), None);
        assert_eq!(offset(&cues, &shifted(&cues, -75_000), false), None);
        assert_eq!(offset(&cues, &[], false), None);
    }

    #[test]
    fn a_different_edit_or_frame_rate_must_not_install_a_fixed_offset() {
        let cues = dialogue();
        let mut with_cut = shifted(&cues, 2_000);
        for cue in &mut with_cut[23..] {
            cue.start += 3_000;
            cue.end += 3_000;
        }
        assert_eq!(offset(&cues, &with_cut, false), None);
        let drifted: Vec<_> = cues
            .iter()
            .map(|cue| Interval {
                start: cue.start * 104 / 100,
                end: cue.end * 104 / 100,
            })
            .collect();
        assert_eq!(offset(&cues, &drifted, false), None);
    }

    #[test]
    fn changing_timing_models_require_consistent_regions() {
        let mut reference = dialogue();
        // Leave a common silent region at the edit.
        for cue in &mut reference[22..] {
            cue.start += 5_000;
            cue.end += 5_000;
        }
        let at_start = reference[8].start;
        let at_end = reference[35].start;
        let target: Vec<_> = reference
            .iter()
            .map(|cue| Interval {
                start: cue.start * 96 / 100 + 1_000,
                end: cue.end * 96 / 100 + 1_000,
            })
            .collect();
        let drift = timeline::fit(&reference, &target).expect("a uniform 4% difference");
        for (at, expected) in [(at_start, target[8].start), (at_end, target[35].start)] {
            assert!(
                (drift.subtitle_ns(at * 1_000_000).unwrap() / 1_000_000 - expected).abs() < 200
            );
        }
        for jump in [-2_000, 2_000] {
            let target: Vec<_> = reference
                .iter()
                .enumerate()
                .map(|(i, cue)| {
                    let delay = 1_000 + if i >= 22 { jump } else { 0 };
                    Interval {
                        start: cue.start - delay,
                        end: cue.end - delay,
                    }
                })
                .collect();
            let cut =
                timeline::fit(&reference, &target).expect("a distinct edit between two matches");
            assert_eq!(
                cut.subtitle_ns(at_start * 1_000_000),
                Some(target[8].start * 1_000_000)
            );
            assert_eq!(
                cut.subtitle_ns(at_end * 1_000_000),
                Some(target[35].start * 1_000_000)
            );
        }
        assert!(timeline::fit(&reference, &[]).is_none());
    }

    #[test]
    fn speech_is_a_reference_without_an_embedded_track() {
        use plx_playback_contract::demux::AudioActivity;
        let cues = dialogue();
        let levels: Vec<_> = (0..1_600)
            .map(|i| {
                let at = i * BIN_MS;
                let power = if cues.iter().any(|cue| (cue.start..cue.end).contains(&at)) {
                    0.01
                } else {
                    0.000_001
                };
                AudioActivity {
                    start_ms: at,
                    band_power: power,
                    full_power: power * 2.0,
                }
            })
            .collect();
        assert_eq!(
            offset(
                &speech::intervals(&levels).unwrap(),
                &shifted(&cues, 2_300),
                true
            ),
            Some(2_300)
        );
        let noise = levels
            .iter()
            .map(|f| AudioActivity {
                band_power: 0.01,
                full_power: 0.02,
                ..*f
            })
            .collect::<Vec<_>>();
        assert!(speech::intervals(&noise).is_none());
        assert!(speech::intervals(&levels[..100]).is_none());
        let mut discontinuous = levels;
        discontinuous[800].start_ms += 500;
        assert!(speech::intervals(&discontinuous).is_none());
    }

    #[test]
    fn matches_the_native_ass_payload_against_the_converted_sidecar() {
        use super::super::text_ass::{self, DEFAULT_ALIGN};
        fn stamp(ms: i64) -> String {
            format!(
                "00:{:02}:{:02},{:03}",
                ms / 60_000,
                ms / 1_000 % 60,
                ms % 1_000
            )
        }
        let cues = dialogue();
        let mut srt = String::new();
        let mut events = Vec::new();
        for (i, cue) in cues.iter().enumerate() {
            srt.push_str(&format!(
                "{}\n{} --> {}\nTexto em português, fala {i}\n\n",
                i + 1,
                stamp(cue.start - 2_350),
                stamp(cue.end - 2_350),
            ));
            events.push(Event {
                start_ms: cue.start,
                duration_ms: cue.end - cue.start,
                payload: text_ass::event_payload(
                    i as u32,
                    DEFAULT_ALIGN,
                    &format!("English, line {i}"),
                )
                .into_bytes()
                .into(),
            });
        }
        let script: Arc<[u8]> = text_ass::script_from_srt(&srt).events.into_bytes().into();
        let at = cues.last().unwrap().start;
        assert_eq!(analyze(&script, &events, at), Status::Applied(2_350));
        assert_eq!(analyze(&script, &events[..19], at), Status::NeedsReference);
    }
}
