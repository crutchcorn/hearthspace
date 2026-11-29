use super::*;
use smithay::output::{Output, PhysicalProperties, Subpixel};

fn output(name: &str, rect: (i32, i32, i32, i32), mm: (f64, f64)) -> TouchOutput {
    TouchOutput {
        name: name.into(),
        live: Output::new(
            name.into(),
            PhysicalProperties {
                size: (mm.0 as i32, mm.1 as i32).into(),
                subpixel: Subpixel::Unknown,
                make: "Test".into(),
                model: name.into(),
                serial_number: name.into(),
            },
        ),
        rect: Rectangle::new((rect.0, rect.1).into(), (rect.2, rect.3).into()),
        physical_mm: mm,
        transform: Transform::Normal,
    }
}

fn laptop() -> TouchOutput {
    output("eDP-1@gpu", (0, 2160, 1920, 1080), (309.0, 174.0))
}
fn external() -> TouchOutput {
    output("HDMI-A-2@gpu", (0, 0, 3840, 2160), (708.0, 399.0))
}
fn slot(id: u32) -> TouchSlot {
    Some(id).into()
}
fn panel_info() -> TouchDeviceInfo {
    TouchDeviceInfo {
        physical_mm: Some((310.0, 170.0)),
        ..Default::default()
    }
}

#[test]
fn laptop_touch_uses_lower_panel_when_upper_4k_display_is_primary() {
    let mut mappings = TouchOutputs::default();
    mappings.register("screen".into(), panel_info());
    let outputs = [external(), laptop()];
    let mapped = mappings.down("screen", slot(0), &outputs).unwrap();
    assert_eq!(mapped.name, "eDP-1@gpu");
    assert_eq!(mapped.location((0.25, 0.5).into()), (480.0, 2700.0).into());
    assert_eq!(
        mappings.motion("screen", &outputs).unwrap().name,
        mapped.name
    );
    assert!(mappings.up("screen", slot(0)));
}

#[test]
fn explicit_connector_hint_overrides_size_and_primary() {
    let mut mappings = TouchOutputs::default();
    mappings.register(
        "screen".into(),
        TouchDeviceInfo {
            output_hint: Some("HDMI-A-2".into()),
            ..panel_info()
        },
    );
    assert_eq!(
        mappings
            .down("screen", slot(0), &[laptop(), external()])
            .unwrap()
            .name,
        "HDMI-A-2@gpu"
    );
}

#[test]
fn missing_or_ambiguous_explicit_hint_does_not_touch_another_display() {
    let mut mappings = TouchOutputs::default();
    mappings.register(
        "screen".into(),
        TouchDeviceInfo {
            output_hint: Some("eDP-1".into()),
            ..Default::default()
        },
    );
    assert!(mappings.down("screen", slot(0), &[external()]).is_none());
    assert!(!mappings.up("screen", slot(0)));
    let other = output("eDP-1@other-gpu", (1920, 2160, 1920, 1080), (309.0, 174.0));
    assert!(
        mappings
            .down("screen", slot(0), &[external(), laptop(), other])
            .is_none()
    );
}

#[test]
fn qualified_hint_selects_one_of_equal_connector_names() {
    let mut mappings = TouchOutputs::default();
    mappings.register(
        "screen".into(),
        TouchDeviceInfo {
            output_hint: Some("eDP-1@gpu".into()),
            ..Default::default()
        },
    );
    let other = output("eDP-1@other-gpu", (1920, 2160, 1920, 1080), (309.0, 174.0));
    assert_eq!(
        mappings
            .down("screen", slot(0), &[external(), other, laptop()])
            .unwrap()
            .name,
        "eDP-1@gpu"
    );
}

#[test]
fn physical_matching_requires_both_dimensions_and_finite_positive_values() {
    assert!(same_size((310.0, 170.0), (309.0, 174.0)));
    assert!(!same_size((310.0, 170.0), (310.0, 200.0)));
    assert!(!same_size((0.0, 170.0), (0.0, 170.0)));
    assert!(!same_size((f64::NAN, 170.0), (309.0, 174.0)));
    assert!(!same_size((310.0, 170.0), (f64::INFINITY, 174.0)));
}

#[test]
fn unknown_or_ambiguous_size_keeps_primary_fallback_without_sticky_guess() {
    let mut mappings = TouchOutputs::default();
    let mut outputs = [laptop(), laptop()];
    outputs[1] = output("DP-1@gpu", (1920, 2160, 1920, 1080), (309.0, 174.0));
    mappings.register("screen".into(), panel_info());
    assert_eq!(
        mappings.down("screen", slot(0), &outputs).unwrap().name,
        outputs[0].name
    );
    assert!(mappings.up("screen", slot(0)));
    outputs.swap(0, 1);
    assert_eq!(
        mappings.down("screen", slot(0), &outputs).unwrap().name,
        outputs[0].name
    );
}

#[test]
fn output_scale_origin_and_edges_are_applied_without_crossing_screens() {
    let mut panel = laptop();
    panel.rect = Rectangle::new((-100, 1080).into(), (960, 540).into());
    assert_eq!(panel.location((0.5, 0.5).into()), (380.0, 1350.0).into());
    let corner = panel.location((1.5, 1.0).into());
    assert!(corner.x < 860.0 && corner.x > 859.99);
    assert!(corner.y < 1620.0 && corner.y > 1619.99);
    assert_eq!(panel.location((-1.0, -1.0).into()), (-100.0, 1080.0).into());
}

#[test]
fn moving_or_resizing_output_cancels_all_contacts_until_they_drain() {
    let mut mappings = TouchOutputs::default();
    mappings.register("screen".into(), panel_info());
    let mut outputs = [external(), laptop()];
    assert!(mappings.down("screen", slot(0), &outputs).is_some());
    assert!(mappings.down("screen", slot(1), &outputs).is_some());
    outputs[1].rect.loc.y = -1080;
    assert_eq!(mappings.changed_outputs(&outputs), ["screen"]);
    assert!(mappings.motion("screen", &outputs).is_none());
    assert!(mappings.down("screen", slot(2), &outputs).is_none());
    assert!(!mappings.up("screen", slot(0)));
    assert!(!mappings.up("screen", slot(1)));
    assert!(!mappings.up("screen", slot(2)));
    assert_eq!(
        mappings
            .down("screen", slot(0), &outputs)
            .unwrap()
            .rect
            .loc
            .y,
        -1080
    );
}

#[test]
fn unplug_does_not_remap_a_known_touchscreen_to_remaining_primary() {
    let mut mappings = TouchOutputs::default();
    mappings.register("screen".into(), panel_info());
    let top = external();
    let panel = laptop();
    assert!(
        mappings
            .down("screen", slot(0), &[top.clone(), panel.clone()])
            .is_some()
    );
    assert_eq!(
        mappings.changed_outputs(std::slice::from_ref(&top)),
        ["screen"]
    );
    assert!(!mappings.up("screen", slot(0)));
    assert!(
        mappings
            .down("screen", slot(0), std::slice::from_ref(&top))
            .is_none()
    );
    assert!(!mappings.up("screen", slot(0)));
    assert_eq!(
        mappings
            .down("screen", slot(0), &[top, panel])
            .unwrap()
            .name,
        "eDP-1@gpu"
    );
}

#[test]
fn reused_connector_name_does_not_continue_an_old_output_sequence() {
    let mut mappings = TouchOutputs::default();
    mappings.register("screen".into(), panel_info());
    assert!(
        mappings
            .down("screen", slot(0), &[external(), laptop()])
            .is_some()
    );
    assert_eq!(
        mappings.changed_outputs(&[external(), laptop()]),
        ["screen"]
    );
    assert!(!mappings.up("screen", slot(0)));
}

#[test]
fn device_removal_clears_mapping_before_reused_device_id() {
    let mut mappings = TouchOutputs::default();
    mappings.register("screen".into(), panel_info());
    let outputs = [external(), laptop()];
    assert!(mappings.down("screen", slot(0), &outputs).is_some());
    mappings.remove("screen");
    mappings.register(
        "screen".into(),
        TouchDeviceInfo {
            output_hint: Some("HDMI-A-2".into()),
            ..Default::default()
        },
    );
    assert_eq!(
        mappings.down("screen", slot(0), &outputs).unwrap().name,
        "HDMI-A-2@gpu"
    );
}

#[test]
fn devices_and_primary_changes_cannot_steal_each_others_association() {
    let mut mappings = TouchOutputs::default();
    mappings.register("panel".into(), panel_info());
    mappings.register(
        "external".into(),
        TouchDeviceInfo {
            output_hint: Some("HDMI-A-2".into()),
            ..Default::default()
        },
    );
    let mut outputs = [external(), laptop()];
    assert_eq!(
        mappings.down("panel", slot(0), &outputs).unwrap().name,
        "eDP-1@gpu"
    );
    assert_eq!(
        mappings.down("external", slot(0), &outputs).unwrap().name,
        "HDMI-A-2@gpu"
    );
    outputs.swap(0, 1);
    assert!(mappings.changed_outputs(&outputs).is_empty());
    assert_eq!(
        mappings.motion("panel", &outputs).unwrap().name,
        "eDP-1@gpu"
    );
    assert_eq!(
        mappings.motion("external", &outputs).unwrap().name,
        "HDMI-A-2@gpu"
    );
}

#[test]
fn unknown_device_preserves_primary_offset_mapping() {
    let mut mappings = TouchOutputs::default();
    let primary = output("primary", (2560, 400, 2560, 1600), (0.0, 0.0));
    let mapped = mappings
        .down("unknown", slot(0), &[primary, laptop()])
        .unwrap();
    assert_eq!(mapped.location((0.5, 0.5).into()), (3840.0, 1200.0).into());
}

#[test]
fn resume_preserves_known_output_even_while_it_is_temporarily_unavailable() {
    let mut mappings = TouchOutputs::default();
    let info = || TouchDeviceInfo {
        syspath: Some("/sys/devices/input/input10/event4".into()),
        ..panel_info()
    };
    mappings.register("screen".into(), info());
    let outputs = [external(), laptop()];
    assert_eq!(
        mappings.down("screen", slot(0), &outputs).unwrap().name,
        "eDP-1@gpu"
    );
    assert!(mappings.up("screen", slot(0)));
    mappings.reset_sequences();
    mappings.register("screen".into(), info());
    assert!(
        mappings.down("screen", slot(0), &outputs[..1]).is_none(),
        "resume redirected a known touchscreen to the remaining primary"
    );
}

#[test]
fn a_reused_event_number_with_new_kernel_identity_recomputes_association() {
    let mut mappings = TouchOutputs::default();
    mappings.register(
        "screen".into(),
        TouchDeviceInfo {
            syspath: Some("/sys/devices/input/input10/event4".into()),
            ..panel_info()
        },
    );
    assert!(
        mappings
            .down("screen", slot(0), &[external(), laptop()])
            .is_some()
    );
    assert!(mappings.up("screen", slot(0)));
    mappings.register(
        "screen".into(),
        TouchDeviceInfo {
            syspath: Some("/sys/devices/input/input20/event4".into()),
            ..panel_info()
        },
    );
    let replacement = output("DP-1@gpu", (0, 2160, 1920, 1080), (309.0, 174.0));
    assert_eq!(
        mappings
            .down("screen", slot(0), &[external(), replacement])
            .unwrap()
            .name,
        "DP-1@gpu"
    );
}
