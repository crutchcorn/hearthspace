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
    let original = output.layout.widget_id(kind).unwrap_or_else(|| {
        output
            .layout
            .add_widget(kind, ObjectPlacement::frame(FrameEdge::Top, 0.5))
            .unwrap()
    });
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
    if kind == "tools" {
        snapshot.outputs[0].compact = true;
    }
    apply(&mut state, snapshot);
    if kind == "tray" {
        let mut item = crate::ui::tray_tests::item(1);
        item.item_is_menu = true;
        state.tray.snapshot.items = vec![item];
    }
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

fn all_buttons(
    ui: &Ui<impl WidgetView<ShellState, Widget: Sized>>,
    label: &str,
) -> Vec<masonry::core::WidgetId> {
    let mut buttons: Vec<_> = ids(&ui.harness)
        .into_iter()
        .filter(|id| {
            ui.harness.access_node_by_id(*id).is_some_and(|node| {
                node.role() == Role::Button && node.label().as_deref() == Some(label)
            })
        })
        .collect();
    // The fixture renders the frame copy to the left of the canvas copy.
    buttons.sort_by(|a, b| {
        let x = |id| {
            ui.harness
                .access_node_by_id(id)
                .unwrap()
                .bounding_box()
                .unwrap()
                .x0
        };
        x(*a).total_cmp(&x(*b))
    });
    buttons
}
fn buttons(
    ui: &Ui<impl WidgetView<ShellState, Widget: Sized>>,
    label: &str,
) -> Vec<masonry::core::WidgetId> {
    let buttons = all_buttons(ui, label);
    assert_eq!(buttons.len(), 2);
    buttons
}

fn selected(
    ui: &Ui<impl WidgetView<ShellState, Widget: Sized>>,
    label: &str,
) -> Vec<Option<Toggled>> {
    buttons(ui, label)
        .into_iter()
        .map(|id| ui.harness.access_node_by_id(id).unwrap().toggled())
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
    let output = &ui.state.outputs[0];
    assert!(
        output.show_controls
            || output.show_search
            || output.show_notifications
            || output.show_power
            || output.show_map
            || output.tray.open
    );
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

fn active(ui: &Ui<impl WidgetView<ShellState, Widget: Sized>>, label: &str) -> Vec<Option<bool>> {
    buttons(ui, label)
        .into_iter()
        .map(|id| {
            let node = ui.harness.access_node_by_id(id).unwrap();
            node.toggled()
                .map(|v| v == Toggled::True)
                .or(node.is_selected())
                .or(node.data().is_expanded())
        })
        .collect()
}

fn assert_copy_ownership(kind: &str, label: &str) {
    let mut state = duplicates(kind);
    let (sender, mut requests) = mpsc::channel(8);
    state.frame_layout.requests = Some(sender);
    let mut ui = Ui::new(state, view, (1200, 90));
    let canvas = buttons(&ui, label)[1];
    ui.activate(canvas);
    ui.dispatch(&view);
    acknowledge(&mut ui, &mut requests);
    ui.rebuild(&view);
    ui.dispatch(&view);
    assert_eq!(
        active(&ui, label),
        vec![Some(false), Some(true)],
        "{kind}: canvas owner"
    );
    let frame = buttons(&ui, label)[0];
    ui.activate(frame);
    ui.dispatch(&view);
    acknowledge(&mut ui, &mut requests);
    ui.rebuild(&view);
    ui.dispatch(&view);
    assert_eq!(
        active(&ui, label),
        vec![Some(true), Some(false)],
        "{kind}: frame owner"
    );
    ui.state.dismiss_panels();
    ui.rebuild(&view);
    ui.dispatch(&view);
    assert_eq!(
        active(&ui, label),
        vec![Some(false), Some(false)],
        "{kind}: closed"
    );
}

macro_rules! ownership_case {
    ($name:ident, $kind:literal, $label:literal) => {
        #[test]
        fn $name() {
            assert_copy_ownership($kind, $label);
        }
    };
}
ownership_case!(notification_copies, "notifications", "Notifications");
ownership_case!(clock_copies, "clock", "Date and time");
ownership_case!(sound_copies, "volume", "Sound settings");
ownership_case!(brightness_copies, "brightness", "Brightness settings");
ownership_case!(battery_copies, "battery", "Battery");
ownership_case!(power_copies, "power", "Power");
ownership_case!(launcher_copies, "launcher", "Apps List");
ownership_case!(dock_search_copies, "apps", "Apps List");
ownership_case!(tool_menu_copies, "tools", "Canvas tools");
ownership_case!(application_tray_copies, "tray", "App 1");

#[test]
fn map_popup_belongs_only_to_its_initiating_tools_copy() {
    let mut state = duplicates("tools");
    state.frame_layout.snapshot.outputs[0].compact = false;
    let (sender, mut requests) = mpsc::channel(8);
    state.frame_layout.requests = Some(sender);
    let mut ui = Ui::new(state, view, (1200, 90));
    let canvas = buttons(&ui, "Canvas map")[1];
    ui.activate(canvas);
    ui.dispatch(&view);
    acknowledge(&mut ui, &mut requests);
    ui.rebuild(&view);
    ui.dispatch(&view);
    assert_eq!(
        selected(&ui, "Canvas map"),
        vec![Some(Toggled::False), Some(Toggled::True)]
    );
}

#[test]
fn active_canvas_tool_is_global_even_without_an_open_popup() {
    let mut state = duplicates("tools");
    state.frame_layout.snapshot.canvas_tool = Some(hearthspace_ipc::command::CanvasTool::Select);
    let ui = Ui::new(state, view, (1200, 90));
    assert_eq!(
        selected(&ui, "Canvas tools"),
        vec![Some(Toggled::True), Some(Toggled::True)]
    );
}

#[test]
fn search_shortcut_uses_launcher_anchor_without_highlighting_dock_copies() {
    let mut state = duplicates("apps");
    let mut snapshot = state.frame_layout.snapshot.clone();
    snapshot.revision += 1;
    let output = &mut snapshot.outputs[0];
    let launcher = output
        .layout
        .add_widget("launcher", ObjectPlacement::frame(FrameEdge::Top, 0.5))
        .unwrap();
    output.widgets.push(Widget {
        id: launcher,
        kind: "launcher".into(),
        ..Default::default()
    });
    apply(&mut state, snapshot);
    let (sender, mut requests) = mpsc::channel(8);
    state.frame_layout.requests = Some(sender);
    let mut ui = Ui::new(state, view, (1200, 90));
    ui.state.toggle_search("test");
    acknowledge(&mut ui, &mut requests);
    ui.rebuild(&view);
    ui.dispatch(&view);
    let selected: Vec<_> = all_buttons(&ui, "Apps List")
        .into_iter()
        .map(|id| ui.harness.access_node_by_id(id).unwrap().toggled())
        .collect();
    assert_eq!(
        selected,
        vec![
            Some(Toggled::False),
            Some(Toggled::False),
            Some(Toggled::True)
        ]
    );
}

#[test]
fn map_from_tool_menu_keeps_the_original_canvas_widget_anchor() {
    let mut state = duplicates("tools");
    let copy = state.frame_layout.snapshot.outputs[0].widgets[1].id.clone();
    state.frame_layout.popup_origin = Some(hearthspace_ipc::frame_layout::Selection {
        output: "test".into(),
        target: LayoutTarget::widget(&copy),
    });
    state.outputs[0].show_controls = true;
    state.outputs[0].quick_panel = Kind::Tools;
    let (sender, mut requests) = mpsc::channel(8);
    state.frame_layout.requests = Some(sender);
    let panel =
        |state: &ShellState| sized_box(super::super::tool_menu::panel(state, &state.outputs[0]));
    let mut ui = Ui::new(state, &panel, (260, 320));
    let map = ui.button("Canvas map");
    ui.activate(map);
    ui.dispatch(&panel);
    let request = requests.try_recv().unwrap();
    let anchor: serde_json::Value =
        serde_json::from_str(request.command.strip_prefix("frame-popup-anchor ").unwrap()).unwrap();
    assert_eq!(anchor["target"]["id"], copy);
    assert!(ui.state.frame_layout.activation_origin.is_none());
    let now = Instant::now();
    request
        .open
        .unwrap()
        .acknowledge(1, now)
        .deliver(&mut ui.state, now);
    assert!(ui.state.outputs[0].show_map);
    assert_eq!(
        ui.state
            .frame_layout
            .popup_origin
            .as_ref()
            .unwrap()
            .target
            .id,
        copy
    );
}
