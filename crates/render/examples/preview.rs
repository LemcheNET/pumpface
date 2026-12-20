//! Draws a layout with made-up readings to a PNG file, to look at without a panel.
//!
//! `cargo run -p pumpface-render --example preview -- layouts/quantum.yaml preview.png [theme]`

use pumpface_core::{DateTime, Layout, Snapshot, ThemeName};
use pumpface_render::{Pixmap, Renderer};
use std::{collections::BTreeMap, env, error::Error, fs, path::Path, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    let [input, output, rest @ ..] = args.as_slice() else {
        return Err("usage: preview <layout.yaml> <output.png> [theme]".into());
    };
    let mut layout = Layout::from_yaml(&fs::read_to_string(input)?)?;
    if let Some(theme) = rest.first() {
        let found = ThemeName::ALL.into_iter().find(|known| known.name() == theme);
        layout.theme = found.ok_or_else(|| format!("no such theme: {theme}"))?;
    }
    let picture = match &layout.background.image {
        Some(image) => {
            let folder = Path::new(input).parent().unwrap_or(Path::new("."));
            Some(Pixmap::load_png(folder.join(&image.file))?)
        }
        None => None,
    };
    let mut renderer = Renderer::new();
    let snapshot = sample();
    renderer.render(&layout, &snapshot, picture.as_ref())?;
    let start = Instant::now();
    let frame = renderer.render(&layout, &snapshot, picture.as_ref())?;
    eprintln!("{output}: {}x{}, drawn in {:.1?}", frame.width(), frame.height(), start.elapsed());
    frame.save_png(output)?;
    Ok(())
}

fn sample() -> Snapshot {
    let values = [
        ("cpu.temperature", 58.0),
        ("gpu.temperature", 87.0),
        ("coolant.temperature", 35.1),
        ("pump.speed", 2391.0),
        ("psu.power", 216.0),
        ("cpu.load", 42.0),
        ("memory.used", 61.0),
        ("gpu.memory.used", 96.0),
    ];
    let load = (0..120).map(|i| {
        let t = f64::from(i);
        40.0 + 25.0 * (t / 9.0).sin() + 12.0 * (t / 2.3).sin()
    });
    Snapshot {
        time: DateTime { year: 2026, month: 12, day: 19, hour: 20, minute: 47, second: 5 },
        values: values.map(|(name, value)| (name.to_owned(), value)).into(),
        history: BTreeMap::from([("cpu.load".to_owned(), load.collect())]),
    }
}
