//! A Water Pour's flow presets under its name (Water review fixes R5): Drip, Tap, Hose, Waterfall
//! and Flood, each setting Width, Speed and Rate on every selected Tap as an undo step of its own.
//! Shown for a Tap only (Rate is a Tap's alone); the preset the pour has now shows picked.

use bpe_core::{Address, Registry, Scene, SlotId, ThingId, Value};
use bpe_kit::modules::water::{PourKind, PourPreset};
use eframe::egui::{RichText, Ui};

use super::CARD_MARGIN;
use super::edits::Edit;
use crate::style;

/// The row's label.
pub(crate) const FLOW: &str = "Flow";

/// Pour `id`'s setting `key` at `time`, as a number.
fn number(scene: &Scene, reg: &Registry, id: ThingId, key: &str, time: f64) -> Option<f32> {
    match scene.value_at_time(reg, &Address::on(id, SlotId::Main, key), time)? {
        Value::Number(n) => Some(n as f32),
        _ => None,
    }
}

/// Whether Pour `id` is a Tap.
pub(super) fn is_tap(scene: &Scene, reg: &Registry, id: ThingId, time: f64) -> bool {
    let kind = scene.value_at_time(reg, &Address::on(id, SlotId::Main, "kind"), time);
    matches!(kind, Some(Value::Choice(c)) if <PourKind as bpe_core::Choice>::from_name(&c) == Some(PourKind::Tap))
}

/// The row for Pour `id` at `time`, under its name and tags.
pub(super) fn presets(ui: &mut Ui, (scene, reg): (&Scene, &Registry), id: ThingId, time: f64, edits: &mut Vec<Edit>) {
    if !is_tap(scene, reg, id, time) {
        return;
    }
    let now = match (number(scene, reg, id, "width", time), number(scene, reg, id, "speed", time)) {
        (Some(w), Some(s)) => number(scene, reg, id, "rate", time).and_then(|r| PourPreset::of(w, s, r)),
        _ => None,
    };
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.add_space(CARD_MARGIN as f32);
        ui.label(RichText::new(FLOW).color(style::MUTED));
        for preset in PourPreset::ALL {
            let (w, s, r) = preset.numbers();
            let hint = format!("{}: Width {w} px, Speed {s} px/s, Rate {r}", preset.words());
            let button = ui.add(style::toggle_button(preset.title(), now == Some(preset)));
            if button.on_hover_text(hint).clicked() {
                edits.push(Edit::PourPreset(preset));
            }
        }
    });
}
