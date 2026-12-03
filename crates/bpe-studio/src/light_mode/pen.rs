//! The Light stage's Pen (plan decisions 22 and 27): clicks add points (on the grid unless Alt is held); a click on
//! the first point closes the shape, a double-click or Enter ends it open, Escape drops it. An open shape is always a
//! mirror; a closed one glass unless the strip says Mirror. **Curved** draws a smooth curve through the points. **Word**
//! makes a word in glass instead: type it, pick a font and a size, and click the table.

use bpe_core::{SlotId, ThingId, Value};
use bpe_kit::things::light_table::PIECE;
use bpe_kit::things::light_table::word::make_word;
use eframe::egui::{self, Painter, Pos2, RichText, Stroke, Ui};
use glam::Vec2;

use crate::app::Studio;
use crate::style;
use crate::water_mode::course_view::CourseView;
use crate::water_mode::rail::Tool;
use crate::water_mode::stage::MARKER_R;

/// A new word's size: a capital's height, px.
pub const WORD_SIZE: f32 = 220.0;
/// What the strip says when Make word has no word to make.
pub const NO_WORD: &str = "Type a word first.";

/// The Pen's shape being drawn and its options. The editor's own, not saved.
#[derive(Clone, Debug)]
pub struct Pen {
    /// The points clicked so far (world px).
    pub points: Vec<Vec2>,
    /// A smooth curve through the points rather than straight sides.
    pub curved: bool,
    /// A closed shape is a mirror rather than glass.
    pub mirror: bool,
    /// Clicks make a word rather than points.
    pub word_mode: bool,
    pub word: String,
    pub font: String,
    pub size: f32,
}

impl Default for Pen {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            curved: false,
            mirror: false,
            word_mode: false,
            word: String::new(),
            font: bpe_kit::text::DEFAULT_FONT.into(),
            size: WORD_SIZE,
        }
    }
}

impl Pen {
    /// Drops the shape being drawn.
    pub fn drop_shape(&mut self) {
        self.points.clear();
    }
}

/// The Pen's strip: Curved, Makes Glass or Mirror, and Word with its text, font and size.
pub fn strip(ui: &mut Ui, studio: &mut Studio) {
    let pen = &mut studio.light_stage.pen;
    if ui.add(style::toggle_button("Word", pen.word_mode)).on_hover_text("Make a word in glass").clicked() {
        pen.word_mode = !pen.word_mode;
        pen.points.clear();
    }
    if pen.word_mode {
        let edit = egui::TextEdit::singleline(&mut pen.word).hint_text("Your word").desired_width(140.0);
        let label = ui.label(RichText::new("Text").color(style::MUTED));
        ui.add(edit).labelled_by(label.id);
        let font = pen.font.clone();
        ui.menu_button(font, |ui| {
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for f in bpe_kit::text::BUILT_IN {
                    if ui.selectable_label(pen.font == f.name, f.name).clicked() {
                        pen.font = f.name.into();
                        ui.close();
                    }
                }
            });
        })
        .response
        .on_hover_text("The word's font");
        let label = ui.label(RichText::new("Size").color(style::MUTED));
        ui.add(egui::DragValue::new(&mut pen.size).range(20.0..=1200.0).suffix(" px")).labelled_by(label.id);
    } else {
        if ui
            .add(style::toggle_button("Curved", pen.curved))
            .on_hover_text("A smooth curve through the points")
            .clicked()
        {
            pen.curved = !pen.curved;
        }
        ui.label(RichText::new("Makes").color(style::MUTED));
        if ui.add(style::toggle_button("Glass", !pen.mirror)).clicked() {
            pen.mirror = false;
        }
        if ui
            .add(style::toggle_button("Mirror", pen.mirror))
            .on_hover_text("An open shape is always a mirror")
            .clicked()
        {
            pen.mirror = true;
        }
    }
}

/// The Pen on the stage: clicks, double-clicks and keys.
pub fn on_stage(ui: &Ui, response: &egui::Response, studio: &mut Studio, view: &CourseView) {
    let alt = ui.input(|i| i.modifiers.alt);
    let snap = |p: Pos2, studio: &Studio| crate::grid::snap_point(view.to_world(p), studio.grid.step(alt));
    if studio.light_stage.pen.word_mode {
        if response.clicked()
            && let Some(at) = response.interact_pointer_pos()
            && view.holds(at)
        {
            let at = snap(at, studio);
            place_word(studio, at);
        }
        return;
    }
    if response.double_clicked() {
        finish(studio, false);
        return;
    }
    if response.clicked()
        && let Some(at) = response.interact_pointer_pos()
        && view.holds(at)
    {
        let pen = &studio.light_stage.pen;
        let closes = pen.points.len() >= 3 && view.to_screen(pen.points[0]).distance(at) <= MARKER_R;
        if closes {
            finish(studio, true);
        } else {
            let p = snap(at, studio);
            studio.light_stage.pen.points.push(p);
        }
    }
    // (Not while a text box or another control has the keyboard: Enter there is its own.)
    let free = !ui.ctx().text_edit_focused() && ui.ctx().memory(|m| m.focused().is_none());
    if free && !studio.light_stage.pen.points.is_empty() {
        let none = egui::Modifiers::NONE;
        if ui.input_mut(|i| i.consume_key(none, egui::Key::Enter)) {
            finish(studio, false);
        } else if ui.input_mut(|i| i.consume_key(none, egui::Key::Escape)) {
            studio.light_stage.pen.drop_shape();
        }
    }
}

/// Makes the shape drawn so far a Piece (closed, or open), picks it and goes back to Select. A closed shape needs 3
/// points, an open one 2; fewer make nothing and drop the shape.
pub fn finish(studio: &mut Studio, closed: bool) -> Option<ThingId> {
    let pen = std::mem::take(&mut studio.light_stage.pen.points);
    let need = if closed { 3 } else { 2 };
    if pen.len() < need {
        return None;
    }
    let (curved, mirror) = (studio.light_stage.pen.curved, studio.light_stage.pen.mirror || !closed);
    let middle = pen.iter().copied().sum::<Vec2>() / pen.len() as f32;
    let points: Vec<[f32; 2]> = pen.iter().map(|p| (*p - middle).to_array()).collect();
    let id = match bpe_kit::add_thing(&mut studio.scene, &studio.kit.registry, PIECE, ThingId::ROOT) {
        Ok(id) => id,
        Err(e) => {
            studio.status = format!("Couldn't add it: {e}");
            return None;
        }
    };
    if let Some(thing) = studio.scene.things.get_mut(&id) {
        thing.name = if mirror { "Pen mirror" } else { "Pen glass" }.into();
        thing.transform.position = middle;
        if let Some(card) = thing.slots.get_mut(&SlotId::Form) {
            card.params.set("form", Value::Choice("pen".into()));
            card.params.set("points", Value::Points(points));
            card.params.set("closed", Value::Bool(closed));
            card.params.set("curved", Value::Bool(curved));
        }
        if mirror && let Some(card) = thing.slots.get_mut(&SlotId::Material) {
            card.params.set("kind", Value::Choice("silver".into()));
        }
    }
    studio.selection.set(id);
    studio.separate_edit = true;
    studio.water_stage.tool = Tool::Select;
    Some(id)
}

/// Makes the Pen's word at `at` (world px) as a Folder of glass letters, picks it and goes back to Select.
pub fn place_word(studio: &mut Studio, at: Vec2) -> Option<ThingId> {
    let pen = studio.light_stage.pen.clone();
    match make_word(&mut studio.scene, &studio.kit.registry, &pen.word, &pen.font, pen.size, at, &[]) {
        Ok(Some(folder)) => {
            studio.selection.set(folder);
            studio.separate_edit = true;
            studio.water_stage.tool = Tool::Select;
            Some(folder)
        }
        Ok(None) => {
            studio.status = NO_WORD.into();
            None
        }
        Err(e) => {
            studio.status = format!("Couldn't make the word: {e}");
            None
        }
    }
}

/// Draws the shape being drawn: its points, the sides between them and a line on to the pointer; the first point
/// ringed once a click there would close it.
pub fn paint(ui: &Ui, painter: &Painter, studio: &Studio, view: &CourseView) {
    let pen = &studio.light_stage.pen;
    if pen.points.is_empty() {
        return;
    }
    let screen: Vec<Pos2> = pen.points.iter().map(|p| view.to_screen(*p)).collect();
    let stroke = Stroke::new(1.5, style::TEXT_STRONG);
    painter.add(egui::Shape::line(screen.clone(), stroke));
    if let Some(hover) = ui.input(|i| i.pointer.hover_pos())
        && view.holds(hover)
        && let Some(last) = screen.last()
    {
        painter.add(egui::Shape::dashed_line(&[*last, hover], Stroke::new(1.0, style::TEXT), 5.0, 4.0));
        if screen.len() >= 3 && screen[0].distance(hover) <= MARKER_R {
            painter.circle_stroke(screen[0], MARKER_R, stroke);
        }
    }
    for p in &screen {
        painter.circle_filled(*p, 3.5, style::TEXT_STRONG);
    }
}
