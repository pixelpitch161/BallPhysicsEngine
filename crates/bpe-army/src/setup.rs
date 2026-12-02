//! A setup: the squads placed on the field before a battle, the Luck, and whether squads can run away.

use bpe_core::maths::Maths;

use crate::{DOWN, FIELD, Kind, MAX_DEEP, MAX_WIDE, Side, UP};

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
}

/// Everything a battle starts from. The same setup always gives the same battle.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Setup {
    pub squads: Vec<SquadSetup>,
    /// Which of the many battles this setup could give. Any number.
    pub luck: u32,
    /// Squads down to about a third run away for good (off to start).
    pub can_run_away: bool,
}

/// How close to the field's edge a squad's middle may stand.
pub(crate) const EDGE: f32 = 8.0;

impl Setup {
    /// The setup made legal: every block at least 1 x 1 and at most [`MAX_WIDE`] x [`MAX_DEEP`], and every middle
    /// a number on the field (a place that isn't a number goes to the field's middle). A battle always starts from
    /// this, so no setup is ever refused.
    pub fn mended(&self) -> Setup {
        let mut s = self.clone();
        for q in &mut s.squads {
            q.wide = q.wide.clamp(1, MAX_WIDE);
            q.deep = q.deep.clamp(1, MAX_DEEP);
            if !q.x.is_finite() {
                q.x = FIELD.0 / 2.0;
            }
            if !q.y.is_finite() {
                q.y = FIELD.1 / 2.0;
            }
            q.x = q.x.clamp(EDGE, FIELD.0 - EDGE);
            q.y = q.y.clamp(EDGE, FIELD.1 - EDGE);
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
            squads: vec![SquadSetup {
                side: Side::Blue,
                kind: Kind::Spearmen,
                x: f32::NAN,
                y: -9e9,
                wide: 0,
                deep: 5_000,
            }],
            ..Default::default()
        }
        .mended();
        assert_eq!((s.squads[0].x, s.squads[0].y, s.squads[0].wide, s.squads[0].deep), (135.0, 8.0, 1, MAX_DEEP));
        assert_eq!(Battle::new(&s).fighters().len(), 50);
        assert_eq!(s.fighters(), 50);
    }
}
