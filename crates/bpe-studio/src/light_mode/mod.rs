//! A Light scene's editor (Light mode part 2, `docs/superpowers/plans/light-mode/part2-light-scenes.md`): the stage in
//! place of the ball preview, laid out as Water's, where lights, glass, mirrors, screens and smoke are placed on the
//! table and the light engine's picture shows live under them (`job`, `picture`); and the sentences for what a Light
//! scene hasn't got yet.

pub mod job;
pub mod picture;
pub mod stage;
pub mod tools;

#[cfg(test)]
mod stage_tests;

use std::sync::Arc;
use std::time::{Duration, Instant};

use bpe_kit::things::light_table::LightSetup;

pub use stage::stage;
pub use tools::{GlassChip, LightChip, ScreenChip};

use crate::app::Studio;

/// What Grade mode says to a Light scene.
pub(crate) const NO_LIGHT_GRADE: &str = "Light scenes can't be graded yet. That comes in a later update.";
/// What a video says to a Light scene.
pub(crate) const NO_LIGHT_VIDEO: &str = "Light scenes can't go in a video yet. That comes in a later update.";
/// What the status line says when a new Light scene starts.
pub(crate) const NEW_LIGHT_SCENE: &str =
    "Started a new Light scene. Pick Light, Glass or Mirror to add more, or drag a piece to watch the light move.";
/// What a picture, song or font dropped on a Light scene is told.
pub(crate) const NO_LIGHT_DROPS: &str = "Light scenes don't use pictures, songs or fonts yet.";
/// What the timeline says in a Light scene (keyframes come with part 4).
pub(crate) const NO_LIGHT_KEYS: &str = "A Light scene has no keyframes yet. They come in a later update.";
/// What the stage says when the light's thread stopped.
pub(crate) const LIGHT_STOPPED: &str =
    "The light stopped: the graphics card had a problem. Save your work and open Ball Studio again.";

/// How long after the last change the stage counts as still (plan decision 9).
pub const REST: Duration = Duration::from_millis(150);

/// What the Light stage keeps between frames. The editor's own: none of it is saved in the scene.
#[derive(Default)]
pub struct LightStage {
    /// Hides every helper (outlines, markers, names), so the stage shows the light as the video will.
    pub preview: bool,
    /// The chip picked on each tool's strip.
    pub light: LightChip,
    pub glass: GlassChip,
    pub screen: ScreenChip,
    /// Whether the pointer was over the table last frame: Space held there pans with a drag
    /// (`app/shortcuts.rs`, as over Water's course).
    pub(crate) over_table: bool,
}

impl LightStage {
    /// The stage for a scene just opened: helpers show again; the chips picked stay.
    pub fn for_new_scene(&mut self) {
        self.preview = false;
        self.over_table = false;
    }
}

/// A Light scene's light as the editor holds it: the newest setup, the thread drawing it on the window's card (started
/// by the stage once the card is there) and its picture.
#[derive(Default)]
pub struct LightRun {
    /// What the light draws. `None` in any other kind of scene.
    pub setup: Option<Arc<LightSetup>>,
    pub job: Option<job::LightJob>,
    pub picture: picture::LightPicture,
    /// When the setup's print last changed.
    pub changed_at: Option<Instant>,
}

impl LightRun {
    /// Takes `setup` in: a new print is a new setup (and the stage draws small until it rests); the same print keeps
    /// the one held. `None` stops the light and lets its picture go.
    pub fn set(&mut self, setup: Option<LightSetup>, render: Option<&egui_wgpu::RenderState>) {
        match setup {
            Some(setup) => {
                let new = self.setup.as_ref().is_none_or(|old| old.print != setup.print || old.notes != setup.notes);
                if new {
                    if self.setup.as_ref().is_none_or(|old| old.print != setup.print) {
                        self.changed_at = Some(Instant::now());
                    }
                    self.setup = Some(Arc::new(setup));
                }
            }
            None => {
                self.picture.free(render);
                *self = LightRun::default();
            }
        }
    }

    /// Starts the thread on the window's card when there is a setup and no thread yet.
    pub fn start_on(&mut self, render: &egui_wgpu::RenderState) {
        if self.job.is_none() && self.setup.is_some() {
            self.job = Some(job::LightJob::start(&render.device, &render.queue));
        }
    }

    /// Whether the stage is moving (plan decision 9): the pointer drags on it, or the setup changed less than [`REST`]
    /// ago.
    pub fn moving(&self, dragging: bool) -> bool {
        dragging || self.changed_at.is_some_and(|t| t.elapsed() < REST)
    }
}

impl Studio {
    /// Whether the open scene is a Light scene.
    pub fn light(&self) -> bool {
        self.scene.sim == bpe_core::SimKind::Light
    }

    /// Follows the scene: the light's setup made again from it (`None` unless a Light scene). Runs on every change, even
    /// during a drag: the stage draws the light small while it moves.
    pub(crate) fn follow_light_setup(&mut self) {
        let setup = LightSetup::of(&self.scene, &self.resolved);
        self.light_run.set(setup, self.panels.inspector.render.as_ref());
    }
}
