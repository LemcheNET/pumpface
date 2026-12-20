use cosmic_text::{
    Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap,
};
use pumpface_core::{Align, Colour, Rect};
use tiny_skia::{Paint, Pixmap, Transform};

/// Line height as a multiple of the font size.
const LINE: f32 = 1.2;

/// How one line of text looks.
#[derive(Clone, Copy)]
pub struct Style {
    pub colour: Colour,
    pub align: Align,
    pub bold: bool,
}

/// The fonts, and a cache of drawn letters.
pub struct TextEngine {
    fonts: FontSystem,
    cache: SwashCache,
}

impl TextEngine {
    pub fn new() -> Self {
        Self { fonts: FontSystem::new(), cache: SwashCache::new() }
    }

    /// Writes one line as large as fits in `rect`, centred vertically.
    pub fn write(&mut self, pixmap: &mut Pixmap, text: &str, rect: Rect, style: Style) {
        if text.trim().is_empty() {
            return;
        }
        let mut size = (rect.height / LINE).max(1.0);
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, size * LINE));
        let weight = if style.bold { Weight::BOLD } else { Weight::NORMAL };
        let attrs = Attrs::new().family(Family::SansSerif).weight(weight);
        buffer.set_wrap(Wrap::None);
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        let mut width = self.width(&mut buffer);
        if width > rect.width {
            size = (size * rect.width / width).max(1.0);
            buffer.set_metrics(Metrics::new(size, size * LINE));
            width = self.width(&mut buffer);
        }
        let spare = rect.width - width;
        let left = rect.x
            + match style.align {
                Align::Left => 0.0,
                Align::Centre => spare / 2.0,
                Align::Right => spare,
            };
        let top = rect.y + (rect.height - size * LINE) / 2.0;
        // Whole pixels keep the letters sharp.
        let at = Transform::from_translate(left.round(), top.round());
        let Colour { r, g, b, a } = style.colour;
        let colour = Color::rgba(r, g, b, a);
        buffer.draw(&mut self.fonts, &mut self.cache, colour, |x, y, w, h, c| {
            #[allow(clippy::cast_precision_loss)] // pixel positions on a small panel
            let area = tiny_skia::Rect::from_xywh(x as f32, y as f32, w as f32, h as f32);
            if let Some(area) = area
                && c.a() > 0
            {
                let mut paint = Paint { anti_alias: false, ..Paint::default() };
                paint.set_color_rgba8(c.r(), c.g(), c.b(), c.a());
                pixmap.fill_rect(area, &paint, at, None);
            }
        });
    }

    fn width(&mut self, buffer: &mut Buffer) -> f32 {
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer.layout_runs().map(|run| run.line_w).fold(0.0, f32::max)
    }
}
