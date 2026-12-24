use super::*;
fn modifier(key: &str) -> Option<u8> {
    MODS.iter().position(|m| *m == key).map(|i| 1 << i)
}
impl Keyboard {
    pub(super) fn refresh_mods(&mut self) {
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
        let key = if k.panel.mode == Mode::Float
            && (local.x >= k.panel.width - 8 || local.y >= k.panel.height - 8)
        {
            "Resize".to_owned()
        } else {
            k.hit(pos).unwrap_or_default()
        };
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
        if let Some(bit) = modifier(&p.key) {
            if !p.used
                && self
                    .soft
                    .hit(p.last)
                    .is_some_and(|name| name.eq_ignore_ascii_case(&p.key))
            {
                self.soft.sticky ^= bit;
            }
        } else if matches!(p.key.as_str(), "Move" | "Resize") {
            let i = if p.key == "Move" { 0 } else { 2 };
            let delta = p.last - p.start;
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
                self.soft.floating[i] += delta.x;
                self.soft.floating[i + 1] += delta.y;
            }
        } else if p.choosing {
            if let Some(choice) = self.soft.hit(p.last)
                && self.soft.panel.choices.contains(&choice)
            {
                self.commit_string(&choice);
            }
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
                && self.soft.panel.choices.is_empty()
                && self.soft.panel.page != Page::Emoji
            {
                self.soft.panel.choices = alternatives(&p.key);
                p.choosing = !self.soft.panel.choices.is_empty();
                self.soft.dirty |= p.choosing;
            }
        }
        for (key, mods) in actions {
            self.key_action(&key, mods);
        }
    }
}
