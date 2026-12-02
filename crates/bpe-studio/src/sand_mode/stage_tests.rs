//! The Sand stage's tools (Sand S2, Task 9): the rail, placing Spouts and Fills, their handles, and the
//! course tools changing a Sand scene's course.

use bpe_core::{Settings, SlotId, Target, ThingId, Value};
use bpe_kit::modules::sand::{FillCard, FillShape, SpoutCard};
use bpe_kit::things::sand::{FILL, SAND, SPOUT};
use bpe_kit::things::water::draft::card_at;
use eframe::egui::{self, Pos2, accesskit::Role, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use glam::Vec2;

use crate::app::Studio;
use crate::style;
use crate::water_mode::course_view::CourseView;
use crate::water_mode::place_handles::{MOUTH_OFF, SPEED_PER_PT};
use crate::water_mode::rail::Tool;
use crate::water_mode::stage::MARKER_R;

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

fn sand_studio() -> Studio {
    let mut studio = Studio::headless_sand();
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

/// Presses at the first point, moves through the rest and lets go at the last.
fn drag_through(h: &mut Harness<Studio>, points: &[Pos2]) {
    let from = points[0];
    h.hover_at(from);
    h.step();
    button(h, from, true);
    for pair in points.windows(2) {
        for k in 1..=4 {
            h.event(egui::Event::PointerMoved(pair[0] + (pair[1] - pair[0]) * (k as f32 / 4.0)));
            h.step();
        }
    }
    button(h, *points.last().unwrap(), false);
    h.run();
}

fn card<T: Settings>(h: &Harness<Studio>, id: ThingId) -> T {
    let s = h.state();
    card_at(&s.scene, &s.resolved, id, s.time).expect("its card")
}

fn way(deg: f32) -> egui::Vec2 {
    let (sin, cos) = deg.to_radians().sin_cos();
    vec2(cos, sin)
}

#[test]
fn the_sand_rail_has_the_course_tools_and_spout_and_fill() {
    let mut h = harness(sand_studio());
    let mut last = f32::MIN;
    for tool in Tool::SAND {
        let node = h.get_by_role_and_label(Role::Button, tool.name());
        assert!(node.rect().min.y > last, "{} is below the tool before it", tool.name());
        last = node.rect().min.y;
    }
    for water_only in [Tool::Pour, Tool::Drain, Tool::Lamp, Tool::Force, Tool::CameraPath] {
        assert!(h.query_by_role_and_label(Role::Button, water_only.name()).is_none(), "{}", water_only.name());
    }
    h.get_by_role_and_label(Role::Button, "Fill").click();
    h.run();
    assert_eq!(h.state().water_stage.tool, Tool::Fill);
    assert!(h.query_by_label(Tool::Fill.hint()).is_some(), "the strip says what it does");
    // The draft's grains at the strip's end.
    assert!(h.query_by_label("Draft, grains 3 times bigger, Auto").is_some());
}

#[test]
fn a_click_with_spout_places_a_spout_pouring_the_first_sand() {
    let mut studio = sand_studio();
    // (No Sand at all: the first Spout brings one.)
    for id in of_kind(&studio, SAND) {
        studio.scene.remove_thing(id).unwrap();
    }
    studio.scene_changed();
    studio.water_stage.tool = Tool::Spout;
    let mut h = harness(studio);
    let place = Vec2::new(100.0, -300.0);
    let at = view(&h).to_screen(place);
    click_at(&mut h, at);
    let s = h.state();
    let spouts = of_kind(s, SPOUT);
    assert_eq!(spouts.len(), 2, "one more Spout");
    let spout = spouts[1];
    assert!((s.scene.things[&spout].transform.position - place).length() < 0.5);
    assert_eq!(s.selection.primary, Some(spout), "picked");
    assert_eq!(s.water_stage.tool, Tool::Select, "back to Select");
    let c: SpoutCard = card(&h, spout);
    assert_eq!(c.sand, Target::Kind(SAND.into()), "pours the first Sand");
    assert_eq!(of_kind(h.state(), SAND).len(), 1, "a Sand came with it");
}

#[test]
fn a_click_with_fill_places_a_box_and_a_drag_draws_an_area() {
    let mut studio = sand_studio();
    studio.water_stage.tool = Tool::Fill;
    let mut h = harness(studio);
    let v = view(&h);
    click_at(&mut h, v.to_screen(Vec2::new(0.0, 500.0)));
    let fills = of_kind(h.state(), FILL);
    assert_eq!(fills.len(), 1);
    let c: FillCard = card(&h, fills[0]);
    assert_eq!(c.shape, FillShape::Box);
    // A drag round an area: a Fill of that outline at the press.
    h.state_mut().water_stage.tool = Tool::Fill;
    h.run();
    let press = Vec2::new(-200.0, 300.0);
    let corners = [press, Vec2::new(200.0, 300.0), Vec2::new(200.0, 600.0), Vec2::new(-200.0, 600.0)];
    let points: Vec<Pos2> = corners.iter().map(|p| v.to_screen(*p)).collect();
    drag_through(&mut h, &points);
    let fills = of_kind(h.state(), FILL);
    assert_eq!(fills.len(), 2, "a second Fill");
    let drawn = fills[1];
    assert!((h.state().scene.things[&drawn].transform.position - press).length() < 1.0, "at the press");
    let c: FillCard = card(&h, drawn);
    assert_eq!(c.shape, FillShape::Drawn);
    assert!(c.area.len() >= 3, "{:?}", c.area);
    assert!(c.area[0] == [0.0, 0.0], "relative to the press: {:?}", c.area[0]);
    let far = c.area.iter().map(|p| Vec2::from(*p)).fold(Vec2::ZERO, |a, p| a.max(p));
    assert!((far - Vec2::new(400.0, 300.0)).length() < 30.0, "reaches the far corner: {far}");
}

/// The stage with the scene's Spout picked and Select in hand.
fn spout_picked() -> (Harness<'static, Studio>, ThingId) {
    let mut studio = sand_studio();
    let spout = of_kind(&studio, SPOUT)[0];
    studio.selection.set(spout);
    (harness(studio), spout)
}

#[test]
fn the_spouts_tip_aims_and_its_mouth_sizes() {
    let (mut h, spout) = spout_picked();
    let place = h.state().scene.things[&spout].transform.position;
    let at = view(&h).to_screen(place);
    let c: SpoutCard = card(&h, spout);
    let tip = at + way(c.aim) * (MARKER_R + (c.speed / SPEED_PER_PT).max(12.0));
    drag_through(&mut h, &[tip, at + way(0.0) * (MARKER_R + 80.0)]);
    let c: SpoutCard = card(&h, spout);
    assert!(c.aim.abs() < 1.0, "aimed right: {}", c.aim);
    assert_eq!(c.speed, 600.0, "80 points: 600 px/s");
    // Its mouth's end: its Width.
    let scale = view(&h).scale();
    let mouth = at + way(c.aim) * MOUTH_OFF;
    let end = mouth + way(c.aim).rot90() * (c.width * scale / 2.0).max(6.0);
    let wider = mouth + way(c.aim).rot90() * (100.0 * scale / 2.0);
    drag_through(&mut h, &[end, wider]);
    let c: SpoutCard = card(&h, spout);
    assert!((c.width - 100.0).abs() <= 2.0, "100 px wide: {}", c.width);
}

#[test]
fn the_fill_corner_sizes_the_box() {
    let mut studio = sand_studio();
    let kit = studio.kit.clone();
    let fill = bpe_kit::add_thing(&mut studio.scene, &kit.registry, FILL, ThingId::ROOT).unwrap();
    let place = Vec2::new(0.0, 400.0);
    studio.scene.things.get_mut(&fill).unwrap().transform.position = place;
    let size = bpe_core::Address::on(fill, SlotId::Main, "fill_size");
    studio.scene.set_at(&kit.registry, &size, Value::Vec2([300.0, 200.0])).unwrap();
    studio.scene_changed();
    studio.selection.set(fill);
    let mut h = harness(studio);
    let (at, scale) = (view(&h).to_screen(place), view(&h).scale());
    drag_through(&mut h, &[at + vec2(150.0, 100.0) * scale, at + vec2(200.0, 150.0) * scale]);
    let size = card::<FillCard>(&h, fill).fill_size;
    assert!((size - Vec2::new(400.0, 300.0)).length() < 1.0, "symmetric about its place: {size}");
}

#[test]
fn carving_in_a_sand_scene_changes_its_course() {
    let mut studio = sand_studio();
    studio.water_stage.tool = Tool::Carve;
    let mut h = harness(studio);
    let before = h.state().sand_run.setup.as_ref().unwrap().print;
    let v = view(&h);
    drag_through(&mut h, &[v.to_screen(Vec2::new(-300.0, 920.0)), v.to_screen(Vec2::new(300.0, 920.0))]);
    let s = h.state();
    assert_eq!(bpe_kit::things::water::carving_of(&s.scene).list.len(), 2, "a stroke went on");
    assert_ne!(s.sand_run.setup.as_ref().unwrap().print, before, "the draft starts over with the new course");
}

#[test]
fn water_stage_tools_are_unchanged() {
    use bpe_core::SimKind;
    assert_eq!(Tool::of(SimKind::Water), &Tool::ALL);
    assert_eq!(Tool::ALL.len(), 9);
    assert!(!Tool::ALL.contains(&Tool::Spout) && !Tool::ALL.contains(&Tool::Fill));
}
