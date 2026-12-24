//! Only this socketpair can bind the seat's input method. The shell paints
//! keys but never gets the surrounding text or permission to submit edits.
use super::*;
use smithay::wayland::input_method::{
    InputMethodHandler, InputMethodManagerState, InputMethodSeat, PopupSurface,
};
use std::{os::unix::net::UnixStream, sync::Arc};
use unicode_segmentation::UnicodeSegmentation;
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
use wayland_server::{Display, backend::ClientId};

pub(super) struct KeyboardIme {
    client: ClientId,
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
    field: Field,
    pending: Field,
    composing: bool,
}

// Retain only a deletion length, never the surrounding string. An absent
// type (including immediately after enable) denies all context use.
#[derive(Default, Clone, Copy)]
struct Field {
    allow_context: bool,
    previous: Option<u32>,
}

impl Field {
    fn surrounding(&mut self, text: &str, cursor: u32, anchor: u32) {
        self.previous = (cursor == anchor)
            .then(|| text.get(..cursor as usize))
            .flatten()
            .and_then(|prefix| prefix.graphemes(true).next_back())
            .map(|g| g.len() as u32);
    }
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
        match event {
            Event::Activate | Event::Deactivate | Event::Unavailable => {
                self.active = matches!(event, Event::Activate);
                self.composing = false;
                self.pending = Field::default();
                self.field = Field::default();
            }
            Event::ContentType { hint, purpose } => {
                self.pending.allow_context = hint.into_result().is_ok_and(|h| {
                    !h.intersects(ContentHint::SensitiveData | ContentHint::HiddenText)
                }) && matches!(
                    purpose.into_result(),
                    Ok(ContentPurpose::Normal | ContentPurpose::Alpha)
                );
            }
            Event::SurroundingText {
                text,
                cursor,
                anchor,
            } => self.pending.surrounding(&text, cursor, anchor),
            Event::Done => {
                self.serial = self.serial.wrapping_add(1);
                if !self.pending.allow_context {
                    self.pending.previous = None;
                }
                self.field = self.pending;
                self.pending.previous = None;
            }
            _ => {}
        }
    }
}

impl KeyboardIme {
    fn receive(&mut self, app: &App) -> Result<(), Box<dyn std::error::Error>> {
        app.display_handle
            .backend_handle()
            .flush(Some(self.client.clone()))?;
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

    fn submit(&mut self, edit: Edit<'_>) -> bool {
        let s = &mut self.state;
        let Some(method) = s.method.as_ref().filter(|_| s.active) else {
            return false;
        };
        match edit {
            Edit::Commit(text) => {
                method.commit_string(text.to_owned());
                s.composing = false;
            }
            Edit::Preedit(text) => {
                if text.is_empty() && !s.composing {
                    return false;
                }
                let end = text.len() as i32;
                method.set_preedit_string(text.to_owned(), end, end);
                s.composing = !text.is_empty();
            }
            Edit::Back => {
                let Some(length) = s.field.previous else {
                    return false;
                };
                method.delete_surrounding_text(length, 0);
            }
        }
        s.field.previous = None;
        method.commit(s.serial);
        if self.connection.flush().is_err() {
            tracing::warn!("could not flush keyboard input method");
        }
        true
    }
}

pub(super) enum Edit<'a> {
    Commit(&'a str),
    Preedit(&'a str),
    Back,
}

impl App {
    pub(in crate::compositor) fn connect_keyboard_ime(
        &mut self,
        display: &mut Display<App>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (server, socket) = UnixStream::pair()?;
        let mut dh = display.handle();
        let client = dh
            .insert_client(server, Arc::new(crate::compositor::ClientState::default()))?
            .id();
        let trusted = client.clone();
        InputMethodManagerState::new::<App, _>(&dh, move |c| c.id() == trusted);
        let connection = Connection::from_socket(socket)?;
        let queue = connection.new_event_queue();
        connection.display().get_registry(&queue.handle(), ());
        connection.flush()?;
        let mut ime = KeyboardIme {
            client,
            connection,
            queue,
            state: State::default(),
        };
        // Bootstrap both ends before any external clients can focus an editor.
        display.dispatch_clients(self)?;
        ime.receive(self)?;
        display.dispatch_clients(self)?;
        if !self._seat.input_method().has_instance() {
            return Err("keyboard input method unavailable".into());
        }
        self.soft.ime = Some(ime);
        Ok(())
    }

    pub(super) fn sync_ime(&mut self) {
        if let Some(mut ime) = self.soft.ime.take() {
            if ime.receive(self).is_err() {
                tracing::warn!("keyboard input method disconnected");
            } else {
                self.soft.ime = Some(ime);
            }
        }
    }

    pub(super) fn edit(&mut self, edit: Edit<'_>) -> bool {
        self.sync_ime();
        self.soft.ime.as_mut().is_some_and(|ime| ime.submit(edit))
    }
}

impl Keyboard {
    pub(super) fn cancel_preedit(&mut self) {
        if let Some(ime) = &mut self.ime {
            ime.submit(Edit::Preedit(""));
        }
    }
}

// This client uses the existing keyboard surface, never an input popup.
impl InputMethodHandler for App {
    fn new_popup(&mut self, _: PopupSurface) {}
    fn dismiss_popup(&mut self, _: PopupSurface) {}
    fn popup_repositioned(&mut self, _: PopupSurface) {}
    fn parent_geometry(&self, _: &WlSurface) -> Rectangle<i32, Logical> {
        Rectangle::default()
    }
}

#[cfg(test)]
mod tests;
