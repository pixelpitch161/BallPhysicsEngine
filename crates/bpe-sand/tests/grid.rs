//! Grids by size level: every touching pair found, in the same order every time, and a big grain
//! doesn't make small ones search far (`docs/superpowers/plans/sand-mode/s1-engine.md`, Task 3).

use std::sync::Arc;

use bpe_sand::numbers::{GRAVITY, hash4, unit};
use bpe_sand::{Grain, GrainOut, Preset, Sand, SandGpu, SandKind};
use bpe_water::SolidField;
use glam::{IVec2, Vec2};

fn card() -> Option<Arc<SandGpu>> {
    let (device, queue) = bpe_gfx::test_device().ok()?;
    Some(SandGpu::new(&device, &queue))
}

fn body(gpu: Arc<SandGpu>, kinds: &[SandKind], half: f32) -> Sand {
    let field = SolidField::build(Sand::field_layout(kinds, Vec2::splat(-half), Vec2::splat(half)), &[]);
    Sand::new(gpu, &field, GRAVITY, kinds)
}

/// `n` grains of kind `kind` scattered over a square `half` px each way from the middle (overlaps
/// and all), sizes picked as the kind picks them.
fn scatter(kind: u8, of: &SandKind, n: u32, half: f32, salt: u32) -> Vec<Grain> {
    (0..n)
        .map(|i| {
            let h = |s: u32| unit(hash4(salt, i, s, 0x5a));
            let size = of.pick_size(h(1));
            Grain {
                at: Vec2::new((h(2) * 2.0 - 1.0) * half * 0.9, (h(3) * 2.0 - 1.0) * half * 0.9),
                vel: Vec2::ZERO,
                angle: h(4) * 6.0 - 3.0,
                spin: 0.0,
                size,
                kind,
                shape: (h(5) * 32.0) as u8,
                level: 0,
            }
        })
        .collect()
}

fn reach(sand: &Sand, g: &GrainOut) -> f32 {
    sand.shapes()[g.kind as usize].get(g.shape, g.size).reach * g.size
}

/// Every pair whose reaches overlap is found from both sides, sleepers and all.
#[test]
fn every_touching_pair_is_found_from_both_sides() {
    let Some(gpu) = card() else { return };
    let fine = SandKind { size: 10f32.sqrt(), mix: 10.0, ..SandKind::default() };
    let rocky = SandKind::preset(Preset::Rocky);
    let kinds = [fine, rocky];
    let half = 300.0;
    let mut sand = body(gpu, &kinds, half);
    let mut born = scatter(0, &fine, 3000, half, 1);
    born.extend(scatter(1, &rocky, 200, half, 2));
    sand.add(&born);
    let sleepers: Vec<u32> = (0..3200).filter(|i| i % 5 == 2).collect();
    sand.put_to_sleep(&sleepers);
    let cands = sand.candidates();
    let grains = sand.read();
    assert_eq!(cands.len(), grains.len());
    assert!(grains[2].asleep && !grains[3].asleep);
    for (i, c) in cands.iter().enumerate() {
        assert!(c.len() < 255, "grain {i} has {} candidates: too many for the test to see", c.len());
    }
    let reaches: Vec<f32> = grains.iter().map(|g| reach(&sand, g)).collect();
    let mut pairs = 0;
    for a in 0..grains.len() {
        for b in a + 1..grains.len() {
            let d = grains[a].at.distance(grains[b].at);
            if d < reaches[a] + reaches[b] {
                pairs += 1;
                assert!(cands[a].contains(&(b as u32)), "{b} is not among {a}'s candidates ({d} px apart)");
                assert!(cands[b].contains(&(a as u32)), "{a} is not among {b}'s candidates ({d} px apart)");
            }
        }
    }
    assert!(pairs > 2000, "the scatter overlaps: {pairs} pairs");
    for (i, c) in cands.iter().enumerate() {
        assert!(!c.contains(&(i as u32)), "a grain is not its own candidate");
    }
}

/// The lists are the same twice, and within one cell of one grid the serials ascend.
#[test]
fn candidates_come_in_the_same_order_every_time() {
    let Some(gpu) = card() else { return };
    let fine = SandKind { size: 10f32.sqrt(), mix: 10.0, ..SandKind::default() };
    let gravel = SandKind::preset(Preset::Gravel);
    let kinds = [fine, gravel];
    let half = 200.0;
    let mut born = scatter(0, &fine, 2000, half, 3);
    born.extend(scatter(1, &gravel, 100, half, 4));
    let sleepers: Vec<u32> = (0..2100).filter(|i| i % 3 == 0).collect();
    let mut lists = Vec::new();
    for _ in 0..2 {
        let mut sand = body(gpu.clone(), &kinds, half);
        sand.add(&born);
        sand.put_to_sleep(&sleepers);
        lists.push(sand.candidates());
        if lists.len() == 2 {
            let grains = sand.read();
            let layout = sand.layout();
            let levels = *sand.levels();
            let place = |j: u32| {
                let g = &grains[j as usize];
                let l = levels.level(reach(&sand, g)) as usize;
                let cell = ((g.at - layout.origin) / levels.cells[l]).floor();
                (l, g.asleep, IVec2::new(cell.x as i32, cell.y as i32))
            };
            let mut runs = 0;
            for c in &lists[1] {
                for w in c.windows(2) {
                    if place(w[0]) == place(w[1]) {
                        runs += 1;
                        assert!(w[0] < w[1], "within a cell serials ascend: {} then {}", w[0], w[1]);
                    }
                }
            }
            assert!(runs > 500, "the test sees cells with several grains: {runs}");
        }
    }
    assert_eq!(lists[0], lists[1]);
}

/// One big grain among 1 px sand doesn't make the sand search far.
#[test]
fn a_big_grain_does_not_make_every_grain_search_far() {
    let Some(gpu) = card() else { return };
    let one = SandKind { size: 1.0, mix: 1.0, ..SandKind::default() };
    let big = SandKind { size: 10.0, mix: 1.0, ..SandKind::default() };
    let half = 100.0;
    let sand_alone = scatter(0, &one, 6000, half, 5);
    let mean = |sand: &mut Sand, small: usize| {
        let c = sand.candidates();
        c[..small].iter().map(|l| l.len()).sum::<usize>() as f32 / small as f32
    };
    let alone = {
        let mut sand = body(gpu.clone(), &[one], half);
        sand.add(&sand_alone);
        mean(&mut sand, 6000)
    };
    let with_big = {
        let mut sand = body(gpu.clone(), &[one, big], half);
        let mut born = sand_alone.clone();
        born.push(Grain {
            at: Vec2::ZERO,
            vel: Vec2::ZERO,
            angle: 0.0,
            spin: 0.0,
            size: 10.0,
            kind: 1,
            shape: 0,
            level: 0,
        });
        sand.add(&born);
        mean(&mut sand, 6000)
    };
    assert!(alone > 1.0, "the sand is close enough to have neighbours: {alone}");
    assert!(with_big < 1.5 * alone, "with the big grain {with_big}, alone {alone}");
}
