//! A Water scene's final in the editor (Water mode part 8): the Draft | Final switch, Make final
//! and the Final lane, the status line's words, the Export window's buttons, slow motion on the
//! playhead and the Finals menu. And (part 10) a Water scene's clips in a video: their draft until
//! the final is made, the inspector, the Export window, Edit scene and the still frame.

use super::*;
use crate::export_window::Subject;
use crate::water_mode::final_job::{FinalJob, WaterView};
use bpe_core::{SlotId, Stroke, Strokes, ThingId, Value};
use bpe_kit::things::water::finals::Finals;
use bpe_kit::things::water::make::{MakeProgress, gb};
use bpe_kit::things::water::{LIQUID, POUR, course_of};
use std::sync::atomic::AtomicBool;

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

fn set(studio: &mut Studio, id: ThingId, slot: SlotId, key: &str, v: Value) {
    studio.scene.things.get_mut(&id).unwrap().slots.get_mut(&slot).unwrap().params.set(key, v);
}

/// A Water scene a quarter second long at Coarse final detail: a box carved in the rock with a
/// fill at its foot, its finals in a folder of the test's own.
fn small(name: &str) -> Studio {
    let mut studio = Studio::headless_water();
    let dir = std::env::temp_dir().join(format!("bpe-studio-final-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    studio.water_final.finals = Finals::at(dir);
    let before = studio.scene.clone();
    let kit = studio.kit.clone();
    let reg = &kit.registry;
    let root = &mut studio.scene.things.get_mut(&ThingId::ROOT).unwrap().params;
    root.set("duration", Value::Number(0.25));
    set(&mut studio, ThingId::ROOT, SlotId::Water, "final_detail", Value::Choice("coarse".into()));
    let course = course_of(&studio.scene).unwrap();
    let hole = Stroke { points: vec![[0.0, 0.0]], size: 200.0, strength: 1.0, square: true, ..Default::default() };
    set(&mut studio, course, SlotId::Form, "carved", Value::Strokes(Strokes { list: vec![hole] }));
    bpe_kit::add_thing(&mut studio.scene, reg, LIQUID, ThingId::ROOT).unwrap();
    let fill = bpe_kit::add_thing(&mut studio.scene, reg, POUR, ThingId::ROOT).unwrap();
    studio.scene.things.get_mut(&fill).unwrap().transform.position = glam::Vec2::new(0.0, 120.0);
    set(&mut studio, fill, SlotId::Main, "kind", Value::Choice("fill_at_the_start".into()));
    set(&mut studio, fill, SlotId::Main, "fill_size", Value::Vec2([160.0, 160.0]));
    studio.after_edit(before);
    find(&mut studio);
    studio
}

/// Finds the scene's final now.
fn find(studio: &mut Studio) {
    studio.water_final.stale = true;
    let draft = studio.water_draft.setup.clone();
    studio.water_final.find(studio.revision, &studio.scene, &studio.resolved, draft.as_deref());
}

/// Makes the scene's final on the test's graphics device.
fn make(studio: &mut Studio) {
    let (device, queue) = bpe_gfx::test_device().expect("this test makes a final on the graphics card");
    let gpu = bpe_water::WaterGpu::new(&device, &queue);
    let make = studio.water_final.found.as_ref().unwrap().make.clone();
    make.make(&gpu, &studio.water_final.finals, &MakeProgress::default(), &AtomicBool::new(false)).unwrap();
    find(studio);
}

/// The Final lane's name for screen readers and tests.
fn lane(h: &Harness<Studio>) -> String {
    let node = h.query_all_by_label_contains("Final lane").next().expect("the Final lane");
    node.accesskit_node().label().unwrap_or_default()
}

#[test]
fn the_toolbar_switches_the_view_and_export_is_on() {
    let size = egui::vec2(1700.0, 80.0);
    let mut h = harness(small("switch"), size, |ui, s| s.toolbar(ui));
    h.run();
    assert!(!disabled(&h, "Export video…"), "a Water scene exports now");
    assert_eq!(h.state().water_final.view, WaterView::Draft);
    h.get_by_label("Final").click();
    h.run();
    assert_eq!(h.state().water_final.view, WaterView::Final);
    h.get_by_label("Draft").click();
    h.run();
    assert_eq!(h.state().water_final.view, WaterView::Draft);
    assert!(!disabled(&h, "Make final"));
    assert!(has(&h, "Finals"));
    // And the stage shows the whole course or the camera's shot.
    use crate::water_mode::stage::Seen;
    assert_eq!(h.state().water_stage.seen, Seen::Course);
    h.get_by_label("Shot").click();
    h.run();
    assert_eq!(h.state().water_stage.seen, Seen::Shot);
    h.get_by_label("Whole course").click();
    h.run();
    assert_eq!(h.state().water_stage.seen, Seen::Course);
    // Fit shows the whole of a zoomed course again (part 9d).
    assert!(disabled(&h, "Fit"), "nothing to fit while the whole course shows");
    h.state_mut().water_stage.zoom = Some((4.0, glam::Vec2::ZERO));
    h.run();
    h.get_by_label("Fit").click();
    h.run();
    assert_eq!(h.state().water_stage.zoom, None);
}

#[test]
fn make_final_starts_a_make_and_the_lane_shows_it() {
    let size = egui::vec2(1200.0, 300.0);
    let mut h = harness(small("lane"), size, crate::timeline::show);
    h.run();
    assert_eq!(lane(&h), "Final lane, not made yet");
    let print = h.state().water_final.found.as_ref().unwrap().make.print();
    let (job, _ended) = FinalJob::pretend(print, 0, 6, 15);
    h.state_mut().water_final.job = Some(job);
    h.run();
    assert_eq!(lane(&h), "Final lane, being made, at 0:00.10");
    let words = h.state().water_final.words().unwrap().0;
    assert_eq!(words, "· Making the final: 40 %");
    // A make of the scene before an edit is not this scene's.
    h.state_mut().water_final.job = Some(FinalJob::pretend(print ^ 1, 0, 6, 15).0);
    h.run();
    assert_eq!(lane(&h), "Final lane, the scene as it was being made");
    let words = h.state().water_final.words().unwrap().0;
    assert_eq!(words, "· Making the final of the scene as it was: 40 %");
    // (The toolbar offers to stop it instead.)
    let mut t = harness(Studio::headless_water(), egui::vec2(1700.0, 80.0), |ui, s| s.toolbar(ui));
    t.state_mut().water_final.job = Some(FinalJob::pretend(0, 0, 1, 2).0);
    t.run();
    assert!(has(&t, "Stop making") && !has(&t, "Make final"));
}

#[test]
fn before_any_make_the_status_line_estimates_it() {
    let studio = small("estimate");
    let (words, problem) = studio.water_final.words().unwrap();
    assert!(!problem);
    assert!(words.starts_with("· Final: about ") && words.ends_with("(estimate)"), "{words}");
    let found = studio.water_final.found.as_ref().unwrap();
    assert!(found.drops_about > 100, "a fill of 160 px at 3 px: {}", found.drops_about);
}

#[test]
fn a_made_final_shows_on_the_lane_and_an_edit_puts_it_out_of_date_from_its_change() {
    let mut studio = small("made");
    make(&mut studio);
    let words = studio.water_final.words().unwrap().0;
    assert!(words.starts_with("· Final: ") && words.contains("0.25 s of 0.25 made"), "{words}");
    assert!(studio.water_final.found.as_ref().unwrap().status.complete());
    let size = egui::vec2(1200.0, 300.0);
    let mut h = harness(studio, size, crate::timeline::show);
    h.run();
    assert_eq!(lane(&h), "Final lane, made to 0:00.25");
    // A look edit changes nothing the final holds.
    let s = h.state_mut();
    let before = s.scene.clone();
    let liquid = s.scene.things.iter().find(|(_, t)| t.kind == LIQUID).map(|(id, _)| *id).unwrap();
    set(s, liquid, SlotId::Look, "colour", Value::Color(bpe_core::Color::rgb(200, 10, 10)));
    s.after_edit(before);
    find(s);
    assert!(s.water_final.found.as_ref().unwrap().status.complete(), "a colour is no physics");
    // A take right up to three frames, of the scene as it was: the rest is hatched.
    let status = &mut s.water_final.found.as_mut().unwrap().status;
    (status.own, status.good) = (false, 3);
    h.run();
    assert_eq!(lane(&h), "Final lane, made to 0:00.05, out of date from 0:00.05");
    // A tap added: the take was right up to three frames before it starts, which is before its
    // first restart point, so it is no help and the final is made again from the start.
    let s = h.state_mut();
    let before = s.scene.clone();
    let kit = s.kit.clone();
    let tap = bpe_kit::add_thing(&mut s.scene, &kit.registry, POUR, ThingId::ROOT).unwrap();
    s.scene.things.get_mut(&tap).unwrap().transform.position = glam::Vec2::new(-60.0, -150.0);
    set(s, tap, SlotId::Main, "starts", Value::Number(0.1));
    s.after_edit(before);
    find(s);
    let status = &s.water_final.found.as_ref().unwrap().status;
    assert!(status.take.is_none() && status.good == 0, "{status:?}");
}

#[test]
fn a_stopped_make_says_so_and_exports_nothing() {
    let mut studio = small("stopped");
    let (device, queue) = bpe_gfx::test_device().expect("this test makes a final on the graphics card");
    let gpu = bpe_water::WaterGpu::new(&device, &queue);
    let make = studio.water_final.found.as_ref().unwrap().make.clone();
    // (A make that ended with what it made, as a stopped one does.)
    let head = make.make(&gpu, &studio.water_final.finals, &MakeProgress::default(), &AtomicBool::new(false)).unwrap();
    let (job, ended) = FinalJob::pretend(make.print(), 0, 3, 15);
    job.stop();
    ended.send(Ok(head)).unwrap();
    studio.water_final.job = Some(job);
    studio.water_final.export_after = true;
    studio.follow_water_final(&egui::Context::default());
    assert!(studio.water_final.job.is_none());
    assert_eq!(studio.status, "Stopped making the final. What was made is kept.");
    assert!(!studio.panels.export.export_final, "a stopped make exports nothing");
}

#[test]
fn the_export_window_offers_make_final_and_export_until_the_final_is_made() {
    let draw = |ui: &mut egui::Ui, s: &mut Studio| {
        let ctx = ui.ctx().clone();
        s.follow_water_final(&ctx);
        s.panels.export.open = true;
        let (settings, kit) = (s.settings(), s.kit.clone());
        let subject = Subject::Scene { scene: &s.scene, settings: &settings };
        s.panels.export.show_subject(&ctx, &subject, None, &kit);
    };
    let mut h = harness(small("export"), egui::vec2(800.0, 900.0), draw);
    h.run();
    if !has(&h, "Make final and export") {
        // (No ffmpeg here: the buttons are there but greyed.)
        panic!("no Make final and export");
    }
    assert!(has(&h, "Export the draft") && !has(&h, "Export"));
    assert!(has(&h, "0.25 s at 60 fps · 15 frames"));
    h.get_by_label("Make final and export").click();
    h.run();
    assert!(h.state().water_final.job.is_some() && h.state().water_final.export_after, "the make for the export");
    h.state_mut().water_final.stop_make();
    h.state_mut().water_final.job = None;
    make(h.state_mut());
    h.run();
    assert!(has(&h, "Export") && !has(&h, "Make final and export"));
}

#[test]
fn slow_motion_moves_the_playhead_at_its_speed() {
    let mut studio = small("slow");
    let before = studio.scene.clone();
    set(&mut studio, ThingId::ROOT, SlotId::Water, "speed", Value::Number(0.25));
    studio.after_edit(before);
    find(&mut studio);
    assert_eq!(studio.water_speed(0.1), 0.25);
    let found = studio.water_final.found.as_ref().unwrap();
    assert!((found.video_seconds - 1.0).abs() < 1e-9, "a quarter second of water plays for a second");
    assert_eq!(found.slow, vec![(0, 15)], "every frame keeps more moments");
    studio.set_playing(true);
    // A quarter of the time that passed. (The tick reads the clock itself, so a busy machine can add to the
    // 200 ms, up to the tick's longest step of 0.25 s, but never take from it.)
    let start = Instant::now() - std::time::Duration::from_millis(200);
    studio.last_tick = Some(start);
    studio.tick();
    let most = start.elapsed().as_secs_f64().min(0.25);
    assert!(
        studio.time >= 0.05 - 1e-6 && studio.time <= most * 0.25 + 1e-6,
        "{} (at most {most} s passed)",
        studio.time
    );
}

#[test]
fn un_mix_takes_the_finals_playhead_back_over_its_stretch() {
    let mut studio = small("unmix");
    let before = studio.scene.clone();
    set(&mut studio, ThingId::ROOT, SlotId::Water, "unmix", Value::Bool(true));
    set(&mut studio, ThingId::ROOT, SlotId::Water, "unmix_from", Value::Number(0.05));
    set(&mut studio, ThingId::ROOT, SlotId::Water, "unmix_to", Value::Number(0.2));
    studio.after_edit(before);
    find(&mut studio);
    let found = studio.water_final.found.as_ref().unwrap();
    assert!((found.video_seconds - 0.55).abs() < 1e-6, "twice the stretch longer: {}", found.video_seconds);
    let tick = |studio: &mut Studio, at: f64| {
        studio.time = at;
        studio.last_tick = Some(Instant::now() - std::time::Duration::from_millis(50));
        studio.tick();
    };
    studio.set_playing(true);
    studio.water_final.view = WaterView::Final;
    // Not made yet (the stage shows the draft): forwards.
    tick(&mut studio, 0.15);
    assert!((studio.time - 0.2).abs() < 0.01, "the draft plays forwards: {}", studio.time);
    // Made, the Final shows: past To the playhead goes back.
    make(&mut studio);
    tick(&mut studio, 0.2);
    assert!((studio.time - 0.15).abs() < 0.01, "back over the stretch: {}", studio.time);
    // The draft plays forwards only.
    studio.water_final.view = WaterView::Draft;
    tick(&mut studio, 0.1);
    assert!((studio.time - 0.15).abs() < 0.01, "forwards in the draft: {}", studio.time);
}

#[test]
fn the_finals_menu_clears_this_scenes_final() {
    let mut studio = small("clear");
    make(&mut studio);
    let take = studio.water_final.finals.take_dir(studio.water_final.found.as_ref().unwrap().make.print());
    assert!(take.exists());
    let mut h = harness(studio, egui::vec2(1700.0, 300.0), |ui, s| {
        let ctx = ui.ctx().clone();
        s.toolbar(ui);
        s.follow_water_final(&ctx);
    });
    h.run();
    assert!(disabled(&h, "Make final"), "the final is made");
    h.get_by_label("Finals").click();
    h.run();
    assert!(h.query_all_by_label_contains("Clear every final (").next().is_some());
    h.get_by_label("Clear this scene's final").click();
    h.run();
    assert!(!take.exists());
    assert_eq!(h.state().status, "Cleared this scene's final.");
    assert!(h.state().water_final.found.as_ref().unwrap().status.take.is_none());
}

/// The Export window for the video Video mode holds, as the editor shows it.
fn video_export(ui: &mut egui::Ui, s: &mut Studio) {
    let ctx = ui.ctx().clone();
    s.panels.export.open = true;
    let water = s.video.finals.rows(&s.video.video);
    let finals = s.water_final.finals.dir().to_path_buf();
    let kit = s.kit.clone();
    let subject = Subject::Video { video: &s.video.video, name: "Pour".into(), water, finals };
    s.panels.export.show_subject(&ctx, &subject, None, &kit);
}

/// A Water scene's clip in a video plays its draft, marked so, until the final is made: its
/// inspector has no sound rows and says which it plays, and the Export window offers making the
/// finals or exporting with drafts, then plain Export.
#[test]
fn a_water_clip_plays_its_draft_until_the_final_is_made() {
    use crate::video_mode::VideoPick;
    // (The editor is boxed: it is about 190 KB, and a test thread's stack is 2 MB.)
    let mut studio = Box::new(small("video"));
    studio.new_video();
    let clip = studio.video.video.clips[0].id;
    let kept = studio.video.video.clips[0].scene;
    studio.video_tick(Instant::now());
    assert_eq!(studio.video.finals.covered(clip), Some(false), "the draft until the final is made");
    let rows = studio.video.finals.rows(&studio.video.video);
    assert_eq!((rows.len(), rows[0].kept, rows[0].clips, rows[0].covered), (1, kept, 1, false));
    let found = studio.video.finals.scene(kept).expect("the kept scene's final");
    assert!(!found.status.complete());
    studio.video.pick = VideoPick::Clip(clip);
    let studio = look_at(studio, egui::vec2(500.0, 900.0), crate::video_mode::inspect::show, |h| {
        assert!(has(h, "A Water scene has no sound."));
        for row in ["Level", "Pan", "Follow video tempo", "Scene song"] {
            assert!(!has(h, row), "no {row} row for a Water clip");
        }
        assert!(h.query_all_by_label_contains("It plays the scene's draft").next().is_some());
    });
    let mut studio = look_at(studio, egui::vec2(800.0, 900.0), video_export, |h| {
        assert!(has(h, "FINALS") && has(h, "Not made for its clips yet"));
        assert!(has(h, "Make finals and export") && has(h, "Export with drafts") && !has(h, "Export"));
        assert!(has(h, "Water scenes have no sound: their clips are silent in the mix."));
        // While the export makes the final first, the window says which.
        let sender = h.state_mut().panels.export.pretend_making("Pour scene", 0.5);
        h.run();
        assert!(has(h, "The video exports once its finals are made."));
        assert!(h.query_all_by_label_contains("Making the final of Pour scene: 50 %").next().is_some());
        drop(sender);
        h.run();
    });
    studio.panels.export.open = false;

    // Made: the clip plays the final, its still frame is drawn again, and the video exports from it.
    studio.video.still.pretend_asked((studio.video.revision, 0));
    make(&mut studio);
    studio.video_tick(Instant::now() + std::time::Duration::from_secs(2));
    assert_eq!(studio.video.finals.covered(clip), Some(true));
    assert_eq!(studio.video.still.asked(), None, "the still frame is drawn again");
    assert!(studio.video.finals.scene(kept).unwrap().status.complete());
    let mut studio = look_at(studio, egui::vec2(800.0, 900.0), video_export, |h| {
        assert!(has(h, "Export") && has(h, "Made") && !has(h, "Make finals and export"));
    });
    studio.video.pick = VideoPick::Clip(clip);
    look_at(studio, egui::vec2(500.0, 900.0), crate::video_mode::inspect::show, |h| {
        assert!(has(h, "It plays the scene's final."));
    });
}

/// Draws `draw` over `studio`, hands the harness to `check` and gives the editor back.
#[inline(never)]
fn look_at(
    studio: Box<Studio>,
    size: egui::Vec2,
    draw: fn(&mut egui::Ui, &mut Studio),
    check: impl FnOnce(&mut Harness<Studio>),
) -> Box<Studio> {
    let mut h = harness(*studio, size, draw);
    h.run();
    check(&mut h);
    Box::new(h.into_state())
}

/// A Water clip finds no hits (its water isn't run for them), and Edit scene opens its Water scene
/// in Build mode and Back to video brings the Balls scene back.
#[test]
fn a_water_clip_has_no_hits_and_its_scene_opens_in_build_mode() {
    let water = small("edit").scene.clone();
    let mut studio = Studio::headless();
    let kept = crate::video_mode::scenes::keep(&mut studio, water.clone()).unwrap();
    let kit = studio.kit.clone();
    studio.video.change(false, |v| _ = crate::video_mode::arrange::add_clip(v, &kit.registry, kept, 0.0));
    let clip = studio.video.video.clips[0].id;
    let session = &mut studio.video;
    session.hits.enabled = true;
    session.hits.ask(&session.video, session.revision, &kit);
    session.hits.wait(&session.video);
    assert_eq!(session.hits.clips.get(&clip), Some(&Vec::new()), "no hits");

    studio.mode = crate::grade_mode::EditorMode::Video;
    assert!(studio.edit_clip_scene(clip));
    assert!(studio.water(), "the clip's Water scene is open in Build mode");
    assert_eq!(studio.mode, crate::grade_mode::EditorMode::Build);
    studio.back_to_video();
    assert!(!studio.water(), "the Balls scene is back");
    assert_eq!(studio.mode, crate::grade_mode::EditorMode::Video);
    assert_eq!(studio.video.video.scenes[&kept].scene.sim, bpe_core::SimKind::Water);
}

/// Video mode's still frame of a video holding a Water scene comes back (from its draft).
#[test]
fn the_still_frame_of_a_water_clip_comes_back() {
    let mut studio = small("still");
    studio.new_video();
    studio.video.still.enabled = true;
    studio.video.still.finals = Some(studio.water_final.finals.dir().to_path_buf());
    let ctx = egui::Context::default();
    let started = Instant::now();
    let kit = studio.kit.clone();
    let session = &mut studio.video;
    session.seek(0.1);
    while !session.still.has_frame() && started.elapsed() < std::time::Duration::from_secs(90) {
        let mut out = ctx.run_ui(Default::default(), |_| {
            let frame = session.frame();
            session.still.ask(&session.video, session.revision, frame, &kit, &ctx);
            session.still.take(&ctx);
        });
        out.textures_delta.clear();
        assert!(session.still.problem().is_none(), "{:?}", session.still.problem());
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(session.still.has_frame(), "the still frame came back");
}

// The final made by itself (Water fixes R1).

/// The scene has rested past the quiet.
fn rested(studio: &mut Studio) {
    studio.water_final.quiet = (studio.revision, Instant::now() - std::time::Duration::from_secs(2));
}

/// A pretend make by itself of the scene's final as it is (its sender ends it).
fn pretend_by_itself(
    studio: &mut Studio,
) -> std::sync::mpsc::Sender<Result<bpe_kit::things::water::finals::TakeHead, String>> {
    studio.water_final.pretend_by_itself()
}

fn idle() -> crate::water_mode::final_job::Working {
    crate::water_mode::final_job::Working { allowed: true, busy: false, pointer: false }
}

/// The fill made bigger: an edit to the water's physics.
fn bigger_fill(studio: &mut Studio, size: f32) {
    let before = studio.scene.clone();
    let fill = studio.scene.things.iter().find(|(_, t)| t.kind == POUR).map(|(id, _)| *id).unwrap();
    set(studio, fill, SlotId::Main, "fill_size", Value::Vec2([size, size]));
    studio.after_edit(before);
}

#[test]
fn the_final_makes_itself_when_the_scene_rests() {
    let mut studio = small("itself");
    studio.water_final.by_itself = true;
    let ctx = egui::Context::default();
    studio.follow_water_final(&ctx);
    assert!(studio.water_final.job.is_none(), "not before the scene has rested");
    rested(&mut studio);
    studio.follow_water_final(&ctx);
    let job = studio.water_final.job.as_ref().expect("it makes itself");
    assert!(job.by_itself && job.progress().paced.load(std::sync::atomic::Ordering::Acquire));
    let started = Instant::now();
    while studio.water_final.job.is_some() {
        assert!(started.elapsed().as_secs() < 300, "it finishes");
        std::thread::sleep(std::time::Duration::from_millis(20));
        studio.follow_water_final(&ctx);
    }
    assert_eq!(studio.status, "The final is made.");
    let found = studio.water_final.found.as_ref().unwrap();
    assert!(found.status.complete());
    assert!(studio.water_final.finals.by_itself(found.make.print()), "marked as made by itself");
    use crate::water_mode::final_view::{FinalShown, shown_at, shows_final};
    assert_eq!(shown_at(found, 0.1), FinalShown::Made);
    assert!(shows_final(WaterView::Draft, shown_at(found, 0.1)), "the stage shows it in the Draft view");
    rested(&mut studio);
    studio.follow_water_final(&ctx);
    assert!(studio.water_final.job.is_none(), "made: nothing more to make");
}

#[test]
fn an_edit_stops_it_and_a_look_edit_does_not() {
    let mut studio = small("supersede");
    studio.water_final.by_itself = true;
    let ctx = egui::Context::default();
    let old = studio.water_final.found.as_ref().unwrap().make.print();
    // (The scene's final as it is, made by itself so far.)
    let finals = studio.water_final.finals.clone();
    std::fs::create_dir_all(finals.take_dir(old)).unwrap();
    finals.mark_by_itself(old);
    let ended = pretend_by_itself(&mut studio);
    // A colour is no physics.
    let before = studio.scene.clone();
    let liquid = studio.scene.things.iter().find(|(_, t)| t.kind == LIQUID).map(|(id, _)| *id).unwrap();
    set(&mut studio, liquid, SlotId::Look, "colour", Value::Color(bpe_core::Color::rgb(200, 10, 10)));
    studio.after_edit(before);
    studio.follow_water_final(&ctx);
    assert!(!studio.water_final.job.as_ref().unwrap().stopping(), "a look edit goes on making");
    // The fill made bigger: it stops at once, and its final is put aside.
    let unfilled = studio.scene.clone();
    bigger_fill(&mut studio, 180.0);
    studio.follow_water_final(&ctx);
    assert!(studio.water_final.job.as_ref().unwrap().stopping());
    assert_eq!(studio.water_final.superseded, vec![old]);
    let status = studio.status.clone();
    drop(ended);
    studio.follow_water_final(&ctx);
    assert!(studio.water_final.job.is_none());
    assert_eq!(studio.status, status, "a make by itself that stops says nothing");
    // Undone, the scene is back at the old final: one making it again never removes it.
    let before = studio.scene.clone();
    studio.scene = unfilled.clone();
    studio.after_edit(before);
    find(&mut studio);
    let again = pretend_by_itself(&mut studio);
    studio.follow_water_final(&ctx);
    assert!(finals.take_dir(old).exists(), "the scene's own final is kept");
    assert_eq!(studio.water_final.superseded, vec![old]);
    // Done again: once the next make by itself has begun, the old one goes.
    bigger_fill(&mut studio, 180.0);
    studio.follow_water_final(&ctx);
    drop(again);
    studio.follow_water_final(&ctx);
    find(&mut studio);
    let next = pretend_by_itself(&mut studio);
    studio.follow_water_final(&ctx);
    assert!(!finals.take_dir(old).exists(), "superseded and made by itself: removed");
    assert!(studio.water_final.superseded.is_empty());
    drop(next);
}

#[test]
fn it_holds_while_you_work() {
    let mut studio = small("hold");
    studio.water_final.by_itself = true;
    let ctx = egui::Context::default();
    let _ended = pretend_by_itself(&mut studio);
    let held =
        |s: &Studio| s.water_final.job.as_ref().unwrap().progress().hold.load(std::sync::atomic::Ordering::Acquire);
    studio.set_playing(true);
    studio.follow_water_final(&ctx);
    assert!(held(&studio), "held while playing");
    assert!(studio.water_final.words().unwrap().0.ends_with("(waiting while you work)"));
    studio.set_playing(false);
    studio.follow_water_final(&ctx);
    assert!(!held(&studio));
    assert_eq!(studio.water_final.words().unwrap().0, "· Making the final by itself: 20 %");
    let now = Instant::now();
    let print = studio.water_final.found.as_ref().unwrap().make.print();
    let working = crate::water_mode::final_job::Working { busy: true, pointer: true, ..idle() };
    studio.water_final.by_itself_frame(studio.revision, Some(print), working, now, None);
    assert!(held(&studio), "held while a pointer is held");
    // Make final's own make is never held.
    let (job, _owner) = FinalJob::pretend(print, 0, 3, 15);
    studio.water_final.job = Some(job);
    studio.water_final.by_itself_frame(studio.revision, Some(print), working, now, None);
    assert!(!held(&studio));
}

#[test]
fn it_waits_for_video_mode_exports_and_the_switch() {
    let mut studio = small("wait");
    studio.water_final.by_itself = true;
    let ctx = egui::Context::default();
    let print = studio.water_final.found.as_ref().unwrap().make.print();
    let now = Instant::now() + std::time::Duration::from_secs(5);
    let off = crate::water_mode::final_job::Working { allowed: false, ..idle() };
    studio.water_final.by_itself_frame(studio.revision, None, off, now, None);
    assert!(studio.water_final.job.is_none(), "not while it mustn't run");
    // Video mode, an export or the switch off stop one running.
    let _ended = pretend_by_itself(&mut studio);
    studio.mode = crate::grade_mode::EditorMode::Video;
    studio.follow_water_final(&ctx);
    assert!(studio.water_final.job.as_ref().unwrap().stopping(), "Video mode stops it");
    studio.mode = crate::grade_mode::EditorMode::Build;
    let _ended = pretend_by_itself(&mut studio);
    let _export = studio.panels.export.pretend_busy(0, 10);
    studio.follow_water_final(&ctx);
    assert!(studio.water_final.job.as_ref().unwrap().stopping(), "an export stops it");
    studio.panels.export = Default::default();
    let _ended = pretend_by_itself(&mut studio);
    studio.water_final.by_itself = false;
    studio.follow_water_final(&ctx);
    assert!(studio.water_final.job.as_ref().unwrap().stopping(), "the switch off stops it");
    studio.water_final.by_itself = true;
    // One that fails says so and doesn't start again for its final.
    let ended = pretend_by_itself(&mut studio);
    ended.send(Err("there isn't room on the disk".into())).unwrap();
    studio.follow_water_final(&ctx);
    assert!(studio.water_final.job.is_none());
    let (words, problem) = studio.water_final.words().unwrap();
    assert_eq!((words.as_str(), problem), ("· The final couldn't make itself: there isn't room on the disk", true));
    assert_eq!(studio.water_final.auto_off, vec![print]);
    rested(&mut studio);
    studio.follow_water_final(&ctx);
    assert!(studio.water_final.job.is_none(), "not again for that final");
    // Stop making by hand does the same, for the final as it is then.
    bigger_fill(&mut studio, 170.0);
    find(&mut studio);
    let _ended = pretend_by_itself(&mut studio);
    studio.water_final.stop_by_hand();
    let now_print = studio.water_final.found.as_ref().unwrap().make.print();
    assert_eq!(studio.water_final.auto_off, vec![print, now_print]);
}

#[test]
fn a_final_too_big_for_the_budget_waits_for_make_final() {
    let mut studio = small("budget");
    studio.water_final.by_itself = true;
    let room = studio.water_final.found.as_ref().unwrap().room();
    studio.water_final.budget = room / 2;
    let ctx = egui::Context::default();
    rested(&mut studio);
    studio.follow_water_final(&ctx);
    assert!(studio.water_final.job.is_none(), "too big to make by itself");
    let (words, problem) = studio.water_final.words().unwrap();
    let says = format!("more than the {} for finals made by themselves: press Make final to make it", gb(room / 2));
    assert!(words.starts_with("· Final: about ") && words.ends_with(&says) && !problem, "{words}");
    studio.water_final.start_make(None);
    let job = studio.water_final.job.as_ref().expect("Make final still makes it");
    assert!(!job.by_itself);
    studio.water_final.stop_make();
}

#[test]
fn the_finals_menu_has_the_switch_and_the_room() {
    let mut studio = small("menu");
    studio.water_final.by_itself = true;
    let _ended = pretend_by_itself(&mut studio);
    let mut h = harness(studio, egui::vec2(1700.0, 400.0), |ui, s| {
        let ctx = ui.ctx().clone();
        s.toolbar(ui);
        s.follow_water_final(&ctx);
    });
    h.run();
    h.get_by_label("Finals").click();
    h.run();
    assert!(has(&h, "Make the final by itself"));
    assert_eq!(h.state().water_final.budget_gb(), 20);
    let room = h.get_by_label("Room for finals made by themselves");
    assert_eq!(room.accesskit_node().value().as_deref(), Some("20 GB"), "the value, named by its words");
    h.get_by_label("Make the final by itself").click();
    h.run();
    assert!(!h.state().water_final.by_itself);
    assert!(h.state().water_final.job.as_ref().unwrap().stopping(), "unticked, it stops");
}

#[test]
fn an_export_keeps_the_final() {
    let mut studio = small("keep");
    make(&mut studio);
    let print = studio.water_final.found.as_ref().unwrap().make.print();
    let finals = studio.water_final.finals.clone();
    finals.mark_by_itself(print);
    assert!(finals.by_itself(print));
    let ctx = egui::Context::default();
    studio.follow_water_final(&ctx);
    assert!(finals.by_itself(print), "no export yet");
    let _export = studio.panels.export.pretend_busy(0, 10);
    studio.follow_water_final(&ctx);
    assert!(!finals.by_itself(print), "exported: kept for good");
}

#[test]
fn make_final_takes_over_from_a_make_by_itself() {
    let mut studio = small("take-over");
    studio.water_final.by_itself = true;
    let ended = pretend_by_itself(&mut studio);
    studio.water_final.start_make(None);
    assert!(studio.water_final.then_make && studio.water_final.job.as_ref().unwrap().stopping());
    drop(ended);
    studio.follow_water_final(&egui::Context::default());
    let job = studio.water_final.job.as_ref().expect("Make final's make starts");
    assert!(!job.by_itself && !studio.water_final.then_make);
    studio.water_final.stop_make();
}

#[test]
fn one_that_ran_to_its_end_waits_for_a_longer_scene() {
    let mut studio = small("ran");
    studio.water_final.by_itself = true;
    let ctx = egui::Context::default();
    // A make by itself that ran to its end, yet the scene's final isn't whole (the frames it made
    // are gone again here).
    let (device, queue) = bpe_gfx::test_device().expect("this test makes a final on the graphics card");
    let gpu = bpe_water::WaterGpu::new(&device, &queue);
    let make = studio.water_final.found.as_ref().unwrap().make.clone();
    let head = make.make(&gpu, &studio.water_final.finals, &MakeProgress::default(), &AtomicBool::new(false)).unwrap();
    studio.water_final.finals.clear(make.print()).unwrap();
    let ended = pretend_by_itself(&mut studio);
    ended.send(Ok(head)).unwrap();
    studio.follow_water_final(&ctx);
    assert!(studio.water_final.job.is_none());
    assert!(!studio.water_final.found.as_ref().unwrap().status.complete());
    rested(&mut studio);
    studio.follow_water_final(&ctx);
    assert!(studio.water_final.job.is_none(), "not over and over for the same scene");
    // The scene made longer: the rest makes itself.
    let before = studio.scene.clone();
    studio.scene.things.get_mut(&ThingId::ROOT).unwrap().params.set("duration", Value::Number(0.5));
    studio.after_edit(before);
    find(&mut studio);
    rested(&mut studio);
    studio.follow_water_final(&ctx);
    assert!(studio.water_final.job.as_ref().is_some_and(|job| job.by_itself), "a longer scene makes the rest");
    studio.water_final.stop_make();
}

#[test]
fn a_final_cleared_by_hand_doesnt_make_itself_again() {
    let mut studio = small("cleared");
    studio.water_final.by_itself = true;
    let ctx = egui::Context::default();
    studio.water_final.clear_this().unwrap();
    rested(&mut studio);
    studio.follow_water_final(&ctx);
    assert!(studio.water_final.job.is_none(), "cleared by hand: not again");
    // A physics edit is another final: that one makes itself.
    bigger_fill(&mut studio, 170.0);
    find(&mut studio);
    rested(&mut studio);
    studio.follow_water_final(&ctx);
    assert!(studio.water_final.job.as_ref().is_some_and(|job| job.by_itself));
    studio.water_final.stop_make();
}

#[test]
fn make_final_shows_beside_stop_making_while_it_makes_itself() {
    let mut studio = small("buttons");
    studio.water_final.by_itself = true;
    let _ended = pretend_by_itself(&mut studio);
    let mut h = harness(studio, egui::vec2(1700.0, 300.0), |ui, s| s.toolbar(ui));
    h.run();
    assert!(has(&h, "Stop making"));
    assert!(!disabled(&h, "Make final"), "Make final takes over from it");
    h.get_by_label("Make final").click();
    h.run();
    assert!(h.state().water_final.then_make && h.state().water_final.job.as_ref().unwrap().stopping());
    // Make final's own make shows Stop making alone.
    let print = h.state().water_final.found.as_ref().unwrap().make.print();
    h.state_mut().water_final.job = Some(FinalJob::pretend(print, 0, 3, 15).0);
    h.state_mut().water_final.then_make = false;
    h.run();
    assert!(has(&h, "Stop making") && !has(&h, "Make final"));
}
