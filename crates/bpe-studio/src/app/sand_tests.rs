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
