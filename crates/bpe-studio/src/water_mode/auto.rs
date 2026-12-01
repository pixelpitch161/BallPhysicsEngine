//! Auto draft detail (Water fixes R1): the editor plays a Water scene's draft at the finest cell
//! this card plays live for it, from 12, 8, 6, 4 and 3 px up to the scene's Final detail itself
//! (`bpe_kit::modules::water::auto_ladder`), where the draft's water is the final's.
//!
//! It picks before a play, never during one: first from the drops the scene makes and what the
//! card's frames have cost before ([`CardCost`]), then from how long the draft's frames took
//! ([`DraftPace`]): one rung coarser when the slowest second took longer than a frame, one finer
//! when it took under half (unless that finer rung was found too slow with about as many drops).

use bpe_kit::modules::water::{FinalDetail, auto_ladder};

use super::pace::{DraftPace, FRAME_MS};

/// The cell Auto starts a scene at before it knows this card.
pub const FIRST_CELL: f32 = 8.0;

/// A rung found too slow is tried again only once the drops fall under this share of what they
/// were then.
pub const TRY_AGAIN: f64 = 0.8;

/// The drops grown past this share of what the rung was picked for: Auto predicts again (paused,
/// coarser only), so pours added to an empty course never first play at a rung far too fine.
pub const GREW: f64 = 1.25;

/// The steps a frame takes at `cell` pixels a cell, about: 16 at 8 px (part 2b's measure), more
/// as the cells shrink, at most 32.
pub fn steps_at(cell: f32) -> f32 {
    (128.0 / cell.max(0.5)).min(32.0)
}

/// Where Auto goes after a play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Coarser,
    Finer,
    Stay,
}

/// What the slowest second's `worst_ms` a frame says: one rung coarser past a frame, one finer
/// under half a frame, unless the finer rung was found too slow with `finer_too_slow_at` drops and
/// the scene still makes about as many (`drops`).
pub fn move_after(worst_ms: f32, finer_too_slow_at: Option<u32>, drops: u32) -> Move {
    if worst_ms > FRAME_MS {
        return Move::Coarser;
    }
    let again = finer_too_slow_at.is_none_or(|at| f64::from(drops) < f64::from(at) * TRY_AGAIN);
    if worst_ms < FRAME_MS / 2.0 && again { Move::Finer } else { Move::Stay }
}

/// What a frame of the draft costs on a card: milliseconds a frame for a million drop-steps.
#[derive(Clone, Debug, PartialEq)]
pub struct CardCost {
    pub card: String,
    pub ms_per_mega: f32,
}

impl CardCost {
    /// What `pace` says the card `card` costs (`None` with no drops or steps to go by).
    pub fn of(card: &str, pace: &DraftPace) -> Option<CardCost> {
        let mega = f64::from(pace.drops) * f64::from(pace.steps) / 1e6;
        let ms_per_mega = (f64::from(pace.worst_ms) / mega) as f32;
        (mega > 0.0 && ms_per_mega.is_finite() && ms_per_mega > 0.0)
            .then(|| CardCost { card: card.to_owned(), ms_per_mega })
    }

    /// The milliseconds a frame at `cell` for a scene of about `drops` drops at its Final cell
    /// `final_cell`. (A drop-step costs less the more drops there are, so finer cells come out
    /// slower than they are: Auto errs coarse, and the frames move it finer.)
    pub fn predict(&self, drops: u32, final_cell: f32, cell: f32) -> f32 {
        let drops = f64::from(drops) * f64::from(final_cell / cell).powi(2);
        (f64::from(self.ms_per_mega) * drops * f64::from(steps_at(cell)) / 1e6) as f32
    }
}

/// Auto's pick for the scene in the editor, and what it knows of this card.
#[derive(Clone, Debug, Default)]
pub struct AutoDetail {
    /// The rung in use on the scene's ladder (`None`: not picked yet; [`FIRST_CELL`] meanwhile).
    pub step: Option<usize>,
    /// The Final detail the rung and the too-slow marks are for.
    final_detail: Option<FinalDetail>,
    /// Each rung found too slow, with the drops the scene made then (0: too big for the card,
    /// never tried again for the scene).
    too_slow: Vec<Option<u32>>,
    /// The drops the rung in use was picked for.
    picked_at: Option<u32>,
    /// What this card's frames cost (kept with the editor's settings).
    pub cost: Option<CardCost>,
}

impl AutoDetail {
    /// The cell in use for a scene at `final_detail`.
    pub fn cell(&self, final_detail: FinalDetail) -> f32 {
        let ladder = auto_ladder(final_detail);
        match self.step {
            Some(step) => ladder[step.min(ladder.len() - 1)],
            None => FIRST_CELL,
        }
    }

    /// Starts again for another scene (what it knows of the card stays).
    pub fn forget_scene(&mut self) {
        self.step = None;
        self.final_detail = None;
        self.too_slow.clear();
        self.picked_at = None;
    }

    /// Starts again (a first pick to come) when the scene's Final detail is no longer the one the
    /// pick was made for: its ladder changed.
    pub fn final_is(&mut self, final_detail: FinalDetail) {
        if self.final_detail.is_some_and(|f| f != final_detail) {
            self.forget_scene();
        }
    }

    /// The ladder for `final_detail`; a new Final detail forgets the too-slow marks.
    fn ladder(&mut self, final_detail: FinalDetail) -> Vec<f32> {
        let ladder = auto_ladder(final_detail);
        if self.final_detail != Some(final_detail) {
            self.final_detail = Some(final_detail);
            self.too_slow.clear();
            self.step = self.step.map(|s| s.min(ladder.len() - 1));
        }
        self.too_slow.resize(ladder.len(), None);
        ladder
    }

    /// The first pick for a scene at `final_detail` that makes about `drops` drops at its Final
    /// cell: with what the card costs, the finest rung predicted under half a frame, else
    /// [`FIRST_CELL`]; never a rung `fits` refuses (too big for the card). Whether the cell changed.
    pub fn first_pick(&mut self, final_detail: FinalDetail, drops: u32, fits: impl Fn(f32) -> bool) -> bool {
        if self.step.is_some() {
            return false;
        }
        let before = self.cell(final_detail);
        let ladder = self.ladder(final_detail);
        let first = ladder.iter().position(|c| *c == FIRST_CELL).unwrap_or(0);
        let pick = self.predicted(&ladder, drops, &fits).unwrap_or(first);
        let pick = (0..=pick).rev().find(|k| fits(ladder[*k])).unwrap_or(0);
        self.step = Some(pick);
        self.picked_at = Some(drops);
        ladder[pick] != before
    }

    /// The finest rung of `ladder` predicted at most half a frame for `drops` drops and that
    /// `fits` lets through (`None` without a card cost).
    fn predicted(&self, ladder: &[f32], drops: u32, fits: impl Fn(f32) -> bool) -> Option<usize> {
        let cost = self.cost.as_ref()?;
        let last = *ladder.last()?;
        let quick = |c: f32| cost.predict(drops, last, c) <= FRAME_MS / 2.0 && fits(c);
        Some(ladder.iter().rposition(|c| quick(*c)).unwrap_or(0))
    }

    /// The scene's drops grown well past what the rung was picked for (pours added while paused):
    /// predicted again from the card's cost, and one coarser taken at once where it says so (never
    /// finer: the frames say that). Whether the cell changed.
    pub fn drops_grew(&mut self, final_detail: FinalDetail, drops: u32, fits: impl Fn(f32) -> bool) -> bool {
        let (Some(step), Some(at)) = (self.step, self.picked_at) else { return false };
        if f64::from(drops) <= f64::from(at) * GREW || self.final_detail != Some(final_detail) {
            return false;
        }
        self.picked_at = Some(drops);
        let ladder = self.ladder(final_detail);
        match self.predicted(&ladder, drops, fits) {
            Some(pick) if pick < step => {
                self.step = Some(pick);
                true
            }
            _ => false,
        }
    }

    /// After frames at the rung in use (a play stopped, or a physics edit starts the draft over),
    /// from their `pace` (`None` or another cell's: no move) with the scene making about `drops`
    /// drops at its Final cell; never finer to a rung `fits` refuses. A draft `too_big` for the card
    /// at its rung goes one coarser at once, and that rung isn't tried again for the scene. Learns
    /// what the card `card` costs. Whether the cell changed.
    pub fn after_frames(
        &mut self,
        final_detail: FinalDetail,
        pace: Option<DraftPace>,
        drops: u32,
        too_big: bool,
        card: &str,
        fits: impl Fn(f32) -> bool,
    ) -> bool {
        let Some(step) = self.step else { return false };
        let ladder = self.ladder(final_detail);
        let step = step.min(ladder.len() - 1);
        if too_big {
            if step > 0 {
                self.too_slow[step] = Some(0);
                self.step = Some(step - 1);
                self.picked_at = Some(drops);
                return true;
            }
            return false;
        }
        let Some(pace) = pace.filter(|p| p.seconds > 0 && p.cell == ladder[step]) else { return false };
        if let Some(cost) = CardCost::of(card, &pace) {
            self.cost = Some(cost);
        }
        let finer_too_slow = self.too_slow.get(step + 1).copied().flatten();
        let moved = match move_after(pace.worst_ms, finer_too_slow, drops) {
            Move::Coarser if step > 0 => {
                self.too_slow[step] = Some(drops);
                Some(step - 1)
            }
            Move::Finer if step + 1 < ladder.len() && fits(ladder[step + 1]) => Some(step + 1),
            _ => None,
        };
        if let Some(to) = moved {
            self.step = Some(to);
            self.picked_at = Some(drops);
        }
        moved.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pace(cell: f32, worst_ms: f32) -> DraftPace {
        DraftPace::timed_at(cell, 2, worst_ms, 50_000, 16.0)
    }

    #[test]
    fn moves_follow_the_slowest_second() {
        assert_eq!(move_after(17.0, None, 10), Move::Coarser);
        assert_eq!(move_after(12.0, None, 10), Move::Stay);
        assert_eq!(move_after(8.0, None, 10), Move::Finer);
        assert_eq!(move_after(8.0, Some(1000), 900), Move::Stay, "too slow at 1000, and 900 is about as many");
        assert_eq!(move_after(8.0, Some(1000), 700), Move::Finer);
    }

    #[test]
    fn the_first_pick_and_the_ladder() {
        let mut auto = AutoDetail::default();
        assert_eq!(auto.cell(FinalDetail::Normal), FIRST_CELL);
        assert!(!auto.first_pick(FinalDetail::Normal, 40_000, |_| true), "no cost: 8 px, as it was");
        assert_eq!((auto.step, auto.cell(FinalDetail::Normal)), (Some(1), 8.0));
        let cost = CardCost { card: "card".into(), ms_per_mega: 3.0 };
        let mut auto = AutoDetail { cost: Some(cost.clone()), ..AutoDetail::default() };
        // (3 ms a million drop-steps x 40k drops x 32 steps at 2 px: 3.84 ms, under half a frame.)
        assert!(auto.first_pick(FinalDetail::Normal, 40_000, |_| true));
        assert_eq!(auto.cell(FinalDetail::Normal), 2.0);
        let mut big = AutoDetail { cost: Some(cost.clone()), ..AutoDetail::default() };
        big.first_pick(FinalDetail::Normal, 1_000_000, |_| true);
        let cell = big.cell(FinalDetail::Normal);
        assert!(cost.predict(1_000_000, 2.0, cell) <= FRAME_MS / 2.0, "{cell} px is quick enough");
        let finer = auto_ladder(FinalDetail::Normal)[big.step.unwrap() + 1];
        assert!(cost.predict(1_000_000, 2.0, finer) > FRAME_MS / 2.0, "and {finer} px isn't");
        let mut small_card = AutoDetail { cost: Some(cost), ..AutoDetail::default() };
        small_card.first_pick(FinalDetail::Normal, 40_000, |c| c >= 6.0);
        assert_eq!(small_card.cell(FinalDetail::Normal), 6.0, "never a cell too big for the card");
        // (Final detail changed to Coarse: the last rung is its 3 px.)
        auto.step = Some(5);
        assert_eq!(auto.cell(FinalDetail::Coarse), 3.0);
        assert_eq!(auto.cell(FinalDetail::Fine), 1.5);
    }

    #[test]
    fn no_whole_second_means_no_move() {
        let mut auto = AutoDetail { step: Some(2), ..AutoDetail::default() };
        assert!(!auto.after_frames(FinalDetail::Normal, None, 10, false, "card", |_| true));
        let short = DraftPace::timed_at(6.0, 0, 40.0, 50_000, 16.0);
        assert!(!auto.after_frames(FinalDetail::Normal, Some(short), 10, false, "card", |_| true));
        assert!(
            !auto.after_frames(FinalDetail::Normal, Some(pace(8.0, 40.0)), 10, false, "card", |_| true),
            "another cell's"
        );
        assert_eq!(auto.step, Some(2));
        let mut unpicked = AutoDetail::default();
        assert!(!unpicked.after_frames(FinalDetail::Normal, Some(pace(8.0, 2.0)), 10, false, "card", |_| true));
        assert_eq!(unpicked.step, None);
    }

    /// Review Focus 1: a move finer never lands on a rung too big for the card, and a rung found too
    /// big isn't tried again however the drops fall.
    #[test]
    fn finer_never_goes_past_what_the_card_holds() {
        let normal = FinalDetail::Normal;
        let mut auto = AutoDetail { step: Some(4), ..AutoDetail::default() };
        assert!(!auto.after_frames(normal, Some(pace(3.0, 2.0)), 10, false, "card", |c| c >= 3.0));
        assert_eq!(auto.cell(normal), 3.0, "2 px is too big for this card");
        let mut big = AutoDetail { step: Some(5), ..AutoDetail::default() };
        assert!(big.after_frames(normal, None, 50_000, true, "card", |_| true));
        assert!(!big.after_frames(normal, Some(pace(3.0, 2.0)), 10, false, "card", |_| true), "never again");
        assert_eq!(big.cell(normal), 3.0);
    }

    /// Pours added to an empty course while paused: Auto predicts again, coarser only.
    #[test]
    fn drops_grown_while_paused_pick_again_coarser() {
        let normal = FinalDetail::Normal;
        let cost = CardCost { card: "card".into(), ms_per_mega: 3.0 };
        let mut auto = AutoDetail { cost: Some(cost.clone()), ..AutoDetail::default() };
        auto.first_pick(normal, 0, |_| true);
        assert_eq!(auto.cell(normal), 2.0, "an empty course plays at the Final cell");
        assert!(!auto.drops_grew(normal, 0, |_| true));
        assert!(auto.drops_grew(normal, 1_000_000, |_| true));
        let cell = auto.cell(normal);
        assert!(cell > 2.0 && cost.predict(1_000_000, 2.0, cell) <= FRAME_MS / 2.0, "{cell} px");
        assert!(!auto.drops_grew(normal, 1_100_000, |_| true), "not grown a quarter since");
        let before = auto.step;
        assert!(!auto.drops_grew(normal, 100, |_| true), "fewer drops never go finer");
        assert_eq!(auto.step, before);
        let mut unknown = AutoDetail::default();
        unknown.first_pick(normal, 0, |_| true);
        assert!(!unknown.drops_grew(normal, 1_000_000, |_| true), "no card cost: the frames decide");
    }

    #[test]
    fn too_big_steps_coarser_at_once() {
        let mut auto = AutoDetail { step: Some(5), ..AutoDetail::default() };
        assert!(auto.after_frames(FinalDetail::Normal, None, 10, true, "card", |_| true));
        assert_eq!(auto.cell(FinalDetail::Normal), 3.0);
        let mut coarsest = AutoDetail { step: Some(0), ..AutoDetail::default() };
        assert!(!coarsest.after_frames(FinalDetail::Normal, None, 10, true, "card", |_| true));
    }

    #[test]
    fn a_rung_found_too_slow_is_not_tried_again() {
        let normal = FinalDetail::Normal;
        let mut auto = AutoDetail { step: Some(2), ..AutoDetail::default() };
        assert!(auto.after_frames(normal, Some(pace(6.0, 5.0)), 100_000, false, "card", |_| true));
        assert_eq!(auto.cell(normal), 4.0);
        assert!(auto.after_frames(normal, Some(pace(4.0, 20.0)), 100_000, false, "card", |_| true));
        assert_eq!(auto.cell(normal), 6.0, "too slow: back to 6 px");
        assert!(
            !auto.after_frames(normal, Some(pace(6.0, 5.0)), 100_000, false, "card", |_| true),
            "4 px was too slow"
        );
        assert!(
            !auto.after_frames(normal, Some(pace(6.0, 5.0)), 85_000, false, "card", |_| true),
            "with about as many"
        );
        assert!(
            auto.after_frames(normal, Some(pace(6.0, 5.0)), 70_000, false, "card", |_| true),
            "with fewer drops it tries"
        );
        assert_eq!(auto.cell(normal), 4.0);
        // (Each move learns the card's cost.)
        let cost = auto.cost.clone().expect("learned");
        assert_eq!(cost.card, "card");
        assert!((cost.ms_per_mega - 5.0 / (50_000.0 * 16.0 / 1e6)).abs() < 1e-3, "{cost:?}");
        // (Another Final detail forgets the marks.)
        auto.step = Some(2);
        auto.after_frames(FinalDetail::Fine, Some(pace(6.0, 5.0)), 100_000, false, "card", |_| true);
        assert_eq!(auto.cell(FinalDetail::Fine), 4.0);
        // (And in the editor it picks again from the start.)
        auto.final_is(FinalDetail::Fine);
        assert_eq!(auto.step, Some(3), "the same Final detail keeps the pick");
        auto.final_is(FinalDetail::Coarse);
        assert_eq!((auto.step, auto.cell(FinalDetail::Coarse)), (None, FIRST_CELL));
        assert!(auto.cost.is_some(), "what it knows of the card stays");
    }
}
