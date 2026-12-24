//! Real layout input and connector lifecycle; no physical KMS device is substituted.
use super::*;
mod guides;
use crate::compositor::{
    CalloopData, OutputDescriptor, frame_callbacks::test_support::app::new_app,
};
use hearthspace_common::frame_layout::LayoutTarget;
use smithay::{
    output::{PhysicalProperties, Subpixel},
    reexports::calloop::EventLoop,
};
use wayland_server::Display;

fn isolated(name: &str) -> bool {
    const MARKER: &str = "HEARTHSPACE_WIDGET_OUTPUT_TEST";
    if std::env::var(MARKER).as_deref() == Ok(name) {
        return false;
    }
    let runtime = tempfile::tempdir().unwrap();
    let output = std::process::Command::new("/usr/bin/timeout")
        .args(["--kill-after=2s", "30s"])
        .arg(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &format!("compositor::layout_editor::input::output_tests::{name}"),
            "--test-threads=1",
        ])
        .env_clear()
        .env(MARKER, name)
        .env("HOME", runtime.path())
        .env("XDG_RUNTIME_DIR", runtime.path())
        .env(
            "HEARTHSPACE_COMMAND_SOCKET",
            runtime.path().join("control.sock"),
        )
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    true
}

fn sync_outputs(app: &mut App, names: &[&str]) {
    let descriptors = names
        .iter()
        .map(|name| OutputDescriptor {
            name: (*name).into(),
            properties: PhysicalProperties {
                size: (300, 200).into(),
                subpixel: Subpixel::Unknown,
                make: "Widget test".into(),
                model: (*name).into(),
                serial_number: (*name).into(),
            },
            size: (800, 600).into(),
            scale: 1.into(),
            refresh: 60_000,
        })
        .collect();
    app.sync_connector_outputs(&app.display_handle.clone(), descriptors);
}

fn outputs(app: &mut App, names: &[&str]) {
    sync_outputs(app, names);
    app.reconcile_layout_editor();
}

fn begin(app: &mut App, output: &str, target: LayoutTarget) {
    app.open_layout_editor().unwrap();
    let target = Target {
        output: output.into(),
        target,
    };
    let rect = app.frame_placed(&target).unwrap().rect;
    let start = Point {
        x: rect.x + 10.,
        y: rect.y + 10.,
    };
    app.pointer_location = (start.x, start.y).into();
    app.layout_editor.session.as_mut().unwrap().selected = Some(target.clone());
    let original_placement = app.target_placement(&target);
    app.layout_editor.drag = Some(Drag {
        target,
        start,
        rect,
        moved: false,
        interrupted: false,
        original_vertical: false,
        original_placement,
        edge: None,
        layouts: app.layout_editor.layouts.clone(),
        outputs: app.layout_output_geometry(),
        popup_epoch: app.layout_editor.popup_epoch,
        positions: Vec::new(),
    });
}

#[test]
fn widget_crosses_screen_boundary_without_a_preview_jump_and_attaches_to_destination() {
    if isolated("widget_crosses_screen_boundary_without_a_preview_jump_and_attaches_to_destination")
    {
        return;
    }
    let display = Display::<App>::new().unwrap();
    let event_loop = EventLoop::<CalloopData>::try_new().unwrap();
    let mut app = new_app(&display.handle(), event_loop.handle());
    outputs(&mut app, &["A", "B"]);
    let target = LayoutTarget::widget(app.layout_editor.layouts["A"].widget_id("wifi").unwrap());
    app.layout_editor
        .layouts
        .get_mut("A")
        .unwrap()
        .set_placement(
            &target,
            ObjectPlacement::Canvas {
                x: Some(700.),
                y: Some(200.),
                width: None,
                height: None,
            },
        );
    app.reconcile_layout_editor();
    let neighbor = app.layout_editor.layouts["B"].clone();
    begin(&mut app, "A", target.clone());
    for x in [790., 799., 800., 801., 820.] {
        app.pointer_location = (x, 210.).into();
        assert!(app.layout_pointer_motion());
        let drag = app.layout_editor.drag.as_ref().unwrap();
        let placed = app.frame_placed(&drag.target).unwrap();
        assert!((placed.rect.x - (x - 10.)).abs() < 0.01);
        assert_eq!(
            app.layout_drag_output(drag),
            if x < 800. { "A" } else { "B" }
        );
    }
    app.pointer_location = (1200., 12.).into();
    app.layout_pointer_motion();
    app.layout_pointer_button(0x110, ButtonState::Released);
    assert!(
        app.layout_editor.layouts["A"]
            .widget_kind(&target.id)
            .is_none()
    );
    assert_eq!(
        app.layout_editor.layouts["B"].widget_kind(&target.id),
        Some("wifi")
    );
    assert!(app.layout_editor.layouts["B"].placement(&target).is_frame());
    assert_eq!(
        app.layout_editor
            .session
            .as_ref()
            .unwrap()
            .selected
            .as_ref()
            .unwrap()
            .output,
        "B"
    );
    for instance in neighbor.widgets.instances() {
        assert_eq!(
            app.layout_editor.layouts["B"].widgets.get(instance.id()),
            Some(instance)
        );
    }
}

#[test]
fn disconnect_during_drag_restores_both_layouts_and_later_release_cannot_move_a_copy() {
    if isolated("disconnect_during_drag_restores_both_layouts_and_later_release_cannot_move_a_copy")
    {
        return;
    }
    let display = Display::<App>::new().unwrap();
    let event_loop = EventLoop::<CalloopData>::try_new().unwrap();
    let mut app = new_app(&display.handle(), event_loop.handle());
    outputs(&mut app, &["A", "B"]);
    let before = app.layout_editor.layouts.clone();
    let target = LayoutTarget::widget(before["B"].widget_id("wifi").unwrap());
    begin(&mut app, "B", target);
    app.pointer_location = (300., 300.).into();
    app.layout_pointer_motion();
    assert_ne!(app.layout_editor.layouts, before);
    outputs(&mut app, &["A"]);
    assert!(app.layout_editor.drag.is_none());
    assert_eq!(app.layout_editor.layouts, before);
    app.layout_pointer_button(0x110, ButtonState::Released);
    outputs(&mut app, &["B", "A"]);
    assert_eq!(app.layout_editor.layouts, before);
    // Serialization is the same boundary used by the session layout store.
    let encoded = serde_json::to_string(&app.layout_editor.layouts).unwrap();
    let restored: BTreeMap<String, FrameLayout> = serde_json::from_str(&encoded).unwrap();
    assert_eq!(restored, before);
}

#[test]
fn a_group_can_cross_outputs_and_keep_its_members_when_the_destination_has_the_same_group_name() {
    if isolated(
        "a_group_can_cross_outputs_and_keep_its_members_when_the_destination_has_the_same_group_name",
    ) {
        return;
    }
    let display = Display::<App>::new().unwrap();
    let event_loop = EventLoop::<CalloopData>::try_new().unwrap();
    let mut app = new_app(&display.handle(), event_loop.handle());
    outputs(&mut app, &["A", "B"]);
    let target = LayoutTarget::new(TargetKind::Group, "system");
    let members = app.layout_editor.layouts["A"].groups["system"]
        .members
        .clone();
    // Keep the existing group away from the intended drop; dropping onto it
    // would correctly merge rather than preserve two separate groups.
    app.layout_editor
        .layouts
        .get_mut("B")
        .unwrap()
        .set_placement(
            &target,
            ObjectPlacement::Canvas {
                x: Some(900.),
                y: Some(300.),
                width: None,
                height: None,
            },
        );
    app.reconcile_layout_editor();
    let neighbor = app.layout_editor.layouts["B"].groups["system"].clone();
    begin(&mut app, "A", target);
    app.pointer_location = (1200., 12.).into();
    app.layout_pointer_motion();
    app.layout_pointer_button(0x110, ButtonState::Released);
    assert!(!app.layout_editor.layouts["A"].groups.contains_key("system"));
    let destination = &app.layout_editor.layouts["B"];
    assert_eq!(destination.groups["system"], neighbor);
    let moved = destination
        .groups
        .values()
        .find(|group| group.members == members)
        .unwrap();
    assert_ne!(moved.id, "system");
    for member in &members {
        assert!(destination.widget_kind(&member.id).is_some());
        assert!(
            app.layout_editor.layouts["A"]
                .widget_kind(&member.id)
                .is_none()
        );
    }
    assert_eq!(destination.validate(), Ok(()));
    assert_eq!(app.layout_editor.layouts["A"].validate(), Ok(()));
}

#[test]
fn a_background_widget_keeps_its_layer_when_dropped_on_another_screen_canvas() {
    if isolated("a_background_widget_keeps_its_layer_when_dropped_on_another_screen_canvas") {
        return;
    }
    let display = Display::<App>::new().unwrap();
    let event_loop = EventLoop::<CalloopData>::try_new().unwrap();
    let mut app = new_app(&display.handle(), event_loop.handle());
    outputs(&mut app, &["A", "B"]);
    let target = LayoutTarget::widget(app.layout_editor.layouts["A"].widget_id("wifi").unwrap());
    app.layout_editor
        .layouts
        .get_mut("A")
        .unwrap()
        .set_placement(
            &target,
            ObjectPlacement::Background {
                x: Some(700.),
                y: Some(200.),
                width: Some(54.),
                height: Some(54.),
            },
        );
    app.reconcile_layout_editor();
    begin(&mut app, "A", target.clone());
    app.pointer_location = (1100., 310.).into();
    app.layout_pointer_motion();
    app.layout_pointer_button(0x110, ButtonState::Released);
    assert_eq!(
        app.layout_editor.layouts["B"].placement(&target),
        ObjectPlacement::Background {
            x: Some(1090.),
            y: Some(300.),
            width: Some(54.),
            height: Some(54.),
        }
    );
    assert!(
        app.layout_editor.layouts["A"]
            .widget_kind(&target.id)
            .is_none()
    );
}

#[test]
fn unplug_and_release_in_one_dispatch_restore_the_committed_arrangement() {
    if isolated("unplug_and_release_in_one_dispatch_restore_the_committed_arrangement") {
        return;
    }
    let display = Display::<App>::new().unwrap();
    let event_loop = EventLoop::<CalloopData>::try_new().unwrap();
    let mut app = new_app(&display.handle(), event_loop.handle());
    outputs(&mut app, &["A", "B"]);
    let before = app.layout_editor.layouts.clone();
    let target = LayoutTarget::widget(before["B"].widget_id("wifi").unwrap());
    begin(&mut app, "B", target);
    app.pointer_location = (300., 300.).into();
    app.layout_pointer_motion();
    assert_ne!(app.layout_editor.layouts, before);
    sync_outputs(&mut app, &["A"]);
    // Deliberately deliver the release before the next layout reconciliation.
    assert!(app.layout_pointer_button(0x110, ButtonState::Released));
    assert!(app.layout_editor.drag.is_none());
    assert_eq!(app.layout_editor.layouts, before);
    app.reconcile_layout_editor();
    assert_eq!(app.layout_editor.layouts, before);
}

#[test]
fn unplug_and_same_name_replug_before_reconciliation_cannot_commit_the_old_drag() {
    if isolated("unplug_and_same_name_replug_before_reconciliation_cannot_commit_the_old_drag") {
        return;
    }
    let display = Display::<App>::new().unwrap();
    let event_loop = EventLoop::<CalloopData>::try_new().unwrap();
    let mut app = new_app(&display.handle(), event_loop.handle());
    outputs(&mut app, &["A", "B"]);
    let before = app.layout_editor.layouts.clone();
    let target = LayoutTarget::widget(before["B"].widget_id("wifi").unwrap());
    begin(&mut app, "B", target);
    let geometry = app.layout_output_geometry();
    app.pointer_location = (300., 300.).into();
    app.layout_pointer_motion();
    sync_outputs(&mut app, &["A"]);
    sync_outputs(&mut app, &["A", "B"]);
    assert_eq!(app.layout_output_geometry(), geometry);
    assert!(app.layout_pointer_button(0x110, ButtonState::Released));
    assert!(app.layout_editor.drag.is_none());
    assert_eq!(app.layout_editor.layouts, before);
}
