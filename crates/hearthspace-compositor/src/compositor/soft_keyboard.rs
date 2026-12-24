//! Seat contact ownership and placement. The client interprets contacts.
use super::{App, ManagedWindowKind, windows::window_app_id};
use hearthspace_keyboard_engine::{Action, Input, Mode};
use smithay::{
    backend::input::{InputTime, KeyState, TouchSlot},
    input::keyboard::{KeyboardSource, Keysym},
    utils::{Logical, Point, Rectangle},
    wayland::text_input::{TextInputActivation, TextInputSeat},
};
use std::{
    collections::HashMap,
    os::unix::net::UnixDatagram,
    time::{Duration, Instant},
};
use wayland_protocols::wp::text_input::zv3::server::zwp_text_input_v3::{
    ContentHint, ContentPurpose,
};
use wayland_server::protocol::wl_surface::WlSurface;
mod contacts;
mod emoji;
#[cfg(any(test, feature = "e2e"))]
mod fixture;
mod history;
mod ime;
mod placement;
mod x11;

type Location = Point<i32, Logical>;
type Contact = (String, TouchSlot);
struct Geometry {
    id: String,
    width: i32,
    height: i32,
    mode: Mode,
}
pub(super) struct Keyboard {
    pub(super) source: KeyboardSource,
    overlay: Option<x11::Overlay>,
    picker: Option<history::Picker>,
    emoji: Option<emoji::Session>,
    pub(super) origin: Location,
    panel: Geometry,
    visible: bool,
    automatic: bool,
    touched: Option<(Instant, Location, WlSurface)>,
    anchor: Option<Location>,
    dismissed: bool,
    output: Option<String>,
    floating: [i32; 4],
    cursor: Option<Rectangle<i32, Logical>>,
    held: HashMap<Contact, bool>,
    dirty: bool,
    epoch: u64,
    pending: Vec<Input>,
    peer: Option<ime::Peer>,
    #[cfg(any(test, feature = "e2e"))]
    fixture: Option<fixture::Fixture>,
}
impl Default for Keyboard {
    fn default() -> Self {
        Self {
            source: KeyboardSource::new_auxiliary(),
            overlay: None,
            picker: None,
            emoji: None,
            origin: (0, 0).into(),
            panel: Geometry {
                id: hearthspace_keyboard_engine::instance(),
                width: 0,
                height: 0,
                mode: Mode::Dock,
            },
            visible: false,
            automatic: false,
            touched: None,
            anchor: None,
            dismissed: false,
            output: None,
            floating: [50, 120, 650, 355],
            cursor: None,
            held: HashMap::new(),
            dirty: false,
            epoch: 0,
            pending: Vec::new(),
            peer: None,
            #[cfg(any(test, feature = "e2e"))]
            fixture: None,
        }
    }
}
impl Keyboard {
    fn available(&self) -> bool {
        #[cfg(any(test, feature = "e2e"))]
        if self.fixture.is_some() {
            return true;
        }
        self.peer.is_some()
    }
    pub(super) fn timeout(&self) -> Option<Duration> {
        let overlay = self.overlay.as_ref().map(x11::Overlay::remaining);
        #[cfg(any(test, feature = "e2e"))]
        if let Some(f) = &self.fixture {
            return f.engine.timeout().into_iter().chain(overlay).min();
        }
        overlay
    }
    fn retire_contacts(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.held.values_mut().for_each(|held| *held = false);
        self.pending.retain(|input| {
            matches!(
                input,
                Input::History(None) | Input::Emoji(hearthspace_keyboard_engine::EmojiKey::Close)
            )
        });
    }
    fn cancel_touches(&mut self) {
        self.retire_contacts();
        self.pending.push(Input::CancelTouches);
    }
    fn cancel(&mut self) {
        self.retire_contacts();
        self.pending.push(Input::Cancel);
    }
    pub(super) fn focus_changed(&mut self) {
        let picker = self.picker.take();
        let emoji = self.emoji.take();
        if self.visible {
            self.cancel();
            if self.automatic
                || emoji.as_ref().is_some_and(|e| e.temporary)
                || picker.as_ref().is_some_and(|p| p.temporary)
            {
                self.hide()
            } else if emoji.is_some() {
                self.pending
                    .push(Input::Emoji(hearthspace_keyboard_engine::EmojiKey::Close));
            } else if picker.is_some() {
                self.pending.push(Input::History(None));
            }
        }
        self.dismissed = false;
    }
    pub(super) fn cancel_contact(&mut self, device: &str, slot: TouchSlot) {
        if i32::from(slot) < 0 {
            self.cancel_device(device);
            return;
        }
        if self.held.remove(&(device.into(), slot)) == Some(true) {
            self.pending
                .push(Input::CancelContact(device.into(), i32::from(slot)));
        }
    }
    pub(super) fn cancel_device(&mut self, device: &str) {
        self.held.retain(|(name, _), _| name != device);
        self.pending.push(Input::CancelDevice(device.into()));
    }
    pub(super) fn hide(&mut self) {
        self.picker = None;
        self.emoji = None;
        self.cancel();
        self.visible = false;
        self.automatic = false;
        self.dirty = true;
        self.panel.id = hearthspace_keyboard_engine::instance();
    }
    fn place(&mut self, origin: Location, w: i32, h: i32) {
        let [x, y, width, height] = self.floating;
        let (width, height) = match self.panel.mode {
            Mode::Float => (width.max(320).min(w), height.max(300).min(h)),
            _ => (
                w,
                ((h * 43 + 50) / 100)
                    .clamp(310, 430)
                    .min((h * 3 / 5).max(1)),
            ),
        };
        let (x, y) = if self.panel.mode == Mode::Float {
            (x.clamp(0, w - width), y.clamp(0, h - height))
        } else {
            (0, h - height)
        };
        let mut pos = origin + Point::from((x, y));
        if self.panel.mode == Mode::Float
            && let Some(cursor) = self.cursor
        {
            pos = placement::avoid(
                Rectangle::new(pos, (width, height).into()),
                Rectangle::new(origin, (w, h).into()),
                cursor,
            );
        }
        if (width, height) != (self.panel.width, self.panel.height) || pos != self.origin {
            // The ensuing Show cancels timers and touches. Placement does
            // not invalidate the surrounding text received before opening.
            self.cancel_touches();
            self.dirty = true;
            self.origin = pos;
            if (width, height) != (self.panel.width, self.panel.height) {
                self.panel.id = hearthspace_keyboard_engine::instance();
                self.panel.width = width;
                self.panel.height = height;
            }
        }
    }
}

impl App {
    // This is a presentation inset only. Never change the output mode,
    // saved canvas coordinates, or the geometry reported to capture clients.
    pub(super) fn docked_output(&self) -> Option<Rectangle<i32, Logical>> {
        if !self.soft.visible || self.soft.panel.mode == Mode::Float {
            return None;
        }
        self.output_logical_rect_for_name(Some(self.soft.output.as_deref()?))
    }

    pub(super) fn above_keyboard(
        &self,
        mut output: Rectangle<i32, Logical>,
    ) -> Rectangle<i32, Logical> {
        if self.docked_output() == Some(output) {
            output.size.h = (output.size.h - self.soft.panel.height).max(1);
        }
        output
    }

    pub(super) fn keyboard_surface(&self, index: usize) -> bool {
        self.soft.visible
            && !self.session_locked()
            && window_app_id(&self.windows[index].surface).as_deref() == Some(&self.soft.panel.id)
    }
    pub(super) fn keyboard_status(&self) -> Option<serde_json::Value> {
        self.keyboard_ready().then(|| {
            serde_json::json!({
                "automatic": self.soft.automatic, "output":self.soft.output,
                "x":self.soft.origin.x,"y":self.soft.origin.y,
                "width":self.soft.panel.width,"height":self.soft.panel.height,
            })
        })
    }
    fn keyboard_ready(&self) -> bool {
        self.windows.iter().enumerate().any(|(i, w)| {
            w.mapped && w.kind == ManagedWindowKind::SoftKeyboard && self.keyboard_surface(i)
        })
    }
    pub(super) fn toggle_keyboard(&mut self) {
        if self.soft.visible {
            self.soft.hide();
            self.soft.dismissed = true;
            self.soft.touched = None;
        } else if !self.session_locked() && self.soft.available() {
            self.soft.visible = true;
            self.soft.automatic = false;
            self.soft.dirty = true;
            self.soft.output = None;
            self.soft.anchor = None;
        }
    }
    // A toolkit can enable the field either before or after the tap. Only
    // consume that tap for the same live surface, never for a later window.
    fn show_for_editor(&mut self) {
        let Some((time, pos, surface)) = &self.soft.touched else {
            return;
        };
        if time.elapsed() >= Duration::from_secs(1) || self.soft.dismissed {
            self.soft.touched = None;
            return;
        }
        let mut matches = false;
        self._seat
            .text_input()
            .with_active_text_input(|_, focused| matches = surface == focused);
        if matches {
            let anchor = *pos;
            self.soft.touched = None;
            self.toggle_keyboard();
            self.soft.automatic = true;
            self.soft.anchor = Some(anchor);
        }
    }
    pub(super) fn keyboard_tick(&mut self, active: bool) {
        self.check_keyboard_peer();
        self.expire_overlay(active);
        if !active || self.session_locked() {
            self.soft.touched = None;
        } else if !self.soft.visible {
            self.show_for_editor();
        }
        if self.soft.visible && (!active || self.session_locked()) {
            self.soft.hide();
        }
        if self.soft.visible {
            if !self.soft.held.values().any(|v| *v) {
                self.soft.cursor = self.editor_cursor();
            }
            let outputs = self.capture_outputs();
            self.soft
                .place_on_output(&outputs, self.pointer_location.to_i32_round());
            if !self.keyboard_ready() && self.soft.held.values().any(|held| *held) {
                self.soft.cancel();
            }
        }
        self.sync_history();
        self.sync_emoji();
        if std::mem::take(&mut self.soft.dirty) {
            let p = &self.soft.panel;
            self.soft.pending.push(if self.soft.visible {
                Input::Show {
                    id: p.id.clone(),
                    width: p.width,
                    height: p.height,
                    mode: p.mode,
                }
            } else {
                Input::Hide
            });
            self.request_redraw();
        }
        self.flush_keyboard_inputs();
        #[cfg(any(test, feature = "e2e"))]
        self.tick_fixture();
    }
}
impl TextInputActivation for App {
    fn activated(&mut self, content: Option<(ContentHint, ContentPurpose)>) {
        self.history.sensitive = content.is_some_and(|(hint, purpose)| {
            hint.intersects(ContentHint::HiddenText | ContentHint::SensitiveData)
                || matches!(purpose, ContentPurpose::Password | ContentPurpose::Pin)
        });
        if self.soft.visible {
            // Activate already reset the IME. This commit can also contain
            // the new field's only surrounding-text snapshot.
            self.soft.cancel_touches();
        }
    }

    fn deactivated(&mut self) {
        self.history.sensitive = false;
        self.history.cancel_clean();
        self.soft.focus_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_between_outputs_preserves_preference_but_cancels_contacts() {
        let mut k = Keyboard {
            floating: [500, 300, 650, 360],
            cursor: None,
            ..Default::default()
        };
        k.panel.mode = Mode::Float;
        k.place((0, 0).into(), 1280, 800);
        let old = k.panel.id.clone();
        k.held.insert(("screen".into(), Some(7).into()), true);
        k.place((-400, 0).into(), 400, 300);
        assert_ne!(old, k.panel.id);
        assert_eq!(k.origin, (-400, 0).into());
        assert_eq!((k.panel.width, k.panel.height), (400, 300));

        assert!(matches!(k.held.values().next(), Some(false)));
        k.place((0, 0).into(), 1280, 800);
        assert_eq!(k.origin, (500, 300).into());
        assert_eq!((k.panel.width, k.panel.height), (650, 360));
    }
}
