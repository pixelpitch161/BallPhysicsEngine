//! Real optics on the processor, in double precision: index curves over wavelength, group index, Snell's law and the
//! exact Fresnel equations for both polarisations. The card's program has its own copy of the same formulas; the
//! tests compare the two (`tests/probe.rs`).

pub mod cie;
pub mod spectrum;

use crate::scene::{Filter, Glass, Metal};

/// The speed of light, metres per nanosecond.
pub const C_M_PER_NS: f64 = 0.299_792_458;
/// The helium d line, nanometres: where a glass's quoted index and Abbe number are taken.
pub const D_LINE: f64 = 587.56;
/// Hydrogen F and C lines, nanometres (the Abbe number's ends).
pub const F_LINE: f64 = 486.13;
pub const C_LINE: f64 = 656.27;
/// The shortest and longest wavelengths simulated, nanometres.
pub const LAMBDA_MIN: f64 = 380.0;
pub const LAMBDA_MAX: f64 = 780.0;

/// A material's index curve: a Sellmeier formula with up to four terms (λ in µm), or a Cauchy curve `a + b/λ²`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IndexCurve {
    Sellmeier { b: [f64; 4], c: [f64; 4] },
    Cauchy { a: f64, b: f64 },
}

impl IndexCurve {
    /// The raw curve's index at `nm` nanometres.
    pub fn raw(&self, nm: f64) -> f64 {
        let um = nm / 1000.0;
        let l2 = um * um;
        match *self {
            IndexCurve::Sellmeier { b, c } => {
                let mut n2 = 1.0;
                for i in 0..4 {
                    if b[i] != 0.0 {
                        n2 += b[i] * l2 / (l2 - c[i]);
                    }
                }
                n2.sqrt()
            }
            IndexCurve::Cauchy { a, b } => a + b / l2,
        }
    }

    /// The index at `nm` with the colour split scaled by `split` about the d line (0 = no splitting).
    pub fn index(&self, nm: f64, split: f64) -> f64 {
        let nd = self.raw(D_LINE);
        nd + split * (self.raw(nm) - nd)
    }

    /// The group index `n - λ dn/dλ` at `nm` with the colour split scaled by `split`: how much slower than in empty
    /// space a flash travels.
    pub fn group_index(&self, nm: f64, split: f64) -> f64 {
        let h = 0.01;
        let dn = (self.index(nm + h, split) - self.index(nm - h, split)) / (2.0 * h);
        self.index(nm, split) - nm * dn
    }
}

/// The index curve of a named glass.
pub fn glass_curve(kind: Glass) -> IndexCurve {
    match kind {
        Glass::Crown => IndexCurve::Sellmeier {
            b: [1.039_612_12, 0.231_792_344, 1.010_469_45, 0.0],
            c: [0.006_000_698_67, 0.020_017_914_4, 103.560_653, 0.0],
        },
        Glass::Flint => IndexCurve::Sellmeier {
            b: [1.737_596_95, 0.313_747_346, 1.898_781_01, 0.0],
            c: [0.013_188_707, 0.062_306_814_2, 155.236_29, 0.0],
        },
        // Malitson (1965).
        Glass::FusedQuartz => IndexCurve::Sellmeier {
            b: [0.696_166_3, 0.407_942_6, 0.897_479_4, 0.0],
            c: [0.068_404_3 * 0.068_404_3, 0.116_241_4 * 0.116_241_4, 9.896_161 * 9.896_161, 0.0],
        },
        // PMMA, Sultanova et al. (2009).
        Glass::Acrylic => IndexCurve::Sellmeier { b: [1.1819, 0.0, 0.0, 0.0], c: [0.011_313, 0.0, 0.0, 0.0] },
        // Peter (1923).
        Glass::Diamond => {
            IndexCurve::Sellmeier { b: [0.3306, 4.3356, 0.0, 0.0], c: [0.1750 * 0.1750, 0.1060 * 0.1060, 0.0, 0.0] }
        }
        // Daimon and Masumura (2007), 20 °C.
        Glass::Water => IndexCurve::Sellmeier {
            b: [5.684_027_565e-1, 1.726_177_391e-1, 2.086_189_578e-2, 1.130_748_688e-1],
            c: [5.101_829_712e-3, 1.821_153_936e-2, 2.620_722_293e-2, 1.069_792_721e1],
        },
        Glass::Air => IndexCurve::Cauchy { a: 1.0, b: 0.0 },
        Glass::Custom { index, abbe } => cauchy_from_abbe(f64::from(index), f64::from(abbe)),
    }
}

/// The Cauchy curve with this index at the d line and this Abbe number `(n_d - 1) / (n_F - n_C)`.
pub fn cauchy_from_abbe(nd: f64, abbe: f64) -> IndexCurve {
    if abbe <= 0.0 || nd <= 1.0 {
        return IndexCurve::Cauchy { a: nd.max(1.0), b: 0.0 };
    }
    let spread = (nd - 1.0) / abbe; // n_F - n_C
    let inv = |nm: f64| 1.0 / (nm / 1000.0 * nm / 1000.0);
    let b = spread / (inv(F_LINE) - inv(C_LINE));
    IndexCurve::Cauchy { a: nd - b * inv(D_LINE), b }
}

/// Snell's law: the cosine of the angle of the passed light, or `None` for total internal reflection.
pub fn snell_cos(n1: f64, n2: f64, cos_i: f64) -> Option<f64> {
    let eta = n1 / n2;
    let sin2_t = eta * eta * (1.0 - cos_i * cos_i).max(0.0);
    (sin2_t <= 1.0).then(|| (1.0 - sin2_t).sqrt())
}

/// The exact Fresnel reflectances `(Rs, Rp)` for light going from index `n1` into `n2` at an angle whose cosine is
/// `cos_i` (`s`: polarised across the plane of incidence, here across the table; `p`: in it). Total internal
/// reflection gives `(1, 1)`.
pub fn fresnel(n1: f64, n2: f64, cos_i: f64) -> (f64, f64) {
    let cos_i = cos_i.abs().min(1.0);
    match snell_cos(n1, n2, cos_i) {
        None => (1.0, 1.0),
        Some(cos_t) => {
            let rs = (n1 * cos_i - n2 * cos_t) / (n1 * cos_i + n2 * cos_t);
            let rp = (n2 * cos_i - n1 * cos_t) / (n2 * cos_i + n1 * cos_t);
            (rs * rs, rp * rp)
        }
    }
}

/// The direction of light passed from `n1` into `n2` through a surface whose normal `n` faces the incoming light
/// (`dot(d, n) < 0`), or `None` for total internal reflection.
pub fn refract(d: [f64; 2], n: [f64; 2], n1: f64, n2: f64) -> Option<[f64; 2]> {
    let cos_i = -(d[0] * n[0] + d[1] * n[1]);
    let cos_t = snell_cos(n1, n2, cos_i)?;
    let eta = n1 / n2;
    let k = eta * cos_i - cos_t;
    Some([eta * d[0] + k * n[0], eta * d[1] + k * n[1]])
}

/// The mirror direction of `d` about a surface with normal `n`.
pub fn reflect(d: [f64; 2], n: [f64; 2]) -> [f64; 2] {
    let k = 2.0 * (d[0] * n[0] + d[1] * n[1]);
    [d[0] - k * n[0], d[1] - k * n[1]]
}

/// Aluminium's reflectance at normal incidence every 20 nm from 380 to 780 (Rakić 1995).
const ALUMINIUM: [f64; 21] = [
    0.9245, 0.9240, 0.9235, 0.9225, 0.9215, 0.9205, 0.9195, 0.9180, 0.9165, 0.9150, 0.9135, 0.9115, 0.9095, 0.9070,
    0.9040, 0.9000, 0.8950, 0.8890, 0.8810, 0.8720, 0.8660,
];
/// Gold's reflectance at normal incidence every 20 nm from 380 to 780 (Johnson and Christy 1972).
const GOLD: [f64; 21] = [
    0.370, 0.375, 0.380, 0.378, 0.375, 0.385, 0.430, 0.520, 0.650, 0.770, 0.850, 0.900, 0.925, 0.940, 0.950, 0.957,
    0.962, 0.966, 0.969, 0.972, 0.974,
];

/// A table every 20 nm from 380, read at `nm` (straight between entries).
fn every_20nm(table: &[f64; 21], nm: f64) -> f64 {
    let f = ((nm - 380.0) / 20.0).clamp(0.0, 20.0);
    let i = (f as usize).min(19);
    let t = f - i as f64;
    table[i] * (1.0 - t) + table[i + 1] * t
}

/// A metal's reflectance at `nm` (unpolarised; both polarisations alike near normal incidence, which is all the
/// engine uses).
pub fn metal_reflectance(metal: Metal, nm: f64) -> f64 {
    match metal {
        Metal::Aluminium => every_20nm(&ALUMINIUM, nm),
        Metal::Gold => every_20nm(&GOLD, nm),
        // Silver: about 0.90 in the near ultraviolet edge of the visible, 0.97 by 500 nm, 0.985 in the red.
        Metal::Silver => {
            let t = ((nm - 380.0) / 120.0).clamp(0.0, 1.0);
            let blue = 0.90 + 0.07 * (t * (2.0 - t));
            let red = ((nm - 500.0) / 280.0).clamp(0.0, 1.0) * 0.015;
            blue + red
        }
    }
}

/// The thickness the filter curves are for, metres (2 mm, a catalogue filter glass's).
pub const FILTER_THICKNESS: f64 = 0.002;

/// The share of light a 2 mm filter glass passes at `nm`: smooth curves shaped after common filter glasses (long-pass
/// edges for red, amber and yellow; bands for green, cyan, blue and violet; a notch for magenta), each passing at
/// most 0.9 (the glass's own surfaces are worked out by Fresnel, not here) and at least 0.0005.
pub fn filter_transmission(filter: Filter, nm: f64) -> f64 {
    // A smooth step from 0 to 1 across `at` over `width` nanometres.
    let edge = |at: f64, width: f64| 1.0 / (1.0 + (-(nm - at) / (width * 0.25)).exp());
    let band = |middle: f64, half: f64, soft: f64| edge(middle - half, soft) * (1.0 - edge(middle + half, soft));
    let pass = match filter {
        Filter::Red => edge(610.0, 25.0),
        Filter::Amber => edge(570.0, 30.0),
        Filter::Yellow => edge(500.0, 30.0),
        Filter::Green => band(530.0, 45.0, 40.0),
        Filter::Cyan => band(495.0, 75.0, 40.0),
        Filter::Blue => band(445.0, 50.0, 45.0) + 0.6 * edge(720.0, 40.0),
        Filter::Violet => band(410.0, 35.0, 30.0) + 0.5 * edge(700.0, 40.0),
        Filter::Magenta => 1.0 - 0.995 * band(540.0, 45.0, 35.0),
    };
    (0.9 * pass.clamp(0.0, 1.0)).max(0.0005)
}

/// How strongly coloured glass soaks up light at `nm`, per metre, at `depth` (1: the 2 mm filter's colour).
pub fn tint_absorption(filter: Filter, depth: f64, nm: f64) -> f64 {
    let t = filter_transmission(filter, nm) / 0.9;
    -t.max(1e-4).ln() / FILTER_THICKNESS * depth.max(0.0)
}
