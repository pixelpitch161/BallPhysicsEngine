//! The optics against the textbook (spec section 10, "Optics tests").

use bpe_light::optics::spectrum::SpectrumTable;
use bpe_light::optics::{self, C_LINE, D_LINE, F_LINE, cie};
use bpe_light::{Glass, Spectrum};

fn n(kind: Glass, nm: f64) -> f64 {
    optics::glass_curve(kind).index(nm, 1.0)
}

#[test]
fn crown_flint_and_water_match_their_data() {
    assert!((n(Glass::Crown, D_LINE) - 1.5168).abs() < 2e-4);
    assert!((n(Glass::Crown, F_LINE) - 1.5224).abs() < 2e-4);
    assert!((n(Glass::Crown, C_LINE) - 1.5143).abs() < 2e-4);
    assert!((n(Glass::Flint, D_LINE) - 1.7847).abs() < 3e-4);
    assert!((n(Glass::Water, 589.3) - 1.3330).abs() < 5e-4);
    assert_eq!(n(Glass::Air, 400.0), 1.0);
    let custom = Glass::Custom { index: 1.6, abbe: 40.0 };
    assert!((n(custom, D_LINE) - 1.6).abs() < 1e-6);
    let abbe = (n(custom, D_LINE) - 1.0) / (n(custom, F_LINE) - n(custom, C_LINE));
    assert!((abbe - 40.0).abs() < 0.5, "abbe {abbe}");
}

#[test]
fn colour_split_scales_the_spread() {
    let c = optics::glass_curve(Glass::Flint);
    for nm in [400.0, 500.0, 700.0] {
        assert_eq!(c.index(nm, 0.0), c.index(D_LINE, 1.0));
    }
    let spread = |s| c.index(F_LINE, s) - c.index(C_LINE, s);
    assert!((spread(2.0) - 2.0 * spread(1.0)).abs() < 1e-12);
}

#[test]
fn fresnel_textbook_values() {
    let (rs, rp) = optics::fresnel(1.0, 1.5, 1.0);
    assert!((rs - 0.04).abs() < 1e-6 && (rp - 0.04).abs() < 1e-6);
    let brewster = 1.5f64.atan();
    let (_, rp) = optics::fresnel(1.0, 1.5, brewster.cos());
    assert!(rp < 1e-9, "rp at Brewster {rp}");
    let (rs, rp) = optics::fresnel(1.0, 1.5, 60f64.to_radians().cos());
    assert!((rs - 0.176_57).abs() < 1e-4 && (rp - 0.001_80).abs() < 1e-4, "{rs} {rp}");
    let critical = (1.0f64 / 1.5).asin();
    assert_eq!(optics::fresnel(1.5, 1.0, (critical + 0.01).cos()), (1.0, 1.0));
    let (rs, _) = optics::fresnel(1.5, 1.0, (critical - 0.01).cos());
    assert!(rs < 1.0);
}

#[test]
fn snell_bends_by_the_ratio() {
    let a = 30f64.to_radians();
    let d = [a.sin(), -a.cos()];
    let t = optics::refract(d, [0.0, 1.0], 1.0, 1.5).unwrap();
    let want = (a.sin() / 1.5).asin();
    assert!((t[0].atan2(-t[1]) - want).abs() < 1e-12);
    assert_eq!(optics::refract(d, [0.0, 1.0], 1.33, 1.33).unwrap(), d);
}

#[test]
fn group_index_of_crown() {
    let c = optics::glass_curve(Glass::Crown);
    let ng = c.group_index(D_LINE, 1.0);
    assert!((ng - 1.5414).abs() < 1e-3, "group index {ng}");
    // A flash crosses 10 cm of crown in 0.1 n_g / c nanoseconds.
    let ns = 0.1 * ng / optics::C_M_PER_NS;
    assert!((ns - 0.514).abs() < 0.002);
}

#[test]
fn daylight_is_white() {
    let (x, y) = cie::chromaticity(cie::spectrum_xyz(cie::d65));
    assert!((x - 0.3127).abs() < 0.004 && (y - 0.3290).abs() < 0.004, "D65 at ({x}, {y})");
    // Four lanes of daylight at any offset sum close to the same white.
    let table = SpectrumTable::new(&Spectrum::Daylight);
    for offset in [0.0, 0.37, 0.9] {
        let lanes = table.lanes(offset);
        let mut xyz = [0.0; 3];
        for l in lanes {
            let b = cie::xyz_bar(l);
            for k in 0..3 {
                xyz[k] += b[k];
            }
        }
        let (lx, ly) = cie::chromaticity(xyz);
        assert!((lx - x).abs() < 0.06 && (ly - y).abs() < 0.06, "offset {offset}: ({lx}, {ly})");
    }
    // And many samples of four lanes match it closely.
    let mut xyz = [0.0; 3];
    for i in 0..64 {
        for l in table.lanes((f64::from(i) + 0.5) / 64.0) {
            let b = cie::xyz_bar(l);
            for k in 0..3 {
                xyz[k] += b[k];
            }
        }
    }
    let (lx, ly) = cie::chromaticity(xyz);
    assert!((lx - x).abs() < 0.002 && (ly - y).abs() < 0.002, "({lx}, {ly}) vs ({x}, {y})");
    // Screen white.
    let wb = cie::white_balance();
    let w = cie::spectrum_xyz(cie::d65);
    let rgb = cie::mat3(cie::XYZ_TO_RGB, [w[0] / w[1], 1.0, w[2] / w[1]]);
    for k in 0..3 {
        assert!((rgb[k] * wb[k] - 1.0).abs() < 1e-12);
    }
}

#[test]
fn spectrum_lanes_follow_the_spectrum() {
    let laser = SpectrumTable::new(&Spectrum::Lines(vec![532.0]));
    assert_eq!(laser.lanes(0.3), [532.0; 4]);
    let two = SpectrumTable::new(&Spectrum::Lines(vec![450.0, 638.0]));
    assert_eq!(two.lanes(0.1), [450.0, 450.0, 638.0, 638.0]);
    let mean = |k: f32| {
        let t = SpectrumTable::new(&Spectrum::Blackbody(k));
        (0..32).flat_map(|i| t.lanes((f64::from(i) + 0.5) / 32.0)).sum::<f64>() / 128.0
    };
    assert!(mean(1900.0) > mean(6500.0) + 30.0);
}
