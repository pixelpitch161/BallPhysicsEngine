//! The eight test setups: the playable sketch's example and seven small match-ups, in field units, Luck 1, no
//! running away. Only tests turn this on (feature `test-setups`).

use crate::{Kind, Setup, Side, SquadSetup};

fn squad(side: Side, kind: Kind, x: f32, y: f32, wide: u32, deep: u32) -> SquadSetup {
    SquadSetup::new(side, kind, x, y, wide, deep)
}

/// Every test setup, by name, in a fixed order.
pub fn all() -> Vec<(&'static str, Setup)> {
    use Kind::{Archers, Riders, Spearmen};
    use Side::{Blue, Red};
    let setup = |squads: Vec<SquadSetup>| Setup { squads, luck: 1, can_run_away: false, ..Default::default() };
    vec![
        (
            "example",
            setup(vec![
                squad(Blue, Spearmen, 92.0, 362.0, 9, 3),
                squad(Blue, Spearmen, 178.0, 362.0, 9, 3),
                squad(Blue, Archers, 135.0, 404.0, 11, 2),
                squad(Blue, Riders, 240.0, 380.0, 3, 3),
                squad(Red, Spearmen, 135.0, 122.0, 12, 4),
                squad(Red, Archers, 135.0, 76.0, 13, 2),
                squad(Red, Riders, 36.0, 108.0, 3, 4),
                squad(Red, Riders, 234.0, 108.0, 3, 4),
            ]),
        ),
        (
            "spears_riders",
            setup(vec![squad(Blue, Spearmen, 135.0, 360.0, 10, 3), squad(Red, Riders, 135.0, 120.0, 4, 4)]),
        ),
        (
            "spears_archers",
            setup(vec![squad(Blue, Spearmen, 135.0, 360.0, 10, 3), squad(Red, Archers, 135.0, 120.0, 12, 2)]),
        ),
        (
            "riders_archers",
            setup(vec![squad(Blue, Riders, 135.0, 360.0, 4, 3), squad(Red, Archers, 135.0, 120.0, 12, 2)]),
        ),
        (
            "archers_archers",
            setup(vec![squad(Blue, Archers, 135.0, 360.0, 10, 2), squad(Red, Archers, 135.0, 120.0, 10, 2)]),
        ),
        ("riders_riders", setup(vec![squad(Blue, Riders, 135.0, 360.0, 4, 3), squad(Red, Riders, 135.0, 120.0, 4, 3)])),
        (
            "spears_spears",
            setup(vec![squad(Blue, Spearmen, 135.0, 360.0, 10, 3), squad(Red, Spearmen, 135.0, 120.0, 10, 3)]),
        ),
        ("lone_rider", setup(vec![squad(Blue, Riders, 135.0, 360.0, 1, 1), squad(Red, Archers, 135.0, 120.0, 20, 10)])),
    ]
}

/// One test setup by name. Panics on a name that isn't one (a test's typo).
pub fn get(name: &str) -> Setup {
    all().into_iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("no test setup called {name}")).1
}
