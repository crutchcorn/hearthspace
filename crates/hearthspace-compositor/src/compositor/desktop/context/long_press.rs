//! A stationary canvas contact opens the existing menu, then drains without a click.
use super::*;
use smithay::{
    backend::input::{InputTime, TouchSlot},
    utils::Rectangle,
};
use std::time::{Duration, Instant};

const HOLD: Duration = Duration::from_millis(600);
const SLOP: f64 = 8.0;

pub(super) struct LongPress {
    device: String,
    slot: TouchSlot,
    origin: Point<f64, Logical>,
    target: Option<u64>,
    geometry: Option<[f64; 5]>,
    output: Rectangle<i32, Logical>,
    viewport: (crate::geometry::CanvasPoint, f64),
    deadline: Instant,
}

impl App {
    fn long_press_target(&self, location: Point<f64, Logical>) -> Option<Option<u64>> {
        match self.hit_test(location) {
            None => Some(None),
            Some(HitTarget::Client { window_index, .. })
                if self.desktop_id(window_index).is_some()
                    || (self.widget_kind_for_window(window_index).is_some()
                        && !self.layout_target_on_frame(window_index)) =>
            {
                Some(Some(self.windows[window_index].id))
            }
            _ => None,
        }
    }

    pub(in crate::compositor) fn begin_desktop_long_press(
        &mut self,
        device: &str,
        slot: TouchSlot,
        location: Point<f64, Logical>,
        first: bool,
    ) {
        self.desktop.context.long_press = None;
        if !first
            || !self.navigation_available()
            || self.layout_editing()
            || self.canvas_search_active()
            || self.window_switcher_active()
        {
            return;
        }
        let Some(target) = self.long_press_target(location) else {
            return;
        };
        let Some(output) = self
            .output_logical_rects()
            .into_iter()
            .find(|output| output.contains(location.to_i32_round()))
        else {
            return;
        };
        let geometry = target
            .and_then(|id| self.windows.index(id))
            .map(|index| self.ui_touch_geometry(index));
        self.desktop.context.long_press = Some(LongPress {
            device: device.into(),
            slot,
            origin: location,
            target,
            geometry,
            output,
            viewport: (self.viewport_offset, self.viewport_scale),
            deadline: Instant::now() + HOLD,
        });
    }

    pub(in crate::compositor) fn move_desktop_long_press(
        &mut self,
        device: &str,
        slot: TouchSlot,
        location: Point<f64, Logical>,
    ) {
        if self
            .desktop
            .context
            .long_press
            .as_ref()
            .is_some_and(|press| {
                press.device == device
                    && press.slot == slot
                    && (!location.x.is_finite()
                        || !location.y.is_finite()
                        || ((location.x - press.origin.x).powi(2)
                            + (location.y - press.origin.y).powi(2))
                            >= SLOP * SLOP)
            })
        {
            self.desktop.context.long_press = None;
        }
    }

    pub(in crate::compositor) fn end_desktop_long_press(&mut self, device: &str, slot: TouchSlot) {
        if self
            .desktop
            .context
            .long_press
            .as_ref()
            .is_some_and(|press| {
                press.device == device && (press.slot == slot || i32::from(slot) < 0)
            })
        {
            self.desktop.context.long_press = None;
        }
    }

    pub(in crate::compositor) fn desktop_long_press_timeout(&self) -> Option<Duration> {
        self.desktop
            .context
            .long_press
            .as_ref()
            .map(|press| press.deadline.saturating_duration_since(Instant::now()))
    }

    pub(in crate::compositor) fn maintain_desktop_long_press(&mut self, now: Instant) {
        let Some(press) = self.desktop.context.long_press.as_ref() else {
            return;
        };
        let geometry = press
            .target
            .and_then(|id| self.windows.index(id))
            .map(|index| self.ui_touch_geometry(index));
        if !self
            .touch_input
            .pending_single_contact(&press.device, press.slot)
        {
            self.desktop.context.long_press = None;
            return;
        }
        let valid = self.navigation_available()
            && self.long_press_target(press.origin) == Some(press.target)
            && geometry == press.geometry
            && (self.viewport_offset, self.viewport_scale) == press.viewport
            && self.output_logical_rects().contains(&press.output);
        if !valid {
            self.desktop.context.long_press = None;
            // A changed target must not inherit the old contact's eventual tap.
            self.cancel_ui_touch();
            let actions = self.touch_input.interrupt();
            self.apply_touch_actions(actions, InputTime::now());
            return;
        }
        if now < press.deadline {
            return;
        }
        let press = self.desktop.context.long_press.take().unwrap();
        self.apply_pointer_motion(press.origin, InputTime::now());
        if !self.desktop_context_button(0x111, ButtonState::Pressed) {
            return;
        }
        self.desktop_context_button(0x111, ButtonState::Released);
        // The menu owns the rest of this contact, including a late up over it.
        self.cancel_ui_touch();
        let actions = self.touch_input.interrupt();
        self.apply_touch_actions(actions, InputTime::now());
    }
}

#[cfg(test)]
mod tests;
