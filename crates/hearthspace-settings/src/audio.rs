//! Draft edits stay local until Apply. Saving a tone never changes the audio route.
mod curve;
mod login;
mod pipeline;
mod presets;
mod view;

use crate::state::SettingsApp;
use curve::Curve;
use presets::Presets;
use std::path::PathBuf;
pub(crate) use view::view;
use xilem::{
    ViewCtx,
    core::{NoElement, View},
    tokio::sync::mpsc::UnboundedSender,
    view::worker,
};

#[derive(Default)]
pub(crate) struct State {
    query: String,
    result_limit: usize,
    curve: Curve,
    presets: Presets,
    preset_name: String,
    sender: Option<UnboundedSender<Request>>,
    busy: bool,
    message: String,
}

enum Request {
    Apply(Curve),
    Disable,
    Presets(Presets),
}

fn directory() -> Result<PathBuf, String> {
    hearthspace_common::config_path()
        .map(|p| p.with_file_name("audio"))
        .map_err(|e| e.to_string())
}

impl State {
    pub(crate) fn load() -> Self {
        let mut state = Self::default();
        match directory().and_then(|dir| presets::load(&dir)) {
            Ok(saved) => state.presets = saved,
            Err(error) => state.message = format!("Could not load tone presets: {error}"),
        }
        match directory().and_then(|dir| login::load(&dir)) {
            Ok((curve, _)) => state.curve = curve,
            Err(e) => state.message = format!("Could not load EQ: {e}"),
        }
        state
    }

    fn receive(&mut self, result: Result<Response, String>) {
        self.busy = false;
        self.message = match result {
            Ok(Response::Presets(saved)) => {
                self.presets = saved;
                self.preset_name.clear();
                "Tone presets saved.".into()
            }
            Ok(Response::Audio(message)) | Err(message) => message,
        };
    }

    fn request(&mut self, request: Request) {
        if self.busy {
            return;
        }
        if self
            .sender
            .as_ref()
            .is_some_and(|s| s.send(request).is_ok())
        {
            self.busy = true;
            self.message = "Updating audio…".into();
        } else {
            self.message = "Audio worker unavailable.".into();
        }
    }
}

#[derive(Debug)]
enum Response {
    Audio(String),
    Presets(Presets),
}

fn execute(request: Request) -> Result<Response, String> {
    match request {
        Request::Disable => login::disable(&directory()?).map(Response::Audio),
        Request::Presets(saved) => {
            presets::save(&directory()?, &saved)?;
            Ok(Response::Presets(saved))
        }
        Request::Apply(curve) => login::apply(&directory()?, &curve).map(Response::Audio),
    }
}

pub(crate) fn restore() -> Result<(), String> {
    login::restore(&directory()?)
}

pub(crate) fn task() -> impl View<SettingsApp, (), ViewCtx, Element = NoElement> {
    worker(
        |proxy, mut rx| async move {
            while let Some(request) = rx.recv().await {
                let result = xilem::tokio::task::spawn_blocking(move || execute(request))
                    .await
                    .unwrap_or_else(|e| Err(e.to_string()));
                drop(proxy.message(result));
            }
        },
        |app: &mut SettingsApp, sender| app.audio.sender = Some(sender),
        |app: &mut SettingsApp, result| app.audio.receive(result),
    )
}

#[cfg(test)]
mod tests;
