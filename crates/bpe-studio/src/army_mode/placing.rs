//! Placing, picking and moving squads on the Army stage, in Setup only (the sketch's rules, in field
//! units): a click on the field drops one fighter, a drag lays out a squad as big as the drag, and a
//! press on a squad picks it and a drag moves it. Escape during a drag lets it go with no change.
//! Only the main mouse button places: the middle one (and Space) pans the view.

use bpe_army::{Kind, Side};
use bpe_core::ThingId;
use bpe_kit::things::army::{self, Field};
use eframe::egui::{self, Align2, Pos2, Rect, Stroke, Ui, pos2, vec2};
use glam::Vec2;

use super::field_view::FieldView;
use crate::app::Studio;
use crate::style;

/// How far (field units) the pointer goes from its press before a drag lays out a squad: less is a
/// click.
pub const PLACE_PAST: f32 = 5.0;

/// The drag under way on the stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Drag {
    /// Moving squad `id`: its place minus the pointer's (field units), and its place in the world
    /// before the drag (put back if Escape lets it go).
    Move { id: ThingId, offset: Vec2, was: Vec2 },
    /// Laying out a new squad from the press to the pointer (field units, on the field); `placing`
    /// once the pointer has gone [`PLACE_PAST`] from the press.
    Place { from: Vec2, to: Vec2, placing: bool },
    /// Let go with Escape: the rest of the drag does nothing.
    Dropped,
}

/// A squad as wide and deep as a drag of `size` (field units) lays out of `kind`.
pub fn squad_size(kind: Kind, size: Vec2) -> (u32, u32) {
    let spacing = kind.values().spacing;
    let count = |length: f32, most: u32| ((length.abs() / spacing).round() as u32).clamp(1, most);
    (count(size.x, bpe_army::MAX_WIDE), count(size.y, bpe_army::MAX_DEEP))
}

/// "27 spearmen", "1 rider".
pub fn fighters_words(count: u32, kind: Kind) -> String {
    let (one, many) = match kind {
        Kind::Spearmen => ("spearman", "spearmen"),
        Kind::Archers => ("archer", "archers"),
        Kind::Riders => ("rider", "riders"),
    };
    format!("{count} {}", if count == 1 { one } else { many })
}

/// A screen point as a place on the field (held to the field).
fn on_field(view: &FieldView, at: Pos2) -> Vec2 {
    view.to_field(at).clamp(Vec2::ZERO, view.size)
}

/// The squad the press at `at` (screen) is on, in Setup.
fn squad_under(studio: &Studio, view: &FieldView, at: Pos2) -> Option<ThingId> {
    let p = view.to_field(at);
    studio.army_run.squad_at(pos2(p.x, p.y))
}

/// Places, picks and moves squads with the field's `response`. Only in Setup: a battle on the field
/// is only watched.
pub fn handle(ui: &Ui, response: &egui::Response, studio: &mut Studio, view: &FieldView) {
    if !studio.army_setup() {
        studio.army_stage.drag = None;
        return;
    }
    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let main = egui::PointerButton::Primary;
    if response.drag_started_by(main)
        && let Some(press) = ui.input(|i| i.pointer.press_origin())
    {
        start_drag(studio, view, press);
    }
    if escape && let Some(drag) = studio.army_stage.drag {
        if let Drag::Move { id, was, .. } = drag {
            take_back_move(studio, id, was);
        }
        studio.army_stage.drag = Some(Drag::Dropped);
    }
    if response.dragged_by(main)
        && let Some(at) = response.interact_pointer_pos()
    {
        follow_drag(studio, view, at);
    }
    if response.drag_stopped_by(main) {
        if let Some(Drag::Place { from, to, placing }) = studio.army_stage.drag {
            if placing {
                let (wide, deep) = squad_size(studio.army_stage.piece, to - from);
                add(studio, wide, deep, (from + to) / 2.0);
            } else {
                add(studio, 1, 1, from);
            }
        }
        studio.army_stage.drag = None;
    } else if response.clicked()
        && let Some(at) = response.interact_pointer_pos()
    {
        match squad_under(studio, view, at) {
            Some(id) => studio.selection.set(id),
            None => add(studio, 1, 1, on_field(view, at)),
        }
    }
    if !response.dragged() && !response.drag_stopped() && !ui.input(|i| i.pointer.any_down()) {
        studio.army_stage.drag = None;
    }
}

/// A drag starts at `press` (screen): it moves the squad it is on, or lays out a new one.
fn start_drag(studio: &mut Studio, view: &FieldView, press: Pos2) {
    if let Some(id) = squad_under(studio, view, press)
        && let Some(thing) = studio.scene.things.get(&id)
    {
        let was = thing.transform.position;
        let offset = Field::of_scene(&studio.scene).to_field(was) - view.to_field(press);
        studio.selection.set(id);
        // (A move is one undo step of its own, never part of the edit before it.)
        studio.history.end_merging();
        studio.army_stage.drag = Some(Drag::Move { id, offset, was });
    } else {
        studio.selection.clear();
        let from = on_field(view, press);
        studio.army_stage.drag = Some(Drag::Place { from, to: from, placing: false });
    }
}

/// Puts squad `id` back at `was` (its world place before the move) and lets the move's undo step go:
/// a move let go with Escape leaves nothing to undo.
fn take_back_move(studio: &mut Studio, id: ThingId, was: Vec2) {
    let Some(thing) = studio.scene.things.get_mut(&id) else { return };
    thing.transform.position = was;
    if studio.history.undo.last().is_some_and(|step| step.scene == studio.scene) {
        studio.history.undo.pop();
        studio.history.end_merging();
        // (This frame's change is the move taken back, not an edit of its own.)
        studio.recorded = true;
        studio.scene_changed();
    }
}

/// The drag follows the pointer at `at` (screen).
fn follow_drag(studio: &mut Studio, view: &FieldView, at: Pos2) {
    match studio.army_stage.drag {
        Some(Drag::Move { id, offset, .. }) => {
            let card = army::squad_card(&studio.scene, id);
            let field = Field::of_scene(&studio.scene);
            let place = field.fit(card.kind.to_engine(), card.wide, card.deep, view.to_field(at) + offset);
            if let Some(thing) = studio.scene.things.get_mut(&id) {
                let to = field.to_world(place);
                if thing.transform.position != to {
                    thing.transform.position = to;
                }
            }
        }
        Some(Drag::Place { from, placing, .. }) => {
            let to = on_field(view, at);
            let placing = placing || from.distance(to) > PLACE_PAST;
            studio.army_stage.drag = Some(Drag::Place { from, to, placing });
        }
        _ => {}
    }
}

/// Adds a squad of the stage's side and piece, `wide` by `deep`, at field place `at`, picks it, and
/// makes it an undo step of its own.
fn add(studio: &mut Studio, wide: u32, deep: u32, at: Vec2) {
    let (side, kind) = (studio.army_stage.side, studio.army_stage.piece);
    let kit = studio.kit.clone();
    let at = Field::of_scene(&studio.scene).to_world(at);
    if let Ok(id) = army::add_squad(&mut studio.scene, &kit.registry, side, kind, wide, deep, at) {
        studio.selection.set(id);
        studio.separate_edit = true;
    }
}

/// The places (field units) of a `wide` by `deep` squad's fighters about its middle, as laid out.
fn slots(kind: Kind, wide: u32, deep: u32) -> impl Iterator<Item = Vec2> {
    let spacing = kind.values().spacing;
    (0..deep).flat_map(move |r| {
        (0..wide).map(move |c| {
            Vec2::new((c as f32 - (wide - 1) as f32 / 2.0) * spacing, (r as f32 - (deep - 1) as f32 / 2.0) * spacing)
        })
    })
}

/// The pill's words while a squad is laid out: "9 × 3 = 27 spearmen".
pub fn ghost_words(kind: Kind, wide: u32, deep: u32) -> String {
    format!("{wide} × {deep} = {}", fighters_words(wide * deep, kind))
}

/// The squad being laid out, and the picked squad's outline (in Setup), over the picture.
pub fn paint(ui: &Ui, studio: &Studio, view: &FieldView) {
    let painter = ui.painter_at(view.picture);
    if !studio.army_setup() {
        return;
    }
    if let Some(Drag::Place { from, to, placing: true }) = studio.army_stage.drag {
        let (side, kind) = (studio.army_stage.side, studio.army_stage.piece);
        ghost(&painter, view, side, kind, from, to);
    }
    let picked = studio.selection.primary.and_then(|id| studio.army_run.bounds(id));
    if let Some(b) = picked {
        let r = Rect::from_min_max(
            view.to_screen(Vec2::new(b.min.x, b.min.y)),
            view.to_screen(Vec2::new(b.max.x, b.max.y)),
        );
        dashed_rect(&painter, r, Stroke::new(1.5, style::army::SELECTED));
    }
}

/// The ghost of the squad a drag from `from` to `to` lays out: the drag's dashed box, the fighters
/// it would make, and the pill saying how many.
fn ghost(painter: &egui::Painter, view: &FieldView, side: Side, kind: Kind, from: Vec2, to: Vec2) {
    let (wide, deep) = squad_size(kind, to - from);
    let r = Rect::from_two_pos(view.to_screen(from), view.to_screen(to));
    dashed_rect(painter, r, Stroke::new(1.5, style::army::main(side)));
    let middle = (from + to) / 2.0;
    let radius = (kind.values().body * view.unit()).max(1.0);
    let fill = style::army::main(side).gamma_multiply(0.6);
    for at in slots(kind, wide, deep) {
        painter.circle_filled(view.to_screen(middle + at), radius, fill);
    }
    let words = ghost_words(kind, wide, deep);
    let font = egui::FontId::proportional(12.0);
    let galley = painter.layout_no_wrap(words, font, style::army::WORDS);
    let at = pos2(r.center().x, r.top() - 6.0 - galley.size().y / 2.0);
    let pill = Rect::from_center_size(at, galley.size() + vec2(14.0, 6.0));
    painter.rect_filled(pill, pill.height() / 2.0, style::army::PILL);
    painter.galley(Align2::CENTER_CENTER.anchor_size(at, galley.size()).min, galley, style::army::WORDS);
}

/// A rectangle's outline in dashes.
pub fn dashed_rect(painter: &egui::Painter, r: Rect, stroke: Stroke) {
    let ring = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    painter.extend(egui::Shape::dashed_line(&ring, stroke, 5.0, 4.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_lays_out_as_many_as_fit_its_size() {
        // 60 x 13 field units of archers (6.4 apart): 9 across, 2 deep.
        assert_eq!(squad_size(Kind::Archers, Vec2::new(60.0, 13.0)), (9, 2));
        // Drawn up and to the left too, never less than one, never past the most.
        assert_eq!(squad_size(Kind::Archers, Vec2::new(-60.0, -13.0)), (9, 2));
        assert_eq!(squad_size(Kind::Spearmen, Vec2::new(1.0, 0.0)), (1, 1));
        assert_eq!(squad_size(Kind::Spearmen, Vec2::new(9000.0, 9000.0)), (100, 50));
        assert_eq!(ghost_words(Kind::Spearmen, 9, 3), "9 × 3 = 27 spearmen");
        assert_eq!(ghost_words(Kind::Riders, 1, 1), "1 × 1 = 1 rider");
        let laid: Vec<Vec2> = slots(Kind::Spearmen, 3, 2).collect();
        assert_eq!(laid.len(), 6);
        assert_eq!(laid[0], Vec2::new(-5.2, -2.6));
        assert_eq!(laid[5], Vec2::new(5.2, 2.6));
    }
}
