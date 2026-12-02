//! Checks of fighters acting on their own (part C): what a watcher would notice, never who wins. The checks that
//! need only the public battle are in `tests/behaviour.rs`.

use std::f32::consts::TAU;

use bpe_core::maths::Maths;

use crate::act::Hit;
use crate::battle::{Battle, DT, KNOCK_MOST, SquadState, ang_diff, dist, slot};
use crate::dress::dress;
use crate::{Kind, LUNGE, Setup, Side, SquadSetup, setups};

/// A squad keeping its ranks at `order`.
fn squad(side: Side, kind: Kind, (x, y): (f32, f32), (wide, deep): (u32, u32), order: f32) -> SquadSetup {
    SquadSetup { order, ..SquadSetup::new(side, kind, x, y, wide, deep) }
}

fn battle(squads: Vec<SquadSetup>) -> Battle {
    Battle::new(&Setup { squads, luck: 1, ..Default::default() })
}

/// Squad `q`'s anchor and living fighters moved by (`dx`, `dy`), then counted again.
fn shift(b: &mut Battle, q: usize, (dx, dy): (f32, f32)) {
    let s = &mut b.squads[q];
    s.x += dx;
    s.y += dy;
    let (first, started) = (s.first as usize, s.started as usize);
    for f in &mut b.fighters[first..first + started] {
        f.x += dx;
        f.y += dy;
    }
    b.census();
}

/// Squad `q`'s living fighters, by number.
fn living(b: &Battle, q: usize) -> Vec<usize> {
    let s = &b.squads[q];
    (s.first as usize..(s.first + s.started) as usize).filter(|&i| b.fighters[i].alive).collect()
}

/// Where fighter `i`'s place in its squad's block is now.
fn place(b: &Battle, i: usize) -> (f32, f32) {
    let f = &b.fighters[i];
    slot(&b.squads[f.squad as usize], f.ox, f.oy)
}

/// Fighter `i` falls at once (as a blow that takes all its health would make it), and its squad closes up.
fn fell(b: &mut Battle, i: usize) {
    let n = b.step;
    let takes = b.fighters[i].health;
    b.land(&[Hit { on: i as u32, takes, knock: (0.0, 0.0), stagger: 0.0 }], n);
    b.census();
}

// ---- Each fighter's own self, from the start ----

#[test]
fn each_fighter_gets_its_own_pace_wit_and_waits() {
    let at = |luck| Battle::new(&Setup { luck, ..setups::get("spears_spears") });
    let b = at(1);
    for f in b.fighters() {
        assert!((0.88..1.12).contains(&f.pace) && (0.08..0.48).contains(&f.wit), "{f:?}");
        assert!((0.0..TAU).contains(&f.phase));
        assert!(f.pick_at <= 30 && f.wander_at <= 180);
    }
    assert!(b.fighters().iter().any(|f| f.pace != b.fighters()[0].pace), "each walks at its own pace");
    let paces = |b: &Battle| b.fighters().iter().map(|f| f.pace).collect::<Vec<_>>();
    assert_ne!(paces(&b), paces(&at(2)), "another Luck, other paces");
    assert_eq!(paces(&b), paces(&at(1)), "the same Luck, the same paces");
}

#[test]
fn a_loose_squad_starts_staggered_and_a_drilled_one_in_line() {
    let middle = |order| battle(vec![squad(Side::Blue, Kind::Riders, (135.0, 240.0), (10, 3), order)]);
    let loose = middle(0.0);
    let amp = 0.8 * 8.5;
    let off: Vec<(f32, f32)> =
        (0..30).map(|i| (loose.fighters[i].x - place(&loose, i).0, loose.fighters[i].y - place(&loose, i).1)).collect();
    assert!(off.iter().all(|o| o.0.abs() <= amp + 1e-4 && o.1.abs() <= amp + 1e-4), "{off:?}");
    assert!(off.iter().filter(|o| o.0.abs() > 0.5 || o.1.abs() > 0.5).count() > 15, "most stand off their places");
    let drilled = middle(1.0);
    assert!((0..30).all(|i| dist((drilled.fighters[i].x, drilled.fighters[i].y), place(&drilled, i)) < 1e-4));
    // A loose squad against the field's corner: every fighter still starts on the field.
    let corner = battle(vec![squad(Side::Blue, Kind::Riders, (8.0, 8.0), (10, 3), 0.0)]);
    for f in corner.fighters() {
        let body = f.kind.values().body;
        assert!(f.x >= body && f.x <= 270.0 - body && f.y >= body && f.y <= 480.0 - body, "{f:?}");
    }
}

#[test]
fn the_census_knows_width_lag_and_held() {
    let b = battle(vec![squad(Side::Blue, Kind::Spearmen, (135.0, 240.0), (9, 3), 0.9)]);
    let q = &b.squads[0];
    assert!((q.half_width - 4.0 * 5.2).abs() < 1e-4, "{}", q.half_width);
    assert_eq!(q.held, 0.0);
    assert!(q.lag < 0.5, "{}", q.lag);
}

// ---- The squad's plate ----

#[test]
fn a_wide_block_turns_its_places_slower_than_a_narrow_one() {
    // A drilled block with its enemy straight ahead, then moved round to its right: the block comes round to it.
    let turned = |wide| {
        let mut b = battle(vec![
            squad(Side::Blue, Kind::Spearmen, (135.0, 300.0), (wide, 2), 1.0),
            squad(Side::Red, Kind::Spearmen, (135.0, 60.0), (2, 2), 0.9),
        ]);
        let start = b.squads[0].facing;
        shift(&mut b, 1, (125.0, 240.0));
        b.run_to(30);
        ang_diff(start, b.squads[0].facing).abs()
    };
    let (wide, narrow) = (turned(30), turned(4));
    assert!(wide > 0.0 && narrow > wide * 2.0, "wide {wide}, narrow {narrow}");
}

#[test]
fn the_plate_waits_for_fighters_behind() {
    let march = |behind: f32| {
        let mut b = battle(vec![
            squad(Side::Blue, Kind::Spearmen, (135.0, 440.0), (10, 3), 0.9),
            squad(Side::Red, Kind::Spearmen, (135.0, 40.0), (10, 3), 0.9),
        ]);
        b.run_to(180);
        assert_eq!(b.squads[0].state, SquadState::Advance);
        // Every Blue fighter dropped `behind` units back (down the screen: Blue marches up).
        for i in living(&b, 0) {
            b.fighters[i].y += behind;
        }
        b.census();
        let from = (b.squads[0].x, b.squads[0].y);
        b.run_to(180 + 30);
        dist(from, (b.squads[0].x, b.squads[0].y))
    };
    let (free, held) = (march(0.0), march(20.0));
    assert!(held < free * 0.5, "the plate went {held} with its fighters 20 behind, {free} without");
}

// ---- The fighter ----

#[test]
fn a_lunge_at_an_enemy_that_fell_is_not_settled() {
    // A loose Blue spearman mid-lunge at a Red one that has just fallen; another Red spearman 50 off.
    let mut b = battle(vec![
        squad(Side::Blue, Kind::Spearmen, (100.0, 240.0), (1, 1), 0.0),
        squad(Side::Red, Kind::Spearmen, (106.0, 240.0), (1, 1), 0.9),
        squad(Side::Red, Kind::Spearmen, (100.0, 290.0), (1, 1), 0.9),
    ]);
    let me = &mut b.fighters[0];
    (me.lunge_left, me.struck, me.lunge_at, me.foe) = (LUNGE, false, Some(1), Some(1));
    let wit = me.wit;
    fell(&mut b, 1);
    let health = b.fighters[2].health;
    b.step();
    assert_ne!(b.fighters[0].foe, Some(1), "a fallen enemy is let go at once");
    for _ in 0..15 {
        b.step();
        assert!(b.strikes().is_empty() && b.fighters[2].health == health, "the lunge was never settled");
    }
    assert_eq!(b.fighters[0].lunge_left, 0.0, "the lunge is over");
    b.run_to(16 + ((0.35 + 0.8 * wit) / DT).ceil() as u32 + 1);
    assert_eq!(b.fighters[0].foe, Some(2), "it looked again and found the other");
}

#[test]
fn knocks_on_one_fighter_add_up_and_are_held() {
    let mut b = battle(vec![squad(Side::Blue, Kind::Spearmen, (135.0, 240.0), (2, 2), 0.9)]);
    b.run_to(3);
    let blow = Hit { on: 1, takes: 1, knock: (30.0, 0.0), stagger: 0.25 };
    b.land(&[blow, Hit { knock: (0.0, 30.0), ..blow }, blow], 3);
    let f = &b.fighters[1];
    assert!(((f.kvx * f.kvx + f.kvy * f.kvy).sqrt() - KNOCK_MOST).abs() < 1e-3, "{:?}", (f.kvx, f.kvy));
    assert_eq!((f.health, f.struck_at, f.alive), (0, Some(3), false), "three blows of 1 take 3");
    assert_eq!(f.stun, 0.25);
}

#[test]
fn a_draw_is_let_go_when_the_squad_stops_shooting() {
    // Blue archers in range of Red spearmen; one of them is drawing at a Red spearman.
    let drawing = |keep_away: bool| {
        let mut b = battle(vec![
            squad(Side::Blue, Kind::Archers, (135.0, 300.0), (6, 1), 0.45),
            squad(Side::Red, Kind::Spearmen, (135.0, 190.0), (4, 2), 0.9),
        ]);
        b.run_to(2);
        assert_eq!(b.squads[0].state, SquadState::Shoot);
        (b.fighters[0].aim_left, b.fighters[0].mark) = (0.3, Some(6));
        if keep_away {
            // The spearmen are suddenly 45 off: too near, so the archers keep away (and none is within 24).
            shift(&mut b, 1, (0.0, 65.0));
        }
        b.step();
        let f = &b.fighters[0];
        (b.squads[0].state, f.aim_left, f.mark)
    };
    let (state, aim, mark) = drawing(false);
    assert!(state == SquadState::Shoot && aim > 0.0 && mark == Some(6), "still drawing while it shoots");
    assert_eq!(drawing(true), (SquadState::KeepAway, 0.0, None));
}

// ---- What a watcher would notice (the spec's checks) ----

#[test]
fn nobody_turns_in_unison() {
    // A drilled block's enemy is moved round to its right: midway through the turn its fighters face all sorts of
    // ways, and they set off on many different steps.
    let mut b = battle(vec![
        squad(Side::Blue, Kind::Spearmen, (135.0, 300.0), (12, 4), 0.9),
        squad(Side::Red, Kind::Spearmen, (135.0, 100.0), (4, 2), 0.9),
    ]);
    shift(&mut b, 1, (120.0, 200.0));
    let mut set_off = Vec::new();
    while b.step < 36 {
        let resting: Vec<bool> = b.fighters[..48].iter().map(|f| f.at_rest).collect();
        b.step();
        for (i, was) in resting.into_iter().enumerate() {
            if was && !b.fighters[i].at_rest {
                set_off.push(b.step);
            }
        }
    }
    let facings: Vec<f32> = b.fighters[..48].iter().map(|f| ang_diff(b.squads[0].facing, f.facing)).collect();
    let spread = facings.iter().cloned().fold(f32::MIN, f32::max) - facings.iter().cloned().fold(f32::MAX, f32::min);
    assert!(spread > 0.3, "facings spread {spread}");
    set_off.sort_unstable();
    set_off.dedup();
    assert!(set_off.len() >= 4, "they set off on steps {set_off:?}");
}

#[test]
fn marching_fighters_keep_their_own_pace() {
    let mut b = battle(vec![
        squad(Side::Blue, Kind::Spearmen, (135.0, 440.0), (10, 3), 0.9),
        squad(Side::Red, Kind::Spearmen, (135.0, 40.0), (10, 3), 0.9),
    ]);
    let mut apart = 0;
    for _ in 0..240 {
        b.step();
        let speeds: Vec<f32> = b.fighters[..30].iter().map(|f| (f.vx * f.vx + f.vy * f.vy).sqrt()).collect();
        let spread = speeds.iter().cloned().fold(f32::MIN, f32::max) - speeds.iter().cloned().fold(f32::MAX, f32::min);
        if spread > 0.5 {
            apart += 1;
        }
    }
    assert!(b.squads.iter().all(|q| q.state == SquadState::Advance && q.contact == 0));
    assert!(apart > 120, "on {apart} of 240 steps the marchers' speeds were spread more than 0.5");
}

#[test]
fn an_about_turn_on_an_enemy_behind() {
    for worn in [false, true] {
        let mut b = battle(vec![
            squad(Side::Blue, Kind::Spearmen, (135.0, 240.0), (10, 4), 1.0),
            squad(Side::Red, Kind::Spearmen, (135.0, 60.0), (6, 2), 0.9),
        ]);
        if worn {
            for i in [0, 3, 7, 12, 15, 26, 31, 39] {
                b.fighters[i].alive = false;
            }
            dress(&mut b.fighters, &mut b.squads[0]);
            b.census();
        }
        // The enemy is suddenly straight behind.
        shift(&mut b, 1, (0.0, 360.0));
        let places: Vec<(usize, (f32, f32))> = living(&b, 0).into_iter().map(|i| (i, place(&b, i))).collect();
        let facing = b.squads[0].facing;
        b.step();
        assert!(ang_diff(facing, b.squads[0].facing).abs() > 3.0, "worn {worn}: it turned about on the first step");
        // A place moves by at most one spacing, plus the block's own walk in that step.
        for &(i, was) in &places {
            let moved = dist(was, place(&b, i));
            assert!(moved <= 5.2 + 13.0 * DT + 1e-3, "worn {worn}: fighter {i}'s place moved {moved}");
        }
        // Each fighter comes round on its own: it notices within 0.63 s and turns at its kind's 1.6 radians a
        // second, so the slowest faces the enemy (within 0.5) after about 2.3 s.
        b.run_to(180);
        let enemy = b.squads[1].middle;
        for i in living(&b, 0) {
            let f = &b.fighters[i];
            let off = ang_diff(f.facing, (enemy.1 - f.y).det_atan2(enemy.0 - f.x)).abs();
            assert!(off < 0.5, "worn {worn}: fighter {i} is {off} off the enemy");
        }
    }
}

#[test]
fn fighters_spread_over_enemies() {
    let mut b = battle(vec![
        squad(Side::Blue, Kind::Spearmen, (135.0, 300.0), (16, 3), 0.9),
        squad(Side::Red, Kind::Spearmen, (135.0, 180.0), (16, 3), 0.9),
    ]);
    while b.squads.iter().all(|q| q.contact == 0) {
        b.step();
        assert!(b.step < 20 * 60, "they met");
    }
    let end = b.step + 20 * 60;
    let mut mobbed = vec![0u32; b.fighters.len()];
    while b.step < end {
        b.step();
        let mut on: Vec<Vec<usize>> = vec![Vec::new(); b.fighters.len()];
        for (i, f) in b.fighters.iter().enumerate().filter(|(_, f)| f.alive) {
            if let Some(j) = f.foe.filter(|&j| b.fighters[j as usize].alive) {
                on[j as usize].push(i);
            }
        }
        for j in 0..b.fighters.len() {
            let e = &b.fighters[j];
            let idle_beside = on[j].len() >= 4
                && b.fighters.iter().enumerate().any(|(k, o)| {
                    o.alive
                        && o.side == e.side
                        && on[k].is_empty()
                        && on[j].iter().any(|&m| {
                            let f = &b.fighters[m];
                            dist((f.x, f.y), (o.x, o.y)) <= f.kind.values().reach + o.kind.values().body
                        })
                });
            mobbed[j] = if idle_beside { mobbed[j] + 1 } else { 0 };
            assert!(mobbed[j] < 60, "fighter {j} has had four on it for a second at step {}", b.step);
        }
    }
}

#[test]
fn ranks_close_up_after_a_front_rank_fighter_falls() {
    let mut b = battle(vec![squad(Side::Blue, Kind::Spearmen, (135.0, 240.0), (8, 4), 0.9)]);
    b.run_to(60);
    let gap = place(&b, 3);
    fell(&mut b, 3);
    b.run_to(60 + 120);
    let filled = living(&b, 0).into_iter().any(|i| dist((b.fighters[i].x, b.fighters[i].y), gap) < 0.5 * 5.2);
    assert!(filled, "someone stands in the fallen fighter's place");
}

#[test]
fn nobody_is_crushed_through() {
    let mut b = battle(vec![
        squad(Side::Blue, Kind::Spearmen, (135.0, 320.0), (12, 6), 0.9),
        squad(Side::Red, Kind::Spearmen, (135.0, 160.0), (12, 6), 0.9),
    ]);
    while b.squads.iter().all(|q| q.contact == 0) {
        b.step();
        assert!(b.step < 20 * 60, "they met");
    }
    let (start, end) = (b.step + 60, b.step + 20 * 60);
    while b.step < end {
        b.step();
        if b.step < start {
            continue;
        }
        b.build_grids();
        for (i, f) in b.fighters.iter().enumerate().filter(|(_, f)| f.alive) {
            for g in &b.grids {
                for j in g.near(f.x, f.y, 5.0).filter(|&j| j as usize > i) {
                    let o = &b.fighters[j as usize];
                    let d = dist((f.x, f.y), (o.x, o.y));
                    let least = 0.45 * (f.kind.values().body + o.kind.values().body);
                    assert!(d >= least, "fighters {i} and {j} are {d} apart at step {}", b.step);
                }
            }
        }
        if b.step.is_multiple_of(60) {
            for q in 0..2 {
                let s = &b.squads[q];
                let (sin, cos) = s.facing.det_sin_cos();
                let ahead = |pick: &dyn Fn(u32) -> bool| {
                    let ids: Vec<usize> = living(&b, q).into_iter().filter(|&i| pick(b.fighters[i].rank)).collect();
                    let sum: f32 = ids.iter().map(|&i| cos * b.fighters[i].x + sin * b.fighters[i].y).sum();
                    (sum / ids.len().max(1) as f32, ids.len())
                };
                let ((front, nf), (rear, nr)) = (ahead(&|r| r == 0), ahead(&|r| r >= 3));
                assert!(nf == 0 || nr == 0 || front > rear, "squad {q}: the rear ranks pushed through at {}", b.step);
            }
        }
    }
}

#[test]
fn riders_are_horses() {
    let mut b = battle(vec![
        squad(Side::Blue, Kind::Riders, (135.0, 420.0), (4, 3), 0.6),
        squad(Side::Red, Kind::Spearmen, (80.0, 120.0), (8, 3), 0.9),
        squad(Side::Red, Kind::Archers, (200.0, 150.0), (8, 2), 0.45),
    ]);
    let riders: Vec<usize> = living(&b, 0);
    for _ in 0..30 * 60 {
        let before: Vec<_> = riders.iter().map(|&i| b.fighters[i]).collect();
        b.step();
        for (&i, was) in riders.iter().zip(&before) {
            let f = &b.fighters[i];
            if !was.alive || !f.alive {
                continue;
            }
            let turn = ang_diff(was.facing, f.facing).abs();
            assert!(turn <= 3.6 * DT + 1e-4, "rider {i} turned {turn} in step {}", b.step);
            let (sin, cos) = was.facing.det_sin_cos();
            let across = (-sin * f.vx + cos * f.vy).abs();
            assert!(across < 3.0 + 1e-3, "rider {i} went sideways at {across} in step {}", b.step);
        }
    }
}

#[test]
fn the_dial_changes_how_far_fighters_stray() {
    let stray = |order| {
        let mut b = battle(vec![
            squad(Side::Blue, Kind::Archers, (135.0, 450.0), (10, 3), order),
            squad(Side::Red, Kind::Spearmen, (135.0, 30.0), (4, 2), 0.9),
        ]);
        b.run_to(6 * 60);
        assert_eq!(b.squads[0].state, SquadState::Advance);
        let ids = living(&b, 0);
        ids.iter().map(|&i| dist((b.fighters[i].x, b.fighters[i].y), place(&b, i))).sum::<f32>() / ids.len() as f32
    };
    let (loose, middling, drilled) = (stray(0.0), stray(0.5), stray(1.0));
    assert!(loose > middling && middling > drilled, "0 %: {loose}, 50 %: {middling}, 100 %: {drilled}");
}
