//! The Light stage's tools and helpers (part 2's plan decisions 13 to 16, part 3's 24 to 26 and 30): the options
//! strip's chips of ready pieces, each with the light engine's picture of it; a click that adds the picked one;
//! Select's pick (Ctrl adds to the pick) and drag, and the turn and size dots on one picked thing; and what is drawn
//! over the light: each piece's Outline and Tint (always, as the video will show them), and the helpers (every piece's
//! outline, a volume's dashed, every light's marker with its direction, the aim guide). The Preview switch hides the
//! helpers.

use bpe_core::{Settings, SlotId, ThingId, Value};
use bpe_kit::modules::light_table::{ShapeCard, SourceCard, SourceKind};
use bpe_kit::things::light_table::motion::{PosePx, Poser};
use bpe_kit::things::light_table::palette::{self, Ready, Shelf};
use bpe_kit::things::light_table::rig_tools;
use bpe_kit::things::light_table::setup::engine_pose;
use bpe_kit::things::light_table::{self as light, LightSetup, PIECE, RIG, SOURCE, VOLUME, deform, posed_loops, to_px};
use eframe::egui::{self, Align2, Painter, Pos2, Rect, Sense, Stroke, Ui, vec2};
use glam::Vec2;

use super::thumbs;
use crate::app::Studio;
use crate::style;
use crate::water_mode::course_view::CourseView;
use crate::water_mode::rail::Tool;
use crate::water_mode::stage::MARKER_R;

/// How near (screen points) a click must be to an open outline to pick it.
const NEAR_LINE: f32 = 6.0;
/// A light's direction arrow beyond its marker (screen points).
const ARROW: f32 = 26.0;
/// A chip's picture's side (points).
pub const CHIP: f32 = 64.0;
/// How far above its box a turn dot sits, and a handle's radius (points).
const TURN_ABOVE: f32 = 22.0;
const HANDLE_R: f32 = 5.0;
/// The turn dot's steps without Alt.
const TURN_STEP: f32 = std::f32::consts::PI / 12.0;
/// The least any length on a scaled Shape card becomes (px).
const LEAST_LENGTH: f64 = 4.0;
/// The Shape card's lengths the size dot scales together.
const LENGTHS: [&str; 6] = ["size", "width", "height", "thickness", "depth", "gap"];
/// The colour the aim guide follows (nm): the middle of what the eye sees.
const AIM_NM: f64 = 560.0;

/// The ready pieces' shelf a placing tool offers.
pub fn shelf_of(tool: Tool) -> Option<Shelf> {
    Some(match tool {
        Tool::Light => Shelf::Light,
        Tool::Glass => Shelf::Glass,
        Tool::Mirror => Shelf::Mirror,
        Tool::Filter => Shelf::Filter,
        Tool::Screen => Shelf::Screen,
        Tool::Volume => Shelf::Volume,
        _ => return None,
    })
}

/// What a click with `tool` adds: the ready piece picked on its strip (`None` for Select and Pen).
pub fn adds(studio: &Studio, tool: Tool) -> Option<Ready> {
    shelf_of(tool).map(|shelf| studio.light_stage.picked(shelf))
}

/// The options strip's chips for `tool`: each ready piece on its shelf as its picture with its name under it, the
/// picked one ringed; one that comes later greyed. Scrolls sideways when they don't fit.
pub fn chips(ui: &mut Ui, studio: &mut Studio, tool: Tool) {
    let Some(shelf) = shelf_of(tool) else { return };
    let picked = studio.light_stage.picked(shelf).id;
    let mut pick = None;
    egui::ScrollArea::horizontal().id_salt(("light chips", shelf as u8)).auto_shrink([false, true]).show(ui, |ui| {
        ui.horizontal(|ui| {
            for ready in palette::shelf(shelf) {
                if chip(ui, &ready, ready.id == picked) {
                    pick = Some(ready.id);
                }
            }
        });
    });
    if let Some(id) = pick {
        studio.light_stage.pick(id);
    }
}

/// One chip. Whether it was clicked (and can be picked).
fn chip(ui: &mut Ui, ready: &Ready, picked: bool) -> bool {
    let small = egui::TextStyle::Small.resolve(ui.style());
    let (rect, response) = ui.allocate_exact_size(vec2(CHIP + 8.0, CHIP + 20.0), Sense::click());
    let open = ready.later.is_none();
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, open, picked, ready.name));
    let painter = ui.painter_at(rect);
    let tile = Rect::from_min_size(rect.min + vec2(4.0, 2.0), vec2(CHIP, CHIP));
    let shown = open.then(|| thumbs::picture(&thumbs::chip_key(ready.id))).flatten();
    match shown {
        Some(texture) => {
            let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            painter.image(texture, tile, uv, style::UNTINTED);
        }
        None => _ = painter.rect_filled(tile, 3.0, style::chooser::LIGHT_TABLE),
    }
    if !open {
        painter.rect_filled(tile, 3.0, style::PANEL.gamma_multiply(0.6));
    }
    let ring = if picked {
        Stroke::new(2.0, style::TEXT_STRONG)
    } else if response.hovered() && open {
        Stroke::new(1.0, style::TEXT)
    } else {
        Stroke::new(1.0, style::LINE)
    };
    painter.rect_stroke(tile, 3.0, ring, egui::StrokeKind::Outside);
    let ink = if open { style::TEXT } else { style::FAINT };
    let name = painter.layout(ready.name.to_owned(), small, ink, CHIP + 8.0);
    painter.galley(egui::pos2(rect.center().x - name.size().x / 2.0, tile.bottom() + 3.0), name, ink);
    let hint = ready.later.map_or_else(|| format!("{}: click it, then click the table", ready.name), str::to_owned);
    response.on_hover_text(hint).clicked() && open
}

/// Adds what `tool` adds at the world point `at`, picks it and goes back to Select, in one undo step.
pub fn place(studio: &mut Studio, tool: Tool, at: Vec2) {
    let Some(ready) = adds(studio, tool) else { return };
    match palette::add_ready(&mut studio.scene, &studio.kit.registry, &ready, at, 0.0, ThingId::ROOT) {
        Ok(id) => {
            studio.selection.set(id);
            studio.separate_edit = true;
        }
        Err(e) => studio.status = format!("Couldn't add it: {e}"),
    }
    studio.water_stage.tool = Tool::Select;
}

/// One Light thing as the stage draws and picks it.
pub struct Helper {
    pub id: ThingId,
    pub kind: &'static str,
    /// Where it is (world pixels) and its turn (radians, clockwise).
    pub place: Vec2,
    pub rotation: f32,
    /// A piece's or a volume's outline (world pixels): its loops (a ring has two, a letter one a contour) and whether
    /// they are closed.
    pub outline: Option<(Vec<Vec<Vec2>>, bool)>,
    /// Locked: the stage can't pick or drag it.
    pub locked: bool,
}

impl Helper {
    /// Its box on the screen: round its outline, or its marker for a light.
    pub fn screen_box(&self, view: &CourseView) -> Rect {
        match &self.outline {
            Some((loops, _)) if loops.iter().any(|l| !l.is_empty()) => {
                Rect::from_points(&loops.iter().flatten().map(|p| view.to_screen(*p)).collect::<Vec<_>>())
            }
            _ => Rect::from_center_size(view.to_screen(self.place), Vec2::splat(MARKER_R * 2.0).to_array().into()),
        }
    }

    /// Where its turn dot is, and its size dot (pieces and volumes only).
    pub fn handles(&self, view: &CourseView) -> (Pos2, Option<Pos2>) {
        let b = self.screen_box(view);
        let turn = egui::pos2(b.center().x, b.top() - TURN_ABOVE);
        let size = (!self.marker()).then(|| b.right_bottom() + vec2(6.0, 6.0));
        (turn, size)
    }

    /// Whether the stage shows it as a marker (a light or a rig) rather than an outline.
    pub fn marker(&self) -> bool {
        self.kind == SOURCE || self.kind == RIG
    }
}

/// Every Light thing in the scene's order, where it shows at the playhead (part 4: moving things where their moves
/// put them, outlines changed by their ripples).
pub fn helpers(studio: &Studio) -> Vec<Helper> {
    helpers_at(studio, studio.time as f32)
}

/// Every Light thing where it shows at `time`.
pub fn helpers_at(studio: &Studio, time: f32) -> Vec<Helper> {
    let scene = &studio.scene;
    let posed = Poser::new(scene, &studio.resolved).at(time);
    let mut out = Vec::new();
    for &id in &scene.order {
        let (Some(thing), Some(resolved)) = (scene.things.get(&id), posed.resolved.things.get(&id)) else { continue };
        let kind = match thing.kind.as_str() {
            SOURCE => SOURCE,
            PIECE => PIECE,
            VOLUME => VOLUME,
            RIG => RIG,
            _ => continue,
        };
        let pose = posed.poses.get(&id).copied().unwrap_or(PosePx {
            pos: thing.transform.position,
            turn: thing.transform.rotation,
            size: 1.0,
        });
        let outline = (kind == PIECE || kind == VOLUME).then(|| {
            let shape =
                resolved.slots.get(&SlotId::Form).map(|c| ShapeCard::from_params(&c.params)).unwrap_or_default();
            let closed = shape.form.closed(shape.closed);
            match light::shapes::outline_of(&shape, &scene.fonts) {
                Some(outline) => {
                    let outline = match posed.deforms.get(&id) {
                        Some(changes) => deform::deform(&outline, changes),
                        None => outline,
                    };
                    (posed_loops(&outline, engine_pose(pose)), closed)
                }
                None => (Vec::new(), closed),
            }
        });
        out.push(Helper { id, kind, place: pose.pos, rotation: pose.turn, outline, locked: thing.locked });
    }
    out
}

/// The thing under the screen point `at` that the stage can pick: a light's marker first (the last drawn first), then
/// the pieces and volumes in the list's order (inside a closed outline, or near an open one). Locked things are left
/// out.
pub fn thing_at(helpers: &[Helper], view: &CourseView, at: Pos2) -> Option<ThingId> {
    let near = |p: Vec2| view.to_screen(p).distance(at) <= MARKER_R + 1.0;
    if let Some(h) = helpers.iter().rev().find(|h| h.marker() && !h.locked && near(h.place)) {
        return Some(h.id);
    }
    let world = view.to_world(at);
    let reach = NEAR_LINE / view.scale();
    helpers.iter().filter(|h| !h.locked).find_map(|h| {
        let (loops, closed) = h.outline.as_ref()?;
        let hit =
            if *closed { inside(loops, world) } else { loops.iter().any(|l| distance_to_line(l, world) <= reach) };
        hit.then_some(h.id)
    })
}

/// Whether `p` is inside the closed loops (even-odd: a loop inside another is a hole).
fn inside(loops: &[Vec<Vec2>], p: Vec2) -> bool {
    let mut odd = false;
    for points in loops {
        for i in 0..points.len() {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                odd = !odd;
            }
        }
    }
    odd
}

/// The distance from `p` to the open line through `points`.
fn distance_to_line(points: &[Vec2], p: Vec2) -> f32 {
    points
        .windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
            p.distance(a + (b - a) * t)
        })
        .fold(f32::INFINITY, f32::min)
}

/// A handle being dragged.
#[derive(Clone, Debug)]
pub(crate) enum HandleDrag {
    /// The turn dot: the thing, its middle (world px), its turn and the pointer's angle round its middle at the start.
    Turn { id: ThingId, middle: Vec2, rotation: f32, angle: f32 },
    /// The size dot: the thing, its middle (world px), the pointer's distance from it and its Shape card at the start.
    Size { id: ThingId, middle: Vec2, reach: f32, start: bpe_core::Params },
}

/// The one picked thing that shows handles: picked alone, not locked, with Select in hand.
pub fn handled<'a>(studio: &Studio, helpers: &'a [Helper]) -> Option<&'a Helper> {
    if studio.water_stage.tool != Tool::Select || !studio.selection.extra.is_empty() {
        return None;
    }
    let id = studio.selection.primary?;
    helpers.iter().find(|h| h.id == id && !h.locked)
}

/// The handle under the screen point `at`, if any, as the drag it starts.
fn handle_at(studio: &Studio, helpers: &[Helper], view: &CourseView, at: Pos2) -> Option<HandleDrag> {
    let h = handled(studio, helpers)?;
    let (turn, size) = h.handles(view);
    let middle = view.to_world(h.screen_box(view).center());
    let middle = if h.marker() { h.place } else { middle };
    let reach = HANDLE_R + 3.0;
    if turn.distance(at) <= reach && !rig_tools::aims(&studio.scene, h.id) {
        let d = at - view.to_screen(middle);
        return Some(HandleDrag::Turn { id: h.id, middle, rotation: h.rotation, angle: d.y.atan2(d.x) });
    }
    if let Some(size) = size
        && size.distance(at) <= reach
    {
        let start = studio.scene.things.get(&h.id)?.slots.get(&SlotId::Form)?.params.clone();
        let reach = view.to_world(at).distance(middle).max(1.0);
        return Some(HandleDrag::Size { id: h.id, middle, reach, start });
    }
    None
}

/// Whether the screen point `at` is on a handle.
pub fn on_handle(studio: &Studio, helpers: &[Helper], view: &CourseView, at: Pos2) -> bool {
    handle_at(studio, helpers, view, at).is_some()
}

/// Applies a handle's drag with the pointer at `at`: the turn in 15° steps (Alt: free), or every length on the Shape
/// card scaled together (at least 4 px each) and a pen's or letter's points with them.
fn drag_handle(studio: &mut Studio, drag: &HandleDrag, view: &CourseView, at: Pos2, alt: bool) {
    match drag {
        HandleDrag::Turn { id, middle, rotation, angle } => {
            let d = at - view.to_screen(*middle);
            let mut turn = rotation + (d.y.atan2(d.x) - angle);
            if !alt {
                turn = (turn / TURN_STEP).round() * TURN_STEP;
            }
            // Where it shows turned: its own turn, or its keyed Turn (a key at the playhead), through its moves.
            let shown = helpers_at(studio, studio.time as f32).into_iter().find(|h| h.id == *id).map(|h| h.rotation);
            if shown.is_some_and(|now| (now - turn).abs() > 1e-6) {
                rig_tools::turn_to(&mut studio.scene, &studio.kit.registry, *id, studio.time as f32, turn);
            }
        }
        HandleDrag::Size { id, middle, reach, start } => {
            let f = f64::from(view.to_world(at).distance(*middle).max(0.0) / reach);
            let Some(card) = studio.scene.things.get_mut(id).and_then(|t| t.slots.get_mut(&SlotId::Form)) else {
                return;
            };
            let scaled = scale_shape(start, f);
            if card.params != scaled {
                card.params = scaled;
            }
        }
    }
}

/// A Shape card's settings `params` with every length times `f` (each at least 4 px) and its points with them. Lengths
/// the card doesn't hold yet are scaled from their defaults.
pub fn scale_shape(params: &bpe_core::Params, f: f64) -> bpe_core::Params {
    let shape = ShapeCard::from_params(params);
    let now = [shape.size, shape.width, shape.height, shape.thickness, shape.depth, shape.gap];
    let mut out = params.clone();
    for (key, n) in LENGTHS.into_iter().zip(now) {
        out.set(key, Value::Number((f64::from(n) * f).max(LEAST_LENGTH)));
    }
    if let Some(Value::Points(points)) = params.get("points") {
        let f = f as f32;
        out.set("points", Value::Points(points.iter().map(|[x, y]| [x * f, y * f]).collect()));
    }
    out
}

/// Whether a Moves card holds no moves and no Shift, Turn or Size away from rest.
fn no_moves(card: &bpe_core::Slot) -> bool {
    card.layers.is_empty() && card.params.is_empty()
}

/// Select on the stage: a press on a handle drags it; otherwise a click picks the thing under the pointer (Ctrl adds
/// it to the pick or takes it out; an empty click clears the pick) and a drag moves it, snapped to the grid unless Alt
/// is held. Locked things can't be picked or dragged here.
pub fn select(ui: &Ui, response: &egui::Response, studio: &mut Studio, view: &CourseView, helpers: &[Helper]) {
    let alt = ui.input(|i| i.modifiers.alt);
    if response.drag_started()
        && let Some(press) = ui.input(|i| i.pointer.press_origin())
        && view.holds(press)
    {
        if let Some(handle) = handle_at(studio, helpers, view, press) {
            studio.light_stage.handle = Some(handle);
        } else if let Some(id) = thing_at(helpers, view, press)
            && let Some(h) = helpers.iter().find(|h| h.id == id)
        {
            if !studio.selection.contains(id) {
                studio.selection.set(id);
            }
            // Held by where it shows, so a moving thing follows the pointer where it is now.
            studio.water_stage.drag = Some((id, h.place - view.to_world(press)));
        }
    }
    if response.dragged()
        && let Some(at) = response.interact_pointer_pos()
    {
        if let Some(handle) = studio.light_stage.handle.clone() {
            drag_handle(studio, &handle, view, at, alt);
        } else if let Some((id, held)) = studio.water_stage.drag {
            let to = crate::grid::snap_point(view.to_world(at) + held, studio.grid.step(alt));
            let still = studio.scene.things.get(&id).is_some_and(|t| t.slots.get(&SlotId::Moves).is_none_or(no_moves));
            if still && !studio.scene.keyed(&bpe_core::Address::on(id, SlotId::Moves, "shift")) {
                // A thing that doesn't move: its place, as before part 4.
                if let Some(thing) = studio.scene.things.get_mut(&id)
                    && thing.transform.position != to
                {
                    thing.transform.position = to;
                }
            } else if helpers.iter().find(|h| h.id == id).is_some_and(|h| h.place.distance(to) > 1e-3) {
                // A moving one: whatever holds where it shows at the playhead (decision 22).
                rig_tools::place_at(&mut studio.scene, &studio.kit.registry, id, studio.time as f32, to);
            }
        }
    }
    if !response.dragged() {
        studio.water_stage.drag = None;
        studio.light_stage.handle = None;
    }
    if response.clicked()
        && let Some(at) = response.interact_pointer_pos()
        && view.holds(at)
    {
        let ctrl = ui.input(|i| i.modifiers.command);
        if handle_at(studio, helpers, view, at).is_some() {
            return;
        }
        match thing_at(helpers, view, at) {
            Some(id) if ctrl => studio.selection.toggle(id),
            Some(id) => studio.selection.set(id),
            None if ctrl => {}
            None => studio.selection.clear(),
        }
    }
}

/// Draws each piece's Outline and Tint (its Look card) over the light: the tint filling a closed shape's inside
/// (holes left open), the outline along every loop.
pub fn paint_overlays(painter: &Painter, setup: &LightSetup, view: &CourseView) {
    for o in &setup.overlays {
        let screen: Vec<Vec<Pos2>> = o.loops.iter().map(|l| l.iter().map(|p| view.to_screen(*p)).collect()).collect();
        if o.closed && o.tint > 0.0 {
            let colour = crate::widgets::picker_color(o.tint_colour).gamma_multiply(o.tint.clamp(0.0, 1.0));
            fill_even_odd(painter, &screen, colour);
        }
        if o.width > 0.0 {
            let stroke = Stroke::new(o.width * view.scale(), crate::widgets::picker_color(o.colour));
            for l in &screen {
                let mut l = l.clone();
                if o.closed
                    && let Some(first) = l.first().copied()
                {
                    l.push(first);
                }
                painter.add(egui::Shape::line(l, stroke));
            }
        }
    }
}

/// Fills the inside of `loops` (even-odd: a loop inside another is a hole) with `colour`, as one span of rectangles a
/// screen row.
fn fill_even_odd(painter: &Painter, loops: &[Vec<Pos2>], colour: egui::Color32) {
    let all = loops.iter().flatten().copied().collect::<Vec<_>>();
    if all.len() < 3 {
        return;
    }
    let clip = painter.clip_rect();
    let b = Rect::from_points(&all).intersect(clip);
    if !b.is_positive() {
        return;
    }
    const ROW: f32 = 1.0;
    let mut y = b.top();
    let mut xs = Vec::new();
    let mut mesh = egui::Mesh::default();
    while y < b.bottom() {
        let mid = y + ROW / 2.0;
        xs.clear();
        for l in loops {
            for i in 0..l.len() {
                let (a, c) = (l[i], l[(i + 1) % l.len()]);
                if (a.y > mid) != (c.y > mid) {
                    xs.push(a.x + (mid - a.y) / (c.y - a.y) * (c.x - a.x));
                }
            }
        }
        xs.sort_by(f32::total_cmp);
        for pair in xs.chunks_exact(2) {
            let (l, r) = (pair[0].max(b.left()), pair[1].min(b.right()));
            if r > l {
                mesh.add_colored_rect(Rect::from_min_max(egui::pos2(l, y), egui::pos2(r, y + ROW)), colour);
            }
        }
        y += ROW;
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// The aim guide's lines (world px): for the picked light, or every light whose aim meets a picked piece, its path
/// through each stop.
pub fn aim_lines(studio: &Studio) -> Vec<Vec<Vec2>> {
    let Some(setup) = &studio.light_run.setup else { return Vec::new() };
    let picked = |id: ThingId| studio.selection.contains(id);
    let mut out = Vec::new();
    for (i, &id) in setup.lights.iter().enumerate() {
        let stops = bpe_light::reference::aim(&setup.scene, i, AIM_NM);
        let meets = stops
            .iter()
            .any(|s| usize::try_from(s.piece).ok().and_then(|p| setup.pieces.get(p)).is_some_and(|&p| picked(p)));
        if stops.len() >= 2 && (picked(id) || meets) {
            out.push(stops.iter().map(|s| to_px(Vec2::new(s.at[0] as f32, s.at[1] as f32))).collect());
        }
    }
    out
}

/// Draws the helpers: every piece's outline thin (a volume's dashed), the picked ones stronger, every light's marker
/// with an arrow along its direction (a beam with a line across its width) and its name, the aim guide, and the one
/// picked thing's turn and size dots.
pub fn paint(ui: &Ui, painter: &Painter, studio: &Studio, view: &CourseView, helpers: &[Helper]) {
    let small = egui::TextStyle::Small.resolve(ui.style());
    for h in helpers.iter().filter(|h| h.kind != SOURCE) {
        let Some((loops, closed)) = &h.outline else { continue };
        let picked = studio.selection.contains(h.id);
        let stroke = if picked { Stroke::new(1.5, style::TEXT_STRONG) } else { Stroke::new(1.0, style::MUTED) };
        for points in loops {
            let mut screen: Vec<Pos2> = points.iter().map(|p| view.to_screen(*p)).collect();
            if *closed && let Some(first) = screen.first().copied() {
                screen.push(first);
            }
            if h.kind == VOLUME {
                painter.extend(egui::Shape::dashed_line(&screen, stroke, 6.0, 4.0));
            } else {
                painter.add(egui::Shape::line(screen, stroke));
            }
        }
    }
    if !studio.light_stage.aim_off {
        for line in aim_lines(studio) {
            let screen: Vec<Pos2> = line.iter().map(|p| view.to_screen(*p)).collect();
            painter.extend(egui::Shape::dotted_line(&screen, style::TEXT_STRONG, 6.0, 1.0));
            for p in &screen[1..] {
                painter.circle_filled(*p, 2.5, style::TEXT_STRONG);
            }
        }
    }
    for h in helpers.iter().filter(|h| h.kind == SOURCE) {
        let Some(thing) = studio.scene.things.get(&h.id) else { continue };
        let at = view.to_screen(h.place);
        let picked = studio.selection.contains(h.id);
        let ink = if picked { style::TEXT_STRONG } else { style::TEXT };
        let source = studio
            .resolved
            .things
            .get(&h.id)
            .and_then(|t| t.slots.get(&SlotId::Source))
            .map(|c| SourceCard::from_params(&c.params))
            .unwrap_or_default();
        if !matches!(source.kind, SourceKind::Lamp | SourceKind::Strip) {
            let (sin, cos) = h.rotation.sin_cos();
            let way = vec2(cos, sin);
            let tip = at + way * (MARKER_R + ARROW);
            let line = Stroke::new(1.0, ink);
            painter.line_segment([at + way * MARKER_R, tip], line);
            painter.line_segment([tip, tip - way * 7.0 + way.rot90() * 4.0], line);
            painter.line_segment([tip, tip - way * 7.0 - way.rot90() * 4.0], line);
        }
        let across = match source.kind {
            SourceKind::WhiteBeam => Some(source.width),
            SourceKind::Strip | SourceKind::Panel => Some(source.length),
            _ => None,
        };
        if let Some(across) = across {
            let (sin, cos) = h.rotation.sin_cos();
            let side = vec2(-sin, cos);
            let half = (across.max(0.0) * view.scale() / 2.0).max(MARKER_R + 2.0);
            painter.line_segment([at - side * half, at + side * half], Stroke::new(1.0, ink));
        }
        painter.circle_filled(at, MARKER_R, style::PANEL);
        painter.circle_stroke(at, MARKER_R, Stroke::new(1.0, ink));
        crate::tree::paint_icon(painter, Rect::from_center_size(at, vec2(22.0, 22.0)), light::SOURCE, ink);
        if picked {
            painter.circle_stroke(at, MARKER_R + 3.0, Stroke::new(1.5, style::TEXT_STRONG));
        }
        let name = at + vec2(MARKER_R + 6.0, 0.0);
        painter.text(name, Align2::LEFT_CENTER, &thing.name, small.clone(), style::TEXT);
    }
    for h in helpers.iter().filter(|h| h.kind == RIG) {
        let Some(thing) = studio.scene.things.get(&h.id) else { continue };
        let at = view.to_screen(h.place);
        let picked = studio.selection.contains(h.id);
        let ink = if picked { style::TEXT_STRONG } else { style::TEXT };
        painter.circle_filled(at, MARKER_R, style::PANEL);
        painter.circle_stroke(at, MARKER_R, Stroke::new(1.0, ink));
        crate::tree::paint_icon(painter, Rect::from_center_size(at, vec2(22.0, 22.0)), RIG, ink);
        if picked {
            painter.circle_stroke(at, MARKER_R + 3.0, Stroke::new(1.5, style::TEXT_STRONG));
        }
        painter.text(at + vec2(MARKER_R + 6.0, 0.0), Align2::LEFT_CENTER, &thing.name, small.clone(), style::TEXT);
    }
    if studio.light_stage.ghosts {
        paint_ghosts(painter, studio, view, helpers);
    }
    if let Some(id) = studio.selection.primary {
        paint_guides(painter, studio, view, id);
    }
    if let Some(h) = handled(studio, helpers) {
        let (turn, size) = h.handles(view);
        let turn = (!rig_tools::aims(&studio.scene, h.id)).then_some(turn);
        let b = h.screen_box(view);
        if let Some(turn) = turn {
            painter.line_segment([egui::pos2(b.center().x, b.top()), turn], Stroke::new(1.0, style::TEXT_STRONG));
        }
        for p in turn.into_iter().chain(size) {
            painter.circle_filled(p, HANDLE_R, style::PANEL);
            painter.circle_stroke(p, HANDLE_R, Stroke::new(1.5, style::TEXT_STRONG));
        }
    }
}

/// How far apart Show where things go's copies are (s), and how many.
const GHOST_STEP: f32 = 0.25;
const GHOSTS: usize = 8;

/// Show where things go: each moving thing's outline (or marker) faintly where it will be a quarter second apart,
/// fading, for two seconds on.
fn paint_ghosts(painter: &Painter, studio: &Studio, view: &CourseView, now: &[Helper]) {
    for k in 1..=GHOSTS {
        let t = studio.time as f32 + GHOST_STEP * k as f32;
        let fade = 0.5 * (1.0 - (k - 1) as f32 / GHOSTS as f32);
        let ink = style::TEXT.gamma_multiply(fade);
        for h in helpers_at(studio, t) {
            let Some(was) = now.iter().find(|n| n.id == h.id) else { continue };
            let moved = was.place.distance(h.place) > 0.5 || (was.rotation - h.rotation).abs() > 1e-3;
            if !moved && was.outline == h.outline {
                continue;
            }
            match &h.outline {
                Some((loops, closed)) => {
                    for points in loops {
                        let mut screen: Vec<Pos2> = points.iter().map(|p| view.to_screen(*p)).collect();
                        if *closed && let Some(first) = screen.first().copied() {
                            screen.push(first);
                        }
                        painter.add(egui::Shape::line(screen, Stroke::new(1.0, ink)));
                    }
                }
                None => _ = painter.circle_stroke(view.to_screen(h.place), MARKER_R * 0.6, Stroke::new(1.0, ink)),
            }
        }
    }
}

/// The picked thing's moves drawn on the table: an Orbit's ring round its centre (a small square there), a Swing's
/// pivot and string, a Slide's path from where it rests.
fn paint_guides(painter: &Painter, studio: &Studio, view: &CourseView, id: ThingId) {
    use bpe_kit::modules::light_table::moves::{self, OrbitMove, SlideMove, SwingMove};
    let Some(thing) = studio.scene.things.get(&id) else { return };
    let Some(card) = studio.resolved.things.get(&id).and_then(|t| t.slots.get(&SlotId::Moves)) else { return };
    let line = Stroke::new(1.0, style::MUTED);
    let posed = Poser::new(&studio.scene, &studio.resolved).at(studio.time as f32);
    for layer in &card.layers {
        let params = card.layer_params(layer.id);
        match layer.kind.as_str() {
            moves::ORBIT => {
                let m = OrbitMove::from_params(&params);
                let centre = match m.to {
                    bpe_core::Target::Thing(other) => posed.poses.get(&other).map_or(m.centre, |p| p.pos),
                    _ => m.centre,
                };
                let ring: Vec<Pos2> = (0..=64)
                    .map(|k| {
                        let a = std::f32::consts::TAU * k as f32 / 64.0;
                        view.to_screen(centre + Vec2::new(a.cos(), m.oval.max(0.01) * a.sin()) * m.radius)
                    })
                    .collect();
                painter.extend(egui::Shape::dashed_line(&ring, line, 5.0, 4.0));
                painter.rect_stroke(
                    Rect::from_center_size(view.to_screen(centre), vec2(8.0, 8.0)),
                    0.0,
                    line,
                    egui::StrokeKind::Middle,
                );
            }
            moves::SWING => {
                let m = SwingMove::from_params(&params);
                let pivot = view.to_screen(m.pivot);
                if let Some(p) = posed.poses.get(&id) {
                    painter.line_segment([pivot, view.to_screen(p.pos)], line);
                }
                painter.circle_stroke(pivot, 4.0, line);
            }
            moves::SLIDE => {
                let m = SlideMove::from_params(&params);
                let rest = thing.transform.position;
                let path: Vec<Pos2> = light::motion::slide_line(&m).iter().map(|p| view.to_screen(rest + *p)).collect();
                painter.extend(egui::Shape::dashed_line(&path, line, 5.0, 4.0));
                for p in &m.path {
                    painter.circle_stroke(view.to_screen(rest + Vec2::from(*p)), 3.0, line);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_inside_a_closed_outline_and_near_an_open_one() {
        let square = vec![Vec2::new(0.0, 0.0), Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0), Vec2::new(0.0, 10.0)];
        assert!(inside(std::slice::from_ref(&square), Vec2::new(5.0, 5.0)));
        assert!(!inside(std::slice::from_ref(&square), Vec2::new(15.0, 5.0)));
        // A square hole in it: inside the hole is outside the piece.
        let hole: Vec<Vec2> = square.iter().map(|p| *p * 0.5 + Vec2::splat(2.5)).collect();
        assert!(!inside(&[square.clone(), hole.clone()], Vec2::new(5.0, 5.0)));
        assert!(inside(&[square, hole], Vec2::new(1.0, 5.0)));
        let line = [Vec2::new(0.0, 0.0), Vec2::new(10.0, 0.0)];
        assert_eq!(distance_to_line(&line, Vec2::new(5.0, 3.0)), 3.0);
        assert_eq!(distance_to_line(&line, Vec2::new(13.0, 4.0)), 5.0);
    }

    #[test]
    fn the_size_dot_scales_every_length_together() {
        let mut params = bpe_core::Params::default();
        params.set("form", Value::Choice("pen".into()));
        params.set("size", Value::Number(100.0));
        params.set("points", Value::Points(vec![[0.0, 0.0], [10.0, 20.0]]));
        let twice = scale_shape(&params, 2.0);
        assert_eq!(twice.get("size"), Some(&Value::Number(200.0)));
        assert_eq!(twice.get("width"), Some(&Value::Number(600.0)), "a default scaled too");
        assert_eq!(twice.get("points"), Some(&Value::Points(vec![[0.0, 0.0], [20.0, 40.0]])));
        let tiny = scale_shape(&params, 0.001);
        assert_eq!(tiny.get("gap"), Some(&Value::Number(LEAST_LENGTH)), "4 px at least");
    }
}
