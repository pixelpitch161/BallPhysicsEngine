//! The body on the card: births, falling, reading back, leaving (`docs/superpowers/plans/sand-mode/s1-engine.md`,
//! Task 2).

use std::sync::Arc;

use bpe_sand::numbers::{DENSITY, GRAVITY, MOST_STEPS, SPEED_CAP, step_for};
use bpe_sand::{Grain, Preset, Sand, SandGpu, SandKind, Shapes};
use bpe_water::SolidField;
use glam::Vec2;

fn card() -> Option<Arc<SandGpu>> {
    let (device, queue) = bpe_gfx::test_device().ok()?;
    Some(SandGpu::new(&device, &queue))
}

/// An empty course from `lo` to `hi` for `kinds`.
fn empty(kinds: &[SandKind], lo: Vec2, hi: Vec2) -> SolidField {
    SolidField::build(Sand::field_layout(kinds, lo, hi), &[])
}

fn one_size(size: f32) -> SandKind {
    SandKind { size, mix: 1.0, corners: 0.0, ..SandKind::default() }
}

fn grain(at: Vec2, vel: Vec2, size: f32) -> Grain {
    Grain { at, vel, angle: 0.0, spin: 0.0, size, kind: 0, shape: 0, level: 0 }
}

/// A grain falls exactly as the step's sums say (semi-implicit Euler: after n steps of dt it has fallen
/// g dt² n(n + 1)/2), and so within a step's worth of ½ g t².
#[test]
fn a_grain_falls_as_gravity_says() {
    let Some(gpu) = card() else { return };
    let kinds = [one_size(10.0)];
    let field = empty(&kinds, Vec2::new(-200.0, -900.0), Vec2::new(200.0, 400.0));
    let mut sand = Sand::new(gpu, &field, GRAVITY, &kinds);
    assert_eq!(sand.add(&[grain(Vec2::new(0.0, -800.0), Vec2::ZERO, 10.0)]), 1);
    for _ in 0..30 {
        sand.frame();
    }
    sand.wait();
    let g = sand.read()[0];
    let dt = f64::from(sand.step());
    let n = f64::from(sand.steps_per_frame()) * 30.0;
    let sum = -800.0 + f64::from(GRAVITY.y) * dt * dt * n * (n + 1.0) / 2.0;
    assert!((f64::from(g.at.y) - sum).abs() < 0.1, "fell to {} where the sums say {sum}", g.at.y);
    let t = 0.5;
    let smooth = -800.0 + 0.5 * f64::from(GRAVITY.y) * t * t;
    assert!((f64::from(g.at.y) - smooth).abs() < 0.5 * f64::from(GRAVITY.y) * dt * t + 0.1);
    assert!(g.at.x.abs() < 1e-3 && g.alive && !g.asleep, "{g:?}");
    assert_eq!(sand.frames(), 30);
}

/// What is added reads back unchanged, in serial order, before any frame.
#[test]
fn grains_come_back_as_they_were_born() {
    let Some(gpu) = card() else { return };
    let kinds =
        [SandKind::preset(Preset::BeachSand), SandKind::preset(Preset::CoarseSand), SandKind::preset(Preset::Gravel)];
    let field = empty(&kinds, Vec2::new(-540.0, -960.0), Vec2::new(540.0, 960.0));
    let mut sand = Sand::new(gpu, &field, GRAVITY, &kinds);
    let born: Vec<Grain> = (0..1000u32)
        .map(|i| Grain {
            at: Vec2::new((i % 40) as f32 * 25.0 - 500.0, (i / 40) as f32 * 30.0 - 900.0),
            vel: Vec2::new(i as f32 * 0.5 - 250.0, 3.0 - i as f32),
            angle: (i as f32 * 0.37) % 3.0 - 1.5,
            spin: i as f32 * 0.01 - 5.0,
            size: 3.0 + (i % 17) as f32,
            kind: (i % 3) as u8,
            shape: (i % 32) as u8,
            level: (i * 61) as u16,
        })
        .collect();
    assert_eq!(sand.add(&born), 1000);
    assert_eq!(sand.count(), 1000);
    let back = sand.read();
    assert_eq!(back.len(), 1000);
    for (b, g) in back.iter().zip(&born) {
        assert_eq!((b.at, b.vel, b.angle, b.spin, b.size), (g.at, g.vel, g.angle, g.spin, g.size));
        assert_eq!((b.kind, b.shape, b.level), (g.kind, g.shape, g.level));
        assert!(b.alive && !b.asleep);
    }
}

/// A grain thrown out of the course is gone, counted, and never comes back.
#[test]
fn a_grain_that_leaves_the_course_is_gone() {
    let Some(gpu) = card() else { return };
    let kinds = [one_size(6.0)];
    let field = empty(&kinds, Vec2::new(-200.0, -200.0), Vec2::new(200.0, 200.0));
    let mut sand = Sand::new(gpu, &field, Vec2::ZERO, &kinds);
    sand.add(&[grain(Vec2::new(150.0, 0.0), Vec2::new(3000.0, 0.0), 6.0), grain(Vec2::ZERO, Vec2::ZERO, 6.0)]);
    for _ in 0..3 {
        sand.frame();
    }
    sand.wait();
    let gone = sand.read()[0];
    assert!(!gone.alive, "{gone:?}");
    let report = sand.report();
    assert_eq!(report.left, 1);
    assert_eq!(report.alive, 1);
    assert_eq!(report.frame, 3);
    for _ in 0..10 {
        sand.frame();
    }
    sand.wait();
    let back = sand.read();
    assert!(!back[0].alive && back[1].alive);
    assert_eq!(back[0].at, gone.at, "a gone grain stays where it left");
    assert_eq!(sand.report().left, 1);
}

/// Speeds are capped.
#[test]
fn speeds_are_capped() {
    let Some(gpu) = card() else { return };
    let kinds = [one_size(6.0)];
    let field = empty(&kinds, Vec2::new(-1000.0, -1000.0), Vec2::new(1000.0, 1000.0));
    let mut sand = Sand::new(gpu, &field, GRAVITY, &kinds);
    sand.add(&[grain(Vec2::new(-600.0, 0.0), Vec2::new(20_000.0, 0.0), 6.0)]);
    sand.frame();
    sand.wait();
    let g = sand.read()[0];
    assert!((g.vel.length() - SPEED_CAP).abs() < 1.0, "{}", g.vel.length());
    assert!((sand.report().fastest - SPEED_CAP).abs() < 1.0, "{:?}", sand.report());
    let moved = g.at.x + 600.0;
    assert!(moved <= SPEED_CAP / 60.0 + 0.5, "{moved}");
}

/// The steps a frame follow the lightest grain any kind can pick.
#[test]
fn the_steps_a_frame_follow_the_lightest_grain() {
    let Some(gpu) = card() else { return };
    let steps_of = |kind: SandKind| {
        let field = empty(&[kind], Vec2::splat(-100.0), Vec2::splat(100.0));
        Sand::new(gpu.clone(), &field, GRAVITY, &[kind]).steps_per_frame()
    };
    let beach = SandKind::preset(Preset::BeachSand);
    let smallest = beach.smallest();
    assert!(smallest < 3.0, "Beach's smallest grains are round: {smallest}");
    let m_min = Shapes::make(&beach).round().area * smallest * smallest * DENSITY;
    let want = ((1.0 / 60.0) / step_for(m_min)).ceil() as u32;
    let beach_steps = steps_of(beach);
    assert_eq!(beach_steps, want);
    assert!(beach_steps <= MOST_STEPS);
    let rocky = steps_of(SandKind::preset(Preset::Rocky));
    assert!(rocky * 4 < beach_steps, "Rocky {rocky}, Beach {beach_steps}");
    let both = {
        let kinds = [SandKind::preset(Preset::Rocky), beach];
        let field = empty(&kinds, Vec2::splat(-100.0), Vec2::splat(100.0));
        Sand::new(gpu.clone(), &field, GRAVITY, &kinds).steps_per_frame()
    };
    assert_eq!(both, beach_steps, "a body takes the steps its lightest kind needs");
}

/// Gravity set after the body is made (the editor's keyframed gravity, Sand S2) is the gravity given
/// at the start, to the bit; and a new gravity wakes a still heap.
#[test]
fn gravity_set_later_is_the_gravity_given_at_the_start() {
    let Some(gpu) = card() else { return };
    let kinds = [SandKind { size: 8.0, ..SandKind::preset(Preset::BeachSand) }];
    let scene = bpe_sand::scenes::heap(&kinds, 0.5 * bpe_sand::scenes::SKETCH_RATE);
    let start = |gravity: Vec2| {
        let mut sand = Sand::new(gpu.clone(), &scene.field(false), gravity, &scene.kinds);
        sand.set_spouts(&scene.spouts);
        sand
    };
    let mut given = start(scene.gravity);
    let mut later = start(Vec2::ZERO);
    later.set_gravity(scene.gravity);
    assert_eq!(later.gravity(), scene.gravity);
    for _ in 0..60 {
        given.frame();
        later.frame();
    }
    let (a, b) = (given.read(), later.read());
    assert!(a.len() > 50, "{} grains poured", a.len());
    assert_eq!(a.len(), b.len());
    for (p, q) in a.iter().zip(&b) {
        assert_eq!((p.at.x.to_bits(), p.at.y.to_bits()), (q.at.x.to_bits(), q.at.y.to_bits()));
    }

    let mut run = scene.start(&gpu);
    run.run_to(4.0);
    run.stop_pouring();
    run.run_to(9.0);
    run.sand.wait();
    let still = run.sand.report();
    assert!(still.awake * 3 < still.alive, "the heap has gone still: {still:?}");
    run.sand.set_gravity(scene.gravity * 1.5);
    run.frame();
    run.frame();
    run.sand.wait();
    let woken = run.sand.report();
    assert!(woken.awake * 10 > woken.alive * 9, "a new gravity wakes the heap: {still:?} then {woken:?}");
}
