//! Chance: every random draw in a battle is a hash of (Luck, step, fighter, what it is for).
//!
//! There is no shared stream of random numbers, so a draw never depends on how many draws came before it or in
//! which order fighters were visited: adding cores later can't change a battle.

use bpe_core::dice;

/// What a draw is for. Each has its own fixed number, so two draws for different things never share a value and a
/// draw added later never moves another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum For {
    /// The wait before a fighter's first strike or shot.
    StartWait = 1,
    /// The wait before its next strike.
    StrikeWait = 2,
    /// Whether a strike lands.
    StrikeLands = 3,
    /// Whether a rider's head-on charge into spears hurts the rider.
    ChargeBackfires = 4,
    /// The wait before an archer's next shot.
    ShotWait = 5,
    /// How far off the aim is, across and down.
    ShotAimX = 7,
    ShotAimY = 8,
    /// Whether a falling arrow hits the fighter it comes down by.
    ArrowLands = 9,
    /// A fighter's own pace, 0.88 to 1.12 of its kind's speed.
    Pace = 10,
    /// Its reaction time, 0.08 to 0.48 s.
    Wit = 11,
    /// Where its sway starts (drawing only).
    Phase = 12,
    /// The wait before its first look for an enemy of its own.
    FirstPick = 13,
    /// The wait before its first new wander.
    FirstWanderAt = 14,
    /// How far it wanders from its place, across and down.
    WanderX = 15,
    WanderY = 16,
    /// The wait before its next wander.
    WanderWait = 17,
    /// The three fighters of the target squad an archer glances at before it picks its mark.
    Glance1 = 18,
    Glance2 = 19,
    Glance3 = 20,
}

/// A number from 0 up to (not including) 1, the same every time for the same four inputs.
pub(crate) fn luck(luck: u32, step: u32, fighter: u32, what: For) -> f32 {
    dice::unit24(dice::hash(&[luck, step, fighter, what as u32]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luck_is_spread_evenly_and_repeats() {
        assert_eq!(luck(7, 3, 11, For::StrikeLands), luck(7, 3, 11, For::StrikeLands));
        assert_ne!(luck(7, 3, 11, For::StrikeLands), luck(7, 3, 11, For::StrikeWait));
        assert_ne!(luck(7, 3, 11, For::StrikeLands), luck(8, 3, 11, For::StrikeLands));
        for l in [0, 1, u32::MAX] {
            let n = 20_000;
            let mean: f32 = (0..n).map(|i| luck(l, i, i * 7, For::Glance1)).sum::<f32>() / n as f32;
            assert!((mean - 0.5).abs() < 0.01, "luck {l}: {mean}");
            assert!((0..n).all(|i| (0.0..1.0).contains(&luck(l, i, 3, For::ArrowLands))));
        }
    }
}
