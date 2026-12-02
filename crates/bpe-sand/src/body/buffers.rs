//! The body's buffers on the card and where each section of the shared ones starts.

use crate::grain::GrainGpu;
use crate::numbers::HISTORY;

/// The words of the counts' head (`A_*` in common.wgsl).
pub(crate) const HEAD: u32 = 32;
/// Bins in a block of running sums (`BLOCK` in common.wgsl).
pub(crate) const BLOCK: u32 = 512;
/// The least a hashed grid's table holds.
pub(crate) const LEAST_TABLE: u32 = 1024;

/// Where each section starts, for a body with room for `cap` grains and `cols` columns of tops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sections {
    pub(crate) cap: u32,
    /// The bins either grid's table may have.
    pub(crate) table: u32,
    pub(crate) cols: u32,
    /// In the grid buffer: the moving table's starts, scattered, sorted, blocks; the same for the
    /// still table; the awake list.
    pub(crate) gm: [u32; 4],
    pub(crate) gs: [u32; 4],
    pub(crate) list: u32,
    pub(crate) grid_words: u32,
    /// In the counts: the wake flags, the moving counts, the still counts, the tops and flows.
    pub(crate) wake: u32,
    pub(crate) mcount: u32,
    pub(crate) scount: u32,
    pub(crate) tops: u32,
    pub(crate) atom_words: u32,
}

impl Sections {
    pub(crate) fn new(cap: u32, cols: u32) -> Sections {
        let table = (2 * cap).next_power_of_two().max(LEAST_TABLE);
        let blocks = table / BLOCK + 1;
        let mut at = 0;
        let mut take = |n: u32| {
            let here = at;
            at += n;
            here
        };
        let gm = [take(table + 1), take(cap), take(cap), take(blocks)];
        let gs = [take(table + 1), take(cap), take(cap), take(blocks)];
        let list = take(cap);
        let grid_words = at;
        let mut at = HEAD;
        let mut take = |n: u32| {
            let here = at;
            at += n;
            here
        };
        let wake = take(cap);
        let mcount = take(table);
        let scount = take(table);
        // Each column's top, then the lowest of its grains moving faster than their sleep speed.
        let tops = take(2 * cols);
        Sections { cap, table, cols, gm, gs, list, grid_words, wake, mcount, scount, tops, atom_words: at }
    }
}

pub(crate) fn storage(device: &wgpu::Device, label: &str, bytes: u64, extra: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes.max(16),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC | extra,
        mapped_at_creation: false,
    })
}

/// The buffers that grow with the grains.
pub(crate) struct Grown {
    pub(crate) sec: Sections,
    pub(crate) grains: wgpu::Buffer,
    pub(crate) force: wgpu::Buffer,
    pub(crate) hist: [wgpu::Buffer; 2],
    pub(crate) grid: wgpu::Buffer,
    pub(crate) atoms: wgpu::Buffer,
}

pub(crate) const GRAIN_BYTES: u64 = std::mem::size_of::<GrainGpu>() as u64;
pub(crate) const HIST_BYTES: u64 = 8 * HISTORY as u64;

impl Grown {
    pub(crate) fn new(device: &wgpu::Device, sec: Sections) -> Grown {
        let cap = u64::from(sec.cap);
        let none = wgpu::BufferUsages::empty();
        Grown {
            sec,
            grains: storage(device, "sand grains", cap * GRAIN_BYTES, none),
            force: storage(device, "sand forces", cap * 16, none),
            hist: [
                storage(device, "sand springs a", cap * HIST_BYTES, none),
                storage(device, "sand springs b", cap * HIST_BYTES, none),
            ],
            grid: storage(device, "sand grids", u64::from(sec.grid_words) * 4, none),
            atoms: storage(device, "sand counts", u64::from(sec.atom_words) * 4, none),
        }
    }

    /// Copies what a frame boundary holds of `old` (the grains, both springs, the counts' head,
    /// the awake list) into these.
    pub(crate) fn copy_from(&self, encoder: &mut wgpu::CommandEncoder, old: &Grown) {
        let cap = u64::from(old.sec.cap);
        encoder.copy_buffer_to_buffer(&old.grains, 0, &self.grains, 0, cap * GRAIN_BYTES);
        for k in 0..2 {
            encoder.copy_buffer_to_buffer(&old.hist[k], 0, &self.hist[k], 0, cap * HIST_BYTES);
        }
        encoder.copy_buffer_to_buffer(&old.atoms, 0, &self.atoms, 0, u64::from(HEAD) * 4);
        encoder.copy_buffer_to_buffer(
            &old.grid,
            u64::from(old.sec.list) * 4,
            &self.grid,
            u64::from(self.sec.list) * 4,
            cap * 4,
        );
    }
}

/// What the drawing reads of a body: its grains (in `GrainGpu`'s layout, by serial) and how many
/// serials may be in use.
pub struct GrainBuffers<'a> {
    pub grains: &'a wgpu::Buffer,
    pub count: u32,
}
