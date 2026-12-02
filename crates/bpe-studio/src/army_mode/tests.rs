//! The Army stage: placing, picking and moving squads in Setup, the strip, and the battle's words.

use std::time::{Duration, Instant};

use super::placing::{Drag, squad_size};
use super::{stage, step_at};
use crate::app::Studio;
use crate::style;
use bpe_army::{Kind, Side};
use bpe_core::ThingId;
use bpe_kit::things::army::{self, Field, SQUAD, add_squad};
use eframe::egui::{self, Pos2};
use egui_kittest::{Harness, kittest::Queryable};
use glam::Vec2;

const SIZE: egui::Vec2 = egui::Vec2::new(540.0, 1000.0);

/// The stage alone, recording each frame's edit as the editor's frame does.
fn harness<'a>(studio: Studio) -> Harness<'a, Studio> {
    let mut h = Harness::builder()
        .with_size(SIZE)
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(8)
        .allow_missing_glyphs()
        .with_context_setup(style::apply)
        .build_ui_state(
            |ui, studio: &mut Studio| {
                let before = studio.scene.clone();
                egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| stage(ui, studio));
                studio.record_frame(before);
            },
            studio,
        );
    h.run_ok();
    h
}

/// A place on a one-screen field in world units, and back.
fn to_world(at: Vec2) -> Vec2 {
    Field::ONE.to_world(at)
}

fn fit(kind: Kind, wide: u32, deep: u32, at: Vec2) -> Vec2 {
    Field::ONE.fit(kind, wide, deep, at)
}

fn has(h: &Harness<Studio>, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

/// Where field point `at` is on the screen.
fn screen(h: &Harness<Studio>, at: Vec2) -> Pos2 {
    h.state().army_stage.view.expect("the stage was drawn").to_screen(at)
}

fn squads(studio: &Studio) -> Vec<ThingId> {
    studio.scene.order.iter().copied().filter(|id| studio.scene.things[id].kind == SQUAD).collect()
}

/// A squad's place on the field.
fn field_place(studio: &Studio, id: ThingId) -> Vec2 {
    Field::of_scene(&studio.scene).to_field(studio.scene.things[&id].transform.position)
}

fn button(h: &mut Harness<Studio>, at: Pos2, pressed: bool) {
    let button = egui::PointerButton::Primary;
    h.event(egui::Event::PointerButton { pos: at, button, pressed, modifiers: egui::Modifiers::NONE });
    h.step();
}

fn click_at(h: &mut Harness<Studio>, at: Pos2) {
    h.hover_at(at);
    h.step();
    button(h, at, true);
    button(h, at, false);
    h.run_ok();
}

/// Presses at `from` and moves to `to` in a few steps, still held.
fn hold_drag(h: &mut Harness<Studio>, from: Pos2, to: Pos2) {
    h.hover_at(from);
    h.step();
    button(h, from, true);
    for k in 1..=8 {
        h.event(egui::Event::PointerMoved(from + (to - from) * (k as f32 / 8.0)));
        h.step();
    }
}

fn drag(h: &mut Harness<Studio>, from: Pos2, to: Pos2) {
    hold_drag(h, from, to);
    button(h, to, false);
    h.run_ok();
}

/// An Army scene with one Blue 9 x 3 spearmen squad at field point `at`.
fn with_squad(at: Vec2) -> (Studio, ThingId) {
    let mut studio = Studio::headless_army();
    let kit = studio.kit.clone();
    let before = studio.scene.clone();
    let id = add_squad(&mut studio.scene, &kit.registry, Side::Blue, Kind::Spearmen, 9, 3, to_world(at)).unwrap();
    studio.after_edit(before);
    studio.history.end_merging();
    (studio, id)
}

#[test]
fn delete_removes_the_squad_picked_on_the_stage() {
    let (studio, id) = with_squad(Vec2::new(135.0, 300.0));
    // The things panel beside the stage, as in the editor (it is where Delete is heard).
    let mut h = Harness::builder()
        .with_size(egui::vec2(1100.0, 1000.0))
        .with_step_dt(1.0 / 60.0)
        .with_max_steps(8)
        .allow_missing_glyphs()
        .with_context_setup(style::apply)
        .build_ui_state(
            |ui, studio: &mut Studio| {
                let ctx = ui.ctx().clone();
                let before = studio.scene.clone();
                studio.recorded = false;
                studio.shortcuts(&ctx);
                studio.left_panel(ui, &before);
                egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| stage(ui, studio));
                studio.record_frame(before);
            },
            studio,
        );
    h.run_ok();
    let on = screen(&h, Vec2::new(135.0, 300.0));
    click_at(&mut h, on);
    assert_eq!(h.state().selection.primary, Some(id), "a click on the squad picks it");
    h.key_press(egui::Key::Delete);
    h.run_ok();
    assert!(squads(h.state()).is_empty(), "Delete takes it away");
    assert!(h.state().army_run.setup.as_ref().is_some_and(|s| s.squads.is_empty()));
    assert!(h.state_mut().undo(), "one undo step");
    assert_eq!(squads(h.state()), [id]);
}

#[test]
fn a_click_drops_one_fighter() {
    let mut h = harness(Studio::headless_army());
    let undo_before = h.state().history.undo.len();
    let middle = screen(&h, Vec2::new(135.0, 240.0));
    click_at(&mut h, middle);
    let s = h.state();
    let found = squads(s);
    assert_eq!(found.len(), 1);
    let card = army::squad_card(&s.scene, found[0]);
    assert_eq!(
        (card.side.to_engine(), card.kind.to_engine(), card.wide, card.deep),
        (Side::Blue, Kind::Spearmen, 1, 1)
    );
    assert_eq!(s.scene.things[&found[0]].name, "Blue spearmen");
    assert!(
        field_place(s, found[0]).distance(Vec2::new(135.0, 240.0)) < 1.0,
        "{} {:?} {middle:?}",
        field_place(s, found[0]),
        s.army_stage.view
    );
    assert_eq!(s.selection.primary, Some(found[0]));
    assert_eq!(s.history.undo.len(), undo_before + 1, "one undo step");
    assert!(s.army_run.setup.as_ref().is_some_and(|setup| setup.squads.len() == 1), "the setup follows at once");
}

#[test]
fn a_drag_lays_out_a_squad() {
    let mut h = harness(Studio::headless_army());
    h.query_all_by_label("Red").next().unwrap().click();
    h.run_ok();
    h.query_all_by_label("Archers").next().unwrap().click();
    h.run_ok();
    assert_eq!((h.state().army_stage.side, h.state().army_stage.piece), (Side::Red, Kind::Archers));
    let (from, to) = (Vec2::new(100.0, 100.0), Vec2::new(160.0, 113.0));
    let (a, b) = (screen(&h, from), screen(&h, to));
    hold_drag(&mut h, a, b);
    match h.state().army_stage.drag {
        Some(Drag::Place { from: f, to: t, placing: true }) => assert_eq!(squad_size(Kind::Archers, t - f), (9, 2)),
        other => panic!("laying out a squad: {other:?}"),
    }
    assert!(squads(h.state()).is_empty(), "nothing is added until it is let go");
    button(&mut h, b, false);
    h.run_ok();
    let s = h.state();
    let found = squads(s);
    assert_eq!(found.len(), 1);
    let card = army::squad_card(&s.scene, found[0]);
    assert_eq!((card.side.to_engine(), card.kind.to_engine(), card.wide, card.deep), (Side::Red, Kind::Archers, 9, 2));
    assert_eq!(s.scene.things[&found[0]].name, "Red archers");
    assert!(field_place(s, found[0]).distance((from + to) / 2.0) < 1.0);
    assert_eq!(s.selection.primary, Some(found[0]));
}

#[test]
fn dragging_a_squad_moves_it() {
    let (studio, id) = with_squad(Vec2::new(135.0, 300.0));
    let mut h = harness(studio);
    let undo_before = h.state().history.undo.len();
    let (from, to) = (screen(&h, Vec2::new(135.0, 300.0)), screen(&h, Vec2::new(155.0, 270.0)));
    drag(&mut h, from, to);
    let s = h.state();
    assert_eq!(squads(s), [id], "the same squad, no new one");
    assert!(field_place(s, id).distance(Vec2::new(155.0, 270.0)) < 1.0, "{}", field_place(s, id));
    assert_eq!(s.selection.primary, Some(id));
    assert_eq!(s.history.undo.len(), undo_before + 1, "one undo step");
}

#[test]
fn a_squad_dragged_off_the_field_is_fitted() {
    let (studio, id) = with_squad(Vec2::new(135.0, 300.0));
    let mut h = harness(studio);
    let (from, to) = (screen(&h, Vec2::new(135.0, 300.0)), screen(&h, Vec2::new(272.0, 482.0)));
    drag(&mut h, from, to);
    let want = fit(Kind::Spearmen, 9, 3, Vec2::new(272.0, 482.0));
    assert!(field_place(h.state(), id).distance(want) < 0.01, "{}", field_place(h.state(), id));
}

#[test]
fn escape_lets_a_move_go_with_no_change() {
    let (studio, id) = with_squad(Vec2::new(135.0, 300.0));
    let mut h = harness(studio);
    let before = h.state().scene.clone();
    let steps = h.state().history.undo.len();
    let (from, to) = (screen(&h, Vec2::new(135.0, 300.0)), screen(&h, Vec2::new(60.0, 200.0)));
    hold_drag(&mut h, from, to);
    assert!(field_place(h.state(), id).distance(Vec2::new(135.0, 300.0)) > 10.0, "it moves while held");
    assert_eq!(h.state().history.undo.len(), steps + 1, "the move is an undo step while it lasts");
    h.key_press(egui::Key::Escape);
    h.step();
    button(&mut h, to, false);
    h.run_ok();
    assert_eq!(h.state().scene.things[&id].transform, before.things[&id].transform);
    assert_eq!(squads(h.state()), [id]);
    // Nothing is left to undo for it: Undo takes back the edit before.
    assert_eq!(h.state().history.undo.len(), steps);
    assert!(h.state().scene == before);
}

#[test]
fn a_click_on_empty_field_selects_only_the_new_squad() {
    let (mut studio, id) = with_squad(Vec2::new(135.0, 300.0));
    studio.selection.set(id);
    let mut h = harness(studio);
    // A click on the squad keeps it picked and adds nothing.
    let on = screen(&h, Vec2::new(135.0, 300.0));
    click_at(&mut h, on);
    assert_eq!((squads(h.state()).len(), h.state().selection.primary), (1, Some(id)));
    let empty = screen(&h, Vec2::new(40.0, 60.0));
    click_at(&mut h, empty);
    let s = h.state();
    let found = squads(s);
    assert_eq!(found.len(), 2);
    assert_eq!(s.selection.primary, Some(found[1]));
    assert!(!s.selection.contains(id));
}

#[test]
fn undo_takes_a_placed_squad_away() {
    let mut h = harness(Studio::headless_army());
    let at = screen(&h, Vec2::new(135.0, 240.0));
    click_at(&mut h, at);
    assert_eq!(squads(h.state()).len(), 1);
    assert!(h.state_mut().undo());
    h.run_ok();
    assert!(squads(h.state()).is_empty());
    assert!(h.state().army_run.setup.as_ref().is_some_and(|s| s.squads.is_empty()));
}

#[test]
fn nothing_is_placed_while_a_battle_shows() {
    let mut studio = Studio::headless_army();
    studio.time = 1.0;
    let mut h = harness(studio);
    let at = screen(&h, Vec2::new(135.0, 240.0));
    click_at(&mut h, at);
    let (from, to) = (screen(&h, Vec2::new(100.0, 100.0)), screen(&h, Vec2::new(160.0, 130.0)));
    drag(&mut h, from, to);
    assert!(squads(h.state()).is_empty());
}

#[test]
fn the_strip_counts_each_side_and_back_to_setup_returns() {
    let mut h = harness(Studio::headless_army());
    assert!(has(&h, super::status::NEEDS_BOTH) && has(&h, super::status::HOW_TO_PLACE));
    assert!(!has(&h, "Back to setup"), "already in Setup");
    let kit = h.state().kit.clone();
    let s = h.state_mut();
    let before = s.scene.clone();
    add_squad(&mut s.scene, &kit.registry, Side::Blue, Kind::Spearmen, 9, 3, to_world(Vec2::new(135.0, 400.0)))
        .unwrap();
    add_squad(&mut s.scene, &kit.registry, Side::Red, Kind::Riders, 3, 3, to_world(Vec2::new(135.0, 80.0))).unwrap();
    s.after_edit(before);
    h.run_ok();
    assert!(has(&h, "Setup. Blue 27, Red 9."));
    // A battle showing: Back to setup takes the playhead to the start and stops.
    h.state_mut().time = 2.0;
    h.run_ok();
    assert!(has(&h, "Back to setup"));
    h.query_all_by_label("Back to setup").next().unwrap().click();
    h.run_ok();
    assert!(h.state().army_setup() && h.state().time == 0.0);
    assert!(!has(&h, "Back to setup"));
}

/// Runs the stage until the battle it shows has got to the playhead.
fn run_until_shown(h: &mut Harness<Studio>) {
    let started = Instant::now();
    let want = step_at(h.state().time);
    loop {
        h.step();
        let reached = h.state().army_run.reached();
        if reached == Some(want) {
            h.step();
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(120), "the battle gets to step {want}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn show_what_squads_are_doing_writes_their_words() {
    let (mut studio, ..) = crate::app::army_tests::army_with_squads();
    studio.time = 2.0;
    let mut h = harness(studio);
    run_until_shown(&mut h);
    let words: Vec<&'static str> = {
        let battle = h.state_mut().army_run.battle_at(step_at(2.0)).unwrap();
        battle.squads().iter().filter(|s| s.alive > 0).map(|s| s.state.word()).collect()
    };
    assert!(!words.is_empty());
    assert!(!words.iter().any(|w| has(&h, w)), "off: no words");
    h.state_mut().army_stage.show_doing = true;
    h.step();
    h.step();
    for word in words {
        assert!(has(&h, word), "{word} shows");
    }
}

#[test]
fn the_winner_is_named() {
    // A battle that ends: the engine's own spearmen-against-riders setup, played to its end.
    let setup = bpe_army::setups::get("spears_riders");
    let mut battle = bpe_army::Battle::new(&setup);
    while battle.outcome().is_none() {
        assert!(battle.step_no() < 150 * 60, "spears against riders ends within 150 s");
        battle.step();
    }
    let end = battle.step_no();
    let mut studio = Studio::headless_army();
    let kit = studio.kit.clone();
    let before = studio.scene.clone();
    for s in &setup.squads {
        add_squad(&mut studio.scene, &kit.registry, s.side, s.kind, s.wide, s.deep, to_world(Vec2::new(s.x, s.y)))
            .unwrap();
    }
    studio.scene.things.get_mut(&ThingId::ROOT).unwrap().params.set("duration", bpe_core::Value::Number(200.0));
    studio.after_edit(before);
    studio.time = (end + 60) as f64 / 60.0;
    let mut h = harness(studio);
    run_until_shown(&mut h);
    let words = super::stage::outcome_words(battle.outcome().unwrap());
    assert!(has(&h, &words), "{words} shows");
}

// The bigger field, zoom and pan.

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

fn space(h: &mut Harness<Studio>, pressed: bool, repeat: bool) {
    let (key, modifiers) = (egui::Key::Space, egui::Modifiers::NONE);
    h.event(egui::Event::Key { key, physical_key: None, pressed, repeat, modifiers });
    h.step();
}

/// An empty Army scene whose field is `screens` screens across.
fn army_of(screens: f64) -> Studio {
    let mut studio = Studio::headless_army();
    let card = studio.scene.card_mut(ThingId::ROOT, bpe_core::SlotId::Battle).unwrap();
    card.params.set("field_size", bpe_core::Value::Number(screens));
    studio.scene_changed();
    studio
}

fn view(h: &Harness<Studio>) -> super::field_view::FieldView {
    h.state().army_stage.view.expect("the stage was drawn")
}

/// [`harness`] with the editor's keys read each frame, as the app reads them before the stage.
fn harness_with_keys<'a>(studio: Studio) -> Harness<'a, Studio> {
    let mut h = Harness::builder()
        .with_size(SIZE)
        .with_step_dt(1.0 / 60.0)
        .allow_missing_glyphs()
        .with_context_setup(style::apply)
        .build_ui_state(
            |ui, studio: &mut Studio| {
                let before = studio.scene.clone();
                studio.shortcuts(ui.ctx());
                egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| stage(ui, studio));
                studio.record_frame(before);
            },
            studio,
        );
    h.run_ok();
    h
}

#[test]
fn a_bigger_field_shows_whole_in_the_same_picture() {
    let one = harness(Studio::headless_army());
    let mut four = harness(army_of(4.0));
    assert_eq!(view(&one).picture, view(&four).picture);
    assert!((view(&four).unit() - view(&one).unit() / 4.0).abs() < 1e-4);
    assert!(!has(&four, "Fit"), "nothing to fit: the whole field shows");
    // A click near the picture's bottom-right corner drops a fighter far past one screen.
    let corner = view(&four).picture.max - egui::vec2(20.0, 20.0);
    let want = view(&four).to_field(corner);
    assert!(want.x > 1000.0 && want.y > 1800.0, "{want}");
    click_at(&mut four, corner);
    let found = squads(four.state());
    assert_eq!(found.len(), 1);
    assert!(field_place(four.state(), found[0]).distance(want) < 0.5);
    let setup = four.state().army_run.setup.clone().unwrap();
    assert_eq!(setup.field, (1080.0, 1920.0));
    assert!((Vec2::new(setup.squads[0].x, setup.squads[0].y) - want).length() < 0.5);
}

/// The wheel zooms about the pointer (the world point under it stays there), a middle drag pans, and
/// a double middle-click or Fit shows the whole field again.
#[test]
fn the_wheel_zooms_the_field_about_the_pointer_and_a_middle_drag_pans_it() {
    let mut h = harness(army_of(3.0));
    let whole = view(&h);
    let at = whole.picture.center() + egui::vec2(40.0, 150.0);
    let held = whole.to_world(at);
    wheel(&mut h, at, 600.0);
    let zoomed = view(&h);
    assert!(h.state().army_stage.zoom.is_some_and(|z| z.zoomed()));
    assert!(zoomed.unit() > whole.unit() * 2.0, "{} then {}", whole.unit(), zoomed.unit());
    assert!(
        zoomed.to_world(at).distance(held) < 1.0,
        "the point under the pointer stays: {held} {}",
        zoomed.to_world(at)
    );
    assert_eq!(zoomed.picture, whole.picture, "the picture never moves");
    assert!(zoomed.field.contains_rect(zoomed.picture), "it is all field");
    assert!(has(&h, "Fit"));
    // A middle drag moves the field with the pointer, and places nothing.
    h.hover_at(at);
    h.step();
    middle(&mut h, at, true);
    for k in 1..=5 {
        h.event(egui::Event::PointerMoved(at + egui::vec2(0.0, -10.0 * k as f32)));
        h.step();
    }
    middle(&mut h, at + egui::vec2(0.0, -50.0), false);
    h.run_ok();
    let panned = view(&h);
    assert!(panned.to_world(at + egui::vec2(0.0, -50.0)).distance(held) < 1.0, "the field moved with it");
    assert!(squads(h.state()).is_empty(), "a pan places nothing");
    // A double middle-click shows the whole field again.
    for _ in 0..2 {
        middle(&mut h, at, true);
        middle(&mut h, at, false);
    }
    h.run_ok();
    assert_eq!(h.state().army_stage.zoom, None);
    assert_eq!(view(&h), whole);
    // And so does Fit.
    wheel(&mut h, at, 600.0);
    assert!(h.state().army_stage.zoom.is_some());
    h.query_all_by_label("Fit").next().expect("Fit shows when zoomed").click();
    h.run_ok();
    assert_eq!(h.state().army_stage.zoom, None);
    assert!(!has(&h, "Fit"));
}

#[test]
fn a_click_on_a_zoomed_field_places_the_fighter_under_the_pointer() {
    let mut h = harness(army_of(2.0));
    let at = view(&h).picture.center() + egui::vec2(-60.0, 80.0);
    wheel(&mut h, at, 500.0);
    let zoomed = view(&h);
    assert!(h.state().army_stage.zoom.is_some());
    let p = zoomed.picture.center() + egui::vec2(30.0, -40.0);
    let want = zoomed.to_field(p);
    click_at(&mut h, p);
    let found = squads(h.state());
    assert_eq!(found.len(), 1);
    assert!(field_place(h.state(), found[0]).distance(want) < 0.5);
    // A drag lays out a squad as big as the drag in field units: zoomed in, a short drag is a small squad.
    let (from, to) =
        (zoomed.picture.center() + egui::vec2(-120.0, 100.0), zoomed.picture.center() + egui::vec2(0.0, 130.0));
    let size = zoomed.to_field(to) - zoomed.to_field(from);
    drag(&mut h, from, to);
    let found = squads(h.state());
    assert_eq!(found.len(), 2);
    let card = army::squad_card(&h.state().scene, found[1]);
    assert_eq!((card.wide, card.deep), squad_size(Kind::Spearmen, size));
}

#[test]
fn the_field_size_on_the_strip_is_one_undo_step_and_shows_the_whole_field() {
    let (studio, id) = with_squad(Vec2::new(135.0, 240.0));
    let mut h = harness(studio);
    let at = view(&h).picture.center();
    wheel(&mut h, at, 400.0);
    assert!(h.state().army_stage.zoom.is_some());
    let undo = h.state().history.undo.len();
    let size = h.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Field size").rect();
    drag(&mut h, size.center(), size.center() + egui::vec2(60.0, 0.0));
    let field = Field::of_scene(&h.state().scene);
    assert!(field.screens > 2.5 && field.screens < 5.5, "{}", field.screens);
    assert_eq!(h.state().history.undo.len(), undo + 1, "one undo step");
    assert_eq!(h.state().army_stage.zoom, None, "the whole bigger field shows");
    // The squad keeps its place in the world: the middle of the bigger field. The battle's setup follows.
    assert!(field_place(h.state(), id).distance(field.size() / 2.0) < 1e-3);
    assert_eq!(h.state().army_run.setup.as_ref().unwrap().field, (field.size().x, field.size().y));
    assert!(h.state_mut().undo());
    h.run_ok();
    assert_eq!(Field::of_scene(&h.state().scene), Field::ONE);
}

/// Over the field, Space held with a drag pans it and leaves the playing and the squads alone; Space
/// alone still plays or pauses, on its release.
#[test]
fn space_and_a_drag_pans_the_field_without_placing_or_playing() {
    let mut h = harness_with_keys(army_of(3.0));
    let at = view(&h).picture.center();
    wheel(&mut h, at, 600.0);
    let held = view(&h).to_world(at);
    let playing = h.state().playing;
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
    assert!(view(&h).to_world(at + egui::vec2(0.0, -50.0)).distance(held) < 1.0, "the field moved with it");
    assert!(squads(h.state()).is_empty(), "a pan places nothing");
    space(&mut h, true, false);
    space(&mut h, false, false);
    assert_eq!(h.state().playing, !playing, "Space alone plays or pauses on its release");
}
