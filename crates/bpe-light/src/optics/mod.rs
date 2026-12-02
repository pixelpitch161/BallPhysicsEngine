//! Real optics on the processor, in double precision: index curves over wavelength, group index, Snell's law and the
//! exact Fresnel equations for both polarisations. The card's program has its own copy of the same formulas; the
//! tests compare the two (`tests/probe.rs`).

pub mod cie;
pub mod spectrum;

use crate::scene::{Glass, Metal};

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

/// A metal's reflectance at `nm` (unpolarised; both polarisations alike near normal incidence, which is all part 1
/// needs).
pub fn metal_reflectance(metal: Metal, nm: f64) -> f64 {
    match metal {
        // Silver: about 0.90 in the near ultraviolet edge of the visible, 0.97 by 500 nm, 0.985 in the red.
        Metal::Silver => {
            let t = ((nm - 380.0) / 120.0).clamp(0.0, 1.0);
            let blue = 0.90 + 0.07 * (t * (2.0 - t));
            let red = ((nm - 500.0) / 280.0).clamp(0.0, 1.0) * 0.015;
            blue + red
        }
    }
}
