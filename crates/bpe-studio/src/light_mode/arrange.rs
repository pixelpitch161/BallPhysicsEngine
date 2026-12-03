//! Arranging Light things (plan decision 31): **Align** the picked things' boxes (left, centre, right, top, middle,
//! bottom) and **Space evenly** across or down, from Select's strip when two or more are picked; the arrow keys move
//! the picked things 1 px (Shift: 10) and `[` `]` turn them 15° (Alt: 1°); a pasted or duplicated Light thing moves
//! 20 px right and down so it shows beside its original. Each is one undo step.

use bpe_core::ThingId;
use eframe::egui::{self, Key, Modifiers, Rect, Ui};
use glam::Vec2;

use super::tools::{Helper, helpers};
use crate::app::Studio;
use crate::style;

/// How far a pasted or duplicated Light thing moves from its original (px).
pub const PASTE_SHIFT: Vec2 = Vec2::new(20.0, 20.0);

/// The ways the picked things line up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Centre,
    Right,
    Top,
    Middle,
    Bottom,
}

impl Align {
    pub const ALL: [Align; 6] = [Align::Left, Align::Centre, Align::Right, Align::Top, Align::Middle, Align::Bottom];

    pub fn name(self) -> &'static str {
        match self {
            Align::Left => "Left",
            Align::Centre => "Centre",
            Align::Right => "Right",
            Align::Top => "Top",
            Align::Middle => "Middle",
            Align::Bottom => "Bottom",
        }
    }
}

/// Each picked Light thing's box in world px (y down): round its outline, or its place for a light.
fn boxes(studio: &Studio) -> Vec<(ThingId, Rect)> {
    let picked = studio.selection.all(&studio.scene);
    helpers(studio).into_iter().filter(|h| picked.contains(&h.id)).map(|h| (h.id, world_box(&h))).collect()
}

/// A helper's box in world px.
fn world_box(h: &Helper) -> Rect {
    match &h.outline {
        Some((loops, _)) if loops.iter().any(|l| !l.is_empty()) => {
            let p: Vec<egui::Pos2> = loops.iter().flatten().map(|p| egui::pos2(p.x, p.y)).collect();
            Rect::from_points(&p)
        }
        _ => Rect::from_center_size(egui::pos2(h.place.x, h.place.y), egui::Vec2::ZERO),
    }
}

/// Moves thing `id` by `by` (world px).
fn shift(studio: &mut Studio, id: ThingId, by: Vec2) {
    if by != Vec2::ZERO
        && let Some(thing) = studio.scene.things.get_mut(&id)
    {
        thing.transform.position += by;
    }
}

/// Lines the picked things' boxes up `how` along the box round them all.
pub fn align(studio: &mut Studio, how: Align) {
    let boxes = boxes(studio);
    if boxes.len() < 2 {
        return;
    }
    let all = boxes.iter().fold(Rect::NOTHING, |a, (_, b)| a.union(*b));
    for (id, b) in boxes {
        let by = match how {
            Align::Left => Vec2::new(all.left() - b.left(), 0.0),
            Align::Centre => Vec2::new(all.center().x - b.center().x, 0.0),
            Align::Right => Vec2::new(all.right() - b.right(), 0.0),
            Align::Top => Vec2::new(0.0, all.top() - b.top()),
            Align::Middle => Vec2::new(0.0, all.center().y - b.center().y),
            Align::Bottom => Vec2::new(0.0, all.bottom() - b.bottom()),
        };
        shift(studio, id, by);
    }
    studio.separate_edit = true;
}

/// Spaces the picked things evenly across (`across`) or down: the first and last stay, the gaps between the boxes
/// between them made equal.
pub fn space_evenly(studio: &mut Studio, across: bool) {
    let mut boxes = boxes(studio);
    if boxes.len() < 3 {
        return;
    }
    let lo = |b: &Rect| if across { b.left() } else { b.top() };
    let len = |b: &Rect| if across { b.width() } else { b.height() };
    boxes.sort_by(|a, b| lo(&a.1).total_cmp(&lo(&b.1)));
    let (first, last) = (&boxes[0].1, &boxes[boxes.len() - 1].1);
    let room = lo(last) + len(last) - lo(first);
    let taken: f32 = boxes.iter().map(|(_, b)| len(b)).sum();
    let gap = (room - taken) / (boxes.len() - 1) as f32;
    let mut at = lo(first);
    let moves: Vec<(ThingId, f32)> = boxes
        .iter()
        .map(|(id, b)| {
            let by = at - lo(b);
            at += len(b) + gap;
            (*id, by)
        })
        .collect();
    for (id, by) in moves {
        shift(studio, id, if across { Vec2::new(by, 0.0) } else { Vec2::new(0.0, by) });
    }
    studio.separate_edit = true;
}

/// Select's strip in a Light scene: the Probe and Aim guide switches, and Align and Space evenly with two or more
/// picked.
pub fn strip(ui: &mut Ui, studio: &mut Studio) {
    let stage = &mut studio.light_stage;
    let probe = ui.add(style::toggle_button("Probe", !stage.probe_off));
    if probe.on_hover_text("Rest the pointer on the table to see the light there").clicked() {
        stage.probe_off = !stage.probe_off;
    }
    let aim = ui.add(style::toggle_button("Aim guide", !stage.aim_off));
    if aim.on_hover_text("Show where the picked light's beam goes").clicked() {
        stage.aim_off = !stage.aim_off;
    }
    let ghosts = ui.add(style::toggle_button("Show where things go", stage.ghosts));
    if ghosts
        .on_hover_text("Faint copies of the moving things a quarter of a second apart, for two seconds on")
        .clicked()
    {
        stage.ghosts = !stage.ghosts;
    }
    let picked = studio.selection.all(&studio.scene).len();
    if picked >= 2 {
        ui.menu_button("Align", |ui| {
            for how in Align::ALL {
                if ui.button(how.name()).clicked() {
                    align(studio, how);
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text("Line the picked things up");
    }
    if picked >= 3 {
        ui.menu_button("Space evenly", |ui| {
            if ui.button("Across").clicked() {
                space_evenly(studio, true);
                ui.close();
            }
            if ui.button("Down").clicked() {
                space_evenly(studio, false);
                ui.close();
            }
        })
        .response
        .on_hover_text("Make the gaps between the picked things equal");
    }
}

/// The keys that move and turn the picked things in a Light scene. Reads them only when something is picked (the
/// arrows step frames otherwise). Whether a key was used.
pub fn keys(studio: &mut Studio, ctx: &egui::Context) -> bool {
    let picked = on_table_under(&studio.scene, &studio.selection.all(&studio.scene));
    if picked.is_empty() {
        return false;
    }
    let pressed = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
    let mut by = Vec2::ZERO;
    for (key, way) in
        [(Key::ArrowLeft, -Vec2::X), (Key::ArrowRight, Vec2::X), (Key::ArrowUp, -Vec2::Y), (Key::ArrowDown, Vec2::Y)]
    {
        if pressed(Modifiers::SHIFT, key) {
            by += way * 10.0;
        } else if pressed(Modifiers::NONE, key) {
            by += way;
        }
    }
    let mut turn = 0.0;
    for (key, way) in [(Key::OpenBracket, -1.0), (Key::CloseBracket, 1.0)] {
        if pressed(Modifiers::ALT, key) {
            turn += way * 1f32.to_radians();
        } else if pressed(Modifiers::NONE, key) {
            turn += way * 15f32.to_radians();
        }
    }
    if by == Vec2::ZERO && turn == 0.0 {
        return false;
    }
    for id in picked {
        if let Some(thing) = studio.scene.things.get_mut(&id) {
            thing.transform.position += by;
            thing.transform.rotation += turn;
        }
    }
    studio.separate_edit = true;
    true
}

/// `ids` and every thing under them that stands on the table (a Light, Piece, Volume or Rig): a Folder's own place
/// moves nothing, its things each have theirs.
pub fn on_table_under(scene: &bpe_core::Scene, ids: &[ThingId]) -> Vec<ThingId> {
    use bpe_kit::things::light_table::{PIECE, RIG, SOURCE, VOLUME};
    let under = |mut id: ThingId| loop {
        if ids.contains(&id) {
            return true;
        }
        match scene.things.get(&id).and_then(|t| t.parent) {
            Some(parent) => id = parent,
            None => return false,
        }
    };
    scene
        .order
        .iter()
        .copied()
        .filter(|id| matches!(scene.things[id].kind.as_str(), SOURCE | PIECE | VOLUME | RIG) && under(*id))
        .collect()
}

/// Moves `ids` (just pasted or duplicated into a Light scene) and what is under them [`PASTE_SHIFT`] so they show
/// beside their originals. Other scenes' things stay where they are.
pub fn shift_new(scene: &mut bpe_core::Scene, ids: &[ThingId]) {
    if scene.sim != bpe_core::SimKind::Light {
        return;
    }
    for id in on_table_under(scene, ids) {
        if let Some(thing) = scene.things.get_mut(&id) {
            thing.transform.position += PASTE_SHIFT;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn studio_with_three() -> (Studio, Vec<ThingId>) {
        let mut studio = Studio::headless_light();
        let reg = bpe_kit::registry();
        let ready = bpe_kit::things::light_table::palette::find("block").unwrap();
        let ids: Vec<ThingId> = [(-300.0, 0.0), (10.0, 40.0), (400.0, -90.0)]
            .iter()
            .map(|&(x, y)| {
                bpe_kit::things::light_table::palette::add_ready(
                    &mut studio.scene,
                    &reg,
                    &ready,
                    Vec2::new(x, y),
                    0.0,
                    ThingId::ROOT,
                )
                .unwrap()
            })
            .collect();
        studio.scene_changed();
        studio.selection.set(ids[0]);
        studio.selection.toggle(ids[1]);
        studio.selection.toggle(ids[2]);
        (studio, ids)
    }

    #[test]
    fn align_and_space_evenly_move_the_picked_boxes() {
        let (mut studio, ids) = studio_with_three();
        align(&mut studio, Align::Top);
        studio.scene_changed();
        let tops: Vec<f32> = boxes(&studio).iter().map(|(_, b)| b.top()).collect();
        assert!(tops.windows(2).all(|w| (w[0] - w[1]).abs() < 0.01), "{tops:?}");
        // Moved to the box round them all: the highest's top.
        assert!((studio.scene.things[&ids[2]].transform.position.y - -90.0).abs() < 0.01);
        // Spaced evenly across: middles evenly apart (the boxes are the same size).
        studio.scene.things.get_mut(&ids[1]).unwrap().transform.position.x = 300.0;
        studio.scene_changed();
        space_evenly(&mut studio, true);
        let xs: Vec<f32> = ids.iter().map(|id| studio.scene.things[id].transform.position.x).collect();
        assert!((xs[0] - -300.0).abs() < 0.01 && (xs[1] - 50.0).abs() < 0.01 && (xs[2] - 400.0).abs() < 0.01, "{xs:?}");
    }
}
