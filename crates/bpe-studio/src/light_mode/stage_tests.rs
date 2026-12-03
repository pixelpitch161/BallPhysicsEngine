//! The Light stage (Light mode part 2, Task 7; part 3, step 5): the rail, the chips, placing things, Select's pick and
//! drag, the turn and size dots, the Pen and words, lock, arranging, the aim guide, the Preview switch and the notes.

use bpe_core::{Settings, SlotId, ThingId, Value};
use bpe_kit::modules::light_table::{
    GlassColour, LightColour, LightMaterial, MaterialCard, PieceForm, ShapeCard, SourceCard, SourceKind, SpectrumCard,
};
use bpe_kit::things::light_table::palette::{self, Shelf};
use bpe_kit::things::light_table::{LINE_SEE_THROUGH, PIECE, SOURCE, VOLUME};
use eframe::egui::{self, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use glam::Vec2;

use crate::app::Studio;
use crate::style;
use crate::water_mode::course_view::CourseView;
use crate::water_mode::rail::Tool;

const SIZE: egui::Vec2 = vec2(900.0, 1100.0);

fn harness<'a>(studio: Studio) -> Harness<'a, Studio> {
    let mut h = Harness::builder()
        .with_size(SIZE)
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

fn of_kind(studio: &Studio, kind: &str) -> Vec<ThingId> {
    studio.scene.order.iter().copied().filter(|id| studio.scene.things[id].kind == kind).collect()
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

#[test]
fn the_rail_has_the_light_tools() {
    let h = harness(light_studio());
    for tool in ["Select", "Light", "Glass", "Mirror", "Filter", "Screen", "Volume", "Pen"] {
        assert!(h.query_all_by_label(tool).next().is_some(), "{tool} is on the rail");
    }
    for tool in ["Carve", "Pour", "Spout"] {
        assert!(h.query_all_by_label(tool).next().is_none(), "{tool} is not a Light scene's");
    }
}

#[test]
fn a_click_with_a_tool_adds_its_chips_thing() {
    let mut studio = light_studio();
    studio.water_stage.tool = Tool::Light;
    let mut h = harness(studio);
    // Its chip picked on the strip.
    h.get_by_label("Green laser").click();
    h.run();
    assert_eq!(h.state().light_stage.picked(Shelf::Light).id, "green_laser");
    let at = view(&h).to_screen(Vec2::new(-300.0, -600.0));
    click_at(&mut h, at);
    let s = h.state();
    let lights = of_kind(s, SOURCE);
    assert_eq!(lights.len(), 2);
    let laser = &s.scene.things[&lights[1]];
    assert_eq!(laser.name, "Green laser");
    assert!(laser.transform.position.distance(Vec2::new(-300.0, -600.0)) < 2.0);
    let source = SourceCard::from_params(&laser.slots[&SlotId::Source].params);
    let spectrum = SpectrumCard::from_params(&laser.slots[&SlotId::Spectrum].params);
    assert_eq!((source.kind, source.width, spectrum.colour), (SourceKind::Laser, 2.0, LightColour::GreenLaser));
    assert_eq!(s.selection.primary, Some(lights[1]));
    assert_eq!(s.water_stage.tool, Tool::Select, "back to Select");
    assert!(s.light_run.setup.as_ref().is_some_and(|setup| setup.lights.len() == 2), "the light follows");

    // A mirror and a black stop are lines of their material; a filter a coloured block; smoke is a ball.
    for (tool, chip, kind, name, form, material) in [
        (Tool::Mirror, None, PIECE, "Flat mirror", PieceForm::Line, Some(LightMaterial::Silver)),
        (Tool::Screen, Some("black_stop"), PIECE, "Black stop", PieceForm::Line, Some(LightMaterial::Black)),
        (Tool::Filter, Some("blue_filter"), PIECE, "Blue", PieceForm::Block, Some(LightMaterial::Acrylic)),
        (Tool::Volume, None, VOLUME, "Smoke patch", PieceForm::Ball, None),
    ] {
        h.state_mut().water_stage.tool = tool;
        if let Some(chip) = chip {
            h.state_mut().light_stage.pick(chip);
        }
        h.run();
        let at = view(&h).to_screen(Vec2::new(200.0, 500.0));
        click_at(&mut h, at);
        let s = h.state();
        let id = *of_kind(s, kind).last().unwrap();
        let thing = &s.scene.things[&id];
        assert_eq!(thing.name, name);
        assert_eq!(ShapeCard::from_params(&thing.slots[&SlotId::Form].params).form, form, "{name}");
        if let Some(m) = material {
            assert_eq!(MaterialCard::from_params(&thing.slots[&SlotId::Material].params).kind, m, "{name}");
        }
        // (Moved off, so the next click lands on the table.)
        h.state_mut().scene.things.get_mut(&id).unwrap().transform.position = Vec2::new(-400.0, 800.0);
        h.run();
    }
    let filter = of_kind(h.state(), PIECE).into_iter().find(|id| h.state().scene.things[id].name == "Blue").unwrap();
    let card = MaterialCard::from_params(&h.state().scene.things[&filter].slots[&SlotId::Material].params);
    assert_eq!(card.colour, GlassColour::Blue);
}

#[test]
fn every_chip_shows_and_a_later_one_cant_be_picked() {
    let mut studio = light_studio();
    studio.water_stage.tool = Tool::Mirror;
    let mut h = harness(studio);
    for ready in palette::shelf(Shelf::Mirror) {
        assert!(h.query_all_by_label(ready.name).next().is_some(), "{} shows", ready.name);
    }
    h.get_by_label("CD").click();
    h.run();
    assert_eq!(h.state().light_stage.picked(Shelf::Mirror).id, "flat_mirror", "CD comes in part 8");
    h.get_by_label("Half mirror").click();
    h.run();
    assert_eq!(h.state().light_stage.picked(Shelf::Mirror).id, "half_mirror");
}

/// Presses Enter on the stage.
fn key(h: &mut Harness<Studio>, key: egui::Key) {
    h.key_press(key);
    h.run();
}

#[test]
fn the_pen_makes_an_open_mirror_and_closed_glass() {
    let mut studio = light_studio();
    studio.water_stage.tool = Tool::Pen;
    let mut h = harness(studio);
    let v = view(&h);
    // Two points and Enter: an open mirror.
    for p in [Vec2::new(-300.0, -700.0), Vec2::new(-100.0, -600.0)] {
        click_at(&mut h, v.to_screen(p));
    }
    assert_eq!(h.state().light_stage.pen.points.len(), 2);
    key(&mut h, egui::Key::Enter);
    let s = h.state();
    let mirror = *of_kind(s, PIECE).last().unwrap();
    let thing = &s.scene.things[&mirror];
    assert_eq!(thing.name, "Pen mirror");
    let shape = ShapeCard::from_params(&thing.slots[&SlotId::Form].params);
    assert_eq!((shape.form, shape.closed, shape.points.len()), (PieceForm::Pen, false, 2));
    assert_eq!(MaterialCard::from_params(&thing.slots[&SlotId::Material].params).kind, LightMaterial::Silver);
    assert!(thing.transform.position.distance(Vec2::new(-200.0, -650.0)) < 2.0, "placed at its middle");
    assert_eq!(s.water_stage.tool, Tool::Select);

    // Three points and a click on the first: closed glass, curved when asked.
    h.state_mut().water_stage.tool = Tool::Pen;
    h.state_mut().light_stage.pen.curved = true;
    h.run();
    let corners = [Vec2::new(100.0, 500.0), Vec2::new(300.0, 500.0), Vec2::new(200.0, 700.0)];
    for p in corners {
        click_at(&mut h, v.to_screen(p));
    }
    click_at(&mut h, v.to_screen(corners[0]));
    let s = h.state();
    let glass = *of_kind(s, PIECE).last().unwrap();
    assert_ne!(glass, mirror);
    let thing = &s.scene.things[&glass];
    let shape = ShapeCard::from_params(&thing.slots[&SlotId::Form].params);
    assert_eq!((shape.form, shape.closed, shape.curved, shape.points.len()), (PieceForm::Pen, true, true, 3));
    assert!(MaterialCard::from_params(&thing.slots[&SlotId::Material].params).kind.glassy());
    assert!(s.light_run.setup.as_ref().unwrap().pieces.contains(&glass), "the light meets it");

    // Escape drops a shape half drawn.
    h.state_mut().water_stage.tool = Tool::Pen;
    h.run();
    click_at(&mut h, v.to_screen(Vec2::new(0.0, 800.0)));
    key(&mut h, egui::Key::Escape);
    assert!(h.state().light_stage.pen.points.is_empty());
    assert_eq!(of_kind(h.state(), PIECE).len(), 3, "nothing made");
}

#[test]
fn the_pen_makes_a_word_in_glass() {
    let mut studio = light_studio();
    studio.water_stage.tool = Tool::Pen;
    studio.light_stage.pen.word_mode = true;
    studio.light_stage.pen.word = "Hi".into();
    let mut h = harness(studio);
    let at = view(&h).to_screen(Vec2::new(0.0, 600.0));
    click_at(&mut h, at);
    let s = h.state();
    let folder = s.selection.primary.unwrap();
    assert_eq!(s.scene.things[&folder].name, "Hi");
    let letters: Vec<&str> = s
        .scene
        .order
        .iter()
        .filter(|id| s.scene.things[id].parent == Some(folder))
        .map(|id| s.scene.things[id].name.as_str())
        .collect();
    assert_eq!(letters, ["H", "i"]);
    // An empty word makes nothing and says so.
    h.state_mut().water_stage.tool = Tool::Pen;
    h.state_mut().light_stage.pen.word = "  ".into();
    h.run();
    let at = view(&h).to_screen(Vec2::new(0.0, 300.0));
    click_at(&mut h, at);
    assert_eq!(h.state().status, super::pen::NO_WORD);
}

#[test]
fn the_turn_and_size_dots_turn_and_size_a_piece() {
    let mut studio = light_studio();
    let prism = of_kind(&studio, PIECE)[0];
    studio.selection.set(prism);
    let mut h = harness(studio);
    let v = view(&h);
    let helpers = super::tools::helpers(h.state());
    let h_prism = helpers.iter().find(|x| x.id == prism).unwrap();
    let (turn, size) = h_prism.handles(&v);
    let middle = h_prism.screen_box(&v).center();
    // A quarter turn round its middle: from straight above to the right.
    let reach = turn.distance(middle);
    drag(&mut h, turn, middle + vec2(reach, -2.0));
    let rotation = h.state().scene.things[&prism].transform.rotation;
    assert!((rotation - std::f32::consts::FRAC_PI_2).abs() < 1e-4, "15° steps: {rotation}");
    // The size dot twice as far from the middle: twice the size.
    let before = ShapeCard::from_params(&h.state().scene.things[&prism].slots[&SlotId::Form].params).size;
    let helpers = super::tools::helpers(h.state());
    let turned = helpers.iter().find(|x| x.id == prism).unwrap();
    assert_ne!(Some(turned.handles(&v).1.unwrap()), size, "its box turned with it");
    let (middle, size) = (turned.screen_box(&v).center(), turned.handles(&v).1.unwrap());
    drag(&mut h, size, middle + (size - middle) * 2.0);
    let after = ShapeCard::from_params(&h.state().scene.things[&prism].slots[&SlotId::Form].params).size;
    assert!((after / before - 2.0).abs() < 0.05, "{before} -> {after}");
}

#[test]
fn a_locked_thing_cant_be_picked_on_the_stage() {
    let mut studio = light_studio();
    let prism = of_kind(&studio, PIECE)[0];
    studio.scene.things.get_mut(&prism).unwrap().locked = true;
    studio.scene_changed();
    let mut h = harness(studio);
    let v = view(&h);
    click_at(&mut h, v.to_screen(Vec2::new(0.0, 20.0)));
    assert_eq!(h.state().selection.primary, None, "the click passes it by");
    drag(&mut h, v.to_screen(Vec2::new(0.0, 20.0)), v.to_screen(Vec2::new(100.0, 120.0)));
    assert_eq!(h.state().scene.things[&prism].transform.position, Vec2::ZERO, "nor can it be dragged");
}

#[test]
fn select_shows_its_switches_and_arranging() {
    let mut studio = light_studio();
    let things: Vec<ThingId> = studio
        .scene
        .order
        .iter()
        .copied()
        .skip(1)
        .filter(|id| bpe_kit::things::light_table::on_table(&studio.scene.things[id].kind))
        .collect();
    studio.selection.set(things[0]);
    let mut h = harness(studio);
    for switch in ["Probe", "Aim guide"] {
        assert!(h.query_all_by_label(switch).next().is_some(), "{switch}");
    }
    assert!(h.query_all_by_label("Align").next().is_none(), "one picked: nothing to align");
    h.get_by_label("Aim guide").click();
    h.run();
    assert!(h.state().light_stage.aim_off);
    h.state_mut().selection.toggle(things[1]);
    h.run();
    assert!(h.query_all_by_label("Align").next().is_some());
}

#[test]
fn the_aim_guide_follows_the_picked_light_or_the_piece_it_meets() {
    let mut studio = light_studio();
    let (beam, prism) = (of_kind(&studio, SOURCE)[0], of_kind(&studio, PIECE)[0]);
    assert!(super::tools::aim_lines(&studio).is_empty(), "nothing picked");
    studio.selection.set(beam);
    let lines = super::tools::aim_lines(&studio);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].len() >= 3, "it bends at the prism's faces: {:?}", lines[0]);
    studio.selection.set(prism);
    assert_eq!(super::tools::aim_lines(&studio).len(), 1, "the beam meets the prism");
}

#[test]
fn arrows_nudge_and_brackets_turn_the_picked_things() {
    let mut studio = light_studio();
    let prism = of_kind(&studio, PIECE)[0];
    studio.selection.set(prism);
    let mut h = Harness::builder().with_size(SIZE).build_ui_state(
        |ui, studio: &mut Studio| {
            let before = studio.scene.clone();
            studio.shortcuts(&ui.ctx().clone());
            studio.record_frame(before);
        },
        studio,
    );
    h.key_press(egui::Key::ArrowRight);
    h.run();
    h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowDown);
    h.run();
    h.key_press(egui::Key::CloseBracket);
    h.run();
    let t = h.state().scene.things[&prism].transform;
    assert_eq!(t.position, Vec2::new(1.0, 10.0));
    assert!((t.rotation - 15f32.to_radians()).abs() < 1e-6);
}

#[test]
fn a_duplicated_light_thing_shows_beside_its_original() {
    let mut studio = light_studio();
    let prism = of_kind(&studio, PIECE)[0];
    studio.selection.set(prism);
    assert!(studio.duplicate_selection());
    let copy = studio.selection.primary.unwrap();
    assert_ne!(copy, prism);
    let shift = studio.scene.things[&copy].transform.position - studio.scene.things[&prism].transform.position;
    assert_eq!(shift, super::arrange::PASTE_SHIFT);
}

#[test]
fn select_picks_and_drags_a_piece() {
    let mut h = harness(light_studio());
    let prism = of_kind(h.state(), PIECE)[0];
    let beam = of_kind(h.state(), SOURCE)[0];
    // A click inside the prism picks it, a click on the beam's marker the beam, an empty click nothing.
    let v = view(&h);
    click_at(&mut h, v.to_screen(Vec2::new(0.0, 20.0)));
    assert_eq!(h.state().selection.primary, Some(prism));
    click_at(&mut h, v.to_screen(Vec2::new(-480.0, 192.0)));
    assert_eq!(h.state().selection.primary, Some(beam));
    click_at(&mut h, v.to_screen(Vec2::new(300.0, -800.0)));
    assert_eq!(h.state().selection.primary, None);
    // A drag moves the prism, and the light follows the scene.
    let print = h.state().light_run.setup.as_ref().unwrap().print;
    drag(&mut h, v.to_screen(Vec2::new(0.0, 20.0)), v.to_screen(Vec2::new(100.0, 120.0)));
    let s = h.state();
    let moved = s.scene.things[&prism].transform.position;
    assert!(moved.distance(Vec2::new(100.0, 100.0)) < 3.0, "{moved}");
    assert_ne!(s.light_run.setup.as_ref().unwrap().print, print);
    assert!(s.unsaved());
}

#[test]
fn a_noted_piece_shows_its_note() {
    let mut studio = light_studio();
    let prism = of_kind(&studio, PIECE)[0];
    let card = studio.scene.things.get_mut(&prism).unwrap().slots.get_mut(&SlotId::Form).unwrap();
    card.params.set("form", Value::Choice("line".into()));
    studio.scene_changed();
    studio.selection.set(prism);
    let h = harness(studio);
    assert!(h.query_all_by_label(LINE_SEE_THROUGH).next().is_some(), "the strip says why it is left out");
    assert_eq!(h.state().light_run.setup.as_ref().unwrap().note_for(prism), Some(LINE_SEE_THROUGH));
}

#[test]
fn a_ring_and_a_slit_keep_their_loops() {
    let mut studio = light_studio();
    let prism = of_kind(&studio, PIECE)[0];
    let card = studio.scene.things.get_mut(&prism).unwrap().slots.get_mut(&SlotId::Form).unwrap();
    card.params.set("form", Value::Choice("ring".into()));
    studio.scene_changed();
    let helpers = super::tools::helpers(&studio);
    let ring = helpers.iter().find(|h| h.id == prism).unwrap();
    assert_eq!(ring.outline.as_ref().unwrap().0.len(), 2, "outer and inner circles apart");
    let v = CourseView::fit(eframe::egui::Rect::from_min_size(Pos2::ZERO, SIZE), bpe_kit::modules::water::SCREEN);
    assert_eq!(super::tools::thing_at(&helpers, &v, v.to_screen(Vec2::ZERO)), None, "the ring's hole is empty");
}

#[test]
fn an_outline_edit_shows_at_once() {
    let mut studio = light_studio();
    let prism = of_kind(&studio, PIECE)[0];
    assert!(studio.light_run.setup.as_ref().unwrap().overlays.iter().all(|o| o.width == 0.0));
    let card = studio.scene.things.get_mut(&prism).unwrap().slots.get_mut(&SlotId::PieceLook).unwrap();
    card.params.set("outline", Value::Choice("thick".into()));
    studio.scene_changed();
    let overlays = &studio.light_run.setup.as_ref().unwrap().overlays;
    assert!(overlays.iter().any(|o| o.thing == prism && o.width > 0.0), "{overlays:?}");
}

#[test]
fn the_helpers_follow_the_scene() {
    let studio = light_studio();
    let helpers = super::tools::helpers(&studio);
    assert_eq!(helpers.len(), 2);
    let (loops, closed) = helpers[1].outline.clone().expect("a prism's outline");
    assert_eq!(loops.len(), 1, "one loop");
    let points = &loops[0];
    assert!(closed && (3..=4).contains(&points.len()), "{points:?}");
    // The prism's top corner is up the screen (y down): side 260, so 150 above its middle.
    assert!(points.iter().any(|p| p.distance(Vec2::new(0.0, -260.0 / 3f32.sqrt())) < 0.5), "{points:?}");
}
