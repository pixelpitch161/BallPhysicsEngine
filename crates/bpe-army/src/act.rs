//! What a fighter does (stage d): turn, move, strike or shoot. Every fighter acts on the battle as the squads'
//! thinking left it, and its deeds are written after every fighter has acted.

use bpe_core::maths::Maths;

use crate::battle::{Arrow, Battle, DT, SquadState, slot, turn_towards};
use crate::luck::{For, luck};
use crate::strikes::strike_odds;
use crate::{Kind, Side};

/// An enemy this close makes the fighter's squad count as in contact (fighting).
pub(crate) const CONTACT: f32 = 13.0;

/// What one fighter did this step.
pub(crate) struct Deed {
    pub x: f32,
    pub y: f32,
    pub facing: f32,
    pub cool: f32,
    pub charged: bool,
    /// An enemy was within [`CONTACT`].
    pub contact: bool,
    /// A strike that landed: the foe's number and the health it takes.
    pub hit: Option<(u32, i32)>,
    /// A rider's head-on charge into spears hurt the rider.
    pub backfired: bool,
    /// An arrow it shot.
    pub arrow: Option<Arrow>,
}

/// Whether a striker at (`sx`, `sy`) stands in front of a fighter at (`x`, `y`) facing `facing`: more than 1 unit
/// ahead of the line through it, across the way it faces.
pub(crate) fn from_the_front(x: f32, y: f32, facing: f32, sx: f32, sy: f32) -> bool {
    let (sin, cos) = facing.det_sin_cos();
    cos * (sx - x) + sin * (sy - y) > 1.0
}

/// The nearest living enemy of `side` within `within` of (`x`, `y`), and how far it is. Ties go to the lower
/// fighter number.
pub(crate) fn nearest_enemy(b: &Battle, side: Side, x: f32, y: f32, within: f32) -> Option<(u32, f32)> {
    let mut best: Option<(u32, f32)> = None;
    let mut best_sq = within * within;
    for j in b.grids[side.other() as usize].near(x, y, within) {
        let o = &b.fighters[j as usize];
        let (dx, dy) = (o.x - x, o.y - y);
        let d_sq = dx * dx + dy * dy;
        if d_sq < best_sq || (d_sq == best_sq && best.is_some_and(|(k, _)| j < k)) {
            best_sq = d_sq;
            best = Some((j, 0.0));
        }
    }
    best.map(|(j, _)| (j, best_sq.sqrt()))
}

/// Fighter `i` (alive) acts on step `n`.
pub(crate) fn act(b: &Battle, i: usize, n: u32) -> Deed {
    let f = &b.fighters[i];
    let q = &b.squads[f.squad as usize];
    let k = f.kind.values();
    let mut deed = Deed {
        x: f.x,
        y: f.y,
        facing: f.facing,
        cool: f.cool,
        charged: f.charged,
        contact: false,
        hit: None,
        backfired: false,
        arrow: None,
    };
    if q.state == SquadState::Run {
        // Straight off the field, faster than they came.
        let (sin, cos) = q.run_angle.det_sin_cos();
        deed.facing = q.run_angle;
        deed.x += cos * k.speed * 1.2 * DT;
        deed.y += sin * k.speed * 1.2 * DT;
        return deed;
    }
    let search = if f.kind == Kind::Riders { 30.0 } else { 20.0 };
    let foe = nearest_enemy(b, f.side, f.x, f.y, search);
    deed.contact = foe.is_some_and(|(_, d)| d < CONTACT);
    // Archers that are shooting fight only a foe that is on top of them; a squad that is going round, keeping away
    // or waiting doesn't stop for a foe that isn't right there.
    let shooter = f.kind == Kind::Archers && q.state == SquadState::Shoot;
    let busy = matches!(q.state, SquadState::GoRound | SquadState::KeepAway | SquadState::Wait);
    let foe = foe.filter(|&(_, fd)| !(shooter && fd > 14.0) && !(busy && fd > 9.0));
    let (tx, ty) = match foe {
        Some((j, fd)) => {
            let o = &b.fighters[j as usize];
            deed.facing = turn_towards(f.facing, (o.y - f.y).det_atan2(o.x - f.x), k.turn * DT);
            if fd <= k.reach + o.kind.values().body {
                strike(b, i, j as usize, n, &mut deed);
                (f.x, f.y)
            } else {
                (o.x, o.y)
            }
        }
        None => {
            deed.facing = turn_towards(f.facing, q.facing, 4.0 * DT);
            if shooter {
                shoot(b, i, n, &mut deed);
            }
            slot(q, f.ox, f.oy)
        }
    };
    (deed.x, deed.y) = step_towards((f.x, f.y), (tx, ty), k.speed * 1.3 * DT);
    deed
}

/// Fighter `i` strikes at fighter `j` if its wait is over.
fn strike(b: &Battle, i: usize, j: usize, n: u32, deed: &mut Deed) {
    let (f, foe) = (&b.fighters[i], &b.fighters[j]);
    deed.cool -= DT;
    if deed.cool > 0.0 {
        return;
    }
    let draw = |what| luck(b.setup().luck, n, i as u32, what);
    deed.cool = 0.5 + draw(For::StrikeWait) * 0.5;
    let front = from_the_front(foe.x, foe.y, foe.facing, f.x, f.y);
    let first_of_a_charge = f.kind == Kind::Riders && !deed.charged;
    if first_of_a_charge {
        deed.charged = true;
    }
    let odds = strike_odds(f.kind, foe.kind, front, first_of_a_charge);
    if odds.backfires > 0.0 && draw(For::ChargeBackfires) < odds.backfires {
        deed.backfired = true;
    }
    if draw(For::StrikeLands) < odds.lands {
        deed.hit = Some((j as u32, odds.takes));
    }
}

/// Archer `i` shoots at a fighter of its squad's target if its wait is over.
fn shoot(b: &Battle, i: usize, n: u32, deed: &mut Deed) {
    let f = &b.fighters[i];
    deed.cool -= DT;
    if deed.cool > 0.0 {
        return;
    }
    let draw = |what| luck(b.setup().luck, n, i as u32, what);
    deed.cool = 1.5 + draw(For::ShotWait) * 1.1;
    let Some(t) = b.squads[f.squad as usize].target else { return };
    let living = &b.living[b.living_from[t as usize] as usize..b.living_from[t as usize + 1] as usize];
    if living.is_empty() {
        return;
    }
    let pick = ((draw(For::ShotAt) * living.len() as f32) as usize).min(living.len() - 1);
    let g = &b.fighters[living[pick] as usize];
    let (dx, dy) = (g.x - f.x, g.y - f.y);
    let d = (dx * dx + dy * dy).sqrt();
    if d > f.kind.values().range.unwrap_or(0.0) + 25.0 {
        return;
    }
    deed.arrow = Some(Arrow {
        from: (f.x, f.y),
        to: (g.x + (draw(For::ShotAimX) - 0.5) * 9.0, g.y + (draw(For::ShotAimY) - 0.5) * 9.0),
        shot_at: n,
        lands_at: n + ((0.45 + d / 190.0) * 60.0).ceil() as u32,
        side: f.side,
        shooter: i as u32,
    });
}

/// From `from` towards `to` by at most `most`.
fn step_towards(from: (f32, f32), to: (f32, f32), most: f32) -> (f32, f32) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let d = (dx * dx + dy * dy).sqrt();
    if d > 0.01 {
        let s = d.min(most);
        (from.0 + dx / d * s, from.1 + dy / d * s)
    } else {
        from
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DOWN, UP};

    #[test]
    fn the_front_is_the_side_a_fighter_faces() {
        let foe = |facing| (100.0, 100.0, facing); // a fighter at (100, 100)
        let front = |(x, y, facing): (f32, f32, f32), sx: f32, sy: f32| from_the_front(x, y, facing, sx, sy);
        assert!(front(foe(UP), 100.0, 90.0), "straight ahead of a fighter facing up");
        assert!(front(foe(UP), 93.0, 93.0), "ahead and to one side");
        assert!(!front(foe(UP), 100.0, 110.0), "behind");
        assert!(!front(foe(UP), 110.0, 100.0), "level with it, at its side");
        assert!(front(foe(DOWN), 100.0, 110.0) && !front(foe(DOWN), 100.0, 90.0));
    }
}
