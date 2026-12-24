use super::*;
use crate::compositor::shell_integration::device_control::DeviceControl;

fn code(key: &str) -> Option<u32> {
    for (base, row) in [
        (2, "1234567890-="),
        (16, "qwertyuiop[]"),
        (30, "asdfghjkl;'"),
        (44, "zxcvbnm,./"),
    ] {
        if key.len() == 1
            && let Some(i) = row.find(&key.to_ascii_lowercase())
        {
            return Some(base + i as u32);
        }
    }
    Some(match key {
        "Esc" => 1,
        "Back" => 14,
        "Tab" => 15,
        "Enter" => 28,
        "Space" => 57,
        "Home" => 102,
        "↑" => 103,
        "PgUp" => 104,
        "←" => 105,
        "→" => 106,
        "End" => 107,
        "↓" => 108,
        "PgDn" => 109,
        "Ins" => 110,
        "Del" => 111,
        _ => match key.strip_prefix('F')?.parse::<u32>().ok()? {
            n @ 1..=10 => 58 + n,
            11 => 87,
            12 => 88,
            _ => return None,
        },
    })
}
impl App {
    pub(super) fn stroke(&mut self, key: u32, mods: u8) {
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
    pub(super) fn commit_string(&mut self, value: &str) {
        if !self.edit(ime::Edit::Commit(value)) {
            let symbols = value.chars().map(Keysym::from_char).collect::<Vec<_>>();
            self.keyboard.clone().inject_text_keysyms(self, &symbols);
        }
    }
    pub(super) fn key_action(&mut self, key: &str, mods: u8) {
        let k = &mut self.soft;
        let panel = &mut k.panel;
        let layer = match key {
            "123" => Some(Layer::Numbers),
            "#+=" => Some(Layer::Symbols),
            "ABC" => Some(Layer::Letters),
            _ => None,
        };
        if let Some(layer) = layer {
            panel.layer = layer;
            k.cancel();
            return;
        }
        if matches!(key, "Layout" | "Dismiss" | "Hand") {
            panel.menu = key == "Layout";
            if key == "Hand" {
                panel.left = !panel.left;
            }
            k.cancel();
            return;
        }
        let page = match key {
            "Done" => Some(Page::Letters),
            "Edit" => Some(Page::Edit),
            "Fn" => Some(Page::Navigation),
            "Emoji" => Some(if panel.page == Page::Emoji {
                Page::Letters
            } else {
                Page::Emoji
            }),
            "Media" => Some(Page::Media),
            _ => None,
        };
        if let Some(page) = page {
            if page != Page::Media {
                k.media = Default::default();
                panel.media = [false; 3];
                panel.title.clear();
                panel.playing = false;
            }
            panel.page = page;
            panel.strip = 0;
            panel.search.clear();
            panel.offset = 0;
            k.cancel();
            return;
        }
        let mode = match key {
            "One-handed" => Some(Mode::OneHanded),
            "Dock" => Some(Mode::Dock),
            "Split" => Some(Mode::Split),
            "Float" => Some(Mode::Float),
            _ => None,
        };
        if let Some(mode) = mode {
            panel.menu = false;
            panel.mode = mode;
            panel.strip = 0;
            k.cancel();
            return;
        }
        match key {
            "Track" => return,
            "Dots" => {
                let page = match panel.page {
                    Page::Media => "Fn",
                    Page::Navigation => "Done",
                    _ => "Media",
                };
                self.key_action(page, 0);
                return;
            }
            "Hide" => {
                self.toggle_keyboard();
                return;
            }
            "Gap+" | "Gap−" => {
                panel.menu = false;
                panel.gap = if key == "Gap+" {
                    (panel.gap + 1).min(6)
                } else {
                    panel.gap.saturating_sub(1).max(1)
                };
                k.cancel();
                return;
            }
            "Previous" | "Play/Pause" | "Skip" => {
                use media::Transport;
                k.media.play(match key {
                    "Previous" => Transport::Previous,
                    "Skip" => Transport::Next,
                    _ => Transport::PlayPause,
                });
                return;
            }
            _ => {}
        }
        let control = match key {
            "Vol+" => Some(DeviceControl::VolumeUp),
            "Vol−" => Some(DeviceControl::VolumeDown),
            "Mute" => Some(DeviceControl::VolumeMute),
            "Dim" => Some(DeviceControl::BrightnessDown),
            "Bright" => Some(DeviceControl::BrightnessUp),
            _ => None,
        };
        if let Some(c) = control {
            let _ = self.send_device_control(c);
            return;
        }
        if key.is_empty() {
            return;
        }
        k.sticky = 0;
        if let Some(shortcut) = match key {
            "Cut" => Some(45),
            "Copy" => Some(46),
            "Paste" => Some(47),
            "Select" => Some(30),
            _ => None,
        } {
            self.stroke(shortcut, 1);
            return;
        }
        if panel.page == Page::Emoji {
            k.dirty = true;
            match key {
                "Group" => {
                    panel.category = (panel.category + 1) % Panel::groups();
                    panel.offset = 0;
                }
                "Prev" => panel.offset = panel.offset.saturating_sub(panel.emoji_count()),
                "Next" => panel.offset = (panel.offset + panel.emoji_count()).min(5000),
                "Back" => {
                    panel.search.pop();
                    panel.offset = 0;
                }
                "Clear" => {
                    panel.search.clear();
                    panel.offset = 0;
                }
                _ if (key.len() == 1 || key == "Space") && panel.search.len() < 36 => {
                    panel
                        .search
                        .push_str(if key == "Space" { " " } else { key });
                    panel.offset = 0;
                }
                _ if !key.is_ascii() => self.commit_string(key),
                _ => {}
            }
            return;
        }
        if let Some(c) = code(key) {
            // Respect modifiers held on a physical keyboard, including when
            // the soft keyboard itself has no modifier contact.
            let hardware = self.keyboard.modifier_state();
            let plain = mods & 7 == 0
                && !hardware.ctrl
                && !hardware.alt
                && !hardware.logo
                && !hardware.shift
                && !hardware.caps_lock
                && !hardware.iso_level3_shift
                && !hardware.iso_level5_shift;
            if plain && key == "Back" && mods == 0 && self.edit(ime::Edit::Back) {
                return;
            }
            if plain && (key == "Space" || key.len() == 1) {
                let text = if key == "Space" {
                    " ".to_owned()
                } else if mods & 8 != 0 {
                    key.to_ascii_uppercase()
                } else {
                    key.to_owned()
                };
                if self.edit(ime::Edit::Commit(&text)) {
                    return;
                }
            }
            self.stroke(c, mods)
        } else if key.chars().count() == 1 {
            self.commit_string(key)
        }
    }
}
