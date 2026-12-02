//! The editor holding an Army scene (Army mode part B): the ball engine stays empty, what an Army
//! scene has not got yet is greyed or refused with a sentence saying why, and its battle follows
//! the scene and the playhead.

use super::water_tests::{font, png, wav};
use super::*;
use crate::army_mode::{NO_ARMY_DROPS, NO_ARMY_GRADE, NO_ARMY_VIDEO, status, step_at};
use bpe_army::{Kind, Side};
use bpe_core::{SlotId, ThingId, Value};
use bpe_kit::things::army::{SQUAD, add_squad};

use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};

fn harness<'a>(
    studio: Studio,
    size: egui::Vec2,
    draw: impl FnMut(&mut egui::Ui, &mut Studio) + 'a,
) -> Harness<'a, Studio> {
    Harness::builder()
        .with_size(size)
        .allow_missing_glyphs()
        .with_context_setup(style::apply)
        .build_ui_state(draw, studio)
}

fn has(h: &Harness<Studio>, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

fn disabled(h: &Harness<Studio>, label: &str) -> bool {
    h.query_all_by_label(label).next().unwrap_or_else(|| panic!("no {label}")).accesskit_node().is_disabled()
}

/// An Army scene with Blue 9 x 3 spearmen near the bottom and Red 6 x 3 riders near the top.
pub(crate) fn army_with_squads() -> (Studio, ThingId, ThingId) {
    let mut studio = Studio::headless_army();
    let kit = studio.kit.clone();
    let before = studio.scene.clone();
    let reg = &kit.registry;
    let blue =
        add_squad(&mut studio.scene, reg, Side::Blue, Kind::Spearmen, 9, 3, glam::Vec2::new(0.0, 600.0)).unwrap();
    let red = add_squad(&mut studio.scene, reg, Side::Red, Kind::Riders, 6, 3, glam::Vec2::new(0.0, -600.0)).unwrap();
    studio.after_edit(before);
    // (Each edit a test makes after this is an undo step of its own.)
    studio.history.end_merging();
    (studio, blue, red)
}

/// Waits until the battle thread has shown step `step`.
fn wait_for_step(studio: &mut Studio, step: u32) {
    let started = Instant::now();
    loop {
        if studio.army_run.battle_at(step).is_some_and(|b| b.step_no() == step) {
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(60), "the battle gets to step {step}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn words(studio: &mut Studio) -> String {
    let shown = if studio.army_setup() {
        studio.army_run.start.clone()
    } else {
        studio.army_run.battle_at(step_at(studio.time))
    };
    status::status(studio, shown.as_deref()).words
}

#[test]
fn an_army_scene_starts_no_ball_jobs_and_keeps_no_mixer() {
    let studio = Studio::headless_army();
    assert!(studio.army() && !studio.balls() && !studio.water());
    assert!(studio.scene.card(ThingId::ROOT, SlotId::Mixer).is_none());
    assert!(studio.aim_job.is_none() && studio.particle_job.is_none());
    assert!(studio.follow.is_none() && studio.light_probe.is_none());
    assert!(studio.playback.world().bodies.is_empty());
    assert!(studio.resolved.problems.is_empty(), "{:?}", studio.resolved.problems);
    // Its setup is held, with no squads yet, and no battle is worked out until it is played.
    assert!(studio.army_run.setup.as_ref().is_some_and(|s| s.squads.is_empty()));
    assert!(studio.army_run.job.is_none() && studio.army_setup());
    assert_eq!(studio.centre_shows(), Centre::Army);
}

#[test]
fn an_army_scenes_toolbar_says_so_and_greys_export_and_grade() {
    let size = egui::vec2(1900.0, 80.0);
    let mut h = harness(Studio::headless_army(), size, |ui, s| s.toolbar(ui));
    h.run();
    assert!(has(&h, "Army scene") && has(&h, "Show what squads are doing"));
    assert!(disabled(&h, "Export video…") && disabled(&h, "Grade"));
    assert!(!disabled(&h, "Build") && !disabled(&h, "Video"));
    assert!(!has(&h, "Snap"), "the stage has no grid");
    h.query_all_by_label("Show what squads are doing").next().unwrap().click();
    h.run();
    assert!(h.state().army_stage.show_doing);
    // In Video mode the video can still be exported.
    h.state_mut().mode = crate::grade_mode::EditorMode::Video;
    h.run();
    assert!(!disabled(&h, "Export video…"));
    let mut h = harness(Studio::headless(), size, |ui, s| s.toolbar(ui));
    h.run();
    assert!(!has(&h, "Army scene") && !has(&h, "Show what squads are doing"));
    assert!(!disabled(&h, "Export video…") && !disabled(&h, "Grade"));
}

#[test]
fn grade_mode_and_export_are_left_with_a_sentence() {
    let mut studio = Studio::headless_army();
    studio.mode = crate::grade_mode::EditorMode::Grade;
    studio.keep_out_of_grade();
    assert_eq!(studio.mode, crate::grade_mode::EditorMode::Build);
    assert_eq!(studio.status, NO_ARMY_GRADE);
    // Ctrl+E as well as the greyed button.
    studio.clicked = Some(ToolbarClick::Export);
    studio.take_toolbar_click(&egui::Context::default());
    assert!(!studio.panels.export.open);
    assert_eq!(studio.status, bpe_cli::NO_ARMY_EXPORT);
    // A Balls scene stays in Grade mode.
    let mut balls = Studio::headless();
    balls.mode = crate::grade_mode::EditorMode::Grade;
    balls.keep_out_of_grade();
    assert_eq!(balls.mode, crate::grade_mode::EditorMode::Grade);
}

#[test]
fn an_army_scene_has_no_lights_tab_no_mixer_tab_and_no_rules_view() {
    let side = |ui: &mut egui::Ui, s: &mut Studio| {
        let before = s.scene.clone();
        s.left_panel(ui, &before);
        egui::CentralPanel::default().show(ui, |_| {});
    };
    let (mut army, ..) = army_with_squads();
    army.left = LeftPanel::Mixer;
    army.bottom = settings::BottomView::Rules;
    assert_eq!(army.bottom_view(), settings::BottomView::Timeline);
    let mut h = harness(army, egui::vec2(900.0, 500.0), side);
    h.run();
    assert!(!has(&h, "Lights") && !has(&h, "Mixer") && !has(&h, "Things"));
    assert!(has(&h, "Blue spearmen") && has(&h, "Red riders"), "the tree shows its squads");
    assert_eq!(h.state().left, LeftPanel::Mixer, "the Balls scenes' tab is kept for them");
    let mut h = harness(Studio::headless_army(), egui::vec2(900.0, 80.0), crate::transport::controls);
    h.run();
    assert!(!has(&h, "Rules") && !has(&h, "Timeline"));
}

#[test]
fn an_army_scene_stays_out_of_videos() {
    let mut studio = Studio::headless_army();
    let scene = studio.scene.clone();
    assert!(crate::video_mode::scenes::keep(&mut studio, scene).is_none());
    assert_eq!(studio.status, NO_ARMY_VIDEO);
    assert!(studio.video.video.scenes.is_empty());
    studio.status.clear();
    studio.new_video();
    assert!(studio.video.video.scenes.is_empty() && studio.video.video.clips.is_empty());
    assert_eq!(studio.status, NO_ARMY_VIDEO);
}

#[test]
fn a_picture_song_or_font_dropped_on_an_army_scene_is_let_go_with_a_sentence() {
    let mut studio = Studio::headless_army();
    let before = studio.scene.clone();
    studio.drop_picture("dot.png", png());
    assert_eq!(studio.status, NO_ARMY_DROPS);
    studio.status.clear();
    studio.drop_song("song.wav", wav());
    assert_eq!(studio.status, NO_ARMY_DROPS);
    studio.status.clear();
    studio.drop_font("font.ttf", font());
    assert_eq!(studio.status, NO_ARMY_DROPS);
    assert!(studio.scene == before, "nothing is kept in the scene");
    assert!(!studio.separate_edit && !studio.unsaved(), "and it is no edit");
}

#[test]
fn pasting_ball_things_into_an_army_scene_says_why_not() {
    let mut balls = Studio::headless();
    let ball = balls.scene.order.iter().copied().find(|id| balls.scene.things[id].kind == "balls").unwrap();
    assert!(balls.copy_things(&[ball]));
    let (mut army, blue, _) = army_with_squads();
    army.clipboard = balls.clipboard.clone();
    let before = army.scene.clone();
    assert!(!army.paste_things(None));
    assert_eq!(army.status, "Nothing to paste: those things don't go in an Army scene.");
    assert_eq!(army.scene, before);
    // A squad pastes as usual.
    assert!(army.copy_things(&[blue]));
    assert!(army.paste_things(None));
    assert_eq!(army.scene.things.values().filter(|t| t.kind == SQUAD).count(), 3);
}

#[test]
fn the_chooser_starts_an_army_scene() {
    use crate::water_mode::{ChooserOutcome, NewScene};
    let ctx = egui::Context::default();
    let mut studio = Studio::headless();
    studio.ask_new_scene();
    studio.answer_chooser(ChooserOutcome::Create(NewScene::army()), &ctx);
    if let Some(action) = studio.confirm.take() {
        studio.perform(action, &ctx);
    }
    assert!(studio.army() && !studio.unsaved());
    assert_eq!(studio.scene.name, "Battle");
    assert!(studio.status.starts_with("Started a new Army scene."), "{}", studio.status);
    let things: Vec<&str> = studio.scene.things.values().map(|t| t.kind.as_str()).collect();
    assert_eq!(things, ["scene", "camera"], "no squads: they are placed");
}

#[test]
fn a_squad_added_from_the_tree_is_named_and_placed() {
    let mut studio = Studio::headless_army();
    studio.view_centre = glam::Vec2::new(300.0, 300.0);
    let kit = studio.kit.clone();
    let id = bpe_kit::add_thing(&mut studio.scene, &kit.registry, SQUAD, ThingId::ROOT).unwrap();
    studio.place_added(id);
    let thing = &studio.scene.things[&id];
    assert_eq!(thing.name, "Blue spearmen");
    // In the field's middle, which a 1 x 1 squad fits as it is.
    assert_eq!(thing.transform.position, glam::Vec2::ZERO);
}

#[test]
fn play_runs_the_battle_and_back_to_setup_returns() {
    let (mut studio, ..) = army_with_squads();
    assert_eq!(words(&mut studio), "Setup. Blue 27, Red 18.");
    studio.set_playing(true);
    assert!(!studio.army_setup());
    studio.time = 2.0;
    wait_for_step(&mut studio, 120);
    let playing = words(&mut studio);
    assert!(playing.starts_with("Fighting. Blue ") && playing.ends_with(" 2 s."), "{playing}");
    studio.set_playing(false);
    assert!(words(&mut studio).starts_with("Paused. "));
    // Back to setup: the start, and no battle is worked out there.
    studio.seek(0.0);
    assert!(studio.army_setup());
    assert!(words(&mut studio).starts_with("Setup. "));
}

#[test]
fn an_edit_during_a_battle_goes_back_to_setup() {
    let (mut studio, blue, red) = army_with_squads();
    studio.time = 3.0;
    wait_for_step(&mut studio, 180);
    let generation = studio.army_run.generation;
    // Renaming a squad changes nothing the battle reads: it stays where it is.
    let before = studio.scene.clone();
    studio.scene.things.get_mut(&blue).unwrap().name = "Front line".into();
    studio.after_edit(before);
    assert_eq!((studio.time, studio.army_run.generation), (3.0, generation));
    assert!(studio.army_run.job.is_some());
    // A wider Red squad is a new setup: back to the start, which shows it.
    studio.history.end_merging();
    let before = studio.scene.clone();
    studio.scene.card_mut(red, SlotId::Squad).unwrap().params.set("wide", Value::Int(4));
    studio.after_edit(before);
    assert!(studio.army_setup() && studio.time == 0.0);
    assert!(studio.army_run.generation > generation && studio.army_run.job.is_none());
    let start = studio.army_run.start.clone().unwrap();
    assert_eq!((start.count(Side::Blue), start.count(Side::Red)), (27, 12));
    // And undo is another setup: back again.
    studio.time = 1.0;
    assert!(studio.undo());
    assert!(studio.army_setup());
    assert_eq!(studio.army_run.start.as_ref().unwrap().count(Side::Red), 18);
}

#[test]
fn army_next_waits_for_a_slow_battle() {
    use crate::army_mode::{LEAD, next_time};
    let (mut studio, ..) = army_with_squads();
    studio.set_playing(true);
    // No battle shown yet past the start: the playhead goes no further than the lead.
    let next = studio.army_next(0.0, 0.5);
    assert_eq!(next, f64::from(LEAD) / 60.0);
    // Free while the battle keeps up; at most the lead past it; never back; never past the end.
    assert_eq!(next_time(1.0, 0.25, 200, 60.0), 1.25);
    assert_eq!(next_time(1.0, 0.25, 60, 60.0), f64::from(60 + LEAD) / 60.0);
    assert_eq!(next_time(2.0, 0.25, 60, 60.0), 2.0);
    assert_eq!(next_time(59.99, 0.02, 9_999, 60.0), 60.0);
    // Outside an Army scene it doesn't wait.
    let mut balls = Studio::headless();
    assert_eq!(balls.army_next(1.0, 0.5), 1.5);
}

#[test]
fn the_end_of_the_video_never_sends_the_battle_back_to_its_start() {
    let (mut studio, ..) = army_with_squads();
    let before = studio.scene.clone();
    studio.scene.things.get_mut(&ThingId::ROOT).unwrap().params.set("duration", Value::Number(1.0));
    studio.after_edit(before);
    studio.set_playing(true);
    studio.time = 59.0 / 60.0;
    wait_for_step(&mut studio, 59);
    // A frame that would go past the end lands on it, and the battle is asked for that step.
    let next = studio.army_next(studio.time, 0.03);
    assert_eq!(next, 1.0);
    assert_eq!(studio.army_run.job.as_ref().unwrap().target(), 60);
    studio.time = next;
    wait_for_step(&mut studio, 60);
    assert_eq!(studio.army_run.job.as_ref().unwrap().restarts(), 0, "the battle went on, never back");
}

#[test]
fn the_video_ending_says_the_fight_was_not_over() {
    let (mut studio, ..) = army_with_squads();
    let before = studio.scene.clone();
    studio.scene.things.get_mut(&ThingId::ROOT).unwrap().params.set("duration", Value::Number(1.0));
    studio.after_edit(before);
    studio.time = 1.0;
    wait_for_step(&mut studio, 60);
    assert_eq!(words(&mut studio), status::ENDED_EARLY);
}

#[test]
fn a_side_with_no_squad_asks_for_both() {
    let mut studio = Studio::headless_army();
    assert_eq!(words(&mut studio), status::NEEDS_BOTH);
    let kit = studio.kit.clone();
    let before = studio.scene.clone();
    add_squad(&mut studio.scene, &kit.registry, Side::Blue, Kind::Archers, 3, 1, glam::Vec2::ZERO).unwrap();
    studio.after_edit(before);
    assert_eq!(words(&mut studio), status::NEEDS_BOTH);
    let shown = studio.army_run.start.clone();
    assert_eq!(status::status(&studio, shown.as_deref()).hint, status::HOW_TO_PLACE);
}

#[test]
fn opening_another_scene_stops_the_battle() {
    let (mut studio, ..) = army_with_squads();
    studio.time = 2.0;
    wait_for_step(&mut studio, 120);
    assert!(studio.army_run.job.is_some());
    let balls = bpe_kit::new_scene(&studio.kit.registry);
    studio.replace_scene(balls, None);
    assert!(studio.army_run.job.is_none() && studio.army_run.setup.is_none());
    assert!(!studio.playback.world().bodies.is_empty(), "the balls play again");
    assert_eq!(studio.centre_shows(), Centre::Preview);
}

#[test]
fn changing_kind_moves_an_untouched_dial() {
    use bpe_core::SettingValue;
    use bpe_kit::modules::army::ArmyKind;
    let (mut studio, blue, red) = army_with_squads();
    let dial = |studio: &Studio, id| bpe_kit::things::army::squad_card(&studio.scene, id).keeps_ranks;
    assert_eq!((dial(&studio, blue), dial(&studio, red)), (90.0, 60.0));
    // Spearmen at their own 90 % made archers: the dial goes to archers' 45 %, in the same undo step.
    let undo_before = studio.history.undo.len();
    let before = studio.scene.clone();
    studio.scene.card_mut(blue, SlotId::Squad).unwrap().params.set("kind", ArmyKind::Archers.to_value());
    studio.record_frame(before);
    assert_eq!(dial(&studio, blue), 45.0);
    assert_eq!(studio.history.undo.len(), undo_before + 1, "one undo step");
    assert_eq!(studio.army_run.setup.as_ref().unwrap().squads[0].order, 0.45, "the battle plays it");
    assert!(studio.undo());
    let card = bpe_kit::things::army::squad_card(&studio.scene, blue);
    assert_eq!((card.kind, card.keeps_ranks), (ArmyKind::Spearmen, 90.0), "one undo brings both back");
    // Riders set to 70 % by hand keep it when they become spearmen.
    studio.history.end_merging();
    let before = studio.scene.clone();
    studio.scene.card_mut(red, SlotId::Squad).unwrap().params.set("keeps_ranks", Value::Number(70.0));
    studio.record_frame(before);
    studio.history.end_merging();
    let before = studio.scene.clone();
    studio.scene.card_mut(red, SlotId::Squad).unwrap().params.set("kind", ArmyKind::Spearmen.to_value());
    studio.record_frame(before);
    assert_eq!(dial(&studio, red), 70.0, "a dial set by hand stays");
}

#[test]
fn a_squad_made_wider_next_to_the_edge_is_moved_in_with_the_same_edit() {
    let (mut studio, blue, _) = army_with_squads();
    let undo_before = studio.history.undo.len();
    let before = studio.scene.clone();
    studio.scene.things.get_mut(&blue).unwrap().transform.position = glam::Vec2::new(500.0, 600.0);
    studio.scene.card_mut(blue, SlotId::Squad).unwrap().params.set("wide", Value::Int(100));
    studio.record_frame(before);
    let at = bpe_kit::things::army::Field::ONE.to_field(studio.scene.things[&blue].transform.position);
    assert!((at.x - 135.0).abs() < 1e-3, "too wide for the field: in its middle across, {at}");
    let setup = studio.army_run.setup.as_ref().unwrap();
    assert!((setup.squads[0].x - at.x).abs() < 1e-3, "kept where the battle shows it");
    assert_eq!(studio.history.undo.len(), undo_before + 1, "one undo step");
}
