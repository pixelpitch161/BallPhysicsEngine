//! How many fighters step at full speed. It measures a machine, not the code, so it is ignored by default: CI runs it
//! on the owner's PC and prints the lines in the run's summary.
//!
//! `cargo test --release -p bpe-army --test speed -- --ignored --nocapture`

use std::time::Instant;

use bpe_army::{Battle, Kind, STEPS_PER_SECOND, Setup, Side, SquadSetup};

#[test]
#[ignore = "measures the machine; run on purpose with --ignored"]
fn how_many_fighters_step_at_full_speed() {
    let real_time_ms = 1000.0 / STEPS_PER_SECOND as f64;
    for fighters in [600, 1_200, 2_400, 4_800] {
        // Two facing blocks of spearmen, 60 across, as deep as needed, close enough to meet quickly.
        let deep = fighters / 2 / 60;
        let block = |side, y| SquadSetup { side, kind: Kind::Spearmen, x: 135.0, y, wide: 60, deep };
        let mut b = Battle::new(&Setup {
            squads: vec![block(Side::Blue, 330.0), block(Side::Red, 150.0)],
            luck: 1,
            can_run_away: false,
        });
        let steps = 20 * STEPS_PER_SECOND;
        let start = Instant::now();
        b.run_to(steps);
        let ms = start.elapsed().as_secs_f64() * 1000.0 / steps as f64;
        println!("army speed: {fighters} fighters, {ms:.2} ms a step, {:.1}x real time", real_time_ms / ms);
        if fighters == 600 {
            assert!(ms < real_time_ms, "600 fighters step slower than real time: {ms:.2} ms a step");
        }
    }
}
