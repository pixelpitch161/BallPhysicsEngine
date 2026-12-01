//! Deep water and trapped air in tiles (Water mode part 9a,
//! `docs/superpowers/plans/water-mode/part9-big-courses.md`): the deep part's cells are kept only
//! round the drops, the water is the same to the bit as with every tile live, and a tall course keeps
//! only its water's tiles.

use std::sync::Arc;

use bpe_water::drops::LEAST_WALL;
use bpe_water::{
    Drop, Feel, Layout, Mover, MoverShape, Movers, Numbers, Pose, STOPS, Solid, SolidField, Water, WaterGpu,
};
use bpe_water::{fill_stacked, probe, scenes};
use glam::Vec2;

fn card() -> Option<Arc<WaterGpu>> {
    let (device, queue) = bpe_gfx::test_device().ok()?;
    Some(WaterGpu::new(&device, &queue))
}

/// Each drop as bits.
fn bits(drops: &[Drop]) -> Vec<[u32; 8]> {
    drops
        .iter()
        .map(|d| {
            [d.x[0].to_bits(), d.x[1].to_bits(), d.v[0].to_bits(), d.v[1].to_bits(), d.kind, d.serial, d.colour, d.mix]
        })
        .collect()
}

/// `scene` played for `frames` frames with `numbers`.
fn played(gpu: &Arc<WaterGpu>, scene: &scenes::Scene, numbers: Numbers, frames: u32) -> Water {
    let mut run = scene.start(gpu, numbers);
    for _ in 0..frames {
        run.frame();
    }
    run.water
}

/// A plate swept through a pool, as the moving parts' tests have it: 8 px cells.
fn paddle(gpu: &Arc<WaterGpu>, numbers: Numbers, frames: u32) -> Water {
    let cell = 8.0;
    let half = Vec2::new(300.0, 200.0);
    let layout = Layout::cover(-half - Vec2::splat(40.0), half + Vec2::splat(40.0), cell);
    let still = SolidField::build_least(layout, &[Solid::rect(-half, half, false, 3.0)], LEAST_WALL * cell);
    let place = Vec2::new(-200.0, 110.0);
    let solids = [Solid::rect(Vec2::new(-10.0, -70.0), Vec2::new(10.0, 70.0), true, 0.0)];
    let shape = MoverShape::of(&solids, cell, LEAST_WALL * cell, layout.origin - place).expect("a shape");
    let start = Pose::new(place, 0.0, 1.0);
    let movers = Movers {
        still: Arc::new(still),
        movers: vec![Mover { shape: Arc::new(shape), wetting: 0.5, owner: 3, start, thinnest: LEAST_WALL * cell }],
    };
    let feels = [Feel { surface_pull: 0.2, ..Feel::default() }];
    let mut water = Water::new(gpu.clone(), &movers.still, scenes::GRAVITY, numbers, &feels);
    water.set_movers(movers.clone(), &[start]);
    let field = movers.field_at(&[start]);
    let (lo, hi) = (Vec2::new(-294.0, 94.0), Vec2::new(294.0, 194.0));
    water.add(&fill_stacked(&layout, &field, lo, hi, STOPS, numbers.wall_off));
    for _ in 0..frames {
        let t = f64::from(water.frames() + 1) / 60.0;
        let u = (t / 1.5).clamp(0.0, 1.0) as f32;
        let x = -200.0 + 350.0 * u * u * (3.0 - 2.0 * u);
        water.move_to(&[Pose::new(Vec2::new(x, 110.0), 0.0, 1.0)]);
        water.frame();
    }
    water
}

/// A heavy liquid over a light one in an open box (the deep part shares its push by mass).
fn weights(gpu: &Arc<WaterGpu>, numbers: Numbers, frames: u32) -> Water {
    let cell = 6.0;
    let layout = Layout::cover(Vec2::new(-150.0, -200.0), Vec2::new(150.0, 200.0), cell);
    let field = SolidField::build_least(layout, &[], LEAST_WALL * cell);
    let feels = [Feel { weight: 1.0, ..Feel::default() }, Feel { weight: 3.0, ..Feel::default() }];
    let mut water = Water::new(gpu.clone(), &field, scenes::GRAVITY, numbers, &feels);
    let fill = |lo, hi, kind| fill_stacked(&layout, &field, lo, hi, kind, numbers.wall_off);
    water.add(&fill(Vec2::new(-140.0, 50.0), Vec2::new(140.0, 190.0), STOPS));
    water.add(&fill(Vec2::new(-140.0, -60.0), Vec2::new(140.0, 40.0), STOPS | 1));
    for _ in 0..frames {
        water.frame();
    }
    water
}

/// The tiles are where the deep part's cells are kept, never what they hold: a pool draining down
/// the trial's course, a pour plunging into a pool, a pocket of trapped air, a paddle through a pool
/// and a heavy liquid sinking through a light one play the same water to the bit with only the tiles
/// round the drops live as with every tile of the course live. (A course a screen big is all ring:
/// the tall course below has the empty stretches.)
#[test]
fn tiles_change_nothing() {
    let Some(gpu) = card() else { return };
    let all = |n: Numbers| Numbers { tiles_all: 1, ..n };
    let check = |name: &str, sparse: &Water, every: &Water| {
        let (a, b) = (sparse.read(), every.read());
        assert!(sparse.deep_frames() > 0, "{name}: the deep part ran");
        assert_eq!(a.len(), b.len(), "{name}: the same drops");
        assert!(bits(&a) == bits(&b), "{name}: the same water to the bit");
        let (live, of, _) = sparse.deep_tiles();
        let (every_live, _, _) = every.deep_tiles();
        eprintln!("{name}: {live} of {of} tiles live ({every_live} with every tile)");
        assert_eq!(every_live, of, "{name}: every tile live");
        live < of
    };
    // (How many scenes had tiles that weren't live: the cells read through the tiles' stand-ins.)
    let mut sparse_scenes = 0;
    for (scene, frames) in
        [(scenes::course(6.0), 90), (scenes::pool_pour(6.0), 60), (scenes::pool_with_hole(6.0, true), 45)]
    {
        let numbers = Numbers::for_cell(6.0);
        let sparse = played(&gpu, &scene, numbers, frames);
        let every = played(&gpu, &scene, all(numbers), frames);
        sparse_scenes += usize::from(check(scene.name, &sparse, &every));
        if scene.name == "pool with a hole" {
            // (The pocket starts as air, so the frames compared had trapped air; how much is left by the
            // end differs from card to card as it rises and bursts.)
            let start = scene.start(&gpu, numbers);
            assert!(probe::air(&start.water.read()).len() > 50, "the pocket starts as air");
            eprintln!("pool with a hole: {} air drops at the end", probe::air(&sparse.read()).len());
        }
    }
    let numbers = Numbers::for_cell(8.0);
    sparse_scenes += usize::from(check("paddle", &paddle(&gpu, numbers, 60), &paddle(&gpu, all(numbers), 60)));
    let numbers = Numbers::for_cell(6.0);
    sparse_scenes += usize::from(check("weights", &weights(&gpu, numbers, 60), &weights(&gpu, all(numbers), 60)));
    assert!(sparse_scenes >= 2, "some scenes had tiles that weren't live: {sparse_scenes}");
}

/// A course four screens tall with a pool at its foot keeps the tiles of the pool and the ring round
/// it, a small share of the course's; a pour from the top makes tiles down its stream as it falls,
/// and lets them go once it has passed.
#[test]
fn a_tall_course_keeps_only_its_waters_tiles() {
    let Some(gpu) = card() else { return };
    let cell = 12.0;
    let half = Vec2::new(540.0, 3840.0);
    let layout = Layout::cover(-half, half, cell);
    let field = SolidField::build_least(layout, &[Solid::rect(-half, half, false, 6.0)], LEAST_WALL * cell);
    let numbers = Numbers::for_cell(cell);
    let feels = [Feel::default()];
    let mut water = Water::new(gpu.clone(), &field, scenes::GRAVITY, numbers, &feels);
    let floor = half.y - 2.0 * cell;
    water.add(&fill_stacked(&layout, &field, Vec2::new(-520.0, floor - 300.0), Vec2::new(520.0, floor), STOPS, 0.3));
    for _ in 0..20 {
        water.frame();
    }
    let (live, of, _) = water.deep_tiles();
    eprintln!("the pool: {live} of {of} tiles");
    assert!(water.deep_frames() > 0, "the pool is deep");
    assert!(live * 4 < of, "only the pool's tiles: {live} of {of}");
    // A lump dropped from the top of the course falls through tiles of its own.
    let lump =
        fill_stacked(&layout, &field, Vec2::new(-60.0, -half.y + 40.0), Vec2::new(60.0, -half.y + 160.0), STOPS, 0.3);
    let count = water.add(&lump);
    let mut most = 0;
    for _ in 0..40 {
        water.frame();
        most = most.max(water.deep_tiles().0);
    }
    assert!(most > live, "the falling lump has tiles of its own: {most}");
    for _ in 0..140 {
        water.frame();
    }
    let drops = probe::liquid(&water.read()).len();
    assert!(drops >= count as usize, "every drop is kept: {drops}");
}

/// With room for fewer tiles than the water wants, the drops past them are the drops' own water,
/// as thin water is: nothing is lost and the pool still holds.
#[test]
fn a_pool_with_too_few_tiles_keeps_its_water() {
    let Some(gpu) = card() else { return };
    let scene = scenes::course(6.0);
    let few = Numbers { tiles_most: 6, ..Numbers::for_cell(6.0) };
    let mut run = scene.start(&gpu, few);
    let count = probe::liquid(&run.water.read()).len();
    for _ in 0..60 {
        run.frame();
        assert!(run.water.deep_tiles().0 <= 6);
    }
    assert_eq!(probe::liquid(&run.water.read()).len(), count, "every drop is kept");
}

/// A restart point keeps the tiles: a body made from the state the pour into a pool had at frame 40
/// plays on to frame 80 as the body did, though its tiles take other slots.
#[test]
fn a_restart_point_keeps_the_tiles() {
    let Some(gpu) = card() else { return };
    let scene = scenes::pool_pour(6.0);
    let numbers = Numbers::for_cell(6.0);
    let mut a = scene.start(&gpu, numbers);
    for _ in 0..40 {
        a.frame();
    }
    let state = a.water.state();
    assert!(!state.tiles.is_empty(), "the state has live tiles");
    let back = bpe_water::WaterState::from_bytes(&state.to_bytes()).expect("the state reads back");
    let mut b = Water::from_state(gpu.clone(), &a.field, scene.gravity, numbers, &scene.feels, &back).expect("a body");
    for _ in 0..40 {
        a.frame();
        b.frame();
    }
    assert!(bits(&a.water.read()) == bits(&b.read()), "the same water to the bit");
}
