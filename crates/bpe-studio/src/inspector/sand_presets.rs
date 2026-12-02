//! A Sand's knobs and its Start from row (Sand S2, Task 11; the plan's decisions 20 and 21): the
//! Grains and Feel cards' sliders read as the Sand Feel sketch's knobs (Grain size on a log rail,
//! words at each rail's ends and what the value means between them), and a row of the seven
//! presets above the Sand's cards, each setting all six knobs on every selected Sand as one undo
//! step; the preset the Sand is now shows picked. Aedan's saved feels follow the presets.

use bpe_core::{Address, Registry, Scene, SlotId, ThingId, Value};
use bpe_kit::modules::sand::{FeelCard, GrainsCard, PRESETS, preset_cards, preset_of, size_name};
use bpe_sand::{SandKind, SketchFeel};
use eframe::egui::{RichText, Ui};

use super::CARD_MARGIN;
use super::edits::Edit;
use crate::style;
use crate::widgets::Knob;

/// The row's label.
pub(crate) const START_FROM: &str = "Start from";

/// Feels Aedan saved in the Sand Feel page, by name (none yet): listed after the presets.
pub const SAVED_FEELS: &[(&str, SketchFeel)] = &[];

/// The knob of a Sand's setting `key` on its Grains or Feel card at `value`; `get` reads the card's
/// other settings (Size mix's readout needs the Grain size).
pub(super) fn knob(slot: SlotId, key: &str, value: &Value, get: &dyn Fn(&str) -> Value) -> Option<Knob> {
    let Value::Number(n) = value else { return None };
    let n = *n as f32;
    let knob = |ends, readout: String| Some(Knob { log: false, ends: Some(ends), readout: Some(readout) });
    match (slot, key) {
        (SlotId::Grains, "size") => Some(Knob {
            log: true,
            ends: Some(("fine", "rocks")),
            readout: Some(format!("{}, {n:.1} px", size_name(n))),
        }),
        (SlotId::Grains, "mix") => {
            let size = match get("size") {
                Value::Number(s) => s as f32,
                _ => GrainsCard::default().size,
            };
            let kind = SandKind { size, mix: n, ..SandKind::default() };
            knob(("even", "mixed"), format!("{:.1} to {:.1} px", kind.smallest(), kind.largest()))
        }
        (SlotId::Grains, "corners") => knob(("round", "jagged"), corners_words(n).to_owned()),
        (SlotId::SandFeel, "grip") => knob(("slippery", "grippy"), format!("friction {n:.2}")),
        (SlotId::SandFeel, "rolling") => knob(("rolls", "holds"), format!("rolling resistance {n:.2}")),
        (SlotId::SandFeel, "bounce") => knob(("dead", "bouncy"), format!("restitution {n:.2}")),
        _ => None,
    }
}

/// What Corners at `c` look like.
fn corners_words(c: f32) -> &'static str {
    match c {
        c if c < 0.1 => "round",
        c if c < 0.45 => "rounded",
        c if c < 0.8 => "angular",
        _ => "jagged",
    }
}

/// Sand `id`'s Grains and Feel cards at `time`.
fn cards(scene: &Scene, reg: &Registry, id: ThingId, time: f64) -> (GrainsCard, FeelCard) {
    let n = |slot, key: &str, fallback: f32| match scene.value_at_time(reg, &Address::on(id, slot, key), time) {
        Some(Value::Number(v)) => v as f32,
        _ => fallback,
    };
    let (g, f) = (GrainsCard::default(), FeelCard::default());
    (
        GrainsCard {
            size: n(SlotId::Grains, "size", g.size),
            mix: n(SlotId::Grains, "mix", g.mix),
            corners: n(SlotId::Grains, "corners", g.corners),
        },
        FeelCard {
            grip: n(SlotId::SandFeel, "grip", f.grip),
            rolling: n(SlotId::SandFeel, "rolling", f.rolling),
            bounce: n(SlotId::SandFeel, "bounce", f.bounce),
        },
    )
}

/// The Start from row above Sand `id`'s cards at `time`: a preset (or saved feel) pressed pushes
/// [`Edit::SandPreset`].
pub(super) fn start_from(
    ui: &mut Ui,
    (scene, reg): (&Scene, &Registry),
    id: ThingId,
    time: f64,
    edits: &mut Vec<Edit>,
) {
    let (grains, feel) = cards(scene, reg, id, time);
    let now = preset_of(&grains, &feel);
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.add_space(CARD_MARGIN as f32);
        ui.label(RichText::new(START_FROM).color(style::MUTED));
        for (preset, title) in PRESETS {
            let (g, f) = preset_cards(preset);
            let hint = format!(
                "{title}: Grain size {} px, Size mix {:.1}, Corners {:.2}, Grip {:.2}, Rolling {:.2}, Bounce {:.2}",
                g.size, g.mix, g.corners, f.grip, f.rolling, f.bounce
            );
            let button = ui.add(style::toggle_button(title, now == Some(preset)));
            if button.on_hover_text(hint).clicked() {
                edits.push(Edit::SandPreset(SandKind::preset(preset)));
            }
        }
        for (name, saved) in SAVED_FEELS {
            if ui.button(*name).on_hover_text("A feel saved in the Sand Feel page").clicked() {
                edits.push(Edit::SandPreset(SandKind::from_sketch(saved)));
            }
        }
    });
}

/// The six knobs of `kind`, as the Sand's cards' settings.
pub(super) fn knobs_of(kind: &SandKind) -> [(SlotId, &'static str, f32); 6] {
    [
        (SlotId::Grains, "size", kind.size),
        (SlotId::Grains, "mix", kind.mix),
        (SlotId::Grains, "corners", kind.corners),
        (SlotId::SandFeel, "grip", kind.grip),
        (SlotId::SandFeel, "rolling", kind.rolling),
        (SlotId::SandFeel, "bounce", kind.bounce),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_read_as_words() {
        assert_eq!([0.0, 0.35, 0.7, 0.92].map(corners_words), ["round", "rounded", "angular", "jagged"]);
    }
}
