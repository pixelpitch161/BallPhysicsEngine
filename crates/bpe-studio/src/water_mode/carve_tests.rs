//! Tests of the Carve tool's shapes and helpers (water fixes R2): Box, Oval, Polygon, Lasso, Fill
//! area, the Helpers menu (Mirror, Working light, Smooth all, the clears) and the strip.

use super::carve_shapes::shape_so_far;
use super::carve_tool::{CarveTool, FILL_AREA_LINE, working_light};
use super::rail::Tool;
use super::tests::{button, click_at, drag, harness, view, water_studio};
use crate::app::Studio;
use bpe_core::{SlotId, Stroke, Strokes, Value};
use bpe_kit::modules::water::carve_shapes::{box_stroke, course_outline, mirrored, outline_stroke, oval_stroke};
use bpe_kit::modules::water::{CarveMask, SCREEN};
use bpe_kit::things::water;
use bpe_water::draw::look::{Lamp, LightLook, Look, Quality};
use eframe::egui::{self, Pos2, accesskit::Role};
use egui_kittest::{Harness, kittest::Queryable};
use glam::Vec2;

fn carving(studio: &Studio) -> Vec<Stroke> {
    water::carving_of(&studio.scene).list
}

/// A water studio whose course is carved with `list`.
fn carved_studio(list: Vec<Stroke>) -> Studio {
    let mut studio = water_studio();
    let course = water::course_of(&studio.scene).unwrap();
    let card = studio.scene.things.get_mut(&course).unwrap().slots.get_mut(&SlotId::Form).unwrap();
    card.params.set("carved", Value::Strokes(Strokes { list }));
    studio.scene_changed();
    studio
}

/// The stage with Carve in hand and `tool` picked on its strip.
fn carve_with<'a>(studio: Studio, tool: CarveTool) -> Harness<'a, Studio> {
    let mut h = harness(studio);
    h.get_by_role_and_label(Role::Button, "Carve").click();
    h.run();
    h.get_by_role_and_label(Role::Button, tool.name()).click();
    h.run();
    assert_eq!((h.state().water_stage.tool, h.state().water_stage.brush.tool), (Tool::Carve, tool));
    h
}

/// Long enough that the next click isn't a double-click.
fn wait(h: &mut Harness<Studio>) {
    for _ in 0..30 {
        h.step();
    }
}

/// Presses at the first of `path`, moves through the rest and lets go, with `modifiers` held.
fn drag_through(h: &mut Harness<Studio>, path: &[Pos2], modifiers: egui::Modifiers) {
    let button = egui::PointerButton::Primary;
    h.hover_at(path[0]);
    h.step();
    h.event(egui::Event::ModifiersChanged(modifiers));
    h.event(egui::Event::PointerButton { pos: path[0], button, pressed: true, modifiers });
    h.step();
    for (a, b) in path.iter().zip(&path[1..]) {
        for k in 1..=6 {
            h.event(egui::Event::PointerMoved(*a + (*b - *a) * (k as f32 / 6.0)));
            h.step();
        }
    }
    let end = *path.last().unwrap();
    h.event(egui::Event::PointerButton { pos: end, button, pressed: false, modifiers });
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run();
}

/// A drag in world points, with `modifiers` held.
fn drag_world(h: &mut Harness<Studio>, from: Vec2, to: Vec2, modifiers: egui::Modifiers) {
    let v = view(h);
    drag_through(h, &[v.to_screen(from), v.to_screen(to)], modifiers);
}

/// A click at world point `at` after a pause (so clicks in a row aren't double-clicks).
fn click_world(h: &mut Harness<Studio>, at: Vec2) {
    wait(h);
    let v = view(h);
    click_at(h, v.to_screen(at));
}

fn double_click_world(h: &mut Harness<Studio>, at: Vec2) {
    wait(h);
    let at = view(h).to_screen(at);
    h.hover_at(at);
    h.step();
    for _ in 0..2 {
        button(h, at, true);
        button(h, at, false);
    }
    h.run();
}

/// `a` and `b` are the same stroke, their points within a hundredth of a pixel.
fn same(a: &Stroke, b: &Stroke) {
    let points = |s: &Stroke| Stroke { points: Vec::new(), ..s.clone() };
    assert_eq!(points(a), points(b));
    assert_eq!(a.points.len(), b.points.len(), "{:?} {:?}", a.points, b.points);
    for (p, q) in a.points.iter().zip(&b.points) {
        assert!(Vec2::from(*p).distance(Vec2::from(*q)) < 0.01, "{p:?} {q:?}");
    }
}

fn mask(strokes: &[Stroke]) -> CarveMask {
    CarveMask::build(SCREEN, &Strokes { list: strokes.to_vec() })
}

#[test]
fn each_tool_is_on_the_strip_with_its_own_settings() {
    let mut h = carve_with(water_studio(), CarveTool::Brush);
    for words in ["Size", "Hardness", "Fill", "Square", "Straight", "Smooth", "Helpers…"] {
        assert!(h.query_by_label(words).is_some(), "{words}");
    }
    for tool in CarveTool::ALL {
        h.get_by_role_and_label(Role::Button, tool.name()).click();
        h.run();
        assert_eq!(h.state().water_stage.brush.tool, tool);
        let has = |h: &Harness<Studio>, words: &str| h.query_by_label(words).is_some();
        assert_eq!(has(&h, "Size"), tool == CarveTool::Brush, "{tool:?}");
        assert_eq!(has(&h, "Corner"), tool == CarveTool::Box, "{tool:?}");
        assert_eq!(has(&h, "Fill"), tool != CarveTool::FillArea, "{tool:?}");
        assert_eq!(has(&h, FILL_AREA_LINE), tool == CarveTool::FillArea, "{tool:?}");
    }
}

#[test]
fn a_box_drag_digs_one_box_as_one_undo_step() {
    let mut h = carve_with(water_studio(), CarveTool::Box);
    let (a, b) = (Vec2::new(-200.0, -300.0), Vec2::new(100.0, 200.0));
    drag_world(&mut h, a, b, egui::Modifiers::NONE);
    let strokes = carving(h.state());
    assert_eq!(strokes.len(), 1);
    same(&strokes[0], &box_stroke(a, b, 0.0, false));
    assert!(h.state().water_stage.painting.is_none());
    assert!(h.state_mut().undo());
    assert!(carving(h.state()).is_empty(), "one undo step");
    // Shift makes it square, Alt fills, the Corner rounds it.
    h.state_mut().water_stage.brush.corner = 40.0;
    let shift_alt = egui::Modifiers { alt: true, shift: true, ..Default::default() };
    drag_world(&mut h, Vec2::ZERO, Vec2::new(200.0, -100.0), shift_alt);
    let s = carving(h.state()).pop().unwrap();
    same(&s, &box_stroke(Vec2::ZERO, Vec2::new(200.0, -200.0), 40.0, true));
    assert!(s.erase && s.size == 40.0);
}

#[test]
fn a_box_lands_on_the_grid_and_a_tiny_one_carves_nothing() {
    let mut studio = water_studio();
    studio.grid.snap = true;
    studio.grid.spacing = 60.0;
    let mut h = carve_with(studio, CarveTool::Box);
    drag_world(&mut h, Vec2::new(-190.0, -310.0), Vec2::new(110.0, 190.0), egui::Modifiers::NONE);
    same(&carving(h.state())[0], &box_stroke(Vec2::new(-180.0, -300.0), Vec2::new(120.0, 180.0), 0.0, false));
    // Alt doesn't hold the grid off in Carve: it fills.
    drag_world(&mut h, Vec2::new(10.0, 10.0), Vec2::new(25.0, 20.0), egui::Modifiers::ALT);
    assert_eq!(carving(h.state()).len(), 1, "both corners on one grid point");
}

#[test]
fn an_oval_drag_digs_an_oval_and_shift_a_circle() {
    let mut h = carve_with(water_studio(), CarveTool::Oval);
    let (a, b) = (Vec2::new(-200.0, -100.0), Vec2::new(200.0, 100.0));
    drag_world(&mut h, a, b, egui::Modifiers::NONE);
    same(&carving(h.state())[0], &oval_stroke(a, b, false));
    drag_world(&mut h, Vec2::new(0.0, 300.0), Vec2::new(150.0, 350.0), egui::Modifiers::SHIFT);
    same(&carving(h.state())[1], &oval_stroke(Vec2::new(0.0, 300.0), Vec2::new(150.0, 450.0), false));
}

#[test]
fn a_polygon_ends_on_a_double_click_enter_or_its_first_corner() {
    let corners = [Vec2::new(-200.0, -200.0), Vec2::new(200.0, -150.0), Vec2::new(0.0, 250.0)];
    let want = outline_stroke(&corners, 0.0, false);
    // A double-click: its first click is the last corner.
    let mut h = carve_with(water_studio(), CarveTool::Polygon);
    click_world(&mut h, corners[0]);
    click_world(&mut h, corners[1]);
    assert!(carving(h.state()).is_empty(), "not yet");
    double_click_world(&mut h, corners[2]);
    assert_eq!(carving(h.state()).len(), 1);
    same(&carving(h.state())[0], &want);
    assert!(h.state().water_stage.painting.is_none());
    assert!(h.state_mut().undo());
    assert!(carving(h.state()).is_empty(), "one undo step");
    // Enter.
    for p in corners {
        click_world(&mut h, p);
    }
    assert_eq!(shape_so_far(h.state()).len(), 1, "the preview carves it already");
    h.key_press(egui::Key::Enter);
    h.run();
    same(&carving(h.state())[0], &want);
    // A click on the first corner.
    h.state_mut().undo();
    for p in corners.into_iter().chain([corners[0] + Vec2::new(2.0, 1.0)]) {
        click_world(&mut h, p);
    }
    same(&carving(h.state())[0], &want);
}

#[test]
fn escape_drops_a_polygon_and_two_corners_carve_nothing() {
    let mut h = carve_with(water_studio(), CarveTool::Polygon);
    click_world(&mut h, Vec2::new(-200.0, 0.0));
    click_world(&mut h, Vec2::new(200.0, 0.0));
    click_world(&mut h, Vec2::new(0.0, 200.0));
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(h.state().water_stage.painting.is_none());
    h.key_press(egui::Key::Enter);
    h.run();
    assert!(carving(h.state()).is_empty());
    click_world(&mut h, Vec2::new(-200.0, 0.0));
    double_click_world(&mut h, Vec2::new(200.0, 0.0));
    assert!(carving(h.state()).is_empty(), "two corners");
    assert!(!h.state_mut().undo(), "nothing to undo");
    // Alt at the first corner makes it Fill.
    let v = view(&h);
    wait(&mut h);
    let first = v.to_screen(Vec2::new(-200.0, 0.0));
    h.hover_at(first);
    h.step();
    let (alt, primary) = (egui::Modifiers::ALT, egui::PointerButton::Primary);
    h.event(egui::Event::ModifiersChanged(alt));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: first, button: primary, pressed, modifiers: alt });
        h.step();
    }
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run();
    click_world(&mut h, Vec2::new(200.0, 0.0));
    click_world(&mut h, Vec2::new(0.0, 200.0));
    h.key_press(egui::Key::Enter);
    h.run();
    assert!(carving(h.state())[0].erase, "Fill");
}

#[test]
fn quick_clicks_add_corners_and_a_double_click_ends_only_on_the_last() {
    let mut h = carve_with(water_studio(), CarveTool::Polygon);
    let v = view(&h);
    // Three corners clicked quickly: egui counts the later two as double-clicks, which don't end it.
    let corners = [Vec2::new(-200.0, -200.0), Vec2::new(200.0, -150.0), Vec2::new(0.0, 250.0)];
    wait(&mut h);
    for p in corners {
        let at = v.to_screen(p);
        h.hover_at(at);
        h.step();
        button(&mut h, at, true);
        button(&mut h, at, false);
    }
    h.run();
    assert!(carving(h.state()).is_empty(), "not ended");
    assert_eq!(h.state().water_stage.painting.as_ref().map(|p| p.corners.len()), Some(3));
    h.key_press(egui::Key::Enter);
    h.run();
    same(&carving(h.state())[0], &outline_stroke(&corners, 0.0, false));
}

#[test]
fn an_unfinished_polygon_follows_an_undo() {
    let mut h = carve_with(water_studio(), CarveTool::Box);
    drag_world(&mut h, Vec2::new(-100.0, -100.0), Vec2::new(100.0, 100.0), egui::Modifiers::NONE);
    assert_eq!(carving(h.state()).len(), 1);
    h.get_by_role_and_label(Role::Button, "Polygon").click();
    h.run();
    for p in [Vec2::new(200.0, 300.0), Vec2::new(400.0, 300.0), Vec2::new(300.0, 500.0)] {
        click_world(&mut h, p);
    }
    let shown = |h: &Harness<Studio>| h.state().water_stage.painting.as_ref().unwrap().mask().at(Vec2::ZERO);
    assert!(shown(&h) > 0.0, "the box shows while the polygon is made");
    assert!(h.state_mut().undo());
    h.run();
    assert!(shown(&h) < 0.0, "the box is gone from the picture too");
    h.key_press(egui::Key::Enter);
    h.run();
    assert_eq!(carving(h.state()).len(), 1, "only the polygon");
}

#[test]
fn a_lasso_digs_what_it_goes_round() {
    let mut h = carve_with(water_studio(), CarveTool::Lasso);
    let v = view(&h);
    let path: Vec<Pos2> = [(-200.0, -200.0), (200.0, -200.0), (200.0, 200.0), (-200.0, 200.0)]
        .into_iter()
        .map(|(x, y)| v.to_screen(Vec2::new(x, y)))
        .collect();
    drag_through(&mut h, &path, egui::Modifiers::NONE);
    let strokes = carving(h.state());
    assert_eq!(strokes.len(), 1);
    assert!(strokes[0].closed && !strokes[0].erase && strokes[0].points.len() > 4);
    let m = mask(&strokes);
    assert!(m.at(Vec2::ZERO) > 40.0 && m.at(Vec2::new(0.0, -260.0)) < 0.0);
    // A line there and back goes round nothing.
    drag_through(&mut h, &[path[0], path[1], path[0]], egui::Modifiers::NONE);
    assert_eq!(carving(h.state()).len(), 1);
    // Carried a quarter round past where it started, it digs what it went round with no face left
    // along the line it closed on.
    let middle = Vec2::new(0.0, 450.0);
    let past: Vec<Pos2> = (0..=30)
        .map(|i| {
            let a = std::f32::consts::TAU * 1.25 * i as f32 / 30.0;
            v.to_screen(middle + Vec2::new(a.cos(), a.sin()) * 150.0)
        })
        .collect();
    drag_through(&mut h, &past, egui::Modifiers::NONE);
    assert_eq!(carving(h.state()).len(), 2);
    let m = mask(&carving(h.state()));
    let by_the_closing_line = middle + Vec2::new(80.0, 80.0);
    assert!(m.at(by_the_closing_line) > 25.0, "{}", m.at(by_the_closing_line));
}

#[test]
fn fill_area_digs_an_island_out_then_fills_the_room() {
    let ring = vec![
        box_stroke(Vec2::splat(-300.0), Vec2::splat(300.0), 0.0, false),
        box_stroke(Vec2::splat(-150.0), Vec2::splat(150.0), 0.0, true),
    ];
    let mut h = carve_with(carved_studio(ring.clone()), CarveTool::FillArea);
    click_world(&mut h, Vec2::ZERO);
    let m = mask(&carving(h.state()));
    assert_eq!(carving(h.state()).len(), 3);
    assert!(m.at(Vec2::ZERO) > 40.0 && m.at(Vec2::new(150.0, 0.0)) > 40.0, "the island is dug out");
    assert_eq!(h.state().status, "Dug that rock out.");
    click_world(&mut h, Vec2::new(250.0, 0.0));
    let m = mask(&carving(h.state()));
    assert!(!m.any_open(), "the room is filled");
    assert!(h.state_mut().undo());
    assert_eq!(carving(h.state()).len(), 3, "one undo step each");
    assert!(h.state_mut().undo());
    // A double-click flips it once: its second click doesn't flip back the room it made.
    double_click_world(&mut h, Vec2::ZERO);
    assert_eq!(carving(h.state()).len(), 3);
    assert!(mask(&carving(h.state())).at(Vec2::new(250.0, 0.0)) > 40.0);
    // With Mirror, the rock where the mirrored click lands is dug out too (here the island again, as
    // one area).
    let islands = vec![
        box_stroke(Vec2::new(-450.0, -300.0), Vec2::new(450.0, 300.0), 0.0, false),
        box_stroke(Vec2::new(-300.0, -100.0), Vec2::new(-100.0, 100.0), 0.0, true),
        box_stroke(Vec2::new(100.0, -100.0), Vec2::new(300.0, 100.0), 0.0, true),
    ];
    let mut h = carve_with(carved_studio(islands), CarveTool::FillArea);
    h.state_mut().water_stage.brush.mirror = true;
    click_world(&mut h, Vec2::new(-200.0, 0.0));
    let m = mask(&carving(h.state()));
    assert_eq!(carving(h.state()).len(), 5, "the island and its twin");
    assert!(m.at(Vec2::new(-200.0, 0.0)) > 40.0 && m.at(Vec2::new(200.0, 0.0)) > 40.0);
    assert!(h.state_mut().undo());
    assert_eq!(carving(h.state()).len(), 3, "one undo step");
}

#[test]
fn mirror_carves_the_twin_in_the_same_undo_step_and_the_preview_is_the_result() {
    let mut h = carve_with(water_studio(), CarveTool::Brush);
    h.get_by_label("Helpers…").click();
    h.run();
    h.get_by_label("Mirror").click();
    h.run();
    assert!(h.state().water_stage.brush.mirror);
    h.key_press(egui::Key::Escape);
    h.run();
    let v = view(&h);
    drag(&mut h, v.to_screen(Vec2::new(100.0, 0.0)), v.to_screen(Vec2::new(300.0, -200.0)));
    let strokes = carving(h.state());
    assert_eq!(strokes.len(), 2);
    same(&strokes[1], &mirrored(&strokes[0], 0.0));
    assert!(h.state_mut().undo());
    assert!(carving(h.state()).is_empty(), "one undo step");
    // A box, looked at halfway.
    h.get_by_role_and_label(Role::Button, "Box").click();
    h.run();
    let (from, to) = (v.to_screen(Vec2::new(100.0, 100.0)), v.to_screen(Vec2::new(300.0, 400.0)));
    h.hover_at(from);
    h.step();
    button(&mut h, from, true);
    for k in 1..=4 {
        h.event(egui::Event::PointerMoved(from + (to - from) * (k as f32 / 4.0)));
        h.step();
    }
    let so_far = shape_so_far(h.state());
    assert_eq!(so_far.len(), 2);
    let preview = h.state().water_stage.painting.as_ref().unwrap().mask().clone();
    let built = mask(&so_far);
    for x in (-500..=500).step_by(20) {
        for y in (-100..=500).step_by(20) {
            let p = Vec2::new(x as f32, y as f32);
            assert!((preview.at(p) - built.at(p)).abs() < 1e-3, "{p}");
        }
    }
    button(&mut h, to, false);
    h.run();
    let strokes = carving(h.state());
    assert_eq!(strokes, so_far);
    same(&strokes[1], &mirrored(&strokes[0], 0.0));
}

#[test]
fn the_helpers_menu_smooths_and_clears_each_as_one_undo_step() {
    let start = vec![box_stroke(Vec2::new(-300.0, -400.0), Vec2::new(300.0, 400.0), 0.0, false)];
    let mut h = carve_with(carved_studio(start.clone()), CarveTool::Brush);
    let pick = |h: &mut Harness<Studio>, item: &str| {
        h.get_by_label("Helpers…").click();
        h.run();
        h.get_by_label(item).click();
        h.run();
    };
    pick(&mut h, "Smooth all");
    let smoothed = carving(h.state());
    assert_eq!(smoothed.len(), 1);
    assert!(smoothed[0].closed && smoothed[0] != start[0]);
    let m = mask(&smoothed);
    assert!(m.at(Vec2::ZERO) > 40.0 && m.at(Vec2::new(296.0, 396.0)) < 0.0, "the corner is rounded off");
    assert!(h.state_mut().undo());
    assert_eq!(carving(h.state()), start);
    pick(&mut h, "Clear to rock");
    assert!(carving(h.state()).is_empty());
    assert!(h.state_mut().undo());
    assert_eq!(carving(h.state()), start);
    pick(&mut h, "Clear to open");
    assert_eq!(carving(h.state()), vec![course_outline(SCREEN)]);
    assert!(h.state_mut().undo());
    assert_eq!(carving(h.state()), start);
    // Nothing carved: Smooth all and Clear to rock leave no undo step.
    pick(&mut h, "Clear to rock");
    pick(&mut h, "Smooth all");
    pick(&mut h, "Clear to rock");
    assert!(h.state_mut().undo());
    assert_eq!(carving(h.state()), start, "only the first Clear to rock was a step");
}

#[test]
fn the_working_light_lights_the_course_evenly_only_with_carve_in_hand() {
    let mut studio = water_studio();
    let scene = studio.scene.clone();
    let dark = Look {
        light: LightLook {
            ambient: 0.1,
            bounce: 0.0,
            caustics: 0.2,
            shafts: 0.8,
            quality: Quality::Best,
            ..LightLook::default()
        },
        lamps: vec![Lamp::default()],
        ..Look::default()
    };
    let lit = |studio: &Studio| {
        let mut look = dark.clone();
        working_light(studio, &mut look);
        look
    };
    studio.water_stage.tool = Tool::Select;
    assert_eq!(lit(&studio), dark);
    studio.water_stage.tool = Tool::Carve;
    let look = lit(&studio);
    assert_eq!(look.light, LightLook { quality: Quality::Best, ..LightLook::default() });
    assert!(look.lamps.is_empty());
    assert_eq!(Look { light: dark.light.clone(), lamps: dark.lamps.clone(), ..look }, dark, "nothing else");
    studio.water_stage.brush.working_light = false;
    assert_eq!(lit(&studio), dark);
    studio.water_stage.brush.working_light = true;
    studio.mode = crate::grade_mode::EditorMode::Grade;
    assert_eq!(lit(&studio), dark, "never in Grade mode");
    assert_eq!(studio.scene, scene, "the scene is never changed");
}

/// The strip's rows at each stage width with the brush before the shapes came (measured then).
const ROWS_BEFORE: [(f32, u32); 7] =
    [(560.0, 2), (640.0, 2), (700.0, 2), (800.0, 2), (900.0, 1), (1000.0, 1), (1200.0, 1)];

#[test]
fn the_strip_takes_no_more_rows_than_the_brush_did_before() {
    for (width, before) in ROWS_BEFORE {
        let mut h = Harness::builder()
            .with_size(egui::vec2(width, 900.0))
            .with_step_dt(1.0 / 60.0)
            .allow_missing_glyphs()
            .with_context_setup(crate::style::apply)
            .build_ui_state(
                |ui, studio: &mut Studio| {
                    let stage = |ui: &mut egui::Ui| super::stage::stage(ui, studio);
                    egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, stage);
                },
                water_studio(),
            );
        h.state_mut().water_stage.tool = Tool::Carve;
        for tool in CarveTool::ALL {
            h.state_mut().water_stage.brush.tool = tool;
            h.run();
            h.run();
            let rows = h.state().water_stage.strip_rows();
            assert!(rows <= before, "{tool:?} at {width} px: {rows} rows, {before} before");
        }
    }
}
