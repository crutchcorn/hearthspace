use super::*;
use crate::compositor::{ClientState, frame_callbacks::test_support::app::new_app};
use smithay::{
    reexports::calloop::EventLoop, utils::SERIAL_COUNTER,
    wayland::text_input::TextInputManagerState,
};
use wayland_client::{
    Proxy,
    protocol::{wl_compositor::WlCompositor, wl_surface},
};
use wayland_protocols::wp::text_input::zv3::client::{
    zwp_text_input_manager_v3::ZwpTextInputManagerV3,
    zwp_text_input_v3::{self, ZwpTextInputV3},
};

use std::sync::Arc;
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    protocol::{
        wl_registry::{self, WlRegistry},
        wl_seat::WlSeat,
    },
};
#[derive(Default)]
struct Editor {
    manager: Option<ZwpTextInputManagerV3>,
    seat: Option<WlSeat>,
    compositor: Option<WlCompositor>,
    events: Vec<zwp_text_input_v3::Event>,
}

delegate_noop!(Editor: ignore WlSeat);
delegate_noop!(Editor: ignore WlCompositor);
delegate_noop!(Editor: ignore wl_surface::WlSurface);
delegate_noop!(Editor: ignore ZwpTextInputManagerV3);
impl Dispatch<WlRegistry, ()> for Editor {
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
                "wl_compositor" => s.compositor = Some(registry.bind(name, 1, q, ())),
                "zwp_text_input_manager_v3" => s.manager = Some(registry.bind(name, 1, q, ())),
                "zwp_input_method_manager_v2" => panic!("input method global leaked"),
                _ => {}
            }
        }
    }
}
impl Dispatch<ZwpTextInputV3, ()> for Editor {
    fn event(
        s: &mut Self,
        _: &ZwpTextInputV3,
        event: zwp_text_input_v3::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        s.events.push(event);
    }
}

#[test]
fn replacement_is_atomic_and_stale_edits_never_cross_focus() {
    use zwp_text_input_v3::Event::*;
    let mut display = Display::new().unwrap();
    let event_loop = EventLoop::try_new().unwrap();
    let mut app = new_app(&display.handle(), event_loop.handle());
    TextInputManagerState::new::<App>(&display.handle());
    app.connect_fixture(&mut display).unwrap();

    let (server, socket) = UnixStream::pair().unwrap();
    let peer = display
        .handle()
        .insert_client(server, Arc::new(ClientState::default()))
        .unwrap();
    let conn = Connection::from_socket(socket).unwrap();
    let mut queue = conn.new_event_queue();
    let q = queue.handle();
    let mut editor = Editor::default();
    let mut sync = |app: &mut App, display: &mut Display<App>, editor: &mut Editor| {
        conn.flush().unwrap();
        display.dispatch_clients(app).unwrap();
        display.flush_clients().unwrap();
        if let Some(read) = queue.prepare_read() {
            match read.read() {
                Ok(_) => (),
                Err(wayland_client::backend::WaylandError::Io(e))
                    if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(e) => panic!("{e}"),
            }
        }
        queue.dispatch_pending(editor).unwrap();
        app.sync_fixture();
    };
    conn.display().get_registry(&q, ());
    sync(&mut app, &mut display, &mut editor);
    let input =
        editor
            .manager
            .as_ref()
            .unwrap()
            .get_text_input(editor.seat.as_ref().unwrap(), &q, ());
    let surfaces = [0, 1].map(|_| editor.compositor.as_ref().unwrap().create_surface(&q, ()));
    sync(&mut app, &mut display, &mut editor);
    let focus = |app: &mut App, display: &Display<App>, i: usize| {
        let surface: WlSurface = peer
            .object_from_protocol_id(&display.handle(), surfaces[i].id().protocol_id())
            .unwrap();
        app.keyboard
            .clone()
            .set_focus(app, Some(surface.into()), SERIAL_COUNTER.next_serial());
    };
    focus(&mut app, &display, 0);
    input.enable();
    input.set_cursor_rectangle(50, 80, 0, 20);
    input.commit();
    sync(&mut app, &mut display, &mut editor);
    let (old, rect) = app._seat.input_method().context().unwrap();
    assert_eq!(rect.unwrap().loc, (50, 80).into());
    let ime = &app.soft.fixture.as_ref().unwrap().ime;
    let method = ime.method().unwrap().clone();
    let wire = ime.connection().clone();
    method.delete_surrounding_text(2, 0);
    method.commit_string("a".into());
    wire.flush().unwrap();
    editor.events.clear();
    sync(&mut app, &mut display, &mut editor);
    assert!(editor.events.is_empty());
    method.commit(old);
    wire.flush().unwrap();
    sync(&mut app, &mut display, &mut editor);
    assert!(
        matches!(&editor.events[..], [DeleteSurroundingText{before_length:2,after_length:0},CommitString{text:Some(s)},Done{serial:1}] if s=="a")
    );

    method.set_preedit_string("e".into(), 1, 1);
    wire.flush().unwrap();
    sync(&mut app, &mut display, &mut editor);
    focus(&mut app, &display, 1);
    input.enable();
    input.commit();
    sync(&mut app, &mut display, &mut editor);
    let (new, rect) = app._seat.input_method().context().unwrap();
    assert!(rect.is_none());
    assert_ne!(old, new);
    editor.events.clear();
    method.commit_string("stale".into());
    method.commit(old);
    method.commit_string("fresh".into());
    method.commit(new);
    wire.flush().unwrap();
    sync(&mut app, &mut display, &mut editor);
    assert!(
        matches!(&editor.events[..], [CommitString{text:Some(s)},Done{serial:2}] if s=="fresh")
    );
}

#[test]
fn disconnect_releases_inset_and_does_not_replay_the_last_contact() {
    let mut display = Display::new().unwrap();
    let event_loop = EventLoop::try_new().unwrap();
    let mut app = new_app(&display.handle(), event_loop.handle());
    let (parent, child) = UnixDatagram::pair().unwrap();
    for generation in 0..2 {
        let (_control, stream) = transport::connect(&child).unwrap();
        let (peer, server) = transport::accept(&parent).unwrap();
        app.attach_keyboard(peer, server).unwrap();
        let mut ime = hearthspace_keyboard::KeyboardIme::connect(stream).unwrap();
        display.dispatch_clients(&mut app).unwrap();
        display.flush_clients().unwrap();
        ime.receive().unwrap();
        display.dispatch_clients(&mut app).unwrap();
        app.check_keyboard_peer();
        assert!(app.soft.peer.as_ref().unwrap().bound);
        assert!(!app.soft.visible);
        app.toggle_keyboard();
        assert!(app.soft.visible);
        let epoch = app.soft.epoch;
        app.soft
            .held
            .insert(("touch".into(), Some(generation).into()), true);
        drop(ime);
        display.dispatch_clients(&mut app).unwrap();
        app.check_keyboard_peer();
        assert!(app.soft.peer.is_none());
        assert!(!app.soft.visible);
        assert_ne!(epoch, app.soft.epoch);
        assert!(app.keyboard_up("touch", Some(generation).into()));
        assert!(!app.keyboard_up("touch", Some(generation).into()));
    }
}
