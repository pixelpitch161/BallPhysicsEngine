//! The Sand stage (Sand S2, Task 9), in place of the ball preview, laid out as Water's: a strip with
//! the tool in hand (and the draft's grains at its right end), the rail with the course's tools and
//! Spout and Fill, and the screen's course fitted to the room, zoomed and panned as Water's. The course
//! tools are Water's own (`water_mode`: their state is the Water stage's, which a Sand scene's stage
//! shares); the sand plays to the playhead in the draft (`draft`, `picture`) and is drawn over the
//! course, with the course as it will be while a stroke is painted or a piece moved.

use bpe_core::SimKind;
use bpe_kit::modules::water::SCREEN;
use bpe_kit::things::sand::{IN_ROCK, SPOUT};
use bpe_kit::things::water;
use eframe::egui::{self, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use glam::Vec2;

use super::draft::frame_of;
use super::tools;
use crate::app::Studio;
use crate::style;
use crate::water_mode::course_view::CourseView;
use crate::water_mode::rail::{self, Tool};
use crate::water_mode::stage::{
    ALL_ROCK, STRIP_H, all_rock_rect, keep_strip, paint_course, pill, rooms, update_preview, zoom_and_pan,
};
use crate::water_mode::{carve_tool, pen_tool, piece_tool, place_handles, solid_edit};

/// Frames the draft may be behind the playhead before the stage says it is working the sand out.
const BEHIND: u32 = 15;
/// The room the draft's words take at the strip's right end.
const DRAFT_W: f32 = 240.0;

/// Shows the Sand stage in the middle of the window, and applies what was clicked and dragged there.
pub fn stage(ui: &mut Ui, studio: &mut Studio) {
    let (strip_rect, rail_rect, room) = rooms(ui.available_rect_before_wrap(), studio.water_stage.strip_height());
    strip(ui, studio, strip_rect);
    rail::show(ui, rail_rect, &mut studio.water_stage.tool, Tool::of(SimKind::Sand));
    let tool = studio.water_stage.tool;

    let response = ui.allocate_rect(room, Sense::click_and_drag());
    studio.water_stage.over_course = false;
    let panning = zoom_and_pan(ui, &response, studio, room);
    studio.sand_stage.over_course = studio.water_stage.over_course;
    let (zoom, centre) = studio.water_stage.zoom.unwrap_or((1.0, Vec2::ZERO));
    let view = CourseView::fit_zoomed(room, SCREEN, zoom, centre);
    studio.water_stage.view = Some(view);
    let step = studio.grid.step(ui.input(|i| i.modifiers.alt));
    let things = tools::placed(studio);
    if panning {
        // (A pan's drag is the view's, not the tool's.)
    } else {
        match tool {
            Tool::Spout => {
                if response.clicked()
                    && let Some(at) = response.interact_pointer_pos()
                    && view.holds(at)
                {
                    tools::place(studio, SPOUT, crate::grid::snap_point(view.to_world(at), step), &[]);
                }
            }
            Tool::Fill => tools::draw_fill(ui, &response, studio, &view),
            Tool::Carve => carve_tool::paint(ui, &response, studio, &view),
            Tool::Piece => piece_tool::place(ui, &response, studio, &view),
            Tool::Pen => pen_tool::draw(ui, &response, studio, &view),
            Tool::Select => solid_edit::select(ui, &response, studio, &view, &things),
            _ => {}
        }
    }
    if !response.dragged() {
        solid_edit::let_go(studio);
    }
    if tool != Tool::Carve {
        carve_tool::drop_stroke(studio);
    }
    if tool != Tool::Pen {
        pen_tool::drop_line(studio);
    }
    if tool != Tool::Fill {
        studio.sand_stage.area = None;
    }
    update_preview(studio, ui.ctx());
    let shown = sand(ui, studio, &view, room);
    let painter = ui.painter_at(room);
    paint_course(&painter, &view, shown);
    tools::marks(ui, &painter, studio, &view);
    solid_edit::paint(ui, studio, &view, room, tool == Tool::Select);
    if tool == Tool::Select {
        place_handles::paint(ui, studio, &view, room);
    }
    let hover = response.hover_pos().filter(|p| view.holds(*p));
    match tool {
        Tool::Carve => carve_tool::marks(ui, studio, &view, hover),
        Tool::Piece => {
            if let Some(at) = hover {
                piece_tool::ghost(ui, studio, &view, at);
            }
        }
        Tool::Pen => pen_tool::show_line(ui, studio, &view, hover),
        Tool::Fill => tools::area_marks(&painter, studio, &view),
        _ => {}
    }
    if water::carving_of(&studio.scene).list.is_empty() {
        let words = egui::Label::new(RichText::new(ALL_ROCK).color(style::MUTED)).selectable(false);
        let centred = egui::Layout::top_down(egui::Align::Center);
        let mut words_ui =
            ui.new_child(egui::UiBuilder::new().max_rect(all_rock_rect(view.seen_rect())).layout(centred));
        words_ui.add(words.wrap());
    }
    // While it plays: how many grains, and how fast the draft keeps up.
    if studio.playing
        && let Some(text) = studio.sand_readout()
    {
        let words = text.trim_start_matches("· ").to_owned();
        let small = egui::TextStyle::Small.resolve(ui.style());
        let width = painter.layout_no_wrap(words.clone(), small, style::TEXT).size().x;
        let at = room.left_bottom() + vec2(12.0 + width / 2.0 + 8.0, -16.0);
        pill(ui, &painter, at, words);
    }
}

/// The strip: the tool in hand and what it does (the course tools' own controls), what the stage says
/// about the thing picked, and the draft's grains at its right end.
fn strip(ui: &mut Ui, studio: &mut Studio, strip: Rect) {
    let tool = studio.water_stage.tool;
    ui.painter().rect_filled(strip, 0.0, style::PANEL);
    ui.painter().hline(strip.x_range(), strip.bottom(), Stroke::new(1.0, style::LINE_SOFT));
    let inside = strip.shrink2(vec2(10.0, 0.0));
    let right =
        Rect::from_min_max(pos2(inside.right() - DRAFT_W, inside.top()), pos2(inside.right(), inside.top() + STRIP_H));
    let first = Rect::from_min_size(inside.min, vec2(inside.width() - DRAFT_W - 8.0, STRIP_H));
    let layout = egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true);
    let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(first).layout(layout));
    bar.label(RichText::new(tool.name()).font(style::semibold(13.0)));
    match tool {
        Tool::Carve => carve_tool::strip(&mut bar, studio),
        Tool::Piece => piece_tool::strip(&mut bar, &mut studio.water_stage.piece),
        Tool::Pen => {
            pen_tool::strip(&mut bar, &mut studio.water_stage.pen);
            bar.label(RichText::new(tool.hint()).color(style::MUTED));
        }
        _ => {
            bar.label(RichText::new(tool.hint()).color(style::MUTED));
        }
    }
    if let Some(note) = note(studio) {
        bar.label(RichText::new(note).color(style::TEXT));
    }
    // (The draft's grains: "Draft, grains 3 times bigger, Auto".)
    if let Some(words) = studio.sand_draft_words() {
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        let mut words_ui = ui.new_child(egui::UiBuilder::new().max_rect(right).layout(layout));
        let draft = egui::Label::new(RichText::new(capitalised(&words)).small().color(style::MUTED)).truncate();
        words_ui.add(draft).on_hover_text(capitalised(&words));
    }
    keep_strip(ui, studio, strip, bar.min_rect().bottom());
}

/// `words` with a capital first letter.
fn capitalised(words: &str) -> String {
    let mut chars = words.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// What the stage says about the thing picked: a Spout in the rock, a Sand or a Spout that can't be
/// used.
fn note(studio: &Studio) -> Option<&'static str> {
    let id = studio.selection.primary?;
    let setup = studio.sand_run.setup.as_ref()?;
    setup.note_for(id).or_else(|| {
        let job = studio.sand_run.job.as_ref()?;
        (job.plays() == setup.print && job.in_rock(id)).then_some(IN_ROCK)
    })
}

/// Plays the draft to the playhead and draws its sand over the course, or the final's moment where
/// the final is made and right for the scene as it is (Task 10). Whether a picture is shown.
fn sand(ui: &Ui, studio: &mut Studio, view: &CourseView, room: Rect) -> bool {
    let Some(render) = studio.panels.inspector.render.clone() else { return false };
    studio.sand_run.start_on(&render);
    let (Some(job), Some(setup)) = (&studio.sand_run.job, &studio.sand_run.setup) else { return false };
    // (The draft always follows the playhead, also while the final shows, so leaving the made stretch
    // never waits for it, as in a Water scene.)
    let target = frame_of(studio.time);
    job.follow(target);
    // (Until the new body comes, the old one keeps the look its kinds were numbered for.)
    let restarting = setup.print != job.plays();
    let look = match (restarting, studio.sand_run.picture.last_look()) {
        (true, Some(last)) => last.clone(),
        _ => setup.look.clone(),
    };
    // (The final's moment is drawn by the draft's drawing, whose kinds are the scene's as it is.)
    let print = studio.sand_final.shown_print();
    let moment = match (restarting, print) {
        (false, Some(print)) => studio.sand_final.moment(&studio.water_final.finals, target).map(|m| (print, m)),
        _ => None,
    };
    let showing_final = moment.is_some();
    let painter = ui.painter_at(room);
    let rock = studio.water_stage.rock();
    let shown = studio.sand_run.picture.show(&painter, &render, job, &look, view, rock, moment);
    if job.busy() || studio.playing {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    }
    if !showing_final
        && let Some(reached) = job.reached()
        && (reached + BEHIND < target || restarting)
    {
        let behind = match restarting {
            true => "Starting the sand over…".to_owned(),
            false => format!("Working out the sand… {:.1} s", f64::from(reached) / 60.0),
        };
        pill(ui, &painter, view.seen_rect().center_top() + vec2(0.0, 14.0), behind);
    }
    shown
}
