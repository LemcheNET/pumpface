//! What a program that may connect can send to the daemon: any bytes, with any number of files.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pumpface_panel::handover::{Received, receive};
use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, sendmsg};
use std::{
    fs::File,
    io::IoSlice,
    mem::MaybeUninit,
    os::{fd::AsFd, unix::net::UnixStream},
};

fn open_files() -> usize {
    std::fs::read_dir("/proc/self/fd").unwrap().count()
}

fuzz_target!(|messages: Vec<(Vec<u8>, u8)>| {
    let before = open_files();
    {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let file = File::open("/dev/null").unwrap();
        let mut sent = Vec::new();
        for (bytes, files) in messages.iter().take(8) {
            let files = usize::from(files % 6);
            let fds = vec![file.as_fd(); files];
            let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(5))];
            let mut ancillary = SendAncillaryBuffer::new(&mut space);
            if files > 0 {
                assert!(ancillary.push(SendAncillaryMessage::ScmRights(&fds)));
            }
            let bytes = &bytes[..bytes.len().min(64)];
            if !bytes.is_empty() {
                sendmsg(&theirs, &[IoSlice::new(bytes)], &mut ancillary, SendFlags::NOSIGNAL)
                    .unwrap();
                sent.push((bytes[0], files));
            }
        }
        drop(theirs);
        let first = receive(&ours);
        match sent.first() {
            None => assert!(matches!(first, Ok(Received::Closed)), "{first:?}"),
            Some((1, 1)) => assert!(matches!(first, Ok(Received::Lease(_))), "{first:?}"),
            Some(_) => assert!(first.is_err(), "{first:?}"),
        }
        // The rest must not crash it either.
        while !matches!(receive(&ours), Ok(Received::Closed)) {}
    }
    assert_eq!(open_files(), before, "files that were sent stay open");
});
