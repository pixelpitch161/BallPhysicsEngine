//! A Sand scene's draft (Sand S2, Task 8): the thread playing it on the card follows the playhead
//! and goes back exactly, starts over for a new setup, and at true size plays the final's own sand;
//! Auto's pick and the cap at a narrow opening say so; the playhead waits for the draft.

use std::sync::Arc;
use std::time::Duration;

use bpe_core::{Address, Registry, Scene, SlotId, ThingId, Value};
use bpe_kit::modules::water::carve_shapes::box_stroke;
use bpe_kit::things::sand::{SAND, SPOUT, SandSetup, new_sand_scene};
use glam::Vec2;

use super::draft::SandDraftJob;
use crate::app::Studio;

fn first(scene: &Scene, kind: &str) -> ThingId {
    scene.order.iter().copied().find(|id| scene.things[id].kind == kind).unwrap()
}

/// Sets the Course's carving to `boxes` (open boxes, joined where they overlap).
fn carve(scene: &mut Scene, boxes: &[(Vec2, Vec2)]) {
    let course = first(scene, bpe_kit::things::water::COURSE);
    let list = boxes.iter().map(|(a, b)| box_stroke(*a, *b, 0.0, false)).collect();
    let card = scene.things.get_mut(&course).unwrap().slots.get_mut(&SlotId::Form).unwrap();
    card.params.set("carved", Value::Strokes(bpe_core::Strokes { list }));
}

/// The new Sand scene made small: 8 px grains poured into a box 240 x 400.
fn small(reg: &Registry) -> Scene {
    let mut scene = new_sand_scene(reg, "");
    carve(&mut scene, &[(Vec2::new(-120.0, -200.0), Vec2::new(120.0, 200.0))]);
    let sand = first(&scene, SAND);
    scene.set_at(reg, &Address::on(sand, SlotId::Grains, "size"), Value::Number(8.0)).unwrap();
    let spout = first(&scene, SPOUT);
    scene.things.get_mut(&spout).unwrap().transform.position = Vec2::new(0.0, -150.0);
    scene.set_at(reg, &Address::on(spout, SlotId::Main, "rate"), Value::Number(12_500.0)).unwrap();
    scene
}

fn setup(scene: &Scene, reg: &Registry, factor: u32) -> Arc<SandSetup> {
    Arc::new(SandSetup::of(scene, &bpe_core::resolve(scene, reg), factor).unwrap())
}

fn job(setup: Arc<SandSetup>) -> SandDraftJob {
    let (device, queue) = bpe_gfx::test_device().expect("a graphics device (install mesa-vulkan-drivers)");
    SandDraftJob::start(&device, &queue, setup).expect("the thread starts")
}

/// Waits until the body is at `frame` with nothing left to do.
fn wait_for(job: &SandDraftJob, frame: u32) {
    job.follow(frame);
    let started = std::time::Instant::now();
    while job.reached() != Some(frame) || job.busy() {
        assert!(!job.failed(), "the draft stopped");
        assert!(started.elapsed().as_secs() < 300, "it gets to frame {frame}: at {:?}", job.reached());
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Every grain's place and turn, as bits.
fn poses(job: &SandDraftJob) -> Vec<[u32; 3]> {
    let live = job.body(true).unwrap();
    let live = live.as_ref().expect("a body");
    live.sand
        .read()
        .iter()
        .filter(|g| g.alive)
        .map(|g| [g.at.x.to_bits(), g.at.y.to_bits(), g.angle.to_bits()])
        .collect()
}

#[test]
fn the_draft_follows_the_playhead_and_goes_back_exactly() {
    let reg = bpe_kit::registry();
    let job = job(setup(&small(&reg), &reg, 1));
    wait_for(&job, 90);
    let at_90 = poses(&job);
    assert!(at_90.len() > 20, "the sand poured: {} grains", at_90.len());
    wait_for(&job, 30);
    assert!(poses(&job).len() < at_90.len(), "back at frame 30");
    wait_for(&job, 90);
    assert_eq!(poses(&job), at_90, "the same sand at frame 90 again");
    assert!(job.report().alive > 0, "the card reports the sand");
}

#[test]
fn a_new_setup_starts_over() {
    let reg = bpe_kit::registry();
    let mut scene = small(&reg);
    let job = job(setup(&scene, &reg, 1));
    wait_for(&job, 30);
    let generation = job.body(true).unwrap().as_ref().unwrap().generation;
    let spout = first(&scene, SPOUT);
    scene.set_at(&reg, &Address::on(spout, SlotId::Main, "rate"), Value::Number(25_000.0)).unwrap();
    let new = setup(&scene, &reg, 1);
    job.restart(new.clone());
    wait_for(&job, 30);
    assert_eq!(job.plays(), new.print);
    assert_eq!(job.body(true).unwrap().as_ref().unwrap().generation, generation + 1);
}

#[test]
fn the_draft_at_factor_one_plays_the_finals_sand() {
    use bpe_kit::things::sand::finals::SandMake;
    use bpe_kit::things::water::finals::Finals;
    let reg = bpe_kit::registry();
    let scene = small(&reg);
    let job = job(setup(&scene, &reg, 1));
    wait_for(&job, 60);
    let live = job.body(true).unwrap();
    let draft = live.as_ref().unwrap().sand.read();
    let make = SandMake::of(&scene, &bpe_core::resolve(&scene, &reg), 1.0).unwrap();
    assert_eq!(make.setup.print, job.plays(), "the same setup");
    let finals = Finals::at(std::env::temp_dir().join(format!("bpe-sand-draft-{}", std::process::id())));
    let gpu = live.as_ref().unwrap().sand.gpu().clone();
    drop(live);
    let progress = bpe_kit::things::water::make::MakeProgress::default();
    make.make(&gpu, &finals, &progress, &std::sync::atomic::AtomicBool::new(false)).unwrap();
    let mut take = bpe_sand::take::TakeReader::open(&finals.take_dir(make.print())).unwrap();
    let per = take.head().per_px;
    let moment = take.moment(60).unwrap();
    assert_eq!(moment.poses.len(), draft.len(), "as many grains born");
    for (g, p) in draft.iter().zip(&moment.poses) {
        if !g.alive {
            assert!(p[0].is_nan());
            continue;
        }
        let q = bpe_sand::take::quantize(g.at, g.angle, per);
        let turn = f32::from(q[2] as u16 as i16) * (std::f32::consts::TAU / 65_536.0);
        assert_eq!([q[0] as f32 / per, q[1] as f32 / per, turn], *p, "a grain's pose, to the bit");
    }
    std::fs::remove_dir_all(finals.dir()).ok();
}

/// A Sand scene in the editor with the default 3 px beach sand.
fn studio() -> Studio {
    Studio::headless_sand()
}

#[test]
fn auto_picks_before_a_play_and_says_so() {
    let mut studio = studio();
    let words = studio.sand_draft_words().expect("a Sand scene's draft words");
    assert_eq!(words, "draft, grains 3 times bigger, Auto");
    assert_eq!(studio.sand_run.setup.as_ref().unwrap().factor, 3);
    // A fixed choice: no Auto, and true size says it is the final's own sand.
    let before = studio.scene.clone();
    let draft = Address::on(ThingId::ROOT, SlotId::SandWorld, "draft");
    let kit = studio.kit.clone();
    studio.scene.set_at(&kit.registry, &draft, Value::Choice("true_size".into())).unwrap();
    studio.after_edit(before);
    assert_eq!(studio.sand_draft_words().unwrap(), "draft at true size: the final's own sand");
    assert_eq!(studio.sand_run.setup.as_ref().unwrap().factor, 1);
}

#[test]
fn a_capped_draft_says_it_plays_slower() {
    let mut studio = studio();
    let before = studio.scene.clone();
    let kit = studio.kit.clone();
    let reg = &kit.registry;
    let v = Vec2::new;
    carve(
        &mut studio.scene,
        &[
            (v(-200.0, -600.0), v(200.0, -100.0)),
            (v(-20.0, -110.0), v(20.0, -30.0)),
            (v(-200.0, -40.0), v(200.0, 460.0)),
        ],
    );
    let sand = first(&studio.scene, SAND);
    studio.scene.set_at(reg, &Address::on(sand, SlotId::Grains, "size"), Value::Number(2.0)).unwrap();
    let spout = first(&studio.scene, SPOUT);
    studio.scene.things.get_mut(&spout).unwrap().transform.position = v(0.0, -400.0);
    studio.after_edit(before);
    // (Auto wants 4 for 2 px grains; six grains 4 times bigger don't fit through a 40 px opening.)
    let factor = studio.sand_run.setup.as_ref().unwrap().factor;
    assert!((1..4).contains(&factor), "capped: {factor}");
    let words = studio.sand_draft_words().unwrap();
    let start = format!("draft, grains {factor} times bigger, not 4: an opening is only ");
    assert!(words.starts_with(&start) && words.ends_with(" px wide, so the draft plays slower"), "{words}");
}

#[test]
fn the_playhead_waits_for_the_draft() {
    assert_eq!(super::draft::frame_of(super::draft::next_time(0.0, 1.0, 10, 10.0)), 16);
    assert_eq!(super::draft::next_time(0.0, 0.01, 10, 10.0), 0.01, "well inside the lead");
    assert_eq!(super::draft::next_time(9.99, 1.0, 10_000, 10.0), 10.0, "never past the end");
    assert_eq!(super::draft::next_time(1.0, 0.5, 0, 10.0), 1.0, "never back");
}

#[test]
fn a_slow_play_makes_the_grains_bigger_when_it_stops() {
    use crate::water_mode::pace::DraftPace;
    let mut studio = studio();
    assert_eq!(studio.sand_run.setup.as_ref().unwrap().factor, 3);
    studio.set_playing(true);
    studio.sand_run.pretend_pace = Some(DraftPace::timed_at(3.0, 1, 30.0, 40_000, 8.0));
    studio.set_playing(false);
    assert_eq!(studio.sand_run.setup.as_ref().unwrap().factor, 4);
    assert_eq!(studio.sand_draft_words().unwrap(), "draft, grains 4 times bigger, Auto");
}

#[test]
fn the_readout_says_the_grains_and_how_fast_the_draft_plays() {
    use crate::water_mode::pace::DraftPace;
    let report = bpe_sand::Report { alive: 41_200, awake: 9_800, ..Default::default() };
    let words = "draft, grains 3 times bigger, Auto";
    assert_eq!(
        super::readout(report, words, None),
        "· Sand: 41,200 grains, 9,800 awake (draft, grains 3 times bigger, Auto)"
    );
    let slow = DraftPace::timed_at(3.0, 1, 1000.0 / 36.0, 41_200, 8.0);
    assert_eq!(
        super::readout(report, words, Some(slow)),
        "· Sand: 41,200 grains, 9,800 awake (draft, grains 3 times bigger, Auto) · the draft plays at 0.6 times real time"
    );
    let quick = DraftPace::timed_at(3.0, 1, 5.0, 41_200, 8.0);
    assert!(!super::readout(report, words, Some(quick)).contains("real time"), "keeping up: nothing said");
}
