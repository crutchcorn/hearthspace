//! Keep D-Bus calls off the compositor loop. Bind actions to the advertised owner.
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::Duration;
use zbus::blocking::{Proxy, connection::Builder, fdo::DBusProxy};
#[derive(Clone, Copy)]
pub enum Transport {
    Previous,
    PlayPause,
    Next,
}
struct Request {
    index: usize,
    owner: String,
    when: std::time::Instant,
}
struct Worker {
    sender: SyncSender<Request>,
    updates: Receiver<(String, [bool; 3])>,
}
#[derive(Default)]
pub struct Player {
    worker: Option<Worker>,
    owner: String,
    enabled: [bool; 3],
}
impl Player {
    pub fn poll(&mut self) -> [bool; 3] {
        let worker = self.worker.get_or_insert_with(|| {
            let (tx, requests) = sync_channel::<Request>(1);
            let (updates, rx) = sync_channel(1);
            std::thread::spawn(move || {
                let Ok(bus) = Builder::session()
                    .and_then(|builder| builder.method_timeout(Duration::from_millis(500)).build())
                else {
                    return;
                };
                let Ok(dbus) = DBusProxy::new(&bus) else {
                    return;
                };
                loop {
                    let player = dbus
                        .list_names()
                        .ok()
                        .into_iter()
                        .flatten()
                        .filter(|n| n.as_str().starts_with("org.mpris.MediaPlayer2."))
                        .find_map(|n| {
                            let owner = dbus.get_name_owner(n.into()).ok()?;
                            Proxy::new(
                                &bus,
                                owner,
                                "/org/mpris/MediaPlayer2",
                                "org.mpris.MediaPlayer2.Player",
                            )
                            .ok()
                        });
                    let mut enabled = [false; 3];
                    if let Some(p) = &player {
                        let playing = p
                            .get_property::<String>("PlaybackStatus")
                            .is_ok_and(|s| s == "Playing");
                        enabled = [
                            "CanGoPrevious",
                            if playing { "CanPause" } else { "CanPlay" },
                            "CanGoNext",
                        ]
                        .map(|name| p.get_property(name).unwrap_or(false));
                    }
                    let owner = player
                        .as_ref()
                        .map(|p| p.destination().to_string())
                        .unwrap_or_default();
                    if updates.send((owner.clone(), enabled)).is_err() {
                        break;
                    }
                    match requests.recv_timeout(Duration::from_millis(700)) {
                        Ok(r)
                            if r.owner == owner
                                && r.when.elapsed() < Duration::from_millis(500)
                                && enabled[r.index] =>
                        {
                            let i = r.index;
                            if let Some(p) = player {
                                let _ = p.call_method(["Previous", "PlayPause", "Next"][i], &());
                            }
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                        _ => {}
                    }
                }
            });
            Worker {
                sender: tx,
                updates: rx,
            }
        });
        if let Ok((owner, enabled)) = worker.updates.try_recv() {
            self.owner = owner;
            self.enabled = enabled
        }
        self.enabled
    }
    pub fn play(&self, action: Transport) {
        let index = action as usize;
        if let Some(worker) = &self.worker
            && self.enabled[index]
        {
            let _ = worker.sender.try_send(Request {
                owner: self.owner.clone(),
                index,
                when: std::time::Instant::now(),
            });
        }
    }
}

#[cfg(test)]
mod tests;
