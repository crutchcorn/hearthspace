//! Touch association uses connector identity and EDID size, never desktop ordering.
use super::*;
use crate::compositor::input::TouchOutput;

impl App {
    pub(in crate::compositor) fn touch_output_candidates(&self) -> Vec<TouchOutput> {
        self.outputs
            .active_outputs()
            .map(|output| {
                let physical = output.output.physical_properties().size;
                TouchOutput {
                    name: output.name.clone(),
                    live: output.output.clone(),
                    rect: output.logical_rect(),
                    physical_mm: (f64::from(physical.w), f64::from(physical.h)),
                    transform: output.output.current_transform(),
                }
            })
            .collect()
    }
}
