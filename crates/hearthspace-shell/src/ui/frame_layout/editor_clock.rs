//! Both clock preferences apply to the selected instance in the active layout session.
use super::ShellState;
use hearthspace_common::frame_layout::ClockDisplay;
use hearthspace_ui_components::Palette;
use xilem::{
    WidgetView,
    masonry::{layout::AsUnit, properties::Padding},
    style::Style,
    view::{CrossAxisAlignment, flex_col, label},
};

pub(super) fn view(
    selected: ClockDisplay,
    palette: Palette,
    width: f64,
) -> impl WidgetView<ShellState> + use<> {
    flex_col((
        crate::ui::clock_format::time_choices(
            selected.time,
            palette,
            width < 220.0,
            |state, value| {
                super::selected_command(state, |target| {
                    hearthspace_ipc::frame_layout::Action::ClockTimeFormat { target, value }
                });
            },
        ),
        label("Date format")
            .font("Liberation Sans")
            .text_size(11.0)
            .color(palette.muted)
            .padding(Padding {
                top: 8.0.px(),
                bottom: 4.0.px(),
                left: 10.0.px(),
                right: 10.0.px(),
            }),
        crate::ui::clock_format::choices(selected, palette, |state, format| {
            super::selected_command(state, |target| {
                hearthspace_ipc::frame_layout::Action::ClockDateFormat {
                    target,
                    value: format,
                }
            });
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(0.0.px())
    .padding(Padding::from_vh(4.0.px(), 0.0.px()))
}
