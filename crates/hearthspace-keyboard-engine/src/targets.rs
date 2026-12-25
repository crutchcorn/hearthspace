//! Only ambiguous taps inside an existing letter key may change. Gaps
//! (particularly the split thumb gap) and controls never become letters.
use crate::{Cell, Controller, Layer, Location, Page, Role};

fn letter(cell: &Cell) -> Option<u8> {
    match cell.key.as_bytes() {
        [b @ b'a'..=b'z'] if cell.role == Role::Key => Some(*b),
        _ => None,
    }
}

impl Controller {
    pub(super) fn touch_target(&self, key: &str, pos: Location) -> Option<char> {
        let panel = &self.panel;
        if panel.fixed_targets
            || panel.mods != 0
            || panel.page != Page::Letters
            || panel.layer != Layer::Letters
            || panel.menu
            || key.len() != 1
            || !self.letters.iter().any(|&p| p >= 0.30)
        {
            return None;
        }
        let cells = panel.cells();
        let base = cells.iter().find(|c| c.key == key)?;
        let probability = |b: u8| self.letters[(b - b'a') as usize];
        let prior = probability(letter(base)?);
        // Measure in fractions of the touched key so portrait, landscape
        // and one-handed keyboards have the same protected central 70%.
        let offset = |c: &Cell| {
            glam::DVec2::new(
                (pos.x as f64 - c.x - c.w / 2.) / base.w,
                (pos.y as f64 - c.y - c.h / 2.) / base.h,
            )
        };
        let origin = offset(base);
        if origin.abs().max_element() <= 0.35 {
            return None;
        }
        let mut best = origin.length_squared();
        let mut winner = None;
        for c in &cells {
            let Some(b) = letter(c) else { continue };
            let p = probability(b);
            if p < 0.30 || p <= prior {
                continue;
            }
            let distance = offset(c);
            if distance.abs().max_element() > 0.72 {
                continue;
            }
            // Cap the language bonus in squared key units. Weak likelihood
            // differences cannot overcome even a small spatial advantage.
            let score = distance.length_squared() - 0.40 * (p - prior);
            if score < best {
                best = score;
                winner = Some(char::from(b));
            }
        }
        winner
    }
}
