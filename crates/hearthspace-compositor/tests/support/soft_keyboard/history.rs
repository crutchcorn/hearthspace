use super::*;

fn wait_panel(events: &UnixDatagram, condition: impl Fn(&Panel) -> bool) -> Panel {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let panel = next_panel(events).expect("visible keyboard");
        if condition(&panel) {
            return panel;
        }
        assert!(Instant::now() < deadline);
    }
}

#[test]
fn physical_and_virtual_history_preserve_focus_and_paste_only_on_accept() {
    let _guard = headless_test_guard();
    let mut compositor = HeadlessCompositor::spawn_with_size("1280x800");
    drop(compositor.wait_for_socket());
    let mut client = connect(&compositor);
    let app = client.add("org.example.Editor".into(), (1280, 800), (0, 0), GREEN);
    let events = UnixDatagram::bind(hearthspace_common::shell_event_socket_path(
        &compositor.command_socket_path,
    ))
    .unwrap();
    action(&compositor, "clipboard-set 6669727374");
    action(&compositor, "clipboard-set 7365636f6e64");
    keys(&compositor, &[125, 46]);
    let panel = wait_panel(&events, |p| p.history.is_some());
    assert_eq!(
        panel
            .history
            .as_ref()
            .unwrap()
            .rows
            .iter()
            .map(|r| r.1.as_str())
            .collect::<Vec<_>>(),
        ["second", "first"]
    );
    client.add(panel.id.clone(), (1280, 344), (0, 0), GREEN);
    assert_eq!(client.focus(), Some(app));
    let before = client.keys().len();
    keys(&compositor, &[108]);
    wait_panel(&events, |p| {
        p.history.as_ref().is_some_and(|h| h.selected == 1)
    });
    keys(&compositor, &[28]);
    assert_eq!(&client.keys()[before..], &[29, 47, 47, 29]);
    assert!(next_panel(&events).is_none());
    keys(&compositor, &[125, 66]);
    let panel = next_panel(&events).unwrap();
    client.add(panel.id.clone(), (1280, 344), (0, 0), GREEN);
    let tap = |p: &Panel, key: &str| {
        let c = p.cells().into_iter().find(|c| c.key == key).unwrap();
        click(&compositor, c.x + c.w / 2., 456. + c.y + c.h / 2.);
    };
    tap(&panel, "History");
    let page = wait_panel(&events, |p| p.history.is_some());
    let entries = &page.history.as_ref().unwrap().rows;
    assert_eq!(entries[0].1, "first");
    let before = client.keys().len();
    tap(&page, &format!("Clip:{}", entries[1].0));
    wait_panel(&events, |p| p.history.is_none());
    assert_eq!(&client.keys()[before..], &[29, 47, 47, 29]);
    tap(&panel, "History");
    let page = wait_panel(&events, |p| p.history.is_some());
    assert_eq!(page.history.as_ref().unwrap().rows[0].1, "second");
    tap(&page, "Clear all");
    wait_panel(&events, |p| {
        p.history.as_ref().is_some_and(|h| h.rows.is_empty())
    });
    let before = client.keys().len();
    keys(&compositor, &[1]);
    wait_panel(&events, |p| p.history.is_none());
    assert_eq!(client.keys().len(), before);
    assert_eq!(client.focus(), Some(app));
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}

#[test]
fn clean_paste_waits_for_release_and_cancels_on_replacement() {
    let _guard = headless_test_guard();
    let mut compositor = HeadlessCompositor::spawn_with_size("1280x800");
    drop(compositor.wait_for_socket());
    let mut client = connect(&compositor);
    client.add("org.example.Editor".into(), (1280, 800), (0, 0), GREEN);
    client.editing(true);
    action(&compositor, "clipboard-set 6f6c64");
    for code in [29, 56, 47] {
        action(&compositor, format!("key-down {code}"));
    }
    assert!(client.commits().is_empty());
    action(
        &compositor,
        "clipboard-set 68747470733a2f2f612e62632f3f75746d5f783d31",
    );
    for code in [47, 56, 29] {
        action(&compositor, format!("key-up {code}"));
    }
    assert!(client.commits().is_empty());
    keys(&compositor, &[29, 56, 47]);
    assert_eq!(client.commits(), &["https://a.bc/"]);
    assert!(!client.keys().contains(&47));
    keys(&compositor, &[29, 42, 47]);
    assert!(client.keys().contains(&47));
    assert_eq!(client.commits(), &["https://a.bc/"]);
    action(&compositor, "quit");
    wait_for_exit(&mut compositor.child);
}
