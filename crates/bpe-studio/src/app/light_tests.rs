//! The editor holding a Light scene (Light mode part 2): the chooser makes one, the ball engine stays empty, what a
//! Light scene has not got yet (grading, videos, export, pictures, songs and fonts) is greyed or refused with a sentence
//! saying why, and the light follows the scene.

use super::water_tests::{font, png, wav};
use super::*;
use crate::light_mode::{NEW_LIGHT_SCENE, NO_LIGHT_DROPS, NO_LIGHT_GRADE, NO_LIGHT_VIDEO};
use bpe_core::{SlotId, ThingId, Value};
use bpe_kit::things::light_table::PIECE;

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

fn first(studio: &Studio, kind: &str) -> ThingId {
    studio.scene.order.iter().copied().find(|id| studio.scene.things[id].kind == kind).unwrap()
}

#[test]
fn the_chooser_makes_a_light_scene() {
    use crate::water_mode::{ChooserOutcome, NewScene};
    let ctx = egui::Context::default();
    let mut studio = Studio::headless();
    studio.ask_new_scene();
    studio.answer_chooser(ChooserOutcome::Create(NewScene::light()), &ctx);
    if let Some(action) = studio.confirm.take() {
        studio.perform(action, &ctx);
    }
    assert!(studio.light() && !studio.balls() && !studio.water() && !studio.sand() && !studio.unsaved());
    assert_eq!(studio.scene.name, "Light");
    assert_eq!(studio.status, NEW_LIGHT_SCENE);
    assert_eq!(studio.centre_shows(), Centre::Light);
    assert!(studio.aim_job.is_none() && studio.particle_job.is_none() && studio.sound.is_none());
    assert!(studio.playback.world().bodies.is_empty());
    assert!(studio.resolved.problems.is_empty(), "{:?}", studio.resolved.problems);
    let setup = studio.light_run.setup.as_ref().expect("the light follows the new scene");
    assert_eq!((setup.lights.len(), setup.pieces.len()), (1, 1));
    // The toolbar says which kind of scene it is, with the Preview switch beside it.
    let mut h = harness(studio, egui::vec2(1900.0, 80.0), |ui, s| s.toolbar(ui));
    h.run();
    assert!(has(&h, "Light scene") && has(&h, "Preview"));
    assert!(disabled(&h, "Export video…") && disabled(&h, "Grade"));
    assert!(!disabled(&h, "Build") && !disabled(&h, "Video"));
    h.get_by_label("Preview").click();
    h.run();
    assert!(h.state().light_stage.preview, "Preview hides the helpers");
    let mut h = harness(Studio::headless(), egui::vec2(1900.0, 80.0), |ui, s| s.toolbar(ui));
    h.run();
    assert!(!has(&h, "Light scene") && !has(&h, "Preview"));
}

#[test]
fn light_scenes_refuse_what_they_cant_do() {
    let mut studio = Studio::headless_light();
    studio.mode = crate::grade_mode::EditorMode::Grade;
    studio.keep_out_of_grade();
    assert_eq!(studio.mode, crate::grade_mode::EditorMode::Build);
    assert_eq!(studio.status, NO_LIGHT_GRADE);
    studio.clicked = Some(ToolbarClick::Export);
    studio.take_toolbar_click(&egui::Context::default());
    assert!(!studio.panels.export.open);
    assert_eq!(studio.status, bpe_cli::NO_LIGHT_EXPORT);
    assert_eq!(bpe_cli::check_exportable(&studio.scene).unwrap_err().to_string(), bpe_cli::NO_LIGHT_EXPORT);
    let scene = studio.scene.clone();
    assert!(crate::video_mode::scenes::keep(&mut studio, scene).is_none());
    assert_eq!(studio.status, NO_LIGHT_VIDEO);
    studio.status.clear();
    studio.new_video();
    assert!(studio.video.video.scenes.is_empty() && studio.video.video.clips.is_empty());
    assert_eq!(studio.status, NO_LIGHT_VIDEO);
    studio.mode = crate::grade_mode::EditorMode::Build;
    let before = studio.scene.clone();
    studio.drop_picture("dot.png", png());
    assert_eq!(studio.status, NO_LIGHT_DROPS);
    studio.status.clear();
    studio.drop_song("song.wav", wav());
    assert_eq!(studio.status, NO_LIGHT_DROPS);
    studio.status.clear();
    studio.drop_font("font.ttf", font());
    assert_eq!(studio.status, NO_LIGHT_DROPS);
    assert!(studio.scene == before && !studio.unsaved(), "nothing is kept, and it is no edit");
    assert!(!crate::follow::offered(&studio.scene));
    // No speaker, no rules lane.
    let mut h = harness(Studio::headless_light(), egui::vec2(900.0, 80.0), crate::transport::controls);
    h.run();
    assert!(!has(&h, "Speaker") && !has(&h, "Listening volume"), "no sound");
}

#[test]
fn an_edit_changes_the_setup_and_a_rename_does_not() {
    let mut studio = Studio::headless_light();
    let setup = studio.light_run.setup.clone().unwrap();
    let changed_at = studio.light_run.changed_at;
    let prism = first(&studio, PIECE);
    let before = studio.scene.clone();
    studio.scene.things.get_mut(&prism).unwrap().name = "Big prism".into();
    studio.record_frame(before);
    assert!(Arc::ptr_eq(studio.light_run.setup.as_ref().unwrap(), &setup), "a new name keeps the setup");
    assert_eq!(studio.light_run.changed_at, changed_at);
    let before = studio.scene.clone();
    let card = studio.scene.things.get_mut(&prism).unwrap().slots.get_mut(&SlotId::Material).unwrap();
    card.params.set("kind", Value::Choice("water".into()));
    studio.record_frame(before);
    let now = studio.light_run.setup.as_ref().unwrap();
    assert_ne!(now.print, setup.print);
    assert_ne!(studio.light_run.changed_at, changed_at);
}

#[test]
fn leaving_a_light_scene_stops_its_light() {
    use crate::water_mode::{ChooserOutcome, NewScene};
    let ctx = egui::Context::default();
    let mut studio = Studio::headless_light();
    studio.light_stage.preview = true;
    assert!(studio.light_run.setup.is_some());
    studio.ask_new_scene();
    studio.answer_chooser(ChooserOutcome::Create(NewScene::balls()), &ctx);
    if let Some(action) = studio.confirm.take() {
        studio.perform(action, &ctx);
    }
    assert!(!studio.light());
    assert!(studio.light_run.setup.is_none() && studio.light_run.job.is_none());
    assert!(!studio.light_stage.preview, "a new scene shows its helpers");
}
