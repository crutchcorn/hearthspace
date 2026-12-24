//! The session passes each sibling one end of an anonymous socket on stdin.
//! Only rendezvous messages use that socket. A replacement process supplies
//! fresh control and Wayland descriptors, so no queued inputs survive restart.
use rustix::net::{
    self, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer,
    SendAncillaryMessage, SendFlags,
};
use std::{
    io::{self, IoSlice, IoSliceMut},
    mem::MaybeUninit,
    os::{
        fd::AsFd,
        unix::net::{UnixDatagram, UnixStream},
    },
};

pub fn inherited() -> io::Result<UnixDatagram> {
    let channel = io::stdin().as_fd().try_clone_to_owned()?;
    rustix::stdio::dup2_stdin(std::fs::File::open("/dev/null")?)?;
    Ok(UnixDatagram::from(channel))
}

pub fn connect(broker: &UnixDatagram) -> io::Result<(UnixDatagram, UnixStream)> {
    let (control, peer) = UnixDatagram::pair()?;
    let (client, server) = UnixStream::pair()?;
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(2))];
    let handles = [peer.as_fd(), server.as_fd()];
    let mut ancillary = SendAncillaryBuffer::new(&mut space);
    if !ancillary.push(SendAncillaryMessage::ScmRights(&handles)) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    net::sendmsg(
        broker,
        &[IoSlice::new(b"K")],
        &mut ancillary,
        SendFlags::NOSIGNAL,
    )?;
    control.set_nonblocking(true)?;
    Ok((control, client))
}

pub fn accept(broker: &UnixDatagram) -> io::Result<(UnixDatagram, UnixStream)> {
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(2))];
    let mut ancillary = RecvAncillaryBuffer::new(&mut space);
    net::recvmsg(
        broker,
        &mut [IoSliceMut::new(&mut [0])],
        &mut ancillary,
        RecvFlags::CMSG_CLOEXEC | RecvFlags::DONTWAIT,
    )?;
    let Some(RecvAncillaryMessage::ScmRights(mut fds)) = ancillary.drain().next() else {
        return Err(io::ErrorKind::InvalidData.into());
    };
    let control = UnixDatagram::from(fds.next().ok_or(io::ErrorKind::InvalidData)?);
    control.set_nonblocking(true)?;
    Ok((
        control,
        UnixStream::from(fds.next().ok_or(io::ErrorKind::InvalidData)?),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn replacement_never_receives_queued_contacts_or_edits() {
        let (a, b) = UnixDatagram::pair().unwrap();
        let (old, mut first) = connect(&b).unwrap();
        let (previous, mut server) = accept(&a).unwrap();
        previous.send(b"held").unwrap();
        first.write_all(b"x").unwrap();
        drop((old, first));
        let (new, mut second) = connect(&b).unwrap();
        let (next, mut replacement) = accept(&a).unwrap();
        let mut buf = [0; 4];
        assert_eq!(
            new.recv(&mut buf).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        next.send(b"show").unwrap();
        assert_eq!(new.recv(&mut buf).unwrap(), 4);
        assert_eq!(&buf, b"show");
        second.write_all(b"y").unwrap();
        replacement.read_exact(&mut buf[..1]).unwrap();
        assert_eq!(buf[0], b'y');
        server.read_exact(&mut buf[..1]).unwrap();
        assert_eq!(buf[0], b'x');
    }
}
