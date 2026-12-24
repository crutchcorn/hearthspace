use super::*;
use xilem::masonry::testing::TestHarness;

#[test]
fn dragging_middle_monitor_to_right_closes_hole_and_commits_one_connected_layout() {
    let monitors = (0..3)
        .map(|i| MonitorConfig {
            id: format!("display-{i}"),
            name: format!("Display {i}"),
            width: 100,
            height: 100,
            scale: 1.into(),
            x: i * 100,
            y: 0,
        })
        .collect::<Vec<_>>();
    let widget = MonitorLayoutWidget::new(monitors.clone(), Some("display-1".into()));
    let mut harness = TestHarness::create_with_size(
        components::hearthspace_light_properties(),
        widget.prepare(),
        (400, 225),
    );
    let metrics = harness.root_widget().layout_metrics(Size::new(400., 225.));
    let start = metrics.rect(&monitors[1]).center();
    let mut destination = monitors[1].clone();
    destination.x = 300;
    let end = metrics.rect(&destination).center();
    harness.mouse_move(start);
    harness.mouse_button_press(Some(PointerButton::Primary));
    harness.mouse_move(end);
    assert!(harness.root_widget().drag.is_some());
    harness.mouse_button_release(Some(PointerButton::Primary));
    let widget = harness.root_widget();
    assert!(widget.drag.is_none());
    let after = &widget.monitors;
    assert_eq!(
        after[0].x + 100,
        after[2].x,
        "removing center display left a hole"
    );
    assert_eq!(
        after[2].x + 100,
        after[1].x,
        "moved display must join the right edge"
    );
    assert!(after.iter().all(|m| m.y == after[0].y));
    assert!(!crate::monitors::monitors_overlap(after));
    let mut commits = Vec::new();
    while let Some((action, _)) = harness.pop_action::<MonitorEditorAction>() {
        if let MonitorEditorAction::Drag {
            monitors,
            commit: true,
            ..
        } = action
        {
            commits.push(monitors);
        }
    }
    assert_eq!(commits.len(), 1);
    assert_eq!(commits[0], harness.root_widget().monitors);
    hearthspace_ipc::validate_display_layout(&commits[0]).unwrap();
}

#[test]
fn keyboard_move_of_middle_display_closes_the_old_hole() {
    use xilem::masonry::core::keyboard::{Key, NamedKey};
    let monitors = (0..3)
        .map(|i| MonitorConfig {
            id: format!("display-{i}"),
            name: format!("Display {i}"),
            width: 100,
            height: 100,
            scale: 1.into(),
            x: i * 100,
            y: 0,
        })
        .collect();
    let widget = MonitorLayoutWidget::new(monitors, Some("display-1".into()));
    let mut harness = TestHarness::create_with_size(
        components::hearthspace_light_properties(),
        widget.prepare(),
        (400, 225),
    );
    harness.press_tab_key(false);
    harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowLeft)));
    let widget = harness.root_widget();
    assert_eq!(widget.monitors[1].x + 100, widget.monitors[0].x);
    assert_eq!(widget.monitors[0].x + 100, widget.monitors[2].x);
    assert!(!crate::monitors::monitors_overlap(&widget.monitors));
    let Some((
        MonitorEditorAction::Drag {
            monitors,
            commit: true,
            ..
        },
        _,
    )) = harness.pop_action()
    else {
        panic!("keyboard move did not commit");
    };
    hearthspace_ipc::validate_display_layout(&monitors).unwrap();
    assert!(harness.pop_action::<MonitorEditorAction>().is_none());
}
