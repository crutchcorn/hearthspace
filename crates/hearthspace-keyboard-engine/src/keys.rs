use super::*;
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
impl Controller {
    pub(super) fn key_action(&mut self, key: &str, mods: u8) {
        if self.panel.emoji.is_some() {
            match key {
                "Done" => self.actions.push(Action::CloseEmoji),
                "Prev" => self.emoji_key(EmojiKey::Page(-1)),
                "Next" => self.emoji_key(EmojiKey::Page(1)),
                "Clear" => self.emoji_key(EmojiKey::Clear),
                _ => self.pick_emoji(key),
            }
            return;
        }
        let k = &mut *self;
        let panel = &mut k.panel;
        if key == "History" || panel.history.is_some() {
            let action = match key {
                "History" => HistoryAction::Toggle,
                "Done" => HistoryAction::Close,
                "Clear all" => HistoryAction::Clear,
                "Prev" => HistoryAction::Move(-(HISTORY_ROWS as i32)),
                "Next" => HistoryAction::Move(HISTORY_ROWS as i32),
                _ => {
                    let Some(id) = key.strip_prefix("Clip:").and_then(|s| s.parse().ok()) else {
                        return;
                    };
                    HistoryAction::Choose(id)
                }
            };
            k.actions.push(Action::History(action));
            return;
        }
        if let Some(word) = key.strip_prefix("Suggest:") {
            if mods & 7 == 0 {
                k.actions.push(Action::Suggest(word.into()));
            }
            return;
        }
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
            k.actions.push(Action::Layout(mode));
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
                self.actions.push(Action::Hide);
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
                k.actions.push(Action::Media(key.into()));
                return;
            }
            "Vol+" | "Vol−" | "Mute" | "Bright" | "Dim" => {
                k.actions.push(Action::Device(key.into()));
                return;
            }
            _ => {}
        }
        if key.is_empty() {
            return;
        }
        k.sticky = 0;
        let clean = match (key, mods) {
            ("Copy", 2 | 3) | ("c", 3) if panel.page != Page::Emoji => Some(CleanClipboard::Copy),
            ("Paste", 2 | 3) | ("v", 3) if panel.page != Page::Emoji => Some(CleanClipboard::Paste),
            _ => None,
        };
        if let Some(action) = clean {
            self.actions.push(Action::Clean(action));
            return;
        }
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
                // Explicit opt-in only. Ctrl+Shift+U is a GTK convention and
                // may invoke an unrelated shortcut in other applications.
                _ if !key.is_ascii() && mods == CTRL_SHIFT => {
                    for scalar in key.chars() {
                        self.stroke(code("u").unwrap(), CTRL_SHIFT);
                        for digit in format!("{:x}", scalar as u32).chars() {
                            self.stroke(code(&digit.to_string()).unwrap(), 0);
                        }
                        self.stroke(code("Space").unwrap(), 0);
                    }
                }
                _ if !key.is_ascii() => self.commit_string(key),
                _ => {}
            }
            return;
        }
        if let Some(c) = code(key) {
            if key == "Back" && mods == 0 {
                self.actions.push(Action::Back);
                return;
            }
            if mods & 7 == 0 && (key == "Space" || key.len() == 1) {
                let text = if key == "Space" {
                    " ".into()
                } else if mods & 8 != 0 {
                    key.to_ascii_uppercase()
                } else {
                    key.to_owned()
                };
                self.actions.push(Action::Printable(text, c, mods));
                return;
            }
            self.stroke(c, mods)
        } else if key.chars().count() == 1 {
            self.commit_string(key)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(c: &mut Controller, key: &str) -> Vec<Action> {
        let cell = c.panel.cells().into_iter().find(|k| k.key == key).unwrap();
        let point = [(cell.x + cell.w / 2.) as i32, (cell.y + cell.h / 2.) as i32];
        c.process(Input::Down("touch".into(), 0, point));
        c.process(Input::Up("touch".into(), 0))
    }

    #[test]
    fn clean_shortcuts_consume_sticky_modifiers_once() {
        let mut c = Controller::default();
        c.panel.width = 1280;
        c.panel.height = 344;
        for (key, operation) in [("c", CleanClipboard::Copy), ("v", CleanClipboard::Paste)] {
            tap(&mut c, "Ctrl");
            tap(&mut c, "Alt");
            assert!(
                matches!(tap(&mut c, key).as_slice(), [Action::Clean(actual)] if *actual == operation)
            );
        }
        tap(&mut c, "Alt");
        assert!(matches!(
            tap(&mut c, "Paste").as_slice(),
            [Action::Clean(CleanClipboard::Paste)]
        ));
        assert!(matches!(
            tap(&mut c, "Paste").as_slice(),
            [Action::Stroke(47, 1)]
        ));
        tap(&mut c, "Edit");
        tap(&mut c, "Alt");
        assert!(matches!(
            tap(&mut c, "Copy").as_slice(),
            [Action::Clean(CleanClipboard::Copy)]
        ));
        assert!(matches!(
            tap(&mut c, "Copy").as_slice(),
            [Action::Stroke(46, 1)]
        ));
    }

    #[test]
    fn gtk_unicode_is_explicit_one_shot_and_cancelable() {
        let mut c = Controller::default();
        c.panel.width = 1280;
        c.panel.height = 344;
        tap(&mut c, "Emoji");
        for key in ["Ctrl", "Shift"] {
            tap(&mut c, key);
        }
        assert!(matches!(
            &tap(&mut c, "😀")[..],
            [
                Action::Stroke(22, CTRL_SHIFT),
                Action::Stroke(2, 0),
                Action::Stroke(33, 0),
                Action::Stroke(7, 0),
                Action::Stroke(11, 0),
                Action::Stroke(11, 0),
                Action::Stroke(57, 0)
            ]
        ));
        assert!(matches!(&tap(&mut c,"😀")[..],[Action::Text(s)] if s=="😀"));
        for key in ["Ctrl", "Shift"] {
            tap(&mut c, key);
        }
        c.process(Input::Cancel);
        assert!(matches!(&tap(&mut c,"😀")[..],[Action::Text(s)] if s=="😀"));
    }
}
