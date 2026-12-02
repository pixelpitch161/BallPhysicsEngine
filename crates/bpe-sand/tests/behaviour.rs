//! Heaps, mixes and rocks behave as the sketch (`docs/superpowers/plans/sand-mode/s1-engine.md`,
//! Task 10): the sketch's heap x 3 (its box, spout and pour) poured 10 s and left 3 s, its slope
//! read as the sketch reads it, against the sketch's own slopes over fourteen seeds (the hand-over's
//! six, `/mnt/project-files/ballphysics/sand-mode/s1-handover.md`, and eight more, 23 to 53). A heap
//! of a few hundred grains reads several degrees differently from seed to seed (the sketch's own from
//! 20 to 31 degrees), so means of four seeds are compared.
//!
//! Each check runs twice: quick, on every pull request (smaller heaps from fewer seeds, the coarser
//! grains, held to what the quick heaps measured), and at full size as a measuring run, ignored
//! here and run on the owner's card by "Sand on the owner's card" (`sand-card.yml`, what `checks`;
//! `docs/notes/sand.md`). The full-size checks took 18 to 23 minutes each in the card job's debug
//! build. Slow on a software card: run the full-size ones in release.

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

/// How a check's heaps are poured: seconds pouring, then seconds left still, from which seeds.
#[derive(Debug)]
struct Heaps {
    pour: f32,
    still: f32,
    seeds: &'static [u32],
}

/// The sketch's own heaps: poured 10 s and left 3 s, four seeds.
const FULL: Heaps = Heaps { pour: 10.0, still: 3.0, seeds: &[3, 7, 11, 13] };

/// Every pull request's: poured 6 s (about three quarters as tall) and left 2 s, two seeds.
const QUICK: Heaps = Heaps { pour: 6.0, still: 2.0, seeds: &[3, 7] };

fn knobs(preset: Preset, size: f32, seed: u32) -> SandKind {
    SandKind { size, seed, ..SandKind::preset(preset) }
}

/// A heap of `kind` at `k` world px a sketch px, poured at the sketch's Rate `rate` and left still as
/// `heaps` says: its grains.
fn rested(gpu: &Arc<SandGpu>, kind: &SandKind, rate: f32, k: f32, heaps: &Heaps) -> Vec<GrainOut> {
    let mut run = scenes::heap_scaled(std::slice::from_ref(kind), sketch_rate(rate), k).start(gpu);
    run.run_to(heaps.pour);
    run.stop_pouring();
    run.run_to(heaps.pour + heaps.still);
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
fn mean_slope(gpu: &Arc<SandGpu>, preset: Preset, size: f32, rate: f32, k: f32, heaps: &Heaps) -> f32 {
    static KEPT: OnceLock<Mutex<HashMap<String, f32>>> = OnceLock::new();
    let key = format!("{preset:?} {size} {rate} {k} {heaps:?}");
    if let Some(s) = KEPT.get_or_init(Default::default).lock().unwrap().get(&key) {
        return *s;
    }
    let slopes: Vec<f32> = heaps
        .seeds
        .iter()
        .map(|&seed| {
            let grains = rested(gpu, &knobs(preset, size, seed), rate, k, heaps);
            slope(&grains, size, k).unwrap_or_else(|| panic!("{preset:?} at {size} px, seed {seed}: no slope"))
        })
        .collect();
    let mean = slopes.iter().sum::<f32>() / slopes.len() as f32;
    eprintln!("{preset:?} knobs at {size} px (box x {k}, {heaps:?}): slopes {slopes:?}, mean {mean:.1}");
    KEPT.get_or_init(Default::default).lock().unwrap().insert(key, mean);
    mean
}

/// The 28.4 px heaps (the closest to the sketch's at full size: 21.5 and 30.3 degrees against its 22.6
/// and 29.6), quick. A smaller heap stands lower than a full one, rocks the most (they lock by their
/// numbers): the quick heaps stood at 20.4 and 24.7 degrees on the software card (2026-12-02) while the
/// full-size ones stood at the sketch's, so the quick check holds them within 4 degrees of that and the
/// full-size run compares with the sketch.
#[test]
fn heaps_stand_at_the_sketchs_slopes() {
    let Some(gpu) = card() else { return };
    // (knobs, size, the sketch's Rate, the quick heaps' slope while the full-size ones stand at the sketch's)
    for (preset, size, rate, want) in [(Preset::BeachSand, 28.4, 0.6, 20.4), (Preset::Rocky, 28.4, 0.65, 24.7)] {
        let got = mean_slope(&gpu, preset, size, rate, 3.0, &QUICK);
        assert!((got - want).abs() < 4.0, "{preset:?} at {size} px stands at {got:.1} degrees, quick heaps at {want}");
    }
}

/// The sketch's three heaps at full size, four seeds each, within 4 degrees (a measuring run).
#[test]
#[ignore = "measuring run, full size: sand-card.yml (what: checks) runs it on the owner's card"]
fn heaps_stand_at_the_sketchs_slopes_full_size() {
    let Some(gpu) = card() else { return };
    // (knobs, size, the sketch's Rate, the sketch's 14-seed mean)
    for (preset, size, rate, want) in
        [(Preset::BeachSand, 18.4, 0.5, 25.9), (Preset::BeachSand, 28.4, 0.6, 22.6), (Preset::Rocky, 28.4, 0.65, 29.6)]
    {
        let got = mean_slope(&gpu, preset, size, rate, 3.0, &FULL);
        assert!((got - want).abs() < 4.0, "{preset:?} at {size} px stands at {got:.1} degrees, the sketch at {want}");
    }
}

/// The same knobs at `sizes`, each in the sketch's box scaled with it: the most and least of their mean slopes.
fn alike_at(gpu: &Arc<SandGpu>, sizes: &[f32], heaps: &Heaps) -> Vec<f32> {
    sizes.iter().map(|&size| mean_slope(gpu, Preset::BeachSand, size, 0.5, 3.0 * size / 18.4, heaps)).collect()
}

fn spread(slopes: &[f32]) -> f32 {
    let (lo, hi) = slopes.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), s| (a.min(*s), b.max(*s)));
    hi - lo
}

/// The same knobs at 5 and 10 px stand within 8 degrees of each other, quick (the finer sizes take many more steps a
/// frame: 2 px five times 10 px's). Two seeds a size read far apart in these small heaps (24.2 and 30.1 degrees at
/// 5 px on the owner's card; means 27.2 and 21.1 there, 23.4 and 26.1 on the software card), so the quick check
/// leaves room for that and the full-size run, four seeds a size, holds them within 5.
#[test]
fn the_same_knobs_stand_alike_at_any_size() {
    let Some(gpu) = card() else { return };
    let slopes = alike_at(&gpu, &[5.0, 10.0], &QUICK);
    assert!(spread(&slopes) < 8.0, "Beach knobs at 5 and 10 px stand at {slopes:?}");
}

/// The spec's sizes: the same knobs at 2, 4 and 10 px, each in the sketch's box scaled with it, within a few degrees
/// of each other. Means of four seeds, as one heap reads several degrees from another (two seeds a size read 28.8,
/// 26.1 and 30.7 on the owner's card: their spread is mostly the seeds'). A measuring run.
#[test]
#[ignore = "measuring run, full size: sand-card.yml (what: checks) runs it on the owner's card"]
fn the_same_knobs_stand_alike_at_any_size_full_size() {
    let Some(gpu) = card() else { return };
    let slopes = alike_at(&gpu, &[2.0, 4.0, 10.0], &FULL);
    assert!(spread(&slopes) < 5.0, "Beach knobs at 2, 4 and 10 px stand at {slopes:?}");
}

/// The mixed heap's grains: Beach knobs at `size` px with the sketch's widest mix (largest 4.8 times the smallest),
/// poured into the sketch's box at the screen's scale.
const MIXED: f32 = 4.8;

/// A mixed heap's surface grains: the mean size at its foot over the mean size at its top.
fn foot_over_top(gpu: &Arc<SandGpu>, size: f32, seed: u32, heaps: &Heaps) -> f32 {
    let kind = SandKind { size, mix: MIXED, seed, ..SandKind::preset(Preset::BeachSand) };
    let grains = rested(gpu, &kind, 0.5, 3.0, heaps);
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

/// The foot's grains over the top's, each seed's, and their mean.
fn sorted(gpu: &Arc<SandGpu>, heaps: &Heaps) -> (Vec<f32>, f32) {
    let ratios: Vec<f32> = heaps.seeds.iter().map(|&seed| foot_over_top(gpu, 9.2, seed, heaps)).collect();
    let mean = ratios.iter().sum::<f32>() / ratios.len() as f32;
    eprintln!("mixed heaps ({heaps:?}): the foot's grains over the top's {ratios:?}, mean {mean:.3}");
    (ratios, mean)
}

/// The mixed heap of 9.2 px grains (it needs the box's width to sort: fewer across sort little), poured its full 10 s
/// but from one seed (each of four read over 1 at full size) and left still 1 s (it sleeps within a second of the pour
/// stopping), quick.
#[test]
fn a_mixed_pour_sends_big_grains_to_the_foot() {
    let Some(gpu) = card() else { return };
    let (ratios, mean) = sorted(&gpu, &Heaps { pour: 10.0, still: 1.0, seeds: &[3] });
    assert!(mean > 1.0, "the foot's grains are {mean:.3} times the top's: {ratios:?}");
}

/// More big grains at the foot than at the top (the spec's words), in a heap of mixed Beach sand at 9.2 px (4.2 to
/// 20 px) in the sketch's box, 117 middle grains across. Sizes sort as the pour runs down the heap's face, the small
/// grains falling through the gaps and stopping first, so a face only a few grains deep sorts little: the sketch's
/// own heap of grains twice the size (59 across) read 0.99 to 1.16 this way, a mean of 1.08, but much of that came
/// from its buried grains spinning back and forth (its rolling took more than all of a small grain's roll when it had
/// four or more contacts). The engine's grains don't, and there that heap reads 0.93 to 1.01; this one 1.03 to 1.17,
/// a mean of 1.09, on the software card. A measuring run.
#[test]
#[ignore = "measuring run, full size: sand-card.yml (what: checks) runs it on the owner's card"]
fn a_mixed_pour_sends_big_grains_to_the_foot_full_size() {
    let Some(gpu) = card() else { return };
    let (ratios, mean) = sorted(&gpu, &FULL);
    assert!(mean > 1.0, "the foot's grains are {mean:.3} times the top's: {ratios:?}");
}

/// Rocky knobs stand at least 2 degrees steeper than Beach knobs, 28.4 px heaps, quick (4.3 degrees apart in the
/// quick heaps, each seed's about the same, and 8.8 at full size, where the measuring run asks for 3).
#[test]
fn rocks_lock_steeper_than_round_sand() {
    let Some(gpu) = card() else { return };
    let beach = mean_slope(&gpu, Preset::BeachSand, 28.4, 0.6, 3.0, &QUICK);
    let rocky = mean_slope(&gpu, Preset::Rocky, 28.4, 0.65, 3.0, &QUICK);
    assert!(rocky >= beach + 2.0, "Rocky knobs stand at {rocky:.1} degrees, Beach knobs at {beach:.1}");
}

/// The same at full size (a measuring run).
#[test]
#[ignore = "measuring run, full size: sand-card.yml (what: checks) runs it on the owner's card"]
fn rocks_lock_steeper_than_round_sand_full_size() {
    let Some(gpu) = card() else { return };
    let beach = mean_slope(&gpu, Preset::BeachSand, 28.4, 0.6, 3.0, &FULL);
    let rocky = mean_slope(&gpu, Preset::Rocky, 28.4, 0.65, 3.0, &FULL);
    assert!(rocky >= beach + 3.0, "Rocky knobs stand at {rocky:.1} degrees, Beach knobs at {beach:.1}");
}
