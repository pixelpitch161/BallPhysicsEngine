//! What the Army stage's strip says: the counts in Setup, the fight as it goes, and how it ended.

use bpe_army::{Battle, Outcome, Setup, Side};

use crate::app::Studio;

/// Past this many fighters a battle may play slower than real time (a step has 1/60 s). Part A
/// measured 12,000 fighters in 120 squads at about 11 ms a step in the cloud.
pub const SLOW_FIGHTERS: u32 = 15_000;
/// Past this many squads too: every squad thinks about every other one, so thousands of squads of
/// one cost more than a few big blocks. Part A measured 6,000 squads of one at about 71 ms a step, so
/// about 2,500 take the 1/60 s.
pub const SLOW_SQUADS: usize = 2_500;

/// When a side has no squad.
pub const NEEDS_BOTH: &str = "Place squads on both sides to see a fight.";
/// How to place, in Setup with nothing picked.
pub const HOW_TO_PLACE: &str = "Click for one fighter, drag for a squad. Scroll to zoom.";
/// After the counts of a big setup.
pub const SLOW: &str = " This many may play slower than real time.";
/// The playhead at the video's end with the fight still on.
pub const ENDED_EARLY: &str = "The video ended before the fight was over. Make the video longer to see the end.";

/// The strip's words: what is happening, and a quieter hint after it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub words: String,
    pub hint: String,
}

/// Whether `setup` is big enough to play slower than real time.
pub fn slow(setup: &Setup) -> bool {
    setup.fighters() > SLOW_FIGHTERS || setup.squads.len() > SLOW_SQUADS
}

/// "Blue 190, Red 99."
fn counts(battle: &Battle) -> String {
    format!("Blue {}, Red {}.", battle.count(Side::Blue), battle.count(Side::Red))
}

/// What the strip says about the battle `shown` (the one on the stage).
pub fn status(studio: &Studio, shown: Option<&Battle>) -> Status {
    let (Some(setup), Some(battle)) = (studio.army_run.setup.as_ref(), shown) else { return Status::default() };
    let setup_hint = || match studio.selection.primary.filter(|id| studio.army_run.ids.contains(id)) {
        Some(id) => {
            let name = studio.scene.things.get(&id).map_or("", |t| t.name.as_str());
            let count = studio.army_run.ids.iter().position(|&s| s == id).map_or(0, |i| {
                let s = &setup.squads[i];
                s.wide.clamp(1, bpe_army::MAX_WIDE) * s.deep.clamp(1, bpe_army::MAX_DEEP)
            });
            format!("Selected: {name}, {count}. Drag to move it.")
        }
        None => HOW_TO_PLACE.to_string(),
    };
    let both = Side::ALL.iter().all(|&side| setup.squads.iter().any(|s| s.side == side));
    if !both {
        let hint = if studio.army_setup() { setup_hint() } else { String::new() };
        return Status { words: NEEDS_BOTH.into(), hint };
    }
    if studio.army_setup() {
        let mut words = format!("Setup. {}", counts(battle));
        if slow(setup) {
            words.push_str(SLOW);
        }
        return Status { words, hint: setup_hint() };
    }
    let words = match battle.outcome() {
        Some(Outcome::Won(side)) => format!("{} won.", side.name()),
        Some(Outcome::NobodyLeft) => "Nobody is left.".into(),
        None if studio.time >= studio.duration() && battle.step_no() == super::step_at(studio.time) => {
            ENDED_EARLY.into()
        }
        None => {
            let doing = if studio.playing { "Fighting." } else { "Paused." };
            format!("{doing} {} {} s.", counts(battle), battle.time().floor() as u32)
        }
    };
    Status { words, hint: String::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bpe_army::{Kind, SquadSetup};

    fn blocks(count: usize, wide: u32, deep: u32) -> Setup {
        let squad = SquadSetup { side: Side::Blue, kind: Kind::Spearmen, x: 135.0, y: 240.0, wide, deep };
        Setup { squads: vec![squad; count], luck: 1, can_run_away: false, ..Default::default() }
    }

    #[test]
    fn many_fighters_or_many_squads_may_play_slower() {
        // 120 squads of 100 (12,000 fighters) keep up; 4 of 5,000 don't.
        assert!(!slow(&blocks(120, 10, 10)));
        assert!(slow(&blocks(4, 100, 50)));
        // Thousands of single fighters are slow long before their count is.
        assert!(!slow(&blocks(2_000, 1, 1)));
        assert!(slow(&blocks(3_000, 1, 1)));
    }
}
