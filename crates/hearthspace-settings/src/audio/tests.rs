use super::*;
use crate::{
    state::SettingsCategory,
    test_support::{Ui, ids},
    ui::tests::state,
};
use hearthspace_ui_components::testing::HarnessExt as _;
use masonry::{
    accesskit::Role,
    core::{
        TextEvent,
        keyboard::{Key, NamedKey},
    },
};
use xilem::{WidgetView, view::sized_box};

fn page(app: &SettingsApp) -> impl WidgetView<SettingsApp, Widget: Sized> + use<> {
    sized_box(crate::ui::settings_view(app))
}

#[test]
fn preset_and_manual_edit_keep_headphones_and_apply_one_snapshot() {
    for mode in [
        hearthspace_ipc::ColorMode::Light,
        hearthspace_ipc::ColorMode::Dark,
    ] {
        let (_dir, mut app) = state();
        app.settings.appearance.color_mode = mode;
        app.select_category(SettingsCategory::Audio);
        app.audio.query = "Sennheiser HD 600".into();
        let (sender, mut rx) = xilem::tokio::sync::mpsc::unbounded_channel();
        app.audio.sender = Some(sender);
        let mut ui = Ui::new(app, page, (400, 900));
        ui.activate(ui.button("Sennheiser HD 600"));
        ui.dispatch(&page);
        for name in ["Tone preset", "1 kHz"] {
            let select = ids(&ui.harness)
                .into_iter()
                .find(|id| {
                    ui.harness.access_node_by_id(*id).is_some_and(|node| {
                        node.role() == Role::ComboBox && node.label().as_deref() == Some(name)
                    })
                })
                .unwrap();
            ui.harness.focus_on_id(Some(select));
            ui.harness
                .process_text_event(TextEvent::key_up(Key::Named(NamedKey::Enter)));
            ui.dispatch(&page);
            ui.harness
                .process_text_event(TextEvent::key_down(Key::Named(NamedKey::ArrowDown)));
            ui.harness
                .process_text_event(TextEvent::key_up(Key::Named(NamedKey::Enter)));
            ui.dispatch(&page);
        }
        assert_eq!(ui.state.audio.curve.gains, [4, 2, 1, 0, 0]);
        assert!(rx.try_recv().is_err());
        ui.activate(ui.button("Apply EQ"));
        ui.dispatch(&page);
        let Request::Apply(curve) = rx.try_recv().unwrap() else {
            panic!()
        };
        assert_eq!(curve.model.as_deref(), Some("Sennheiser HD 600"));
        assert_eq!(curve.gains, [4, 2, 1, 0, 0]);
        assert!(
            ui.harness
                .access_node_by_id(ui.button("Apply EQ"))
                .unwrap()
                .is_disabled()
        );
        ui.state.audio.request(Request::Disable);
        assert!(rx.try_recv().is_err());
    }
}

#[test]
fn named_presets_keep_only_tone_and_wait_for_storage_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let (sender, mut rx) = xilem::tokio::sync::mpsc::unbounded_channel();
    let mut audio = State {
        sender: Some(sender),
        curve: Curve {
            model: Some("Sennheiser HD 600".into()),
            gains: [1, 2, 3, 0, -1],
        },
        preset_name: "Bass boost".into(),
        ..Default::default()
    };
    audio.save_preset();
    assert!(rx.try_recv().is_err());
    audio.preset_name = "Evening".into();
    audio.save_preset();
    assert!(audio.presets.is_empty());
    let Request::Presets(saved) = rx.try_recv().unwrap() else {
        panic!()
    };
    presets::save(dir.path(), &saved).unwrap();
    audio.receive(Ok(Response::Presets(presets::load(dir.path()).unwrap())));
    audio.curve.model = None;
    assert_eq!(audio.options().last(), Some(("Evening", [1, 2, 3, 0, -1])));
    audio.delete_preset("Evening");
    audio.receive(Err("Storage unavailable".into()));
    assert!(audio.presets.contains_key("Evening"));
    assert!(!audio.busy);
}
