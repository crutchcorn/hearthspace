use hearthspace_ipc::{MonitorConfig, OutputScale, Settings};

pub(crate) const MONITOR_SCALE_OPTIONS: [OutputScale; 13] = [
    OutputScale::quarters(4),
    OutputScale::quarters(5),
    OutputScale::quarters(6),
    OutputScale::quarters(7),
    OutputScale::quarters(8),
    OutputScale::quarters(9),
    OutputScale::quarters(10),
    OutputScale::quarters(11),
    OutputScale::quarters(12),
    OutputScale::quarters(13),
    OutputScale::quarters(14),
    OutputScale::quarters(15),
    OutputScale::quarters(16),
];
pub(crate) const EMPTY_MONITOR_CANVAS_WIDTH: i32 = 1920;
pub(crate) const EMPTY_MONITOR_CANVAS_HEIGHT: i32 = 1080;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LiveOutput {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) width: i32,
    pub(crate) height: i32,
    pub(crate) scale: i32,
    /// Current wl_output mode frequency, in millihertz; absent when not advertised.
    pub(crate) refresh_millihertz: Option<i32>,
}

/// Human-facing connector text; routing and saved preferences keep the full ID.
pub(crate) fn connector_label(id: &str) -> &str {
    hearthspace_common::output_identity::qualified_connector(id).unwrap_or(id)
}

pub(crate) fn built_in_display(description: &str, id: &str) -> bool {
    let connector = connector_label(id);
    connector.starts_with("eDP")
        || connector.starts_with("LVDS")
        || description.to_lowercase().contains("built-in")
}

pub(crate) fn display_name(description: &str, id: &str) -> String {
    if built_in_display(description, id) {
        return "Built-in display".into();
    }
    let connector = connector_label(id);
    // Smithay appends the exact output ID to its make/model description. Keep
    // product names while avoiding internal GPU paths and repeated connectors.
    let description = description
        .trim()
        .strip_suffix(&format!(" ({id})"))
        .unwrap_or(description.trim());
    let name = description
        .split(" - ")
        .map(str::trim)
        .filter(|part| !part.is_empty() && *part != connector && *part != id && *part != "DRM")
        .collect::<Vec<_>>()
        .join(" ");
    if name.is_empty() {
        "External display".into()
    } else {
        name
    }
}

pub(crate) fn recalculate_monitor_positions_for_scale(
    monitors: &mut [MonitorConfig],
    id: &str,
    scale: OutputScale,
) {
    let Some(index) = monitors.iter().position(|monitor| monitor.id == id) else {
        return;
    };
    monitors[index].scale = scale.max(OutputScale::ONE);
    repair_monitor_positions(monitors, id);
}

/// Derive connected rows; the caller retains the complete saved preference list.
pub(crate) fn monitors_for_live_outputs(
    saved_monitors: &[MonitorConfig],
    live_outputs: &[LiveOutput],
    selected_primary: Option<&str>,
) -> Vec<MonitorConfig> {
    use hearthspace_common::output_identity::{
        SavedOutput, ordered_connectors, resolve_preferences,
    };
    let connectors: Vec<_> = live_outputs
        .iter()
        .map(|output| output.id.as_str())
        .collect();
    let defaults = Settings::default().monitors;
    let saved: Vec<_> = saved_monitors
        .iter()
        .map(|monitor| SavedOutput {
            id: &monitor.id,
            name: &monitor.name,
            placeholder: defaults.contains(monitor),
        })
        .collect();
    let preferences = resolve_preferences(&saved, &connectors, selected_primary);
    let mut rows = Vec::with_capacity(live_outputs.len());
    let mut unplaced = Vec::new();
    for connector in ordered_connectors(&connectors, selected_primary) {
        let index = live_outputs
            .iter()
            .position(|output| output.id == connector)
            .unwrap();
        let output = &live_outputs[index];
        let preference = preferences[index].map(|index| &saved_monitors[index]);
        let row = MonitorConfig {
            // Every new transaction uses connector identity, even when a legacy role supplied its preferences.
            id: output.id.clone(),
            name: output.name.clone(),
            width: output.width,
            height: output.height,
            scale: preference.map_or(output.scale.max(1).into(), |saved| saved.scale),
            x: preference.map_or(0, |saved| saved.x),
            y: preference.map_or(0, |saved| saved.y),
        };
        // The selected primary falls back to the origin; only unconfigured
        // secondaries follow the rightmost configured/primary edge.
        if preference.is_none() && !rows.is_empty() {
            unplaced.push(rows.len());
        }
        rows.push(row);
    }
    let mut next_x = rows
        .iter()
        .enumerate()
        .filter(|(index, _)| !unplaced.contains(index))
        .map(|(_, monitor)| monitor.x.saturating_add(monitor_logical_width(monitor)))
        .max()
        .unwrap_or(0);
    for index in unplaced {
        rows[index].x = next_x;
        next_x = next_x.saturating_add(monitor_logical_width(&rows[index]));
    }
    let anchor = rows.first().map(|row| row.id.clone()).unwrap_or_default();
    repair_monitor_positions(&mut rows, &anchor);
    rows
}

pub(crate) fn repair_monitor_positions(monitors: &mut [MonitorConfig], anchor: &str) {
    use hearthspace_common::output_layout::{Rect, repair};
    let rects: Vec<_> = monitors
        .iter()
        .map(|monitor| Rect {
            x: monitor.x,
            y: monitor.y,
            width: monitor_logical_width(monitor),
            height: monitor_logical_height(monitor),
        })
        .collect();
    let index = monitors
        .iter()
        .position(|monitor| monitor.id == anchor)
        .unwrap_or(0);
    let Some(repaired) = repair(&rects, index) else {
        return;
    };
    for (monitor, rect) in monitors.iter_mut().zip(repaired) {
        monitor.x = rect.x;
        monitor.y = rect.y;
    }
}

#[cfg(test)]
pub(crate) fn monitors_overlap(monitors: &[MonitorConfig]) -> bool {
    monitors.iter().enumerate().any(|(index, monitor)| {
        monitors
            .iter()
            .skip(index + 1)
            .any(|other| monitor_rects_overlap(monitor, other))
    })
}

#[cfg(test)]
fn monitor_rects_overlap(a: &MonitorConfig, b: &MonitorConfig) -> bool {
    a.x < b.x + monitor_logical_width(b)
        && a.x + monitor_logical_width(a) > b.x
        && a.y < b.y + monitor_logical_height(b)
        && a.y + monitor_logical_height(a) > b.y
}

pub(crate) fn monitor_logical_width(monitor: &MonitorConfig) -> i32 {
    monitor.scale.logical(monitor.width)
}

pub(crate) fn monitor_logical_height(monitor: &MonitorConfig) -> i32 {
    monitor.scale.logical(monitor.height)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod reflow_tests;
