use super::*;
use crate::{
    input_preferences::receive,
    test_support::{Ui, ids},
};
use hearthspace_ui_components::testing::HarnessExt as _;
use masonry::{
    accesskit::{Action, ActionRequest, Role, Toggled, TreeId},
    core::{
        TextEvent, WidgetId,
        keyboard::{Key, NamedKey},
    },
};
use xilem::{tokio::sync::mpsc::unbounded_channel, view::sized_box};

fn page(state: &SettingsApp) -> impl WidgetView<SettingsApp, Widget: Sized> + use<> {
    sized_box(view(state))
}

fn full_page(state: &SettingsApp) -> impl WidgetView<SettingsApp, Widget: Sized> + use<> {
    sized_box(crate::ui::settings_view(state))
}

fn row_bottom(ui: &Ui<impl WidgetView<SettingsApp, Widget: Sized>>, id: WidgetId) -> f64 {
    let row = ui.harness.get_widget_with_id(id);
    let bounds = row
        .ctx()
        .window_transform()
        .transform_rect_bbox(row.ctx().border_box());
    bounds.y1
}

#[test]
fn tab_reveals_the_entire_mouse_row_at_the_minimum_window_height() {
    let (_directory, mut state) = crate::ui::tests::state();
    let (sender, _requests) = unbounded_channel();
    state.input_preferences.sender = Some(sender);
    state.selected_category = crate::state::SettingsCategory::Input;
    let mut ui = Ui::new(state, full_page, (400, 420));
    let mouse = switch(&ui, "Mouse natural scrolling");
    let touchpad = switch(&ui, "Touchpad natural scrolling");
    assert!(
        row_bottom(&ui, mouse) > 420.0,
        "the case must require scrolling"
    );
    ui.harness.focus_on_id(Some(touchpad));
    ui.harness
        .process_text_event(TextEvent::key_down(Key::Named(NamedKey::Tab)));
    ui.harness
        .process_text_event(TextEvent::key_up(Key::Named(NamedKey::Tab)));
    ui.dispatch(&full_page);
    assert_eq!(ui.harness.focused_widget_id(), Some(mouse));
    assert!(
        row_bottom(&ui, mouse) <= 420.0,
        "keyboard focus must reveal the whole preference card"
    );
    assert!(
        !ui.state.settings.input.mouse_natural_scroll,
        "Tab must not toggle the preference"
    );
}

#[test]
fn accessibility_focus_reveals_the_entire_mouse_row() {
    let (_directory, mut state) = crate::ui::tests::state();
    let (sender, _requests) = unbounded_channel();
    state.input_preferences.sender = Some(sender);
    state.selected_category = crate::state::SettingsCategory::Input;
    let mut ui = Ui::new(state, full_page, (400, 420));
    let mouse = switch(&ui, "Mouse natural scrolling");
    assert!(row_bottom(&ui, mouse) > 420.0);
    ui.harness.process_access_event(ActionRequest {
        action: Action::Focus,
        target_tree: TreeId::ROOT,
        target_node: mouse.into(),
        data: None,
    });
    ui.dispatch(&full_page);
    assert_eq!(ui.harness.focused_widget_id(), Some(mouse));
    assert!(row_bottom(&ui, mouse) <= 420.0);
}

fn switch(ui: &Ui<impl WidgetView<SettingsApp, Widget: Sized>>, name: &str) -> WidgetId {
    ids(&ui.harness)
        .into_iter()
        .find(|id| {
            ui.harness.access_node_by_id(*id).is_some_and(|node| {
                node.role() == Role::Switch && node.label().as_deref() == Some(name)
            })
        })
        .unwrap_or_else(|| panic!("missing input switch: {name}"))
}

#[test]
fn keyboard_click_preference_waits_for_save_and_keeps_focus_after_completion() {
    let (_directory, mut state) = crate::ui::tests::state();
    let (sender, mut requests) = unbounded_channel();
    state.input_preferences.sender = Some(sender);
    let mut ui = Ui::new(state, page, (400, 490));
    let target = switch(&ui, "Two-finger right-click");
    assert_eq!(
        ui.harness.access_node_by_id(target).unwrap().toggled(),
        Some(Toggled::True)
    );
    ui.harness.focus_on_id(Some(target));
    ui.harness
        .process_text_event(TextEvent::key_up(Key::Character(" ".into())));
    ui.dispatch(&page);
    assert_eq!(
        requests.try_recv().unwrap(),
        Operation::TwoFingerRightClick(false)
    );
    assert!(
        ui.state.settings.input.two_finger_right_click,
        "an unacknowledged save must not be presented as committed"
    );
    let mut saved = ui.state.settings.input;
    saved.two_finger_right_click = false;
    receive(&mut ui.state, Ok(saved));
    ui.rebuild(&page);
    ui.dispatch(&page);
    assert_eq!(ui.harness.focused_widget_id(), Some(target));
    assert_eq!(
        ui.harness.access_node_by_id(target).unwrap().toggled(),
        Some(Toggled::False)
    );
}

#[test]
fn mouse_and_touchpad_scroll_controls_send_independent_preferences() {
    let (_directory, mut state) = crate::ui::tests::state();
    let (sender, mut requests) = unbounded_channel();
    state.input_preferences.sender = Some(sender);
    let mut ui = Ui::new(state, page, (400, 490));
    let touchpad = switch(&ui, "Touchpad natural scrolling");
    ui.activate(touchpad);
    ui.dispatch(&page);
    assert_eq!(
        requests.try_recv().unwrap(),
        Operation::NaturalScroll(PointerDeviceKind::Touchpad, true)
    );
    let mut saved = ui.state.settings.input;
    saved.touchpad_natural_scroll = true;
    receive(&mut ui.state, Ok(saved));
    ui.rebuild(&page);
    ui.dispatch(&page);
    let mouse = switch(&ui, "Mouse natural scrolling");
    ui.activate(mouse);
    ui.dispatch(&page);
    assert_eq!(
        requests.try_recv().unwrap(),
        Operation::NaturalScroll(PointerDeviceKind::Mouse, true)
    );
    receive(&mut ui.state, Err("settings service disconnected".into()));
    ui.rebuild(&page);
    ui.dispatch(&page);
    assert!(ui.state.settings.input.touchpad_natural_scroll);
    assert!(!ui.state.settings.input.mouse_natural_scroll);
    assert!(ui.state.status.contains("settings service disconnected"));
}
