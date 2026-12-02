//! Sleeping and waking (`docs/superpowers/plans/sand-mode/s1-engine.md`, Task 5), on the sketch's
//! setups with 8 px Beach-feel grains.

use std::sync::Arc;

use bpe_sand::probe::{NeckCounter, column_tops, steepest, still_count};
use bpe_sand::scenes::{self, FUNNEL_HOLE, Running, SKETCH_RATE};
use bpe_sand::{Grain, GrainOut, Preset, SandGpu, SandKind};
use bpe_water::Solid;
use glam::Vec2;

fn card() -> Option<Arc<SandGpu>> {
    let (device, queue) = bpe_gfx::test_device().ok()?;
    Some(SandGpu::new(&device, &queue))
}

fn beach8() -> SandKind {
    SandKind { size: 8.0, ..SandKind::preset(Preset::BeachSand) }
}

/// Still: under a tenth of a pixel a frame (a surface grain may creep that slowly for a while; on the
/// owner's card one was measured at 3.7 px/s six seconds after the pour, on the software card under 3).
const STILL: f32 = 6.0;

fn fastest(grains: &[GrainOut]) -> f32 {
    grains.iter().filter(|g| g.alive).map(|g| g.vel.length()).fold(0.0, f32::max)
}

/// The grains moving faster than 1 px/s and the fastest of them: where, how fast, how deep under its
/// column's top, and whether it slept in `before` (for a failure's message).
fn moving(grains: &[GrainOut], before: &[GrainOut]) -> String {
    let tops = column_tops(grains, -540.0, 8.0, 135, 900.0, f32::INFINITY);
    let fast: Vec<usize> = (0..grains.len()).filter(|&i| grains[i].alive && grains[i].vel.length() > 1.0).collect();
    let Some(&i) = fast.iter().max_by(|&&a, &&b| grains[a].vel.length().total_cmp(&grains[b].vel.length())) else {
        return "nothing moves".into();
    };
    let g = &grains[i];
    let c = (((g.at.x + 540.0) / 8.0).floor().max(0.0) as usize).min(134);
    format!(
        "{} grains over 1 px/s; the fastest, {i}, at {} moving {} ({} px), {:.1} sizes under its column's top, \
         asleep before: {}",
        fast.len(),
        g.at,
        g.vel,
        g.size,
        (g.at.y - tops[c]) / g.size,
        before.get(i).is_some_and(|b| b.asleep)
    )
}

fn alive(grains: &[GrainOut]) -> usize {
    grains.iter().filter(|g| g.alive).count()
}

/// The awake grains are within `sizes` grain sizes of the surface: the lowest top of their column and
/// the two either side (as the engine measures it, so a grain at a rock's edge on a slope counts as
/// near the slope's surface, not as deep under the rock). Two in a hundred may be deeper: a grain
/// resting only on contacts under 17 degrees from level isn't held (the sketch's rule) and stays
/// awake, still, where it is wedged (about one in a hundred in a poured heap, a few more after a
/// rock has shaken it).
fn awake_only_on_top(grains: &[GrainOut], sizes: f32) -> Result<(), String> {
    let (left, width) = (-540.0, 8.0);
    let tops = column_tops(grains, left, width, 135, 900.0, f32::INFINITY);
    let mut deep = Vec::new();
    for g in grains.iter().filter(|g| g.alive && !g.asleep) {
        let c = (((g.at.x - left) / width).floor() as usize).min(134);
        let low = tops[c.saturating_sub(2)..(c + 3).min(135)].iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let depth = g.at.y - low;
        if depth > sizes * g.size {
            deep.push((depth, *g));
        }
    }
    if deep.len() * 50 > alive(grains) {
        return Err(format!("{} awake grains deep, the first {} px deep: {:?}", deep.len(), deep[0].0, deep[0].1));
    }
    Ok(())
}

/// A poured heap left alone goes still and stays still: only its top layers stay awake. (The last
/// slide at its foot can come five seconds after the pour stops, as a grain creeping on the floor
/// gives way; the sketch's own heaps still have a few in a hundred grains moving three seconds after.)
#[test]
fn a_heap_left_alone_goes_still_and_stays_still() {
    let Some(gpu) = card() else { return };
    let mut run = scenes::heap(&[beach8()], 0.5 * SKETCH_RATE).start(&gpu);
    run.run_to(6.0);
    run.stop_pouring();
    run.run_to(12.0);
    run.sand.wait();
    let then = run.sand.read();
    assert!(
        fastest(&then) < STILL,
        "a grain still moves at {} px/s 6 s after the pour: {}",
        fastest(&then),
        moving(&then, &[])
    );
    let still_then = still_count(&then);
    run.run_to(14.0);
    run.sand.wait();
    let grains = run.sand.read();
    let report = run.sand.report();
    let n = alive(&grains);
    assert!(n > 800, "the heap holds {n} grains");
    assert!(fastest(&grains) < STILL, "a grain still moves at {} px/s: {}", fastest(&grains), moving(&grains, &then));
    let awake = n - still_count(&grains);
    eprintln!("heap: {n} grains, {awake} awake ({:.1} %), report {report:?}", 100.0 * awake as f32 / n as f32);
    assert_eq!(report.awake as usize, awake);
    // A heap of about a thousand 8 px grains has about three of its fifty layers in its surface.
    assert!(awake * 100 < 30 * n, "{awake} of {n} awake");
    awake_only_on_top(&grains, 4.0).unwrap();
    // (A grain at the surface may wake and sleep again as the creep under it settles.)
    assert!(
        still_count(&grains) * 100 >= still_then * 99,
        "it stays still: {} asleep, {still_then} before",
        still_count(&grains)
    );
}

/// A column released by taking its gate away slumps to a heap with no cliff.
#[test]
fn a_released_column_leaves_no_cliff() {
    let Some(gpu) = card() else { return };
    let mut run = scenes::column(&[beach8()], 300.0, 200.0).start(&gpu);
    run.sand.wait();
    let before = run.sand.read();
    let width = 8.0;
    let left = -531.0;
    let tops = column_tops(&before, left, width, 30, 900.0, f32::INFINITY);
    // (Packed in nesting rows, it settles a few percent: 277 px on the owner's card.)
    assert!(tops[5] < 900.0 - 270.0, "the column stands about 300 px tall: {}", tops[5]);
    run.run_to(4.0);
    run.sand.wait();
    let grains = run.sand.read();
    let tops = column_tops(&grains, left, width, 120, 900.0, f32::INFINITY);
    // (The first two columns are the wall's.)
    let steep = steepest(&tops[2..], width, 5);
    assert!(steep < 45.0, "the steepest 40 px is {steep} degrees: {tops:?}");
    assert!(tops[3] > 900.0 - 250.0, "the column fell: {}", tops[3]);
}

/// An hourglass drains to empty at a steady rate.
#[test]
fn an_hourglass_drains_to_empty_at_a_steady_rate() {
    let Some(gpu) = card() else { return };
    let neck = 7.0 * 8.0;
    let mut run = scenes::hourglass(&[beach8()], neck, 0.5).start(&gpu);
    let (middle, width) = scenes::hourglass_neck(neck);
    let mut counter = NeckCounter::new(middle, width);
    run.sand.wait();
    let first = run.sand.read();
    let above = first.iter().filter(|g| g.at.y < middle.y).count();
    assert!(above > 2000, "the top bulb holds {above} grains");
    assert!(fastest(&first) < 2.0, "the fill is settled at frame 0: {}", fastest(&first));
    counter.see(&first, 0.0);
    let mut empty = None;
    while run.sand.frames() < 3600 {
        for _ in 0..6 {
            run.frame();
        }
        let t = run.sand.frames() as f32 / 60.0;
        let grains = run.sand.read();
        counter.see(&grains, t);
        if !grains.iter().any(|g| g.alive && g.at.y < middle.y) {
            empty = Some(t);
            break;
        }
    }
    let end = empty.expect("the top bulb empties within 60 s");
    let start = counter.crossings.first().copied().unwrap_or(0.0);
    let span = end - start;
    let early = counter.rate(start, start + 0.25 * span);
    let late = counter.rate(start + 0.75 * span, end);
    eprintln!("hourglass: {above} grains through in {span} s, {early} then {late} a second");
    assert!(counter.crossings.len() * 10 >= above * 9, "{} of {above} counted", counter.crossings.len());
    assert!((late - early).abs() < 0.15 * early, "{early} a second at first, {late} at the end");
}

/// A funnel with a hole six sizes wide drains to empty.
#[test]
fn a_funnel_drains_to_empty() {
    let Some(gpu) = card() else { return };
    let mut run = scenes::funnel(&[beach8()], 6.0 * 8.0, 0.5).start(&gpu);
    run.sand.wait();
    let at_first = run.sand.read().iter().filter(|g| g.at.y < FUNNEL_HOLE).count();
    assert!(at_first > 500, "the funnel holds {at_first}");
    let mut empty = false;
    while run.sand.frames() < 1800 && !empty {
        for _ in 0..30 {
            run.frame();
        }
        empty = !run.sand.read().iter().any(|g| g.alive && g.at.y < FUNNEL_HOLE - 4.0);
    }
    assert!(empty, "grains are left in the funnel after 30 s");
}

/// A rock dropped on a still heap wakes the grains near it, comes to rest, and the heap goes still
/// again.
#[test]
fn a_rock_dropped_on_a_still_heap_wakes_it() {
    let Some(gpu) = card() else { return };
    let rocky = SandKind::preset(Preset::Rocky);
    let mut run = scenes::heap(&[beach8(), rocky], 0.5 * SKETCH_RATE).start(&gpu);
    run.run_to(6.0);
    run.stop_pouring();
    run.run_to(11.0);
    run.sand.wait();
    let still = run.sand.read();
    let awake_before = alive(&still) - still_count(&still);
    let tops = column_tops(&still, -540.0, 8.0, 135, 900.0, f32::INFINITY);
    let x = 160.0;
    let top = tops[((x + 540.0) / 8.0) as usize];
    assert!(top < 800.0, "the heap is there at x {x}: {top}");
    let rock = Grain {
        at: Vec2::new(x, top - 300.0),
        vel: Vec2::ZERO,
        angle: 0.3,
        spin: 0.0,
        size: 45.0,
        kind: 1,
        shape: 3,
        level: 0,
    };
    assert_eq!(run.sand.add(&[rock]), 1);
    let serial = still.len();
    let mut woke = 0;
    let mut hit = None;
    let mut most = 0.0f32;
    for f in 0..40 {
        run.frame();
        let grains = run.sand.read();
        let r = grains[serial];
        most = most.max(r.vel.y);
        if hit.is_none() && most > 500.0 && r.vel.y < 0.5 * most {
            hit = Some(f);
        }
        if let Some(h) = hit {
            let awake = alive(&grains) - still_count(&grains);
            if f <= h + 3 {
                woke = woke.max(awake.saturating_sub(awake_before));
            }
        }
    }
    assert!(hit.is_some(), "the rock hit the heap");
    assert!(woke > 50, "only {woke} grains woke near the rock");
    let t = run.sand.frames() as f32 / 60.0;
    run.run_to(t + 4.0);
    run.sand.wait();
    let after = run.sand.read();
    assert!(after[serial].alive && after[serial].vel.length() < 3.0, "the rock rests: {:?}", after[serial]);
    assert!(fastest(&after) < 3.0, "the heap is still again: {}", fastest(&after));
    awake_only_on_top(&after, 4.0).unwrap();
}

/// Taking the floor from under a sleeping column wakes every grain it held.
#[test]
fn taking_the_floor_away_wakes_what_it_held() {
    let Some(gpu) = card() else { return };
    let mut scene = scenes::column(&[beach8()], 300.0, 200.0);
    let gate = std::mem::take(&mut scene.gate);
    scene.solids.extend(gate);
    let mut run: Running = scene.start(&gpu);
    run.run_to(3.0);
    run.sand.wait();
    let before = run.sand.read();
    assert!(still_count(&before) * 2 > alive(&before), "{} of {} asleep", still_count(&before), alive(&before));
    let mut no_floor = run.scene.clone();
    no_floor.solids.retain(|s| !matches!(s, Solid::Line { a, b, .. } if (a.y - b.y).abs() < 1.0 && a.y > 800.0));
    assert_eq!(no_floor.solids.len() + 1, run.scene.solids.len(), "the floor is taken");
    run.sand.set_field(&no_floor.field(false));
    run.run_to(4.0);
    run.sand.wait();
    let after = run.sand.read();
    for (a, b) in after.iter().zip(&before) {
        assert!(!a.alive || a.at.y > b.at.y + 20.0, "a grain stayed: {b:?} -> {a:?}");
    }
}
