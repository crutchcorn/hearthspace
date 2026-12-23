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
            Event::Done { .. } => state.text.commits.extend(state.text.pending.take()),
            _ => {}
        }
    }
}
