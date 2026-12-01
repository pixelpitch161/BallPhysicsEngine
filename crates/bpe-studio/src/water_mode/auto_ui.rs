//! Auto draft detail in the editor (Water fixes R1): when it picks (`auto`), and the draft started
//! over at the cell it picked. It never moves while the scene plays.

use bpe_kit::modules::water::layout_for;
use bpe_kit::things::water::draft::water_world;

use super::draft::WaterRun;
use crate::app::Studio;
use crate::settings::WaterPrefs;

impl Studio {
    /// The window's graphics card's name (what the draft's frames cost is kept for it).
    pub(crate) fn water_card(&self) -> String {
        self.panels.inspector.render.as_ref().map(|r| r.adapter.get_info().name).unwrap_or_default()
    }

    /// Auto's first pick for the scene once the final's drops are estimated (again when the
    /// scene's Final detail changes), and a draft too big for the card one cell coarser. Every
    /// frame; the first pick waits while the scene plays.
    pub(crate) fn pick_water_detail(&mut self) {
        let Some(final_detail) = WaterRun::auto_of(&self.scene, &self.resolved) else { return };
        let auto = &mut self.water_draft.auto;
        auto.final_is(final_detail);
        let moved = if auto.step.is_none() {
            let Some(found) = self.water_final.found.as_ref().filter(|_| !self.playing) else { return };
            let size = water_world(&self.scene, &self.resolved).course_size();
            let limits = self.panels.inspector.render.as_ref().map(|r| r.device.limits());
            let fits =
                |cell: f32| limits.as_ref().is_none_or(|l| bpe_water::too_big(l, &layout_for(size, cell)).is_none());
            auto.first_pick(final_detail, found.drops_about, fits)
        } else if self.water_draft.too_big() {
            let card = self.water_card();
            self.water_draft.auto.after_frames(final_detail, None, 0, true, &card)
        } else {
            false
        };
        if moved {
            self.retune_water_draft();
        }
    }

    /// Auto's move after the frames the draft played: when a play stops, and before a physics
    /// edit starts the draft over while paused. Learns what the card's frames cost. Whether the
    /// cell changed (the draft isn't started over here).
    pub(crate) fn water_frames_played(&mut self) -> bool {
        let Some(final_detail) = WaterRun::auto_of(&self.scene, &self.resolved) else { return false };
        let drops = self.water_final.found.as_ref().map_or(0, |f| f.drops_about);
        let (pace, too_big, card) = (self.water_draft.pace(), self.water_draft.too_big(), self.water_card());
        let known = self.water_draft.auto.cost.clone();
        let moved = self.water_draft.auto.after_frames(final_detail, pace, drops, too_big, &card);
        if self.water_draft.auto.cost != known {
            self.save_water_prefs();
        }
        moved
    }

    /// Starts the draft over at the cell Auto picks now, when that plays other water.
    pub(crate) fn retune_water_draft(&mut self) {
        let water = self.water_draft.setup_of(&self.scene, &self.resolved);
        if self.water_draft.changes(water.as_ref()) {
            self.water_draft.set(water, self.panels.inspector.render.as_ref());
        }
    }

    /// The editor's Water choices as they are now.
    pub(crate) fn water_prefs(&self) -> WaterPrefs {
        WaterPrefs {
            by_itself: self.water_final.by_itself,
            budget_gb: self.water_final.budget_gb(),
            cost: self.water_draft.auto.cost.clone(),
        }
    }

    /// Takes the saved Water choices (at the start); what the card's frames cost only when it is
    /// this window's card, `card`.
    pub(crate) fn use_water_prefs(&mut self, prefs: WaterPrefs, card: &str) {
        self.water_final.by_itself = prefs.by_itself;
        self.water_final.set_budget_gb(prefs.budget_gb);
        self.water_draft.auto.cost = prefs.cost.filter(|c| c.card == card);
    }

    /// Keeps the editor's Water choices with its settings (never in tests).
    pub(crate) fn save_water_prefs(&self) {
        if self.persist_settings {
            self.water_prefs().save();
        }
    }
}
