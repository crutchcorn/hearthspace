//! Associate native touch devices with physical outputs, then pin each contact sequence.
use std::collections::{HashMap, HashSet};

use smithay::{
    backend::input::TouchSlot,
    utils::{Logical, Point, Rectangle, Transform},
};

#[derive(Clone, Debug, PartialEq)]
pub(in crate::compositor) struct TouchOutput {
    pub name: String,
    pub live: smithay::output::Output,
    pub rect: Rectangle<i32, Logical>,
    pub physical_mm: (f64, f64),
    pub transform: Transform,
}

impl TouchOutput {
    pub fn location(&self, normalized: Point<f64, Logical>) -> Point<f64, Logical> {
        let point = self
            .transform
            .transform_point_in(normalized, &(1.0, 1.0).into());
        // A contact at the hardware's maximum must stay inside this output,
        // including when another monitor begins exactly at its right/bottom edge.
        let axis = |value: f64, size: i32| {
            (value.clamp(0.0, 1.0) * f64::from(size)).min(f64::from(size) - 0.000_001)
        };
        self.rect.loc.to_f64()
            + Point::from((
                axis(point.x, self.rect.size.w),
                axis(point.y, self.rect.size.h),
            ))
    }
}

#[derive(Default, PartialEq)]
pub(in crate::compositor) struct TouchDeviceInfo {
    pub syspath: Option<std::path::PathBuf>,
    pub output_hint: Option<String>,
    pub physical_mm: Option<(f64, f64)>,
}

#[derive(Default)]
struct Device {
    info: TouchDeviceInfo,
    bound_output: Option<String>,
}

struct Sequence {
    output: Option<TouchOutput>,
    slots: HashSet<TouchSlot>,
    cancelled: bool,
}

impl Sequence {
    fn current(&mut self, outputs: &[TouchOutput]) -> Option<TouchOutput> {
        if self.cancelled {
            return None;
        }
        let unchanged = self
            .output
            .as_ref()
            .is_some_and(|old| outputs.contains(old));
        self.cancelled = !unchanged;
        self.output.clone().filter(|_| unchanged)
    }
}

#[derive(Default)]
pub(in crate::compositor) struct TouchOutputs {
    devices: HashMap<String, Device>,
    sequences: HashMap<String, Sequence>,
}

impl TouchOutputs {
    #[cfg(any(feature = "udev", test))]
    pub fn register(&mut self, device: String, info: TouchDeviceInfo) {
        // A new libinput context on VT resume is not a physical unplug. Keep
        // the known association, but never trust a reused event number alone.
        if info.syspath.is_some()
            && self
                .devices
                .get(&device)
                .is_some_and(|old| old.info == info)
        {
            return;
        }
        self.devices.insert(
            device,
            Device {
                info,
                ..Default::default()
            },
        );
    }

    pub fn remove(&mut self, device: &str) {
        self.devices.remove(device);
        self.sequences.remove(device);
    }

    pub fn down(
        &mut self,
        device: &str,
        slot: TouchSlot,
        outputs: &[TouchOutput],
    ) -> Option<TouchOutput> {
        if !self.sequences.contains_key(device) {
            let mapping = self.devices.entry(device.to_owned()).or_default();
            let output = mapping.resolve(outputs).cloned();
            self.sequences.insert(
                device.to_owned(),
                Sequence {
                    cancelled: output.is_none(),
                    output,
                    slots: HashSet::new(),
                },
            );
        }
        let sequence = self.sequences.get_mut(device).unwrap();
        sequence.slots.insert(slot);
        sequence.current(outputs)
    }

    pub fn motion(&mut self, device: &str, outputs: &[TouchOutput]) -> Option<TouchOutput> {
        self.sequences.get_mut(device)?.current(outputs)
    }

    /// Nested backends do their own coordinate adaptation and have no entry here.
    pub fn up(&mut self, device: &str, slot: TouchSlot) -> bool {
        let Some(sequence) = self.sequences.get_mut(device) else {
            return true;
        };
        // Cancelled contacts still drain, without becoming a new tap elsewhere.
        let known = sequence.slots.remove(&slot);
        let deliver = !sequence.cancelled && known;
        if sequence.slots.is_empty() {
            self.sequences.remove(device);
        }
        deliver
    }

    pub fn cancel(&mut self, device: &str, slot: TouchSlot) {
        if let Some(sequence) = self.sequences.get_mut(device) {
            sequence.cancelled = true;
            if i32::from(slot) < 0 {
                sequence.slots.clear();
            } else {
                sequence.slots.remove(&slot);
            }
            if sequence.slots.is_empty() {
                self.sequences.remove(device);
            }
        }
    }

    pub fn changed_outputs(&mut self, outputs: &[TouchOutput]) -> Vec<String> {
        let mut cancelled = Vec::new();
        for (device, sequence) in &mut self.sequences {
            if !sequence.cancelled && sequence.current(outputs).is_none() {
                cancelled.push(device.clone());
            }
        }
        cancelled
    }

    pub fn reset_sequences(&mut self) {
        self.sequences.clear();
    }
}

impl Device {
    fn resolve<'a>(&mut self, outputs: &'a [TouchOutput]) -> Option<&'a TouchOutput> {
        if let Some(name) = self.bound_output.as_deref() {
            return outputs.iter().find(|output| output.name == name);
        }
        if let Some(hint) = self.info.output_hint.as_deref() {
            let matched = unique(outputs.iter().filter(|output| {
                output.name == hint
                    || hearthspace_common::output_identity::qualified_connector(&output.name)
                        == Some(hint)
            }));
            self.bound_output = matched.map(|output| output.name.clone());
            // An explicitly named but absent/ambiguous output must not fall back.
            return matched;
        }
        if let Some(size) = self.info.physical_mm {
            let matched = unique(
                outputs
                    .iter()
                    .filter(|output| same_size(size, output.physical_mm)),
            );
            if let Some(output) = matched {
                self.bound_output = Some(output.name.clone());
                return Some(output);
            }
        }
        // Preserve the single-output/unknown-device behavior when firmware gives
        // no unique association. Do not persist this guess across sequences.
        outputs.first()
    }
}

fn unique<'a>(mut candidates: impl Iterator<Item = &'a TouchOutput>) -> Option<&'a TouchOutput> {
    let first = candidates.next()?;
    candidates.next().is_none().then_some(first)
}

fn same_size(input: (f64, f64), output: (f64, f64)) -> bool {
    let close = |a: f64, b: f64| {
        a.is_finite() && b.is_finite() && a > 0.0 && b > 0.0 && (a - b).abs() / b <= 0.05
    };
    close(input.0, output.0) && close(input.1, output.1)
}

#[cfg(test)]
mod tests;
