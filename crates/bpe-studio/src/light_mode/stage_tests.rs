//! The Light stage (Light mode part 2, Task 7): the rail, the chips, placing things, Select's pick and drag, the
//! Preview switch and the notes.

use bpe_core::{Settings, SlotId, ThingId, Value};
use bpe_kit::modules::light_table::{
    LightMaterial, MaterialCard, PieceForm, ShapeCard, SourceCard, SourceKind, SpectrumCard,
};
use bpe_kit::things::light_table::{LINE_SEE_THROUGH, PIECE, SOURCE, VOLUME};
use eframe::egui::{self, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use glam::Vec2;

use super::LightChip;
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
    for tool in ["Select", "Light", "Glass", "Mirror", "Screen", "Volume"] {
        assert!(h.query_all_by_label(tool).next().is_some(), "{tool} is on the rail");
    }
    for tool in ["Carve", "Pen", "Pour", "Spout"] {
        assert!(h.query_all_by_label(tool).next().is_none(), "{tool} is not a Light scene's");
    }
}

#[test]
fn a_click_with_a_tool_adds_its_chips_thing() {
    let mut studio = light_studio();
    studio.water_stage.tool = Tool::Light;
    studio.light_stage.light = LightChip::GreenLaser;
    let mut h = harness(studio);
    assert!(h.query_all_by_label("Green laser").next().is_some(), "the chips show");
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
    assert_eq!((source.kind, source.width, spectrum.nm), (SourceKind::Laser, 2.0, 532.0));
    assert_eq!(s.selection.primary, Some(lights[1]));
    assert_eq!(s.water_stage.tool, Tool::Select, "back to Select");
    assert!(s.light_run.setup.as_ref().is_some_and(|setup| setup.lights.len() == 2), "the light follows");

    // A mirror and a black stop are lines of their material; smoke is a ball.
    for (tool, kind, name, form, material) in [
        (Tool::Mirror, PIECE, "Flat mirror", PieceForm::Line, Some(LightMaterial::Mirror)),
        (Tool::Screen, PIECE, "Black stop", PieceForm::Line, Some(LightMaterial::Black)),
        (Tool::Volume, VOLUME, "Smoke patch", PieceForm::Ball, None),
    ] {
        h.state_mut().water_stage.tool = tool;
        h.state_mut().light_stage.screen = super::ScreenChip::BlackStop;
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
fn the_helpers_follow_the_scene() {
    let studio = light_studio();
    let helpers = super::tools::helpers(&studio);
    assert_eq!(helpers.len(), 2);
    let (points, closed) = helpers[1].outline.clone().expect("a prism's outline");
    assert!(closed && points.len() == 3, "{points:?}");
    // The prism's top corner is up the screen (y down): side 260, so 150 above its middle.
    assert!(points.iter().any(|p| p.distance(Vec2::new(0.0, -260.0 / 3f32.sqrt())) < 0.5), "{points:?}");
}
