//! Opt in to text-input-v3 from the focused fixture surface.
use super::*;
use wayland_protocols::wp::text_input::zv3::client::{
    zwp_text_input_manager_v3::ZwpTextInputManagerV3,
    zwp_text_input_v3::{Event, ZwpTextInputV3},
};
#[derive(Default)]
pub(super) struct Text {
    pub(super) manager: Option<ZwpTextInputManagerV3>,
    input: Option<ZwpTextInputV3>,
    pending: Option<String>,
    pending_preview: Option<String>,
    preview: Option<String>,
    deleted: Vec<(u32, u32)>,
    serial: Option<u32>,
    commits: Vec<String>,
}
impl MapClient {
    pub(in super::super) fn editing(&mut self, enabled: bool) {
        if self.state.text.input.is_none() {
            self.state.text.input = Some(self.state.text.manager.as_ref().unwrap().get_text_input(
                self.state.dnd.seat.as_ref().unwrap(),
                &self.queue.handle(),
                (),
            ));
            self.sync();
        }
        let input = self.state.text.input.as_ref().unwrap();
        if enabled {
            input.enable()
        } else {
            input.disable()
        }
        input.commit();
        self.sync();
    }
    pub(in super::super) fn context(&mut self, private: bool) {
        self.typing_context("ae\u{301}", private);
    }
    pub(in super::super) fn reactivate_with_context(&mut self, text: &str) {
        self.state.text.input.as_ref().unwrap().enable();
        self.typing_context(text, false);
    }
    pub(in super::super) fn typing_context(&mut self, text: &str, private: bool) {
        self.set_editor(text, private, false);
    }
    pub(in super::super) fn set_editor(&mut self, text: &str, private: bool, password: bool) {
        use wayland_protocols::wp::text_input::zv3::client::zwp_text_input_v3::{
            ContentHint, ContentPurpose,
        };
        let input = self.state.text.input.as_ref().unwrap();
        let n = text.len() as i32;
        input.set_surrounding_text(text.into(), n, n);
        input.set_content_type(
            if private {
                ContentHint::SensitiveData
            } else {
                ContentHint::Completion | ContentHint::Spellcheck
            },
            if password {
                ContentPurpose::Password
            } else {
                ContentPurpose::Normal
            },
        );
        input.commit();
        self.sync();
    }
    pub(in super::super) fn preview(&mut self) -> Option<&str> {
        self.sync();
        self.state.text.preview.as_deref()
    }
    pub(in super::super) fn deletions(&mut self) -> (&[(u32, u32)], Option<u32>) {
        self.sync();
        (&self.state.text.deleted, self.state.text.serial)
    }
    pub(in super::super) fn commits(&mut self) -> &[String] {
        self.sync();
        &self.state.text.commits
    }
}
delegate_noop!(State:ignore ZwpTextInputManagerV3);
impl Dispatch<ZwpTextInputV3, ()> for State {
    fn event(
        state: &mut State,
        _: &ZwpTextInputV3,
        event: Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            Event::CommitString { text } => state.text.pending = text,
            Event::PreeditString {
                text,
                cursor_begin,
                cursor_end,
            } => {
                assert_eq!(cursor_begin, cursor_end);
                assert_eq!(
                    cursor_end as usize,
                    text.as_deref().unwrap_or_default().len()
                );
                state.text.pending_preview = text;
            }
            Event::DeleteSurroundingText {
                before_length,
                after_length,
            } => state.text.deleted.push((before_length, after_length)),
            Event::Done { serial } => {
                state.text.serial = Some(serial);
                state.text.preview = state.text.pending_preview.take();
                state.text.commits.extend(state.text.pending.take());
            }
            _ => {}
        }
    }
}
