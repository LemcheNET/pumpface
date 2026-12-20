//! The designer: shows a layout on a canvas, as the panel shows it.
//!
//! A library, so that the tests can link the bridge to Qt. The program only calls [`run`].

mod catalogue;
mod cut;
mod document;
mod editor;
mod options;
mod picture;
mod view;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QQuickStyle, QString, QUrl};
use cxx_qt_lib_extras::QApplication;
use options::Options;
use std::{env, ffi::OsString, process::ExitCode};

/// The name of the desktop file, which gives the window its icon.
const DESKTOP_FILE: &str = "net.lemche.pumpface";

const WINDOW: &str = "qrc:/qt/qml/net/lemche/pumpface/qml/Main.qml";

/// Opens the window, and returns when it is closed.
pub fn run() -> ExitCode {
    run_window(env::args_os().skip(1), WINDOW)
}

/// Opens the window in this QML file. For the tests, which put a script around the real one.
pub fn run_window(args: impl Iterator<Item = OsString>, window: &str) -> ExitCode {
    if let Err(e) = Options::read(args).and_then(Options::keep) {
        eprintln!("pumpface-designer: {e}");
        return ExitCode::FAILURE;
    }
    // KDE's style draws with widgets, so it needs a QApplication.
    let mut app = QApplication::new();
    QGuiApplication::set_desktop_file_name(&QString::from(DESKTOP_FILE));
    if let Some(app) = app.as_mut() {
        app.set_application_name(&QString::from("pumpface"));
    }
    if env::var_os("QT_QUICK_CONTROLS_STYLE").is_none() {
        QQuickStyle::set_style(&QString::from("org.kde.desktop"));
    }
    let mut engine = QQmlApplicationEngine::new();
    if let Some(mut engine) = engine.as_mut() {
        engine
            .as_mut()
            .on_object_creation_failed(|_, _| {
                eprintln!("pumpface-designer: cannot open the window");
                std::process::exit(1);
            })
            .release();
        engine.load(&QUrl::from(window));
    }
    match app.as_mut().map(|app| app.exec()) {
        Some(0) => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}
