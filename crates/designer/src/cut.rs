//! Which part of a picture fills the panel: how large it is, and where.

use pumpface_core::{Fit, Rect};

/// The smallest part is this many times smaller than the largest.
const MAX_ZOOM: f32 = 8.0;

/// A picture and the panel it goes on. Sizes are in pixels.
#[derive(Clone, Copy, Debug)]
pub struct Cut {
    pub picture: (f32, f32),
    pub panel: (f32, f32),
}

impl Cut {
    /// The largest part that has the panel's shape.
    fn largest(&self) -> (f32, f32) {
        let scale = (self.picture.0 / self.panel.0).min(self.picture.1 / self.panel.1);
        (self.panel.0 * scale, self.panel.1 * scale)
    }

    /// A part must stay at least one pixel each way.
    pub fn max_zoom(&self) -> f32 {
        let (width, height) = self.largest();
        MAX_ZOOM.min(width.min(height)).max(1.0)
    }

    /// The part that is shown, in picture pixels.
    pub fn rect(&self, fit: Fit) -> Rect {
        if let Fit::Crop(rect) = fit {
            return rect;
        }
        let (width, height) = self.largest();
        let middle = |all: f32, part: f32| ((all - part) / 2.0).max(0.0);
        Rect { x: middle(self.picture.0, width), y: middle(self.picture.1, height), width, height }
    }

    /// 1 for the largest part, 2 for a part of half that width, and so on.
    pub fn zoom(&self, fit: Fit) -> f32 {
        (self.largest().0 / self.rect(fit).width).clamp(1.0, self.max_zoom())
    }

    /// The part with this middle, or the nearest one inside the picture.
    pub fn at(&self, zoom: f32, middle: (f32, f32)) -> Fit {
        if !zoom.is_finite() || !middle.0.is_finite() || !middle.1.is_finite() {
            return Fit::Fill;
        }
        let zoom = zoom.clamp(1.0, self.max_zoom());
        let (width, height) = self.largest();
        let (width, height) = (width / zoom, height / zoom);
        let place =
            |middle: f32, part: f32, all: f32| (middle - part / 2.0).min(all - part).max(0.0);
        let x = place(middle.0, width, self.picture.0);
        let y = place(middle.1, height, self.picture.1);
        let plain = self.rect(Fit::Fill);
        if zoom <= 1.0 && (x - plain.x).abs() < 0.5 && (y - plain.y).abs() < 0.5 {
            return Fit::Fill;
        }
        Fit::Crop(Rect { x, y, width, height })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: Cut = Cut { picture: (2560.0, 1280.0), panel: (720.0, 1280.0) };

    fn crop(x: f32, y: f32, width: f32, height: f32) -> Fit {
        Fit::Crop(Rect { x, y, width, height })
    }

    #[test]
    fn starts_in_the_middle() {
        assert_eq!(WIDE.rect(Fit::Fill), Rect { x: 920.0, y: 0.0, width: 720.0, height: 1280.0 });
        assert_eq!(WIDE.at(1.0, (1280.0, 640.0)), Fit::Fill);
        assert_eq!(WIDE.zoom(Fit::Fill), 1.0);
    }

    #[test]
    fn places_and_zooms_inside_the_picture() {
        assert_eq!(WIDE.at(1.0, (400.0, 0.0)), crop(40.0, 0.0, 720.0, 1280.0));
        assert_eq!(WIDE.at(2.0, (1280.0, 640.0)), crop(1100.0, 320.0, 360.0, 640.0));
        assert_eq!(WIDE.at(2.0, (-50.0, 9999.0)), crop(0.0, 640.0, 360.0, 640.0));
        assert_eq!(WIDE.zoom(WIDE.at(2.0, (0.0, 0.0))), 2.0);
        assert_eq!(WIDE.at(f32::NAN, (0.0, 0.0)), Fit::Fill);
    }

    #[test]
    fn every_part_is_valid_even_of_tiny_pictures() {
        for picture in [(1.0, 1.0), (3.0, 2000.0), (2560.0, 1.0), (720.0, 1280.0)] {
            let cut = Cut { picture, ..WIDE };
            for zoom in [0.0, 1.0, 3.0, 100.0] {
                for middle in [(0.0, 0.0), (1.0, 1.0), (9999.0, 9999.0)] {
                    let r = cut.rect(cut.at(zoom, middle));
                    assert!(r.x >= 0.0 && r.y >= 0.0 && r.width > 0.0 && r.height > 0.0);
                    assert!(r.x + r.width <= picture.0 + 0.01, "{picture:?} {zoom} {r:?}");
                    assert!(r.y + r.height <= picture.1 + 0.01, "{picture:?} {zoom} {r:?}");
                }
            }
        }
    }
}
