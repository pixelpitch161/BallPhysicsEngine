//! The follow map (Water mode part 9c, `docs/superpowers/plans/water-mode/part9-big-courses.md`): each
//! frame the card adds up the liquid in blocks of 64 pixels, and the host hands each frame's map out
//! once, in order.

use std::sync::Arc;

use bpe_water::drops::LEAST_WALL;
use bpe_water::follow::{FollowMap, Summary};
use bpe_water::{Feel, Layout, Numbers, STOPS, Solid, SolidField, Water, WaterGpu};
use bpe_water::{fill_stacked, probe, scenes};
use glam::Vec2;

fn card() -> Option<Arc<WaterGpu>> {
    let (device, queue) = bpe_gfx::test_device().ok()?;
    Some(WaterGpu::new(&device, &queue))
}

/// A tall box with a lump high up, played `frames` frames, its maps as they came.
fn falling(gpu: &Arc<WaterGpu>, frames: u32) -> (Water, Vec<FollowMap>) {
    let cell = 6.0;
    let half = Vec2::new(200.0, 600.0);
    let layout = Layout::cover(-half, half, cell);
    let field = SolidField::build_least(layout, &[Solid::rect(-half, half, false, 3.0)], LEAST_WALL * cell);
    let numbers = Numbers::for_cell(cell);
    let mut water = Water::new(gpu.clone(), &field, scenes::GRAVITY, numbers, &[Feel::default()]);
    water.add(&fill_stacked(&layout, &field, Vec2::new(-60.0, -560.0), Vec2::new(60.0, -460.0), STOPS, 0.3));
    let mut maps = Vec::new();
    for _ in 0..frames {
        water.frame();
        maps.extend(water.follow_maps());
    }
    maps.extend(water.finish_reports());
    (water, maps)
}

/// Every frame's map comes once and in order; it holds every liquid drop; a falling lump's blocks go
/// down frame by frame; the same water gives the same maps.
#[test]
fn the_follow_map_holds_the_liquid_where_it_is() {
    let Some(gpu) = card() else { return };
    let (water, maps) = falling(&gpu, 40);
    let frames: Vec<u32> = maps.iter().map(|m| m.frame).collect();
    assert_eq!(frames, (0..40).collect::<Vec<_>>(), "each frame's map once, in order");
    let last = maps.last().unwrap();
    let drops: u32 = last.blocks.iter().map(|b| b.drops).sum();
    assert_eq!(drops as usize, probe::liquid(&water.read()).len(), "every liquid drop is in a block");
    let grid = water.follow_grid();
    let low = |m: &FollowMap| {
        let (mut y, mut n) = (0.0, 0.0);
        for b in &m.blocks {
            y += b.middle(&grid).y * b.drops as f32;
            n += b.drops as f32;
        }
        y / n
    };
    assert!(low(&maps[39]) > low(&maps[10]) + 50.0, "it falls: {} then {}", low(&maps[10]), low(&maps[39]));
    let mut summary = Summary::new(grid);
    for m in &maps {
        summary.push(m);
    }
    let all = summary.frames()[39].all.unwrap();
    assert!((all.centre.y - low(&maps[39])).abs() < 1.0);
    let (_, again) = falling(&gpu, 40);
    assert!(again == maps, "the same water, the same maps");
}

/// A copy hands out the maps of the frames it plays, as the body it was copied from does.
#[test]
fn a_copy_hands_out_its_own_frames() {
    let Some(gpu) = card() else { return };
    let scene = scenes::pool_pour(6.0);
    let mut run = scene.start(&gpu, Numbers::for_cell(6.0));
    let mut maps = Vec::new();
    for _ in 0..20 {
        run.frame();
        maps.extend(run.water.follow_maps());
    }
    let mut copy = run.water.copy();
    for _ in 0..10 {
        run.frame();
        copy.frame();
    }
    let a: Vec<FollowMap> = run.water.finish_reports();
    let b: Vec<FollowMap> = copy.finish_reports().into_iter().filter(|m| m.frame >= 20).collect();
    assert_eq!(a.last().map(|m| m.frame), Some(29));
    let a: Vec<FollowMap> = a.into_iter().filter(|m| m.frame >= 20).collect();
    assert!(a == b, "the copy's maps are the body's");
}
