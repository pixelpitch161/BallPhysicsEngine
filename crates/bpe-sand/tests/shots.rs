//! Measuring on the owner's card, and the clips (`docs/superpowers/plans/sand-mode/s1-engine.md`,
//! Task 11). Ignored; the "Sand on the owner's card" workflow (`sand-card.yml`) runs them there:
//!
//! `SAND_OUT=<folder> cargo test --release -p bpe-sand --features test-scenes --test shots -- --ignored --nocapture --test-threads=1 pace`
//!
//! `pace`: Beach-knob sand at 1, 2, 4, 10, 30 and 90 px in the heap, the hourglass and the steps,
//! 4 s of scene or 90 s of wall time each, a take written as it goes; one `sand pace:` line each
//! (`SAND_SIZES=10,30` and `SAND_SETUPS=heap` pick fewer, `SAND_PACE_SECONDS` and `SAND_PACE_WALL`
//! change the limits, `SAND_PACE_EVERY=5` adds a line every 5 s of scene with the pace since the last). `clips`: the heap, hourglass and steps at Fine sand, Beach sand and Rocky
//! (and a heap of Extremely fine sand when its pace was under 60 s a scene second), 8 s each, drawn
//! at 540 x 960 and made into mp4s by the ffmpeg named in `SAND_FFMPEG` (`SAND_CLIPS=heap-beach`
//! picks fewer, `SAND_CLIP_SECONDS` changes the length).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use bpe_sand::draw::Palette;
use bpe_sand::probe::save_png;
use bpe_sand::scenes::{self, Running, SKETCH_RATE, Scene};
use bpe_sand::take::TakeWriter;
use bpe_sand::{Preset, SandDraw, SandDrawGpu, SandGpu, SandKind, SandLook};
use bpe_water::draw::View;

fn num<T: std::str::FromStr>(name: &str, or: T) -> T {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or)
}

fn list<T: std::str::FromStr>(name: &str, or: &str) -> Vec<T> {
    std::env::var(name)
        .unwrap_or_else(|_| or.to_string())
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse().ok())
        .collect()
}

fn out_dir() -> PathBuf {
    let dir = PathBuf::from(std::env::var("SAND_OUT").expect("SAND_OUT, a folder"));
    std::fs::create_dir_all(&dir).expect("the output folder");
    dir
}

struct Card {
    sand: Arc<SandGpu>,
    draw: Arc<SandDrawGpu>,
    name: String,
}

fn card() -> Card {
    let (device, queue) = bpe_gfx::test_device().expect("a graphics card");
    Card {
        sand: SandGpu::new(&device, &queue),
        draw: SandDrawGpu::new(&device, &queue),
        name: bpe_gfx::test_device_name(),
    }
}

/// A setup with `kind`: the heap and the steps pour at half the sketch's rate; the hourglass's top
/// bulb is filled to 60 % and drains through a neck seven grains wide.
fn setup(name: &str, kind: &SandKind) -> Scene {
    let kinds = std::slice::from_ref(kind);
    match name {
        "heap" => scenes::heap(kinds, 0.5 * SKETCH_RATE),
        "steps" => scenes::steps(kinds, 0.5 * SKETCH_RATE),
        "hourglass" => scenes::hourglass(kinds, (7.0 * kind.size).max(14.0), 0.6),
        other => panic!("no setup {other}"),
    }
}

fn beach(size: f32) -> SandKind {
    SandKind { size, ..SandKind::preset(Preset::BeachSand) }
}

/// How fast each size is made on this card: physics and the take together.
#[test]
#[ignore = "a measuring run, on the owner's card"]
fn pace() {
    let card = card();
    let out = out_dir();
    let seconds: f32 = num("SAND_PACE_SECONDS", 4.0);
    let wall_most: f64 = num("SAND_PACE_WALL", 90.0);
    let every: f32 = num("SAND_PACE_EVERY", 0.0);
    println!("sand pace: card {}", card.name);
    for setup_name in list::<String>("SAND_SETUPS", "heap,hourglass,steps") {
        for size in list::<f32>("SAND_SIZES", "1,2,4,10,30,90") {
            let kind = beach(size);
            let scene = setup(&setup_name, &kind);
            let started = Instant::now();
            let mut run: Running = scene.start(&card.sand);
            run.sand.wait();
            let filled = started.elapsed().as_secs_f64();
            let dir = out.join(format!("take-{setup_name}-{size}"));
            let mut writer = TakeWriter::new(&dir).unwrap();
            writer.push(&run.sand).unwrap();
            let at = Instant::now();
            let mut frames = 0u32;
            let (mut since, mut since_frames) = (Instant::now(), 0u32);
            let every_frames = (every * 60.0).round() as u32;
            while (frames as f32) < seconds * 60.0 && at.elapsed().as_secs_f64() < wall_most {
                run.frame();
                writer.push(&run.sand).unwrap();
                frames += 1;
                if every_frames > 0 && frames.is_multiple_of(every_frames) {
                    run.sand.wait();
                    let ms = 1000.0 * since.elapsed().as_secs_f64() / f64::from(frames - since_frames);
                    println!(
                        "sand pace: {setup_name} {size} px at {:.0} s: grains {} awake {} ms/frame {ms:.1} \
                         s/scene-second {:.1}",
                        f64::from(frames) / 60.0,
                        run.sand.count(),
                        run.sand.report().awake,
                        ms * 60.0 / 1000.0,
                    );
                    (since, since_frames) = (Instant::now(), frames);
                }
            }
            run.sand.wait();
            let wall = at.elapsed().as_secs_f64();
            let info = writer.finish().unwrap();
            let report = run.sand.report();
            let per_frame = 1000.0 * wall / f64::from(frames.max(1));
            let scene_seconds = f64::from(frames) / 60.0;
            println!(
                "sand pace: {setup_name} {size} px grains {} awake {} steps {} ms/frame {per_frame:.1} \
                 s/scene-second {:.1} take KB/s {:.0} (fill {filled:.1} s, {frames} frames)",
                run.sand.count(),
                report.awake,
                run.sand.steps_per_frame(),
                per_frame * 60.0 / 1000.0,
                info.bytes as f64 / 1024.0 / scene_seconds.max(1e-9),
            );
            std::fs::remove_dir_all(&dir).ok();
        }
    }
}

/// Draws a clip's frames and makes them into an mp4 with ffmpeg; the frames are deleted after.
fn film(card: &Card, out: &Path, name: &str, scene: Scene, palette: Palette, seconds: f32) {
    let ffmpeg = std::env::var("SAND_FFMPEG").unwrap_or_else(|_| "ffmpeg".to_string());
    let dir = out.join(format!("frames-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    let at = Instant::now();
    let mut run = scene.start(&card.sand);
    let view = View::screen(0.5);
    let look = SandLook::of(palette, run.scene.kinds.len());
    let mut draw = SandDraw::new(card.draw.clone(), &run.scene.field(false), &run.scene.kinds);
    let frames = (seconds * 60.0).round() as u32;
    for f in 0..=frames {
        if f > 0 {
            run.frame();
        }
        draw.draw(&run.sand.buffers(), &view, &look);
        save_png(&dir.join(format!("f{f:05}.png")), view.width, view.height, &draw.read()).unwrap();
    }
    let mp4 = out.join(format!("sand-{name}.mp4"));
    let status = std::process::Command::new(&ffmpeg)
        .args(["-y", "-loglevel", "error", "-framerate", "60", "-i"])
        .arg(dir.join("f%05d.png"))
        .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "16", "-movflags", "+faststart"])
        .arg(&mp4)
        .status()
        .expect("ffmpeg runs");
    assert!(status.success(), "ffmpeg made {}", mp4.display());
    std::fs::remove_dir_all(&dir).ok();
    println!("sand clip: {name} {} grains, {:.0} s to make", run.sand.count(), at.elapsed().as_secs_f32());
}

/// The clips for Aedan.
#[test]
#[ignore = "the clips, on the owner's card"]
fn clips() {
    let card = card();
    let out = out_dir();
    let seconds: f32 = num("SAND_CLIP_SECONDS", 8.0);
    let only = list::<String>("SAND_CLIPS", "");
    let mut todo: Vec<(String, Scene, Palette)> = Vec::new();
    for (label, preset) in [("fine", Preset::FineSand), ("beach", Preset::BeachSand), ("rocky", Preset::Rocky)] {
        let kind = SandKind::preset(preset);
        todo.push((format!("heap-{label}"), setup("heap", &kind), Palette::Natural));
        todo.push((format!("hourglass-{label}"), setup("hourglass", &kind), Palette::DesertDusk));
        let mut steps = setup("steps", &kind);
        steps.spouts[0].drift = 3.0;
        todo.push((format!("steps-{label}"), steps, Palette::Rainbow));
    }
    // Extremely fine sand only when it is made fast enough (the pace run's number, if given).
    let finest: f32 = num("SAND_FINEST_PACE", 0.0);
    if finest > 0.0 && finest < 60.0 {
        todo.push((
            "heap-extremely-fine".to_string(),
            setup("heap", &SandKind::preset(Preset::ExtremelyFine)),
            Palette::Natural,
        ));
    }
    let mut made = 0;
    for (name, scene, palette) in todo {
        if !only.is_empty() && !only.contains(&name) {
            continue;
        }
        film(&card, &out, &name, scene, palette, seconds);
        made += 1;
    }
    assert!(made > 0, "no clip is called {only:?}");
}
