//! The eye's colour curves and daylight.
//!
//! The CIE 1931 2° colour matching functions as Wyman, Sloan and Shirley's piecewise-Gaussian fit ("Simple Analytic
//! Approximations to the CIE XYZ Color Matching Functions", JCGT 2013), which follows the tabulated curves to within
//! about 1% of their peak, and the CIE D65 daylight table. Screen colours are worked out against the D65 white these
//! curves give, so a daylight beam is exactly white on screen.

/// A two-sided Gaussian lobe.
fn lobe(x: f64, mu: f64, s1: f64, s2: f64) -> f64 {
    let s = if x < mu { s1 } else { s2 };
    let t = (x - mu) / s;
    (-0.5 * t * t).exp()
}

/// CIE 1931 2° x̄, ȳ, z̄ at `nm` nanometres.
pub fn xyz_bar(nm: f64) -> [f64; 3] {
    let x =
        1.056 * lobe(nm, 599.8, 37.9, 31.0) + 0.362 * lobe(nm, 442.0, 16.0, 26.7) - 0.065 * lobe(nm, 501.1, 20.4, 26.2);
    let y = 0.821 * lobe(nm, 568.8, 46.9, 40.5) + 0.286 * lobe(nm, 530.9, 16.3, 31.1);
    let z = 1.217 * lobe(nm, 437.0, 11.8, 36.0) + 0.681 * lobe(nm, 459.0, 26.0, 13.8);
    // The fit dips a hair below zero near 500 nm; the card's sums are whole numbers and can't take less than nothing.
    [x.max(0.0), y, z]
}

/// CIE D65 relative power from 380 to 780 nm every 10 nm.
const D65_10NM: [f64; 41] = [
    49.9755, 54.6482, 82.7549, 91.486, 93.4318, 86.6823, 104.865, 117.008, 117.812, 114.861, 115.923, 108.811, 109.354,
    107.802, 104.790, 107.689, 104.405, 104.046, 100.000, 96.3342, 95.788, 88.6856, 90.0062, 89.5991, 87.6987, 83.6992,
    83.6992, 80.2146, 80.2477, 82.2778, 78.2842, 69.7213, 71.6091, 74.349, 61.604, 69.8856, 75.087, 63.5927, 46.4182,
    66.8054, 63.3828,
];

/// D65's relative power at `nm` (linear between the table's rows; 0 outside 380..780).
pub fn d65(nm: f64) -> f64 {
    if !(380.0..=780.0).contains(&nm) {
        return 0.0;
    }
    let f = (nm - 380.0) / 10.0;
    let i = (f.floor() as usize).min(39);
    let t = f - i as f64;
    D65_10NM[i] * (1.0 - t) + D65_10NM[i + 1] * t
}

/// Planck's law at `nm` for a body at `kelvin` (relative).
pub fn blackbody(nm: f64, kelvin: f64) -> f64 {
    let l = nm * 1e-9;
    let c2 = 1.438_776_877e-2; // m·K
    1.0 / (l.powi(5) * ((c2 / (l * kelvin.max(100.0))).exp() - 1.0))
}

/// The XYZ of a spectrum `s(nm)`, summed every nanometre from 380 to 780.
pub fn spectrum_xyz(s: impl Fn(f64) -> f64) -> [f64; 3] {
    let mut out = [0.0; 3];
    for i in 0..=400 {
        let nm = 380.0 + f64::from(i);
        let w = s(nm);
        let b = xyz_bar(nm);
        for k in 0..3 {
            out[k] += w * b[k];
        }
    }
    out
}

/// Chromaticity `(x, y)` of an XYZ.
pub fn chromaticity(xyz: [f64; 3]) -> (f64, f64) {
    let s = xyz[0] + xyz[1] + xyz[2];
    if s <= 0.0 { (0.0, 0.0) } else { (xyz[0] / s, xyz[1] / s) }
}

/// XYZ (D65 white) to linear Rec.709 / sRGB.
pub const XYZ_TO_RGB: [[f64; 3]; 3] = [
    [3.240_454_2, -1.537_138_5, -0.498_531_4],
    [-0.969_266_0, 1.876_010_8, 0.041_556_0],
    [0.055_643_4, -0.204_025_9, 1.057_225_2],
];

/// The per-channel gains that make the D65 these curves give exactly `(1, 1, 1)` after [`XYZ_TO_RGB`], for a D65 of
/// luminance 1.
pub fn white_balance() -> [f64; 3] {
    let w = spectrum_xyz(d65);
    let w = [w[0] / w[1], 1.0, w[2] / w[1]];
    let rgb = mat3(XYZ_TO_RGB, w);
    [1.0 / rgb[0], 1.0 / rgb[1], 1.0 / rgb[2]]
}

/// `m · v`.
pub fn mat3(m: [[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    ]
}

/// The scale that makes a spectrum sampled by its own inverse CDF add up to luminance 1 per unit of light: one unit
/// of light carried at wavelength λ adds `xyz_bar(λ) * LUMA_SCALE` (ȳ's mean over D65 is about 0.5 of its peak; this
/// keeps a daylight path's Y equal to its energy).
pub fn luma_scale() -> f64 {
    let w = spectrum_xyz(d65);
    let total: f64 = (0..=400).map(|i| d65(380.0 + f64::from(i))).sum();
    total / w[1]
}
