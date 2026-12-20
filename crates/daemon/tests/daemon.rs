//! The daemon as a program, without a panel.

use pumpface_panel::handover::send;
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::{fd::AsFd, unix::net::UnixStream},
    path::{Path, PathBuf},
    process::{Child, ChildStderr, Command, Stdio},
};

/// A port where nothing listens, so that the tests never ask the real OpenLinkHub.
const NO_HUB: [&str; 2] = ["--hub", "127.0.0.1:1"];
const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../layouts/quantum.yaml");

struct Daemon {
    child: Child,
    log: BufReader<ChildStderr>,
    socket: PathBuf,
}

impl Daemon {
    fn start(folder: &Path, layout: &Path) -> Self {
        let socket = folder.join("pumpface/handover.sock");
        let mut child = Command::new(env!("CARGO_BIN_EXE_pumpfaced"))
            .args(NO_HUB)
            .arg("--layout")
            .arg(layout)
            .arg("--socket")
            .arg(&socket)
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let log = BufReader::new(child.stderr.take().unwrap());
        let mut daemon = Self { child, log, socket };
        daemon.expect("waiting for the panel");
        daemon
    }

    /// Reads the log up to a line with this text. The test runner's time limit is the limit here.
    fn expect(&mut self, text: &str) {
        let mut line = String::new();
        while !line.contains(text) {
            line.clear();
            assert!(self.log.read_line(&mut line).unwrap() > 0, "stopped before: {text}");
        }
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn saves_a_picture() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("picture.png");
    let status = Command::new(env!("CARGO_BIN_EXE_pumpfaced"))
        .args(NO_HUB)
        .args(["--layout", SAMPLE, "--picture"])
        .arg(&file)
        .status()
        .unwrap();
    assert!(status.success());
    let picture = fs::read(file).unwrap();
    assert_eq!(picture[16..24], [0, 0, 2, 208, 0, 0, 5, 0], "720 by 1280");
}

#[test]
fn survives_bad_handovers_and_bad_layouts() {
    let folder = tempfile::tempdir().unwrap();
    let layout = folder.path().join("layout.yaml");
    fs::copy(SAMPLE, &layout).unwrap();
    let mut daemon = Daemon::start(folder.path(), &layout);

    // A file descriptor that is not a display.
    let broker = UnixStream::connect(&daemon.socket).unwrap();
    send(&broker, tempfile::tempfile().unwrap().as_fd()).unwrap();
    daemon.expect("cannot use the lease");
    // Bytes without a file descriptor.
    UnixStream::connect(&daemon.socket).unwrap().write_all(b"hello").unwrap();
    daemon.expect("refused a handover");

    fs::write(&layout, "version: 1\nname: Broken\nsurprise: true\n").unwrap();
    daemon.expect("kept the old layout");
    fs::copy(SAMPLE, &layout).unwrap();
    daemon.expect("loaded the changed layout");
}

#[test]
fn refuses_a_layout_it_cannot_show() {
    let folder = tempfile::tempdir().unwrap();
    let layout = folder.path().join("layout.yaml");
    // A PNG header that claims 100,000 pixels a side.
    let mut bomb = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    bomb.extend([0, 1, 134, 160, 0, 1, 134, 160, 8, 6, 0, 0, 0]);
    fs::write(folder.path().join("bomb.png"), bomb).unwrap();
    fs::write(&layout, "version: 1\nname: Bomb\nbackground: {image: {file: bomb.png}}\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_pumpfaced"))
        .args(NO_HUB)
        .arg("--layout")
        .arg(&layout)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let log = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(log.contains("8192 pixels a side"), "{log}");
}

#[test]
fn asks_only_this_computer_for_readings() {
    let output = Command::new(env!("CARGO_BIN_EXE_pumpfaced"))
        .args(["--layout", SAMPLE, "--hub", "192.0.2.1:27003"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("must be on this computer"));
}
