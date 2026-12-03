//! The small pictures the Light stage's chips and the inspector's material list show (plan decision 25), each drawn
//! by the light's own thread when the stage's picture is clean and kept for the session.
//!
//! A picture is asked for by its name: `chip:<ready piece>` or `material:<material entry>`. Whoever shows one calls
//! [`picture`] every frame; until it is drawn that answers `None` and marks it wanted. The stage, every frame, hands the
//! wanted ones to the light's thread ([`serve`]) and takes in the ones it drew.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use bpe_core::Registry;
use bpe_gfx::wgpu;
use bpe_kit::things::light_table::LightSetup;
use bpe_kit::things::light_table::palette::{self, PICTURE_PX};
use eframe::egui;
use glam::Vec2;

use super::job::{ThumbAsk, view_of};
use super::materials;
use crate::app::Studio;

/// Pictures drawn, by name, and the textures they show (kept alive with them).
static READY: Mutex<BTreeMap<String, (egui::TextureId, wgpu::Texture)>> = Mutex::new(BTreeMap::new());
/// Pictures shown blank this frame, waiting to be asked for.
static WANTED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// The picture called `key`, once drawn; until then `None`, and it is marked wanted.
pub fn picture(key: &str) -> Option<egui::TextureId> {
    if let Some((id, _)) = READY.lock().ok()?.get(key) {
        return Some(*id);
    }
    if let Ok(mut wanted) = WANTED.lock() {
        wanted.insert(key.to_owned());
    }
    None
}

/// The chip picture's name for a ready piece.
pub fn chip_key(id: &str) -> String {
    format!("chip:{id}")
}

/// The scene a picture called `key` shows, if it names one.
pub fn scene_for(key: &str, reg: &Registry) -> Option<bpe_core::Scene> {
    if let Some(id) = key.strip_prefix("chip:") {
        let ready = palette::find(id)?;
        return (ready.later.is_none()).then(|| palette::picture_scene(reg, &ready));
    }
    let id = key.strip_prefix("material:")?;
    let entry = materials::find(id)?;
    (!entry.later).then(|| palette::picture_scene(reg, &materials::ready_of(entry)))
}

/// Takes in the pictures the light's thread drew and asks it for the ones wanted (each once a thread).
pub(crate) fn serve(studio: &mut Studio, render: &egui_wgpu::RenderState) {
    let Some(job) = &studio.light_run.job else { return };
    for (key, texture) in job.take_thumbs() {
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let id = render.renderer.write().register_native_texture(&render.device, &view, wgpu::FilterMode::Linear);
        if let Ok(mut ready) = READY.lock() {
            ready.insert(key, (id, texture));
        }
    }
    let wanted = WANTED.lock().map(|mut w| std::mem::take(&mut *w)).unwrap_or_default();
    let reg = &studio.kit.registry;
    let side = PICTURE_PX;
    let view = view_of((Vec2::splat(-side / 2.0), Vec2::splat(side)));
    for key in wanted {
        if studio.light_run.thumbs_asked.contains(&key) {
            continue;
        }
        let Some(scene) = scene_for(&key, reg) else { continue };
        let Some(setup) = LightSetup::of(&scene, &bpe_core::resolve(&scene, reg)) else { continue };
        studio.light_run.thumbs_asked.insert(key.clone());
        job.ask_thumb(ThumbAsk { key, setup: Arc::new(setup), view });
    }
}

/// Whether some picture asked for is still being drawn.
pub(crate) fn waiting(studio: &Studio) -> bool {
    let running = studio.light_run.job.as_ref().is_some_and(|j| j.gathered() != super::job::Gathered::Stopped);
    let Ok(ready) = READY.lock() else { return false };
    if !running {
        return false;
    }
    studio.light_run.thumbs_asked.iter().any(|k| !ready.contains_key(k))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_chip_and_material_has_a_picture_scene() {
        let reg = bpe_kit::registry();
        for ready in palette::all() {
            let scene = scene_for(&chip_key(ready.id), &reg);
            assert_eq!(scene.is_some(), ready.later.is_none(), "{}", ready.id);
            if let Some(scene) = scene {
                let setup = LightSetup::of(&scene, &bpe_core::resolve(&scene, &reg)).unwrap();
                assert!(!setup.scene.lights.is_empty(), "{} has light", ready.id);
            }
        }
        for entry in materials::ALL {
            let scene = scene_for(&format!("material:{}", entry.id), &reg);
            assert_eq!(scene.is_some(), !entry.later, "{}", entry.id);
        }
        assert!(scene_for("nothing", &reg).is_none());
    }
}
