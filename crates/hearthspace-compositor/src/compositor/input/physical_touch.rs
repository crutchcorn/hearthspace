//! Project libinput's calibrated normalized coordinates into its associated output.
use super::{super::App, touch_output::TouchOutput};
use smithay::backend::input::{AbsolutePositionEvent, Device, InputBackend, TouchEvent};

impl App {
    pub(super) fn physical_touch_output(
        &mut self,
        device: &str,
        slot: smithay::backend::input::TouchSlot,
        begin: bool,
    ) -> Option<TouchOutput> {
        let outputs = self.touch_output_candidates();
        if begin {
            self.touch_outputs.down(device, slot, &outputs)
        } else {
            self.touch_outputs.motion(device, &outputs)
        }
    }

    pub(super) fn physical_touch_down<B: InputBackend>(
        &mut self,
        event: impl AbsolutePositionEvent<B> + TouchEvent<B>,
    ) {
        let device = event.device().id();
        if let Some(output) = self.physical_touch_output(&device, event.slot(), true) {
            let normalized = event.position_transformed((1, 1).into());
            let location = output.location(normalized);
            tracing::debug!(%device, output = %output.name, ?normalized, ?location, "mapped physical touch down");
            self.touch_down(&device, event.slot(), location, event.time());
        } else {
            self.touch_cancel(&device, None.into(), event.time());
        }
    }

    pub(super) fn physical_touch_motion<B: InputBackend>(
        &mut self,
        event: impl AbsolutePositionEvent<B> + TouchEvent<B>,
    ) {
        let device = event.device().id();
        if let Some(output) = self.physical_touch_output(&device, event.slot(), false) {
            let normalized = event.position_transformed((1, 1).into());
            let location = output.location(normalized);
            self.touch_motion(&device, event.slot(), location, event.time());
        } else {
            self.touch_cancel(&device, None.into(), event.time());
        }
    }

    pub(in crate::compositor) fn reconcile_touch_outputs(&mut self) {
        let outputs = self.touch_output_candidates();
        for device in self.touch_outputs.changed_outputs(&outputs) {
            self.touch_cancel(
                &device,
                None.into(),
                smithay::backend::input::InputTime::now(),
            );
        }
    }
}
