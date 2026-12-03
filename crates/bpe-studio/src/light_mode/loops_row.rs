//! The timeline's Loops cleanly row in a Light scene (part 4, plan decision 31): a green "Loops cleanly", or in the
//! problem colour "Doesn't loop: " and the first thing that is out (the rest on hover), with **Nudge to loop** beside
//! it when changing the moves' speeds would fix it.

use bpe_kit::things::light_table::loops::{self, Loops};
use eframe::egui::{RichText, Ui};

use crate::app::Studio;
use crate::style;

/// What the row says when the video loops.
pub const LOOPS_CLEANLY: &str = "Loops cleanly";
/// What the status line says when Nudge changed nothing.
pub const ALREADY_LOOPS: &str = "Everything already loops: nothing to nudge.";

/// The readout for the scene as it is: worked out again only when the scene changed (and not mid-drag).
pub fn readout(studio: &mut Studio) -> Loops {
    let dragging = studio.water_stage.drag.is_some() || studio.light_stage.handle.is_some();
    match &studio.light_stage.loops {
        Some((revision, loops)) if *revision == studio.revision || dragging => loops.clone(),
        _ => {
            let loops = loops::check(&studio.scene, &studio.kit.registry, &studio.resolved);
            studio.light_stage.loops = Some((studio.revision, loops.clone()));
            loops
        }
    }
}

/// The row, above the timeline's lanes.
pub fn show(ui: &mut Ui, studio: &mut Studio) {
    let loops = readout(studio);
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if loops.clean {
            ui.label(RichText::new(LOOPS_CLEANLY).small().color(style::GOOD));
            return;
        }
        let first = loops.out.first().cloned().unwrap_or_default();
        let words = ui.label(RichText::new(format!("Doesn't loop: {first}")).small().color(style::PROBLEM));
        if loops.out.len() > 1 {
            words.on_hover_text(loops.out.join("\n"));
        }
        if loops.can_nudge {
            let help = "Changes each move's speed a little, to the nearest one that comes back round at the end.";
            if ui.small_button("Nudge to loop").on_hover_text(help).clicked() {
                nudge(studio);
            }
        }
    });
}

/// Nudge to loop, in one undo step, saying what changed.
pub fn nudge(studio: &mut Studio) {
    let said = loops::nudge(&mut studio.scene, &studio.kit.registry);
    studio.status = if said.is_empty() { ALREADY_LOOPS.to_owned() } else { format!("Nudged: {}", said.join("; ")) };
    if !said.is_empty() {
        studio.separate_edit = true;
        studio.light_stage.loops = None;
    }
}
