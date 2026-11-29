use hearthspace_ipc::PointerDeviceKind;
use xilem::{
    AnyWidgetView, WidgetView,
    masonry::layout::AsUnit,
    style::Style,
    view::{CrossAxisAlignment, flex_col},
};

use crate::{
    input_preferences::{Operation, request},
    page_components::{section, toggle_row},
    state::SettingsApp,
};

pub(crate) fn view(state: &SettingsApp) -> Box<AnyWidgetView<SettingsApp>> {
    let input = state.settings.input;
    let disabled = state.input_preferences.disabled();
    flex_col((
        section(
            "Touchpad",
            flex_col((
                toggle_row(
                    "Two-finger right-click",
                    Some(
                        "Click with two fingers instead of using the touchpad's right-click area.",
                    ),
                    input.two_finger_right_click,
                    disabled,
                    |state, enabled| request(state, Operation::TwoFingerRightClick(enabled)),
                ),
                toggle_row(
                    "Touchpad natural scrolling",
                    Some("Move content in the same direction as your fingers."),
                    input.touchpad_natural_scroll,
                    disabled,
                    |state, enabled| {
                        request(
                            state,
                            Operation::NaturalScroll(PointerDeviceKind::Touchpad, enabled),
                        )
                    },
                ),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(8.0.px()),
        ),
        section(
            "Mouse",
            toggle_row(
                "Mouse natural scrolling",
                Some("Reverse the mouse wheel's scrolling direction."),
                input.mouse_natural_scroll,
                disabled,
                |state, enabled| {
                    request(
                        state,
                        Operation::NaturalScroll(PointerDeviceKind::Mouse, enabled),
                    )
                },
            ),
        ),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(27.0.px())
    .boxed()
}

#[cfg(test)]
mod tests;
