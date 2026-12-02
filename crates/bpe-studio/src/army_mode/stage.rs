//! An Army scene's stage, in place of the ball preview: a strip with the side, the piece, the Field
//! size, Fit, Back to setup and what is happening, then the field as the video shows it (whole, or
//! zoomed in with the mouse wheel), where squads are placed in Setup and the battle plays.

use std::sync::Arc;

use bpe_army::{Battle, Kind, Outcome, Side};
use bpe_core::{SlotId, ThingId, Value};
use bpe_kit::things::army::Field;
use bpe_kit::things::army::field::SCREENS;
use eframe::egui::{self, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use glam::Vec2;

use super::field_view::{FieldView, Zoom};
use super::{LEAD, placing, step_at};
use crate::app::Studio;
use crate::style;

/// The height of a row of the strip's buttons.
const STRIP_H: f32 = 32.0;
/// The height of the strip's line of words under them.
const STATUS_H: f32 = 18.0;
/// How far above a squad's middle (field units) its word sits.
const WORD_ABOVE: f32 = 11.0;

/// The strip (`strip_h` high, at least a row) and the field's room inside `full`.
fn rooms(full: Rect, strip_h: f32) -> (Rect, Rect) {
    let strip = Rect::from_min_size(full.min, vec2(full.width(), strip_h.max(STRIP_H)));
    let room = Rect::from_min_max(pos2(full.left(), strip.bottom()), full.max);
    (strip, room)
}

/// "Working out the battle… 12 s".
pub fn working_words(time: f64) -> String {
    format!("Working out the battle… {} s", time.max(0.0).floor() as u64)
}

/// The words for an ended battle on the field.
pub fn outcome_words(outcome: Outcome) -> String {
    match outcome {
        Outcome::Won(side) => format!("{} won", side.name()),
        Outcome::NobodyLeft => "Nobody is left".into(),
    }
}

pub fn stage(ui: &mut Ui, studio: &mut Studio) {
    let (strip, room) = rooms(ui.available_rect_before_wrap(), studio.army_stage.strip_h);
    // The battle shown: the start in Setup, else the one worked out nearest the playhead.
    let setup = studio.army_setup();
    let shown: Option<Arc<Battle>> = if setup {
        studio.army_run.job = None;
        studio.army_run.start.clone()
    } else {
        studio.army_run.battle_at(step_at(studio.time))
    };
    strip_ui(ui, studio, strip, shown.as_deref());

    let response = ui.allocate_rect(room, Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Field"));
    let root = studio.resolved.things.get(&ThingId::ROOT);
    let s = root.map(|r| <bpe_kit::SceneSettings as bpe_core::Settings>::from_params(&r.params)).unwrap_or_default();
    let (video, field) = ((s.width, s.height), Field::of_resolved(&studio.resolved));
    // (A zoom made for another Field size is let go: the stage shows the whole new field.)
    if studio.army_stage.zoom.is_some_and(|z| z.field != field) {
        studio.army_stage.zoom = None;
    }
    let inside = room.shrink(8.0);
    let view = FieldView::new(inside, video, field, studio.army_stage.zoom);
    let panning = zoom_and_pan(ui, &response, studio, &view, field, video);
    // (This frame shows the zoom as it is now.)
    let view = FieldView::new(inside, video, field, studio.army_stage.zoom);
    studio.army_stage.view = Some(view);
    if !panning {
        placing::handle(ui, &response, studio, &view);
    }

    match &shown {
        Some(battle) => {
            let render = studio.panels.inspector.render.clone();
            let generation = studio.army_run.generation;
            super::picture::show(
                ui,
                &mut studio.army_stage.picture,
                render.as_ref(),
                &studio.resolved,
                battle,
                generation,
                view.picture,
                view.camera,
            );
        }
        None => {
            ui.painter_at(room).rect_filled(view.picture, 0.0, style::army::ground());
        }
    }
    placing::paint(ui, studio, &view);
    if !setup && let Some(battle) = &shown {
        overlays(ui, studio, &view, battle);
        if battle.step_no() != step_at(studio.time) {
            // (The thread publishes on its own: look again soon.)
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
        }
    }
}

/// The strip: the side and piece a click places, Back to setup, and what is happening.
fn strip_ui(ui: &mut Ui, studio: &mut Studio, strip: Rect, shown: Option<&Battle>) {
    ui.painter().rect_filled(strip, 0.0, style::PANEL);
    ui.painter().hline(strip.x_range(), strip.bottom(), Stroke::new(1.0, style::LINE_SOFT));
    // (One row's height: more rows wrap below it.)
    let inside = strip.shrink2(vec2(10.0, 0.0));
    let first = Rect::from_min_size(inside.min, vec2(inside.width(), STRIP_H));
    let layout = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true);
    let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(first).layout(layout));
    bar.label(RichText::new("Side:").font(style::semibold(13.0)));
    for side in Side::ALL {
        let on = studio.army_stage.side == side;
        if bar.add(style::toggle_button(side.name(), on)).on_hover_text(side_hover(side)).clicked() {
            studio.army_stage.side = side;
        }
    }
    bar.add_space(12.0);
    for kind in Kind::ALL {
        let on = studio.army_stage.piece == kind;
        if bar.add(style::toggle_button(kind.name(), on)).on_hover_text(piece_hover(kind)).clicked() {
            studio.army_stage.piece = kind;
        }
    }
    bar.add_space(12.0);
    field_size(&mut bar, studio);
    if studio.army_stage.zoom.is_some_and(|z| z.zoomed())
        && bar
            .button("Fit")
            .on_hover_text("Show the whole field again (or double-click the middle mouse button)")
            .clicked()
    {
        studio.army_stage.zoom = None;
    }
    if !studio.army_setup() {
        bar.add_space(12.0);
        if bar.button("Back to setup").on_hover_text("Stop the battle and go back to placing squads").clicked() {
            studio.set_playing(false);
            studio.seek(0.0);
        }
    }
    // What is happening, on a line of its own under the buttons, so a longer sentence never moves the
    // field: cut short with "…" when it doesn't fit.
    let said = super::status::status(studio, shown);
    let line = Rect::from_min_size(pos2(inside.left(), bar.min_rect().bottom()), vec2(inside.width(), STATUS_H));
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let mut status = ui.new_child(egui::UiBuilder::new().max_rect(line).layout(layout));
    status.add(egui::Label::new(RichText::new(said.words).color(style::TEXT)).truncate());
    if !said.hint.is_empty() {
        status.add(egui::Label::new(RichText::new(said.hint).color(style::MUTED)).truncate());
    }
    // (More rows of buttons when the stage is narrow. Never while a button is held, so the field
    // doesn't move under a drag.)
    let strip_h = (line.bottom() + 4.0 - strip.top()).max(STRIP_H);
    let held = ui.input(|i| i.pointer.any_down());
    if (strip_h - studio.army_stage.strip_h.max(STRIP_H)).abs() > 0.5 && !held {
        studio.army_stage.strip_h = strip_h;
        ui.ctx().request_repaint();
    }
}

/// The Battle card's Field size, on the strip: how many screens across the field is. A drag is one
/// undo step of its own, and so is a typed size.
fn field_size(ui: &mut Ui, studio: &mut Studio) {
    let mut now = Field::of_scene(&studio.scene).screens;
    let label = ui.label(RichText::new("Field size").font(style::semibold(13.0)));
    let size = ui
        .add(egui::DragValue::new(&mut now).range(SCREENS.0..=SCREENS.1).speed(0.05).max_decimals(1).suffix(" screens"))
        .labelled_by(label.id)
        .on_hover_text(FIELD_SIZE_HOVER);
    if size.drag_started() {
        studio.panels.inspector.own_step = true;
    }
    if size.changed()
        && let Some(card) = studio.scene.card_mut(ThingId::ROOT, SlotId::Battle)
    {
        card.params.set("field_size", Value::Number(f64::from(now)));
        if !size.dragged() {
            studio.separate_edit = true;
        }
    }
}

/// What the Field size says when the pointer rests on it.
pub const FIELD_SIZE_HOVER: &str = "How big the field is, in screens of the video. A bigger field fits much bigger \
     battles: the stage zooms out to show all of it, and the mouse wheel zooms in.";

/// Zooms the field with the mouse wheel (or a pinch) about the pointer, from the whole field to
/// [`Zoom::most`], pans it with the middle button or with Space held, and shows the whole field again
/// with a double middle-click (as Water's whole course does). Whether the view is being panned (the
/// placing then leaves the pointer alone).
fn zoom_and_pan(
    ui: &Ui,
    response: &egui::Response,
    studio: &mut Studio,
    view: &FieldView,
    field: Field,
    video: (u32, u32),
) -> bool {
    let typing = ui.ctx().text_edit_focused();
    let (wheel, pinch, middle, space, primary, moved, pointer, refit) = ui.input(|i| {
        (
            i.smooth_scroll_delta.y,
            i.zoom_delta(),
            i.pointer.middle_down(),
            !typing && i.key_down(egui::Key::Space),
            i.pointer.primary_down(),
            i.pointer.delta(),
            i.pointer.hover_pos(),
            i.pointer.button_double_clicked(egui::PointerButton::Middle),
        )
    });
    let over = pointer.is_some_and(|p| view.picture.contains(p)) && response.hovered();
    studio.army_stage.over_field = over;
    if over && refit {
        studio.army_stage.zoom = None;
        return true;
    }
    let was = studio.army_stage.zoom;
    let mut now = was;
    let factor = pinch * (wheel * 0.002).exp();
    if over
        && (factor - 1.0).abs() > 1e-4
        && let Some(p) = pointer
    {
        now = Some(view.zoom_about(video, field, was, p, factor));
    }
    let panning = (over || response.dragged()) && (middle || (space && primary));
    if panning && space && primary {
        studio.water_stage.space_hold = studio.water_stage.space_hold.map(|_| true);
    }
    if panning
        && moved != egui::Vec2::ZERO
        && let Some(z) = now.as_mut()
    {
        // (The field follows the pointer: the world point under it stays under it.)
        let off = moved / view.world_scale();
        *z = Zoom { centre: z.centre - Vec2::new(off.x, off.y), ..*z }.kept(video);
    }
    let now = now.filter(|z| z.zoomed());
    if now != was {
        studio.army_stage.zoom = now;
        ui.ctx().request_repaint();
    }
    panning || (space && over)
}

fn side_hover(side: Side) -> &'static str {
    match side {
        Side::Blue => "Place Blue squads: they fight the Red ones",
        Side::Red => "Place Red squads: they fight the Blue ones",
    }
}

fn piece_hover(kind: Kind) -> &'static str {
    match kind {
        Kind::Spearmen => "Spearmen: walk at the nearest enemy squad, in a tight block",
        Kind::Archers => "Archers: stop and shoot once an enemy is in reach, and back away from squads that come close",
        Kind::Riders => "Riders: fast; they charge archers, go round other squads and wait while spearmen are ready",
    }
}

/// Over the picture while the battle shows: the squads' words (with Show what squads are doing on,
/// for the squads in the picture), the winner, and a note while the battle is still being worked out.
fn overlays(ui: &mut Ui, studio: &Studio, view: &FieldView, battle: &Battle) {
    let room = view.picture;
    if studio.army_stage.show_doing {
        for squad in battle.squads().iter().filter(|s| s.alive > 0) {
            let at = view.to_screen(Vec2::new(squad.middle.0, squad.middle.1 - WORD_ABOVE));
            if room.contains(at) {
                pill(ui, room, at, squad.state.word(), 11.0, style::army::lite(squad.side));
            }
        }
    }
    let middle = room.center();
    if let Some(outcome) = battle.outcome() {
        pill(ui, room, middle, &outcome_words(outcome), 22.0, style::army::WORDS);
    } else if battle.step_no().abs_diff(step_at(studio.time)) > LEAD {
        // (Behind the playhead, or still the battle from before it went back.)
        pill(ui, room, middle, &working_words(studio.time), 13.0, style::army::WORDS);
    }
}

/// Words on the dark pill, centred at `at` (inside `room`, the picture). A label that senses
/// nothing, so the field under it still takes the clicks, and screen readers (and tests) find the
/// words.
fn pill(ui: &mut Ui, room: Rect, at: egui::Pos2, words: &str, size: f32, colour: egui::Color32) {
    let painter = ui.painter_at(room);
    let galley = painter.layout_no_wrap(words.to_owned(), egui::FontId::proportional(size), colour);
    let r = Rect::from_center_size(at, galley.size() + vec2(size, size * 0.5));
    painter.rect_filled(r, r.height() / 2.0, style::army::PILL);
    let label = egui::Label::new(RichText::new(words).size(size).color(colour)).selectable(false);
    ui.put(Rect::from_center_size(at, galley.size()), label);
}
