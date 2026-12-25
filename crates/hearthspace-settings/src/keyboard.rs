//! Session preferences live in the keyboard. Never persist consent or words.
use crate::{
    page_components::{note, section, toggle_row},
    state::SettingsApp,
};
use hearthspace_ipc::keyboard::{Operation, Snapshot, request};
use hearthspace_ui_components::{
    controls::{ButtonVariant, form_button_with_icon},
    icons::Icon,
};
use std::time::Duration;
use xilem::style::Style;
use xilem::{
    AnyWidgetView, ViewCtx, WidgetView,
    core::{MessageProxy, NoElement, View},
    masonry::layout::AsUnit,
    tokio::{self, sync::mpsc::UnboundedSender},
    view::{CrossAxisAlignment, flex_col, task_raw},
};

#[derive(Default)]
pub(crate) struct State {
    sender: Option<UnboundedSender<Operation>>,
    snapshot: Option<Snapshot>,
    pending: bool,
    message: Option<&'static str>,
}

impl State {
    fn send(&mut self, operation: Operation) {
        if !self.pending
            && self.snapshot.is_some()
            && self
                .sender
                .as_ref()
                .is_some_and(|s| s.send(operation).is_ok())
        {
            self.pending = true;
            self.message = None;
        }
    }
    fn receive(&mut self, (operation, snapshot): (Operation, Option<Snapshot>)) {
        if operation != Operation::Read {
            self.pending = false;
        }
        self.message = match (operation, snapshot) {
            (_, None) => {
                Some("Connect to the running on-screen keyboard to change these settings.")
            }
            (Operation::Forget, Some(_)) => Some("Learned words cleared."),
            _ => None,
        };
        self.snapshot = snapshot;
    }
}

// Mounted only on this page. Serialize refreshes with edits so that a late
// read can never revert an acknowledged change.
pub(crate) fn task() -> impl View<SettingsApp, (), ViewCtx, Element = NoElement> + use<> {
    task_raw(
        |proxy: MessageProxy<(Operation, Option<Snapshot>)>, state: &mut SettingsApp| {
            let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
            state.keyboard = State {
                sender: Some(sender),
                ..Default::default()
            };
            async move {
                let mut timer = tokio::time::interval(Duration::from_secs(1));
                timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                let mut previous = None;
                loop {
                    let operation = tokio::select! {
                        Some(op)=receiver.recv()=>op,
                        _=timer.tick()=>Operation::Read,
                    };
                    let snapshot = tokio::task::spawn_blocking(move || request(operation).ok())
                        .await
                        .unwrap_or_default();
                    if (operation != Operation::Read || previous != Some(snapshot))
                        && proxy.message((operation, snapshot)).is_err()
                    {
                        break;
                    }
                    previous = Some(snapshot);
                }
            }
        },
        |state: &mut SettingsApp, response| state.keyboard.receive(response),
    )
}

pub(crate) fn view(state: &SettingsApp) -> Box<AnyWidgetView<SettingsApp>> {
    let palette = state.palette();
    let current = state.keyboard.snapshot;
    let disabled = current.is_none() || state.keyboard.pending;
    let learning = current.is_some_and(|s| s.learning);
    let swipe = if current.is_some_and(|s| s.futo) {
        "Powered by FUTO Swipe. Gestures are processed on this device."
    } else {
        "Slide across letters to type English words. Recognition runs on this device. Optional model powered by FUTO Swipe."
    };
    let typing = flex_col((
        toggle_row(
            "Smart taps",
            Some("Use word predictions to help with taps near key edges."),
            current.is_some_and(|s| s.smart_taps),
            disabled,
            |state, on| state.keyboard.send(Operation::SmartTaps(on)),
        ),
        toggle_row(
            "Learn words",
            Some("Remember words typed on this keyboard until you turn this off or the keyboard exits."),
            learning,
            disabled,
            |state, on| state.keyboard.send(Operation::Learn(on)),
        ),
        form_button_with_icon(
            palette,
            Icon::Trash2,
            "Forget learned words",
            ButtonVariant::Quiet,
            disabled || !learning,
            |state: &mut SettingsApp| state.keyboard.send(Operation::Forget),
        ),
        state.keyboard.message.map(|message| note(palette, message)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(8.0.px());
    flex_col((
        section("Typing", typing),
        section("Swipe typing", note(palette, swipe)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(27.0.px())
    .boxed()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        state::SettingsCategory,
        test_support::{Ui, ids},
        ui::tests::{state, view},
    };
    use hearthspace_ui_components::testing::HarnessExt as _;
    use masonry::{
        accesskit::Toggled,
        core::{TextEvent, keyboard::Key},
    };

    #[test]
    fn learning_waits_for_confirmation_and_cannot_survive_disconnect() {
        let (_dir, mut state) = state();
        state.selected_category = SettingsCategory::Keyboard;
        let (sender, mut requests) = tokio::sync::mpsc::unbounded_channel();
        state.keyboard.sender = Some(sender);
        let initial = Snapshot {
            learning: false,
            smart_taps: true,
            futo: true,
        };
        state.keyboard.receive((Operation::Read, Some(initial)));
        let mut ui = Ui::new(state, view, (480, 490));
        let switch = ids(&ui.harness)
            .into_iter()
            .find(|id| {
                ui.harness
                    .access_node_by_id(*id)
                    .is_some_and(|node| node.label().as_deref() == Some("Learn words"))
            })
            .unwrap();
        ui.harness.focus_on_id(Some(switch));
        ui.harness
            .process_text_event(TextEvent::key_up(Key::Character(" ".into())));
        ui.dispatch(&view);
        assert_eq!(requests.try_recv().unwrap(), Operation::Learn(true));
        assert_eq!(
            ui.harness.access_node_by_id(switch).unwrap().toggled(),
            Some(Toggled::False)
        );
        ui.state.keyboard.receive((
            Operation::Learn(true),
            Some(Snapshot {
                learning: true,
                ..initial
            }),
        ));
        ui.state.keyboard.send(Operation::Forget);
        assert_eq!(requests.try_recv().unwrap(), Operation::Forget);
        ui.state.keyboard.receive((Operation::Forget, None));
        ui.state.keyboard.send(Operation::Learn(true));
        assert!(requests.try_recv().is_err());
        ui.state.keyboard.receive((Operation::Read, Some(initial)));
        assert_eq!(ui.state.keyboard.snapshot, Some(initial));
    }
}
