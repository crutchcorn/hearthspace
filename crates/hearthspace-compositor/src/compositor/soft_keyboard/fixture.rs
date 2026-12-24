//! Deterministic headless clients paint their own test surface. Run the
//! same engine and protocol client inline so test input has a sync barrier.
use super::*;
use hearthspace_keyboard::{KeyboardIme, Request};
use hearthspace_keyboard_engine::Controller;
use std::os::unix::net::UnixStream;
use wayland_server::{Display, backend::ClientId};

pub(super) struct Fixture {
    pub(super) ime: KeyboardIme,
    pub(super) engine: Controller,
    client: ClientId,
}

impl App {
    pub(super) fn connect_fixture(
        &mut self,
        display: &mut Display<App>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let (server, socket) = UnixStream::pair()?;
        let (client, _) = self.register_ime(server)?;
        let mut ime = KeyboardIme::connect(socket)?;
        display.dispatch_clients(self)?;
        display.flush_clients()?;
        ime.receive()?;
        display.dispatch_clients(self)?;
        self.soft.fixture = Some(Fixture {
            ime,
            client,
            engine: Controller::default(),
        });
        Ok(())
    }
    pub(super) fn sync_fixture(&mut self) {
        let Some(f) = &mut self.soft.fixture else {
            return;
        };
        self.display_handle
            .backend_handle()
            .flush(Some(f.client.clone()))
            .unwrap();
        f.ime.receive().unwrap();
        f.ime.refresh(&mut f.engine);
    }
    pub(super) fn fixture_input(&mut self, request: Request) {
        self.sync_fixture();
        let f = self.soft.fixture.as_mut().unwrap();
        if matches!(request.input, Input::Hide | Input::Cancel) {
            f.ime.clear_predictions();
        }
        let actions = f
            .engine
            .process_with_modifiers(request.input, request.modified)
            .into_iter()
            .filter_map(|a| f.ime.route(a, request.modified, request.serial))
            .collect::<Vec<_>>();
        for action in actions {
            self.keyboard_action(action)
        }
    }
    pub(super) fn tick_fixture(&mut self) {
        if self.soft.fixture.is_none() {
            return;
        }
        self.sync_fixture();
        if self.keyboard_ready() {
            self.soft.pending.push(Input::Tick);
            self.flush_keyboard_inputs();
        }
        let f = self.soft.fixture.as_mut().unwrap();
        if !self.soft.dirty && std::mem::take(&mut f.engine.dirty) {
            let panel = self.soft.visible.then_some(&f.engine.panel);
            let data = serde_json::to_vec(
                &serde_json::json!({"version":1,"action":"keyboard","panel":panel}),
            )
            .unwrap();
            let path = hearthspace_common::shell_event_socket_path(
                &crate::compositor::shell_integration::command_socket_path(),
            );
            if let Ok(socket) = UnixDatagram::unbound() {
                let _ = socket.set_nonblocking(true);
                let _ = socket.send_to(&data, path);
            }
        }
    }
}
