//! The light on the Light stage (plan decisions 8 and 9): the light job's texture shown through egui as a native
//! texture, over the part of the table it was drawn for, so after a zoom or a pan it stays where it belongs until the
//! new picture comes.

use bpe_gfx::wgpu;
use eframe::egui::{self, Painter, Rect, pos2};
use glam::Vec2;

use super::job::Shown;
use crate::style;
use crate::water_mode::course_view::CourseView;

/// The widest picture a still stage asks for (physical pixels).
pub const STILL_MOST_W: u32 = 1088;
const ALIGN: u32 = bpe_light::PICTURE_ALIGN;
const LEAST_H: u32 = 16;
const MOST_H: u32 = 4096;

/// The picture's size for a seen part `seen_px` physical pixels big: still, its width rounded down to a multiple of 64
/// (at most [`STILL_MOST_W`]) and its height from the seen part's shape; moving, half that width rounded down to 64. The
/// width is 64 at least; the height 16 to 4096 (the light is stretched only past those, on no real stage).
pub fn picture_size(seen_px: Vec2, moving: bool) -> (u32, u32) {
    let still = ((seen_px.x.max(0.0) as u32 / ALIGN) * ALIGN).clamp(ALIGN, STILL_MOST_W);
    let width = if moving { (still / 2 / ALIGN * ALIGN).max(ALIGN) } else { still };
    let shape = if seen_px.x > 0.0 { seen_px.y / seen_px.x } else { 1.0 };
    let height = ((width as f32 * shape).round() as u32).clamp(LEAST_H, MOST_H);
    (width, height)
}

/// Where a picture drawn of the part `seen` of the table (its lowest corner and size, world pixels) goes on the stage
/// as it is now: after a zoom or a pan the old picture stays over the part it shows until the new one comes.
pub fn drawn_rect(view: &CourseView, (lo, size): (Vec2, Vec2)) -> Rect {
    Rect::from_min_max(view.to_screen(lo), view.to_screen(lo + size))
}

/// The stage's picture of the light: egui's texture for the job's newest one.
#[derive(Default)]
pub struct LightPicture {
    /// egui's texture and the job's generation it was made for.
    texture: Option<(egui::TextureId, u64)>,
}

impl LightPicture {
    /// Shows `shown` over the part of the table it was drawn for. Whether a picture is on the stage.
    pub fn show(
        &mut self,
        painter: &Painter,
        render: &egui_wgpu::RenderState,
        shown: Option<&Shown>,
        view: &CourseView,
    ) -> bool {
        let Some(shown) = shown else { return false };
        if self.texture.is_none_or(|(_, generation)| generation != shown.generation) {
            let output = shown.texture.create_view(&wgpu::TextureViewDescriptor::default());
            let mut renderer = render.renderer.write();
            let id = match self.texture {
                Some((id, _)) => {
                    renderer.update_egui_texture_from_wgpu_texture(
                        &render.device,
                        &output,
                        wgpu::FilterMode::Linear,
                        id,
                    );
                    id
                }
                None => renderer.register_native_texture(&render.device, &output, wgpu::FilterMode::Linear),
            };
            self.texture = Some((id, shown.generation));
        }
        let Some((id, _)) = self.texture else { return false };
        let rect = drawn_rect(view, shown.seen);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(id, rect, uv, style::UNTINTED);
        true
    }

    /// Lets the texture go (the scene is no Light scene any more).
    pub fn free(&mut self, render: Option<&egui_wgpu::RenderState>) {
        if let (Some((id, _)), Some(render)) = (self.texture.take(), render) {
            render.renderer.write().free_texture(&id);
        }
        *self = LightPicture::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_shows_where_it_was_drawn() {
        let room = Rect::from_min_size(pos2(0.0, 0.0), eframe::egui::vec2(600.0, 1000.0));
        let whole = CourseView::fit(room, bpe_kit::modules::water::SCREEN);
        let seen = whole.seen();
        assert_eq!(drawn_rect(&whole, seen), whole.seen_rect());
        // Zoomed in twice round the middle, the whole table's picture reaches past the room, twice as big.
        let zoomed = CourseView::fit_zoomed(room, bpe_kit::modules::water::SCREEN, 2.0, Vec2::ZERO);
        let r = drawn_rect(&zoomed, seen);
        assert!((r.width() - 2.0 * whole.seen_rect().width()).abs() < 0.01);
        assert!((r.center() - whole.seen_rect().center()).length() < 0.01);
    }

    #[test]
    fn picture_size_follows_the_seen_part() {
        assert_eq!(picture_size(Vec2::new(700.4, 1245.0), false), (640, 1138));
        assert_eq!(picture_size(Vec2::new(700.4, 1245.0), true), (320, 569));
        assert_eq!(picture_size(Vec2::new(2000.0, 3556.0), false), (1088, 1934));
        assert_eq!(picture_size(Vec2::new(30.0, 50.0), false), (64, 107));
        assert_eq!(picture_size(Vec2::new(100.0, 50.0), true), (64, 32), "64 wide at least, the shape kept");
        assert_eq!(picture_size(Vec2::new(1000.0, 10.0), false), (960, 16));
        assert_eq!(picture_size(Vec2::new(64.0, 9000.0), false), (64, 4096));
        assert_eq!(picture_size(Vec2::ZERO, false), (64, 64));
    }
}
