//! Opens the real window without a screen, and looks at a picture of it.

use pumpface_designer as _; // Links the bridge to Qt.
use std::{
    fs,
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// Starts the designer off screen. Nothing listens on the port, so OpenLinkHub is left alone.
fn designer(layout: &Path, picture: &Path, home: &Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_pumpface-designer"))
        .arg(layout)
        .args(["--hub", "127.0.0.1:1", "--picture"])
        .arg(picture)
        .env("QT_QPA_PLATFORM", "offscreen")
        .env("QT_QUICK_BACKEND", "software")
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home)
        .env("XDG_CACHE_HOME", home)
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn finish(mut child: Child) -> (bool, String) {
    let end = Instant::now() + Duration::from_secs(60);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > end {
            child.kill().unwrap();
            panic!("the window did not close: {:?}", child.wait_with_output());
        }
        thread::sleep(Duration::from_millis(50));
    }
    let output = child.wait_with_output().unwrap();
    (output.status.success(), String::from_utf8_lossy(&output.stderr).into_owned())
}

#[test]
fn shows_the_layout_in_the_window() {
    let folder = tempfile::tempdir().unwrap();
    let (layout, picture) = (folder.path().join("layout.yaml"), folder.path().join("window.png"));
    let yaml = "version: 1\nname: Test\npanel: {width: 90, height: 160}\n\
                background: {colour: \"#ff0000\"}\nwidgets: []\n";
    fs::write(&layout, yaml).unwrap();
    let (ok, messages) = finish(designer(&layout, &picture, folder.path()));
    assert!(ok, "{messages}");
    assert!(!messages.contains("Main.qml"), "QML warnings: {messages}");

    let picture = pumpface_render::Pixmap::load_png(&picture).unwrap();
    let red = picture.pixels().iter().filter(|p| (p.red(), p.green(), p.blue()) == (255, 0, 0));
    let share = red.count() * 100 / picture.pixels().len();
    assert!((30..90).contains(&share), "the panel covers {share} % of the window");
}

#[test]
fn opens_with_a_broken_layout_too() {
    let folder = tempfile::tempdir().unwrap();
    let (layout, picture) = (folder.path().join("layout.yaml"), folder.path().join("window.png"));
    fs::write(&layout, "nonsense: [").unwrap();
    let (ok, messages) = finish(designer(&layout, &picture, folder.path()));
    assert!(ok && picture.exists(), "{messages}");
}
