//! The canvas, as an item that QML can place in the window.
#![allow(unsafe_code)] // Qt is C++: the bridge and one hand-over of pixels need it.

use crate::{
    catalogue::{self, SENSORS},
    document::{Document, Frame},
    editor::{Editor, Sides},
    options::Options,
    picture,
};
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{
    QColor, QImage, QImageFormat, QPainter, QPainterRenderHint, QRect, QString, QStringList, QUrl,
};
use jiff::ZonedDateTime;
use pumpface_core::{Align, BackgroundImage, Colour, DateFormat, Fit, ThemeName, Widget};

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!(<QtQuick/QQuickPaintedItem>);
        type QQuickPaintedItem;

        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qcolor.h");
        type QColor = cxx_qt_lib::QColor;
        include!("cxx-qt-lib/qurl.h");
        type QUrl = cxx_qt_lib::QUrl;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qsizef.h");
        type QSizeF = cxx_qt_lib::QSizeF;
        include!("cxx-qt-lib/qpainter.h");
        type QPainter = cxx_qt_lib::QPainter;
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[base = QQuickPaintedItem]
        #[qproperty(QString, layout_name)]
        #[qproperty(QString, file)]
        #[qproperty(QString, error)]
        #[qproperty(QString, picture)]
        #[qproperty(i32, panel_width)]
        #[qproperty(i32, panel_height)]
        #[qproperty(bool, changed)]
        #[qproperty(bool, conflict)]
        #[qproperty(bool, can_undo)]
        #[qproperty(bool, can_redo)]
        #[qproperty(QString, selected_kind)]
        #[qproperty(f64, selected_x)]
        #[qproperty(f64, selected_y)]
        #[qproperty(f64, selected_width)]
        #[qproperty(f64, selected_height)]
        #[qproperty(QString, selected_label)]
        #[qproperty(i32, selected_sensor)]
        #[qproperty(QColor, selected_colour)]
        #[qproperty(bool, own_colour)]
        #[qproperty(bool, clock_seconds)]
        #[qproperty(bool, clock_twelve_hour)]
        #[qproperty(bool, date_iso)]
        #[qproperty(bool, text_bold)]
        #[qproperty(i32, text_align)]
        #[qproperty(QString, theme)]
        #[qproperty(QColor, background_colour)]
        #[qproperty(bool, own_background_colour)]
        #[qproperty(QString, background_picture)]
        #[qproperty(i32, background_width)]
        #[qproperty(i32, background_height)]
        #[qproperty(QString, background_fit)]
        #[qproperty(f64, background_dim)]
        #[qproperty(f64, background_zoom)]
        #[qproperty(f64, background_max_zoom)]
        #[qproperty(f64, cut_x)]
        #[qproperty(f64, cut_y)]
        #[qproperty(f64, cut_width)]
        #[qproperty(f64, cut_height)]
        type PanelView = super::PanelViewRust;

        /// Draws the layout again. Returns the milliseconds until the clock changes.
        #[qinvokable]
        fn refresh(self: Pin<&mut PanelView>) -> i32;

        /// Draws the changes, with the readings there are.
        #[qinvokable]
        fn redraw(self: Pin<&mut PanelView>);

        /// The mouse, in the panel's pixels. `reach` is how near a side counts as on it.
        #[qinvokable]
        fn press(self: Pin<&mut PanelView>, x: f64, y: f64, reach: f64) -> bool;
        #[qinvokable]
        fn drag(self: Pin<&mut PanelView>, x: f64, y: f64, free: bool);
        #[qinvokable]
        fn release(self: Pin<&mut PanelView>);
        /// The shape of the mouse here, as a `Qt::CursorShape`.
        #[qinvokable]
        fn cursor_at(self: &PanelView, x: f64, y: f64, reach: f64) -> i32;

        #[qinvokable]
        fn nudge(self: Pin<&mut PanelView>, dx: f64, dy: f64);
        #[qinvokable]
        fn select_none(self: Pin<&mut PanelView>);
        #[qinvokable]
        fn add(self: Pin<&mut PanelView>, kind: &QString) -> bool;
        #[qinvokable]
        fn remove(self: Pin<&mut PanelView>);
        #[qinvokable]
        fn change_label(self: Pin<&mut PanelView>, text: &QString);
        #[qinvokable]
        fn change_sensor(self: Pin<&mut PanelView>, index: i32);
        /// The sensors, in the order that `selectedSensor` counts them.
        #[qinvokable]
        fn sensor_titles(self: &PanelView) -> QStringList;

        #[qinvokable]
        fn change_theme(self: Pin<&mut PanelView>, name: &QString);
        #[qinvokable]
        fn change_background_colour(self: Pin<&mut PanelView>, colour: &QColor);
        #[qinvokable]
        fn reset_background_colour(self: Pin<&mut PanelView>);
        #[qinvokable]
        fn change_colour(self: Pin<&mut PanelView>, colour: &QColor);
        #[qinvokable]
        fn reset_colour(self: Pin<&mut PanelView>);
        #[qinvokable]
        fn change_clock(self: Pin<&mut PanelView>, seconds: bool, twelve_hour: bool);
        #[qinvokable]
        fn change_date(self: Pin<&mut PanelView>, iso: bool);
        /// `align`: 0 is left, 1 is the centre, 2 is right.
        #[qinvokable]
        fn change_text_style(self: Pin<&mut PanelView>, align: i32, bold: bool);

        /// Tries a picture file as the background. Returns what is wrong with it, if anything.
        #[qinvokable]
        fn try_picture(self: Pin<&mut PanelView>, url: &QUrl) -> QString;
        /// How the picture fills the panel: `fill`, `fit` or `stretch`.
        #[qinvokable]
        fn try_fit(self: Pin<&mut PanelView>, fit: &QString);
        /// Fills the panel with the part of the picture that has this middle, in picture pixels.
        #[qinvokable]
        fn try_cut(self: Pin<&mut PanelView>, zoom: f64, x: f64, y: f64);
        #[qinvokable]
        fn try_dim(self: Pin<&mut PanelView>, dim: f64);
        #[qinvokable]
        fn try_no_picture(self: Pin<&mut PanelView>);
        #[qinvokable]
        fn keep_background(self: Pin<&mut PanelView>);
        #[qinvokable]
        fn drop_background(self: Pin<&mut PanelView>);

        #[qinvokable]
        fn undo(self: Pin<&mut PanelView>);
        #[qinvokable]
        fn redo(self: Pin<&mut PanelView>);
        #[qinvokable]
        fn save(self: Pin<&mut PanelView>) -> bool;
        #[qinvokable]
        fn discard(self: Pin<&mut PanelView>);

        #[cxx_override]
        unsafe fn paint(self: Pin<&mut PanelView>, painter: *mut QPainter);

        #[inherit]
        fn update(self: Pin<&mut PanelView>);

        #[inherit]
        fn size(self: &PanelView) -> QSizeF;
    }

    // Without arguments: the parent of a Qt Quick item is an item, not any QObject.
    impl cxx_qt::Constructor<()> for PanelView {}
}

/// What the canvas keeps between two frames.
pub struct PanelViewRust {
    layout_name: QString,
    file: QString,
    error: QString,
    picture: QString,
    panel_width: i32,
    panel_height: i32,
    changed: bool,
    conflict: bool,
    can_undo: bool,
    can_redo: bool,
    selected_kind: QString,
    selected_x: f64,
    selected_y: f64,
    selected_width: f64,
    selected_height: f64,
    selected_label: QString,
    selected_sensor: i32,
    selected_colour: QColor,
    own_colour: bool,
    clock_seconds: bool,
    clock_twelve_hour: bool,
    date_iso: bool,
    text_bold: bool,
    text_align: i32,
    theme: QString,
    background_colour: QColor,
    own_background_colour: bool,
    background_picture: QString,
    background_width: i32,
    background_height: i32,
    background_fit: QString,
    background_dim: f64,
    background_zoom: f64,
    background_max_zoom: f64,
    cut_x: f64,
    cut_y: f64,
    cut_width: f64,
    cut_height: f64,
    /// The file that `background_picture` is a small copy of.
    background_file: String,
    document: Document,
    image: Option<QImage>,
}

impl Default for PanelViewRust {
    fn default() -> Self {
        let options = Options::get();
        let text = |path: &std::path::Path| QString::from(path.to_string_lossy().as_ref());
        Self {
            layout_name: QString::default(),
            file: text(&options.layout),
            error: QString::default(),
            picture: options.picture.as_deref().map(text).unwrap_or_default(),
            // The Corsair panel's shape, until a layout is loaded.
            panel_width: 720,
            panel_height: 1280,
            changed: false,
            conflict: false,
            can_undo: false,
            can_redo: false,
            selected_kind: QString::default(),
            selected_x: 0.0,
            selected_y: 0.0,
            selected_width: 0.0,
            selected_height: 0.0,
            selected_label: QString::default(),
            selected_sensor: -1,
            selected_colour: QColor::default(),
            own_colour: false,
            clock_seconds: false,
            clock_twelve_hour: false,
            date_iso: false,
            text_bold: false,
            text_align: 0,
            theme: QString::default(),
            background_colour: QColor::default(),
            own_background_colour: false,
            background_picture: QString::default(),
            background_width: 0,
            background_height: 0,
            background_fit: QString::default(),
            background_dim: 0.0,
            background_zoom: 1.0,
            background_max_zoom: 1.0,
            cut_x: 0.0,
            cut_y: 0.0,
            cut_width: 0.0,
            cut_height: 0.0,
            background_file: String::new(),
            document: Document::new(options.layout.clone(), options.hub),
            image: None,
        }
    }
}

impl cxx_qt::Constructor<()> for ffi::PanelView {
    type BaseArguments = ();
    type InitializeArguments = ();
    type NewArguments = ();

    fn route_arguments((): ()) -> ((), (), ()) {
        ((), (), ())
    }

    fn new((): ()) -> PanelViewRust {
        PanelViewRust::default()
    }
}

impl ffi::PanelView {
    fn refresh(mut self: Pin<&mut Self>) -> i32 {
        let frame = self.as_mut().rust_mut().document.refresh();
        self.as_mut().show(frame);
        self.publish();
        1000 - i32::from(ZonedDateTime::now().millisecond())
    }

    fn redraw(mut self: Pin<&mut Self>) {
        let frame = self.as_mut().rust_mut().document.draw();
        self.as_mut().show(frame);
        self.publish();
    }

    fn press(self: Pin<&mut Self>, x: f64, y: f64, reach: f64) -> bool {
        self.edit(|e| e.press(narrow(x), narrow(y), narrow(reach))).unwrap_or(false)
    }

    fn drag(self: Pin<&mut Self>, x: f64, y: f64, free: bool) {
        self.edit(|e| e.drag(narrow(x), narrow(y), free));
    }

    fn release(self: Pin<&mut Self>) {
        self.edit(Editor::release);
    }

    fn cursor_at(&self, x: f64, y: f64, reach: f64) -> i32 {
        let editor = self.document.editor();
        cursor(editor.and_then(|e| e.sides_at(narrow(x), narrow(y), narrow(reach))))
    }

    fn nudge(self: Pin<&mut Self>, dx: f64, dy: f64) {
        self.edit(|e| e.nudge(narrow(dx), narrow(dy)));
    }

    fn select_none(self: Pin<&mut Self>) {
        self.edit(Editor::select_none);
    }

    fn add(self: Pin<&mut Self>, kind: &QString) -> bool {
        self.edit(|e| e.add(&kind.to_string())).unwrap_or(false)
    }

    fn remove(self: Pin<&mut Self>) {
        self.edit(Editor::remove);
    }

    fn change_label(self: Pin<&mut Self>, text: &QString) {
        self.edit(|e| e.set_label(&text.to_string()));
    }

    fn change_sensor(self: Pin<&mut Self>, index: i32) {
        if let Ok(index) = usize::try_from(index) {
            self.edit(|e| e.set_sensor(index));
        }
    }

    fn sensor_titles(&self) -> QStringList {
        let mut titles = QStringList::default();
        for sensor in &SENSORS {
            titles.append(QString::from(sensor.title));
        }
        titles
    }

    fn change_theme(self: Pin<&mut Self>, name: &QString) {
        let name = name.to_string();
        if let Some(theme) = ThemeName::ALL.into_iter().find(|theme| theme.name() == name) {
            self.edit(|e| e.set_theme(theme));
        }
    }

    fn change_background_colour(self: Pin<&mut Self>, colour: &QColor) {
        self.edit(|e| e.set_background_colour(Some(from_qt(colour))));
    }

    fn reset_background_colour(self: Pin<&mut Self>) {
        self.edit(|e| e.set_background_colour(None));
    }

    fn change_colour(self: Pin<&mut Self>, colour: &QColor) {
        self.edit(|e| e.set_colour(Some(from_qt(colour))));
    }

    fn reset_colour(self: Pin<&mut Self>) {
        self.edit(|e| e.set_colour(None));
    }

    fn change_clock(self: Pin<&mut Self>, seconds: bool, twelve_hour: bool) {
        self.edit(|e| e.set_clock(seconds, twelve_hour));
    }

    fn change_date(self: Pin<&mut Self>, iso: bool) {
        self.edit(|e| e.set_date(if iso { DateFormat::Iso } else { DateFormat::Long }));
    }

    fn change_text_style(self: Pin<&mut Self>, align: i32, bold: bool) {
        let align = match align {
            0 => Align::Left,
            2 => Align::Right,
            _ => Align::Centre,
        };
        self.edit(|e| e.set_text_style(align, bold));
    }

    fn try_picture(mut self: Pin<&mut Self>, url: &QUrl) -> QString {
        let Some(file) = url.to_local_file() else {
            return QString::from("only files on this computer can be used");
        };
        let file = std::path::PathBuf::from(file.to_string());
        let result = self.as_mut().rust_mut().document.try_picture(&file);
        self.redraw();
        result.map_or_else(|e| QString::from(&e.to_string()), |()| QString::default())
    }

    fn try_fit(self: Pin<&mut Self>, fit: &QString) {
        let fit = match fit.to_string().as_str() {
            "fit" => Fit::Fit,
            "stretch" => Fit::Stretch,
            _ => Fit::Fill,
        };
        self.try_background(|image| image.fit = fit);
    }

    fn try_cut(self: Pin<&mut Self>, zoom: f64, x: f64, y: f64) {
        let Some((_, _, cut)) = self.document.background() else { return };
        let fit = cut.at(narrow(zoom), (narrow(x), narrow(y)));
        self.try_background(|image| image.fit = fit);
    }

    fn try_dim(self: Pin<&mut Self>, dim: f64) {
        self.try_background(|image| image.dim = narrow(dim));
    }

    fn try_no_picture(mut self: Pin<&mut Self>) {
        self.as_mut().edit(|e| e.try_background(None));
        self.redraw();
    }

    fn keep_background(self: Pin<&mut Self>) {
        self.edit(Editor::keep_background);
    }

    fn drop_background(mut self: Pin<&mut Self>) {
        self.as_mut().edit(Editor::drop_background);
        self.redraw();
    }

    /// Changes the background picture, if there is one. The window draws it.
    fn try_background(self: Pin<&mut Self>, change: impl FnOnce(&mut BackgroundImage)) {
        self.edit(|e| {
            if let Some(mut image) = e.layout().background.image.clone() {
                change(&mut image);
                e.try_background(Some(image));
            }
        });
    }

    fn undo(self: Pin<&mut Self>) {
        self.edit(Editor::undo);
    }

    fn redo(self: Pin<&mut Self>) {
        self.edit(Editor::redo);
    }

    fn save(mut self: Pin<&mut Self>) -> bool {
        let saved = self.as_mut().rust_mut().document.save();
        self.publish();
        saved
    }

    fn discard(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().document.discard();
        self.redraw();
    }

    /// Changes the layout, if one is open, and tells the window. The canvas is drawn by `redraw`.
    fn edit<T>(mut self: Pin<&mut Self>, change: impl FnOnce(&mut Editor) -> T) -> Option<T> {
        let result = self.as_mut().rust_mut().document.editor_mut().map(change);
        self.publish();
        result
    }

    /// Puts a new picture on the canvas.
    fn show(mut self: Pin<&mut Self>, frame: Option<Frame>) {
        if let Some(frame) = frame
            && let (Ok(width), Ok(height)) =
                (i32::try_from(frame.width), i32::try_from(frame.height))
        {
            self.as_mut().rust_mut().image = image(frame.pixels, width, height);
            self.as_mut().set_panel_width(width);
            self.as_mut().set_panel_height(height);
            self.update();
        }
    }

    /// Gives the window the state of the document. Qt only reacts to what is different.
    fn publish(mut self: Pin<&mut Self>) {
        let document = &self.document;
        let error = QString::from(document.error().unwrap_or_default());
        let conflict = document.conflict();
        let editor = document.editor();
        let name = QString::from(editor.map_or("", |e| &e.layout().name));
        let changed = editor.is_some_and(Editor::is_changed);
        let (can_undo, can_redo) =
            (editor.is_some_and(Editor::can_undo), editor.is_some_and(Editor::can_redo));
        let selected = editor.and_then(Editor::selected);
        let kind = QString::from(selected.map_or("", catalogue::kind));
        let rect = selected.map(Widget::rect);
        let label = QString::from(editor.and_then(Editor::label).unwrap_or_default());
        let sensor = editor.and_then(Editor::sensor).and_then(|s| i32::try_from(s).ok());

        self.as_mut().set_error(error);
        self.as_mut().set_conflict(conflict);
        self.as_mut().set_layout_name(name);
        self.as_mut().set_changed(changed);
        self.as_mut().set_can_undo(can_undo);
        self.as_mut().set_can_redo(can_redo);
        if let Some(rect) = rect {
            self.as_mut().set_selected_x(rect.x.into());
            self.as_mut().set_selected_y(rect.y.into());
            self.as_mut().set_selected_width(rect.width.into());
            self.as_mut().set_selected_height(rect.height.into());
        }
        self.as_mut().set_selected_label(label);
        self.as_mut().set_selected_sensor(sensor.unwrap_or(-1));
        self.as_mut().set_selected_kind(kind);
        self.as_mut().publish_settings();
        self.publish_background();
    }

    /// Colours, the theme, and what only one kind of widget has.
    fn publish_settings(mut self: Pin<&mut Self>) {
        let Some(editor) = self.document.editor() else { return };
        let theme = QString::from(editor.layout().theme.name());
        let (background, own_background) = editor.background_colour();
        let colour = editor.colour();
        let selected = editor.selected().cloned();

        self.as_mut().set_theme(theme);
        self.as_mut().set_background_colour(to_qt(background));
        self.as_mut().set_own_background_colour(own_background);
        if let Some((colour, own)) = colour {
            self.as_mut().set_selected_colour(to_qt(colour));
            self.as_mut().set_own_colour(own);
        }
        match selected {
            Some(Widget::Clock(w)) => {
                self.as_mut().set_clock_seconds(w.seconds);
                self.set_clock_twelve_hour(w.twelve_hour);
            }
            Some(Widget::Date(w)) => self.set_date_iso(w.format == DateFormat::Iso),
            Some(Widget::Text(w)) => {
                self.as_mut().set_text_bold(w.bold);
                self.set_text_align(match w.align {
                    Align::Left => 0,
                    Align::Centre => 1,
                    Align::Right => 2,
                });
            }
            _ => {}
        }
    }

    fn publish_background(mut self: Pin<&mut Self>) {
        let Some((image, picture, cut)) = self.document.background() else {
            self.as_mut().rust_mut().background_file.clear();
            self.set_background_picture(QString::default());
            return;
        };
        // Making the small copy takes a while, so only for another picture.
        let file = (image.file != self.background_file).then(|| image.file.clone());
        let small = file.as_ref().and_then(|_| picture::thumbnail(picture, THUMBNAIL));
        let (fit, dim, rect) = (image.fit, image.dim, cut.rect(image.fit));
        let side = |side: u32| i32::try_from(side).unwrap_or_default();
        let (width, height) = (side(picture.width()), side(picture.height()));

        self.as_mut().set_background_width(width);
        self.as_mut().set_background_height(height);
        self.as_mut().set_background_fit(QString::from(match fit {
            Fit::Fill | Fit::Crop(_) => "fill",
            Fit::Fit => "fit",
            Fit::Stretch => "stretch",
        }));
        self.as_mut().set_background_dim(dim.into());
        self.as_mut().set_background_max_zoom(cut.max_zoom().into());
        self.as_mut().set_background_zoom(cut.zoom(fit).into());
        self.as_mut().set_cut_x(rect.x.into());
        self.as_mut().set_cut_y(rect.y.into());
        self.as_mut().set_cut_width(rect.width.into());
        self.as_mut().set_cut_height(rect.height.into());
        if let Some(file) = file {
            self.as_mut().rust_mut().background_file = file;
            self.set_background_picture(QString::from(&small.unwrap_or_default()));
        }
    }

    /// Called by Qt when the item must be painted.
    ///
    /// # Safety
    ///
    /// `painter` must be null or valid for as long as the call lasts. Qt sees to that.
    unsafe fn paint(self: Pin<&mut Self>, painter: *mut QPainter) {
        // SAFETY: see above; nothing else uses the painter during the call.
        let Some(painter) = (unsafe { painter.as_mut() }) else { return };
        // SAFETY: the painter is not moved.
        let mut painter = unsafe { Pin::new_unchecked(painter) };
        if let Some(image) = &self.image {
            let size = self.size().to_size();
            painter.as_mut().set_render_hint(QPainterRenderHint::SmoothPixmapTransform, true);
            painter.draw_image(&QRect::new(0, 0, size.width(), size.height()), image);
        }
    }
}

fn to_qt(c: Colour) -> QColor {
    QColor::from_rgba(c.r.into(), c.g.into(), c.b.into(), c.a.into())
}

fn from_qt(c: &QColor) -> Colour {
    let part = |value: i32| u8::try_from(value.clamp(0, 255)).unwrap_or_default();
    Colour { r: part(c.red()), g: part(c.green()), b: part(c.blue()), a: part(c.alpha()) }
}

/// The longest side of the picture in the background dialogue.
const THUMBNAIL: u32 = 800;

/// Qt counts in `f64`, the layout in `f32`.
#[allow(clippy::cast_possible_truncation)] // a pixel does not need more
fn narrow(value: f64) -> f32 {
    value as f32
}

/// The `Qt::CursorShape` for taking hold of these sides.
fn cursor(sides: Option<Sides>) -> i32 {
    let (arrow, vertical, horizontal, rising, falling, all) = (0, 5, 6, 7, 8, 9);
    let Some(Sides { left, right, top, bottom }) = sides else { return arrow };
    match (left || right, top || bottom) {
        (false, false) => all,
        (true, false) => horizontal,
        (false, true) => vertical,
        (true, true) if left == top => falling,
        (true, true) => rising,
    }
}

fn image(pixels: Vec<u8>, width: i32, height: i32) -> Option<QImage> {
    let bytes = i64::from(width) * i64::from(height) * 4;
    if width <= 0 || height <= 0 || i64::try_from(pixels.len()) != Ok(bytes) {
        return None;
    }
    // SAFETY: there are exactly as many bytes as this size and format need.
    Some(unsafe {
        QImage::from_raw_bytes(pixels, width, height, QImageFormat::Format_RGBA8888_Premultiplied)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_pixels_that_do_not_fit_the_size() {
        assert!(image(vec![0; 16], 2, 2).is_some());
        for (bytes, width, height) in [(15, 2, 2), (17, 2, 2), (0, 0, 0), (16, -2, -2)] {
            assert!(image(vec![0; bytes], width, height).is_none());
        }
    }
}
