//! A Light Piece's **Material** row (Light mode part 3, plan decision 28): a menu above the Piece's cards listing
//! every material in its family, each with the light engine's picture of it, its name and its facts; picking one sets
//! the Material card on every selected Piece as one undo step.

use bpe_core::Settings;
use bpe_core::{Resolved, SlotId, ThingId};
use bpe_kit::modules::light_table::MaterialCard;
use eframe::egui::{self, RichText, Sense, Ui, vec2};

use super::CARD_MARGIN;
use super::edits::Edit;
use crate::light_mode::materials::{self, ALL, FAMILIES};
use crate::light_mode::thumbs;
use crate::style;

/// The row's label.
pub(crate) const MATERIAL: &str = "Material";
/// A material's picture's side in the list, points.
const PICTURE: f32 = 40.0;

/// Draws the row; a material picked pushes [`Edit::UseMaterial`].
pub(super) fn row(ui: &mut Ui, resolved: &Resolved, id: ThingId, edits: &mut Vec<Edit>) {
    let card = resolved
        .things
        .get(&id)
        .and_then(|t| t.slots.get(&SlotId::Material))
        .map(|c| MaterialCard::from_params(&c.params))
        .unwrap_or_default();
    let now = materials::entry_of(&card);
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(CARD_MARGIN as f32);
        ui.label(RichText::new(MATERIAL).color(style::MUTED));
        let shown = now.map_or("Choose…", |e| e.name);
        let menu = ui.menu_button(shown, |ui| {
            ui.set_min_width(340.0);
            egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                for (f, family) in FAMILIES.iter().enumerate() {
                    ui.label(RichText::new(*family).font(style::semibold(12.0)).color(style::MUTED));
                    for entry in ALL.iter().filter(|e| e.family == f) {
                        if entry_row(ui, entry, &card, now == Some(entry)) {
                            edits.push(Edit::UseMaterial(materials::sets(entry)));
                            ui.close();
                        }
                    }
                    ui.add_space(4.0);
                }
            });
        });
        menu.response.on_hover_text("What this piece is made of: glass, a liquid, a mirror, a screen");
    });
}

/// One material in the menu: its picture, name and facts. Whether it was clicked.
fn entry_row(ui: &mut Ui, entry: &materials::Entry, card: &MaterialCard, picked: bool) -> bool {
    let facts = materials::facts(entry, card);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, PICTURE + 6.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, !entry.later, picked, entry.name));
    let painter = ui.painter_at(rect);
    if picked {
        painter.rect_filled(rect, 3.0, style::SELECTED);
    } else if response.hovered() && !entry.later {
        painter.rect_filled(rect, 3.0, style::HOVER);
    }
    let tile = egui::Rect::from_min_size(rect.min + vec2(3.0, 3.0), vec2(PICTURE, PICTURE));
    match (!entry.later).then(|| thumbs::picture(&format!("material:{}", entry.id))).flatten() {
        Some(texture) => {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            painter.image(texture, tile, uv, style::UNTINTED);
        }
        None => _ = painter.rect_filled(tile, 2.0, style::chooser::LIGHT_TABLE),
    }
    let ink = if entry.later { style::FAINT } else { style::TEXT };
    let text_at = tile.right_top() + vec2(8.0, 2.0);
    painter.text(text_at, egui::Align2::LEFT_TOP, entry.name, style::semibold(13.0), ink);
    let small = egui::TextStyle::Small.resolve(ui.style());
    let facts_colour = if entry.later { style::FAINT } else { style::MUTED };
    painter.text(text_at + vec2(0.0, 18.0), egui::Align2::LEFT_TOP, &facts, small, facts_colour);
    response.on_hover_text(&facts).clicked() && !entry.later
}
