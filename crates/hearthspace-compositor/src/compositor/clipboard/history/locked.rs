//! One private mapping per entry. Independent lifetimes cannot unlock a
//! neighbouring allocation, and moving a transfer never copies its contents.
use super::MAX;
use memmap2::{Advice, MmapMut};
use std::io::{self, Read};
use zeroize::Zeroize;

pub(in crate::compositor) struct LockedBuffer {
    pages: MmapMut,
    len: usize,
}

impl LockedBuffer {
    fn allocate(capacity: usize) -> io::Result<Self> {
        let pages = MmapMut::map_anon(capacity)?;
        pages.advise(Advice::DontDump)?;
        pages.advise(Advice::DontFork)?;
        pages.lock()?;
        Ok(Self { pages, len: 0 })
    }

    pub(super) fn copy(bytes: &[u8]) -> Option<Self> {
        if bytes.is_empty() || bytes.len() > MAX {
            return None;
        }
        let mut buffer = Self::allocate(bytes.len()).ok()?;
        buffer.pages.copy_from_slice(bytes);
        buffer.len = bytes.len();
        Some(buffer)
    }

    pub(super) fn transfer() -> io::Result<Self> {
        // The extra byte distinguishes EOF at the limit from a longer offer.
        Self::allocate(MAX + 1)
    }

    pub(super) fn read_from(&mut self, reader: &mut impl Read) -> io::Result<bool> {
        loop {
            match reader.read(&mut self.pages[self.len..]) {
                Ok(0) => return Ok(true),
                Ok(n) if self.len + n <= MAX => self.len += n,
                Ok(_) => return Err(io::ErrorKind::InvalidData.into()),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(false),
                Err(e) => return Err(e),
            }
        }
    }

    pub(super) fn bytes(&self) -> &[u8] {
        &self.pages[..self.len]
    }

    pub(in crate::compositor) fn text(&self) -> Option<&str> {
        std::str::from_utf8(self.bytes()).ok()
    }
}

impl Drop for LockedBuffer {
    fn drop(&mut self) {
        // Include the overflow byte and interrupted reads. Unmapping after
        // this destructor releases the lock automatically.
        self.pages[..].zeroize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compositor::clipboard::History;

    #[test]
    fn kernel_locks_history_and_excludes_it_from_dumps_and_forks() {
        let buffer = LockedBuffer::copy(b"example").unwrap();
        let address = buffer.pages.as_ptr() as usize;
        let maps = std::fs::read_to_string("/proc/self/smaps").unwrap();
        let mut lines = maps.lines();
        lines
            .find(|line| {
                let Some((lo, hi)) = line
                    .split_whitespace()
                    .next()
                    .and_then(|range| range.split_once('-'))
                else {
                    return false;
                };
                let range =
                    usize::from_str_radix(lo, 16).unwrap()..usize::from_str_radix(hi, 16).unwrap();
                range.contains(&address)
            })
            .unwrap();
        let flags = lines.find(|line| line.starts_with("VmFlags:")).unwrap();
        for expected in ["lo", "dd", "dc"] {
            assert!(
                flags.split_whitespace().any(|flag| flag == expected),
                "{flags}"
            );
        }
    }

    #[test]
    fn denied_lock_skips_capture_without_a_plaintext_fallback() {
        use rustix::process::{Resource, getrlimit, setrlimit};
        const CHILD: &str = "HEARTHSPACE_TEST_DENIED_MLOCK";
        // Never lower the limit for other tests sharing the parent process.
        if std::env::var_os(CHILD).is_none() {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", std::thread::current().name().unwrap()])
                .env(CHILD, "1")
                .status()
                .unwrap();
            assert!(status.success());
            return;
        }
        let mut history = History::default();
        history.record(b"first");
        let mut limit = getrlimit(Resource::Memlock);
        limit.current = Some(0);
        setrlimit(Resource::Memlock, limit).unwrap();
        history.record(b"second");
        assert!(LockedBuffer::transfer().is_err());
        assert_eq!(history.entries().len(), 1);
        assert_eq!(history.entries()[0].1.text(), Some("first"));
    }

    #[test]
    fn full_transfer_requires_eof_and_rejects_one_extra_byte() {
        let bytes = vec![b'x'; MAX + 1];
        let mut buffer = LockedBuffer::transfer().unwrap();
        assert!(buffer.read_from(&mut &bytes[..MAX]).unwrap());
        assert_eq!(buffer.bytes().len(), MAX);
        let mut oversized = LockedBuffer::transfer().unwrap();
        assert_eq!(
            oversized.read_from(&mut &bytes[..]).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
    }
}
