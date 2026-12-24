use super::*;
use crate::compositor::{ClientState, frame_callbacks::test_support::app::new_app};
use smithay::{
    reexports::calloop::EventLoop, utils::SERIAL_COUNTER,
    wayland::text_input::TextInputManagerState,
};
use wayland_client::{
    Proxy, WEnum,
    protocol::{wl_compositor::WlCompositor, wl_surface},
};
use wayland_protocols::wp::text_input::zv3::client::{
    zwp_text_input_manager_v3::ZwpTextInputManagerV3,
    zwp_text_input_v3::{self, ZwpTextInputV3},
};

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
        assert!(state.field.previous.is_none());
        state.update(Event::Done);
        assert_eq!(state.field.previous, expected.then_some(2));
    }
    state.update(Event::Activate);
    state.update(Event::SurroundingText {
        text: "é".into(),
        cursor: 2,
        anchor: 2,
    });
    state.update(Event::Done);
    assert!(!state.field.allow_context);
    assert!(state.field.previous.is_none());
    for (cursor, anchor) in [(2, 0), (1, 1), (5, 5), (0, 0)] {
        state.pending.surrounding("é", cursor, anchor);
        assert!(state.pending.previous.is_none());
    }
}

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
    app.connect_keyboard_ime(&mut display).unwrap();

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
        app.sync_ime();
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
    let ime = app.soft.ime.as_ref().unwrap();
    let method = ime.state.method.clone().unwrap();
    let wire = ime.connection.clone();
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
