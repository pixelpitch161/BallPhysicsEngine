//! The Light stage (part 2's plan decisions 9 to 16, part 3's 24 to 31), in place of the ball preview, laid out as
//! Water's: a strip with the tool in hand, what it offers (its chips of ready pieces, the Pen's options, Select's
//! switches and arranging) and how far the light has gathered at its right end; the rail with Select, Light, Glass,
//! Mirror, Filter, Screen, Volume and Pen; and the table fitted to the room, zoomed and panned as Water's course, the
//! light engine's picture on it with each piece's Outline and Tint and the helpers over it.

use bpe_core::SimKind;
use bpe_kit::modules::water::SCREEN;
use eframe::egui::{self, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use glam::Vec2;

use super::job::{Gathered, LightRequest};
use super::picture::picture_size;
use super::{LIGHT_STOPPED, arrange, pen, probe, rig_tool, thumbs, tools};
use crate::app::Studio;
use crate::style;
use crate::water_mode::course_view::CourseView;
use crate::water_mode::rail::{self, Tool};
use crate::water_mode::stage::{STRIP_H, keep_strip, rooms, zoom_and_pan};

/// The room the light's words take at the strip's right end.
const WORDS_W: f32 = 200.0;

/// Shows the Light stage in the middle of the window, and applies what was clicked and dragged there.
pub fn stage(ui: &mut Ui, studio: &mut Studio) {
    let (strip_rect, rail_rect, room) = rooms(ui.available_rect_before_wrap(), studio.water_stage.strip_height());
    let response = ui.allocate_rect(room, Sense::click_and_drag());
    studio.water_stage.over_course = false;
    let panning = zoom_and_pan(ui, &response, studio, room);
    studio.light_stage.over_table = studio.water_stage.over_course;
    let (zoom, centre) = studio.water_stage.zoom.unwrap_or((1.0, Vec2::ZERO));
    let view = CourseView::fit_zoomed(room, SCREEN, zoom, centre);
    studio.water_stage.view = Some(view);
    let tool = studio.water_stage.tool;
    if tool != Tool::Pen {
        studio.light_stage.pen.drop_shape();
    }
    if tool != Tool::Rig {
        studio.light_stage.rig.drop_drag();
    }
    // The light at the playhead (a light's Switching follows it).
    if studio.light_run.setup.as_ref().is_some_and(|s| s.time != studio.time as f32) {
        studio.follow_light_setup();
    }
    let helpers = tools::helpers(studio);
    if !panning {
        if tool == Tool::Select {
            tools::select(ui, &response, studio, &view, &helpers);
        } else if tool == Tool::Pen {
            pen::on_stage(ui, &response, studio, &view);
        } else if tool == Tool::Rig {
            rig_tool::on_stage(ui, &response, studio, &view, &helpers);
        } else if response.clicked()
            && let Some(at) = response.interact_pointer_pos()
            && view.holds(at)
        {
            let step = studio.grid.step(ui.input(|i| i.modifiers.alt));
            tools::place(studio, tool, crate::grid::snap_point(view.to_world(at), step));
        }
    }
    let dragging = response.dragged() && !panning;
    let painter = ui.painter_at(room);
    painter.rect_filled(view.seen_rect(), 0.0, style::chooser::LIGHT_TABLE);
    light(ui, studio, &view, dragging);
    if let Some(setup) = &studio.light_run.setup {
        tools::paint_overlays(&painter, setup, &view);
    }
    // (The helpers of the scene as it is after this frame's edits.)
    let helpers = tools::helpers(studio);
    if !studio.light_stage.preview {
        tools::paint(ui, &painter, studio, &view, &helpers);
        if tool == Tool::Pen {
            pen::paint(ui, &painter, studio, &view);
        }
        if tool == Tool::Rig {
            rig_tool::paint(ui, &painter, studio, &view);
        }
    }
    probe_card(ui, &painter, studio, &view, &response, &helpers, dragging || panning);
    painter.rect_stroke(view.seen_rect(), 0.0, Stroke::new(1.0, style::LINE), egui::StrokeKind::Outside);
    strip(ui, studio, strip_rect, dragging);
    rail::show(ui, rail_rect, &mut studio.water_stage.tool, Tool::of(SimKind::Light));
}

/// Asks the light for the picture of the part of the table seen, and shows the newest one it drew.
fn light(ui: &Ui, studio: &mut Studio, view: &CourseView, dragging: bool) {
    let Some(render) = studio.panels.inspector.render.clone() else { return };
    studio.light_run.start_on(&render);
    let moving = studio.light_run.moving(dragging);
    let (Some(job), Some(setup)) = (&studio.light_run.job, &studio.light_run.setup) else { return };
    let seen = view.seen();
    let rect = view.seen_rect();
    let pixels = ui.ctx().pixels_per_point();
    let size = picture_size(Vec2::new(rect.width(), rect.height()) * pixels, moving);
    let frame = studio.light_frame();
    job.ask(LightRequest { setup: setup.clone(), size, seen, frame });
    let shown = job.shown();
    let painter = ui.painter_at(view.seen_rect());
    studio.light_run.picture.show(&painter, &render, shown.as_ref(), view);
    if moving || job.busy() {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    }
    thumbs::serve(studio, &render);
    if thumbs::waiting(studio) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    }
}

/// The light probe: follows the pointer resting on the table with Select in hand (not while dragging, on a handle, or
/// with Probe off) and shows its card once it has looked.
fn probe_card(
    ui: &Ui,
    painter: &egui::Painter,
    studio: &mut Studio,
    view: &CourseView,
    response: &egui::Response,
    helpers: &[tools::Helper],
    busy: bool,
) {
    let on = studio.water_stage.tool == Tool::Select && !studio.light_stage.probe_off && !busy;
    let hover = response
        .hover_pos()
        .filter(|p| on && view.holds(*p) && !ui.input(|i| i.pointer.any_down()))
        .filter(|p| !tools::on_handle(studio, helpers, view, *p));
    let setup = studio.light_run.setup.clone();
    if studio.light_stage.probe.follow(hover, setup.as_ref(), view) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    }
    if let Some((at, found)) = studio.light_stage.probe.shown() {
        probe::paint(ui, painter, view, at, &found);
    }
}

/// The light's words: "Draft" while moving or before the first still pass, "Gathering light 40 %", "Clean", or that it
/// stopped (`None` before there is a light).
pub fn words(studio: &Studio, moving: bool) -> Option<(String, bool)> {
    let job = studio.light_run.job.as_ref()?;
    Some(match job.gathered() {
        Gathered::Stopped => (LIGHT_STOPPED.to_owned(), true),
        _ if moving => ("Draft".to_owned(), false),
        Gathered::Waiting | Gathered::Draft => ("Draft".to_owned(), false),
        Gathered::Gathering(share) => (format!("Gathering light {:.0} %", share * 100.0), false),
        Gathered::Clean => ("Clean".to_owned(), false),
    })
}

/// The strip: the tool in hand and what it does (its chips), what the stage says about the thing picked, and how far
/// the light has gathered at its right end.
fn strip(ui: &mut Ui, studio: &mut Studio, strip: Rect, dragging: bool) {
    let tool = studio.water_stage.tool;
    ui.painter().rect_filled(strip, 0.0, style::PANEL);
    ui.painter().hline(strip.x_range(), strip.bottom(), Stroke::new(1.0, style::LINE_SOFT));
    let inside = strip.shrink2(vec2(10.0, 0.0));
    let right =
        Rect::from_min_max(pos2(inside.right() - WORDS_W, inside.top()), pos2(inside.right(), inside.top() + STRIP_H));
    let first = Rect::from_min_size(inside.min, vec2(inside.width() - WORDS_W - 8.0, STRIP_H));
    let layout = egui::Layout::top_down(egui::Align::Min);
    let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(first).layout(layout));
    bar.horizontal_wrapped(|bar| {
        bar.set_min_height(STRIP_H);
        bar.label(RichText::new(tool.name()).font(style::semibold(13.0)));
        match tool {
            Tool::Select => arrange::strip(bar, studio),
            Tool::Pen => pen::strip(bar, studio),
            Tool::Rig => rig_tool::strip(bar, studio),
            _ => {}
        }
        bar.label(RichText::new(tool.hint_among(&Tool::LIGHT)).color(style::MUTED));
        if let Some(note) = note(studio) {
            bar.label(RichText::new(note).color(style::TEXT));
        }
    });
    tools::chips(&mut bar, studio, tool);
    let moving = studio.light_run.moving(dragging);
    if let Some((text, problem)) = words(studio, moving) {
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        let mut words_ui = ui.new_child(egui::UiBuilder::new().max_rect(right).layout(layout));
        let colour = if problem { style::PROBLEM } else { style::MUTED };
        let label = egui::Label::new(RichText::new(&text).small().color(colour)).truncate();
        words_ui.add(label).on_hover_text(text);
    }
    keep_strip(ui, studio, strip, bar.min_rect().bottom());
}

/// What the stage says about the thing picked: why it was left out of the light.
fn note(studio: &Studio) -> Option<&'static str> {
    let id = studio.selection.primary?;
    studio.light_run.setup.as_ref()?.note_for(id)
}
