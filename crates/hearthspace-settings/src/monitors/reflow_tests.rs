use super::*;

fn stacked(top_width: i32, top_height: i32) -> Vec<MonitorConfig> {
    vec![
        MonitorConfig {
            id: "HDMI-A-2".into(),
            name: "Upper".into(),
            width: top_width,
            height: top_height,
            scale: 1.into(),
            x: 0,
            y: 0,
        },
        MonitorConfig {
            id: "eDP-1".into(),
            name: "Lower".into(),
            width: 1920,
            height: 1080,
            scale: 1.into(),
            x: 350,
            y: top_height,
        },
    ]
}

fn observed(saved: &[MonitorConfig], width: i32, height: i32) -> Vec<MonitorConfig> {
    let live = saved
        .iter()
        .enumerate()
        .map(|(i, m)| LiveOutput {
            id: m.id.clone(),
            name: m.name.clone(),
            width: if i == 0 { width } else { m.width },
            height: if i == 0 { height } else { m.height },
            scale: f64::from(m.scale).ceil() as i32,
            refresh_millihertz: Some(60_000),
        })
        .collect::<Vec<_>>();
    monitors_for_live_outputs(saved, &live, Some("HDMI-A-2"))
}

#[test]
fn lower_panel_follows_upper_resolution_shrink_and_revert() {
    let saved = stacked(3840, 2160);
    let smaller = observed(&saved, 1920, 1080);
    assert_eq!((smaller[1].x, smaller[1].y), (350, 1080));
    assert!(!monitors_overlap(&smaller));
    assert_eq!(observed(&saved, 3840, 2160), saved);
}

#[test]
fn growing_upper_monitor_pushes_lower_panel_down_without_turning_stack_into_row() {
    let saved = stacked(1920, 1080);
    let larger = observed(&saved, 3840, 2160);
    assert_eq!((larger[0].x, larger[0].y), (0, 0));
    assert_eq!((larger[1].x, larger[1].y), (350, 2160));
    assert!(!monitors_overlap(&larger));
}

#[test]
fn scale_change_keeps_a_lower_connected_pair_together() {
    let mut rows = stacked(3840, 2160);
    let mut third = rows[1].clone();
    third.id = "DP-1".into();
    third.x += third.width;
    rows.push(third);
    recalculate_monitor_positions_for_scale(&mut rows, "HDMI-A-2", 2.into());
    assert_eq!((rows[1].x, rows[1].y), (350, 1080));
    assert_eq!((rows[2].x, rows[2].y), (2270, 1080));
    assert!(!monitors_overlap(&rows));
}
