//! The layout format, as a user of the crate sees it.

use pumpface_core::{Layout, LayoutError, MAX_YAML_BYTES, Widget};

const SAMPLE: &str = include_str!("../../../layouts/quantum.yaml");

fn problems(yaml: &str) -> Vec<String> {
    match Layout::from_yaml(yaml) {
        Err(LayoutError::Invalid(problems)) => problems,
        other => panic!("expected an invalid layout, got {other:?}"),
    }
}

fn with_widget(widget: &str) -> String {
    format!("version: 1\nname: Test\nwidgets:\n  - {{{widget}}}\n")
}

const RECT: &str = "rect: {x: 0, y: 0, width: 100, height: 100}";

#[test]
fn sample_survives_a_round_trip() {
    let layout = Layout::from_yaml(SAMPLE).unwrap();
    let again = Layout::from_yaml(&layout.to_yaml().unwrap()).unwrap();
    assert_eq!(layout, again);
}

#[test]
fn sample_uses_every_widget_type() {
    let layout = Layout::from_yaml(SAMPLE).unwrap();
    let kinds: std::collections::HashSet<_> =
        layout.widgets.iter().map(std::mem::discriminant::<Widget>).collect();
    assert_eq!(kinds.len(), 8);
}

#[test]
fn a_small_layout_gets_defaults() {
    let layout = Layout::from_yaml("version: 1\nname: Empty\n").unwrap();
    assert_eq!((layout.panel.width, layout.panel.height), (720, 1280));
}

#[test]
fn unknown_fields_and_types_are_refused() {
    for yaml in [
        "version: 1\nname: Test\ncommand: reboot\n".to_owned(),
        with_widget(&format!("type: clock, id: a, {RECT}, command: reboot")),
        with_widget(&format!("type: shell, id: a, {RECT}")),
    ] {
        assert!(matches!(Layout::from_yaml(&yaml), Err(LayoutError::Yaml(_))), "{yaml}");
    }
}

#[test]
fn every_problem_is_reported() {
    let found = problems(
        "version: 2\nname: Test\nwidgets:\n\
         - {type: clock, id: a, rect: {x: 700, y: 0, width: 100, height: 100}}\n\
         - {type: clock, id: a, rect: {x: 0, y: 0, width: 0, height: 100}}\n",
    );
    assert_eq!(found.len(), 4, "{found:?}");
}

#[test]
fn numbers_that_cannot_be_drawn_are_refused() {
    // The YAML reader refuses NaN and infinity itself...
    let yaml = with_widget("type: clock, id: a, rect: {x: .nan, y: 0, width: 9, height: 9}");
    assert!(matches!(Layout::from_yaml(&yaml), Err(LayoutError::Yaml(_))));
    // ...and validate() does too, for a layout the designer built in memory.
    for bad in [f32::NAN, f32::INFINITY, -1.0] {
        let mut layout = Layout::from_yaml(SAMPLE).unwrap();
        let Widget::Clock(clock) = &mut layout.widgets[0] else { panic!("not a clock") };
        clock.rect.x = bad;
        assert!(matches!(layout.validate(), Err(LayoutError::Invalid(_))), "{bad}");
    }
    for scale in ["min: 5, max: 5", "min: -1.7e308, max: 1.7e308", "decimals: 4"] {
        problems(&with_widget(&format!(
            "type: arc, id: a, {RECT}, reading: {{sensor: cpu.load, {scale}}}"
        )));
    }
}

#[test]
fn an_image_is_a_file_name_and_never_a_path() {
    for file in ["../secret.png", "/etc/secret.png", "a/b.png", ".hidden.png", "photo.jpg", ""] {
        let yaml = format!("version: 1\nname: Test\nbackground: {{image: {{file: \"{file}\"}}}}\n");
        problems(&yaml);
    }
    Layout::from_yaml("version: 1\nname: Test\nbackground: {image: {file: loop.png}}\n").unwrap();
}

#[test]
fn oversized_input_is_refused_before_parsing() {
    let yaml = " ".repeat(MAX_YAML_BYTES + 1);
    assert!(matches!(Layout::from_yaml(&yaml), Err(LayoutError::TooLarge)));
}

#[test]
fn control_characters_are_refused() {
    problems("version: 1\nname: \"two\\nlines\"\n");
}
