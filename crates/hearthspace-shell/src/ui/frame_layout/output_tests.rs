//! Output changes update the control owner without replacing the live window.
use super::*;

#[test]
fn cross_monitor_widget_move_keeps_the_native_window_and_other_copies() {
    let mut state = state();
    let mut snapshot = state.frame_layout.snapshot.clone();
    snapshot.outputs.push(Output {
        output: "monitor".into(),
        ..Default::default()
    });
    apply(&mut state, snapshot.clone());
    let id = snapshot.outputs[0].layout.widget_id("clock").unwrap();
    let key = widget_key("test", &id);
    let window = state.frame_layout.windows[&key];
    let target = LayoutTarget::widget(&id);
    let mut source = snapshot.outputs[0].layout.clone();
    source
        .transfer_target_to(&target, &mut snapshot.outputs[1].layout)
        .unwrap();
    snapshot.outputs[0].layout = source;
    snapshot.revision += 1;
    apply(&mut state, snapshot.clone());
    assert_eq!(
        state.frame_layout.windows[&widget_key("monitor", &id)],
        window
    );
    assert_eq!(
        state.frame_layout.windows.len(),
        snapshot
            .outputs
            .iter()
            .map(|output| output.layout.widgets.instances().count())
            .sum::<usize>()
    );
    assert!(
        state.frame_layout.snapshot.outputs[0]
            .layout
            .widget_kind(&id)
            .is_none()
    );
    assert_eq!(
        state.frame_layout.snapshot.outputs[1]
            .layout
            .widget_kind(&id),
        Some("clock")
    );
    let saved_monitor = snapshot.outputs.pop().unwrap();
    snapshot.revision += 1;
    apply(&mut state, snapshot.clone());
    assert!(!state.frame_layout.windows.contains_key(&key));
    snapshot.outputs.push(saved_monitor);
    snapshot.revision += 1;
    apply(&mut state, snapshot.clone());
    assert!(state.frame_layout.windows.contains_key(&key));
    assert_eq!(state.frame_layout.snapshot.outputs, snapshot.outputs);
}
