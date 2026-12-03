//! Picking wavelengths for a light's paths: in proportion to its real spectrum, spread evenly rather than at random
//! (spec section 2, "Real colour"). A path carries four wavelengths ("lanes") at the four quarters of the spectrum's
//! cumulative share, all moved on together by one offset per sample, so white stays white.

use super::{LAMBDA_MAX, LAMBDA_MIN, cie};
use crate::scene::Spectrum;

/// Lanes a path carries.
pub const LANES: usize = 4;
/// Entries in an inverse cumulative table.
pub const TABLE: usize = 256;

/// A spectrum as a table of wavelengths at even steps of its cumulative share.
#[derive(Clone, Debug, PartialEq)]
pub struct SpectrumTable {
    /// `inv_cdf[k]`: the wavelength below which `k / (TABLE - 1)` of the light lies (continuous), or the line that
    /// share `k / TABLE ..= (k + 1) / TABLE` falls on (discrete).
    pub inv_cdf: Vec<f32>,
    /// Lines: look up without blending neighbouring entries.
    pub discrete: bool,
}

impl SpectrumTable {
    pub fn new(spectrum: &Spectrum) -> Self {
        match spectrum {
            Spectrum::Lines(lines) => {
                let lines: Vec<f32> = if lines.is_empty() { vec![550.0] } else { lines.clone() };
                let inv_cdf = (0..TABLE)
                    .map(|k| lines[(k * lines.len() / TABLE).min(lines.len() - 1)].clamp(380.0, 780.0))
                    .collect();
                Self { inv_cdf, discrete: true }
            }
            Spectrum::Weighted(lines) => {
                let lines: Vec<(f32, f32)> = lines.iter().copied().filter(|(_, w)| *w > 0.0).collect();
                if lines.is_empty() {
                    return Self::new(&Spectrum::Lines(Vec::new()));
                }
                let total: f64 = lines.iter().map(|(_, w)| f64::from(*w)).sum();
                // Each table entry takes the line its share falls on (the lines in the order given).
                let inv_cdf = (0..TABLE)
                    .map(|k| {
                        let want = (k as f64 + 0.5) / TABLE as f64 * total;
                        let mut run = 0.0;
                        for (nm, w) in &lines {
                            run += f64::from(*w);
                            if want < run {
                                return nm.clamp(380.0, 780.0);
                            }
                        }
                        lines[lines.len() - 1].0.clamp(380.0, 780.0)
                    })
                    .collect();
                Self { inv_cdf, discrete: true }
            }
            Spectrum::Sampled(values) => {
                let at = |nm: f64| {
                    if values.is_empty() {
                        return 1.0;
                    }
                    // The values sit evenly from the shortest to the longest wavelength.
                    let last = (values.len() - 1) as f64;
                    let f = ((nm - LAMBDA_MIN) / (LAMBDA_MAX - LAMBDA_MIN) * last).clamp(0.0, last);
                    let i = (f as usize).min(values.len().saturating_sub(2));
                    let t = f - i as f64;
                    let a = f64::from(values[i]).max(0.0);
                    let b = f64::from(*values.get(i + 1).unwrap_or(&values[i])).max(0.0);
                    a * (1.0 - t) + b * t
                };
                if values.iter().all(|v| v.is_nan() || *v <= 0.0) {
                    return Self::continuous(|_| 1.0);
                }
                Self::continuous(at)
            }
            Spectrum::Daylight => Self::continuous(cie::d65),
            Spectrum::Blackbody(k) => {
                let k = f64::from(*k);
                Self::continuous(move |nm| cie::blackbody(nm, k))
            }
        }
    }

    fn continuous(s: impl Fn(f64) -> f64) -> Self {
        // Cumulative share every 0.25 nm.
        let steps = 1600;
        let dl = (LAMBDA_MAX - LAMBDA_MIN) / steps as f64;
        let mut cdf = vec![0.0f64; steps + 1];
        for i in 0..steps {
            let a = s(LAMBDA_MIN + dl * i as f64);
            let b = s(LAMBDA_MIN + dl * (i + 1) as f64);
            cdf[i + 1] = cdf[i] + 0.5 * (a + b) * dl;
        }
        let total = cdf[steps].max(1e-300);
        let mut inv_cdf = Vec::with_capacity(TABLE);
        let mut j = 0;
        for k in 0..TABLE {
            let want = total * k as f64 / (TABLE - 1) as f64;
            while j < steps && cdf[j + 1] < want {
                j += 1;
            }
            let span = cdf[(j + 1).min(steps)] - cdf[j];
            let t = if span > 0.0 { ((want - cdf[j]) / span).clamp(0.0, 1.0) } else { 0.0 };
            inv_cdf.push((LAMBDA_MIN + dl * (j as f64 + t)) as f32);
        }
        Self { inv_cdf, discrete: false }
    }

    /// The wavelength at cumulative share `u` (0 ..= 1).
    pub fn at(&self, u: f64) -> f64 {
        let u = u.clamp(0.0, 1.0);
        if self.discrete {
            let k = ((u * TABLE as f64) as usize).min(TABLE - 1);
            return f64::from(self.inv_cdf[k]);
        }
        let f = u * (TABLE - 1) as f64;
        let k = (f as usize).min(TABLE - 2);
        let t = f - k as f64;
        f64::from(self.inv_cdf[k]) * (1.0 - t) + f64::from(self.inv_cdf[k + 1]) * t
    }

    /// The four lanes' wavelengths for a sample whose offset is `offset` (0 ..= 1).
    pub fn lanes(&self, offset: f64) -> [f64; LANES] {
        std::array::from_fn(|i| self.at((i as f64 + offset.clamp(0.0, 0.999_999)) / LANES as f64))
    }
}
