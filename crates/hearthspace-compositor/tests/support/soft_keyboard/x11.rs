use super::super::navigation::{Editors, query, wait_windows};
use super::*;
use smithay::reexports::x11rb::{self, protocol::xproto::ConnectionExt};

#[test]
fn gtk_receives_emoji_and_following_letters() {
    let _guard = headless_test_guard();
    let mut compositor = HeadlessCompositor::spawn_with_size("1280x800");
    drop(compositor.wait_for_socket());
    let deadline = Instant::now() + Duration::from_secs(12);
    let display = loop {
        if let Some(display) = query(&compositor, "status")["xwayland_display"].as_str() {
            break display.to_owned();
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(20));
    };
    let (x11, _) = x11rb::connect(Some(&display)).unwrap();
    let mapping = || {
        x11.get_keyboard_mapping(8, 248)
            .unwrap()
            .reply()
            .unwrap()
            .keysyms
    };
    let original = mapping();
    let mut client = connect(&compositor);
    let path = compositor.runtime_dir.path();
    let input = path.join("input");
    let output = path.join("output");
    std::fs::write(&input, "").unwrap();
    let editor = Command::new(env!("CARGO_BIN_EXE_hearthspace-clipboard-test"))
        .env("XDG_RUNTIME_DIR", path)
        .env("DISPLAY", &display)
        .env("GDK_BACKEND", "x11")
        .env("GTK_A11Y", "none")
        .env("GSETTINGS_BACKEND", "memory")
        .env("GDK_DEBUG", "no-portals")
        .env("GIO_USE_VFS", "local")
        .env_remove("XAUTHORITY")
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .env_remove("WAYLAND_DISPLAY")
        .args(["--title", "Keyboard editor", "--input-file"])
        .arg(input)
        .arg("--output-file")
        .arg(&output)
        .spawn()
        .unwrap();
    let _editors = Editors(vec![editor]);
    wait_windows(&compositor, |ws| {
        ws.iter()
            .any(|w| w["title"] == "Keyboard editor" && w["focused"] == true)
    });
    let events = UnixDatagram::bind(hearthspace_common::shell_event_socket_path(
        &compositor.command_socket_path,
    ))
    .unwrap();
    action(&compositor, "toggle-keyboard");
    let panel = next_panel(&events).unwrap();
    client.add(panel.id.clone(), (1280, 344), (0, 0), GREEN);
    let tap = |panel: &Panel, name: &str| {
        let c = panel.cells().into_iter().find(|c| c.key == name).unwrap();
        click(&compositor, c.x + c.w / 2., 456. + c.y + c.h / 2.);
    };
    tap(&panel, "q");
    tap(&panel, "Emoji");
    let emoji = Panel {
        page: hearthspace_keyboard_engine::Page::Emoji,
        ..panel.clone()
    };
    tap(&emoji, "😀");
    tap(&emoji, "😃");
    tap(&emoji, "😀");
    tap(&emoji, "Emoji");
    tap(&panel, "a");
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let state = std::fs::read(&output)
            .ok()
            .and_then(|s| serde_json::from_slice::<serde_json::Value>(&s).ok())
            .unwrap_or_default();
        if state["text"].as_str().unwrap_or_default().ends_with('a') || Instant::now() >= deadline {
            assert_eq!(state["text"], "q😀😃😀a", "{state}");
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while mapping() != original {
        assert!(
            Instant::now() < deadline,
            "X11 keymap did not recover after idle"
        );
        thread::sleep(Duration::from_millis(25));
    }
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}
