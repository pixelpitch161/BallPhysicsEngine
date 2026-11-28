//! Driven parts (Water mode part 5b, `docs/superpowers/plans/water-mode/part5-moving-parts.md`): the
//! card sums the water's push on them, and the water, gravity and their joints move them.

use std::sync::Arc;

use bpe_water::drops::LEAST_WALL;
use bpe_water::{
    DrivenSettings, Feel, Joint, Layout, Mover, MoverShape, Movers, Numbers, Pose, STOPS, Solid, SolidField, Water,
    WaterGpu,
};
use bpe_water::{fill_stacked, scenes};
use glam::Vec2;

fn card() -> Option<Arc<WaterGpu>> {
    let (device, queue) = bpe_gfx::test_device().ok()?;
    Some(WaterGpu::new(&device, &queue))
}

const CELL: f32 = 8.0;

/// A closed box of rock 600 x 400 (its wall 3 px, taken as a cell and a half), open inside.
fn course() -> SolidField {
    let half = Vec2::new(300.0, 200.0);
    let layout = Layout::cover(-half - Vec2::splat(40.0), half + Vec2::splat(40.0), CELL);
    SolidField::build_least(layout, &[Solid::rect(-half, half, false, 3.0)], LEAST_WALL * CELL)
}

/// The box's floor's and walls' faces (the rock is 12 px thick to the physics).
const FLOOR: f32 = 194.0;
const SIDE: f32 = 294.0;

/// `parts` (each its solids in its own frame and its place) as moving parts of `still`.
fn movers_of(still: &SolidField, parts: &[(Vec<Solid>, Vec2)]) -> Movers {
    let l = still.layout;
    let movers = parts
        .iter()
        .enumerate()
        .map(|(k, (solids, place))| {
            let shape = MoverShape::of(solids, l.cell, LEAST_WALL * l.cell, l.origin - *place).expect("a shape");
            Mover {
                shape: Arc::new(shape),
                wetting: 0.5,
                owner: k as u16 + 3,
                start: Pose::new(*place, 0.0, 1.0),
                thinnest: LEAST_WALL * l.cell,
            }
        })
        .collect();
    Movers { still: Arc::new(still.clone()), movers }
}

fn block(w: f32, h: f32) -> Vec<Solid> {
    vec![Solid::rect(Vec2::new(-w, -h) * 0.5, Vec2::new(w, h) * 0.5, true, 0.0)]
}

/// A body on `movers`' still field with its parts where they start, driven as `driven` says, and
/// water over `lo` to `hi` (where no part is).
fn body(gpu: &Arc<WaterGpu>, movers: &Movers, driven: &[(usize, DrivenSettings)], lo: Vec2, hi: Vec2) -> Water {
    let numbers = Numbers::for_cell(CELL);
    let feels = [Feel { surface_pull: 0.2, ..Feel::default() }];
    let mut water = Water::new(gpu.clone(), &movers.still, scenes::GRAVITY, numbers, &feels);
    let starts: Vec<Pose> = movers.movers.iter().map(|m| m.start).collect();
    water.set_movers(movers.clone(), &starts);
    water.set_driven(driven);
    let field = movers.field_at(&starts);
    water.add(&fill_stacked(&water.layout(), &field, lo, hi, STOPS, numbers.wall_off));
    water
}

/// Held: a Slide that can't travel.
fn held() -> DrivenSettings {
    DrivenSettings { joint: Joint::Slide, stops: Some((0.0, 0.0)), ..DrivenSettings::default() }
}

fn play(water: &mut Water, frames: u32) {
    for _ in 0..frames {
        water.frame();
    }
}

/// The water's push on a block held under it is its buoyancy, the weight of the water it puts
/// aside, upward, within a quarter; and none across.
#[test]
fn the_water_holds_a_block_under_it_up_by_its_weight() {
    let Some(gpu) = card() else { return };
    let still = course();
    let movers = movers_of(&still, &[(block(80.0, 40.0), Vec2::new(0.0, 120.0))]);
    let mut water = body(&gpu, &movers, &[(0, held())], Vec2::new(-SIDE, FLOOR - 160.0), Vec2::new(SIDE, FLOOR));
    let want = scenes::GRAVITY.y * 80.0 * 40.0;
    let mut mean = Vec2::ZERO;
    for k in 0..12 {
        play(&mut water, 10);
        let push = water.pushes()[0];
        eprintln!("{k}: push {} turn {} touches {}", push.force / want, push.turn / (want * 40.0), push.touches);
        if k >= 6 {
            mean += push.force / 6.0;
        }
    }
    assert!((-mean.y - want).abs() < 0.25 * want, "the push is {} of its buoyancy", -mean.y / want);
    assert!(mean.x.abs() < 0.1 * want, "it is pushed across by {} of its buoyancy", mean.x / want);
    assert_eq!(water.poses()[0], movers.movers[0].start, "a held part stays where it is");
}

/// The water's surface away from the middle: the mean over columns 150 to 250 px either side of the
/// highest drop in each.
fn surface(water: &Water) -> f32 {
    let l = water.layout();
    let mut top = std::collections::BTreeMap::<i32, f32>::new();
    for d in water.read().iter().filter(|d| !d.is_air()) {
        let p = l.to_world(Vec2::from(d.x));
        if p.x.abs() > 150.0 && p.x.abs() < 250.0 {
            let c = (p.x / CELL).floor() as i32;
            let y = top.entry(c).or_insert(f32::MAX);
            *y = y.min(p.y);
        }
    }
    top.values().sum::<f32>() / top.len().max(1) as f32
}

/// A block of Weight 0.5 dropped on a pool floats about half under (within a fifth of its
/// height) and comes to rest there, level.
#[test]
fn a_float_floats() {
    let Some(gpu) = card() else { return };
    let still = course();
    let movers = movers_of(&still, &[(block(60.0, 30.0), Vec2::new(0.0, FLOOR - 140.0 - 20.0))]);
    let float = DrivenSettings { weight: 0.5, ..DrivenSettings::default() };
    let mut water = body(&gpu, &movers, &[(0, float)], Vec2::new(-SIDE, FLOOR - 140.0), Vec2::new(SIDE, FLOOR));
    play(&mut water, 300);
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for k in 0..6 {
        play(&mut water, 10);
        let p = water.poses()[0];
        eprintln!("{k}: at {} turn {} surface {}", p.at, p.turn, surface(&water));
        lo = lo.min(p.at.y);
        hi = hi.max(p.at.y);
    }
    let p = water.poses()[0];
    // (The water's surface lies half a spacing over its top drops: they fill the half spacing round
    // them.)
    let under = p.at.y + 15.0 - (surface(&water) - 0.25 * CELL);
    assert!((under - 15.0).abs() < 0.2 * 30.0, "{under} px of its 30 under the water");
    assert!(hi - lo < 2.0, "it still bobs by {} px", hi - lo);
    assert!(p.turn.abs() < 0.1, "it lies at {}", p.turn);
}

/// A block of Weight 3 sinks to the pool's floor and rests there.
#[test]
fn a_heavy_block_sinks() {
    let Some(gpu) = card() else { return };
    let still = course();
    let movers = movers_of(&still, &[(block(40.0, 40.0), Vec2::new(0.0, FLOOR - 120.0))]);
    let heavy = DrivenSettings { weight: 3.0, ..DrivenSettings::default() };
    let mut water = body(&gpu, &movers, &[(0, heavy)], Vec2::new(-SIDE, FLOOR - 160.0), Vec2::new(SIDE, FLOOR));
    play(&mut water, 180);
    let p = water.poses()[0];
    assert!((p.at.y + 20.0 - FLOOR).abs() < 3.0, "its bottom is at {} (the floor {FLOOR})", p.at.y + 20.0);
}

/// A paddle wheel pinned at its middle, a stream poured on its right side, turns clockwise.
#[test]
fn a_wheel_turns_in_a_stream() {
    let Some(gpu) = card() else { return };
    let still = course();
    let wheel = vec![
        Solid::rect(Vec2::new(-70.0, -6.0), Vec2::new(70.0, 6.0), true, 0.0),
        Solid::rect(Vec2::new(-6.0, -70.0), Vec2::new(6.0, 70.0), true, 0.0),
    ];
    let movers = movers_of(&still, &[(wheel, Vec2::new(0.0, 0.0))]);
    let pin = DrivenSettings { joint: Joint::Pin(Vec2::ZERO), weight: 0.8, ..DrivenSettings::default() };
    let mut water = body(&gpu, &movers, &[(0, pin)], Vec2::new(-SIDE, FLOOR - 40.0), Vec2::new(SIDE, FLOOR));
    water.set_pours(&[bpe_water::Pour {
        place: Vec2::new(45.0, -180.0),
        width: 40.0,
        speed: 600.0,
        ..bpe_water::Pour::default()
    }]);
    play(&mut water, 150);
    let p = water.poses()[0];
    eprintln!("turned {} at {}", p.turn, p.at);
    assert!(p.turn > 1.0, "it turned {} radians", p.turn);
    assert!(p.at.length() < 1e-3, "the pin stays: {}", p.at);
}

/// A gate on a slide across a channel, the pool behind it, is pushed along its slide by the water
/// to its stop, and keeps to its line.
#[test]
fn a_gate_on_a_slide_is_pushed_open() {
    let Some(gpu) = card() else { return };
    let still = course();
    // (Turned a quarter turn back: its own down is the world's right, its own across the world's up.)
    let shape = block(300.0, 20.0);
    let mut movers = movers_of(&still, &[(shape.clone(), Vec2::new(-100.0, FLOOR - 150.0))]);
    let start = Pose::new(Vec2::new(-100.0, FLOOR - 150.0), -std::f32::consts::FRAC_PI_2, 1.0);
    let l = still.layout;
    let turned = MoverShape::of(&shape, l.cell, LEAST_WALL * l.cell, l.origin - start.at).expect("a shape");
    movers.movers[0].shape = Arc::new(turned);
    movers.movers[0].start = start;
    let slide = DrivenSettings { joint: Joint::Slide, stops: Some((0.0, 120.0)), ..DrivenSettings::default() };
    let mut water = body(&gpu, &movers, &[(0, slide)], Vec2::new(-SIDE, FLOOR - 200.0), Vec2::new(-112.0, FLOOR));
    play(&mut water, 120);
    let p = water.poses()[0];
    assert!(p.at.x - start.at.x > 100.0, "it moved {} px along its slide", p.at.x - start.at.x);
    assert!((p.at.y - start.at.y).abs() < 1e-3 && p.turn == start.turn, "off its line: {} {}", p.at, p.turn);
}

/// A flap hung from a pin at its top, holding back a pool, is pushed open by the water.
#[test]
fn a_pinned_flap_is_pushed_open() {
    let Some(gpu) = card() else { return };
    let still = course();
    // (A plate from its pin down, 16 px thick, its foot just off the floor.)
    let flap = vec![Solid::rect(Vec2::new(-8.0, 0.0), Vec2::new(8.0, 196.0), true, 0.0)];
    let movers = movers_of(&still, &[(flap, Vec2::new(-100.0, FLOOR - 200.0))]);
    let pin = DrivenSettings {
        joint: Joint::Pin(Vec2::ZERO),
        weight: 1.0,
        stops: Some((-1.2, 0.1)),
        ..DrivenSettings::default()
    };
    let mut water = body(&gpu, &movers, &[(0, pin)], Vec2::new(-SIDE, FLOOR - 160.0), Vec2::new(-112.0, FLOOR));
    // (Its foot swings right, a turn back, anticlockwise on the screen, as far as the water pushes it
    // before the pool runs out under it.)
    let mut widest = 0.0f32;
    for _ in 0..30 {
        play(&mut water, 3);
        widest = widest.min(water.poses()[0].turn);
        eprintln!("flap at {}", water.poses()[0].turn);
    }
    assert!(widest < -0.4, "it opened {widest} radians");
    let right = water.read().iter().filter(|d| water.layout().to_world(Vec2::from(d.x)).x > -90.0).count();
    assert!(right > 200, "only {right} drops went through");
}

#[test]
#[ignore = "a probe"]
fn probe_a_held_block_at_the_surface() {
    let Some(gpu) = card() else { return };
    let still = course();
    for y in [54.0f32, 46.0, 39.0] {
        let movers = movers_of(&still, &[(block(60.0, 30.0), Vec2::new(0.0, y))]);
        let mut water = body(&gpu, &movers, &[(0, held())], Vec2::new(-SIDE, FLOOR - 140.0), Vec2::new(SIDE, FLOOR));
        let mut mean = Vec2::ZERO;
        for k in 0..12 {
            play(&mut water, 10);
            if k >= 6 {
                mean += water.pushes()[0].force / 6.0;
            }
        }
        let s = surface(&water);
        let under = y + 15.0 - s;
        let want = scenes::GRAVITY.y * 60.0 * under;
        eprintln!(
            "held at {y}: surface {s}, under {under}, push {} of rho g w under, as depth {}",
            -mean.y / want,
            -mean.y / (scenes::GRAVITY.y * 60.0)
        );
    }
}

/// A pool with a float, a wheel under a stream and a heavy block plays the same twice, from a copy
/// at a frame boundary, and from a restart point: the parts to the bit, and the water.
#[test]
fn driven_parts_repeat() {
    let Some(gpu) = card() else { return };
    let still = course();
    let wheel = vec![
        Solid::rect(Vec2::new(-50.0, -5.0), Vec2::new(50.0, 5.0), true, 0.0),
        Solid::rect(Vec2::new(-5.0, -50.0), Vec2::new(5.0, 50.0), true, 0.0),
    ];
    let movers = movers_of(
        &still,
        &[
            (block(50.0, 24.0), Vec2::new(-150.0, 60.0)),
            (wheel, Vec2::new(120.0, 40.0)),
            (block(30.0, 30.0), Vec2::new(-40.0, 120.0)),
        ],
    );
    let driven = [
        (0, DrivenSettings { weight: 0.5, ..DrivenSettings::default() }),
        (1, DrivenSettings { joint: Joint::Pin(Vec2::ZERO), weight: 0.8, ..DrivenSettings::default() }),
        (2, DrivenSettings { weight: 2.5, ..DrivenSettings::default() }),
    ];
    let make = || {
        let mut water = body(&gpu, &movers, &driven, Vec2::new(-SIDE, FLOOR - 120.0), Vec2::new(SIDE, FLOOR));
        water.set_pours(&[bpe_water::Pour {
            place: Vec2::new(160.0, -180.0),
            width: 30.0,
            speed: 500.0,
            until: 1.0,
            ..bpe_water::Pour::default()
        }]);
        water
    };
    let sig = |water: &Water| {
        let mut d: Vec<[u32; 2]> = water.read().iter().map(|d| [d.x[0].to_bits(), d.x[1].to_bits()]).collect();
        d.sort_unstable();
        (water.poses().to_vec(), water.driven_states(), d)
    };
    let mut a = make();
    play(&mut a, 40);
    let copy_at = a.copy();
    let state = a.state();
    play(&mut a, 40);
    let mut b = make();
    play(&mut b, 80);
    assert_eq!(sig(&a), sig(&b), "twice from the start");
    let mut c = copy_at;
    play(&mut c, 40);
    assert_eq!(sig(&a), sig(&c), "from a copy");
    let numbers = Numbers::for_cell(CELL);
    let feels = [Feel { surface_pull: 0.2, ..Feel::default() }];
    let mut d = Water::from_state(gpu.clone(), &still, scenes::GRAVITY, numbers, &feels, &state).expect("a state");
    d.resume_movers(movers.clone(), &state);
    d.set_driven(&driven);
    d.set_pours(&[bpe_water::Pour {
        place: Vec2::new(160.0, -180.0),
        width: 30.0,
        speed: 500.0,
        until: 1.0,
        ..bpe_water::Pour::default()
    }]);
    let round = bpe_water::WaterState::from_bytes(&state.to_bytes()).expect("its bytes");
    assert_eq!(round, state, "a state's bytes read back as it");
    play(&mut d, 40);
    assert_eq!(sig(&a), sig(&d), "from a restart point");
    assert!(a.poses()[1].turn.abs() > 0.5, "the wheel turned {}", a.poses()[1].turn);
}
