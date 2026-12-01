//! What the Army stage's strip says: the counts in Setup, the fight as it goes, and how it ended.

use bpe_army::{Battle, Outcome, Setup, Side};

use crate::app::Studio;

/// Past this many fighters a battle may play slower than real time. An estimate until part A's
/// numbers from Aedan's PC are in.
pub const SLOW_FIGHTERS: u32 = 4_800;
/// Past this many squads too: every squad thinks about every other one, so thousands of squads of
/// one cost more than a few big blocks. An estimate until part A's numbers from Aedan's PC are in.
pub const SLOW_SQUADS: usize = 1_000;

/// When a side has no squad.
pub const NEEDS_BOTH: &str = "Place squads on both sides to see a fight.";
/// How to place, in Setup with nothing picked.
pub const HOW_TO_PLACE: &str = "Click for one fighter, drag for a squad.";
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
