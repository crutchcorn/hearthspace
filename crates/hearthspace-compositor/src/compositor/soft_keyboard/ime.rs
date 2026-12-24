//! Only the inherited rendezvous socket may nominate an input method.
//! Each launch has new descriptors, a new global filter and a new input epoch.
use super::*;
use crate::compositor::ClientState;
use hearthspace_keyboard::{Reply, Request, transport};
use smithay::{
    reexports::calloop::{
        Interest, Mode as Trigger, PostAction, RegistrationToken, generic::Generic,
    },
    wayland::input_method::{
        InputMethodHandler, InputMethodManagerState, InputMethodSeat, PopupSurface,
    },
};
use std::{
    os::{fd::OwnedFd, unix::net::UnixStream},
    process::{Command, Stdio},
    sync::Arc,
};
use wayland_server::{Display, backend::ClientId};

pub(super) struct Peer {
    control: UnixDatagram,
    client: ClientId,
    global: InputMethodManagerState,
    token: RegistrationToken,
    bound: bool,
}

impl App {
    pub(in crate::compositor) fn start_keyboard(
        &mut self,
        _display: &mut Display<App>,
        standalone: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let broker = if std::env::var("HEARTHSPACE_KEYBOARD_CHANNEL").as_deref() == Ok("stdin") {
            transport::inherited()?
        } else if standalone {
            let (broker, child) = UnixDatagram::pair()?;
            let process = Command::new(std::env::current_exe()?)
                .arg("--keyboard")
                .env("WAYLAND_DISPLAY", crate::config::wayland_display_name())
                .stdin(Stdio::from(OwnedFd::from(child)))
                .spawn()?;
            hearthspace_desktop::app_catalog::reap_child(process);
            broker
        } else {
            #[cfg(any(test, feature = "e2e"))]
            self.connect_fixture(_display)?;
            return Ok(());
        };
        self.loop_handle.insert_source(
            Generic::new(broker, Interest::READ, Trigger::Level),
            |_, broker, data| {
                if let Ok((control, stream)) = transport::accept(broker)
                    && data.state.attach_keyboard(control, stream).is_err()
                {
                    tracing::warn!("keyboard attachment failed");
                }
                Ok(PostAction::Continue)
            },
        )?;
        Ok(())
    }

    pub(super) fn register_ime(
        &mut self,
        stream: UnixStream,
    ) -> std::io::Result<(ClientId, InputMethodManagerState)> {
        let client = self
            .display_handle
            .insert_client(stream, Arc::new(ClientState::default()))?
            .id();
        let trusted = client.clone();
        let global = InputMethodManagerState::new::<App, _>(&self.display_handle, move |c| {
            c.id() == trusted
        });
        Ok((client, global))
    }
    fn attach_keyboard(
        &mut self,
        control: UnixDatagram,
        stream: UnixStream,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.detach_keyboard();
        let (client, global) = self.register_ime(stream)?;
        let token = self.loop_handle.insert_source(
            Generic::new(control.try_clone()?, Interest::READ, Trigger::Level),
            |_, socket, data| {
                let mut bytes = [0; 4096];
                for _ in 0..64 {
                    let Ok(len) = socket.recv(&mut bytes) else {
                        break;
                    };
                    if let Ok(reply) = serde_json::from_slice::<Reply>(&bytes[..len])
                        && reply.epoch == data.state.soft.epoch
                        && data.capture_active()
                    {
                        data.state.keyboard_action(reply.action);
                    }
                }
                Ok(PostAction::Continue)
            },
        )?;
        self.soft.peer = Some(Peer {
            control,
            client,
            global,
            token,
            bound: false,
        });
        self.soft.dirty = self.soft.visible;
        Ok(())
    }
    fn detach_keyboard(&mut self) {
        if let Some(peer) = self.soft.peer.take() {
            self.loop_handle.remove(peer.token);
            self.display_handle
                .remove_global::<App>(peer.global.global());
            self.soft.hide();
            self.soft.touched = None;
        }
    }
    pub(super) fn check_keyboard_peer(&mut self) {
        if let Some(peer) = &mut self.soft.peer {
            if self._seat.input_method().has_instance() {
                peer.bound = true
            } else if peer.bound {
                self.detach_keyboard()
            }
        }
    }

    pub(super) fn flush_keyboard_inputs(&mut self) {
        if self.soft.pending.is_empty() {
            return;
        }
        let hardware = self.keyboard.modifier_state();
        let modified = hardware.ctrl
            || hardware.alt
            || hardware.logo
            || hardware.shift
            || hardware.caps_lock
            || hardware.iso_level3_shift
            || hardware.iso_level5_shift;
        let serial = self._seat.input_method().context().map_or(0, |c| c.0);
        if let Some(peer) = &self.soft.peer {
            let _ = self
                .display_handle
                .backend_handle()
                .flush(Some(peer.client.clone()));
        }
        for input in std::mem::take(&mut self.soft.pending) {
            let request = Request {
                epoch: self.soft.epoch,
                serial,
                modified,
                input,
            };
            if let Some(peer) = &self.soft.peer {
                let Ok(bytes) = serde_json::to_vec(&request) else {
                    continue;
                };
                if peer.control.send(&bytes).is_err() {
                    // A dropped release would leave repeats running. Retire
                    // both channels together and let the supervisor restart.
                    self.display_handle.backend_handle().kill_client(
                        peer.client.clone(),
                        wayland_server::backend::DisconnectReason::ConnectionClosed,
                    );
                    self.detach_keyboard();
                    break;
                }
            }
            #[cfg(any(test, feature = "e2e"))]
            if self.soft.fixture.is_some() {
                self.fixture_input(request)
            }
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
