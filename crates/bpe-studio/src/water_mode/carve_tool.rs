//! The Water stage's Carve tool (Water mode part 2b, shapes and helpers since the water fixes' R2): a
//! brush that digs the course out of its rock, or with Fill puts rock back, beside Box, Oval, Polygon,
//! Lasso and Fill area (`carve_shapes`). Each stroke or shape goes on the Course's Carving card as one
//! undo step when it is let go (with Mirror, its mirrored twin in the same step); while it is made, the
//! stage's picture shows the rock with it so far over the water still playing (`picture::Rock`), and the
//! water starts over once it is let go. Working light draws the course evenly lit while Carve is in hand.

use bpe_core::{SlotId, Stroke, Strokes, Value};
use bpe_kit::modules::water::carve_region::SMOOTH_BY;
use bpe_kit::modules::water::{CarvePaint, mask_for};
use bpe_kit::things::water;
use bpe_water::draw::look::{LightLook, Look};
use eframe::egui::{self, Color32, Painter, Pos2, Rect, RichText, Sense, Stroke as Line, Ui, pos2, vec2};
use glam::Vec2;

use super::course_view::CourseView;
use super::rail::Tool;
use crate::app::Studio;
use crate::style;

/// What the Carve tool makes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CarveTool {
    #[default]
    Brush,
    Box,
    Oval,
    Polygon,
    Lasso,
    FillArea,
}

impl CarveTool {
    pub const ALL: [CarveTool; 6] =
        [CarveTool::Brush, CarveTool::Box, CarveTool::Oval, CarveTool::Polygon, CarveTool::Lasso, CarveTool::FillArea];

    pub fn name(self) -> &'static str {
        match self {
            CarveTool::Brush => "Brush",
            CarveTool::Box => "Box",
            CarveTool::Oval => "Oval",
            CarveTool::Polygon => "Polygon",
            CarveTool::Lasso => "Lasso",
            CarveTool::FillArea => "Fill area",
        }
    }

    /// One line on how it is used.
    pub fn hint(self) -> &'static str {
        match self {
            CarveTool::Brush => "Paint to dig. Alt fills it back in. Shift draws a straight line.",
            CarveTool::Box => "Drag to dig a box. Shift keeps it square, Alt fills.",
            CarveTool::Oval => "Drag to dig an oval. Shift keeps it round, Alt fills.",
            CarveTool::Polygon => {
                "Click the corners. Double-click, Enter or the first corner ends it, Escape drops it. Shift keeps \
                 the edge on the angle step, Alt at the first corner fills."
            }
            CarveTool::Lasso => "Draw round an area to dig it. Alt fills.",
            CarveTool::FillArea => "Click a closed area: rock there is dug out, an open room is filled in.",
        }
    }
}

/// The brush and the shapes, the editor's own (not saved with the scene).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarveBrush {
    pub tool: CarveTool,
    /// Puts rock back instead of digging it away.
    pub fill: bool,
    /// The brush's width, world pixels.
    pub size: f32,
    /// 1: a crisp edge where strokes meet; lower rounds it off.
    pub hardness: f32,
    pub square: bool,
    /// Draws a straight line from where the stroke started (holding Shift does too).
    pub straight: bool,
    /// The brush trails the pointer on a string, for smooth curves.
    pub smooth: bool,
    /// A box's corner radius, world pixels.
    pub corner: f32,
    /// Everything carved is carved again mirrored about the course's middle.
    pub mirror: bool,
    /// The course drawn evenly lit while Carve is in hand.
    pub working_light: bool,
    /// Smooth all's blur, world pixels.
    pub smooth_by: f32,
}

impl Default for CarveBrush {
    fn default() -> Self {
        CarveBrush {
            tool: CarveTool::Brush,
            fill: false,
            size: 120.0,
            hardness: 1.0,
            square: false,
            straight: false,
            smooth: false,
            corner: 0.0,
            mirror: false,
            working_light: true,
            smooth_by: SMOOTH_BY.2,
        }
    }
}

/// The brush's narrowest and widest.
pub const SIZES: (f32, f32) = (8.0, 600.0);
/// A box's largest corner radius.
pub const MOST_CORNER: f32 = 400.0;

impl CarveBrush {
    pub fn radius(&self) -> f32 {
        self.size.clamp(SIZES.0, SIZES.1) / 2.0
    }

    /// A stroke through `points` (world pixels) with this brush; `alt` does the other of Dig and
    /// Fill.
    pub fn stroke(&self, points: Vec<[f32; 2]>, alt: bool) -> Stroke {
        Stroke {
            points,
            size: self.radius(),
            softness: 1.0 - self.hardness.clamp(0.0, 1.0),
            strength: 1.0,
            erase: self.fill != alt,
            density: 1.0,
            square: self.square,
            closed: false,
        }
    }

    /// Where Mirror mirrors about (the course's middle), when it is on.
    pub fn mirror_x(&self) -> Option<f32> {
        self.mirror.then_some(0.0)
    }

    /// How far the pointer goes before the stroke gets another point.
    fn spacing(&self) -> f32 {
        (self.radius() / 4.0).max(2.0)
    }
}

/// A stroke or shape being made.
pub struct Painting {
    pub(super) paint: CarvePaint,
    /// The tool that started it.
    pub(super) tool: CarveTool,
    /// Where it started, and where a smooth brush is (a box's or an oval's other corner).
    pub(super) press: Vec2,
    pub(super) lazy: Vec2,
    pub(super) alt: bool,
    /// A polygon's corners or a lasso's points so far.
    pub(super) corners: Vec<Vec2>,
}

impl Painting {
    /// The course with the stroke so far.
    pub fn mask(&self) -> &bpe_kit::modules::water::CarveMask {
        self.paint.mask()
    }
}

/// The strip while Carve is in hand: the six tools, Fill, the tool's own settings and the Helpers menu
/// (kept to the rows the brush's strip took before the shapes came).
pub fn strip(ui: &mut Ui, studio: &mut Studio) {
    let was = studio.water_stage.brush.tool;
    let brush = &mut studio.water_stage.brush;
    ui.spacing_mut().item_spacing.x = 2.0;
    for tool in CarveTool::ALL {
        if tool_button(ui, tool, brush.tool == tool).clicked() {
            brush.tool = tool;
        }
    }
    ui.spacing_mut().item_spacing.x = 6.0;
    ui.add_space(4.0);
    if brush.tool != CarveTool::FillArea {
        ui.toggle_value(&mut brush.fill, "Fill").on_hover_text("Put rock back instead of digging (or hold Alt)");
        ui.add_space(4.0);
    }
    match brush.tool {
        CarveTool::Brush => {
            let label = ui.label(RichText::new("Size").color(style::MUTED));
            ui.add(egui::DragValue::new(&mut brush.size).range(SIZES.0..=SIZES.1).speed(1.0).suffix(" px"))
                .labelled_by(label.id)
                .on_hover_text("The brush's width");
            let label = ui.label(RichText::new("Hardness").color(style::MUTED));
            let mut percent = brush.hardness * 100.0;
            let changed = ui
                .add(egui::DragValue::new(&mut percent).range(0.0..=100.0).speed(1.0).suffix(" %"))
                .labelled_by(label.id)
                .changed();
            if changed {
                brush.hardness = (percent / 100.0).clamp(0.0, 1.0);
            }
            ui.toggle_value(&mut brush.square, "Square").on_hover_text("A square brush (round when off)");
            ui.toggle_value(&mut brush.straight, "Straight")
                .on_hover_text("A straight line from where you start (or hold Shift)");
            ui.toggle_value(&mut brush.smooth, "Smooth")
                .on_hover_text("The brush trails the pointer for smooth curves");
        }
        CarveTool::Box => {
            let label = ui.label(RichText::new("Corner").color(style::MUTED));
            ui.add(egui::DragValue::new(&mut brush.corner).range(0.0..=MOST_CORNER).speed(1.0).suffix(" px"))
                .labelled_by(label.id)
                .on_hover_text("How round the box's corners are");
        }
        CarveTool::FillArea => {
            ui.label(RichText::new(FILL_AREA_LINE).color(style::MUTED));
        }
        CarveTool::Oval | CarveTool::Polygon | CarveTool::Lasso => {}
    }
    helpers_menu(ui, studio);
    if studio.water_stage.brush.tool != was {
        drop_stroke(studio);
    }
}

/// What the strip says Fill area does.
pub const FILL_AREA_LINE: &str = "Click to dig out rock or fill a room";

/// The Helpers menu: Mirror and Working light (which leave it open), then Smooth all (by how much),
/// Clear to rock and Clear to open, each one undo step.
fn helpers_menu(ui: &mut Ui, studio: &mut Studio) {
    let mut act: Option<fn(&mut Studio)> = None;
    let stay = egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let menu = egui::containers::menu::MenuButton::new("Helpers…").config(stay).ui(ui, |ui| {
        let brush = &mut studio.water_stage.brush;
        ui.checkbox(&mut brush.mirror, "Mirror")
            .on_hover_text("Carve the other side of the course's middle too, mirrored (the dashed line)");
        ui.checkbox(&mut brush.working_light, "Working light").on_hover_text(
            "While Carve is in hand, light the course evenly so the rock always shows. Never in a video.",
        );
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Smooth all").on_hover_text("Round off every corner of the carving").clicked() {
                act = Some(super::carve_shapes::smooth_all);
                ui.close();
            }
            let label = ui.label(RichText::new("by").color(style::MUTED));
            let by = &mut studio.water_stage.brush.smooth_by;
            ui.add(
                egui::DragValue::new(by).range(SMOOTH_BY.0..=SMOOTH_BY.1).speed(0.5).fixed_decimals(0).suffix(" px"),
            )
            .labelled_by(label.id);
        });
        if ui.button("Clear to rock").on_hover_text("Put the whole course back to solid rock").clicked() {
            act = Some(super::carve_shapes::clear_to_rock);
            ui.close();
        }
        if ui.button("Clear to open").on_hover_text("Dig the whole course out").clicked() {
            act = Some(super::carve_shapes::clear_to_open);
            ui.close();
        }
    });
    menu.0.on_hover_text("Mirror, Working light, Smooth all, Clear to rock, Clear to open");
    if let Some(act) = act {
        drop_stroke(studio);
        act(studio);
    }
}

/// One of the six tools as a little picture, ringed when picked.
fn tool_button(ui: &mut Ui, tool: CarveTool, on: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tool.name()));
    let ink = if on { style::ON_LIGHT } else { style::TEXT };
    if on {
        ui.painter().rect_filled(rect, 3.0, style::TEXT);
    } else if response.hovered() {
        ui.painter().rect_filled(rect, 3.0, style::HOVER);
    }
    paint_tool(ui.painter(), rect, tool, ink);
    response.on_hover_text(format!("{}: {}", tool.name(), tool.hint()))
}

/// A tool's picture.
fn paint_tool(painter: &Painter, rect: Rect, tool: CarveTool, ink: Color32) {
    let c = rect.center();
    let r = rect.width() * 0.3;
    let line = Line::new(1.5, ink);
    match tool {
        // A dab with its trail.
        CarveTool::Brush => {
            painter.line_segment([c + vec2(-r, r), c + vec2(r * 0.2, -r * 0.2)], Line::new(2.5, ink));
            painter.circle_filled(c + vec2(r * 0.35, -r * 0.35), r * 0.5, ink);
        }
        CarveTool::Box => {
            painter.rect_stroke(Rect::from_center_size(c, vec2(2.0 * r, 1.5 * r)), 0.0, line, egui::StrokeKind::Middle);
        }
        CarveTool::Oval => {
            painter.add(egui::Shape::ellipse_stroke(c, vec2(r, r * 0.7), line));
        }
        CarveTool::Polygon => {
            let corners = [vec2(-1.0, 0.7), vec2(-0.6, -0.8), vec2(0.5, -0.5), vec2(1.0, 0.6), vec2(0.0, 0.9)];
            let points: Vec<Pos2> = corners.iter().map(|k| c + *k * r).collect();
            painter.add(egui::Shape::closed_line(points.clone(), line));
            for p in points {
                painter.circle_filled(p, 1.8, ink);
            }
        }
        CarveTool::Lasso => {
            let points: Vec<Pos2> = (0..20)
                .map(|i| {
                    let a = std::f32::consts::TAU * i as f32 / 20.0;
                    let wobble = 1.0 + 0.18 * (3.0 * a).sin();
                    c + vec2(a.cos(), 0.75 * a.sin()) * r * wobble
                })
                .collect();
            painter.add(egui::Shape::closed_line(points, line));
        }
        // A closed area, filled.
        CarveTool::FillArea => {
            let points =
                vec![c + vec2(-r, r * 0.8), c + vec2(-r * 0.4, -r), c + vec2(r, -r * 0.5), c + vec2(r * 0.7, r)];
            painter.add(egui::Shape::convex_polygon(points, ink, Line::NONE));
        }
    }
}

/// Carves with the tool in hand from `response` on the course `view`. Escape drops what is being made.
pub fn paint(ui: &Ui, response: &egui::Response, studio: &mut Studio, view: &CourseView) {
    let typing = ui.ctx().text_edit_focused();
    let (alt, shift, escape) =
        ui.input(|i| (i.modifiers.alt, i.modifiers.shift, !typing && i.key_pressed(egui::Key::Escape)));
    // (What another tool was making when the tool changed doesn't carry on.)
    let other = studio.water_stage.painting.as_ref().is_some_and(|p| p.tool != studio.water_stage.brush.tool);
    if escape || other {
        drop_stroke(studio);
    }
    if escape {
        return;
    }
    match studio.water_stage.brush.tool {
        CarveTool::Brush => brush(ui, response, studio, view, alt, shift),
        CarveTool::Box | CarveTool::Oval => super::carve_shapes::drag_shape(ui, response, studio, view, alt, shift),
        CarveTool::Polygon => super::carve_shapes::polygon(ui, response, studio, view, alt, shift),
        CarveTool::Lasso => super::carve_shapes::lasso(ui, response, studio, view, alt),
        CarveTool::FillArea => super::carve_shapes::fill_area(response, studio, view),
    }
}

/// The course as it is now, to carve on.
pub(super) fn course_now(studio: &Studio, view: &CourseView) -> std::sync::Arc<bpe_kit::modules::water::CarveMask> {
    mask_for(view.size, &water::carving_of(&studio.scene))
}

/// Paints with the brush.
fn brush(ui: &Ui, response: &egui::Response, studio: &mut Studio, view: &CourseView, alt: bool, shift: bool) {
    let brush = studio.water_stage.brush;
    if response.drag_started()
        && let Some(press) = ui.input(|i| i.pointer.press_origin())
        && view.holds(press)
    {
        let at = view.to_world(press);
        let stroke = brush.stroke(vec![at.to_array()], alt);
        let paint = CarvePaint::start_mirrored(course_now(studio, view), stroke, brush.mirror_x());
        let tool = CarveTool::Brush;
        studio.water_stage.painting = Some(Painting { paint, tool, press: at, lazy: at, alt, corners: Vec::new() });
        studio.water_stage.field_version += 1;
    }
    if response.dragged()
        && let Some(at) = response.interact_pointer_pos()
        && let Some(painting) = studio.water_stage.painting.as_mut()
    {
        let w = view.to_world(at);
        let last = painting.paint.stroke().points.last().map_or(painting.press, |p| Vec2::from(*p));
        let mut grew = false;
        if brush.straight || shift {
            if w.distance(last) > 0.5 {
                let stroke = brush.stroke(vec![painting.press.to_array(), w.to_array()], painting.alt);
                painting.paint.reset(stroke);
                grew = true;
            }
        } else {
            let to = if brush.smooth {
                let string = brush.radius() / 2.0;
                let d = w - painting.lazy;
                if d.length() > string {
                    painting.lazy += d * (1.0 - string / d.length());
                }
                painting.lazy
            } else {
                w
            };
            if to.distance(last) >= brush.spacing() {
                painting.paint.push(to.to_array());
                grew = true;
            }
        }
        if grew {
            studio.water_stage.field_version += 1;
        }
    }
    let let_go =
        response.drag_stopped() || (studio.water_stage.painting.is_some() && !ui.input(|i| i.pointer.any_down()));
    if let_go && let Some(painting) = studio.water_stage.painting.take() {
        studio.water_stage.field_version += 1;
        add_strokes(studio, painting.paint.strokes());
    } else if response.clicked()
        && let Some(at) = response.interact_pointer_pos()
        && view.holds(at)
    {
        // A click digs (or fills) one dab.
        let dab = brush.stroke(vec![view.to_world(at).to_array()], alt);
        add_strokes(studio, &with_twin(dab, brush.mirror_x()));
    }
}

/// `stroke`, and its mirrored twin when there is a mirror.
fn with_twin(stroke: Stroke, mirror: Option<f32>) -> Vec<Stroke> {
    let twin = mirror.map(|x| bpe_kit::modules::water::carve_shapes::mirrored(&stroke, x));
    std::iter::once(stroke).chain(twin).collect()
}

/// Puts `strokes` on the end of the carving as one undo step (on the course as it is now: an undo made
/// while painting is kept). Strokes with no points are left out, and none at all is no step. Says
/// whether any went on.
pub(super) fn add_strokes(studio: &mut Studio, strokes: &[Stroke]) -> bool {
    let strokes: Vec<Stroke> = strokes.iter().filter(|s| !s.points.is_empty()).cloned().collect();
    if strokes.is_empty() {
        return false;
    }
    let mut all = water::carving_of(&studio.scene);
    all.list.extend(strokes);
    carve(studio, all);
    true
}

/// Puts `strokes` on the Course's Carving card (adding the card to a Course from before it) as
/// its own undo step.
pub(super) fn carve(studio: &mut Studio, strokes: Strokes) {
    let Some(course) = water::course_of(&studio.scene) else { return };
    let has_card = studio.scene.things.get(&course).is_some_and(|t| t.slots.contains_key(&SlotId::Form));
    if !has_card && bpe_kit::fill_slot(&mut studio.scene, &studio.kit.registry, course, SlotId::Form).is_err() {
        studio.status = "Couldn't carve: the Course has no Carving card.".into();
        return;
    }
    if let Some(card) = studio.scene.things.get_mut(&course).and_then(|t| t.slots.get_mut(&SlotId::Form)) {
        card.params.set("carved", Value::Strokes(strokes));
        studio.separate_edit = true;
    }
}

/// What the Carve tool draws over the course: Mirror's line, the shape being made with its size, and
/// under the pointer the brush's outline or a shape tool's cross.
pub fn marks(ui: &Ui, studio: &Studio, view: &CourseView, hover: Option<Pos2>) {
    let brush = studio.water_stage.brush;
    if let Some(x) = brush.mirror_x() {
        mirror_line(ui, view, x);
    }
    super::carve_shapes::show(ui, studio, view, hover);
    let Some(at) = hover else { return };
    if brush.tool == CarveTool::Brush {
        outline(ui, studio, view, at);
    } else {
        let painter = ui.painter_at(view.clip(8.0));
        let at = view.to_screen(super::carve_shapes::landing_now(ui, studio, view, at));
        for line in [Line::new(2.5, style::OUTLINE), Line::new(1.0, style::TEXT_STRONG)] {
            painter.line_segment([at - vec2(6.0, 0.0), at + vec2(6.0, 0.0)], line);
            painter.line_segment([at - vec2(0.0, 6.0), at + vec2(0.0, 6.0)], line);
        }
    }
}

/// Mirror's line down the course, dashed.
fn mirror_line(ui: &Ui, view: &CourseView, x: f32) {
    let painter = ui.painter_at(view.clip(0.0));
    let (top, bottom) =
        (view.to_screen(Vec2::new(x, -view.size.y / 2.0)), view.to_screen(Vec2::new(x, view.size.y / 2.0)));
    let dash = 8.0;
    let mut y = top.y;
    while y < bottom.y {
        let to = (y + dash).min(bottom.y);
        painter.line_segment([pos2(top.x, y), pos2(top.x, to)], Line::new(2.5, style::OUTLINE));
        painter.line_segment([pos2(top.x, y), pos2(top.x, to)], Line::new(1.0, style::TEXT_STRONG));
        y += 2.0 * dash;
    }
}

/// The brush's outline under the pointer.
pub fn outline(ui: &Ui, studio: &Studio, view: &CourseView, at: Pos2) {
    let brush = studio.water_stage.brush;
    let r = brush.radius() * view.scale();
    let painter = ui.painter_at(view.clip(r));
    let ink = if brush.fill { style::TEXT } else { style::TEXT_STRONG };
    let lines = [Line::new(2.5, style::OUTLINE), Line::new(1.0, ink)];
    for line in lines {
        if brush.square {
            let rect = egui::Rect::from_center_size(at, vec2(2.0 * r, 2.0 * r));
            painter.rect_stroke(rect, 0.0, line, egui::StrokeKind::Middle);
        } else {
            painter.circle_stroke(at, r, line);
        }
    }
}

/// The stage's look with Working light: while Carve is in hand (and Working light is on), the course
/// evenly lit, Ambient 1 and no lamps, keeping the light's quality. Only the draft's look on the stage:
/// finals, exports, Grade mode and the scene never see it.
pub fn working_light(studio: &Studio, look: &mut Look) {
    let building = studio.mode != crate::grade_mode::EditorMode::Grade;
    if building && studio.water_stage.tool == Tool::Carve && studio.water_stage.brush.working_light {
        look.light = LightLook { quality: look.light.quality, ..LightLook::default() };
        look.lamps.clear();
    }
}

/// Drops the stroke or shape being made, if any (Escape, another tool or shape was picked).
pub fn drop_stroke(studio: &mut Studio) {
    if studio.water_stage.painting.take().is_some() {
        studio.water_stage.field_version += 1;
    }
}

/// The stroke being painted, for tests.
#[cfg(test)]
pub fn stroke_so_far(studio: &Studio) -> Option<Stroke> {
    studio.water_stage.painting.as_ref().map(|p| p.paint.stroke().clone())
}
