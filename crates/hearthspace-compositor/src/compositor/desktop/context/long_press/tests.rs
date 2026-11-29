use super::*;
use crate::compositor::{CalloopData, frame_callbacks::test_support::app::new_app};
use smithay::reexports::calloop::EventLoop;
use wayland_server::Display;

fn fixture() -> (App, Display<App>, EventLoop<'static, CalloopData>) {
    let display = Display::new().unwrap();
    let events = EventLoop::try_new().unwrap();
    let app = new_app(&display.handle(), events.handle());
    (app, display, events)
}
fn down(app: &mut App) -> Instant {
    app.touch_down(
        "screen",
        Some(0).into(),
        (400., 300.).into(),
        InputTime::now(),
    );
    app.flush_touch_frame("screen", InputTime::now());
    app.desktop
        .context
        .long_press
        .as_ref()
        .expect("pending canvas hold")
        .deadline
}
#[test]
fn stationary_hold_opens_once_at_contact_and_drains_up_without_a_click() {
    let (mut app, _display, _events) = fixture();
    let deadline = down(&mut app);
    app.maintain_desktop_long_press(deadline - Duration::from_millis(1));
    assert!(app.desktop.context.current.is_none());
    app.maintain_desktop_long_press(deadline);
    let generation = app.desktop.context.current.as_ref().unwrap().generation;
    assert_eq!(app.desktop.context.anchor, (400, 300).into());
    app.maintain_desktop_long_press(deadline + HOLD);
    app.touch_up("screen", Some(0).into(), InputTime::now());
    app.flush_touch_frame("screen", InputTime::now());
    assert_eq!(
        app.desktop.context.current.as_ref().unwrap().generation,
        generation
    );
    assert!(!app.touch_pointer_pressed);
    assert!(app.desktop.gesture.is_none());
    assert!(!app.desktop.context.suppress_release);
}
#[test]
fn early_release_keeps_ordinary_tap_without_opening_menu() {
    let (mut app, _display, _events) = fixture();
    let deadline = down(&mut app);
    app.touch_up("screen", Some(0).into(), InputTime::now());
    app.flush_touch_frame("screen", InputTime::now());
    app.maintain_desktop_long_press(deadline);
    assert!(app.desktop.context.current.is_none());
    assert!(!app.touch_pointer_pressed);
}
#[test]
fn drag_cancels_hold_even_if_contact_returns_to_origin() {
    let (mut app, _display, _events) = fixture();
    let deadline = down(&mut app);
    app.touch_motion(
        "screen",
        Some(0).into(),
        (408., 300.).into(),
        InputTime::now(),
    );
    app.touch_motion(
        "screen",
        Some(0).into(),
        (400., 300.).into(),
        InputTime::now(),
    );
    app.maintain_desktop_long_press(deadline);
    assert!(app.desktop.context.current.is_none());
}
#[test]
fn second_contact_cancels_hold_even_when_it_lifts_early() {
    let (mut app, _display, _events) = fixture();
    let deadline = down(&mut app);
    app.touch_down(
        "screen",
        Some(1).into(),
        (450., 300.).into(),
        InputTime::now(),
    );
    app.touch_up("screen", Some(1).into(), InputTime::now());
    app.maintain_desktop_long_press(deadline);
    assert!(app.desktop.context.current.is_none());
}
#[test]
fn device_removal_and_cancel_revoke_pending_menu() {
    let (mut app, _display, _events) = fixture();
    let deadline = down(&mut app);
    app.remove_touch_device("screen");
    app.maintain_desktop_long_press(deadline);
    assert!(app.desktop.context.current.is_none());
    let deadline = down(&mut app);
    app.touch_cancel("screen", Some(0).into(), InputTime::now());
    app.maintain_desktop_long_press(deadline);
    assert!(app.desktop.context.current.is_none());
}
#[test]
fn viewport_change_revokes_original_canvas_target() {
    let (mut app, _display, _events) = fixture();
    let deadline = down(&mut app);
    app.viewport_scale = 1.5;
    app.maintain_desktop_long_press(deadline);
    assert!(app.desktop.context.current.is_none());
}

#[test]
fn small_touch_jitter_keeps_original_menu_anchor() {
    let (mut app, _display, _events) = fixture();
    let deadline = down(&mut app);
    app.touch_motion(
        "screen",
        Some(0).into(),
        (403., 302.).into(),
        InputTime::now(),
    );
    app.flush_touch_frame("screen", InputTime::now());
    app.maintain_desktop_long_press(deadline);
    assert!(app.desktop.context.current.is_some());
    assert_eq!(app.desktop.context.anchor, (400, 300).into());
}

#[test]
fn reset_cancels_pending_hold_and_stale_up() {
    let (mut app, _display, _events) = fixture();
    let deadline = down(&mut app);
    app.cancel_input_gestures();
    app.maintain_desktop_long_press(deadline);
    app.touch_up("screen", Some(0).into(), InputTime::now());
    app.flush_touch_frame("screen", InputTime::now());
    assert!(app.desktop.context.current.is_none());
    assert!(!app.touch_pointer_pressed);
}
