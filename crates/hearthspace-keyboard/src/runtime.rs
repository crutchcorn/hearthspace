use super::*;
use hearthspace_desktop::media::{Player, Transport};
use hearthspace_keyboard_engine::{Controller, Page};
use std::{io, time::Duration};
use tokio::io::unix::AsyncFd;

pub(super) async fn drive(proxy: MessageProxy<Option<Panel>>) -> io::Result<()> {
    let (socket, stream) = transport::connect(&transport::inherited()?)?;
    let socket = tokio::net::UnixDatagram::from_std(socket)?;
    let mut ime = KeyboardIme::connect(stream).map_err(|_| io::ErrorKind::ConnectionAborted)?;
    use std::os::fd::AsFd;
    let fd = ime.connection().as_fd().try_clone_to_owned()?;
    // SAFETY: the registration owns its stable duplicated descriptor until drop.
    let events = unsafe { AsyncFd::register_with_interest(fd, tokio::io::Interest::READABLE) }
        .map_err(io::Error::from)?;
    let mut keyboard = Controller::default();
    let mut preferences = preferences::listen();
    let mut player = Player::default();
    let mut visible = false;

    let (loaded, mut encoder) = tokio::sync::oneshot::channel();
    let mut loader = Some(loaded);
    let mut bytes = [0; 4096];
    let mut epoch = 0;
    let mut modified = false;
    loop {
        let timeout = keyboard.timeout();
        let packet = tokio::select! {
            Some((operation,reply))=preferences.recv()=>{
                if reply.is_closed(){continue;}
                let _=reply.send(ime.configure(&mut keyboard,operation));
                if operation==hearthspace_ipc::keyboard::Operation::Read{continue;}
                None
            }
            Ok(Some(worker))=&mut encoder, if loader.is_none() && !encoder.is_terminated()=> {
                keyboard.install_encoder(Box::new(worker));
                continue;
            }
            result=socket.recv(&mut bytes)=>{
                let count=result?;
                Some(serde_json::from_slice::<Request>(&bytes[..count])?)
            }
            ready=events.readable()=>{
                ready?.clear_ready();
                None
            }
            _=tokio::time::sleep(timeout.unwrap_or(Duration::from_secs(60))),if timeout.is_some()=>None,
        };
        ime.receive()
            .map_err(|_| io::ErrorKind::ConnectionAborted)?;
        // Wayland and contact delivery are separate streams. Retire timers
        // before a new editor can receive a repeat from the previous one.
        if ime.take_reset() {
            keyboard.process(Input::Cancel);
        }
        let (serial, input) = if let Some(request) = packet {
            epoch = request.epoch;
            modified = request.modified;
            match request.input {
                Input::Hide => visible = false,
                Input::Show { .. } => {
                    visible = true;
                    if let Some(sender) = loader.take() {
                        tokio::task::spawn_blocking(move || {
                            let _ = sender.send(futo::Worker::configured());
                        });
                    }
                }
                _ => {}
            }
            (request.serial, request.input)
        } else {
            (ime.serial(), Input::Tick)
        };
        if matches!(input, Input::Hide | Input::Cancel) {
            ime.clear_predictions();
        }
        ime.refresh(&mut keyboard);
        for action in keyboard.process_with_modifiers(input, modified) {
            if let Action::Media(key) = action {
                player.play(match key.as_str() {
                    "Previous" => Transport::Previous,
                    "Skip" => Transport::Next,
                    _ => Transport::PlayPause,
                });
            } else if let Some(action) = ime.route(action, modified, serial) {
                socket
                    .send(&serde_json::to_vec(&Reply { epoch, action })?)
                    .await?;
            }
        }
        ime.refresh(&mut keyboard);
        let panel = &mut keyboard.panel;
        if visible && panel.page == Page::Media {
            let capabilities = player.poll();
            if (panel.media, &panel.title, panel.playing)
                != (capabilities, &player.title, player.playing)
            {
                panel.media = capabilities;
                panel.title.clone_from(&player.title);
                panel.playing = player.playing;
                keyboard.dirty = true;
            }
        } else {
            player = Player::default();
        }
        if std::mem::take(&mut keyboard.dirty)
            && proxy.message(visible.then(|| panel.clone())).is_err()
        {
            return Ok(());
        }
    }
}
