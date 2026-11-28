//! Popup activity belongs to the initiating widget, not every copy of its kind.
use super::*;
use crate::ui::quick_panel::Kind;
use masonry::accesskit::{Role, Toggled};
use masonry::layout::AsUnit;
use std::time::Instant;
use xilem::{style::Style, view::flex_row};

fn duplicates(kind: &str) -> ShellState {
    let mut state = state();
    let mut snapshot = state.frame_layout.snapshot.clone();
    snapshot.editing = false;
    snapshot.revision += 1;
    let output = &mut snapshot.outputs[0];
    let original = output.layout.widget_id(kind).unwrap();
    let copy = output
        .layout
        .add_widget(
            kind,
            ObjectPlacement::Canvas {
                x: Some(300.),
                y: Some(200.),
                width: None,
                height: None,
            },
        )
        .unwrap();
    output.widgets = [original, copy]
        .map(|id| Widget {
            id,
            kind: kind.into(),
            ..Default::default()
        })
        .into();
    apply(&mut state, snapshot);
    state
}

fn view(
    state: &ShellState,
) -> impl WidgetView<ShellState, Widget = masonry::widgets::SizedBox> + use<> {
    let output = &state.frame_layout.snapshot.outputs[0];
    let children: Vec<_> = output
        .widgets
        .iter()
        .map(|part| {
            let chain = &state.frame_layout.chains[&widget_key("test", &part.id)];
            let content = widgets::content(
                state,
                &state.outputs[0],
                &part.id,
                false,
                false,
                Default::default(),
                chain,
            );
            focus::boundary(
                sized_box(content).padding(5.0.px()),
                chain.clone(),
                "test".into(),
                LayoutTarget::widget(&part.id),
                None,
            )
        })
        .collect();
    sized_box(flex_row(children))
}

fn buttons(
    ui: &Ui<impl WidgetView<ShellState, Widget: Sized>>,
    label: &str,
) -> Vec<masonry::core::WidgetId> {
    let mut buttons: Vec<_> = ids(&ui.harness)
        .into_iter()
        .filter(|id| {
            ui.harness.access_node(*id).is_some_and(|node| {
                node.role() == Role::Button && node.label().as_deref() == Some(label)
            })
        })
        .collect();
    // The fixture renders the frame copy to the left of the canvas copy.
    buttons.sort_by(|a, b| {
        let x = |id| {
            ui.harness
                .access_node(id)
                .unwrap()
                .bounding_box()
                .unwrap()
                .x0
        };
        x(*a).total_cmp(&x(*b))
    });
    assert_eq!(buttons.len(), 2);
    buttons
}

fn selected(
    ui: &Ui<impl WidgetView<ShellState, Widget: Sized>>,
    label: &str,
) -> Vec<Option<Toggled>> {
    buttons(ui, label)
        .into_iter()
        .map(|id| ui.harness.access_node(id).unwrap().toggled())
        .collect()
}

fn acknowledge(
    ui: &mut Ui<impl WidgetView<ShellState, Widget: Sized>>,
    requests: &mut mpsc::Receiver<task::Request>,
) {
    let now = Instant::now();
    requests
        .try_recv()
        .unwrap()
        .open
        .unwrap()
        .acknowledge(1, now)
        .deliver(&mut ui.state, now);
    assert!(ui.state.outputs[0].show_controls);
}

#[test]
fn wifi_popup_highlights_only_its_canvas_or_frame_owner_and_clears_on_close() {
    let mut state = duplicates("wifi");
    let (sender, mut requests) = mpsc::channel(8);
    state.frame_layout.requests = Some(sender);
    let mut ui = Ui::new(state, view, (180, 70));
    let label = "Wi-Fi settings";
    let canvas = buttons(&ui, label)[1];
    ui.activate(canvas);
    ui.dispatch(&view);
    acknowledge(&mut ui, &mut requests);
    ui.rebuild(&view);
    ui.dispatch(&view);
    assert_eq!(
        selected(&ui, label),
        vec![Some(Toggled::False), Some(Toggled::True)]
    );
    let frame = buttons(&ui, label)[0];
    ui.activate(frame);
    ui.dispatch(&view);
    acknowledge(&mut ui, &mut requests);
    ui.rebuild(&view);
    ui.dispatch(&view);
    assert_eq!(
        selected(&ui, label),
        vec![Some(Toggled::True), Some(Toggled::False)]
    );
    let frame = buttons(&ui, label)[0];
    ui.activate(frame);
    ui.dispatch(&view);
    assert!(!ui.state.outputs[0].show_controls);
    assert_eq!(
        selected(&ui, label),
        vec![Some(Toggled::False), Some(Toggled::False)]
    );
}

#[test]
fn shortcut_open_highlights_only_the_copy_used_as_its_default_anchor() {
    let mut state = duplicates("wifi");
    let (sender, mut requests) = mpsc::channel(8);
    state.frame_layout.requests = Some(sender);
    let mut ui = Ui::new(state, view, (180, 70));
    ui.state.toggle_quick_panel("test", Kind::Wifi);
    acknowledge(&mut ui, &mut requests);
    ui.rebuild(&view);
    ui.dispatch(&view);
    assert_eq!(
        selected(&ui, "Wi-Fi settings"),
        vec![Some(Toggled::True), Some(Toggled::False)]
    );
}
