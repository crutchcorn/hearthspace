use super::*;
use hearthspace_common::frame_layout::ClockTimeFormat;
use masonry::{
    accesskit::Toggled,
    core::{
        TextEvent, WidgetId,
        keyboard::{Key, NamedKey},
    },
};

fn radio<V: WidgetView<ShellState, Widget: Sized>>(ui: &Ui<V>, name: &str) -> WidgetId {
    ids(&ui.harness)
        .into_iter()
        .find(|&id| {
            ui.harness.access_node_by_id(id).is_some_and(|node| {
                node.role() == Role::RadioButton && node.label().as_deref() == Some(name)
            })
        })
        .unwrap_or_else(|| panic!("missing format choice {name}"))
}

#[test]
fn clock_inspector_sends_session_guarded_placement_and_format_actions() {
    let mut state = state();
    state.frame_layout.snapshot.selected = Some(Selection {
        output: "test".into(),
        target: fixture::target(&state, "test", "clock"),
    });
    state.frame_layout.snapshot.selected_title = "Clock".into();
    let (sender, mut requests) = mpsc::channel(8);
    state.frame_layout.requests = Some(sender);
    let mut ui = Ui::new(state, inspector, (260, 496));
    ui.activate(ui.button("Canvas"));
    ui.dispatch(&inspector);
    let command = requests.try_recv().unwrap().command;
    let payload: serde_json::Value =
        serde_json::from_str(command.strip_prefix("layout-command ").unwrap()).unwrap();
    assert_eq!(payload["session"], 9);
    assert_eq!(payload["action"], "place");
    assert_eq!(payload["placement"]["surface"], "canvas");
    assert_eq!(
        ui.harness
            .access_node_by_id(ui.button("Frame"))
            .unwrap()
            .toggled(),
        Some(masonry::accesskit::Toggled::True)
    );
    assert_eq!(
        ui.harness
            .access_node_by_id(ui.button("Canvas"))
            .unwrap()
            .toggled(),
        Some(masonry::accesskit::Toggled::False)
    );
    let choices = ids(&ui.harness)
        .into_iter()
        .filter_map(|id| ui.harness.access_node_by_id(id))
        .filter(|node| node.role() == Role::RadioButton)
        .count();
    assert_eq!(choices, 7);
    let twelve = radio(&ui, "12-hour (AM/PM)");
    ui.harness.focus_on_id(Some(twelve));
    ui.harness
        .process_text_event(TextEvent::key_down(Key::Named(NamedKey::Enter)));
    ui.dispatch(&inspector);
    assert!(requests.try_recv().is_err());
    ui.harness
        .process_text_event(TextEvent::key_up(Key::Named(NamedKey::Enter)));
    ui.dispatch(&inspector);
    let command = requests.try_recv().unwrap().command;
    let payload: serde_json::Value =
        serde_json::from_str(command.strip_prefix("layout-command ").unwrap()).unwrap();
    assert_eq!(payload["session"], 9);
    assert_eq!(payload["action"], "clock-time-format");
    assert_eq!(payload["value"], "12h");
    assert_eq!(
        payload["target"]["id"],
        fixture::id(&ui.state, "test", "clock")
    );
    let mut snapshot = ui.state.frame_layout.snapshot.clone();
    let id = fixture::id(&ui.state, "test", "clock");
    snapshot.outputs[0]
        .layout
        .set_widget_clock_time_format(&id, ClockTimeFormat::TwelveHour)
        .unwrap();
    apply(&mut ui.state, snapshot);
    ui.rebuild(&inspector);
    ui.dispatch(&inspector);
    assert_eq!(
        ui.harness.access_node_by_id(twelve).unwrap().toggled(),
        Some(Toggled::True)
    );
    assert_eq!(
        ui.harness
            .access_node_by_id(radio(&ui, "24-hour"))
            .unwrap()
            .toggled(),
        Some(Toggled::False)
    );
    let previews = ids(&ui.harness)
        .into_iter()
        .filter_map(|id| ui.harness.access_node_by_id(id))
        .filter_map(|node| node.label().or_else(|| node.value()))
        .filter(|text| text.ends_with(" AM") || text.ends_with(" PM"))
        .count();
    assert_eq!(previews, 5);
    ui.activate(radio(&ui, "Long date"));
    ui.dispatch(&inspector);
    let command = requests.try_recv().unwrap().command;
    let payload: serde_json::Value =
        serde_json::from_str(command.strip_prefix("layout-command ").unwrap()).unwrap();
    assert_eq!(payload["action"], "clock-date-format");
    assert_eq!(payload["value"], "long");
    assert_eq!(payload["target"]["id"], id);
    let indicators: Vec<_> = ids(&ui.harness)
        .into_iter()
        .filter_map(|id| {
            let widget = ui.harness.get_widget_with_id(id);
            widget
                .downcast::<masonry::widgets::Canvas>()
                .map(|canvas| canvas.ctx().border_box())
        })
        .collect();
    assert_eq!(indicators.len(), 5);
    assert!(
        indicators
            .iter()
            .all(|rect| rect.width() == 14.0 && rect.height() == 14.0)
    );
    for name in ["Remove", "Done changing layout"] {
        let bounds = ui
            .harness
            .access_node_by_id(ui.button(name))
            .unwrap()
            .bounding_box()
            .unwrap();
        assert!(
            bounds.x0 >= 0.0 && bounds.x1 <= 260.0 && bounds.y0 >= 0.0 && bounds.y1 <= 54.0,
            "{name}: {bounds:?}"
        );
        assert_eq!(bounds.width(), 44.0, "{name} keeps its reference hit width");
    }
    for name in ["Shrink to icon", "Remove from group"] {
        assert_eq!(
            ui.harness
                .access_node_by_id(ui.button(name))
                .unwrap()
                .bounding_box()
                .unwrap()
                .width(),
            123.0,
            "options divide the available row equally"
        );
    }
}

#[test]
fn clock_editor_time_controls_fit_both_color_modes() {
    use hearthspace_common::{Appearance, ColorMode};
    for (width, color_mode) in [(260, ColorMode::Light), (200, ColorMode::Dark)] {
        let mut state = state();
        state.frame_layout.snapshot.editor_max_width = f64::from(width);
        state.frame_layout.snapshot.selected = Some(Selection {
            output: "test".into(),
            target: fixture::target(&state, "test", "clock"),
        });
        state.frame_layout.snapshot.selected_title = "Clock".into();
        state
            .appearance
            .update(hearthspace_ui_components::Palette::new(Appearance {
                color_mode,
                ..Default::default()
            }));
        let ui = Ui::new(state, inspector, (width, 496));
        for name in ["24-hour", "12-hour (AM/PM)"] {
            let bounds = ui
                .harness
                .access_node_by_id(radio(&ui, name))
                .unwrap()
                .bounding_box()
                .unwrap();
            assert!(
                bounds.x0 >= 0.0
                    && bounds.x1 <= f64::from(width)
                    && bounds.y1 <= 496.0
                    && bounds.height() >= 44.0,
                "{bounds:?}"
            );
        }
    }
}
