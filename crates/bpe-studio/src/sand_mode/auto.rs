//! Auto draft grains (Sand S2, decision 10): the editor plays a Sand scene's draft with its grains made
//! bigger by a factor of 1 to 4 (fewer, bigger grains play faster), the smallest this card plays live.
//!
//! The first pick for a scene makes its smallest grains at least [`FIRST_PX`] pixels (else 4 times). It
//! moves only when a play stops, or before a physics edit starts the draft over while paused, from how
//! long the draft's frames took (Water's [`move_after`]): one factor bigger when the slowest second took
//! longer than a frame (that factor marked too slow at those grains), one smaller under half a frame
//! unless the smaller one was found too slow with about as many grains. Never past the cap (the scene's
//! narrowest opening, `bpe_kit::things::sand::most_factor`) nor under 1.

use crate::water_mode::auto::{Move, move_after};
use crate::water_mode::pace::DraftPace;

/// The draft's smallest grains Auto's first pick reaches, in pixels.
pub const FIRST_PX: f32 = 8.0;
/// The biggest factor.
pub const MOST: u32 = 4;

/// Auto's pick for the scene in the editor.
#[derive(Clone, Debug, Default)]
pub struct SandAuto {
    /// The factor in use (`None`: not picked yet).
    factor: Option<u32>,
    /// Each factor (1 to 4, at `factor - 1`) found too slow, with the grains the draft held then.
    too_slow: [Option<u32>; MOST as usize],
    /// The scene the pick is for.
    picked_for: Option<u64>,
}

impl SandAuto {
    /// The factor for the scene `scene` (its key) whose smallest grains are `smallest` pixels, never
    /// past `most`: the first pick for a new scene, else the one Auto holds. (Auto keeps its own pick
    /// past the cap, so the editor can say what the cap cost.)
    pub fn first_pick(&mut self, scene: u64, smallest: f32, most: u32) -> u32 {
        if self.picked_for != Some(scene) || self.factor.is_none() {
            let wanted = if smallest.is_finite() && smallest > 0.0 { (FIRST_PX / smallest).ceil() } else { 4.0 };
            *self = SandAuto {
                factor: Some((wanted as u32).clamp(1, MOST)),
                picked_for: Some(scene),
                ..Default::default()
            };
        }
        self.factor().min(most.clamp(1, MOST))
    }

    /// Auto's own pick, the cap left out (4 before a pick).
    pub fn factor(&self) -> u32 {
        self.factor.unwrap_or(MOST)
    }

    /// After frames at the factor in use (Auto's pick, never past `most`), from their `pace` (`None`,
    /// no whole second, or another factor's: no move). Whether the factor in use changed.
    pub fn after_play(&mut self, pace: Option<DraftPace>, most: u32) -> bool {
        let Some(wish) = self.factor else { return false };
        let most = most.clamp(1, MOST);
        let factor = wish.min(most);
        let Some(pace) = pace.filter(|p| p.seconds > 0 && p.cell == factor as f32) else { return false };
        let smaller = (factor > 1).then(|| self.too_slow[factor as usize - 2]).flatten();
        let next = match move_after(pace.worst_ms, smaller, pace.drops) {
            Move::Coarser => {
                self.too_slow[factor as usize - 1] = Some(pace.drops);
                // (At the cap Auto keeps its own pick: the cap is what makes the draft slow.)
                if factor < most { factor + 1 } else { wish }
            }
            Move::Finer => (factor - 1).max(1),
            Move::Stay => wish,
        };
        self.factor = Some(next);
        next.min(most) != factor
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::water_mode::pace::DraftPace;

    #[test]
    fn first_pick_reaches_eight_pixels() {
        let mut auto = SandAuto::default();
        assert_eq!(auto.first_pick(1, 3.0, 4), 3, "3 px grains: 9 px");
        let mut auto = SandAuto::default();
        assert_eq!(auto.first_pick(1, 1.0, 4), 4, "1 px grains: at most 4 times");
        let mut auto = SandAuto::default();
        assert_eq!(auto.first_pick(1, 18.0, 4), 1, "18 px grains: true size");
        let mut auto = SandAuto::default();
        assert_eq!(auto.first_pick(1, 3.0, 2), 2, "capped at 2");
        assert_eq!(auto.factor(), 3, "Auto keeps its own pick past the cap");
        // The same scene keeps its pick; another one picks again.
        assert_eq!(auto.first_pick(1, 18.0, 4), 3);
        assert_eq!(auto.first_pick(2, 18.0, 4), 1);
    }

    #[test]
    fn a_slow_second_steps_bigger_and_a_quick_one_smaller() {
        let pace = |factor: u32, ms: f32, grains: u32| Some(DraftPace::timed_at(factor as f32, 1, ms, grains, 8.0));
        let mut auto = SandAuto::default();
        auto.first_pick(1, 3.0, 4);
        assert!(auto.after_play(pace(3, 30.0, 40_000), 4), "too slow: bigger");
        assert_eq!(auto.factor(), 4);
        assert!(!auto.after_play(pace(4, 5.0, 40_000), 4), "3 was too slow with as many grains");
        assert_eq!(auto.factor(), 4);
        assert!(auto.after_play(pace(4, 5.0, 20_000), 4), "with far fewer grains 3 is tried again");
        assert_eq!(auto.factor(), 3);
        // Quick: smaller, never under 1.
        let mut auto = SandAuto::default();
        auto.first_pick(1, 3.0, 4);
        assert!(auto.after_play(pace(3, 5.0, 1_000), 4));
        assert_eq!(auto.factor(), 2);
        assert!(auto.after_play(pace(2, 5.0, 1_000), 4));
        assert!(!auto.after_play(pace(1, 5.0, 1_000), 4) && auto.factor() == 1, "never under 1");
        // Slow at the cap: no further.
        let mut auto = SandAuto::default();
        auto.first_pick(1, 3.0, 2);
        assert!(!auto.after_play(pace(2, 30.0, 40_000), 2) && auto.factor() == 3, "never past the cap");
        // No whole second timed, or a pace of another factor: no move.
        assert!(!auto.after_play(None, 4));
        assert!(!auto.after_play(pace(4, 30.0, 40_000), 4), "a pace of another factor");
        let mut half = DraftPace::timed_at(2.0, 0, 30.0, 40_000, 8.0);
        half.seconds = 0;
        assert!(!auto.after_play(Some(half), 4));
    }
}
