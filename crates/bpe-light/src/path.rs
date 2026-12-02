//! What a path is and the rules it follows, shared by the card's engine and the exact tracer: the kinds of event, the
//! single rays tests follow, the constants of the path loop and the hash every random choice is drawn from (the same
//! function on the processor and in `trace/rng.wgsl`, so a test ray makes the same random choices on both).

use glam::Vec2;

/// A path whose light has fallen below this share of its start is ended at random, its light raised to match.
pub const ROULETTE_BELOW: f64 = 0.05;
/// The step a graded medium moves a path by, metres.
pub const GRADED_STEP: f64 = 0.001;
/// Steps a path takes at most (events and graded steps together): 20 metres of graded medium. Light trapped in a
/// graded piece (curving up, turned back down at its top face, and again) ends there instead of keeping one thread
/// busy.
pub const MOST_STEPS: u32 = 20_000;
/// A frosted surface tilts its normal by a normal-distributed angle of this many radians times its roughness.
pub const FROST_SPREAD: f64 = 0.5;
/// The forward lean of smoke's scattering (a wrapped Cauchy spread; 0 is even all round).
pub const SMOKE_LEAN: f64 = 0.3;

/// What happened at one event of a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    /// Passed through a surface between two different indexes.
    Refract = 0,
    /// Turned back: off glass (including total internal reflection) or a mirror.
    Reflect = 1,
    /// Soaked up (black, a white surface past its scatter bounces, the event limit).
    Absorb = 2,
    /// Scattered into a new direction (a white surface, smoke).
    Scatter = 3,
    /// Left the room through an open wall.
    Leave = 4,
    /// One step through a graded medium (only when steps are asked for).
    Step = 5,
}

impl EventKind {
    pub fn from_code(code: u32) -> Self {
        match code {
            0 => Self::Refract,
            1 => Self::Reflect,
            2 => Self::Absorb,
            3 => Self::Scatter,
            4 => Self::Leave,
            _ => Self::Step,
        }
    }
}

/// One ray a test follows, event by event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProbeRay {
    pub pos: Vec2,
    pub dir: Vec2,
    /// One wavelength, nanometres.
    pub wavelength: f32,
    /// Where in the shutter (0 ..= 1) the table is posed for it.
    pub moment: f32,
    /// At the n-th choice between reflecting and passing, bit n set means reflect.
    pub choices: u64,
    /// Seeds its random choices (frosted tilts, scattering).
    pub seed: u32,
}

/// One event of a test ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProbeEvent {
    pub pos: Vec2,
    pub kind: EventKind,
    /// The piece met (its list index), or -1 to -4 for the left, right, bottom and top wall, or -10 for none.
    pub piece: i32,
    /// The light left after the event (the ray starts with 1).
    pub energy: f32,
    /// Its share polarised across the table.
    pub s_share: f32,
    /// Nanoseconds since it left.
    pub time_ns: f32,
    /// The medium it is in after the event: a piece's list index, or -1 for the room's air.
    pub medium_after: i32,
}

/// The piece number given to the walls: left -1, right -2, bottom -3, top -4.
pub fn wall_id(side: usize) -> i32 {
    -1 - side as i32
}

/// PCG's output hash (the one in `trace/rng.wgsl`).
pub fn pcg(x: u32) -> u32 {
    let state = x.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

/// A number in `0 .. 1` from three keys, with 24 bits (exact in single precision).
pub fn rand3(a: u32, b: u32, c: u32) -> f64 {
    let h = pcg(a ^ pcg(b.wrapping_add(pcg(c))));
    f64::from(h >> 8) * (1.0 / 16_777_216.0)
}

/// The salts of the random numbers drawn at one event (`rand3(seed, event, salt)`).
pub mod salt {
    pub const CHOICE: u32 = 1;
    pub const LANE: u32 = 2;
    pub const TILT_A: u32 = 3;
    pub const TILT_B: u32 = 4;
    pub const SCATTER_DIR: u32 = 5;
    pub const FLIGHT: u32 = 6;
    pub const ROULETTE: u32 = 7;
    pub const RETRY: u32 = 8;
}
