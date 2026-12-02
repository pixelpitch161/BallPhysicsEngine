//! The card's pictures: the same frame twice is the same to the last bit, strips and lines both match the exact
//! tracer, daylight stays white, nothing comes from nothing, the brightest point doesn't wrap round, and the hard
//! scenes finish (spec section 10, "Pictures").

mod common;

use bpe_light::{Draw, FrameDesc, Light, LightEngine, LightScene, MomentMode, reference, scenes};
use glam::Vec2;

const W: u32 = 54;
const H: u32 = 96;

fn frame(scene: &LightScene, draw: Draw, samples: u32) -> FrameDesc {
    let mut f = FrameDesc::new(scene, W, H, samples);
    f.draw = draw;
    f
}

/// One engine for the whole file: a software card takes a while to build the tracing program.
fn with_engine(f: impl FnOnce(&mut LightEngine)) {
    static ENGINE: std::sync::Mutex<Option<LightEngine>> = std::sync::Mutex::new(None);
    let mut guard = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    let t = std::time::Instant::now();
    f(guard.get_or_insert_with(common::engine));
    eprintln!("({:.1} s with the engine)", t.elapsed().as_secs_f64());
}

#[test]
fn same_frame_twice_is_the_same_to_the_last_bit() {
    with_engine(|engine| {
        for scene in [scenes::lighthouse(0.0, 0.01), scenes::frosted_smoke_wall()] {
            for draw in [Draw::Strips, Draw::Lines] {
                let f = frame(&scene, draw, 8);
                engine.draw(&scene, &f);
                let first = engine.raw_sums();
                engine.draw(&scene, &f);
                assert_eq!(first, engine.raw_sums(), "{draw:?} drew the same frame two ways");
                engine.draw(&scene, &FrameDesc { frame: 1, ..f });
                assert_ne!(first, engine.raw_sums(), "{draw:?}: another frame number chose the same paths");
            }
        }
    });
}

#[test]
fn strips_and_lines_match_the_exact_tracer() {
    let cases = [
        ("prism", scenes::prism(), 0.10),
        ("ball in water", scenes::ball_in_water(), 0.10),
        ("lamp in tank", scenes::lamp_in_tank(), 0.10),
        ("mirror room", scenes::mirror_room(20), 0.12),
        ("frosted, smoke, white", scenes::frosted_smoke_wall(), 0.12),
        ("graded arc", scenes::graded_arc(), 0.10),
        ("lighthouse moving", scenes::lighthouse(0.0, 0.01), 0.10),
        ("laser focus", scenes::laser_focus(), 0.10),
        // Seams: strips cut where one surface meets another must still draw what lies past it.
        ("touching blocks", scenes::touching_blocks(), 0.10),
        ("ball on tank wall", scenes::ball_on_tank_wall(), 0.10),
    ];
    with_engine(|engine| {
        for (name, scene, tol) in cases {
            let want = reference::render(&scene, W, H, scene.whole_table(), 400_000, 5, false);
            let want_blocks = common::blocks(&want.sums, W, H, 6);
            let want_total: f64 = want.sums.iter().map(|s| s[1]).sum();
            for draw in [Draw::Strips, Draw::Lines] {
                let got = common::card(engine, &scene, &frame(&scene, draw, 64), 4);
                let got_total: f64 = got.iter().map(|s| s[1]).sum();
                let (worst, mean) = common::block_gap(&want_blocks, &common::blocks(&got, W, H, 6));
                let total_gap = (got_total - want_total).abs() / want_total;
                eprintln!("{name} {draw:?}: blocks worst {worst:.3}, mean {mean:.3}; total {total_gap:.4}");
                assert!(total_gap < 0.02, "{name} {draw:?}: total light off by {total_gap:.4}");
                assert!(worst < tol && mean < tol, "{name} {draw:?}: worst block {worst:.3}, mean {mean:.3}");
            }
        }
    });
}

#[test]
fn daylight_stays_white() {
    let mut scene = scenes::prism();
    scene.pieces.clear();
    with_engine(|engine| {
        engine.draw(&scene, &frame(&scene, Draw::Strips, 64));
        let rgba = engine.picture_srgb8();
        let mut lit = 0;
        for px in rgba.chunks_exact(4) {
            let (lo, hi) = (px[..3].iter().min().unwrap(), px[..3].iter().max().unwrap());
            if *hi > 40 {
                lit += 1;
                assert!(hi - lo <= 3, "a daylight beam's pixel is tinted: {px:?}");
            }
        }
        assert!(lit > 20, "the beam lit {lit} pixels");
    });
}

#[test]
fn empty_and_outward_scenes_draw_black() {
    let mut empty = scenes::prism();
    empty.lights.clear();
    // From the left wall, pointing out; and from beyond the table, pointing in.
    let mut outward = scenes::prism();
    outward.lights = vec![Light::beam(Vec2::new(-0.281_25, 0.0), std::f32::consts::PI, 0.02, 1.0)];
    let mut outside = scenes::prism();
    outside.lights = vec![Light::beam(Vec2::new(-0.5, 0.0), 0.0, 0.02, 1.0)];
    let mut dark = scenes::prism();
    dark.lights[0].power = 0.0;
    with_engine(|engine| {
        for (name, scene) in
            [("no lights", empty), ("pointing out", outward), ("outside the table", outside), ("no power", dark)]
        {
            for draw in [Draw::Strips, Draw::Lines] {
                engine.draw(&scene, &frame(&scene, draw, 4));
                assert!(engine.raw_sums().iter().all(|&v| v == 0), "{name} {draw:?} drew light");
                assert!(engine.picture_srgb8().chunks_exact(4).all(|p| p[..3] == [0, 0, 0]), "{name} {draw:?}");
            }
        }
    });
}

#[test]
fn a_mirror_room_with_200_mirrors_finishes() {
    let scene = scenes::mirror_room(200);
    with_engine(|engine| {
        let stats = engine.draw(&scene, &frame(&scene, Draw::Strips, 8));
        let lit: f64 = engine.sums().iter().map(|s| s[1]).sum();
        assert!(lit > 0.0 && stats.roots > 0);
    });
}

#[test]
fn blended_and_nearest_moments_differ_only_when_pieces_move() {
    with_engine(|engine| {
        for (scene, moving) in [(scenes::lighthouse(0.0, 0.0), false), (scenes::lighthouse(0.0, 0.02), true)] {
            let f = frame(&scene, Draw::Strips, 8);
            engine.draw(&scene, &f);
            let lerp = engine.raw_sums();
            engine.draw(&scene, &FrameDesc { moment_mode: MomentMode::Nearest, ..f });
            assert_eq!(lerp != engine.raw_sums(), moving);
        }
    });
}
