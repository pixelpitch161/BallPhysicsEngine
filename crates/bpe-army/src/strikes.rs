//! The odds of a strike: how likely it lands, how much it takes, and whether a charge goes wrong.

use crate::Kind;

/// One strike's odds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StrikeOdds {
    /// The chance it lands.
    pub lands: f32,
    /// The health it takes when it lands.
    pub takes: i32,
    /// The chance it hurts the striker instead (2 health): a rider charging the front of spears.
    pub backfires: f32,
}

/// The odds of a strike by `striker` on `foe`. `from_the_front` is whether the striker stands in front of the foe
/// (see `act::from_the_front`); `first_of_a_charge` is a rider's first strike since its squad last stopped fighting.
pub(crate) fn strike_odds(striker: Kind, foe: Kind, from_the_front: bool, first_of_a_charge: bool) -> StrikeOdds {
    let mut odds = StrikeOdds { lands: striker.values().hit, takes: 1, backfires: 0.0 };
    if !from_the_front {
        // From the side or behind: twice the harm, and likelier.
        odds.takes = 2;
        odds.lands += 0.2;
    }
    if first_of_a_charge {
        if from_the_front && foe == Kind::Spearmen {
            // Riding onto the points: it nearly always fails and usually hurts the rider.
            odds.lands = 0.2;
            odds.backfires = 0.6;
        } else {
            odds.lands = 0.95;
            odds.takes = 3;
        }
    }
    if striker == Kind::Spearmen && foe == Kind::Riders {
        odds.lands += 0.15;
    }
    odds
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;

    #[test]
    fn the_odds_are_the_sketchs() {
        use Kind::*;
        let o = |a, b, front, first| {
            let s = strike_odds(a, b, front, first);
            (s.lands, s.takes, s.backfires)
        };
        let near = |(a, b, c): (f32, i32, f32), (x, y, z): (f32, i32, f32)| {
            (a - x).abs() < 1e-6 && b == y && (c - z).abs() < 1e-6
        };
        assert!(near(o(Spearmen, Spearmen, true, false), (0.55, 1, 0.0)));
        assert!(near(o(Spearmen, Spearmen, false, false), (0.75, 2, 0.0)), "side or behind: 2, and 0.2 likelier");
        assert!(near(o(Spearmen, Riders, true, false), (0.70, 1, 0.0)), "spears hit riders 0.15 likelier");
        assert!(near(o(Spearmen, Riders, false, false), (0.90, 2, 0.0)));
        assert!(near(o(Archers, Riders, true, false), (0.30, 1, 0.0)));
        assert!(near(o(Riders, Spearmen, true, true), (0.20, 1, 0.6)), "a head-on charge at spears fails");
        assert!(near(o(Riders, Spearmen, false, true), (0.95, 3, 0.0)), "the same charge from behind");
        assert!(near(o(Riders, Archers, true, true), (0.95, 3, 0.0)));
        assert!(near(o(Riders, Archers, true, false), (0.60, 1, 0.0)), "after the first strike, an ordinary one");
    }
}
