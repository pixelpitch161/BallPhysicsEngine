//! A Light thing's Moves card (Light mode part 4, plan decision 30): under its Pose (Shift, Turn, Size, shown by the
//! card's own grid) the list of its moves, the top one applied last, with **+ Add move**, drag to reorder and the row
//! menus, then the picked move's settings. A move that follows a thing picks it from the Light things on the table,
//! the ones that would make a loop greyed. A Rig's card has **Re-space**.

use bpe_core::{LayerId, LayerSection, Target, ThingId, Value, layered_key};
use bpe_kit::modules::light_table::moves::THING_KEY;
use bpe_kit::things::light_table::rig_tools::{self, riders};
use bpe_kit::things::light_table::{RIG, on_table};
use eframe::egui::{self, RichText, Ui};

use super::{LookCx, layer_list, list_header, picked_settings};
use crate::inspector::{Edit, Inspector};
use crate::style;

/// What the list says before there are moves.
pub const NO_MOVES: &str = "None yet: it stays where it is. Add a move to spin it, swing it or send it round.";
/// The thing picker's word for no thing.
pub const NO_THING: &str = "None: the point below";
/// Why a thing can't be picked.
pub const MAKES_A_LOOP: &str = "That would make a loop";

/// The picked move of the card: the one the user picked, or the top one.
fn picked(inspector: &Inspector, cx: &LookCx, card: &bpe_core::Slot) -> Option<LayerId> {
    let chosen = inspector.selected_layer.get(&cx.key()).copied().filter(|l| card.layer(*l).is_some());
    chosen.or_else(|| layer_list::top_level(card).last().map(|l| l.id))
}

/// The list of moves and the picked one's settings.
pub fn show(ui: &mut Ui, inspector: &mut Inspector, cx: &LookCx, edits: &mut Vec<Edit>) {
    let Some(card) = cx.card() else { return };
    if cx.scene.things.get(&cx.id).is_some_and(|t| t.kind == RIG) {
        let n = riders(cx.scene, cx.id).len();
        let help = "Lays the things riding on this Rig evenly round it, at their average distance.";
        let button = ui.add_enabled(n >= 2, egui::Button::new("Re-space"));
        if button.on_hover_text(help).on_disabled_hover_text("Needs two or more things riding on it").clicked() {
            edits.push(Edit::Respace);
        }
    }
    ui.add_space(4.0);
    list_header(ui, cx, card, "Moves", "+ Add move", LayerSection::Force, edits);
    let Some(chosen) = picked(inspector, cx, card) else {
        ui.label(RichText::new(NO_MOVES).small().color(style::FAINT));
        return;
    };
    let tops: Vec<&bpe_core::Layer> = layer_list::top_level(card).collect();
    let mut rows = Vec::new();
    for layer in tops.iter().rev() {
        rows.push((layer.id, layer_list::piece(ui, inspector, cx, card, layer, chosen, edits)));
    }
    layer_list::section_drop_target(ui, cx, card, &rows, LayerSection::Force, edits);
    picked_settings(ui, inspector, cx, card, chosen, false, edits);
}

/// A move's thing picker row (its "to" setting), in place of the general one: the Light things on the table but
/// itself, those that would make a loop greyed. True when shown (so the grid leaves the setting out).
pub fn thing_row(ui: &mut Ui, cx: &LookCx, layer: LayerId, edits: &mut Vec<Edit>) -> bool {
    let key = layered_key(layer, THING_KEY);
    let Some(Value::Target(now)) = cx.scene.value_at_time(cx.reg(), &cx.at(layer, THING_KEY), cx.time) else {
        return false;
    };
    let name_of = |id: ThingId| cx.scene.things.get(&id).map_or("(gone)".to_owned(), |t| t.name.clone());
    let words = match now {
        Target::Thing(id) => name_of(id),
        _ => NO_THING.to_owned(),
    };
    ui.horizontal(|ui| {
        let label = ui.label(RichText::new("Thing").color(style::MUTED));
        ui.add_space((cx.label_width - label.rect.width()).max(0.0));
        ui.menu_button(words, |ui| {
            ui.set_min_width(180.0);
            if ui.selectable_label(!matches!(now, Target::Thing(_)), NO_THING).clicked() {
                edits.push(Edit::SetSlot(cx.slot, key.clone(), Value::Target(Target::Anything)));
                ui.close();
            }
            for &id in &cx.scene.order {
                let Some(thing) = cx.scene.things.get(&id).filter(|t| on_table(&t.kind) && id != cx.id) else {
                    continue;
                };
                let refused = rig_tools::cannot_follow(cx.scene, cx.id, id).is_some();
                let item = ui.add_enabled(!refused, egui::Button::selectable(now == Target::Thing(id), &thing.name));
                if item.on_disabled_hover_text(MAKES_A_LOOP).clicked() {
                    edits.push(Edit::SetSlot(cx.slot, key.clone(), Value::Target(Target::Thing(id))));
                    ui.close();
                }
            }
        })
        .response
        .labelled_by(label.id);
    });
    true
}
