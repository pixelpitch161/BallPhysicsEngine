//! The sand's colours (the Sand Feel sketch's, `page3.src.html`): Natural picks a sand tone for
//! grains under 10 px and a stone tone above, by serial; a palette is a loop of eight stops spread
//! over 64 colour levels, and a grain takes the colour of its level.

/// A Sand's colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Palette {
    #[default]
    Natural,
    DesertDusk,
    Rainbow,
    Ocean,
    Candy,
    Earth,
}

/// The palettes' levels.
pub const LEVELS: usize = 64;
/// The sketch's per-grain shades, by serial (`serial & 3`).
pub const SHADES: [f32; 4] = [0.84, 0.93, 1.0, 1.08];
/// Natural grains at least this big (px) take stone tones.
pub const STONE_FROM: f32 = 10.0;

const fn hex(v: u32) -> [u8; 3] {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

pub const SAND_TONES: [[u8; 3]; 7] =
    [hex(0xd9be92), hex(0xcdaf7f), hex(0xe3caa0), hex(0xc6a06e), hex(0xbb9465), hex(0xdcc4a2), hex(0xd2b48a)];
pub const STONE_TONES: [[u8; 3]; 8] = [
    hex(0x948b80),
    hex(0xa99f92),
    hex(0x736b62),
    hex(0xb5a790),
    hex(0x82786a),
    hex(0x9d8d77),
    hex(0x635d56),
    hex(0xc0b29b),
];

impl Palette {
    pub const ALL: [Palette; 6] =
        [Palette::Natural, Palette::DesertDusk, Palette::Rainbow, Palette::Ocean, Palette::Candy, Palette::Earth];

    /// The palette's eight stops (none for Natural).
    pub fn stops(self) -> Option<[[u8; 3]; 8]> {
        let s = |v: [u32; 8]| Some(v.map(hex));
        match self {
            Palette::Natural => None,
            Palette::DesertDusk => s([0xf3d9a4, 0xe9a85b, 0xd2693c, 0x9c3f4f, 0x5b3a6b, 0x2f3f6e, 0x5f86a8, 0xe7c9a0]),
            Palette::Rainbow => s([0xff4d4d, 0xffa23a, 0xffe14a, 0x5fd35f, 0x38c6e0, 0x5a6cff, 0xb05cff, 0xff4dc4]),
            Palette::Ocean => s([0xe9f7f7, 0x9fe3e0, 0x3fb8c9, 0x1f7fa8, 0x18467a, 0x2b2f63, 0x4a8fb0, 0xc4ecea]),
            Palette::Candy => s([0xffb3c7, 0xffd6a5, 0xfdffb6, 0xcaffbf, 0x9bf6ff, 0xa0c4ff, 0xbdb2ff, 0xffc6ff]),
            Palette::Earth => s([0xf1dfb8, 0xdcb57c, 0xc4874c, 0x9c5a35, 0x6e3b2a, 0x9c5a35, 0xc4874c, 0xdcb57c]),
        }
    }

    /// The back colour the sketch shows it on (sRGB, 0 to 1).
    pub fn back(self) -> [f32; 3] {
        let c = match self {
            Palette::Natural => hex(0x141216),
            Palette::DesertDusk => hex(0x0f1016),
            Palette::Rainbow => hex(0x0b0b10),
            Palette::Ocean => hex(0x060c14),
            Palette::Candy => hex(0x25202e),
            Palette::Earth => hex(0x101014),
        };
        unit(c)
    }

    /// The palette's 64 levels (sRGB, 0 to 255), the sketch's `lut`.
    pub fn table(self) -> Option<[[f32; 3]; LEVELS]> {
        let st = self.stops()?;
        let mut out = [[0.0; 3]; LEVELS];
        for (k, o) in out.iter_mut().enumerate() {
            let u = k as f32 / LEVELS as f32 * st.len() as f32;
            let a = u.floor() as usize % st.len();
            let b = (a + 1) % st.len();
            let f = u - u.floor();
            for c in 0..3 {
                o[c] = f32::from(st[a][c]) + (f32::from(st[b][c]) - f32::from(st[a][c])) * f;
            }
        }
        Some(out)
    }
}

fn unit(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| f32::from(v) / 255.0)
}

/// The solid's colour on a palette's back (the sketch's walls: `#4b4850` on Natural, white at 22 %
/// over the back otherwise).
pub fn solid(palette: Palette) -> [f32; 3] {
    match palette {
        Palette::Natural => unit(hex(0x4b4850)),
        p => p.back().map(|b| b + (1.0 - b) * 0.22),
    }
}

/// A grain's colour (sRGB, 0 to 1) before its shade: Natural by serial and size, a palette by level.
pub fn colour(palette: Palette, level: u16, serial: u32, size: f32) -> [f32; 3] {
    match palette.table() {
        None => {
            let pick = serial.wrapping_mul(2_654_435_761);
            let c = if size >= STONE_FROM {
                STONE_TONES[(pick % STONE_TONES.len() as u32) as usize]
            } else {
                SAND_TONES[(pick % SAND_TONES.len() as u32) as usize]
            };
            unit(c)
        }
        Some(t) => t[usize::from(level) % LEVELS].map(|v| v / 255.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_run_round_the_stops() {
        let t = Palette::Rainbow.table().unwrap();
        assert_eq!(t[0], [255.0, 77.0, 77.0]);
        assert_eq!(t[8], [255.0, 162.0, 58.0]);
        assert_eq!(colour(Palette::Rainbow, 64 + 8, 0, 3.0), [255.0 / 255.0, 162.0 / 255.0, 58.0 / 255.0]);
        assert_eq!(colour(Palette::Natural, 0, 0, 3.0), unit(SAND_TONES[0]));
        assert_eq!(colour(Palette::Natural, 0, 1, 12.0), unit(STONE_TONES[(2_654_435_761u32 % 8) as usize]));
    }
}
