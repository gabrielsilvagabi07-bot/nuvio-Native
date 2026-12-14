//! Extract speech-like activity from the bounded sample. Reject silence,
//! near-continuous sound, and discontinuous samples before comparing clocks.

use super::{Interval, BIN_MS};
use plx_playback_contract::demux::AudioActivity;

pub(super) fn intervals(levels: &[AudioActivity]) -> Option<Vec<Interval>> {
    if levels.len() < 900 || levels.last()?.start_ms - levels.first()?.start_ms < 44_000 {
        return None;
    }
    if levels
        .windows(2)
        .any(|w| (w[1].start_ms - w[0].start_ms - BIN_MS).abs() > 2)
    {
        return None;
    }
    let mut sorted: Vec<f32> = levels.iter().map(|f| f.band_power).collect();
    sorted.sort_unstable_by(f32::total_cmp);
    // The quieter fifth estimates the background. The percentile also keeps
    // a constant tone or continuous soundtrack from turning into one long cue.
    let threshold = (sorted[sorted.len() / 5] * 6.3).max(0.000_002);
    let active =
        |f: &AudioActivity| f.band_power >= threshold && f.band_power >= f.full_power * 0.22;
    let mut spans = Vec::new();
    let mut first = None;
    let mut last = 0;
    let mut count = 0;
    for f in levels.iter().filter(|f| active(f)) {
        count += 1;
        if let Some(start) = first {
            if f.start_ms - last > 200 {
                if last + BIN_MS - start >= 200 {
                    spans.push(Interval {
                        start,
                        end: last + BIN_MS,
                    });
                }
                first = None;
            }
        }
        first.get_or_insert(f.start_ms);
        last = f.start_ms;
    }
    if let Some(start) = first {
        if last + BIN_MS - start >= 200 {
            spans.push(Interval {
                start,
                end: last + BIN_MS,
            });
        }
    }
    (count * 10 >= levels.len()
        && count * 10 <= levels.len() * 8
        && spans.len() >= 20
        && spans.last()?.start - spans.first()?.start >= 42_000)
        .then_some(spans)
}
