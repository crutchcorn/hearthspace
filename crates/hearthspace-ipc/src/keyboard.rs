//! Live preferences only. This connection can neither send input nor read words.
use crate::transport;
use nix::{
    sys::socket::{UnixAddr, getsockopt, sockopt::PeerCredentials},
    unistd::geteuid,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io,
    os::{
        linux::net::SocketAddrExt,
        unix::net::{SocketAddr, UnixListener},
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Operation {
    Read,
    SmartTaps(bool),
    Learn(bool),
    Forget,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub smart_taps: bool,
    pub learning: bool,
    pub futo: bool,
}

// The kernel releases this abstract address on exit, including crashes. Scope
// it to the session's settings endpoint and check credentials at both ends.
fn name() -> io::Result<String> {
    let digest = Sha256::digest(
        crate::settings_socket_path()?
            .as_os_str()
            .as_encoded_bytes(),
    );
    Ok(format!(
        "hearthspace.keyboard.{}.{}",
        geteuid(),
        hex::encode(digest)
    ))
}
pub fn listen() -> io::Result<UnixListener> {
    UnixListener::bind_addr(&SocketAddr::from_abstract_name(name()?.as_bytes())?)
}
pub fn same_user(uid: u32) -> bool {
    uid == geteuid().as_raw()
}

pub fn request(operation: Operation) -> io::Result<Snapshot> {
    let deadline = Instant::now() + Duration::from_millis(500);
    let mut stream =
        transport::connect_addr_until(UnixAddr::new_abstract(name()?.as_bytes())?, deadline)?;
    if !same_user(getsockopt(&stream, PeerCredentials)?.uid()) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut line = serde_json::to_vec(&operation)?;
    line.push(b'\n');
    transport::write_until(&mut stream, &line, deadline)?;
    let response = transport::read_line_until(&mut stream, 256, deadline)?;
    Ok(serde_json::from_str(&response)?)
}
