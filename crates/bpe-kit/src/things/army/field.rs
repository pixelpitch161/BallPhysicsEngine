//! The field an Army scene's battle is fought on, and how it sits in the world.
//!
//! `bpe-army` works in field units: one screen of field is 270 wide and 480 tall, origin at the
//! field's top-left corner, y down. The world (every scene's units: the pixels of a 1080 x 1920
//! video, origin at the picture's middle, y down) is 4 times bigger. The Battle card's **Field
//! size** says how many screens across (and down) the field is: 1 is exactly one 1080 x 1920
//! screen, 4 is four screens across and four down. The field's middle is always the world's middle,
//! so a squad keeps its place when the field grows.

use bpe_army::Kind;
use bpe_core::{Resolved, Scene, Settings, SlotId, ThingId};
use glam::Vec2;

use crate::modules::army::BattleCard;

/// World units in one field unit.
pub const SCALE: f32 = 4.0;

/// One screen of field in field units.
pub const SCREEN: Vec2 = Vec2::new(bpe_army::FIELD.0, bpe_army::FIELD.1);

/// The Field size a scene can have, in screens across.
pub const SCREENS: (f32, f32) = (1.0, 10.0);

/// How near an edge the battle lets a squad's middle stand (field units): `bpe-army`'s
/// `Setup::mended` holds every middle this far in, so [`Field::fit`] does too.
pub const EDGE: f32 = 8.0;

/// A field of some number of screens across and down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    /// How many screens across (and down) it is, [`SCREENS`] (a number outside them is held to them, one that
    /// isn't a number is 1).
    pub screens: f32,
}

impl Default for Field {
    fn default() -> Self {
        Field::ONE
    }
}

impl Field {
    /// One screen: the video's 1080 x 1920 pixels.
    pub const ONE: Field = Field { screens: 1.0 };

    /// A field `screens` screens across, held to [`SCREENS`].
    pub fn screens(screens: f32) -> Field {
        Field { screens: if screens.is_finite() { screens.clamp(SCREENS.0, SCREENS.1) } else { 1.0 } }
    }

    /// The field of an Army scene, from its Battle card as it is saved (one screen when it has none).
    pub fn of_scene(scene: &Scene) -> Field {
        let card = scene.card(ThingId::ROOT, SlotId::Battle).map(|c| BattleCard::from_params(&c.params));
        Field::screens(card.unwrap_or_default().field_size)
    }

    /// The field of a resolved Army scene, from its Battle card.
    pub fn of_resolved(resolved: &Resolved) -> Field {
        let root = resolved.things.get(&ThingId::ROOT);
        let card = root.and_then(|r| r.slots.get(&SlotId::Battle)).map(|c| BattleCard::from_params(&c.params));
        Field::screens(card.unwrap_or_default().field_size)
    }

    /// Its size in field units.
    pub fn size(self) -> Vec2 {
        SCREEN * Field::screens(self.screens).screens
    }

    /// Its size in world units.
    pub fn world(self) -> Vec2 {
        self.size() * SCALE
    }

    /// The world's place of its top-left corner.
    fn corner(self) -> Vec2 {
        -self.world() / 2.0
    }

    /// A world place in field units.
    pub fn to_field(self, world: Vec2) -> Vec2 {
        (world - self.corner()) / SCALE
    }

    /// A field place in world units.
    pub fn to_world(self, field: Vec2) -> Vec2 {
        field * SCALE + self.corner()
    }

    /// Where a squad placed at `at` (field units) stands so that the whole block is on the field:
    /// moved in from any edge it would reach past (and never nearer one than [`EDGE`], as the battle
    /// has it), or put in the field's middle along a side it is too big for. A place that isn't a
    /// number goes to the middle.
    pub fn fit(self, kind: Kind, wide: u32, deep: u32, at: Vec2) -> Vec2 {
        let half = half_extent(kind, wide, deep);
        let size = self.size();
        let along = |p: f32, h: f32, size: f32| {
            let h = h.max(EDGE);
            if !p.is_finite() || h * 2.0 >= size { size / 2.0 } else { p.clamp(h, size - h) }
        };
        Vec2::new(along(at.x, half.x, size.x), along(at.y, half.y, size.y))
    }
}

/// How far a squad of `kind`, `wide` across and `deep` ranks, reaches from its middle (field
/// units), laid out facing straight up or down: across x, ranks along y, to the far edge of its
/// outer fighters' bodies.
pub fn half_extent(kind: Kind, wide: u32, deep: u32) -> Vec2 {
    let v = kind.values();
    let (wide, deep) = (wide.clamp(1, bpe_army::MAX_WIDE), deep.clamp(1, bpe_army::MAX_DEEP));
    Vec2::new((wide - 1) as f32 / 2.0 * v.spacing + v.body, (deep - 1) as f32 / 2.0 * v.spacing + v.body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Vec2, b: Vec2) -> bool {
        (a - b).length() < 1e-4
    }

    const ONE: Field = Field::ONE;
    const FIELD: Vec2 = SCREEN;

    fn fit(kind: Kind, wide: u32, deep: u32, at: Vec2) -> Vec2 {
        ONE.fit(kind, wide, deep, at)
    }

    #[test]
    fn fit_keeps_the_block_on_the_field() {
        // A lone fighter stands no nearer an edge than the battle lets it.
        assert!(near(fit(Kind::Spearmen, 1, 1, Vec2::ZERO), Vec2::new(8.0, 8.0)));
        // Half extents 4 x 5.2 + 2.2 = 23.0 and 1 x 5.2 + 2.2 = 7.4 (so 8 from the bottom).
        assert!(near(fit(Kind::Spearmen, 9, 3, FIELD), Vec2::new(247.0, 472.0)));
        assert!(near(fit(Kind::Spearmen, 9, 3, Vec2::new(100.0, 200.0)), Vec2::new(100.0, 200.0)));
        // Too wide for the field: in the middle across. 50 ranks of riders reach 211.35 each way.
        assert!(near(fit(Kind::Riders, 100, 50, Vec2::new(3.0, 470.0)), Vec2::new(135.0, 268.65)));
        // Wide 0 is taken as 1; nonsense goes to the middle.
        assert!(near(fit(Kind::Archers, 0, 0, Vec2::new(-5.0, 600.0)), Vec2::new(8.0, 472.0)));
        assert!(near(fit(Kind::Archers, 1, 1, Vec2::new(f32::NAN, 10.0)), Vec2::new(135.0, 10.0)));
    }

    #[test]
    fn a_fitted_squad_stands_where_the_battle_puts_it() {
        use bpe_army::{Battle, Setup, Side, SquadSetup};
        let places = [Vec2::ZERO, FIELD, Vec2::new(3.0, 240.0), Vec2::new(266.0, 2.0), Vec2::new(135.0, 479.0)];
        let sizes = [(Kind::Spearmen, 1, 1), (Kind::Archers, 12, 1), (Kind::Riders, 2, 2), (Kind::Spearmen, 30, 9)];
        let mut squads = Vec::new();
        for at in places {
            for (kind, wide, deep) in sizes {
                let p = fit(kind, wide, deep, at);
                squads.push(SquadSetup { side: Side::Blue, kind, x: p.x, y: p.y, wide, deep });
            }
        }
        let setup = Setup { squads: squads.clone(), luck: 1, ..Default::default() };
        let battle = Battle::new(&setup);
        for (mine, theirs) in squads.iter().zip(&battle.setup().squads) {
            assert_eq!((mine.x, mine.y), (theirs.x, theirs.y), "{mine:?}");
        }
    }

    #[test]
    fn the_field_is_one_screen_of_the_world() {
        assert!(near(ONE.to_world(Vec2::ZERO), Vec2::new(-540.0, -960.0)));
        assert!(near(ONE.to_world(FIELD), Vec2::new(540.0, 960.0)));
        assert!(near(ONE.to_field(Vec2::ZERO), FIELD / 2.0));
        let p = Vec2::new(123.5, -77.25);
        assert!(near(ONE.to_world(ONE.to_field(p)), p));
    }

    #[test]
    fn a_bigger_field_grows_from_the_worlds_middle() {
        let three = Field::screens(3.0);
        assert!(near(three.size(), Vec2::new(810.0, 1440.0)) && near(three.world(), Vec2::new(3240.0, 5760.0)));
        assert!(near(three.to_world(Vec2::ZERO), Vec2::new(-1620.0, -2880.0)));
        assert!(near(three.to_field(Vec2::ZERO), three.size() / 2.0));
        let p = Vec2::new(1500.0, -2700.0);
        assert!(near(three.to_world(three.to_field(p)), p));
        // A world place keeps its place: one screen's middle is the big field's middle.
        assert!(near(three.to_world(three.size() / 2.0), ONE.to_world(FIELD / 2.0)));
        // A squad fits anywhere on it, and is moved in only at its edges.
        assert!(near(three.fit(Kind::Spearmen, 9, 3, Vec2::new(700.0, 1300.0)), Vec2::new(700.0, 1300.0)));
        assert!(near(three.fit(Kind::Spearmen, 9, 3, Vec2::new(900.0, 1500.0)), Vec2::new(810.0 - 23.0, 1432.0)));
        // Sizes outside 1 to 10 are held to them; one that isn't a number is 1.
        assert_eq!(Field::screens(0.2), ONE);
        assert_eq!(Field::screens(40.0).screens, 10.0);
        assert_eq!(Field::screens(f32::NAN), ONE);
        assert!(near(Field::screens(10.0).size(), Vec2::new(bpe_army::MAX_FIELD.0, bpe_army::MAX_FIELD.1)));
    }

    #[test]
    fn a_fitted_squad_on_a_big_field_stands_where_the_battle_puts_it() {
        use bpe_army::{Battle, Setup, Side, SquadSetup};
        let big = Field::screens(2.5);
        let places = [Vec2::ZERO, big.size(), Vec2::new(600.0, 30.0), Vec2::new(3.0, 1100.0)];
        let squads: Vec<SquadSetup> = places
            .iter()
            .map(|&at| {
                let p = big.fit(Kind::Archers, 20, 4, at);
                SquadSetup { side: Side::Red, kind: Kind::Archers, x: p.x, y: p.y, wide: 20, deep: 4 }
            })
            .collect();
        let field = (big.size().x, big.size().y);
        let battle = Battle::new(&Setup { squads: squads.clone(), field, ..Default::default() });
        for (mine, theirs) in squads.iter().zip(&battle.setup().squads) {
            assert_eq!((mine.x, mine.y), (theirs.x, theirs.y), "{mine:?}");
        }
    }
}
