//! A Water scene's final in the editor's frame (Water mode part 8): the toolbar's Draft | Final
//! switch (and part 6's Whole course | Shot), Make final and the Finals menu; the make followed
//! each frame (and the export after it); the Export window told what the final is; the
//! playhead's speed in slow motion.

use bpe_kit::things::water::make::gb;
use eframe::egui::{self, Button};

use super::final_job::WaterView;
use super::stage::Seen;
use crate::app::Studio;
use crate::style;

/// Why Whole course | Shot is greyed in Grade mode.
pub const GRADES_THE_SHOT: &str = "Grade mode grades the camera's shot, as the video shows it.";

/// What Make final's hover says when the final is made.
pub const ALL_MADE: &str = "The final is made and up to date.";

/// The toolbar's Water final controls.
pub(crate) fn toolbar(ui: &mut egui::Ui, studio: &mut Studio) {
    let view = studio.water_final.view;
    let draft = ui
        .add(style::toggle_button("Draft", view == WaterView::Draft))
        .on_hover_text("Show the water as you edit: the final where it is made and up to date, the draft elsewhere.");
    if draft.clicked() {
        studio.water_final.view = WaterView::Draft;
    }
    let shown = ui.add(style::toggle_button("Final", view == WaterView::Final)).on_hover_text(
        "Show the final on the stage: the water at Final detail as the video shows it, where Make final has \
         made it (the draft shows where it hasn't).",
    );
    if shown.clicked() {
        studio.water_final.view = WaterView::Final;
    }
    ui.separator();
    // What the stage shows (decision 44). Grade mode always grades the shot.
    let grading = studio.mode == crate::grade_mode::EditorMode::Grade;
    let seen = &mut studio.water_stage.seen;
    let parts = [
        (Seen::Course, "Whole course", "Show the whole course to work on (the Effects and the Grade show in Shot)."),
        (Seen::Shot, "Shot", "Show the camera's shot as the video shows it, with the Effects and the Grade."),
    ];
    for (part, name, help) in parts {
        let on = if grading { part == Seen::Shot } else { *seen == part };
        let button = ui.add_enabled(!grading, style::toggle_button(name, on));
        if button.on_hover_text(help).on_disabled_hover_text(GRADES_THE_SHOT).clicked() {
            *seen = part;
        }
    }
    // The whole course zoomed in (part 9d): Fit shows all of it again.
    let zoomed = !grading && *seen == Seen::Course && studio.water_stage.zoom.is_some();
    let fit = ui.add_enabled(zoomed, Button::new("Fit").frame_when_inactive(false));
    if fit
        .on_hover_text("Show the whole course again. The mouse wheel zooms it; drag with the middle button or Space held to move it.")
        .clicked()
    {
        studio.water_stage.zoom = None;
    }
    ui.separator();
    // (While the final makes itself, Make final takes over from it, not held and at full speed.)
    let by_itself = studio.water_final.job.as_ref().is_some_and(|job| job.by_itself && !job.stopping());
    if studio.water_final.job.is_some() {
        let stop = ui
            .add(Button::new("Stop making").frame_when_inactive(false))
            .on_hover_text("Stop making the final. What is made so far is kept, and Make final goes on from there.");
        if stop.clicked() {
            studio.water_final.stop_by_hand();
        }
    }
    if studio.water_final.job.is_none() || by_itself {
        let found = studio.water_final.found.as_ref();
        let can = found.is_some_and(|f| !f.status.complete());
        let hover = found.map_or(String::new(), |f| {
            format!("Work out the whole scene's water at Final detail for the video: {}.", f.making_words())
        });
        let why = if found.is_some() { ALL_MADE } else { "There is no Water scene to make." };
        let make = ui
            .add_enabled(can, Button::new("Make final").frame_when_inactive(false))
            .on_hover_text(hover)
            .on_disabled_hover_text(why);
        if make.clicked() {
            studio.water_final.start_make(Some(ui.ctx()));
        }
    }
    finals_menu(ui, studio);
}

/// The Make the final by itself switch's hover.
pub const BY_ITSELF_HELP: &str = "When the scene rests for a moment, its final is worked out in the background and \
     the stage shows it where it is made. Kept with the editor's settings, not in the scene.";

/// The Room for finals made by themselves hover.
pub const ROOM_HELP: &str = "When finals made by themselves need more room than this, the oldest of them are \
     removed. Finals made with Make final, or exported, are never removed this way.";

/// The Finals menu: the final made by itself and its room, clear this scene's final or every one,
/// show the folder, preview a frame. A Sand scene's toolbar shows it too (Sand S2): the switch, the
/// room and Clear every final act on Water's finals and Sand's alike, Clear this scene's final on the
/// Sand scene's, and there is no frame to preview.
pub(crate) fn finals_menu(ui: &mut egui::Ui, studio: &mut Studio) {
    let response = ui.menu_button("Finals", |ui| {
        let mut on = studio.water_final.by_itself;
        if ui.checkbox(&mut on, "Make the final by itself").on_hover_text(BY_ITSELF_HELP).changed() {
            studio.water_final.by_itself = on;
            studio.save_water_prefs();
        }
        ui.horizontal(|ui| {
            let label = ui.label("Room for finals made by themselves");
            let mut gb = studio.water_final.budget_gb();
            let range = crate::settings::BUDGET_GB_RANGE;
            let drag = ui.add(egui::DragValue::new(&mut gb).range(range).suffix(" GB")).labelled_by(label.id);
            if drag.on_hover_text(ROOM_HELP).changed() {
                studio.water_final.set_budget_gb(gb);
                studio.save_water_prefs();
            }
        });
        ui.separator();
        let sand = studio.sand();
        let making = studio.water_final.job.is_some() || studio.sand_final.job.is_some();
        let own = match sand {
            true => studio.sand_final.found.as_ref().is_some_and(|f| f.status.own),
            false => studio.water_final.found.as_ref().is_some_and(|f| f.status.own && f.status.take.is_some()),
        };
        let clear = ui
            .add_enabled(own && !making, Button::new("Clear this scene's final"))
            .on_hover_text("Remove this scene's final from the disk. Make final makes it again.")
            .on_disabled_hover_text("This scene has no final to clear (or it is being made).");
        if clear.clicked() {
            let cleared = match sand {
                true => studio.sand_final.clear_this(&studio.water_final.finals),
                false => studio.water_final.clear_this(),
            };
            studio.status = match cleared {
                Ok(()) => "Cleared this scene's final.".into(),
                Err(e) => format!("Couldn't clear the final: {e:#}"),
            };
            ui.close();
        }
        let size = studio.water_final.size();
        let all = ui
            .add_enabled(size > 0 && !making, Button::new(format!("Clear every final ({})", gb(size))))
            .on_hover_text("Remove every scene's final from the disk, to free the room they take.");
        if all.clicked() {
            studio.status = match studio.water_final.clear_all() {
                Ok(freed) => {
                    studio.sand_final.cleared_all();
                    format!("Cleared every final, freeing {}.", gb(freed))
                }
                Err(e) => format!("Couldn't clear the finals: {e:#}"),
            };
            ui.close();
        }
        let folder = ui.button("Show the finals folder").on_hover_text(
            "Open the folder the finals are kept in. Finals not used for 30 days are removed when Ball Studio starts.",
        );
        if folder.clicked() {
            let dir = studio.water_final.finals.dir().to_path_buf();
            let _ = std::fs::create_dir_all(&dir);
            crate::export_window::open_file(&dir);
            ui.close();
        }
        if sand {
            return;
        }
        let made = studio.water_final.found.as_ref().is_some_and(|f| f.status.take.is_some() && f.status.made > 0);
        let preview = ui
            .add_enabled(made, Button::new("Preview final frame"))
            .on_hover_text("Draw the final's frame at the playhead at the export's size.")
            .on_disabled_hover_text("Nothing of the final is made yet.");
        if preview.clicked() {
            studio.panels.export.test_frame = Some((studio.panels.export.scale, None));
            ui.close();
        }
    });
    response.response.on_hover_text("This scene's final and the finals folder");
}

impl Studio {
    /// Finds the scene's final as it is, follows a make (exporting after it when asked) and
    /// tells the Export window what the final is. Every frame.
    pub(crate) fn follow_water_final(&mut self, ctx: &egui::Context) {
        let settings = self.settings();
        self.keep_exported_finals();
        let wf = &mut self.water_final;
        wf.look_as_it_makes();
        if wf.find(self.revision, &self.scene, &self.resolved, self.water_draft.setup.as_deref()) {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let export = &mut self.panels.export;
        if std::mem::take(&mut export.make_and_export) {
            wf.export_after = true;
            wf.start_make(Some(ctx));
        }
        if std::mem::take(&mut export.stop_making) {
            wf.stop_make();
        }
        match wf.follow() {
            // (Make final was asked for while the final made itself: it starts now.)
            Some(_) if std::mem::take(&mut wf.then_make) => wf.start_make(Some(ctx)),
            Some(true) => {
                // (Found again now, so the export reads it whole.)
                wf.stale = true;
                wf.find(self.revision, &self.scene, &self.resolved, self.water_draft.setup.as_deref());
                let complete = wf.found.as_ref().is_some_and(|f| f.status.complete());
                self.status =
                    if complete { "The final is made." } else { "The final of the scene as it was is made." }.into();
                match (std::mem::take(&mut wf.export_after), complete) {
                    (true, true) => export.export_final = true,
                    (true, false) => export.water_make_failed(
                        "the scene changed while it was being made. Press Make final and export again",
                    ),
                    _ => {}
                }
            }
            Some(false) => {
                let after = std::mem::take(&mut wf.export_after);
                match &wf.problem {
                    Some(why) if after => export.water_make_failed(why),
                    Some(_) => {}
                    None if wf.ended_quietly => {}
                    None => self.status = "Stopped making the final. What was made is kept.".into(),
                }
            }
            None => {}
        }
        self.make_final_by_itself(ctx);
        self.pick_water_detail();
        let (wf, export) = (&mut self.water_final, &mut self.panels.export);
        export.water = wf.found.as_ref().filter(|_| self.scene.sim == bpe_core::SimKind::Water).map(|found| {
            crate::export_window::WaterExport {
                finals: wf.finals.dir().to_path_buf(),
                complete: found.status.complete(),
                words: wf.words().map(|w| w.0).unwrap_or_default(),
                making_words: found.making_words(),
                making: wf
                    .job
                    .as_ref()
                    .filter(|_| wf.export_after)
                    .map(|job| (job.progress().share(), job.seconds_left())),
                water_seconds: found.length,
                video_seconds: found.video_seconds,
                frames: found.video_frames(settings.fps),
                longer: found.make.speeds.longer_words(),
            }
        });
        self.panels.final_frame.finals = Some(wf.finals.dir().to_path_buf());
    }

    /// The final made by itself (Water fixes R1), each frame: what it goes by.
    fn make_final_by_itself(&mut self, ctx: &egui::Context) {
        let pointer = ctx.input(|i| i.pointer.any_down());
        let draft_busy = self.water_draft.job.as_ref().is_some_and(|job| job.busy());
        let working = super::final_job::Working {
            allowed: self.water() && !self.in_video_mode() && !self.panels.export.busy(),
            busy: self.playing || pointer || self.runs_due.is_some() || draft_busy,
            pointer,
        };
        let wf = &mut self.water_final;
        let running = wf.job.as_ref().is_some_and(|job| job.by_itself);
        let print = if running { wf.print_at(self.revision, &self.scene, &self.resolved) } else { None };
        wf.by_itself_frame(self.revision, print, working, std::time::Instant::now(), Some(ctx));
        if wf.job.is_none()
            && wf.by_itself
            && working.allowed
            && !wf.found.as_ref().is_some_and(|f| f.status.complete())
        {
            // (Looks again once the quiet is over.)
            ctx.request_repaint_after(super::final_job::QUIET);
        }
    }

    /// An export starting keeps the finals it uses for good (the budget for finals made by
    /// themselves never removes them): the scene's, or in Video mode each kept Water scene's.
    fn keep_exported_finals(&mut self) {
        let exporting = self.panels.export.busy();
        let started = exporting && !self.water_final.exporting;
        self.water_final.exporting = exporting;
        if !started {
            return;
        }
        let finals = &self.water_final.finals;
        if self.in_video_mode() {
            for print in self.video.finals.complete_takes() {
                finals.keep(print);
            }
        } else if let Some(found) = self.water_final.found.as_ref().filter(|f| f.status.complete() && f.status.own) {
            finals.keep(found.make.print());
        }
    }

    /// Where a Water scene's playhead is `dt` seconds after `time`: on at the Speed, or, while the
    /// Final shows a scene with Un-mix, on the video's clock, so it goes back over the stretch and
    /// forwards again (the draft plays forwards only: going back in it plays again from a copy).
    pub(crate) fn water_next(&mut self, time: f64, dt: f64) -> f64 {
        let wf = &mut self.water_final;
        // (Only where the final is made through To: else the stage shows the draft, which would play every
        // frame of the stretch again from a copy.)
        let made_to = |found: &super::final_job::Found| {
            found.make.speeds.unmix().is_some_and(|(_, to)| found.status.good_at((to * 60.0).ceil() as u32))
        };
        let speeds = match &wf.found {
            Some(found) if wf.view == WaterView::Final && made_to(found) => &found.make.speeds,
            _ => {
                wf.clock = None;
                return time + dt * self.water_speed(time);
            }
        };
        let clock = match wf.clock {
            Some((clock, at)) if at == time => clock,
            _ => speeds.video_time(time),
        };
        let next = speeds.water_time(clock + dt);
        wf.clock = Some((clock + dt, next));
        next
    }

    /// The Speed the water plays at, at water time `time` (1 in a Balls scene).
    pub(crate) fn water_speed(&self, time: f64) -> f64 {
        match &self.water_final.found {
            Some(found) if self.water() => f64::from(found.make.speeds.speed_at(time)),
            _ => 1.0,
        }
    }
}
