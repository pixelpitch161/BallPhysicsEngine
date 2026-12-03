//! An Army scene's editor (Army mode part B): the stage in place of the ball preview, where squads
//! are placed, moved and watched fighting, and the sentences for what an Army scene hasn't got yet.
//! The battle is `bpe-army`'s, worked out on its own thread ([`run`]); the stage draws it through
//! its own renderer ([`picture`]), whole or zoomed in ([`field_view`]), and paints the placing aids
//! over it ([`placing`]).

pub mod field_view;
pub mod picture;
pub mod placing;
pub mod run;
pub mod stage;
pub mod status;

#[cfg(test)]
mod tests;

use bpe_army::{Kind, STEPS_PER_SECOND, Side};

use crate::app::Studio;

pub use stage::stage;

/// What Grade mode says to an Army scene.
pub(crate) const NO_ARMY_GRADE: &str = "Army scenes can't be graded yet. That comes in a later update.";
/// What a video says to an Army scene.
pub(crate) const NO_ARMY_VIDEO: &str = "Army scenes can't go in a video yet. That comes in a later update.";
/// What the status line says when a new Army scene starts.
pub(crate) const NEW_ARMY_SCENE: &str =
    "Started a new Army scene. Pick a side and a piece, then click the field for one fighter or drag for a squad.";
/// What the timeline says in an Army scene.
pub(crate) const NO_ARMY_KEYS: &str =
    "An Army scene has no keyframes. Drag the playhead to see the battle at any moment.";
/// What a picture, song or font dropped on an Army scene is told.
pub(crate) const NO_ARMY_DROPS: &str = "Army scenes don't use pictures, songs or fonts yet.";

/// How many steps the playhead may run ahead of the battle the thread has shown: past it the
/// playhead waits, so a big battle plays slower instead of holding the window up.
pub(crate) const LEAD: u32 = 6;

/// What the Army stage keeps between frames: the side and piece a click places, Show what squads are
/// doing, the drag under way, the zoom and the picture. The editor's own: none of it is saved in the
/// scene.
pub struct ArmyStage {
    pub side: Side,
    pub piece: Kind,
    pub show_doing: bool,
    pub(crate) drag: Option<placing::Drag>,
    pub(crate) picture: Option<picture::ArmyPicture>,
    /// Where the field was drawn last frame.
    pub view: Option<field_view::FieldView>,
    /// The stage zoomed in (the mouse wheel); `None` shows the whole field.
    pub zoom: Option<field_view::Zoom>,
    /// Whether the pointer was over the field last frame: Space held there pans with a drag, and
    /// plays or pauses on its release only if it didn't (`app/shortcuts.rs`, as over Water's course).
    pub(crate) over_field: bool,
    /// The strip's height last frame (it grows to more rows when the stage is narrow).
    strip_h: f32,
}

impl Default for ArmyStage {
    fn default() -> Self {
        Self {
            side: Side::Blue,
            piece: Kind::Spearmen,
            show_doing: false,
            drag: None,
            picture: None,
            view: None,
            zoom: None,
            over_field: false,
            strip_h: 0.0,
        }
    }
}

impl ArmyStage {
    /// The stage for a scene just opened: the side, the piece and the switch stay as they were (they
    /// are the editor's), the drag, the zoom and the picture go.
    pub fn for_new_scene(&mut self, render: Option<&egui_wgpu::RenderState>) {
        self.drag = None;
        self.zoom = None;
        self.over_field = false;
        if let Some(picture) = self.picture.take() {
            picture.free(render);
        }
    }
}

/// The battle step at `time` seconds.
pub(crate) fn step_at(time: f64) -> u32 {
    (time.max(0.0) * STEPS_PER_SECOND as f64).round() as u32
}

/// Where the playhead goes from `time` after `dt` seconds of play: no further than the video's
/// `duration`, nor than [`LEAD`] steps past `reached` (the last step the thread has shown), and
/// never back.
pub(crate) fn next_time(time: f64, dt: f64, reached: u32, duration: f64) -> f64 {
    let most = f64::from(reached.saturating_add(LEAD)) / f64::from(STEPS_PER_SECOND);
    (time + dt).min(duration).min(most).max(time)
}

impl Studio {
    /// Whether the open scene is an Army scene.
    pub fn army(&self) -> bool {
        self.scene.sim == bpe_core::SimKind::Army
    }

    /// Whether the open scene is a Balls scene.
    pub fn balls(&self) -> bool {
        self.scene.sim == bpe_core::SimKind::Balls
    }

    /// Whether an Army scene's stage is in Setup: the playhead at the start and not playing. Squads
    /// are placed and moved on the field only then.
    pub fn army_setup(&self) -> bool {
        self.time <= 0.0 && !self.playing
    }

    /// Where the playhead goes next while an Army scene plays ([`next_time`]), and asks the thread
    /// for the battle there: the very step the playhead lands on, never one past it (asked for an
    /// earlier step, the thread would start the battle again).
    pub(crate) fn army_next(&mut self, time: f64, dt: f64) -> f64 {
        if self.army_run.setup.is_none() {
            return time + dt;
        }
        let reached = self.army_run.reached().unwrap_or(0);
        let next = next_time(time, dt, reached, self.duration());
        self.army_run.battle_at(step_at(next));
        next
    }

    /// Keeps an Army, Sand or Light scene out of Grade mode (the D key, or such a scene opened while
    /// grading).
    pub(crate) fn keep_out_of_grade(&mut self) {
        if self.mode != crate::grade_mode::EditorMode::Grade {
            return;
        }
        let why = if self.army() {
            NO_ARMY_GRADE
        } else if self.sand() {
            crate::sand_mode::NO_SAND_GRADE
        } else if self.light() {
            crate::light_mode::NO_LIGHT_GRADE
        } else {
            return;
        };
        self.mode = crate::grade_mode::EditorMode::Build;
        self.status = why.into();
    }

    /// Follows the scene's setup: when it changed, the battle starts over from it and, unless the
    /// stage was in Setup, goes back there. Called on every change of the scene.
    pub(crate) fn follow_army_setup(&mut self) {
        let found = bpe_kit::things::army::setup_of(&self.scene, &self.resolved);
        if !self.army_run.changes(found.as_ref().map(|(s, _)| s)) {
            // (The same setup with its squads in other things: a squad pasted over another.)
            if let Some((_, ids)) = found {
                self.army_run.ids = ids;
            }
            return;
        }
        let army = found.is_some();
        self.army_run.set(found);
        if army && !self.army_setup() {
            self.set_playing(false);
            self.time = 0.0;
        }
    }
}
