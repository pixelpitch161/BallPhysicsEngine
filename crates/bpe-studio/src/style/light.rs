//! The Light stage's own colours: what the probe's spectrum bar paints each wavelength (Light mode part 3).

use eframe::egui::Color32;

/// The colour light of `nm` nanometres looks: the eye's response to it in linear sRGB, scaled so its brightest
/// channel is full (a little dimmer at the deep violet and deep red ends, which the eye barely sees).
pub fn wavelength(nm: f32) -> Color32 {
    use bpe_light::optics::cie::{XYZ_TO_RGB, mat3, xyz_bar};
    let rgb = mat3(XYZ_TO_RGB, xyz_bar(f64::from(nm))).map(|c| c.max(0.0));
    let top = rgb.iter().copied().fold(1e-9, f64::max);
    let bright = if (420.0..=680.0).contains(&nm) { 1.0 } else { 0.7 };
    let channel = |c: f64| {
        let linear = (c / top * bright).clamp(0.0, 1.0);
        let srgb = if linear <= 0.003_130_8 { linear * 12.92 } else { 1.055 * linear.powf(1.0 / 2.4) - 0.055 };
        (srgb * 255.0).round() as u8
    };
    Color32::from_rgb(channel(rgb[0]), channel(rgb[1]), channel(rgb[2]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wavelengths_show_their_colours() {
        let red = wavelength(650.0);
        assert!(red.r() > 200 && red.g() < 80 && red.b() < 60, "{red:?}");
        let green = wavelength(530.0);
        assert!(green.g() > 200 && green.r() < green.g(), "{green:?}");
        let blue = wavelength(460.0);
        assert!(blue.b() > 150 && blue.b() > blue.r(), "{blue:?}");
        let violet = wavelength(390.0);
        assert!(violet.b() > 60, "a dim end still shows: {violet:?}");
    }
}
