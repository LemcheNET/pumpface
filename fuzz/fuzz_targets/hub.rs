//! An answer from OpenLinkHub, or from whatever else listens on its port.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|answer: &[u8]| {
    if let Some(values) = pumpface_sensors::parse_hub(answer) {
        assert!(values.values().all(|v| v.is_finite()), "{values:?}");
    }
});
