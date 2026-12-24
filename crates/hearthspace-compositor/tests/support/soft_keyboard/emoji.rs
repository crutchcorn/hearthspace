use super::*;

fn wait_grid(events: &UnixDatagram, query: &str, index: usize) -> Panel {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let panel = next_panel(events).expect("visible picker");
        if panel
            .emoji
            .as_ref()
            .is_some_and(|p| p.query == query && p.selected == index)
        {
            return panel;
        }
        assert!(Instant::now() < deadline);
    }
}

#[test]
fn shortcut_search_and_accept_keep_the_editor_focused_and_consume_key_pairs() {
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
    keys(&compositor, &[125, 52]);
    let panel = wait_grid(&events, "", 0);
    client.add(panel.id.clone(), (1280, 344), (0, 0), GREEN);
    assert_eq!(client.focus(), Some(app));
    assert_eq!(client.keys(), &[125, 125]);
    keys(&compositor, &[106]);
    wait_grid(&events, "", 1);
    for code in [19, 24, 46, 37, 18, 45, 14, 20] {
        keys(&compositor, &[code]);
    }
    let rocket = wait_grid(&events, "rocket", 0);
    assert_eq!(rocket.emoji.unwrap().results[0], "🚀");
    keys(&compositor, &[28]);
    assert_eq!(client.commits(), &["🚀"]);
    assert_eq!(client.keys(), &[125, 125]);
    assert_eq!(client.focus(), Some(app));
    while next_panel(&events).is_some() {}
    keys(&compositor, &[30]);
    assert_eq!(client.keys(), &[125, 125, 30, 30]);
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}

#[test]
fn escape_restores_the_visible_keyboard_without_committing() {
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
    let original = next_panel(&events).unwrap();
    client.add(original.id.clone(), (1280, 344), (0, 0), GREEN);
    keys(&compositor, &[125, 52]);
    wait_grid(&events, "", 0);
    keys(&compositor, &[1]);
    let panel = next_panel(&events).unwrap();
    assert_eq!(original.id, panel.id);
    assert!(panel.emoji.is_none());
    assert!(client.commits().is_empty());
    assert_eq!(client.keys(), &[125, 125]);
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}
