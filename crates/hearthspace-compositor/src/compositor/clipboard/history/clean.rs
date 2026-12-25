//! Wait for a fresh copy or read the current owner directly. A history
//! entry is never proof of what is on the clipboard now.
use super::super::SelectionData;
use super::{App, Duration, History, Instant, Transfer};
use hearthspace_keyboard_engine::CleanClipboard;
use smithay::wayland::{
    selection::data_device::current_data_device_selection_userdata, text_input::TextInputSeat,
};
use wayland_server::protocol::wl_surface::WlSurface;

pub(super) struct Job {
    operation: CleanClipboard,
    target: WlSurface,
    deadline: Instant,
    phase: Phase,
}
enum Phase {
    Release,
    AwaitCopy,
    Offered,
    Reading(Transfer),
}

impl History {
    pub(in crate::compositor) fn cancel_clean(&mut self) {
        self.clean = None;
    }
    pub(super) fn new_clean_offer(&mut self) {
        if let Some(job) = &mut self.clean
            && matches!(job.phase, Phase::AwaitCopy)
        {
            job.phase = Phase::Offered;
        } else {
            self.cancel_clean()
        }
    }
}

impl App {
    pub(in crate::compositor) fn request_clean_clipboard(&mut self, operation: CleanClipboard) {
        let Some(focus) = self.keyboard.current_focus() else {
            return;
        };
        if self.session_locked() || self.keyboard.is_grabbed() {
            return;
        }
        self.history.clean = Some(Job {
            operation,
            target: focus.surface().clone(),
            deadline: Instant::now() + Duration::from_secs(2),
            phase: Phase::Release,
        });
    }

    pub(super) fn drive_clean_clipboard(&mut self) {
        let Some(mut job) = self.history.clean.take() else {
            return;
        };
        if Instant::now() >= job.deadline
            || self.keyboard.is_grabbed()
            || !self
                .keyboard
                .current_focus()
                .is_some_and(|focus| focus.surface() == &job.target)
        {
            return;
        }
        match &mut job.phase {
            Phase::Release => {
                // Never synthesize Ctrl+C/V while the physical Alt key or
                // intercepted letter is still down.
                if self.keyboard.pressed_keys().is_empty() {
                    match job.operation {
                        CleanClipboard::Copy => {
                            self.stroke(46, 1);
                            job.phase = Phase::AwaitCopy;
                        }
                        CleanClipboard::Paste => {
                            let owned = current_data_device_selection_userdata(&self._seat)
                                .map(|value| value.clone());
                            if let Some(owned) = owned {
                                if let SelectionData::Text(bytes) = owned {
                                    self.finish_clean(job.operation, &job.target, &bytes)
                                }
                                return;
                            }
                            let Some(mime) = self.history.current_mime.clone() else {
                                return;
                            };
                            let Some(reader) = Transfer::request(self, mime, 0) else {
                                return;
                            };
                            job.phase = Phase::Reading(reader);
                        }
                    }
                }
            }
            Phase::AwaitCopy => {}
            Phase::Offered => {
                // Consume the offer instead of also storing the uncleaned
                // version in history.
                let Some(mime) = self.history.offered.take() else {
                    return;
                };
                let Some(reader) = Transfer::request(self, mime, 0) else {
                    return;
                };
                job.phase = Phase::Reading(reader);
            }
            Phase::Reading(reader) => match reader.poll() {
                Ok(true) => {
                    self.finish_clean(job.operation, &job.target, reader.bytes.bytes());
                    return;
                }
                Ok(false) => {}
                Err(_) => return,
            },
        }
        self.history.clean = Some(job);
    }

    fn finish_clean(
        &mut self,
        operation: CleanClipboard,
        target_surface: &WlSurface,
        bytes: &[u8],
    ) {
        let Ok(text) = std::str::from_utf8(bytes) else {
            return;
        };
        if text.is_empty() || text.contains('\0') {
            return;
        }
        let clean = hearthspace_common::clean_text::strip_tracking(text);
        if operation == CleanClipboard::Paste && clean.len() <= 4000 {
            let input = self._seat.text_input();
            let mut committed = false;
            input.with_active_text_input(|editor, target| {
                if target == target_surface {
                    editor.commit_string(Some(clean.clone()));
                    committed = true;
                }
            });
            if committed {
                input.done(false);
                return;
            }
        }
        if self.copy_clipboard_text(&clean).is_ok() && operation == CleanClipboard::Paste {
            self.stroke(47, 1);
        }
    }
}
