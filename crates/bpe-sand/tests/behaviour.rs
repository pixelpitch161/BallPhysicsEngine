//! Heaps, mixes and rocks behave as the sketch (`docs/superpowers/plans/sand-mode/s1-engine.md`,
//! Task 10): the sketch's heap x 3 (its box, spout and pour) poured 10 s and left 3 s, its slope
//! read as the sketch reads it, against the sketch's own slopes over fourteen seeds (the hand-over's
//! six, `/mnt/project-files/ballphysics/sand-mode/s1-handover.md`, and eight more, 23 to 53). A heap
//! of a few hundred grains reads several degrees differently from seed to seed (the sketch's own from
//! 20 to 31 degrees), so means of four seeds are compared. Slow on a software card: run these in
//! release.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use bpe_sand::probe::{column_tops, heap_slope};
use bpe_sand::scenes::{self, sketch_rate};
use bpe_sand::{GrainOut, Preset, SandGpu, SandKind};

fn card() -> Option<Arc<SandGpu>> {
    static CARD: OnceLock<Option<Arc<SandGpu>>> = OnceLock::new();
    CARD.get_or_init(|| {
        let (device, queue) = bpe_gfx::test_device().ok()?;
        Some(SandGpu::new(&device, &queue))
    })
    .clone()
}

const SEEDS: [u32; 4] = [3, 7, 11, 13];

fn knobs(preset: Preset, size: f32, seed: u32) -> SandKind {
    SandKind { size, seed, ..SandKind::preset(preset) }
}

/// A heap of `kind` at `k` world px a sketch px, poured 10 s at the sketch's Rate `rate` and left
/// 3 s: its grains.
fn rested(gpu: &Arc<SandGpu>, kind: &SandKind, rate: f32, k: f32) -> Vec<GrainOut> {
    let mut run = scenes::heap_scaled(std::slice::from_ref(kind), sketch_rate(rate), k).start(gpu);
    run.run_to(10.0);
    run.stop_pouring();
    run.run_to(13.0);
    run.sand.wait();
    run.sand.read()
}

/// The sketch's slope of a rested heap in its box at `k`: columns a grain wide (at least 3 sketch px).
fn slope(grains: &[GrainOut], size: f32, k: f32) -> Option<f32> {
    let width = size.max(3.0 * k);
    // The sketch's columns from its box's left edge (sketch x 0), on the floor (world y 900).
    let left = -180.0 * k;
    let count = ((360.0 * k) / width).ceil() as usize;
    let tops = column_tops(grains, left, width, count, 900.0, 12.0 * k);
    // (The sketch's least height, 60 of its px.)
    heap_slope(&tops, width, size, 60.0 * k)
}

/// The mean slope over the seeds (kept, as several tests ask for the same heaps).
fn mean_slope(gpu: &Arc<SandGpu>, preset: Preset, size: f32, rate: f32, k: f32, seeds: &[u32]) -> f32 {
    static KEPT: OnceLock<Mutex<HashMap<String, f32>>> = OnceLock::new();
    let key = format!("{preset:?} {size} {rate} {k} {seeds:?}");
    if let Some(s) = KEPT.get_or_init(Default::default).lock().unwrap().get(&key) {
        return *s;
    }
    let slopes: Vec<f32> = seeds
        .iter()
        .map(|&seed| {
            let grains = rested(gpu, &knobs(preset, size, seed), rate, k);
            slope(&grains, size, k).unwrap_or_else(|| panic!("{preset:?} at {size} px, seed {seed}: no slope"))
        })
        .collect();
    let mean = slopes.iter().sum::<f32>() / slopes.len() as f32;
    eprintln!("{preset:?} knobs at {size} px (box x {k}): slopes {slopes:?}, mean {mean:.1}");
    KEPT.get_or_init(Default::default).lock().unwrap().insert(key, mean);
    mean
}

#[test]
fn heaps_stand_at_the_sketchs_slopes() {
    let Some(gpu) = card() else { return };
    // (knobs, size, the sketch's Rate, the sketch's 14-seed mean)
    for (preset, size, rate, want) in
        [(Preset::BeachSand, 18.4, 0.5, 25.9), (Preset::BeachSand, 28.4, 0.6, 22.6), (Preset::Rocky, 28.4, 0.65, 29.6)]
    {
        let got = mean_slope(&gpu, preset, size, rate, 3.0, &SEEDS);
        assert!((got - want).abs() < 4.0, "{preset:?} at {size} px stands at {got:.1} degrees, the sketch at {want}");
    }
}

/// The spec's sizes: the same knobs at 2, 4 and 10 px, each in the sketch's box scaled with it, within a few degrees
/// of each other. Means of four seeds, as one heap reads several degrees from another (two seeds a size read 28.8,
/// 26.1 and 30.7 on the owner's card: their spread is mostly the seeds').
#[test]
fn the_same_knobs_stand_alike_at_any_size() {
    let Some(gpu) = card() else { return };
    let slopes: Vec<f32> = [2.0f32, 4.0, 10.0]
        .iter()
        .map(|&size| mean_slope(&gpu, Preset::BeachSand, size, 0.5, 3.0 * size / 18.4, &SEEDS))
        .collect();
    let (lo, hi) = slopes.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), s| (a.min(*s), b.max(*s)));
    assert!(hi - lo < 5.0, "Beach knobs at 2, 4 and 10 px stand at {slopes:?}");
}

/// The mixed heap's grains: Beach knobs at `size` px with the sketch's widest mix (largest 4.8 times the smallest),
/// poured into the sketch's box at the screen's scale.
const MIXED: f32 = 4.8;

/// A mixed heap's surface grains: the mean size at its foot over the mean size at its top.
fn foot_over_top(gpu: &Arc<SandGpu>, size: f32, seed: u32) -> f32 {
    let kind = SandKind { size, mix: MIXED, seed, ..SandKind::preset(Preset::BeachSand) };
    let grains = rested(gpu, &kind, 0.5, 3.0);
    let resting: Vec<&GrainOut> = grains.iter().filter(|g| g.alive && g.at.y < 905.0).collect();
    // Columns a middle grain wide across the box (1080 px from -540).
    let count = (1080.0 / size).ceil() as usize;
    let column = |x: f32| (((x + 540.0) / size).floor().max(0.0) as usize).min(count - 1);
    let tops = column_tops(&grains, -540.0, size, count, 900.0, 36.0);
    let (peak_c, peak_top) = tops
        .iter()
        .enumerate()
        .skip(2)
        .take(count - 4)
        .fold((0, f32::INFINITY), |a, (c, t)| if *t < a.1 { (c, *t) } else { a });
    let peak_x = -540.0 + size * (peak_c as f32 + 0.5);
    let height = 900.0 - peak_top;
    // The surface: grains within two of the biggest grains of their column's top.
    let deep = 2.0 * kind.largest();
    let surface = |g: &&&GrainOut| g.at.y - tops[column(g.at.x)] < deep;
    let mean = |v: Vec<&&GrainOut>| v.iter().map(|g| g.size).sum::<f32>() / v.len().max(1) as f32;
    let foot: Vec<&&GrainOut> = resting.iter().filter(surface).filter(|g| (g.at.x - peak_x).abs() > 390.0).collect();
    let top: Vec<&&GrainOut> = resting.iter().filter(surface).filter(|g| g.at.y < peak_top + 0.25 * height).collect();
    let (foot_n, top_n) = (foot.len(), top.len());
    let (at_foot, at_top) = (mean(foot), mean(top));
    eprintln!(
        "mixed heap at {size} px, seed {seed}: {foot_n} grains at the foot, mean {at_foot:.1} px; {top_n} at the top, \
         mean {at_top:.1} px"
    );
    assert!(foot_n >= 10 && top_n >= 10, "seed {seed}: {foot_n} at the foot, {top_n} at the top");
    at_foot / at_top
}

/// More big grains at the foot than at the top (the spec's words), in a heap of mixed Beach sand at 9.2 px (4.2 to
/// 20 px) in the sketch's box, 117 middle grains across. Sizes sort as the pour runs down the heap's face, the small
/// grains falling through the gaps and stopping first, so a face only a few grains deep sorts little: the sketch's
/// own heap of grains twice the size (59 across) read 0.99 to 1.16 this way, a mean of 1.08, but much of that came
/// from its buried grains spinning back and forth (its rolling took more than all of a small grain's roll when it had
/// four or more contacts). The engine's grains don't, and there that heap reads 0.93 to 1.01; this one 1.03 to 1.17,
/// a mean of 1.09, on the software card.
#[test]
fn a_mixed_pour_sends_big_grains_to_the_foot() {
    let Some(gpu) = card() else { return };
    let ratios: Vec<f32> = SEEDS.iter().map(|&seed| foot_over_top(&gpu, 9.2, seed)).collect();
    let mean = ratios.iter().sum::<f32>() / ratios.len() as f32;
    eprintln!("mixed heaps: the foot's grains over the top's {ratios:?}, mean {mean:.3}");
    assert!(mean > 1.0, "the foot's grains are {mean:.3} times the top's: {ratios:?}");
}

#[test]
fn rocks_lock_steeper_than_round_sand() {
    let Some(gpu) = card() else { return };
    let beach = mean_slope(&gpu, Preset::BeachSand, 28.4, 0.6, 3.0, &SEEDS);
    let rocky = mean_slope(&gpu, Preset::Rocky, 28.4, 0.65, 3.0, &SEEDS);
    assert!(rocky >= beach + 3.0, "Rocky knobs stand at {rocky:.1} degrees, Beach knobs at {beach:.1}");
}
