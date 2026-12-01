//! The Camera path tool (Water mode part 9d, `docs/superpowers/plans/water-mode/part9-big-courses.md`):
//! a click on the course puts a Position key on the Camera at the playhead's water time there (one undo
//! step, replacing a key at the same moment), dragging a key's dot moves that key, Alt-click on a dot
//! removes it, and the strip's Zoom keys the Zoom at the playhead. On the course: the path the Position
//! takes over the clip as a dashed line, a dot and its time at each key, and with Follow on the travel the
//! follow gives as a dotted line.

use bpe_core::{Address, Settings, ThingId, Value};
use eframe::egui::{self, Align2, Pos2, Rect, RichText, Stroke, Ui};
use glam::Vec2;

use super::course_view::CourseView;
use crate::app::Studio;
use crate::style;

/// A key's dot's radius, and how close a press must land to take it.
const DOT_R: f32 = 5.0;
const DOT_REACH: f32 = 9.0;
/// Samples of the path a second.
const SAMPLES: f64 = 30.0;

/// The camera's Position setting.
fn position(camera: ThingId) -> Address {
    Address::own(camera, "position")
}

/// Each Position key: its index, time and place.
fn keys(studio: &Studio, camera: ThingId) -> Vec<(usize, f64, Vec2)> {
    let Some(track) = studio.scene.tracks.get(&position(camera)) else { return Vec::new() };
    track
        .keys
        .iter()
        .enumerate()
        .filter_map(|(i, k)| match k.value {
            Value::Vec2([x, y]) => Some((i, k.time, Vec2::new(x, y))),
            _ => None,
        })
        .collect()
}

/// The key whose dot is under the screen point, the latest first.
fn key_at(studio: &Studio, camera: ThingId, view: &CourseView, at: Pos2) -> Option<usize> {
    keys(studio, camera).into_iter().rev().find(|(_, _, p)| view.to_screen(*p).distance(at) <= DOT_REACH).map(|k| k.0)
}

/// The strip while Camera path is in hand: the Zoom at the playhead (a key there).
pub fn strip(ui: &mut Ui, studio: &mut Studio) {
    let Some(camera) = bpe_kit::camera_of(&studio.scene) else { return };
    let kit = studio.kit.clone();
    let reg = &kit.registry;
    let zoom = Address::own(camera, "zoom");
    let mut now = match studio.scene.value_at_time(reg, &zoom, studio.time) {
        Some(Value::Number(z)) => z as f32,
        _ => 1.0,
    };
    let label = ui.label(RichText::new("Zoom").color(style::MUTED));
    let field = ui
        .add(egui::DragValue::new(&mut now).range(0.05..=20.0).speed(0.01).suffix(" ×"))
        .labelled_by(label.id)
        .on_hover_text("The camera's Zoom at the playhead (a key there)");
    // (A drag of the field is one undo step of its own; a typed Zoom is one too.)
    if field.drag_started() {
        studio.panels.inspector.own_step = true;
    }
    if field.changed()
        && studio.scene.set_key(reg, &zoom, studio.time, Value::Number(f64::from(now))).is_ok()
        && !field.dragged()
    {
        studio.separate_edit = true;
    }
    ui.label(RichText::new(super::rail::Tool::CameraPath.hint()).color(style::MUTED));
}

/// Applies a click or a drag on the course with Camera path in hand.
pub fn use_tool(ui: &Ui, response: &egui::Response, studio: &mut Studio, view: &CourseView) {
    let Some(camera) = bpe_kit::camera_of(&studio.scene) else { return };
    let kit = studio.kit.clone();
    let reg = &kit.registry;
    let alt = ui.input(|i| i.modifiers.alt);
    let a = position(camera);
    // (A drag takes the dot under where the press began, and is one undo step of its own.)
    if response.drag_started()
        && let Some(press) = ui.input(|i| i.pointer.press_origin())
    {
        studio.water_stage.camera_drag = key_at(studio, camera, view, press);
        if studio.water_stage.camera_drag.is_some() {
            studio.panels.inspector.own_step = true;
        }
    }
    if let Some(i) = studio.water_stage.camera_drag {
        if response.dragged()
            && let Some(at) = response.interact_pointer_pos()
        {
            let place = crate::grid::snap_point(view.to_world(at), studio.grid.step(alt));
            if let Some(key) = studio.scene.tracks.get_mut(&a).and_then(|t| t.keys.get_mut(i)) {
                key.value = Value::Vec2(place.to_array());
            }
        } else {
            studio.water_stage.camera_drag = None;
        }
        return;
    }
    if !response.clicked() {
        return;
    }
    let Some(at) = response.interact_pointer_pos().filter(|p| view.holds(*p)) else { return };
    match key_at(studio, camera, view, at) {
        Some(i) if alt => {
            studio.scene.remove_key(&a, i);
            studio.separate_edit = true;
        }
        Some(_) => {}
        None => {
            let place = crate::grid::snap_point(view.to_world(at), studio.grid.step(alt));
            if studio.scene.set_key(reg, &a, studio.time, Value::Vec2(place.to_array())).is_ok() {
                studio.separate_edit = true;
            }
        }
    }
}

/// The camera's path over the clip, its keys and, with Follow on, the follow's travel.
pub fn paint(ui: &Ui, studio: &Studio, view: &CourseView, room: Rect) {
    let Some(camera) = bpe_kit::camera_of(&studio.scene) else { return };
    let painter = ui.painter_at(if view.shot.is_some() { room.intersect(view.seen_rect()) } else { room });
    let reg = &studio.kit.registry;
    let length = studio
        .resolved
        .things
        .get(&ThingId::ROOT)
        .map_or(0.0, |r| f64::from(bpe_kit::SceneSettings::from_params(&r.params).duration.max(0.0)));
    let times: Vec<f64> = (0..=(length * SAMPLES).ceil() as usize).map(|i| i as f64 / SAMPLES).collect();
    let path: Vec<Pos2> = times
        .iter()
        .map(|&t| view.to_screen(bpe_kit::things::water::camera::keyed_at(&studio.scene, reg, t).0))
        .collect();
    let line = Stroke::new(1.5, style::TEXT);
    painter.extend(egui::Shape::dashed_line(&path, line, 6.0, 4.0));
    let follows = studio
        .scene
        .things
        .get(&camera)
        .is_some_and(|t| bpe_kit::things::camera::CameraSettings::from_params(&t.params).follow);
    if follows {
        let travel: Vec<Pos2> =
            super::follow::shots_at(studio, &times).into_iter().map(|(c, _)| view.to_screen(c)).collect();
        painter.extend(egui::Shape::dotted_line(&travel, style::MUTED, 6.0, 1.2));
    }
    let small = egui::TextStyle::Small.resolve(ui.style());
    for (_, time, place) in keys(studio, camera) {
        let at = view.to_screen(place);
        painter.circle_filled(at, DOT_R, style::PANEL);
        painter.circle_stroke(at, DOT_R, line);
        painter.text(
            at + egui::vec2(DOT_R + 3.0, -DOT_R - 2.0),
            Align2::LEFT_BOTTOM,
            seconds(time),
            small.clone(),
            style::TEXT,
        );
    }
    // (The playhead's place on the path.)
    let (now, _) = bpe_kit::things::water::camera::keyed_at(&studio.scene, reg, studio.time);
    let at = view.to_screen(now);
    painter.line_segment([at - egui::vec2(4.0, 0.0), at + egui::vec2(4.0, 0.0)], line);
    painter.line_segment([at - egui::vec2(0.0, 4.0), at + egui::vec2(0.0, 4.0)], line);
}

/// A key's time in plain words.
fn seconds(t: f64) -> String {
    format!("{t:.1} s")
}
