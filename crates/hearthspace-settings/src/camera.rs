//! Optional session helper. The worker serializes changes and status replies.
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::Path,
    time::Duration,
};

use hearthspace_ui_components::controls::{ButtonVariant, form_button};
use xilem::{
    ViewCtx, WidgetView,
    core::{NoElement, View},
    masonry::layout::AsUnit,
    style::Style,
    tokio::{self, sync::mpsc::UnboundedSender},
    view::{CrossAxisAlignment, flex_col, flex_row, worker},
};

use crate::{
    page_components::{note, section},
    state::SettingsApp,
};

#[derive(Default)]
pub(crate) struct State {
    sender: Option<UnboundedSender<&'static str>>,
    snapshot: Option<Snapshot>,
    busy: bool,
    error: bool,
}

#[derive(Debug, PartialEq, Clone)]
struct Snapshot {
    mode: String,
    message: String,
    error: bool,
}

fn request(path: &Path, mode: &str) -> io::Result<Snapshot> {
    let mut command = serde_json::json!({"mode": mode});
    if mode == "image" {
        let file = rfd::FileDialog::new()
            .add_filter("Camera background", &["jpg", "jpeg", "png"])
            .pick_file();
        command = match file {
            Some(path) => serde_json::json!({"mode": mode, "path": path.to_str()}),
            None => serde_json::json!({"mode":"status"}),
        };
    }
    let mut stream = UnixStream::connect(path)?;
    let timeout = Some(Duration::from_secs(5));
    stream.set_read_timeout(timeout)?;
    stream.set_write_timeout(timeout)?;
    writeln!(stream, "{command}")?;
    let mut line = String::new();
    BufReader::new(stream.take(1024)).read_line(&mut line)?;
    let reply: serde_json::Value = serde_json::from_str(&line)?;
    match (
        reply["mode"].as_str(),
        reply["message"].as_str(),
        reply["error"].as_bool(),
    ) {
        (Some(mode), Some(message), Some(error)) => Ok(Snapshot {
            mode: mode.into(),
            message: message.into(),
            error,
        }),
        _ => Err(io::Error::other("Invalid camera reply")),
    }
}

pub(crate) fn task() -> impl View<SettingsApp, (), ViewCtx, Element = NoElement> {
    worker(
        |proxy, mut rx| async move {
            let Some(dir) = std::env::var_os(hearthspace_common::SESSION_DIR_ENV) else {
                return;
            };
            let path = Path::new(&dir).join("camera.sock");
            let mut previous = None;
            let mut timer = tokio::time::interval(Duration::from_secs(1));
            timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                let mode = tokio::select! {
                    next = rx.recv() => match next {Some(mode)=>mode,None=>break},
                    _ = timer.tick() => "status",
                };
                let socket = path.clone();
                let snapshot = tokio::task::spawn_blocking(move || request(&socket, mode))
                    .await
                    .ok()
                    .and_then(Result::ok);
                let action = mode != "status";
                if action || snapshot != previous {
                    previous = snapshot.clone();
                    if proxy.message((action, snapshot)).is_err() {
                        break;
                    }
                }
            }
        },
        |state: &mut SettingsApp, sender| state.camera.sender = Some(sender),
        |state: &mut SettingsApp, (action, snapshot): (bool, Option<Snapshot>)| {
            let camera = &mut state.camera;
            if action {
                camera.busy = false;
                camera.error = snapshot.as_ref().is_none_or(|result| result.error);
            }
            camera.snapshot = snapshot;
        },
    )
}

pub(crate) fn view(state: &SettingsApp) -> Option<impl WidgetView<SettingsApp> + use<>> {
    let camera = &state.camera;
    let snapshot = camera.snapshot.as_ref()?;
    let palette = state.palette();
    let button = |name: &'static str, mode: &'static str| {
        let variant = if snapshot.mode == mode {
            ButtonVariant::Primary
        } else {
            ButtonVariant::Neutral
        };
        form_button(
            palette,
            name,
            variant,
            camera.busy,
            move |state: &mut SettingsApp| {
                let camera = &mut state.camera;
                if !camera.busy
                    && let Some(sender) = &camera.sender
                {
                    camera.busy = sender.send(mode).is_ok();
                    camera.error = !camera.busy;
                }
            },
        )
    };
    let message = if camera.busy {
        "Applying camera settings…"
    } else if camera.error {
        "Couldn’t apply the effect. Check the image and Vulkan driver."
    } else {
        &snapshot.message
    };
    let hint = "Choose an effect, then select Hearthspace Camera in your app. Off removes the virtual camera.";
    let basic = flex_row((
        button("Off", "off"),
        button("Original", "original"),
        button("Blur", "blur"),
    ))
    .gap(6.px());
    let replacement = flex_row((
        button("Green screen", "green"),
        button("Choose image…", "image"),
    ))
    .gap(6.px());
    let controls = flex_col((
        note(palette, hint),
        basic,
        replacement,
        note(palette, message.to_owned()),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(8.px());
    Some(section("Camera effects", controls))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    #[test]
    fn system_camera_routes_one_action_while_confirmation_is_pending() {
        use crate::{
            state::SettingsCategory,
            test_support::Ui,
            ui::tests::{state, view},
        };
        for width in [400, 680] {
            let (_dir, mut app) = state();
            app.selected_category = SettingsCategory::System;
            let (sender, mut rx) = tokio::sync::mpsc::unbounded_channel();
            app.camera.sender = Some(sender);
            app.camera.snapshot = Some(Snapshot {
                mode: "off".into(),
                message: "Off".into(),
                error: false,
            });
            let mut ui = Ui::new(app, view, (width, 780));
            crate::ui::tests::controls_fit_width(&ui, f64::from(width));
            ui.activate(ui.button("Green screen"));
            ui.dispatch(&view);
            assert_eq!(rx.try_recv().unwrap(), "green");
            assert!(ui.state.camera.busy);
            ui.activate(ui.button("Blur"));
            ui.dispatch(&view);
            assert!(rx.try_recv().is_err());
            assert_eq!(ui.state.camera.snapshot.as_ref().unwrap().mode, "off");
        }
    }

    #[test]
    fn live_effect_waits_for_the_workers_confirmed_mode() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("camera.sock");
        let server = UnixListener::bind(&path).unwrap();
        let thread = std::thread::spawn(move || {
            let (mut client, _) = server.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&client).read_line(&mut line).unwrap();
            assert_eq!(line.trim(), r#"{"mode":"green"}"#);
            client
                .write_all(b"{\"mode\":\"blur\",\"message\":\"Streaming\",\"error\":true}\n")
                .unwrap();
        });
        let reply = request(&path, "green").unwrap();
        assert!(reply.error);
        assert_eq!(reply.mode, "blur");
        thread.join().unwrap();
    }
}
