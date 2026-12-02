//! Arrows land (stage g): each arrow due this step comes down on the nearest living enemy within 4.5 of where it
//! falls, if any, and hits by chance. Arrows never hit their own side.

use crate::Kind;
use crate::act::{Hit, nearest_enemy};
use crate::battle::Battle;
use crate::luck::{For, luck};

/// How near to where an arrow falls a fighter must be for it to come down on them.
const NEAR: f32 = 4.5;

/// The hits of every arrow due on step `n`, in the order they were shot: 1 health each, with no knock or stagger.
/// Needs the grids of where fighters stand now.
pub(crate) fn arrow_hits(b: &Battle, n: u32) -> Vec<Hit> {
    b.arrows
        .iter()
        .filter(|w| w.lands_at <= n)
        .filter_map(|w| {
            let (j, _) = nearest_enemy(b, w.side, w.to.0, w.to.1, NEAR)?;
            let chance = if b.fighters[j as usize].kind == Kind::Spearmen { 0.3 } else { 0.55 };
            (luck(b.setup().luck, n, w.shooter, For::ArrowLands) < chance).then_some(Hit {
                on: j,
                takes: 1,
                knock: (0.0, 0.0),
                stagger: 0.0,
            })
        })
        .collect()
}
