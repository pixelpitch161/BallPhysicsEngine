//! What a fighter does (stage d), on its own under its squad's intent: it learns which way its squad faces in its
//! own time, looks for an enemy of its own, lunges and strikes, shoots, walks to its place, and moves on legs with
//! weight (a horse can't step sideways). Every fighter acts on the battle as the squads' thinking left it; its deed
//! is its whole new self, written after every fighter has acted, plus what it does to others.
//!
//! The rules are the sketch's `actOwn` (`docs/superpowers/plans/army-mode/own-fighters-sketch-sim.js`).

use bpe_core::maths::Maths;

use crate::battle::{
    Arrow, Battle, DT, Fighter, KNOCK_FADE, Squad, SquadState, Strike, ang_diff, dist, later, mix, slot, turn_towards,
};
use crate::luck::{For, luck};
use crate::pick::pick;
use crate::strikes::strike_odds;
use crate::{Kind, LUNGE, Side};

/// An enemy this close makes the fighter's squad count as in contact (fighting).
pub(crate) const CONTACT: f32 = 13.0;

/// What a strike or an arrow does to the fighter it lands on: the health it takes, the knock (units a second, along
/// the blow) and how long it staggers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hit {
    pub on: u32,
    pub takes: i32,
    pub knock: (f32, f32),
    pub stagger: f32,
}

/// What one fighter did this step: its new self, and what it did beyond itself.
pub(crate) struct Deed {
    pub me: Fighter,
    /// An enemy was within [`CONTACT`].
    pub contact: bool,
    /// A strike that landed.
    pub hit: Option<Hit>,
    /// A rider's head-on charge into spears hurt the rider (2 health).
    pub backfired: bool,
    /// An arrow it loosed.
    pub arrow: Option<Arrow>,
    /// The strike it settled, for the drawing's sparks.
    pub strike: Option<Strike>,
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

fn length(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

/// Fighter `i` (alive) acts on step `n`. `on` is how many fighters had each fighter as their enemy last step.
pub(crate) fn act(b: &Battle, on: &[u16], i: usize, n: u32) -> Deed {
    let q = &b.squads[b.fighters[i].squad as usize];
    let mut deed = Deed { me: b.fighters[i], contact: false, hit: None, backfired: false, arrow: None, strike: None };
    let me = &mut deed.me;
    let k = me.kind.values();
    if q.state == SquadState::Run {
        // Straight off the field, faster than they came, with none of a fighter's own ways.
        let (sin, cos) = q.run_angle.det_sin_cos();
        me.facing = q.run_angle;
        me.x += cos * k.speed * 1.2 * DT;
        me.y += sin * k.speed * 1.2 * DT;
        (me.lunge_left, me.aim_left, me.mark, me.foe, me.lunge_at, me.at_rest) = (0.0, 0.0, None, None, None, false);
        return deed;
    }
    let draw = |what| luck(b.setup().luck, n, i as u32, what);
    let o = q.order;
    let archer = me.kind == Kind::Archers;
    let top = k.speed * me.pace;
    me.stun = (me.stun - DT).max(0.0);
    if n >= me.see_at {
        me.see_at = later(n, 0.15 + me.wit);
        me.known_facing = q.facing;
    }
    // Who is close: the nearest enemy (contact, and for archers, anyone crowding them).
    let near = nearest_enemy(b, me.side, me.x, me.y, if archer { 24.0 } else { 14.0 });
    deed.contact = near.is_some_and(|(_, d)| d < CONTACT);
    let shooter = archer && q.state == SquadState::Shoot;
    let busy = matches!(q.state, SquadState::GoRound | SquadState::KeepAway | SquadState::Wait);
    // How far it will leave its place to get at someone.
    let mut sight = mix(75.0, 14.0, o) + if me.kind == Kind::Riders { 10.0 } else { 0.0 };
    if q.state == SquadState::Fight {
        sight = mix(80.0, 26.0, o).min(sight + me.idle * mix(18.0, 6.0, o));
    }
    if q.state == SquadState::Charge {
        sight = sight.max(30.0);
    }
    if busy {
        sight = 9.0;
    } else if shooter || q.state == SquadState::Hold {
        sight = 14.0;
    }
    if let Some(j) = me.foe {
        let e = &b.fighters[j as usize];
        if !e.alive || dist((e.x, e.y), (me.x, me.y)) > sight * 1.25 + 4.0 {
            me.foe = None;
            me.pick_at = n;
        }
    }
    if n >= me.pick_at {
        me.pick_at = later(n, 0.35 + me.wit * 0.8);
        // In the middle of a lunge it doesn't look round: the next look comes after the usual wait.
        if me.lunge_left <= 0.0 {
            (me.foe, me.look) = pick(b, on, me, sight);
        }
    }
    // The lunge runs on; halfway through, its strike is settled.
    if me.lunge_left > 0.0 {
        me.lunge_left = (me.lunge_left - DT).max(0.0);
        if !me.struck && me.lunge_left <= LUNGE * 0.5 {
            me.struck = true;
            if let Some(j) = me.lunge_at {
                let e = &b.fighters[j as usize];
                if e.alive && dist((e.x, e.y), (me.x, me.y)) <= k.reach + e.kind.values().body + 2.0 {
                    settle(b, i, j, n, &mut deed);
                }
            }
        }
    }
    let me = &mut deed.me;
    let mut want = (0.0f32, 0.0f32);
    // Where it turns to face: always decided below.
    let mut face: f32;
    let mut face_rate = k.turn;
    let side = if i & 1 == 1 { 1.0 } else { -1.0 };
    if let Some(j) = me.foe {
        let e = &b.fighters[j as usize];
        me.idle = 0.0;
        me.at_rest = false;
        (me.aim_left, me.mark) = (0.0, None);
        let (dx, dy) = (e.x - me.x, e.y - me.y);
        let fd = length(dx, dy);
        let fd = if fd > 0.0 { fd } else { 0.01 };
        let (ux, uy) = (dx / fd, dy / fd);
        let range = k.reach + e.kind.values().body;
        face = dy.det_atan2(dx);
        if fd <= range {
            me.cool -= DT;
            if me.cool <= 0.0 && me.stun <= 0.0 && me.lunge_left <= 0.0 && ang_diff(me.facing, face).abs() < 0.9 {
                me.lunge_left = LUNGE;
                me.struck = false;
                me.lunge_at = Some(j);
                me.cool = 0.5 + draw(For::StrikeWait) * 0.5 + LUNGE;
            }
            // In reach: hold the line if drilled, shift and circle if not; give a little ground when too close.
            let circle = (1.0 - o) * 2.2;
            want = (-uy * side * circle, ux * side * circle);
            if fd < range - 1.8 {
                want.0 -= ux * 5.0;
                want.1 -= uy * 5.0;
            }
        } else {
            // Close in. A friend in the way: the drilled wait behind it, the loose go round.
            let run = top * if fd > 8.0 { 1.25 } else { 1.0 };
            if !friend_in_the_way(b, i, me, (ux, uy), fd) {
                want = (ux * run, uy * run);
            } else if o < 0.75 {
                want = ((ux * 0.35 - uy * side) * run * 0.8, (uy * 0.35 + ux * side) * run * 0.8);
            } else {
                let (sx, sy) = slot(q, me.ox, me.oy);
                let (px, py) = (sx - me.x, sy - me.y);
                let sd = length(px, py);
                if sd > 0.5 {
                    let v = top.min(sd * 3.0);
                    want = (px / sd * v, py / sd * v);
                }
            }
            if fd > 16.0 && length(me.vx, me.vy) > k.speed * 0.3 {
                face = me.vy.det_atan2(me.vx);
            }
        }
    } else {
        if q.state == SquadState::Fight {
            me.idle += DT;
        } else {
            me.idle = 0.0;
        }
        let crowd =
            near.filter(|&(j, d)| archer && b.fighters[j as usize].kind != Kind::Archers && !q.cornered && d > 9.0);
        if let Some((j, nd)) = crowd {
            // An archer with someone crowding it steps back on its own, whatever the squad is doing.
            let e = &b.fighters[j as usize];
            want = ((me.x - e.x) / nd * top, (me.y - e.y) / nd * top);
            (me.aim_left, me.mark) = (0.0, None);
            me.at_rest = false;
        } else {
            want = to_my_place(q, me, n, top);
            if shooter {
                aim_and_loose(b, i, n, &mut deed);
            } else {
                // A draw is let go when its squad stops shooting.
                (deed.me.aim_left, deed.me.mark) = (0.0, None);
            }
        }
        let me = &deed.me;
        let speed = length(me.vx, me.vy);
        let mark = me.mark.filter(|_| me.aim_left > 0.0).map(|g| &b.fighters[g as usize]);
        let look = me.look.map(|l| &b.fighters[l as usize]);
        face = if let Some(g) = mark {
            (g.y - me.y).det_atan2(g.x - me.x)
        } else if speed > k.speed * 0.3 {
            face_rate = k.turn * 2.0;
            me.vy.det_atan2(me.vx)
        } else if let Some(l) = look.filter(|l| l.alive && o < 0.7 && dist((l.x, l.y), (me.x, me.y)) < 55.0) {
            (l.y - me.y).det_atan2(l.x - me.x)
        } else {
            me.known_facing
        };
    }
    let me = &mut deed.me;
    if n >= me.wander_at && o < 1.0 {
        me.wander_at = later(n, 3.0 + draw(For::WanderWait) * 4.0);
        let amp = (1.0 - o) * k.spacing * 0.8;
        me.wander = ((draw(For::WanderX) - 0.5) * 2.0 * amp, (draw(For::WanderY) - 0.5) * 2.0 * amp);
    }
    legs(me, want, face, face_rate);
    deed
}

/// Where a fighter with no enemy of its own goes: its place in the block plus its own small wander. At rest it sets
/// off only once its place is far enough off, after its own reaction time (the back ranks later than the front);
/// walking, it goes with its squad and is pulled to its place, and rests again near it once the squad stops.
fn to_my_place(q: &Squad, me: &mut Fighter, n: u32, top: f32) -> (f32, f32) {
    let k = me.kind.values();
    let (sx, sy) = slot(q, me.ox, me.oy);
    let (dx, dy) = (sx + me.wander.0 - me.x, sy + me.wander.1 - me.y);
    let d = length(dx, dy);
    let free = (1.0 - q.order) * k.spacing * 1.1;
    if me.at_rest {
        if d > 1.2 + free {
            let at = *me.start_at.get_or_insert(later(n, me.wit * (1.0 + 0.3 * me.rank as f32)));
            if n >= at {
                me.at_rest = false;
                me.start_at = None;
            }
        } else {
            me.start_at = None;
        }
    } else if d < 0.7 + free * 0.5 && !q.moving {
        // (A wait to set off left over from before it had an enemy is let go too.)
        me.at_rest = true;
        me.start_at = None;
    }
    if me.at_rest {
        return (0.0, 0.0);
    }
    let mut want = if q.moving { (q.velocity.0 * me.pace, q.velocity.1 * me.pace) } else { (0.0, 0.0) };
    let pull = (top * 1.25).min((d - free * 0.6).max(0.0) * 3.0);
    if d > 0.01 {
        want.0 += dx / d * pull;
        want.1 += dy / d * pull;
    }
    let m = length(want.0, want.1);
    let cap = top * if d > 4.0 + free { 1.25 } else { 1.05 };
    if m > cap {
        want = (want.0 * cap / m, want.1 * cap / m);
    }
    want
}

/// Whether a friend stands in the way of fighter `i` going along (`ux`, `uy`) to an enemy `fd` away: within 7
/// ahead (and short of the enemy) and 2.6 to the side.
fn friend_in_the_way(b: &Battle, i: usize, me: &Fighter, (ux, uy): (f32, f32), fd: f32) -> bool {
    b.grids[me.side as usize].near(me.x, me.y, 7.5).any(|j| {
        let m = &b.fighters[j as usize];
        let (px, py) = (m.x - me.x, m.y - me.y);
        let along = px * ux + py * uy;
        j as usize != i && along > 0.5 && along < fd.min(7.0) && (-uy * px + ux * py).abs() < 2.6
    })
}

/// Fighter `i`'s lunge at fighter `j` strikes: today's odds; landed, `j` is knocked back along the blow (9 units a
/// second, 30 for the first strike of a rider's charge, times 0.4 on a rider) and staggers; missed, the striker is
/// nudged back 3. A rider's charge that fails on spears knocks the rider back 20, staggers it and stops its horse.
/// The striker's own knock is held to [`crate::battle::KNOCK_MOST`] like any other.
fn settle(b: &Battle, i: usize, j: u32, n: u32, deed: &mut Deed) {
    let me = &mut deed.me;
    let e = &b.fighters[j as usize];
    let draw = |what| luck(b.setup().luck, n, i as u32, what);
    let front = from_the_front(e.x, e.y, e.facing, me.x, me.y);
    let first_of_a_charge = me.kind == Kind::Riders && !me.charged;
    if first_of_a_charge {
        me.charged = true;
    }
    let odds = strike_odds(me.kind, e.kind, front, first_of_a_charge);
    let (dx, dy) = (e.x - me.x, e.y - me.y);
    let d = length(dx, dy);
    let d = if d > 0.0 { d } else { 1.0 };
    let (ux, uy) = (dx / d, dy / d);
    if odds.backfires > 0.0 && draw(For::ChargeBackfires) < odds.backfires {
        deed.backfired = true;
        me.kvx -= ux * 20.0;
        me.kvy -= uy * 20.0;
        me.stun = 0.5;
        me.ride = 0.0;
        me.hold_knock();
    }
    let body = e.kind.values().body;
    let (x, y) = (e.x - ux * body, e.y - uy * body);
    if draw(For::StrikeLands) < odds.lands {
        let w = if first_of_a_charge { 30.0 } else { 9.0 } * if e.kind == Kind::Riders { 0.4 } else { 1.0 };
        deed.hit = Some(Hit { on: j, takes: odds.takes, knock: (ux * w, uy * w), stagger: 0.25 });
        deed.strike = Some(Strike { x, y, step: n, landed: true });
    } else {
        me.kvx -= ux * 3.0;
        me.kvy -= uy * 3.0;
        me.hold_knock();
        deed.strike = Some(Strike { x, y, step: n, landed: false });
    }
}

/// An archer of a shooting squad: once its wait is over and it stands nearly still, it glances at three living
/// fighters of the squad's target, takes the nearest as its mark and draws for 0.35 s; then it looses if the mark is
/// alive and within range plus 25.
fn aim_and_loose(b: &Battle, i: usize, n: u32, deed: &mut Deed) {
    let me = &mut deed.me;
    let draw = |what| luck(b.setup().luck, n, i as u32, what);
    let range = me.kind.values().range.unwrap_or(0.0) + 25.0;
    if me.aim_left > 0.0 {
        me.aim_left -= DT;
        if me.aim_left <= 0.0 {
            me.aim_left = 0.0;
            if let Some(g) = me.mark.take() {
                let g = &b.fighters[g as usize];
                let d = dist((g.x, g.y), (me.x, me.y));
                if g.alive && d <= range {
                    deed.arrow = Some(Arrow {
                        from: (me.x, me.y),
                        to: (g.x + (draw(For::ShotAimX) - 0.5) * 9.0, g.y + (draw(For::ShotAimY) - 0.5) * 9.0),
                        shot_at: n,
                        lands_at: n + ((0.45 + d / 190.0) * 60.0).ceil() as u32,
                        side: me.side,
                        shooter: i as u32,
                    });
                }
            }
        }
        return;
    }
    me.cool -= DT;
    if me.cool > 0.0 || length(me.vx, me.vy) > 2.0 {
        return;
    }
    me.cool = 1.5 + draw(For::ShotWait) * 1.1;
    let Some(t) = b.squads[me.squad as usize].target else { return };
    let living = &b.living[b.living_from[t as usize] as usize..b.living_from[t as usize + 1] as usize];
    if living.is_empty() {
        return;
    }
    let mut best: Option<(u32, f32)> = None;
    for what in [For::Glance1, For::Glance2, For::Glance3] {
        let g = living[((draw(what) * living.len() as f32) as usize).min(living.len() - 1)];
        let f = &b.fighters[g as usize];
        let d = dist((f.x, f.y), (me.x, me.y));
        if best.is_none_or(|(_, bd)| d < bd) {
            best = Some((g, d));
        }
    }
    if let Some((g, d)) = best
        && d <= range
    {
        me.mark = Some(g);
        me.aim_left = 0.35;
    }
}

/// A fighter's legs carry it towards velocity `want`. A foot soldier's velocity changes by at most 70 units a second
/// each second, and it turns to `face` at `rate`. A rider can't step sideways: it turns towards where it wants to go
/// (slower the faster it goes), speeds up at 34 and slows at 70, goes slower the more it has to turn, and only
/// shuffles (under 3 units a second) without turning. Then it moves by its velocity and its knock, and the knock
/// fades.
fn legs(me: &mut Fighter, want: (f32, f32), face: f32, rate: f32) {
    let k = me.kind.values();
    if me.kind == Kind::Riders {
        let wanted = length(want.0, want.1);
        if wanted < 3.0 {
            me.ride = (me.ride - 70.0 * DT).max(0.0);
            let (sin, cos) = me.facing.det_sin_cos();
            me.vx = cos * me.ride + want.0;
            me.vy = sin * me.ride + want.1;
            if me.ride < 4.0 {
                me.facing = turn_towards(me.facing, face, k.turn * DT);
            }
        } else {
            let way = want.1.det_atan2(want.0);
            let diff = ang_diff(me.facing, way);
            me.facing = turn_towards(me.facing, way, (3.6 - 1.9 * (me.ride / k.speed).min(1.0)) * DT);
            let goal = wanted * diff.det_cos().max(0.3);
            me.ride += (goal - me.ride).clamp(-70.0 * DT, 34.0 * DT);
            let (sin, cos) = me.facing.det_sin_cos();
            me.vx = cos * me.ride;
            me.vy = sin * me.ride;
        }
    } else {
        let (ax, ay) = (want.0 - me.vx, want.1 - me.vy);
        let am = length(ax, ay);
        let most = 70.0 * DT;
        if am > most {
            me.vx += ax / am * most;
            me.vy += ay / am * most;
        } else {
            (me.vx, me.vy) = want;
        }
        me.facing = turn_towards(me.facing, face, rate * DT);
    }
    me.x += (me.vx + me.kvx) * DT;
    me.y += (me.vy + me.kvy) * DT;
    me.kvx *= KNOCK_FADE;
    me.kvy *= KNOCK_FADE;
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
