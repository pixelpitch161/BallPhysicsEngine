//! The Sand stage (Sand S2): the course and its sand, fitted to the stage. The draft plays to the
//! playhead and is drawn over the course (Task 8); the tools come with Task 9.

use bpe_kit::modules::water::SCREEN;
use bpe_kit::things::sand::IN_ROCK;
use eframe::egui::{self, Rect, Ui, vec2};

use super::draft::frame_of;
use crate::app::Studio;
use crate::style;
use crate::water_mode::course_view::CourseView;
use crate::water_mode::stage::pill;

/// Frames the draft may be behind the playhead before the stage says it is working the sand out.
const BEHIND: u32 = 15;

/// Shows the Sand stage in the middle of the window.
pub fn stage(ui: &mut Ui, studio: &mut Studio) {
    let rect = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(rect, egui::Sense::hover());
    studio.sand_stage.over_course = response.hovered();
    ui.painter().rect_filled(rect, 0.0, style::STAGE);
    let view = CourseView::fit(rect, SCREEN);
    sand(ui, studio, &view, rect);
}

/// Plays the draft to the playhead and draws its sand over the course. Whether a picture is shown.
fn sand(ui: &Ui, studio: &mut Studio, view: &CourseView, room: Rect) -> bool {
    let Some(render) = studio.panels.inspector.render.clone() else { return false };
    studio.sand_run.start_on(&render);
    let (Some(job), Some(setup)) = (&studio.sand_run.job, &studio.sand_run.setup) else { return false };
    let target = frame_of(studio.time);
    job.follow(target);
    // (Until the new body comes, the old one keeps the look its kinds were numbered for.)
    let restarting = setup.print != job.plays();
    let look = match (restarting, studio.sand_run.picture.last_look()) {
        (true, Some(last)) => last.clone(),
        _ => setup.look.clone(),
    };
    let painter = ui.painter_at(room);
    let shown = studio.sand_run.picture.show(&painter, &render, job, &look, view);
    if job.busy() || studio.playing {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    }
    if let Some(reached) = job.reached()
        && (reached + BEHIND < target || restarting)
    {
        let behind = match restarting {
            true => "Starting the sand over…".to_owned(),
            false => format!("Working out the sand… {:.1} s", f64::from(reached) / 60.0),
        };
        pill(ui, &painter, view.seen_rect().center_top() + vec2(0.0, 14.0), behind);
    }
    // What the stage says about the thing selected: a Spout in the rock, a Sand that isn't used.
    let note = studio.selection.primary.and_then(|id| match job.in_rock(id) {
        true => Some(IN_ROCK),
        false => setup.note_for(id),
    });
    if let Some(note) = note {
        pill(ui, &painter, view.seen_rect().center_bottom() - vec2(0.0, 14.0), note.to_owned());
    }
    shown
}
