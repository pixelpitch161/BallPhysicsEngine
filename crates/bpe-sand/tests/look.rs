//! The full-size look check (CLAUDE.md; the plan's Task 9): sand scenes played and drawn at
//! 1080 x 1920, each saved whole and as its four 1:1 quarters, a still heap twice a frame apart with
//! their difference, and a contact sheet. Ignored; run it in release:
//!
//! `LOOK_OUT=<folder> cargo test --release -p bpe-sand --features test-scenes --test look -- --ignored --nocapture`
//!
//! `LOOK_ONLY=beach,rocky` picks scenes by name; `LOOK_SECONDS=3` plays each that long (6 s).

use std::path::{Path, PathBuf};

use bpe_sand::draw::Palette;
use bpe_sand::probe::save_png;
use bpe_sand::scenes::{self, Running, SKETCH_RATE};
use bpe_sand::{Preset, SandDraw, SandDrawGpu, SandGpu, SandKind, SandLook};
use bpe_water::draw::View;

const W: u32 = 1080;
const H: u32 = 1920;
const THUMB: u32 = 4;

fn out_dir() -> PathBuf {
    let dir = std::env::var_os("LOOK_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/sand-look"));
    std::fs::create_dir_all(&dir).expect("the output folder");
    dir
}

fn crop(pixels: &[u8], x: u32, y: u32, cw: u32, ch: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((cw * ch * 4) as usize);
    for row in y..y + ch {
        let start = ((row * W + x) * 4) as usize;
        out.extend_from_slice(&pixels[start..start + (cw * 4) as usize]);
    }
    out
}

fn shrink(pixels: &[u8]) -> Vec<u8> {
    let (sw, sh) = (W / THUMB, H / THUMB);
    let mut out = vec![0u8; (sw * sh * 4) as usize];
    for y in 0..sh {
        for x in 0..sw {
            let mut sum = [0u32; 4];
            for dy in 0..THUMB {
                for dx in 0..THUMB {
                    let i = (((y * THUMB + dy) * W + x * THUMB + dx) * 4) as usize;
                    for (c, s) in sum.iter_mut().enumerate() {
                        *s += u32::from(pixels[i + c]);
                    }
                }
            }
            let o = ((y * sw + x) * 4) as usize;
            for c in 0..4 {
                out[o + c] = (sum[c] / (THUMB * THUMB)) as u8;
            }
        }
    }
    out
}

fn save_all(dir: &Path, name: &str, pixels: &[u8]) -> Vec<u8> {
    save_png(&dir.join(format!("{name}.png")), W, H, pixels).unwrap();
    let (hw, hh) = (W / 2, H / 2);
    for (q, (x, y)) in [(0, 0), (hw, 0), (0, hh), (hw, hh)].into_iter().enumerate() {
        save_png(&dir.join(format!("{name}-q{}.png", q + 1)), hw, hh, &crop(pixels, x, y, hw, hh)).unwrap();
    }
    shrink(pixels)
}

/// The difference of two pictures, eight times brighter, and the share of pixels that differ.
fn difference(a: &[u8], b: &[u8]) -> (Vec<u8>, f64) {
    let mut out = vec![0u8; a.len()];
    let mut differ = 0usize;
    for (i, (pa, pb)) in a.chunks(4).zip(b.chunks(4)).enumerate() {
        let d = (0..3).map(|c| pa[c].abs_diff(pb[c])).max().unwrap();
        if d > 0 {
            differ += 1;
        }
        let v = d.saturating_mul(8);
        out[i * 4..i * 4 + 4].copy_from_slice(&[v, v, v, 255]);
    }
    (out, differ as f64 / (a.len() / 4) as f64)
}

fn kind(preset: Preset) -> SandKind {
    SandKind::preset(preset)
}

/// The look scenes: name, scene, look.
fn shots() -> Vec<(&'static str, scenes::Scene, Palette)> {
    let mut rainbow = scenes::heap(&[kind(Preset::BeachSand)], 0.5 * SKETCH_RATE);
    rainbow.spouts[0].drift = 4.0;
    vec![
        ("extremely-fine", scenes::heap(&[kind(Preset::ExtremelyFine)], 0.5 * SKETCH_RATE), Palette::Natural),
        ("beach", scenes::heap(&[kind(Preset::BeachSand)], 0.5 * SKETCH_RATE), Palette::Natural),
        ("gravel", scenes::heap(&[kind(Preset::Gravel)], 0.5 * SKETCH_RATE), Palette::Natural),
        ("rocky", scenes::heap(&[kind(Preset::Rocky)], 0.5 * SKETCH_RATE), Palette::Natural),
        ("rainbow", rainbow, Palette::Rainbow),
        ("hourglass", scenes::hourglass(&[kind(Preset::FineSand)], 14.0, 0.6), Palette::DesertDusk),
    ]
}

#[test]
#[ignore = "the full-size look check: run in release when the drawing changes"]
fn sand_looks_right_at_full_size() {
    let (device, queue) = bpe_gfx::test_device().expect("a graphics card");
    let gpu = SandGpu::new(&device, &queue);
    let draw_gpu = SandDrawGpu::new(&device, &queue);
    let dir = out_dir();
    let only: Option<Vec<String>> =
        std::env::var("LOOK_ONLY").ok().map(|s| s.split(',').map(|n| n.trim().to_string()).collect());
    let seconds: f32 = std::env::var("LOOK_SECONDS").ok().and_then(|s| s.parse().ok()).unwrap_or(6.0);
    let view = View::screen(1.0);
    assert_eq!((view.width, view.height), (W, H));
    let mut thumbs = Vec::new();
    for (name, scene, palette) in shots() {
        if only.as_ref().is_some_and(|o| !o.iter().any(|n| n == name)) {
            continue;
        }
        let at = std::time::Instant::now();
        let mut run: Running = scene.start(&gpu);
        run.run_to(seconds);
        run.sand.wait();
        let look = SandLook::of(palette, run.scene.kinds.len());
        let mut d = SandDraw::new(draw_gpu.clone(), &run.scene.field(false), &run.scene.kinds);
        d.draw(&run.sand.buffers(), &view, &look);
        let pixels = d.read();
        thumbs.push((name.to_string(), save_all(&dir, name, &pixels)));
        println!("sand look: {name} {} grains, {:.0} s to play and draw", run.sand.count(), at.elapsed().as_secs_f32());
        if name != "hourglass" {
            // The heap left alone: two frames a frame apart, and what changed between them.
            run.stop_pouring();
            run.run_to(seconds + 3.0);
            d.draw(&run.sand.buffers(), &view, &look);
            let a = d.read();
            run.frame();
            d.draw(&run.sand.buffers(), &view, &look);
            let b = d.read();
            save_all(&dir, &format!("{name}-still-a"), &a);
            save_all(&dir, &format!("{name}-still-b"), &b);
            let (diff, share) = difference(&a, &b);
            save_png(&dir.join(format!("{name}-still-diff.png")), W, H, &diff).unwrap();
            println!("sand look: {name} {:.3} % of pixels changed between two still frames", 100.0 * share);
        }
    }
    let columns = (thumbs.len() as u32).clamp(1, 6);
    let rows = (thumbs.len() as u32).div_ceil(columns);
    let (tw, th) = (W / THUMB, H / THUMB);
    let (sw, sh) = (columns * tw, rows * th);
    let mut sheet = vec![0u8; (sw * sh * 4) as usize];
    for (i, (_, thumb)) in thumbs.iter().enumerate() {
        let (cx, cy) = ((i as u32 % columns) * tw, (i as u32 / columns) * th);
        for row in 0..th {
            let from = (row * tw * 4) as usize;
            let to = (((cy + row) * sw + cx) * 4) as usize;
            sheet[to..to + (tw * 4) as usize].copy_from_slice(&thumb[from..from + (tw * 4) as usize]);
        }
    }
    if !thumbs.is_empty() {
        save_png(&dir.join("sheet-sand.png"), sw, sh, &sheet).unwrap();
        let names: Vec<&str> = thumbs.iter().map(|(n, _)| n.as_str()).collect();
        std::fs::write(dir.join("sheet-sand.txt"), names.join("\n") + "\n").unwrap();
    }
}
