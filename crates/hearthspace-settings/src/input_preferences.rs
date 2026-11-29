//! One serial settings worker keeps pointer preferences off the UI thread.
use hearthspace_ipc::{InputSettings, PointerDeviceKind};
use xilem::{
    core::{MessageProxy, NoElement, View},
    tokio::{self, sync::mpsc::UnboundedSender},
    view::task_raw,
};

use crate::state::SettingsApp;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Operation {
    TwoFingerRightClick(bool),
    NaturalScroll(PointerDeviceKind, bool),
}

#[derive(Default)]
pub(crate) struct State {
    pub(crate) sender: Option<UnboundedSender<Operation>>,
    pub(crate) pending: bool,
}

impl State {
    pub(crate) fn disabled(&self) -> bool {
        self.sender.as_ref().is_none_or(|sender| sender.is_closed())
    }
}

pub(crate) fn request(state: &mut SettingsApp, operation: Operation) {
    if state.input_preferences.pending || state.input_preferences.disabled() {
        return;
    }
    let sent = state
        .input_preferences
        .sender
        .as_ref()
        .is_some_and(|sender| sender.send(operation).is_ok());
    if sent {
        state.input_preferences.pending = true;
        state.status = "Saving input preferences…".into();
    } else {
        state.status = "Input preferences are unavailable.".into();
    }
}

pub(crate) fn receive(state: &mut SettingsApp, result: Result<InputSettings, String>) {
    state.input_preferences.pending = false;
    // Reads received during the save were deferred. Force a post-completion GET
    // even after an error so another Settings window's changes are not lost.
    crate::settings_refresh::local_save_finished(state);
    match result {
        Ok(input) => {
            state.settings.input = input;
            state.status.clear();
        }
        Err(error) => state.status = format!("Failed to save input preferences: {error}"),
    }
}

pub(crate) fn task() -> impl View<SettingsApp, (), xilem::ViewCtx, Element = NoElement> + use<> {
    task_raw(
        |proxy: MessageProxy<Result<InputSettings, String>>, state: &mut SettingsApp| {
            let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
            state.input_preferences.sender = Some(sender);
            let socket = hearthspace_ipc::settings_socket_path().map_err(|error| error.to_string());
            async move {
                while let Some(operation) = receiver.recv().await {
                    let socket = socket.clone();
                    let result = tokio::task::spawn_blocking(move || {
                        let socket = socket?;
                        let saved = match operation {
                            Operation::TwoFingerRightClick(enabled) => {
                                hearthspace_ipc::client_set_two_finger_right_click_at(
                                    &socket, enabled,
                                )
                            }
                            Operation::NaturalScroll(kind, enabled) => {
                                hearthspace_ipc::client_set_natural_scroll_at(
                                    &socket, kind, enabled,
                                )
                            }
                        };
                        saved
                            .map(|settings| settings.input)
                            .map_err(|error| error.to_string())
                    })
                    .await
                    .unwrap_or_else(|error| Err(error.to_string()));
                    if proxy.message(result).is_err() {
                        return;
                    }
                }
            }
        },
        receive,
    )
}
