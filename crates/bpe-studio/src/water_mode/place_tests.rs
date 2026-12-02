//! The picked Pour's, Drain's and Force's handles on the Water stage, the tool strip that keeps one
//! height, and the all-rock words inside the frame (Water review fixes R5).

use super::place_handles::{MOUTH_OFF, SPEED_PER_PT, WIND_TIP};
use super::rail::Tool;
use super::stage::{ALL_ROCK, MARKER_R};
use super::tests::{click_at, drag, harness, view, water_studio};
use crate::app::Studio;
use bpe_core::{Address, Settings, SlotId, ThingId, Value};
use bpe_kit::modules::water::{DrainCard, ForceCard, PourCard};
use bpe_kit::things::water;
use eframe::egui::{self, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use glam::Vec2;

/// The stage with a `kind` thing at `place` (its card's `settings` set), picked, and Select in hand.
fn with(kind: &str, place: Vec2, settings: &[(&str, Value)]) -> (Harness<'static, Studio>, ThingId) {
    let mut studio = water_studio();
    let kit = studio.kit.clone();
    let id = bpe_kit::add_thing(&mut studio.scene, &kit.registry, kind, ThingId::ROOT).unwrap();
    studio.scene.things.get_mut(&id).unwrap().transform.position = place;
    for (key, value) in settings {
        studio.scene.set_at(&kit.registry, &Address::on(id, SlotId::Main, key), value.clone()).unwrap();
    }
    studio.scene_changed();
    studio.water_stage.tool = Tool::Select;
    studio.selection.set(id);
    (harness(studio), id)
}

fn card<T: Settings>(h: &Harness<Studio>, id: ThingId) -> T {
    let s = h.state();
    water::draft::card_at(&s.scene, &s.resolved, id, s.time).expect("its card")
}

fn n(x: f64) -> Value {
    Value::Number(x)
}

/// The screen way at `deg` degrees.
fn way(deg: f32) -> egui::Vec2 {
    let (sin, cos) = deg.to_radians().sin_cos();
    vec2(cos, sin)
}

/// Where `place` is on the stage.
fn screen(h: &Harness<Studio>, place: Vec2) -> Pos2 {
    view(h).to_screen(place)
}

#[test]
fn a_pours_arrow_aims_it_and_sets_its_speed() {
    let place = Vec2::new(0.0, -300.0);
    let (mut h, pour) = with(water::POUR, place, &[]);
    let at = screen(&h, place);
    // The default pour: down at 300 px/s, an arrow 40 points past its marker.
    let tip = at + way(90.0) * (MARKER_R + 300.0 / SPEED_PER_PT);
    drag(&mut h, tip, at + way(0.0) * (MARKER_R + 80.0));
    let c: PourCard = card(&h, pour);
    assert!(c.aim.abs() < 1.0, "aimed right: {}", c.aim);
    assert_eq!(c.speed, 600.0, "80 points: 600 px/s");
    // With its Aim keyed, the tip keys it at the playhead.
    let kit = h.state().kit.clone();
    let aim = Address::on(pour, SlotId::Main, "aim");
    h.state_mut().scene.set_key(&kit.registry, &aim, 0.0, n(0.0)).unwrap();
    h.state_mut().scene_changed();
    h.run();
    drag(&mut h, at + way(0.0) * (MARKER_R + 80.0), at + way(-45.0) * (MARKER_R + 80.0));
    let s = h.state();
    assert!(s.scene.keyed(&aim), "still keyed");
    let keyed = s.scene.value_at_time(&kit.registry, &aim, 0.0);
    assert!(matches!(keyed, Some(Value::Number(a)) if (a + 45.0).abs() < 1.0), "its key: {keyed:?}");
}

#[test]
fn a_keyed_aim_turned_past_the_left_takes_the_short_way() {
    let place = Vec2::new(0.0, -300.0);
    let (mut h, pour) = with(water::POUR, place, &[]);
    let kit = h.state().kit.clone();
    let aim = Address::on(pour, SlotId::Main, "aim");
    h.state_mut().scene.set_key(&kit.registry, &aim, 0.0, n(170.0)).unwrap();
    h.state_mut().scene_changed();
    h.run();
    let at = screen(&h, place);
    let reach = MARKER_R + 40.0;
    drag(&mut h, at + way(170.0) * reach, at + way(-175.0) * reach);
    let keyed = h.state().scene.value_at_time(&kit.registry, &aim, 0.0);
    assert!(
        matches!(keyed, Some(Value::Number(a)) if (a - 185.0).abs() < 1.0),
        "15 degrees on, not 345 back: {keyed:?}"
    );
}

#[test]
fn a_taps_mouth_sets_its_width_and_each_drag_is_one_undo_step() {
    let place = Vec2::new(0.0, -300.0);
    // A Tap at Rate 0.5: its stream is half its Width (20 px, drawn wider so it can be taken).
    let (mut h, pour) = with(water::POUR, place, &[("rate", n(0.5))]);
    let (at, scale) = (screen(&h, place), view(&h).scale());
    let (mouth, across) = (at + way(90.0) * MOUTH_OFF, way(90.0).rot90());
    let before = h.state().scene.clone();
    // From the drawn end out by 30 px of the course: the stream 80 px, Width 160.
    let drawn = mouth + across * (10.0 * scale).max(6.0);
    drag(&mut h, drawn, drawn + across * (30.0 * scale));
    assert_eq!(card::<PourCard>(&h, pour).width, 160.0);
    let widened = h.state().scene.clone();
    // Then its arrow, straight after: an undo takes back only the arrow.
    let tip = at + way(90.0) * (MARKER_R + 40.0);
    drag(&mut h, tip, tip + way(90.0) * 20.0);
    assert_eq!(card::<PourCard>(&h, pour).speed, 450.0);
    assert!(h.state_mut().undo());
    assert_eq!(h.state().scene, widened, "the arrow's drag was one step");
    assert!(h.state_mut().undo());
    assert_eq!(h.state().scene, before, "and the mouth's another");
}

#[test]
fn a_fills_corners_size_its_box() {
    let place = Vec2::new(0.0, 200.0);
    let fill = Value::Choice("fill_at_the_start".into());
    let (mut h, pour) = with(water::POUR, place, &[("kind", fill), ("fill_size", Value::Vec2([300.0, 200.0]))]);
    let (at, scale) = (screen(&h, place), view(&h).scale());
    let corner = at + vec2(150.0, 100.0) * scale;
    drag(&mut h, corner, at + vec2(200.0, 150.0) * scale);
    let size = card::<PourCard>(&h, pour).fill_size;
    assert!((size - Vec2::new(400.0, 300.0)).length() < 1.0, "symmetric about its place: {size}");
    assert_eq!(h.state().scene.things[&pour].transform.position, place, "its place stays");
}

#[test]
fn a_small_fills_corners_can_still_be_taken() {
    let place = Vec2::new(0.0, 200.0);
    let fill = Value::Choice("fill_at_the_start".into());
    let (mut h, pour) = with(water::POUR, place, &[("kind", fill), ("fill_size", Value::Vec2([4.0, 4.0]))]);
    let (at, scale) = (screen(&h, place), view(&h).scale());
    // Drawn out past its marker, though the box is a few px across.
    let corner = at + vec2(1.0, 1.0) * (MARKER_R + 4.0);
    drag(&mut h, corner, corner + vec2(100.0, 100.0) * scale);
    let size = card::<PourCard>(&h, pour).fill_size;
    assert!(size.x >= 150.0 && size.y >= 150.0, "grown from 4 px: {size}");
    assert_eq!(h.state().scene.things[&pour].transform.position, place, "the press didn't take its marker");
}

#[test]
fn a_drains_ring_sets_its_radius_and_a_click_on_it_keeps_it_picked() {
    let place = Vec2::new(0.0, 300.0);
    let (mut h, drain) = with(water::DRAIN, place, &[("radius", n(80.0))]);
    let (at, scale) = (screen(&h, place), view(&h).scale());
    let r = 80.0 * scale;
    click_at(&mut h, at + vec2(r, 0.0));
    assert_eq!(h.state().selection.primary, Some(drain), "still picked");
    drag(&mut h, at + vec2(r, 0.0), at + vec2(2.0 * r, 0.0));
    assert_eq!(card::<DrainCard>(&h, drain).radius, 160.0);
}

// (One harness a test: the editor is big, and a test thread's stack holds only a couple.)
#[test]
fn a_forces_ring_sets_its_reach() {
    let place = Vec2::new(0.0, 300.0);
    let (mut h, force) = with(water::FORCE, place, &[]);
    let (at, scale) = (screen(&h, place), view(&h).scale());
    let r = 300.0 * scale;
    drag(&mut h, at + vec2(0.0, -r), at + vec2(0.0, -r / 2.0));
    assert!((card::<ForceCard>(&h, force).reach - 150.0).abs() <= 1.0);
}

#[test]
fn a_winds_arrow_sets_its_aim() {
    let place = Vec2::new(0.0, 300.0);
    let wind = Value::Choice("wind".into());
    let (mut h, force) = with(water::FORCE, place, &[("kind", wind), ("aim", n(0.0))]);
    let at = screen(&h, place);
    drag(&mut h, at + way(0.0) * WIND_TIP, at + way(90.0) * WIND_TIP);
    assert!((card::<ForceCard>(&h, force).aim - 90.0).abs() < 1.0);
}

#[test]
fn a_wind_blowing_backwards_is_aimed_by_the_tip_it_shows() {
    // Blowing backwards, it is drawn the other way round: its tip still sets where it blows from.
    let place = Vec2::new(0.0, 300.0);
    let wind = Value::Choice("wind".into());
    let (mut h, force) = with(water::FORCE, place, &[("kind", wind), ("aim", n(0.0)), ("strength", n(-1.0))]);
    let at = screen(&h, place);
    drag(&mut h, at + way(180.0) * WIND_TIP, at + way(-90.0) * WIND_TIP);
    assert!((card::<ForceCard>(&h, force).aim - 90.0).abs() < 1.0, "{}", card::<ForceCard>(&h, force).aim);
}

#[test]
fn a_pour_placed_on_the_stage_is_a_hose_that_runs_to_the_end() {
    let mut h = harness(water_studio());
    h.state_mut().water_stage.tool = Tool::Pour;
    h.run();
    let middle = screen(&h, Vec2::ZERO);
    click_at(&mut h, middle);
    let pour = super::tests::of_kind(h.state(), water::POUR)[0];
    let c: PourCard = card(&h, pour);
    let preset = bpe_kit::modules::water::PourPreset::of(c.width, c.speed, c.rate);
    assert_eq!(preset, Some(bpe_kit::modules::water::PourPreset::Hose));
    assert_eq!(f64::from(c.stops), h.state().duration(), "stops at the scene's end");
}

/// The stage alone at `width`.
fn at_width(width: f32) -> Harness<'static, Studio> {
    Harness::builder()
        .with_size(egui::vec2(width, 900.0))
        .with_step_dt(1.0 / 60.0)
        .allow_missing_glyphs()
        .with_context_setup(crate::style::apply)
        .build_ui_state(
            |ui, studio: &mut Studio| {
                let stage = |ui: &mut egui::Ui| super::stage::stage(ui, studio);
                egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, stage);
            },
            water_studio(),
        )
}

#[test]
fn the_strip_keeps_one_height_whatever_tool_is_in_hand() {
    for width in [560.0, 700.0, 900.0, 1200.0] {
        let mut h = at_width(width);
        let mut shown = Vec::new();
        for round in 0..2 {
            for tool in Tool::ALL {
                h.state_mut().water_stage.tool = tool;
                h.run();
                h.run();
                if round == 1 {
                    shown.push((tool, h.state().water_stage.strip_shown()));
                }
            }
        }
        let first = shown[0].1;
        assert!(first >= 70.0, "two rows at least: {first}");
        assert!(shown.iter().all(|(_, s)| *s == first), "at {width} px: {shown:?}");
        if width >= 900.0 {
            assert_eq!(first, 70.0, "at {width} px every tool fits two rows");
        }
    }
}

#[test]
fn the_all_rock_words_stay_inside_the_frame() {
    let h = harness(water_studio());
    let seen = view(&h).seen_rect();
    let words = h.get_by_label(ALL_ROCK).rect();
    assert!(seen.shrink(15.0).contains_rect(words), "{words:?} inside {seen:?}");
}
