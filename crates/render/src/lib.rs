//! Draws a [`Layout`] and a [`Snapshot`] to an image, on the CPU.
//!
//! The designer and the daemon both use this crate, so the preview is what the panel shows.
//! It opens no files except the system's fonts: the caller loads the background picture.

mod text;

use pumpface_core::{
    Align, Background, Clock, Colour, Date, DateFormat, Fit, Gauge, Layout, LayoutError, Reading,
    Rect, Snapshot, Theme, Widget,
};
use std::f32::consts::{PI, TAU};
use text::{Style, TextEngine};
use tiny_skia::{
    Color, FillRule, FilterQuality, LineCap, LineJoin, Paint, Path, PathBuilder, PixmapPaint,
    Stroke, Transform,
};

pub use tiny_skia::Pixmap;

/// The most points a graph draws; older readings are left out.
pub const MAX_GRAPH_POINTS: usize = 300;

/// Shown instead of a reading that is missing.
const MISSING: &str = "–";

/// Draws frames. Keep one and reuse it: creating it loads the system's fonts.
pub struct Renderer {
    text: TextEngine,
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Renderer {
    /// A renderer that uses the system's fonts.
    pub fn new() -> Self {
        Self { text: TextEngine::new() }
    }

    /// Draws one frame. `picture` is the file the layout's background names, if it was found.
    ///
    /// # Errors
    ///
    /// Refuses a layout that does not pass [`Layout::validate`].
    pub fn render(
        &mut self,
        layout: &Layout,
        snapshot: &Snapshot,
        picture: Option<&Pixmap>,
    ) -> Result<Pixmap, LayoutError> {
        layout.validate()?;
        let mut pixmap = Pixmap::new(layout.panel.width, layout.panel.height)
            .ok_or_else(|| LayoutError::Invalid(vec!["panel: no such size".into()]))?;
        let theme = layout.theme.theme();
        draw_background(&mut pixmap, &layout.background, &theme, picture);
        let mut frame = Frame { pixmap, theme, snapshot, text: &mut self.text };
        for widget in &layout.widgets {
            let colour = widget.colour().unwrap_or(theme.colour_of(widget));
            match widget {
                // Three quarters of a circle, open at the bottom.
                Widget::Arc(w) => frame.dial(w, colour, 0.75 * PI, 1.5 * PI),
                Widget::Ring(w) => frame.dial(w, colour, -0.5 * PI, TAU),
                Widget::Bar(w) => frame.bar(w, colour),
                Widget::Value(w) => frame.number_and_label(w, w.rect, colour),
                Widget::Graph(w) => frame.graph(w, colour),
                Widget::Clock(w) => frame.clock(w, colour),
                Widget::Date(w) => frame.date(w, colour),
                Widget::Text(w) => {
                    let style = Style { colour, align: w.align, bold: w.bold };
                    frame.write(&w.text, w.rect, style);
                }
            }
        }
        Ok(frame.pixmap)
    }
}

struct Frame<'a> {
    pixmap: Pixmap,
    theme: Theme,
    snapshot: &'a Snapshot,
    text: &'a mut TextEngine,
}

impl Frame<'_> {
    fn dial(&mut self, w: &Gauge, colour: Colour, start: f32, sweep: f32) {
        let r = w.rect;
        let size = r.width.min(r.height);
        let stroke = self.theme.stroke.min(size / 6.0);
        let radius = (size - stroke) / 2.0;
        let centre = (r.x + r.width / 2.0, r.y + r.height / 2.0);
        self.stroke(arc(centre, radius, start, sweep), self.theme.track, stroke);
        if let Some(fraction) = self.fraction(&w.reading)
            && fraction > 0.0
        {
            self.stroke(
                arc(centre, radius, start, sweep * fraction),
                self.colour(w, colour),
                stroke,
            );
        }
        // The largest square inside the circle, so the number never touches the line.
        let side = (radius - stroke / 2.0) * 1.3;
        let inner =
            Rect { x: centre.0 - side / 2.0, y: centre.1 - side / 2.0, width: side, height: side };
        self.number_and_label(w, inner, self.theme.foreground);
    }

    /// The number, with the unit and then the label on their own lines under it.
    fn number_and_label(&mut self, w: &Gauge, r: Rect, colour: Colour) {
        let colour = self.colour(w, colour);
        let number = self.number(&w.reading);
        let line = |from: f32, height: f32| Rect {
            y: r.y + r.height * from,
            height: r.height * height,
            ..r
        };
        self.write(&number, line(0.1, 0.45), Style { colour, align: Align::Centre, bold: true });
        let muted = Style { colour: self.theme.muted, align: Align::Centre, bold: false };
        self.write(&w.reading.unit, line(0.55, 0.18), muted);
        self.write(&w.label, line(0.75, 0.2), muted);
    }

    fn bar(&mut self, w: &Gauge, colour: Colour) {
        let r = w.rect;
        let reading = self.number_with_unit(&w.reading);
        let fraction = self.fraction(&w.reading).unwrap_or(0.0);
        let muted = Style { colour: self.theme.muted, align: Align::Left, bold: false };
        let strong = Style { colour: self.theme.foreground, align: Align::Right, bold: true };
        let (track, filled) = if r.width >= r.height {
            let words = Rect { height: r.height * 0.6, ..r };
            self.write(&w.label, Rect { width: r.width * 0.6, ..words }, muted);
            let right = Rect { x: r.x + r.width * 0.65, width: r.width * 0.35, ..words };
            self.write(&reading, right, strong);
            let track = Rect { y: r.y + r.height * 0.68, height: r.height * 0.32, ..r };
            (track, Rect { width: track.width * fraction, ..track })
        } else {
            let words = Rect { y: r.y + r.height * 0.9, height: r.height * 0.1, ..r };
            self.write(&reading, words, Style { align: Align::Centre, ..strong });
            let track = Rect { height: r.height * 0.88, ..r };
            let height = track.height * fraction;
            (track, Rect { y: track.y + track.height - height, height, ..track })
        };
        self.fill(rounded(track), self.theme.track);
        self.fill(rounded(filled), self.colour(w, colour));
    }

    fn graph(&mut self, w: &Gauge, colour: Colour) {
        let r = w.rect;
        let frame = Rect { y: r.y + r.height - 2.0, height: 2.0, ..r };
        self.fill(rounded(frame), self.theme.track);
        let history = self.snapshot.history.get(&w.reading.sensor).map_or(&[][..], Vec::as_slice);
        let recent = &history[history.len().saturating_sub(MAX_GRAPH_POINTS)..];
        if recent.len() < 2 {
            return;
        }
        let stroke = (self.theme.stroke / 4.0).max(2.0);
        // Keep the line's full width inside the rectangle.
        let (top, height) = (r.y + stroke / 2.0, (r.height - stroke).max(0.0));
        #[allow(clippy::cast_precision_loss)] // at most MAX_GRAPH_POINTS
        let step = r.width / (recent.len() - 1) as f32;
        let mut line = PathBuilder::new();
        let mut area = PathBuilder::new();
        area.move_to(r.x, r.y + r.height);
        let mut x = r.x;
        for value in recent {
            let y = top + height * (1.0 - scale(&w.reading, *value).unwrap_or(0.0));
            if line.is_empty() {
                line.move_to(x, y);
            } else {
                line.line_to(x, y);
            }
            area.line_to(x, y);
            x += step;
        }
        area.line_to(r.x + r.width, r.y + r.height);
        area.close();
        let colour = self.colour(w, colour);
        self.fill(area.finish(), Colour { a: 48, ..colour });
        self.stroke(line.finish(), colour, stroke);
    }

    fn clock(&mut self, w: &Clock, colour: Colour) {
        let t = self.snapshot.time;
        let (hour, suffix) = match (w.twelve_hour, t.hour) {
            (false, hour) => (format!("{hour:02}"), ""),
            (true, hour) => {
                let twelve = if hour % 12 == 0 { 12 } else { hour % 12 };
                (twelve.to_string(), if hour < 12 { " am" } else { " pm" })
            }
        };
        let seconds = if w.seconds { format!(":{:02}", t.second) } else { String::new() };
        let text = format!("{hour}:{:02}{seconds}{suffix}", t.minute);
        self.write(&text, w.rect, Style { colour, align: Align::Centre, bold: true });
    }

    fn date(&mut self, w: &Date, colour: Colour) {
        let t = self.snapshot.time;
        let text = match w.format {
            DateFormat::Long => format!("{} {} {}", t.weekday(), t.day, t.month_name()),
            DateFormat::Iso => format!("{:04}-{:02}-{:02}", t.year, t.month, t.day),
        };
        self.write(&text, w.rect, Style { colour, align: Align::Centre, bold: false });
    }

    fn number(&self, reading: &Reading) -> String {
        match self.snapshot.value(&reading.sensor) {
            Some(value) => format!("{value:.*}", usize::from(reading.decimals)),
            None => MISSING.into(),
        }
    }

    fn number_with_unit(&self, reading: &Reading) -> String {
        format!("{} {}", self.number(reading), reading.unit)
    }

    fn fraction(&self, reading: &Reading) -> Option<f32> {
        scale(reading, self.snapshot.value(&reading.sensor)?)
    }

    /// The warning or critical colour, when the reading has reached that threshold.
    fn level(&self, reading: &Reading) -> Option<Colour> {
        let value = self.snapshot.value(&reading.sensor)?;
        let reached = |threshold: Option<f64>| threshold.is_some_and(|t| value >= t);
        if reached(reading.critical) {
            Some(self.theme.critical)
        } else if reached(reading.warn) {
            Some(self.theme.warning)
        } else {
            None
        }
    }

    /// The widget's colour, unless the reading has reached a threshold.
    fn colour(&self, w: &Gauge, colour: Colour) -> Colour {
        self.level(&w.reading).unwrap_or(colour)
    }

    fn write(&mut self, text: &str, rect: Rect, style: Style) {
        self.text.write(&mut self.pixmap, text, rect, style);
    }

    fn fill(&mut self, path: Option<Path>, colour: Colour) {
        if let Some(path) = path {
            let (rule, identity) = (FillRule::Winding, Transform::identity());
            self.pixmap.fill_path(&path, &paint(colour), rule, identity, None);
        }
    }

    fn stroke(&mut self, path: Option<Path>, colour: Colour, width: f32) {
        if let Some(path) = path {
            let stroke = Stroke {
                width,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            self.pixmap.stroke_path(&path, &paint(colour), &stroke, Transform::identity(), None);
        }
    }
}

fn draw_background(pixmap: &mut Pixmap, b: &Background, theme: &Theme, picture: Option<&Pixmap>) {
    pixmap.fill(color(theme.background));
    if let Some(colour) = b.colour {
        pixmap.fill(color(Colour { a: 255, ..colour }));
    }
    let (Some(image), Some(picture)) = (&b.image, picture) else {
        return;
    };
    #[allow(clippy::cast_precision_loss)] // pictures this large do not fit in memory
    let size = |p: &Pixmap| (p.width() as f32, p.height() as f32);
    let ((pw, ph), (iw, ih)) = (size(pixmap), size(picture));
    let (sx, sy) = (pw / iw, ph / ih);
    let centred =
        |s: f32| Transform::from_row(s, 0.0, 0.0, s, (pw - iw * s) / 2.0, (ph - ih * s) / 2.0);
    let transform = match image.fit {
        Fit::Fill => centred(sx.max(sy)),
        Fit::Fit => centred(sx.min(sy)),
        Fit::Stretch => Transform::from_scale(sx, sy),
        Fit::Crop(c) => {
            let (sx, sy) = (pw / c.width, ph / c.height);
            Transform::from_row(sx, 0.0, 0.0, sy, -c.x * sx, -c.y * sy)
        }
    };
    let quality = PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    pixmap.draw_pixmap(0, 0, picture.as_ref(), &quality, transform, None);
    if let (Some(all), Some(shade)) =
        (tiny_skia::Rect::from_xywh(0.0, 0.0, pw, ph), Color::from_rgba(0.0, 0.0, 0.0, image.dim))
    {
        let mut paint = Paint::default();
        paint.set_color(shade);
        pixmap.fill_rect(all, &paint, Transform::identity(), None);
    }
}

/// Where `value` is between the reading's min and max, from 0 to 1.
fn scale(reading: &Reading, value: f64) -> Option<f32> {
    let fraction = (value - reading.min) / (reading.max - reading.min);
    #[allow(clippy::cast_possible_truncation)] // between 0 and 1
    (!fraction.is_nan()).then(|| fraction.clamp(0.0, 1.0) as f32)
}

/// Part of a circle, as short straight lines. Angles are in radians, clockwise from the right.
fn arc(centre: (f32, f32), radius: f32, start: f32, sweep: f32) -> Option<Path> {
    const STEPS: u8 = 180;
    let mut path = PathBuilder::new();
    for step in 0..=STEPS {
        let angle = start + sweep * f32::from(step) / f32::from(STEPS);
        let (x, y) = (centre.0 + radius * angle.cos(), centre.1 + radius * angle.sin());
        if step == 0 {
            path.move_to(x, y);
        } else {
            path.line_to(x, y);
        }
    }
    path.finish()
}

/// A rectangle with round ends. Nothing, if it is too small to see.
fn rounded(r: Rect) -> Option<Path> {
    /// How far a Bézier control point is from a corner to draw a quarter circle.
    const K: f32 = 0.447_715_2;
    if r.width < 0.5 || r.height < 0.5 {
        return None;
    }
    let radius = (r.width.min(r.height) / 2.0).min(12.0);
    let (left, top, right, bottom) = (r.x, r.y, r.x + r.width, r.y + r.height);
    let k = radius * K;
    let mut p = PathBuilder::new();
    p.move_to(left + radius, top);
    p.line_to(right - radius, top);
    p.cubic_to(right - k, top, right, top + k, right, top + radius);
    p.line_to(right, bottom - radius);
    p.cubic_to(right, bottom - k, right - k, bottom, right - radius, bottom);
    p.line_to(left + radius, bottom);
    p.cubic_to(left + k, bottom, left, bottom - k, left, bottom - radius);
    p.line_to(left, top + radius);
    p.cubic_to(left, top + k, left + k, top, left + radius, top);
    p.close();
    p.finish()
}

fn color(c: Colour) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, c.a)
}

fn paint(colour: Colour) -> Paint<'static> {
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.set_color(color(colour));
    paint
}
