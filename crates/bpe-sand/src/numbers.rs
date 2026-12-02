//! The engine's numbers: the Sand Feel sketch's (`dem.js`), scaled from its 360 px box to the
//! 1080 px wide world (gravity and heights x 3, so the stiffness x 9 keeps the overlap a grain sinks
//! into its neighbours the same share of its size). The plan's table ("The numbers") is this file.

use bpe_core::maths::Maths;
use glam::Vec2;

/// Mass a square pixel: a grain's mass is its shape's area times its size squared.
pub const DENSITY: f32 = 1.0;
/// The push's spring (k): the sketch's 1.0e7 x 9.
pub const STIFFNESS: f32 = 9.0e7;
/// The sideways spring's share of the push's (kt / k).
pub const TANGENT: f32 = 2.0 / 7.0;
/// The world's gravity, pixels a second squared, y down (the sketch's 1,400 x 3).
pub const GRAVITY: Vec2 = Vec2::new(0.0, 4200.0);
/// A grain slower than its sleep speed for this many frames in a row may sleep.
pub const SLEEP_FRAMES: u32 = 15;
/// How deep (sizes) under the lowest surface of the columns round it a grain must be to sleep.
pub const SLEEP_DEPTH: f32 = 1.8;
/// A sleeper less than this share of [`SLEEP_DEPTH`] deep is dug out and wakes.
pub const DUG_OUT: f32 = 0.6;
/// An awake grain overlapping a sleeper by more than this share of the smaller circle's
/// diameter wakes it.
pub const WAKE_OVERLAP: f32 = 0.06;
/// The sleep speed's share of `sqrt(g · size)`: the sketch's 12 px/s at 5.5 px with g 1,400.
pub const SLEEP_SPEED: f32 = 0.14;
/// The wake speed over the sleep speed (the sketch's 18 / 12).
pub const WAKE_SPEED: f32 = 1.5;
/// Sideways springs kept a grain (each owner's).
pub const HISTORY: u32 = 8;
/// The fastest a grain moves, pixels a second (a fall the whole screen tall is about 4,000).
pub const SPEED_CAP: f32 = 8000.0;
/// The most grains born in a body (serials are never reused).
pub const MOST_GRAINS: u32 = 2_097_152;
/// The most kinds of sand in a body.
pub const MOST_KINDS: usize = 8;
/// The shapes made a kind (the sketch's 32), plus one round shape for its grains under
/// [`ROUND_BELOW`].
pub const SHAPES: usize = 32;
/// Grains smaller than this (pixels) are one circle whatever their Corners.
pub const ROUND_BELOW: f32 = 3.0;
/// The most a round small grain's corners add to its Rolling, and the Rolling knob's top.
pub const MOST_ROLLING: f32 = 0.6;
/// The sketch's step: this share of one over a contact's angular frequency, `sqrt(2k / m)`.
pub const STEP_SHARE: f32 = 0.36;
/// The most steps a frame (a body of 0.5 px grains would ask about 1,400).
pub const MOST_STEPS: u32 = 2048;

/// The step a body whose lightest grain weighs `m_min` takes (seconds).
pub fn step_for(m_min: f32) -> f32 {
    STEP_SHARE / (2.0 * STIFFNESS / m_min.max(1e-6)).sqrt()
}

/// The damping ratio (ζ) that gives a bounce of `e` (clamped to 0.001..0.999): the push's damping is
/// `2 ζ sqrt(k m_eff)`.
pub fn damping(e: f32) -> f32 {
    let e = if e.is_finite() { e.clamp(0.001, 0.999) } else { 0.3 };
    let le = e.det_ln();
    -le / (std::f32::consts::PI * std::f32::consts::PI + le * le).sqrt()
}

/// The speed (and spin times reach) under which a grain of `size` pixels counts as slow, in a world
/// whose gravity is `g` pixels a second squared.
pub fn sleep_speed(g: f32, size: f32) -> f32 {
    SLEEP_SPEED * (g.abs() * size.max(0.0)).sqrt()
}

/// The solid field's cell for a body whose smallest grain is `smallest` pixels.
pub fn field_cell(smallest: f32) -> f32 {
    (0.5 * smallest).clamp(0.5, 4.0)
}

/// A whole-number hash of four numbers (chance in the engine is a hash, never a stream).
pub fn hash4(a: u32, b: u32, c: u32, d: u32) -> u32 {
    let mut h = 0x9e37_79b9u32;
    for v in [a, b, c, d] {
        h ^= v.wrapping_mul(0x85eb_ca6b);
        h = h.rotate_left(13).wrapping_mul(5).wrapping_add(0xe654_6b64);
    }
    h ^= h >> 16;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^ (h >> 16)
}

/// A hash as a number from 0 up to (not including) 1.
pub fn unit(h: u32) -> f32 {
    (h >> 8) as f32 / 16_777_216.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_step_and_damping_are_the_sketchs() {
        assert!((step_for(std::f32::consts::PI / 4.0) - 2.38e-5).abs() < 0.05e-5); // a 1 px disc
        assert!((damping(0.2) - 0.456).abs() < 0.002);
    }

    #[test]
    fn the_sleep_speed_is_the_sketchs_at_its_scale() {
        assert!((sleep_speed(1400.0, 5.5) - 12.3).abs() < 0.2);
    }

    #[test]
    fn hashes_spread() {
        let mut hits = [0u32; 10];
        for i in 0..10_000 {
            hits[(unit(hash4(7, i, 3, 1)) * 10.0) as usize] += 1;
        }
        assert!(hits.iter().all(|&n| (850..1150).contains(&n)), "{hits:?}");
    }
}
