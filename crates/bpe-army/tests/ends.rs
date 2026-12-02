//! Every battle ends, stays sane on the way, and replays the same.

use bpe_army::{Battle, Setup, SquadState, setups};

#[test]
fn every_setup_ends_and_stays_sane() {
    for (name, mut setup) in setups::all() {
        for on in [false, true] {
            for luck in 1..=4 {
                setup.can_run_away = on;
                setup.luck = luck;
                let mut b = Battle::new(&setup);
                while b.outcome().is_none() && b.step_no() < 150 * 60 {
                    b.step();
                    for (i, f) in b.fighters().iter().enumerate() {
                        assert!(
                            f.x.is_finite() && f.y.is_finite() && f.facing.is_finite(),
                            "{name} luck {luck}: fighter {i} at step {}",
                            b.step_no()
                        );
                        if f.alive && b.squads()[f.squad as usize].state != SquadState::Run {
                            assert!((0.0..=270.0).contains(&f.x) && (0.0..=480.0).contains(&f.y));
                        }
                    }
                }
                assert!(b.outcome().is_some(), "{name}, run away {on}, luck {luck}: still going after 150 s");
            }
        }
    }
}

#[test]
fn a_battle_replays_the_same_and_luck_changes_it() {
    let s = setups::get("example");
    let (mut a, mut z) = (Battle::new(&s), Battle::new(&s));
    a.run_to(1_200);
    let mut early = Battle::new(&s);
    early.run_to(40);
    for t in [300, 900, 40, 1_200] {
        z.run_to(t); // z goes back in time once, and forwards again
        assert_eq!(z.step_no(), t);
        if t == 40 {
            assert_eq!(z.hash(), early.hash(), "going back gives the battle a fresh run gives");
            assert_eq!(z.fighters(), early.fighters());
        }
    }
    assert_eq!(a.hash(), z.hash());
    assert_eq!(a.fighters(), z.fighters());
    assert_eq!(a.squads(), z.squads());
    assert_eq!((a.arrows(), a.fallen()), (z.arrows(), z.fallen()));
    let mut other = Battle::new(&Setup { luck: 2, ..s });
    other.run_to(1_200);
    assert_ne!(a.hash(), other.hash());
}
