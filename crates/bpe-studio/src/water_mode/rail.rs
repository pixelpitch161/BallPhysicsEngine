//! The Water, Sand and Light stages' tool rail: the stage's tools down its left edge. A Water scene has nine;
//! a Sand scene the course's four and its own Spout and Fill (Sand S2); a Light scene Select and its own Light, Glass,
//! Mirror, Screen and Volume (Light mode part 2).

use crate::style;
use bpe_core::SimKind;
use bpe_kit::things::{light_table, sand, water};
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Sense, Stroke, Ui, vec2};

/// The rail's width.
pub const RAIL_W: f32 = 44.0;
/// One tool button's side.
const BUTTON: f32 = 36.0;

/// A tool of the Water stage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Select,
    Carve,
    Piece,
    Pen,
    Pour,
    Drain,
    Lamp,
    Force,
    CameraPath,
    /// A Sand scene's: where sand pours in, and sand there at the start.
    Spout,
    Fill,
    /// A Light scene's: a light, a piece of glass, a flat mirror, a screen or a stop, a patch of smoke.
    Light,
    Glass,
    Mirror,
    Screen,
    Volume,
    /// A Light scene's coloured filters.
    Filter,
    /// A Light scene's moves and rigs (part 4).
    Rig,
}

impl Tool {
    pub const ALL: [Tool; 9] = [
        Tool::Select,
        Tool::Carve,
        Tool::Piece,
        Tool::Pen,
        Tool::Pour,
        Tool::Drain,
        Tool::Lamp,
        Tool::Force,
        Tool::CameraPath,
    ];

    /// A Sand scene's tools: the course's, then its own.
    pub const SAND: [Tool; 6] = [Tool::Select, Tool::Carve, Tool::Piece, Tool::Pen, Tool::Spout, Tool::Fill];

    /// A Light scene's tools (Camera comes with part 5).
    pub const LIGHT: [Tool; 9] = [
        Tool::Select,
        Tool::Light,
        Tool::Glass,
        Tool::Mirror,
        Tool::Filter,
        Tool::Screen,
        Tool::Volume,
        Tool::Pen,
        Tool::Rig,
    ];

    /// The tools a scene of `sim` has on its stage.
    pub fn of(sim: SimKind) -> &'static [Tool] {
        match sim {
            SimKind::Sand => &Tool::SAND,
            SimKind::Light => &Tool::LIGHT,
            _ => &Tool::ALL,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Tool::Select => "Select",
            Tool::Carve => "Carve",
            Tool::Piece => "Piece",
            Tool::Pen => "Pen",
            Tool::Pour => "Pour",
            Tool::Drain => "Drain",
            Tool::Lamp => "Lamp",
            Tool::Force => "Force",
            Tool::CameraPath => "Camera path",
            Tool::Spout => "Spout",
            Tool::Fill => "Fill",
            Tool::Light => "Light",
            Tool::Glass => "Glass",
            Tool::Mirror => "Mirror",
            Tool::Screen => "Screen",
            Tool::Volume => "Volume",
            Tool::Filter => "Filter",
            Tool::Rig => "Rig",
        }
    }

    /// One line for the strip above the stage.
    pub fn hint(self) -> &'static str {
        match self {
            Tool::Select => {
                "Click a thing to pick it. Drag it to move it, or a picked piece's dots to turn and size it."
            }
            Tool::Carve => {
                "Paint to dig the course out of the rock. Alt fills it back in. Shift draws a straight line."
            }
            Tool::Piece => "Pick a piece, then click to place it. Alt places it off the grid.",
            Tool::Pen => "Click to add points. Double-click or Enter finishes the wall, Escape drops it.",
            Tool::Pour => "Click where liquid should pour in.",
            Tool::Drain => "Click where liquid should leave.",
            Tool::Lamp => "Click where a lamp should go.",
            Tool::Force => "Click where a force should push or pull.",
            Tool::CameraPath => {
                "Click to key the camera there at the playhead. Drag a dot to move its key, Alt-click one to remove it."
            }
            Tool::Spout => "Click where sand should pour in.",
            Tool::Fill => "Click for a box of sand at the start, or drag round an area to fill it.",
            Tool::Light => "Pick a light, then click to place it. It shines to the right; turn it with its dot.",
            Tool::Glass => "Pick a piece of glass, then click to place it.",
            Tool::Mirror => "Pick a mirror, then click to place it.",
            Tool::Screen => "Pick a screen or a stop, then click to place it.",
            Tool::Volume => "Pick smoke, then click to place it.",
            Tool::Filter => "Pick a coloured filter, then click to place it.",
            Tool::Rig => "Pick what it does, then drag from the thing that moves.",
        }
    }

    /// The line for the strip in a scene with `tools` on its rail: a Light scene's Pen draws glass and mirrors.
    pub fn hint_among(self, tools: &[Tool]) -> &'static str {
        match self {
            Tool::Pen if tools.contains(&Tool::Light) => {
                "Click to add points; click the first one to close the shape. Double-click or Enter ends it open, \
                 Escape drops it."
            }
            _ => self.hint(),
        }
    }

    /// The thing kind a click with the tool adds.
    pub fn places(self) -> Option<&'static str> {
        match self {
            Tool::Pour => Some(water::POUR),
            Tool::Drain => Some(water::DRAIN),
            Tool::Lamp => Some(water::LAMP),
            Tool::Force => Some(water::FORCE),
            Tool::Spout => Some(sand::SPOUT),
            Tool::Fill => Some(sand::FILL),
            Tool::Light => Some(light_table::SOURCE),
            Tool::Glass | Tool::Mirror | Tool::Screen | Tool::Filter => Some(light_table::PIECE),
            Tool::Volume => Some(light_table::VOLUME),
            _ => None,
        }
    }
}

/// Draws the rail of `tools` in `rect` and switches `tool` to a clicked one.
pub fn show(ui: &mut Ui, rect: Rect, tool: &mut Tool, tools: &[Tool]) {
    ui.painter().rect_filled(rect, 0.0, style::PANEL);
    ui.painter().vline(rect.right(), rect.y_range(), Stroke::new(1.0, style::LINE_SOFT));
    let pad = (RAIL_W - BUTTON) / 2.0;
    for (i, t) in tools.iter().copied().enumerate() {
        let at = Rect::from_min_size(rect.min + vec2(pad, pad + i as f32 * (BUTTON + 4.0)), vec2(BUTTON, BUTTON));
        let on = *tool == t;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at));
        let (at, response) = child.allocate_exact_size(at.size(), Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, t.name()));
        let ink = if on { style::ON_LIGHT } else { style::TEXT };
        if on {
            child.painter().rect_filled(at, 3.0, style::TEXT);
        } else if response.hovered() {
            child.painter().rect_filled(at, 3.0, style::HOVER);
        }
        paint(child.painter(), at, t, ink);
        let response = response.on_hover_text(format!("{}: {}", t.name(), t.hint_among(tools)));
        if response.clicked() {
            *tool = t;
        }
    }
}

/// A tool's picture: the thing's own icon for a tool that places one, a drawn one otherwise.
fn paint(painter: &Painter, rect: Rect, tool: Tool, ink: Color32) {
    let c = rect.center();
    let r = rect.width() * 0.26;
    let stroke = Stroke::new(1.5, ink);
    match tool {
        // An arrow pointing up and to the left.
        Tool::Select => {
            let tip = c + vec2(-r * 0.8, -r);
            let points =
                vec![tip, tip + vec2(0.0, r * 1.9), tip + vec2(r * 0.55, r * 1.35), tip + vec2(r * 1.45, r * 1.35)];
            painter.add(egui::Shape::convex_polygon(points, ink, Stroke::NONE));
        }
        // A block with a round bite out of its corner.
        Tool::Carve => {
            let block = Rect::from_center_size(c, vec2(r * 2.0, r * 2.0));
            painter.rect_stroke(block, 2.0, stroke, egui::StrokeKind::Inside);
            painter.circle_filled(block.right_top() + vec2(-r * 0.35, r * 0.35), r * 0.6, ink);
        }
        // A slanted line with its two points.
        Tool::Pen => {
            let (a, b) = (c + vec2(-r, r * 0.8), c + vec2(r, -r * 0.8));
            painter.line_segment([a, b], stroke);
            painter.circle_filled(a, 2.5, ink);
            painter.circle_filled(b, 2.5, ink);
        }
        // The camera's frame with a path running through it.
        Tool::CameraPath => {
            let frame = Rect::from_center_size(c + vec2(r * 0.35, 0.0), vec2(r * 1.0, r * 1.8));
            painter.rect_stroke(frame, 1.5, stroke, egui::StrokeKind::Inside);
            let path: Vec<Pos2> = vec![c + vec2(-r * 1.2, r * 0.9), c + vec2(-r * 0.6, -r * 0.2), frame.center()];
            painter.add(egui::Shape::line(path, Stroke::new(1.2, ink)));
        }
        Tool::Piece => crate::tree::paint_icon(painter, rect, water::PIECE, ink),
        // A prism, a corner up.
        Tool::Glass => {
            let points = vec![c + vec2(0.0, -r * 1.1), c + vec2(r, r * 0.7), c + vec2(-r, r * 0.7)];
            painter.add(egui::Shape::closed_line(points, stroke));
        }
        // A slanted mirror, hatched on its back.
        Tool::Mirror => {
            let (a, b) = (c + vec2(-r, r), c + vec2(r, -r));
            painter.line_segment([a, b], Stroke::new(2.0, ink));
            for k in 1..4 {
                let on = a + (b - a) * (k as f32 / 4.0);
                painter.line_segment([on, on + vec2(r * 0.35, r * 0.35)], Stroke::new(1.0, ink));
            }
        }
        // A screen standing up, light landing on it.
        Tool::Screen => {
            painter.line_segment([c + vec2(r * 0.6, -r * 1.1), c + vec2(r * 0.6, r * 1.1)], Stroke::new(2.5, ink));
            painter.line_segment([c + vec2(-r * 1.1, 0.0), c + vec2(r * 0.3, 0.0)], stroke);
        }
        // A slab of coloured glass, light passing through it.
        Tool::Filter => {
            let slab = Rect::from_center_size(c, vec2(r * 0.9, r * 2.2));
            painter.rect_stroke(slab, 1.0, stroke, egui::StrokeKind::Inside);
            painter.rect_filled(slab.shrink(2.5), 0.0, ink.gamma_multiply(0.45));
            painter.line_segment([c + vec2(-r * 1.3, 0.0), c + vec2(r * 1.3, 0.0)], Stroke::new(1.0, ink));
        }
        // A hub with three spokes.
        Tool::Rig => crate::tree::paint_icon(painter, rect, light_table::RIG, ink),
        Tool::Light | Tool::Volume => {
            crate::tree::paint_icon(painter, rect, tool.places().expect("a placing tool"), ink)
        }
        Tool::Pour | Tool::Drain | Tool::Lamp | Tool::Force | Tool::Spout | Tool::Fill => {
            crate::tree::paint_icon(painter, rect, tool.places().expect("a placing tool"), ink)
        }
    }
}
