//! A clock opens a calendar without exposing layout preferences.
use super::*;
use crate::ui::{quick_clock, quick_panel};
use masonry::core::{
    TextEvent,
    keyboard::{Key, NamedKey},
};

fn fixture() -> (ShellState, mpsc::Receiver<task::Request>) {
    let mut state = ShellState::new("/unused".into(), vec!["eDP-1".into()]);
    state.frame_layout.snapshot.outputs = vec![Output {
        output: "eDP-1".into(),
        ..Default::default()
    }];
    let (sender, receiver) = mpsc::channel(8);
    state.frame_layout.requests = Some(sender);
    state.toggle_quick_panel("eDP-1", quick_panel::Kind::Clock);
    (state, receiver)
}

fn view(
    state: &ShellState,
) -> impl WidgetView<ShellState, Widget = masonry::widgets::SizedBox> + use<> {
    sized_box(quick_panel::panel(state, &state.outputs[0]))
}

fn key<V: WidgetView<ShellState, Widget: Sized>>(
    ui: &mut Ui<V>,
    key: NamedKey,
    build: &impl Fn(&ShellState) -> V,
) {
    ui.harness
        .process_text_event(TextEvent::key_down(Key::Named(key)));
    ui.dispatch(build);
    ui.harness
        .process_text_event(TextEvent::key_up(Key::Named(key)));
    ui.dispatch(build);
}

#[test]
fn calendar_has_no_format_controls_and_escape_dismisses_without_changes() {
    let (mut state, mut requests) = fixture();
    state.frame_layout.snapshot.outputs[0].rect = Rect {
        width: 264.0,
        height: 204.0,
        ..Default::default()
    };
    let mut ui = Ui::new(state, view, (240, 180));
    let size = quick_clock::size(&ui.state, &ui.state.outputs[0]);
    assert_eq!((size.width, size.height), (240.0, 180.0));
    let nodes = ids(&ui.harness)
        .into_iter()
        .filter_map(|id| ui.harness.access_node_by_id(id))
        .collect::<Vec<_>>();
    assert!(
        nodes
            .iter()
            .any(|node| node.label().as_deref() == Some("Calendar"))
    );
    assert!(
        nodes.iter().any(|node| node.role() == Role::ScrollView
            && node.scroll_y_max().is_some_and(|max| max > 0.0))
    );
    assert!(!nodes.iter().any(
        |node| matches!(node.role(), Role::RadioButton | Role::Button)
            || node.label().as_deref() == Some("Date format")
    ));
    key(&mut ui, NamedKey::Enter, &view);
    assert!(ui.state.outputs[0].show_controls);
    key(&mut ui, NamedKey::Escape, &view);
    assert!(!ui.state.outputs[0].show_controls);
    assert!(requests.try_recv().is_err());
}
