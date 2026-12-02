//! The Sand stage (Sand S2): the course and its sand, fitted to the stage.

use eframe::egui::{self, Ui};

use crate::app::Studio;
use crate::style;

/// Shows the Sand stage in the middle of the window.
pub fn stage(ui: &mut Ui, studio: &mut Studio) {
    let rect = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(rect, egui::Sense::hover());
    studio.sand_stage.over_course = response.hovered();
    ui.painter().rect_filled(rect, 0.0, style::STAGE);
}
