use super::*;
use crate::things::light_table::{PIECE, SOURCE, new_light_scene};

fn prism_of(scene: &Scene) -> ThingId {
    scene.order.iter().copied().find(|id| scene.things[id].name == "Prism").unwrap()
}

fn shown(scene: &Scene, reg: &Registry, id: ThingId, t: f32) -> PosePx {
    shown_at(scene, &resolve(scene, reg), id, t).unwrap()
}

fn near(a: Vec2, b: Vec2) -> bool {
    a.distance(b) < 0.05
}

#[test]
fn copy_around_makes_a_wheel_of_riders() {
    let reg = crate::registry();
    let mut scene = new_light_scene(&reg, "");
    let prism = prism_of(&scene);
    scene.things.get_mut(&prism).unwrap().transform.position = Vec2::new(200.0, 0.0);
    let rig = copy_around(&mut scene, &reg, prism, Vec2::ZERO, 6).unwrap();
    assert_eq!(scene.things[&rig].name, "Wheel");
    assert_eq!(scene.things[&rig].kind, RIG);
    let at = scene.order.iter().position(|&t| t == rig).unwrap();
    assert_eq!(scene.order[at + 1], prism, "the rig sits just before the piece");
    let riders = riders(&scene, rig);
    assert_eq!(riders.len(), 6);
    let names: Vec<&str> = riders.iter().map(|id| scene.things[id].name.as_str()).collect();
    assert_eq!(names, ["Prism", "Prism 2", "Prism 3", "Prism 4", "Prism 5", "Prism 6"]);
    for (k, id) in riders.iter().enumerate() {
        let share = std::f32::consts::TAU * k as f32 / 6.0;
        let t = &scene.things[id].transform;
        assert!(near(t.position, rot(Vec2::new(200.0, 0.0), share)), "{k}: {}", t.position);
        assert!((t.rotation - share).abs() < 1e-5, "each turned by its share");
        // Each copy owns its cards: a full copy, the material too.
        assert!(scene.things[id].slots.contains_key(&SlotId::Material));
    }
    // Spinning the wheel carries them all round it.
    add_move(&mut scene, &reg, rig, moves::SPIN).unwrap();
    let rate = layered_key(scene.things[&rig].slots[&SlotId::Moves].layers[0].id, "rate");
    scene.things.get_mut(&rig).unwrap().slots.get_mut(&SlotId::Moves).unwrap().params.set(&rate, Value::Number(15.0));
    assert!(near(shown(&scene, &reg, prism, 1.0).pos, Vec2::new(0.0, 200.0)));
    assert_eq!(copy_around(&mut scene, &reg, prism, Vec2::ZERO, 1), Err(AROUND_TOO_FEW.into()));
}

#[test]
fn mirror_copy_reflects_place_turn_and_shape() {
    let reg = crate::registry();
    let mut scene = new_light_scene(&reg, "");
    let prism = prism_of(&scene);
    {
        let t = scene.things.get_mut(&prism).unwrap();
        t.transform.position = Vec2::new(100.0, 50.0);
        t.transform.rotation = 0.3;
    }
    let layer = add_move(&mut scene, &reg, prism, moves::SPIN).unwrap();
    // An upright mirror line through x = 0.
    let copies = mirror_copy(&mut scene, &reg, &[prism], Vec2::new(0.0, -100.0), Vec2::new(0.0, 100.0)).unwrap();
    let copy = copies[0];
    let t = &scene.things[&copy];
    assert_eq!(t.name, "Prism mirrored");
    assert!(near(t.transform.position, Vec2::new(-100.0, 50.0)));
    // The line's angle is 90°: the turn becomes 180° − 0.3.
    assert!((t.transform.rotation - (std::f32::consts::PI - 0.3)).abs() < 1e-5, "{}", t.transform.rotation);
    assert_eq!(t.slots[&SlotId::Form].params.get("flip"), Some(&Value::Bool(true)));
    assert_eq!(
        t.slots[&SlotId::Moves].params.get(&layered_key(layer, "direction")),
        Some(&Value::Choice("anticlockwise".into())),
        "the copy spins the other way"
    );
    // The posed outline is the mirror image: every point of the copy's has a mirrored point on the original's.
    let resolved = resolve(&scene, &reg);
    let setup = crate::things::light_table::LightSetup::of(&scene, &resolved).unwrap();
    let posed = |id: ThingId| -> Vec<Vec2> {
        let i = setup.pieces.iter().position(|&p| p == id).unwrap();
        let piece = &setup.scene.pieces[i];
        let pose = piece.motion.keys[0];
        piece
            .outline
            .segs
            .iter()
            .flat_map(|s| (0..=4).map(move |k| super::super::biarc::point_on(s, k as f32 / 4.0)))
            .map(|p| pose.pos + rot(p * pose.scale, pose.angle))
            .collect()
    };
    let (a, b) = (posed(prism), posed(copy));
    for p in &b {
        let m = Vec2::new(-p.x, p.y);
        assert!(a.iter().any(|q| q.distance(m) < 1e-4), "{p} has no mirror");
    }
    assert!(mirror_copy(&mut scene, &reg, &[prism], Vec2::ZERO, Vec2::new(1.0, 0.0)).is_err());
}

#[test]
fn rows_and_grids_copy_at_their_steps() {
    let reg = crate::registry();
    let mut scene = new_light_scene(&reg, "");
    let prism = prism_of(&scene);
    let row = copy_row(&mut scene, &reg, &[prism], Vec2::new(100.0, 0.0), 5);
    assert_eq!(row.len(), 4);
    assert!(near(scene.things[&row[3]].transform.position, Vec2::new(400.0, 0.0)));
    let grid = copy_grid(&mut scene, &reg, &[prism], Vec2::new(50.0, 0.0), Vec2::new(0.0, 60.0), 3, 3);
    assert_eq!(grid.len(), 8);
    assert!(near(scene.things[&grid[7]].transform.position, Vec2::new(100.0, 120.0)));
    assert!(row.iter().chain(&grid).all(|id| !scene.things[id].locked));
}

#[test]
fn respace_spreads_riders_evenly() {
    let reg = crate::registry();
    let mut scene = new_light_scene(&reg, "");
    let rig = crate::add_thing(&mut scene, &reg, RIG, ThingId::ROOT).unwrap();
    let mut ids = Vec::new();
    for p in [Vec2::new(100.0, 0.0), Vec2::new(0.0, 120.0), Vec2::new(-80.0, 10.0)] {
        let id = crate::add_thing(&mut scene, &reg, PIECE, ThingId::ROOT).unwrap();
        scene.things.get_mut(&id).unwrap().transform.position = p;
        ride(&mut scene, &reg, id, rig, 0.0).unwrap();
        ids.push(id);
    }
    assert!(respace(&mut scene, rig));
    let mean = (100.0 + 120.0 + 80.0f32.hypot(10.0)) / 3.0;
    for (k, id) in ids.iter().enumerate() {
        let want = rot(Vec2::new(mean, 0.0), std::f32::consts::TAU * k as f32 / 3.0);
        assert!(near(scene.things[id].transform.position, want), "{k}");
    }
    let lone = crate::add_thing(&mut scene, &reg, RIG, ThingId::ROOT).unwrap();
    assert!(!respace(&mut scene, lone));
}

#[test]
fn placing_a_moving_thing_lands_it_where_asked() {
    let reg = crate::registry();
    let mut scene = new_light_scene(&reg, "");
    let prism = prism_of(&scene);
    let want = Vec2::new(-120.0, 340.0);
    // Riding on a turning, keyed hub.
    let hub = crate::add_thing(&mut scene, &reg, RIG, ThingId::ROOT).unwrap();
    scene.things.get_mut(&hub).unwrap().transform.position = Vec2::new(50.0, 50.0);
    let spin = add_move(&mut scene, &reg, hub, moves::SPIN).unwrap();
    let _ = spin;
    ride(&mut scene, &reg, prism, hub, 0.0).unwrap();
    assert!(place_at(&mut scene, &reg, prism, 1.7, want));
    assert!(near(shown(&scene, &reg, prism, 1.7).pos, want), "riding");
    // Orbiting a point: its centre moves.
    let moon = crate::add_thing(&mut scene, &reg, PIECE, ThingId::ROOT).unwrap();
    orbit(&mut scene, &reg, moon, Around::Point(Vec2::new(300.0, 0.0)), 0.5).unwrap();
    assert!(place_at(&mut scene, &reg, moon, 2.0, want));
    assert!(near(shown(&scene, &reg, moon, 2.0).pos, want), "orbit round a point");
    // Orbiting a thing: its radius and start angle change.
    let other = crate::add_thing(&mut scene, &reg, PIECE, ThingId::ROOT).unwrap();
    let layer = orbit(&mut scene, &reg, other, Around::Thing(hub), 0.0).unwrap();
    assert!(place_at(&mut scene, &reg, other, 3.0, want));
    assert!(near(shown(&scene, &reg, other, 3.0).pos, want), "orbit round a thing");
    assert!(layered(&scene, other, layer, "radius").is_some());
    // A swing: its pivot moves.
    let bob = crate::add_thing(&mut scene, &reg, PIECE, ThingId::ROOT).unwrap();
    add_move(&mut scene, &reg, bob, moves::SWING).unwrap();
    assert!(place_at(&mut scene, &reg, bob, 0.8, want));
    assert!(near(shown(&scene, &reg, bob, 0.8).pos, want), "swing");
    // A keyed Shift gets a key where it was dragged.
    let lamp = crate::add_thing(&mut scene, &reg, SOURCE, ThingId::ROOT).unwrap();
    let shift = Address::on(lamp, SlotId::Moves, "shift");
    scene.set_key(&reg, &shift, 0.0, Value::Vec2([0.0, 0.0])).unwrap();
    scene.set_key(&reg, &shift, 2.0, Value::Vec2([100.0, 0.0])).unwrap();
    assert!(place_at(&mut scene, &reg, lamp, 1.0, want));
    assert!(near(shown(&scene, &reg, lamp, 1.0).pos, want), "keyed shift");
    assert_eq!(scene.tracks[&shift].keys.len(), 3);
    // Turning a thing with a keyed Turn keys it.
    let turn = Address::on(lamp, SlotId::Moves, "turn");
    scene.set_key(&reg, &turn, 0.0, Value::Number(0.0)).unwrap();
    assert!(turn_to(&mut scene, &reg, lamp, 1.0, 1.0));
    assert!((shown(&scene, &reg, lamp, 1.0).turn - 1.0).abs() < 1e-4);
}

#[test]
fn following_that_would_loop_is_refused() {
    let reg = crate::registry();
    let mut scene = new_light_scene(&reg, "");
    let prism = prism_of(&scene);
    let rig = crate::add_thing(&mut scene, &reg, RIG, ThingId::ROOT).unwrap();
    ride(&mut scene, &reg, prism, rig, 0.0).unwrap();
    assert_eq!(ride(&mut scene, &reg, rig, prism, 0.0), Err(WOULD_LOOP.into()));
    assert_eq!(orbit(&mut scene, &reg, rig, Around::Thing(rig), 0.0), Err(FOLLOWS_ITSELF.into()));
    assert!(aim(&mut scene, &reg, rig, Around::Point(Vec2::new(10.0, 10.0)), 0.0).is_ok());
    // Aiming keeps the turn it had: nothing jumps.
    let beam = scene.order.iter().copied().find(|id| scene.things[id].kind == SOURCE).unwrap();
    let before = shown(&scene, &reg, beam, 0.0).turn;
    aim(&mut scene, &reg, beam, Around::Thing(prism), 0.0).unwrap();
    assert!((shown(&scene, &reg, beam, 0.0).turn - before).abs() < 1e-4);
    assert!(aims(&scene, beam));
}
