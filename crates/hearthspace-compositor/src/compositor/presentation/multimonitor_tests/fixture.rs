use super::client::Events;
use super::*;
use crate::compositor::{
    CalloopData, client::ClientState, frame_callbacks::test_support::app::new_app,
};
use smithay::reexports::calloop::EventLoop;
use std::{
    os::{fd::AsFd, unix::net::UnixStream},
    sync::Arc,
};
use wayland_client::{
    Connection, EventQueue,
    protocol::{wl_shm, wl_surface},
};
use wayland_server::Display;

pub(super) struct Fixture {
    pub app: App,
    pub client: Events,
    pub surfaces: Vec<wl_surface::WlSurface>,
    display: Display<App>,
    connection: Connection,
    queue: EventQueue<Events>,
    _events: EventLoop<'static, CalloopData>,
}

impl Fixture {
    pub fn new() -> Self {
        let display = Display::new().unwrap();
        let events = EventLoop::try_new().unwrap();
        let app = new_app(&display.handle(), events.handle());
        let (server, client) = UnixStream::pair().unwrap();
        display
            .handle()
            .insert_client(server, Arc::new(ClientState::default()))
            .unwrap();
        let connection = Connection::from_socket(client).unwrap();
        let queue = connection.new_event_queue();
        connection.display().get_registry(&queue.handle(), ());
        let mut result = Self {
            app,
            display,
            connection,
            queue,
            _events: events,
            client: Events::default(),
            surfaces: Vec::new(),
        };
        result.sync();
        result.sync();
        result
    }

    pub fn sync(&mut self) {
        self.client.synced = false;
        self.connection.display().sync(&self.queue.handle(), ());
        self.connection.flush().unwrap();
        self.display.dispatch_clients(&mut self.app).unwrap();
        self.display.flush_clients().unwrap();
        for _ in 0..16 {
            self.queue.dispatch_pending(&mut self.client).unwrap();
            if self.client.synced {
                return;
            }
            self.queue.prepare_read().unwrap().read().unwrap();
        }
        panic!("Wayland sync did not complete");
    }

    pub fn window(&mut self, width: i32, height: i32) -> u64 {
        let qh = self.queue.handle();
        let surface = self
            .client
            .compositor
            .as_ref()
            .unwrap()
            .create_surface(&qh, ());
        let xdg = self
            .client
            .xdg
            .as_ref()
            .unwrap()
            .get_xdg_surface(&surface, &qh, ());
        let toplevel = xdg.get_toplevel(&qh, ());
        toplevel.set_title(format!("Focused fixture {}", self.surfaces.len()));
        xdg.set_window_geometry(0, 0, width, height);
        surface.commit();
        self.sync();
        self.sync();
        let file = tempfile::tempfile().unwrap();
        let bytes = width * height * 4;
        file.set_len(bytes as u64).unwrap();
        let pool = self
            .client
            .shm
            .as_ref()
            .unwrap()
            .create_pool(file.as_fd(), bytes, &qh, ());
        let buffer = pool.create_buffer(
            0,
            width,
            height,
            width * 4,
            wl_shm::Format::Argb8888,
            &qh,
            (),
        );
        surface.attach(Some(&buffer), 0, 0);
        surface.commit();
        self.sync();
        self.surfaces.push(surface);
        self.app.windows.iter().last().unwrap().id
    }
}
