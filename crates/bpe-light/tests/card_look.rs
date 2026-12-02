//! Part 1's harness on the owner's card (spec section 10, "What part 1 ends with"): full-size pictures, lines against
//! strips at the same time spent, grain and time for every quality, and a short film.
//!
//! `LIGHT_OUT=<folder> cargo test --release -p bpe-light --test card_look -- --ignored --nocapture --test-threads=1`
//! `LIGHT_PARTS=measure,pictures,film` picks parts; `LIGHT_FFMPEG=<ffmpeg>` makes the film an mp4 (else its frames
//! are written as PNGs, every tenth one).

mod common;

use bpe_light::measure::{self, Grain};
use bpe_light::{Draw, FrameDesc, LightEngine, LightScene, Quality, View, scenes};
use glam::Vec2;
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

const FULL: (u32, u32) = (1080, 1920);
const STAGE: (u32, u32) = (540, 960);

fn out() -> PathBuf {
    PathBuf::from(std::env::var("LIGHT_OUT").expect("LIGHT_OUT names the folder for the pictures"))
}

fn part(name: &str) -> bool {
    std::env::var("LIGHT_PARTS").map_or(true, |p| p.split(',').any(|n| n == name))
}

/// The harness scenes: the Lighthouse still and turning (a sixtieth-of-a-second shutter at a quarter turn a second),
/// the hard cases (frosted glass, smoke, a white wall), clear glass in water, the mirror room, the brightest point,
/// the graded medium and the dimmest glow.
fn harness_scenes() -> Vec<(&'static str, LightScene)> {
    vec![
        ("lighthouse", scenes::lighthouse(0.03, 0.0)),
        ("lighthouse_moving", scenes::lighthouse(0.03, 0.25 / 60.0)),
        ("frosted_smoke_wall", scenes::frosted_smoke_wall()),
        ("rgb_lasers", scenes::rgb_lasers()),
        ("ball_in_water", scenes::ball_in_water()),
        ("lamp_in_tank", scenes::lamp_in_tank()),
        ("mirror_room", scenes::mirror_room(20)),
        ("laser_focus", scenes::laser_focus()),
        ("graded_arc", scenes::graded_arc()),
        ("dim_glow", scenes::dim_glow()),
    ]
}

fn frame(scene: &LightScene, size: (u32, u32), draw: Draw, samples: u32, n: u64) -> FrameDesc {
    let mut f = FrameDesc::new(scene, size.0, size.1, samples);
    f.draw = draw;
    f.frame = n;
    f
}

/// Draws a frame and reads it back; the milliseconds the card took (drawing and the picture, not the reading).
fn timed(engine: &mut LightEngine, scene: &LightScene, f: &FrameDesc) -> (f64, Vec<u8>) {
    let t = Instant::now();
    engine.draw(scene, f);
    let _ = engine.picture_texture();
    engine.device().poll(wgpu::PollType::wait_indefinitely()).ok();
    let ms = t.elapsed().as_secs_f64() * 1e3;
    (ms, engine.picture_srgb8())
}

struct Measured {
    scene: &'static str,
    draw: Draw,
    samples: u32,
    ms: f64,
    grain: Grain,
}

/// Every scene, both ways of drawing, samples doubling from 2 until the frame is clean or takes over 20 seconds.
fn measure_all(engine: &mut LightEngine, size: (u32, u32), log: &mut String) -> Vec<Measured> {
    let mut rows = Vec::new();
    for (name, scene) in harness_scenes() {
        // The card builds its programs and fills its caches on the first frame.
        timed(engine, &scene, &frame(&scene, size, Draw::Strips, 1, 0));
        for draw in [Draw::Strips, Draw::Lines] {
            let mut samples = 2;
            loop {
                let (ms_a, a) = timed(engine, &scene, &frame(&scene, size, draw, samples, 0));
                let (ms_b, b) = timed(engine, &scene, &frame(&scene, size, draw, samples, 1));
                let ms = ms_a.min(ms_b);
                let grain = measure::grain(&a, &b);
                let line = format!(
                    "{name}\t{draw:?}\t{}x{}\t{samples}\t{ms:.1} ms\tgrain rms {:.2} p99.9 {:.1}\t{}",
                    size.0,
                    size.1,
                    grain.rms,
                    grain.p999,
                    if grain.is_clean() { "clean" } else { "grainy" }
                );
                eprintln!("{line}");
                let _ = writeln!(log, "{line}");
                rows.push(Measured { scene: name, draw, samples, ms, grain });
                if grain.is_clean() || ms > 20_000.0 || samples >= 4096 {
                    break;
                }
                samples *= 2;
            }
        }
    }
    rows
}

#[test]
#[ignore = "the harness: runs on the owner's card and writes pictures"]
fn card_look() {
    let out = out();
    std::fs::create_dir_all(&out).expect("output folder");
    let (device, queue) = bpe_gfx::test_device().expect("a graphics card");
    let mut engine = LightEngine::new(device, queue);
    let mut log = String::new();

    if part("profile") {
        profile(&mut engine, &out);
    }

    if part("steps") {
        steps(&mut engine, &out);
    }

    if part("measure") {
        let full = measure_all(&mut engine, FULL, &mut log);
        let _ = writeln!(log, "\n# Clean at full size: fewest samples and time, per scene and way of drawing");
        for (name, _) in harness_scenes() {
            for draw in [Draw::Strips, Draw::Lines] {
                let clean = full.iter().find(|m| m.scene == name && m.draw == draw && m.grain.is_clean());
                let line = match clean {
                    Some(m) => format!("{name}\t{draw:?}\tclean at {} samples\t{:.0} ms", m.samples, m.ms),
                    None => format!("{name}\t{draw:?}\tnot clean within 20 s"),
                };
                eprintln!("{line}");
                let _ = writeln!(log, "{line}");
            }
        }
        // Draft at stage size: the frame time of each quality's samples, for the 30 frames a second goal.
        let _ = writeln!(log, "\n# Quality levels: ms a frame, strips");
        for (name, scene) in harness_scenes() {
            for q in [Quality::Draft, Quality::Good, Quality::Best, Quality::Final] {
                let size = if q == Quality::Draft { STAGE } else { FULL };
                let mut f = frame(&scene, size, Draw::Strips, q.samples(), 0);
                f.scatter_samples = q.scatter_samples();
                timed(&mut engine, &scene, &f);
                let (ms, a) = timed(&mut engine, &scene, &f);
                let (_, b) = timed(&mut engine, &scene, &FrameDesc { frame: 1, ..f });
                let g = measure::grain(&a, &b);
                let line = format!(
                    "{name}\t{q:?}\t{}x{}\t{} samples\t{ms:.1} ms\tgrain rms {:.2} p99.9 {:.1}",
                    size.0,
                    size.1,
                    q.samples(),
                    g.rms,
                    g.p999
                );
                eprintln!("{line}");
                let _ = writeln!(log, "{line}");
            }
        }
        std::fs::write(out.join("measure.txt"), &log).expect("measure.txt");
    }

    if part("pictures") {
        // Each scene at Final in strips, and in lines given the same time; full pictures and 1:1 quarter crops.
        for (name, scene) in harness_scenes() {
            let exposure = exposure_of(&mut engine, &scene);
            let mut f = frame(&scene, FULL, Draw::Strips, Quality::Final.samples(), 0);
            f.scatter_samples = Quality::Final.scatter_samples();
            f.exposure = exposure;
            let (ms, strips) = timed(&mut engine, &scene, &f);
            save_with_crops(&out, &format!("{name}-strips"), &strips);
            // Lines: double the samples until they take as long.
            let mut samples = 8;
            let lines_frame = |samples| FrameDesc { exposure, ..frame(&scene, FULL, Draw::Lines, samples, 0) };
            let (mut lms, mut lines) = timed(&mut engine, &scene, &lines_frame(samples));
            while lms < ms * 0.8 && samples < 8192 {
                samples *= 2;
                (lms, lines) = timed(&mut engine, &scene, &lines_frame(samples));
            }
            save_with_crops(&out, &format!("{name}-lines"), &lines);
            let line = format!("{name}: strips {ms:.0} ms at {} samples; lines {lms:.0} ms at {samples}", f.samples);
            eprintln!("{line}");
            let _ = writeln!(log, "{line}");
        }
        std::fs::write(out.join("pictures.txt"), &log).expect("pictures.txt");
    }

    if part("film") {
        film(&mut engine, &out);
    }
}

/// Every scene at three sizes, both ways of drawing, one sample: the slowest batch, so a frame that would keep the
/// card busy too long shows up before it does at full size.
fn steps(engine: &mut LightEngine, out: &Path) {
    let mut log = String::new();
    for (w, h) in [(270, 480), STAGE, FULL] {
        for (name, scene) in harness_scenes() {
            for draw in [Draw::Strips, Draw::Lines] {
                let st = engine.draw(&scene, &frame(&scene, (w, h), draw, 1, 0));
                let line = format!(
                    "steps {w}x{h} {name} {draw:?}: {} roots in {} batches, {:.0} ms, slowest batch {:.0} ms",
                    st.roots, st.batches, st.gpu_ms, st.longest_batch_ms
                );
                eprintln!("{line}");
                let _ = writeln!(log, "{line}");
                std::fs::write(out.join("steps.txt"), &log).expect("steps.txt");
            }
        }
    }
}

/// An exposure for a scene's pictures: its brightest half percent near white (`measure::exposure_for`), from a quick
/// full-size frame.
fn exposure_of(engine: &mut LightEngine, scene: &LightScene) -> f32 {
    engine.draw(scene, &frame(scene, FULL, Draw::Strips, 8, 0));
    measure::exposure_for(&engine.sums())
}

fn save_with_crops(out: &Path, name: &str, rgba: &[u8]) {
    let (w, h) = FULL;
    common::save_png(&out.join(format!("{name}.png")), w, h, rgba);
    let (cw, ch) = (w / 2, h / 2);
    for (k, (x0, y0)) in [(0, 0), (cw, 0), (0, ch), (cw, ch)].into_iter().enumerate() {
        let mut crop = Vec::with_capacity((cw * ch * 4) as usize);
        for y in y0..y0 + ch {
            let row = ((y * w + x0) * 4) as usize;
            crop.extend_from_slice(&rgba[row..row + (cw * 4) as usize]);
        }
        common::save_png(&out.join("crops").join(format!("{name}-q{k}.png")), cw, ch, &crop);
    }
}

/// Four seconds of the Lighthouse turning a quarter turn a second, at Best, 60 frames a second, the shutter open
/// half of each frame; the time each frame took.
fn film(engine: &mut LightEngine, out: &Path) {
    let frames = 240u32;
    let fps = 60.0f32;
    let turn_per_s = 0.25f32;
    let shutter = turn_per_s / fps * 0.5;
    let (w, h) = FULL;
    let ffmpeg = std::env::var_os("LIGHT_FFMPEG").map(PathBuf::from);
    let mut child = ffmpeg.as_ref().map(|ff| {
        std::process::Command::new(ff)
            .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba", "-s"])
            .arg(format!("{w}x{h}"))
            .args(["-r", "60", "-i", "-", "-c:v", "libx264", "-preset", "slow", "-crf", "16", "-pix_fmt", "yuv420p"])
            .arg(out.join("lighthouse-film.mp4"))
            .stdin(std::process::Stdio::piped())
            .spawn()
            .expect("ffmpeg starts")
    });
    // One exposure for the whole film (from its first moment), so it can't flicker.
    let exposure = exposure_of(engine, &scenes::lighthouse(0.0, shutter));
    let mut total = 0.0;
    let mut most: f64 = 0.0;
    for n in 0..frames {
        let start = turn_per_s * n as f32 / fps;
        let scene = scenes::lighthouse(start, shutter);
        let mut f = frame(&scene, FULL, Draw::Strips, Quality::Best.samples(), u64::from(n));
        f.scatter_samples = Quality::Best.scatter_samples();
        f.view = View { centre: Vec2::ZERO, height: scene.table.size.y };
        f.exposure = exposure;
        let (ms, rgba) = timed(engine, &scene, &f);
        total += ms;
        most = most.max(ms);
        match child.as_mut() {
            Some(c) => c.stdin.as_mut().expect("ffmpeg input").write_all(&rgba).expect("frame to ffmpeg"),
            None if n % 10 == 0 => common::save_png(&out.join("film").join(format!("frame-{n:04}.png")), w, h, &rgba),
            None => {}
        }
    }
    if let Some(mut c) = child {
        drop(c.stdin.take());
        assert!(c.wait().expect("ffmpeg ends").success(), "ffmpeg failed");
    }
    let mean = total / f64::from(frames);
    let line = format!(
        "film: {frames} frames at Best ({} samples), {mean:.0} ms a frame on average, {most:.0} ms at most; \
         a 30 s video at 60 frames a second would take {:.1} minutes",
        Quality::Best.samples(),
        mean * 1800.0 / 60_000.0
    );
    eprintln!("{line}");
    std::fs::write(out.join("film.txt"), line).expect("film.txt");
}

/// TEMPORARY (speed part): where the Lighthouse's time goes, batch by batch.
fn profile(engine: &mut LightEngine, out: &Path) {
    // SAFETY of the test: only this test runs in the process (--test-threads=1).
    let scene = scenes::lighthouse(0.03, 0.0);
    let mut log = String::new();
    timed(engine, &scene, &frame(&scene, FULL, Draw::Strips, 1, 0));
    for (size, samples, hand_on, runs) in [
        (STAGE, 4, 256, 3),
        (STAGE, 4, 128, 3),
        (STAGE, 4, 64, 3),
        (STAGE, 4, 512, 3),
        (FULL, 64, 256, 2),
        (FULL, 64, 128, 2),
        (FULL, 64, 512, 2),
    ] {
        engine.set_hand_on(hand_on);
        let mut f = frame(&scene, size, Draw::Strips, samples, 0);
        f.scatter_samples = 8;
        for _ in 0..runs {
            let t = Instant::now();
            let st = engine.draw(&scene, &f);
            let _ = engine.picture_texture();
            engine.device().poll(wgpu::PollType::wait_indefinitely()).ok();
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let line = format!(
                "{}x{}\t{samples} samples\thand on {hand_on}\t{ms:.1} ms\tbatches {}\thanded on {}\tmost work {}",
                size.0, size.1, st.batches, st.handed_on, st.most_work
            );
            eprintln!("{line}");
            let _ = writeln!(log, "{line}");
        }
    }
    engine.set_hand_on(0);
    std::fs::write(out.join("profile.txt"), &log).expect("profile.txt");
}
