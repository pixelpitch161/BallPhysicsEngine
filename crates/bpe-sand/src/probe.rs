//! Measures of a body read back (tests, the measuring runs): the columns' tops, a heap's slope as
//! the sketch measures it, the sleepers, grains through a neck.

use bpe_core::maths::Maths;
use glam::Vec2;

use crate::grain::GrainOut;

/// The tops of columns `width` wide from `left` (`count` of them): the highest top (least y) of a
/// grain in each that is asleep or slower than `slow` px/s, or `floor` where there is none.
pub fn column_tops(grains: &[GrainOut], left: f32, width: f32, count: usize, floor: f32, slow: f32) -> Vec<f32> {
    let mut tops = vec![floor; count];
    for g in grains {
        if !g.alive || !(g.asleep || g.vel.length() < slow) {
            continue;
        }
        let c = ((g.at.x - left) / width).floor();
        if c >= 0.0 && (c as usize) < count {
            let t = g.at.y - 0.5 * g.size;
            let top = &mut tops[c as usize];
            *top = top.min(t);
        }
    }
    tops
}

/// A heap's slope in degrees as the sketch measures it (`Scene.slope`): the peak is the highest
/// column, the base the lowest (the two columns by each wall left out); a straight line is fitted
/// through each side's columns between a quarter and 85 % of the height, and the two angles are
/// averaged. `None` when the heap is under `least` px or six sizes tall, or a side has under 4
/// columns (the sketch's `least` is 60 of its px: 60 x the box's scale over the sketch's).
pub fn heap_slope(tops: &[f32], width: f32, size: f32, least: f32) -> Option<f32> {
    if tops.len() < 8 {
        return None;
    }
    let (c0, c1) = (2, tops.len() - 3);
    let mut peak = c0;
    let mut base = f32::NEG_INFINITY;
    for c in c0..=c1 {
        if tops[c] < tops[peak] {
            peak = c;
        }
        base = base.max(tops[c]);
    }
    let height = base - tops[peak];
    if height < 6.0 * size || height < least {
        return None;
    }
    let fit = |lo: usize, hi: usize| -> Option<f32> {
        let points: Vec<(f64, f64)> = (lo..=hi)
            .filter(|&c| c < tops.len())
            .map(|c| (c, base - tops[c]))
            .filter(|&(_, h)| h > 0.25 * height && h < 0.85 * height)
            .map(|(c, h)| (c as f64 * f64::from(width), f64::from(h)))
            .collect();
        if points.len() < 4 {
            return None;
        }
        let n = points.len() as f64;
        let (sx, sy) = points.iter().fold((0.0, 0.0), |(a, b), p| (a + p.0, b + p.1));
        let (sxx, sxy) = points.iter().fold((0.0, 0.0), |(a, b), p| (a + p.0 * p.0, b + p.0 * p.1));
        let k = (n * sxy - sx * sy) / (n * sxx - sx * sx);
        Some(k.abs().det_atan().to_degrees() as f32)
    };
    let sides: Vec<f32> =
        [if peak > c0 { fit(c0, peak - 1) } else { None }, fit(peak + 1, c1)].into_iter().flatten().collect();
    if sides.is_empty() { None } else { Some(sides.iter().sum::<f32>() / sides.len() as f32) }
}

/// The grains asleep.
pub fn still_count(grains: &[GrainOut]) -> usize {
    grains.iter().filter(|g| g.alive && g.asleep).count()
}

/// The steepest stretch of tops `span` columns long, in degrees.
pub fn steepest(tops: &[f32], width: f32, span: usize) -> f32 {
    let span = span.max(1);
    tops.windows(span + 1)
        .map(|w| ((w[span] - w[0]).abs() / (span as f32 * width)).det_atan().to_degrees())
        .fold(0.0, f32::max)
}

/// Counts grains crossing a level line downwards between `left` and `right`.
#[derive(Clone, Debug, Default)]
pub struct NeckCounter {
    pub y: f32,
    pub left: f32,
    pub right: f32,
    above: Vec<bool>,
    /// The scene time of each crossing.
    pub crossings: Vec<f32>,
}

impl NeckCounter {
    pub fn new(at: Vec2, width: f32) -> NeckCounter {
        NeckCounter { y: at.y, left: at.x - 0.5 * width, right: at.x + 0.5 * width, ..NeckCounter::default() }
    }

    /// Looks at the grains at scene time `t`.
    pub fn see(&mut self, grains: &[GrainOut], t: f32) {
        if self.above.len() < grains.len() {
            let more: Vec<bool> = grains[self.above.len()..].iter().map(|g| g.at.y < self.y).collect();
            self.above.extend(more);
        }
        for (k, g) in grains.iter().enumerate() {
            let above = g.alive && g.at.y < self.y;
            if self.above[k] && !above && g.alive && g.at.x > self.left - 50.0 && g.at.x < self.right + 50.0 {
                self.crossings.push(t);
            }
            self.above[k] = above;
        }
    }

    /// Grains a second through the line between times `a` and `b`.
    pub fn rate(&self, a: f32, b: f32) -> f32 {
        let n = self.crossings.iter().filter(|&&t| t >= a && t < b).count();
        n as f32 / (b - a).max(1e-6)
    }
}

/// Saves an rgba8 picture `w` x `h` as a PNG (for the measuring and look tests).
pub fn save_png(path: &std::path::Path, w: u32, h: u32, pixels: &[u8]) -> anyhow::Result<()> {
    let file = std::fs::File::create(path)?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(pixels)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A roof about 55 px over its walls, in a box at 0.652 px a sketch px: it has a slope there
    /// (the sketch's least, 60 of its px, is 39 px here), and none if the least were 60 px.
    #[test]
    fn a_small_boxs_heap_has_a_slope() {
        let (width, n) = (4.0, 59);
        let tops: Vec<f32> = (0..n)
            .map(|c| {
                let x = (c as f32 + 0.5) * width;
                900.0 - 20.0 - 0.5 * x.min(n as f32 * width - x)
            })
            .collect();
        let slope = heap_slope(&tops, width, 4.0, 60.0 * 0.652).expect("a slope");
        assert!((slope - 26.57).abs() < 1.0, "{slope}");
        assert!(heap_slope(&tops, width, 4.0, 60.0).is_none());
    }
}
