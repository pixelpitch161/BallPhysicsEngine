//! Where the field is on the screen, the stage's zoom and pan, and turning points between the screen,
//! the world and field units.
//!
//! The picture is the video's shape, as big as fits in the stage's room. Unzoomed it shows the whole
//! field, as a video does ([`whole_field`]); zoomed in it shows part of it, as big as the zoom says,
//! round the world point at its middle. The picture's rectangle on screen never changes with the
//! zoom: only what is drawn in it does.

use bpe_kit::things::army::Field;
use bpe_kit::things::army::draw::whole_field;
use bpe_runtime::CameraView;
use eframe::egui::{Pos2, Rect, pos2, vec2};
use glam::Vec2;

/// How far the stage zooms in, times the whole field's size, for each screen of field: a field of one
/// screen zooms in up to 4 times, one of 10 screens up to 40 times (so a fighter looks as big as on a
/// one-screen field zoomed in 4 times).
pub const ZOOM_PER_SCREEN: f32 = 4.0;

/// The stage zoomed in: by how much (1 is the whole field), round which world point (at the
/// picture's middle), and the field it was made for (a zoom is let go when the Field size changes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoom {
    pub by: f32,
    pub centre: Vec2,
    pub field: Field,
}

impl Zoom {
    /// The most a field of `field` zooms in.
    pub fn most(field: Field) -> f32 {
        ZOOM_PER_SCREEN * field.screens.max(1.0)
    }

    /// The zoom made legal for a `video` (width, height) picture: `by` 1 to [`Zoom::most`] (a zoom
    /// that is no number is 1), and the centre moved in so that the picture is all field wherever the
    /// field reaches past it (along a side the whole field fits in, the centre is the field's middle).
    pub fn kept(self, video: (u32, u32)) -> Zoom {
        let by = if self.by.is_finite() { self.by.clamp(1.0, Zoom::most(self.field)) } else { 1.0 };
        let camera = whole_field(self.field, video);
        let seen = Vec2::new(video.0.max(2) as f32, video.1.max(2) as f32) / 2.0 / (camera.zoom * by);
        let room = (self.field.world() / 2.0 - seen).max(Vec2::ZERO);
        let centre = if self.centre.is_finite() { self.centre.clamp(-room, room) } else { Vec2::ZERO };
        Zoom { by, centre, field: self.field }
    }

    /// Whether it shows more than the whole field.
    pub fn zoomed(self) -> bool {
        self.by > 1.0001
    }
}

/// The field as the stage shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldView {
    /// The picture on the screen: what is drawn, and where the aids over it may go.
    pub picture: Rect,
    /// The field's rectangle on the screen (reaching past the picture when zoomed in).
    pub field: Rect,
    /// The field's size in field units.
    pub size: Vec2,
    /// What the renderer's camera is to draw the picture: the whole field, or the zoomed part.
    pub camera: CameraView,
}

impl FieldView {
    /// The picture of a `video` (width, height) sized video, as big as fits in `room` and in its
    /// middle, and `field` in it: whole, or zoomed in by `zoom` (made legal, [`Zoom::kept`]).
    pub fn new(room: Rect, video: (u32, u32), field: Field, zoom: Option<Zoom>) -> FieldView {
        let (w, h) = (video.0.max(2) as f32, video.1.max(2) as f32);
        let scale = (room.width() / w).min(room.height() / h);
        let picture = Rect::from_center_size(room.center(), vec2(w * scale, h * scale));
        let mut camera = whole_field(field, video);
        if let Some(z) = zoom.map(|z| Zoom { field, ..z }.kept(video)).filter(|z| z.zoomed()) {
            camera.zoom *= z.by;
            camera.center = z.centre;
        }
        // Screen points per world unit, and where the world's middle (the field's) is on the screen.
        let s = camera.zoom * scale;
        let middle = picture.center() - vec2(camera.center.x, camera.center.y) * s;
        let world = field.world();
        let rect = Rect::from_center_size(middle, vec2(world.x, world.y) * s);
        FieldView { picture, field: rect, size: field.size(), camera }
    }

    /// The picture with the whole field in it, as a video shows it.
    #[cfg(test)]
    pub fn whole(room: Rect, video: (u32, u32), field: Field) -> FieldView {
        FieldView::new(room, video, field, None)
    }

    /// A field point on the screen.
    pub fn to_screen(self, at: Vec2) -> Pos2 {
        let f = self.field;
        pos2(f.left() + at.x / self.size.x * f.width(), f.top() + at.y / self.size.y * f.height())
    }

    /// A screen point in field units (outside the field too).
    pub fn to_field(self, at: Pos2) -> Vec2 {
        let f = self.field;
        Vec2::new((at.x - f.left()) / f.width() * self.size.x, (at.y - f.top()) / f.height() * self.size.y)
    }

    /// A screen point in world units.
    pub fn to_world(self, at: Pos2) -> Vec2 {
        let d = (at - self.field.center()) / self.world_scale();
        Vec2::new(d.x, d.y)
    }

    /// How many screen points one field unit is.
    pub fn unit(self) -> f32 {
        self.field.width() / self.size.x
    }

    /// How many screen points one world unit is.
    pub fn world_scale(self) -> f32 {
        self.unit() / bpe_kit::things::army::field::SCALE
    }

    /// The zoom that shows `field` `by` times bigger than now, keeping the world point under the
    /// screen point `pointer` where it is, for a `video` sized picture; from `zoom` (`None` the whole
    /// field). Made legal.
    pub fn zoom_about(self, video: (u32, u32), field: Field, zoom: Option<Zoom>, pointer: Pos2, by: f32) -> Zoom {
        let now = zoom.map_or(1.0, |z| z.by);
        let held = self.to_world(pointer);
        let to = if (now * by).is_finite() { (now * by).clamp(1.0, Zoom::most(field)) } else { now };
        let s = self.world_scale() / now * to;
        let off = (pointer - self.picture.center()) / s;
        Zoom { by: to, centre: held - Vec2::new(off.x, off.y), field }.kept(video)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room() -> Rect {
        Rect::from_min_size(pos2(100.0, 50.0), vec2(800.0, 960.0))
    }

    #[test]
    fn a_tall_video_fills_the_room_height_and_maps_both_ways() {
        let view = FieldView::whole(room(), (1080, 1920), Field::ONE);
        assert_eq!(view.picture, view.field);
        assert!((view.picture.height() - 960.0).abs() < 1e-3 && (view.picture.width() - 540.0).abs() < 1e-3);
        let p = Vec2::new(30.0, 400.0);
        assert!((view.to_field(view.to_screen(p)) - p).length() < 1e-3);
        assert!((view.unit() - 2.0).abs() < 1e-4);
        assert!(view.to_world(view.picture.center()).length() < 1e-3);
        // A wide video: the field stands in the middle of a wider picture.
        let view = FieldView::whole(room(), (1920, 1080), Field::ONE);
        assert!(view.picture.width() > view.field.width());
        assert!((view.picture.height() - view.field.height()).abs() < 1e-3);
    }

    #[test]
    fn a_big_field_fills_the_same_picture_smaller() {
        let one = FieldView::whole(room(), (1080, 1920), Field::ONE);
        let four = FieldView::whole(room(), (1080, 1920), Field::screens(4.0));
        assert_eq!(one.picture, four.picture);
        assert!(
            four.field.distance_to_pos(four.picture.min) < 1e-3
                && (four.field.size() - four.picture.size()).length() < 1e-3
        );
        assert!((four.unit() - one.unit() / 4.0).abs() < 1e-5);
        assert!((four.camera.zoom - 0.25).abs() < 1e-6);
        // The field's corner far past one screen is the picture's corner.
        assert!((four.to_screen(Vec2::new(1080.0, 1920.0)) - four.picture.max).length() < 1e-3);
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer_and_stays_on_the_field() {
        let (video, field) = ((1080, 1920), Field::screens(3.0));
        let whole = FieldView::whole(room(), video, field);
        let pointer = pos2(300.0, 200.0);
        let held = whole.to_world(pointer);
        let zoom = whole.zoom_about(video, field, None, pointer, 2.5);
        assert!((zoom.by - 2.5).abs() < 1e-5);
        let view = FieldView::new(room(), video, field, Some(zoom));
        assert!((view.to_world(pointer) - held).length() < 0.05, "{} vs {held}", view.to_world(pointer));
        assert_eq!(view.picture, whole.picture, "the picture never moves");
        assert!((view.camera.zoom - whole.camera.zoom * 2.5).abs() < 1e-6 && view.camera.center == zoom.centre);
        // The field still covers the whole picture.
        assert!(view.field.contains_rect(view.picture));
        // Zoomed far past the most, or out past the whole field, it holds.
        let far = view.zoom_about(video, field, Some(zoom), pointer, 1000.0);
        assert_eq!(far.by, Zoom::most(field));
        let out = view.zoom_about(video, field, Some(zoom), pointer, 0.001);
        assert!(!out.zoomed() && out.centre == Vec2::ZERO);
        // A centre past the field's edge is moved in so the picture is all field.
        let edge = Zoom { by: 2.0, centre: Vec2::new(9e9, -9e9), field }.kept(video);
        let view = FieldView::new(room(), video, field, Some(edge));
        assert!(
            (view.field.right() - view.picture.right()).abs() < 1e-2
                && (view.field.top() - view.picture.top()).abs() < 1e-2
        );
        // Nonsense is the whole field.
        let nan = Zoom { by: f32::NAN, centre: Vec2::NAN, field }.kept(video);
        assert!(!nan.zoomed() && nan.centre == Vec2::ZERO);
    }

    #[test]
    fn a_zoom_made_for_another_field_is_made_legal_for_this_one() {
        // Zoomed in 30 times on a field of 10 screens: on one screen that is the most, 4.
        let zoom = Zoom { by: 30.0, centre: Vec2::new(5000.0, 0.0), field: Field::screens(10.0) };
        let view = FieldView::new(room(), (1080, 1920), Field::ONE, Some(zoom));
        assert!((view.camera.zoom - 4.0).abs() < 1e-5);
        assert!(view.field.contains_rect(view.picture));
    }
}
