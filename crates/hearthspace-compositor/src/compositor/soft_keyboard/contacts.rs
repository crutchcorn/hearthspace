use super::*;
use crate::compositor::shell_integration::device_control::DeviceControl;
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
        self.soft.held.insert((device.into(), slot), true);
        self.dispatch_contact(Input::Down(
            device.into(),
            i32::from(slot),
            [local.x, local.y],
        ));
        true
    }
    pub(in crate::compositor) fn keyboard_motion(
        &mut self,
        device: &str,
        slot: TouchSlot,
        at: Point<f64, Logical>,
    ) -> bool {
        let held = self.soft.held.get(&(device.into(), slot)).copied();
        if held == Some(true) && !self.keyboard_ready() {
            self.soft.cancel();
            return true;
        }
        if held == Some(true) || (held.is_none() && device.is_empty() && self.keyboard_ready()) {
            let pos = at.to_i32_floor::<i32>() - self.soft.origin;
            self.dispatch_contact(Input::Motion(
                device.into(),
                i32::from(slot),
                [pos.x, pos.y],
            ));
        }
        held.is_some()
    }
    pub(in crate::compositor) fn keyboard_up(&mut self, device: &str, slot: TouchSlot) -> bool {
        let Some(live) = self.soft.held.remove(&(device.into(), slot)) else {
            return false;
        };
        if live && self.keyboard_ready() {
            self.dispatch_contact(Input::Up(device.into(), i32::from(slot)));
        } else if live {
            self.soft.cancel();
        }
        true
    }
    fn dispatch_contact(&mut self, input: Input) {
        self.soft.pending.push(input);
        self.flush_keyboard_inputs();
    }
    pub(super) fn keyboard_action(&mut self, action: Action) {
        if !self.keyboard_ready() || self.session_locked() {
            return;
        }
        match action {
            Action::CloseEmoji => self.close_emoji(),
            Action::Clean(operation) => self.request_clean_clipboard(operation),
            Action::History(action) => self.history_action(action),
            Action::Hide => self.toggle_keyboard(),
            Action::Layout(mode) => {
                self.soft.panel.mode = mode;
                self.soft.dirty = true;
                self.soft.cancel_touches();
            }
            Action::Stroke(code, mods) if code <= 127 && mods <= 15 => self.stroke(code, mods),
            Action::Text(value) => {
                let symbols = value.chars().map(Keysym::from_char).collect::<Vec<_>>();
                self.inject_symbols(&symbols);
            }
            Action::Device(key) => {
                let control = match key.as_str() {
                    "Vol+" => DeviceControl::VolumeUp,
                    "Vol−" => DeviceControl::VolumeDown,
                    "Mute" => DeviceControl::VolumeMute,
                    "Bright" => DeviceControl::BrightnessUp,
                    "Dim" => DeviceControl::BrightnessDown,
                    _ => return,
                };
                let _ = self.send_device_control(control);
            }
            Action::Adjust(key, [x, y]) => {
                let delta = Location::from((x, y));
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
                    match key.as_str() {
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
            }
            _ => {}
        }
    }
    pub(in crate::compositor) fn stroke(&mut self, key: u32, mods: u8) {
        let source = self.soft.source;
        let mut codes = vec![];
        for (i, c) in [29, 56, 125, 42].into_iter().enumerate() {
            if mods & (1 << i) != 0 {
                codes.push(c)
            }
        }
        codes.push(key);
        for (state, iter) in [
            (KeyState::Pressed, codes.clone()),
            (KeyState::Released, codes.into_iter().rev().collect()),
        ] {
            for c in iter {
                self.handle_keyboard_input_from_source(
                    source,
                    (c + 8).into(),
                    state,
                    InputTime::now(),
                );
            }
        }
    }
}
