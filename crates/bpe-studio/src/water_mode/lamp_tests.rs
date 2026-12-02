//! The picked Lamp's handles and dragging a lamp on the Water stage, and the light's quality while a
//! press is held (Water review fixes R3).

use super::rail::Tool;
use super::stage::{CONE_LONG, look_now};
use super::tests::{click_at, drag, harness, of_kind, view, water_studio};
use crate::app::Studio;
use bpe_core::{Address, SlotId, ThingId, Value};
use bpe_kit::modules::water::LampCard;
use bpe_kit::things::water;
use bpe_water::draw::look::Quality;
use eframe::egui::vec2;
use egui_kittest::Harness;
use glam::Vec2;

/// The stage with a Lamp at the course's middle, picked, and Select in hand.
fn with_lamp() -> (Harness<'static, Studio>, ThingId) {
    let mut h = harness(water_studio());
    h.state_mut().water_stage.tool = Tool::Lamp;
    h.run();
    let middle = view(&h).to_screen(Vec2::ZERO);
    click_at(&mut h, middle);
    let lamp = of_kind(h.state(), water::LAMP)[0];
    h.state_mut().water_stage.tool = Tool::Select;
    h.state_mut().selection.set(lamp);
    h.run();
    (h, lamp)
}

fn card(h: &Harness<Studio>, id: ThingId) -> LampCard {
    let s = h.state();
    water::look::lamp_at(&s.scene, &s.resolved, id, s.time).expect("a lamp")
}

/// The screen way at `deg` degrees.
fn way(deg: f32) -> eframe::egui::Vec2 {
    let (sin, cos) = deg.to_radians().sin_cos();
    vec2(cos, sin)
}

#[test]
fn a_lamps_handles_set_its_aim_spread_and_reach() {
    let (mut h, lamp) = with_lamp();
    let v = view(&h);
    let at = v.to_screen(Vec2::ZERO);
    // The cone's tip, from straight down round to the right: Aim 0.
    drag(&mut h, at + way(90.0) * CONE_LONG, at + way(0.0) * CONE_LONG);
    assert!(card(&h, lamp).aim.abs() < 1.0, "aimed: {}", card(&h, lamp).aim);
    // A side of the cone (Spread 60: 30 from the aim) out to 50 from it: Spread 100.
    drag(&mut h, at + way(30.0) * CONE_LONG, at + way(50.0) * CONE_LONG);
    assert!((card(&h, lamp).spread - 100.0).abs() < 1.5, "spread: {}", card(&h, lamp).spread);
    // The Reach ring, in to half its radius: Reach 300.
    let r = 600.0 * v.scale();
    drag(&mut h, at + vec2(0.0, -r), at + vec2(0.0, -r / 2.0));
    assert!((card(&h, lamp).reach - 300.0).abs() < 3.0, "reach: {}", card(&h, lamp).reach);
    // With its Aim keyed, the tip keys it at the playhead.
    let kit = h.state().kit.clone();
    let aim = Address::on(lamp, SlotId::Main, "aim");
    h.state_mut().scene.set_key(&kit.registry, &aim, 0.0, Value::Number(0.0)).unwrap();
    h.state_mut().scene_changed();
    h.run();
    drag(&mut h, at + way(0.0) * CONE_LONG, at + way(-45.0) * CONE_LONG);
    let s = h.state();
    assert!(s.scene.keyed(&aim), "still keyed");
    let keyed = s.scene.value_at_time(&kit.registry, &aim, 0.0);
    assert!(matches!(keyed, Some(Value::Number(a)) if (a + 45.0).abs() < 1.0), "its key: {keyed:?}");
}

#[test]
fn dragging_a_lamp_with_a_keyed_position_keys_it() {
    let (mut h, lamp) = with_lamp();
    let kit = h.state().kit.clone();
    let offset = Address::on(lamp, SlotId::Main, "offset");
    h.state_mut().scene.set_key(&kit.registry, &offset, 0.0, Value::Vec2([0.0, 0.0])).unwrap();
    h.state_mut().scene_changed();
    h.run();
    let v = view(&h);
    let at = v.to_screen(Vec2::ZERO);
    drag(&mut h, at, at + vec2(-40.0, 0.0));
    let s = h.state();
    assert_eq!(s.scene.things[&lamp].transform.position, Vec2::ZERO, "its place stays");
    assert!(s.scene.keyed(&offset), "its Position keyed");
    let moved = card(&h, lamp).offset;
    assert!((moved - Vec2::new(-40.0 / v.scale(), 0.0)).length() < 1.0, "keyed where it was dropped: {moved}");
}

#[test]
fn the_light_keeps_its_quality_while_only_the_light_changes() {
    let (mut h, _) = with_lamp();
    let kit = h.state().kit.clone();
    let piece = bpe_kit::add_thing(&mut h.state_mut().scene, &kit.registry, water::PIECE, ThingId::ROOT).unwrap();
    h.state_mut().scene.things.get_mut(&piece).unwrap().transform.position = Vec2::new(0.0, 500.0);
    h.state_mut().scene_changed();
    // (A press held, as the editor's frame notes it.)
    h.state_mut().hold_runs = true;
    h.run();
    let quality = |h: &Harness<Studio>| look_now(h.state(), &view(h)).light.quality;
    assert_eq!(quality(&h), Quality::Good, "a press alone keeps it");
    let v = view(&h);
    let lamp_at = v.to_screen(Vec2::ZERO);
    drag(&mut h, lamp_at, lamp_at + vec2(-30.0, 0.0));
    assert_eq!(quality(&h), Quality::Good, "moving a lamp changes only the light");
    let piece_at = v.to_screen(Vec2::new(0.0, 500.0));
    drag(&mut h, piece_at, piece_at + vec2(30.0, 0.0));
    assert_eq!(quality(&h), Quality::Draft, "moving a piece changes the course: Draft to the press's end");
    h.state_mut().hold_runs = false;
    h.run();
    assert!(h.state().water_stage.held.is_none(), "let go: the next press starts afresh");
}
