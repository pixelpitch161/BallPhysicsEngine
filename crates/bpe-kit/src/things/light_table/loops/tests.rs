use super::*;
use crate::things::light_table::rig_tools::{add_move, copy_around};
use crate::things::light_table::{PIECE, new_light_scene};
use bpe_core::layered_key;

fn set_root(scene: &mut Scene, key: &str, v: f64) {
    scene.things.get_mut(&ThingId::ROOT).unwrap().params.set(key, Value::Number(v));
}

fn set_move(scene: &mut Scene, id: ThingId, layer: LayerId, key: &str, v: Value) {
    let card = scene.things.get_mut(&id).unwrap().slots.get_mut(&SlotId::Moves).unwrap();
    card.params.set(&layered_key(layer, key), v);
}

fn check_of(scene: &Scene, reg: &Registry) -> Loops {
    check(scene, reg, &bpe_core::resolve(scene, reg))
}

fn prism_of(scene: &Scene) -> ThingId {
    scene.order.iter().copied().find(|id| scene.things[id].name == "Prism").unwrap()
}

#[test]
fn a_still_scene_loops() {
    let reg = crate::registry();
    let scene = new_light_scene(&reg, "");
    assert_eq!(check_of(&scene, &reg), Loops { clean: true, out: vec![], can_nudge: false });
}

#[test]
fn a_wheel_of_six_is_nudged_to_loop() {
    let reg = crate::registry();
    let mut scene = new_light_scene(&reg, "");
    set_root(&mut scene, "duration", 4.0);
    let prism = prism_of(&scene);
    scene.things.get_mut(&prism).unwrap().transform.position = Vec2::new(0.0, -250.0);
    let wheel = copy_around(&mut scene, &reg, prism, Vec2::ZERO, 6).unwrap();
    let spin = add_move(&mut scene, &reg, wheel, moves::SPIN).unwrap();
    set_move(&mut scene, wheel, spin, "rate", Value::Number(13.0));
    // 13 turns a minute for 4 s is 0.8667 turns: 5.2 sixths of a turn.
    let loops = check_of(&scene, &reg);
    assert!(!loops.clean && loops.can_nudge, "{loops:?}");
    assert_eq!(loops.out, ["Wheel ends 0.2 of a step out"]);
    let said = nudge(&mut scene, &reg);
    assert_eq!(said, ["Wheel: Spin 13 → 12.5 turns a minute"]);
    assert!(check_of(&scene, &reg).clean, "{:?}", check_of(&scene, &reg));
    // Nudging again changes nothing.
    assert!(nudge(&mut scene, &reg).is_empty());
}

#[test]
fn a_square_drum_loops_at_a_quarter_turn() {
    let reg = crate::registry();
    let mut scene = new_light_scene(&reg, "");
    set_root(&mut scene, "duration", 3.0);
    let drum = crate::add_thing(&mut scene, &reg, PIECE, ThingId::ROOT).unwrap();
    let form = scene.things.get_mut(&drum).unwrap().slots.get_mut(&SlotId::Form).unwrap();
    form.params.set("form", Value::Choice("block".into()));
    form.params.set("width", Value::Number(200.0));
    form.params.set("height", Value::Number(200.0));
    let spin = add_move(&mut scene, &reg, drum, moves::SPIN).unwrap();
    // 5 turns a minute for 3 s: a quarter turn, which a square doesn't show.
    set_move(&mut scene, drum, spin, "rate", Value::Number(5.0));
    let loops = check_of(&scene, &reg);
    assert!(loops.clean, "{loops:?}");
    // A sixth of a turn does show.
    set_move(&mut scene, drum, spin, "rate", Value::Number(10.0 / 3.0));
    let loops = check_of(&scene, &reg);
    assert!(!loops.clean);
    assert!(loops.out[0].ends_with("ends 0.33 of a step out"), "{loops:?}");
}

#[test]
fn a_dying_swing_and_a_changing_key_are_named() {
    let reg = crate::registry();
    let mut scene = new_light_scene(&reg, "");
    let prism = prism_of(&scene);
    let swing = add_move(&mut scene, &reg, prism, moves::SWING).unwrap();
    set_move(&mut scene, prism, swing, "damping", Value::Number(0.5));
    let loops = check_of(&scene, &reg);
    assert!(loops.out.iter().any(|s| s == "Prism dies down, so it can't loop"), "{loops:?}");
    // A keyed thickness that ends somewhere else.
    let mut scene = new_light_scene(&reg, "");
    let prism = prism_of(&scene);
    let a = Address::on(prism, SlotId::Form, "size");
    scene.set_key(&reg, &a, 0.0, Value::Number(200.0)).unwrap();
    scene.set_key(&reg, &a, 5.0, Value::Number(300.0)).unwrap();
    let loops = check_of(&scene, &reg);
    assert!(!loops.clean && !loops.can_nudge);
    let label = scene.def_at(&reg, &a).unwrap().label;
    assert_eq!(loops.out, [format!("Prism: {label} ends at another value")]);
}

#[test]
fn a_swing_is_nudged_by_its_length() {
    let reg = crate::registry();
    let mut scene = new_light_scene(&reg, "");
    let prism = prism_of(&scene);
    add_move(&mut scene, &reg, prism, moves::SWING).unwrap();
    let loops = check_of(&scene, &reg);
    assert!(!loops.clean && loops.can_nudge, "{loops:?}");
    let said = nudge(&mut scene, &reg);
    assert!(said[0].starts_with("Prism: Swing 300 → "), "{said:?}");
    assert!(check_of(&scene, &reg).clean, "{:?}", check_of(&scene, &reg));
}
