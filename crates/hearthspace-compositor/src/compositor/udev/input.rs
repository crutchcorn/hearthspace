use smithay::{
    backend::{
        input::{Device, DeviceCapability, Event, InputEvent, KeyboardKeyEvent},
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        session::{Session, libseat::LibSeatSession},
    },
    reexports::{
        calloop::{LoopHandle, RegistrationToken},
        input::{ClickMethod, Libinput},
    },
};
use tracing::{debug, info, trace, warn};

use super::{UdevBackendState, native_shortcuts::NativeAction, udev_backend_mut};
use crate::compositor::{CalloopData, handle_input_event};

impl UdevBackendState {
    fn native_shortcut(&mut self, event: &InputEvent<LibinputInputBackend>) -> NativeAction {
        match event {
            InputEvent::Keyboard { event } => self.native_shortcuts.key(
                &event.device().id(),
                event.key_code().into(),
                event.state(),
            ),
            InputEvent::DeviceRemoved { device } => {
                self.native_shortcuts.remove_device(&device.id());
                NativeAction::Forward
            }
            _ => NativeAction::Forward,
        }
    }
}

pub(super) fn insert_libinput_source(
    handle: &LoopHandle<'static, CalloopData>,
    session: LibSeatSession,
    seat_name: &str,
) -> Result<RegistrationToken, Box<dyn std::error::Error>> {
    let mut context = Libinput::new_with_udev(LibinputSessionInterface::from(session));
    context
        .udev_assign_seat(seat_name)
        .map_err(|()| format!("failed to assign libinput to seat {seat_name}"))?;
    let source = LibinputInputBackend::new(context);
    let token = handle.insert_source(source, |mut event, _, data| {
        let Some(backend) = udev_backend_mut(data) else {
            return;
        };
        if !backend.session_active {
            trace!("input event ignored while native session is paused");
            return;
        }
        backend.input_event_count += 1;
        log_input_event(&event);
        configure_click_method(&mut event);
        // Recovery shortcuts must bypass search's pending-key buffer, shell
        // overlays, client grabs, and the lock screen. Only native events reach
        // this path; nested/headless input cannot switch the host's VT.
        match backend.native_shortcut(&event) {
            NativeAction::Forward => {
                register_touchscreen(&mut data.state, &event);
                handle_input_event(&mut data.state, event);
            }
            NativeAction::Consume => {}
            NativeAction::SwitchVt(vt) => {
                info!(vt, "native virtual terminal switch requested");
                if let Err(error) = backend.session.change_vt(vt) {
                    warn!(vt, %error, "native virtual terminal switch failed");
                }
            }
            NativeAction::Exit => {
                info!("native emergency exit chord pressed; stopping compositor event loop");
                data.running = false;
            }
        }
    })?;
    info!(seat = seat_name, "native libinput source registered");
    Ok(token)
}

fn configure_click_method(event: &mut InputEvent<LibinputInputBackend>) {
    let InputEvent::DeviceAdded { device } = event else {
        return;
    };
    let methods = device.config_click_methods();
    if !methods.contains(&ClickMethod::Clickfinger) {
        return;
    }
    // Configure each new libinput device, including hotplug and VT recreation.
    // Libinput owns finger classification and keeps the button stable until release.
    match device.config_click_set_method(ClickMethod::Clickfinger) {
        Ok(()) => info!(device = %device.id(), name = %Device::name(device),
            "enabled finger-count touchpad clicking"),
        Err(error) => warn!(device = %device.id(), name = %Device::name(device), ?error,
            "failed to enable finger-count touchpad clicking"),
    }
}

fn log_input_event(event: &InputEvent<LibinputInputBackend>) {
    match event {
        InputEvent::DeviceAdded { device } => {
            debug!(name = ?device.name(), "input device added");
        }
        InputEvent::DeviceRemoved { device } => {
            debug!(name = ?device.name(), "input device removed");
        }
        InputEvent::Keyboard { .. } => trace!("input keyboard event"),
        InputEvent::PointerMotion { .. } => trace!("input relative pointer motion event"),
        InputEvent::PointerMotionAbsolute { .. } => trace!("input absolute pointer motion event"),
        InputEvent::PointerButton { .. } => trace!("input pointer button event"),
        InputEvent::PointerAxis { .. } => trace!("input pointer axis event"),
        InputEvent::GesturePinchBegin { .. }
        | InputEvent::GesturePinchUpdate { .. }
        | InputEvent::GesturePinchEnd { .. } => trace!("input pinch gesture event"),
        InputEvent::GestureSwipeBegin { .. }
        | InputEvent::GestureSwipeUpdate { .. }
        | InputEvent::GestureSwipeEnd { .. } => trace!("input swipe gesture event"),
        InputEvent::GestureHoldBegin { .. } | InputEvent::GestureHoldEnd { .. } => {
            trace!("input hold gesture has no compositor binding");
        }
        InputEvent::TouchDown { .. } => trace!("input touch down event"),
        InputEvent::TouchMotion { .. } => trace!("input touch motion event"),
        InputEvent::TouchUp { .. } => trace!("input touch up event"),
        InputEvent::TouchCancel { .. } => trace!("input touch cancel event"),
        InputEvent::TouchFrame { .. } => trace!("input touch frame event"),
        InputEvent::TabletToolAxis { .. }
        | InputEvent::TabletToolProximity { .. }
        | InputEvent::TabletToolTip { .. }
        | InputEvent::TabletToolButton { .. } => {
            debug!("input tablet event ignored until native tablet handling is needed");
        }
        InputEvent::SwitchToggle { .. } => {
            debug!("input switch event ignored until native switch handling is needed");
        }
        InputEvent::Special(_) => debug!("backend-specific input event ignored"),
    }
}

fn register_touchscreen(
    state: &mut crate::compositor::App,
    event: &InputEvent<LibinputInputBackend>,
) {
    if let InputEvent::DeviceAdded { device } = event
        && Device::has_capability(device, DeviceCapability::Touch)
    {
        let info = crate::compositor::input::TouchDeviceInfo {
            syspath: Device::syspath(device),
            output_hint: device.output_name().map(|name| name.into_owned()),
            physical_mm: device.size(),
        };
        info!(device = %device.id(), name = %Device::name(device),
            output_hint = ?info.output_hint, physical_mm = ?info.physical_mm,
            "registered native touchscreen output metadata");
        state.touch_outputs.register(device.id(), info);
    }
}
