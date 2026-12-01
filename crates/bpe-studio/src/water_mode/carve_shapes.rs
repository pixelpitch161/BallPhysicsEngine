//! The Carve tool's shapes (water fixes R2): Box and Oval dragged corner to corner, Polygon clicked
//! corner by corner, Lasso drawn round an area, Fill area clicked, and the Helpers menu's Smooth
//! all, Clear to rock and Clear to open. Each makes closed strokes (`bpe_kit::modules::water::
//! carve_shapes`), shown on the stage while they are made, that go on the Carving card as one undo step
//! (with Mirror, with their mirrored twins).

use bpe_core::Strokes;
use bpe_kit::modules::water::carve_region::SMOOTH_BY;
use bpe_kit::modules::water::carve_shapes::{
    box_stroke, course_outline, crosses_itself, outline_stroke, oval_stroke, rings_stroke,
};
use bpe_kit::modules::water::{CarveMask, CarvePaint, mask_for};
use bpe_kit::things::water;
use eframe::egui::{self, Pos2, Rect, Stroke as Line, Ui, vec2};
use glam::Vec2;

use super::carve_tool::{CarveTool, Painting, add_strokes, carve, course_now, drop_stroke};
use super::course_view::CourseView;
use super::piece_tool::SNAP_REACH;
use crate::app::Studio;
use crate::style;

/// A shape's corner for the pointer at world point `at`: on the grid with the top bar's snapping on.
fn corner_at(studio: &Studio, at: Vec2) -> Vec2 {
    crate::grid::snap_point(at, studio.grid.step(false))
}

/// A box's or an oval's other corner for the pointer at `at`, from the pressed corner `press`: on the
/// grid, and with Shift as far down as across (a square, a circle).
fn other_corner(studio: &Studio, press: Vec2, at: Vec2, shift: bool) -> Vec2 {
    let to = corner_at(studio, at);
    if !shift {
        return to;
    }
    let d = to - press;
    let side = d.x.abs().max(d.y.abs());
    let sign = |v: f32| if v < 0.0 { -1.0 } else { 1.0 };
    press + Vec2::new(sign(d.x), sign(d.y)) * side
}

/// A polygon's next corner for the pointer at `at`: its first corner when that is within reach (with
/// three corners down, which ends it), else with Shift on the angle step from the last corner (its length
/// on whole grid steps with snapping on), else on the grid.
fn polygon_corner(studio: &Studio, view: &CourseView, corners: &[Vec2], at: Vec2, shift: bool) -> Vec2 {
    if corners.len() >= 3 && corners[0].distance(at) * view.scale() <= SNAP_REACH {
        return corners[0];
    }
    match (shift, corners.last()) {
        (true, Some(last)) => on_angle_step(*last, at, studio.grid.angle, studio.grid.step(false)),
        _ => corner_at(studio, at),
    }
}

/// `at` moved round `from` onto the nearest whole step of `step_degrees` (as seen, up from the right),
/// its distance rounded to grid steps when there are some.
fn on_angle_step(from: Vec2, at: Vec2, step_degrees: f32, grid: Option<f32>) -> Vec2 {
    let d = at - from;
    if d.length() < 1e-3 {
        return from;
    }
    let step = if step_degrees.is_finite() && step_degrees > 0.0 { step_degrees } else { 15.0 }.to_radians();
    let angle = ((-d.y).atan2(d.x) / step).round() * step;
    let length = crate::grid::snap_length(d.length(), grid);
    from + Vec2::new(angle.cos(), -angle.sin()) * length
}

/// An edge's length and angle as the stage's pill shows them: "180 px, 45°" (the angle as seen, up
/// from the right).
fn edge_words(from: Vec2, to: Vec2) -> String {
    let d = to - from;
    // (+ 0 makes a -0 read 0.)
    let degrees = (-d.y).atan2(d.x).to_degrees().rem_euclid(360.0).round() % 360.0 + 0.0;
    format!("{:.0} px, {degrees:.0}°", d.length())
}

/// Whether `points` enclose any area (a square pixel at least).
fn encloses(points: &[Vec2]) -> bool {
    let n = points.len();
    if n < 3 {
        return false;
    }
    let twice: f32 = (0..n).map(|i| points[i].perp_dot(points[(i + 1) % n])).sum();
    twice.abs() >= 2.0
}

/// Whether a box or an oval with corners `a` and `b` is a pixel at least either way.
fn big_enough(a: Vec2, b: Vec2) -> bool {
    (a - b).abs().min_element() >= 1.0
}

/// Starts a shape at world point `at` (the paint carving nothing yet): Fill with `fill`.
fn start_shape(studio: &mut Studio, view: &CourseView, tool: CarveTool, at: Vec2, alt: bool) {
    let brush = studio.water_stage.brush;
    let empty = rings_stroke(&[], 0.0, brush.fill != alt);
    let paint = CarvePaint::start_mirrored(course_now(studio, view), empty, brush.mirror_x());
    studio.water_stage.painting = Some(Painting { paint, tool, press: at, lazy: at, alt, corners: vec![at] });
    studio.water_stage.field_version += 1;
}

/// The shape being made, if it is `tool`'s (another's is dropped).
fn shape_of(studio: &mut Studio, tool: CarveTool) -> Option<&mut Painting> {
    if studio.water_stage.painting.as_ref().is_some_and(|p| p.tool != tool) {
        drop_stroke(studio);
    }
    studio.water_stage.painting.as_mut()
}

/// Puts the shape being made on the carving (when it carves anything) and stops making it.
fn let_go(studio: &mut Studio, carves: impl Fn(&Painting) -> bool) {
    if let Some(mut painting) = studio.water_stage.painting.take() {
        studio.water_stage.field_version += 1;
        if carves(&painting) {
            untangle(studio, &mut painting);
            add_strokes(studio, painting.paint.strokes());
        }
    }
}

/// A lasso or polygon that crosses itself goes on the card as the outline of what it encloses, so its
/// own edges leave no face inside what it digs.
fn untangle(studio: &Studio, painting: &mut Painting) {
    if !matches!(painting.tool, CarveTool::Lasso | CarveTool::Polygon) || !crosses_itself(&painting.corners) {
        return;
    }
    let rings = CarveMask::untangled(painting.paint.before().size, &painting.corners);
    let fill = studio.water_stage.brush.fill != painting.alt;
    painting.paint.reset(rings_stroke(&rings, 0.0, fill));
}

/// Box and Oval: pressed at one corner, dragged to the other.
pub fn drag_shape(ui: &Ui, response: &egui::Response, studio: &mut Studio, view: &CourseView, alt: bool, shift: bool) {
    let brush = studio.water_stage.brush;
    let tool = brush.tool;
    if response.drag_started()
        && let Some(press) = ui.input(|i| i.pointer.press_origin())
        && view.holds(press)
    {
        start_shape(studio, view, tool, corner_at(studio, view.to_world(press)), alt);
    }
    if response.dragged()
        && let Some(at) = response.interact_pointer_pos()
    {
        let w = view.to_world(at);
        let to = studio.water_stage.painting.as_ref().map(|p| other_corner(studio, p.press, w, shift));
        if let (Some(to), Some(painting)) = (to, shape_of(studio, tool))
            && to != painting.lazy
        {
            painting.lazy = to;
            let fill = brush.fill != painting.alt;
            let stroke = match (big_enough(painting.press, to), tool) {
                (false, _) => rings_stroke(&[], 0.0, fill),
                (true, CarveTool::Oval) => oval_stroke(painting.press, to, fill),
                (true, _) => box_stroke(painting.press, to, brush.corner, fill),
            };
            painting.paint.reset(stroke);
            studio.water_stage.field_version += 1;
        }
    }
    if response.drag_stopped() || (studio.water_stage.painting.is_some() && !ui.input(|i| i.pointer.any_down())) {
        let_go(studio, |p| p.tool == tool && big_enough(p.press, p.lazy));
    }
}

/// Lasso: drawn round an area, closed back to where it started when let go. It never snaps.
pub fn lasso(ui: &Ui, response: &egui::Response, studio: &mut Studio, view: &CourseView, alt: bool) {
    let brush = studio.water_stage.brush;
    if response.drag_started()
        && let Some(press) = ui.input(|i| i.pointer.press_origin())
        && view.holds(press)
    {
        start_shape(studio, view, CarveTool::Lasso, view.to_world(press), alt);
    }
    if response.dragged()
        && let Some(at) = response.interact_pointer_pos()
        && let Some(painting) = shape_of(studio, CarveTool::Lasso)
    {
        // (Points closer than 2 screen points, or than a world pixel, add nothing.)
        let w = view.to_world(at);
        let apart = (2.0 / view.scale()).max(1.0);
        let last = painting.corners.last().copied().unwrap_or(painting.press);
        if w.distance(last) >= apart && w != painting.press {
            painting.corners.push(w);
            painting.lazy = w;
            if encloses(&painting.corners) {
                let stroke = outline_stroke(&painting.corners, 0.0, brush.fill != painting.alt);
                painting.paint.reset(stroke);
                studio.water_stage.field_version += 1;
            }
        }
    }
    if response.drag_stopped() || (studio.water_stage.painting.is_some() && !ui.input(|i| i.pointer.any_down())) {
        let_go(studio, |p| p.tool == CarveTool::Lasso && encloses(&p.corners));
    }
}

/// Polygon: a click adds a corner; a double-click, Enter or a click on the first corner ends it (three
/// corners at least); Escape (in `carve_tool::paint`) drops it. Alt held at its first corner makes it
/// Fill.
pub fn polygon(ui: &Ui, response: &egui::Response, studio: &mut Studio, view: &CourseView, alt: bool, shift: bool) {
    let typing = ui.ctx().text_edit_focused();
    let enter = ui.input(|i| !typing && i.key_pressed(egui::Key::Enter));
    shape_of(studio, CarveTool::Polygon);
    keep_up_with_the_carving(studio, view);
    if enter {
        finish_polygon(studio);
        return;
    }
    if !response.clicked() {
        return;
    }
    let Some(at) = response.interact_pointer_pos().filter(|p| view.holds(*p)) else { return };
    let corners = studio.water_stage.painting.as_ref().map(|p| p.corners.clone()).unwrap_or_default();
    let to = polygon_corner(studio, view, &corners, view.to_world(at), shift);
    // (egui counts two quick clicks anywhere as a double-click: it ends the polygon only on the corner
    // just put down, else it is the next corner.)
    let on_last =
        corners.last().is_some_and(|c| c.distance(to) < 1e-3 || view.to_screen(*c).distance(at) <= SNAP_REACH);
    if (response.double_clicked() && on_last) || (corners.len() >= 3 && to == corners[0]) {
        finish_polygon(studio);
        return;
    }
    let fill = studio.water_stage.brush.fill;
    let Some(painting) = studio.water_stage.painting.as_mut() else {
        start_shape(studio, view, CarveTool::Polygon, to, alt);
        return;
    };
    if painting.corners.iter().any(|c| c.distance(to) < 1e-3) {
        return;
    }
    painting.corners.push(to);
    painting.lazy = to;
    if encloses(&painting.corners) {
        painting.paint.reset(outline_stroke(&painting.corners, 0.0, fill != painting.alt));
        studio.water_stage.field_version += 1;
    }
}

/// An unfinished polygon's course follows the carving when it changes meanwhile (an undo, a redo), so
/// the stage never shows a course that is gone.
fn keep_up_with_the_carving(studio: &mut Studio, view: &CourseView) {
    if studio.water_stage.painting.is_none() {
        return;
    }
    let now = course_now(studio, view);
    let mirror = studio.water_stage.brush.mirror_x();
    if let Some(painting) = studio.water_stage.painting.as_mut()
        && !std::sync::Arc::ptr_eq(&now, painting.paint.before())
    {
        painting.paint = CarvePaint::start_mirrored(now, painting.paint.stroke().clone(), mirror);
        studio.water_stage.field_version += 1;
    }
}

/// Ends the polygon: carved when its corners enclose anything, else dropped.
pub fn finish_polygon(studio: &mut Studio) {
    let_go(studio, |p| p.tool == CarveTool::Polygon && encloses(&p.corners));
}

/// Fill area: a click on rock digs out all the rock joined to it; on open room fills all the room joined
/// to it. With Mirror the same is done where the mirrored click lands, if it lands on the same kind
/// (not on what the click just changed).
pub fn fill_area(response: &egui::Response, studio: &mut Studio, view: &CourseView) {
    // (A double-click's second click would flip back, and bigger, what its first just flipped.)
    if !response.clicked() || response.double_clicked() {
        return;
    }
    let Some(at) = response.interact_pointer_pos().filter(|p| view.holds(*p)) else { return };
    let at = view.to_world(at);
    let mut mask = (*course_now(studio, view)).clone();
    let Some(region) = mask.region_at(at) else { return };
    let mut strokes = vec![region.flipped()];
    if let Some(x) = studio.water_stage.brush.mirror_x() {
        mask.apply(&strokes[0]);
        let twin = mask.region_at(Vec2::new(2.0 * x - at.x, at.y)).filter(|r| r.open == region.open);
        strokes.extend(twin.map(|r| r.flipped()));
    }
    if add_strokes(studio, &strokes) {
        studio.status = match region.open {
            true => "Filled that room in with rock.".into(),
            false => "Dug that rock out.".into(),
        };
    }
}

/// The carving now, on a course of the scene's size.
fn carving_now(studio: &Studio) -> (Vec2, Strokes) {
    (super::stage::course_size(studio), water::carving_of(&studio.scene))
}

/// Smooth all: every corner of the carving rounded off by the brush's Smooth all amount, as one closed
/// dig in place of all the strokes.
pub fn smooth_all(studio: &mut Studio) {
    let (size, carving) = carving_now(studio);
    if carving.list.is_empty() {
        studio.status = "Nothing is carved yet, so there is nothing to smooth.".into();
        return;
    }
    let by = studio.water_stage.brush.smooth_by.clamp(SMOOTH_BY.0, SMOOTH_BY.1);
    carve(studio, mask_for(size, &carving).smoothed(by));
    studio.status = format!("Smoothed the carving by {by:.0} px.");
}

/// Clear to rock: the whole course solid again.
pub fn clear_to_rock(studio: &mut Studio) {
    if carving_now(studio).1.list.is_empty() {
        studio.status = "The course is all rock already.".into();
        return;
    }
    carve(studio, Strokes::default());
    studio.status = "Cleared the course to rock.".into();
}

/// Clear to open: the whole course dug out.
pub fn clear_to_open(studio: &mut Studio) {
    let (size, carving) = carving_now(studio);
    let open = Strokes { list: vec![course_outline(size)] };
    if carving == open {
        studio.status = "The course is all open already.".into();
        return;
    }
    carve(studio, open);
    studio.status = "Cleared the course to open.".into();
}

/// Where the shape tool in hand puts its next corner for the pointer at `at` (the brush, Lasso and
/// Fill area: where the pointer is).
pub fn landing_now(ui: &Ui, studio: &Studio, view: &CourseView, at: Pos2) -> Vec2 {
    let shift = ui.input(|i| i.modifiers.shift);
    let w = view.to_world(at);
    let painting = studio.water_stage.painting.as_ref();
    match studio.water_stage.brush.tool {
        CarveTool::Box | CarveTool::Oval => match painting {
            Some(p) => other_corner(studio, p.press, w, shift),
            None => corner_at(studio, w),
        },
        CarveTool::Polygon => {
            let corners = painting.map_or(&[][..], |p| &p.corners[..]);
            polygon_corner(studio, view, corners, w, shift)
        }
        CarveTool::Brush | CarveTool::Lasso | CarveTool::FillArea => w,
    }
}

/// The shape being made, outlined over the stage, with its size (a box's or an oval's) or its next
/// edge (a polygon's) in a pill by the pointer.
pub fn show(ui: &Ui, studio: &Studio, view: &CourseView, hover: Option<Pos2>) {
    let Some(painting) = studio.water_stage.painting.as_ref() else { return };
    let painter = ui.painter_at(view.clip(0.0));
    let lines = [Line::new(2.5, style::OUTLINE), Line::new(1.0, style::TEXT_STRONG)];
    let pill_at = |p: Pos2| p + vec2(0.0, -26.0);
    match painting.tool {
        CarveTool::Box | CarveTool::Oval => {
            let (a, b) = (view.to_screen(painting.press), view.to_screen(painting.lazy));
            let rect = Rect::from_two_pos(a, b);
            for line in lines {
                if painting.tool == CarveTool::Oval {
                    painter.add(egui::Shape::ellipse_stroke(rect.center(), rect.size() / 2.0, line));
                } else {
                    let corner = (studio.water_stage.brush.corner * view.scale()).min(rect.size().min_elem() / 2.0);
                    painter.rect_stroke(rect, corner, line, egui::StrokeKind::Middle);
                }
            }
            let size = (painting.lazy - painting.press).abs();
            let words = format!("{:.0} × {:.0} px", size.x, size.y);
            super::stage::pill(ui, &painter, pill_at(hover.unwrap_or(b)), words);
        }
        CarveTool::Polygon => {
            let mut points: Vec<Pos2> = painting.corners.iter().map(|p| view.to_screen(*p)).collect();
            let next = hover.map(|at| landing_now(ui, studio, view, at));
            points.extend(next.map(|p| view.to_screen(p)));
            for line in lines {
                painter.add(egui::Shape::line(points.clone(), line));
            }
            for p in &painting.corners {
                painter.circle_filled(view.to_screen(*p), 3.0, style::TEXT_STRONG);
            }
            if let (Some(next), Some(last), Some(at)) = (next, painting.corners.last(), hover) {
                super::stage::pill(ui, &painter, pill_at(at), edge_words(*last, next));
            }
        }
        CarveTool::Lasso => {
            let points: Vec<Pos2> = painting.corners.iter().map(|p| view.to_screen(*p)).collect();
            for line in lines {
                painter.add(egui::Shape::closed_line(points.clone(), line));
            }
        }
        CarveTool::Brush | CarveTool::FillArea => {}
    }
}

/// The strokes the shape being made would put on the card, for tests.
#[cfg(test)]
pub fn shape_so_far(studio: &Studio) -> Vec<bpe_core::Stroke> {
    studio.water_stage.painting.as_ref().map(|p| p.paint.strokes().to_vec()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edge_snaps_to_the_angle_step_and_reads_as_seen() {
        let at = on_angle_step(Vec2::ZERO, Vec2::new(100.0, -90.0), 15.0, None);
        // About 42° up from the right: 45°, the length kept.
        let length = Vec2::new(100.0, -90.0).length();
        assert!((at - Vec2::new(1.0, -1.0).normalize() * length).length() < 1e-3, "{at}");
        assert_eq!(edge_words(Vec2::ZERO, Vec2::new(0.0, -180.0)), "180 px, 90°");
        assert_eq!(edge_words(Vec2::ZERO, Vec2::new(50.0, 0.0)), "50 px, 0°");
        assert_eq!(on_angle_step(Vec2::ONE, Vec2::ONE, 15.0, None), Vec2::ONE);
        // With the grid on, the length is whole steps.
        let at = on_angle_step(Vec2::ZERO, Vec2::new(70.0, 1.0), 15.0, Some(60.0));
        assert!((at - Vec2::new(60.0, 0.0)).length() < 1e-3, "{at}");
    }

    #[test]
    fn only_shapes_with_room_inside_carve() {
        assert!(!encloses(&[Vec2::ZERO, Vec2::X * 10.0]));
        assert!(!encloses(&[Vec2::ZERO, Vec2::X * 10.0, Vec2::X * 20.0]));
        assert!(encloses(&[Vec2::ZERO, Vec2::X * 10.0, Vec2::new(10.0, 10.0)]));
        assert!(!big_enough(Vec2::ZERO, Vec2::new(100.0, 0.5)));
        assert!(big_enough(Vec2::ZERO, Vec2::new(-1.0, 1.0)));
    }
}
