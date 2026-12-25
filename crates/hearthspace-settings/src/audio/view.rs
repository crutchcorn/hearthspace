use super::{
    Request,
    curve::{BANDS, PRESETS, matches},
};
use crate::{
    page_components::{note, section, select},
    state::SettingsApp,
    typography::label,
};
use hearthspace_ui_components::controls::{ButtonVariant, button_frame, form_button, text_field};
use xilem::{
    AnyWidgetView, WidgetView,
    masonry::{
        layout::AsUnit,
        properties::{LineBreaking, Padding},
    },
    style::Style,
    view::{CrossAxisAlignment, button, flex_col, flex_item, flex_row},
};

pub(crate) fn view(app: &SettingsApp) -> Box<AnyWidgetView<SettingsApp>> {
    let palette = app.palette();
    let audio = &app.audio;
    let busy = audio.busy;
    let headphones = headphones(app);
    let tone = tone(app);
    let actions = flex_row((
        form_button(
            palette,
            "Apply EQ",
            ButtonVariant::Primary,
            busy,
            |app: &mut SettingsApp| app.audio.request(Request::Apply(app.audio.curve.clone())),
        ),
        form_button(
            palette,
            "Turn off",
            ButtonVariant::Neutral,
            busy,
            |app: &mut SettingsApp| app.audio.request(Request::Disable),
        ),
    ))
    .gap(8.px());

    let hint =
        "Apply now and at login on this output. Boosts reduce overall volume to leave headroom.";
    flex_col((
        section("Headphones · AutoEq", headphones),
        section("Tone preset", tone),
        note(palette, hint),
        actions,
        (!audio.message.is_empty()).then(|| note(palette, audio.message.clone())),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(16.px())
    .boxed()
}

fn headphones(app: &SettingsApp) -> impl WidgetView<SettingsApp> + use<> {
    let palette = app.palette();
    let audio = &app.audio;
    let curve = &audio.curve;
    let busy = audio.busy;
    let selected = curve
        .profile()
        .map(|p| format!("{} · {}", p.name, p.source))
        .unwrap_or_else(|| "No headphone correction".into());
    let results = (!audio.query.trim().is_empty()).then(|| {
        let mut found = matches(&audio.query);
        let buttons = found
            .by_ref()
            .take(audio.result_limit.max(5))
            .map(|p| {
                // Variant names can span two lines at the narrow sidebar breakpoint.
                let title = label(p.name)
                    .text_size(12.)
                    .color(palette.text)
                    .line_break_mode(LineBreaking::WordWrap);
                let result = button(title, move |app: &mut SettingsApp| {
                    app.audio.curve.model = Some(p.name.into());
                    app.audio.query.clear();
                    app.audio.message.clear();
                })
                .background_color(xilem::Color::TRANSPARENT)
                .border_color(xilem::Color::TRANSPARENT)
                .padding(Padding::from_vh(10.px(), 12.px()));
                button_frame(result, ButtonVariant::Neutral, busy)
            })
            .collect::<Vec<_>>();
        let hint = buttons
            .is_empty()
            .then(|| note(palette, "No matches. Try a shorter model name."));
        let more = found.next().is_some().then(|| {
            form_button(
                palette,
                "Show more",
                ButtonVariant::Quiet,
                busy,
                |app: &mut SettingsApp| {
                    app.audio.result_limit += 10;
                },
            )
        });
        flex_col((buttons, hint, more))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(4.px())
    });
    let clear = curve.model.is_some().then(|| {
        form_button(
            palette,
            "Clear",
            ButtonVariant::Quiet,
            busy,
            |app: &mut SettingsApp| {
                app.audio.curve.model = None;
                app.audio.message.clear();
            },
        )
    });
    flex_col((
        flex_row((
            flex_item(
                label(selected)
                    .text_size(13.)
                    .line_break_mode(LineBreaking::WordWrap),
                1.,
            ),
            clear,
        ))
        .gap(6.px()),
        text_field(
            audio.query.clone(),
            "Search headphone models",
            false,
            busy,
            |app: &mut SettingsApp, q| {
                app.audio.query = q;
                app.audio.result_limit = 5;
            },
        ),
        results,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(8.px())
}

fn tone(app: &SettingsApp) -> impl WidgetView<SettingsApp> + use<> {
    let palette = app.palette();
    let audio = &app.audio;
    let curve = &audio.curve;
    let busy = audio.busy;
    let preset = audio.options().position(|(_, gains)| gains == curve.gains);
    let mut names = audio
        .options()
        .map(|(name, _)| name.to_owned())
        .collect::<Vec<_>>();
    let selected_index = preset.unwrap_or(names.len());
    let save = preset.is_none().then(|| {
        names.push("Custom".into());
        flex_row((
            flex_item(
                text_field(
                    audio.preset_name.clone(),
                    "Preset name",
                    false,
                    busy,
                    |app: &mut SettingsApp, name| app.audio.preset_name = name,
                ),
                1.,
            ),
            form_button(
                palette,
                "Save preset",
                ButtonVariant::Neutral,
                busy || audio.preset_name.trim().is_empty(),
                |app: &mut SettingsApp| app.audio.save_preset(),
            ),
        ))
        .gap(8.px())
    });
    let remove = preset.filter(|&i| i >= PRESETS.len()).map(|i| {
        let name = names[i].clone();
        form_button(
            palette,
            "Delete preset",
            ButtonVariant::Quiet,
            busy,
            move |app: &mut SettingsApp| app.audio.delete_preset(&name),
        )
    });
    let bands = BANDS
        .into_iter()
        .enumerate()
        .map(|(i, (name, _))| {
            flex_row((
                flex_item(label(name).text_size(12.), 1.),
                select(
                    palette,
                    name,
                    (-6..=6).map(|n| format!("{n:+} dB")).collect(),
                    (curve.gains[i] + 6) as usize,
                    busy,
                    move |app: &mut SettingsApp, index| {
                        app.audio.curve.gains[i] = index as i8 - 6;
                        app.audio.message.clear();
                    },
                ),
            ))
            .gap(10.px())
        })
        .collect::<Vec<_>>();
    flex_col((
        select(
            palette,
            "Tone preset",
            names,
            selected_index,
            busy,
            |app: &mut SettingsApp, i| {
                let choice = app.audio.options().nth(i).map(|(_, gains)| gains);
                if let Some(gains) = choice {
                    app.audio.curve.gains = gains;
                    app.audio.message.clear();
                }
            },
        ),
        bands,
        save,
        remove,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(6.px())
}
