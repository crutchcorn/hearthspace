use hearthspace_common::frame_layout::{
    ClockDateFormat, FrameEdge, FrameLayout, LayoutTarget, ObjectPlacement, TargetKind,
};

#[test]
fn moving_between_outputs_preserves_identity_preferences_and_round_trip_allocation() {
    let mut laptop = FrameLayout::default();
    let mut monitor = FrameLayout::default();
    let id = laptop.widget_id("clock").unwrap();
    let target = LayoutTarget::widget(&id);
    laptop
        .set_widget_clock_date_format(&id, ClockDateFormat::Long)
        .unwrap();
    laptop.set_placement(&target, ObjectPlacement::frame(FrameEdge::Left, 0.4));
    let neighbor = monitor.clone();
    assert_eq!(
        laptop.transfer_target_to(&target, &mut monitor).unwrap(),
        target
    );
    assert!(laptop.widget_kind(&id).is_none());
    assert_eq!(monitor.widget_kind(&id), Some("clock"));
    assert_eq!(monitor.widget_clock_date_format(&id), ClockDateFormat::Long);
    for instance in neighbor.widgets.instances() {
        assert_eq!(monitor.widgets.get(instance.id()), Some(instance));
    }
    laptop = serde_json::from_str(&serde_json::to_string(&laptop).unwrap()).unwrap();
    monitor = serde_json::from_str(&serde_json::to_string(&monitor).unwrap()).unwrap();
    monitor.transfer_target_to(&target, &mut laptop).unwrap();
    assert_eq!(laptop.widget_clock_date_format(&id), ClockDateFormat::Long);
    let fresh = laptop
        .add_widget("clock", ObjectPlacement::canvas())
        .unwrap();
    assert_ne!(fresh, id);
    assert_eq!(laptop.validate(), Ok(()));
    assert_eq!(monitor, neighbor);
}

#[test]
fn group_transfer_preserves_order_and_handles_destination_group_name_collisions() {
    let mut source = FrameLayout::default();
    let mut destination = FrameLayout::default();
    let source_group = LayoutTarget::new(TargetKind::Group, "system");
    let members = source.groups["system"].members.clone();
    let neighbors = destination.clone();
    let moved = source
        .transfer_target_to(&source_group, &mut destination)
        .unwrap();
    assert_ne!(moved.id, "system");
    assert_eq!(destination.groups[&moved.id].members, members);
    assert_eq!(destination.groups["system"], neighbors.groups["system"]);
    for member in members {
        assert!(source.widget_kind(&member.id).is_none());
        assert!(destination.widget_kind(&member.id).is_some());
    }
    assert_eq!(source.validate(), Ok(()));
    assert_eq!(destination.validate(), Ok(()));
}

#[test]
fn failed_transfer_is_atomic_for_both_outputs() {
    let mut source = FrameLayout::default();
    let mut duplicate = source.clone();
    let target = LayoutTarget::widget(source.widget_id("clock").unwrap());
    let before = source.clone();
    assert!(source.transfer_target_to(&target, &mut duplicate).is_err());
    assert_eq!(source, before);
    assert_eq!(duplicate, before);
}

#[test]
fn imported_identity_metadata_cannot_claim_missing_or_local_copies() {
    let mut source = FrameLayout::default();
    let mut destination = FrameLayout::default();
    let id = source.widget_id("clock").unwrap();
    source
        .transfer_target_to(&LayoutTarget::widget(&id), &mut destination)
        .unwrap();
    let mut saved = serde_json::to_value(&destination.widgets).unwrap();
    let identity = id
        .parse::<hearthspace_common::widgets::InstanceId>()
        .unwrap();
    let encoded_id = serde_json::to_value(identity).unwrap();
    assert_eq!(saved["imported"], serde_json::json!([encoded_id]));
    saved["instances"]
        .as_array_mut()
        .unwrap()
        .retain(|instance| instance["id"] != encoded_id);
    assert!(serde_json::from_value::<hearthspace_common::widgets::WidgetStore>(saved).is_err());
    let mut local = serde_json::to_value(&source.widgets).unwrap();
    let local_id = source.widget_id("wifi").unwrap();
    let local_id = local_id
        .parse::<hearthspace_common::widgets::InstanceId>()
        .unwrap();
    local["imported"] = serde_json::json!([local_id]);
    assert!(serde_json::from_value::<hearthspace_common::widgets::WidgetStore>(local).is_err());
}
