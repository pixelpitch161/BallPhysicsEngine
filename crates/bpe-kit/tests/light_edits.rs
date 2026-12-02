//! A Light scene's edits (Light mode part 2): it saves and reopens whole, every setting reaches the light engine, and
//! the new scene sits well at the stage's exposure.

use bpe_core::{Address, Registry, Scene, SettingDef, SlotId, ThingId, Value, ValueType, load, save};
use bpe_kit::things::light_table::{LightSetup, PIECE, SOURCE, VOLUME, new_light_scene};
use glam::Vec2;

#[test]
fn light_scenes_save_and_reopen() {
    let reg = bpe_kit::registry();
    let mut scene = new_light_scene(&reg, "Rainbow");
    let piece = bpe_kit::add_thing(&mut scene, &reg, PIECE, ThingId::ROOT).unwrap();
    let material = |key| Address::on(piece, SlotId::Material, key);
    scene.set_at(&reg, &material("kind"), Value::Choice("custom_glass".into())).unwrap();
    scene.set_at(&reg, &material("index"), Value::Number(1.9)).unwrap();
    scene.things.get_mut(&piece).unwrap().transform.position = Vec2::new(120.0, -300.0);
    let text = save(&scene);
    assert!(text.contains("sim: Light"), "{text}");
    assert!(text.contains("format: 16") && Scene::FORMAT == 16, "{text}");
    let back = load(&text, &reg).unwrap();
    assert_eq!(back, scene);
    assert_eq!(back.things[&ThingId::ROOT].slots[&SlotId::Engine].kind, bpe_kit::modules::light_table::ENGINE);
}

/// A value of `def`'s type that differs from `now` and is valid.
fn changed(def: &SettingDef, now: &Value) -> Value {
    let width = def.range.or(def.span).map_or(1.0, |(lo, hi)| (hi - lo).min(100.0));
    let v = match (&def.ty, now) {
        (ValueType::Number, Value::Number(x)) => {
            let step = (x.abs() * 0.5).max(width * 0.1).max(1e-3);
            let up = def.clamp(Value::Number(x + step));
            if up != Value::Number(*x) { up } else { def.clamp(Value::Number(x - step)) }
        }
        (ValueType::Int, Value::Int(x)) => {
            let up = def.clamp(Value::Int(x + 1));
            if up != Value::Int(*x) { up } else { def.clamp(Value::Int(x - 1)) }
        }
        (ValueType::Choice(names), Value::Choice(c)) => {
            let at = names.iter().position(|n| n == c).expect("a choice of the list");
            Value::Choice(names[(at + 1) % names.len()].to_string())
        }
        (ty, v) => panic!("{}: a {ty:?} setting ({v:?}) this test can't change", def.key),
    };
    assert_ne!(v, *now, "{} changed", def.key);
    v
}

/// The setting that makes `def` do anything (its `when`), as a value to set on the same card.
fn condition(def: &SettingDef, defs: &[SettingDef]) -> Option<(&'static str, Value)> {
    if def.when.is_empty() {
        return None;
    }
    let (key, value) = if let Some((k, not)) = def.when.split_once("!=") {
        let other = defs.iter().find(|d| d.key == k).expect("the condition's setting");
        let ValueType::Choice(all) = &other.ty else { panic!("{}", def.when) };
        (k, all.iter().find(|n| **n != not).expect("another choice").to_string())
    } else {
        let (k, name) = def.when.split_once('=').expect("a when of the form key=name");
        (k, name.to_string())
    };
    let key = defs.iter().find(|d| d.key == key).map(|d| d.key).expect("the condition's setting");
    Some((key, Value::Choice(value)))
}

fn print(scene: &Scene, reg: &Registry) -> u64 {
    LightSetup::of(scene, &bpe_core::resolve(scene, reg)).expect("a Light scene").print
}

fn first(scene: &Scene, kind: &str) -> ThingId {
    scene.order.iter().copied().find(|id| scene.things[id].kind == kind).unwrap()
}

/// The spec's "Edits" check: every setting of every Light card, changed one at a time (with its `when` on) on the new
/// scene with a Volume added, changes what the light engine is given; so do moving and turning a thing; a new name
/// doesn't.
#[test]
fn every_light_setting_changes_the_print() {
    let reg = bpe_kit::registry();
    let mut base = new_light_scene(&reg, "");
    let volume = bpe_kit::add_thing(&mut base, &reg, VOLUME, ThingId::ROOT).unwrap();
    base.things.get_mut(&volume).unwrap().transform.position = Vec2::new(0.0, 600.0);
    let (light, piece) = (first(&base, SOURCE), first(&base, PIECE));
    let cards = [
        (ThingId::ROOT, SlotId::Table),
        (ThingId::ROOT, SlotId::LightAir),
        (ThingId::ROOT, SlotId::Engine),
        (light, SlotId::Source),
        (light, SlotId::Spectrum),
        (piece, SlotId::Form),
        (piece, SlotId::Material),
        (volume, SlotId::Form),
        (volume, SlotId::Medium),
    ];
    let mut checked = 0;
    for (id, slot) in cards {
        let kind = &base.things[&id].slots[&slot].kind;
        let defs = reg.module(kind).unwrap_or_else(|| panic!("{kind} is registered")).settings();
        for def in defs {
            let mut scene = base.clone();
            if let Some((key, v)) = condition(def, defs) {
                scene.set_at(&reg, &Address::on(id, slot, key), v).unwrap();
            }
            let before = print(&scene, &reg);
            let now = scene.things[&id].slots[&slot].params.get(def.key).cloned().unwrap_or(def.default.clone());
            scene.set_at(&reg, &Address::on(id, slot, def.key), changed(def, &now)).unwrap();
            assert_ne!(print(&scene, &reg), before, "{kind} {}: the light didn't change", def.key);
            checked += 1;
        }
    }
    assert_eq!(checked, 4 + 2 + 3 + 5 + 3 + 5 + 3 + 5 + 2, "every Light card's every setting");

    let before = print(&base, &reg);
    for id in [light, piece, volume] {
        let mut moved = base.clone();
        moved.things.get_mut(&id).unwrap().transform.position += Vec2::new(10.0, 0.0);
        assert_ne!(print(&moved, &reg), before, "moving {id:?}");
        let mut turned = base.clone();
        turned.things.get_mut(&id).unwrap().transform.rotation += 0.1;
        assert_ne!(print(&turned, &reg), before, "turning {id:?}");
        let mut renamed = base.clone();
        renamed.things.get_mut(&id).unwrap().name = "Another name".into();
        assert_eq!(print(&renamed, &reg), before, "renaming {id:?}");
    }
}

/// Decision 11: the stage shows the light at exposure 1, so the new scene's default Brightness is one at which its
/// brightest light comes out near white.
#[test]
fn the_new_scene_sits_well_at_exposure_one() {
    let (device, queue) = bpe_gfx::test_device().expect("a graphics device");
    let reg = bpe_kit::registry();
    let scene = new_light_scene(&reg, "");
    let setup = LightSetup::of(&scene, &bpe_core::resolve(&scene, &reg)).unwrap();
    let mut engine = bpe_light::LightEngine::new(device, queue);
    let quality = bpe_light::Quality::Draft;
    let mut frame = bpe_light::FrameDesc::new(&setup.scene, 270, 480, quality.samples());
    frame.scatter_samples = quality.scatter_samples();
    engine.draw(&setup.scene, &frame);
    for _ in 1..4 {
        engine.add_pass(&setup.scene, &frame);
    }
    let exposure = bpe_light::measure::exposure_for(&engine.sums());
    assert!((0.5..=2.0).contains(&exposure), "the new scene wants an exposure of {exposure}");
}
