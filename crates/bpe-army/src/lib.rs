//! Army mode's own engine: squads of spearmen, archers and riders that fight on their own.
//!
//! A [`Setup`] (squads placed on the field, a Luck, and whether squads can run away) becomes a [`Battle`] that
//! steps itself at a fixed 60 steps a second, on one core, the same on every computer and every run. It is a port
//! of the playable sketches' rules (the squads: `docs/superpowers/plans/army-mode/sketch-sim.js`; each fighter on
//! its own under its squad's intent: `own-fighters-sketch-sim.js` beside it) with the project's own maths
//! (`bpe_core::maths`), so no platform maths ever touches a battle.
//!
//! Everything is in field units, y down the screen, from the field's top-left corner. One screen of field is
//! [`FIELD`] (270 x 480, the editor scales by 4 to the 1080 x 1920 video); a setup's field can be bigger
//! ([`Setup::field`], up to [`MAX_FIELD`]).
//!
//! Every stage of a step reads the battle as the stage before left it and gathers its writes, which land after the
//! whole stage, in fighter order. So a battle never depends on the order fighters are visited in, and all chance
//! comes from a hash of (Luck, step, fighter, what it is for), never a shared stream.

mod act;
mod arrows;
mod battle;
mod dress;
mod grid;
mod kinds;
mod luck;
#[cfg(test)]
mod own_tests;
mod pick;
mod push;
mod setup;
#[cfg(feature = "test-setups")]
pub mod setups;
mod strikes;
mod think;

pub use battle::{Arrow, Battle, Fallen, Fighter, Outcome, Squad, SquadState, Strike};
pub use kinds::{Kind, KindValues, Side};
pub use setup::{Setup, SquadSetup};

/// One screen of field in field units: 270 wide, 480 tall (a 9:16 screen, a quarter of the video's pixels). A
/// setup's field is this unless it says otherwise ([`Setup::field`]).
pub const FIELD: (f32, f32) = (270.0, 480.0);
/// The smallest field a setup can have.
pub const MIN_FIELD: (f32, f32) = (40.0, 40.0);
/// The biggest field a setup can have: ten screens across and ten down.
pub const MAX_FIELD: (f32, f32) = (FIELD.0 * 10.0, FIELD.1 * 10.0);
/// Steps in a second of battle.
pub const STEPS_PER_SECOND: u32 = 60;
/// How long a fighter's lunge takes, in seconds: it strikes halfway through.
pub const LUNGE: f32 = 0.26;
/// How long a settled strike is kept for drawing ([`Battle::strikes`]), in steps: a quarter of a second.
pub const STRIKE_SHOWN: u32 = 15;
/// Facing up the screen (y runs down).
pub const UP: f32 = -std::f32::consts::FRAC_PI_2;
/// Facing down the screen.
pub const DOWN: f32 = std::f32::consts::FRAC_PI_2;
/// The most fighters across a squad.
pub const MAX_WIDE: u32 = 100;
/// The most ranks in a squad.
pub const MAX_DEEP: u32 = 50;
