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
    assert!(text.contains(&format!("format: {}", bpe_core::Scene::FORMAT)) && bpe_core::Scene::FORMAT == 15);
    let back = load(&text, &reg).unwrap();
    assert_eq!(back, scene);
    let track: Option<&Track> = back.tracks.get(&rate);
    assert!(track.is_some_and(|t| t.keys.len() == 2), "{track:?}");
    assert_eq!(back.things[&ThingId::ROOT].slots[&SlotId::SandWorld].kind, bpe_kit::modules::sand::WORLD);
}
