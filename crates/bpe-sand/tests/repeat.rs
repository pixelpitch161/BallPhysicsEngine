//! The clock, restart points and repeating (`docs/superpowers/plans/sand-mode/s1-engine.md`, Task 7).

use std::sync::Arc;

use bpe_sand::body::clock_for;
use bpe_sand::grain::GrainGpu;
use bpe_sand::numbers::{hash4, unit};
use bpe_sand::scenes::{self, SKETCH_RATE};
use bpe_sand::{Grain, Preset, Sand, SandGpu, SandKind, SandState, Shapes};
use bpe_water::SolidField;
use glam::Vec2;

fn card() -> Option<Arc<SandGpu>> {
    let (device, queue) = bpe_gfx::test_device().ok()?;
    Some(SandGpu::new(&device, &queue))
}

fn kinds() -> Vec<SandKind> {
    vec![SandKind { size: 8.0, ..SandKind::preset(Preset::BeachSand) }, SandKind::preset(Preset::Gravel)]
}

/// Every word of every grain as the card holds it.
fn words(state: &SandState) -> Vec<[u32; 12]> {
    state.grains.iter().map(|g: &GrainGpu| bytemuck::cast(*g)).collect()
}

/// The steps scene, run twice to 4 s, ends the same to the bit.
#[test]
fn a_run_repeats_to_the_bit() {
    let Some(gpu) = card() else { return };
    let scene = scenes::steps(&kinds(), 0.5 * SKETCH_RATE);
    let mut ends = Vec::new();
    for _ in 0..2 {
        let mut run = scene.start(&gpu);
        run.run_to(4.0);
        ends.push(run.sand.state());
    }
    // (The spout's mouth lets about three grains a frame through: the sketch's cap.)
    assert!(ends[0].grains.len() > 500, "{}", ends[0].grains.len());
    assert!(ends[0].grains.iter().any(|g| g.info[1] & 2 != 0), "some grains sleep");
    assert_eq!(words(&ends[0]), words(&ends[1]));
    assert_eq!(ends[0], ends[1]);
}

/// A run resumed from a restart point (through its bytes) plays on as the run that never stopped.
#[test]
fn a_run_resumed_from_a_restart_point_matches_one_run() {
    let Some(gpu) = card() else { return };
    let scene = scenes::steps(&kinds(), 0.5 * SKETCH_RATE);
    let mut straight = scene.start(&gpu);
    straight.run_to(2.0);
    let point = SandState::from_bytes(&straight.sand.state().to_bytes()).unwrap();
    assert_eq!(point, straight.sand.state());
    straight.run_to(4.0);
    let mut resumed = Sand::from_state(gpu.clone(), &point);
    assert_eq!(resumed.frames(), 120);
    while resumed.frames() < 240 {
        resumed.frame();
    }
    let (a, b) = (straight.sand.state(), resumed.state());
    assert_eq!(words(&a), words(&b));
    assert_eq!(a.springs, b.springs);
    assert_eq!(a.pouring, b.pouring);
}

/// Four quarter frames of slow motion take the same steps as one whole frame.
#[test]
fn slow_motion_frames_add_up() {
    let Some(gpu) = card() else { return };
    // A size whose frame takes a whole number of quarters.
    let kinds = (0..200)
        .map(|k| [SandKind { size: 5.0 + 0.05 * k as f32, ..SandKind::preset(Preset::CoarseSand) }])
        .find(|k| clock_for(k, &[Shapes::make(&k[0])]).0.is_multiple_of(4))
        .expect("a size whose steps divide by 4");
    let layout = Sand::field_layout(&kinds, Vec2::splat(-800.0), Vec2::splat(800.0));
    let field = SolidField::build(layout, &[]);
    let make = || {
        let mut sand = Sand::new(gpu.clone(), &field, Vec2::new(0.0, 500.0), &kinds);
        let born: Vec<Grain> = (0..300u32)
            .map(|i| {
                let h = |s: u32| unit(hash4(3, i, s, 0));
                Grain {
                    at: Vec2::new((i % 20) as f32 * 5.5 - 55.0, (i / 20) as f32 * 5.5 - 40.0),
                    vel: Vec2::new(h(1) - 0.5, h(2) - 0.5) * 200.0,
                    angle: h(3) * 6.0,
                    spin: 0.0,
                    size: kinds[0].pick_size(h(4)),
                    kind: 0,
                    shape: (h(5) * 32.0) as u8,
                    level: 0,
                }
            })
            .collect();
        sand.add(&born);
        sand
    };
    let mut whole = make();
    let steps = whole.steps_per_frame();
    let mut quarters = make();
    for _ in 0..3 {
        whole.frame();
        for _ in 0..4 {
            quarters.frame_scaled(0.25);
        }
    }
    assert_eq!(steps % 4, 0);
    let (a, b) = (whole.state(), quarters.state());
    assert_eq!(words(&a), words(&b));
    assert_eq!(a.springs, b.springs);
    assert_eq!(whole.time(), quarters.time());
    assert_eq!(quarters.frames(), 12);
}
