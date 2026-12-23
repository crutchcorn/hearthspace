//! Exercise real input dispatch and the selection gesture; replace only hardware events.
use super::*;
use crate::compositor::{
    CalloopData, OutputDescriptor,
    frame_callbacks::test_support::app::new_app,
    input::{TouchDeviceInfo, handle_input_event},
    output::OutputLayout,
};
use smithay::{
    backend::input::*,
    output::{PhysicalProperties, Subpixel},
    reexports::calloop::EventLoop,
};
use wayland_server::Display;

// Real App gestures notify the shell. Keep those notifications away from the
// desktop running the test suite without mutating its process-wide environment.
fn isolated(name: &str) -> bool {
    const MARKER: &str = "HEARTHSPACE_TEST_TOUCH_OUTPUT";
    if std::env::var(MARKER).as_deref() == Ok(name) {
        return false;
    }
    let runtime = tempfile::tempdir().unwrap();
    let output = std::process::Command::new("/usr/bin/timeout")
        .args(["--kill-after=2s", "30s"])
        .arg(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &format!("compositor::desktop::touch_output_tests::{name}"),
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
        "isolated touch test failed: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    true
}

#[derive(Debug, PartialEq, Eq, Hash)]
struct Screen;
impl Device for Screen {
    fn id(&self) -> String {
        "touchscreen".into()
    }
    fn name(&self) -> String {
        "310 x 170mm touchscreen".into()
    }
    fn has_capability(&self, cap: DeviceCapability) -> bool {
        cap == DeviceCapability::Touch
    }
    fn usb_id(&self) -> Option<(u32, u32)> {
        None
    }
    fn syspath(&self) -> Option<std::path::PathBuf> {
        None
    }
}
#[derive(Debug)]
struct Hardware;
#[derive(Debug)]
struct Sample(f64, f64);
impl Event<Hardware> for Sample {
    fn time(&self) -> InputTime {
        InputTime::now()
    }
    fn device(&self) -> Screen {
        Screen
    }
}
impl TouchEvent<Hardware> for Sample {
    fn slot(&self) -> TouchSlot {
        Some(0).into()
    }
}
impl AbsolutePositionEvent<Hardware> for Sample {
    fn x(&self) -> f64 {
        self.0
    }
    fn y(&self) -> f64 {
        self.1
    }
    fn x_transformed(&self, width: i32) -> f64 {
        self.0 * f64::from(width)
    }
    fn y_transformed(&self, height: i32) -> f64 {
        self.1 * f64::from(height)
    }
}
impl TouchDownEvent<Hardware> for Sample {}
impl TouchMotionEvent<Hardware> for Sample {}
impl TouchUpEvent<Hardware> for Sample {}
impl TouchFrameEvent<Hardware> for Sample {}
impl InputBackend for Hardware {
    type Device = Screen;
    type KeyboardKeyEvent = UnusedEvent;
    type PointerAxisEvent = UnusedEvent;
    type PointerButtonEvent = UnusedEvent;
    type PointerMotionEvent = UnusedEvent;
    type PointerMotionAbsoluteEvent = UnusedEvent;
    type GestureSwipeBeginEvent = UnusedEvent;
    type GestureSwipeUpdateEvent = UnusedEvent;
    type GestureSwipeEndEvent = UnusedEvent;
    type GesturePinchBeginEvent = UnusedEvent;
    type GesturePinchUpdateEvent = UnusedEvent;
    type GesturePinchEndEvent = UnusedEvent;
    type GestureHoldBeginEvent = UnusedEvent;
    type GestureHoldEndEvent = UnusedEvent;
    type TouchCancelEvent = UnusedEvent;
    type TabletToolAxisEvent = UnusedEvent;
    type TabletToolProximityEvent = UnusedEvent;
    type TabletToolTipEvent = UnusedEvent;
    type TabletToolButtonEvent = UnusedEvent;
    type SwitchToggleEvent = UnusedEvent;
    type SpecialEvent = UnusedEvent;
    type TouchDownEvent = Sample;
    type TouchMotionEvent = Sample;
    type TouchUpEvent = Sample;
    type TouchFrameEvent = Sample;
}
struct Fixture {
    app: App,
    display: Display<App>,
    _events: EventLoop<'static, CalloopData>,
}
fn descriptor(name: &str, size: (i32, i32), mm: (i32, i32)) -> OutputDescriptor {
    OutputDescriptor {
        name: name.into(),
        size: size.into(),
        scale: 1.into(),
        refresh: 60_000,
        properties: PhysicalProperties {
            size: mm.into(),
            subpixel: Subpixel::Unknown,
            make: "Test".into(),
            model: name.into(),
            serial_number: name.into(),
        },
    }
}
impl Fixture {
    fn new() -> Self {
        let display = Display::new().unwrap();
        let events = EventLoop::try_new().unwrap();
        let mut app = new_app(&display.handle(), events.handle());
        app.sync_connector_outputs(
            &display.handle(),
            vec![
                descriptor("HDMI-A-2@gpu", (3840, 2160), (708, 399)),
                descriptor("eDP-1@gpu", (1920, 1080), (309, 174)),
            ],
        );
        let mut fixture = Self {
            app,
            display,
            _events: events,
        };
        fixture.layout(350);
        fixture.app.touch_outputs.register(
            "touchscreen".into(),
            TouchDeviceInfo {
                output_hint: None,
                physical_mm: Some((310.0, 170.0)),
                ..Default::default()
            },
        );
        fixture
    }
    fn layout(&mut self, x: i32) {
        let row = |name: &str, width, height, x, y| hearthspace_ipc::MonitorConfig {
            id: name.into(),
            name: name.into(),
            width,
            height,
            scale: 1.into(),
            x,
            y,
        };
        self.app.set_output_layout(OutputLayout::from_monitors(vec![
            row("HDMI-A-2@gpu", 3840, 2160, 0, 0),
            row("eDP-1@gpu", 1920, 1080, x, 2160),
        ]));
        self.app.reconcile_pointer_after_output_geometry_change();
    }
    fn send(&mut self, event: InputEvent<Hardware>) {
        handle_input_event(&mut self.app, event);
        handle_input_event(
            &mut self.app,
            InputEvent::<Hardware>::TouchFrame {
                event: Sample(0., 0.),
            },
        );
    }
    fn drag(&mut self) {
        self.send(InputEvent::TouchDown {
            event: Sample(0.25, 0.4),
        });
        self.send(InputEvent::TouchMotion {
            event: Sample(0.5, 0.6),
        });
    }
    fn selection(&self) -> Rectangle<f64, Logical> {
        let Some(Gesture::Marquee { start, current, .. }) = &self.app.desktop.gesture else {
            panic!("touch did not start a canvas selection")
        };
        geometry::rectangle(*start, *current)
    }
    fn released(&self) {
        assert!(self.app.desktop.gesture.is_none());
        assert!(!self.app.touch_pointer_pressed);
        assert!(self.app.pressed_pointer_buttons.is_empty());
        assert!(!self.app.pointer.is_grabbed());
    }
}
#[test]
fn canvas_touch_selection_stays_on_lower_panel_with_upper_primary() {
    if isolated("canvas_touch_selection_stays_on_lower_panel_with_upper_primary") {
        return;
    }
    let mut f = Fixture::new();
    assert_eq!(f.app.primary_output_name(), Some("HDMI-A-2@gpu"));
    f.drag();
    assert_eq!(
        f.selection(),
        Rectangle::new((830., 2592.).into(), (480., 216.).into())
    );
    f.send(InputEvent::TouchUp {
        event: Sample(0.5, 0.6),
    });
    f.released();
}
#[test]
fn primary_change_consumes_held_canvas_touch_and_fresh_drag_still_uses_panel() {
    if isolated("primary_change_consumes_held_canvas_touch_and_fresh_drag_still_uses_panel") {
        return;
    }
    let mut f = Fixture::new();
    f.drag();
    let before = f.selection();
    f.app.sync_connector_outputs(
        &f.display.handle(),
        vec![
            descriptor("eDP-1@gpu", (1920, 1080), (309, 174)),
            descriptor("HDMI-A-2@gpu", (3840, 2160), (708, 399)),
        ],
    );
    f.app.reconcile_pointer_after_output_geometry_change();
    f.send(InputEvent::TouchMotion {
        event: Sample(0.5, 0.6),
    });
    // Output reconciliation already interrupts canvas gestures. Retain that
    // contract: no late motion/release may create a selection on the new primary.
    f.released();
    f.send(InputEvent::TouchUp {
        event: Sample(0.5, 0.6),
    });
    f.released();
    f.drag();
    assert_eq!(f.selection(), before);
    f.send(InputEvent::TouchUp {
        event: Sample(0.5, 0.6),
    });
    f.released();
}
#[test]
fn rearrangement_cancels_canvas_touch_and_drain_cannot_start_another_selection() {
    if isolated("rearrangement_cancels_canvas_touch_and_drain_cannot_start_another_selection") {
        return;
    }
    let mut f = Fixture::new();
    f.drag();
    f.layout(100);
    f.released();
    f.send(InputEvent::TouchMotion {
        event: Sample(0.8, 0.9),
    });
    f.released();
    f.send(InputEvent::TouchUp {
        event: Sample(0.8, 0.9),
    });
    f.released();
    f.drag();
    assert_eq!(
        f.selection(),
        Rectangle::new((580., 2592.).into(), (480., 216.).into())
    );
    f.send(InputEvent::TouchUp {
        event: Sample(0.5, 0.6),
    });
    f.released();
}
