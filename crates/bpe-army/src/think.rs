//! What a squad does (stage c): one fixed habit per kind. Every squad thinks with the battle as the last step left
//! it, so the order squads think in never matters.

use std::f32::consts::{PI, TAU};

use bpe_core::maths::Maths;

use crate::Kind;
use crate::battle::{Battle, DT, Squad, SquadState, ang_diff, dist, mix, turn_towards};
use crate::dress::depth_now;
use crate::setup::EDGE;

/// What thinking changed: the squad's new self, whether its riders' charges start again, and whether it turned
/// about (its fighters are then mirrored and closed up when the thought lands).
pub(crate) struct Thought {
    pub squad: Squad,
    pub fresh_charges: bool,
    pub about: Option<About>,
}

/// A squad that turned about, and its block as it was when it decided: how deep its living fighters stand, and
/// how many files it had.
pub(crate) struct About {
    pub deep: u32,
    pub files: u32,
}

/// Squad `n` thinks.
pub(crate) fn think(b: &Battle, n: usize) -> Thought {
    let q = &b.squads[n];
    let mut out = Thought { squad: q.clone(), fresh_charges: false, about: None };
    out.squad.moving = false;
    out.squad.velocity = (0.0, 0.0);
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
    out.about = walk(b, q, goal, speed);
    out
}

/// The squad's anchor backs straight away from `from` at `speed`, kept on the field, still facing the threat (it
/// turns to it at 1.2 radians a second): its fighters turn and walk, and face the enemy again when they stop. A
/// squad that can hardly move for half a second is cornered.
fn back_away(q: &mut Squad, from: (f32, f32), speed: f32, field: (f32, f32)) {
    let (dx, dy) = (q.x - from.0, q.y - from.1);
    let d = (dx * dx + dy * dy).sqrt();
    let d = if d > 0.0 { d } else { 1.0 };
    let (ox, oy) = (q.x, q.y);
    q.x = (q.x + dx / d * speed * DT).clamp(EDGE, field.0 - EDGE);
    q.y = (q.y + dy / d * speed * DT).clamp(EDGE, field.1 - EDGE);
    q.facing = turn_towards(q.facing, (from.1 - q.y).det_atan2(from.0 - q.x), 1.2 * DT);
    q.moving = true;
    q.velocity = ((q.x - ox) / DT, (q.y - oy) / DT);
    if dist((ox, oy), (q.x, q.y)) < speed * DT * 0.35 {
        q.stuck += DT;
        if q.stuck > 0.5 {
            q.cornered = true;
        }
    } else {
        q.stuck = 0.0;
    }
}

/// The squad's places walk towards `goal` at `speed`, coming round to face the way they walk. Its places turn
/// slower the wider and more drilled the block is, the block slows while it turns and waits for fighters who have
/// fallen behind; a drilled block (above 0.35) wanting to face more than 2.2 radians away turns about instead. In a
/// fight its places stop pressing into the enemy and hold where its fighters are, backing up when they are pushed
/// back. Whether it turned about.
fn walk(b: &Battle, q: &mut Squad, goal: (f32, f32), speed: f32) -> Option<About> {
    let field = b.setup().field;
    let k = q.kind.values();
    let mut about = None;
    let (dx, dy) = (goal.0 - q.x, goal.1 - q.y);
    let d = (dx * dx + dy * dy).sqrt();
    if d > 1.0 {
        let want = dy.det_atan2(dx);
        let base = if q.kind == Kind::Riders { 2.4 } else { 1.4 };
        let mut diff = ang_diff(q.facing, want);
        if diff.abs() > 2.2 && q.order > 0.35 {
            let deep = depth_now(&b.fighters, q);
            if deep > 0 {
                // A worn block first takes its depth as it now is, with its anchor in the middle of it, so that no
                // place moves; then the facing flips (the rear rank becomes the front when the thought lands).
                let shift = (q.deep as f32 - deep as f32) / 2.0 * k.spacing;
                let (sin, cos) = q.facing.det_sin_cos();
                q.x += cos * shift;
                q.y += sin * shift;
                about = Some(About { deep, files: q.files });
                q.deep = deep;
                q.facing += PI;
                if q.facing > PI {
                    q.facing -= TAU;
                }
                diff = ang_diff(q.facing, want);
            }
        }
        let wheel = 2.0 * k.speed / (q.half_width + k.spacing);
        q.facing = turn_towards(q.facing, want, mix(base * 1.6, base.min(wheel), q.order) * DT);
        let mut sp = speed
            * 0.92
            * mix(1.0, 0.25 + 0.75 * diff.det_cos().max(0.0), q.order)
            * (1.0 - (q.lag - 5.0) / 14.0).clamp(0.3, 1.0);
        if q.state == SquadState::Fight {
            sp = speed * (1.0 - (q.held - 1.0) / 2.0).clamp(0.0, 1.0);
            if q.held > 3.0 {
                let back = (k.speed * 0.5).min((q.held - 3.0) * 2.0) * DT;
                let (sin, cos) = q.facing.det_sin_cos();
                q.x -= cos * back;
                q.y -= sin * back;
            }
        }
        let s = d.min(sp * DT);
        let (sin, cos) = want.det_sin_cos();
        q.x += cos * s;
        q.y += sin * s;
        if s > 0.02 {
            q.moving = true;
            q.velocity = (cos * s / DT, sin * s / DT);
        }
    }
    q.x = q.x.clamp(EDGE, field.0 - EDGE);
    q.y = q.y.clamp(EDGE, field.1 - EDGE);
    about
}
