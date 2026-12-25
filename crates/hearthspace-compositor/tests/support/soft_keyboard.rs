#[path = "soft_keyboard/emoji.rs"]
mod emoji;
#[path = "soft_keyboard/history.rs"]
mod history;
#[path = "soft_keyboard/ime.rs"]
mod ime;
#[cfg(feature = "xwayland")]
#[path = "soft_keyboard/x11.rs"]
mod x11;
use super::{
    navigation::{action, keys},
    shell_panels::{click, connect},
    *,
};
use hearthspace_keyboard_engine::Panel;
use std::os::unix::net::UnixDatagram;
const GREEN: [u8; 4] = [0x66, 0xcc, 0, 0xff];
fn next_panel(events: &UnixDatagram) -> Option<Panel> {
    loop {
        let event = super::shell_events::next_action(events).unwrap();
        if event["action"] == "keyboard" {
            let panel: Panel =
                serde_json::from_value::<Option<Panel>>(event["panel"].clone()).unwrap()?;
            if panel.hover.is_none()
                && !panel.menu
                && (panel.pressed.is_empty() || !panel.choices.is_empty())
            {
                return Some(panel);
            }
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
    assert_eq!((panel.width, panel.height), (1280, 344));
    client.add(panel.id.clone(), (1280, 344), (0, 0), [0xff, 0, 0, 0xff]);
    assert_eq!(client.focus(), Some(app));
    let before = client.keys().len();
    for key in ["Ctrl", "c"] {
        let c = panel.cells().into_iter().find(|c| c.key == key).unwrap();
        click(&compositor, c.x + c.w / 2., 456. + c.y + c.h / 2.);
    }
    assert_eq!(client.focus(), Some(app));
    assert_eq!(&client.keys()[before..], &[29, 46, 46, 29]);

    let before = client.keys().len();
    for command in [
        "touch-down test 1 100 777",
        "touch-down test 2 510 680",
        "touch-up test 1",
        "touch-up test 2",
        "touch-frame test",
    ] {
        action(&compositor, command);
    }
    assert_eq!(&client.keys()[before..], &[29, 46, 46, 29]);
    let before = client.keys().len();
    action(&compositor, "touch-down test 1 510 680");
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
    client.add(panel.id, (1280, 344), (0, 0), GREEN);
    click(&compositor, 1206., 485.);
    let emoji = next_panel(&events).unwrap();
    assert_eq!(emoji.page, hearthspace_keyboard_engine::Page::Emoji);
    click(&compositor, 388., 485.);
    assert_eq!(client.commits(), &["😀"]);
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
    client.add(panel.id, (1280, 344), (0, 0), GREEN);
    action(&compositor, "touch-down test 0 750 775");
    action(&compositor, "touch-motion test 0 788 775");
    action(&compositor, "touch-up test 0");
    assert_eq!(client.keys(), &[106, 106, 106, 106]);

    action(&compositor, "touch-down test 0 320 540");
    let mut accents = next_panel(&events).unwrap();
    while accents.choices.is_empty() {
        accents = next_panel(&events).unwrap();
    }
    assert!(accents.choices.starts_with('é'));
    assert_eq!(client.preview(), Some("e"));
    action(&compositor, "touch-motion test 0 248 485");
    assert_eq!(client.preview(), Some("é"));
    action(&compositor, "touch-up test 0");
    assert_eq!(client.commits(), &["é"]);
    assert_eq!(client.preview(), None);
    assert!(next_panel(&events).unwrap().choices.is_empty());

    action(&compositor, "touch-down test 0 320 540");
    click(&compositor, 32., 485.);
    click(&compositor, 90., 575.);
    let floating = next_panel(&events).unwrap();
    assert_eq!((floating.width, floating.height), (650, 355));
    client.add(floating.id, (650, 355), (0, 0), GREEN);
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
    client.add(panel.id, (1280, 344), (0, 0), GREEN);
    click(&compositor, 1248., 485.);
    while next_panel(&events).is_some() {}
    tap();
    // Use a manual toggle as a barrier. Reopening on the second tap would
    // produce an extra show and cause the toggle to close it instead.
    action(&compositor, "toggle-keyboard");
    let manual = next_panel(&events).unwrap();
    client.add(manual.id, (1280, 344), (0, 0), GREEN);
    click(&compositor, 64., 540.);
    assert_eq!(client.focus(), Some(app));
    assert_eq!(client.commits(), &["q"]);
    assert!(client.keys().is_empty());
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
    client.add(panel.id, (1280, 344), (0, 0), GREEN);
    click(&compositor, 32., 485.);
    click(&compositor, 110., 614.);
    let split = next_panel(&events).unwrap();
    assert_eq!(split.mode, hearthspace_keyboard_engine::Mode::Split);
    click(&compositor, 32., 485.);
    click(&compositor, 250., 570.);
    assert_eq!(next_panel(&events).unwrap().gap, split.gap + 1);

    // Holding the same Ctrl from two sources must emit only the outer pair.
    for command in [
        "key-down 29",
        "touch-down test 0 60 778",
        "touch-down test 1 1230 540",
        "touch-up test 1",
        "touch-up test 0",
    ] {
        action(&compositor, command);
    }
    assert_eq!(client.keys(), &[29, 25, 25]);
    action(&compositor, "key-up 29");
    assert_eq!(client.keys(), &[29, 25, 25, 29]);
    assert_eq!(client.focus(), Some(editor));

    action(&compositor, "touch-down test 0 1230 540");
    let second = client.add("org.example.Second".into(), (500, 300), (0, 0), GREEN);
    assert_eq!(client.focus(), Some(second));
    action(&compositor, "touch-up test 0");
    action(&compositor, "touch-down test 0 1230 540");
    client.destroy(second);
    action(&compositor, "touch-up test 0");
    assert_eq!(client.keys(), &[29, 25, 25, 29]);
    assert!(client.releases().is_empty());

    action(&compositor, "touch-down test 0 1230 540");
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
    client.add(panel.id, (1280, 344), (0, 0), GREEN);
    action(&compositor, "touch-down test 0 600 485");
    action(&compositor, "touch-motion test 0 480 485");
    action(&compositor, "touch-up test 0");
    assert_eq!(
        next_panel(&events).unwrap().page,
        hearthspace_keyboard_engine::Page::Media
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
    click(&compositor, 757., 485.);
    control("volume-mute");
    click(&compositor, 919., 485.);
    control("brightness-up");
    action(&compositor, "touch-down test 0 811 485");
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
    client.add(panel.id, (1280, 344), (0, 0), GREEN);
    let docked = sample(&mut client);
    assert!(docked.1 > original.1 + 150., "{docked:?} {original:?}");
    click(&compositor, 32., 485.);
    click(&compositor, 110., 614.);
    assert_eq!(
        next_panel(&events).unwrap().mode,
        hearthspace_keyboard_engine::Mode::Split
    );
    assert_eq!(sample(&mut client), docked);
    click(&compositor, 1248., 485.);
    while next_panel(&events).is_some() {}
    assert_eq!(sample(&mut client), original);
    assert_eq!(client.focus(), Some(app));
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}

#[test]
fn one_handed_swap_cancels_the_old_contact_and_remembers_the_side() {
    use hearthspace_keyboard_engine::Mode;
    let _guard = headless_test_guard();
    let mut compositor = HeadlessCompositor::spawn_with_size("1280x800");
    drop(compositor.wait_for_socket());
    let mut client = connect(&compositor);
    let app = client.add("org.example.Editor".into(), (1280, 800), (0, 0), GREEN);
    let events = UnixDatagram::bind(hearthspace_common::shell_event_socket_path(
        &compositor.command_socket_path,
    ))
    .unwrap();
    action(&compositor, "toggle-keyboard");
    let dock = next_panel(&events).unwrap();
    client.add(dock.id, (1280, 344), (0, 0), GREEN);
    click(&compositor, 32., 485.);
    click(&compositor, 82., 655.);
    let right = next_panel(&events).unwrap();
    assert_eq!(right.mode, Mode::OneHanded);
    assert!(!right.left);
    action(&compositor, "touch-down test 0 908 540");
    click(&compositor, 866., 628.);
    action(&compositor, "touch-up test 0");
    assert!(next_panel(&events).unwrap().left);
    assert!(client.keys().is_empty());
    click(&compositor, 25., 540.);
    assert_eq!(client.keys(), &[16, 16]);
    click(&compositor, 376., 485.);
    while next_panel(&events).is_some() {}
    action(&compositor, "toggle-keyboard");
    let restored = next_panel(&events).unwrap();
    assert!(restored.left);
    assert_eq!(restored.mode, Mode::OneHanded);
    assert_eq!(client.focus(), Some(app));
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}
