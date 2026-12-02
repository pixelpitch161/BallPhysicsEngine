//! A body of sand on the card ([`Sand`]): its grains, the passes that step them and the frame's
//! clock (the plan's Tasks 2 to 7).
//!
//! A frame (1/60 s) is a whole number of equal steps, fixed by the stiffness and the lightest grain
//! any of the body's kinds can make ([`Sand::steps_per_frame`]); slow motion takes fewer of them
//! ([`Sand::frame_scaled`]). A frame is one command buffer: the spouts' births are checked and placed
//! at its start, then each step makes the moving grid, gathers every awake grain's contacts and
//! moves it, and once at its end grains sleep and wake and the still grid is made again if any did.
//! The card's report comes back two frames late without waiting.

pub mod buffers;
pub mod grid;
pub(crate) mod passes;
pub mod report;
pub mod state;

use std::sync::{Arc, Mutex};

use bpe_water::{Layout, SolidField};
use bytemuck::{Pod, Zeroable};
use glam::Vec2;

pub use buffers::GrainBuffers;
use buffers::{GRAIN_BYTES, Grown, HEAD, LEAST_TABLE, Sections, storage};
pub use grid::Levels;
use passes::{ENTRIES, P, Pipelines};
pub use report::Report;
use report::{Clock, REPORT_WORDS};
pub use state::SandState;

use crate::grain::{Grain, GrainGpu, GrainOut};
use crate::kind::SandKind;
use crate::numbers::{
    DENSITY, MOST_GRAINS, MOST_KINDS, MOST_STEPS, ROUND_BELOW, SLEEP_SPEED, SPEED_CAP, STIFFNESS, TANGENT, damping,
    field_cell, step_for,
};
use crate::pour::{Fill, Pouring, Spout};
use crate::shape::{ROUND, Shapes};

/// The least room a body's buffers have (grains).
const LEAST_ROOM: u32 = 4096;
/// Threads a workgroup of the per-grain passes (`WG` in common.wgsl).
const WG: u32 = 64;
/// The passes a fill is packed in (each tops the settled grains up), and the frames each may settle.
const FILL_PASSES: u32 = 3;
const FILL_SETTLE: u32 = 240;

/// A frame's numbers on the card. Matches `Fr` in common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct FrameGpu {
    n: [u32; 4],
    time: [f32; 4],
    k: [f32; 4],
    lay: [f32; 4],
    lsz: [u32; 4],
    misc: [f32; 4],
    cell: [[f32; 4]; 2],
    gm: [u32; 4],
    gs: [u32; 4],
    sec: [u32; 4],
    sec2: [u32; 4],
    kinds: [[f32; 4]; MOST_KINDS],
}

/// The engine's pipelines on one device.
pub struct SandGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipes: Pipelines,
}

impl std::fmt::Debug for SandGpu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SandGpu")
    }
}

impl SandGpu {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Arc<SandGpu> {
        Arc::new(SandGpu { device: device.clone(), queue: queue.clone(), pipes: Pipelines::new(device) })
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }
}

/// The steps a frame and the step (seconds) for `kinds`: the step the lightest grain any of them can
/// make needs (the sketch's `dtFor`), a whole number of them a frame.
pub fn clock_for(kinds: &[SandKind], shapes: &[Shapes]) -> (u32, f32) {
    let m_min = kinds.iter().zip(shapes).map(|(k, s)| lightest(k, s)).fold(f32::INFINITY, f32::min);
    let m_min = if m_min.is_finite() { m_min } else { 1.0 };
    let steps = ((1.0 / 60.0) / step_for(m_min)).ceil().clamp(1.0, MOST_STEPS as f32) as u32;
    (steps, (1.0 / 60.0) / steps as f32)
}

/// The engine's shader, for the take's print.
pub fn engine_source() -> &'static str {
    passes::SOURCE
}

/// The lightest grain a kind can make.
pub fn lightest(kind: &SandKind, shapes: &Shapes) -> f32 {
    let s = kind.smallest();
    let mut area = shapes.least_area(s) * s * s;
    if s < ROUND_BELOW && kind.largest() >= ROUND_BELOW {
        area = area.min(shapes.least_area(ROUND_BELOW) * ROUND_BELOW * ROUND_BELOW);
    }
    area * DENSITY
}

/// A body of sand on the card.
pub struct Sand {
    gpu: Arc<SandGpu>,
    layout: Layout,
    kinds: Vec<SandKind>,
    shapes: Vec<Shapes>,
    levels: Levels,
    gravity: Vec2,
    steps: u32,
    dt: f32,
    /// The columns of tops: their width, the first one's left edge, how many.
    col_w: f32,
    col_x: f32,
    cols: u32,
    most: u32,
    /// Scene frames played (fills' settling not counted), every frame sent to the card (for the
    /// report slots), and the steps taken since frame 0.
    frames: u32,
    played: u32,
    steps_done: u64,
    /// The count last known exactly, after which frame sent; the births handed to the card in each
    /// frame sent since (the count is at most the two together, and at most the most grains).
    known_at: (u32, u32),
    handed: Vec<(u32, u32)>,
    /// The still table's bins the still grid was made with.
    still_bins: u32,
    still_dirty: bool,
    relist: bool,
    wake_all: bool,
    /// Which springs' buffer holds the last step's.
    parity: usize,
    spouts: Vec<Spout>,
    pouring: Vec<Pouring>,
    frame_uniform: wgpu::Buffer,
    shapes_buf: wgpu::Buffer,
    field_buf: wgpu::Buffer,
    field: SolidField,
    births_buf: wgpu::Buffer,
    births_room: u32,
    /// The workgroups of the passes the card sizes itself (`args` in common.wgsl).
    args: wgpu::Buffer,
    grown: Grown,
    groups: Vec<wgpu::BindGroup>,
    contact_groups: Vec<wgpu::BindGroup>,
    clock: Mutex<Clock>,
    last: Option<wgpu::SubmissionIndex>,
}

impl std::fmt::Debug for Sand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Sand({} grains at most, {} frames, {} steps a frame)", self.upper(), self.frames, self.steps)
    }
}

/// The shapes of every kind on the card: each kind's 33 heads (area, inertia, reach, first circle |
/// count << 16), then every circle (x, y, r, 0), unit size.
fn shapes_words(shapes: &[Shapes]) -> Vec<[f32; 4]> {
    let mut heads = vec![[0.0f32; 4]; MOST_KINDS * 33];
    let mut circles: Vec<[f32; 4]> = Vec::new();
    for (k, s) in shapes.iter().enumerate().take(MOST_KINDS) {
        for (i, shape) in s.all().iter().chain([s.round()]).enumerate() {
            let first = circles.len() as u32;
            for c in &shape.circles {
                circles.push([c.at.x, c.at.y, c.r, 0.0]);
            }
            let packed = first | (shape.circles.len() as u32) << 16;
            heads[k * 33 + i] = [shape.area, shape.inertia, shape.reach, f32::from_bits(packed)];
        }
    }
    // A kind not in use reads the first's shapes.
    for k in shapes.len().max(1)..MOST_KINDS {
        for i in 0..33 {
            heads[k * 33 + i] = heads[i];
        }
    }
    heads.extend(circles);
    heads
}

impl Sand {
    /// A body with no grains in a course whose solids are `field`, gravity `gravity` (pixels a second
    /// squared, y down) and kinds `kinds` (at most [`MOST_KINDS`]; each mended).
    pub fn new(gpu: Arc<SandGpu>, field: &SolidField, gravity: Vec2, kinds: &[SandKind]) -> Sand {
        let mut kinds: Vec<SandKind> = kinds.iter().take(MOST_KINDS).map(|k| k.mended()).collect();
        if kinds.is_empty() {
            kinds.push(SandKind::default());
        }
        let shapes: Vec<Shapes> = kinds.iter().map(Shapes::make).collect();
        let levels = Levels::of(&kinds, &shapes);
        let (steps, dt) = clock_for(&kinds, &shapes);
        let layout = field.layout;
        let col_w = kinds.iter().map(|k| k.size).fold(f32::INFINITY, f32::min).max(1.0);
        let width = (layout.cols - 1) as f32 * layout.cell;
        let cols = (width / col_w).ceil() as u32 + 4;
        let col_x = layout.origin.x - 2.0 * col_w;
        let device = &gpu.device;
        let sec = Sections::new(LEAST_ROOM, cols);
        let grown = Grown::new(device, sec);
        let shapes_words = shapes_words(&shapes);
        let shapes_buf = storage(device, "sand shapes", (shapes_words.len() * 16) as u64, wgpu::BufferUsages::empty());
        gpu.queue.write_buffer(&shapes_buf, 0, bytemuck::cast_slice(&shapes_words));
        let field_buf = storage(device, "sand field", (field.distance.len() * 4) as u64, wgpu::BufferUsages::empty());
        gpu.queue.write_buffer(&field_buf, 0, bytemuck::cast_slice(&field.distance));
        let frame_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sand frame"),
            size: std::mem::size_of::<FrameGpu>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let births_buf = storage(device, "sand births", 64 * GRAIN_BYTES, wgpu::BufferUsages::empty());
        let args = storage(device, "sand workgroups", u64::from(HEAD) * 4, wgpu::BufferUsages::INDIRECT);
        let clock = Mutex::new(Clock::new(device));
        let mut sand = Sand {
            gpu: gpu.clone(),
            layout,
            kinds,
            shapes,
            levels,
            gravity,
            steps,
            dt,
            col_w,
            col_x,
            cols,
            most: MOST_GRAINS,
            frames: 0,
            played: 0,
            steps_done: 0,
            known_at: (0, 0),
            handed: Vec::new(),
            still_bins: LEAST_TABLE,
            still_dirty: true,
            relist: false,
            wake_all: false,
            parity: 0,
            spouts: Vec::new(),
            pouring: Vec::new(),
            frame_uniform,
            shapes_buf,
            field_buf,
            field: field.clone(),
            births_buf,
            births_room: 64,
            args,
            grown,
            groups: Vec::new(),
            contact_groups: Vec::new(),
            clock,
            last: None,
        };
        sand.bind();
        sand
    }

    /// The solid field's layout for `kinds` over the rectangle `lo` to `hi`: cells half the smallest
    /// grain's middle size, from 0.5 to 4 px.
    pub fn field_layout(kinds: &[SandKind], lo: Vec2, hi: Vec2) -> Layout {
        let smallest = kinds.iter().map(|k| k.mended().size).fold(f32::INFINITY, f32::min);
        let smallest = if smallest.is_finite() { smallest } else { 3.0 };
        Layout::cover(lo, hi, field_cell(smallest))
    }

    fn bind(&mut self) {
        let device = &self.gpu.device;
        let g = &self.grown;
        let cands = storage(device, "sand candidates (none)", 16, wgpu::BufferUsages::empty());
        let resource = |b: u32, parity: usize| -> wgpu::BindingResource<'_> {
            match b {
                0 => self.frame_uniform.as_entire_binding(),
                1 => g.grains.as_entire_binding(),
                2 => g.force.as_entire_binding(),
                3 => self.shapes_buf.as_entire_binding(),
                4 => g.hist[parity].as_entire_binding(),
                5 => g.hist[1 - parity].as_entire_binding(),
                6 => self.field_buf.as_entire_binding(),
                7 => g.grid.as_entire_binding(),
                8 => g.atoms.as_entire_binding(),
                9 => self.births_buf.as_entire_binding(),
                11 => self.args.as_entire_binding(),
                _ => cands.as_entire_binding(),
            }
        };
        let make = |pass: usize, parity: usize| {
            let entries: Vec<wgpu::BindGroupEntry> = ENTRIES[pass]
                .1
                .iter()
                .map(|&b| wgpu::BindGroupEntry { binding: b, resource: resource(b, parity) })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(ENTRIES[pass].0),
                layout: &self.gpu.pipes.list[pass].1,
                entries: &entries,
            })
        };
        let groups = (0..ENTRIES.len()).map(|p| make(p, 0)).collect();
        let contact_groups = (0..2).map(|parity| make(P::Contact as usize, parity)).collect();
        self.groups = groups;
        self.contact_groups = contact_groups;
    }

    /// Room for `need` grains (the buffers grow by doubling; what a frame boundary holds is kept).
    fn room_for(&mut self, need: u32) {
        if need <= self.grown.sec.cap {
            return;
        }
        let cap = need.next_power_of_two().clamp(LEAST_ROOM, MOST_GRAINS.max(need));
        let grown = Grown::new(&self.gpu.device, Sections::new(cap, self.cols));
        let mut encoder =
            self.gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sand grow") });
        grown.copy_from(&mut encoder, &self.grown);
        self.gpu.queue.submit([encoder.finish()]);
        self.grown = grown;
        self.still_dirty = true;
        self.bind();
    }

    fn births_room(&mut self, n: u32) {
        if n <= self.births_room {
            return;
        }
        self.births_room = n.next_power_of_two();
        self.births_buf = storage(
            &self.gpu.device,
            "sand births",
            u64::from(self.births_room) * GRAIN_BYTES,
            wgpu::BufferUsages::empty(),
        );
        self.bind();
    }

    /// The count as last known exactly, and after which frame sent.
    fn known(&self) -> (u32, u32) {
        let latest = self.clock.lock().expect("the clock").latest;
        if latest.frame > self.known_at.0 { (latest.frame, latest.count) } else { self.known_at }
    }

    /// The most grains the card can hold now: the count last known and every birth handed since.
    fn upper(&self) -> u32 {
        let (frame, count) = self.known();
        let handed = self.handed.iter().filter(|h| h.0 > frame).map(|h| h.1).sum::<u32>();
        (count + handed).min(self.most.max(count))
    }

    fn frame_gpu(&self, moving_bins: u32, births: u32) -> FrameGpu {
        let s = &self.grown.sec;
        let mut kinds = [[0.0f32; 4]; MOST_KINDS];
        for (k, out) in kinds.iter_mut().enumerate() {
            let kind = self.kinds.get(k).unwrap_or(&self.kinds[0]);
            *out = [kind.grip, kind.rolling, kind.rolling_small(), damping(kind.bounce)];
        }
        let c = &self.levels.cells;
        FrameGpu {
            n: [self.upper(), moving_bins, self.still_bins, self.levels.used],
            time: [self.dt, self.gravity.x, self.gravity.y, SPEED_CAP],
            k: [STIFFNESS, STIFFNESS * TANGENT, 0.5 * TANGENT.sqrt(), SLEEP_SPEED * self.gravity.length().sqrt()],
            lay: [self.layout.origin.x, self.layout.origin.y, self.layout.cell, self.col_w],
            lsz: [self.layout.cols, self.layout.rows, self.cols, self.most],
            misc: [self.levels.reach_min, ROUND_BELOW, self.col_x, 0.0],
            cell: [[c[0], c[1], c[2], c[3]], [c[4], 0.0, 0.0, 0.0]],
            gm: s.gm,
            gs: s.gs,
            sec: [s.list, s.wake, s.mcount, s.scount],
            sec2: [s.tops, births, 0, 0],
            kinds,
        }
    }

    /// A grain on the card as born now: its grid level from its reach.
    fn gpu_grain(&self, g: &Grain) -> GrainGpu {
        let kind = (g.kind as usize).min(self.kinds.len() - 1);
        let shape = self.shapes[kind].get(g.shape, g.size);
        let mut g = *g;
        g.kind = kind as u8;
        if g.size < ROUND_BELOW {
            g.shape = ROUND;
        }
        GrainGpu::born(&g, self.levels.level(shape.reach * g.size))
    }

    pub fn layout(&self) -> Layout {
        self.layout
    }

    pub fn kinds(&self) -> &[SandKind] {
        &self.kinds
    }

    pub fn shapes(&self) -> &[Shapes] {
        &self.shapes
    }

    pub fn levels(&self) -> &Levels {
        &self.levels
    }

    pub fn gpu(&self) -> &Arc<SandGpu> {
        &self.gpu
    }

    pub fn gravity(&self) -> Vec2 {
        self.gravity
    }

    /// A new gravity from the next frame on (a keyframed gravity, Sand S2): when it changes, every
    /// grain wakes, as a sleeping heap may not hold under it.
    pub fn set_gravity(&mut self, gravity: Vec2) {
        if gravity != self.gravity {
            self.gravity = gravity;
            self.wake_all = true;
        }
    }

    /// The steps a whole frame takes.
    pub fn steps_per_frame(&self) -> u32 {
        self.steps
    }

    /// The step (seconds).
    pub fn step(&self) -> f32 {
        self.dt
    }

    /// Scene frames played since frame 0.
    pub fn frames(&self) -> u32 {
        self.frames
    }

    /// Scene seconds since frame 0 (slow motion counts what was played).
    pub fn time(&self) -> f64 {
        self.steps_done as f64 * f64::from(self.dt)
    }

    /// Grains born so far, the gone included (as last known: a frame's births are known two frames
    /// later, or at once after [`Sand::wait`]).
    pub fn count(&self) -> u32 {
        self.clock.lock().expect("the clock").collect(&self.gpu.device, false);
        self.known().1
    }

    /// The latest report back (two frames late). Its births dropped include those the body was too
    /// full to take.
    pub fn report(&self) -> Report {
        let mut clock = self.clock.lock().expect("the clock");
        clock.collect(&self.gpu.device, false);
        clock.latest
    }

    /// The spouts (each births its grains from the next frame on).
    pub fn set_spouts(&mut self, spouts: &[Spout]) {
        self.spouts = spouts.to_vec();
        self.pouring.resize(self.spouts.len(), Pouring::default());
    }

    pub fn spouts(&self) -> &[Spout] {
        &self.spouts
    }

    /// A new course: every grain wakes.
    pub fn set_field(&mut self, field: &SolidField) {
        self.put_field(field);
        self.wake_all = true;
        self.relist = true;
        self.still_dirty = true;
    }

    fn put_field(&mut self, field: &SolidField) {
        if field.distance.len() * 4 > self.field_buf.size() as usize || field.layout != self.layout {
            self.field_buf =
                storage(&self.gpu.device, "sand field", (field.distance.len() * 4) as u64, wgpu::BufferUsages::empty());
            self.layout = field.layout;
            self.bind();
        }
        self.gpu.queue.write_buffer(&self.field_buf, 0, bytemuck::cast_slice(&field.distance));
        self.field = field.clone();
    }

    /// The course's solids.
    pub fn field(&self) -> &SolidField {
        &self.field
    }

    /// Births exactly as given (tests and fills), at the next serials, awake: returns how many were
    /// kept (the rest would pass the most grains a body holds). Waits for the card.
    pub fn add(&mut self, born: &[Grain]) -> u32 {
        let count = self.sync_count();
        let n = (born.len() as u32).min(self.most.saturating_sub(count));
        if n == 0 {
            return 0;
        }
        self.room_for(count + n);
        let grains: Vec<GrainGpu> = born[..n as usize].iter().map(|g| self.gpu_grain(g)).collect();
        let queue = &self.gpu.queue;
        queue.write_buffer(&self.grown.grains, u64::from(count) * GRAIN_BYTES, bytemuck::cast_slice(&grains));
        queue.write_buffer(&self.grown.atoms, 5 * 4, bytemuck::bytes_of(&(count + n)));
        self.known_at = (self.played, count + n);
        self.handed.clear();
        self.relist = true;
        n
    }

    /// Waits for the card and reads how many grains have been born.
    fn sync_count(&mut self) -> u32 {
        let count = self.read_words(&self.grown.atoms, 5, 1)[0];
        self.known_at = (self.played, count);
        self.handed.clear();
        count
    }

    /// One frame (1/60 s).
    pub fn frame(&mut self) {
        self.frame_scaled(1.0);
    }

    /// One frame of slow motion: `scale` of a frame's steps (at least one).
    pub fn frame_scaled(&mut self, scale: f32) {
        let scale = if scale.is_finite() { scale.clamp(0.0, 1.0) } else { 1.0 };
        let steps = ((self.steps as f32 * scale).round() as u32).max(1);
        let span = steps as f32 * self.dt;
        let t = self.time() as f32;
        let born = crate::pour::candidates(
            &self.spouts,
            &self.kinds,
            &self.shapes,
            &self.field,
            self.frames,
            t,
            span,
            self.gravity,
            &mut self.pouring,
        );
        self.clock.lock().expect("the clock").collect(&self.gpu.device, false);
        // Every candidate goes to the card, which places them in order up to the most grains: how many
        // fit can't hang on how late the card's reports come back (the frame would then depend on when
        // they did).
        let born: Vec<GrainGpu> = born.iter().map(|g| self.gpu_grain(g)).collect();
        self.play(steps, &born);
        self.frames += 1;
    }

    /// Plays `steps` steps with `born` checked and placed at the first.
    fn play(&mut self, steps: u32, born: &[GrainGpu]) {
        // (The card places births only up to the most grains.)
        let now = self.upper();
        let upper = (now + born.len() as u32).min(self.most.max(now));
        self.room_for(upper);
        self.births_room(born.len() as u32);
        let table = self.grown.sec.table;
        let still = (2 * upper).next_power_of_two().clamp(LEAST_TABLE, table);
        if still != self.still_bins {
            self.still_bins = still;
            self.still_dirty = true;
        }
        let awake = {
            let clock = self.clock.lock().expect("the clock");
            if clock.latest.frame > 0 { clock.latest.awake } else { upper }
        };
        let moving = (2 * (awake + born.len() as u32 + 64)).next_power_of_two().clamp(LEAST_TABLE, table);
        let known = self.known().0;
        self.handed.retain(|h| h.0 > known);
        if !born.is_empty() {
            self.handed.push((self.played + 1, born.len() as u32));
        }
        let fr = self.frame_gpu(moving, born.len() as u32);
        let queue = &self.gpu.queue;
        queue.write_buffer(&self.frame_uniform, 0, bytemuck::bytes_of(&fr));
        if !born.is_empty() {
            queue.write_buffer(&self.births_buf, 0, bytemuck::cast_slice(born));
        }
        // The frame's overflow and fastest start at nothing.
        queue.write_buffer(&self.grown.atoms, 8 * 4, bytemuck::cast_slice(&[0u32, 0u32]));
        // Sleepers changed outside the frames (a restart, a new size of table): the still grid is made
        // before the steps, which must see them.
        let still_first = self.still_dirty;
        if self.still_dirty {
            queue.write_buffer(&self.grown.atoms, 11 * 4, bytemuck::bytes_of(&1u32));
            self.still_dirty = false;
        }
        // Sleeping and waking are once a whole frame of steps: slow motion's part frames end one only
        // when they pass a whole frame's steps, so four quarter frames play as one frame.
        let whole = u64::from(self.steps.max(1));
        let frame_ends = (self.steps_done + u64::from(steps)) / whole > self.steps_done / whole;
        let device = &self.gpu.device;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sand frame") });
        {
            let mut pass = encoder
                .begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("sand"), timestamp_writes: None });
            let per_grain = upper.div_ceil(WG);
            if self.wake_all {
                self.dispatch(&mut pass, P::WakeAll, per_grain);
            }
            if self.relist {
                self.dispatch(&mut pass, P::ListReset, 1);
                self.dispatch(&mut pass, P::Relist, per_grain);
            }
            if still_first {
                self.still_grid(&mut pass);
            }
            if !born.is_empty() {
                self.moving_grid(&mut pass, moving);
                self.dispatch(&mut pass, P::BornCheck, (born.len() as u32).div_ceil(WG));
                self.dispatch(&mut pass, P::BornPlace, 1);
            }
            for _ in 0..steps {
                self.moving_grid(&mut pass, moving);
                pass.set_pipeline(&self.gpu.pipes.list[P::Contact as usize].0);
                pass.set_bind_group(0, &self.contact_groups[self.parity], &[]);
                pass.dispatch_workgroups_indirect(&self.args, 0);
                self.indirect(&mut pass, P::Move, 0);
                self.parity = 1 - self.parity;
            }
            // The frame's end.
            if frame_ends {
                self.moving_grid(&mut pass, moving);
                self.dispatch(&mut pass, P::TopsClear, self.cols.div_ceil(256));
                self.dispatch(&mut pass, P::Touch, per_grain);
                self.dispatch(&mut pass, P::Sleep, per_grain);
                self.still_grid(&mut pass);
            }
            self.dispatch(&mut pass, P::Report, 1);
        }
        self.wake_all = false;
        self.relist = false;
        self.played += 1;
        self.steps_done += u64::from(steps);
        let played = self.played;
        let mut clock = self.clock.lock().expect("the clock");
        clock.collect(device, false);
        let slot = clock.slot_for(device, played);
        encoder.copy_buffer_to_buffer(&self.grown.atoms, 0, slot, 0, (REPORT_WORDS * 4) as u64);
        let done = queue.submit([encoder.finish()]);
        clock.sent(played, done.clone());
        drop(clock);
        self.last = Some(done);
    }

    /// The still grid made again, if any grain slept or woke since it was made.
    fn still_grid(&self, pass: &mut wgpu::ComputePass<'_>) {
        self.dispatch(pass, P::StillArgs, 1);
        self.indirect(pass, P::CountS, 16);
        self.indirect(pass, P::SumAS, 20);
        self.indirect(pass, P::SumBS, 24);
        self.indirect(pass, P::SumCS, 28);
        self.indirect(pass, P::ScatterS, 16);
        self.indirect(pass, P::OrderS, 16);
    }

    fn dispatch(&self, pass: &mut wgpu::ComputePass<'_>, p: P, x: u32) {
        if x == 0 {
            return;
        }
        pass.set_pipeline(&self.gpu.pipes.list[p as usize].0);
        pass.set_bind_group(0, &self.groups[p as usize], &[]);
        pass.dispatch_workgroups(x, 1, 1);
    }

    /// A pass whose workgroups the card worked out (`word` of `args`).
    fn indirect(&self, pass: &mut wgpu::ComputePass<'_>, p: P, word: u64) {
        pass.set_pipeline(&self.gpu.pipes.list[p as usize].0);
        pass.set_bind_group(0, &self.groups[p as usize], &[]);
        pass.dispatch_workgroups_indirect(&self.args, word * 4);
    }

    /// The moving grid of the awake list, with `bins` bins.
    fn moving_grid(&self, pass: &mut wgpu::ComputePass<'_>, bins: u32) {
        self.dispatch(pass, P::Args, 1);
        self.indirect(pass, P::CountM, 0);
        self.dispatch(pass, P::SumAM, bins / buffers::BLOCK);
        self.dispatch(pass, P::SumBM, 1);
        self.dispatch(pass, P::SumCM, (bins + 1).div_ceil(256));
        self.indirect(pass, P::ScatterM, 0);
        self.indirect(pass, P::OrderM, 0);
    }

    /// Waits for every frame sent, and reads their reports.
    pub fn wait(&mut self) {
        let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        self.clock.lock().expect("the clock").collect(&self.gpu.device, true);
    }

    fn read_words(&self, buffer: &wgpu::Buffer, from_word: u64, words: u64) -> Vec<u32> {
        bytemuck::pod_collect_to_vec(&self.read_bytes(buffer, from_word * 4, words * 4))
    }

    fn read_bytes(&self, buffer: &wgpu::Buffer, from: u64, bytes: u64) -> Vec<u8> {
        if bytes == 0 {
            return Vec::new();
        }
        let device = &self.gpu.device;
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sand read"),
            size: bytes,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sand read") });
        encoder.copy_buffer_to_buffer(buffer, from, &staging, 0, bytes);
        self.gpu.queue.submit([encoder.finish()]);
        staging.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        staging.slice(..).get_mapped_range().expect("mapped").to_vec()
    }

    /// Every grain born so far, by serial (the gone with `alive` false). Waits for the card: for
    /// tests and measuring, never for a frame.
    pub fn read(&self) -> Vec<GrainOut> {
        self.read_gpu().iter().map(GrainGpu::out).collect()
    }

    /// Grains born so far, read from the card (waits for it).
    pub fn exact_count(&self) -> u32 {
        self.read_words(&self.grown.atoms, 5, 1)[0]
    }

    /// The grains of serials `from` up to `to`, as the card holds them (waits for it).
    pub fn read_range(&self, from: u32, to: u32) -> Vec<GrainGpu> {
        let n = u64::from(to.saturating_sub(from));
        bytemuck::pod_collect_to_vec(&self.read_bytes(
            &self.grown.grains,
            u64::from(from) * GRAIN_BYTES,
            n * GRAIN_BYTES,
        ))
    }

    /// Each grain's flags and slow frames (`info[1]`) and its last touches (`force.w`), for tests.
    #[cfg(feature = "test-scenes")]
    pub fn flags(&self) -> Vec<(u32, u32)> {
        let grains = self.read_gpu();
        let force: Vec<[u32; 4]> =
            bytemuck::pod_collect_to_vec(&self.read_bytes(&self.grown.force, 0, grains.len() as u64 * 16));
        grains.iter().zip(&force).map(|(g, f)| (g.info[1], f[3])).collect()
    }

    pub(crate) fn read_gpu(&self) -> Vec<GrainGpu> {
        let count = self.read_words(&self.grown.atoms, 5, 1)[0];
        bytemuck::pod_collect_to_vec(&self.read_bytes(&self.grown.grains, 0, u64::from(count) * GRAIN_BYTES))
    }

    /// The grains' buffer, for the drawing.
    pub fn buffers(&self) -> GrainBuffers<'_> {
        GrainBuffers { grains: &self.grown.grains, count: self.upper() }
    }

    /// The most grains this body may hold (tests: a small limit).
    pub fn set_most_grains(&mut self, most: u32) {
        self.most = most.clamp(1, MOST_GRAINS);
    }

    /// Fills, before the first frame: each packed in its outline and settled there (the outlines
    /// are walls while they settle, for up to 4 s of physics or until nothing moves faster than
    /// 1 px a second), then topped up with grains in the room left and settled again, up to three
    /// passes; then the outlines go, and frame 0 is the settled fills.
    pub fn fill(&mut self, fills: &[Fill]) {
        if fills.is_empty() {
            return;
        }
        let course = self.field.clone();
        let least = bpe_water::drops::LEAST_WALL * self.layout.cell;
        let mut walled = course.clone();
        for f in fills {
            if f.outline.len() >= 3 {
                let wall = bpe_water::Solid::Polygon { points: f.outline.clone(), filled: false, thickness: least };
                walled.add_part(&bpe_water::Part { solids: vec![wall], cut: vec![], wetting: 1.0 }, 1, least);
            }
        }
        self.put_field(&walled);
        // Packed grains settle lower than they were packed (rows of the largest grain close up), so
        // a settled fill is topped up with grains in the room left, up to three times.
        let largest = self.kinds.iter().map(|k| k.largest()).fold(1.0f32, f32::max);
        self.wait();
        let first = self.sync_count();
        // Which fill each grain born here came from, by serial from `first`.
        let mut owners: Vec<usize> = Vec::new();
        for pass in 0..FILL_PASSES {
            let mut taken = crate::pour::Discs::new(largest);
            let mut held = 0usize;
            if pass > 0 {
                for g in self.read().iter().filter(|g| g.alive) {
                    let shapes = &self.shapes[(g.kind as usize).min(self.shapes.len() - 1)];
                    taken.add(g.at, shapes.get(g.shape, g.size).reach * g.size);
                    held += 1;
                }
            }
            let mut born = Vec::new();
            let mut from = Vec::new();
            for (k, f) in fills.iter().enumerate() {
                let kind = (f.kind as usize).min(self.kinds.len() - 1);
                born.extend(crate::pour::pack(
                    f,
                    &self.kinds[kind],
                    &self.shapes[kind],
                    &walled,
                    0.5 * least + 0.5,
                    k as u32,
                    pass,
                    &mut taken,
                ));
                from.resize(born.len(), k);
            }
            if born.is_empty() || (pass > 0 && born.len() * 50 < held) {
                break;
            }
            let added = self.add(&born) as usize;
            owners.extend_from_slice(&from[..added.min(from.len())]);
            for f in 0..FILL_SETTLE {
                self.play(self.steps, &[]);
                if f % 15 == 14 {
                    self.wait();
                    if self.report().fastest < 1.0 {
                        break;
                    }
                }
            }
        }
        self.level_fills(fills, first, &owners);
        self.put_field(&course);
        self.wake_all = true;
        self.relist = true;
        self.still_dirty = true;
        self.steps_done = 0;
        self.frames = 0;
    }

    /// A settled fill's colour levels by where its grains came to rest: `level + bands · height / 100`
    /// over its outline's bottom (packing set them by where they were placed, and grains settle by
    /// different amounts, so bands would come out uneven).
    fn level_fills(&mut self, fills: &[Fill], first: u32, owners: &[usize]) {
        if owners.is_empty() {
            return;
        }
        self.wait();
        let end = first + owners.len() as u32;
        let mut grains = self.read_range(first, end);
        let bottoms: Vec<f32> =
            fills.iter().map(|f| f.outline.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max)).collect();
        for (g, &k) in grains.iter_mut().zip(owners) {
            let f = &fills[k];
            let level = crate::pour::level_at(f.level, f.bands / 100.0, bottoms[k] - g.pose[1]);
            g.info[0] = (g.info[0] & 0xffff) | (u32::from(level) << 16);
        }
        self.gpu.queue.write_buffer(&self.grown.grains, u64::from(first) * GRAIN_BYTES, bytemuck::cast_slice(&grains));
    }

    /// Each grain's neighbours in walking order (the moving grid made first), for tests.
    #[cfg(feature = "test-scenes")]
    pub fn candidates(&mut self) -> Vec<Vec<u32>> {
        const MOST: usize = 256;
        let count = self.sync_count();
        let device = &self.gpu.device;
        let out =
            storage(device, "sand candidates", u64::from(count.max(1)) * MOST as u64 * 4, wgpu::BufferUsages::empty());
        let entries: Vec<wgpu::BindGroupEntry> = ENTRIES[P::Cands as usize]
            .1
            .iter()
            .map(|&b| wgpu::BindGroupEntry {
                binding: b,
                resource: match b {
                    0 => self.frame_uniform.as_entire_binding(),
                    1 => self.grown.grains.as_entire_binding(),
                    3 => self.shapes_buf.as_entire_binding(),
                    7 => self.grown.grid.as_entire_binding(),
                    8 => self.grown.atoms.as_entire_binding(),
                    11 => self.args.as_entire_binding(),
                    _ => out.as_entire_binding(),
                },
            })
            .collect();
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cs_cands"),
            layout: &self.gpu.pipes.list[P::Cands as usize].1,
            entries: &entries,
        });
        let moving = (2 * count + 128).next_power_of_two().clamp(LEAST_TABLE, self.grown.sec.table);
        let fr = self.frame_gpu(moving, 0);
        self.gpu.queue.write_buffer(&self.frame_uniform, 0, bytemuck::bytes_of(&fr));
        if self.still_dirty {
            self.gpu.queue.write_buffer(&self.grown.atoms, 11 * 4, bytemuck::bytes_of(&1u32));
            self.still_dirty = false;
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sand cands") });
        {
            let mut pass =
                encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: None });
            let per_grain = count.div_ceil(WG);
            if self.relist {
                self.dispatch(&mut pass, P::ListReset, 1);
                self.dispatch(&mut pass, P::Relist, per_grain);
                self.relist = false;
            }
            self.dispatch(&mut pass, P::StillArgs, 1);
            self.indirect(&mut pass, P::CountS, 16);
            self.indirect(&mut pass, P::SumAS, 20);
            self.indirect(&mut pass, P::SumBS, 24);
            self.indirect(&mut pass, P::SumCS, 28);
            self.indirect(&mut pass, P::ScatterS, 16);
            self.indirect(&mut pass, P::OrderS, 16);
            self.moving_grid(&mut pass, moving);
            pass.set_pipeline(&self.gpu.pipes.list[P::Cands as usize].0);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(per_grain.max(1), 1, 1);
        }
        self.gpu.queue.submit([encoder.finish()]);
        let words = self.read_words(&out, 0, u64::from(count) * MOST as u64);
        (0..count as usize)
            .map(|i| {
                let base = i * MOST;
                let n = (words[base] as usize).min(MOST - 1);
                words[base + 1..base + 1 + n].to_vec()
            })
            .collect()
    }

    /// Puts grains to sleep at once (frozen where they are), for tests.
    #[cfg(feature = "test-scenes")]
    pub fn put_to_sleep(&mut self, serials: &[u32]) {
        let mut grains = self.read_gpu();
        for &s in serials {
            if let Some(g) = grains.get_mut(s as usize) {
                g.info[1] |= crate::grain::ASLEEP;
                g.vel = [0.0; 4];
            }
        }
        self.gpu.queue.write_buffer(&self.grown.grains, 0, bytemuck::cast_slice(&grains));
        self.relist = true;
        self.still_dirty = true;
    }

    /// The body's restart point (waits for the card).
    pub fn state(&self) -> SandState {
        let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        let grains = self.read_gpu();
        let n = grains.len() as u64 * u64::from(crate::numbers::HISTORY);
        let springs = [0, 1].map(|k| {
            let words = self.read_words(&self.grown.hist[k], 0, 2 * n);
            words.chunks_exact(2).map(|w| [w[0], w[1]]).collect::<Vec<[u32; 2]>>()
        });
        let head = self.read_words(&self.grown.atoms, 0, u64::from(HEAD));
        SandState {
            kinds: self.kinds.clone(),
            gravity: self.gravity,
            field: self.field.clone(),
            grains,
            springs,
            parity: self.parity as u8,
            left: head[6],
            dropped: head[7],
            born: head[14],
            frames: self.frames,
            played: self.played,
            steps_done: self.steps_done,
            spouts: self.spouts.clone(),
            pouring: self.pouring.clone(),
            most: self.most,
        }
    }

    /// A body that plays on exactly as the one `state` was taken from.
    pub fn from_state(gpu: Arc<SandGpu>, state: &SandState) -> Sand {
        let mut sand = Sand::new(gpu, &state.field, state.gravity, &state.kinds);
        let count = state.grains.len() as u32;
        sand.room_for(count);
        let queue = &sand.gpu.queue;
        queue.write_buffer(&sand.grown.grains, 0, bytemuck::cast_slice(&state.grains));
        for k in 0..2 {
            let words: Vec<u32> = state.springs[k].iter().flatten().copied().collect();
            if !words.is_empty() {
                queue.write_buffer(&sand.grown.hist[k], 0, bytemuck::cast_slice(&words));
            }
        }
        let head = [count, state.left, state.dropped];
        queue.write_buffer(&sand.grown.atoms, 5 * 4, bytemuck::cast_slice(&head));
        queue.write_buffer(&sand.grown.atoms, 14 * 4, bytemuck::bytes_of(&state.born));
        sand.parity = usize::from(state.parity & 1);
        sand.frames = state.frames;
        sand.played = state.played;
        sand.steps_done = state.steps_done;
        sand.spouts = state.spouts.clone();
        sand.pouring = state.pouring.clone();
        sand.most = state.most.clamp(1, MOST_GRAINS);
        sand.known_at = (state.played, count);
        sand.relist = true;
        sand.still_dirty = true;
        sand
    }

    /// The card's bytes this body holds.
    pub fn card_bytes(&self) -> u64 {
        let g = &self.grown;
        g.grains.size() + g.force.size() + g.hist[0].size() + g.hist[1].size() + g.grid.size() + g.atoms.size()
    }
}
