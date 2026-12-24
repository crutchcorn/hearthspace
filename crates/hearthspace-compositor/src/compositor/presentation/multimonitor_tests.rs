//! Real committed surfaces exercise output placement, input and focus policy.
use super::*;
use crate::compositor::{
    HitTarget, OutputDescriptor,
    input::policy::{Action, Phase, Source},
    output::OutputLayout,
    switcher::SwitcherSource,
};
use crate::geometry::CanvasPoint;
use hearthspace_ipc::{MonitorConfig, command::CanvasTool};
use smithay::{
    backend::input::{ButtonState, KeyState},
    output::{PhysicalProperties, Subpixel},
};

fn isolated(name: &str) -> bool {
    const MARKER: &str = "HEARTHSPACE_TEST_FOCUSED_OUTPUTS";
    if std::env::var(MARKER).as_deref() == Ok(name) {
        return false;
    }
    let runtime = tempfile::tempdir().unwrap();
    let result = std::process::Command::new("/usr/bin/timeout")
        .args(["--kill-after=2s", "30s"])
        .arg(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &format!("compositor::presentation::multimonitor_tests::{name}"),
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
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    true
}

mod client;
mod fixture;
use fixture::Fixture;

fn fixture(two_outputs: bool) -> (Fixture, u64, u64) {
    let mut f = Fixture::new();
    let names = if two_outputs {
        vec!["A", "B"]
    } else {
        vec!["A"]
    };
    let monitors = names
        .iter()
        .enumerate()
        .map(|(i, name)| MonitorConfig {
            id: (*name).into(),
            name: (*name).into(),
            width: 800,
            height: 600,
            scale: 1.into(),
            x: if i == 0 { 0 } else { 100 },
            y: i as i32 * 600,
        })
        .collect();
    f.app
        .set_output_layout(OutputLayout::from_monitors(monitors));
    let descriptors = names
        .iter()
        .map(|name| OutputDescriptor {
            name: (*name).into(),
            size: (800, 600).into(),
            scale: 1.into(),
            refresh: 60_000,
            properties: PhysicalProperties {
                size: (300, 200).into(),
                subpixel: Subpixel::Unknown,
                make: "Focused output test".into(),
                model: (*name).into(),
                serial_number: (*name).into(),
            },
        })
        .collect();
    let dh = f.app.display_handle.clone();
    f.app.sync_connector_outputs(&dh, descriptors);
    let max_id = f.window(800, 600);
    let maximized = index(&f.app, max_id);
    f.app.windows[maximized].position = CanvasPoint {
        x: 100,
        y: if two_outputs { 700 } else { 0 },
    };
    let other_id = f.window(200, 120);
    let other = index(&f.app, other_id);
    f.app.windows[other].position = CanvasPoint { x: 200, y: 200 };
    let root = f.app.windows[maximized].surface.wl_surface().unwrap();
    f.app.set_keyboard_focus_to_window(maximized, root);
    f.app.set_window_maximized(max_id, true).unwrap();
    (f, max_id, other_id)
}

fn index(app: &App, id: u64) -> usize {
    app.windows.iter().position(|w| w.id == id).unwrap()
}

fn assert_client(app: &mut App, id: u64, screen: (f64, f64), local: (f64, f64)) {
    let i = index(app, id);
    let expected = app.windows[i].surface.wl_surface().unwrap();
    let Some(HitTarget::Client {
        window_index,
        surface,
        surface_location,
    }) = app.hit_test(screen.into())
    else {
        panic!("no client at {screen:?}");
    };
    assert_eq!(app.windows[window_index].id, id);
    assert_eq!(surface, expected);
    assert_eq!(
        smithay::utils::Point::from(screen) - surface_location,
        local.into()
    );
    app.synthesize_pointer_motion_abs(screen.into());
    assert_eq!(app.pointer.current_focus(), Some(expected));
}

fn click_client(f: &mut Fixture, surface: usize) {
    f.client.buttons.clear();
    f.app.synthesize_pointer_button(272, ButtonState::Pressed);
    f.app.synthesize_pointer_button(272, ButtonState::Released);
    f.sync();
    use wayland_client::protocol::wl_pointer::ButtonState::{Pressed, Released};
    assert_eq!(
        f.client.buttons,
        vec![
            (f.surfaces[surface].clone(), 272, Pressed),
            (f.surfaces[surface].clone(), 272, Released),
        ]
    );
}

#[test]
fn lower_output_maximize_and_fullscreen_receive_surface_local_input() {
    if isolated("lower_output_maximize_and_fullscreen_receive_surface_local_input") {
        return;
    }
    let (mut f, id, _) = fixture(true);
    assert_eq!(
        f.app
            .presentation_output_rect(index(&f.app, id))
            .unwrap()
            .loc,
        (100, 600).into()
    );
    assert_client(&mut f.app, id, (160., 620.), (60., 20.));
    click_client(&mut f, 0);
    f.app.set_window_fullscreen(id, true, None).unwrap();
    assert_client(&mut f.app, id, (780., 1140.), (680., 540.));
    click_client(&mut f, 0);
}

#[test]
fn canvas_navigation_on_other_output_keeps_maximized_geometry_and_input() {
    if isolated("canvas_navigation_on_other_output_keeps_maximized_geometry_and_input") {
        return;
    }
    let (mut f, id, other) = fixture(true);
    let before = f.app.base_window_screen_bounds(index(&f.app, id));
    let floating = f.app.base_window_screen_bounds(index(&f.app, other));
    f.app.synthesize_pointer_motion_abs((650., 400.).into());
    assert!(
        f.app
            .interaction_allowed(Action::CanvasGesture, Source::Touch, Phase::Begin)
    );
    f.app.select_canvas_tool(CanvasTool::Pan).unwrap();
    assert!(f.app.windows[index(&f.app, id)].presentation.focused_view);
    // The selected tool owns an actual press/motion/release on the upper canvas.
    let offset = f.app.viewport_offset;
    f.app.synthesize_pointer_button(272, ButtonState::Pressed);
    assert!(f.app.canvas_pan_captured());
    f.app.synthesize_pointer_motion_rel((100., 50.).into());
    f.app.synthesize_pointer_button(272, ButtonState::Released);
    assert!(!f.app.canvas_pan_captured());
    assert_eq!(
        f.app.viewport_offset,
        CanvasPoint {
            x: offset.x - 100,
            y: offset.y - 50
        }
    );
    f.app.pan_viewport_to(150, -200).unwrap();
    f.app.zoom_viewport_to(0.8).unwrap();
    let animation = f.app.viewport_animation.take().unwrap();
    f.app.viewport_offset = animation.to_offset;
    f.app.viewport_scale = animation.to_scale;
    assert_eq!(f.app.base_window_screen_bounds(index(&f.app, id)), before);
    assert_ne!(
        f.app.base_window_screen_bounds(index(&f.app, other)),
        floating
    );
    assert_client(&mut f.app, id, (160., 620.), (60., 20.));
    click_client(&mut f, 0);
}

#[test]
fn wheel_over_pinned_display_stays_with_client_but_other_display_can_zoom() {
    if isolated("wheel_over_pinned_display_stays_with_client_but_other_display_can_zoom") {
        return;
    }
    let (mut f, id, _) = fixture(true);
    f.app.synthesize_pointer_motion_abs((160., 620.).into());
    f.app.synthesize_key(125, KeyState::Pressed);
    f.app.synthesize_axis(0., -120.);
    assert!(f.app.viewport_animation.is_none());
    f.app.synthesize_pointer_motion_abs((650., 400.).into());
    f.app.synthesize_axis(0., -120.);
    assert!(f.app.viewport_animation.as_ref().unwrap().to_scale > 1.);
    f.app.synthesize_key(125, KeyState::Released);
    assert!(f.app.windows[index(&f.app, id)].presentation.focused_view);
}

#[test]
fn activating_second_maximized_display_keeps_both_output_presentations() {
    if isolated("activating_second_maximized_display_keeps_both_output_presentations") {
        return;
    }
    let (mut f, id, other) = fixture(true);
    f.app.focus_window(other).unwrap();
    f.app.set_window_maximized(other, true).unwrap();
    assert!(f.app.windows[index(&f.app, id)].presentation.focused_view);
    assert!(
        f.app.windows[index(&f.app, other)]
            .presentation
            .focused_view
    );
    f.app.focus_window(id).unwrap();
    assert!(
        f.app.windows[index(&f.app, other)]
            .presentation
            .focused_view
    );
    assert_eq!(
        f.app
            .presentation_output_rect(index(&f.app, other))
            .unwrap()
            .loc,
        (0, 0).into()
    );
    assert_eq!(
        f.app
            .presentation_output_rect(index(&f.app, id))
            .unwrap()
            .loc,
        (100, 600).into()
    );
}

#[test]
fn alt_tab_to_other_output_retains_maximize_and_existing_visible_placement() {
    if isolated("alt_tab_to_other_output_retains_maximize_and_existing_visible_placement") {
        return;
    }
    let (mut f, id, other) = fixture(true);
    let pinned = f.app.base_window_screen_bounds(index(&f.app, id));
    let floating = f.app.base_window_screen_bounds(index(&f.app, other));
    let viewport = f.app.viewport_offset;
    f.app.synthesize_pointer_motion_abs((500., 900.).into());
    for state in [KeyState::Pressed, KeyState::Released] {
        if state == KeyState::Pressed {
            f.app.synthesize_key(56, state);
        }
        f.app.synthesize_key(15, state);
    }
    assert_eq!(f.app.window_switcher_selected_id(), Some(other));
    f.app.synthesize_key(56, KeyState::Released);
    assert_eq!(f.app.focused_normal_window_id, Some(other));
    assert!(f.app.windows[index(&f.app, id)].presentation.focused_view);
    assert_eq!(f.app.base_window_screen_bounds(index(&f.app, id)), pinned);
    assert_eq!(
        f.app.base_window_screen_bounds(index(&f.app, other)),
        floating
    );
    assert_eq!(f.app.viewport_offset, viewport);
    f.app.reset_window_switcher();
}

#[test]
fn single_output_switching_still_leaves_focused_view_and_blocks_canvas_navigation() {
    if isolated("single_output_switching_still_leaves_focused_view_and_blocks_canvas_navigation") {
        return;
    }
    let (mut f, id, other) = fixture(false);
    assert!(f.app.pan_viewport_to(150, -200).is_err());
    f.app
        .cycle_window_switcher(SwitcherSource::Keyboard, false)
        .unwrap();
    assert_eq!(f.app.window_switcher_selected_id(), Some(other));
    f.app
        .finish_window_switcher(SwitcherSource::Keyboard, false);
    assert!(!f.app.windows[index(&f.app, id)].presentation.focused_view);
    assert!(f.app.windows[index(&f.app, id)].presentation.maximized);
    assert_eq!(f.app.focused_normal_window_id, Some(other));
}
