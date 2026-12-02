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

    /// Whether the scene's course at `cell` pixels a cell fits the window's card (no card: it
    /// fits).
    fn water_fits(&self) -> impl Fn(f32) -> bool + use<> {
        let size = water_world(&self.scene, &self.resolved).course_size();
        let limits = self.panels.inspector.render.as_ref().map(|r| r.device.limits());
        move |cell: f32| limits.as_ref().is_none_or(|l| bpe_water::too_big(l, &layout_for(size, cell)).is_none())
    }

    /// Every frame: Auto's first pick for the scene once the final's drops are estimated (again
    /// when the scene's Final detail changes), a pick again (coarser only) when the drops grow well
    /// past what it was picked for, both only while paused; and a draft too big for the card one
    /// cell coarser at once.
    pub(crate) fn pick_water_detail(&mut self) {
        let Some(final_detail) = WaterRun::auto_of(&self.scene, &self.resolved) else { return };
        self.water_draft.auto.final_is(final_detail);
        let revision = self.revision;
        let drops = self.water_final.found.as_ref().filter(|f| f.is_for(revision)).map(|f| f.drops_about);
        let moved = if self.water_draft.too_big() {
            let (card, fits) = (self.water_card(), self.water_fits());
            self.water_draft.auto.after_frames(final_detail, None, drops.unwrap_or(0), true, &card, fits)
        } else if let Some(drops) = drops.filter(|_| !self.playing) {
            let fits = self.water_fits();
            match self.water_draft.auto.step {
                None => self.water_draft.auto.first_pick(final_detail, drops, fits),
                Some(_) => self.water_draft.auto.drops_grew(final_detail, drops, fits),
            }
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
        let (known, fits) = (self.water_draft.auto.cost.clone(), self.water_fits());
        let moved = self.water_draft.auto.after_frames(final_detail, pace, drops, too_big, &card, fits);
        if self.water_draft.auto.cost != known {
            self.save_water_prefs();
        }
        moved
    }

    /// Starts the draft over at the cell Auto picks now, when that plays other water (while a drag
    /// holds the runs, once it rests, as an edit's restart does).
    pub(crate) fn retune_water_draft(&mut self) {
        let water = self.water_draft.setup_of(&self.scene, &self.resolved);
        if !self.water_draft.changes(water.as_ref()) {
            return;
        }
        if self.hold_runs {
            self.runs_due = Some(std::time::Instant::now());
        } else {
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
