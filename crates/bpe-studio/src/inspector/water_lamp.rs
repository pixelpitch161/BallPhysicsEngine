//! A Water Lamp's notes under its name (Water review fixes R3, F1 and F4): a lamp inside rock says
//! that it lights nothing; the scene's first lamp, in a room that is fully lit (Ambient 1 or more),
//! says that it barely shows and offers a button that dims the room.

use bpe_core::{Address, Registry, Resolved, Scene, SlotId, ThingId, Value};
use bpe_kit::things::water;
use eframe::egui::{self, RichText, Ui};

use super::CARD_MARGIN;
use super::edits::Edit;
use crate::style;

/// What a lamp in rock says.
pub(crate) const IN_ROCK: &str = "This lamp is inside rock and lights nothing.";
/// What the first lamp in a fully lit room says, and its button.
pub(crate) const FULLY_LIT: &str = "The room is fully lit (Ambient 1), so this lamp barely shows.";
pub(crate) const DIM_THE_ROOM: &str = "Dim the room so this lamp shows";
/// The Ambient the button sets.
pub(crate) const DIMMED: f64 = 0.25;

/// The Light card's Ambient.
pub(super) fn ambient() -> Address {
    Address::on(ThingId::ROOT, SlotId::WaterLight, "ambient")
}

/// Whether Lamp `id` is the scene's first lamp that is on, in a room fully lit at `time`.
fn first_in_full_light(scene: &Scene, reg: &Registry, resolved: &Resolved, id: ThingId, time: f64) -> bool {
    let first = scene
        .order
        .iter()
        .find(|t| resolved.things.contains_key(*t) && scene.things.get(*t).is_some_and(|t| t.kind == water::LAMP));
    let lit = match scene.value_at_time(reg, &ambient(), time) {
        Some(Value::Number(a)) => a >= 1.0,
        _ => false,
    };
    first == Some(&id) && lit
}

/// The notes for Water Lamp `id` at `time`, under its name and tags.
pub(super) fn notes(
    ui: &mut Ui,
    (scene, reg, resolved): (&Scene, &Registry, &Resolved),
    id: ThingId,
    time: f64,
    edits: &mut Vec<Edit>,
) {
    let in_rock = water::look::lamp_in_rock(scene, resolved, id, time);
    let full = first_in_full_light(scene, reg, resolved, id, time);
    if !in_rock && !full {
        return;
    }
    let indent = egui::Frame::new().inner_margin(egui::Margin::symmetric(CARD_MARGIN, 4));
    indent.show(ui, |ui| {
        if in_rock {
            ui.label(RichText::new(IN_ROCK).color(style::PROBLEM));
        }
        if full {
            ui.label(RichText::new(FULLY_LIT).color(style::MUTED));
            if ui.button(DIM_THE_ROOM).on_hover_text("Sets the Light card's Ambient to 0.25").clicked() {
                edits.push(Edit::DimTheRoom);
            }
        }
    });
}
