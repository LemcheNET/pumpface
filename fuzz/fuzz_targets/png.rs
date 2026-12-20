//! A background picture as the daemon reads it: anything may be in the file.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pumpface_core::Layout;
use pumpface_screen::Screen;
use std::{cell::RefCell, fs};
use tempfile::TempDir;

const PLAIN: &str = "version: 1\nname: Test\n";

thread_local! {
    static SCREEN: RefCell<(TempDir, Screen)> = {
        let folder = tempfile::tempdir_in("/dev/shm").unwrap();
        let file = folder.path().join("layout.yaml");
        fs::write(&file, PLAIN).unwrap();
        let screen = Screen::new(file).unwrap();
        RefCell::new((folder, screen))
    };
}

fuzz_target!(|png: &[u8]| {
    SCREEN.with_borrow_mut(|(folder, screen)| {
        fs::write(folder.path().join("a.png"), png).unwrap();
        let yaml = format!("{PLAIN}background: {{image: {{file: a.png}}}}\n");
        // Another name than before makes it read the file.
        if screen.set_layout(&Layout::from_yaml(&yaml).unwrap()).is_ok() {
            assert!(screen.picture().is_some());
        }
        screen.set_layout(&Layout::from_yaml(PLAIN).unwrap()).unwrap();
    });
});
