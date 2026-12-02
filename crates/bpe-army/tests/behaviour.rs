//! What squads do: one test per rule a watcher would notice. No test says which side wins.

use bpe_army::{Battle, Kind, Setup, Side, SquadSetup, SquadState, setups};

fn dist(a: (f32, f32), z: (f32, f32)) -> f32 {
    ((a.0 - z.0) * (a.0 - z.0) + (a.1 - z.1) * (a.1 - z.1)).sqrt()
}

#[test]
fn spearmen_walk_at_the_nearest_enemy() {
    let mut b = Battle::new(&setups::get("spears_spears"));
    let gap0 = b.squads()[0].middle.1 - b.squads()[1].middle.1;
    b.run_to(120);
    let gap = b.squads()[0].middle.1 - b.squads()[1].middle.1;
    assert!(b.squads().iter().all(|q| q.state == SquadState::Advance));
    // Two squads whose places walk at 0.92 of 13 a second for 2 s, less the moment each fighter takes to set off.
    assert!((30.0..50.0).contains(&(gap0 - gap)), "{gap0} -> {gap}");
    // Straight at each other: nobody drifts sideways.
    assert!(b.squads().iter().all(|q| (q.middle.0 - 135.0).abs() < 1.0));
}

#[test]
fn bodies_never_end_up_inside_each_other() {
    // Two squads of the same side dropped on the same spot, and one enemy far away so they have somewhere to go.
    let s = |x, y, side| SquadSetup::new(side, Kind::Spearmen, x, y, 6, 3);
    let mut b = Battle::new(&Setup {
        squads: vec![s(135.0, 400.0, Side::Blue), s(135.0, 400.0, Side::Blue), s(135.0, 60.0, Side::Red)],
        luck: 1,
        can_run_away: false,
        ..Default::default()
    });
    b.run_to(180);
    let f = b.fighters();
    for i in 0..36 {
        for j in i + 1..36 {
            let d = dist((f[i].x, f[i].y), (f[j].x, f[j].y));
            // Two bodies of 2.2 that share a slot settle about 3.5 apart.
            assert!(d > 2.0, "fighters {i} and {j} are {d} apart");
        }
    }
}

#[test]
fn a_crowded_field_stays_finite_and_on_the_field() {
    // 6,000 fighters: twelve 50 x 10 blocks stacked on four spots.
    let mut squads = vec![];
    for i in 0..12 {
        let side = if i % 2 == 0 { Side::Blue } else { Side::Red };
        squads.push(SquadSetup::new(
            side,
            Kind::Spearmen,
            70.0 + 130.0 * (i % 2) as f32,
            120.0 + 240.0 * ((i / 2) % 2) as f32,
            50,
            10,
        ));
    }
    let mut b = Battle::new(&Setup { squads, luck: 1, can_run_away: false, ..Default::default() });
    assert_eq!(b.fighters().len(), 6_000);
    b.run_to(60);
    assert!(
        b.fighters().iter().all(|f| f.x.is_finite()
            && f.y.is_finite()
            && (0.0..=270.0).contains(&f.x)
            && (0.0..=480.0).contains(&f.y))
    );
}

#[test]
fn squads_that_meet_fight_and_fighters_fall() {
    let mut b = Battle::new(&setups::get("spears_spears"));
    b.run_to(15 * 60);
    assert!(b.squads().iter().all(|q| q.state == SquadState::Fight), "they have met by 15 s");
    b.run_to(25 * 60);
    assert!(!b.fallen().is_empty() && b.fallen().windows(2).all(|w| w[0].step <= w[1].step));
    assert_eq!(b.count(Side::Blue) + b.count(Side::Red) + b.fallen().len() as u32, 60);
    // The fallen are the fighters that are no longer alive, each where it fell.
    assert_eq!(b.fighters().iter().filter(|f| !f.alive).count(), b.fallen().len());
    assert!(b.fallen().iter().all(|f| f.step >= 1 && f.step <= b.step_no()));
}

#[test]
fn the_battle_is_over_when_one_side_is_gone() {
    let mut b = Battle::new(&setups::get("lone_rider"));
    while b.outcome().is_none() && b.step_no() < 9_000 {
        b.step();
    }
    let o = b.outcome().expect("it ends");
    b.run_to(b.step_no() + 300);
    assert_eq!(b.outcome(), Some(o), "the outcome never changes");
    assert!(b.squads().iter().filter(|q| q.alive > 0).all(|q| q.state == SquadState::Hold));
}

#[test]
fn nothing_to_fight_means_no_winner() {
    let lone = SquadSetup::new(Side::Red, Kind::Riders, 100.0, 100.0, 3, 3);
    for squads in [vec![], vec![lone]] {
        for luck in [0, u32::MAX] {
            let mut b = Battle::new(&Setup { squads: squads.clone(), luck, can_run_away: true, ..Default::default() });
            let before = b.fighters().to_vec();
            b.run_to(120);
            assert!(b.outcome().is_none());
            assert!(b.squads().iter().all(|q| q.state == SquadState::Hold));
            // Each fighter only wanders about its place: two wanders apart at most, plus how far from its place it
            // may stand before it sets off.
            for (a, z) in b.fighters().iter().zip(&before) {
                let (loose, spacing) = (1.0 - b.squads()[0].order, a.kind.values().spacing);
                let most = 2.0 * 2f32.sqrt() * 0.8 * loose * spacing + 1.2 + 1.1 * loose * spacing + 1.0;
                assert!(dist((a.x, a.y), (z.x, z.y)) <= most, "{:?} strayed from {:?}", (a.x, a.y), (z.x, z.y));
            }
        }
    }
}

#[test]
fn archers_stop_in_range_and_shoot() {
    let mut b = Battle::new(&setups::get("archers_archers"));
    let mut shot_at_step = None;
    while b.step_no() < 30 * 60 && shot_at_step.is_none() {
        b.step();
        if !b.arrows().is_empty() {
            shot_at_step = Some(b.step_no());
        }
    }
    assert!(shot_at_step.is_some());
    let (a, z) = (b.squads()[0].middle, b.squads()[1].middle);
    assert!(dist(a, z) <= 136.0, "they stopped once in range");
    assert!(b.squads().iter().all(|q| q.state == SquadState::Shoot));
    assert!(b.arrows().iter().all(|w| w.lands_at > w.shot_at && w.shot_at == b.step_no()));
    // Arrows come down, and some of them hit.
    b.run_to(b.step_no() + 20 * 60);
    assert!(!b.fallen().is_empty());
}

#[test]
fn archers_keep_away_then_stand_when_cornered() {
    let mut b = Battle::new(&setups::get("spears_archers"));
    let (mut shot, mut kept_away, mut fought) = (false, false, false);
    while b.outcome().is_none() && b.step_no() < 9_000 {
        b.step();
        match b.squads()[1].state {
            SquadState::Shoot => shot = true,
            SquadState::KeepAway => kept_away = true,
            SquadState::Fight => fought = true,
            _ => {}
        }
    }
    assert!(shot && kept_away && fought, "shoot {shot}, keep away {kept_away}, fight {fought}");
}

#[test]
fn arrows_never_hit_their_own_side() {
    // Blue archers shoot over Blue spearmen at Red spearmen. Until the two spear squads meet, Blue loses nobody.
    let s = |side, kind, y, wide, deep| SquadSetup::new(side, kind, 135.0, y, wide, deep);
    let mut b = Battle::new(&Setup {
        squads: vec![
            s(Side::Blue, Kind::Archers, 300.0, 12, 2),
            s(Side::Blue, Kind::Spearmen, 270.0, 10, 2),
            s(Side::Red, Kind::Spearmen, 190.0, 10, 3),
        ],
        luck: 1,
        can_run_away: false,
        ..Default::default()
    });
    let mut shots = 0;
    while b.squads()[1].state != SquadState::Fight && b.step_no() < 600 {
        b.step();
        shots += b.arrows().iter().filter(|w| w.shot_at == b.step_no()).count();
        assert_eq!(b.count(Side::Blue), 44);
    }
    assert!(shots > 0, "the archers shot over their own spearmen");
}

#[test]
fn riders_never_charge_ready_spearmen() {
    let mut b = Battle::new(&setups::get("spears_riders"));
    let mut waited = false;
    while b.outcome().is_none() && b.step_no() < 9_000 {
        b.step();
        let (spears, riders) = (&b.squads()[0], &b.squads()[1]);
        waited |= riders.state == SquadState::Wait;
        assert!(!(riders.state == SquadState::Charge && spears.state != SquadState::Fight), "step {}", b.step_no());
    }
    assert!(waited && b.outcome().is_some());
}

#[test]
fn riders_ride_down_archers() {
    let mut b = Battle::new(&setups::get("riders_archers"));
    b.run_to(30);
    assert_eq!(b.squads()[0].state, SquadState::Charge);
    let mut met = false;
    while b.step_no() < 20 * 60 && !met {
        b.step();
        met = b.squads()[0].state == SquadState::Fight;
    }
    assert!(met, "they reach the archers within 20 s");
}

#[test]
fn riders_wait_then_go_round_a_squad_that_is_busy() {
    // Blue riders stand behind Blue spearmen, straight in front of Red spearmen. While Red is ready they wait.
    // Once the spearmen are fighting they go round Red's side, and then they are in the fight.
    let s = |side, kind, y, wide| SquadSetup::new(side, kind, 135.0, y, wide, 3);
    let mut b = Battle::new(&Setup {
        squads: vec![
            s(Side::Blue, Kind::Spearmen, 300.0, 10),
            s(Side::Red, Kind::Spearmen, 200.0, 10),
            s(Side::Blue, Kind::Riders, 360.0, 3),
        ],
        luck: 1,
        can_run_away: false,
        ..Default::default()
    });
    let (mut seen, mut red_before) = (vec![], SquadState::Ready);
    while b.outcome().is_none() && b.step_no() < 9_000 {
        b.step();
        let (red, riders) = (&b.squads()[1], &b.squads()[2]);
        if seen.last() != Some(&riders.state) {
            seen.push(riders.state);
        }
        // Squads think with what the others were doing at the end of the last step, so allow that one step.
        if matches!(riders.state, SquadState::GoRound | SquadState::Charge) {
            assert!(red.state == SquadState::Fight || red_before == SquadState::Fight, "step {}", b.step_no());
        }
        red_before = red.state;
    }
    let at = |want| seen.iter().position(|s| *s == want);
    let (wait, round, fight) = (at(SquadState::Wait), at(SquadState::GoRound), at(SquadState::Fight));
    assert!(wait.is_some() && round.is_some() && fight.is_some() && wait < round && round < fight, "{seen:?}");
}

#[test]
fn nobody_runs_unless_the_switch_is_on() {
    for (name, mut setup) in setups::all() {
        for on in [false, true] {
            setup.can_run_away = on;
            let mut b = Battle::new(&setup);
            let mut ran = false;
            while b.outcome().is_none() && b.step_no() < 9_000 {
                b.step();
                ran |= b.squads().iter().any(|q| q.state == SquadState::Run);
            }
            if !on {
                assert!(!ran, "{name}: a squad ran with the switch off");
            }
            if on && name == "spears_spears" {
                assert!(ran, "the losing block runs at a third");
            }
            if name == "lone_rider" {
                assert_ne!(b.squads()[0].state, SquadState::Run, "a squad of one never runs");
            }
        }
    }
}

#[test]
fn winners_never_run_after_the_battle_is_won() {
    // Arrows still in flight when one side is gone can bring a winning squad below a third. It still holds.
    for (name, mut setup) in setups::all() {
        setup.can_run_away = true;
        for luck in 1..=10 {
            setup.luck = luck;
            let mut b = Battle::new(&setup);
            while b.outcome().is_none() && b.step_no() < 9_000 {
                b.step();
            }
            let Some(bpe_army::Outcome::Won(side)) = b.outcome() else { continue };
            let running: Vec<bool> = b.squads().iter().map(|q| q.state == SquadState::Run).collect();
            let end = b.step_no() + 10 * 60;
            while b.step_no() < end {
                b.step();
                for (n, q) in b.squads().iter().enumerate() {
                    assert!(
                        running[n] || q.side != side || q.state != SquadState::Run,
                        "{name} luck {luck}: winning squad {n} ran at step {}",
                        b.step_no()
                    );
                }
            }
            assert!(b.count(side) > 0, "{name} luck {luck}: the winners are still on the field");
        }
    }
}

#[test]
fn no_fighter_jumps_in_one_step() {
    // However crowded, a fighter moves at most its own fastest walk, a shuffle and the most it can be knocked, plus
    // its body's radius, in one step: piled-up fighters spread out over a few steps instead of being flung.
    let one = |side, kind, x, y, wide, deep| SquadSetup::new(side, kind, x, y, wide, deep);
    let mut crowded = vec![];
    for i in 0..12 {
        let side = if i % 2 == 0 { Side::Blue } else { Side::Red };
        let (x, y) = (70.0 + 130.0 * (i % 2) as f32, 120.0 + 240.0 * ((i / 2) % 2) as f32);
        crowded.push(one(side, Kind::Spearmen, x, y, 50, 10));
    }
    let mut piled = vec![one(Side::Red, Kind::Spearmen, 135.0, 60.0, 10, 2)];
    for i in 0..20 {
        let kind = if i % 2 == 0 { Kind::Spearmen } else { Kind::Riders };
        piled.push(one(Side::Blue, kind, 135.0, 400.0, 1, 1));
    }
    let cases = [
        ("crowded", crowded),
        (
            "wider than the field",
            vec![
                one(Side::Blue, Kind::Spearmen, 135.0, 420.0, 100, 10),
                one(Side::Red, Kind::Riders, 135.0, 60.0, 100, 5),
            ],
        ),
        ("piled on one spot", piled),
    ];
    for (name, squads) in cases {
        let mut b = Battle::new(&Setup { squads, luck: 1, can_run_away: false, ..Default::default() });
        // Step 1 may bring fighters placed off the field onto it; from then on nothing jumps.
        b.step();
        for _ in 0..120 {
            let before = b.fighters().to_vec();
            b.step();
            for (i, (f, was)) in b.fighters().iter().zip(&before).enumerate() {
                let v = f.kind.values();
                let most = (v.speed * 1.12 * 1.25 + 3.0 + 40.0) / 60.0 + v.body + 1e-3;
                let moved = dist((f.x, f.y), (was.x, was.y));
                assert!(!was.alive || moved <= most, "{name}: fighter {i} moved {moved} at step {}", b.step_no());
            }
        }
    }
}

/// A field `screens` screens across and down.
fn screens(n: f32) -> (f32, f32) {
    (bpe_army::FIELD.0 * n, bpe_army::FIELD.1 * n)
}

#[test]
fn a_big_field_holds_a_battle_far_past_one_screen() {
    // Four screens: two blocks of spearmen in the bottom-right and top-right corners, far outside the first screen,
    // walk the whole way, meet and fight, and every fighter stays on the big field (and only on it).
    let field = screens(4.0);
    let block = |side, y| SquadSetup::new(side, Kind::Spearmen, 900.0, y, 20, 3);
    let mut b = Battle::new(&Setup {
        squads: vec![block(Side::Blue, 1700.0), block(Side::Red, 300.0)],
        luck: 1,
        field,
        ..Default::default()
    });
    assert_eq!(b.setup().field, field);
    assert_eq!(b.setup().squads[0].y, 1700.0, "a middle past one screen stays where it was put");
    let mut fought = false;
    while b.step_no() < 150 * 60 && !fought {
        b.step();
        fought = !b.fallen().is_empty();
        for f in b.fighters().iter().filter(|f| f.alive) {
            let body = f.kind.values().body;
            assert!(
                f.x >= body - 1e-3
                    && f.x <= field.0 - body + 1e-3
                    && f.y >= body - 1e-3
                    && f.y <= field.1 - body + 1e-3
            );
        }
    }
    assert!(fought, "they met and fought within 150 s");
    // They met near the middle of the big field, far below the first screen.
    let met = b.fallen()[0];
    assert!(met.y > 600.0 && met.y < 1400.0 && met.x > 700.0, "{met:?}");
}

#[test]
fn the_longer_line_folds_in() {
    // A long line against a short deep one: after 10 s of fighting, fighters from the long line's free ends are
    // fighting at the short one's sides.
    let mut b = Battle::new(&Setup {
        squads: vec![
            SquadSetup::new(Side::Blue, Kind::Spearmen, 135.0, 350.0, 22, 4),
            SquadSetup::new(Side::Red, Kind::Spearmen, 135.0, 130.0, 14, 6),
        ],
        luck: 1,
        ..Default::default()
    });
    while b.squads().iter().any(|q| q.state != SquadState::Fight) {
        b.step();
        assert!(b.step_no() < 30 * 60, "they met");
    }
    b.run_to(b.step_no() + 10 * 60);
    let reds: Vec<_> = b.fighters().iter().filter(|f| f.alive && f.side == Side::Red).collect();
    let front = reds.iter().map(|f| f.y).fold(f32::MIN, f32::max);
    // Blue's fighters by the file they started in: the four outer files on either side.
    let folded = b.fighters()[..88]
        .iter()
        .enumerate()
        .filter(|(i, f)| f.alive && !(4..18).contains(&(i % 22)) && f.y < front)
        .filter(|(_, f)| reds.iter().any(|r| dist((f.x, f.y), (r.x, r.y)) < 9.0))
        .count();
    assert!(folded >= 3, "{folded} fighters from the long line's ends fight at the short one's sides");
}

#[test]
fn archers_step_back_alone() {
    // A lone spearman walks up to the left end of a shooting archer line: the archers it comes near step away from
    // it on their own while the squad still shoots, and the far end keeps shooting.
    let mut b = Battle::new(&Setup {
        squads: vec![
            SquadSetup::new(Side::Blue, Kind::Archers, 135.0, 300.0, 20, 1),
            SquadSetup::new(Side::Red, Kind::Spearmen, 135.0, 190.0, 10, 3),
            SquadSetup::new(Side::Red, Kind::Spearmen, 20.0, 330.0, 1, 1),
        ],
        luck: 1,
        ..Default::default()
    });
    let lone = 50;
    let (mut crowded, mut far_shots) = (0, 0);
    while b.step_no() < 20 * 60 && b.squads()[0].state != SquadState::KeepAway {
        let was: Vec<(f32, f32)> = b.fighters()[..20].iter().map(|f| (f.x, f.y)).collect();
        let at = (b.fighters()[lone].x, b.fighters()[lone].y);
        let near: Vec<usize> =
            (0..20).filter(|&i| b.fighters()[i].alive && (9.0..24.0).contains(&dist(was[i], at))).collect();
        let mut later = b.clone();
        later.run_to(b.step_no() + 10);
        if b.squads()[0].state == SquadState::Shoot && later.squads()[0].state == SquadState::Shoot {
            for i in near {
                let f = &later.fighters()[i];
                let (ax, ay) = (was[i].0 - at.0, was[i].1 - at.1);
                assert!((f.x - was[i].0) * ax + (f.y - was[i].1) * ay > 0.0, "archer {i} didn't step away");
                crowded += 1;
            }
        }
        b.step();
        far_shots += b.arrows().iter().filter(|w| w.shot_at == b.step_no() && w.from.0 > 170.0).count();
    }
    assert!(crowded > 0, "the lone spearman came near the line while it shot");
    assert!(far_shots > 0, "the far end kept shooting");
}
