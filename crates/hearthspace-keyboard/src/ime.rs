use hearthspace_keyboard_engine::{
    Action, Controller, Field,
    prediction::{Predictor, Replacement},
};
use std::os::unix::net::UnixStream;
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, delegate_noop,
    protocol::{
        wl_registry::{self, WlRegistry},
        wl_seat::WlSeat,
    },
};
use wayland_protocols::wp::text_input::zv3::client::zwp_text_input_v3::{
    ContentHint, ContentPurpose,
};
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_manager_v2::ZwpInputMethodManagerV2,
    zwp_input_method_v2::{Event, ZwpInputMethodV2},
};
pub struct KeyboardIme {
    connection: Connection,
    queue: EventQueue<State>,
    state: State,
}

#[derive(Default)]
struct State {
    seat: Option<WlSeat>,
    manager: Option<ZwpInputMethodManagerV2>,
    method: Option<ZwpInputMethodV2>,
    serial: u32,
    active: bool,
    reset: bool,
    field: Field,
    composing: bool,
    prediction: Predictor,
    context_changed: bool,
    pending: Option<(String, u32, u32)>,
    hints: Option<ContentHint>,
}

delegate_noop!(State: ignore WlSeat);
delegate_noop!(State: ignore ZwpInputMethodManagerV2);
impl Dispatch<WlRegistry, ()> for State {
    fn event(
        s: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        q: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name, interface, ..
        } = event
        {
            match interface.as_str() {
                "wl_seat" => s.seat = Some(registry.bind(name, 1, q, ())),
                "zwp_input_method_manager_v2" => s.manager = Some(registry.bind(name, 1, q, ())),
                _ => return,
            }
            if s.method.is_none()
                && let (Some(manager), Some(seat)) = (&s.manager, &s.seat)
            {
                s.method = Some(manager.get_input_method(seat, q, ()));
            }
        }
    }
}

impl Dispatch<ZwpInputMethodV2, ()> for State {
    fn event(
        s: &mut Self,
        _: &ZwpInputMethodV2,
        event: Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        s.update(event);
    }
}

impl State {
    fn update(&mut self, event: Event) {
        self.context_changed |= matches!(
            event,
            Event::ContentType { .. }
                | Event::SurroundingText { .. }
                | Event::TextChangeCause { .. }
        );
        match event {
            Event::Activate | Event::Deactivate | Event::Unavailable => {
                self.reset = true;
                self.active = matches!(event, Event::Activate);
                self.composing = false;
                self.field = Field::default();
                self.pending = None;
                self.hints = None;
                self.prediction.clear();
            }
            Event::ContentType { hint, purpose } => {
                let ordinary = matches!(
                    purpose.into_result(),
                    Ok(ContentPurpose::Normal | ContentPurpose::Alpha)
                );
                self.hints = hint.into_result().ok();
                let sensitive = !hint.into_result().is_ok_and(|h| {
                    !h.intersects(ContentHint::SensitiveData | ContentHint::HiddenText)
                });
                self.field.content_type(ordinary, sensitive);
            }
            Event::SurroundingText {
                text,
                cursor,
                anchor,
            } => {
                self.field.surrounding(&text, cursor, anchor);
                self.pending = Some((text, cursor, anchor));
            }
            Event::Done => {
                self.serial = self.serial.wrapping_add(1);
                // GTK follows a text commit with a rectangle-only commit.
                // It advances the serial without replacing editor state.
                if !std::mem::take(&mut self.context_changed) {
                    return;
                }
                self.field.done();
                if let Some((text, cursor, anchor)) = self
                    .pending
                    .take()
                    .filter(|_| self.active && self.field.allows_context())
                {
                    self.prediction.update(
                        text,
                        cursor,
                        anchor,
                        self.hints
                            .is_some_and(|h| h.contains(ContentHint::Completion)),
                        self.hints
                            .is_some_and(|h| h.contains(ContentHint::Spellcheck)),
                    );
                } else {
                    self.prediction.clear();
                }
            }
            _ => {}
        }
    }
}

impl KeyboardIme {
    pub fn connect(socket: UnixStream) -> Result<Self, Box<dyn std::error::Error>> {
        let connection = Connection::from_socket(socket)?;
        let queue = connection.new_event_queue();
        connection.display().get_registry(&queue.handle(), ());
        connection.flush()?;
        Ok(Self {
            connection,
            queue,
            state: State::default(),
        })
    }
    pub fn connection(&self) -> &Connection {
        &self.connection
    }
    pub fn method(&self) -> Option<&ZwpInputMethodV2> {
        self.state.method.as_ref()
    }
    pub fn take_reset(&mut self) -> bool {
        std::mem::take(&mut self.state.reset)
    }
    pub fn serial(&self) -> u32 {
        self.state.serial
    }
    pub fn receive(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        loop {
            self.queue.dispatch_pending(&mut self.state)?;
            let Some(read) = self.queue.prepare_read() else {
                continue;
            };
            match read.read() {
                Ok(0) => break,
                Ok(_) => {}
                Err(wayland_client::backend::WaylandError::Io(e))
                    if e.kind() == std::io::ErrorKind::WouldBlock =>
                {
                    break;
                }
                Err(e) => return Err(e.into()),
            }
        }
        self.connection.flush()?;
        Ok(())
    }

    pub(super) fn configure(
        &mut self,
        controller: &mut Controller,
        operation: hearthspace_ipc::keyboard::Operation,
    ) -> hearthspace_ipc::keyboard::Snapshot {
        super::preferences::apply(controller, &mut self.state.prediction, operation)
    }
    pub fn refresh(&self, controller: &mut Controller) {
        controller.refresh_predictions(&self.state.prediction);
    }
    pub fn clear_predictions(&mut self) {
        self.state.prediction.clear();
        self.state.field.take_previous();
    }
    fn submit(&mut self, edit: Edit<'_>) -> bool {
        let s = &mut self.state;
        let Some(method) = s.method.as_ref().filter(|_| s.active) else {
            return false;
        };
        match edit {
            Edit::Replace(edit) => {
                if edit.before > 0 {
                    method.delete_surrounding_text(edit.before, 0);
                }
                method.commit_string(edit.text);
                s.composing = false;
            }
            Edit::Commit(text) => {
                s.prediction.clear();
                method.commit_string(text.to_owned());
                s.composing = false;
            }
            Edit::Preedit(text) => {
                if text.is_empty() && !s.composing {
                    return false;
                }
                s.prediction.clear();
                let end = text.len() as i32;
                method.set_preedit_string(text.to_owned(), end, end);
                s.composing = !text.is_empty();
            }
            Edit::Back => {
                let Some(length) = s.field.take_previous() else {
                    return false;
                };
                method.delete_surrounding_text(length, 0);
            }
        }
        s.field.take_previous();
        method.commit(s.serial);
        if self.connection.flush().is_err() {
            eprintln!("could not flush keyboard input method");
        }
        true
    }
}

enum Edit<'a> {
    Replace(Replacement),
    Commit(&'a str),
    Preedit(&'a str),
    Back,
}

impl KeyboardIme {
    pub fn route(&mut self, action: Action, modified: bool, serial: u32) -> Option<Action> {
        if serial != self.serial() {
            return None;
        }
        match action {
            Action::Swipe(words) => {
                if !modified && let Some(edit) = self.state.prediction.swipe(words) {
                    self.submit(Edit::Replace(edit));
                }
                None
            }
            Action::Suggest(word) => {
                if !modified && let Some(edit) = self.state.prediction.choose(&word) {
                    self.submit(Edit::Replace(edit));
                }
                None
            }
            Action::Printable(text, code, mods) => {
                if modified {
                    self.clear_predictions();
                    return Some(Action::Stroke(code, mods));
                }
                let edit = self.state.prediction.printable(&text);
                (!self.submit(Edit::Replace(edit))).then_some(Action::Stroke(code, mods))
            }
            Action::Stroke(..) | Action::Clean(_) => {
                self.clear_predictions();
                Some(action)
            }
            Action::Text(text) => (!self.submit(Edit::Commit(&text))).then_some(Action::Text(text)),
            Action::Back => {
                if modified {
                    self.clear_predictions();
                    return Some(Action::Stroke(14, 0));
                }
                let edit = self
                    .state
                    .prediction
                    .undo()
                    .map_or(Edit::Back, Edit::Replace);
                (!self.submit(edit)).then_some(Action::Stroke(14, 0))
            }
            Action::Preedit(text) => {
                self.submit(Edit::Preedit(&text));
                None
            }
            other => Some(other),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use wayland_client::WEnum;
    #[test]
    fn permission_is_applied_before_predicting_even_when_text_arrives_first() {
        let mut s = State::default();
        s.update(Event::Activate);
        s.prediction.toggle_learning();
        for (purpose, hint, allowed) in [
            (ContentPurpose::Normal, ContentHint::empty(), true),
            (ContentPurpose::Normal, ContentHint::SensitiveData, false),
            (ContentPurpose::Alpha, ContentHint::empty(), true),
            (ContentPurpose::Normal, ContentHint::HiddenText, false),
            (ContentPurpose::Password, ContentHint::empty(), false),
            (ContentPurpose::Pin, ContentHint::empty(), false),
            (ContentPurpose::Terminal, ContentHint::empty(), false),
        ] {
            s.update(Event::SurroundingText {
                text: "teh".into(),
                cursor: 3,
                anchor: 3,
            });
            s.update(Event::ContentType {
                hint: WEnum::Value(hint | ContentHint::Spellcheck | ContentHint::Completion),
                purpose: WEnum::Value(purpose),
            });
            s.update(Event::Done);
            let serial = s.serial;
            s.update(Event::Done);
            assert_eq!(s.serial, serial + 1);
            assert!(s.pending.is_none());
            assert_eq!(!s.prediction.suggestions().is_empty(), allowed);
            assert_eq!(
                s.prediction.printable(" ").before,
                if allowed { 3 } else { 0 }
            );
        }
        s.update(Event::Deactivate);
        assert!(s.prediction.suggestions().is_empty());
        assert!(s.prediction.undo().is_none());
    }

    #[test]
    fn context_requires_explicit_public_field_and_valid_cursor() {
        let mut state = State::default();
        for (hint, purpose, expected) in [
            (ContentHint::Completion, ContentPurpose::Normal, true),
            (ContentHint::Completion, ContentPurpose::Password, false),
            (ContentHint::Completion, ContentPurpose::Pin, false),
            (ContentHint::SensitiveData, ContentPurpose::Normal, false),
            (ContentHint::HiddenText, ContentPurpose::Normal, false),
        ] {
            state.update(Event::Activate);
            state.update(Event::SurroundingText {
                text: "é".into(),
                cursor: 2,
                anchor: 2,
            });
            state.update(Event::ContentType {
                hint: WEnum::Value(hint),
                purpose: WEnum::Value(purpose),
            });
            assert!(state.field.take_previous().is_none());
            state.update(Event::Done);
            assert_eq!(state.field.take_previous(), expected.then_some(2));
        }
        state.update(Event::Activate);
        state.update(Event::SurroundingText {
            text: "é".into(),
            cursor: 2,
            anchor: 2,
        });
        state.update(Event::Done);
        assert!(!state.field.allows_context());
        assert!(state.field.take_previous().is_none());
        for (cursor, anchor) in [(2, 0), (1, 1), (5, 5), (0, 0)] {
            state.field.content_type(true, false);
            state.field.surrounding("é", cursor, anchor);
            state.field.done();
            assert!(state.field.take_previous().is_none());
        }
    }
}
