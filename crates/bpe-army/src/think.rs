//! What a squad does (stage c): one fixed habit per kind. Every squad thinks with the battle as the last step left
//! it, so the order squads think in never matters.

use bpe_core::maths::Maths;

use crate::battle::{Battle, DT, Squad, SquadState, turn_towards};
use crate::setup::EDGE;
use crate::{FIELD, Kind};

/// What thinking changed: the squad's new self, and whether its riders' charges start again.
pub(crate) struct Thought {
    pub squad: Squad,
    pub fresh_charges: bool,
}

fn dist(a: (f32, f32), z: (f32, f32)) -> f32 {
    let (dx, dy) = (z.0 - a.0, z.1 - a.1);
    (dx * dx + dy * dy).sqrt()
}

/// Squad `n` thinks.
pub(crate) fn think(b: &Battle, n: usize) -> Thought {
    let q = &b.squads[n];
    let mut out = Thought { squad: q.clone(), fresh_charges: false };
    if q.alive == 0 {
        return out;
    }
    let k = q.kind.values();
    // The enemy squads still on the field, and the nearest of them, middle to middle (ties to the earlier squad).
    let foes =
        || b.squads.iter().enumerate().filter(|(_, o)| o.alive > 0 && o.state != SquadState::Run && o.side != q.side);
    let mut best: Option<(usize, f32)> = None;
    for (i, o) in foes() {
        let d = dist(o.middle, q.middle);
        if best.is_none_or(|(_, bd)| d < bd) {
            best = Some((i, d));
        }
    }
    let q = &mut out.squad;
    q.target = best.map(|(i, _)| i as u32);
    let Some((best, _)) = best else {
        q.state = SquadState::Hold;
        return out;
    };
    let goal = b.squads[best].middle;
    let mut speed = k.speed;
    if q.contact > 0 {
        q.state = SquadState::Fight;
        q.quiet = 0.0;
    } else if q.state == SquadState::Fight {
        q.quiet += DT;
        if q.quiet > 0.8 {
            q.state = SquadState::Advance;
            out.fresh_charges = q.kind == Kind::Riders;
        }
    }
    if q.state == SquadState::Fight {
        // A squad in the thick of it barely moves.
        speed *= 0.22;
    } else {
        q.state = SquadState::Advance;
    }
    walk(q, goal, speed);
    out
}

/// The squad's anchor walks towards `goal` at `speed`, turning to face the way it walks.
fn walk(q: &mut Squad, goal: (f32, f32), speed: f32) {
    let (dx, dy) = (goal.0 - q.x, goal.1 - q.y);
    let d = (dx * dx + dy * dy).sqrt();
    if d > 1.0 {
        let want = dy.det_atan2(dx);
        let rate = if q.kind == Kind::Riders { 2.4 } else { 1.4 };
        q.facing = turn_towards(q.facing, want, rate * DT);
        let s = d.min(speed * DT);
        let (sin, cos) = want.det_sin_cos();
        q.x += cos * s;
        q.y += sin * s;
    }
    q.x = q.x.clamp(EDGE, FIELD.0 - EDGE);
    q.y = q.y.clamp(EDGE, FIELD.1 - EDGE);
}
