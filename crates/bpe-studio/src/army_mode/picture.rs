//! The battle on the Army stage: drawn into a frame (`bpe_kit::things::army::draw`) and through the
//! renderer the videos use, at the stage's size on screen, into a texture egui shows, whole or
//! zoomed in (the frame's camera is the stage's). Drawn again only when what it shows changes.

use std::hash::{Hash, Hasher};

use bpe_army::Battle;
use bpe_core::{Resolved, Settings};
use bpe_gfx::{Frame, Renderer, wgpu};
use bpe_runtime::CameraView;
use eframe::egui::{self, Rect, pos2};

use crate::style;

/// The stage's picture of the battle, with its renderer.
pub struct ArmyPicture {
    renderer: Renderer,
    texture: egui::TextureId,
    frame: Frame,
    /// What the picture shows, as a hash: drawn again only when it changes.
    drawn: Option<u64>,
}

impl ArmyPicture {
    /// Lets the texture go (another scene was opened).
    pub fn free(self, render: Option<&egui_wgpu::RenderState>) {
        if let Some(render) = render {
            render.renderer.write().free_texture(&self.texture);
        }
    }
}

/// Shows `battle` (of setup `generation`) over the picture's rect `rect`, seen by `camera` (the
/// whole field, or the stage's zoom), drawing it first if it changed. Without a graphics card
/// (tests) the rect is the plain ground.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &egui::Ui,
    picture: &mut Option<ArmyPicture>,
    render: Option<&egui_wgpu::RenderState>,
    resolved: &Resolved,
    battle: &Battle,
    generation: u64,
    rect: Rect,
    camera: CameraView,
) {
    let painter = ui.painter_at(rect);
    let Some(render) = render else {
        painter.rect_filled(rect, 0.0, style::army::ground());
        return;
    };
    let root = resolved.things.get(&bpe_core::ThingId::ROOT);
    let s = root.map(|r| bpe_kit::SceneSettings::from_params(&r.params)).unwrap_or_default();
    let video = (s.width.max(2), s.height.max(2));
    let scale = (rect.width() * ui.ctx().pixels_per_point() / video.0 as f32).min(1.0);
    let (width, height) = bpe_cli::output_size(video.0, video.1, scale);
    let device = &render.device;
    let picture = picture.get_or_insert_with(|| {
        let mut renderer = Renderer::new(device, width, height);
        renderer.share_programs(crate::preview::shared_programs());
        renderer.preview_field_like_video(true);
        let texture =
            render.renderer.write().register_native_texture(device, renderer.output_view(), wgpu::FilterMode::Linear);
        ArmyPicture { renderer, texture, frame: Frame::default(), drawn: None }
    });
    if picture.renderer.size() != (width, height) {
        picture.renderer.resize(device, width, height);
        render.renderer.write().update_egui_texture_from_wgpu_texture(
            device,
            picture.renderer.output_view(),
            wgpu::FilterMode::Linear,
            picture.texture,
        );
        picture.drawn = None;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (generation, battle.step_no(), width, height, video, s.bloom.to_bits(), s.exposure.to_bits()).hash(&mut h);
    (camera.zoom.to_bits(), camera.center.x.to_bits(), camera.center.y.to_bits()).hash(&mut h);
    let key = h.finish();
    if picture.drawn != Some(key) {
        bpe_kit::things::army::draw::army_frame(resolved, battle, &mut picture.frame);
        picture.frame.camera = camera;
        picture.renderer.render(device, &render.queue, &picture.frame);
        picture.drawn = Some(key);
    }
    if crate::preview::redraw_when_built(&picture.renderer, ui.ctx()) {
        picture.drawn = None;
    }
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    painter.image(picture.texture, rect, uv, style::UNTINTED);
}
