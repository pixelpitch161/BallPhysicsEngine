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
        // Part 3: half mirror, coloured glass, metals, diamond; the new lights; sunlight entering; fading lights.
        ("half mirror and colours", scenes::half_mirror_and_colours(), 0.10),
        ("spot, strip, panel, rays", scenes::spot_strip_panel(), 0.10),
        ("sun rays", scenes::sun_rays(), 0.10),
        ("fading lamps", scenes::fading_lamps(), 0.10),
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

/// The Lighthouse at a size where its slowest roots hand work on (270 x 480, 2 samples).
fn lighthouse_frame() -> (LightScene, FrameDesc) {
    let scene = scenes::lighthouse(0.03, 0.0);
    let mut f = FrameDesc::new(&scene, 270, 480, 2);
    f.draw = Draw::Strips;
    (scene, f)
}

/// The largest gap between two pictures' pixels (any of X, Y, Z) as a share of the brightest, and the gap in total
/// light as a share of it.
fn picture_gap(a: &[[f64; 3]], b: &[[f64; 3]]) -> (f64, f64) {
    let top = a.iter().flatten().fold(0.0f64, |m, &v| m.max(v));
    let worst = a.iter().zip(b).flat_map(|(p, q)| (0..3).map(move |i| (p[i] - q[i]).abs())).fold(0.0, f64::max);
    let (ta, tb): (f64, f64) = (a.iter().map(|s| s[1]).sum(), b.iter().map(|s| s[1]).sum());
    (worst / top, (ta - tb).abs() / ta)
}

#[test]
fn the_picture_does_not_depend_on_the_batches() {
    let (scene, f) = lighthouse_frame();
    with_engine(|engine| {
        let stats = engine.draw(&scene, &f);
        let whole = engine.raw_sums();
        engine.set_batch_roots(Some(64));
        let small = engine.draw(&scene, &f);
        let in_small_batches = engine.raw_sums();
        engine.set_batch_roots(None);
        assert!(small.batches > stats.batches, "{} batches against {}", small.batches, stats.batches);
        assert!(whole == in_small_batches, "the batches changed the picture");
    });
}

/// Handing work on and saved strips change which thread runs a task and how a reflected strip gets back to the
/// glass, not the light: only record seeds (dither) and rounding differ.
#[test]
fn handing_work_on_and_saved_strips_keep_the_picture() {
    let (scene, f) = lighthouse_frame();
    with_engine(|engine| {
        let on = engine.draw(&scene, &f);
        let with_both = engine.sums();
        assert!(on.handed_on > 0, "no work was handed on");
        for (option, name) in [(2, "handing on"), (1, "saved strips")] {
            engine.set_options(option);
            let off = engine.draw(&scene, &f);
            let without = engine.sums();
            engine.set_options(0);
            if option == 2 {
                assert_eq!(off.handed_on, 0);
                assert!(off.most_work > on.most_work, "{} against {}", off.most_work, on.most_work);
            }
            let (worst, total) = picture_gap(&without, &with_both);
            eprintln!("{name}: worst pixel {worst:.2e} of the brightest, total {total:.2e}");
            assert!(worst < 1e-4 && total < 1e-6, "{name} changed the picture: {worst:.2e}, {total:.2e}");
        }
    });
}

#[test]
fn the_picture_copied_into_a_texture_is_the_srgb_picture() {
    with_engine(|engine| {
        let scene = scenes::prism();
        let (w, h) = (128, 96);
        engine.draw(&scene, &FrameDesc::new(&scene, w, h, 4));
        let want = engine.picture_srgb8();
        let device = engine.device().clone();
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("test picture"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        engine.picture_into(&texture);
        let bytes = u64::from(w * h * 4);
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("test read"),
            size: bytes,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        engine.queue().submit([encoder.finish()]);
        staging.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        let got = staging.slice(..).get_mapped_range().expect("mapped").to_vec();
        assert!(want.iter().any(|b| *b > 0), "the prism's light shows");
        assert!(got == want, "the texture holds the sRGB picture byte for byte");
    });
}
