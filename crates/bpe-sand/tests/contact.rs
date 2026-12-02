//! Contacts: the push, the sideways spring, rolling, walls (`docs/superpowers/plans/sand-mode/s1-engine.md`,
//! Task 4).

use bpe_core::maths::Maths;
use std::sync::Arc;

use bpe_sand::numbers::{GRAVITY, SPEED_CAP, damping, hash4, unit};
use bpe_sand::{Grain, GrainOut, Preset, Sand, SandGpu, SandKind, Shapes, Spout};
use bpe_water::{Solid, SolidField};
use glam::Vec2;

fn card() -> Option<Arc<SandGpu>> {
    let (device, queue) = bpe_gfx::test_device().ok()?;
    Some(SandGpu::new(&device, &queue))
}

fn grain(at: Vec2, size: f32, kind: u8) -> Grain {
    Grain { at, vel: Vec2::ZERO, angle: 0.0, spin: 0.0, size, kind, shape: 0, level: 0 }
}

fn field(kinds: &[SandKind], lo: Vec2, hi: Vec2, solids: &[Solid]) -> SolidField {
    let layout = Sand::field_layout(kinds, lo, hi);
    SolidField::build_least(layout, solids, bpe_water::drops::LEAST_WALL * layout.cell)
}

fn mass(shapes: &[Shapes], g: &GrainOut) -> f32 {
    shapes[g.kind as usize].get(g.shape, g.size).area * g.size * g.size
}

fn round(size: f32, grip: f32, rolling: f32, bounce: f32) -> SandKind {
    SandKind { size, mix: 1.0, corners: 0.0, grip, rolling, bounce, ..SandKind::default() }
}

/// The rebound of the sketch's contact law at Bounce `e`: its spring and damping never pull, so a
/// grain leaves the floor a little before the spring would have pulled it back and comes away a
/// little faster than `e` at low Bounce (0.29 at 0.2). Worked out with tiny steps; it depends on the
/// damping ratio alone.
fn law_bounce(e: f32) -> f32 {
    let z = f64::from(damping(e));
    let (k, m) = (1.0f64, 1.0f64);
    let gn = 2.0 * z * (k * m).sqrt();
    let dt = 1e-4;
    let (mut x, mut v) = (0.0f64, 1.0f64);
    loop {
        let f = (k * x + gn * v).max(0.0);
        v -= f / m * dt;
        x += v * dt;
        if x <= 0.0 {
            return -v as f32;
        }
    }
}

/// A grain dropped onto a floor comes back up as high as its Bounce says (rebound speed over landing
/// speed is the square root of the heights), within 0.05 of the sketch's law and in Bounce's order.
#[test]
fn a_dropped_grain_bounces_as_its_bounce_says() {
    let Some(gpu) = card() else { return };
    let mut last = 0.0;
    for bounce in [0.2, 0.5, 0.8] {
        let kinds = [round(10.0, 0.6, 0.2, bounce)];
        let floor = Solid::rect(Vec2::new(-100.0, 200.0), Vec2::new(100.0, 300.0), true, 0.0);
        let f = field(&kinds, Vec2::new(-100.0, -50.0), Vec2::new(100.0, 300.0), &[floor]);
        let mut sand = Sand::new(gpu.clone(), &f, GRAVITY, &kinds);
        let start = 0.0;
        sand.add(&[grain(Vec2::new(0.0, start), 10.0, 0)]);
        let rest = 200.0 - 5.0;
        // The top of the first rebound: the frames either side of it are within half a frame of it.
        let mut up = false;
        let mut top = f32::INFINITY;
        for _ in 0..90 {
            sand.frame();
            sand.wait();
            let g = sand.read()[0];
            up |= g.vel.y < 0.0;
            if up {
                top = top.min(g.at.y);
                if g.vel.y > 0.0 {
                    break;
                }
            }
        }
        let landed = up;
        assert!(landed && top.is_finite());
        let e = ((rest - top) / (rest - start)).sqrt();
        let law = law_bounce(bounce);
        assert!((e - law).abs() < 0.05, "Bounce {bounce}: it came back {e} of its speed, the law says {law}");
        assert!((law - bounce).abs() < 0.13 && e > last, "Bounce {bounce}: {e} after {last}");
        last = e;
    }
}

/// A slope from the left down to the right, `degrees` steep, through the middle: the solid under it.
fn slope(degrees: f32, half: f32) -> (Solid, Vec2, Vec2) {
    let a = degrees.to_radians();
    let along = Vec2::new(a.det_cos(), a.det_sin());
    let down = Vec2::new(-a.det_sin(), a.det_cos());
    let points = vec![-along * half, along * half, along * half + down * 400.0, -along * half + down * 400.0];
    (Solid::Polygon { points, filled: true, thickness: 0.0 }, along, down)
}

/// Where a grain is along the slope after `seconds` (and its speed), from `s0` along it.
fn on_slope(gpu: &Arc<SandGpu>, kind: SandKind, degrees: f32, s0: f32, seconds: &[f32]) -> Vec<(f32, f32)> {
    let half = 800.0;
    let (solid, along, down) = slope(degrees, half);
    let kinds = [kind];
    let f = field(&kinds, Vec2::new(-half, -half * 0.6), Vec2::new(half, half * 0.8), &[solid]);
    let mut sand = Sand::new(gpu.clone(), &f, GRAVITY, &kinds);
    let reach = sand.shapes()[0].get(0, kind.size).reach * kind.size;
    sand.add(&[grain(along * s0 - down * (reach + 0.5), kind.size, 0)]);
    let mut out = Vec::new();
    for &t in seconds {
        while (sand.frames() as f32) < t * 60.0 {
            sand.frame();
        }
        sand.wait();
        let g = sand.read()[0];
        assert!(g.alive, "{g:?}");
        out.push((g.at.dot(along), g.vel.length()));
    }
    out
}

/// A clump that can't roll rests on a slope gentler than its Grip and slides down a steeper one.
#[test]
fn a_grain_rests_on_a_gentle_slope_and_slides_on_a_steep_one() {
    let Some(gpu) = card() else { return };
    let rock = SandKind { size: 18.0, mix: 1.0, grip: 0.5, ..SandKind::preset(Preset::Rocky) };
    let gentle = on_slope(&gpu, rock, 20.0, -600.0, &[0.5, 2.5]);
    let moved = gentle[1].0 - gentle[0].0;
    assert!(moved.abs() < 1.0, "it slid {moved} px on 20 degrees");
    let steep = on_slope(&gpu, rock, 30.0, -600.0, &[0.5, 2.5]);
    let moved = steep[1].0 - steep[0].0;
    assert!(moved > 50.0, "it slid only {moved} px on 30 degrees");
}

/// A round grain rolls only on slopes steeper than its Rolling allows (tan 10 degrees is under 0.3,
/// tan 35 over it). On the gentle one it stays put: it doesn't creep (a resistance that stopped only
/// part of the roll each step let it creep at a steady 0.7 px/s for ever).
#[test]
fn a_round_grain_rolls_only_on_slopes_steeper_than_its_rolling_allows() {
    let Some(gpu) = card() else { return };
    let ball = round(10.0, 1.0, 0.3, 0.1);
    let gentle = on_slope(&gpu, ball, 10.0, -600.0, &[1.0, 4.0]);
    assert!(gentle[0].1 < 0.05, "on 10 degrees it still moves at {} px/s after 1 s", gentle[0].1);
    let crept = gentle[1].0 - gentle[0].0;
    assert!(crept.abs() < 0.05, "on 10 degrees it crept {crept} px from 1 s to 4 s");
    let steep = on_slope(&gpu, ball, 35.0, -600.0, &[0.25, 1.0]);
    let rolled = steep[1].0 - steep[0].0;
    assert!(rolled > 150.0 && steep[1].1 > 300.0, "on 35 degrees it rolled {rolled} px, {} px/s", steep[1].1);
}

/// Every pair pushes equal and opposite: with no gravity and no walls the grains' momentum stays.
#[test]
fn pairs_push_equal_and_opposite() {
    let Some(gpu) = card() else { return };
    let kinds = [SandKind::preset(Preset::CoarseSand), SandKind::preset(Preset::BeachSand)];
    let f = field(&kinds, Vec2::splat(-1500.0), Vec2::splat(1500.0), &[]);
    let mut sand = Sand::new(gpu, &f, Vec2::ZERO, &kinds);
    let mut born = Vec::new();
    for i in 0..500u32 {
        let h = |s: u32| unit(hash4(7, i, s, 0));
        let kind = u8::from(i % 10 == 0);
        let size = kinds[kind as usize].pick_size(h(1));
        let (col, row) = (i % 25, i / 25);
        born.push(Grain {
            at: Vec2::new(col as f32 * 7.0 - 84.0, row as f32 * 7.0 - 70.0) + Vec2::new(h(2), h(3)) * 2.0,
            vel: Vec2::new(40.0, -15.0) + Vec2::new(h(4) - 0.5, h(5) - 0.5) * 100.0,
            angle: h(6) * 6.0,
            spin: (h(7) - 0.5) * 4.0,
            size,
            kind,
            shape: (h(8) * 32.0) as u8,
            level: 0,
        });
    }
    sand.add(&born);
    let shapes = sand.shapes().to_vec();
    let momentum = |gs: &[GrainOut]| gs.iter().map(|g| g.vel * mass(&shapes, g)).sum::<Vec2>();
    let before = momentum(&sand.read());
    for _ in 0..60 {
        sand.frame();
    }
    sand.wait();
    let after_grains = sand.read();
    assert!(after_grains.iter().all(|g| g.alive && g.at.is_finite() && g.vel.is_finite()));
    let size: f32 = after_grains.iter().map(|g| g.vel.length() * mass(&shapes, g)).sum();
    let after = momentum(&after_grains);
    assert!(size > before.length(), "the grains pushed each other: {size} against {}", before.length());
    assert!((after - before).length() < 1e-4 * size, "momentum {before} became {after} (size {size})");
}

/// A pen wall 1.5 px thick under 1 px sand and big rocks: `drop` is how far above the wall the sand starts (the rocks
/// 400 px above it), `frames` how long it plays. Every grain stays above the wall; most of the sand reaches it.
fn thin_wall(gpu: Arc<SandGpu>, drop: f32, frames: u32) {
    let kinds = [round(1.0, 0.5, 0.35, 0.1), SandKind::preset(Preset::Rocky)];
    let (lo, hi) = (Vec2::new(-160.0, -980.0), Vec2::new(160.0, 700.0));
    let pen = Solid::Polyline {
        points: vec![Vec2::new(-170.0, 600.0), Vec2::new(170.0, 600.0)],
        thickness: 1.5,
        square: true,
    };
    let sides = Solid::rect(Vec2::new(-156.0, -990.0), Vec2::new(156.0, 690.0), false, 4.0);
    let f = field(&kinds, lo, hi, &[pen, sides]);
    let mut sand = Sand::new(gpu, &f, GRAVITY, &kinds);
    let (sand_top, rock_top) = (600.0 - drop, 600.0 - drop - 400.0);
    let mut born = Vec::new();
    for i in 0..20u32 {
        born.push(Grain {
            shape: (i * 7 % 32) as u8,
            ..grain(Vec2::new((i % 4) as f32 * 72.0 - 108.0, rock_top + (i / 4) as f32 * 72.0), 45.0, 1)
        });
    }
    for i in 0..2000u32 {
        born.push(grain(Vec2::new((i % 140) as f32 * 2.0 - 139.0, sand_top + (i / 140) as f32 * 2.0), 1.0, 0));
    }
    sand.add(&born);
    for _ in 0..frames {
        sand.frame();
    }
    sand.wait();
    let grains = sand.read();
    let below: Vec<&GrainOut> = grains.iter().filter(|g| !g.alive || g.at.y.is_nan() || g.at.y >= 600.0).collect();
    assert!(below.is_empty(), "{} grains passed the wall, the first {:?}", below.len(), below[0]);
    assert!(grains.iter().filter(|g| g.at.y > 560.0).count() > 1000, "the sand reached the wall");
}

/// Nothing passes through a pen wall 1.5 px thick, under 1 px sand and big rocks, quick: the sand dropped from 600 px
/// above it (it lands at about 2,200 px/s after half a second, and the rocks onto it at about 2,900) and 1 s played.
#[test]
fn nothing_passes_through_a_thin_wall() {
    let Some(gpu) = card() else { return };
    thin_wall(gpu, 600.0, 60);
}

/// The same with the sand dropped from 1,140 px (the rocks at about 3,600 px/s) and 3 s played (a measuring run: 13
/// minutes in the card job's debug build).
#[test]
#[ignore = "measuring run, full size: sand-card.yml (what: checks) runs it on the owner's card"]
fn nothing_passes_through_a_thin_wall_full_size() {
    let Some(gpu) = card() else { return };
    thin_wall(gpu, 1140.0, 180);
}

/// Bounce, Grip and Rolling at their ends, with the finest sand and the biggest jagged rocks, `frames` played with
/// the spouts pouring `more` times as much and as fast: everything stays finite, under the speed cap and in its box,
/// and more than `least` grains were poured.
fn wild_ends(gpu: Arc<SandGpu>, frames: u32, more: f32, least: usize) {
    let wild = |size: f32, mix: f32, corners: f32| SandKind {
        size,
        mix,
        corners,
        grip: 0.1,
        rolling: 0.0,
        bounce: 0.85,
        ..SandKind::default()
    };
    let kinds = [wild(1.0, 10.0, 0.0), wild(100.0, 1.0, 1.0)];
    let (lo, hi) = (Vec2::new(-300.0, -500.0), Vec2::new(300.0, 500.0));
    let walls = Solid::rect(lo, hi, false, 6.0);
    let f = field(&kinds, lo - Vec2::splat(20.0), hi + Vec2::splat(20.0), &[walls]);
    let mut sand = Sand::new(gpu, &f, GRAVITY, &kinds);
    sand.set_spouts(&[
        Spout {
            kind: 0,
            at: Vec2::new(-120.0, -440.0),
            width: 40.0,
            rate: 3_000.0 * more,
            speed: 300.0 * more,
            ..Spout::default()
        },
        Spout {
            kind: 1,
            at: Vec2::new(120.0, -250.0),
            width: 100.0,
            rate: 8_000.0 * more,
            speed: 100.0 * more,
            ..Spout::default()
        },
    ]);
    for _ in 0..frames {
        sand.frame();
    }
    sand.wait();
    let grains = sand.read();
    assert!(grains.iter().filter(|g| g.kind == 1).count() >= 2, "rocks were poured");
    assert!(grains.len() > least, "sand was poured: {}", grains.len());
    for g in &grains {
        assert!(g.at.is_finite() && g.vel.is_finite() && g.angle.is_finite() && g.spin.is_finite(), "{g:?}");
        assert!(g.vel.length() <= SPEED_CAP * 1.001, "{g:?}");
        assert!(g.alive && g.at.x.abs() < 300.0 && g.at.y.abs() < 500.0, "a grain left the box: {g:?}");
    }
    assert_eq!(sand.report().left, 0);
}

/// Bounce, Grip and Rolling at their ends, with the finest sand and the biggest jagged rocks: everything stays
/// finite, under the speed cap and in its box. Quick: 1 s, the spouts pouring three times as much as fast (three
/// rocks land and bounce, the sand piles on the floor).
#[test]
fn knobs_at_their_ends_stay_finite() {
    let Some(gpu) = card() else { return };
    wild_ends(gpu, 60, 3.0, 1500);
}

/// The same for 3 s at the spouts' own rates (a measuring run: 11 minutes in the card job's debug build).
#[test]
#[ignore = "measuring run, full size: sand-card.yml (what: checks) runs it on the owner's card"]
fn knobs_at_their_ends_stay_finite_full_size() {
    let Some(gpu) = card() else { return };
    wild_ends(gpu, 180, 1.0, 1500);
}

/// A grain that touches more than its springs can hold is counted, and stays finite.
#[test]
fn springs_that_do_not_fit_are_counted() {
    let Some(gpu) = card() else { return };
    let kinds = [round(1.0, 0.5, 0.35, 0.1), round(40.0, 0.5, 0.2, 0.1)];
    let f = field(&kinds, Vec2::splat(-400.0), Vec2::splat(400.0), &[]);
    let mut sand = Sand::new(gpu, &f, Vec2::ZERO, &kinds);
    let mut born = vec![grain(Vec2::ZERO, 40.0, 1)];
    for i in 0..8000u32 {
        let h = |s: u32| unit(hash4(9, i, s, 0));
        let a = h(1) * std::f32::consts::TAU;
        let r = 20.0 + 10.0 * h(2);
        born.push(grain(Vec2::new(a.det_cos(), a.det_sin()) * r, 1.0, 0));
    }
    sand.add(&born);
    sand.frame();
    sand.wait();
    assert!(sand.report().overflow > 0, "{:?}", sand.report());
    for _ in 0..4 {
        sand.frame();
    }
    sand.wait();
    assert!(sand.read().iter().all(|g| g.at.is_finite() && g.vel.is_finite() && g.spin.is_finite()));
}
