//! Clipboard ownership stays with the source until a user selects a saved entry.
use super::App;
use smithay::wayland::selection::data_device::request_data_device_client_selection;
use std::{
    io::{self, Read},
    os::unix::net::UnixStream,
    time::{Duration, Instant},
};

mod clean;

const LIMIT: usize = 20;
const MAX: usize = 16 * 1024;
#[derive(Default)]
pub(in crate::compositor) struct History {
    next: u64,
    entries: Vec<(u64, String)>,
    offered: Option<String>,
    current_mime: Option<String>,
    clean: Option<clean::Job>,
    transfers: Vec<Transfer>,
    pub(in crate::compositor) changed: bool,
    pub(in crate::compositor) sensitive: bool,
}
struct Transfer {
    id: u64,
    reader: UnixStream,
    bytes: Vec<u8>,
    deadline: Instant,
}
impl Transfer {
    fn request(app: &App, mime: String, id: u64) -> Option<Self> {
        let (reader, writer) = UnixStream::pair().ok()?;
        reader.set_nonblocking(true).ok()?;
        request_data_device_client_selection(&app._seat, mime, writer.into()).ok()?;
        Some(Self {
            id,
            reader,
            bytes: vec![],
            deadline: Instant::now() + Duration::from_secs(2),
        })
    }
    fn poll(&mut self) -> io::Result<bool> {
        if Instant::now() >= self.deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let mut buf = [0; 4096];
        loop {
            match self.reader.read(&mut buf) {
                Ok(0) => return Ok(true),
                Ok(n) if self.bytes.len() + n <= MAX => self.bytes.extend_from_slice(&buf[..n]),
                Ok(_) => return Err(io::ErrorKind::InvalidData.into()),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(false),
                Err(e) => return Err(e),
            }
        }
    }
}

impl History {
    pub(in crate::compositor) fn clear(&mut self) {
        self.cancel_clean();
        self.entries.clear();
        self.offered = None;
        self.transfers.clear();
        self.changed = true;
    }
    pub(in crate::compositor) fn timeout(&self) -> Option<Duration> {
        if self.offered.is_some() {
            Some(Duration::ZERO)
        } else if !self.transfers.is_empty() || self.clean.is_some() {
            Some(Duration::from_millis(25))
        } else {
            None
        }
    }
    // Smithay calls new_selection before installing the new source. Defer
    // the request until dispatch finishes, superseding any unrequested offer.
    pub(super) fn offer(&mut self, types: Option<Vec<String>>) {
        self.new_clean_offer();
        self.current_mime = None;
        self.offered = None;
        let Some(types) = types else { return };
        if self.sensitive
            || types.iter().any(|m| {
                matches!(
                    m.as_str(),
                    "x-kde-passwordManagerHint"
                        | "application/x-kde-passwordManagerHint"
                        | "application/x-keepassxc-secret"
                        | "text/uri-list"
                        | "x-special/gnome-copied-files"
                )
            })
        {
            return;
        }
        self.offered = ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"]
            .iter()
            .find_map(|wanted| {
                types
                    .iter()
                    .find(|m| m.eq_ignore_ascii_case(wanted))
                    .cloned()
            });
        self.current_mime = self.offered.clone();
    }
    pub(super) fn record(&mut self, bytes: &[u8]) {
        self.cancel_clean();
        self.current_mime = None;
        self.offered = None;
        self.next += 1;
        self.insert(self.next, bytes);
    }
    fn insert(&mut self, id: u64, bytes: &[u8]) {
        if bytes.is_empty() || bytes.len() > MAX || bytes.contains(&0) {
            return;
        }
        let Ok(text) = std::str::from_utf8(bytes) else {
            return;
        };
        if self
            .entries
            .iter()
            .any(|(newer, value)| *newer > id && value == text)
        {
            return;
        }
        self.entries.retain(|(_, value)| value != text);
        let pos = self.entries.partition_point(|(other, _)| *other > id);
        self.entries.insert(pos, (id, text.to_owned()));
        self.entries.truncate(LIMIT);
        self.changed = true;
    }
    pub(in crate::compositor) fn entries(&self) -> &[(u64, String)] {
        &self.entries
    }
    fn poll(&mut self) {
        let mut pending = std::mem::take(&mut self.transfers);
        pending.retain_mut(|t| match t.poll() {
            Ok(true) => {
                self.insert(t.id, &t.bytes);
                false
            }
            Ok(false) => true,
            Err(_) => false,
        });
        self.transfers = pending;
    }
}
impl App {
    pub(in crate::compositor) fn capture_clipboard(&mut self) {
        if self.session_locked() {
            self.history.clear();
            return;
        }
        self.history.poll();
        self.drive_clean_clipboard();
        if let Some(mime) = self.history.offered.take()
            && let Some(transfer) = Transfer::request(self, mime, self.history.next + 1)
        {
            let h = &mut self.history;
            if h.transfers.len() == 4 {
                h.transfers.remove(0);
            }
            h.next += 1;
            h.transfers.push(transfer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn history_is_bounded_and_keeps_the_latest_distinct_copy() {
        let mut h = History::default();
        for n in 0..=LIMIT {
            h.record(n.to_string().as_bytes());
        }
        assert_eq!(h.entries.len(), LIMIT);
        assert_eq!(h.entries.last().unwrap().1, "1");
        h.record(b"1");
        h.record("🦀\n  ".as_bytes());
        for bytes in [&b""[..], &[255], b"secret\0", &vec![b'x'; MAX + 1]] {
            h.record(bytes);
        }
        assert_eq!(h.entries.len(), LIMIT);
        assert_eq!(h.entries[0].1, "🦀\n  ");
        assert_eq!(h.entries[1].1, "1");
        assert_eq!(h.entries.iter().filter(|e| e.1 == "1").count(), 1);
    }

    #[test]
    fn private_and_file_offers_supersede_pending_text_without_being_read() {
        let mut h = History::default();
        for format in [
            "x-kde-passwordManagerHint",
            "text/uri-list",
            "x-special/gnome-copied-files",
        ] {
            h.offer(Some(vec![
                "text/plain".into(),
                "text/plain;charset=UTF-8".into(),
            ]));
            assert_eq!(h.offered.as_deref(), Some("text/plain;charset=UTF-8"));
            h.offer(Some(vec!["text/plain".into(), format.into()]));
            assert!(h.offered.is_none());
        }
        h.sensitive = true;
        h.offer(Some(vec!["text/plain".into()]));
        assert!(h.offered.is_none());
    }

    fn transfer(h: &mut History) -> UnixStream {
        let (reader, writer) = UnixStream::pair().unwrap();
        reader.set_nonblocking(true).unwrap();
        h.next += 1;
        h.transfers.push(Transfer {
            id: h.next,
            reader,
            bytes: Vec::new(),
            deadline: Instant::now() + Duration::from_secs(2),
        });
        writer
    }
    #[test]
    fn late_reads_keep_copy_order_and_clear_cancels_inflight_data() {
        let mut h = History::default();
        let mut slow = transfer(&mut h);
        slow.write_all(b"ear").unwrap();
        h.poll();
        assert!(h.entries.is_empty());
        h.record(b"later");
        slow.write_all(b"lier").unwrap();
        drop(slow);
        h.poll();
        assert_eq!(h.entries, [(2, "later".into()), (1, "earlier".into())]);
        let mut stalled = transfer(&mut h);
        stalled.write_all(b"private").unwrap();
        h.clear();
        drop(stalled);
        h.poll();
        assert!(h.entries.is_empty());
        assert!(h.timeout().is_none());
    }
}
