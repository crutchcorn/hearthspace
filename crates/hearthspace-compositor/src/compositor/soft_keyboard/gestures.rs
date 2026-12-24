use super::*;
fn modifier(key: &str) -> Option<u8> {
    MODS.iter().position(|m| *m == key).map(|i| 1 << i)
}
impl Keyboard {
    pub(super) fn refresh_mods(&mut self) {
        let pressed = self
            .held
            .values()
            .flatten()
            .map(|p| p.key.clone())
            .collect::<Vec<_>>();
        if pressed != self.panel.pressed {
            self.panel.pressed = pressed;
            self.dirty = true;
        }
        let mods = self
            .held
            .values()
            .flatten()
            .filter_map(|p| modifier(&p.key))
            .fold(self.sticky, |a, b| a | b);
        if mods != self.panel.mods {
            self.panel.mods = mods;
            self.dirty = true;
        }
    }
    fn hit(&self, pos: Location) -> Option<String> {
        let local = pos - self.origin;
        self.panel.hit(local.x, local.y)
    }
    fn begin(&mut self, id: Contact, key: String, pos: Location, now: Instant) {
        if modifier(&key).is_none() {
            for p in self.held.values_mut().flatten() {
                if modifier(&p.key).is_some() {
                    p.used = true;
                }
            }
        }
        self.held.insert(
            id,
            Some(Press {
                key,
                start: pos,
                last: pos,
                next: now + Duration::from_millis(420),
                used: false,
                choosing: false,
                mods: self.panel.mods,
            }),
        );
        self.refresh_mods();
    }
}
impl App {
    pub(in crate::compositor) fn keyboard_down(
        &mut self,
        device: &str,
        slot: TouchSlot,
        at: Point<f64, Logical>,
    ) -> bool {
        let pos: Location = at.to_i32_floor();
        let k = &self.soft;
        let local = pos - k.origin;
        if !self.keyboard_ready()
            || local.x < 0
            || local.y < 0
            || local.x >= k.panel.width
            || local.y >= k.panel.height
        {
            if !device.is_empty() {
                self.soft.touched = match self.hit_test(at) {
                    Some(crate::compositor::HitTarget::Client { surface, .. }) => {
                        Some((Instant::now(), pos, surface))
                    }
                    _ => None,
                };
            }
            return false;
        }
        if !k.panel.choices.is_empty() {
            self.soft.held.insert((device.into(), slot), None);
            return true;
        }
        let key = k.hit(pos).unwrap_or_default();
        self.soft.panel.hover = None;
        self.soft
            .begin((device.into(), slot), key, pos, Instant::now());
        true
    }
    pub(in crate::compositor) fn keyboard_motion(
        &mut self,
        device: &str,
        slot: TouchSlot,
        at: Point<f64, Logical>,
    ) -> bool {
        let id = (device.into(), slot);
        if self.soft.held.contains_key(&id) && !self.keyboard_ready() {
            self.soft.cancel();
            return true;
        }
        let choosing = self
            .soft
            .held
            .get(&id)
            .is_some_and(|press| press.as_ref().is_some_and(|p| p.choosing));
        if self.soft.visible
            && (choosing || (device.is_empty() && !self.soft.held.contains_key(&id)))
        {
            let hovered = self.soft.hit(at.to_i32_floor());
            if hovered != self.soft.panel.hover {
                if choosing {
                    let choice = hovered
                        .as_deref()
                        .filter(|key| self.soft.panel.choices.contains(*key));
                    self.edit(ime::Edit::Preedit(choice.unwrap_or("")));
                }
                self.soft.panel.hover = hovered;
                self.soft.dirty = true;
            }
        }
        let Some(entry) = self.soft.held.get_mut(&id) else {
            return false;
        };
        let Some(p) = entry else { return true };
        let pos: Location = at.to_i32_floor();
        if p.key == "Space" && self.soft.panel.page != Page::Emoji {
            let steps = ((pos.x - p.last.x) / 18).clamp(-12, 12);
            if steps != 0 {
                p.used = true;
                p.last = pos;
                for _ in 0..steps.abs() {
                    self.stroke(if steps < 0 { 105 } else { 106 }, 0);
                }
            }
        } else {
            p.last = pos;
        }
        true
    }
    pub(in crate::compositor) fn keyboard_up(&mut self, device: &str, slot: TouchSlot) -> bool {
        let Some(entry) = self.soft.held.remove(&(device.into(), slot)) else {
            return false;
        };
        let Some(p) = entry else { return true };
        if !self.keyboard_ready() {
            self.soft.cancel();
            return true;
        }
        let delta = p.last - p.start;
        let local = p.start - self.soft.origin;
        if !self.soft.panel.menu
            && local.y >= 9
            && local.y < 49
            && delta.x.abs() >= 32
            && delta.x.abs() > delta.y.abs()
            && !matches!(
                p.key.as_str(),
                "Layout" | "Hide" | "Emoji" | "West" | "East"
            )
        {
            let panel = &mut self.soft.panel;
            if p.key != "Dots" && matches!(panel.page, Page::Edit | Page::Navigation) {
                let count = panel.strip_count();
                let end = 14 - count;
                let current = panel.strip.min(end);
                let next = if delta.x < 0 {
                    (current + count).min(end)
                } else {
                    current.saturating_sub(count)
                };
                if next != current {
                    panel.strip = next;
                    self.soft.cancel();
                    return true;
                }
            }
            let page = match (self.soft.panel.page, delta.x < 0) {
                (Page::Media, true) | (Page::Letters | Page::Edit | Page::Emoji, false) => "Fn",
                (Page::Navigation, false) | (Page::Letters | Page::Edit | Page::Emoji, true) => {
                    "Media"
                }
                _ => "Done",
            };
            self.key_action(page, 0);
        } else if let Some(bit) = modifier(&p.key) {
            if !p.used
                && self
                    .soft
                    .hit(p.last)
                    .is_some_and(|name| name.eq_ignore_ascii_case(&p.key))
            {
                self.soft.sticky ^= bit;
            }
        } else if matches!(
            p.key.as_str(),
            "Move" | "Resize" | "East" | "West" | "North" | "South"
        ) {
            let origin = self.soft.origin;
            let panel = &self.soft.panel;
            if let Some(o) = self
                .capture_outputs()
                .iter()
                .find(|o| Some(&o.name) == self.soft.output.as_ref())
            {
                self.soft.floating = [
                    origin.x - o.logical_x,
                    origin.y - o.logical_y,
                    panel.width,
                    panel.height,
                ];
                let [x, y, w, h] = &mut self.soft.floating;
                match p.key.as_str() {
                    "Move" => {
                        *x += delta.x;
                        *y += delta.y;
                    }
                    "North" => {
                        let d = delta.y.max(-*y).min((*h - 300).max(0));
                        *y += d;
                        *h -= d;
                    }
                    "West" => {
                        let d = delta.x.max(-*x).min((*w - 320).max(0));
                        *x += d;
                        *w -= d;
                    }
                    "South" => *h += delta.y,
                    "East" => *w += delta.x,
                    _ => {
                        *w += delta.x;
                        *h += delta.y;
                    }
                }
            }
        } else if p.choosing {
            if let Some(choice) = self.soft.hit(p.last)
                && self.soft.panel.choices.contains(&choice)
            {
                self.commit_string(&choice);
            } else {
                self.soft.cancel_preedit();
            }
            self.soft.panel.hover = None;
            self.soft.panel.choices.clear();
            self.soft.dirty = true;
            self.soft.sticky = 0;
        } else if !p.used
            && self
                .soft
                .hit(p.last)
                .is_some_and(|name| name.eq_ignore_ascii_case(&p.key))
        {
            self.key_action(&p.key, p.mods);
        }
        self.soft.refresh_mods();
        true
    }
    pub(super) fn repeat_keyboard(&mut self, now: Instant) {
        let mut actions = Vec::new();
        let mut preview = None;
        for p in self.soft.held.values_mut().flatten() {
            if now < p.next {
                continue;
            }
            p.next = now + Duration::from_millis(85);
            if matches!(p.key.as_str(), "Back" | "Vol+" | "Vol−" | "Bright" | "Dim") {
                let at = p.last - self.soft.origin;
                if self.soft.panel.hit(at.x, at.y).as_ref() == Some(&p.key) {
                    actions.push((p.key.clone(), p.mods));
                    p.used = true;
                }
            } else if !p.used
                && p.mods & 7 == 0
                && self.soft.panel.choices.is_empty()
                && self.soft.panel.page != Page::Emoji
            {
                let base = if p.mods & 8 != 0 {
                    p.key.to_uppercase()
                } else {
                    p.key.clone()
                };
                self.soft.panel.choices = alternatives(&base);
                p.choosing = !self.soft.panel.choices.is_empty();
                if p.choosing {
                    preview = Some(base);
                    self.soft.dirty = true;
                }
            }
        }
        if let Some(text) = preview {
            self.edit(ime::Edit::Preedit(&text));
        }
        for (key, mods) in actions {
            self.key_action(&key, mods);
        }
    }
}
