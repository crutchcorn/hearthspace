//! Cells paint in order and hit-test in reverse.
use super::{Layer, Mode, Page, Panel};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Key,
    Tool,
    Menu,
    Backdrop,
    Hint,
    Switch,
    Grip,
}
#[derive(Debug)]
pub struct Cell {
    pub key: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub role: Role,
}
impl Cell {
    fn new(key: &str, role: Role, x: f64, y: f64, w: f64, h: f64) -> Self {
        Self {
            key: key.into(),
            x,
            y,
            w: w.max(1.),
            h: h.max(1.),
            role,
        }
    }
    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

fn row(out: &mut Vec<Cell>, keys: &[&str], rect: [f64; 4], gap: f64) {
    let [mut x, y, w, h] = rect;
    let weight = |s: &str| {
        if matches!(s, "Shift" | "Back" | "#+=" | "123") {
            1.5
        } else {
            1.
        }
    };
    let unit = (w - gap * (keys.len() - 1) as f64) / keys.iter().map(|k| weight(k)).sum::<f64>();
    for k in keys {
        let width = unit * weight(k);
        out.push(Cell::new(k, Role::Key, x, y, width, h));
        x += width + gap;
    }
}

impl Panel {
    pub fn key_width(&self) -> f64 {
        let width = self.width as f64;
        if self.mode == Mode::OneHanded {
            (width - 56.).min(382.)
        } else {
            width - 28.
        }
    }
    pub fn cells(&self) -> Vec<Cell> {
        let mut cells = Vec::new();
        let w = self.key_width();
        let h = self.height as f64;
        let x = if self.mode != Mode::OneHanded {
            14.
        } else if self.left {
            8.
        } else {
            self.width as f64 - w - 8.
        };
        let gap = if w < 600. { 3. } else { 6. };
        let floating = self.mode == Mode::Float;
        let top = if h < 240. { 39. } else { 54. };
        let bottom = if floating { 32. } else { 14. };
        let height = ((h - top - bottom - gap * 3.) / 4.).max(1.);
        let split = if self.mode == Mode::Split {
            w * (0.14 + 0.04 * self.gap as f64)
        } else {
            0.
        };
        let lines = match self.layer {
            Layer::Letters => ["qwertyuiop", "asdfghjkl", "zxcvbnm"],
            Layer::Numbers => ["1234567890", "@#$%&-+()", "!?\"'/:;"],
            Layer::Symbols => ["~`|•√π÷×{}", "€£¥^_=<>\\", "[]@#%&*"],
        };
        for (i, line) in lines.iter().enumerate() {
            let y = top + i as f64 * (height + gap);
            let names = line.chars().map(|c| c.to_string()).collect::<Vec<_>>();
            let mut keys = names.iter().map(String::as_str).collect::<Vec<_>>();
            if i == 2 {
                keys.insert(
                    0,
                    match self.layer {
                        Layer::Letters => "Shift",
                        Layer::Numbers => "#+=",
                        Layer::Symbols => "123",
                    },
                );
                keys.push("Back");
            }
            if split > 0. {
                let width = (w - split) / 2.;
                let (l, r) = keys.split_at(keys.len().div_ceil(2));
                let pad = if i == 1 && self.layer == Layer::Letters {
                    w * 0.04
                } else {
                    0.
                };
                row(&mut cells, l, [x + pad, y, width - pad * 2., height], gap);
                row(&mut cells, r, [x + w - width, y, width, height], gap);
            } else {
                let inset = if i == 1 && self.layer == Layer::Letters {
                    w * 0.04
                } else {
                    0.
                };
                row(
                    &mut cells,
                    &keys,
                    [x + inset, y, w - 2. * inset, height],
                    gap,
                );
            }
        }
        let step = (w - split + if split > 0. { 0. } else { gap }) / 12.;
        let anchor = if split > 0. { split + gap } else { 0. };
        let layer = if self.layer == Layer::Letters {
            "123"
        } else {
            "ABC"
        };
        for (k, start, end) in [
            ("Ctrl", 0, 1),
            ("Super", 1, 2),
            ("Alt", 2, 3),
            (layer, 3, 4),
            ("Space", 4, 8),
            (",", 8, 9),
            (".", 9, 10),
            ("Enter", 10, 12),
        ] {
            let at = |n: i32| n as f64 * step + if n >= 8 { anchor } else { 0. };
            cells.push(Cell::new(
                k,
                Role::Key,
                x + at(start),
                top + 3. * (height + gap),
                at(end) - at(start) - gap,
                height,
            ));
        }
        if floating {
            cells.push(Cell::new("Move", Role::Grip, x, h - 32., w, 24.));
        }
        if self.mode == Mode::OneHanded {
            cells.push(Cell::new(
                "Hand",
                Role::Switch,
                if self.left { x + w + 2. } else { x - 46. },
                h / 2. - 36.,
                44.,
                72.,
            ));
        }
        self.toolbar(&mut cells, x, w, top);
        if !self.choices.is_empty() {
            let n = self.choices.chars().count() as f64;
            let step = (w / n).min(40.);
            let parent = cells
                .iter()
                .find(|c| self.pressed.contains(&c.key) && c.key.len() == 1);
            let center = parent.map_or(x + w / 2., |c| c.x + c.w / 2.);
            let left = (center - step * n / 2.).max(x).min(x + w - step * n);
            let y = parent.map_or(0., |c| (c.y - 50.).max(0.));
            cells.push(Cell::new("", Role::Backdrop, left, y, step * n, 48.));
            for (i, c) in self.choices.chars().enumerate() {
                cells.push(Cell::new(
                    &c.to_string(),
                    Role::Hint,
                    left + step * i as f64,
                    y,
                    step,
                    48.,
                ));
            }
        }
        if self.menu {
            let item = ((h - top - 12.) / 5.).min(40.);
            let mw = (w - 100.).clamp(90., 210.);
            cells.push(Cell::new(
                "",
                Role::Backdrop,
                x,
                top,
                if self.mode == Mode::Split {
                    mw + 100.
                } else {
                    mw
                },
                item * 4. + 10.,
            ));
            for (i, name) in ["Dock", "Float", "Split", "One-handed"].iter().enumerate() {
                cells.push(Cell::new(
                    name,
                    Role::Menu,
                    x + 6.,
                    top + 6. + i as f64 * item,
                    mw - 12.,
                    item,
                ));
            }
            for (i, key) in ["Gap−", "Gap+"].iter().enumerate() {
                if self.mode != Mode::Split {
                    continue;
                }
                cells.push(Cell::new(
                    key,
                    Role::Menu,
                    x + mw,
                    top + 6. + item * i as f64,
                    94.,
                    item,
                ));
            }
        }
        cells
    }
    fn toolbar(&self, out: &mut Vec<Cell>, x: f64, w: f64, top: f64) {
        let compact = w < 520.;
        let (btn, g, dots) = if compact {
            (28., 3., 16.)
        } else {
            (36., 5., 36.)
        };
        let y = if top < 50. { 5. } else { 9. };
        let h = top - y - if top < 50. { 2. } else { 5. };
        let mut push = |key: &str, left: f64, width: f64| {
            out.push(Cell::new(key, Role::Tool, left, y, width, h))
        };
        push("Layout", x, btn);
        push("Dots", x + btn + g, dots);
        push("Hide", x + w - btn, btn);
        push("Emoji", x + w - 2. * btn - g, btn);
        let left = x + btn + dots + 2. * g;
        let width = w - 3. * btn - dots - 4. * g;
        let keys = match self.page {
            Page::Letters => {
                let b = if compact { 42. } else { 66. };
                push("Edit", left, b);
                push("Paste", left + width - b, b);
                let space = width - 2. * b - 2. * g;
                let count = self.suggestions.len().min(((space / 64.) as usize).max(1));
                if count > 0 && space >= 38. {
                    let step = (space / count as f64).min(175.);
                    let start = left + (width - step * count as f64) / 2.;
                    for (i, word) in self.suggestions.iter().take(count).enumerate() {
                        push(
                            &format!("Suggest:{word}"),
                            start + i as f64 * step,
                            step - 2.,
                        );
                    }
                }
                return;
            }
            Page::Edit => "Done Select Cut Copy Paste Del Home End PgUp PgDn ← ↑ ↓ →",
            Page::Navigation => "Esc F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12 Tab",
            Page::Media => {
                let b = (width / 11.).min(54.);
                let track = (width - 8. * b).min(180.);
                let mut start = left + (width - 8. * b - track) / 2.;
                for key in [
                    "Track",
                    "Previous",
                    "Play/Pause",
                    "Skip",
                    "Vol−",
                    "Mute",
                    "Vol+",
                    "Dim",
                    "Bright",
                ] {
                    let size = if key == "Track" { track } else { b };
                    push(key, start, size - 1.);
                    start += size;
                }
                return;
            }
            Page::Emoji => {
                let b = if compact { 24. } else { 46. };
                push("Group", left, b);
                push("Prev", left + b, b);
                push("Next", left + width - b, b);
                let search = (width * 0.22).min(155.);
                push("Clear", left + 2. * b, search);
                let n = self.emoji_count();
                let step = (width - 3. * b - search) / n as f64;
                for (i, key) in self.results().iter().take(n).enumerate() {
                    push(key, left + 2. * b + search + step * i as f64, step);
                }
                return;
            }
        };
        let all = keys.split_whitespace().collect::<Vec<_>>();
        let count = self.strip_count();
        let offset = self.strip.min(all.len() - count);
        let step = (width / count as f64).min(72.);
        for (i, key) in all[offset..offset + count].iter().enumerate() {
            push(
                key,
                left + (width - step * count as f64) / 2. + step * i as f64,
                step - 2.,
            );
        }
    }
    pub fn strip_count(&self) -> usize {
        let w = self.key_width();
        let rest = if w < 520. { w - 112. } else { w - 164. };
        ((rest / 34.) as usize).clamp(1, 14)
    }
    pub fn emoji_count(&self) -> usize {
        if self.key_width() < 420. {
            3
        } else if self.key_width() < 700. {
            5
        } else {
            10
        }
    }
    pub fn hit(&self, x: i32, y: i32) -> Option<String> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        if self.mode == Mode::Float {
            let edge = match (x, y) {
                (x, y) if x >= self.width - 16 && y >= self.height - 16 => "Resize",
                (_, y) if y < 8 => "North",
                (_, y) if y >= self.height - 8 => "South",
                (x, _) if x < 12 => "West",
                (x, _) if x >= self.width - 12 => "East",
                _ => "",
            };
            if !edge.is_empty() {
                return Some(edge.into());
            }
        }
        let hit = self
            .cells()
            .into_iter()
            .rev()
            .find(|c| c.contains(x.into(), y.into()));
        if self.menu && !hit.as_ref().is_some_and(|c| c.role == Role::Menu) {
            return Some("Dismiss".into());
        }
        hit.map(|c| c.key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_key_centers_route_correctly_in_both_hands_and_across_pages() {
        for width in [320, 390, 720, 1280, 2560] {
            for mode in [Mode::Dock, Mode::Split, Mode::OneHanded, Mode::Float] {
                for left in [true, false] {
                    for page in [
                        Page::Letters,
                        Page::Navigation,
                        Page::Edit,
                        Page::Media,
                        Page::Emoji,
                    ] {
                        let p = Panel {
                            mode,
                            left,
                            width,
                            page,
                            ..Default::default()
                        };
                        for c in p.cells() {
                            assert!(c.x >= 0. && c.x + c.w <= width as f64 + 0.01, "{c:?}");
                            assert_eq!(
                                p.hit((c.x + 0.5 * c.w) as i32, (c.y + 0.5 * c.h) as i32)
                                    .as_deref(),
                                Some(c.key.as_str()),
                                "{c:?} in {mode:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}
