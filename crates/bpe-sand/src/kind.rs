//! A kind of sand: its grains' size, mix of sizes and corners, and how they feel (Grip, Rolling,
//! Bounce), with the sketch's presets (design section 1).

use bpe_core::maths::Maths;

/// One kind of sand. Sizes are pixels on the 1080 px wide world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SandKind {
    /// The middle of the mix's sizes (pixels).
    pub size: f32,
    /// The largest size over the smallest, 1 to 10 (log-uniform between them).
    pub mix: f32,
    /// 0 round, up to 1 jagged.
    pub corners: f32,
    /// Sliding friction, 0.1 to 1.0 (walls grip with it too).
    pub grip: f32,
    /// Rolling resistance, 0 to 0.6.
    pub rolling: f32,
    /// Restitution, 0.02 to 0.85.
    pub bounce: f32,
    /// Makes its shapes (and its spouts' chance).
    pub seed: u32,
}

/// The sketch's starting points, at the sizes their names say on the real screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    ExtremelyFine,
    FineSand,
    BeachSand,
    CoarseSand,
    Gravel,
    Rocky,
    SandWithPebbles,
}

/// A feel saved in the Sand Feel page: its knobs as the page keeps them (`size` and `mix` 0 to 1 on
/// the page's own scales, the rest the physical numbers).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SketchFeel {
    pub size: f32,
    pub mix: f32,
    pub corners: f32,
    pub grip: f32,
    pub roll: f32,
    pub bounce: f32,
}

/// The sketch's smallest and largest grain (pixels in its 360 px box) and its box's scale to 1080.
const SKETCH_SMALLEST: f32 = 3.2;
const SKETCH_LARGEST: f32 = 28.0;
const SKETCH_SCALE: f32 = 3.0;
/// The sketch's mix knob m spreads sizes `2.2^m` either side of the middle.
const SKETCH_SPREAD: f32 = 2.2;

/// The sketch's mix knob as largest over smallest.
fn mix_of(m: f32) -> f32 {
    SKETCH_SPREAD.det_powf(2.0 * m)
}

impl SandKind {
    /// A preset's kind: the sketch's Grip, Rolling, Bounce, Size mix and Corners at the size its
    /// name says (Sand with pebbles: pebbles up to 10 times bigger).
    pub fn preset(p: Preset) -> SandKind {
        let k = |size: f32, mix: f32, corners: f32, grip: f32, rolling: f32, bounce: f32| SandKind {
            size,
            mix,
            corners,
            grip,
            rolling,
            bounce,
            seed: 11,
        };
        match p {
            Preset::ExtremelyFine => k(1.0, mix_of(0.15), 0.0, 0.5, 0.35, 0.1),
            Preset::FineSand => k(2.0, mix_of(0.2), 0.0, 0.55, 0.4, 0.15),
            Preset::BeachSand => k(3.0, mix_of(0.25), 0.0, 0.6, 0.45, 0.2),
            Preset::CoarseSand => k(5.0, mix_of(0.3), 0.35, 0.6, 0.35, 0.28),
            Preset::Gravel => k(18.0, mix_of(0.35), 0.7, 0.65, 0.25, 0.38),
            Preset::Rocky => k(45.0, mix_of(0.4), 0.92, 0.7, 0.15, 0.45),
            Preset::SandWithPebbles => k(3.0, 10.0, 0.0, 0.55, 0.4, 0.25),
        }
    }

    /// A feel saved in the Sand Feel page, at the size Aedan saw (its pixels x 3).
    pub fn from_sketch(feel: &SketchFeel) -> SandKind {
        let size = SKETCH_SCALE * SKETCH_SMALLEST * (SKETCH_LARGEST / SKETCH_SMALLEST).det_powf(feel.size);
        SandKind {
            size,
            mix: mix_of(feel.mix),
            corners: feel.corners,
            grip: feel.grip,
            rolling: feel.roll,
            bounce: feel.bounce,
            seed: 11,
        }
        .mended()
    }

    /// Every knob in range; a knob that isn't a number takes Beach sand's.
    pub fn mended(&self) -> SandKind {
        let beach = SandKind::preset(Preset::BeachSand);
        let fix = |v: f32, default: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { default };
        SandKind {
            size: fix(self.size, beach.size, 1.0, 100.0),
            mix: fix(self.mix, beach.mix, 1.0, 10.0),
            corners: fix(self.corners, beach.corners, 0.0, 1.0),
            grip: fix(self.grip, beach.grip, 0.1, 1.0),
            rolling: fix(self.rolling, beach.rolling, 0.0, crate::numbers::MOST_ROLLING),
            bounce: fix(self.bounce, beach.bounce, 0.02, 0.85),
            seed: self.seed,
        }
    }

    /// The smallest size the kind picks (pixels, at least 1).
    pub fn smallest(&self) -> f32 {
        (self.size / self.mix.max(1.0).sqrt()).max(1.0)
    }

    /// The largest size the kind picks (pixels).
    pub fn largest(&self) -> f32 {
        (self.size * self.mix.max(1.0).sqrt()).max(self.smallest())
    }

    /// A size for chance `u` (0 to 1): log-uniform from [`SandKind::smallest`] to
    /// [`SandKind::largest`].
    pub fn pick_size(&self, u: f32) -> f32 {
        let (lo, hi) = (self.smallest(), self.largest());
        let u = if u.is_finite() { u.clamp(0.0, 1.0) } else { 0.5 };
        let s = (lo.det_ln() + (hi.det_ln() - lo.det_ln()) * u).det_exp();
        s.clamp(lo, hi)
    }

    /// The Rolling of this kind's grains under [`crate::numbers::ROUND_BELOW`]: their corners
    /// can't be seen, so they become rolling resistance.
    pub fn rolling_small(&self) -> f32 {
        (self.rolling + 0.25 * self.corners).min(crate::numbers::MOST_ROLLING)
    }
}

impl Default for SandKind {
    fn default() -> Self {
        SandKind::preset(Preset::BeachSand)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_have_the_sizes_their_names_say() {
        let s = |p| SandKind::preset(p).size;
        assert_eq!(
            [
                s(Preset::ExtremelyFine),
                s(Preset::FineSand),
                s(Preset::BeachSand),
                s(Preset::CoarseSand),
                s(Preset::Gravel),
                s(Preset::Rocky),
                s(Preset::SandWithPebbles)
            ],
            [1.0, 2.0, 3.0, 5.0, 18.0, 45.0, 3.0]
        );
        let b = SandKind::preset(Preset::BeachSand);
        assert_eq!((b.grip, b.rolling, b.bounce, b.corners), (0.6, 0.45, 0.2, 0.0));
        assert!((b.mix - 2.2f32.det_powf(0.5)).abs() < 1e-4); // the sketch's mix 0.25
        assert_eq!(SandKind::preset(Preset::SandWithPebbles).mix, 10.0);
    }

    #[test]
    fn a_sketch_feel_keeps_the_size_aedan_saw() {
        let k =
            SandKind::from_sketch(&SketchFeel { size: 0.0, mix: 1.0, corners: 0.5, grip: 0.4, roll: 0.2, bounce: 0.3 });
        assert!((k.size - 9.6).abs() < 1e-3); // 3.2 px in the sketch's 360 box, x 3
        assert!((k.mix - 2.2f32.det_powf(2.0)).abs() < 1e-3);
        assert_eq!((k.corners, k.grip, k.rolling, k.bounce), (0.5, 0.4, 0.2, 0.3));
    }

    #[test]
    fn sizes_stay_in_the_mix_and_never_below_a_pixel() {
        let k = SandKind { size: 1.5, mix: 10.0, ..SandKind::preset(Preset::BeachSand) };
        for i in 0..1000 {
            let s = k.pick_size(i as f32 / 999.0);
            assert!((1.0..=1.5 * 10f32.sqrt() + 1e-4).contains(&s), "{s}");
        }
    }

    #[test]
    fn mended_kinds_are_in_range() {
        let b = SandKind::preset(Preset::BeachSand);
        let m = |k: SandKind| k.mended();
        assert_eq!(m(SandKind { size: f32::NAN, ..b }).size, 3.0);
        assert_eq!(m(SandKind { size: 0.0, ..b }).size, 1.0);
        assert_eq!(m(SandKind { size: 500.0, ..b }).size, 100.0);
        assert_eq!(m(SandKind { grip: 9.0, ..b }).grip, 1.0);
        assert_eq!(m(SandKind { rolling: -1.0, ..b }).rolling, 0.0);
        assert_eq!(m(SandKind { bounce: 1.0, ..b }).bounce, 0.85);
        assert_eq!(m(SandKind { mix: 0.5, ..b }).mix, 1.0);
        assert_eq!(m(SandKind { mix: 50.0, ..b }).mix, 10.0);
    }
}
