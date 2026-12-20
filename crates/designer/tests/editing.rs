//! Edits a layout with a mouse and a keyboard in the real window, off screen, and reads what was
//! saved. Qt needs the main thread and its settings from the start, so this program starts itself.

use pumpface_core::{Colour, Fit, Layout, Rect, ThemeName, Widget};
use pumpface_render::Pixmap;
use std::{
    env, fs,
    process::{Command, ExitCode},
};

const SCRIPT: &str = concat!("file://", env!("CARGO_MANIFEST_DIR"), "/tests/editing.qml");
const YAML: &str = "version: 1\nname: Test\nwidgets:\n  - {type: text, id: title, \
                    rect: {x: 100, y: 100, width: 200, height: 100}, text: Title}\n";

fn main() -> ExitCode {
    if let Some(layout) = env::var_os("PUMPFACE_TEST_LAYOUT") {
        // Nothing listens on the port, so OpenLinkHub is left alone.
        let args = [layout, "--hub".into(), "127.0.0.1:1".into()];
        return pumpface_designer::run_window(args.into_iter(), SCRIPT);
    }

    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("layout.yaml");
    fs::write(&file, YAML).unwrap();
    fs::create_dir(folder.path().join("from")).unwrap();
    Pixmap::new(400, 200).unwrap().save_png(folder.path().join("from/My photo.png")).unwrap();
    let output = Command::new("timeout")
        .arg("60")
        .arg(env::current_exe().unwrap())
        .env("PUMPFACE_TEST_LAYOUT", &file)
        .env("QT_QPA_PLATFORM", "offscreen")
        .env("QT_QUICK_BACKEND", "software")
        .env("HOME", folder.path())
        .env("XDG_CONFIG_HOME", folder.path())
        .env("XDG_CACHE_HOME", folder.path())
        .output()
        .unwrap();
    let messages = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{}: {messages}", output.status);
    assert!(!messages.contains("Main.qml"), "QML warnings: {messages}");

    let saved = Layout::from_yaml(&fs::read_to_string(&file).unwrap()).unwrap();
    let [Widget::Text(title), Widget::Ring(ring), Widget::Clock(clock)] = &saved.widgets[..] else {
        panic!("{:?}", saved.widgets);
    };
    assert_eq!(title.text, "H");
    assert_eq!(title.rect, Rect { x: 200.0, y: 200.0, width: 250.0, height: 150.0 });
    assert_eq!(ring.reading.sensor, "cpu.temperature");
    assert!(clock.seconds && !clock.twelve_hour);
    assert_eq!(clock.colour, Some(Colour { r: 255, g: 0, b: 0, a: 128 }));
    assert_eq!(saved.theme, ThemeName::Pumpface);
    assert_eq!(saved.background.colour, Some(Colour::rgb(16, 32, 48)));
    let image = saved.background.image.unwrap();
    assert_eq!(image.fit, Fit::Crop(Rect { x: 0.0, y: 50.0, width: 56.25, height: 100.0 }));
    assert!((image.dim - 0.5).abs() < 0.001);
    let picture = Pixmap::load_png(folder.path().join(&image.file)).unwrap();
    assert_eq!((picture.width(), picture.height()), (400, 200), "the whole picture is kept");
    println!("test edits_with_mouse_and_keyboard ... ok");
    ExitCode::SUCCESS
}
