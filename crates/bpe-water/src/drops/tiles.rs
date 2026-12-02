//! Deep water and trapped air in tiles (part 9a): the deep part's cells ([`super::deep`]) and
//! trapped air's ([`super::air`]) are kept only in tiles of [`TILE`] x [`TILE`] of the layout's
//! cells where drops are, so an empty stretch of a long course costs neither time nor room on the
//! card. The host picks the tiles at each frame boundary ([`Tiles::plan`]) from where the report two
//! frames back found drops ([`super::Report::tiles`]) and where drops were born or added since, with a
//! ring round them wide enough for everything the deep part and trapped air read round a drop and
//! for how far the water can travel meanwhile ([`ring`]). Each live tile has a slot in the pool of
//! tile slots on the card; a slot never changes while its tile stays live, and the water never
//! depends on which slot a tile has (nothing summed, sorted or numbered follows the slots).
//!
//! The card reads the tiles from two uniforms (`tiles.wgsl`): each tile's slot, and the live tiles in
//! tile order with each row of tiles' first one. A cell in no live tile reads as what the whole grid
//! held there (no drops, no pressure, full, no depth share, its solids worked out on the spot), so
//! while every drop is inside the ring the water is the same to the bit as with every tile live
//! ([`Tiles::new`]'s `all`). One exception (part R4, `air.wgsl`): room closed in by water that holds a
//! whole tile with no drop in it or in the ring round it is open room with sparse tiles, and trapped air
//! with every tile live, when it is no wider or taller than `Numbers::air_enclosed_most`.

use std::collections::BTreeSet;

use crate::solid::Layout;

/// A tile's side, in the layout's cells.
pub const TILE: u32 = 32;
/// The cells of a tile.
pub(super) const TILE_CELLS: u32 = TILE * TILE;
/// The pressure's levels kept in the tiles (a tile is `TILE >> level` cells a side on level `level`);
/// the levels above are one small grid over the whole course.
pub(super) const TILED_LEVELS: usize = 6;
/// Where each tiled level starts within a slot's share of the pressure's cells, and the cells a slot
/// has there (1024 + 256 + 64 + 16 + 4 + 1).
pub(super) const LEVEL_AT: [u32; TILED_LEVELS] = [0, 1024, 1280, 1344, 1360, 1364];
pub(super) const SLOT_CELLS: u32 = 1365;
/// The most tiles a course has: a take's layout is at most `take::frame::MOST_CELLS` (2^24) cells.
pub const MOST_TILES: u32 = 16_384;
/// The words of a map of tiles (a bit a tile).
pub const MAP_WORDS: usize = (MOST_TILES / 32) as usize;
/// The most rows of tiles (the rows table holds one more, after the last row).
pub const MOST_TILE_ROWS: u32 = 1023;
/// The most slots there may ever be (the list's 16 bits; each pool buffer stays within what the card
/// binds as well: [`most_slots`]).
pub const MOST_SLOTS: u32 = MOST_TILES;
/// The slots a pool starts with.
const FIRST_ROOM: u32 = 16;
/// The bytes a slot takes in the largest of its buffers (the sums: eight words a cell).
pub(super) const SLOT_SUMS_BYTES: u64 = 8 * 4 * TILE_CELLS as u64;
/// The bytes of the two uniforms (`TileTable` and `TileList` in tiles.wgsl).
pub(super) const TABLE_BYTES: u64 = MOST_TILES as u64 * 2;
pub(super) const LIST_BYTES: u64 = 32 + MOST_TILES as u64 * 2 + (MOST_TILE_ROWS as u64 + 1) * 2;

const NONE: u16 = u16::MAX;
const FRESH: u16 = 1 << 15;

/// A map of tiles: bit `t % 32` of word `t / 32` is tile `t`.
pub type TileMap = [u32; MAP_WORDS];

/// The most slots a pool may have on a card that binds at most `binding` bytes of a storage buffer.
pub fn most_slots(binding: u64) -> u32 {
    (binding / SLOT_SUMS_BYTES).clamp(1, u64::from(MOST_SLOTS)) as u32
}

/// How far round the drops (in tiles) the tiles are kept: everything the deep part and trapped air
/// read round a drop (the depth's reach and the air's, in cells, and three more: a cell's fill reads
/// its neighbours, and whether it is an edge theirs), and how far the water may travel from where the
/// report two frames back saw it to the end of this frame (`fastest` pixels a second over three
/// frames, with a quarter more and two cells).
pub fn ring(depth_reach: u32, air_reach: u32, cell: f32, fastest: f32) -> u32 {
    let cell = cell.max(1e-3);
    let travel = if fastest.is_finite() { fastest.max(0.0) * 3.0 * super::FRAME / cell * 1.25 + 2.0 } else { 1e6 };
    let cells = f64::from(depth_reach.max(air_reach) + 3) + f64::from(travel);
    (cells / f64::from(TILE)).ceil().clamp(1.0, 1e4) as u32
}

/// The host's side of a body's tiles.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Tiles {
    pub(super) across: u32,
    pub(super) down: u32,
    /// The slots the pool has room for, and the most it may grow to.
    pub(super) room: u32,
    pub(super) most: u32,
    /// Every tile live, whatever the drops (the reference the sparse tiles are tested against).
    all: bool,
    /// Each tile's slot (`NONE`: not live).
    slot: Vec<u16>,
    /// The live tiles in tile order, bit 15 on a tile made this frame.
    list: Vec<u16>,
    free: BTreeSet<u16>,
    /// The tiles of the drops born or added in a frame, by frame % 2 (the report two frames back
    /// has not seen them).
    marks: [Box<TileMap>; 2],
    /// Whether the uniforms must be written again.
    pub(super) changed: bool,
    /// Whether some tile was left out because the pool was full (said once).
    told: bool,
}

/// What a plan asks of the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Plan {
    /// The pool must grow to this many slots first.
    pub(super) grow: Option<u32>,
    /// Tiles were made this frame: the fresh pass empties them first.
    pub(super) fresh: bool,
}

impl Tiles {
    pub(super) fn new(layout: &Layout, most: u32, all: bool) -> Tiles {
        let across = layout.cols.div_ceil(TILE).max(1);
        let down = layout.rows.div_ceil(TILE).max(1);
        assert!(
            across * down <= MOST_TILES && down <= MOST_TILE_ROWS,
            "a course of {} x {} cells has too many tiles for the deep water",
            layout.cols,
            layout.rows
        );
        Tiles {
            across,
            down,
            room: FIRST_ROOM.min(most),
            most: most.max(1),
            all,
            slot: vec![NONE; (across * down) as usize],
            list: Vec::new(),
            free: (0..FIRST_ROOM.min(most) as u16).collect(),
            marks: [Box::new([0; MAP_WORDS]), Box::new([0; MAP_WORDS])],
            changed: true,
            told: false,
        }
    }

    pub(super) fn count(&self) -> u32 {
        self.across * self.down
    }

    /// The live tiles.
    pub(super) fn live(&self) -> u32 {
        self.list.len() as u32
    }

    /// The live tiles in tile order.
    pub(super) fn live_tiles(&self) -> impl Iterator<Item = u32> + '_ {
        self.list.iter().map(|e| u32::from(e & !FRESH))
    }

    /// Tile `t`'s slot, if it is live.
    pub(super) fn slot_of(&self, t: u32) -> Option<u32> {
        self.slot.get(t as usize).filter(|s| **s != NONE).map(|s| u32::from(*s))
    }

    /// The tile holding cell (`x`, `y`) of the layout (cells; clamped onto the course).
    pub(super) fn tile_at(&self, x: f32, y: f32) -> Option<u32> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let cx = (x.floor().max(0.0) as u32).min(self.across * TILE - 1) / TILE;
        let cy = (y.floor().max(0.0) as u32).min(self.down * TILE - 1) / TILE;
        Some(cy * self.across + cx)
    }

    /// A drop was born or added at (`x`, `y`) (cells) in frame `frame`.
    pub(super) fn mark(&mut self, frame: u32, x: f32, y: f32) {
        // (One left the course is no tile's.)
        if x < -1.0 || y < -1.0 || x > (self.across * TILE) as f32 + 1.0 || y > (self.down * TILE) as f32 + 1.0 {
            return;
        }
        if let Some(t) = self.tile_at(x, y) {
            self.marks[frame as usize % 2][(t / 32) as usize] |= 1 << (t % 32);
        }
    }

    /// Frame `frame` is done: the marks of the frame before it are no longer needed (the next frame's
    /// report two frames back sees them) and make room for the next frame's.
    pub(super) fn end_frame(&mut self, frame: u32) {
        *self.marks[(frame as usize + 1) % 2] = [0; MAP_WORDS];
    }

    /// Picks the coming frame's tiles: those where the report two frames back saw drops (`seen`) and
    /// where drops were born or added since, with `ring` tiles round them. Tiles still wanted keep
    /// their slots; tiles no longer wanted let theirs go; new ones take the lowest free slots, in tile
    /// order, and are fresh this frame. When more are wanted than the pool may ever hold, the ring is
    /// narrowed, and at last only the first of the drops' own tiles are kept (the rest of their drops
    /// are the drops' own water, as thin water is, until there is room).
    pub(super) fn plan(&mut self, seen: &TileMap, ring: u32) -> Plan {
        let count = self.count() as usize;
        let mut wanted = vec![self.all; count];
        if !self.all {
            let [a, b] = &self.marks;
            let core: Vec<bool> = (0..count)
                .map(|t| {
                    let (w, bit) = (t / 32, 1u32 << (t % 32));
                    (seen[w] | a[w] | b[w]) & bit != 0
                })
                .collect();
            let mut r = ring;
            loop {
                wanted = self.dilate(&core, r);
                if wanted.iter().filter(|w| **w).count() as u32 <= self.most || r == 0 {
                    break;
                }
                r -= 1;
            }
        }
        let mut need = wanted.iter().filter(|w| **w).count() as u32;
        if need > self.most {
            if !self.told {
                eprintln!("water: {need} tiles of deep water wanted, room for {}: the rest are thin water", self.most);
                self.told = true;
            }
            let mut kept = 0;
            for w in &mut wanted {
                if *w {
                    kept += 1;
                    *w = kept <= self.most;
                }
            }
            need = self.most;
        }
        let before = self.list.clone();
        for e in &self.list {
            let t = (e & !FRESH) as usize;
            if !wanted[t] {
                self.free.insert(self.slot[t]);
                self.slot[t] = NONE;
            }
        }
        let mut grow = None;
        if need > self.room {
            let room = need.next_power_of_two().max(FIRST_ROOM).min(self.most);
            self.free.extend(self.room as u16..room as u16);
            self.room = room;
            grow = Some(room);
        }
        let mut fresh = false;
        self.list.clear();
        for (t, w) in wanted.iter().enumerate() {
            if !*w {
                continue;
            }
            if self.slot[t] == NONE {
                self.slot[t] = self.free.pop_first().expect("a free slot");
                self.list.push(t as u16 | FRESH);
                fresh = true;
            } else {
                self.list.push(t as u16);
            }
        }
        self.changed |= self.list != before;
        Plan { grow, fresh }
    }

    /// The tiles within `r` of a tile in `core` (each way, corners too), at the course's edges cut.
    fn dilate(&self, core: &[bool], r: u32) -> Vec<bool> {
        let (across, down) = (self.across as usize, self.down as usize);
        let r = r as usize;
        let mut rows = vec![false; core.len()];
        for y in 0..down {
            // (Across: how many core tiles lie in each window, as a running count.)
            let row = &core[y * across..(y + 1) * across];
            let mut last: Option<usize> = None;
            let mut next = row.iter().position(|c| *c);
            for x in 0..across {
                if row[x] {
                    last = Some(x);
                    next = row[x + 1..].iter().position(|c| *c).map(|p| p + x + 1);
                }
                let near_last = last.is_some_and(|l| x - l <= r);
                let near_next = next.is_some_and(|n| n - x <= r);
                rows[y * across + x] = row[x] || near_last || near_next;
            }
        }
        let mut out = vec![false; core.len()];
        for x in 0..across {
            let mut last: Option<usize> = None;
            let mut next = (0..down).find(|&y| rows[y * across + x]);
            for y in 0..down {
                let here = rows[y * across + x];
                if here {
                    last = Some(y);
                    next = (y + 1..down).find(|&v| rows[v * across + x]);
                }
                let near_last = last.is_some_and(|l| y - l <= r);
                let near_next = next.is_some_and(|n| n - y <= r);
                out[y * across + x] = here || near_last || near_next;
            }
        }
        out
    }

    /// Frame `frame` played: tiles made in it are no longer fresh.
    pub(super) fn played(&mut self) {
        for e in &mut self.list {
            if *e & FRESH != 0 {
                *e &= !FRESH;
                self.changed = true;
            }
        }
    }

    /// The tile table's bytes (`TileTable`): each tile's slot, 16 bits.
    pub(super) fn table_bytes(&self) -> Vec<u8> {
        let mut out = vec![0xFFu8; TABLE_BYTES as usize];
        for (t, s) in self.slot.iter().enumerate() {
            out[2 * t..2 * t + 2].copy_from_slice(&s.to_le_bytes());
        }
        out
    }

    /// The list's bytes (`TileList`): the head, the live tiles in tile order, each row of tiles' first
    /// live tile (and after the last row, the live tiles), `pool` where the slots start among the
    /// pressure's cells.
    pub(super) fn list_bytes(&self, pool: u32) -> Vec<u8> {
        let mut out = vec![0u8; LIST_BYTES as usize];
        for (k, v) in [self.across, self.down, self.live(), self.room, pool, 0, 0, 0].iter().enumerate() {
            out[4 * k..4 * k + 4].copy_from_slice(&v.to_le_bytes());
        }
        let list_at = 32;
        for (i, e) in self.list.iter().enumerate() {
            out[list_at + 2 * i..list_at + 2 * i + 2].copy_from_slice(&e.to_le_bytes());
        }
        let rows_at = list_at + 2 * MOST_TILES as usize;
        let mut i = 0usize;
        for ty in 0..=self.down {
            while i < self.list.len() && u32::from(self.list[i] & !FRESH) / self.across < ty {
                i += 1;
            }
            out[rows_at + 2 * ty as usize..rows_at + 2 * ty as usize + 2].copy_from_slice(&(i as u16).to_le_bytes());
        }
        out
    }

    /// Gives the live tiles of `list` (tile numbers in tile order, none fresh) slots 0, 1, 2… in
    /// order (a body made from a restart point), with `marks`.
    pub(super) fn restore(&mut self, list: &[u32], marks: [TileMap; 2]) -> anyhow::Result<()> {
        if list.len() as u32 > self.most || list.windows(2).any(|w| w[0] >= w[1]) {
            anyhow::bail!("the state's tiles don't fit this card");
        }
        if list.iter().any(|t| *t >= self.count()) {
            anyhow::bail!("the state's tiles are off the course");
        }
        let room = (list.len() as u32).next_power_of_two().max(FIRST_ROOM).min(self.most).max(self.room);
        self.room = room;
        self.slot.fill(NONE);
        self.list = list.iter().map(|t| *t as u16).collect();
        for (s, t) in list.iter().enumerate() {
            self.slot[*t as usize] = s as u16;
        }
        self.free = (list.len() as u16..room as u16).collect();
        let [a, b] = marks;
        self.marks = [Box::new(a), Box::new(b)];
        self.changed = true;
        Ok(())
    }

    pub(super) fn marks(&self) -> [TileMap; 2] {
        [*self.marks[0], *self.marks[1]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(cols: u32, rows: u32) -> Layout {
        Layout { origin: glam::Vec2::ZERO, cell: 2.0, cols, rows }
    }

    /// A course `screens_across` by `screens_down` screens of 1080 x 1920 at `cell` pixels a cell.
    fn course(screens_across: f32, screens_down: f32, cell: f32) -> Layout {
        let half = glam::Vec2::new(540.0 * screens_across, 960.0 * screens_down);
        Layout::cover(-half, half, cell)
    }

    #[test]
    fn a_course_too_big_for_the_card_is_told_in_plain_words() {
        let small = wgpu::Limits {
            max_storage_buffer_binding_size: 128 << 20,
            max_buffer_size: 256 << 20,
            max_texture_dimension_2d: 8192,
            ..wgpu::Limits::default()
        };
        let big = wgpu::Limits {
            max_storage_buffer_binding_size: (2 << 30) - 4,
            max_buffer_size: 2 << 30,
            max_texture_dimension_2d: 16_384,
            ..wgpu::Limits::default()
        };
        assert_eq!(super::super::too_big(&small, &course(1.0, 1.0, 1.5)), None, "one screen at 1.5 px");
        let tall = course(1.0, 16.0, 2.0);
        assert_eq!(super::super::too_big(&small, &tall), Some(super::super::TOO_BIG_FOR_CARD));
        assert_eq!(super::super::too_big(&big, &tall), None, "16 screens at 2 px on a big card");
        let wide = course(4.0, 4.0, 2.0);
        assert_eq!(super::super::too_big(&big, &wide), None, "4 by 4 screens at 2 px");
        assert!(super::super::too_big(&big, &course(1.0, 16.0, 1.0)).is_some(), "a side past the pictures'");
    }

    fn map(tiles: &[u32]) -> TileMap {
        let mut m = [0; MAP_WORDS];
        for t in tiles {
            m[(t / 32) as usize] |= 1 << (t % 32);
        }
        m
    }

    fn live(t: &Tiles) -> Vec<u32> {
        t.live_tiles().collect()
    }

    #[test]
    fn a_ring_covers_the_reach_and_the_travel() {
        assert_eq!(ring(28, 32, 1.5, 0.0), 2, "Fine: the air's reach and three cells and two more");
        assert_eq!(ring(21, 24, 2.0, 0.0), 1);
        // (1500 px/s over three frames, a quarter more, on 2 px cells: 47 cells.)
        assert_eq!(ring(21, 24, 2.0, 1500.0), 3);
        assert_eq!(ring(5, 4, 12.0, f32::INFINITY), 10_000, "an unknown speed keeps every tile");
    }

    #[test]
    fn a_plan_keeps_slots_while_wanted_and_takes_the_lowest_free() {
        let mut t = Tiles::new(&layout(320, 320), 64, false);
        assert_eq!((t.across, t.down), (10, 10));
        let p = t.plan(&map(&[0, 55]), 0);
        assert_eq!(live(&t), vec![0, 55]);
        assert!(p.fresh && p.grow.is_none());
        assert_eq!((t.slot_of(0), t.slot_of(55)), (Some(0), Some(1)));
        t.played();
        let p = t.plan(&map(&[55, 99]), 0);
        assert!(p.fresh);
        assert_eq!(live(&t), vec![55, 99]);
        assert_eq!(t.slot_of(55), Some(1), "a tile still wanted keeps its slot");
        assert_eq!(t.slot_of(99), Some(0), "the slot let go is the next taken");
        assert_eq!(t.slot_of(0), None);
        t.played();
        let p = t.plan(&map(&[55, 99]), 0);
        assert!(!p.fresh);
    }

    #[test]
    fn the_ring_reaches_round_the_drops_and_stops_at_the_edges() {
        let mut t = Tiles::new(&layout(320, 320), 1000, false);
        t.plan(&map(&[0]), 1);
        assert_eq!(live(&t), vec![0, 1, 10, 11], "the corner tile and its ring inside the course");
        t.plan(&map(&[55]), 0);
        assert_eq!(live(&t), vec![55]);
        t.plan(&map(&[55]), 3);
        assert_eq!(t.live(), 49, "seven a side round the middle");
        assert!(live(&t).windows(2).all(|w| w[0] < w[1]), "in tile order");
        t.plan(&map(&[9]), 2);
        assert_eq!(live(&t), vec![7, 8, 9, 17, 18, 19, 27, 28, 29]);
    }

    #[test]
    fn births_are_kept_for_two_frames() {
        let mut t = Tiles::new(&layout(320, 320), 1000, false);
        t.mark(4, 40.0, 70.0);
        t.plan(&map(&[]), 0);
        assert_eq!(live(&t), vec![21]);
        t.end_frame(4);
        t.plan(&map(&[]), 0);
        assert_eq!(live(&t), vec![21], "the report two frames back has not seen it yet");
        t.end_frame(5);
        t.plan(&map(&[]), 0);
        assert!(live(&t).is_empty(), "by now the report does");
        t.mark(7, -5.0, 3.0);
        t.mark(7, 1e9, f32::NAN);
        t.plan(&map(&[]), 0);
        assert!(live(&t).is_empty(), "a drop that left the course is no tile's");
    }

    #[test]
    fn the_pool_grows_and_never_past_its_most() {
        let mut t = Tiles::new(&layout(640, 640), 40, false);
        assert_eq!(t.room, 16);
        let all: Vec<u32> = (0..30).collect();
        let p = t.plan(&map(&all), 0);
        assert_eq!(p.grow, Some(32));
        assert_eq!(t.live(), 30);
        let all: Vec<u32> = (0..400).collect();
        let p = t.plan(&map(&all), 2);
        assert_eq!(p.grow, Some(40), "at most the most");
        assert_eq!(t.live(), 40, "only the first of the drops' own tiles");
        assert_eq!(live(&t), (0..40).collect::<Vec<_>>());
        assert_eq!(most_slots(128 << 20), 4096);
        assert_eq!(most_slots(u64::MAX), MOST_SLOTS);
    }

    #[test]
    fn every_tile_lives_when_asked() {
        let mut t = Tiles::new(&layout(100, 70), 64, true);
        t.plan(&map(&[]), 0);
        assert_eq!(t.live(), 4 * 3);
    }

    #[test]
    fn the_uniforms_hold_the_slots_the_list_and_the_rows() {
        let mut t = Tiles::new(&layout(320, 320), 64, false);
        t.plan(&map(&[3, 31, 35]), 0);
        let table = t.table_bytes();
        assert_eq!(table.len() as u64, TABLE_BYTES);
        assert_eq!(u16::from_le_bytes([table[6], table[7]]), 0);
        assert_eq!(u16::from_le_bytes([table[62], table[63]]), 1);
        assert_eq!(u16::from_le_bytes([table[0], table[1]]), NONE);
        let list = t.list_bytes(77);
        assert_eq!(list.len() as u64, LIST_BYTES);
        let word = |k: usize| u32::from_le_bytes(list[4 * k..4 * k + 4].try_into().unwrap());
        assert_eq!([word(0), word(1), word(2), word(3), word(4)], [10, 10, 3, 16, 77]);
        let half = |at: usize| u16::from_le_bytes([list[at], list[at + 1]]);
        assert_eq!([half(32), half(34), half(36)], [3 | FRESH, 31 | FRESH, 35 | FRESH]);
        let rows = 32 + 2 * MOST_TILES as usize;
        let firsts: Vec<u16> = (0..=10).map(|ty| half(rows + 2 * ty)).collect();
        assert_eq!(firsts, vec![0, 1, 1, 1, 3, 3, 3, 3, 3, 3, 3]);
    }

    // Each within a uniform's limit.
    const _: () = assert!(LIST_BYTES <= 65_536 && TABLE_BYTES <= 65_536);

    #[test]
    fn the_biggest_course_fits_the_tiles() {
        // (16 screens at Fine, 1.5 px: the most cells a take holds.)
        let t = Tiles::new(&layout(1447, 10_247), MOST_SLOTS, false);
        assert!(t.count() <= MOST_TILES);
        let t = Tiles::new(&layout(5767, 1287), MOST_SLOTS, false);
        assert!(t.count() <= MOST_TILES);
    }

    #[test]
    fn a_restored_list_takes_the_first_slots() {
        let mut t = Tiles::new(&layout(320, 320), 64, false);
        t.restore(&[4, 9, 60], [map(&[1]), map(&[])]).unwrap();
        assert_eq!((t.slot_of(4), t.slot_of(9), t.slot_of(60)), (Some(0), Some(1), Some(2)));
        assert!(t.restore(&[9, 4], [map(&[]), map(&[])]).is_err(), "out of order");
        assert!(t.restore(&[1000], [map(&[]), map(&[])]).is_err(), "off the course");
    }
}
