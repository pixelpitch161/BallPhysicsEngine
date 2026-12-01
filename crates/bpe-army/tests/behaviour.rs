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
    assert!((gap0 - gap - 2.0 * 2.0 * 13.0).abs() < 6.0, "two squads at 13 a second for 2 s: {gap0} -> {gap}");
    // Straight at each other: nobody drifts sideways.
    assert!(b.squads().iter().all(|q| (q.middle.0 - 135.0).abs() < 0.5));
}

#[test]
fn bodies_never_end_up_inside_each_other() {
    // Two squads of the same side dropped on the same spot, and one enemy far away so they have somewhere to go.
    let s = |x, y, side| SquadSetup { side, kind: Kind::Spearmen, x, y, wide: 6, deep: 3 };
    let mut b = Battle::new(&Setup {
        squads: vec![s(135.0, 400.0, Side::Blue), s(135.0, 400.0, Side::Blue), s(135.0, 60.0, Side::Red)],
        luck: 1,
        can_run_away: false,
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
        squads.push(SquadSetup {
            side,
            kind: Kind::Spearmen,
            x: 70.0 + 130.0 * (i % 2) as f32,
            y: 120.0 + 240.0 * ((i / 2) % 2) as f32,
            wide: 50,
            deep: 10,
        });
    }
    let mut b = Battle::new(&Setup { squads, luck: 1, can_run_away: false });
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
    let lone = SquadSetup { side: Side::Red, kind: Kind::Riders, x: 100.0, y: 100.0, wide: 3, deep: 3 };
    for squads in [vec![], vec![lone]] {
        for luck in [0, u32::MAX] {
            let mut b = Battle::new(&Setup { squads: squads.clone(), luck, can_run_away: true });
            let before = b.fighters().to_vec();
            b.run_to(120);
            assert!(b.outcome().is_none());
            assert!(b.squads().iter().all(|q| q.state == SquadState::Hold));
            assert!(b.fighters().iter().zip(&before).all(|(a, z)| (a.x - z.x).abs() < 0.5 && (a.y - z.y).abs() < 0.5));
        }
    }
}
