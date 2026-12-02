//! Shared helpers for the picture tests.
#![allow(dead_code)]

use bpe_light::{FrameDesc, LightEngine, LightScene};
use std::path::Path;

pub fn engine() -> LightEngine {
    let (device, queue) = bpe_gfx::test_device().expect("a graphics device");
    LightEngine::new(device, queue)
}

/// Writes RGBA8 rows as a PNG.
pub fn save_png(path: &Path, w: u32, h: u32, rgba: &[u8]) {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).expect("folder");
    }
    let file = std::fs::File::create(path).expect("png file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().expect("header").write_image_data(rgba).expect("png data");
}

/// The card's picture of `scene` as linear XYZ sums.
pub fn card(engine: &mut LightEngine, scene: &LightScene, frame: &FrameDesc, passes: u32) -> Vec<[f64; 3]> {
    engine.draw(scene, frame);
    for _ in 1..passes {
        engine.add_pass(scene, frame);
    }
    engine.sums()
}

/// Luminance in blocks of `b × b` pixels.
pub fn blocks(sums: &[[f64; 3]], w: u32, h: u32, b: u32) -> Vec<f64> {
    let (bw, bh) = (w / b, h / b);
    let mut out = vec![0.0; (bw * bh) as usize];
    for y in 0..bh * b {
        for x in 0..bw * b {
            out[((y / b) * bw + x / b) as usize] += sums[(y * w + x) as usize][1];
        }
    }
    out
}

/// The largest block difference as a share of the brightest block, and the mean difference as a share of the mean.
pub fn block_gap(a: &[f64], b: &[f64]) -> (f64, f64) {
    let top = a.iter().chain(b).cloned().fold(0.0, f64::max).max(1e-30);
    let worst = a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max) / top;
    let mean_a: f64 = a.iter().sum::<f64>() / a.len() as f64;
    let mean = a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f64>() / a.len() as f64 / mean_a.max(1e-30);
    (worst, mean)
}
