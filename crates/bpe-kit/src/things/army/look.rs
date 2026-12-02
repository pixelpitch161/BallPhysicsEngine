//! How an Army scene looks, the sketch's colours and sizes: grass with soft patches, fighters as
//! clean marks in their side's colour, arrows as short streaks, the fallen as flat darker marks
//! that fade. Colours are sRGB with straight alpha; [`linear`] turns one into what a sprite takes.
//! The editor's stage paints its aids (the ghost, the squads' words) in these same colours.

use bpe_army::Side;

/// An sRGB colour with straight alpha, 0 to 255 each.
pub type Rgba = [u8; 4];

/// The grass at the top of the field and at its bottom.
pub const GROUND_TOP: Rgba = [0x44, 0x57, 0x3a, 0xff];
pub const GROUND_BOTTOM: Rgba = [0x34, 0x45, 0x2b, 0xff];
/// The ground's patches: lighter and darker grass.
pub const PATCH_LIGHT: Rgba = [170, 190, 120, 26];
pub const PATCH_DARK: Rgba = [20, 35, 18, 36];

/// A side's colours: its fighters, a lighter one for words and outlines, a darker one for the
/// fallen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SideLook {
    pub main: Rgba,
    pub lite: Rgba,
    pub dark: Rgba,
}

pub const BLUE: SideLook =
    SideLook { main: [0x3d, 0x6b, 0xff, 0xff], lite: [0xa9, 0xbc, 0xff, 0xff], dark: [0x1a, 0x2a, 0x66, 0xff] };
pub const RED: SideLook =
    SideLook { main: [0xe0, 0x40, 0x2a, 0xff], lite: [0xff, 0xb2, 0xa3, 0xff], dark: [0x5e, 0x19, 0x0f, 0xff] };

/// A side's colours.
pub fn side_look(side: Side) -> SideLook {
    match side {
        Side::Blue => BLUE,
        Side::Red => RED,
    }
}

/// A rider's horse, a spear, a bow, an arrow.
pub const HORSE: Rgba = [0x6b, 0x4a, 0x2e, 0xff];
pub const SPEAR: Rgba = [0xd8, 0xd2, 0xc0, 0xff];
pub const BOW: Rgba = [0xd8, 0xc4, 0x9a, 0xff];
pub const ARROW: Rgba = [0xef, 0xe6, 0xc8, 0xff];
/// A fighter's and an arrow's shadow, and the light on a fighter's top.
pub const SHADOW: Rgba = [0, 0, 0, 77];
pub const HIGHLIGHT: Rgba = [0xff, 0xff, 0xff, 61];

/// How long the fallen take to fade away, in seconds, and how strong they start.
pub const FALLEN_FADE: f32 = 20.0;
pub const FALLEN_ALPHA: f32 = 0.8;

/// A colour as a sprite takes it: linear light, straight alpha.
pub fn linear(c: Rgba) -> [f32; 4] {
    bpe_core::Color { r: c[0], g: c[1], b: c[2], a: c[3] }.to_linear()
}
