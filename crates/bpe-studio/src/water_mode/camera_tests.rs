//! The Water stage's zoom and pan and the Camera path tool (Water mode part 9d).

use super::rail::Tool;
use super::tests::{button, click_at, drag, harness, view, water_studio};
use crate::app::Studio;
use bpe_core::{Address, Value};
use eframe::egui::{self, Pos2, accesskit::Role};
use egui_kittest::{Harness, kittest::Queryable};
use glam::Vec2;

fn wheel(h: &mut Harness<Studio>, at: Pos2, dy: f32) {
    h.hover_at(at);
    h.step();
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, dy),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
        modifiers: egui::Modifiers::NONE,
    });
    // (The wheel's turn is spread over the next frames.)
    h.run_steps(40);
}

fn middle(h: &mut Harness<Studio>, at: Pos2, pressed: bool) {
    let button = egui::PointerButton::Middle;
    h.event(egui::Event::PointerButton { pos: at, button, pressed, modifiers: egui::Modifiers::NONE });
    h.step();
}

fn tall_studio() -> Studio {
    let mut studio = water_studio();
    let world = studio.scene.things.get_mut(&bpe_core::ThingId::ROOT).unwrap();
    let card = world.slots.get_mut(&bpe_core::SlotId::Water).unwrap();
    card.params.set("screens_tall", Value::Int(4));
    studio.scene_changed();
    studio
}

/// The wheel zooms about the pointer (the world point under it stays there), a middle drag pans, and
/// a double middle-click fits the whole course again.
#[test]
fn the_wheel_zooms_the_course_about_the_pointer_and_a_middle_drag_pans_it() {
    let mut h = harness(tall_studio());
    let fitted = view(&h);
    assert!(!fitted.zoomed && fitted.shot.is_none());
    let at = fitted.rect.center() + egui::vec2(30.0, 120.0);
    let held = fitted.to_world(at);
    wheel(&mut h, at, 600.0);
    let zoomed = view(&h);
    assert!(zoomed.zoomed && zoomed.scale() > fitted.scale() * 2.0, "{} then {}", fitted.scale(), zoomed.scale());
    assert!(
        zoomed.to_world(at).distance(held) < 0.5,
        "the point under the pointer stays: {held} {}",
        zoomed.to_world(at)
    );
    assert!(zoomed.to_screen(held).distance(at) < 0.5);
    let (lo, size) = zoomed.seen();
    assert!(size.y < 3840.0 && lo.y > -1920.0, "only part of the course shows: {lo} {size}");
    // A middle drag moves the course with the pointer.
    h.hover_at(at);
    h.step();
    middle(&mut h, at, true);
    for k in 1..=5 {
        h.event(egui::Event::PointerMoved(at + egui::vec2(0.0, -10.0 * k as f32)));
        h.step();
    }
    middle(&mut h, at + egui::vec2(0.0, -50.0), false);
    h.run();
    let panned = view(&h);
    assert!(panned.to_world(at + egui::vec2(0.0, -50.0)).distance(held) < 0.5, "the course moved with it");
    assert!(super::tests::of_kind(h.state(), bpe_kit::things::water::POUR).is_empty(), "a pan places nothing");
    // A double middle-click fits it again.
    for _ in 0..2 {
        middle(&mut h, at, true);
        middle(&mut h, at, false);
    }
    h.run();
    assert_eq!(h.state().water_stage.zoom, None);
    assert_eq!(view(&h), fitted);
}

/// [`super::tests::harness`] with the editor's keys read each frame, as the app reads them before the stage.
fn harness_with_keys<'a>(studio: Studio) -> Harness<'a, Studio> {
    let mut h = Harness::builder()
        .with_size(super::tests::SIZE)
        .with_step_dt(1.0 / 60.0)
        .allow_missing_glyphs()
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            |ui, studio: &mut Studio| {
                let before = studio.scene.clone();
                studio.shortcuts(ui.ctx());
                egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| super::stage::stage(ui, studio));
                studio.record_frame(before);
            },
            studio,
        );
    h.run();
    h
}

fn space(h: &mut Harness<Studio>, pressed: bool, repeat: bool) {
    let (key, modifiers) = (egui::Key::Space, egui::Modifiers::NONE);
    h.event(egui::Event::Key { key, physical_key: None, pressed, repeat, modifiers });
    h.step();
}

/// Over the course, Space held with a drag pans it and leaves the playing alone; Space alone plays or
/// pauses once, on its release, however long it is held.
#[test]
fn space_and_a_drag_pans_the_course_without_playing() {
    let mut h = harness_with_keys(tall_studio());
    let fitted = view(&h);
    let at = fitted.rect.center();
    wheel(&mut h, at, 600.0);
    let held = view(&h).to_world(at);
    let playing = h.state().playing;
    // Space alone, held with repeats: one toggle, on release.
    space(&mut h, true, false);
    space(&mut h, true, true);
    space(&mut h, true, true);
    assert_eq!(h.state().playing, playing, "not on the press or its repeats");
    space(&mut h, false, false);
    assert_eq!(h.state().playing, !playing, "on the release");
    h.state_mut().set_playing(playing);
    h.run_steps(2);
    // Space and a drag: the course moves, the playing doesn't.
    space(&mut h, true, false);
    button(&mut h, at, true);
    for k in 1..=5 {
        h.event(egui::Event::PointerMoved(at + egui::vec2(0.0, -10.0 * k as f32)));
        space(&mut h, true, true);
    }
    button(&mut h, at + egui::vec2(0.0, -50.0), false);
    space(&mut h, false, false);
    h.run_steps(2);
    assert_eq!(h.state().playing, playing);
    assert!(view(&h).to_world(at + egui::vec2(0.0, -50.0)).distance(held) < 0.5, "the course moved with it");
    assert!(super::tests::of_kind(h.state(), bpe_kit::things::water::POUR).is_empty(), "a pan places nothing");
}

/// A Carve stroke on a zoomed course digs where the pointer was.
#[test]
fn a_carve_stroke_on_a_zoomed_course_digs_under_the_pointer() {
    let mut h = harness(tall_studio());
    h.get_by_role_and_label(Role::Button, "Carve").click();
    h.run();
    let fitted = view(&h);
    wheel(&mut h, fitted.rect.center(), 500.0);
    let v = view(&h);
    let (from, to) = (v.rect.center(), v.rect.center() + egui::vec2(60.0, 20.0));
    drag(&mut h, from, to);
    let strokes = bpe_kit::things::water::carving_of(&h.state().scene).list;
    assert_eq!(strokes.len(), 1);
    assert!(Vec2::from(strokes[0].points[0]).distance(v.to_world(from)) < 1.0);
}

fn position(h: &Harness<Studio>) -> Address {
    Address::own(bpe_kit::camera_of(&h.state().scene).unwrap(), "position")
}

fn keys(h: &Harness<Studio>) -> Vec<(f64, Value)> {
    let track = h.state().scene.tracks.get(&position(h));
    track.map(|t| t.keys.iter().map(|k| (k.time, k.value.clone())).collect()).unwrap_or_default()
}

/// A click puts a Position key at the playhead (one undo step), a drag on its dot moves it, Alt-click
/// removes it, and the strip's Zoom keys the Zoom at the playhead.
#[test]
fn the_camera_path_tool_keys_the_camera_where_it_is_clicked() {
    let mut h = harness(tall_studio());
    h.get_by_role_and_label(Role::Button, Tool::CameraPath.name()).click();
    h.run();
    assert_eq!(h.state().water_stage.tool, Tool::CameraPath);
    h.state_mut().time = 2.0;
    h.run();
    let v = view(&h);
    let at = v.to_screen(Vec2::new(0.0, 900.0));
    click_at(&mut h, at);
    let k = keys(&h);
    assert_eq!(k.len(), 1);
    let Value::Vec2([x, y]) = k[0].1 else { panic!("{k:?}") };
    assert_eq!(k[0].0, 2.0);
    assert!(Vec2::new(x, y).distance(v.to_world(at)) < 1.0, "{x} {y}");
    // Again at the same moment: replaced, not doubled.
    let again = v.to_screen(Vec2::new(0.0, 1200.0));
    click_at(&mut h, again);
    assert_eq!(keys(&h).len(), 1);
    // A key at another moment, then a drag of its dot.
    h.state_mut().time = 4.0;
    h.run();
    let other = v.to_screen(Vec2::new(0.0, -600.0));
    click_at(&mut h, other);
    assert_eq!(keys(&h).len(), 2);
    let moved_to = v.to_screen(Vec2::new(200.0, -400.0));
    drag(&mut h, other, moved_to);
    let k = keys(&h);
    assert_eq!(k.len(), 2, "a drag moves the key: {k:?}");
    let Value::Vec2([x, y]) = k[1].1 else { panic!() };
    assert!(Vec2::new(x, y).distance(v.to_world(moved_to)) < 1.0, "{x} {y}");
    assert!(h.state_mut().undo(), "the drag is one undo step");
    h.run();
    let Value::Vec2([x, y]) = keys(&h)[1].1 else { panic!() };
    assert!(Vec2::new(x, y).distance(v.to_world(other)) < 1.0, "back where it was: {x} {y}");
    // Alt-click takes a key away.
    h.hover_at(other);
    h.step();
    let alt = egui::Modifiers::ALT;
    h.event(egui::Event::ModifiersChanged(alt));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: other,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: alt,
        });
        h.step();
    }
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run();
    assert_eq!(keys(&h).len(), 1, "{:?}", keys(&h));
    // The strip's Zoom keys the Zoom at the playhead.
    assert!(h.query_by_label(Tool::CameraPath.hint()).is_some(), "the strip says what the tool does");
    let field = h.get_by_role_and_label(Role::SpinButton, "Zoom").rect();
    drag(&mut h, field.center(), field.center() + egui::vec2(100.0, 0.0));
    let camera = bpe_kit::camera_of(&h.state().scene).unwrap();
    let zoom = &h.state().scene.tracks[&Address::own(camera, "zoom")].keys;
    assert_eq!(zoom.len(), 1);
    let Value::Number(z) = zoom[0].value else { panic!() };
    assert_eq!(zoom[0].time, 4.0);
    assert!(z > 1.5 && z < 2.5, "{z}");
}
