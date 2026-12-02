//! Grains laid out by hand for the drawing's tests, its pinned picture and the look check (never
//! physics).

use bpe_water::{Layout, Solid, SolidField};
use glam::Vec2;

use super::{KindLook, Palette, SandLook};
use crate::grain::Grain;
use crate::kind::SandKind;
use crate::shape::ROUND;

/// A set: its kinds, its course, its grains and how it is drawn.
pub struct Set {
    pub kinds: Vec<SandKind>,
    pub field: SolidField,
    pub grains: Vec<Grain>,
    pub look: SandLook,
}

/// The screen's course (1,080 x 1,920 round the middle) with a shelf across the bottom.
pub fn course(cell: f32) -> SolidField {
    let layout = Layout::cover(Vec2::new(-560.0, -980.0), Vec2::new(560.0, 980.0), cell);
    let shelf = Solid::Line { a: Vec2::new(-500.0, 900.0), b: Vec2::new(500.0, 900.0), thickness: 24.0 };
    SolidField::build_least(layout, &[shelf], bpe_water::drops::LEAST_WALL * cell)
}

/// The grain sizes of the pinned picture's rows.
pub const SIZES: [f32; 6] = [1.0, 2.0, 3.0, 5.0, 18.0, 45.0];

/// Rows of 1, 2, 3, 5, 18 and 45 px grains, a band of each palette across (one kind a palette,
/// jagged so the big ones are rocks), with sizes, shapes, angles and levels varied by place.
pub fn grains() -> Set {
    let kinds: Vec<SandKind> =
        Palette::ALL.iter().map(|_| SandKind { size: 18.0, mix: 1.0, corners: 0.7, ..SandKind::default() }).collect();
    let mut grains = Vec::new();
    let band = 1000.0 / Palette::ALL.len() as f32;
    for (k, _) in Palette::ALL.iter().enumerate() {
        let x0 = -500.0 + band * k as f32;
        let mut y = -880.0;
        for (row, &size) in SIZES.iter().enumerate() {
            let gap = (size * 1.15).max(1.5);
            let rows = ((60.0 / gap).ceil() as usize).clamp(1, 12);
            for r in 0..rows {
                let across = ((band - 10.0) / gap).floor() as usize;
                for c in 0..across {
                    let n = (row * 7919 + r * 131 + c) as u32;
                    let shape = if size < crate::numbers::ROUND_BELOW { ROUND } else { (n % 32) as u8 };
                    grains.push(Grain {
                        at: Vec2::new(x0 + 5.0 + gap * (c as f32 + 0.5) + 0.37 * (r % 2) as f32, y + gap * r as f32),
                        vel: Vec2::ZERO,
                        angle: n as f32 * 0.7,
                        spin: 0.0,
                        size,
                        kind: k as u8,
                        shape,
                        level: (c * 64 / across.max(1)) as u16,
                    });
                }
            }
            y += gap * rows as f32 + 30.0;
        }
    }
    let look = SandLook {
        back: Palette::Natural.back(),
        solid: super::palette::solid(Palette::Natural),
        kinds: Palette::ALL.iter().map(|&palette| KindLook { palette }).collect(),
    };
    Set { kinds, field: course(6.0), grains, look }
}
