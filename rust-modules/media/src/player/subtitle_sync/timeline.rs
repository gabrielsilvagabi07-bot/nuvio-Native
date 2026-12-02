//! Fit a changing subtitle clock from independently matched regions.
//! A change of edition is accepted only at a break in the dialogue.

use super::{activity, offset, score, Interval, BIN_MS, RADIUS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeMap {
    pivot_ms: i64,
    delay_ms: i64,
    drift_ppm: i64,
    cut: Option<(i64, i64)>,
    verified: (i64, i64),
}

impl TimeMap {
    pub(crate) fn subtitle_ns(self, video_ns: i64) -> Option<i64> {
        let ms = video_ns.div_euclid(1_000_000);
        let at = ms.clamp(self.verified.0, self.verified.1);
        let mut offset_ns = self.delay_ms * 1_000_000 + (at - self.pivot_ms) * self.drift_ppm;
        if let Some((cut, jump)) = self.cut {
            if ms >= cut {
                // An inserted scene has no equivalent in the subtitle file.
                if ms < cut + jump.max(0) {
                    return None;
                }
                offset_ns += jump * 1_000_000;
            }
        }
        Some(video_ns.saturating_sub(offset_ns))
    }
}

pub(super) fn fit(reference: &[Interval], target: &[Interval]) -> Option<TimeMap> {
    fit_windows(reference, target).or_else(|| try_frame_rates(reference, target))
}

// Different releases often use 24/25 fps or a 1000/1001 rate change. Rescale
// around the sampled position so a late seek doesn't broaden the lag search.
fn try_frame_rates(reference: &[Interval], target: &[Interval]) -> Option<TimeMap> {
    let pivot = reference.first()?.start;
    let end = reference.last()?.end;
    let rates = [
        -65_000, -60_000, -50_000, -41_667, -40_000, -30_000, -20_000, -10_000, 10_000, 20_000,
        30_000, 40_000, 41_667, 50_000, 60_000, 65_000,
    ];
    let mut matches = rates
        .into_iter()
        .filter_map(|drift| {
            let rate = 1_000_000 - drift;
            let transform = |t| pivot + (t - pivot) * 1_000_000 / rate;
            let warped: Vec<_> = target
                .iter()
                .map(|q| Interval {
                    start: transform(q.start),
                    end: transform(q.end),
                })
                .collect();
            let lag = offset(reference, &warped, false)?;
            let bins = usize::try_from((end - pivot) / BIN_MS).ok()?;
            if !(900..=2_400).contains(&bins) {
                return None;
            }
            let a = activity(reference, pivot, bins);
            let b = activity(&warped, pivot - RADIUS * BIN_MS, bins + 2 * RADIUS as usize);
            let match_score = score(&a, &b, 0, bins, lag / BIN_MS);
            Some((
                match_score,
                TimeMap {
                    pivot_ms: pivot,
                    delay_ms: lag * rate / 1_000_000,
                    drift_ppm: drift,
                    cut: None,
                    verified: (pivot, end),
                },
            ))
        })
        .collect::<Vec<_>>();
    matches.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    let &(quality, best) = matches.first()?;
    if matches.iter().skip(1).any(|&(other_quality, other)| {
        let end_ns = end * 1_000_000;
        quality - other_quality < 0.045
            && best
                .subtitle_ns(end_ns)
                .unwrap_or(0)
                .abs_diff(other.subtitle_ns(end_ns).unwrap_or(0))
                > 200_000_000
    }) {
        return None;
    }
    Some(best)
}

fn fit_windows(reference: &[Interval], target: &[Interval]) -> Option<TimeMap> {
    let start = reference.first()?.start;
    let end = reference.last()?.end;
    let bins = usize::try_from((end - start) / BIN_MS).ok()?;
    if !(900..=2_400).contains(&bins) {
        return None;
    }
    let a = activity(reference, start, bins);
    let b = activity(target, start - RADIUS * BIN_MS, bins + 2 * RADIUS as usize);
    let mut anchors = Vec::new();
    let width = (bins / 4).clamp(225, 420);
    for left in (0..=bins - width).step_by(width / 2) {
        let center = start + (left + width / 2) as i64 * BIN_MS;
        let scores: Vec<_> = (-RADIUS..=RADIUS)
            .map(|lag| score(&a, &b, left, width, lag))
            .collect();
        let (winner, &best) = scores
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))?;
        if best >= 0.82
            && winner > 0
            && winner + 1 < scores.len()
            && !scores
                .iter()
                .enumerate()
                .any(|(i, &s)| i.abs_diff(winner) >= 12 && best - s < 0.11)
        {
            anchors.push((center, (winner as i64 - RADIUS) * BIN_MS));
        }
    }
    if anchors.len() < 5 || anchors.last()?.0 - anchors[0].0 < 28_000 {
        return None;
    }

    let pivot = anchors[0].0;
    let mean = |f: fn(&(i64, i64)) -> i64| {
        anchors.iter().map(f).sum::<i64>() as f64 / anchors.len() as f64
    };
    let (x, y) = (mean(|a| a.0), mean(|a| a.1));
    let xx: f64 = anchors
        .iter()
        .map(|a| {
            let delta = a.0 as f64 - x;
            delta * delta
        })
        .sum();
    let xy: f64 = anchors
        .iter()
        .map(|a| (a.0 as f64 - x) * (a.1 as f64 - y))
        .sum();
    let slope = xy / xx;
    let delay = y + (pivot as f64 - x) * slope;
    if (0.004..=0.065).contains(&slope.abs())
        && anchors
            .iter()
            .all(|&(t, d)| (d as f64 - y - (t as f64 - x) * slope).abs() <= 175.0)
    {
        return Some(TimeMap {
            pivot_ms: pivot,
            delay_ms: delay.round() as i64,
            drift_ppm: (slope * 1_000_000.0).round() as i64,
            cut: None,
            verified: (start, end),
        });
    }

    let constant = |points: &[(i64, i64)]| -> Option<i64> {
        if points.last()?.0 - points.first()?.0 < 5_000 {
            return None;
        }
        let mean = points.iter().map(|p| p.1).sum::<i64>() / points.len() as i64;
        points
            .iter()
            .all(|p| (p.1 - mean).abs() <= 150)
            .then_some(mean)
    };
    let mut fits = (2..=anchors.len() - 2).filter_map(|i| {
        let (before, after) = (constant(&anchors[..i])?, constant(&anchors[i..])?);
        ((after - before).abs() >= 800).then_some((i, before, after))
    });
    let (i, before, after) = fits.next()?;
    if fits.next().is_some() {
        return None;
    }
    let jump = after - before;
    let before_bin = before.div_euclid(BIN_MS);
    let after_bin = after.div_euclid(BIN_MS);
    let lo = ((anchors[i - 1].0 - start) / BIN_MS) as usize;
    let hi = ((anchors[i].0 - start) / BIN_MS) as usize;
    let quiet = |cues: &[Interval], lo, hi| !cues.iter().any(|c| c.start < hi && c.end > lo);
    let (best, cut) = (lo..=hi)
        .filter_map(|p| {
            let t = start + p as i64 * BIN_MS;
            // Switch between cues. For an insertion the elapsed time in the extra
            // scene is intentionally silent, so we don't replay the last subtitle.
            let start_after = t + jump.max(0);
            if !quiet(reference, t - 150, t + 150)
                || !quiet(reference, start_after - 150, start_after + 150)
                || !quiet(target, t - before - 150, t - before + 150)
                || !quiet(target, start_after - after - 150, start_after - after + 150)
            {
                return None;
            }
            let left = score(&a, &b, 0, p, before_bin);
            let right = score(&a, &b, p, bins - p, after_bin);
            Some((left.min(right), t))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))?;
    (best >= 0.83).then_some(TimeMap {
        pivot_ms: pivot,
        delay_ms: before,
        drift_ppm: 0,
        cut: Some((cut, jump)),
        verified: (start, end),
    })
}
