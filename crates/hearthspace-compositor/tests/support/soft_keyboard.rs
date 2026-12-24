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
    click(&compositor, 210., 500.);
    let floating = next_panel(&events).unwrap();
    assert_eq!((floating.width, floating.height), (720, 320));
    client.add(floating.id, (720, 320), (0, 0), GREEN);
    action(&compositor, "touch-up test 0");
    assert_eq!(client.keys(), &[106, 106, 106, 106]);
    assert_eq!(client.focus(), Some(app));
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}

#[test]
fn already_editing_touch_opens_once_until_editing_ends() {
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
    let tap = || {
        for command in [
            "touch-down test 1 320 250",
            "touch-up test 1",
            "touch-frame test",
        ] {
            action(&compositor, command);
        }
    };
    tap();
    let panel = next_panel(&events).unwrap();
    client.add(panel.id, (1280, 320), (0, 0), GREEN);
    click(&compositor, 1216., 500.);
    assert!(next_panel(&events).is_none());
    tap();
    // Use a manual toggle as a barrier. Reopening on the second tap would
    // produce an extra show and cause the toggle to close it instead.
    action(&compositor, "toggle-keyboard");
    let manual = next_panel(&events).unwrap();
    client.add(manual.id, (1280, 320), (0, 0), GREEN);
    click(&compositor, 64., 640.);
    assert_eq!(client.focus(), Some(app));
    assert_eq!(client.keys(), &[16, 16]);
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}

#[test]
fn physical_ctrl_split_chords_and_retiring_targets_keep_ownership() {
    let _guard = headless_test_guard();
    let mut compositor = HeadlessCompositor::spawn_with_size("1280x800");
    drop(compositor.wait_for_socket());
    let mut client = connect(&compositor);
    let editor = client.add("org.example.First".into(), (1280, 800), (0, 0), GREEN);
    let events = UnixDatagram::bind(hearthspace_common::shell_event_socket_path(
        &compositor.command_socket_path,
    ))
    .unwrap();
    action(&compositor, "toggle-keyboard");
    let panel = next_panel(&events).unwrap();
    client.add(panel.id, (1280, 320), (0, 0), GREEN);
    click(&compositor, 320., 500.);
    let split = next_panel(&events).unwrap();
    assert_eq!(split.mode, hearthspace_common::soft_keyboard::Mode::Split);
    click(&compositor, 160., 548.);
    assert_eq!(next_panel(&events).unwrap().gap, split.gap + 1);

    // Holding the same Ctrl from two sources must emit only the outer pair.
    for command in [
        "key-down 29",
        "touch-down test 0 60 778",
        "touch-down test 1 1230 640",
        "touch-up test 1",
        "touch-up test 0",
    ] {
        action(&compositor, command);
    }
    assert_eq!(client.keys(), &[29, 25, 25]);
    action(&compositor, "key-up 29");
    assert_eq!(client.keys(), &[29, 25, 25, 29]);
    assert_eq!(client.focus(), Some(editor));

    action(&compositor, "touch-down test 0 1230 640");
    let second = client.add("org.example.Second".into(), (500, 300), (0, 0), GREEN);
    assert_eq!(client.focus(), Some(second));
    action(&compositor, "touch-up test 0");
    action(&compositor, "touch-down test 0 1230 640");
    client.destroy(second);
    action(&compositor, "touch-up test 0");
    assert_eq!(client.keys(), &[29, 25, 25, 29]);
    assert!(client.releases().is_empty());

    action(&compositor, "touch-down test 0 1230 640");
    let socket = compositor
        .runtime_dir
        .path()
        .join(format!("hearthspace-test-{}", std::process::id()));
    let mut locker = super::session_lock::lock_client::LockClient::connect(&socket);
    locker.wait_locked();
    locker.unlock();
    action(&compositor, "touch-up test 0");
    assert_eq!(client.keys(), &[29, 25, 25, 29]);
    assert!(client.releases().is_empty());
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}

#[test]
fn docked_controls_repeat_levels_and_leave_osd_above_keyboard() {
    use hearthspace_common::{CONTROL_OSD_APP_ID, SHELL_BAR_APP_ID};
    let _guard = headless_test_guard();
    let mut compositor = HeadlessCompositor::spawn_with_size("1280x800");
    drop(compositor.wait_for_socket());
    let mut client = connect(&compositor);
    let app = client.add("org.example.Player".into(), (1280, 800), (0, 0), GREEN);
    client.add(SHELL_BAR_APP_ID.into(), (1280, 54), (0, 0), GREEN);
    let events = UnixDatagram::bind(hearthspace_common::shell_event_socket_path(
        &compositor.command_socket_path,
    ))
    .unwrap();
    action(&compositor, "toggle-keyboard");
    let panel = next_panel(&events).unwrap();
    client.add(panel.id, (1280, 320), (0, 0), GREEN);
    click(&compositor, 1088., 500.);
    assert_eq!(
        next_panel(&events).unwrap().page,
        hearthspace_common::soft_keyboard::Page::Media
    );
    let control = |expected: &str| {
        loop {
            let event = super::shell_events::next_action(&events).unwrap();
            if event["action"] == "device-control" {
                assert_eq!(event["control"], expected);
                action(
                    &compositor,
                    format!("shell-event-accept {}", event["token"]),
                );
                break;
            }
        }
    };
    click(&compositor, 640., 640.);
    control("volume-mute");
    click(&compositor, 980., 594.);
    control("brightness-up");
    action(&compositor, "touch-down test 0 1000 640");
    control("volume-up");
    control("volume-up");
    action(&compositor, "touch-up test 0");
    client.add(CONTROL_OSD_APP_ID.into(), (300, 90), (8, 6), GREEN);
    super::device_controls::green_pixel(&compositor, 500, 380);
    assert_eq!(client.focus(), Some(app));
    assert!(client.keys().is_empty());
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}

#[test]
fn dock_reserves_space_and_restores_pointer_mapping_on_hide() {
    let _guard = headless_test_guard();
    let mut compositor = HeadlessCompositor::spawn_with_size("1280x800");
    drop(compositor.wait_for_socket());
    let mut client = connect(&compositor);
    let app = client.add("org.example.Editor".into(), (1280, 800), (0, 0), GREEN);
    let events = UnixDatagram::bind(hearthspace_common::shell_event_socket_path(
        &compositor.command_socket_path,
    ))
    .unwrap();
    let sample = |client: &mut super::canvas_map_client::MapClient| {
        click(&compositor, 640., 360.);
        let &(target, pos) = client.presses().last().unwrap();
        assert_eq!(target, app);
        pos
    };
    let original = sample(&mut client);
    action(&compositor, "toggle-keyboard");
    let panel = next_panel(&events).unwrap();
    client.add(panel.id, (1280, 320), (0, 0), GREEN);
    let docked = sample(&mut client);
    assert!(docked.1 > original.1 + 150., "{docked:?} {original:?}");
    click(&compositor, 320., 500.);
    assert_eq!(
        next_panel(&events).unwrap().mode,
        hearthspace_common::soft_keyboard::Mode::Split
    );
    assert_eq!(sample(&mut client), docked);
    click(&compositor, 1216., 500.);
    assert!(next_panel(&events).is_none());
    assert_eq!(sample(&mut client), original);
    assert_eq!(client.focus(), Some(app));
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}
