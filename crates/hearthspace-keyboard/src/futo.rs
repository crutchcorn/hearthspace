//! Optional CPU ExecuTorch runtime. Keep interpreter startup and all model
//! dependencies out of the keyboard process and the normal build.
use hearthspace_keyboard_engine::swipe::{Emissions, Encoder};
use std::{
    io::{self, Read, Write},
    os::{fd::OwnedFd, unix::net::UnixStream},
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

pub struct Worker {
    child: Child,
    socket: UnixStream,
    ready: bool,
    failed: bool,
    pub queries: usize,
    vocabulary: Vec<String>,
}

impl Worker {
    pub(super) fn configured() -> Option<Self> {
        let data = std::env::var_os("XDG_DATA_HOME")
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME").map(|home| Path::new(&home).join(".local/share"))
            })?;
        let root = data.join("hearthspace/swipe");
        if !root.join("encoder.pte").is_file() {
            return None;
        }
        Self::start(&root).ok()
    }
    pub fn start(root: &Path) -> io::Result<Self> {
        let model = root.join("encoder.pte");
        if hearthspace_common::model_digest(&model)?
            != "sha256:725242bab5d14345e96ff214e8de2bfbc1f962c232d320df9c24cb82ffd1fbaf"
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unexpected swipe model",
            ));
        }
        let vocabulary = std::fs::read_to_string(root.join("vocab.txt"))
            .unwrap_or_default()
            .lines()
            .take(32768)
            .map(str::to_ascii_lowercase)
            .filter(|s| (2..=20).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase()))
            .collect();
        let (socket, remote) = UnixStream::pair()?;
        let output = remote.try_clone()?;
        let native = root.join("swipe-encoder");
        let mut command = if native.is_file() {
            Command::new(native)
        } else {
            let mut python = Command::new(root.join("venv/bin/python"));
            python.args(["-I", "-c", include_str!("futo.py")]);
            python
        };
        let child = command
            .arg(model)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .stdin(Stdio::from(OwnedFd::from(remote)))
            .stdout(Stdio::from(OwnedFd::from(output)))
            .spawn()?;
        Ok(Self {
            child,
            socket,
            ready: false,
            failed: false,
            queries: 0,
            vocabulary,
        })
    }

    pub fn ready(&mut self, wait: Duration) -> io::Result<bool> {
        if self.failed {
            return Ok(false);
        }
        if !self.ready {
            self.socket.set_read_timeout(Some(wait))?;
            let mut byte = [0];
            match self.socket.read_exact(&mut byte) {
                Ok(()) if byte[0] == b'R' => self.ready = true,
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                    ) =>
                {
                    return Ok(false);
                }
                Err(e) => return Err(e),
                _ => return Err(io::ErrorKind::InvalidData.into()),
            }
        }
        Ok(true)
    }

    fn query(
        &mut self,
        path: &[[f32; 2]; 64],
        keys: &[[f32; 2]; 26],
    ) -> io::Result<Option<Emissions>> {
        if !self.ready(Duration::from_millis(1))? {
            return Ok(None);
        }
        let limit = Some(Duration::from_millis(35));
        self.socket.set_write_timeout(limit)?;
        self.socket.set_read_timeout(limit)?;
        let bytes: Vec<_> = path
            .iter()
            .chain(keys)
            .flatten()
            .flat_map(|x| x.to_ne_bytes())
            .collect();
        self.socket.write_all(&bytes)?;
        let mut reply = [0; 32 * 27 * 4];
        self.socket.read_exact(&mut reply)?;
        let mut frames = [[0.; 27]; 32];
        for (dst, raw) in frames.iter_mut().flatten().zip(reply.as_chunks::<4>().0) {
            *dst = f32::from_ne_bytes(*raw);
            if dst.is_nan() {
                return Err(io::ErrorKind::InvalidData.into());
            }
        }
        self.queries += 1;
        Ok(Some(frames))
    }
}

impl Encoder for Worker {
    fn active(&self) -> bool {
        self.queries > 0 && !self.failed
    }
    fn vocabulary(&self) -> &[String] {
        &self.vocabulary
    }
    fn encode(&mut self, path: &[[f32; 2]; 64], keys: &[[f32; 2]; 26]) -> Option<Emissions> {
        match self.query(path, keys) {
            Ok(frames) => frames,
            Err(_) => {
                self.failed = true;
                let _ = self.child.kill();
                let _ = self.child.wait();
                eprintln!("Swipe encoder unavailable, using geometry");
                None
            }
        }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
