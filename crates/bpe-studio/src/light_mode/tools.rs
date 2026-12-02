//! The Light stage's tools and helpers (plan decisions 13 to 16): the options strip's chips for each placing tool, a
//! click that adds the chip's thing, Select's pick and drag, and the helpers drawn over the light (every piece's outline,
//! a volume's dashed, every light's marker with its direction). The Preview switch hides the helpers.

use bpe_core::{Settings, SlotId, ThingId, Value};
use bpe_kit::modules::light_table::{ShapeCard, SourceCard, SourceKind};
use bpe_kit::things::light_table::{self as light, PIECE, SOURCE, VOLUME, outline_of, pose_of, posed_px};
use eframe::egui::{self, Align2, Painter, Pos2, Rect, Stroke, Ui, vec2};
use glam::Vec2;

use crate::app::Studio;
use crate::style;
use crate::water_mode::course_view::CourseView;
use crate::water_mode::rail::Tool;
use crate::water_mode::stage::MARKER_R;

/// How near (screen points) a click must be to an open outline to pick it.
const NEAR_LINE: f32 = 6.0;
/// A light's direction arrow beyond its marker (screen points).
const ARROW: f32 = 26.0;

/// What a click with the Light tool adds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LightChip {
    #[default]
    WhiteBeam,
    RedLaser,
    GreenLaser,
    BlueLaser,
    Lamp,
}

/// What a click with the Glass tool adds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlassChip {
    #[default]
    Prism,
    Block,
    Ball,
    Lens,
}

/// What a click with the Screen tool adds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScreenChip {
    #[default]
    WhiteCard,
    BlackStop,
}

impl LightChip {
    pub const ALL: [LightChip; 5] =
        [LightChip::WhiteBeam, LightChip::RedLaser, LightChip::GreenLaser, LightChip::BlueLaser, LightChip::Lamp];

    pub fn name(self) -> &'static str {
        match self {
            LightChip::WhiteBeam => "White beam",
            LightChip::RedLaser => "Red laser",
            LightChip::GreenLaser => "Green laser",
            LightChip::BlueLaser => "Blue laser",
            LightChip::Lamp => "Lamp",
        }
    }

    /// The cards' settings it starts with.
    fn sets(self) -> Sets {
        let laser = |nm: f64| {
            vec![
                (SlotId::Source, "kind", Value::Choice("laser".into())),
                (SlotId::Source, "width", Value::Number(2.0)),
                (SlotId::Spectrum, "colour", Value::Choice("line".into())),
                (SlotId::Spectrum, "nm", Value::Number(nm)),
            ]
        };
        match self {
            LightChip::WhiteBeam => Vec::new(),
            LightChip::RedLaser => laser(638.0),
            LightChip::GreenLaser => laser(532.0),
            LightChip::BlueLaser => laser(450.0),
            LightChip::Lamp => vec![(SlotId::Source, "kind", Value::Choice("lamp".into()))],
        }
    }
}

impl GlassChip {
    pub const ALL: [GlassChip; 4] = [GlassChip::Prism, GlassChip::Block, GlassChip::Ball, GlassChip::Lens];

    pub fn name(self) -> &'static str {
        match self {
            GlassChip::Prism => "Prism",
            GlassChip::Block => "Block",
            GlassChip::Ball => "Ball",
            GlassChip::Lens => "Lens",
        }
    }

    fn sets(self) -> Sets {
        let form = |f: &str| (SlotId::Form, "form", Value::Choice(f.into()));
        match self {
            GlassChip::Prism => vec![form("prism"), (SlotId::Material, "kind", Value::Choice("flint_glass".into()))],
            GlassChip::Block => vec![form("block")],
            GlassChip::Ball => vec![form("ball")],
            GlassChip::Lens => vec![form("lens")],
        }
    }
}

impl ScreenChip {
    pub const ALL: [ScreenChip; 2] = [ScreenChip::WhiteCard, ScreenChip::BlackStop];

    pub fn name(self) -> &'static str {
        match self {
            ScreenChip::WhiteCard => "White card",
            ScreenChip::BlackStop => "Black stop",
        }
    }

    fn sets(self) -> Sets {
        let (size, kind) = match self {
            ScreenChip::WhiteCard => (300.0, "white"),
            ScreenChip::BlackStop => (150.0, "black"),
        };
        vec![
            (SlotId::Form, "form", Value::Choice("line".into())),
            (SlotId::Form, "size", Value::Number(size)),
            (SlotId::Material, "kind", Value::Choice(kind.into())),
        ]
    }
}

/// Settings on a new thing's cards: the card's slot, the setting's key and its value.
type Sets = Vec<(SlotId, &'static str, Value)>;

/// What a click with `tool` adds: the thing's kind, its name and its cards' settings (`None` for Select).
pub fn adds(studio: &Studio, tool: Tool) -> Option<(&'static str, &'static str, Sets)> {
    let stage = &studio.light_stage;
    match tool {
        Tool::Light => Some((SOURCE, stage.light.name(), stage.light.sets())),
        Tool::Glass => Some((PIECE, stage.glass.name(), stage.glass.sets())),
        Tool::Mirror => Some((
            PIECE,
            "Flat mirror",
            vec![
                (SlotId::Form, "form", Value::Choice("line".into())),
                (SlotId::Form, "size", Value::Number(200.0)),
                (SlotId::Material, "kind", Value::Choice("mirror".into())),
            ],
        )),
        Tool::Screen => Some((PIECE, stage.screen.name(), stage.screen.sets())),
        Tool::Volume => Some((
            VOLUME,
            "Smoke patch",
            vec![(SlotId::Form, "form", Value::Choice("ball".into())), (SlotId::Form, "size", Value::Number(300.0))],
        )),
        _ => None,
    }
}

/// The options strip's chips for `tool`, the picked one remembered on the stage.
pub fn chips(ui: &mut Ui, studio: &mut Studio, tool: Tool) {
    let stage = &mut studio.light_stage;
    fn row<T: Copy + PartialEq>(ui: &mut Ui, all: &[T], picked: &mut T, name: fn(T) -> &'static str) {
        for chip in all {
            if ui.selectable_label(*picked == *chip, name(*chip)).clicked() {
                *picked = *chip;
            }
        }
    }
    match tool {
        Tool::Light => row(ui, &LightChip::ALL, &mut stage.light, LightChip::name),
        Tool::Glass => row(ui, &GlassChip::ALL, &mut stage.glass, GlassChip::name),
        Tool::Screen => row(ui, &ScreenChip::ALL, &mut stage.screen, ScreenChip::name),
        _ => {}
    }
}

/// Adds what `tool` adds at the world point `at`, names it after its chip, picks it and goes back to Select, in one
/// undo step.
pub fn place(studio: &mut Studio, tool: Tool, at: Vec2) {
    let Some((kind, name, sets)) = adds(studio, tool) else { return };
    let reg = &studio.kit.registry;
    match bpe_kit::add_thing(&mut studio.scene, reg, kind, ThingId::ROOT) {
        Ok(id) => {
            if let Some(thing) = studio.scene.things.get_mut(&id) {
                thing.name = name.into();
                thing.transform.position = at;
                for (slot, key, value) in sets {
                    if let Some(card) = thing.slots.get_mut(&slot) {
                        card.params.set(key, value);
                    }
                }
            }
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
    /// A piece's or a volume's outline (world pixels) and whether it is closed.
    pub outline: Option<(Vec<Vec2>, bool)>,
}

/// Every enabled Light thing in the scene's order.
pub fn helpers(studio: &Studio) -> Vec<Helper> {
    let scene = &studio.scene;
    let mut out = Vec::new();
    for &id in &scene.order {
        let (Some(thing), Some(resolved)) = (scene.things.get(&id), studio.resolved.things.get(&id)) else { continue };
        let kind = match thing.kind.as_str() {
            SOURCE => SOURCE,
            PIECE => PIECE,
            VOLUME => VOLUME,
            _ => continue,
        };
        let (place, rotation) = (thing.transform.position, thing.transform.rotation);
        let outline = (kind != SOURCE).then(|| {
            let shape =
                resolved.slots.get(&SlotId::Form).map(|c| ShapeCard::from_params(&c.params)).unwrap_or_default();
            posed_px(&outline_of(&shape), pose_of(place, rotation))
        });
        out.push(Helper { id, kind, place, rotation, outline });
    }
    out
}

/// The thing under the screen point `at`: a light's marker first (the last drawn first), then the pieces and volumes in
/// the list's order (inside a closed outline, or near an open one).
pub fn thing_at(helpers: &[Helper], view: &CourseView, at: Pos2) -> Option<ThingId> {
    let near = |p: Vec2| view.to_screen(p).distance(at) <= MARKER_R + 1.0;
    if let Some(h) = helpers.iter().rev().find(|h| h.kind == SOURCE && near(h.place)) {
        return Some(h.id);
    }
    let world = view.to_world(at);
    let reach = NEAR_LINE / view.scale();
    helpers.iter().find_map(|h| {
        let (points, closed) = h.outline.as_ref()?;
        let hit = if *closed { inside(points, world) } else { distance_to_line(points, world) <= reach };
        hit.then_some(h.id)
    })
}

/// Whether `p` is inside the closed polygon `points`.
fn inside(points: &[Vec2], p: Vec2) -> bool {
    let mut odd = false;
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            odd = !odd;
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

/// Select on the stage: a click picks the thing under the pointer (an empty click clears the pick); a drag moves it,
/// snapped to the grid unless Alt is held.
pub fn select(ui: &Ui, response: &egui::Response, studio: &mut Studio, view: &CourseView, helpers: &[Helper]) {
    if response.drag_started()
        && let Some(press) = ui.input(|i| i.pointer.press_origin())
        && view.holds(press)
        && let Some(id) = thing_at(helpers, view, press)
        && let Some(thing) = studio.scene.things.get(&id)
    {
        studio.selection.set(id);
        studio.water_stage.drag = Some((id, thing.transform.position - view.to_world(press)));
    }
    if response.dragged()
        && let Some(at) = response.interact_pointer_pos()
        && let Some((id, held)) = studio.water_stage.drag
    {
        let alt = ui.input(|i| i.modifiers.alt);
        let to = crate::grid::snap_point(view.to_world(at) + held, studio.grid.step(alt));
        if let Some(thing) = studio.scene.things.get_mut(&id)
            && thing.transform.position != to
        {
            thing.transform.position = to;
        }
    }
    if !response.dragged() {
        studio.water_stage.drag = None;
    }
    if response.clicked()
        && let Some(at) = response.interact_pointer_pos()
        && view.holds(at)
    {
        match thing_at(helpers, view, at) {
            Some(id) => studio.selection.set(id),
            None => studio.selection.clear(),
        }
    }
}

/// Draws the helpers: every piece's outline thin (a volume's dashed), the picked ones stronger, and every light's
/// marker with an arrow along its direction (a beam with a line across its width) and its name.
pub fn paint(ui: &Ui, painter: &Painter, studio: &Studio, view: &CourseView, helpers: &[Helper]) {
    let small = egui::TextStyle::Small.resolve(ui.style());
    for h in helpers.iter().filter(|h| h.kind != SOURCE) {
        let Some((points, closed)) = &h.outline else { continue };
        let picked = studio.selection.contains(h.id);
        let stroke = if picked { Stroke::new(1.5, style::TEXT_STRONG) } else { Stroke::new(1.0, style::MUTED) };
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
        if source.kind != SourceKind::Lamp {
            let (sin, cos) = h.rotation.sin_cos();
            let way = vec2(cos, sin);
            let tip = at + way * (MARKER_R + ARROW);
            let line = Stroke::new(1.0, ink);
            painter.line_segment([at + way * MARKER_R, tip], line);
            painter.line_segment([tip, tip - way * 7.0 + way.rot90() * 4.0], line);
            painter.line_segment([tip, tip - way * 7.0 - way.rot90() * 4.0], line);
            if source.kind == SourceKind::WhiteBeam {
                let half = (source.width.max(0.0) * view.scale() / 2.0).max(MARKER_R + 2.0);
                painter.line_segment([at - way.rot90() * half, at + way.rot90() * half], line);
            }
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_inside_a_closed_outline_and_near_an_open_one() {
        let square = [Vec2::new(0.0, 0.0), Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0), Vec2::new(0.0, 10.0)];
        assert!(inside(&square, Vec2::new(5.0, 5.0)));
        assert!(!inside(&square, Vec2::new(15.0, 5.0)));
        let line = [Vec2::new(0.0, 0.0), Vec2::new(10.0, 0.0)];
        assert_eq!(distance_to_line(&line, Vec2::new(5.0, 3.0)), 3.0);
        assert_eq!(distance_to_line(&line, Vec2::new(13.0, 4.0)), 5.0);
    }
}
