use super::*;

#[test]
fn backspace_consumes_one_fresh_public_grapheme_and_shortcuts_stay_physical() {
    let _guard = headless_test_guard();
    let mut compositor = HeadlessCompositor::spawn_with_size("1280x800");
    drop(compositor.wait_for_socket());
    let mut client = connect(&compositor);
    client.add("org.example.Editor".into(), (1280, 800), (0, 0), GREEN);
    client.editing(true);
    let events = UnixDatagram::bind(hearthspace_common::shell_event_socket_path(
        &compositor.command_socket_path,
    ))
    .unwrap();
    action(&compositor, "toggle-keyboard");
    let panel = next_panel(&events).unwrap();
    client.add(panel.id.clone(), (1280, 344), (0, 0), GREEN);
    let tap = |key: &str| {
        let c = panel.cells().into_iter().find(|c| c.key == key).unwrap();
        click(&compositor, c.x + c.w / 2., 456. + c.y + c.h / 2.);
    };
    tap("Back");
    client.context(true);
    tap("Back");
    assert_eq!(client.keys(), &[14, 14, 14, 14]);
    client.context(false);
    tap("Back");
    assert_eq!(client.deletions(), (&[(3, 0)][..], Some(3)));
    tap("Back");
    tap("Ctrl");
    tap("c");
    assert_eq!(client.keys(), &[14, 14, 14, 14, 14, 14, 29, 46, 46, 29]);
    action(&compositor, "key-down 29");
    tap("c");
    action(&compositor, "key-up 29");
    assert_eq!(&client.keys()[10..], &[29, 46, 46, 29]);
    assert!(client.commits().is_empty());
    client.typing_context("é teh", false);
    tap("Space");
    assert_eq!(client.commits(), &["the "]);
    assert_eq!(client.deletions().0, &[(3, 0), (3, 0)]);
    client.typing_context("é the ", false);
    tap("Back");
    assert_eq!(client.commits(), &["the ", "teh"]);
    assert_eq!(client.deletions().0, &[(3, 0), (3, 0), (4, 0)]);
    client.typing_context("teh", true);
    tap("Space");
    assert_eq!(client.commits(), &["the ", "teh", " "]);
    assert_eq!(client.deletions().0.len(), 3);
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}

#[test]
fn long_press_cancels_on_lift_away_or_new_field() {
    let _guard = headless_test_guard();
    let mut compositor = HeadlessCompositor::spawn_with_size("1280x800");
    drop(compositor.wait_for_socket());
    let mut client = connect(&compositor);
    client.add("org.example.Editor".into(), (1280, 800), (0, 0), GREEN);
    client.editing(true);
    let events = UnixDatagram::bind(hearthspace_common::shell_event_socket_path(
        &compositor.command_socket_path,
    ))
    .unwrap();
    action(&compositor, "toggle-keyboard");
    let panel = next_panel(&events).unwrap();
    client.add(panel.id, (1280, 344), (0, 0), GREEN);
    for change in [false, true] {
        action(&compositor, "touch-down test 0 320 540");
        while next_panel(&events).unwrap().choices.is_empty() {}
        assert_eq!(client.preview(), Some("e"));
        if change {
            action(&compositor, "touch-motion test 0 248 485");
            client.editing(false);
            client.editing(true);
        }
        action(&compositor, "touch-up test 0");
        if !change {
            assert_eq!(client.preview(), Some(""));
        }
        assert!(client.commits().is_empty());
    }
    click(&compositor, 64., 540.);
    assert_eq!(client.commits(), &["q"]);
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}

#[test]
fn predictive_edges_require_public_touch_and_unmodified_input() {
    let _guard = headless_test_guard();
    let mut compositor = HeadlessCompositor::spawn_with_size("1280x800");
    drop(compositor.wait_for_socket());
    let mut client = connect(&compositor);
    client.add("org.example.Editor".into(), (1280, 800), (0, 0), GREEN);
    client.editing(true);
    let events = UnixDatagram::bind(hearthspace_common::shell_event_socket_path(
        &compositor.command_socket_path,
    ))
    .unwrap();
    action(&compositor, "toggle-keyboard");
    let panel = next_panel(&events).unwrap();
    client.add(panel.id.clone(), (1280, 344), (0, 0), GREEN);

    let r = panel.cells().into_iter().find(|k| k.key == "r").unwrap();
    let x = r.x.ceil() as i32;
    let y = (456. + r.y + r.h / 2.) as i32;
    let touch = || {
        action(&compositor, format!("touch-down test 0 {x} {y}"));
        action(&compositor, "touch-up test 0");
    };
    client.typing_context("th", false);
    touch();
    assert_eq!(client.commits(), &["e"]);
    client.set_editor("th", false, true);
    touch();
    client.typing_context("th", true);
    touch();
    client.typing_context("th", false);
    click(&compositor, x.into(), y.into());
    assert_eq!(client.commits(), &["e", "r", "r", "r"]);
    client.typing_context("th", false);
    action(&compositor, "key-down 29");
    touch();
    action(&compositor, "key-up 29");
    assert_eq!(client.keys(), &[29, 19, 19, 29]);
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}

#[test]
fn swipe_commits_one_word_and_replaces_it_only_after_the_editor_echoes_it() {
    let _guard = headless_test_guard();
    let mut compositor = HeadlessCompositor::spawn_with_size("1280x800");
    drop(compositor.wait_for_socket());
    let mut client = connect(&compositor);
    client.add("org.example.Editor".into(), (1280, 800), (0, 0), GREEN);
    client.editing(true);
    let events = UnixDatagram::bind(hearthspace_common::shell_event_socket_path(
        &compositor.command_socket_path,
    ))
    .unwrap();
    client.typing_context("", false);
    action(&compositor, "toggle-keyboard");
    let panel = next_panel(&events).unwrap();
    client.add(panel.id.clone(), (1280, 344), (0, 0), GREEN);

    let gesture = || {
        for (i, ch) in "helo".chars().enumerate() {
            let k = panel
                .cells()
                .into_iter()
                .find(|c| c.key == ch.to_string())
                .unwrap();
            let x = (k.x + k.w * 0.5) as i32;
            let y = (456. + k.y + k.h * 0.5) as i32;
            let event = if i == 0 { "touch-down" } else { "touch-motion" };
            action(&compositor, format!("{event} test 0 {x} {y}"));
        }
        action(&compositor, "touch-up test 0");
    };
    gesture();
    assert_eq!(client.commits(), &["hello"]);
    client.typing_context("hello", false);
    let choices = loop {
        let p = next_panel(&events).unwrap();
        if !p.suggestions.is_empty() && p.trail.is_empty() {
            break p;
        }
    };
    let choice = &choices.suggestions[0];
    let k = choices
        .cells()
        .into_iter()
        .find(|c| c.key == format!("Suggest:{choice}"))
        .unwrap();
    click(&compositor, k.x + k.w / 2., 456. + k.y + k.h / 2.);
    assert_eq!(client.commits(), &["hello", choice.as_str()]);
    assert_eq!(client.deletions().0, &[(5, 0)]);
    client.reactivate_with_context("");
    gesture();
    assert_eq!(client.commits().last().unwrap(), "hello");
    client.set_editor("", false, true);
    gesture();
    assert_eq!(client.commits().len(), 3);
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}
