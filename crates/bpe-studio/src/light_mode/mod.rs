//! A Light scene's editor (Light mode part 2, `docs/superpowers/plans/light-mode/part2-light-scenes.md`): the stage in
//! place of the ball preview, laid out as Water's, where lights, glass, mirrors, screens and smoke are placed on the
//! table and the light engine's picture shows live under them (`job`, `picture`); and the sentences for what a Light
//! scene hasn't got yet.

pub mod arrange;
pub mod job;
pub mod loops_row;
pub mod materials;
pub mod pen;
pub mod picture;
pub mod probe;
pub mod rig_tool;
pub mod stage;
pub mod thumbs;
pub mod tools;

#[cfg(test)]
mod rig_tests;
#[cfg(test)]
mod stage_tests;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bpe_kit::things::light_table::LightSetup;
use bpe_kit::things::light_table::palette::{self, Ready, Shelf};

pub use stage::stage;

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
    /// The ready piece picked on each placing tool's strip (its first until one is picked).
    picked: HashMap<Shelf, &'static str>,
    /// Select's switches: the light probe and the aim guide (both on until switched off).
    pub probe_off: bool,
    pub aim_off: bool,
    /// The Pen tool's shape being drawn and its options.
    pub pen: pen::Pen,
    /// A handle being dragged on the stage.
    pub(crate) handle: Option<tools::HandleDrag>,
    /// The light probe's card.
    pub(crate) probe: probe::ProbeState,
    /// The Loops cleanly readout and the scene revision it was worked out for.
    pub(crate) loops: Option<(u64, bpe_kit::things::light_table::loops::Loops)>,
    /// Show where things go: faint copies of the moving things a quarter second apart (Select's switch, part 4).
    pub ghosts: bool,
    /// The Rig tool's chip and its counts (part 4).
    pub rig: rig_tool::RigTool,
    /// Whether the pointer was over the table last frame: Space held there pans with a drag
    /// (`app/shortcuts.rs`, as over Water's course).
    pub(crate) over_table: bool,
}

impl LightStage {
    /// The stage for a scene just opened: helpers show again; the chips picked stay.
    pub fn for_new_scene(&mut self) {
        self.preview = false;
        self.over_table = false;
        self.handle = None;
        self.pen.drop_shape();
        self.probe = probe::ProbeState::default();
        self.loops = None;
        self.rig.drop_drag();
    }

    /// The ready piece picked on `shelf`'s strip.
    pub fn picked(&self, shelf: Shelf) -> Ready {
        let on_shelf = palette::shelf(shelf);
        self.picked
            .get(&shelf)
            .and_then(|id| on_shelf.iter().find(|r| r.id == *id))
            .or_else(|| on_shelf.iter().find(|r| r.later.is_none()))
            .cloned()
            .expect("every shelf has a piece")
    }

    /// Picks the ready piece `id` on its shelf's strip (one that comes later can't be picked).
    pub fn pick(&mut self, id: &str) {
        if let Some(ready) = palette::find(id)
            && ready.later.is_none()
        {
            self.picked.insert(ready.shelf, ready.id);
        }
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
    /// The small pictures asked of this thread (`thumbs`).
    pub(crate) thumbs_asked: HashSet<String>,
}

impl LightRun {
    /// Takes `setup` in: a new print is a new setup (and the stage draws small until it rests); new notes, overlays
    /// (Outline and Tint, drawn on top) or moment replace it without restarting the light; otherwise the one held
    /// stays. `None` stops the light and lets its picture go.
    pub fn set(&mut self, setup: Option<LightSetup>, render: Option<&egui_wgpu::RenderState>) {
        match setup {
            Some(setup) => {
                let new = self.setup.as_ref().is_none_or(|old| {
                    old.print != setup.print
                        || old.notes != setup.notes
                        || old.overlays != setup.overlays
                        || old.poses != setup.poses
                        || old.time != setup.time
                });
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

    /// Follows the scene: the light's setup made again from it for the frame at the playhead (`None` unless a Light
    /// scene), its moving things posed across the Camera's shutter (part 4). Runs on every change, even during a drag
    /// (the stage draws the light small while it moves), and on every frame the playhead moves.
    pub(crate) fn follow_light_setup(&mut self) {
        let setup = LightSetup::of_frame(&self.scene, &self.resolved, self.time as f32, 1.0 / self.light_fps());
        self.light_run.set(setup, self.panels.inspector.render.as_ref());
    }

    /// The scene's frame rate (frames a second).
    fn light_fps(&self) -> f32 {
        let root = self.resolved.things.get(&bpe_core::ThingId::ROOT);
        root.and_then(|r| r.params.get("fps"))
            .and_then(bpe_kit::things::light_table::motion::num)
            .map_or(60.0, |f| f as f32)
            .max(1.0)
    }

    /// The number of the frame at the playhead: it picks the light's paths, so a paused frame's grain is its own. With
    /// Loop on it counts round the Length's frames, so the last frame leads into the first (part 4, decision 27).
    pub(crate) fn light_frame(&self) -> u64 {
        let fps = f64::from(self.light_fps());
        let frame = (self.time.max(0.0) * fps).round() as u64;
        let root = self.resolved.things.get(&bpe_core::ThingId::ROOT);
        let get = |k: &str| root.and_then(|r| r.params.get(k)).cloned();
        let loops = matches!(get("loops"), Some(bpe_core::Value::Bool(true)));
        let length = get("duration").as_ref().and_then(bpe_kit::things::light_table::motion::num).unwrap_or(10.0);
        let frames = (length * fps).round().max(1.0) as u64;
        if loops { frame % frames } else { frame }
    }
}
