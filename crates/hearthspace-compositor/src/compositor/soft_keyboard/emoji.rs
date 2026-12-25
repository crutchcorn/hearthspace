//! Capture picker keys only while the original editor retains focus.
use super::*;
use hearthspace_keyboard_engine::EmojiKey;
use smithay::input::keyboard::{ModifiersState, keysyms};

pub(super) struct Session {
    pub(super) temporary: bool,
    pending: Vec<EmojiKey>,
}

impl App {
    pub(in crate::compositor) fn emoji_shortcut(
        &self,
        mods: &ModifiersState,
        symbol: u32,
        character: impl FnOnce() -> Option<char>,
    ) -> Option<EmojiKey> {
        if self.soft.emoji.is_none() || mods.logo || mods.ctrl || mods.alt {
            return None;
        }
        Some(match symbol {
            keysyms::KEY_Escape => EmojiKey::Close,
            keysyms::KEY_Return | keysyms::KEY_KP_Enter => EmojiKey::Accept,
            keysyms::KEY_BackSpace => EmojiKey::Backspace,
            keysyms::KEY_Left => EmojiKey::Horizontal(-1),
            keysyms::KEY_Right => EmojiKey::Horizontal(1),
            keysyms::KEY_Up => EmojiKey::Vertical(-1),
            keysyms::KEY_Down => EmojiKey::Vertical(1),
            keysyms::KEY_Page_Up => EmojiKey::Page(-1),
            keysyms::KEY_Page_Down => EmojiKey::Page(1),
            _ => EmojiKey::Type(character().filter(|c| !c.is_control())?),
        })
    }
    pub(super) fn close_emoji(&mut self) {
        if let Some(session) = self.soft.emoji.take() {
            if session.temporary {
                self.toggle_keyboard();
            } else {
                self.soft.cancel_touches();
                self.soft.pending.push(Input::Emoji(EmojiKey::Close));
            }
        }
    }
    pub(in crate::compositor) fn emoji_action(&mut self, key: EmojiKey) {
        if self.session_locked() {
            return;
        }
        match key {
            EmojiKey::Open if self.soft.emoji.is_none() => {
                self.close_history();
                let temporary = !self.soft.visible;
                if temporary {
                    self.toggle_keyboard();
                }
                if self.soft.visible {
                    self.soft.cancel_touches();
                    self.soft.emoji = Some(Session {
                        temporary,
                        pending: vec![EmojiKey::Open],
                    });
                }
            }
            EmojiKey::Open | EmojiKey::Close => self.close_emoji(),
            _ => {
                if let Some(session) = &mut self.soft.emoji
                    && session.pending.len() < 64
                {
                    session.pending.push(key);
                }
            }
        }
    }
    pub(super) fn sync_emoji(&mut self) {
        if self.soft.emoji.is_none() {
            return;
        }
        let ready = self.keyboard_ready();
        let session = self.soft.emoji.as_mut().unwrap();
        // Search may start before the surface maps. Wait for the same
        // readiness gate as touch before asking the client to commit text.
        let count = if ready {
            session.pending.len()
        } else {
            session
                .pending
                .iter()
                .take_while(|k| **k != EmojiKey::Accept)
                .count()
        };
        self.soft
            .pending
            .extend(session.pending.drain(..count).map(Input::Emoji));
    }
}
