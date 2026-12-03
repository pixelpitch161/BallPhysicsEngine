//! A Light scene's edits (Light mode parts 2 and 3): it saves and reopens whole, every setting reaches the light engine, and
//! the new scene sits well at the stage's exposure.

use bpe_core::Choice;
use bpe_core::{Address, Color, Registry, Scene, SettingDef, SlotId, ThingId, Value, ValueType, load, save};
use bpe_kit::modules::light_table::PieceForm;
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
        (ValueType::Bool, Value::Bool(b)) => Value::Bool(!b),
        (ValueType::Vec2, Value::Vec2([x, y])) => Value::Vec2([x + 40.0, y - 30.0]),
        (ValueType::Color, Value::Color(c)) => Value::Color(Color { r: 255 - c.r, ..*c }),
        (ValueType::Text, Value::Text(t)) if def.unit == "font" => {
            let other = bpe_kit::text::BUILT_IN.iter().find(|f| f.name != t && f.name.starts_with('A')).unwrap();
            Value::Text(other.name.into())
        }
        (ValueType::Text, Value::Text(t)) => Value::Text(if t == "B" { "C".into() } else { "B".into() }),
        (ValueType::Points, Value::Points(p)) => {
            let mut p = p.clone();
            p.push([-60.0, 140.0]);
            Value::Points(p)
        }
        (ty, v) => panic!("{}: a {ty:?} setting ({v:?}) this test can't change", def.key),
    };
    assert_ne!(v, *now, "{} changed", def.key);
    v
}

/// The settings that make `def` do anything (its `when`), as values to set on the same card; `None` when it can't on
/// a thing of `kind` (a Piece's setting on a Volume).
fn condition(def: &SettingDef, defs: &[SettingDef], kind: &str) -> Option<Vec<(&'static str, Value)>> {
    let mut sets = Vec::new();
    if def.when.is_empty() {
        return Some(sets);
    }
    let term = def.when.split(" or ").next().unwrap();
    for t in term.split(" and ") {
        let t = t.trim();
        let (k, names, want) = if let Some((k, n)) = t.split_once("!=") {
            (k, Some(n), false)
        } else if let Some((k, n)) = t.split_once('=') {
            (k, Some(n), true)
        } else {
            (t, None, true)
        };
        let names: Vec<&str> = names.map(|n| n.split('|').collect()).unwrap_or_default();
        if k == "thing" {
            if names.contains(&kind) != want {
                return None;
            }
            continue;
        }
        let other = defs.iter().find(|d| d.key == k).unwrap_or_else(|| panic!("{}: {k}", def.when));
        let v = match &other.ty {
            ValueType::Choice(all) => {
                let pick = if want { names[0] } else { all.iter().find(|n| !names.contains(n)).expect("another") };
                Value::Choice(pick.to_string())
            }
            ValueType::Number => Value::Number(0.5),
            ValueType::Bool => Value::Bool(want),
            ty => panic!("{}: a {ty:?} condition", def.when),
        };
        sets.push((other.key, v));
    }
    Some(sets)
}

/// What the stage shows of a Light scene: the engine's print at a few moments (so Switching shows) and what is
/// drawn on top.
fn print(scene: &Scene, reg: &Registry) -> (Vec<u64>, String) {
    let resolved = bpe_core::resolve(scene, reg);
    let at = |t| LightSetup::of_at(scene, &resolved, t).expect("a Light scene");
    let times = [0.0, 0.3, 0.7, 1.2, 2.5, 5.0];
    (times.iter().map(|t| at(*t).print).collect(), format!("{:?}", at(0.0).overlays))
}

fn first(scene: &Scene, kind: &str) -> ThingId {
    scene.order.iter().copied().find(|id| scene.things[id].kind == kind).unwrap()
}

/// The spec's "Edits" check: every setting of every Light card, changed one at a time (with its `when` on) on the new
/// scene with a Volume added, changes what the light engine is given or what is drawn on top; so do moving and
/// turning a thing; a new name doesn't.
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
        (light, SlotId::Switching),
        (piece, SlotId::Form),
        (piece, SlotId::Material),
        (piece, SlotId::PieceLook),
        (volume, SlotId::Form),
        (volume, SlotId::Medium),
        (volume, SlotId::PieceLook),
    ];
    let (mut checked, mut skipped) = (0, 0);
    let mut total = 0;
    for (id, slot) in cards {
        let kind = &base.things[&id].slots[&slot].kind;
        let defs = reg.module(kind).unwrap_or_else(|| panic!("{kind} is registered")).settings();
        total += defs.len();
        for def in defs {
            let mut scene = base.clone();
            let Some(sets) = condition(def, defs, &base.things[&id].kind) else {
                skipped += 1;
                continue;
            };
            for (key, v) in sets {
                scene.set_at(&reg, &Address::on(id, slot, key), v).unwrap();
            }
            // An open shape shows as a mirror; a Volume can't be one.
            let form = scene.things[&id].slots[&slot].params.get("form").cloned();
            if let Some(Value::Choice(f)) = &form
                && !PieceForm::from_name(f).unwrap().closed(true)
            {
                if id == volume {
                    skipped += 1;
                    continue;
                }
                scene.set_at(&reg, &Address::on(id, SlotId::Material, "kind"), Value::Choice("silver".into())).unwrap();
            }
            // A pen shape's settings need points to show.
            if scene.things[&id].slots[&slot].params.get("form") == Some(&Value::Choice("pen".into())) {
                let square = vec![[0.0, 0.0], [120.0, 0.0], [120.0, 120.0], [0.0, 120.0]];
                let start = if def.key == "points" { square[..3].to_vec() } else { square };
                scene.set_at(&reg, &Address::on(id, slot, "points"), Value::Points(start)).unwrap();
            }
            let before = print(&scene, &reg);
            let now = scene.things[&id].slots[&slot].params.get(def.key).cloned().unwrap_or(def.default.clone());
            scene.set_at(&reg, &Address::on(id, slot, def.key), changed(def, &now)).unwrap();
            assert_ne!(print(&scene, &reg), before, "{kind} {}: what shows didn't change", def.key);
            checked += 1;
        }
    }
    assert_eq!(checked + skipped, total);
    // Left out on the Volume: a Piece's Edge catch and Glow inside, and the open shapes' Depth and Gap.
    assert_eq!(skipped, 4);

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

/// Part 4: every keyed number of every Light card (with its `when` on) changes what shows between the start and a
/// later time, and every move kind moves the picture.
#[test]
fn keyed_numbers_and_moves_change_the_picture_over_time() {
    let reg = bpe_kit::registry();
    let mut base = new_light_scene(&reg, "");
    let volume = bpe_kit::add_thing(&mut base, &reg, VOLUME, ThingId::ROOT).unwrap();
    base.things.get_mut(&volume).unwrap().transform.position = Vec2::new(0.0, 600.0);
    let (light, piece) = (first(&base, SOURCE), first(&base, PIECE));
    let at = |scene: &Scene, t: f32| {
        let resolved = bpe_core::resolve(scene, &reg);
        let s = LightSetup::of_at(scene, &resolved, t).expect("a Light scene");
        (s.print, format!("{:?}", s.overlays))
    };
    let cards = [
        (ThingId::ROOT, SlotId::LightAir),
        (light, SlotId::Source),
        (light, SlotId::Spectrum),
        (light, SlotId::Moves),
        (piece, SlotId::Form),
        (piece, SlotId::Material),
        (piece, SlotId::PieceLook),
        (piece, SlotId::Moves),
        (volume, SlotId::Form),
        (volume, SlotId::Medium),
    ];
    let mut keyed = 0;
    for (id, slot) in cards {
        let kind = base.things[&id].slots[&slot].kind.clone();
        let defs = reg.module(&kind).unwrap().settings();
        for def in defs.iter().filter(|d| d.flags.keyframe) {
            let mut scene = base.clone();
            let Some(sets) = condition(def, defs, &base.things[&id].kind) else { continue };
            for (key, v) in sets {
                scene.set_at(&reg, &Address::on(id, slot, key), v).unwrap();
            }
            let form = scene.things[&id].slots[&slot].params.get("form").cloned();
            if let Some(Value::Choice(f)) = &form
                && !PieceForm::from_name(f).unwrap().closed(true)
            {
                continue;
            }
            let a = Address::on(id, slot, def.key);
            let start = at(&scene, 0.0);
            let now = scene.value_at_time(&reg, &a, 0.0).unwrap_or(def.default.clone());
            scene.set_key(&reg, &a, 0.0, now.clone()).unwrap();
            scene.set_key(&reg, &a, 4.0, changed(def, &now)).unwrap();
            assert_ne!(at(&scene, 0.0), at(&scene, 4.0), "{kind} {}: a key changes nothing", def.key);
            assert_eq!(at(&scene, 0.0), start, "{kind} {}: the start is as before", def.key);
            keyed += 1;
        }
    }
    assert!(keyed > 30, "{keyed}");
    // Every move kind, as it comes, on the prism (the Rig's Spin carries a rider).
    for kind in bpe_kit::modules::light_table::moves::MOVE_KINDS {
        let mut scene = base.clone();
        let mover = if matches!(kind, "light.move.ride" | "light.move.gear") {
            let hub = bpe_kit::add_thing(&mut scene, &reg, bpe_kit::things::light_table::RIG, ThingId::ROOT).unwrap();
            let spin = bpe_kit::things::light_table::rig_tools::add_move(&mut scene, &reg, hub, "light.move.spin");
            spin.unwrap();
            let layer = bpe_kit::things::light_table::rig_tools::add_move(&mut scene, &reg, piece, kind).unwrap();
            let key = bpe_core::layered_key(layer, "to");
            scene
                .set_at(&reg, &Address::on(piece, SlotId::Moves, &key), Value::Target(bpe_core::Target::Thing(hub)))
                .unwrap();
            piece
        } else if kind == "light.move.aim" {
            let layer = bpe_kit::things::light_table::rig_tools::add_move(&mut scene, &reg, light, kind).unwrap();
            // Aimed at a point that moves (keyed), the beam turns.
            let a = Address::on(light, SlotId::Moves, &bpe_core::layered_key(layer, "point"));
            scene.set_key(&reg, &a, 0.0, Value::Vec2([0.0, 0.0])).unwrap();
            scene.set_key(&reg, &a, 4.0, Value::Vec2([0.0, 400.0])).unwrap();
            light
        } else {
            bpe_kit::things::light_table::rig_tools::add_move(&mut scene, &reg, piece, kind).unwrap();
            piece
        };
        assert_ne!(at(&scene, 0.3), at(&scene, 1.7), "{kind} on {mover:?} moves nothing");
    }
}
