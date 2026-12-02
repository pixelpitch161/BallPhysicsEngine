//! A setup: the squads placed on the field before a battle, the Luck, and whether squads can run away.

use bpe_core::maths::Maths;

use crate::{DOWN, FIELD, Kind, MAX_DEEP, MAX_FIELD, MAX_WIDE, MIN_FIELD, Side, UP};

/// One squad as it is placed: its side and kind, where its middle stands (field units) and its block's size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SquadSetup {
    pub side: Side,
    pub kind: Kind,
    /// Where the squad's middle stands, in field units from the field's top-left corner.
    pub x: f32,
    pub y: f32,
    /// Fighters across.
    pub wide: u32,
    /// Ranks.
    pub deep: u32,
    /// How tightly it keeps its ranks (Keeps ranks): 0 is every fighter for themselves, 1 drilled. It scales how
    /// far a fighter strays from its place, how far it goes for an enemy and how much it shifts about.
    pub order: f32,
}

impl SquadSetup {
    /// A squad of `kind` for `side` with its middle at (`x`, `y`), `wide` across and `deep` ranks, keeping its ranks
    /// as tightly as its kind does to start ([`crate::KindValues::order`]).
    pub fn new(side: Side, kind: Kind, x: f32, y: f32, wide: u32, deep: u32) -> SquadSetup {
        SquadSetup { side, kind, x, y, wide, deep, order: kind.values().order }
    }
}

/// Everything a battle starts from. The same setup always gives the same battle.
#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    pub squads: Vec<SquadSetup>,
    /// Which of the many battles this setup could give. Any number.
    pub luck: u32,
    /// Squads down to about a third run away for good (off to start).
    pub can_run_away: bool,
    /// The field's size in field units (width, height): one screen, [`FIELD`], unless it says otherwise. Squads
    /// stand on it, fighters are kept on it, and runners are gone once past its edge.
    pub field: (f32, f32),
}

impl Default for Setup {
    fn default() -> Self {
        Setup { squads: Vec::new(), luck: 0, can_run_away: false, field: FIELD }
    }
}

/// How close to the field's edge a squad's middle may stand.
pub(crate) const EDGE: f32 = 8.0;

impl Setup {
    /// The setup made legal: the field [`MIN_FIELD`] to [`MAX_FIELD`] (a size that isn't a number is one screen,
    /// [`FIELD`]), every block at least 1 x 1 and at most [`MAX_WIDE`] x [`MAX_DEEP`], every middle a number on
    /// the field (a place that isn't a number goes to the field's middle), and every squad's order 0 to 1 (one that
    /// isn't a number is its kind's). A battle always starts from this, so no setup is ever refused.
    pub fn mended(&self) -> Setup {
        let mut s = self.clone();
        let size = |v: f32, one: f32, least: f32, most: f32| if v.is_finite() { v.clamp(least, most) } else { one };
        s.field =
            (size(s.field.0, FIELD.0, MIN_FIELD.0, MAX_FIELD.0), size(s.field.1, FIELD.1, MIN_FIELD.1, MAX_FIELD.1));
        let field = s.field;
        for q in &mut s.squads {
            q.wide = q.wide.clamp(1, MAX_WIDE);
            q.deep = q.deep.clamp(1, MAX_DEEP);
            if !q.x.is_finite() {
                q.x = field.0 / 2.0;
            }
            if !q.y.is_finite() {
                q.y = field.1 / 2.0;
            }
            q.x = q.x.clamp(EDGE, field.0 - EDGE);
            q.y = q.y.clamp(EDGE, field.1 - EDGE);
            q.order = if q.order.is_nan() { q.kind.values().order } else { q.order.clamp(0.0, 1.0) };
        }
        s
    }

    /// How many fighters the (mended) setup places.
    pub fn fighters(&self) -> u32 {
        self.mended().squads.iter().map(|q| q.wide * q.deep).sum()
    }
}

/// Each squad's facing at the start: towards the nearest squad of the other side (ties to the earlier squad), or,
/// with no enemy at all, Blue up the screen and Red down it.
pub(crate) fn facing_at_start(squads: &[SquadSetup]) -> Vec<f32> {
    squads
        .iter()
        .map(|s| {
            let mut best: Option<(f32, &SquadSetup)> = None;
            for o in squads.iter().filter(|o| o.side != s.side) {
                let (dx, dy) = (o.x - s.x, o.y - s.y);
                let d = (dx * dx + dy * dy).sqrt();
                if best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, o));
                }
            }
            match best {
                Some((_, o)) => (o.y - s.y).det_atan2(o.x - s.x),
                None if s.side == Side::Blue => UP,
                None => DOWN,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Battle, Kind, MAX_DEEP, Side};

    #[test]
    fn a_nonsense_setup_is_mended() {
        let s = Setup {
            squads: vec![
                SquadSetup { order: 7.0, ..SquadSetup::new(Side::Blue, Kind::Spearmen, f32::NAN, -9e9, 0, 5_000) },
                SquadSetup { order: f32::NAN, ..SquadSetup::new(Side::Red, Kind::Riders, 10.0, 10.0, 1, 1) },
                SquadSetup { order: -1.0, ..SquadSetup::new(Side::Red, Kind::Archers, 10.0, 10.0, 1, 1) },
            ],
            ..Default::default()
        }
        .mended();
        assert_eq!((s.squads[0].x, s.squads[0].y, s.squads[0].wide, s.squads[0].deep), (135.0, 8.0, 1, MAX_DEEP));
        // An order is 0 to 1; one that isn't a number is its kind's.
        assert_eq!(s.squads.iter().map(|q| q.order).collect::<Vec<_>>(), [1.0, 0.6, 0.0]);
        assert_eq!(s.field, FIELD);
        assert_eq!(Battle::new(&s).fighters().len(), 52);
        assert_eq!(s.fighters(), 52);
    }

    #[test]
    fn a_field_is_mended_and_middles_kept_on_it() {
        let squad = SquadSetup::new(Side::Red, Kind::Archers, 9e9, f32::NAN, 3, 2);
        let at = |field: (f32, f32)| {
            let s = Setup { squads: vec![squad], field, ..Default::default() }.mended();
            (s.field, (s.squads[0].x, s.squads[0].y))
        };
        // A field that isn't a number is one screen; a huge one is the biggest; a tiny one the smallest.
        assert_eq!(at((f32::NAN, f32::INFINITY)), (FIELD, (FIELD.0 - EDGE, FIELD.1 / 2.0)));
        assert_eq!(at((1e9, 1e9)), (MAX_FIELD, (MAX_FIELD.0 - EDGE, MAX_FIELD.1 / 2.0)));
        assert_eq!(at((0.0, -5.0)), (MIN_FIELD, (MIN_FIELD.0 - EDGE, MIN_FIELD.1 / 2.0)));
        // Four screens: the middle may stand anywhere on it.
        assert_eq!(at((1080.0, 1920.0)), ((1080.0, 1920.0), (1080.0 - EDGE, 960.0)));
    }
}
