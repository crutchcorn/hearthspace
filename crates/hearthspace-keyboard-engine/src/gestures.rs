use super::*;
use std::time::{Duration, Instant};
fn modifier(key: &str) -> Option<u8> {
    MODS.iter().position(|m| *m == key).map(|i| 1 << i)
}
impl Controller {
    pub(super) fn refresh_mods(&mut self) {
        let pressed = self
            .held
            .values()
            .map(|p| p.key.clone())
            .collect::<Vec<_>>();
        if pressed != self.panel.pressed {
            self.panel.pressed = pressed;
            self.dirty = true;
        }
        let mods = self
            .held
            .values()
            .filter_map(|p| modifier(&p.key))
            .fold(self.sticky, |a, b| a | b);
        if mods != self.panel.mods {
            self.panel.mods = mods;
            self.dirty = true;
        }
    }
    fn hit(&self, pos: Location) -> Option<String> {
        self.panel.hit(pos.x, pos.y)
    }
    fn begin(
        &mut self,
        id: Contact,
        key: String,
        pos: Location,
        now: Instant,
        target: Option<char>,
    ) {
        if modifier(&key).is_none() {
            for p in self.held.values_mut() {
                if modifier(&p.key).is_some() {
                    p.used = true;
                }
            }
        }
        self.held.insert(
            id,
            Press {
                key,
                target,
                start: pos,
                last: pos,
                next: now + Duration::from_millis(420),
                used: false,
                choosing: false,
                mods: self.panel.mods,
            },
        );
        self.refresh_mods();
    }
}
impl Controller {
    pub(crate) fn down(&mut self, id: Contact, pos: Location, modified: bool) {
        if !self.panel.choices.is_empty() {
            return;
        }
        let key = self.hit(pos).unwrap_or_default();
        self.panel.hover = None;
        let target = if modified || id.0.is_empty() {
            None
        } else {
            self.touch_target(&key, pos)
        };
        self.start_trace(&id, &key, pos, modified);
        self.begin(id, key, pos, Instant::now(), target);
    }
    pub(crate) fn motion(&mut self, device: &str, slot: i32, at: Location) {
        let id = (device.to_owned(), slot);
        self.extend_trace(&id, at);
        let choosing = self.held.get(&id).is_some_and(|press| press.choosing);
        if choosing || (device.is_empty() && !self.held.contains_key(&id)) {
            let hovered = self.hit(at);
            if hovered != self.panel.hover {
                if choosing {
                    let choice = hovered
                        .as_deref()
                        .filter(|key| self.panel.choices.contains(*key));
                    self.actions
                        .push(Action::Preedit(choice.unwrap_or("").into()));
                }
                self.panel.hover = hovered;
                self.dirty = true;
            }
        }
        let Some(p) = self.held.get_mut(&id) else {
            return;
        };
        let pos: Location = at;
        if p.key == "Space" && self.panel.page != Page::Emoji {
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
    }
    pub(crate) fn up(&mut self, device: &str, slot: i32) {
        let id = (device.to_owned(), slot);
        let Some(p) = self.held.remove(&id) else {
            return;
        };
        if self.finish_trace(&id) {
            self.refresh_mods();
            return;
        }
        let delta = p.last - p.start;
        let local = p.start;
        if self.panel.history.is_none()
            && self.panel.emoji.is_none()
            && !self.panel.menu
            && local.y >= 9
            && local.y < 49
            && delta.x.abs() >= 32
            && delta.x.abs() > delta.y.abs()
            && !matches!(
                p.key.as_str(),
                "Layout" | "Hide" | "Emoji" | "West" | "East"
            )
        {
            let panel = &mut self.panel;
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
                    self.cancel();
                    return;
                }
            }
            let page = match (self.panel.page, delta.x < 0) {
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
                    .hit(p.last)
                    .is_some_and(|name| name.eq_ignore_ascii_case(&p.key))
            {
                self.sticky ^= bit;
            }
        } else if matches!(
            p.key.as_str(),
            "Move" | "Resize" | "East" | "West" | "North" | "South"
        ) {
            self.actions.push(Action::Adjust(p.key, delta.to_array()));
        } else if p.choosing {
            if let Some(choice) = self.hit(p.last)
                && self.panel.choices.contains(&choice)
            {
                self.commit_string(&choice);
            } else {
                self.cancel_preedit();
            }
            self.panel.hover = None;
            self.panel.choices.clear();
            self.dirty = true;
            self.sticky = 0;
        } else if !p.used
            && self
                .hit(p.last)
                .is_some_and(|name| name.eq_ignore_ascii_case(&p.key))
        {
            // Retain the physical key for long presses, drags and shortcuts.
            if let Some(target) = p.target
                && p.mods == 0
                && Instant::now() < p.next
                && (p.start == p.last || self.touch_target(&p.key, p.last) == Some(target))
            {
                self.key_action(&target.to_string(), 0);
            } else {
                self.key_action(&p.key, p.mods);
            }
        }
        self.refresh_mods();
    }
    pub(super) fn repeat_keyboard(&mut self, now: Instant) {
        // A held key stays a long press even when it has no accent menu.
        if self.panel.trail.is_empty() && self.held.values().any(|press| now >= press.next) {
            self.stop_trace();
        }
        let mut actions = Vec::new();
        let mut preview = None;
        for p in self.held.values_mut() {
            if now < p.next {
                continue;
            }
            p.target = None;
            p.next = now + Duration::from_millis(85);
            if matches!(p.key.as_str(), "Back" | "Vol+" | "Vol−" | "Bright" | "Dim") {
                let at = p.last;
                if self.panel.hit(at.x, at.y).as_ref() == Some(&p.key) {
                    actions.push((p.key.clone(), p.mods));
                    p.used = true;
                }
            } else if !p.used
                && p.mods & 7 == 0
                && self.panel.choices.is_empty()
                && self.panel.page != Page::Emoji
            {
                let base = if p.mods & 8 != 0 {
                    p.key.to_uppercase()
                } else {
                    p.key.clone()
                };
                self.panel.choices = alternatives(&base);
                p.choosing = !self.panel.choices.is_empty();
                if p.choosing {
                    preview = Some(base);
                    self.dirty = true;
                }
            }
        }
        if let Some(text) = preview {
            self.stop_trace();
            self.actions.push(Action::Preedit(text));
        }
        for (key, mods) in actions {
            self.key_action(&key, mods);
        }
    }
}
