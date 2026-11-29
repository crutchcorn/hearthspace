//! Libinput keeps sequence ownership; this adapter applies saved device policy.
use std::{collections::HashMap, ffi::OsStr};

use hearthspace_ipc::{InputSettings, PointerDeviceKind};
use smithay::{
    backend::input::Device as _,
    reexports::{
        input::{ClickMethod, Device, DeviceCapability},
        udev,
    },
};
use tracing::{debug, warn};

struct PointerDevice {
    device: Device,
    kind: PointerDeviceKind,
}

#[derive(Default)]
pub(super) struct InputDevices(HashMap<String, PointerDevice>);

impl InputDevices {
    pub(super) fn add(&mut self, device: Device, settings: InputSettings) {
        let Some(kind) = device_kind(&device) else {
            return;
        };
        let id = device.id();
        let mut pointer = PointerDevice { device, kind };
        pointer.apply(settings);
        self.0.insert(id, pointer);
    }

    pub(super) fn remove(&mut self, id: &str) {
        self.0.remove(id);
    }

    pub(super) fn apply(&mut self, settings: InputSettings) {
        for pointer in self.0.values_mut() {
            pointer.apply(settings);
        }
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }
}

fn device_kind(device: &Device) -> Option<PointerDeviceKind> {
    if !device.has_capability(DeviceCapability::Pointer) {
        return None;
    }
    let syspath = device.syspath()?;
    let metadata = udev::Device::from_syspath(&syspath).ok()?;
    if metadata.property_value("ID_INPUT_TOUCHPAD") == Some(OsStr::new("1")) {
        Some(PointerDeviceKind::Touchpad)
    } else if metadata.property_value("ID_INPUT_MOUSE") == Some(OsStr::new("1")) {
        Some(PointerDeviceKind::Mouse)
    } else {
        None
    }
}

impl PointerDevice {
    fn apply(&mut self, settings: InputSettings) {
        if self.kind == PointerDeviceKind::Touchpad {
            let method = if settings.two_finger_right_click {
                ClickMethod::Clickfinger
            } else {
                ClickMethod::ButtonAreas
            };
            let methods = self.device.config_click_methods();
            if methods.contains(&method)
                && let Err(error) = self.device.config_click_set_method(method)
            {
                warn!(device = %self.device.id(), ?error, ?method, "failed to apply touchpad click method");
            }
        }
        let natural_scroll = settings.natural_scroll(self.kind);
        if self.device.config_scroll_has_natural_scroll()
            && let Err(error) = self
                .device
                .config_scroll_set_natural_scroll_enabled(natural_scroll)
        {
            warn!(device = %self.device.id(), ?error, "failed to apply pointer scrolling direction");
        }
        debug!(device = %self.device.id(), kind = %self.kind, ?settings, "applied native pointer preferences");
    }
}
