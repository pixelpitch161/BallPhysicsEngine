//! What a squad does (stage c): one fixed habit per kind. Every squad thinks with the battle as the last step left
//! it, so the order squads think in never matters.

use bpe_core::maths::Maths;

use crate::Kind;
use crate::battle::{Battle, DT, Squad, SquadState, turn_towards};
use crate::setup::EDGE;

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
    if q.alive == 0 || q.state == SquadState::Run {
        // Runners never come back; their fighters run on their own.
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
    if b.setup().can_run_away && best.is_some() && q.started > 1 && (q.alive as f32) < q.started as f32 * 0.34 {
        // Down to about a third with an enemy still on the field: run straight away from the nearest one, for good.
        // With no enemy left (an arrow still in flight can bring a winner that low) it holds.
        q.state = SquadState::Run;
        if let Some((i, _)) = best {
            let o = b.squads[i].middle;
            q.run_angle = (q.middle.1 - o.1).det_atan2(q.middle.0 - o.0);
        }
        return out;
    }
    q.target = best.map(|(i, _)| i as u32);
    let Some((best, bd)) = best else {
        q.state = SquadState::Hold;
        return out;
    };
    let mut goal = b.squads[best].middle;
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
            back_away(q, from, k.speed, b.setup().field);
            return out;
        }
        if bd < k.range.unwrap_or(0.0) {
            q.state = SquadState::Shoot;
            speed = 0.0;
        } else {
            q.state = SquadState::Advance;
        }
    } else if q.kind == Kind::Riders {
        // Pick a target: archers first, then squads already fighting; ready spearmen last.
        let mut pick: Option<(usize, f32)> = None;
        for (i, o) in foes() {
            let mut score = dist(o.middle, q.middle);
            if o.kind == Kind::Archers {
                score -= 120.0;
            }
            if o.state == SquadState::Fight {
                score -= 70.0;
            } else if o.kind == Kind::Spearmen {
                score += 160.0;
            }
            if pick.is_none_or(|(_, best)| score < best) {
                pick = Some((i, score));
            }
        }
        let t = pick.map_or(best, |(i, _)| i);
        let tq = &b.squads[t];
        q.target = Some(t as u32);
        let bd = dist(tq.middle, q.middle);
        goal = tq.middle;
        if q.cornered && bd > 95.0 {
            q.cornered = false;
        }
        if q.state == SquadState::Charge && q.charging == Some(t as u32) {
            // A charge is kept until the target changes.
        } else if tq.kind == Kind::Spearmen && tq.state != SquadState::Fight {
            // Nothing better than the front of ready spearmen: wait, and give ground if they come on.
            q.state = SquadState::Wait;
            if bd < 55.0 && !q.cornered {
                back_away(q, tq.middle, k.speed * 0.5, b.setup().field);
                return out;
            }
            speed = 0.0;
        } else if tq.kind == Kind::Archers {
            q.state = SquadState::Charge;
            q.charging = Some(t as u32);
        } else {
            let (fy, fx) = tq.facing.det_sin_cos();
            let (rx, ry) = (q.x - tq.middle.0, q.y - tq.middle.1);
            if rx * fx + ry * fy > 8.0 && bd > 26.0 {
                // In front of a busy squad: go round to a point beside and behind it, then charge.
                let side = if rx * -fy + ry * fx >= 0.0 { 1.0 } else { -1.0 };
                goal = (
                    (tq.middle.0 - fy * side * 62.0 - fx * 14.0).clamp(12.0, 258.0),
                    (tq.middle.1 + fx * side * 62.0 - fy * 14.0).clamp(10.0, 470.0),
                );
                q.state = SquadState::GoRound;
                if dist(goal, (q.x, q.y)) < 16.0 {
                    q.state = SquadState::Charge;
                    q.charging = Some(t as u32);
                }
            } else {
                q.state = SquadState::Charge;
                q.charging = Some(t as u32);
            }
        }
    } else {
        q.state = SquadState::Advance;
    }
    walk(q, goal, speed, b.setup().field);
    out
}

/// The squad's anchor backs straight away from `from` at `speed`, kept on the field, turning to face away. A squad
/// that can hardly move for half a second is cornered.
fn back_away(q: &mut Squad, from: (f32, f32), speed: f32, field: (f32, f32)) {
    let (dx, dy) = (q.x - from.0, q.y - from.1);
    let d = (dx * dx + dy * dy).sqrt();
    let d = if d > 0.0 { d } else { 1.0 };
    let (ox, oy) = (q.x, q.y);
    q.x = (q.x + dx / d * speed * DT).clamp(EDGE, field.0 - EDGE);
    q.y = (q.y + dy / d * speed * DT).clamp(EDGE, field.1 - EDGE);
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
fn walk(q: &mut Squad, goal: (f32, f32), speed: f32, field: (f32, f32)) {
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
    q.x = q.x.clamp(EDGE, field.0 - EDGE);
    q.y = q.y.clamp(EDGE, field.1 - EDGE);
}
