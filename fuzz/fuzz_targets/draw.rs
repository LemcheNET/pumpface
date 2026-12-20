//! Every layout that is accepted can be drawn, with any readings.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pumpface_core::{DateTime, Layout, Snapshot};
use pumpface_render::{Pixmap, Renderer};
use std::{cell::RefCell, collections::BTreeMap};

thread_local! {
    // Loading the fonts takes long.
    static RENDERER: RefCell<Renderer> = RefCell::new(Renderer::new());
}

fuzz_target!(|input: ([f64; 4], [u8; 6], &str)| {
    let (readings, t, yaml) = input;
    let Ok(layout) = Layout::from_yaml(yaml) else { return };
    // Larger panels only take longer.
    if layout.panel.width > 800 || layout.panel.height > 800 {
        return;
    }
    let mut values = BTreeMap::new();
    let mut history = BTreeMap::new();
    for widget in &layout.widgets {
        if let Some(gauge) = widget.gauge() {
            let name = &gauge.reading.sensor;
            values.insert(name.clone(), readings[name.len() % 4]);
            history.insert(name.clone(), readings.to_vec());
        }
    }
    let time = DateTime {
        year: u16::from(t[0]) * 257,
        month: t[1],
        day: t[2],
        hour: t[3],
        minute: t[4],
        second: t[5],
    };
    let picture = Pixmap::new(u32::from(t[0]) + 1, u32::from(t[1]) + 1);
    let snapshot = Snapshot { time, values, history };
    let frame = RENDERER
        .with_borrow_mut(|renderer| renderer.render(&layout, &snapshot, picture.as_ref()))
        .unwrap();
    assert_eq!((frame.width(), frame.height()), (layout.panel.width, layout.panel.height));
});
