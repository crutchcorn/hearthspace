//! Exercise live output publication and ordinary relative pointer constraints.
use super::*;
use crate::compositor::{
    CalloopData, OutputDescriptor, frame_callbacks::test_support::app::new_app,
};
use smithay::{
    output::{PhysicalProperties, Subpixel},
    reexports::calloop::EventLoop,
};
use wayland_server::Display;

fn isolated(name: &str) -> bool {
    const MARKER: &str = "HEARTHSPACE_TEST_OUTPUT_REFLOW";
    if std::env::var(MARKER).as_deref() == Ok(name) {
        return false;
    }
    let runtime = tempfile::tempdir().unwrap();
    let result = std::process::Command::new("/usr/bin/timeout")
        .args(["--kill-after=2s", "30s"])
        .arg(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &format!("compositor::output::layout::pointer_tests::{name}"),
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
        result.status.success(),
        "{}\\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    true
}
fn descriptor(id: &str, width: i32, height: i32) -> OutputDescriptor {
    OutputDescriptor {
        name: id.into(),
        size: (width, height).into(),
        scale: 1.into(),
        refresh: 60_000,
        properties: PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "Test".into(),
            model: id.into(),
            serial_number: id.into(),
        },
    }
}
fn mode_transition(old_height: i32, new_height: i32) {
    let display: Display<crate::compositor::App> = Display::new().unwrap();
    let events: EventLoop<'static, CalloopData> = EventLoop::try_new().unwrap();
    let mut app = new_app(&display.handle(), events.handle());
    let saved = stacked(old_height);
    app.set_output_layout(saved);
    let sync = |app: &mut crate::compositor::App, height: i32| {
        app.sync_connector_outputs(
            &display.handle(),
            vec![
                descriptor("HDMI-A-2", height * 16 / 9, height),
                descriptor("eDP-1", 1920, 1080),
            ],
        );
        app.reconcile_pointer_after_output_geometry_change();
    };
    sync(&mut app, old_height);
    sync(&mut app, new_height);
    let lower = app
        .capture_outputs()
        .into_iter()
        .find(|o| o.name == "eDP-1")
        .unwrap();
    assert_eq!((lower.logical_x, lower.logical_y), (350, new_height));
    let above = f64::from(new_height) - 0.5;
    app.synthesize_pointer_motion_abs((500., above).into());
    app.synthesize_pointer_motion_rel((0., 1.).into());
    assert_eq!(
        app.pointer_location,
        (500., above + 1.).into(),
        "mouse could not cross into lower panel"
    );
    app.synthesize_pointer_motion_rel((0., -1.).into());
    assert_eq!(
        app.pointer_location,
        (500., above).into(),
        "mouse could not return to upper panel"
    );
    // Reverting a preview restores the original touching edges without a save.
    sync(&mut app, old_height);
    let lower = app
        .capture_outputs()
        .into_iter()
        .find(|o| o.name == "eDP-1")
        .unwrap();
    assert_eq!(lower.logical_y, old_height);
}
fn stacked(height: i32) -> OutputLayout {
    let row = |id: &str, width, height, x, y| hearthspace_ipc::MonitorConfig {
        id: id.into(),
        name: id.into(),
        width,
        height,
        scale: 1.into(),
        x,
        y,
    };
    OutputLayout::from_monitors(vec![
        row("HDMI-A-2", height * 16 / 9, height, 0, 0),
        row("eDP-1", 1920, 1080, 350, height),
    ])
}
#[test]
fn pointer_crosses_both_ways_after_native_resolution_shrink_and_revert() {
    if isolated("pointer_crosses_both_ways_after_native_resolution_shrink_and_revert") {
        return;
    }
    mode_transition(2160, 1080);
}
#[test]
fn pointer_crosses_both_ways_after_native_resolution_growth_and_revert() {
    if isolated("pointer_crosses_both_ways_after_native_resolution_growth_and_revert") {
        return;
    }
    mode_transition(1080, 2160);
}

#[test]
fn pointer_reaches_all_three_displays_after_center_display_moves_to_end() {
    if isolated("pointer_reaches_all_three_displays_after_center_display_moves_to_end") {
        return;
    }
    let display: Display<crate::compositor::App> = Display::new().unwrap();
    let events: EventLoop<'static, CalloopData> = EventLoop::try_new().unwrap();
    let mut app = new_app(&display.handle(), events.handle());
    let rows = [("A", 0), ("B", 300), ("C", 200)].map(|(id, x)| hearthspace_ipc::MonitorConfig {
        id: id.into(),
        name: id.into(),
        width: 100,
        height: 100,
        scale: 1.into(),
        x,
        y: 0,
    });
    app.set_output_layout(OutputLayout::from_monitors(rows.into()));
    app.sync_connector_outputs(
        &display.handle(),
        vec![
            descriptor("A", 100, 100),
            descriptor("B", 100, 100),
            descriptor("C", 100, 100),
        ],
    );
    app.reconcile_pointer_after_output_geometry_change();
    let outputs = app.capture_outputs();
    assert_eq!(
        outputs.iter().find(|o| o.name == "C").unwrap().logical_x,
        100
    );
    assert_eq!(
        outputs.iter().find(|o| o.name == "B").unwrap().logical_x,
        200
    );
    app.synthesize_pointer_motion_abs((99.5, 50.).into());
    app.synthesize_pointer_motion_rel((1., 0.).into());
    assert_eq!(app.pointer_location, (100.5, 50.).into());
    app.synthesize_pointer_motion_rel((100., 0.).into());
    assert_eq!(app.pointer_location, (200.5, 50.).into());
    app.synthesize_pointer_motion_rel((-101., 0.).into());
    assert_eq!(app.pointer_location, (99.5, 50.).into());
}
