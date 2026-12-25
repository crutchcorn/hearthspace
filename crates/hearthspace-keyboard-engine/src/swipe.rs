//! Layout-aware shape matching with optional on-device character emissions.
use crate::{Panel, Role, dictionary::ENGLISH};
use glam::Vec2;
use std::cmp::Ordering;

const N: usize = 64;
pub type Emissions = [[f32; 27]; 32];

/// Coordinates are normalized to the three letter rows. The last column
/// is CTC blank. The encoder never sees editor text or dictionary entries.
pub trait Encoder: Send {
    fn active(&self) -> bool;
    fn vocabulary(&self) -> &[String] {
        &[]
    }
    fn encode(&mut self, path: &[[f32; 2]; 64], keys: &[[f32; 2]; 26]) -> Option<Emissions>;
}

fn sample(points: &[Vec2]) -> [Vec2; N] {
    let length = points.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
    let mut i = 0;
    let mut start = 0.;
    std::array::from_fn(|j| {
        let at = length * j as f32 / (N - 1) as f32;
        while i + 1 < points.len() {
            let segment = points[i].distance(points[i + 1]);
            if segment > 0. && at <= start + segment {
                return points[i].lerp(points[i + 1], (at - start) / segment);
            }
            start += segment;
            i += 1;
        }
        points[i]
    })
}

fn index(b: u8) -> usize {
    (b - b'a') as usize
}

struct Layout {
    keys: [Vec2; 26],
    origin: Vec2,
    extent: Vec2,
}

impl Layout {
    fn new(panel: &Panel) -> Option<Self> {
        let mut keys = [Vec2::ZERO; 26];
        let mut origin = Vec2::splat(f32::INFINITY);
        let mut end = Vec2::ZERO;
        for cell in panel.cells() {
            if cell.role == Role::Key
                && let [b @ b'a'..=b'z'] = cell.key.as_bytes()
            {
                let pos = Vec2::new(cell.x as f32, cell.y as f32);
                let size = Vec2::new(cell.w as f32, cell.h as f32);
                origin = origin.min(pos);
                end = end.max(pos + size);
                keys[index(*b)] = pos + size * 0.5;
            }
        }
        if keys.contains(&Vec2::ZERO) {
            return None;
        }
        let extent = end - origin;
        Some(Self {
            keys: keys.map(|k| (k - origin) / extent),
            origin,
            extent,
        })
    }
}

fn log_add(a: f32, b: f32) -> f32 {
    let m = a.max(b);
    if !m.is_finite() {
        return m;
    }
    m + (-(a - b).abs()).exp().ln_1p()
}

// CTC forward recurrence. Repeated letters must cross a blank state.
fn likelihood(word: &str, frames: &Emissions) -> f32 {
    let mut states = [f32::NEG_INFINITY; 41];
    states[0] = 0.;
    let bytes = word.as_bytes();
    for frame in frames {
        for i in (0..=2 * bytes.len()).rev() {
            let mut value = states[i];
            if i > 0 {
                value = log_add(value, states[i - 1]);
            }
            if i % 2 == 1 && i > 1 && bytes[i / 2] != bytes[i / 2 - 1] {
                value = log_add(value, states[i - 2]);
            }
            states[i] = value + frame[if i % 2 == 0 { 26 } else { index(bytes[i / 2]) }];
        }
    }
    let end = 2 * bytes.len();
    log_add(states[end], states[end - 1])
}

const SCALE: Vec2 = Vec2::new(10., 3.);
fn distance(a: Vec2, b: Vec2) -> f32 {
    ((a - b) * SCALE).length_squared()
}

pub fn decode(
    panel: &Panel,
    trace: &[[i32; 2]],
    previous: &str,
    encoder: Option<&mut (dyn Encoder + 'static)>,
) -> Vec<String> {
    let Some(layout) = Layout::new(panel) else {
        return vec![];
    };
    if trace.len() < 3 {
        return vec![];
    }
    let points: Vec<_> = trace
        .iter()
        .map(|&[x, y]| (Vec2::new(x as f32, y as f32) - layout.origin) / layout.extent)
        .collect();
    let path = sample(&points);
    let center = path.iter().sum::<Vec2>() / N as f32;
    let mut encoder = encoder;
    let frames = encoder.as_mut().and_then(|e| {
        e.encode(
            &path.map(|p| p.to_array()),
            &layout.keys.map(|p| p.to_array()),
        )
    });
    let mut ranked = vec![];
    let extra = encoder
        .filter(|_| frames.is_some())
        .map_or(&[][..], |e| e.vocabulary());
    let extra = extra
        .iter()
        .enumerate()
        .filter(|(_, w)| (2..=20).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_lowercase()))
        .map(|(i, w)| (w.as_str(), 30000. / (i + 100) as f32));
    for (word, weight) in ENGLISH.swipe_words(previous).chain(extra) {
        let bytes = word.as_bytes();
        let first = distance(path[0], layout.keys[index(bytes[0])]);
        let last = distance(path[N - 1], layout.keys[index(bytes[bytes.len() - 1])]);
        if first > 1.6 || last > 1.6 {
            continue;
        }
        let mut template = [Vec2::ZERO; 20];
        for (p, b) in template.iter_mut().zip(word.bytes()) {
            *p = layout.keys[index(b)];
        }
        let ideal = sample(&template[..bytes.len()]);
        let shift = ideal.iter().sum::<Vec2>() / N as f32 - center;
        let shape = ideal
            .iter()
            .zip(path)
            .map(|(&a, b)| distance(a - shift, b))
            .sum::<f32>()
            / N as f32;
        let location = (shift * SCALE).length_squared();
        let error = shape + location + 0.35 * (first + last);
        if error > 5.0 {
            continue;
        }
        let score = error - 0.025 * weight.ln();
        ranked.push((score, word));
    }
    let sort =
        |(a, x): &(f32, &str), (b, y): &(f32, &str)| -> Ordering { a.total_cmp(b).then(x.cmp(y)) };
    ranked.sort_unstable_by(sort);
    let mut seen = std::collections::HashSet::new();
    ranked.retain(|(_, word)| seen.insert(*word));
    if let Some(frames) = frames {
        ranked.truncate(32);
        for (score, word) in &mut ranked {
            *score -= 0.055 * likelihood(word, &frames).max(-80.);
        }
        ranked.sort_unstable_by(sort);
    }
    ranked
        .into_iter()
        .take(3)
        .map(|(_, word)| word.to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctc_requires_a_blank_between_repeated_letters() {
        let mut frames = [[-30.; 27]; 32];
        for frame in &mut frames {
            frame[26] = 0.;
        }
        for (i, b) in b"book".iter().enumerate() {
            frames[i][26] = -30.;
            frames[i][index(*b)] = 0.;
        }
        assert!(likelihood("bok", &frames) > likelihood("book", &frames));
        frames[2..=4].rotate_right(1);
        assert!(likelihood("book", &frames) > likelihood("bok", &frames));
    }
}
