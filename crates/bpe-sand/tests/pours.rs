//! Spouts, fills, colour levels and the grain limit (`docs/superpowers/plans/sand-mode/s1-engine.md`, Task 6).

use std::sync::Arc;

use bpe_sand::numbers::GRAVITY;
use bpe_sand::pour::level_gap;
use bpe_sand::scenes;
use bpe_sand::shape::ROUND;
use bpe_sand::{Fill, Grain, GrainOut, Preset, Sand, SandGpu, SandKind, Shapes, Spout};
use bpe_water::{Solid, SolidField};
use glam::Vec2;

fn card() -> Option<Arc<SandGpu>> {
    let (device, queue) = bpe_gfx::test_device().ok()?;
    Some(SandGpu::new(&device, &queue))
}

fn beach8() -> SandKind {
    SandKind { size: 8.0, ..SandKind::preset(Preset::BeachSand) }
}

fn course(kinds: &[SandKind], lo: Vec2, hi: Vec2, solids: &[Solid]) -> SolidField {
    let layout = Sand::field_layout(kinds, lo, hi);
    SolidField::build_least(layout, solids, bpe_water::drops::LEAST_WALL * layout.cell)
}

fn area(shapes: &[Shapes], g: &GrainOut) -> f32 {
    shapes[g.kind as usize].get(g.shape, g.size).area * g.size * g.size
}

/// The deepest overlap of grains `from..` with any grain, over the smaller size (round grains).
fn worst_overlap(grains: &[GrainOut], from: usize) -> f32 {
    let mut worst = 0.0f32;
    for (i, a) in grains.iter().enumerate().skip(from) {
        if !a.alive {
            continue;
        }
        for (j, b) in grains.iter().enumerate() {
            if j == i || !b.alive || (j >= from && j < i) {
                continue;
            }
            let overlap = 0.5 * (a.size + b.size) - a.at.distance(b.at);
            worst = worst.max(overlap / a.size.min(b.size));
        }
    }
    worst
}

fn floor_box() -> Vec<Solid> {
    vec![Solid::rect(Vec2::new(-300.0, -700.0), Vec2::new(300.0, 300.0), false, 8.0)]
}

/// A spout in free fall pours its rate.
#[test]
fn a_spout_pours_its_rate() {
    let Some(gpu) = card() else { return };
    let kinds = [beach8()];
    let f = course(&kinds, Vec2::new(-300.0, -700.0), Vec2::new(300.0, 300.0), &[]);
    let mut sand = Sand::new(gpu, &f, GRAVITY, &kinds);
    let rate = 4_000.0;
    sand.set_spouts(&[Spout { at: Vec2::new(0.0, -600.0), width: 40.0, rate, speed: 300.0, ..Spout::default() }]);
    for _ in 0..180 {
        sand.frame();
    }
    sand.wait();
    let shapes = sand.shapes().to_vec();
    let born: f32 = sand.read().iter().map(|g| area(&shapes, g)).sum();
    assert!((born / (3.0 * rate) - 1.0).abs() < 0.05, "{born} px² born in 3 s at {rate} a second");
    assert_eq!(sand.report().dropped, 0);
}

/// A spout's stream is one even fall: every grain in it is as fast as its fall from the mouth makes it
/// (grains all born at a frame's start fall together, and the gaps between frames' batches widen as
/// they speed up).
#[test]
fn a_spouts_stream_is_one_even_fall() {
    let Some(gpu) = card() else { return };
    let kinds = [beach8()];
    let f = course(&kinds, Vec2::new(-300.0, -700.0), Vec2::new(300.0, 300.0), &[]);
    let mut sand = Sand::new(gpu, &f, GRAVITY, &kinds);
    let (mouth, speed) = (Vec2::new(0.0, -600.0), 300.0);
    sand.set_spouts(&[Spout { at: mouth, width: 40.0, rate: 8_000.0, speed, ..Spout::default() }]);
    for _ in 0..30 {
        sand.frame();
    }
    sand.wait();
    let grains: Vec<GrainOut> = sand.read().into_iter().filter(|g| g.alive).collect();
    assert!(grains.len() > 50, "{} grains", grains.len());
    let g = GRAVITY.y;
    // Its fall from the mouth within a pixel (v² = v0² + 2 g s).
    let off = grains
        .iter()
        .filter(|q| (q.vel.y * q.vel.y - (speed * speed + 2.0 * g * (q.at.y - mouth.y))).abs() > 2.0 * g)
        .count();
    assert!(off * 100 <= grains.len(), "{off} of {} grains are not where their fall puts them", grains.len());
}

/// Grains are born clear of every other grain.
#[test]
fn born_grains_never_overlap() {
    let Some(gpu) = card() else { return };
    let kinds = [beach8()];
    let f = course(&kinds, Vec2::new(-310.0, -710.0), Vec2::new(310.0, 310.0), &floor_box());
    let mut sand = Sand::new(gpu, &f, GRAVITY, &kinds);
    sand.set_spouts(&[Spout {
        at: Vec2::new(0.0, -100.0),
        width: 40.0,
        rate: 30_000.0,
        speed: 300.0,
        ..Spout::default()
    }]);
    let mut before = 0;
    for _ in 0..150 {
        sand.frame();
        let grains = sand.read();
        let worst = worst_overlap(&grains, before);
        assert!(worst < 0.02, "a grain was born {worst} of a size into another");
        before = grains.len();
    }
    // (The spout's mouth caps it at about two grains a frame: the sketch's cap.)
    assert!(before > 300, "{before} grains");
}

/// A spout buried by its own heap stops pouring, and nothing jumps.
#[test]
fn a_buried_spout_stops_pouring_and_nothing_explodes() {
    let Some(gpu) = card() else { return };
    let kinds = [beach8()];
    let f = course(&kinds, Vec2::new(-310.0, -710.0), Vec2::new(310.0, 310.0), &floor_box());
    let mut sand = Sand::new(gpu, &f, GRAVITY, &kinds);
    let rate = 4_000.0;
    sand.set_spouts(&[Spout { at: Vec2::new(0.0, 296.0 - 60.0), width: 40.0, rate, speed: 200.0, ..Spout::default() }]);
    let shapes = sand.shapes().to_vec();
    let mut fastest = 0.0f32;
    let mut at_3 = 0.0;
    let mut before = 0;
    for f in 0..240 {
        sand.frame();
        let grains = sand.read();
        fastest = fastest.max(grains.iter().map(|g| g.vel.length()).fold(0.0, f32::max));
        let worst = worst_overlap(&grains, before);
        assert!(worst < 0.02, "frame {f}: a grain was born {worst} of a size into another");
        before = grains.len();
        if f == 179 {
            at_3 = grains.iter().map(|g| area(&shapes, g)).sum::<f32>();
        }
    }
    let at_4: f32 = sand.read().iter().map(|g| area(&shapes, g)).sum();
    assert!(at_4 - at_3 < 0.1 * rate, "the buried spout still pours {} px² a second", at_4 - at_3);
    assert!(fastest < 1000.0, "a grain went {fastest} px/s");
    assert!(sand.report().dropped > 100, "{:?}", sand.report());
}

/// A fill is settled and still at frame 0, and its outline goes at frame 0.
#[test]
fn a_fill_is_settled_and_still_at_frame_zero() {
    let Some(gpu) = card() else { return };
    let mut run = scenes::hourglass(&[beach8()], 56.0, 0.4).start(&gpu);
    assert_eq!(run.sand.frames(), 0);
    run.sand.wait();
    let first = run.sand.read();
    assert!(first.len() > 1000, "{}", first.len());
    let fastest = first.iter().map(|g| g.vel.length()).fold(0.0, f32::max);
    assert!(fastest < 2.0, "a grain moves at {fastest} px/s at frame 0");
    assert!(first.iter().all(|g| g.at.y < 0.0), "the fill is in the top bulb");
    run.run_to(1.0);
    let through = run.sand.read().iter().filter(|g| g.at.y > 20.0).count();
    assert!(through > 10, "grains start through the neck: {through}");
}

/// A fill whose outline crosses rock leaves the rock empty.
#[test]
fn a_fill_crossing_rock_leaves_the_rock_empty() {
    let Some(gpu) = card() else { return };
    let kinds = [beach8()];
    let mut solids = floor_box();
    solids.push(Solid::Circle { centre: Vec2::new(0.0, 100.0), radius: 80.0, filled: true, thickness: 0.0 });
    let f = course(&kinds, Vec2::new(-310.0, -710.0), Vec2::new(310.0, 310.0), &solids);
    let mut sand = Sand::new(gpu, &f, GRAVITY, &kinds);
    let outline =
        vec![Vec2::new(-150.0, 0.0), Vec2::new(150.0, 0.0), Vec2::new(150.0, 290.0), Vec2::new(-150.0, 290.0)];
    sand.fill(&[Fill { kind: 0, outline, fullness: 1.0, level: 0.0, bands: 0.0 }]);
    sand.wait();
    let grains = sand.read();
    assert!(grains.len() > 300, "{}", grains.len());
    for g in &grains {
        assert!(f.at(g.at) > 0.0, "a grain's middle is in the rock: {g:?}");
    }
}

/// A spout's colour drifts with time, and a fill's bands go up with height.
#[test]
fn colour_levels_drift_and_band() {
    let Some(gpu) = card() else { return };
    let kinds = [beach8()];
    let f = course(&kinds, Vec2::new(-310.0, -710.0), Vec2::new(310.0, 310.0), &floor_box());
    let mut sand = Sand::new(gpu.clone(), &f, GRAVITY, &kinds);
    sand.set_spouts(&[Spout { at: Vec2::new(0.0, -600.0), rate: 5_000.0, drift: 2.0, ..Spout::default() }]);
    let mut before = 0;
    for frame in 0..=180 {
        sand.frame();
        if frame == 180 {
            let grains = sand.read();
            assert!(grains.len() > before);
            for g in &grains[before..] {
                assert!(level_gap(g.level, 6) <= 1, "born at 3 s with level {}", g.level);
            }
        } else if frame == 179 {
            before = sand.read().len();
        }
    }
    let mut filled = Sand::new(gpu, &f, GRAVITY, &kinds);
    let outline =
        vec![Vec2::new(-250.0, -300.0), Vec2::new(250.0, -300.0), Vec2::new(250.0, 290.0), Vec2::new(-250.0, 290.0)];
    filled.fill(&[Fill { kind: 0, outline, fullness: 1.0, level: 10.0, bands: 4.0 }]);
    let grains = filled.read();
    let mut pairs = 0;
    for a in grains.iter().step_by(7) {
        for b in grains.iter().step_by(11) {
            let dy = b.at.y - a.at.y;
            if (dy - 100.0).abs() < 1.0 {
                pairs += 1;
                let gap = level_gap(a.level, b.level);
                assert!((3..=5).contains(&gap), "100 px apart, {} and {}", a.level, b.level);
            }
        }
    }
    assert!(pairs > 20, "{pairs}");
}

/// The grain limit stops the spouts, and the body plays on.
#[test]
fn the_grain_limit_stops_the_spouts() {
    let Some(gpu) = card() else { return };
    let kinds = [beach8()];
    let f = course(&kinds, Vec2::new(-310.0, -710.0), Vec2::new(310.0, 310.0), &floor_box());
    let mut sand = Sand::new(gpu, &f, GRAVITY, &kinds);
    sand.set_most_grains(5_000);
    sand.set_spouts(&[Spout { at: Vec2::new(0.0, -600.0), width: 200.0, rate: 300_000.0, ..Spout::default() }]);
    // (Its mouth lets about twenty grains a frame through: the limit is reached in about 220 frames.)
    for _ in 0..300 {
        sand.frame();
    }
    sand.wait();
    assert_eq!(sand.count(), 5_000);
    assert_eq!(sand.read().len(), 5_000);
    let report = sand.report();
    assert!(report.full && report.dropped > 0, "{report:?}");
    for _ in 0..10 {
        sand.frame();
    }
    sand.wait();
    assert_eq!(sand.count(), 5_000);
}

/// Births at the grain limit are the same however late the card's reports come back, and a restart
/// point taken at the limit plays on exactly as the body does: a spout buried in a block of grains
/// (the card drops every grain it hands over) beside a spout in free fall, filling to the limit, once
/// waiting for the card after every frame and once never waiting.
#[test]
fn births_at_the_grain_limit_never_hang_on_the_reports() {
    let Some(gpu) = card() else { return };
    let kinds = [beach8()];
    let f = course(&kinds, Vec2::new(-310.0, -710.0), Vec2::new(310.0, 310.0), &floor_box());
    let block: Vec<Grain> = (0..12)
        .flat_map(|row| {
            (0..12).map(move |col| Grain {
                at: Vec2::new(150.0 + 8.2 * col as f32, 291.5 - 8.2 * row as f32),
                vel: Vec2::ZERO,
                angle: 0.0,
                spin: 0.0,
                size: 8.0,
                kind: 0,
                shape: ROUND,
                level: 0,
            })
        })
        .collect();
    let spouts = [
        Spout { at: Vec2::new(200.0, 240.0), width: 80.0, rate: 300_000.0, speed: 1_200.0, ..Spout::default() },
        Spout { at: Vec2::new(-100.0, -600.0), width: 200.0, rate: 300_000.0, ..Spout::default() },
    ];
    let most = block.len() as u32 + 400;
    let start = || {
        let mut sand = Sand::new(gpu.clone(), &f, GRAVITY, &kinds);
        sand.add(&block);
        sand.set_most_grains(most);
        sand.set_spouts(&spouts);
        sand
    };
    let (mut waiting, mut never) = (start(), start());
    let mut point = None;
    for frame in 0..90 {
        waiting.frame();
        waiting.wait();
        never.frame();
        if frame == 44 {
            never.wait();
            point = Some(never.state());
        }
    }
    let mut resumed = Sand::from_state(gpu.clone(), &point.expect("the restart point"));
    for _ in 0..45 {
        resumed.frame();
    }
    let (w, n, r) = (waiting.read(), never.read(), resumed.read());
    assert_eq!(n.len() as u32, most, "the limit is reached");
    assert!(never.report().dropped > 100, "{:?}", never.report());
    assert!(w == n, "waiting for the card changed the births: {} grains against {}", w.len(), n.len());
    assert!(r == n, "the restart point played on differently: {} grains against {}", r.len(), n.len());
}
