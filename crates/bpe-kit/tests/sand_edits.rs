//! A Sand scene's edits (Sand mode S2): it saves and reopens whole.

use bpe_core::{Address, SlotId, ThingId, Track, Value, load, save};
use bpe_kit::things::sand::{SPOUT, new_sand_scene};

#[test]
fn sand_scenes_save_and_reopen() {
    let reg = bpe_kit::registry();
    let mut scene = new_sand_scene(&reg, "Hourglass");
    let spout = scene.order.iter().copied().find(|id| scene.things[id].kind == SPOUT).unwrap();
    let rate = Address::on(spout, SlotId::Main, "rate");
    scene.set_key(&reg, &rate, 0.0, Value::Number(0.0)).unwrap();
    scene.set_key(&reg, &rate, 2.0, Value::Number(40_000.0)).unwrap();
    let text = save(&scene);
    assert!(text.contains("sim: Sand"), "{text}");
    assert!(text.contains(&format!("format: {}", bpe_core::Scene::FORMAT)) && bpe_core::Scene::FORMAT == 16);
    let back = load(&text, &reg).unwrap();
    assert_eq!(back, scene);
    let track: Option<&Track> = back.tracks.get(&rate);
    assert!(track.is_some_and(|t| t.keys.len() == 2), "{track:?}");
    assert_eq!(back.things[&ThingId::ROOT].slots[&SlotId::SandWorld].kind, bpe_kit::modules::sand::WORLD);
}

use bpe_core::{Color, Registry, Scene, SettingDef, Target, ValueType};
use bpe_kit::things::sand::{FILL, SAND, SandSetup};

/// The settings that change only how the sand looks, or only the draft: never a final's print.
const LOOK_ONLY: [&str; 4] = ["draft", "back", "rock", "colours"];

/// A value of `def`'s type that differs from `now` and is valid.
fn changed(def: &SettingDef, now: &Value) -> Value {
    let width = def.range.or(def.span).map_or(1.0, |(lo, hi)| (hi - lo).min(100.0));
    let v = match (&def.ty, now) {
        (ValueType::Number, Value::Number(x)) => {
            let step = (x.abs() * 0.5).max(width * 0.1).max(1e-3);
            let up = def.clamp(Value::Number(x + step));
            if up != Value::Number(*x) { up } else { def.clamp(Value::Number(x - step)) }
        }
        (ValueType::Bool, Value::Bool(b)) => Value::Bool(!b),
        (ValueType::Choice(names), Value::Choice(c)) => {
            let at = names.iter().position(|n| n == c).expect("a choice of the list");
            Value::Choice(names[(at + 1) % names.len()].to_string())
        }
        (ValueType::Vec2, Value::Vec2([x, y])) => Value::Vec2([x + 13.0, y - 7.0]),
        (ValueType::Color, Value::Color(c)) => {
            Value::Color(if c.r > 128 { Color::rgb(20, 200, 90) } else { Color::rgb(240, 60, 30) })
        }
        (ValueType::Points, _) => Value::Points(vec![[-100.0, -50.0], [120.0, -40.0], [10.0, 90.0]]),
        (ValueType::Target, Value::Target(t)) => {
            Value::Target(if *t == Target::Anything { Target::Tag("other".into()) } else { Target::Anything })
        }
        (ty, v) => panic!("{}: a {ty:?} setting ({v:?}) this test can't change", def.key),
    };
    assert_ne!(v, *now, "{} changed", def.key);
    v
}

/// The settings that make `def` do anything (its `when`), as values to set on the same card.
fn conditions(def: &SettingDef, defs: &[SettingDef]) -> Vec<(&'static str, Value)> {
    if def.when.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for term in def.when.split(" and ").map(|t| t.split(" or ").next().unwrap().trim()) {
        let (key, value) = if let Some((k, names)) = term.split_once("!=") {
            let other = defs.iter().find(|d| d.key == k).expect("the condition's setting");
            let ValueType::Choice(all) = &other.ty else { panic!("{term}") };
            let not: Vec<&str> = names.split('|').collect();
            let pick = all.iter().find(|n| !not.contains(n)).expect("another choice");
            (k, Value::Choice(pick.to_string()))
        } else if let Some((k, names)) = term.split_once('=') {
            let first = names.split('|').next().unwrap();
            (
                k,
                match first {
                    "true" => Value::Bool(true),
                    "false" => Value::Bool(false),
                    name => Value::Choice(name.to_string()),
                },
            )
        } else if let Some(k) = term.strip_prefix('!') {
            (k, Value::Bool(false))
        } else {
            (term, Value::Bool(true))
        };
        let key = defs.iter().find(|d| d.key == key).map(|d| d.key).expect("the condition's setting");
        out.push((key, value));
    }
    out
}

fn print(scene: &Scene, reg: &Registry) -> u64 {
    SandSetup::of(scene, &bpe_core::resolve(scene, reg), 1).expect("a Sand scene").print
}

fn first(scene: &Scene, kind: &str) -> ThingId {
    scene.order.iter().copied().find(|id| scene.things[id].kind == kind).unwrap()
}

/// Every setting of every Sand card, changed one at a time on the new Sand scene with a Fill added: a final's
/// print changes exactly when the setting changes what the sand does (Sand S2's twin of `restarts.rs`).
#[test]
fn every_sand_setting_changes_the_print_exactly_when_it_should() {
    let reg = bpe_kit::registry();
    let mut base = new_sand_scene(&reg, "");
    let fill = bpe_kit::add_thing(&mut base, &reg, FILL, ThingId::ROOT).unwrap();
    base.things.get_mut(&fill).unwrap().transform.position = glam::Vec2::new(0.0, 500.0);
    let cards = [
        (ThingId::ROOT, SlotId::SandWorld),
        (first(&base, SAND), SlotId::Grains),
        (first(&base, SAND), SlotId::SandFeel),
        (first(&base, SAND), SlotId::SandColour),
        (first(&base, SPOUT), SlotId::Main),
        (fill, SlotId::Main),
    ];
    let mut checked = 0;
    for (id, slot) in cards {
        let kind = &base.things[&id].slots[&slot].kind;
        let defs = reg.module(kind).unwrap_or_else(|| panic!("{kind} is registered")).settings();
        assert!(!defs.is_empty(), "{kind} has settings");
        for def in defs {
            let mut scene = base.clone();
            for (key, v) in conditions(def, defs) {
                scene.set_at(&reg, &Address::on(id, slot, key), v).unwrap();
            }
            let before = print(&scene, &reg);
            let now = scene.things[&id].slots[&slot].params.get(def.key).cloned().unwrap_or(def.default.clone());
            scene.set_at(&reg, &Address::on(id, slot, def.key), changed(def, &now)).unwrap();
            let moved = print(&scene, &reg) != before;
            let physics = !LOOK_ONLY.contains(&def.key);
            assert_eq!(
                moved,
                physics,
                "{kind} {}: the print {} move",
                def.key,
                if physics { "must" } else { "mustn't" }
            );
            checked += 1;
        }
    }
    assert!(checked >= 25, "{checked} settings checked");
    // A Spout or a Fill moved changes it; a Sand renamed doesn't.
    let p = print(&base, &reg);
    for id in [first(&base, SPOUT), fill] {
        let mut scene = base.clone();
        scene.things.get_mut(&id).unwrap().transform.position.x += 25.0;
        assert_ne!(print(&scene, &reg), p, "{} moved", scene.things[&id].kind);
    }
    let mut scene = base.clone();
    scene.things.get_mut(&first(&base, SAND)).unwrap().name = "Pink sand".into();
    assert_eq!(print(&scene, &reg), p, "a name is no physics");
}
