//! The Sand stage's own tools (Sand S2, Task 9): Spout (a click places one pouring the first Sand) and
//! Fill (a click places a box, a drag round an area draws its outline), and the markers that show where
//! each Spout pours (an arrow along its Aim, as long as its Speed, across its mouth's Width) and what
//! each Fill fills (its outline, dashed). Picked, a Spout's tip and mouth and a box Fill's corners are
//! dragged as a Pour's are (`water_mode::place_handles`).

use bpe_core::{SlotId, ThingId, Value};
use bpe_kit::modules::sand::{FillCard, FillShape, SpoutCard};
use bpe_kit::things::sand::{self, FILL, SAND, SPOUT};
use bpe_kit::things::water::draft::card_at;
use eframe::egui::{self, Align2, Painter, Pos2, Rect, Stroke, Ui, vec2};
use glam::Vec2;

use crate::app::Studio;
use crate::style;
use crate::water_mode::course_view::CourseView;
use crate::water_mode::place_handles::{MOUTH_OFF, arrow};
use crate::water_mode::rail::Tool;
use crate::water_mode::stage::MARKER_R;

/// How far the pointer must move (screen points) before a Fill drag draws an area, not a box.
const AREA_DRAG: f32 = 6.0;
/// The least distance (screen points) between two points of a drawn area.
const AREA_STEP: f32 = 8.0;

/// The things with a marker, in the scene's order: Spouts and Fills, where they are.
pub fn placed(studio: &Studio) -> Vec<(ThingId, Vec2)> {
    let scene = &studio.scene;
    let things = scene.order.iter().filter_map(|id| scene.things.get(id).map(|t| (*id, t)));
    things.filter(|(_, t)| sand::is_placed(&t.kind)).map(|(id, t)| (id, t.transform.position)).collect()
}

/// Adds a thing of `kind` (a Spout or a Fill) at the world point `at` with `set` on its card, selects
/// it and goes back to Select. The first one in a scene with no Sand brings one (in the same undo
/// step), so it has sand to pour.
pub fn place(studio: &mut Studio, kind: &'static str, at: Vec2, set: &[(&str, Value)]) {
    let reg = &studio.kit.registry;
    match bpe_kit::add_thing(&mut studio.scene, reg, kind, ThingId::ROOT) {
        Ok(id) => {
            if let Some(thing) = studio.scene.things.get_mut(&id) {
                thing.transform.position = at;
                if let Some(card) = thing.slots.get_mut(&SlotId::Main) {
                    for (key, value) in set {
                        card.params.set(key, value.clone());
                    }
                }
            }
            let has_sand = studio.scene.things.values().any(|t| t.kind == SAND);
            if !has_sand
                && let Ok(sand) = bpe_kit::add_thing(&mut studio.scene, reg, SAND, ThingId::ROOT)
                && let Some(thing) = studio.scene.things.get_mut(&sand)
            {
                thing.name = "Beach sand".into();
            }
            studio.selection.set(id);
            studio.separate_edit = true;
        }
        Err(e) => studio.status = format!("Couldn't add it: {e}"),
    }
    studio.water_stage.tool = Tool::Select;
}

/// The Fill tool on the stage: a click places a box Fill there; a drag draws round an area, and its
/// release places a Fill of that outline at the press (three points at least, else nothing).
pub fn draw_fill(ui: &Ui, response: &egui::Response, studio: &mut Studio, view: &CourseView) {
    let step = studio.grid.step(ui.input(|i| i.modifiers.alt));
    if response.clicked()
        && let Some(at) = response.interact_pointer_pos()
        && view.holds(at)
    {
        place(studio, FILL, crate::grid::snap_point(view.to_world(at), step), &[]);
        return;
    }
    if response.drag_started()
        && let Some(press) = ui.input(|i| i.pointer.press_origin())
        && view.holds(press)
    {
        studio.sand_stage.area = Some(vec![view.to_world(press)]);
    }
    if response.dragged()
        && let Some(at) = response.interact_pointer_pos()
        && let Some(area) = studio.sand_stage.area.as_mut()
    {
        let last = area.last().map(|p| view.to_screen(*p));
        if last.is_none_or(|l| l.distance(at) >= AREA_STEP) {
            area.push(view.to_world(at));
        }
    }
    if response.drag_stopped()
        && let Some(area) = studio.sand_stage.area.take()
    {
        let press = area[0];
        let far = area.iter().any(|p| view.to_screen(*p).distance(view.to_screen(press)) >= AREA_DRAG);
        if area.len() >= 3 && far {
            let points: Vec<[f32; 2]> = area.iter().map(|p| (*p - press).to_array()).collect();
            let set = [("shape", Value::Choice("drawn".into())), ("area", Value::Points(points))];
            place(studio, FILL, press, &set);
        }
    }
}

/// The area being drawn with the Fill tool.
pub fn area_marks(painter: &Painter, studio: &Studio, view: &CourseView) {
    let Some(area) = &studio.sand_stage.area else { return };
    let points: Vec<Pos2> = area.iter().map(|p| view.to_screen(*p)).collect();
    painter.add(egui::Shape::line(points, Stroke::new(1.5, style::TEXT_STRONG)));
}

/// Every Spout's and Fill's marker with its name, a Spout's arrow and mouth, a Fill's outline; the
/// picked ones ringed.
pub fn marks(ui: &Ui, painter: &Painter, studio: &Studio, view: &CourseView) {
    let small = egui::TextStyle::Small.resolve(ui.style());
    for (id, place) in placed(studio) {
        let Some(thing) = studio.scene.things.get(&id) else { continue };
        let at = view.to_screen(place);
        let ink = style::colour_of(&studio.scene, id);
        match thing.kind.as_str() {
            SPOUT => spout_marks(painter, studio, view, id, at, ink),
            FILL => fill_marks(painter, studio, view, id, at, ink),
            _ => {}
        }
        painter.circle_filled(at, MARKER_R, style::PANEL);
        painter.circle_stroke(at, MARKER_R, Stroke::new(1.0, ink));
        crate::tree::paint_icon(painter, Rect::from_center_size(at, vec2(22.0, 22.0)), &thing.kind, ink);
        if studio.selection.contains(id) {
            painter.circle_stroke(at, MARKER_R + 3.0, Stroke::new(1.5, style::TEXT_STRONG));
        }
        let name = at + vec2(MARKER_R + 6.0, 0.0);
        painter.text(name, Align2::LEFT_CENTER, &thing.name, small.clone(), style::TEXT);
    }
}

/// A Spout's arrow along its Aim (as long as its Speed) and its mouth across it (its Width), at the
/// playhead with its keyframes.
fn spout_marks(painter: &Painter, studio: &Studio, view: &CourseView, id: ThingId, at: Pos2, ink: egui::Color32) {
    let Some(spout) = card_at::<SpoutCard>(&studio.scene, &studio.resolved, id, studio.time) else { return };
    let line = Stroke::new(1.0, ink);
    let (sin, cos) = spout.aim.to_radians().sin_cos();
    let way = vec2(cos, sin);
    let tip = at + way * (MARKER_R + arrow(spout.speed).1);
    painter.line_segment([at + way * MARKER_R, tip], line);
    painter.line_segment([tip, tip - way * 7.0 + way.rot90() * 4.0], line);
    painter.line_segment([tip, tip - way * 7.0 - way.rot90() * 4.0], line);
    let half = (spout.width.max(0.0) * view.scale() / 2.0).max(3.0);
    let across = way.rot90() * half;
    painter.line_segment([at + way * MOUTH_OFF - across, at + way * MOUTH_OFF + across], Stroke::new(2.0, ink));
}

/// A Fill's outline (its box, or the area drawn), dashed.
fn fill_marks(painter: &Painter, studio: &Studio, view: &CourseView, id: ThingId, at: Pos2, ink: egui::Color32) {
    let Some(fill) = card_at::<FillCard>(&studio.scene, &studio.resolved, id, studio.time) else { return };
    let points: Vec<Pos2> = match fill.shape {
        FillShape::Box => {
            let h = fill.fill_size.max(Vec2::ZERO) * view.scale() / 2.0;
            vec![at + vec2(-h.x, -h.y), at + vec2(h.x, -h.y), at + vec2(h.x, h.y), at + vec2(-h.x, h.y)]
        }
        FillShape::Drawn => fill.area.iter().map(|p| at + egui::Vec2::from(*p) * view.scale()).collect(),
    };
    if points.len() < 2 {
        return;
    }
    let mut closed = points.clone();
    closed.push(points[0]);
    painter.extend(egui::Shape::dashed_line(&closed, Stroke::new(1.0, ink), 6.0, 4.0));
}
