//! Trapped air (part 2c): what the card finds under the water each frame and fills with air drops
//! (`shaders/air.wgsl`). The cells' and the blocks' buffers live here; the passes are encoded into
//! the frame's last step by [`super::Water`].

use super::buffers::storage;
use super::tiles::TILE_CELLS;

/// A body's buffers for trapped air, in the deep water's tiles (part 9a).
pub(super) struct Air {
    /// Per cell (in its tile's slot): its spots, the running sum within its block, the liquid's
    /// speed round it.
    pub(super) cells: wgpu::Buffer,
    /// Per block of cells (two a live tile), its running sum; then every spot found. Cleared each
    /// frame.
    pub(super) blocks: wgpu::Buffer,
    /// Per cell (in its tile's slot), the cells that are neither full nor solid joined into pieces:
    /// the cell its piece hangs from (its root at the end), and the root's top bit when the piece
    /// reaches the open air (part R4). Worked out afresh each frame that looks for trapped air.
    pub(super) links: wgpu::Buffer,
    /// Per cell, four numbers: at a piece's root, the lowest and highest column and row of its cells
    /// (part R4), so a piece too big to be closed in is open room.
    pub(super) boxes: wgpu::Buffer,
}

impl Air {
    pub(super) fn new(device: &wgpu::Device, room: u32) -> Air {
        let cells = u64::from(room) * u64::from(TILE_CELLS);
        Air {
            cells: storage(device, "water air cells", cells * 16),
            blocks: storage(device, "water air blocks", (2 * u64::from(room) + 1) * 4),
            links: storage(device, "water air links", cells * 4),
            boxes: storage(device, "water air boxes", cells * 16),
        }
    }
}

/// The passes that hang each cell of a piece of open room from the one two up before the pieces are
/// flattened (part R4): after them a way to a root is at most a 256th as long.
pub(super) const JUMPS: u32 = 8;

/// The slots a frame keeps for air drops after its drops, when the report two frames back found
/// `found` spots of trapped air and `deep` cells deep: as many and a quarter more, and room for the
/// pockets that close since (a quarter of the deep cells, from 64 to 2048), none when it found none,
/// at most `most` and `room` (the drops the body still has room for). The slots no air takes are
/// let go two frames on.
pub(super) fn slots_for(found: u32, deep: u32, room: u32, most: u32) -> u32 {
    if found == 0 {
        return 0;
    }
    let new = (deep / 4).clamp(64, 2048);
    found.saturating_add(found / 4).saturating_add(new).min(most).min(room)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_follow_the_air_found() {
        assert_eq!(slots_for(0, 5000, 1000, 65_536), 0, "no air, no slots");
        assert_eq!(slots_for(100, 0, 1 << 20, 65_536), 189);
        assert_eq!(slots_for(100, 4000, 1 << 20, 65_536), 1125, "room for new pockets in deep water");
        assert_eq!(slots_for(100, 1 << 20, 1 << 20, 65_536), 2173, "at most 2048 of it");
        assert_eq!(slots_for(1 << 20, 0, 1 << 22, 65_536), 65_536, "at most the most a frame");
        assert_eq!(slots_for(100, 0, 50, 65_536), 50, "at most the room left");
        assert_eq!(slots_for(u32::MAX, u32::MAX, u32::MAX, u32::MAX), u32::MAX);
    }
}
