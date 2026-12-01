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
    let Some((best, bd)) = best else {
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
    } else if q.kind == Kind::Archers {
        // The nearest enemy squad that isn't archers, measured to the archers' anchor.
        let mut threat: Option<((f32, f32), f32)> = None;
        for (_, o) in foes().filter(|(_, o)| o.kind != Kind::Archers) {
            let d = dist(o.middle, (q.x, q.y));
            if threat.is_none_or(|(_, td)| d < td) {
                threat = Some((o.middle, d));
            }
        }
        let td = threat.map_or(f32::MAX, |(_, td)| td);
        if q.cornered && td > 95.0 {
            q.cornered = false;
        }
        let keep_off = if q.state == SquadState::KeepAway { 78.0 } else { 50.0 };
        if let Some((from, _)) = threat
            && !q.cornered
            && td < keep_off
        {
            q.state = SquadState::KeepAway;
            back_away(q, from, k.speed);
            return out;
        }
        if bd < k.range.unwrap_or(0.0) {
            q.state = SquadState::Shoot;
            speed = 0.0;
        } else {
            q.state = SquadState::Advance;
        }
    } else {
        q.state = SquadState::Advance;
    }
    walk(q, goal, speed);
    out
}

/// The squad's anchor backs straight away from `from` at `speed`, kept on the field, turning to face away. A squad
/// that can hardly move for half a second is cornered.
fn back_away(q: &mut Squad, from: (f32, f32), speed: f32) {
    let (dx, dy) = (q.x - from.0, q.y - from.1);
    let d = (dx * dx + dy * dy).sqrt();
    let d = if d > 0.0 { d } else { 1.0 };
    let (ox, oy) = (q.x, q.y);
    q.x = (q.x + dx / d * speed * DT).clamp(EDGE, FIELD.0 - EDGE);
    q.y = (q.y + dy / d * speed * DT).clamp(EDGE, FIELD.1 - EDGE);
    q.facing = turn_towards(q.facing, (q.y - from.1).det_atan2(q.x - from.0), 3.0 * DT);
    if dist((ox, oy), (q.x, q.y)) < speed * DT * 0.35 {
        q.stuck += DT;
        if q.stuck > 0.5 {
            q.cornered = true;
        }
    } else {
        q.stuck = 0.0;
    }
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
