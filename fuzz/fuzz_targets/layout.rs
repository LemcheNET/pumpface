//! A layout file with anything in it. One that is accepted can be saved and read back unchanged.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pumpface_core::Layout;

fuzz_target!(|yaml: &str| {
    if let Ok(layout) = Layout::from_yaml(yaml) {
        match layout.to_yaml() {
            Ok(saved) => assert_eq!(Layout::from_yaml(&saved).unwrap(), layout, "{saved}"),
            // Saving writes some things in full, so a large layout can become too large.
            Err(e) => assert!(matches!(e, pumpface_core::LayoutError::TooLarge), "{e}"),
        }
    }
});
