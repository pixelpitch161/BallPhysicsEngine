//! Light mode part 4 in the editor: the Rig tool's chips (Orbit, Copy around, + Rig), a Rig's hub marker picked and
//! dragged, dragging an orbiting thing moves its centre, the turn dot keys a keyed Turn, the Moves card in the
//! inspector reaching every picked thing, Loop shown only in a Light scene, and the Loops cleanly row with Nudge.

use bpe_core::{Address, SlotId, ThingId, Value, layered_key};
use bpe_kit::modules::light_table::moves;
use bpe_kit::things::light_table::rig_tools::{self, Around, riders};
use bpe_kit::things::light_table::{PIECE, RIG};
use eframe::egui::{self, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use glam::Vec2;

use super::loops_row::LOOPS_CLEANLY;
use super::rig_tool::RigChip;
use crate::app::Studio;
use crate::style;
use crate::water_mode::course_view::CourseView;
use crate::water_mode::rail::Tool;

fn harness<'a>(studio: Studio) -> Harness<'a, Studio> {
    let mut h = Harness::builder()
        .with_size(vec2(900.0, 1100.0))
        .with_step_dt(1.0 / 60.0)
        .allow_missing_glyphs()
        .with_context_setup(style::apply)
        .build_ui_state(
            |ui, studio: &mut Studio| {
                let before = studio.scene.clone();
                egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| super::stage(ui, studio));
                studio.record_frame(before);
            },
            studio,
        );
    h.run();
    h
}

fn light_studio() -> Studio {
    let mut studio = Studio::headless_light();
    studio.grid.snap = false;
    studio
}

fn view(h: &Harness<Studio>) -> CourseView {
    h.state().water_stage.view.expect("the stage was drawn")
}

fn prism(studio: &Studio) -> ThingId {
    studio.scene.order.iter().copied().find(|id| studio.scene.things[id].kind == PIECE).unwrap()
}

fn button(h: &mut Harness<Studio>, at: Pos2, pressed: bool) {
    let button = egui::PointerButton::Primary;
    h.event(egui::Event::PointerButton { pos: at, button, pressed, modifiers: egui::Modifiers::NONE });
    h.step();
}

fn click_at(h: &mut Harness<Studio>, at: Pos2) {
    h.hover_at(at);
    h.step();
    button(h, at, true);
    button(h, at, false);
    h.run();
}

fn drag(h: &mut Harness<Studio>, from: Pos2, to: Pos2) {
    h.hover_at(from);
    h.step();
    button(h, from, true);
    for k in 1..=6 {
        h.event(egui::Event::PointerMoved(from + (to - from) * (k as f32 / 6.0)));
        h.step();
    }
    button(h, to, false);
    h.run();
}

fn shown(studio: &Studio, id: ThingId) -> Vec2 {
    rig_tools::shown_at(&studio.scene, &studio.resolved, id, studio.time as f32).unwrap().pos
}

#[test]
fn the_rig_tool_sets_a_thing_orbiting_and_copies_it_round() {
    let mut studio = light_studio();
    studio.water_stage.tool = Tool::Rig;
    let mut h = harness(studio);
    assert!(h.query_all_by_label("Rig").next().is_some(), "Rig is on the rail");
    let p = prism(h.state());
    let from = view(&h).to_screen(shown(h.state(), p));
    let centre = Vec2::new(0.0, 400.0);
    let to = view(&h).to_screen(centre);
    drag(&mut h, from, to);
    let s = h.state();
    let card = &s.scene.things[&p].slots[&SlotId::Moves];
    assert_eq!(card.layers.len(), 1);
    assert_eq!(&*card.layers[0].kind, moves::ORBIT);
    assert!(shown(s, p).distance(Vec2::ZERO) < 1.0, "nothing jumps: {}", shown(s, p));
    // Copy around: a Wheel of six from the beam.
    h.get_by_label("Copy around").click();
    h.run();
    assert_eq!(h.state().light_stage.rig.chip, RigChip::CopyAround);
    let beam =
        h.state().scene.order.iter().copied().find(|id| h.state().scene.things[id].name == "White beam").unwrap();
    let from = view(&h).to_screen(shown(h.state(), beam));
    let to = view(&h).to_screen(Vec2::new(-300.0, 500.0));
    drag(&mut h, from, to);
    let s = h.state();
    let wheel = s.scene.order.iter().copied().find(|id| s.scene.things[id].kind == RIG).expect("a Wheel");
    assert_eq!(s.scene.things[&wheel].name, "Wheel");
    assert_eq!(riders(&s.scene, wheel).len(), 6);
    // + Rig: a click adds one there.
    h.get_by_label("+ Rig").click();
    h.run();
    let at = view(&h).to_screen(Vec2::new(250.0, -500.0));
    click_at(&mut h, at);
    let rigs: Vec<ThingId> =
        h.state().scene.order.iter().copied().filter(|id| h.state().scene.things[id].kind == RIG).collect();
    assert_eq!(rigs.len(), 2);
    assert!(h.state().scene.things[&rigs[1]].transform.position.distance(Vec2::new(250.0, -500.0)) < 2.0);
}

#[test]
fn a_rig_is_picked_and_dragged_by_its_hub_and_an_orbit_by_its_centre() {
    let mut studio = light_studio();
    let kit = studio.kit.clone();
    let reg = &kit.registry;
    let rig = bpe_kit::add_thing(&mut studio.scene, reg, RIG, ThingId::ROOT).unwrap();
    studio.scene.things.get_mut(&rig).unwrap().transform.position = Vec2::new(-200.0, 600.0);
    let p = prism(&studio);
    rig_tools::orbit(&mut studio.scene, reg, p, Around::Point(Vec2::new(200.0, 0.0)), 0.0).unwrap();
    studio.record_frame(bpe_core::Scene::empty(reg));
    let mut h = harness(studio);
    let hub = view(&h).to_screen(Vec2::new(-200.0, 600.0));
    click_at(&mut h, hub);
    assert_eq!(h.state().selection.primary, Some(rig), "the hub marker picks the rig");
    drag(&mut h, hub, hub + vec2(30.0, 0.0));
    let moved = h.state().scene.things[&rig].transform.position;
    assert!(moved.x > -200.0 + 10.0, "{moved}");
    // Dragging the orbiting prism moves its orbit's centre, and it shows where it was dropped.
    let at = view(&h).to_screen(shown(h.state(), p));
    let to = at + vec2(0.0, 40.0);
    drag(&mut h, at, to);
    let s = h.state();
    let layer = s.scene.things[&p].slots[&SlotId::Moves].layers[0].id;
    let centre = s.scene.things[&p].slots[&SlotId::Moves].params.get(&layered_key(layer, "centre"));
    // (Set orbiting where it stood: its centre 200 px to its left, then dragged down.)
    assert!(matches!(centre, Some(Value::Vec2([x, y])) if (x + 200.0).abs() < 1.0 && *y > 10.0), "{centre:?}");
    assert!(shown(s, p).distance(view(&h).to_world(to)) < 2.0);
}

#[test]
fn the_turn_dot_keys_a_keyed_turn() {
    let mut studio = light_studio();
    let kit = studio.kit.clone();
    let reg = &kit.registry;
    let p = prism(&studio);
    let turn = Address::on(p, SlotId::Moves, "turn");
    studio.scene.set_key(reg, &turn, 0.0, Value::Number(0.0)).unwrap();
    studio.time = 1.0;
    studio.selection.set(p);
    studio.record_frame(bpe_core::Scene::empty(reg));
    let mut h = harness(studio);
    let helpers = super::tools::helpers(h.state());
    let me = helpers.iter().find(|x| x.id == p).unwrap();
    let (dot, _) = me.handles(&view(&h));
    let middle = me.screen_box(&view(&h)).center();
    // A quarter turn round the middle, clockwise on the screen.
    let to = middle + vec2(middle.y - dot.y, 0.0);
    drag(&mut h, dot, to);
    let track = &h.state().scene.tracks[&turn];
    assert_eq!(track.keys.len(), 2, "a key at the playhead");
    assert_eq!(h.state().scene.things[&p].transform.rotation, 0.0, "the resting turn stays");
}

#[test]
fn the_loops_row_says_what_is_out_and_nudges() {
    let mut studio = light_studio();
    let kit = studio.kit.clone();
    let reg = &kit.registry;
    let root = studio.scene.things.get_mut(&ThingId::ROOT).unwrap();
    root.params.set("duration", Value::Number(4.0));
    let p = prism(&studio);
    studio.scene.things.get_mut(&p).unwrap().transform.position = Vec2::new(0.0, -250.0);
    let wheel = rig_tools::copy_around(&mut studio.scene, reg, p, Vec2::ZERO, 6).unwrap();
    let spin = rig_tools::add_move(&mut studio.scene, reg, wheel, moves::SPIN).unwrap();
    let card = studio.scene.things.get_mut(&wheel).unwrap().slots.get_mut(&SlotId::Moves).unwrap();
    card.params.set(&layered_key(spin, "rate"), Value::Number(13.0));
    studio.record_frame(bpe_core::Scene::empty(reg));
    let mut h = Harness::builder()
        .with_size(vec2(900.0, 120.0))
        .allow_missing_glyphs()
        .with_context_setup(style::apply)
        .build_ui_state(
            |ui, studio: &mut Studio| {
                let before = studio.scene.clone();
                super::loops_row::show(ui, studio);
                studio.record_frame(before);
            },
            studio,
        );
    h.run();
    assert!(h.query_all_by_label("Doesn't loop: Wheel ends 0.2 of a step out").next().is_some());
    h.get_by_label("Nudge to loop").click();
    h.run();
    h.run();
    assert!(h.query_all_by_label(LOOPS_CLEANLY).next().is_some());
    let rate = h.state().scene.things[&wheel].slots[&SlotId::Moves].params.get(&layered_key(spin, "rate")).cloned();
    assert_eq!(rate, Some(Value::Number(12.5)));
    assert!(h.state().status.contains("Wheel: Spin 13 → 12.5 turns a minute"), "{}", h.state().status);
}

#[test]
fn the_moves_card_adds_a_move_to_every_picked_thing_and_loop_shows_only_here() {
    let mut studio = light_studio();
    let p = prism(&studio);
    let beam = studio.scene.order.iter().copied().find(|id| studio.scene.things[id].name == "White beam").unwrap();
    studio.selection.set(p);
    studio.selection.toggle(beam);
    let mut h = Harness::builder()
        .with_size(vec2(1400.0, 2400.0))
        .with_max_steps(120)
        .allow_missing_glyphs()
        .with_context_setup(style::apply)
        .build_ui_state(
            |ui, studio: &mut Studio| {
                let before = studio.scene.clone();
                studio.inspector_panel(ui);
                egui::CentralPanel::default().show(ui, |_| {});
                studio.record_frame(before);
            },
            studio,
        );
    h.run();
    h.query_all_by_label("+ Add move").next().expect("the Moves card's add menu").click();
    h.run();
    h.get_by_label("Spin").click();
    h.run();
    let s = h.state();
    for id in [p, beam] {
        let card = &s.scene.things[&id].slots[&SlotId::Moves];
        assert_eq!(card.layers.iter().map(|l| &*l.kind).collect::<Vec<_>>(), [moves::SPIN], "{id:?}");
    }
    assert!(h.query_all_by_label(super::super::look_editor::light_moves::NO_MOVES).next().is_none());
    // Scene settings: Loop in a Light scene, not in a Balls scene.
    h.state_mut().selection.set(ThingId::ROOT);
    h.run();
    assert!(h.query_all_by_label("Loop").next().is_some(), "Loop in a Light scene");
    let mut balls = Studio::headless();
    balls.selection.set(ThingId::ROOT);
    let mut h = Harness::builder()
        .with_size(vec2(1400.0, 2400.0))
        .with_max_steps(120)
        .allow_missing_glyphs()
        .with_context_setup(style::apply)
        .build_ui_state(
            |ui, studio: &mut Studio| {
                studio.inspector_panel(ui);
                egui::CentralPanel::default().show(ui, |_| {});
            },
            balls,
        );
    h.run();
    assert!(h.query_all_by_label("Loop").next().is_none(), "no Loop in a Balls scene");
}
