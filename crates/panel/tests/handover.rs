//! The socket between the broker and the daemon, with ordinary files in place of a lease.

use pumpface_panel::{
    Panel,
    handover::{Access, Listener, Received, connect, receive, send},
};
use std::{
    fs::{self, File},
    io::{ErrorKind, Read, Seek, Write},
    os::{
        fd::AsFd,
        unix::{fs::PermissionsExt, net::UnixStream},
    },
};

#[test]
fn passes_a_file_descriptor() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("pumpface/handover.sock");
    let listener = Listener::bind(&path, Access::Owner).unwrap();
    let broker = connect(Some(&path)).unwrap();
    let daemon = listener.accept().unwrap();
    assert_eq!(receive(&daemon).err().unwrap().kind(), ErrorKind::WouldBlock);

    let mut file = tempfile::tempfile().unwrap();
    file.write_all(b"the lease").unwrap();
    file.rewind().unwrap();
    send(&broker, file.as_fd()).unwrap();
    let Received::Lease(fd) = receive(&daemon).unwrap() else { panic!("no lease") };
    let mut text = String::new();
    File::from(fd).read_to_string(&mut text).unwrap();
    assert_eq!(text, "the lease");

    drop(broker);
    assert!(matches!(receive(&daemon).unwrap(), Received::Closed));
}

#[test]
fn refuses_anything_else() {
    let file = tempfile::tempfile().unwrap();
    let (mut broker, daemon) = UnixStream::pair().unwrap();
    broker.write_all(&[1]).unwrap();
    assert_eq!(receive(&daemon).err().unwrap().kind(), ErrorKind::InvalidData, "no descriptor");
    broker.write_all(&[9]).unwrap();
    assert_eq!(receive(&daemon).err().unwrap().kind(), ErrorKind::InvalidData, "wrong version");
    // A file is not a display.
    assert!(Panel::new(file.into(), 720, 1280).is_err());
}

#[test]
fn one_daemon_at_a_time() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("pumpface/handover.sock");
    let first = Listener::bind(&path, Access::Owner).unwrap();
    assert_eq!(Listener::bind(&path, Access::Owner).err().unwrap().kind(), ErrorKind::AddrInUse);
    // A socket left behind by a daemon that stopped is replaced.
    drop(first);
    assert!(path.exists());
    Listener::bind(&path, Access::Owner).unwrap();
}

#[test]
fn refuses_a_folder_others_can_open() {
    let folder = tempfile::tempdir().unwrap();
    let open = folder.path().join("open");
    fs::create_dir(&open).unwrap();
    fs::set_permissions(&open, fs::Permissions::from_mode(0o755)).unwrap();
    let error = Listener::bind(&open.join("handover.sock"), Access::Owner).err().unwrap();
    assert_eq!(error.kind(), ErrorKind::PermissionDenied);
}

#[test]
fn the_socket_lets_in_the_owner_or_the_group() {
    for (access, mode) in [(Access::Owner, 0o600), (Access::Group, 0o660)] {
        let folder = tempfile::tempdir().unwrap();
        // Not what the umask of whoever runs the test makes of it.
        fs::set_permissions(folder.path(), fs::Permissions::from_mode(0o700)).unwrap();
        let path = folder.path().join("handover.sock");
        let listener = Listener::bind(&path, access).unwrap();
        let found = path.symlink_metadata().unwrap().permissions().mode();
        assert_eq!(found & 0o777, mode, "{access:?}");
        let _broker = connect(Some(&path)).unwrap();
        listener.accept().unwrap();
    }
}

#[test]
fn a_shared_folder_must_exist_and_be_safe() {
    let folder = tempfile::tempdir().unwrap();
    let shared = folder.path().join("shared");
    let path = shared.join("handover.sock");
    assert_eq!(Listener::bind(&path, Access::Group).err().unwrap().kind(), ErrorKind::NotFound);
    fs::create_dir(&shared).unwrap();
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o775)).unwrap();
    assert_eq!(
        Listener::bind(&path, Access::Group).err().unwrap().kind(),
        ErrorKind::PermissionDenied
    );
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o755)).unwrap();
    Listener::bind(&path, Access::Group).unwrap();
}
