//! Grids by size level (the plan's "How the engine differs", item 4).
//!
//! A grain's reach is its shape's reach times its size. Its level is `floor(log2(reach /
//! reach_min))`, clamped to 0..=4, and level `L`'s cell is `4.5 · reach_min · 2^L` (the plan's 4
//! with room for the touch tolerance; the top level's is at least 2.25 times the furthest reach), so
//! two grains of one level that touch are always in neighbouring cells. Bins are hashed from
//! (level, cell) into a table sized from the grains, not the course: the work of a grid follows
//! the grains, and since an entry is taken only when its level and cell are the ones visited, the
//! visiting order (and so every sum) is the same whatever the table's size.

use crate::kind::SandKind;
use crate::numbers::ROUND_BELOW;
use crate::shape::Shapes;

/// The levels in use.
pub const LEVELS: usize = 5;

/// A body's levels: the smallest reach, each level's cell, and the levels its kinds can use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    pub reach_min: f32,
    pub cells: [f32; LEVELS],
    /// Bit `L`: level `L` is in use.
    pub used: u32,
}

/// The least and furthest reach (pixels) a kind's grains can have.
pub fn reach_range(kind: &SandKind, shapes: &Shapes) -> (f32, f32) {
    let (lo, hi) = (kind.smallest(), kind.largest());
    let mut least = shapes.least_reach(lo) * lo;
    let mut most = shapes.most_reach(hi) * hi;
    // Round under ROUND_BELOW, shapes over it: either side of it may hold the least or the most.
    if lo < ROUND_BELOW && hi >= ROUND_BELOW {
        least = least.min(shapes.least_reach(ROUND_BELOW) * ROUND_BELOW);
        most = most.max(shapes.round().reach * ROUND_BELOW);
    }
    (least, most)
}

impl Levels {
    pub fn of(kinds: &[SandKind], shapes: &[Shapes]) -> Levels {
        let ranges: Vec<(f32, f32)> = kinds.iter().zip(shapes).map(|(k, s)| reach_range(k, s)).collect();
        let reach_min = ranges.iter().map(|r| r.0).fold(f32::INFINITY, f32::min).clamp(0.25, 1.0e4);
        let most = ranges.iter().map(|r| r.1).fold(reach_min, f32::max);
        let mut cells = [0.0; LEVELS];
        for (l, cell) in cells.iter_mut().enumerate() {
            *cell = 4.5 * reach_min * (1u32 << l) as f32;
        }
        cells[LEVELS - 1] = cells[LEVELS - 1].max(2.25 * most);
        let mut levels = Levels { reach_min, cells, used: 0 };
        for (lo, hi) in ranges {
            for l in levels.level(lo)..=levels.level(hi) {
                levels.used |= 1 << l;
            }
        }
        if levels.used == 0 {
            levels.used = 1;
        }
        levels
    }

    /// The level of a grain of `reach` pixels.
    pub fn level(&self, reach: f32) -> u32 {
        let mut l = 0;
        while l + 1 < LEVELS as u32 && reach >= self.reach_min * (2u32 << l) as f32 {
            l += 1;
        }
        l
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kind::Preset;

    #[test]
    fn one_kind_of_round_sand_uses_one_level() {
        let k = SandKind::preset(Preset::BeachSand);
        let l = Levels::of(&[k], &[Shapes::make(&k)]);
        assert_eq!(l.used, 1);
        assert!((l.reach_min - 0.5 * k.smallest()).abs() < 1e-4);
    }

    #[test]
    fn touching_grains_of_a_level_are_in_neighbouring_cells() {
        let kinds = [SandKind::preset(Preset::ExtremelyFine), SandKind::preset(Preset::Rocky)];
        let shapes: Vec<Shapes> = kinds.iter().map(Shapes::make).collect();
        let l = Levels::of(&kinds, &shapes);
        for reach in [0.5f32, 0.9, 1.3, 2.0, 7.9, 8.0, 25.0, 30.0] {
            let lv = l.level(reach) as usize;
            assert!(2.0 * reach * 1.04 < l.cells[lv], "{reach} in level {lv} of {:?}", l.cells);
        }
        assert!(l.used & 1 != 0 && l.used & 16 != 0);
    }
}
