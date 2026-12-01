//! Deep water (part C2, spec section 6): the grid's one-sided pressure underneath, so a pool keeps
//! its height. Each step of a frame that runs it, the sorted drops are gathered onto the layout's
//! cells, the pressure is solved from the one the step before kept (the grid core's multigrid, now
//! in `shaders/deep.wgsl`), and every drop deeper than `deep_d` takes the pressure's change of speed
//! on the place it would reach. The cells' buffers and the pressure's ladder live here, in tiles
//! (part 9a, [`super::tiles`]); the passes are encoded into the frame by [`super::Water`].

use super::buffers::storage;
use super::tiles::{LEVEL_AT, SLOT_CELLS, TILE, TILE_CELLS, TILED_LEVELS};
use crate::solid::Layout;

/// The most levels the pressure's ladder has.
pub const MOST_LEVELS: usize = 12;
/// The pressure passes' numbers (two a level: twice the level, plus the colour).
pub(super) const TICKS: u32 = 2 * MOST_LEVELS as u32;
/// Words a cell in the sums (`SUMS` in deep.wgsl).
const SUMS: u64 = 8;

/// The pressure's levels for a grid of `cols` x `rows` nodes: (where it starts, columns, rows, 0),
/// each half the one before each way, down to a handful of cells.
pub fn levels(cols: u32, rows: u32) -> Vec<[u32; 4]> {
    let mut out = vec![[0, cols, rows, 0]];
    while out.len() < MOST_LEVELS {
        let [at, c, r, _] = out[out.len() - 1];
        if c.min(r) <= 4 {
            break;
        }
        out.push([at + c * r, c.div_ceil(2), r.div_ceil(2), 0]);
    }
    out
}

/// A body's cells for its deep water, in tiles ([`super::tiles`]): `room` slots of [`TILE_CELLS`]
/// cells in each per-cell buffer, and on the pressure's ladder the coarse levels' grids first (the
/// levels from [`TILED_LEVELS`] up, over the whole course), then `room` slots of [`SLOT_CELLS`].
pub(super) struct Deep {
    pub(super) levels: Vec<[u32; 4]>,
    /// The coarse levels' cells (where the slots start on the ladder), and the slots there is room
    /// for.
    pub(super) dense: u32,
    pub(super) room: u32,
    /// The drops' sums (whole numbers), cleared by the across pass for the next step.
    pub(super) sums: wgpu::Buffer,
    /// The solids by cell, worked out as a tile is made and where parts move.
    pub(super) wallc: wgpu::Buffer,
    /// The pressure and its ladder: part of the body's state (the sweeps start from it).
    pub(super) cellp: wgpu::Buffer,
    pub(super) coef: wgpu::Buffer,
    /// How full each cell is and then its depth share; how far down its column it is to a cell that
    /// is not full.
    pub(super) dfa: wgpu::Buffer,
    pub(super) dfb: wgpu::Buffer,
    /// When the liquids' weights differ, each cell's mass and volume at its middle (written each
    /// step before the push reads them).
    pub(super) mass: wgpu::Buffer,
    /// The cells deep at a frame's last step.
    pub(super) count: wgpu::Buffer,
    /// The liquid, and the liquid times its drops' fullness, of the cells where the drops-only
    /// water meets the deep water this step (fixed point; emptied by each step's cells pass).
    pub(super) rest: wgpu::Buffer,
}

impl Deep {
    pub(super) fn new(device: &wgpu::Device, layout: &Layout, room: u32) -> Deep {
        let levels = levels(layout.cols, layout.rows);
        let dense = levels.iter().skip(TILED_LEVELS).map(|l| l[1] * l[2]).sum::<u32>();
        let cells = u64::from(room) * u64::from(TILE_CELLS);
        let ladder = u64::from(dense) + u64::from(room) * u64::from(SLOT_CELLS);
        Deep {
            levels,
            dense,
            room,
            sums: storage(device, "water deep sums", cells * SUMS * 4),
            wallc: storage(device, "water deep solids", cells * 16),
            cellp: storage(device, "water deep pressure", ladder * 16),
            coef: storage(device, "water deep faces", ladder * 16),
            dfa: storage(device, "water deep fill", cells * 4),
            dfb: storage(device, "water deep column", cells * 4),
            mass: storage(device, "water deep mass", cells * 8),
            count: storage(device, "water deep count", 4),
            rest: storage(device, "water deep rest", 16),
        }
    }

    /// The levels as the frame's numbers hold them: on a tiled level where it starts within a slot,
    /// on a coarse one where it starts among the coarse levels' grids.
    pub(super) fn ladder(&self) -> [[u32; 4]; MOST_LEVELS] {
        let mut lv = [[0u32; 4]; MOST_LEVELS];
        let mut at = 0;
        for (level, l) in self.levels.iter().enumerate() {
            let start = if level < TILED_LEVELS {
                LEVEL_AT[level]
            } else {
                let here = at;
                at += l[1] * l[2];
                here
            };
            lv[level] = [start, l[1], l[2], 0];
        }
        lv
    }

    /// The workgroups (of 256) a pass over `level`'s cells takes with `live` tiles live.
    pub(super) fn groups(&self, level: usize, live: u32) -> u32 {
        let cells = if level < TILED_LEVELS {
            let side = TILE >> level;
            live * side * side
        } else {
            let [_, c, r, _] = self.levels[level];
            c * r
        };
        cells.div_ceil(256)
    }

    /// A deep part with room for `room` slots holding all this one does (the slots keep their
    /// places).
    pub(super) fn grown(
        &self,
        device: &wgpu::Device,
        layout: &Layout,
        room: u32,
        encoder: &mut wgpu::CommandEncoder,
    ) -> Deep {
        let bigger = Deep::new(device, layout, room.max(self.room));
        for (from, to) in [
            (&self.sums, &bigger.sums),
            (&self.wallc, &bigger.wallc),
            (&self.cellp, &bigger.cellp),
            (&self.coef, &bigger.coef),
            (&self.dfa, &bigger.dfa),
            (&self.dfb, &bigger.dfb),
            (&self.mass, &bigger.mass),
        ] {
            encoder.copy_buffer_to_buffer(from, 0, to, 0, from.size().min(to.size()));
        }
        bigger
    }

    /// Copies what this body keeps from step to step (the pressure, the solids by cell and the
    /// depth share) into `to`, made on the same layout with at least this one's room.
    pub(super) fn copy_kept(&self, encoder: &mut wgpu::CommandEncoder, to: &Deep) {
        encoder.copy_buffer_to_buffer(&self.cellp, 0, &to.cellp, 0, self.cellp.size().min(to.cellp.size()));
        encoder.copy_buffer_to_buffer(&self.wallc, 0, &to.wallc, 0, self.wallc.size().min(to.wallc.size()));
        // (The depth share too: a frame that only measures the deep part reads the last frame's on
        // every step before its last, for where trapped air bursts.)
        encoder.copy_buffer_to_buffer(&self.dfa, 0, &to.dfa, 0, self.dfa.size().min(to.dfa.size()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_halve_down_to_a_handful() {
        let l = levels(100, 60);
        assert_eq!(l[0], [0, 100, 60, 0]);
        assert_eq!(l[1], [6000, 50, 30, 0]);
        assert!(l.last().is_some_and(|[_, c, r, _]| (*c).min(*r) <= 4));
        assert_eq!(levels(4, 100).len(), 1, "a grid a handful wide has one level");
        assert!(levels(4000, 4000).len() <= MOST_LEVELS);
    }

    #[test]
    fn a_tiled_level_starts_within_a_slot_and_a_coarse_one_among_the_grids() {
        // (Every level at most a tile's worth halved: the tiled levels' cells of a slot are 1365.)
        assert_eq!(LEVEL_AT[5] + 1, SLOT_CELLS);
        for l in 1..TILED_LEVELS {
            let side = TILE >> (l - 1);
            assert_eq!(LEVEL_AT[l], LEVEL_AT[l - 1] + side * side);
        }
        let l = levels(3000, 3000);
        assert!(l.len() > TILED_LEVELS);
        // (A level's cell (x, y) lies in tile (x >> (5 - level), y >> (5 - level)): its dims are the
        // course's halved and rounded up, as the tiles' are.)
        for (level, [_, c, r, _]) in l.iter().enumerate().take(TILED_LEVELS) {
            assert_eq!(*c, 3000u32.div_ceil(1 << level));
            assert_eq!(*r, 3000u32.div_ceil(1 << level));
        }
    }
}
