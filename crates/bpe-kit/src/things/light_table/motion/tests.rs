use super::*;
use crate::things::light_table::{PIECE, RIG, new_light_scene};
use bpe_core::{Ease, Key, Registry, Track};

/// A Light scene with nothing on its table and a 10 s video.
fn bare(reg: &Registry) -> Scene {
    let mut scene = crate::things::light_table::empty_light_scene(reg, "");
    scene.things.get_mut(&ThingId::ROOT).unwrap().params.set("duration", Value::Number(10.0));
    scene
}

fn add(scene: &mut Scene, reg: &Registry, kind: &str, at: Vec2) -> ThingId {
    let id = crate::add_thing(scene, reg, kind, ThingId::ROOT).unwrap();
    scene.things.get_mut(&id).unwrap().transform.position = at;
    id
}

/// Adds a move of `kind` to `id` with `values` set, returning its layer.
fn add_move(scene: &mut Scene, reg: &Registry, id: ThingId, kind: &str, values: &[(&str, Value)]) -> LayerId {
    let layer = scene.add_layer(reg, id, SlotId::Moves, kind).unwrap();
    let card = scene.things.get_mut(&id).unwrap().slots.get_mut(&SlotId::Moves).unwrap();
    for (k, v) in values {
        card.params.set(&layered_key(layer, k), v.clone());
    }
    layer
}

fn posed(scene: &Scene, reg: &Registry, t: f32) -> Posed {
    let resolved = bpe_core::resolve(scene, reg);
    Poser::new(scene, &resolved).at(t)
}

fn near(a: Vec2, b: Vec2) -> bool {
    a.distance(b) < 0.05
}

#[test]
fn a_spin_turns_by_its_turns_a_minute() {
    let reg = crate::registry();
    let mut scene = bare(&reg);
    let prism = add(&mut scene, &reg, PIECE, Vec2::new(100.0, 50.0));
    add_move(&mut scene, &reg, prism, moves::SPIN, &[("rate", Value::Number(15.0))]);
    // 15 turns a minute: a quarter turn a second, clockwise; the place stays.
    let p = posed(&scene, &reg, 1.0).poses[&prism];
    assert!((p.turn - std::f32::consts::FRAC_PI_2).abs() < 1e-4, "{}", p.turn);
    assert!(near(p.pos, Vec2::new(100.0, 50.0)));
    let layer = scene.things[&prism].slots[&SlotId::Moves].layers[0].id;
    let card = scene.things.get_mut(&prism).unwrap().slots.get_mut(&SlotId::Moves).unwrap();
    card.params.set(&layered_key(layer, "direction"), Value::Choice("anticlockwise".into()));
    let p = posed(&scene, &reg, 1.0).poses[&prism];
    assert!((p.turn + std::f32::consts::FRAC_PI_2).abs() < 1e-4, "anticlockwise: {}", p.turn);
}

#[test]
fn a_keyed_spin_turns_by_the_area_under_its_speed() {
    let reg = crate::registry();
    let mut scene = bare(&reg);
    let prism = add(&mut scene, &reg, PIECE, Vec2::ZERO);
    let layer = add_move(&mut scene, &reg, prism, moves::SPIN, &[]);
    // 10 turns a minute at 0 s, 20 at 2 s, straight between: 15 on average, so half a turn in 2 s.
    let key = |time: f64, v: f64| Key { time, value: Value::Number(v), ease: Ease::Linear };
    let a = Address::on(prism, SlotId::Moves, &layered_key(layer, "rate"));
    scene.tracks.insert(a, Track { keys: vec![key(0.0, 10.0), key(2.0, 20.0)], range: None });
    let p = posed(&scene, &reg, 2.0).poses[&prism];
    assert!((p.turn - std::f32::consts::PI).abs() < 1e-3, "half a turn: {}", p.turn);
    // After the last key it keeps 20 turns a minute: a third of a turn a second more.
    let p = posed(&scene, &reg, 3.0).poses[&prism];
    assert!((p.turn - std::f32::consts::PI * (1.0 + 2.0 / 3.0)).abs() < 1e-3, "{}", p.turn);
}

#[test]
fn a_spin_that_speeds_up_and_slows_down_starts_and_ends_at_rest() {
    let reg = crate::registry();
    let mut scene = bare(&reg);
    let prism = add(&mut scene, &reg, PIECE, Vec2::ZERO);
    let values = [("rate", Value::Number(60.0)), ("speed_up", Value::Number(2.0)), ("slow_down", Value::Number(2.0))];
    add_move(&mut scene, &reg, prism, moves::SPIN, &values);
    let turn = |t: f32| posed(&scene, &reg, t).poses[&prism].turn;
    let tiny = 1e-3;
    assert!((turn(tiny) - turn(0.0)).abs() < 1e-4, "at rest at the start");
    assert!((turn(10.0) - turn(10.0 - tiny)).abs() < 1e-4, "at rest at the end");
    // A smooth ramp loses half its length at each end: 10 - 1 - 1 = 8 s at a turn a second.
    let turns = turn(10.0) / std::f32::consts::TAU;
    assert!((turns - 8.0).abs() < 1e-3, "{turns}");
}

#[test]
fn an_orbit_goes_round_its_centre_or_a_thing() {
    let reg = crate::registry();
    let mut scene = bare(&reg);
    let moon = add(&mut scene, &reg, PIECE, Vec2::ZERO);
    let values = [
        ("centre", Value::Vec2([100.0, 0.0])),
        ("radius", Value::Number(50.0)),
        ("rate", Value::Number(15.0)),
        ("facing", Value::Bool(true)),
    ];
    let layer = add_move(&mut scene, &reg, moon, moves::ORBIT, &values);
    // At 0 s on the right of the centre; a quarter lap on (1 s), below it on the screen (clockwise, y down).
    assert!(near(posed(&scene, &reg, 0.0).poses[&moon].pos, Vec2::new(150.0, 0.0)));
    let p = posed(&scene, &reg, 1.0).poses[&moon];
    assert!(near(p.pos, Vec2::new(100.0, 50.0)), "{}", p.pos);
    assert!((p.turn - std::f32::consts::FRAC_PI_2).abs() < 1e-4, "it keeps facing the centre");
    // Round a thing: the thing's place is the centre, wherever it goes.
    let sun = add(&mut scene, &reg, PIECE, Vec2::new(-300.0, 200.0));
    let card = scene.things.get_mut(&moon).unwrap().slots.get_mut(&SlotId::Moves).unwrap();
    card.params.set(&layered_key(layer, "to"), Value::Target(Target::Thing(sun)));
    assert!(near(posed(&scene, &reg, 0.0).poses[&moon].pos, Vec2::new(-250.0, 200.0)));
}

#[test]
fn a_pendulum_swings_with_its_real_period() {
    let small = SwingMove { pivot: Vec2::ZERO, length: 0.25 * PX_PER_M, angle: 1.0, damping: 0.0 };
    // A quarter-metre pendulum swings once (there and back) in about a second.
    let expected = std::f64::consts::TAU * (0.25f64 / GRAVITY).sqrt();
    assert!((swing_period(&small) - expected).abs() < 1e-4 * expected);
    // A wide swing takes longer: 90° is about 18 % slower.
    let wide = SwingMove { angle: 90.0, ..small.clone() };
    let ratio = swing_period(&wide) / swing_period(&small);
    assert!((ratio - 1.1803).abs() < 1e-3, "{ratio}");
    // It starts at its angle and is back after one period; it dies down when told to.
    assert!((swing_angle(&wide, 0.0) - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    let period = swing_period(&wide) as f32;
    assert!((swing_angle(&wide, period) - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
    let dying = SwingMove { damping: 1.0, ..wide };
    assert!(swing_angle(&dying, period).abs() < swing_angle(&wide, period).abs() * 0.5);
}

#[test]
fn a_swinging_thing_hangs_from_its_pivot() {
    let reg = crate::registry();
    let mut scene = bare(&reg);
    let bob = add(&mut scene, &reg, PIECE, Vec2::ZERO);
    let values =
        [("pivot", Value::Vec2([0.0, -300.0])), ("length", Value::Number(200.0)), ("angle", Value::Number(0.0))];
    add_move(&mut scene, &reg, bob, moves::SWING, &values);
    // Still (no starting angle): straight down from the pivot.
    assert!(near(posed(&scene, &reg, 0.7).poses[&bob].pos, Vec2::new(0.0, -100.0)));
}

#[test]
fn a_slide_goes_round_or_there_and_back() {
    let line = SlideMove { path: vec![[0.0, 0.0], [100.0, 0.0]], ..Default::default() };
    assert_eq!(line.ends, Ends::ThereAndBack);
    let at = |m: &SlideMove, d: f32| slide_at(m, d).unwrap();
    assert!(near(at(&line, 30.0).0, Vec2::new(30.0, 0.0)));
    let (p, way) = at(&line, 130.0);
    assert!(near(p, Vec2::new(70.0, 0.0)) && way.x < 0.0, "coming back");
    assert_eq!(slide_trip(&line), 200.0);
    // Round a square: the last side comes back to the first point.
    let square =
        SlideMove { path: vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]], ends: Ends::Loop, ..line };
    assert_eq!(slide_trip(&square), 400.0);
    assert!(near(at(&square, 350.0).0, Vec2::new(0.0, 50.0)));
    assert!(near(at(&square, 400.0).0, Vec2::ZERO));
    // Curved, it still passes through its points.
    let curved = SlideMove { curved: true, ..square };
    let drawn = slide_line(&curved);
    assert!(drawn.iter().any(|p| near(*p, Vec2::new(100.0, 100.0))));
    assert!(slide_trip(&curved) > 300.0);
}

#[test]
fn a_rider_keeps_its_place_on_a_spinning_rig() {
    let reg = crate::registry();
    let mut scene = bare(&reg);
    let hub = add(&mut scene, &reg, RIG, Vec2::new(200.0, 0.0));
    add_move(&mut scene, &reg, hub, moves::SPIN, &[("rate", Value::Number(15.0))]);
    let prism = add(&mut scene, &reg, PIECE, Vec2::new(300.0, 0.0));
    add_move(&mut scene, &reg, prism, moves::RIDE, &[("to", Value::Target(Target::Thing(hub)))]);
    // A quarter turn on, it is below the hub (clockwise on the screen), turned a quarter with it.
    let p = posed(&scene, &reg, 1.0).poses[&prism];
    assert!(near(p.pos, Vec2::new(200.0, 100.0)), "{}", p.pos);
    assert!((p.turn - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
    // A chain: a moon riding on the prism rides the hub's spin too.
    let moon = add(&mut scene, &reg, PIECE, Vec2::new(350.0, 0.0));
    add_move(&mut scene, &reg, moon, moves::RIDE, &[("to", Value::Target(Target::Thing(prism)))]);
    assert!(near(posed(&scene, &reg, 1.0).poses[&moon].pos, Vec2::new(200.0, 150.0)));
}

#[test]
fn a_gear_turns_at_its_ratio_and_an_aim_points() {
    let reg = crate::registry();
    let mut scene = bare(&reg);
    let wheel = add(&mut scene, &reg, PIECE, Vec2::ZERO);
    add_move(&mut scene, &reg, wheel, moves::SPIN, &[("rate", Value::Number(15.0))]);
    let gear = add(&mut scene, &reg, PIECE, Vec2::new(300.0, 0.0));
    let values =
        [("to", Value::Target(Target::Thing(wheel))), ("turns", Value::Number(3.0)), ("per", Value::Number(2.0))];
    add_move(&mut scene, &reg, gear, moves::GEAR, &values);
    // 3 to 2, the other way: a quarter turn of the wheel is three eighths back.
    let p = posed(&scene, &reg, 1.0).poses[&gear];
    assert!((p.turn + 0.375 * std::f32::consts::TAU).abs() < 1e-4, "{}", p.turn);
    // A laser at the left aims at a piece below it: straight down the screen.
    let laser = add(&mut scene, &reg, crate::things::light_table::SOURCE, Vec2::new(-400.0, -100.0));
    let target = add(&mut scene, &reg, PIECE, Vec2::new(-400.0, 300.0));
    add_move(&mut scene, &reg, laser, moves::AIM, &[("to", Value::Target(Target::Thing(target)))]);
    let p = posed(&scene, &reg, 0.0).poses[&laser];
    assert!((p.turn - std::f32::consts::FRAC_PI_2).abs() < 1e-4, "{}", p.turn);
}

#[test]
fn a_ride_that_comes_back_on_itself_is_refused_with_a_note() {
    let reg = crate::registry();
    let mut scene = bare(&reg);
    let a = add(&mut scene, &reg, PIECE, Vec2::ZERO);
    let b = add(&mut scene, &reg, PIECE, Vec2::new(100.0, 0.0));
    add_move(&mut scene, &reg, a, moves::RIDE, &[("to", Value::Target(Target::Thing(b)))]);
    add_move(&mut scene, &reg, b, moves::RIDE, &[("to", Value::Target(Target::Thing(a)))]);
    let p = posed(&scene, &reg, 1.0);
    assert!(p.notes.iter().any(|(_, n)| *n == FOLLOWS_IN_A_LOOP), "{:?}", p.notes);
    assert!(near(p.poses[&a].pos, Vec2::ZERO) && near(p.poses[&b].pos, Vec2::new(100.0, 0.0)));
}

#[test]
fn the_pose_card_is_keyed_and_wobble_breathe_and_ripple_work() {
    let reg = crate::registry();
    let mut scene = new_light_scene(&reg, "");
    let prism = scene.order.iter().copied().find(|id| scene.things[id].name == "Prism").unwrap();
    let key = |time: f64, v: Value| Key { time, value: v, ease: Ease::Linear };
    let shift = Address::on(prism, SlotId::Moves, "shift");
    scene.tracks.insert(
        shift,
        Track { keys: vec![key(0.0, Value::Vec2([0.0, 0.0])), key(1.0, Value::Vec2([100.0, 0.0]))], range: None },
    );
    assert!(near(posed(&scene, &reg, 0.5).poses[&prism].pos, Vec2::new(50.0, 0.0)));
    let wobble = add_move(&mut scene, &reg, prism, moves::WOBBLE, &[]);
    let moved = posed(&scene, &reg, 1.3).poses[&prism];
    assert!(moved.pos.distance(Vec2::new(100.0, 0.0)) > 0.1, "it wanders");
    assert!(moved.pos.distance(Vec2::new(100.0, 0.0)) < 30.0, "not far");
    // Wobble repeats every two wobbles (4 s at half a wobble a second).
    let later = posed(&scene, &reg, 5.3).poses[&prism];
    assert!(near(moved.pos, later.pos), "{} {}", moved.pos, later.pos);
    scene.remove_layer(&reg, prism, SlotId::Moves, wobble).unwrap();
    add_move(&mut scene, &reg, prism, moves::BREATHE, &[("far", Value::Number(50.0)), ("rate", Value::Number(1.0))]);
    let p = posed(&scene, &reg, 0.25);
    assert!((p.poses[&prism].size - 1.5).abs() < 1e-4, "a quarter breath in: {}", p.poses[&prism].size);
    add_move(&mut scene, &reg, prism, moves::RIPPLE, &[]);
    assert!(matches!(posed(&scene, &reg, 0.0).deforms[&prism][..], [Deform::Ripple { .. }]));
}
