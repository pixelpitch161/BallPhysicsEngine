//! A Sand scene's final in the editor's frame (Sand S2, Task 10): the toolbar's Make final, Stop
//! making and the Finals menu (Water's, whose switch, room and Clear act on both), and the final
//! found, followed and made by itself each frame.

use eframe::egui::{self, Button};

use super::final_job::SandFinal;
use crate::app::Studio;
use crate::water_mode::final_job::{QUIET, Working};
use crate::water_mode::final_ui::{ALL_MADE, finals_menu};

/// What Make final's hover says when a Sand scene has no sand to make.
pub const NO_SAND_TO_MAKE: &str = "There is no sand to make: add a Sand and a Spout or a Fill.";

/// The toolbar's Sand final controls.
pub(crate) fn toolbar(ui: &mut egui::Ui, studio: &mut Studio) {
    // (While the final makes itself, Make final takes over from it, not held and at full speed.)
    let job = studio.sand_final.job.as_ref();
    let by_itself = job.is_some_and(|job| job.by_itself && !job.stopping());
    if job.is_some() {
        let stop = ui
            .add(Button::new("Stop making").frame_when_inactive(false))
            .on_hover_text("Stop making the final. What is made so far is kept, and Make final goes on from there.");
        if stop.clicked() {
            studio.sand_final.stop_by_hand();
        }
    }
    if studio.sand_final.job.is_none() || by_itself {
        let found = studio.sand_final.found.as_ref();
        let can = found.is_some_and(|f| !f.status.complete());
        let hover = found.map_or(String::new(), |f| {
            format!("Work out the whole scene's sand at its true size for the video: {}.", f.making_words())
        });
        let why = if found.is_some() { ALL_MADE } else { NO_SAND_TO_MAKE };
        let make = ui
            .add_enabled(can, Button::new("Make final").frame_when_inactive(false))
            .on_hover_text(hover)
            .on_disabled_hover_text(why);
        if make.clicked() {
            let finals = studio.water_final.finals.clone();
            studio.sand_final.start_make(&finals, Some(ui.ctx()));
        }
    }
    finals_menu(ui, studio);
}

impl Studio {
    /// Finds a Sand scene's final as it is, follows a make and makes the final by itself when the
    /// scene rests. Every frame.
    pub(crate) fn follow_sand_final(&mut self, ctx: &egui::Context) {
        let finals = &self.water_final.finals;
        let sf = &mut self.sand_final;
        sf.look_as_it_makes();
        if sf.find(self.revision, &self.scene, &self.resolved, finals) {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        match sf.follow() {
            // (Make final was asked for while the final made itself: it starts now.)
            Some(_) if std::mem::take(&mut sf.then_make) => sf.start_make(finals, Some(ctx)),
            Some(true) => {
                sf.stale = true;
                sf.find(self.revision, &self.scene, &self.resolved, finals);
                let complete = sf.found.as_ref().is_some_and(|f| f.status.complete());
                self.status =
                    if complete { "The final is made." } else { "The final of the scene as it was is made." }.into();
            }
            Some(false) => match &sf.problem {
                Some(_) => {}
                None if sf.ended_quietly => {}
                None => self.status = "Stopped making the final. What was made is kept.".into(),
            },
            None => {}
        }
        self.sand_final_by_itself(ctx);
    }

    /// The Sand final made by itself, each frame: what it goes by (as a Water scene's).
    fn sand_final_by_itself(&mut self, ctx: &egui::Context) {
        let pointer = ctx.input(|i| i.pointer.any_down());
        let draft_busy = self.sand_run.job.as_ref().is_some_and(|job| job.busy());
        let working = Working {
            allowed: self.sand() && !self.in_video_mode() && !self.panels.export.busy(),
            busy: self.playing || pointer || self.runs_due.is_some() || draft_busy,
            pointer,
        };
        let sf: &mut SandFinal = &mut self.sand_final;
        let running = sf.job.as_ref().is_some_and(|job| job.by_itself);
        let print = if running { sf.print_at(self.revision, &self.scene, &self.resolved) } else { None };
        sf.by_itself_frame(self.revision, print, working, std::time::Instant::now(), &self.water_final, Some(ctx));
        if sf.job.is_none()
            && self.water_final.by_itself
            && working.allowed
            && !sf.found.as_ref().is_some_and(|f| f.status.complete())
        {
            // (Looks again once the quiet is over.)
            ctx.request_repaint_after(QUIET);
        }
    }
}
