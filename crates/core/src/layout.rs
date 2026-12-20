use crate::{Colour, ThemeName};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use thiserror::Error;

/// The layout version this crate reads and writes.
pub const VERSION: u32 = 1;
/// The largest layout file accepted, in bytes.
pub const MAX_YAML_BYTES: usize = 256 * 1024;
/// The most widgets one layout may hold.
pub const MAX_WIDGETS: usize = 64;
/// The longest text, label, unit or name, in characters.
pub const MAX_TEXT_CHARS: usize = 200;
/// The longest side of a panel, in pixels.
pub const MAX_PANEL_SIDE: u32 = 4096;

/// Why a layout was refused.
#[derive(Debug, Error)]
pub enum LayoutError {
    /// The file is larger than [`MAX_YAML_BYTES`].
    #[error("the layout is larger than {MAX_YAML_BYTES} bytes")]
    TooLarge,
    /// Not YAML, or not the layout format.
    #[error("cannot read the layout: {0}")]
    Yaml(String),
    /// Valid YAML that describes something that cannot be drawn. One entry per problem.
    #[error("the layout is not valid: {}", .0.join("; "))]
    Invalid(Vec<String>),
}

/// One complete screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    /// The format version; see [`VERSION`].
    pub version: u32,
    /// A name for people.
    pub name: String,
    /// The panel the layout was made for.
    #[serde(default)]
    pub panel: Panel,
    /// The theme every widget uses.
    #[serde(default)]
    pub theme: ThemeName,
    /// What is behind the widgets.
    #[serde(default)]
    pub background: Background,
    /// The widgets, drawn in order: a later one covers an earlier one.
    #[serde(default)]
    pub widgets: Vec<Widget>,
}

/// The size of the panel in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Panel {
    pub width: u32,
    pub height: u32,
}

impl Default for Panel {
    /// The Corsair iCUE LINK 5" LCD.
    fn default() -> Self {
        Self { width: 720, height: 1280 }
    }
}

/// What is behind the widgets.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Background {
    /// Replaces the theme's background colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
    /// A picture on top of the colour.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<BackgroundImage>,
}

/// A background picture. The original file is never changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackgroundImage {
    /// A PNG file name in the layout's own folder. Not a path.
    pub file: String,
    /// How the picture fills the panel.
    #[serde(default)]
    pub fit: Fit,
    /// How much to darken the picture: 0 is not at all, 1 is black.
    #[serde(default)]
    pub dim: f32,
}

/// How a picture fills the panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Fit {
    /// Cover the panel and cut off what does not fit.
    #[default]
    Fill,
    /// Show the whole picture, with the background colour around it.
    Fit,
    /// Cover the panel exactly, without keeping the proportions.
    Stretch,
    /// Show this part of the picture, in picture pixels, stretched over the panel.
    Crop(Rect),
}

/// A position and size in pixels, from the top left corner.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(missing_docs)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// A sensor with its scale and thresholds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reading {
    /// The sensor's name, such as `cpu.temperature`.
    pub sensor: String,
    /// The reading that draws an empty dial.
    #[serde(default)]
    pub min: f64,
    /// The reading that draws a full dial.
    #[serde(default = "hundred")]
    pub max: f64,
    /// At or above this, use the theme's warning colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub warn: Option<f64>,
    /// At or above this, use the theme's critical colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub critical: Option<f64>,
    /// Shown after the number.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// Digits after the decimal point, at most 3.
    #[serde(default)]
    pub decimals: u8,
}

fn hundred() -> f64 {
    100.0
}

/// One thing on the screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Widget {
    /// A dial: an open arc with the number in the middle.
    Arc(Gauge),
    /// A dial: a closed circle with the number in the middle.
    Ring(Gauge),
    /// A bar that fills along its longest side.
    Bar(Gauge),
    /// A number with its unit, and a label under it.
    Value(Gauge),
    /// A line graph of past readings.
    Graph(Gauge),
    /// The time.
    Clock(Clock),
    /// The date.
    Date(Date),
    /// Free text.
    Text(Text),
}

/// A widget that shows one sensor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gauge {
    /// Unique in the layout.
    pub id: String,
    /// Where it is.
    pub rect: Rect,
    /// What it shows.
    pub reading: Reading,
    /// A short description.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// Replaces the theme's colour for this kind of widget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
}

/// The time of day.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clock {
    /// Unique in the layout.
    pub id: String,
    /// Where it is.
    pub rect: Rect,
    /// Show seconds.
    #[serde(default)]
    pub seconds: bool,
    /// Use a 12-hour clock.
    #[serde(default)]
    pub twelve_hour: bool,
    /// Replaces the theme's foreground colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
}

/// The date.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Date {
    /// Unique in the layout.
    pub id: String,
    /// Where it is.
    pub rect: Rect,
    /// How it is written.
    #[serde(default)]
    pub format: DateFormat,
    /// Replaces the theme's muted colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
}

/// How a date is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DateFormat {
    /// Saturday 19 December
    #[default]
    Long,
    /// 2026-12-19
    Iso,
}

/// Free text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    /// Unique in the layout.
    pub id: String,
    /// Where it is.
    pub rect: Rect,
    /// What it says.
    pub text: String,
    /// Where the text is in the rectangle.
    #[serde(default)]
    pub align: Align,
    /// Use the bold font.
    #[serde(default)]
    pub bold: bool,
    /// Replaces the theme's foreground colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<Colour>,
}

/// Horizontal alignment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[allow(missing_docs)]
pub enum Align {
    Left,
    #[default]
    Centre,
    Right,
}

impl Widget {
    /// The widget's id.
    pub fn id(&self) -> &str {
        match self {
            Self::Arc(w) | Self::Ring(w) | Self::Bar(w) | Self::Value(w) | Self::Graph(w) => &w.id,
            Self::Clock(w) => &w.id,
            Self::Date(w) => &w.id,
            Self::Text(w) => &w.id,
        }
    }

    /// Where the widget is.
    pub fn rect(&self) -> Rect {
        match self {
            Self::Arc(w) | Self::Ring(w) | Self::Bar(w) | Self::Value(w) | Self::Graph(w) => w.rect,
            Self::Clock(w) => w.rect,
            Self::Date(w) => w.rect,
            Self::Text(w) => w.rect,
        }
    }

    /// Where the widget is, to change it.
    pub fn rect_mut(&mut self) -> &mut Rect {
        match self {
            Self::Arc(w) | Self::Ring(w) | Self::Bar(w) | Self::Value(w) | Self::Graph(w) => {
                &mut w.rect
            }
            Self::Clock(w) => &mut w.rect,
            Self::Date(w) => &mut w.rect,
            Self::Text(w) => &mut w.rect,
        }
    }

    /// The widget's own colour, if it has one.
    pub fn colour(&self) -> Option<Colour> {
        match self {
            Self::Arc(w) | Self::Ring(w) | Self::Bar(w) | Self::Value(w) | Self::Graph(w) => {
                w.colour
            }
            Self::Clock(w) => w.colour,
            Self::Date(w) => w.colour,
            Self::Text(w) => w.colour,
        }
    }

    /// The widget's own colour, to change it.
    pub fn colour_mut(&mut self) -> &mut Option<Colour> {
        match self {
            Self::Arc(w) | Self::Ring(w) | Self::Bar(w) | Self::Value(w) | Self::Graph(w) => {
                &mut w.colour
            }
            Self::Clock(w) => &mut w.colour,
            Self::Date(w) => &mut w.colour,
            Self::Text(w) => &mut w.colour,
        }
    }

    /// The part that shows a sensor, if the widget has one.
    pub fn gauge(&self) -> Option<&Gauge> {
        match self {
            Self::Arc(w) | Self::Ring(w) | Self::Bar(w) | Self::Value(w) | Self::Graph(w) => {
                Some(w)
            }
            Self::Clock(_) | Self::Date(_) | Self::Text(_) => None,
        }
    }

    /// The part that shows a sensor, to change it.
    pub fn gauge_mut(&mut self) -> Option<&mut Gauge> {
        match self {
            Self::Arc(w) | Self::Ring(w) | Self::Bar(w) | Self::Value(w) | Self::Graph(w) => {
                Some(w)
            }
            Self::Clock(_) | Self::Date(_) | Self::Text(_) => None,
        }
    }
}

impl Layout {
    /// Reads and checks a layout.
    ///
    /// # Errors
    ///
    /// Refuses a layout that is too large, is not in this format, or fails [`Layout::validate`].
    pub fn from_yaml(yaml: &str) -> Result<Self, LayoutError> {
        if yaml.len() > MAX_YAML_BYTES {
            return Err(LayoutError::TooLarge);
        }
        let layout: Self =
            serde_saphyr::from_str(yaml).map_err(|e| LayoutError::Yaml(e.to_string()))?;
        layout.validate()?;
        Ok(layout)
    }

    /// Checks a layout and writes it as YAML.
    ///
    /// # Errors
    ///
    /// Refuses a layout that [`Layout::from_yaml`] would not read back.
    pub fn to_yaml(&self) -> Result<String, LayoutError> {
        self.validate()?;
        let yaml = serde_saphyr::to_string(self).map_err(|e| LayoutError::Yaml(e.to_string()))?;
        if yaml.len() > MAX_YAML_BYTES {
            return Err(LayoutError::TooLarge);
        }
        Ok(yaml)
    }

    /// Checks everything the types cannot, and reports every problem at once.
    ///
    /// # Errors
    ///
    /// [`LayoutError::Invalid`] with one entry per problem.
    pub fn validate(&self) -> Result<(), LayoutError> {
        let mut p = Vec::new();
        if self.version != VERSION {
            p.push(format!("version {} is not supported, only {VERSION}", self.version));
        }
        check_text(&mut p, "name", &self.name);
        let Panel { width, height } = self.panel;
        if ![width, height].iter().all(|side| (1..=MAX_PANEL_SIDE).contains(side)) {
            p.push(format!("panel: each side must be 1 to {MAX_PANEL_SIDE} pixels"));
        }
        if let Some(image) = &self.background.image {
            image.check(&mut p);
        }
        if self.widgets.len() > MAX_WIDGETS {
            p.push(format!("more than {MAX_WIDGETS} widgets"));
        }
        let mut ids = BTreeSet::new();
        for widget in self.widgets.iter().take(MAX_WIDGETS) {
            let id = widget.id();
            if !is_name(id) {
                p.push(format!("{id:.40?}: an id is 1 to 64 of a-z, A-Z, 0-9, '.', '_' and '-'"));
                continue;
            }
            if !ids.insert(id) {
                p.push(format!("{id}: the id is used twice"));
            }
            widget.check(&mut p, self.panel);
        }
        if p.is_empty() { Ok(()) } else { Err(LayoutError::Invalid(p)) }
    }
}

impl Widget {
    fn check(&self, p: &mut Vec<String>, panel: Panel) {
        let id = self.id();
        let r = self.rect();
        #[allow(clippy::cast_precision_loss)] // a valid side is at most MAX_PANEL_SIDE
        let (width, height) = (panel.width as f32, panel.height as f32);
        if !r.is_usable() || r.x + r.width > width || r.y + r.height > height {
            p.push(format!("{id}: the rectangle must be at least 1x1 and inside the panel"));
        }
        match self {
            Self::Arc(w) | Self::Ring(w) | Self::Bar(w) | Self::Value(w) | Self::Graph(w) => {
                check_text(p, &format!("{id}: label"), &w.label);
                w.reading.check(p, id);
            }
            Self::Text(w) => check_text(p, &format!("{id}: text"), &w.text),
            Self::Clock(_) | Self::Date(_) => {}
        }
    }
}

impl Reading {
    fn check(&self, p: &mut Vec<String>, id: &str) {
        if !is_name(&self.sensor) {
            p.push(format!("{id}: the sensor name is not valid"));
        }
        check_text(p, &format!("{id}: unit"), &self.unit);
        // The difference can overflow to infinity even when both ends are finite.
        if !(self.max - self.min).is_finite() || self.min >= self.max {
            p.push(format!("{id}: min must be below max"));
        }
        if [self.warn, self.critical].into_iter().flatten().any(|v| !v.is_finite()) {
            p.push(format!("{id}: a threshold must be a finite number"));
        }
        if self.decimals > 3 {
            p.push(format!("{id}: at most 3 decimals"));
        }
    }
}

impl BackgroundImage {
    fn check(&self, p: &mut Vec<String>) {
        if !is_name(&self.file) || self.file.starts_with('.') || !self.file.ends_with(".png") {
            p.push("background: the image must be a .png file name, not a path".into());
        }
        if !(0.0..=1.0).contains(&self.dim) {
            p.push("background: dim must be 0 to 1".into());
        }
        if let Fit::Crop(rect) = self.fit
            && !rect.is_usable()
        {
            p.push("background: the crop must be at least 1x1".into());
        }
    }
}

impl Rect {
    /// Finite, not negative, and at least one pixel each way.
    fn is_usable(&self) -> bool {
        let ok = |v: f32, min: f32| v.is_finite() && v >= min;
        ok(self.x, 0.0) && ok(self.y, 0.0) && ok(self.width, 1.0) && ok(self.height, 1.0)
    }
}

/// Names of widgets, sensors and files. No separators, so a name can never be a path.
fn is_name(text: &str) -> bool {
    (1..=64).contains(&text.len())
        && text.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn check_text(p: &mut Vec<String>, what: &str, text: &str) {
    if text.chars().count() > MAX_TEXT_CHARS || text.chars().any(char::is_control) {
        p.push(format!("{what}: at most {MAX_TEXT_CHARS} characters, on one line"));
    }
}
