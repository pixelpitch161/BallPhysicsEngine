//! A Sand scene's editor (Sand S2, `docs/superpowers/plans/sand-mode/s2-editor.md`): the stage in place
//! of the ball preview, where the course is carved and spouts and fills are placed, and the sand plays
//! at draft size on the window's card; and the sentences for what a Sand scene hasn't got yet.

pub mod stage;

pub use stage::stage;

use crate::app::Studio;

/// What Grade mode says to a Sand scene.
pub(crate) const NO_SAND_GRADE: &str = "Sand scenes can't be graded yet. That comes in a later update.";
/// What a video says to a Sand scene.
pub(crate) const NO_SAND_VIDEO: &str = "Sand scenes can't go in a video yet. That comes in a later update.";
/// What the status line says when a new Sand scene starts.
pub(crate) const NEW_SAND_SCENE: &str =
    "Started a new Sand scene. Press Play to see the sand pour, or pick Spout or Fill to add more.";
/// What a picture, song or font dropped on a Sand scene is told.
pub(crate) const NO_SAND_DROPS: &str = "Sand scenes don't use pictures, songs or fonts yet.";

/// What the Sand stage keeps between frames. The editor's own: none of it is saved in the scene.
#[derive(Default)]
pub struct SandStage {
    /// Whether the pointer was over the course last frame: Space held there pans with a drag
    /// (`app/shortcuts.rs`, as over Water's course).
    pub(crate) over_course: bool,
}

impl SandStage {
    /// The stage for a scene just opened: what was being dragged goes.
    pub fn for_new_scene(&mut self) {
        self.over_course = false;
    }
}

impl Studio {
    /// Whether the open scene is a Sand scene.
    pub fn sand(&self) -> bool {
        self.scene.sim == bpe_core::SimKind::Sand
    }
}
