//! The files in `/proc` and `/sys`, with anything in them.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pumpface_sensors::Kernel;
use std::{cell::RefCell, fs};
use tempfile::TempDir;

const FILES: [&str; 8] = [
    "proc/stat",
    "proc/meminfo",
    "sys/class/hwmon/hwmon0/name",
    "sys/class/hwmon/hwmon0/temp1_input",
    "sys/class/hwmon/hwmon0/temp2_input",
    "sys/class/hwmon/hwmon0/power1_average",
    "sys/class/hwmon/hwmon0/device/mem_info_vram_total",
    "sys/class/hwmon/hwmon0/device/mem_info_vram_used",
];

thread_local! {
    static ROOT: RefCell<(TempDir, Kernel)> = {
        let root = tempfile::tempdir_in("/dev/shm").unwrap();
        fs::create_dir_all(root.path().join("proc")).unwrap();
        fs::create_dir_all(root.path().join("sys/class/hwmon/hwmon0/device")).unwrap();
        let kernel = Kernel::new(root.path());
        RefCell::new((root, kernel))
    };
}

// The contents of the files, with a 0 between them.
fuzz_target!(|input: &[u8]| {
    ROOT.with_borrow_mut(|(root, kernel)| {
        let mut parts = input.split(|b| *b == 0);
        for file in FILES {
            fs::write(root.path().join(file), parts.next().unwrap_or_default()).unwrap();
        }
        let values = kernel.read();
        assert!(values.values().all(|v| v.is_finite()), "{values:?}");
        if let Some(load) = values.get("cpu.load") {
            assert!((0.0..=100.0).contains(load), "{load}");
        }
    });
});
