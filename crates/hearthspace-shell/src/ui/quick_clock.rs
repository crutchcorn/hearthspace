//! The clock popup is a read-only calendar. Format controls live in Change layout.
use super::{
    ShellState,
    popup::{self, PopupKind},
    search_focus::{Record, focus_on_activation},
    state::ShellOutputInstance,
};
use xilem::WidgetView;

pub(super) fn size(
    state: &ShellState,
    output: &ShellOutputInstance,
) -> xilem::dpi::LogicalSize<f64> {
    let mut size = popup::size(output, PopupKind::Controls, 320.0, 200.0);
    if let Some(frame) = state
        .frame_layout
        .snapshot
        .outputs
        .iter()
        .find(|frame| frame.output == output.key())
    {
        if frame.rect.width > 0.0 {
            size.width = size.width.min((frame.rect.width - 24.0).max(1.0));
        }
        if frame.rect.height > 0.0 {
            size.height = size.height.min((frame.rect.height - 24.0).max(1.0));
        }
    }
    size
}

pub(super) fn panel(output: &ShellOutputInstance) -> impl WidgetView<ShellState> + use<> {
    // The calendar has no buttons. Focus its group so Escape still reaches the popup.
    let target = super::search_focus::FocusTarget::default();
    let calendar = Record {
        inner: super::popup_group::group("Calendar", super::quick_panel::calendar::view())
            .focusable(),
        target: target.clone(),
    };
    focus_on_activation(
        popup::panel_named(output, PopupKind::Controls, "Date and time", calendar),
        target,
        output.key().to_owned(),
    )
    .with_dismiss(ShellState::dismiss_controls)
    .dismiss_directly()
}
