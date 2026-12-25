//! Clipboard ownership stays with the source until a user selects a saved entry.
use super::App;
use smithay::wayland::selection::data_device::request_data_device_client_selection;
use std::{
    io,
    os::unix::net::UnixStream,
    sync::Arc,
    time::{Duration, Instant},
};

mod clean;
mod locked;
use locked::LockedBuffer;

const LIMIT: usize = 20;
const MAX: usize = 16 * 1024;
#[derive(Default)]
pub(in crate::compositor) struct History {
    next: u64,
    entries: Vec<(u64, Arc<LockedBuffer>)>,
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
    bytes: LockedBuffer,
    deadline: Instant,
}
impl Transfer {
    fn request(app: &App, mime: String, id: u64) -> Option<Self> {
        let bytes = LockedBuffer::transfer().ok()?;
        let (reader, writer) = UnixStream::pair().ok()?;
        reader.set_nonblocking(true).ok()?;
        request_data_device_client_selection(&app._seat, mime, writer.into()).ok()?;
        Some(Self {
            id,
            reader,
            bytes,
            deadline: Instant::now() + Duration::from_secs(2),
        })
    }
    fn poll(&mut self) -> io::Result<bool> {
        if Instant::now() >= self.deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.bytes.read_from(&mut self.reader)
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
        if let Some(buffer) = LockedBuffer::copy(bytes) {
            self.insert(self.next, buffer);
        }
    }
    fn insert(&mut self, id: u64, buffer: LockedBuffer) {
        let bytes = buffer.bytes();
        if bytes.is_empty() || bytes.contains(&0) || buffer.text().is_none() {
            return;
        }
        if self
            .entries
            .iter()
            .any(|(newer, value)| *newer > id && value.bytes() == bytes)
        {
            return;
        }
        self.entries.retain(|(_, value)| value.bytes() != bytes);
        let pos = self.entries.partition_point(|(other, _)| *other > id);
        self.entries.insert(pos, (id, Arc::new(buffer)));
        self.entries.truncate(LIMIT);
        self.changed = true;
    }
    pub(in crate::compositor) fn entries(&self) -> &[(u64, Arc<LockedBuffer>)] {
        &self.entries
    }
    fn poll(&mut self) {
        let pending = std::mem::take(&mut self.transfers);
        for mut t in pending {
            match t.poll() {
                Ok(true) => self.insert(t.id, t.bytes),
                Ok(false) => self.transfers.push(t),
                Err(_) => {}
            }
        }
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
        assert_eq!(h.entries.last().unwrap().1.text().unwrap(), "1");
        h.record(b"1");
        h.record("🦀\n  ".as_bytes());
        for bytes in [&b""[..], &[255], b"secret\0", &vec![b'x'; MAX + 1]] {
            h.record(bytes);
        }
        assert_eq!(h.entries.len(), LIMIT);
        assert_eq!(h.entries[0].1.text().unwrap(), "🦀\n  ");
        assert_eq!(h.entries[1].1.text().unwrap(), "1");
        assert_eq!(
            h.entries.iter().filter(|e| e.1.text() == Some("1")).count(),
            1
        );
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
            bytes: LockedBuffer::transfer().unwrap(),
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
        assert_eq!(
            h.entries
                .iter()
                .map(|(id, b)| (*id, b.text().unwrap()))
                .collect::<Vec<_>>(),
            [(2, "later"), (1, "earlier")]
        );
        let mut stalled = transfer(&mut h);
        stalled.write_all(b"private").unwrap();
        h.clear();
        drop(stalled);
        h.poll();
        assert!(h.entries.is_empty());
        assert!(h.timeout().is_none());
    }
}
