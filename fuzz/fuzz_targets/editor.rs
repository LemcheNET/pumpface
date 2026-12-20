//! Someone who does anything in the designer. The layout stays one that the daemon accepts, and
//! undoing everything gives back the first one.
#![no_main]

use arbitrary::Arbitrary;
use editor::Editor;
use libfuzzer_sys::fuzz_target;
use pumpface_core::{Align, BackgroundImage, Colour, DateFormat, Layout, ThemeName};
use std::sync::LazyLock;

#[allow(dead_code)] // The window uses the rest.
#[path = "../../crates/designer/src/catalogue.rs"]
mod catalogue;
#[path = "../../crates/designer/src/cut.rs"]
mod cut;
#[allow(dead_code)]
#[path = "../../crates/designer/src/editor.rs"]
mod editor;

#[derive(Arbitrary, Debug)]
enum Action {
    Press(f32, f32, f32),
    PressNear(u16, u16),
    Drag(f32, f32, bool),
    DragNear(i16, i16, bool),
    Release,
    Nudge(f32, f32),
    NudgeNear(i8, i8),
    Add(u8),
    Remove,
    Label(String),
    Sensor(u8),
    Theme(u8),
    Colour(Option<[u8; 4]>),
    BackgroundColour(Option<[u8; 4]>),
    Settings(bool, bool),
    Cut { picture: (u16, u16), zoom: f32, middle: (f32, f32), dim: f32 },
    KeepBackground,
    DropBackground,
    SelectNone,
    Undo,
    Redo,
    Save,
}

const KINDS: [&str; 9] =
    ["arc", "ring", "bar", "value", "graph", "clock", "date", "text", "nonsense"];

fn colour(c: Option<[u8; 4]>) -> Option<Colour> {
    c.map(|[r, g, b, a]| Colour { r, g, b, a })
}

fn act(e: &mut Editor, action: Action) {
    match action {
        Action::Press(x, y, reach) => _ = e.press(x, y, reach),
        Action::PressNear(x, y) => _ = e.press(f32::from(x % 800), f32::from(y % 1400), 10.0),
        Action::Drag(x, y, free) => e.drag(x, y, free),
        Action::DragNear(x, y, free) => e.drag(f32::from(x % 1500), f32::from(y % 1500), free),
        Action::Release => e.release(),
        Action::Nudge(x, y) => e.nudge(x, y),
        Action::NudgeNear(x, y) => e.nudge(x.into(), y.into()),
        Action::Add(kind) => _ = e.add(KINDS[usize::from(kind) % KINDS.len()]),
        Action::Remove => e.remove(),
        Action::Label(text) => e.set_label(&text),
        Action::Sensor(index) => e.set_sensor(index.into()),
        Action::Theme(t) => e.set_theme(ThemeName::ALL[usize::from(t) % ThemeName::ALL.len()]),
        Action::Colour(c) => e.set_colour(colour(c)),
        Action::BackgroundColour(c) => e.set_background_colour(colour(c)),
        Action::Settings(a, b) => {
            e.set_clock(a, b);
            e.set_date(if a { DateFormat::Iso } else { DateFormat::Long });
            e.set_text_style(if a { Align::Left } else { Align::Right }, b);
        }
        Action::Cut { picture, zoom, middle, dim } => {
            let side = |side: u16| f32::from(side.max(1));
            let cut =
                cut::Cut { picture: (side(picture.0), side(picture.1)), panel: (720.0, 1280.0) };
            let fit = cut.at(zoom, middle);
            assert!((1.0..=cut.max_zoom()).contains(&cut.zoom(fit)));
            e.try_background(Some(BackgroundImage { file: "a.png".into(), fit, dim }));
        }
        Action::KeepBackground => e.keep_background(),
        Action::DropBackground => e.drop_background(),
        Action::SelectNone => e.select_none(),
        Action::Undo => e.undo(),
        Action::Redo => e.redo(),
        Action::Save => {
            let saved = e.layout().to_yaml().unwrap();
            assert_eq!(&Layout::from_yaml(&saved).unwrap(), e.layout());
            e.mark_saved();
            assert!(!e.is_changed());
        }
    }
}

static SAMPLE: LazyLock<Layout> =
    LazyLock::new(|| Layout::from_yaml(include_str!("../../layouts/quantum.yaml")).unwrap());

fuzz_target!(|actions: Vec<Action>| {
    let first = SAMPLE.clone();
    let mut e = Editor::new(first.clone());
    let few = actions.len() < 100; // The editor forgets the oldest of 200 steps.
    for action in actions {
        act(&mut e, action);
        e.layout().validate().unwrap();
    }
    e.release();
    e.keep_background();
    let last = e.layout().clone();
    let mut steps = 0;
    while e.can_undo() {
        e.undo();
        steps += 1;
    }
    if few {
        assert_eq!(e.layout(), &first);
    }
    while e.can_redo() {
        e.redo();
        steps -= 1;
    }
    // Steps that were already undone at the end come back too.
    assert!(steps < 0 || e.layout() == &last);
});
