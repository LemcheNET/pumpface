//! Passing the lease from the broker to the daemon over a Unix socket.
//!
//! The broker connects before it asks for the lease, so that it never takes the panel with nobody
//! to draw on it. It then sends one byte with the file descriptor attached. The connection stays
//! open for as long as the lease is in use: when either side closes it, the other lets go.

use rustix::{
    net::{
        RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, ReturnFlags, SendAncillaryBuffer,
        SendAncillaryMessage, SendFlags, recvmsg, sendmsg,
    },
    process::geteuid,
};
use std::{
    env, fs,
    io::{self, ErrorKind, IoSlice, IoSliceMut},
    mem::MaybeUninit,
    os::{
        fd::{AsFd, BorrowedFd, OwnedFd},
        unix::{
            fs::{DirBuilderExt, MetadataExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::{Path, PathBuf},
};

/// The version of the protocol, which is also the one byte that is sent.
const VERSION: u8 = 1;

/// What arrived on a connection.
#[derive(Debug)]
pub enum Received {
    /// The file descriptor of a lease.
    Lease(OwnedFd),
    /// The other side closed the connection.
    Closed,
}

/// The socket of a daemon that runs as a system service.
pub const SYSTEM_SOCKET: &str = "/run/pumpface/handover.sock";

/// The socket of a daemon that a user runs: `$XDG_RUNTIME_DIR/pumpface/handover.sock`.
pub fn user_socket() -> io::Result<PathBuf> {
    let folder = env::var_os("XDG_RUNTIME_DIR")
        .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "XDG_RUNTIME_DIR is not set"))?;
    Ok(Path::new(&folder).join("pumpface/handover.sock"))
}

/// Connects to the daemon: at `path` if there is one, or else to the system service, or else to the
/// one this user runs.
pub fn connect(path: Option<&Path>) -> io::Result<UnixStream> {
    match path {
        Some(path) => UnixStream::connect(path),
        None => match UnixStream::connect(SYSTEM_SOCKET) {
            // It is there, but this user is not in its group: do not look any further.
            Err(e) if e.kind() != ErrorKind::PermissionDenied => {
                UnixStream::connect(user_socket()?)
            }
            result => result,
        },
    }
}

/// Who may connect to the daemon. The kernel enforces it, with the permissions of the socket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Only the user the daemon runs as.
    Owner,
    /// Every member of the group the daemon runs as.
    Group,
}

/// The daemon's end of the socket.
pub struct Listener {
    socket: UnixListener,
}

impl Listener {
    /// Listens on `path`. With [`Access::Owner`], the folder is made if it is missing.
    ///
    /// Replaces a socket that a daemon left behind, but refuses to take over from one that runs.
    pub fn bind(path: &Path, access: Access) -> io::Result<Self> {
        let private = access == Access::Owner;
        let folder = path.parent().ok_or(ErrorKind::InvalidInput)?;
        if private {
            fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
        }
        // Whoever can write to the folder can put another socket in the place of this one.
        let (forbidden, rule) = if private { (0o077, "open") } else { (0o022, "write to") };
        let found = fs::symlink_metadata(folder)?;
        if !found.is_dir() || found.uid() != geteuid().as_raw() || found.mode() & forbidden != 0 {
            let text =
                format!("{} must be a folder that only its owner can {rule}", folder.display());
            return Err(io::Error::new(ErrorKind::PermissionDenied, text));
        }
        if UnixStream::connect(path).is_ok() {
            return Err(io::Error::new(ErrorKind::AddrInUse, "another pumpfaced is running"));
        }
        match fs::remove_file(path) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let socket = UnixListener::bind(path)?;
        // Connecting needs the right to write.
        let mode = if private { 0o600 } else { 0o660 };
        fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
        Ok(Self { socket })
    }

    /// Accepts a connection.
    pub fn accept(&self) -> io::Result<UnixStream> {
        Ok(self.socket.accept()?.0)
    }
}

impl AsFd for Listener {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.socket.as_fd()
    }
}

/// Sends the file descriptor of a lease.
pub fn send(stream: &UnixStream, lease: BorrowedFd<'_>) -> io::Result<()> {
    let fds = [lease];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut ancillary = SendAncillaryBuffer::new(&mut space);
    if !ancillary.push(SendAncillaryMessage::ScmRights(&fds)) {
        return Err(ErrorKind::OutOfMemory.into());
    }
    sendmsg(stream, &[IoSlice::new(&[VERSION])], &mut ancillary, SendFlags::NOSIGNAL)?;
    Ok(())
}

/// Receives what the other side sent. Call it when the stream is readable; it does not wait.
pub fn receive(stream: impl AsFd) -> io::Result<Received> {
    let mut byte = [0];
    let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
    let mut ancillary = RecvAncillaryBuffer::new(&mut space);
    let got = recvmsg(
        stream,
        &mut [IoSliceMut::new(&mut byte)],
        &mut ancillary,
        RecvFlags::DONTWAIT | RecvFlags::CMSG_CLOEXEC,
    )?;
    let mut fds = Vec::new();
    for message in ancillary.drain() {
        if let RecvAncillaryMessage::ScmRights(sent) = message {
            fds.extend(sent);
        }
    }
    if got.bytes == 0 {
        return Ok(Received::Closed);
    }
    match fds.pop() {
        Some(fd)
            if byte == [VERSION] && fds.is_empty() && !got.flags.contains(ReturnFlags::CTRUNC) =>
        {
            Ok(Received::Lease(fd))
        }
        _ => Err(io::Error::new(ErrorKind::InvalidData, "not a pumpface handover")),
    }
}
