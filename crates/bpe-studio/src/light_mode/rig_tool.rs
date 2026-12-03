//! The Rig tool (Light mode part 4, plan decision 28): chips on the strip for what it does, then a drag on the table
//! from the thing that moves. Orbit, Ride on and Aim at drag to what it follows (or, for Orbit and Aim at, to a point);
//! Spin is a click on the thing; Copy around drags from a piece to the wheel's middle; Mirror copy drags the mirror
//! line; Copy in a row drags one step; Copy in a grid drags the step across and down; + Rig clicks a Rig onto the
//! table. Each is one undo step and keeps the tool in hand.

use bpe_core::ThingId;
use bpe_kit::modules::light_table::moves;
use bpe_kit::things::light_table::RIG;
use bpe_kit::things::light_table::rig_tools::{self, Around};
use eframe::egui::{self, Painter, RichText, Stroke, Ui};
use glam::Vec2;

use super::tools::{Helper, thing_at};
use crate::app::Studio;
use crate::style;
use crate::water_mode::course_view::CourseView;

/// What the Rig tool does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RigChip {
    #[default]
    Orbit,
    RideOn,
    AimAt,
    Spin,
    CopyAround,
    MirrorCopy,
    CopyInARow,
    CopyInAGrid,
    AddRig,
}

impl RigChip {
    pub const ALL: [RigChip; 9] = [
        RigChip::Orbit,
        RigChip::RideOn,
        RigChip::AimAt,
        RigChip::Spin,
        RigChip::CopyAround,
        RigChip::MirrorCopy,
        RigChip::CopyInARow,
        RigChip::CopyInAGrid,
        RigChip::AddRig,
    ];

    pub fn name(self) -> &'static str {
        match self {
            RigChip::Orbit => "Orbit",
            RigChip::RideOn => "Ride on",
            RigChip::AimAt => "Aim at",
            RigChip::Spin => "Spin",
            RigChip::CopyAround => "Copy around",
            RigChip::MirrorCopy => "Mirror copy",
            RigChip::CopyInARow => "Copy in a row",
            RigChip::CopyInAGrid => "Copy in a grid",
            RigChip::AddRig => "+ Rig",
        }
    }

    /// What to do with it, for the strip.
    pub fn hint(self) -> &'static str {
        match self {
            RigChip::Orbit => "Drag from a thing to what it goes round (a thing, or any point).",
            RigChip::RideOn => "Drag from a thing to the thing it rides on: it moves and turns with it.",
            RigChip::AimAt => "Drag from a thing to what it keeps pointing at (a thing, or any point).",
            RigChip::Spin => "Click a thing to set it spinning.",
            RigChip::CopyAround => "Drag from a piece to the middle of the wheel: copies go evenly round it on a Rig.",
            RigChip::MirrorCopy => "Drag a mirror line: the picked things get mirrored copies across it.",
            RigChip::CopyInARow => "Drag from a thing one step along: copies go on in a row.",
            RigChip::CopyInAGrid => "Drag from a thing one step across and down: copies fill a grid.",
            RigChip::AddRig => "Click to add a Rig: an invisible hub that things can ride on.",
        }
    }
}

/// The Rig tool's state: its chip, its counts and the drag under way.
#[derive(Clone, Debug)]
pub struct RigTool {
    pub chip: RigChip,
    /// Copy around's count, Copy in a row's, and a grid's columns and rows.
    pub around: usize,
    pub row: usize,
    pub columns: usize,
    pub rows: usize,
    /// The drag under way: the thing it started on and where (world px).
    drag: Option<(Option<ThingId>, Vec2)>,
}

impl Default for RigTool {
    fn default() -> Self {
        RigTool { chip: RigChip::default(), around: 6, row: 5, columns: 3, rows: 3, drag: None }
    }
}

impl RigTool {
    pub fn drop_drag(&mut self) {
        self.drag = None;
    }
}

/// The strip: the chips, and the count the picked one uses.
pub fn strip(ui: &mut Ui, studio: &mut Studio) {
    let rig = &mut studio.light_stage.rig;
    for chip in RigChip::ALL {
        let on = rig.chip == chip;
        if ui.add(style::toggle_button(chip.name(), on)).on_hover_text(chip.hint()).clicked() {
            rig.chip = chip;
            rig.drag = None;
        }
    }
    let count = |ui: &mut Ui, label: &str, n: &mut usize, lo: usize, hi: usize| {
        let name = ui.label(RichText::new(label).color(style::MUTED));
        ui.add(egui::DragValue::new(n).range(lo..=hi).speed(0.1)).labelled_by(name.id);
    };
    match rig.chip {
        RigChip::CopyAround => count(ui, "How many", &mut rig.around, 2, rig_tools::MOST_AROUND),
        RigChip::CopyInARow => count(ui, "How many", &mut rig.row, 2, 64),
        RigChip::CopyInAGrid => {
            count(ui, "Across", &mut rig.columns, 1, 16);
            count(ui, "Down", &mut rig.rows, 1, 16);
        }
        _ => {}
    }
    ui.label(RichText::new(rig.chip.hint()).color(style::MUTED));
}

/// The Rig tool on the stage: clicks and drags.
pub fn on_stage(ui: &Ui, response: &egui::Response, studio: &mut Studio, view: &CourseView, helpers: &[Helper]) {
    let chip = studio.light_stage.rig.chip;
    let alt = ui.input(|i| i.modifiers.alt);
    if response.drag_started()
        && let Some(press) = ui.input(|i| i.pointer.press_origin())
        && view.holds(press)
    {
        let from = thing_at(helpers, view, press);
        let start = from.and_then(|id| helpers.iter().find(|h| h.id == id)).map_or(view.to_world(press), |h| h.place);
        studio.light_stage.rig.drag = Some((from, start));
    }
    if response.drag_stopped()
        && let Some((from, start)) = studio.light_stage.rig.drag.take()
        && let Some(at) = response.interact_pointer_pos()
    {
        let to = thing_at(helpers, view, at).filter(|t| Some(*t) != from);
        let end = to
            .and_then(|id| helpers.iter().find(|h| h.id == id))
            .map_or_else(|| crate::grid::snap_point(view.to_world(at), studio.grid.step(alt)), |h| h.place);
        dragged(studio, chip, from, start, to, end);
    }
    if response.clicked()
        && let Some(at) = response.interact_pointer_pos()
        && view.holds(at)
    {
        let reg = &studio.kit.registry;
        let result = match chip {
            RigChip::Spin => match thing_at(helpers, view, at) {
                Some(id) => rig_tools::add_move(&mut studio.scene, reg, id, moves::SPIN).map(|_| id),
                None => Err("Click a thing to set it spinning.".into()),
            },
            RigChip::AddRig => {
                let place = crate::grid::snap_point(view.to_world(at), studio.grid.step(alt));
                let added = bpe_kit::add_thing(&mut studio.scene, reg, RIG, ThingId::ROOT).map_err(|e| e.to_string());
                if let Ok(id) = added
                    && let Some(t) = studio.scene.things.get_mut(&id)
                {
                    t.transform.position = place;
                }
                added
            }
            _ => return,
        };
        done(studio, result);
    }
}

/// What a drag from `from` (at `start`) to `to` (at `end`) does with `chip`.
fn dragged(studio: &mut Studio, chip: RigChip, from: Option<ThingId>, start: Vec2, to: Option<ThingId>, end: Vec2) {
    let reg = &studio.kit.registry;
    let time = studio.time as f32;
    let around = to.map_or(Around::Point(end), Around::Thing);
    let scene = &mut studio.scene;
    let need_from = "Start the drag on a thing.";
    let result: Result<ThingId, String> = match chip {
        RigChip::Orbit => {
            from.ok_or(need_from.into()).and_then(|f| rig_tools::orbit(scene, reg, f, around, time).map(|_| f))
        }
        RigChip::AimAt => {
            from.ok_or(need_from.into()).and_then(|f| rig_tools::aim(scene, reg, f, around, time).map(|_| f))
        }
        RigChip::RideOn => match (from, to) {
            (Some(f), Some(t)) => rig_tools::ride(scene, reg, f, t, time).map(|_| f),
            (None, _) => Err(need_from.into()),
            (_, None) => Err("End the drag on the thing it rides on.".into()),
        },
        RigChip::CopyAround => from
            .ok_or(need_from.into())
            .and_then(|f| rig_tools::copy_around(scene, reg, f, end, studio.light_stage.rig.around)),
        RigChip::MirrorCopy => {
            let mut ids = studio.selection.all(scene);
            if ids.is_empty() {
                ids.extend(from);
            }
            rig_tools::mirror_copy(scene, reg, &ids, start, end)
                .and_then(|copies| copies.first().copied().ok_or("Pick the things to mirror first.".into()))
        }
        RigChip::CopyInARow | RigChip::CopyInAGrid => match from {
            None => Err(need_from.into()),
            Some(f) => {
                let mut ids = studio.selection.all(scene);
                if !ids.contains(&f) {
                    ids = vec![f];
                }
                let step = end - start;
                let copies = if chip == RigChip::CopyInARow {
                    rig_tools::copy_row(scene, reg, &ids, step, studio.light_stage.rig.row)
                } else {
                    let (across, down) = (Vec2::new(step.x, 0.0), Vec2::new(0.0, step.y));
                    let rig = &studio.light_stage.rig;
                    rig_tools::copy_grid(scene, reg, &ids, across, down, rig.columns, rig.rows)
                };
                copies.last().copied().ok_or("Nothing could be copied.".into())
            }
        },
        RigChip::Spin | RigChip::AddRig => return,
    };
    done(studio, result);
}

/// After a Rig tool edit: picks what it made, one undo step; or says why not.
fn done(studio: &mut Studio, result: Result<ThingId, String>) {
    match result {
        Ok(id) => {
            studio.selection.set(id);
            studio.separate_edit = true;
            studio.light_stage.loops = None;
        }
        Err(e) => studio.status = e,
    }
}

/// The drag under way: a line from where it started to the pointer.
pub fn paint(ui: &Ui, painter: &Painter, studio: &Studio, view: &CourseView) {
    let Some((_, start)) = studio.light_stage.rig.drag else { return };
    let Some(at) = ui.input(|i| i.pointer.hover_pos()) else { return };
    let from = view.to_screen(start);
    painter.extend(egui::Shape::dashed_line(&[from, at], Stroke::new(1.5, style::TEXT_STRONG), 6.0, 4.0));
    painter.circle_filled(from, 3.0, style::TEXT_STRONG);
    if studio.light_stage.rig.chip == RigChip::CopyAround {
        painter.circle_stroke(at, from.distance(at), Stroke::new(1.0, style::MUTED));
    }
}
