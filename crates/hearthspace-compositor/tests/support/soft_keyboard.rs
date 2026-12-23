use super::{
    navigation::{action, keys},
    shell_panels::{click, connect},
    *,
};
use hearthspace_common::soft_keyboard::Panel;
use std::os::unix::net::UnixDatagram;
const GREEN: [u8; 4] = [0x66, 0xcc, 0, 0xff];
fn next_panel(events: &UnixDatagram) -> Option<Panel> {
    loop {
        let event = super::shell_events::next_action(events).unwrap();
        if event["action"] == "keyboard" {
            return serde_json::from_value(event["panel"].clone()).unwrap();
        }
    }
}
#[test]
fn soft_keyboard_keeps_app_focus_and_routes_sticky_ctrl_c() {
    let _guard = headless_test_guard();
    let mut compositor = HeadlessCompositor::spawn_with_size("1280x800");
    drop(compositor.wait_for_socket());
    let mut client = connect(&compositor);
    let app = client.add("org.example.Editor".into(), (1280, 800), (0, 0), GREEN);
    let events = UnixDatagram::bind(hearthspace_common::shell_event_socket_path(
        &compositor.command_socket_path,
    ))
    .unwrap();
    keys(&compositor, &[125, 66]);
    let panel = next_panel(&events).unwrap();
    assert_eq!((panel.width, panel.height), (1280, 320));
    client.add(panel.id.clone(), (1280, 320), (0, 0), [0xff, 0, 0, 0xff]);
    assert_eq!(client.focus(), Some(app));
    let before = client.keys().len();
    for key in ["Ctrl", "c"] {
        let rows = panel.rows();
        let (y, row) = rows
            .iter()
            .enumerate()
            .find(|(_, r)| r.iter().any(|name| name == key))
            .unwrap();
        let x = row.iter().position(|name| name == key).unwrap();
        click(
            &compositor,
            (x as f64 + 0.5) * 1280. / row.len() as f64,
            480. + (y as f64 + 0.5) * 320. / rows.len() as f64,
        );
    }
    assert_eq!(client.focus(), Some(app));
    assert_eq!(&client.keys()[before..], &[29, 46, 46, 29]);

    let before = client.keys().len();
    for command in [
        "touch-down test 1 100 777",
        "touch-down test 2 448 732",
        "touch-up test 1",
        "touch-up test 2",
        "touch-frame test",
    ] {
        action(&compositor, command);
    }
    assert_eq!(&client.keys()[before..], &[29, 46, 46, 29]);
    let before = client.keys().len();
    action(&compositor, "touch-down test 1 448 732");
    action(&compositor, "toggle-keyboard");
    action(&compositor, "touch-up test 1");
    action(&compositor, "touch-frame test");
    assert_eq!(client.keys().len(), before);
    assert!(client.presses().is_empty());
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}

#[test]
fn touch_activation_commits_emoji_and_disable_dismisses() {
    let _guard = headless_test_guard();
    let mut compositor = HeadlessCompositor::spawn_with_size("1280x800");
    drop(compositor.wait_for_socket());
    let mut client = connect(&compositor);
    let app = client.add("org.example.Editor".into(), (1280, 800), (0, 0), GREEN);
    let events = UnixDatagram::bind(hearthspace_common::shell_event_socket_path(
        &compositor.command_socket_path,
    ))
    .unwrap();
    for command in [
        "touch-down test 1 320 250",
        "touch-up test 1",
        "touch-frame test",
    ] {
        action(&compositor, command);
    }
    client.editing(true);
    let panel = next_panel(&events).unwrap();
    client.add(panel.id, (1280, 320), (0, 0), GREEN);
    click(&compositor, 960., 500.);
    let emoji = next_panel(&events).unwrap();
    assert_eq!(emoji.page, hearthspace_common::soft_keyboard::Page::Emoji);
    click(&compositor, 64., 580.);
    assert_eq!(client.commits(), &[emoji.rows()[2][0].clone()]);
    assert_eq!(client.focus(), Some(app));
    client.editing(false);
    while next_panel(&events).is_some() {}
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}

#[test]
fn space_drag_long_press_and_mode_changes_own_the_whole_contact() {
    let _guard = headless_test_guard();
    let mut compositor = HeadlessCompositor::spawn_with_size("1280x800");
    drop(compositor.wait_for_socket());
    let mut client = connect(&compositor);
    let app = client.add("org.example.Editor".into(), (1280, 800), (0, 0), GREEN);
    client.editing(true);
    let events = UnixDatagram::bind(hearthspace_common::shell_event_socket_path(
        &compositor.command_socket_path,
    ))
    .unwrap();
    action(&compositor, "toggle-keyboard");
    let panel = next_panel(&events).unwrap();
    client.add(panel.id, (1280, 320), (0, 0), GREEN);
    action(&compositor, "touch-down test 0 750 775");
    action(&compositor, "touch-motion test 0 788 775");
    action(&compositor, "touch-up test 0");
    assert_eq!(client.keys(), &[106, 106, 106, 106]);

    action(&compositor, "touch-down test 0 320 640");
    let accents = next_panel(&events).unwrap();
    assert!(accents.choices.starts_with('é'));
    action(&compositor, "touch-motion test 0 80 548");
    action(&compositor, "touch-up test 0");
    assert_eq!(client.commits(), &["é"]);
    assert!(next_panel(&events).unwrap().choices.is_empty());

    action(&compositor, "touch-down test 0 320 640");
    click(&compositor, 448., 500.);
    let full = next_panel(&events).unwrap();
    assert_eq!(full.height, 800);
    client.add(full.id, (1280, 800), (0, 0), GREEN);
    action(&compositor, "touch-up test 0");
    assert_eq!(client.keys(), &[106, 106, 106, 106]);
    assert_eq!(client.focus(), Some(app));
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}
