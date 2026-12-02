//! A Sand scene's editor (Sand S2, `docs/superpowers/plans/sand-mode/s2-editor.md`): the stage in place
//! of the ball preview, where the course is carved and spouts and fills are placed, and the sand plays
//! at draft size on the window's card; and the sentences for what a Sand scene hasn't got yet.

pub mod auto;
pub mod draft;
pub mod final_job;
pub mod final_ui;
pub mod picture;
pub mod stage;
pub mod tools;

#[cfg(test)]
mod stage_tests;
#[cfg(test)]
mod tests;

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
    /// The area being drawn with the Fill tool (world points, the press first).
    pub(crate) area: Option<Vec<glam::Vec2>>,
}

impl SandStage {
    /// The stage for a scene just opened: what was being dragged goes.
    pub fn for_new_scene(&mut self) {
        *self = SandStage::default();
    }
}

impl Studio {
    /// Whether the open scene is a Sand scene.
    pub fn sand(&self) -> bool {
        self.scene.sim == bpe_core::SimKind::Sand
    }

    /// The course the stage's course tools snap to and pick on: the Water draft's in a Water scene,
    /// the Sand draft's course in a Sand scene.
    pub fn course_setup(&self) -> Option<&bpe_kit::things::water::draft::WaterSetup> {
        match self.scene.sim {
            bpe_core::SimKind::Sand => self.sand_run.setup.as_ref().map(|s| s.course.as_ref()),
            _ => self.water_draft.setup.as_deref(),
        }
    }
}

impl Studio {
    /// Auto draft grains' move after the frames the draft played (when a play stops, and before a
    /// physics edit starts the draft over while paused). Whether the factor in use changed (the
    /// draft isn't started over here).
    pub(crate) fn sand_frames_played(&mut self) -> bool {
        if !self.sand() || !self.sand_run.factor.is_some_and(|f| f.auto) {
            return false;
        }
        let (pace, cap) = (self.sand_run.pace(), self.sand_run.cap());
        self.sand_run.auto.after_play(pace, cap)
    }

    /// Starts the draft over at the factor Auto picks now, when that plays other sand (while a drag
    /// holds the runs, once it rests).
    pub(crate) fn retune_sand_draft(&mut self) {
        let sand = self.sand_run.setup_of(&self.scene, &self.resolved, !self.hold_runs);
        if !self.sand_run.changes(sand.as_ref().map(|(s, _)| s)) {
            self.sand_run.renew(sand);
        } else if self.hold_runs {
            self.runs_due = Some(std::time::Instant::now());
        } else {
            self.sand_run.set(sand, self.panels.inspector.render.as_ref());
        }
    }

    /// Where the playhead goes next while a Sand scene plays: at real time where the scene's final is
    /// made (the stage shows it there), else it waits for the draft ([`draft::next_time`]); either way
    /// it asks the draft for the sand there.
    pub(crate) fn sand_next(&mut self, time: f64, dt: f64) -> f64 {
        let Some(job) = &self.sand_run.job else { return time + dt };
        // (As the stage: the final shows only while the draft's body is the scene as it is.)
        let current = self.sand_run.setup.as_ref().is_some_and(|setup| setup.print == job.plays());
        let next = if current && self.sand_final.made_at(draft::frame_of(time + dt)) {
            time + dt
        } else {
            draft::next_time(time, dt, job.reached().unwrap_or(0), self.duration())
        };
        job.follow(draft::frame_of(next));
        next
    }

    /// What the draft's grains are, in words ("draft, grains 3 times bigger, Auto"; `None` unless a
    /// Sand scene).
    pub fn sand_draft_words(&self) -> Option<String> {
        self.sand_run.setup.as_ref().and(self.sand_run.factor).map(|f| f.words())
    }

    /// The status line's sand readout: the grains in the course and awake, the draft's grains, and
    /// how fast the draft plays when it can't keep up.
    pub(crate) fn sand_readout(&self) -> Option<String> {
        let job = self.sand_run.job.as_ref()?;
        if job.failed() {
            return Some("· Sand draft stopped".to_owned());
        }
        Some(readout(job.report(), &self.sand_draft_words()?, self.sand_run.pace()))
    }
}

/// "· Sand: 41,200 grains, 9,800 awake (draft, grains 3 times bigger, Auto)", and when its slowest
/// second took longer than real time, " · the draft plays at 0.6 times real time".
pub fn readout(report: bpe_sand::Report, words: &str, pace: Option<crate::water_mode::pace::DraftPace>) -> String {
    let (grains, awake) = (crate::app::grouped(report.alive as usize), crate::app::grouped(report.awake as usize));
    let mut text = format!("· Sand: {grains} grains, {awake} awake ({words})");
    if let Some(p) = pace.filter(|p| p.worst_ms > crate::water_mode::pace::FRAME_MS) {
        let speed = crate::water_mode::pace::FRAME_MS / p.worst_ms;
        text += &format!(" · the draft plays at {speed:.1} times real time");
    }
    text
}
