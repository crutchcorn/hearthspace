//! Rendering identities and guide projection must follow multi-monitor editing.
use super::*;

#[test]
fn guides_follow_the_pointer_output_and_outlines_retain_distinct_output_owners() {
    if isolated(
        "guides::guides_follow_the_pointer_output_and_outlines_retain_distinct_output_owners",
    ) {
        return;
    }
    let display = Display::<App>::new().unwrap();
    let event_loop = EventLoop::<CalloopData>::try_new().unwrap();
    let mut app = new_app(&display.handle(), event_loop.handle());
    outputs(&mut app, &["A", "B"]);
    let target = LayoutTarget::widget(app.layout_editor.layouts["A"].widget_id("wifi").unwrap());
    begin(&mut app, "A", target.clone());
    app.pointer_location = (1200., 12.).into();
    app.layout_pointer_motion();
    let (back, front) = app.layout_overlay_shapes();
    assert!(!back.is_empty());
    let view = app.frame_output_rect("B").unwrap();
    assert!(back.iter().all(|shape| shape.bounds.x >= view.x
        && shape.bounds.x + shape.bounds.width <= view.x + view.width));
    let keys: std::collections::BTreeSet<_> = front.iter().map(|shape| &shape.key).collect();
    assert_eq!(
        keys.len(),
        front.len(),
        "output-local group names must not share render identities"
    );
    let owners: Vec<Target> = front
        .iter()
        .filter_map(|shape| {
            let encoded = shape.key.strip_prefix("object-")?;
            serde_json::from_str(encoded).ok()
        })
        .collect();
    for output in ["A", "B"] {
        assert!(owners.contains(&Target {
            output: output.into(),
            target: LayoutTarget::new(TargetKind::Group, "system"),
        }));
    }
    assert!(owners.contains(&Target {
        output: "A".into(),
        target: target.clone()
    }));
    app.layout_pointer_button(0x110, ButtonState::Released);
    let (back, front) = app.layout_overlay_shapes();
    assert!(back.iter().all(|shape| shape.bounds.x >= view.x));
    assert!(
        front.iter().any(|shape| {
            shape
                .key
                .strip_prefix("object-")
                .and_then(|encoded| serde_json::from_str::<Target>(encoded).ok())
                == Some(Target {
                    output: "B".into(),
                    target: target.clone(),
                })
        }),
        "the selected widget must keep its outline after crossing outputs"
    );
}
