//! Changes to a layout: selecting, moving, resizing, adding and deleting widgets, and undoing it.
//!
//! Knows nothing about windows. Positions are in the panel's pixels. Whatever is done, the layout
//! stays one that the daemon accepts.

use crate::catalogue::{self, SENSORS};
use pumpface_core::{
    Align, BackgroundImage, Colour, DateFormat, Layout, MAX_TEXT_CHARS, Rect, ThemeName, Widget,
};

/// Widgets snap to multiples of this while they are dragged.
const GRID: f32 = 10.0;
/// The smallest side a widget can be dragged to.
const MIN_SIDE: f32 = 20.0;
const MAX_UNDO: usize = 200;

/// The sides of the selected widget that a drag moves. None of them: the whole widget moves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sides {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
}

struct Drag {
    from: (f32, f32),
    rect: Rect,
    sides: Sides,
    before: Layout,
}

/// Changes that follow each other and count as one, such as the letters of a word.
#[derive(Clone, Copy, PartialEq)]
enum Run {
    Label,
    Nudge,
}

/// A layout that is being changed.
pub struct Editor {
    layout: Layout,
    saved: Layout,
    undo: Vec<Layout>,
    redo: Vec<Layout>,
    selected: Option<String>,
    drag: Option<Drag>,
    /// The layout from before the background dialogue was opened.
    trial: Option<Layout>,
    run: Option<Run>,
}

impl Editor {
    pub fn new(layout: Layout) -> Self {
        Self {
            saved: layout.clone(),
            layout,
            undo: Vec::new(),
            redo: Vec::new(),
            selected: None,
            drag: None,
            trial: None,
            run: None,
        }
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Whether there is anything to save.
    pub fn is_changed(&self) -> bool {
        self.layout != self.saved
    }

    pub fn mark_saved(&mut self) {
        self.saved = self.layout.clone();
        self.run = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn selected(&self) -> Option<&Widget> {
        let id = self.selected.as_deref()?;
        self.layout.widgets.iter().find(|w| w.id() == id)
    }

    pub fn select_none(&mut self) {
        self.release();
        self.select(None);
    }

    /// The sides of the selected widget at this point, at most `reach` away. `None` if the point is
    /// not on the selected widget at all.
    pub fn sides_at(&self, x: f32, y: f32, reach: f32) -> Option<Sides> {
        let r = self.selected()?.rect();
        let (across, down) = (along(x, r.x, r.width, reach)?, along(y, r.y, r.height, reach)?);
        Some(Sides { left: across.0, right: across.1, top: down.0, bottom: down.1 })
    }

    /// The button goes down: takes hold of the selected widget or its side, or else selects the
    /// topmost widget here. Says whether there is something to drag.
    pub fn press(&mut self, x: f32, y: f32, reach: f32) -> bool {
        self.release();
        let sides = self.sides_at(x, y, reach);
        // A side can be taken hold of even where another widget covers it.
        let sides = if let Some(sides) = sides.filter(|s| *s != Sides::default()) {
            sides
        } else {
            let hit = self.layout.widgets.iter().rev().find(|w| contains(w.rect(), x, y));
            let id = hit.map(|w| w.id().to_owned());
            if sides.is_none() || id.is_none() {
                self.select(id);
            }
            Sides::default()
        };
        let Some(rect) = self.selected().map(Widget::rect) else { return false };
        self.drag = Some(Drag { from: (x, y), rect, sides, before: self.layout.clone() });
        true
    }

    /// The mouse moves with the button down. `free` turns the grid off.
    pub fn drag(&mut self, x: f32, y: f32, free: bool) {
        let Some(Drag { from, rect, sides, .. }) = self.drag else { return };
        let (dx, dy) = (x - from.0, y - from.1);
        if !dx.is_finite() || !dy.is_finite() {
            return;
        }
        let (width, height) = self.size();
        let (x, width) = moved(rect.x, rect.width, dx, (sides.left, sides.right), width, free);
        let (y, height) = moved(rect.y, rect.height, dy, (sides.top, sides.bottom), height, free);
        self.set_rect(Rect { x, y, width, height });
    }

    /// The button goes up: the whole drag becomes one step to undo.
    pub fn release(&mut self) {
        if let Some(drag) = self.drag.take()
            && drag.before != self.layout
        {
            self.remember(drag.before, None);
        }
    }

    /// Moves the selected widget a little, for the arrow keys.
    pub fn nudge(&mut self, dx: f32, dy: f32) {
        self.release();
        let Some(rect) = self.selected().map(Widget::rect) else { return };
        let (width, height) = self.size();
        let x = (rect.x + dx).min(width - rect.width).max(0.0);
        let y = (rect.y + dy).min(height - rect.height).max(0.0);
        self.change(Some(Run::Nudge), |w| *w.rect_mut() = Rect { x, y, ..rect });
    }

    /// Adds a widget in the middle of the panel and selects it. Says whether there was room.
    pub fn add(&mut self, kind: &str) -> bool {
        self.release();
        let taken = |id: &str| self.layout.widgets.iter().any(|w| w.id() == id);
        let id = (1..)
            .map(|n| if n == 1 { kind.to_owned() } else { format!("{kind}-{n}") })
            .find(|id| !taken(id));
        let Some(mut widget) = id.and_then(|id| catalogue::widget(kind, id)) else { return false };
        let (width, height) = self.size();
        let rect = widget.rect_mut();
        rect.width = rect.width.min(width);
        rect.height = rect.height.min(height);
        rect.x = snap((width - rect.width) / 2.0).min(width - rect.width).max(0.0);
        rect.y = snap((height - rect.height) / 2.0).min(height - rect.height).max(0.0);
        // Two in the same place would look like one.
        let mut place = *rect;
        while self.layout.widgets.iter().any(|w| w.rect() == place) {
            let next = place.y + 2.0 * GRID;
            if next + place.height > height {
                break;
            }
            place.y = next;
        }
        *rect = place;

        let before = self.layout.clone();
        let id = widget.id().to_owned();
        self.layout.widgets.push(widget);
        if self.layout.validate().is_err() {
            self.layout = before;
            return false;
        }
        self.remember(before, None);
        self.select(Some(id));
        true
    }

    /// Deletes the selected widget.
    pub fn remove(&mut self) {
        self.release();
        let Some(id) = self.selected().map(|w| w.id().to_owned()) else { return };
        let before = self.layout.clone();
        self.layout.widgets.retain(|w| w.id() != id);
        self.remember(before, None);
        self.select(None);
    }

    /// Tries another background picture. It stays a trial until it is kept or dropped.
    pub fn try_background(&mut self, image: Option<BackgroundImage>) {
        self.release();
        let before = self.layout.clone();
        self.layout.background.image = image;
        if self.layout.validate().is_err() {
            self.layout = before;
        } else if self.trial.is_none() {
            self.trial = Some(before);
        }
    }

    /// Makes the trial one step to undo.
    pub fn keep_background(&mut self) {
        if let Some(before) = self.trial.take()
            && before != self.layout
        {
            self.remember(before, None);
        }
    }

    pub fn drop_background(&mut self) {
        if let Some(before) = self.trial.take() {
            self.layout = before;
        }
    }

    /// What the selected widget says: its label, or its text.
    pub fn label(&self) -> Option<&str> {
        match self.selected()? {
            Widget::Text(w) => Some(&w.text),
            widget => widget.gauge().map(|g| g.label.as_str()),
        }
    }

    pub fn set_label(&mut self, text: &str) {
        self.release();
        let text: String = text.chars().filter(|c| !c.is_control()).take(MAX_TEXT_CHARS).collect();
        self.change(Some(Run::Label), |widget| match widget {
            Widget::Text(w) => w.text = text,
            widget => {
                if let Some(gauge) = widget.gauge_mut() {
                    gauge.label = text;
                }
            }
        });
    }

    /// Which of [`SENSORS`] the selected widget shows.
    pub fn sensor(&self) -> Option<usize> {
        let name = &self.selected()?.gauge()?.reading.sensor;
        SENSORS.iter().position(|s| s.name == name)
    }

    /// Shows another sensor, with its own scale. A label that was not changed by hand follows.
    pub fn set_sensor(&mut self, index: usize) {
        self.release();
        let old = self.sensor();
        let Some(sensor) = SENSORS.get(index).filter(|_| old != Some(index)) else { return };
        self.change(None, |widget| {
            if let Some(gauge) = widget.gauge_mut() {
                if old.is_some_and(|old| gauge.label == SENSORS[old].label) {
                    gauge.label = sensor.label.into();
                }
                gauge.reading = sensor.reading();
            }
        });
    }

    pub fn set_theme(&mut self, theme: ThemeName) {
        self.release();
        self.change_layout(None, |layout| layout.theme = theme);
    }

    /// The colour behind everything, and whether it is the layout's own.
    pub fn background_colour(&self) -> (Colour, bool) {
        let own = self.layout.background.colour;
        (own.unwrap_or(self.layout.theme.theme().background), own.is_some())
    }

    /// `None` goes back to the theme's colour.
    pub fn set_background_colour(&mut self, colour: Option<Colour>) {
        self.release();
        self.change_layout(None, |layout| layout.background.colour = colour);
    }

    /// The colour of the selected widget, and whether it is its own.
    pub fn colour(&self) -> Option<(Colour, bool)> {
        let widget = self.selected()?;
        let own = widget.colour();
        Some((own.unwrap_or(self.layout.theme.theme().colour_of(widget)), own.is_some()))
    }

    /// `None` goes back to the theme's colour.
    pub fn set_colour(&mut self, colour: Option<Colour>) {
        self.release();
        self.change(None, |widget| *widget.colour_mut() = colour);
    }

    pub fn set_clock(&mut self, seconds: bool, twelve_hour: bool) {
        self.release();
        self.change(None, |widget| {
            if let Widget::Clock(w) = widget {
                (w.seconds, w.twelve_hour) = (seconds, twelve_hour);
            }
        });
    }

    pub fn set_date(&mut self, format: DateFormat) {
        self.release();
        self.change(None, |widget| {
            if let Widget::Date(w) = widget {
                w.format = format;
            }
        });
    }

    pub fn set_text_style(&mut self, align: Align, bold: bool) {
        self.release();
        self.change(None, |widget| {
            if let Widget::Text(w) = widget {
                (w.align, w.bold) = (align, bold);
            }
        });
    }

    pub fn undo(&mut self) {
        self.release();
        if let Some(layout) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.layout, layout));
            self.run = None;
        }
    }

    pub fn redo(&mut self) {
        self.release();
        if let Some(layout) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.layout, layout));
            self.run = None;
        }
    }

    #[allow(clippy::cast_precision_loss)] // a valid side is at most 4096
    fn size(&self) -> (f32, f32) {
        (self.layout.panel.width as f32, self.layout.panel.height as f32)
    }

    fn select(&mut self, id: Option<String>) {
        if self.selected != id {
            self.selected = id;
            self.run = None;
        }
    }

    fn selected_mut(&mut self) -> Option<&mut Widget> {
        let id = self.selected.as_deref()?;
        self.layout.widgets.iter_mut().find(|w| w.id() == id)
    }

    fn set_rect(&mut self, rect: Rect) {
        if let Some(widget) = self.selected_mut() {
            *widget.rect_mut() = rect;
        }
    }

    /// Changes the selected widget, unless the result would not be valid.
    fn change(&mut self, run: Option<Run>, edit: impl FnOnce(&mut Widget)) {
        let Some(id) = self.selected.clone() else { return };
        self.change_layout(run, |layout| {
            if let Some(widget) = layout.widgets.iter_mut().find(|w| w.id() == id) {
                edit(widget);
            }
        });
    }

    /// Changes anything, unless the result would not be valid.
    fn change_layout(&mut self, run: Option<Run>, edit: impl FnOnce(&mut Layout)) {
        let before = self.layout.clone();
        edit(&mut self.layout);
        if self.layout.validate().is_err() {
            self.layout = before;
        } else if self.layout != before {
            self.remember(before, run);
        }
    }

    /// Makes the layout from before a change a step to go back to.
    fn remember(&mut self, before: Layout, run: Option<Run>) {
        if run.is_none() || self.run != run {
            if self.undo.len() >= MAX_UNDO {
                self.undo.remove(0);
            }
            self.undo.push(before);
        }
        self.redo.clear();
        self.run = run;
    }
}

fn snap(at: f32) -> f32 {
    (at / GRID).round() * GRID
}

fn contains(r: Rect, x: f32, y: f32) -> bool {
    (r.x..=r.x + r.width).contains(&x) && (r.y..=r.y + r.height).contains(&y)
}

/// Whether `at` is near the start or the end of a stretch. `None` if it is outside. The middle half
/// of a short stretch is near neither, so that a small widget can still be moved.
fn along(at: f32, start: f32, length: f32, reach: f32) -> Option<(bool, bool)> {
    let end = start + length;
    if at < start - reach || at > end + reach {
        return None;
    }
    let inside = reach.min(length / 4.0);
    Some((at < start + inside, at > end - inside))
}

/// One direction of a drag: the new start and length, inside the panel.
fn moved(
    start: f32,
    length: f32,
    by: f32,
    (first, last): (bool, bool),
    panel: f32,
    free: bool,
) -> (f32, f32) {
    // A place off the grid is kept until the mouse has really moved in this direction.
    let to = |from: f32| {
        if free {
            (from + by).round()
        } else if by.abs() < GRID / 2.0 {
            from
        } else {
            snap(from + by)
        }
    };
    let end = start + length;
    let smallest = MIN_SIDE.min(length);
    if first {
        let start = to(start).min(end - smallest).max(0.0);
        (start, end - start)
    } else if last {
        let end = to(end).max(start + smallest).min(panel);
        (start, end - start)
    } else {
        (to(start).min(panel - length).max(0.0), length)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const YAML: &str = "
version: 1
name: Test
widgets:
  - {type: text, id: under, rect: {x: 100, y: 100, width: 200, height: 100}, text: Under}
  - {type: text, id: over, rect: {x: 250, y: 105, width: 200, height: 100}, text: Over}
";

    fn editor() -> Editor {
        Editor::new(Layout::from_yaml(YAML).unwrap())
    }

    fn rect(e: &Editor) -> (f32, f32, f32, f32) {
        let r = e.selected().unwrap().rect();
        (r.x, r.y, r.width, r.height)
    }

    fn drag(e: &mut Editor, from: (f32, f32), to: (f32, f32), free: bool) {
        e.press(from.0, from.1, 10.0);
        e.drag(to.0, to.1, free);
        e.release();
    }

    #[test]
    fn selects_the_topmost_widget() {
        let mut e = editor();
        assert!(e.press(280.0, 150.0, 10.0));
        assert_eq!(e.selected().unwrap().id(), "over");
        assert!(e.press(150.0, 150.0, 10.0));
        assert_eq!(e.selected().unwrap().id(), "under");
        assert!(!e.press(700.0, 1200.0, 10.0));
        assert!(e.selected().is_none());
        assert!(!e.is_changed() && !e.can_undo(), "selecting is not a change");
    }

    #[test]
    fn a_selected_widget_under_another_can_be_moved() {
        let mut e = editor();
        e.press(150.0, 150.0, 10.0);
        e.release();
        drag(&mut e, (270.0, 150.0), (270.0, 190.0), false);
        assert_eq!((e.selected().unwrap().id(), rect(&e)), ("under", (100.0, 140.0, 200.0, 100.0)));
    }

    #[test]
    fn moves_on_the_grid_and_stays_inside() {
        let mut e = editor();
        drag(&mut e, (350.0, 150.0), (383.0, 152.0), false);
        assert_eq!(rect(&e), (280.0, 105.0, 200.0, 100.0), "y stays off the grid");
        drag(&mut e, (350.0, 150.0), (353.0, 157.0), true);
        assert_eq!(rect(&e), (283.0, 112.0, 200.0, 100.0));
        drag(&mut e, (350.0, 150.0), (9000.0, -9000.0), false);
        assert_eq!(rect(&e), (520.0, 0.0, 200.0, 100.0));
        e.layout().validate().unwrap();
    }

    #[test]
    fn resizes_from_every_side_and_not_to_nothing() {
        let start = (100.0, 100.0, 200.0, 100.0);
        for (from, to, expected) in [
            ((100.0, 150.0), (60.0, 150.0), (60.0, 100.0, 240.0, 100.0)),
            ((300.0, 150.0), (340.0, 150.0), (100.0, 100.0, 240.0, 100.0)),
            ((200.0, 100.0), (200.0, 80.0), (100.0, 80.0, 200.0, 120.0)),
            ((200.0, 200.0), (200.0, 260.0), (100.0, 100.0, 200.0, 160.0)),
            ((300.0, 200.0), (350.0, 250.0), (100.0, 100.0, 250.0, 150.0)),
            ((300.0, 200.0), (-900.0, -900.0), (100.0, 100.0, 20.0, 20.0)),
            ((100.0, 100.0), (900.0, 900.0), (280.0, 180.0, 20.0, 20.0)),
            ((100.0, 100.0), (-900.0, -900.0), (0.0, 0.0, 300.0, 200.0)),
            ((300.0, 200.0), (9000.0, 9000.0), (100.0, 100.0, 620.0, 1180.0)),
        ] {
            let mut e = editor();
            e.press(150.0, 150.0, 10.0);
            assert_eq!(rect(&e), start);
            drag(&mut e, from, to, false);
            assert_eq!(rect(&e), expected, "{from:?} to {to:?}");
            e.layout().validate().unwrap();
        }
    }

    #[test]
    fn a_small_widget_keeps_a_middle_to_move_it_by() {
        let mut e = editor();
        e.press(150.0, 150.0, 10.0);
        e.set_rect(Rect { x: 100.0, y: 100.0, width: 20.0, height: 20.0 });
        assert_eq!(e.sides_at(110.0, 110.0, 30.0), Some(Sides::default()));
        assert!(e.sides_at(98.0, 110.0, 30.0).unwrap().left);
    }

    #[test]
    fn a_drag_is_one_step_to_undo() {
        let mut e = editor();
        e.press(150.0, 150.0, 10.0);
        for y in 150..300u16 {
            e.drag(150.0, y.into(), false);
        }
        e.release();
        assert!(e.is_changed());
        e.undo();
        assert!(!e.is_changed() && !e.can_undo() && e.can_redo());
        e.redo();
        assert_eq!(rect(&e).1, 250.0);
        assert!(!e.can_redo());
    }

    #[test]
    fn typing_is_one_step_and_so_are_the_arrow_keys() {
        let mut e = editor();
        e.press(150.0, 150.0, 10.0);
        for text in ["H", "He", "Hey\n"] {
            e.set_label(text);
        }
        e.nudge(-1.0, 0.0);
        e.nudge(-1.0, 0.0);
        assert_eq!((e.label(), rect(&e).0), (Some("Hey"), 98.0));
        e.undo();
        assert_eq!((e.label(), rect(&e).0), (Some("Hey"), 100.0));
        e.undo();
        assert_eq!(e.label(), Some("Under"));
        assert!(!e.can_undo());
        e.set_label(&"long ".repeat(100));
        assert_eq!(e.label().unwrap().chars().count(), MAX_TEXT_CHARS);
    }

    #[test]
    fn adds_every_kind_with_an_id_of_its_own() {
        let mut e = editor();
        for kind in ["arc", "ring", "bar", "value", "graph", "clock", "date", "text", "arc"] {
            assert!(e.add(kind), "{kind}");
            assert_eq!(catalogue::kind(e.selected().unwrap()), kind);
        }
        assert_eq!(e.selected().unwrap().id(), "arc-2");
        assert!(!e.add("nonsense"));
        let saved = e.layout().to_yaml().unwrap();
        assert_eq!(&Layout::from_yaml(&saved).unwrap(), e.layout());
        let (first, second) = (e.layout().widgets[2].rect(), e.selected().unwrap().rect());
        assert_ne!(first, second, "two in the same place would look like one");
        while e.add("text") {}
        assert_eq!(e.layout().widgets.len(), pumpface_core::MAX_WIDGETS);
    }

    #[test]
    fn adds_to_a_panel_smaller_than_the_widget() {
        let mut e = Editor::new(
            Layout::from_yaml("version: 1\nname: Small\npanel: {width: 33, height: 7}\n").unwrap(),
        );
        assert!(e.add("graph"));
        assert_eq!(rect(&e), (0.0, 0.0, 33.0, 7.0));
        drag(&mut e, (16.0, 3.0), (90.0, 90.0), false);
        e.layout().validate().unwrap();
    }

    #[test]
    fn deletes_and_brings_back() {
        let mut e = editor();
        e.press(150.0, 150.0, 10.0);
        e.remove();
        assert!(e.selected().is_none() && e.layout().widgets.len() == 1);
        e.remove();
        e.undo();
        assert!(!e.is_changed());
    }

    #[test]
    fn every_sensor_fits_and_the_label_follows() {
        let mut e = editor();
        e.add("arc");
        assert_eq!((e.sensor(), e.label()), (Some(0), Some("CPU")));
        for index in (0..SENSORS.len()).rev() {
            e.set_sensor(index);
            assert_eq!((e.sensor(), e.label()), (Some(index), Some(SENSORS[index].label)));
        }
        e.set_label("Mine");
        e.set_sensor(3);
        e.set_sensor(99);
        assert_eq!((e.sensor(), e.label()), (Some(3), Some("Mine")));
        e.layout().validate().unwrap();
    }

    #[test]
    fn a_background_is_kept_as_one_step_or_dropped() {
        let mut e = editor();
        let image =
            |dim| Some(BackgroundImage { file: "a.png".into(), fit: Default::default(), dim });
        e.try_background(image(0.2));
        e.try_background(image(0.4));
        e.try_background(image(7.0));
        assert_eq!(e.layout().background.image, image(0.4), "7 is not valid");
        e.drop_background();
        assert!(!e.is_changed() && !e.can_undo());

        e.try_background(image(0.2));
        e.try_background(image(0.4));
        e.keep_background();
        e.drop_background();
        assert_eq!(e.layout().background.image, image(0.4));
        e.undo();
        assert!(!e.is_changed() && !e.can_undo());
    }

    #[test]
    fn colours_come_from_the_theme_until_they_are_chosen() {
        let (mut e, red) = (editor(), Colour::rgb(255, 0, 0));
        assert_eq!(e.colour(), None, "nothing is selected");
        e.set_theme(ThemeName::Pumpface);
        assert_eq!(e.background_colour(), (Colour::rgb(18, 25, 38), false));
        e.add("graph");
        assert_eq!(e.colour(), Some((Colour::rgb(0, 245, 212), false)));
        e.set_colour(Some(red));
        e.set_background_colour(Some(red));
        e.set_theme(ThemeName::Minimal);
        assert_eq!((e.colour(), e.background_colour()), (Some((red, true)), (red, true)));
        e.set_colour(None);
        e.set_background_colour(None);
        assert_eq!(e.colour(), Some((ThemeName::Minimal.theme().graph, false)));
        for _ in 0..7 {
            e.undo();
        }
        assert!(!e.is_changed() && !e.can_undo());
    }

    #[test]
    fn settings_change_only_their_own_kind() {
        let mut e = editor();
        e.add("clock");
        let before = e.layout().clone();
        e.set_date(DateFormat::Iso);
        e.set_text_style(Align::Right, true);
        assert_eq!(e.layout(), &before);
        e.set_clock(true, true);
        assert!(matches!(e.selected(), Some(Widget::Clock(w)) if w.seconds && w.twelve_hour));
        e.add("date");
        e.set_date(DateFormat::Iso);
        assert!(matches!(e.selected(), Some(Widget::Date(w)) if w.format == DateFormat::Iso));
        e.add("text");
        e.set_text_style(Align::Right, true);
        assert!(matches!(e.selected(), Some(Widget::Text(w)) if w.align == Align::Right && w.bold));
    }

    #[test]
    fn undoing_back_to_the_saved_layout_leaves_nothing_to_save() {
        let mut e = editor();
        e.add("clock");
        e.mark_saved();
        assert!(!e.is_changed());
        e.undo();
        assert!(e.is_changed(), "the saved file has the clock");
        e.redo();
        assert!(!e.is_changed());
    }
}
