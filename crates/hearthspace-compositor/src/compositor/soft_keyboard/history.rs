use super::*;
use hearthspace_keyboard_engine::{HISTORY_ROWS, HistoryAction, HistoryPage};

pub(super) struct Picker {
    pub(super) temporary: bool,
    index: usize,
    dirty: bool,
}

impl App {
    pub(in crate::compositor) fn history_open(&self) -> bool {
        self.soft.picker.is_some()
    }

    pub(super) fn close_history(&mut self) {
        if let Some(picker) = self.soft.picker.take() {
            if picker.temporary {
                self.toggle_keyboard();
            } else {
                self.soft.cancel_touches();
                self.soft.pending.push(Input::History(None));
            }
        }
    }

    pub(in crate::compositor) fn history_action(&mut self, action: HistoryAction) {
        if self.session_locked() {
            return;
        }
        if action == HistoryAction::Toggle && !self.history_open() {
            self.close_emoji();
            let temporary = !self.soft.visible;
            if temporary {
                self.toggle_keyboard();
            }
            if self.soft.visible {
                self.soft.picker = Some(Picker {
                    temporary,
                    index: 0,
                    dirty: true,
                });
            }
            return;
        }
        let Some(picker) = &mut self.soft.picker else {
            return;
        };
        let entries = self.history.entries();
        match action {
            HistoryAction::Toggle | HistoryAction::Close => self.close_history(),
            HistoryAction::Clear => {
                self.history.clear();
                picker.index = 0;
            }
            HistoryAction::Move(delta) => {
                let next = if delta.unsigned_abs() as usize == HISTORY_ROWS {
                    let page = picker.index / HISTORY_ROWS;
                    let last = entries.len().saturating_sub(1) / HISTORY_ROWS;
                    page.saturating_add_signed(delta.signum() as isize)
                        .min(last)
                        * HISTORY_ROWS
                } else {
                    picker
                        .index
                        .saturating_add_signed(delta as isize)
                        .min(entries.len().saturating_sub(1))
                };
                picker.index = next;
                picker.dirty = true;
            }
            HistoryAction::Accept | HistoryAction::Choose(_) => {
                if self.history.changed || picker.dirty {
                    return;
                }
                let index = if let HistoryAction::Choose(id) = action {
                    let Some(row) = entries.iter().position(|e| e.0 == id) else {
                        return;
                    };
                    if row / HISTORY_ROWS != picker.index / HISTORY_ROWS {
                        return;
                    }
                    row
                } else {
                    picker.index
                };
                let Some((_, text)) = entries.get(index) else {
                    return;
                };
                let buffer = text.clone();
                let Some(text) = buffer.text() else { return };
                let mods = self.keyboard.modifier_state();
                if mods.logo || mods.alt || mods.ctrl || mods.shift {
                    return;
                }
                self.close_history();
                if self.copy_clipboard_text(text).is_ok() && self.keyboard.current_focus().is_some()
                {
                    self.stroke(47, 1);
                }
            }
        }
    }

    pub(super) fn sync_history(&mut self) {
        let Some(picker) = &mut self.soft.picker else {
            return;
        };
        if !picker.dirty && !self.history.changed {
            return;
        }
        picker.dirty = false;
        self.history.changed = false;
        let entries = self.history.entries();
        picker.index = picker.index.min(entries.len().saturating_sub(1));
        let start = picker.index / HISTORY_ROWS * HISTORY_ROWS;
        let rows = entries
            .iter()
            .skip(start)
            .take(HISTORY_ROWS)
            .map(|(id, text)| {
                let mut chars = text
                    .text()
                    .unwrap_or_default()
                    .chars()
                    .map(|c| if c.is_control() { ' ' } else { c });
                let mut preview: String = chars.by_ref().take(64).collect();
                if chars.next().is_some() {
                    preview.push('…')
                }
                if preview.trim().is_empty() {
                    preview = "(whitespace)".into()
                }
                (*id, preview)
            })
            .collect();
        let page = HistoryPage {
            rows,
            selected: picker.index,
            total: entries.len(),
        };
        self.soft.cancel_touches();
        self.soft.pending.push(Input::History(Some(page)));
    }
}
