//! The same logical layout repair used by Settings, applied to live output sizes.
use super::*;
use hearthspace_common::output_layout::{Rect, repair};

pub(super) fn repair_placements(placements: &mut [OutputPlacement]) -> bool {
    let rects: Vec<_> = placements
        .iter()
        .map(|p| Rect {
            x: p.location.x,
            y: p.location.y,
            width: p.size.w,
            height: p.size.h,
        })
        .collect();
    let Some(repaired) = repair(&rects, 0) else {
        return false;
    };
    for (placement, rect) in placements.iter_mut().zip(repaired) {
        placement.location = (rect.x, rect.y).into();
    }
    true
}

pub(super) fn saved_geometry_connected(layout: &OutputLayout) -> bool {
    let saved: Vec<_> = layout
        .monitors
        .iter()
        .map(|monitor| OutputPlacement {
            name: monitor.id.clone(),
            location: (monitor.x, monitor.y).into(),
            size: (
                scaled_dimension(monitor.width, monitor.scale),
                scaled_dimension(monitor.height, monitor.scale),
            )
                .into(),
            scale: monitor.scale,
        })
        .collect();
    !placements_overlap(&saved) && placements_connected(&saved)
}
