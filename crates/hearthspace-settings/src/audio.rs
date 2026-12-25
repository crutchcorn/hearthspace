//! Draft edits stay local until Apply. Saving a tone never changes the audio route.
mod curve;
mod pipeline;
mod presets;
mod view;

use crate::state::SettingsApp;
use curve::Curve;
use presets::Presets;
use std::{fs, path::PathBuf};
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
        let result = directory().and_then(|dir| {
            let bytes = match fs::read(dir.join("curve.json")) {
                Ok(b) => b,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Curve::default()),
                Err(e) => return Err(e.to_string()),
            };
            let (model, gains) = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            let curve = Curve { model, gains };
            curve.validate()?;
            Ok(curve)
        });
        match result {
            Ok(curve) => state.curve = curve,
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
        Request::Disable => pipeline::disable().map(Response::Audio),
        Request::Presets(saved) => {
            presets::save(&directory()?, &saved)?;
            Ok(Response::Presets(saved))
        }
        Request::Apply(curve) => {
            let dir = directory()?;
            let status = pipeline::apply(&dir, &curve)?;
            let data = serde_json::to_vec(&(curve.model, curve.gains)).unwrap();
            let tmp = dir.join("curve.tmp");
            fs::write(&tmp, data)
                .and_then(|_| fs::rename(tmp, dir.join("curve.json")))
                .map_err(|e| format!("{status} Could not save curve: {e}"))?;
            Ok(Response::Audio(status))
        }
    }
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
