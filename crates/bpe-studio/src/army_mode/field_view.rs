//! Where the field is on the screen, and turning points between the screen and field units.

use eframe::egui::{Pos2, Rect, pos2};
use glam::Vec2;

use bpe_kit::things::army::field::{FIELD, SCALE};

/// The field as the stage shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldView {
    /// The field's rectangle on the screen.
    pub field: Rect,
}

impl FieldView {
    /// The picture of a `video` (width, height) sized video, as big as fits in `room` and in its
    /// middle, and the field in it: the 1080 x 1920 world box, shown whole whatever the video's shape.
    pub fn fit(room: Rect, video: (u32, u32)) -> (Rect, FieldView) {
        let (w, h) = (video.0.max(2) as f32, video.1.max(2) as f32);
        let scale = (room.width() / w).min(room.height() / h);
        let picture = Rect::from_center_size(room.center(), eframe::egui::vec2(w * scale, h * scale));
        let whole = FIELD * SCALE;
        let zoom = (w / whole.x).min(h / whole.y);
        let field = Rect::from_center_size(picture.center(), eframe::egui::vec2(whole.x, whole.y) * zoom * scale);
        (picture, FieldView { field })
    }

    /// A field point on the screen.
    pub fn to_screen(&self, at: Vec2) -> Pos2 {
        let f = self.field;
        pos2(f.left() + at.x / FIELD.x * f.width(), f.top() + at.y / FIELD.y * f.height())
    }

    /// A screen point in field units (outside the field too).
    pub fn to_field(&self, at: Pos2) -> Vec2 {
        let f = self.field;
        Vec2::new((at.x - f.left()) / f.width() * FIELD.x, (at.y - f.top()) / f.height() * FIELD.y)
    }

    /// How many screen points one field unit is.
    pub fn unit(&self) -> f32 {
        self.field.width() / FIELD.x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tall_video_fills_the_room_height_and_maps_both_ways() {
        let room = Rect::from_min_size(pos2(100.0, 50.0), eframe::egui::vec2(800.0, 960.0));
        let (picture, view) = FieldView::fit(room, (1080, 1920));
        assert_eq!(picture, view.field);
        assert!((picture.height() - 960.0).abs() < 1e-3 && (picture.width() - 540.0).abs() < 1e-3);
        let p = Vec2::new(30.0, 400.0);
        assert!((view.to_field(view.to_screen(p)) - p).length() < 1e-3);
        assert!((view.unit() - 2.0).abs() < 1e-4);
        // A wide video: the field stands in the middle of a wider picture.
        let (picture, view) = FieldView::fit(room, (1920, 1080));
        assert!(picture.width() > view.field.width() && (picture.height() - view.field.height()).abs() < 1e-3);
    }
}
