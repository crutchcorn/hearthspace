use super::*;

fn stacked(top_height: i32) -> OutputLayout {
    let monitor = |id: &str, width, height, x, y| hearthspace_ipc::MonitorConfig {
        id: id.into(),
        name: id.into(),
        width,
        height,
        scale: 1.into(),
        x,
        y,
    };
    OutputLayout::from_monitors(vec![
        monitor("HDMI-A-2", top_height * 16 / 9, top_height, 0, 0),
        monitor("eDP-1", 1920, 1080, 350, top_height),
    ])
}
fn output(name: &str, width: i32, height: i32) -> OutputGeometry {
    OutputGeometry {
        name: name.into(),
        size: (width, height).into(),
        scale: 1.into(),
    }
}
#[test]
fn shrinking_upper_native_mode_keeps_a_shared_pointer_edge_with_lower_panel() {
    let plan = output_locations_for_layout(
        output("HDMI-A-2", 1920, 1080),
        vec![output("eDP-1", 1920, 1080)],
        &stacked(2160),
    );
    assert_eq!(plan.primary, (0, 0).into());
    assert_eq!(plan.secondary_location("eDP-1"), (350, 1080).into());
}
#[test]
fn growing_upper_native_mode_moves_lower_panel_without_overlapping_or_reorienting() {
    let plan = output_locations_for_layout(
        output("HDMI-A-2", 3840, 2160),
        vec![output("eDP-1", 1920, 1080)],
        &stacked(1080),
    );
    assert_eq!(plan.primary, (0, 0).into());
    assert_eq!(plan.secondary_location("eDP-1"), (350, 2160).into());
}

#[test]
fn lower_primary_does_not_change_relative_attachment_after_upper_mode_shrinks() {
    let plan = output_locations_for_layout(
        output("eDP-1", 1920, 1080),
        vec![output("HDMI-A-2", 1920, 1080)],
        &stacked(2160),
    );
    assert_eq!(plan.primary, (350, 1080).into());
    assert_eq!(plan.secondary_location("HDMI-A-2"), (0, 0).into());
}
#[test]
fn lower_primary_does_not_change_relative_attachment_after_upper_mode_grows() {
    let plan = output_locations_for_layout(
        output("eDP-1", 1920, 1080),
        vec![output("HDMI-A-2", 3840, 2160)],
        &stacked(1080),
    );
    assert_eq!(plan.primary, (350, 2160).into());
    assert_eq!(plan.secondary_location("HDMI-A-2"), (0, 0).into());
}

#[test]
fn mode_shrink_on_scaled_upper_monitor_does_not_reinterpret_logical_offsets_as_physical() {
    let mut layout = stacked(2160);
    layout.monitors[0].scale = 2.into();
    layout.monitors[1].y = 1080;
    let plan = output_locations_for_layout(
        output("HDMI-A-2", 1920, 1080),
        vec![output("eDP-1", 1920, 1080)],
        &layout,
    );
    assert_eq!(plan.primary, (0, 0).into());
    assert_eq!(plan.secondary_location("eDP-1"), (350, 540).into());
}

#[test]
fn saved_geometry_uses_overflow_safe_logical_dimensions() {
    assert_eq!(scaled_dimension(i32::MAX, 4.into()), 536_870_912);
    let mut layout = stacked(2160);
    layout.monitors[0].width = i32::MAX;
    layout.monitors[0].scale = 4.into();
    layout.monitors[1].y = 540;
    assert!(repair::saved_geometry_connected(&layout));
}
