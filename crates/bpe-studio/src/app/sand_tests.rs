//! The editor holding a Sand scene (Sand S2): the chooser makes one, the ball engine stays empty, and
//! what a Sand scene has not got yet (grading, videos, export, pictures, songs and fonts) is greyed or
//! refused with a sentence saying why.

use super::water_tests::{font, png, wav};
use super::*;
use crate::sand_mode::{NEW_SAND_SCENE, NO_SAND_DROPS, NO_SAND_GRADE, NO_SAND_VIDEO};
use bpe_core::{SlotId, ThingId};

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

#[test]
fn the_chooser_makes_a_sand_scene() {
    use crate::water_mode::{ChooserOutcome, NewScene};
    let ctx = egui::Context::default();
    let mut studio = Studio::headless();
    studio.ask_new_scene();
    studio.answer_chooser(ChooserOutcome::Create(NewScene::sand()), &ctx);
    if let Some(action) = studio.confirm.take() {
        studio.perform(action, &ctx);
    }
    assert!(studio.sand() && !studio.balls() && !studio.water() && !studio.army() && !studio.unsaved());
    assert_eq!(studio.scene.name, "Sand");
    assert_eq!(studio.status, NEW_SAND_SCENE);
    assert_eq!(studio.centre_shows(), Centre::Sand);
    // No ball engine, no mixer.
    assert!(studio.scene.card(ThingId::ROOT, SlotId::Mixer).is_none());
    assert!(studio.aim_job.is_none() && studio.particle_job.is_none() && studio.sound.is_none());
    assert!(studio.playback.world().bodies.is_empty());
    assert!(studio.resolved.problems.is_empty(), "{:?}", studio.resolved.problems);
    // The toolbar says which kind of scene it is.
    let mut h = harness(studio, egui::vec2(1900.0, 80.0), |ui, s| s.toolbar(ui));
    h.run();
    assert!(has(&h, "Sand scene"));
    assert!(disabled(&h, "Export video…") && disabled(&h, "Grade"));
    assert!(!disabled(&h, "Build") && !disabled(&h, "Video"));
    let mut h = harness(Studio::headless(), egui::vec2(1900.0, 80.0), |ui, s| s.toolbar(ui));
    h.run();
    assert!(!has(&h, "Sand scene"));
}

#[test]
fn sand_scenes_refuse_what_they_cant_do() {
    let mut studio = Studio::headless_sand();
    // Grade mode (the D key, or a Sand scene opened while grading).
    studio.mode = crate::grade_mode::EditorMode::Grade;
    studio.keep_out_of_grade();
    assert_eq!(studio.mode, crate::grade_mode::EditorMode::Build);
    assert_eq!(studio.status, NO_SAND_GRADE);
    // Export (Ctrl+E as well as the greyed button).
    studio.clicked = Some(ToolbarClick::Export);
    studio.take_toolbar_click(&egui::Context::default());
    assert!(!studio.panels.export.open);
    assert_eq!(studio.status, bpe_cli::NO_SAND_EXPORT);
    assert_eq!(bpe_cli::check_exportable(&studio.scene).unwrap_err().to_string(), bpe_cli::NO_SAND_EXPORT);
    // Add to a video, or a new video from it.
    let scene = studio.scene.clone();
    assert!(crate::video_mode::scenes::keep(&mut studio, scene).is_none());
    assert_eq!(studio.status, NO_SAND_VIDEO);
    studio.status.clear();
    studio.new_video();
    assert!(studio.video.video.scenes.is_empty() && studio.video.video.clips.is_empty());
    assert_eq!(studio.status, NO_SAND_VIDEO);
    studio.mode = crate::grade_mode::EditorMode::Build;
    // A picture, a song or a font dropped on it.
    let before = studio.scene.clone();
    studio.drop_picture("dot.png", png());
    assert_eq!(studio.status, NO_SAND_DROPS);
    studio.status.clear();
    studio.drop_song("song.wav", wav());
    assert_eq!(studio.status, NO_SAND_DROPS);
    studio.status.clear();
    studio.drop_font("font.ttf", font());
    assert_eq!(studio.status, NO_SAND_DROPS);
    assert!(studio.scene == before && !studio.unsaved(), "nothing is kept, and it is no edit");
    // Nothing follows sound, light or health in a Sand scene, and it makes no sound.
    assert!(!crate::follow::offered(&studio.scene));
}

#[test]
fn a_sand_scene_has_no_lights_mixer_or_rules() {
    let side = |ui: &mut egui::Ui, s: &mut Studio| {
        let before = s.scene.clone();
        s.left_panel(ui, &before);
        egui::CentralPanel::default().show(ui, |_| {});
    };
    let mut sand = Studio::headless_sand();
    sand.left = LeftPanel::Mixer;
    sand.bottom = settings::BottomView::Rules;
    assert_eq!(sand.bottom_view(), settings::BottomView::Timeline);
    let mut h = harness(sand, egui::vec2(900.0, 500.0), side);
    h.run();
    assert!(!has(&h, "Lights") && !has(&h, "Mixer") && !has(&h, "Things"));
    assert!(has(&h, "Beach sand") && has(&h, "Spout"), "the tree shows its things");
    let mut h = harness(Studio::headless_sand(), egui::vec2(900.0, 80.0), crate::transport::controls);
    h.run();
    assert!(!has(&h, "Rules") && !has(&h, "Speaker") && !has(&h, "Listening volume"), "no rules, no sound");
}

// The Sand final (Sand S2, Task 10): made by itself when the scene rests, exactly as a Water scene's.

use crate::sand_mode::draft::frame_of;
use bpe_core::Value;
use bpe_kit::modules::water::carve_shapes::box_stroke;
use bpe_kit::things::sand::finals::{SandBook, write_book};
use bpe_kit::things::sand::{SAND, SPOUT};
use bpe_kit::things::water::finals::Finals;
use bpe_kit::things::water::make::{MakeProgress, gb, this_card};
use std::sync::atomic::{AtomicBool, Ordering};

fn first(studio: &Studio, kind: &str) -> ThingId {
    studio.scene.order.iter().copied().find(|id| studio.scene.things[id].kind == kind).unwrap()
}

/// A Sand scene `seconds` long: 8 px grains poured into a box 240 x 400, its finals in a folder of
/// the test's own.
fn small(name: &str, seconds: f32) -> Studio {
    let mut studio = Studio::headless_sand();
    let dir = std::env::temp_dir().join(format!("bpe-studio-sand-final-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    studio.water_final.finals = Finals::at(dir);
    let before = studio.scene.clone();
    let kit = studio.kit.clone();
    let reg = &kit.registry;
    let (course, sand, spout) =
        (first(&studio, bpe_kit::things::water::COURSE), first(&studio, SAND), first(&studio, SPOUT));
    let scene = &mut studio.scene;
    scene.things.get_mut(&ThingId::ROOT).unwrap().params.set("duration", Value::Number(seconds.into()));
    let hole = box_stroke(glam::Vec2::new(-120.0, -200.0), glam::Vec2::new(120.0, 200.0), 0.0, false);
    let carving = scene.things.get_mut(&course).unwrap().slots.get_mut(&SlotId::Form).unwrap();
    carving.params.set("carved", Value::Strokes(bpe_core::Strokes { list: vec![hole] }));
    scene.set_at(reg, &bpe_core::Address::on(sand, SlotId::Grains, "size"), Value::Number(8.0)).unwrap();
    scene.things.get_mut(&spout).unwrap().transform.position = glam::Vec2::new(0.0, -150.0);
    scene.set_at(reg, &bpe_core::Address::on(spout, SlotId::Main, "rate"), Value::Number(12_500.0)).unwrap();
    studio.after_edit(before);
    find(&mut studio);
    studio
}

/// Finds the scene's final now.
fn find(studio: &mut Studio) {
    studio.sand_final.stale = true;
    studio.sand_final.find(studio.revision, &studio.scene, &studio.resolved, &studio.water_final.finals);
}

/// The scene has rested past the quiet.
fn rested(studio: &mut Studio) {
    studio.sand_final.quiet = (studio.revision, Instant::now() - std::time::Duration::from_secs(2));
}

/// The spout made to pour at `rate`: an edit to the sand's physics.
fn pour_at(studio: &mut Studio, rate: f64) {
    let before = studio.scene.clone();
    let spout = first(studio, SPOUT);
    let card = studio.scene.things.get_mut(&spout).unwrap().slots.get_mut(&SlotId::Main).unwrap();
    card.params.set("rate", Value::Number(rate));
    studio.after_edit(before);
}

fn print(studio: &Studio) -> u64 {
    studio.sand_final.found.as_ref().expect("the scene's final").make.print()
}

#[test]
fn the_sand_final_makes_itself_when_the_scene_rests() {
    let mut studio = small("itself", 0.25);
    studio.water_final.by_itself = true;
    let ctx = egui::Context::default();
    studio.follow_sand_final(&ctx);
    assert!(studio.sand_final.job.is_none(), "not before the scene has rested");
    rested(&mut studio);
    studio.follow_sand_final(&ctx);
    let job = studio.sand_final.job.as_ref().expect("it makes itself");
    assert!(job.by_itself && job.progress().paced.load(Ordering::Acquire));
    let started = Instant::now();
    while studio.sand_final.job.is_some() {
        assert!(started.elapsed().as_secs() < 300, "it finishes");
        std::thread::sleep(std::time::Duration::from_millis(20));
        studio.follow_sand_final(&ctx);
    }
    assert_eq!(studio.status, "The final is made.");
    let found = studio.sand_final.found.as_ref().unwrap();
    assert!(found.status.complete() && found.status.own);
    assert!(studio.water_final.finals.by_itself(found.make.print()), "marked as made by itself");
    let words = studio.sand_final.words(true).unwrap().0;
    assert!(words.starts_with("· Final: ") && words.contains(" grains, 0.25 s of 0.25 made"), "{words}");
    rested(&mut studio);
    studio.follow_sand_final(&ctx);
    assert!(studio.sand_final.job.is_none(), "made: nothing more to make");
    assert!(studio.water_final.job.is_none(), "no Water final was made");
}

#[test]
fn an_edit_stops_the_sand_final_and_a_colour_edit_does_not() {
    let mut studio = small("supersede", 0.25);
    studio.water_final.by_itself = true;
    let ctx = egui::Context::default();
    let old = print(&studio);
    let finals = studio.water_final.finals.clone();
    std::fs::create_dir_all(finals.take_dir(old)).unwrap();
    finals.mark_by_itself(old);
    let ended = studio.sand_final.pretend_by_itself();
    // The back's colour is no physics.
    let before = studio.scene.clone();
    let world = studio.scene.things.get_mut(&ThingId::ROOT).unwrap().slots.get_mut(&SlotId::SandWorld).unwrap();
    world.params.set("back", Value::Color(bpe_core::Color::rgb(200, 10, 10)));
    studio.after_edit(before);
    studio.follow_sand_final(&ctx);
    assert_eq!(print(&studio), old);
    assert!(!studio.sand_final.job.as_ref().unwrap().stopping(), "a colour edit goes on making");
    // The spout pours faster: it stops at once, and its final is put aside.
    pour_at(&mut studio, 20_000.0);
    studio.follow_sand_final(&ctx);
    assert!(studio.sand_final.job.as_ref().unwrap().stopping());
    assert_eq!(studio.sand_final.superseded, vec![old]);
    let status = studio.status.clone();
    drop(ended);
    studio.follow_sand_final(&ctx);
    assert!(studio.sand_final.job.is_none());
    assert_eq!(studio.status, status, "a make by itself that stops says nothing");
    // Once the next make by itself has begun, the old one goes.
    find(&mut studio);
    let next = studio.sand_final.pretend_by_itself();
    studio.follow_sand_final(&ctx);
    assert!(!finals.take_dir(old).exists(), "superseded and made by itself: removed");
    assert!(studio.sand_final.superseded.is_empty());
    drop(next);
}

#[test]
fn it_holds_while_you_work() {
    let mut studio = small("hold", 0.25);
    studio.water_final.by_itself = true;
    let ctx = egui::Context::default();
    let _ended = studio.sand_final.pretend_by_itself();
    let held = |s: &Studio| s.sand_final.job.as_ref().unwrap().progress().hold.load(Ordering::Acquire);
    studio.set_playing(true);
    studio.follow_sand_final(&ctx);
    assert!(held(&studio), "held while playing");
    assert!(studio.sand_final.words(true).unwrap().0.ends_with("(waiting while you work)"));
    studio.set_playing(false);
    studio.follow_sand_final(&ctx);
    assert!(!held(&studio));
    assert_eq!(studio.sand_final.words(true).unwrap().0, "· Making the final by itself: 20 %");
    let job = studio.sand_final.job.as_ref().unwrap();
    job.progress().phase.store(0, Ordering::Release);
    assert_eq!(studio.sand_final.words(true).unwrap().0, "· Making the final by itself: laying out the course");
    // Video mode stops it.
    studio.mode = crate::grade_mode::EditorMode::Video;
    studio.follow_sand_final(&ctx);
    assert!(studio.sand_final.job.as_ref().unwrap().stopping(), "Video mode stops it");
}

#[test]
fn undo_resumes_its_own_take() {
    let mut studio = small("resume", 3.0);
    let own = print(&studio);
    let dir = studio.water_final.finals.take_dir(own);
    std::fs::create_dir_all(&dir).unwrap();
    let book = SandBook { frames: 150, points: vec![120], grains: 400, ..SandBook::new(own, this_card()) };
    write_book(&dir, &book).unwrap();
    find(&mut studio);
    let status = studio.sand_final.found.as_ref().unwrap().status;
    assert_eq!((status.made, status.restart, status.own), (150, 120, true), "part-made: goes on from 120");
    let unedited = studio.scene.clone();
    pour_at(&mut studio, 20_000.0);
    find(&mut studio);
    let status = studio.sand_final.found.as_ref().unwrap().status;
    assert_eq!((status.made, status.restart, status.own), (0, 0, false), "another scene, another take");
    // Undone, the scene is back at its own take.
    let before = studio.scene.clone();
    studio.scene = unedited;
    studio.after_edit(before);
    find(&mut studio);
    let found = studio.sand_final.found.as_ref().unwrap();
    assert_eq!((found.make.print(), found.status.restart, found.status.own), (own, 120, true));
}

#[test]
fn the_switch_and_the_budget_are_the_finals_menus() {
    let mut studio = small("menu", 0.25);
    let ctx = egui::Context::default();
    // Switched off: nothing makes itself.
    studio.water_final.by_itself = false;
    rested(&mut studio);
    studio.follow_sand_final(&ctx);
    assert!(studio.sand_final.job.is_none(), "the switch is off");
    // A budget too small: it waits for Make final, and says so.
    studio.water_final.by_itself = true;
    let room = studio.sand_final.found.as_ref().unwrap().room();
    assert!(room > 0);
    studio.water_final.budget = room / 2;
    rested(&mut studio);
    studio.follow_sand_final(&ctx);
    assert!(studio.sand_final.job.is_none(), "too big to make by itself");
    let (words, problem) = studio.sand_final.words(true).unwrap();
    let says = format!("more than the {} for finals made by themselves: press Make final to make it", gb(room / 2));
    assert!(words.starts_with("· Final: about ") && words.ends_with(&says) && !problem, "{words}");
    // The Finals menu's switch is Sand's too: unticked, a make by itself stops.
    studio.water_final.set_budget_gb(20);
    let _ended = studio.sand_final.pretend_by_itself();
    let mut h = harness(studio, egui::vec2(1900.0, 400.0), |ui, s| {
        let ctx = ui.ctx().clone();
        s.toolbar(ui);
        s.follow_sand_final(&ctx);
    });
    h.run();
    h.get_by_label("Finals").click();
    h.run();
    assert!(has(&h, "Make the final by itself") && has(&h, "Clear this scene's final"));
    assert!(!has(&h, "Preview final frame"), "a Sand scene has no export to preview");
    h.get_by_label("Make the final by itself").click();
    h.run();
    assert!(!h.state().water_final.by_itself);
    assert!(h.state().sand_final.job.as_ref().unwrap().stopping(), "unticked, it stops");
}

#[test]
fn make_final_takes_over_in_a_sand_scene() {
    let mut studio = small("take-over", 0.25);
    studio.water_final.by_itself = true;
    let _ended = studio.sand_final.pretend_by_itself();
    let mut h = harness(studio, egui::vec2(1900.0, 300.0), |ui, s| s.toolbar(ui));
    h.run();
    assert!(has(&h, "Stop making"));
    assert!(!disabled(&h, "Make final"), "Make final takes over from it");
    h.get_by_label("Make final").click();
    h.run();
    let mut studio = h.into_state();
    assert!(studio.sand_final.then_make && studio.sand_final.job.as_ref().unwrap().stopping());
    drop(_ended);
    studio.follow_sand_final(&egui::Context::default());
    let job = studio.sand_final.job.as_ref().expect("Make final's make starts");
    assert!(!job.by_itself && !studio.sand_final.then_make);
    studio.sand_final.stop_make();
}

#[test]
fn the_stage_shows_the_final_where_it_is_made() {
    let mut studio = small("stage", 2.0);
    let (device, queue) = bpe_gfx::test_device().expect("this test makes a final on the graphics card");
    let gpu = bpe_sand::SandGpu::new(&device, &queue);
    let make = studio.sand_final.found.as_ref().unwrap().make.clone();
    let finals = studio.water_final.finals.clone();
    make.make(&gpu, &finals, &MakeProgress::default(), &AtomicBool::new(false)).unwrap();
    find(&mut studio);
    let moment = studio.sand_final.moment(&finals, frame_of(1.0)).expect("made at 1 s: the final shows");
    assert_eq!(moment.frame, 60);
    assert!(moment.poses.iter().any(|p| p[0].is_finite()), "its grains");
    assert!(studio.sand_final.moment(&finals, frame_of(3.0)).is_none(), "not made at 3 s: the draft shows");
    // A physics edit: the take is of the scene as it was, so the draft shows.
    pour_at(&mut studio, 20_000.0);
    find(&mut studio);
    assert!(studio.sand_final.moment(&finals, frame_of(1.0)).is_none());
}

#[test]
fn water_finals_are_untouched_by_sand() {
    let ctx = egui::Context::default();
    let mut sand = small("apart", 0.25);
    sand.follow_water_final(&ctx);
    sand.follow_sand_final(&ctx);
    assert!(sand.water_final.found.is_none() && sand.sand_final.found.is_some());
    let mut water = Studio::headless_water();
    water.follow_water_final(&ctx);
    water.follow_sand_final(&ctx);
    assert!(water.sand_final.found.is_none() && water.water_final.found.is_some());
}

/// Review Focus 5: leaving a Sand scene (for a Water, a Balls or a new scene) stops its draft and its final,
/// a make by hand too, and forgets what it was to make next.
#[test]
fn leaving_a_sand_scene_stops_its_draft_and_final() {
    use crate::water_mode::final_job::FinalJob;
    let mut studio = small("leave", 0.25);
    let ctx = egui::Context::default();
    assert!(studio.sand_run.setup.is_some(), "the draft plays the Sand scene");
    // Make final pressed (a make by hand), with Make final asked for again and a final put aside.
    let (job, ended) = FinalJob::pretend(print(&studio), 0, 3, 15);
    studio.sand_final.job = Some(job);
    studio.sand_final.then_make = true;
    studio.sand_final.superseded = vec![7];
    studio.replace_scene(bpe_kit::things::water::new_water_scene(&studio.kit.registry, ""), None);
    let job = studio.sand_final.job.as_ref().expect("still ending");
    assert!(job.stopping(), "a make by hand stops with its scene");
    assert!(!studio.sand_final.then_make && studio.sand_final.superseded.is_empty());
    assert!(studio.sand_run.setup.is_none() && studio.sand_run.job.is_none(), "the draft stops");
    drop(ended);
    studio.follow_sand_final(&ctx);
    assert!(studio.sand_final.job.is_none() && studio.sand_final.found.is_none());
    assert!(studio.sand_final.words(true).is_none(), "nothing said of the last scene's final");
    // And to a Balls scene and back to Sand: nothing of the last Sand scene's final carries on.
    studio.replace_scene(bpe_kit::new_scene(&studio.kit.registry), None);
    studio.follow_sand_final(&ctx);
    assert!(studio.sand_final.job.is_none() && studio.sand_run.setup.is_none());
}

/// Another Sand scene opened while the first makes its final by itself: that make stops, and the first
/// scene's half-made take is kept for when it is opened again (not removed as an edit's would be).
#[test]
fn opening_another_sand_scene_keeps_the_first_ones_take() {
    let mut studio = small("another", 0.25);
    studio.water_final.by_itself = true;
    let ctx = egui::Context::default();
    let first_print = print(&studio);
    let finals = studio.water_final.finals.clone();
    std::fs::create_dir_all(finals.take_dir(first_print)).unwrap();
    finals.mark_by_itself(first_print);
    let ended = studio.sand_final.pretend_by_itself();
    // Another Sand scene, the same but pouring faster.
    let mut other = studio.scene.clone();
    let spout = first(&studio, SPOUT);
    other
        .things
        .get_mut(&spout)
        .unwrap()
        .slots
        .get_mut(&SlotId::Main)
        .unwrap()
        .params
        .set("rate", Value::Number(20_000.0));
    studio.replace_scene(other, None);
    studio.follow_sand_final(&ctx);
    assert!(studio.sand_final.job.as_ref().unwrap().stopping(), "the first scene's make stops");
    assert!(studio.sand_final.superseded.is_empty(), "not put aside: it is another scene's");
    drop(ended);
    studio.follow_sand_final(&ctx);
    assert!(studio.sand_final.job.is_none());
    assert_ne!(print(&studio), first_print, "the second scene's final is found");
    // The second scene's make by itself begins: the first's take stays.
    let next = studio.sand_final.pretend_by_itself();
    studio.follow_sand_final(&ctx);
    assert!(finals.take_dir(first_print).exists(), "the first scene's take is kept");
    drop(next);
}

/// Decision 12: where the final is made the playhead plays at real time (the stage shows the final); past it,
/// it waits for the draft again.
#[test]
fn the_playhead_plays_at_real_time_where_the_final_is_made() {
    let mut studio = small("real-time", 10.0);
    let setup = studio.sand_run.setup.clone().expect("the draft's setup");
    let (device, queue) = bpe_gfx::test_device().expect("a graphics device (install mesa-vulkan-drivers)");
    let job = crate::sand_mode::draft::SandDraftJob::start(&device, &queue, setup.clone()).expect("the draft starts");
    // (Once its body plays the scene as it is, as the stage's final shows only then.)
    let started = Instant::now();
    while job.plays() != setup.print {
        assert!(started.elapsed().as_secs() < 120 && !job.failed(), "the draft's body is built");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    studio.sand_run.job = Some(job);
    // No final: 4 s is far past what the draft has reached, so the playhead waits there.
    assert_eq!(studio.sand_next(4.0, 0.5), 4.0);
    // The final made through 5 s: the playhead goes on at real time over it.
    let own = print(&studio);
    let dir = studio.water_final.finals.take_dir(own);
    std::fs::create_dir_all(&dir).unwrap();
    let book = SandBook { frames: 300, points: vec![120, 240], grains: 400, ..SandBook::new(own, this_card()) };
    write_book(&dir, &book).unwrap();
    find(&mut studio);
    assert_eq!(studio.sand_next(4.0, 0.5), 4.5);
    // Past what is made, it waits for the draft again.
    assert_eq!(studio.sand_next(6.0, 0.5), 6.0);
}
