//! A Water scene's stage, in place of the ball preview (Water mode part 1): a strip with the
//! active tool's hint, the tool rail, and the course fitted to the room with the camera's shot
//! and a marker for each thing that is at a place. Since part 2b the water plays on it at draft
//! detail, drawn in the plain look (`draft`, `picture`); since part 3 the Piece and Pen tools add
//! pieces and walls, and Select moves, turns, sizes and moulds them (`piece_tool`, `pen_tool`,
//! `solid_edit`).

use super::course_view::CourseView;
use super::draft::frame_of;
use super::final_job::WaterView;
use super::final_view::{self, FinalShown};
use super::picture::{Rock, Shown};
use super::rail::{self, RAIL_W, Tool};
use crate::app::Studio;
use crate::style;
use bpe_core::{Settings, SlotId, ThingId};
use bpe_kit::modules::water::{Keep, ReadyLook, SCREEN, WaterWorld};
use bpe_kit::things::water;
use bpe_water::SolidField;
use bpe_water::draw::look::{Look, Quality};
use eframe::egui::{self, Align2, Pos2, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use glam::Vec2;

/// The strip's height a row.
pub(crate) const STRIP_H: f32 = 32.0;
/// The least the strip shows, whatever tool is in hand: two rows and the gap between them (R5), so
/// it doesn't jump as tools with more or fewer controls are picked.
const LEAST_STRIP_H: f32 = 2.0 * STRIP_H + ROW_GAP;
/// The gap egui leaves between a wrapped strip's rows (the Design System's item spacing).
const ROW_GAP: f32 = 6.0;
/// The room the Use a look menu takes at the strip's right end.
const LOOK_MENU_W: f32 = 100.0;
/// A marker's radius, and how close a click must land to pick it.
pub(crate) const MARKER_R: f32 = 11.0;

/// What the Water stage keeps between frames.
#[derive(Default)]
pub struct WaterStage {
    pub tool: Tool,
    /// The thing being dragged, and where it is held: its place minus the pointer's world point.
    pub(crate) drag: Option<(ThingId, Vec2)>,
    /// Where the course was drawn last frame.
    pub view: Option<CourseView>,
    /// Goes up whenever the carve stroke being painted changes (or is let go or dropped), so the
    /// picture shows its rock.
    pub field_version: u64,
    /// The strip's height (at least two rows; more when a tool has needed more at this width, and
    /// it doesn't shrink back until the width changes), the width it was made for, and the height
    /// the tool in hand needed last frame.
    strip_h: f32,
    strip_width: f32,
    strip_need: f32,
    /// The course as it will be, being worked out on a thread of its own (at a fine draft cell it
    /// takes longer than a frame; Water fixes R1).
    preview_work: Option<PreviewWork>,
    /// The Carve tool's brush, and the stroke it is painting.
    pub brush: super::carve_tool::CarveBrush,
    pub painting: Option<super::carve_tool::Painting>,
    /// The Piece tool's next piece, and the Pen's next wall.
    pub piece: super::piece_tool::PieceBrush,
    pub pen: super::pen_tool::PenBrush,
    /// The wall being drawn with the Pen (world points).
    pub line: Option<Vec<Vec2>>,
    /// The handle Select is dragging, and whether a piece or wall is being moved or moulded (the
    /// picture then shows the course as it will be).
    pub grab: Option<super::solid_edit::Grab>,
    pub moulding: bool,
    /// The course as it will be while a stroke is painted or a solid moved or moulded (kept after a
    /// move until the draft plays it), and a count that goes up when it changes.
    preview: Option<Preview>,
    pub(super) preview_version: u64,
    /// What Use a look leaves as it is.
    pub keep: Keep,
    /// What the stage shows: the whole course, or the camera's shot with its whole finish.
    pub seen: Seen,
    /// The camera's travel and the final's follow maps (part 9c).
    pub follow: super::follow::StageFollow,
    /// The whole course zoomed in (part 9d): how far (1 is fitted) and the world point at the room's
    /// middle; `None` fitted.
    pub zoom: Option<(f32, Vec2)>,
    /// The Camera path tool's key being dragged (its index on the Position track).
    pub(super) camera_drag: Option<usize>,
    /// Whether the pointer was over the whole course last frame, and, while Space is held after going
    /// down there (or over an Army scene's field), whether it has panned: Space then plays or pauses on
    /// its release, and only if it didn't pan (`app/shortcuts.rs`).
    pub(crate) over_course: bool,
    pub(crate) space_hold: Option<bool>,
    /// Grade mode's scopes and clipping picture of the shot.
    pub graded: super::graded::Graded,
    /// What the stage noted as the press now held began (the light keeps its quality while only
    /// the light changes), and the picked lamp's handle being dragged.
    pub held: Option<super::held::Held>,
    pub(super) lamp_grab: Option<super::lamp_handles::LampGrab>,
    /// The picked Pour's, Drain's or Force's handle being dragged (R5).
    pub(super) place_grab: Option<super::place_handles::PlaceGrab>,
}

/// What the Water stage shows (decision 44).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Seen {
    /// The whole course, with bloom and exposure but no Effects or Grade (they are made for the
    /// shot's shape).
    #[default]
    Course,
    /// The camera's shot at the playhead, with the whole finish, as the video shows it.
    Shot,
}

/// The course as it will be, and what it was made for.
struct Preview {
    /// The carve stroke's version and the scene's physics (`WaterSetup::print`).
    stroke: u64,
    print: u64,
    /// Whether a piece or wall was moved or moulded (not a stroke painted).
    moulded: bool,
    field: SolidField,
}

/// The course as it will be, being worked out off the editor's thread, and what it is for.
struct PreviewWork {
    stroke: u64,
    print: u64,
    moulded: bool,
    ended: std::sync::mpsc::Receiver<SolidField>,
}

/// The course a course as it will be is made of: the Water draft's, or the Sand draft's at the sand's
/// own cell, as the sand feels it (Sand S2).
#[derive(Clone)]
enum CourseOf {
    Water(Box<bpe_kit::things::water::draft::WaterSetup>),
    Sand(Box<bpe_kit::things::sand::SandSetup>),
}

impl CourseOf {
    /// The setup the scene's draft would play now.
    fn now(studio: &Studio) -> Option<CourseOf> {
        if studio.sand() {
            let factor = studio.sand_run.setup.as_ref()?.factor;
            let setup = bpe_kit::things::sand::SandSetup::of(&studio.scene, &studio.resolved, factor)?;
            return Some(CourseOf::Sand(Box::new(setup)));
        }
        studio.water_draft.setup_of(&studio.scene, &studio.resolved).map(|s| CourseOf::Water(Box::new(s)))
    }

    fn print(&self) -> u64 {
        match self {
            CourseOf::Water(s) => s.print,
            CourseOf::Sand(s) => s.print,
        }
    }

    fn layout(&self) -> bpe_water::Layout {
        match self {
            CourseOf::Water(s) => s.layout(),
            CourseOf::Sand(s) => s.layout(),
        }
    }

    fn field_with(&self, mask: Option<&bpe_kit::modules::water::CarveMask>) -> SolidField {
        match (self, mask) {
            (CourseOf::Water(s), Some(mask)) => s.field_with(mask),
            (CourseOf::Water(s), None) => s.field(),
            (CourseOf::Sand(s), Some(mask)) => s.field_with(mask),
            (CourseOf::Sand(s), None) => s.field(),
        }
    }
}

/// The print of the setup the scene's draft plays and the one its thread's body plays, for a Water
/// or a Sand scene.
fn draft_prints(studio: &Studio) -> (Option<u64>, Option<u64>) {
    if studio.sand() {
        let run = &studio.sand_run;
        return (run.setup.as_ref().map(|s| s.print), run.job.as_ref().map(|j| j.plays()));
    }
    let draft = &studio.water_draft;
    (draft.setup.as_ref().map(|s| s.print), draft.job.as_ref().map(|j| j.plays()))
}

/// The most nodes a course as it will be is worked out for on the editor's thread (about 2 ms):
/// a finer grid is worked out on a thread of its own, and the stage shows the last one made.
const PREVIEW_HERE: u64 = 150_000;

/// What the stage says over a course with nothing carved.
pub const ALL_ROCK: &str = "The course is solid rock. Pick Carve and paint to dig it out.";
/// How far (frames) the draft may lag the playhead before the stage says it is working.
const BEHIND: u32 = 15;

/// Where the all-rock words go: across the middle of the frame `seen`, kept `ROCK_INSET` in from
/// its sides.
pub(crate) fn all_rock_rect(seen: Rect) -> Rect {
    let width = (seen.width() - 2.0 * ROCK_INSET).max(40.0);
    Rect::from_center_size(seen.center(), vec2(width, 60.0))
}

/// How far the all-rock words keep from the frame's sides (screen points).
const ROCK_INSET: f32 = 16.0;

/// The strip (`strip_h` high), the rail and the course's room inside `full`.
pub(crate) fn rooms(full: Rect, strip_h: f32) -> (Rect, Rect, Rect) {
    let strip = Rect::from_min_size(full.min, vec2(full.width(), strip_h.max(LEAST_STRIP_H)));
    let rail = Rect::from_min_max(pos2(full.left(), strip.bottom()), pos2(full.left() + RAIL_W, full.bottom()));
    let room = Rect::from_min_max(pos2(rail.right(), strip.bottom()), full.max);
    (strip, rail, room)
}

/// Keeps the strip as tall as the most the tools have needed at its width (the tool in hand's row
/// ending at `bottom`), two rows at least, and never changes it while a button is held.
pub(crate) fn keep_strip(ui: &Ui, studio: &mut Studio, strip: Rect, bottom: f32) {
    let need = (bottom - strip.top()).max(STRIP_H);
    let held = ui.input(|i| i.pointer.any_down());
    let ws = &mut studio.water_stage;
    ws.strip_need = need;
    if !held {
        let same_width = (ws.strip_width - strip.width()).abs() <= 0.5;
        let keep = if same_width { ws.strip_h } else { 0.0 };
        let strip_h = keep.max(need).max(LEAST_STRIP_H);
        ws.strip_width = strip.width();
        if (strip_h - ws.strip_h.max(LEAST_STRIP_H)).abs() > 0.5 {
            ws.strip_h = strip_h;
            ui.ctx().request_repaint();
        }
    }
}

/// The course's size in world pixels, from the scene's Water card.
pub fn course_size(studio: &Studio) -> Vec2 {
    let card = studio.resolved.things.get(&ThingId::ROOT).and_then(|t| t.slots.get(&SlotId::Water));
    card.map_or(SCREEN, |card| WaterWorld::from_params(&card.params).course_size())
}

/// Zooms the whole course with the mouse wheel (or a pinch) about the pointer, pans it with the middle
/// button or with Space held, and fits it again with a double middle-click (part 9d). Whether the
/// view is being panned (the tools then leave the pointer alone).
pub(crate) fn zoom_and_pan(ui: &Ui, response: &egui::Response, studio: &mut Studio, room: Rect) -> bool {
    let course = course_size(studio);
    let (zoom, centre) = studio.water_stage.zoom.unwrap_or((1.0, Vec2::ZERO));
    let view = CourseView::fit_zoomed(room, course, zoom, centre);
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
    let over = pointer.is_some_and(|p| room.contains(p)) && response.hovered();
    if over && refit {
        studio.water_stage.zoom = None;
        return true;
    }
    let mut zoom_now = zoom;
    let mut centre_now = centre;
    let factor = pinch * (wheel * 0.002).exp();
    if over
        && (factor - 1.0).abs() > 1e-4
        && let Some(p) = pointer
    {
        // (The world point under the pointer stays under it.)
        let held = view.to_world(p);
        zoom_now = (zoom * factor).clamp(1.0, super::course_view::MOST_ZOOM);
        let scale = CourseView::fit(room, course).scale() * zoom_now;
        let off = (p - room.center()) / scale;
        centre_now = held - Vec2::new(off.x, off.y);
    }
    studio.water_stage.over_course = over;
    let panning = (over || response.dragged()) && (middle || (space && primary));
    if panning && space && primary {
        studio.water_stage.space_hold = studio.water_stage.space_hold.map(|_| true);
    }
    if panning && moved != egui::Vec2::ZERO && zoom_now > 1.0001 {
        let off = moved / view.scale();
        centre_now -= Vec2::new(off.x, off.y);
    }
    if (zoom_now, centre_now) != (zoom, centre) {
        studio.water_stage.zoom = (zoom_now > 1.0001).then(|| (zoom_now, CourseView::kept_centre(centre_now, course)));
        ui.ctx().request_repaint();
    }
    panning || (space && over)
}

/// The things with a marker, in the scene's order: the ones at a place (a Lamp where it is at the
/// playhead).
fn placed(studio: &Studio) -> Vec<(ThingId, Vec2)> {
    let scene = &studio.scene;
    let things = scene.order.iter().filter_map(|id| scene.things.get(id).map(|t| (*id, t)));
    let at = |id: ThingId, t: &bpe_core::Thing| match t.kind == water::LAMP {
        true => lamp_now(studio, id).map_or(t.transform.position, |(_, place, _)| place),
        false => t.transform.position,
    };
    things.filter(|(_, t)| water::is_placed(&t.kind)).map(|(id, t)| (id, at(id, t))).collect()
}

/// Lamp `id` as it is at the playhead: its card (with its keyframes), where it is (its place with
/// its Position, carried by the part it rides on as the draft shows that part), and the turn that
/// part has given it (degrees, in the card's aim).
pub(super) fn lamp_now(studio: &Studio, id: ThingId) -> Option<(bpe_kit::modules::water::LampCard, Vec2, f32)> {
    let card = water::look::lamp_at(&studio.scene, &studio.resolved, id, studio.time)?;
    let (place, rides) = water::look::lamp_place(&studio.scene, &studio.resolved, id, studio.time)?;
    if rides.is_none() {
        return Some((card, place, 0.0));
    }
    let lamp = bpe_water::draw::look::Lamp { place, aim: card.aim, rides, ..Default::default() };
    let moved = bpe_water::draw::look::carried(&lamp, studio.water_draft.picture.carrying());
    let turn = moved.aim - card.aim;
    Some((bpe_kit::modules::water::LampCard { aim: moved.aim, ..card }, moved.place, turn))
}

/// The marker under the screen point, the one drawn last (on top) first.
pub(crate) fn marker_at(view: &CourseView, things: &[(ThingId, Vec2)], at: Pos2) -> Option<(ThingId, Vec2)> {
    things.iter().rev().copied().find(|(_, p)| view.to_screen(*p).distance(at) <= MARKER_R + 1.0)
}

/// Draws the Water stage and applies what was clicked and dragged (in Grade mode, the shot under
/// Grade mode's tools: `graded`).
pub fn stage(ui: &mut Ui, studio: &mut Studio) {
    if studio.mode == crate::grade_mode::EditorMode::Grade {
        super::graded::stage(ui, studio);
        return;
    }
    let (strip, rail, room) = rooms(ui.available_rect_before_wrap(), studio.water_stage.strip_h);
    let tool = studio.water_stage.tool;
    // The strip: the tool and what it does, on more rows when they don't fit on one.
    ui.painter().rect_filled(strip, 0.0, style::PANEL);
    ui.painter().hline(strip.x_range(), strip.bottom(), Stroke::new(1.0, style::LINE_SOFT));
    let inside = strip.shrink2(vec2(10.0, 0.0));
    // (Use a look sits at the first row's right end, so the tool's row never wraps for it.)
    let menu = Rect::from_min_max(
        pos2(inside.right() - LOOK_MENU_W, inside.top()),
        pos2(inside.right(), inside.top() + STRIP_H),
    );
    let first = Rect::from_min_size(inside.min, vec2(inside.width() - LOOK_MENU_W - 8.0, STRIP_H));
    let layout = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true);
    let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(first).layout(layout));
    bar.label(RichText::new(tool.name()).font(style::semibold(13.0)));
    match tool {
        Tool::Carve => super::carve_tool::strip(&mut bar, studio),
        Tool::Piece => super::piece_tool::strip(&mut bar, &mut studio.water_stage.piece),
        Tool::Pen => {
            super::pen_tool::strip(&mut bar, &mut studio.water_stage.pen);
            bar.label(RichText::new(tool.hint()).color(style::MUTED));
        }
        Tool::CameraPath => super::camera_tool::strip(&mut bar, studio),
        _ => {
            bar.label(RichText::new(tool.hint()).color(style::MUTED));
        }
    }
    // A picked ready-made piece can become a Custom piece of its outline.
    if matches!(tool, Tool::Select | Tool::Piece)
        && let Some(id) = studio.selection.primary
        && super::piece_tool::can_make_custom(studio, id)
        && bar
            .button("Make custom")
            .on_hover_text("Turn the piece into a Custom one of its outline, to move its points")
            .clicked()
    {
        super::piece_tool::make_custom(studio, id);
    }
    // What a picked pour can't do (yet).
    let note = studio.selection.primary.and_then(|id| {
        let setup = studio.water_draft.setup.as_ref()?;
        setup.note_for(id).or_else(|| {
            let job = studio.water_draft.job.as_ref()?;
            (job.plays() == setup.print && job.in_rock(id)).then_some(water::draft::IN_ROCK)
        })
    });
    if let Some(note) = note {
        bar.label(RichText::new(note).color(style::TEXT));
    }
    let mut menu_ui =
        ui.new_child(egui::UiBuilder::new().max_rect(menu).layout(egui::Layout::right_to_left(egui::Align::Center)));
    look_menu(&mut menu_ui, studio);
    // (Each row is a strip's height: the first fills the strip, and the rest wrap below it. Never
    // while a button is held: picking a piece adds to the strip, and the course moving under a
    // drag would move the piece with it.)
    // (The strip keeps the most any tool has needed at this width, two rows at least, R5.)
    keep_strip(ui, studio, strip, bar.min_rect().bottom());

    rail::show(ui, rail, &mut studio.water_stage.tool, Tool::of(studio.scene.sim));
    let tool = studio.water_stage.tool;

    let response = ui.allocate_rect(room, Sense::click_and_drag());
    studio.water_stage.over_course = false;
    let panning = studio.water_stage.seen == Seen::Course && zoom_and_pan(ui, &response, studio, room);
    let view = match studio.water_stage.seen {
        Seen::Course => {
            let (zoom, centre) = studio.water_stage.zoom.unwrap_or((1.0, Vec2::ZERO));
            CourseView::fit_zoomed(room, course_size(studio), zoom, centre)
        }
        Seen::Shot => {
            let (centre, shot) = super::follow::shot_at(studio);
            CourseView::fit_shot(room, course_size(studio), centre, shot)
        }
    };
    studio.water_stage.view = Some(view);
    let step = studio.grid.step(ui.input(|i| i.modifiers.alt));
    let things = placed(studio);

    if panning {
        // (A pan's drag is the view's, not the tool's.)
    } else if let Some(kind) = tool.places() {
        if response.clicked()
            && let Some(at) = response.interact_pointer_pos()
            && view.holds(at)
        {
            place(studio, kind, crate::grid::snap_point(view.to_world(at), step));
        }
    } else if tool == Tool::Carve {
        super::carve_tool::paint(ui, &response, studio, &view);
    } else if tool == Tool::Piece {
        super::piece_tool::place(ui, &response, studio, &view);
    } else if tool == Tool::Pen {
        super::pen_tool::draw(ui, &response, studio, &view);
    } else if tool == Tool::Select {
        super::solid_edit::select(ui, &response, studio, &view, &things);
    } else if tool == Tool::CameraPath {
        super::camera_tool::use_tool(ui, &response, studio, &view);
    }
    // (In the frame the carving that makes the first room lands, so it is one undo step with it.)
    super::lamp_handles::settle(studio);
    if !response.dragged() {
        super::solid_edit::let_go(studio);
    }
    if tool != Tool::Carve {
        super::carve_tool::drop_stroke(studio);
    }
    if tool != Tool::Pen {
        super::pen_tool::drop_line(studio);
    }
    super::held::update(studio);
    let shown = water(ui, studio, &view, room).is_some();
    paint(ui, studio, &view, room, shown);
    super::solid_edit::paint(ui, studio, &view, room, tool == Tool::Select);
    if tool == Tool::Select {
        super::lamp_handles::paint(ui, studio, &view, room);
        super::place_handles::paint(ui, studio, &view, room);
    }
    if tool == Tool::CameraPath {
        super::camera_tool::paint(ui, studio, &view, room);
    }
    let hover = response.hover_pos().filter(|p| view.holds(*p));
    match tool {
        Tool::Carve => super::carve_tool::marks(ui, studio, &view, hover),
        Tool::Piece => {
            if let Some(at) = hover {
                super::piece_tool::ghost(ui, studio, &view, at);
            }
        }
        Tool::Pen => super::pen_tool::show_line(ui, studio, &view, hover),
        _ => {}
    }
    if water::carving_of(&studio.scene).list.is_empty() {
        // (A label that senses nothing, so the stage under it still takes the clicks; centred and
        // kept inside the frame, R5.)
        let words = egui::Label::new(RichText::new(ALL_ROCK).color(style::MUTED)).selectable(false);
        // (Not `put`: its layout justifies the lines out to the edges.)
        let centred = egui::Layout::top_down(egui::Align::Center);
        let mut words_ui =
            ui.new_child(egui::UiBuilder::new().max_rect(all_rock_rect(view.seen_rect())).layout(centred));
        words_ui.add(words.wrap());
    }
}

/// Plays the draft to the playhead and draws its water over the course, or in the Final view the
/// final's moment where it is made. Returns the picture of the water on the stage, if one is.
pub(super) fn water(ui: &Ui, studio: &mut Studio, view: &CourseView, room: Rect) -> Option<Shown> {
    let render = studio.panels.inspector.render.clone()?;
    studio.water_draft.start_on(&render);
    update_preview(studio, ui.ctx());
    let painter = ui.painter_at(room);
    let look_here = look_now(studio, view);
    // The draft always follows the playhead, also while the final shows, so leaving the made
    // stretch never waits for it (Water fixes R1).
    let target = frame_of(studio.time);
    if let Some(job) = &studio.water_draft.job {
        job.follow(target);
    }
    // The final's moment where it is made (the Final view: out of date too), else the draft.
    let wf = &mut studio.water_final;
    let final_shown = wf.found.as_ref().map(|found| final_view::shown_at(found, studio.time));
    if let Some(shown) = final_shown
        && final_view::shows_final(wf.view, shown)
        && let Some(found) = &wf.found
    {
        let drawn = wf.picture.show(&painter, &render, found, &wf.finals, &look_here, view, studio.time);
        if let FinalShown::OutOfDate { restart } = shown {
            pill(ui, &painter, view.seen_rect().center_bottom() - vec2(0.0, 14.0), final_view::out_of_date(restart));
        }
        if drawn {
            return wf.picture.shown().cloned();
        }
    }
    let job = studio.water_draft.job.as_ref()?;
    let restarting = studio.water_draft.setup.as_ref().is_some_and(|s| s.print != job.plays());
    // (Until the new body comes, the old one keeps the look its liquids were numbered for, with
    // the finish and the light as they are now, so Grade mode's changes show meanwhile and a working
    // light goes with the Carve tool.)
    let mut look = match (restarting, studio.water_draft.picture.last_look()) {
        (true, Some(last)) => Look {
            finish: look_here.finish.clone(),
            light: look_here.light.clone(),
            lamps: look_here.lamps.clone(),
            ..last.clone()
        },
        _ => look_here,
    };
    super::carve_tool::working_light(studio, &mut look);
    let rock = Rock {
        version: studio.water_stage.preview_version,
        preview: studio.water_stage.preview.as_ref().map(|p| &p.field),
    };
    let shown = studio.water_draft.picture.show(&painter, &render, job, &look, view, rock);
    if job.busy() || studio.playing {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    }
    if let Some(reached) = job.reached()
        && (reached + BEHIND < target || restarting)
    {
        let behind = match restarting {
            true => "Starting the water over…".to_owned(),
            false => format!("Working out the water… {:.1} s", f64::from(reached) / 60.0),
        };
        pill(ui, &painter, view.seen_rect().center_top() + vec2(0.0, 14.0), behind);
    }
    if final_shown == Some(FinalShown::NotMade) && studio.water_final.view == WaterView::Final {
        pill(ui, &painter, view.seen_rect().center_bottom() - vec2(0.0, 14.0), final_view::NOT_MADE.to_owned());
    } else if let Some(note) = studio.water_draft.picture.notes().first() {
        pill(ui, &painter, view.seen_rect().center_bottom() - vec2(0.0, 14.0), note.clone());
    }
    if shown { studio.water_draft.picture.shown().cloned() } else { None }
}

/// The scene's look at the playhead, with Draft light while a drag holds the runs and changes more
/// than the light (`held`), so the stage keeps up with it; a Sun's light comes in from the shot the
/// stage follows. The whole course has no Effects or Grade (they are made for the shot). In Grade
/// mode the grade is shown as Grade mode shows it (Before, Split, the overlay, a stroke being
/// painted), and with the snapshot the pointer is over put on.
pub(super) fn look_now(studio: &Studio, view: &CourseView) -> Look {
    let grading = studio.mode == crate::grade_mode::EditorMode::Grade && view.is_shot();
    let peeked = grading.then(|| crate::preview::peeked(studio)).flatten();
    let (scene, resolved) = match peeked.as_ref().and_then(|p| p.as_ref()) {
        Some(p) => (&p.scene, &p.resolved),
        None => (&studio.scene, &studio.resolved),
    };
    let mut look = water::look::look_of(scene, resolved, studio.time);
    drop(peeked);
    // (Not in Grade mode: a press there is on the grade, which doesn't move the water, and the
    // scopes, clipping and picks read the picture as the video shows it.)
    if studio.hold_runs && !grading && studio.water_stage.held.as_ref().is_none_or(|h| h.changed) {
        look.light.quality = Quality::Draft;
    }
    let (centre, shot) = super::follow::shot_at(studio);
    look.sun_from = Some((centre - shot / 2.0, centre + shot / 2.0));
    if !view.is_shot() {
        look.finish = look.finish.without_shot_finish();
    } else if grading {
        studio.grade.show_on(&mut look.finish.grade);
    }
    look
}

/// A line of words in a pill centred at `at`.
pub(crate) fn pill(ui: &Ui, painter: &egui::Painter, at: Pos2, words: String) {
    let small = egui::TextStyle::Small.resolve(ui.style());
    let text = painter.layout_no_wrap(words, small, style::TEXT);
    let pill = Rect::from_center_size(at, text.size() + vec2(16.0, 6.0));
    painter.rect_filled(pill, pill.height() / 2.0, style::PILL);
    painter.galley(pill.center() - text.size() / 2.0, text, style::TEXT);
}

/// Makes the course as it will be while a carve stroke is painted (with the pieces and walls over
/// it) or a piece or wall is moved or moulded (the draft's restart waits for the drag to rest),
/// again only when the stroke or the scene's physics changes. A moved or moulded course is kept
/// once it is let go until the draft plays it, so the piece never jumps back meanwhile; a stroke's
/// is let go with it (the carving's own rule).
pub(crate) fn update_preview(studio: &mut Studio, ctx: &egui::Context) {
    let stage = &mut studio.water_stage;
    // (One worked out meanwhile is shown, even if the stroke has gone on since: the next starts now.)
    if let Some(work) = &stage.preview_work {
        match work.ended.try_recv() {
            Ok(field) => {
                let PreviewWork { stroke, print, moulded, .. } = stage.preview_work.take().expect("in hand");
                stage.preview = Some(Preview { stroke, print, moulded, field });
                stage.preview_version += 1;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => ctx.request_repaint(),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => stage.preview_work = None,
        }
    }
    let (painting, moulding) = (stage.painting.is_some(), stage.moulding);
    if !painting && !moulding {
        // (A stroke's let go or dropped is no longer wanted; a move's is shown until the draft plays it.)
        if stage.preview_work.as_ref().is_some_and(|work| !work.moulded) {
            stage.preview_work = None;
        }
        let (wanted, plays) = draft_prints(studio);
        let keep = studio.water_stage.preview.as_ref().is_some_and(|p| {
            let played = plays.is_none_or(|plays| plays == p.print);
            let coming = studio.runs_due.is_some() || wanted == Some(p.print);
            p.moulded && !played && coming
        });
        if !keep && studio.water_stage.preview.take().is_some() {
            studio.water_stage.preview_version += 1;
        }
        return;
    }
    let Some(setup) = CourseOf::now(studio) else { return };
    let stroke = studio.water_stage.field_version;
    let stage = &mut studio.water_stage;
    if stage.preview.as_ref().is_some_and(|p| p.stroke == stroke && p.print == setup.print())
        || stage.preview_work.is_some()
    {
        return;
    }
    let moulded = moulding && !painting;
    let layout = setup.layout();
    if u64::from(layout.cols) * u64::from(layout.rows) <= PREVIEW_HERE {
        let field = setup.field_with(stage.painting.as_ref().map(|p| p.mask()));
        stage.preview = Some(Preview { stroke, print: setup.print(), moulded, field });
        stage.preview_version += 1;
        return;
    }
    let (print, mask) = (setup.print(), stage.painting.as_ref().map(|p| p.mask().clone()));
    let (send, ended) = std::sync::mpsc::channel();
    let worked = std::thread::Builder::new().name("course preview".into()).spawn(move || {
        let _ = send.send(setup.field_with(mask.as_ref()));
    });
    if worked.is_ok() {
        stage.preview_work = Some(PreviewWork { stroke, print, moulded, ended });
        ctx.request_repaint();
    }
}

/// The course as it will be, as a frame works it out: its cell and print, and whether one is being
/// worked out (tests).
#[cfg(test)]
pub(crate) fn preview_for_tests(studio: &mut Studio, ctx: &egui::Context) -> (Option<(f32, u64)>, bool) {
    update_preview(studio, ctx);
    let stage = &studio.water_stage;
    (stage.preview.as_ref().map(|p| (p.field.layout.cell, p.print)), stage.preview_work.is_some())
}

/// The Use a look menu (decision 40): the eight looks, then the two switches.
fn look_menu(bar: &mut Ui, studio: &mut Studio) {
    let mut picked = None;
    let keep = &mut studio.water_stage.keep;
    // (The switches leave it open; a look closes it.)
    let stay = egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let menu = egui::containers::menu::MenuButton::new("Use a look…").config(stay).ui(bar, |ui| {
        for look in ReadyLook::ALL {
            if ui.button(look.title()).on_hover_text(look.words()).clicked() {
                picked = Some(look);
                ui.close();
            }
        }
        ui.separator();
        ui.checkbox(&mut keep.colours, "Keep my colours")
            .on_hover_text("Leave every colour and gradient, and how each liquid's colour is picked, as it is");
        ui.checkbox(&mut keep.lamps, "Keep my lamps").on_hover_text("Leave the lamps as they are, and add none");
    });
    menu.0.on_hover_text("Set the liquids, the rock, the back, the light and the lamps to a ready-made look");
    if let Some(look) = picked {
        use_look(studio, look);
    }
}

/// Sets the scene to `look`, keeping what the menu's switches say, as one undo step.
pub(crate) fn use_look(studio: &mut Studio, look: ReadyLook) {
    let kit = studio.kit.clone();
    let before: Vec<ThingId> = studio.scene.things.keys().copied().collect();
    bpe_kit::modules::water::apply_look(&mut studio.scene, &kit.registry, look, studio.water_stage.keep);
    // (Lamps it took away are no longer picked.)
    let gone: Vec<ThingId> = before.into_iter().filter(|id| !studio.scene.things.contains_key(id)).collect();
    studio.selection.remove(&gone);
    studio.separate_edit = true;
    studio.status = format!("Using the {} look.", look.title());
}

/// Adds a thing of `kind` at the world point, selects it, and goes back to Select.
fn place(studio: &mut Studio, kind: &'static str, at: Vec2) {
    match bpe_kit::add_thing(&mut studio.scene, &studio.kit.registry, kind, ThingId::ROOT) {
        Ok(id) => {
            if let Some(thing) = studio.scene.things.get_mut(&id) {
                thing.transform.position = at;
            }
            // (A Pour starts as a Hose that runs to the scene's end, R5.)
            water::start_by_hand(&mut studio.scene, &studio.kit.registry, id);
            // The first pour brings a Liquid to pour (in the same undo step).
            let has_liquid = studio.scene.things.values().any(|t| t.kind == water::LIQUID);
            if kind == water::POUR
                && !has_liquid
                && let Ok(liquid) =
                    bpe_kit::add_thing(&mut studio.scene, &studio.kit.registry, water::LIQUID, ThingId::ROOT)
                && let Some(thing) = studio.scene.things.get_mut(&liquid)
            {
                thing.name = "Water".into();
            }
            studio.selection.set(id);
            studio.separate_edit = true;
        }
        Err(e) => studio.status = format!("Couldn't add it: {e}"),
    }
    studio.water_stage.tool = Tool::Select;
}

/// The course's outline with a line between its screens, the camera's shot, and the markers; the
/// flat ground under them where no water picture is (`shown` false).
fn paint(ui: &Ui, studio: &Studio, view: &CourseView, room: Rect, shown: bool) {
    // (In the Shot view only the shot, and on a zoomed course only the room: the course reaches past it.)
    let painter = ui.painter_at(if view.shot.is_some() { room.intersect(view.seen_rect()) } else { room });
    paint_course(&painter, view, shown);

    let small = egui::TextStyle::Small.resolve(ui.style());
    // (The Shot view is the shot.)
    if !view.is_shot()
        && let Some(shot) = camera_shot(studio, view)
    {
        painter.rect_stroke(shot, 0.0, Stroke::new(1.0, style::MUTED), egui::StrokeKind::Inside);
        let at = shot.left_top() + vec2(4.0, 3.0);
        painter.text(at, Align2::LEFT_TOP, "Camera", small.clone(), style::MUTED);
    }
    for (id, place) in placed(studio) {
        let Some(thing) = studio.scene.things.get(&id) else { continue };
        let at = view.to_screen(place);
        let ink = style::colour_of(&studio.scene, id);
        painter.circle_filled(at, MARKER_R, style::PANEL);
        painter.circle_stroke(at, MARKER_R, Stroke::new(1.0, ink));
        crate::tree::paint_icon(&painter, Rect::from_center_size(at, vec2(22.0, 22.0)), &thing.kind, ink);
        if studio.selection.contains(id) {
            painter.circle_stroke(at, MARKER_R + 3.0, Stroke::new(1.5, style::TEXT_STRONG));
        }
        let name = at + vec2(MARKER_R + 6.0, 0.0);
        painter.text(name, Align2::LEFT_CENTER, &thing.name, small.clone(), style::TEXT);
        if thing.kind == water::POUR {
            pour_marks(&painter, studio, view, id, place, ink);
        }
        if thing.kind == water::LAMP {
            lamp_marks(&painter, studio, view, id, place, ink);
        }
        if thing.kind == water::DRAIN {
            drain_marks(&painter, studio, view, id, place, ink);
        }
        if thing.kind == water::FORCE {
            force_marks(&painter, studio, view, id, place, ink);
        }
    }
}

/// The course's outline with a line between its screens; the flat ground under it where no picture
/// is (`shown` false).
pub(crate) fn paint_course(painter: &egui::Painter, view: &CourseView, shown: bool) {
    if !shown {
        painter.rect_filled(view.seen_rect(), 0.0, style::GROUND);
    }
    let soft = Stroke::new(1.0, style::LINE_SOFT);
    let (wide, tall) = ((view.size.x / SCREEN.x).round() as u32, (view.size.y / SCREEN.y).round() as u32);
    for i in 1..wide {
        painter.vline(view.rect.left() + view.rect.width() * i as f32 / wide as f32, view.rect.y_range(), soft);
    }
    for i in 1..tall {
        painter.hline(view.rect.x_range(), view.rect.top() + view.rect.height() * i as f32 / tall as f32, soft);
    }
    painter.rect_stroke(view.rect, 0.0, Stroke::new(1.0, style::LINE), egui::StrokeKind::Outside);
}

/// A Drain's or Leak's reach as a circle, or the edges of the course an Edge drain runs along as
/// thick lines.
fn drain_marks(
    painter: &egui::Painter,
    studio: &Studio,
    view: &CourseView,
    id: ThingId,
    place: Vec2,
    ink: egui::Color32,
) {
    use bpe_kit::modules::water::{CourseEdge, DrainCard, DrainKind};
    // (At the playhead, with its keyframes, as its handle reads it.)
    let Some(drain) = water::draft::card_at::<DrainCard>(&studio.scene, &studio.resolved, id, studio.time) else {
        return;
    };
    if drain.kind != DrainKind::EdgeOfTheCourse {
        let r = (drain.radius.max(0.0) * view.scale()).max(super::place_handles::DRAIN_LEAST);
        painter.circle_stroke(view.to_screen(place), r, Stroke::new(1.0, ink));
        return;
    }
    let half = view.size / 2.0;
    let (lt, rt, lb, rb) = (
        view.to_screen(Vec2::new(-half.x, -half.y)),
        view.to_screen(Vec2::new(half.x, -half.y)),
        view.to_screen(Vec2::new(-half.x, half.y)),
        view.to_screen(Vec2::new(half.x, half.y)),
    );
    let thick = Stroke::new(3.0, ink);
    let all = drain.edge == CourseEdge::All;
    for (edge, line) in [
        (CourseEdge::Bottom, [lb, rb]),
        (CourseEdge::Top, [lt, rt]),
        (CourseEdge::Left, [lt, lb]),
        (CourseEdge::Right, [rt, rb]),
    ] {
        if all || drain.edge == edge {
            painter.line_segment(line, thick);
        }
    }
}

/// A force's reach: a Magnet's and a Whirlpool's ring (a Magnet's spikes as ticks across it, a
/// Whirlpool's spin as an arrow head on it), a Wind's three arrows along its Aim. At the playhead,
/// with its keyframes.
fn force_marks(
    painter: &egui::Painter,
    studio: &Studio,
    view: &CourseView,
    id: ThingId,
    place: Vec2,
    ink: egui::Color32,
) {
    use bpe_kit::modules::water::ForceKind;
    let Some(force) = water::draft::force_card_at(&studio.scene, &studio.resolved, id, studio.time) else { return };
    let line = Stroke::new(1.0, ink);
    let at = view.to_screen(place);
    let way_at = |angle: f32| {
        let (sin, cos) = angle.sin_cos();
        vec2(cos, sin)
    };
    let head = |tip: Pos2, way: egui::Vec2| {
        painter.line_segment([tip, tip - way * 7.0 + way.rot90() * 4.0], line);
        painter.line_segment([tip, tip - way * 7.0 - way.rot90() * 4.0], line);
    };
    match force.kind {
        ForceKind::Magnet | ForceKind::Whirlpool => {
            let r = (force.reach.max(0.0) * view.scale()).max(super::place_handles::FORCE_LEAST);
            painter.circle_stroke(at, r, Stroke::new(1.0, style::LINE_SOFT));
            if force.kind == ForceKind::Magnet && force.spikes > 0 {
                let n = force.spikes.min(64);
                let spread = force.spike_spread.clamp(0.0, 360.0).to_radians();
                let from = force.spike_aim.to_radians() - spread / 2.0;
                for k in 0..n {
                    let d = way_at(from + spread * (k as f32 + 0.5) / n as f32);
                    painter.line_segment([at + d * (r - 5.0), at + d * (r + 5.0)], line);
                }
            }
            if force.kind == ForceKind::Whirlpool && force.strength != 0.0 {
                // (Above 0 it turns clockwise on the screen: at the ring's top, to the right.)
                let tip = at + vec2(0.0, -r);
                head(tip, vec2(force.strength.signum(), 0.0));
            }
        }
        ForceKind::Wind => {
            let way = super::place_handles::wind_way(&force);
            for i in [-1.0, 0.0, 1.0] {
                // (The middle arrow ends where its Aim handle is.)
                let tip = at + way.rot90() * (22.0 * i) + way * super::place_handles::WIND_TIP;
                let from = tip - way * 36.0;
                painter.line_segment([from, tip], line);
                head(tip, way);
            }
        }
        ForceKind::Heater | ForceKind::Cooler => {}
    }
}

/// How far a Spot's cone is drawn from its marker, screen points.
pub(super) const CONE_LONG: f32 = 120.0;

/// A lamp's light: a Spot's cone (its Spread), a Strip's line (its Length) with a tick toward its
/// aim, a Point's short rays all round, a Sun's arrows down from the course's top edge; and a red
/// ring and cross on a lamp inside rock, which lights nothing.
fn lamp_marks(
    painter: &egui::Painter,
    studio: &Studio,
    view: &CourseView,
    id: ThingId,
    place: Vec2,
    ink: egui::Color32,
) {
    use bpe_kit::modules::water::look::LampKind;
    // (At the playhead, with its keyframes, as the light is drawn.)
    let Some((lamp, ..)) = lamp_now(studio, id) else { return };
    let line = Stroke::new(1.0, ink);
    let at = view.to_screen(place);
    if water::look::lamp_in_rock(&studio.scene, &studio.resolved, id, studio.time) {
        let red = Stroke::new(2.0, style::PROBLEM);
        painter.circle_stroke(at, MARKER_R + 6.0, red);
        let d = (MARKER_R + 6.0) * std::f32::consts::FRAC_1_SQRT_2;
        painter.line_segment([at + vec2(-d, -d), at + vec2(d, d)], red);
        painter.line_segment([at + vec2(-d, d), at + vec2(d, -d)], red);
    }
    let aim = lamp.aim.to_radians();
    let way_at = |angle: f32| {
        let (sin, cos) = angle.sin_cos();
        vec2(cos, sin)
    };
    let way = way_at(aim);
    match lamp.kind {
        LampKind::Spot => {
            let half = (lamp.spread.clamp(1.0, 360.0) / 2.0).to_radians();
            if half >= std::f32::consts::PI - 1e-3 {
                painter.circle_stroke(at, CONE_LONG, line);
                return;
            }
            for side in [-half, half] {
                let d = way_at(aim + side);
                painter.line_segment([at + d * MARKER_R, at + d * CONE_LONG], line);
            }
        }
        LampKind::Strip => {
            let across = way.rot90();
            let half = (lamp.length.max(0.0) * view.scale() / 2.0).max(MARKER_R);
            let thick = Stroke::new(2.0, ink);
            painter.line_segment([at - across * half, at - across * MARKER_R], thick);
            painter.line_segment([at + across * MARKER_R, at + across * half], thick);
            painter.line_segment([at + way * MARKER_R, at + way * (MARKER_R + 14.0)], line);
        }
        LampKind::Point => {
            for k in 0..8 {
                let d = way_at(k as f32 * std::f32::consts::FRAC_PI_4);
                painter.line_segment([at + d * (MARKER_R + 4.0), at + d * (MARKER_R + 12.0)], line);
            }
        }
        LampKind::Sun => {
            for i in [-1.0, 0.0, 1.0] {
                let from = pos2(at.x + 36.0 * i, view.rect.top());
                let tip = from + way * 40.0;
                painter.line_segment([from, tip], line);
                painter.line_segment([tip, tip - way * 7.0 + way.rot90() * 4.0], line);
                painter.line_segment([tip, tip - way * 7.0 - way.rot90() * 4.0], line);
            }
        }
    }
}

/// A pour's aim and its stream's width (a tap or rain), a burst's lump, or the box it fills at the
/// start.
fn pour_marks(
    painter: &egui::Painter,
    studio: &Studio,
    view: &CourseView,
    id: ThingId,
    place: Vec2,
    ink: egui::Color32,
) {
    use super::place_handles::{DRAIN_LEAST, MOUTH_OFF, arrow, stream};
    use bpe_kit::modules::water::{PourCard, PourKind};
    // (At the playhead, with its keyframes, as its handles read it.)
    let Some(pour) = water::draft::card_at::<PourCard>(&studio.scene, &studio.resolved, id, studio.time) else {
        return;
    };
    let line = Stroke::new(1.0, ink);
    let at = view.to_screen(place);
    if pour.kind == PourKind::FillAtTheStart {
        let size = pour.fill_size.max(Vec2::ZERO) * view.scale();
        painter.rect_stroke(Rect::from_center_size(at, vec2(size.x, size.y)), 0.0, line, egui::StrokeKind::Middle);
        return;
    }
    let (sin, cos) = pour.aim.to_radians().sin_cos();
    let way = vec2(cos, sin);
    // (Its length is its Speed, R5.)
    let tip = at + way * (MARKER_R + arrow(pour.speed).1);
    painter.line_segment([at + way * MARKER_R, tip], line);
    painter.line_segment([tip, tip - way * 7.0 + way.rot90() * 4.0], line);
    painter.line_segment([tip, tip - way * 7.0 - way.rot90() * 4.0], line);
    if pour.kind == PourKind::Burst {
        let r = (pour.burst_size.max(0.0) * view.scale() / 2.0).max(DRAIN_LEAST);
        painter.circle_stroke(at, r, line);
        return;
    }
    let Some((width, _)) = stream(&pour) else { return };
    let half = (width.max(0.0) * view.scale() / 2.0).max(3.0);
    let across = way.rot90() * half;
    painter.line_segment([at + way * MOUTH_OFF - across, at + way * MOUTH_OFF + across], line);
}

/// The camera's 9:16 shot on screen at the playhead (where it follows the water to, with Follow on).
fn camera_shot(studio: &Studio, view: &CourseView) -> Option<Rect> {
    bpe_kit::camera_of(&studio.scene)?;
    let (centre, shot) = super::follow::shot_at(studio);
    let size = shot * view.scale();
    Some(Rect::from_center_size(view.to_screen(centre), vec2(size.x, size.y)))
}

impl WaterStage {
    /// The course as it will be, for the picture (`None`: the body's own).
    pub(crate) fn rock(&self) -> Rock<'_> {
        Rock { version: self.preview_version, preview: self.preview.as_ref().map(|p| &p.field) }
    }

    /// The strip's height to lay the stage out with.
    pub(crate) fn strip_height(&self) -> f32 {
        self.strip_h
    }
}

#[cfg(test)]
pub(crate) fn rooms_for_tests(full: Rect) -> (Rect, Rect, Rect) {
    rooms(full, STRIP_H)
}

#[cfg(test)]
impl WaterStage {
    /// How many rows the tool in hand needed last frame.
    pub(crate) fn strip_rows(&self) -> u32 {
        (self.strip_need.max(STRIP_H) / STRIP_H).round() as u32
    }

    /// How tall the strip shows (screen points).
    pub(crate) fn strip_shown(&self) -> f32 {
        self.strip_h.max(LEAST_STRIP_H)
    }
}
