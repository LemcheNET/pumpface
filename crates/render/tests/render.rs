//! Checks pixels that do not depend on which fonts are installed.

use pumpface_core::{DateTime, Layout, Snapshot, ThemeName};
use pumpface_render::{Pixmap, Renderer};

const SAMPLE: &str = include_str!("../../../layouts/quantum.yaml");

fn snapshot(values: &[(&str, f64)]) -> Snapshot {
    Snapshot {
        time: DateTime { year: 2026, month: 12, day: 19, hour: 0, minute: 5, second: 9 },
        values: values.iter().map(|(name, value)| ((*name).to_owned(), *value)).collect(),
        history: [("a".to_owned(), vec![0.0, 50.0, f64::NAN, f64::INFINITY, 1e300])].into(),
    }
}

fn layout(rest: &str) -> Layout {
    Layout::from_yaml(&format!(
        "version: 1\nname: Test\npanel: {{width: 100, height: 100}}\n{rest}"
    ))
    .unwrap()
}

fn gauge(kind: &str) -> Layout {
    layout(&format!(
        "widgets:\n  - {{type: {kind}, id: a, rect: {{x: 0, y: 0, width: 100, height: 100}}, \
         reading: {{sensor: a, warn: 70, critical: 90}}}}\n"
    ))
}

fn draw(layout: &Layout, snapshot: &Snapshot, picture: Option<&Pixmap>) -> Pixmap {
    Renderer::new().render(layout, snapshot, picture).unwrap()
}

fn pixel(pixmap: &Pixmap, x: u32, y: u32) -> (u8, u8, u8) {
    let p = pixmap.pixel(x, y).unwrap();
    (p.red(), p.green(), p.blue())
}

#[test]
fn every_theme_draws_the_sample_with_and_without_readings() {
    let mut layout = Layout::from_yaml(SAMPLE).unwrap();
    let mut renderer = Renderer::new();
    for theme in ThemeName::ALL {
        layout.theme = theme;
        for values in [&[][..], &[("cpu.temperature", 50.0)]] {
            let frame = renderer.render(&layout, &snapshot(values), None).unwrap();
            assert_eq!((frame.width(), frame.height()), (720, 1280));
        }
    }
}

#[test]
fn the_same_input_gives_the_same_frame() {
    let layout = Layout::from_yaml(SAMPLE).unwrap();
    let now = snapshot(&[("cpu.temperature", 50.0)]);
    let mut renderer = Renderer::new();
    let first = renderer.render(&layout, &now, None).unwrap();
    assert_eq!(first.data(), renderer.render(&layout, &now, None).unwrap().data());
}

#[test]
fn a_ring_fills_clockwise_and_changes_colour_at_its_thresholds() {
    let theme = ThemeName::QuantumDark.theme();
    let rgb = |c: pumpface_core::Colour| (c.r, c.g, c.b);
    // The middle of the line, at three o'clock and nine o'clock.
    let sides = |value| {
        let frame = draw(&gauge("ring"), &snapshot(&[("a", value)]), None);
        (pixel(&frame, 92, 50), pixel(&frame, 8, 50))
    };
    assert_eq!(sides(0.0), (rgb(theme.track), rgb(theme.track)));
    assert_eq!(sides(50.0), (rgb(theme.accent), rgb(theme.track)));
    assert_eq!(sides(89.9), (rgb(theme.warning), rgb(theme.warning)));
    assert_eq!(sides(1e300), (rgb(theme.critical), rgb(theme.critical)));
}

#[test]
fn a_number_has_its_own_colour_until_a_threshold() {
    let mut layout = gauge("value");
    *layout.widgets[0].colour_mut() = Some(pumpface_core::Colour::rgb(1, 2, 250));
    let has = |value, colour| {
        let frame = draw(&layout, &snapshot(&[("a", value)]), None);
        frame.pixels().iter().any(|p| (p.red(), p.green(), p.blue()) == colour)
    };
    let critical = ThemeName::QuantumDark.theme().critical;
    assert!(has(50.0, (1, 2, 250)));
    assert!(!has(1e9, (1, 2, 250)) && has(1e9, (critical.r, critical.g, critical.b)));
}

#[test]
fn extreme_readings_do_not_panic() {
    for kind in ["arc", "ring", "bar", "value", "graph"] {
        for value in [f64::NAN, f64::INFINITY, f64::MIN, f64::MAX, -0.0] {
            draw(&gauge(kind), &snapshot(&[("a", value)]), None);
        }
    }
}

#[test]
fn a_picture_is_placed_as_the_layout_says() {
    // Left half red, right half blue, twice as wide as the panel's shape.
    let mut picture = Pixmap::new(40, 20).unwrap();
    for (i, p) in picture.pixels_mut().iter_mut().enumerate() {
        let (r, b) = if i % 40 < 20 { (255, 0) } else { (0, 255) };
        *p = tiny_skia::PremultipliedColorU8::from_rgba(r, 0, b, 255).unwrap();
    }
    let show = |image: &str| {
        let layout = layout(&format!("background: {{colour: \"#00ff00\", image: {{{image}}}}}\n"));
        draw(&layout, &snapshot(&[]), Some(&picture))
    };
    let (red, green, blue) = ((255, 0, 0), (0, 255, 0), (0, 0, 255));
    let fill = show("file: a.png");
    assert_eq!((pixel(&fill, 5, 5), pixel(&fill, 95, 5)), (red, blue));
    let fit = show("file: a.png, fit: fit");
    assert_eq!((pixel(&fit, 5, 5), pixel(&fit, 5, 50)), (green, red));
    let crop = show("file: a.png, fit: {crop: {x: 22, y: 0, width: 10, height: 10}}");
    assert_eq!((pixel(&crop, 5, 5), pixel(&crop, 95, 95)), (blue, blue));
    assert_eq!(pixel(&show("file: a.png, dim: 1"), 50, 50), (0, 0, 0));
}
