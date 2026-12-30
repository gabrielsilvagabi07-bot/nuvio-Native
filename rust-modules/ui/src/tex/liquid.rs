//! Small, bilinearly sampled Home field. Only rebuild on a new title or decoded palette.
use super::Palette;
use std::hash::{BuildHasher, Hash, RandomState};

const W: usize = 160;
const H: usize = 90;

#[derive(Default)]
pub struct Field {
    random: RandomState,
    active: Option<(u64, Palette, bool)>,
    tex: u32,
    pixels: Vec<u8>,
    origin: Vec<u8>,
    progress: f32,
    recent: std::collections::VecDeque<((u64, Palette, bool), Vec<u8>)>,
}

impl Field {
    pub fn key(&self) -> Option<(u64, bool)> {
        self.active.map(|(seed, _, glass)| (seed, glass))
    }

    pub fn texture(&self) -> u32 {
        if self.active.is_some() {
            self.tex
        } else {
            0
        }
    }

    pub fn moving(&self) -> bool {
        self.active.is_some() && self.progress < 1.0
    }

    pub fn update(&mut self, title: impl Hash, colors: Option<Palette>, glass: bool, dt: f32) {
        // A missing cover holds the visible field. Never synthesize an intermediate black frame.
        if let Some(colors) = colors {
            let seed = self.random.hash_one(title);
            let key = (seed, colors, glass);
            if self.active != Some(key) {
                let target = if let Some(i) = self.recent.iter().position(|(k, _)| *k == key) {
                    self.recent.remove(i).unwrap().1
                } else {
                    let mut buf = if self.recent.len() == 4 {
                        self.recent.pop_back().unwrap().1
                    } else {
                        vec![0; W * H * 4]
                    };
                    paint(seed, finish(seed, glass), colors, &mut buf);
                    buf
                };
                self.recent.push_front((key, target));
                self.origin.clone_from(&self.pixels);
                self.progress = 0.0;
                self.active = Some(key);
            }
        }
        if !self.moving() { return; }
        let target = &self.recent[0].1;
        self.progress = if self.origin.is_empty() { 1.0 } else {
            (self.progress + dt.max(0.0) / 0.20).min(1.0)
        };
        if self.progress >= 1.0 {
            self.pixels.clone_from(target);
        } else {
            let weight = ((1.0 - self.progress).powi(2) * 256.0).round() as u32;
            for ((out, &a), &b) in self.pixels.iter_mut().zip(&self.origin).zip(target) {
                *out = ((u32::from(a) * weight + u32::from(b) * (256 - weight) + 128) >> 8) as u8;
            }
        }
        #[cfg(not(any(test, feature = "test-support")))]
        {
            self.tex =
                plx_gfx::gfx::upload_rgba(self.tex, W as i32, H as i32, self.pixels.as_ptr());
        }

    }
}

impl Drop for Field {
    fn drop(&mut self) {
        if self.tex != 0 {
            plx_gfx::gfx::delete_tex(self.tex);
        }
    }
}

fn finish(seed: u64, glass: bool) -> u64 {
    if glass {
        3
    } else {
        seed % 3
    }
}

fn paint(seed: u64, style: u64, mut colors: Palette, pixels: &mut [u8]) {
    // RandomState provides one stable composition per title for the lifetime of Home.
    let n = |shift: u32| ((seed >> shift) & 255) as f32 / 255.0;
    colors.rotate_left(((seed >> 4) & 3) as usize);
    let centers = [(0.17, 0.20), (0.78, 0.16), (0.81, 0.76), (0.24, 0.83)];
    let mut points = [(0., 0.); 4];
    for (i, (x, y)) in centers.into_iter().enumerate() {
        points[i] = (
            x + 0.35 * (n(6 + i as u32 * 7) - 0.5),
            y + 0.4 * (n(29 + i as u32 * 7) - 0.5),
        );
    }
    // Lift dark artwork gently while keeping monochrome covers neutral.
    for c in &mut colors {
        let avg = (c[0] + c[1] + c[2]) / 3.;
        for v in c {
            *v = (0.065 + 0.53 * avg + 0.94 * (*v - avg)).clamp(0.035, 0.68);
        }
    }
    let bend = 0.38 + 0.55 * n(40);
    let offset = 0.43 + 0.34 * n(55);
    for x in 0..W {
        let u = x as f32 / (W - 1) as f32;
        let curve = offset + bend * (0.6 - u) + 0.11 * (5.5 * u + 4.0 * n(18)).sin();
        for y in 0..H {
            let v = y as f32 / (H - 1) as f32;
            let t = if seed & 128 == 0 { v } else { 1. - v };
            let d = t - curve;
            let wave = d + (u - 0.55) * (u - 0.55) * 1.35 - 0.16;
            let glass = style == 3;
            let shift = if glass {
                0.16 * d / (0.025 + d.abs())
            } else {
                0.
            };
            let mut rgb = [0.; 3];
            let mut sum = 0.;
            for (i, (a, b)) in points.iter().copied().enumerate() {
                let dx = u - a + shift;
                let dy = t - b
                    + shift
                    + if style == 1 {
                        0.53 * (curve - offset)
                    } else {
                        0.
                    };
                let r = dx * dx + dy * dy + if style == 0 { 0.48 } else { 0.14 };
                let weight = 1. / (r * r);
                sum += weight;
                for (channel, val) in rgb.iter_mut().zip(colors[i]) {
                    *channel += val * weight;
                }
            }
            let edge = |dist: f32, width: f32| width * width / (width * width + dist * dist);
            let rim = if glass {
                edge(d, 0.021) + 0.66 * edge(wave, 0.017)
            } else {
                0.
            };
            let shade = match style {
                0 => 0.56 + 0.26 * u + 0.18 * t,
                1 => 0.66 + 0.41 * edge(d, 0.33),
                2 => 0.32 + 1.25 * ((u - 0.3 - 0.3 * n(40)).powi(2) + (t - offset).powi(2)),
                _ => 0.41 + 0.62 * edge(d - 0.07, 0.08) + 0.88 * rim,
            } * (0.64 + 0.36 * u + (n(16) - 0.5) * (u - 0.5) * 0.34)
                * (1. - 0.39 * v * v);
            let idx = (y * W + x) * 4;
            for (out, c) in pixels[idx..idx + 3].iter_mut().zip(rgb) {
                *out = ((c / sum * shade + rim * rim * 0.16 * u).min(0.67) * 255.).round() as u8;
            }
            pixels[idx + 3] = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_finishes_vary_and_keep_neutrals_neutral() {
        let render = |seed| {
            let mut p = vec![0; W * H * 4];
            paint(seed, seed % 4, [[0.6; 3]; 4], &mut p);
            assert!(p
                .chunks_exact(4)
                .all(|c| c[0] == c[1] && c[1] == c[2] && c[2] <= 171 && c[3] == 255));
            assert!(p.chunks_exact(4).any(|c| c[0] != p[0]));
            p
        };
        let frames: Vec<_> = (0..4).map(render).collect();
        for (i, f) in frames.iter().enumerate() {
            assert!(!frames[..i].contains(f));
            assert_ne!(*f, render(i as u64 + 4 * 123456789));
        }
    }

    #[test]
    fn home_glass_is_exclusive_and_invalidates_the_current_cover() {
        for seed in 0..256 {
            assert_eq!(finish(seed, true), 3);
            assert_eq!(finish(seed, false), seed % 3);
        }
        let mut field = Field::default();
        let colors = Some([[0.6; 3]; 4]);
        field.update("same", colors, true, 0.25);
        let glass = field.pixels.clone();
        field.update("same", colors, false, 0.25);
        assert_ne!(glass, field.pixels);
        field.update("same", colors, true, 0.25);
        assert_eq!(glass, field.pixels);
    }

    #[test]
    fn revisiting_reproduces_the_same_field_and_new_art_recolors_it() {
        let mut field = Field::default();
        let red = Some([[1., 0., 0.]; 4]);
        field.update("one", red, true, 0.25);
        let first = field.pixels.clone();
        field.update("two", red, true, 0.25);
        assert_ne!(field.pixels, first);
        field.update("one", red, true, 0.25);
        assert_eq!(field.pixels, first);
        field.update("one", Some([[0., 0., 1.]; 4]), true, 0.25);
        assert!(field.pixels[2] > field.pixels[0]);
        field.update("missing", None, true, 0.25);
        assert!(field.key().is_some());
        let blue = field.pixels.clone();
        field.update("one", red, true, 0.05);
        assert!(field.moving());
        assert_ne!(field.pixels, blue);
        assert_ne!(field.pixels, first);
        let mid = field.pixels.clone();
        field.update("two", red, true, 0.0);
        assert_eq!(field.pixels, mid);
        field.update("one", red, true, 0.21);
        assert_eq!(field.pixels, first);
        assert!(!field.moving());
    }
}
