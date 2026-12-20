//! A picture that someone chooses in the designer. What comes out can be used in a layout.
#![no_main]

use libfuzzer_sys::fuzz_target;
use std::{cell::RefCell, fs};
use tempfile::TempDir;

#[path = "../../crates/designer/src/picture.rs"]
mod picture;

thread_local! {
    static FOLDER: RefCell<TempDir> = RefCell::new(tempfile::tempdir_in("/dev/shm").unwrap());
}

fuzz_target!(|bytes: &[u8]| {
    let file = FOLDER.with_borrow(|folder| folder.path().join("a picture"));
    fs::write(&file, bytes).unwrap();
    if let Ok(picture) = picture::read(&file) {
        let name = &picture.name;
        let yaml = format!("version: 1\nname: T\nbackground: {{image: {{file: {name}}}}}\n");
        pumpface_core::Layout::from_yaml(&yaml).unwrap();
        assert!(picture.pixels.width().max(picture.pixels.height()) <= 2560);
        assert!(picture::thumbnail(&picture.pixels, 100).is_some());
    }
});
