//! The field an Army scene's battle is fought on, and how it sits in the world.
//!
//! `bpe-army` works in field units: the field is 270 wide and 480 tall, origin at its top-left
//! corner, y down. The world (every scene's units: the pixels of a 1080 x 1920 video, origin at the
//! picture's middle, y down) is 4 times bigger, so the field is exactly one 1080 x 1920 screen.

use bpe_army::Kind;
use glam::Vec2;

/// World units in one field unit.
pub const SCALE: f32 = 4.0;

/// The field's size in field units.
pub const FIELD: Vec2 = Vec2::new(bpe_army::FIELD.0, bpe_army::FIELD.1);

/// The world's place of the field's top-left corner.
const CORNER: Vec2 = Vec2::new(-540.0, -960.0);

/// A world place in field units.
pub fn to_field(world: Vec2) -> Vec2 {
    (world - CORNER) / SCALE
}

/// A field place in world units.
pub fn to_world(field: Vec2) -> Vec2 {
    field * SCALE + CORNER
}

/// How far a squad of `kind`, `wide` across and `deep` ranks, reaches from its middle (field
/// units), laid out facing straight up or down: across x, ranks along y, to the far edge of its
/// outer fighters' bodies.
pub fn half_extent(kind: Kind, wide: u32, deep: u32) -> Vec2 {
    let v = kind.values();
    let (wide, deep) = (wide.clamp(1, bpe_army::MAX_WIDE), deep.clamp(1, bpe_army::MAX_DEEP));
    Vec2::new((wide - 1) as f32 / 2.0 * v.spacing + v.body, (deep - 1) as f32 / 2.0 * v.spacing + v.body)
}

/// Where a squad placed at `at` (field units) stands so that the whole block is on the field: moved
/// in from any edge it would reach past, or put in the field's middle along a side it is too big
/// for. A place that isn't a number goes to the middle.
pub fn fit(kind: Kind, wide: u32, deep: u32, at: Vec2) -> Vec2 {
    let half = half_extent(kind, wide, deep);
    let along = |p: f32, h: f32, size: f32| {
        if !p.is_finite() || h * 2.0 >= size { size / 2.0 } else { p.clamp(h, size - h) }
    };
    Vec2::new(along(at.x, half.x, FIELD.x), along(at.y, half.y, FIELD.y))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Vec2, b: Vec2) -> bool {
        (a - b).length() < 1e-4
    }

    #[test]
    fn fit_keeps_the_block_on_the_field() {
        assert!(near(fit(Kind::Spearmen, 1, 1, Vec2::ZERO), Vec2::new(2.2, 2.2)));
        // Half extents 4 x 5.2 + 2.2 = 23.0 and 1 x 5.2 + 2.2 = 7.4.
        assert!(near(fit(Kind::Spearmen, 9, 3, FIELD), Vec2::new(247.0, 472.6)));
        assert!(near(fit(Kind::Spearmen, 9, 3, Vec2::new(100.0, 200.0)), Vec2::new(100.0, 200.0)));
        // Too wide for the field: in the middle across. 50 ranks of riders reach 211.35 each way.
        assert!(near(fit(Kind::Riders, 100, 50, Vec2::new(3.0, 470.0)), Vec2::new(135.0, 268.65)));
        // Wide 0 is taken as 1; nonsense goes to the middle.
        assert!(near(fit(Kind::Archers, 0, 0, Vec2::new(-5.0, 600.0)), Vec2::new(1.9, 478.1)));
        assert!(near(fit(Kind::Archers, 1, 1, Vec2::new(f32::NAN, 10.0)), Vec2::new(135.0, 10.0)));
    }

    #[test]
    fn the_field_is_one_screen_of_the_world() {
        assert!(near(to_world(Vec2::ZERO), Vec2::new(-540.0, -960.0)));
        assert!(near(to_world(FIELD), Vec2::new(540.0, 960.0)));
        assert!(near(to_field(Vec2::ZERO), FIELD / 2.0));
        let p = Vec2::new(123.5, -77.25);
        assert!(near(to_world(to_field(p)), p));
    }
}
