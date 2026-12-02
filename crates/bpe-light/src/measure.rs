//! Measuring pictures: how grainy a frame is, from two frames that differ only in their random choices.

/// The grain of a picture in sRGB levels (0-255), from two pictures drawn with different seeds: their difference
/// divided by √2 is one picture's own noise.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grain {
    /// Root mean square over every lit channel.
    pub rms: f64,
    /// The level that 99.9% of lit channels stay under.
    pub p999: f64,
    /// Channels lit in either picture (above level 2).
    pub lit: usize,
}

/// Clean: no grain a viewer would see on a phone at full size.
pub const CLEAN_RMS: f64 = 0.6;
pub const CLEAN_P999: f64 = 4.0;

impl Grain {
    pub fn is_clean(&self) -> bool {
        self.rms <= CLEAN_RMS && self.p999 <= CLEAN_P999
    }
}

/// The grain between two RGBA8 pictures of the same frame drawn with different seeds.
pub fn grain(a: &[u8], b: &[u8]) -> Grain {
    assert_eq!(a.len(), b.len(), "pictures of different sizes");
    let mut diffs: Vec<f64> = a
        .chunks_exact(4)
        .zip(b.chunks_exact(4))
        .flat_map(|(p, q)| (0..3).map(move |c| (p[c], q[c])))
        .filter(|(x, y)| *x > 2 || *y > 2)
        .map(|(x, y)| (f64::from(x) - f64::from(y)).abs() / std::f64::consts::SQRT_2)
        .collect();
    if diffs.is_empty() {
        return Grain::default();
    }
    let rms = (diffs.iter().map(|d| d * d).sum::<f64>() / diffs.len() as f64).sqrt();
    let k = ((diffs.len() as f64 * 0.999) as usize).min(diffs.len() - 1);
    let (_, p999, _) = diffs.select_nth_unstable_by(k, |x, y| x.total_cmp(y));
    Grain { rms, p999: *p999, lit: diffs.len() }
}

/// An exposure that puts the brightest lit pixels (the top half percent) near white: for the harness's pictures,
/// where each scene's light differs by orders of magnitude.
pub fn exposure_for(xyz: &[[f64; 3]]) -> f32 {
    let mut ys: Vec<f64> = xyz.iter().map(|p| p[1]).filter(|y| *y > 0.0).collect();
    if ys.is_empty() {
        return 1.0;
    }
    let k = ((ys.len() as f64 * 0.995) as usize).min(ys.len() - 1);
    let (_, top, _) = ys.select_nth_unstable_by(k, |a, b| a.total_cmp(b));
    (1.0 / *top) as f32
}

/// The card's picture curve on the processor (`trace/resolve.wgsl` without its dither): XYZ sums to sRGB RGBA8.
pub fn resolve_srgb8(xyz: &[[f64; 3]], exposure: f32) -> Vec<u8> {
    let wb = crate::optics::cie::white_balance();
    let white = 16.0f64;
    let srgb = |v: f64| if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    let mut out = Vec::with_capacity(xyz.len() * 4);
    for p in xyz {
        let lin = crate::optics::cie::mat3(crate::optics::cie::XYZ_TO_RGB, *p);
        let mut rgb: [f64; 3] = std::array::from_fn(|c| lin[c] * wb[c] * f64::from(exposure));
        let lo = rgb.iter().cloned().fold(f64::MAX, f64::min);
        if lo < 0.0 {
            let y = (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]).max(0.0);
            if y <= 0.0 {
                rgb = [0.0; 3];
            } else {
                let t = y / (y - lo);
                rgb = rgb.map(|v| y + (v - y) * t);
            }
        }
        let hi = rgb.iter().cloned().fold(f64::MIN, f64::max);
        if hi > 1.0 {
            let w = ((hi - 1.0) / (white - 1.0)).clamp(0.0, 1.0);
            rgb = rgb.map(|v| v + (hi - v) * w * w);
        }
        for v in rgb {
            let m = (v * (1.0 + v / (white * white)) / (1.0 + v)).clamp(0.0, 1.0);
            out.push((srgb(m) * 255.0 + 0.5).clamp(0.0, 255.0) as u8);
        }
        out.push(255);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_pictures_have_no_grain_and_noise_is_seen() {
        let a: Vec<u8> = (0..400).map(|i| (i % 200) as u8 + 10).collect();
        assert_eq!(grain(&a, &a).rms, 0.0);
        let b: Vec<u8> = a.iter().enumerate().map(|(i, v)| if i % 2 == 0 { v + 4 } else { *v }).collect();
        let g = grain(&a, &b);
        assert!(g.rms > 1.0 && !g.is_clean(), "{g:?}");
    }
}
