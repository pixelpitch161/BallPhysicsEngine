//! The light engine on the graphics card: one program traces paths (`trace/*.wgsl`) and adds their light into whole
//! number sums; a second turns the sums into a picture (`trace/resolve.wgsl`). Work is sent in batches of roots so no
//! single dispatch runs long (Windows resets a card whose work takes about two seconds).

use crate::optics::cie;
use crate::pack::{self, GLight, GParams, Packed, Roots};
use crate::path::{EventKind, ProbeEvent, ProbeRay, pcg};
use crate::scene::{LightScene, View};
use glam::Vec2;
use std::time::Instant;

/// How a frame's light is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    /// Neighbouring paths traced together and the strip between them filled (the spec's "fans").
    Strips,
    /// Every path on its own as lines.
    Lines,
}

/// How a path's moment picks the table's pose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MomentMode {
    /// Blend the two pose keys either side (what the engine does).
    Lerp,
    /// The nearest key (only for measuring the other way of serving moments).
    Nearest,
}

/// One frame's request.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameDesc {
    pub width: u32,
    pub height: u32,
    pub view: View,
    pub draw: Draw,
    /// Samples of every light (each its own wavelengths, moment and lamp point).
    pub samples: u32,
    /// Slices each sample's spread is cut into (one thread each); 0 lets the picture's size pick them for each light
    /// (`pack::slices_for`, about four pixels a slice), the default.
    pub slices: u32,
    /// Lines only: paths a slice sends.
    pub paths_per_root: u32,
    /// Lone paths a strip sends on where it is scattered (white surfaces, frosted glass, smoke).
    pub scatter_samples: u32,
    /// The frame number: chooses every path, never the clock.
    pub frame: u64,
    pub exposure: f32,
    pub moment_mode: MomentMode,
}

impl FrameDesc {
    /// A frame of the whole table at `width × height`, strips, with `samples` samples.
    pub fn new(scene: &LightScene, width: u32, height: u32, samples: u32) -> Self {
        Self {
            width,
            height,
            view: scene.whole_table(),
            draw: Draw::Strips,
            samples,
            slices: 0,
            paths_per_root: 16,
            scatter_samples: 8,
            frame: 0,
            exposure: 1.0,
            moment_mode: MomentMode::Lerp,
        }
    }
}

/// What a pass cost.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawStats {
    pub roots: u32,
    /// Milliseconds from the first batch sent to the last one finished.
    pub gpu_ms: f64,
    /// Batches sent, and the longest one's milliseconds (Windows resets a card whose batch runs two seconds).
    pub batches: u32,
    pub longest_batch_ms: f64,
    /// Records the tracing wrote (each a strip segment's fill, a line or a point).
    pub records: u64,
    /// Tasks handed on from one thread to relay passes, and the most work one thread did in one pass (a path step
    /// or a record each).
    pub handed_on: u64,
    pub most_work: u32,
}

/// Roots sent to the card in one go, for a picture of [`BATCH_PIXELS`] or fewer.
pub const BATCH_ROOTS: u32 = 4096;
/// The picture size [`BATCH_ROOTS`] is for; a bigger picture sends fewer roots at a time (a root's lines are longer
/// in pixels), so that no batch runs long enough for Windows to reset the card (two seconds).
pub const BATCH_PIXELS: u32 = 540 * 960;
/// The fewest roots in one batch.
pub const BATCH_FEWEST: u32 = 256;
/// The most roots in one batch.
pub const MOST_BATCH_ROOTS: u32 = 1 << 17;
/// Milliseconds one batch's tracing should take at most (Windows resets a card whose work runs about two seconds;
/// the batch after a slower one is halved).
pub const BATCH_MS: f64 = 300.0;

/// The roots the first batch of a picture of `width × height` sends: by the picture's size only. Later batches follow
/// the card's speed (`LightEngine::draw`), which never changes the picture.
pub fn batch_roots(width: u32, height: u32) -> u32 {
    let pixels = u64::from(width.max(1)) * u64::from(height.max(1));
    let n = u64::from(BATCH_ROOTS) * u64::from(BATCH_PIXELS) / pixels.max(u64::from(BATCH_PIXELS));
    (n as u32).max(BATCH_FEWEST)
}
/// Records one batch's tracing may write at most (a strip segment's fill, a line, a point), when the device's storage
/// binding holds them; a batch that writes more is sent again in halves. Words a record takes (`trace/deposit.wgsl`).
pub const RECORD_CAP: u32 = 1 << 21;
const REC_WORDS: u32 = 20;
/// Words a task handed on takes (`SPILL_WORDS` in `trace/strips.wgsl`), and the tasks there is room for: one for
/// every [`SPILL_PER`] records.
const SPILL_WORDS: u32 = 68;
const SPILL_PER: u32 = 8;
/// Relay passes sent after the roots before the processor looks whether more are needed (an empty one costs next to
/// nothing).
const RELAY_ROUND: u32 = 8;
/// Relay passes one batch may take; tasks still waiting after them are dropped. Kept above `HAND_ON_DEPTH` (48,
/// `trace/strips.wgsl`), where a root's hand-ons stop, so this is never reached.
const RELAY_MOST: u32 = 64;
/// The counters' words (`C_*` in `trace/params.wgsl`).
const COUNTER_WORDS: usize = 16;
const C_RECORDS: usize = 0;
const C_MOST: usize = 1;
const C_SPILLS: usize = 4;
const C_TO: usize = 6;
const C_GROUPS: usize = 8;
/// `options` bit 1 (`OPT_NO_HAND_ON` in `trace/params.wgsl`): every root finishes on its own thread.
const OPT_NO_HAND_ON: u32 = 2;
/// A picture copied into a texture ([`LightEngine::picture_into`]) is a multiple of this many pixels wide.
pub const PICTURE_ALIGN: u32 = 64;
/// Events a test ray writes at most.
pub const PROBE_EVENTS: usize = 32;
const PROBE_WORDS: usize = 8;
const RAY_WORDS: usize = 12;

/// The engine and its pictures.
pub struct LightEngine {
    device: wgpu::Device,
    queue: wgpu::Queue,
    trace_layout: wgpu::BindGroupLayout,
    trace_module: wgpu::ShaderModule,
    trace_pipeline_layout: wgpu::PipelineLayout,
    /// Made when first needed: a software card takes a minute or more to build each.
    trace: Option<wgpu::ComputePipeline>,
    relay: Option<wgpu::ComputePipeline>,
    probe: Option<wgpu::ComputePipeline>,
    fill_layout: wgpu::BindGroupLayout,
    fill_pipeline_layout: wgpu::PipelineLayout,
    fill: Option<wgpu::ComputePipeline>,
    /// The tracing pass's records, made on the first frame.
    records: Option<wgpu::Buffer>,
    /// The tracing pass's counters (`C_*` in `trace/params.wgsl`): records written, the most work one thread did,
    /// tasks handed on, the relay pass's window and its workgroups.
    counters: wgpu::Buffer,
    /// The next relay pass's workgroups, copied from the counters.
    groups: wgpu::Buffer,
    resolve_layout: wgpu::BindGroupLayout,
    resolve: wgpu::ComputePipeline,
    /// The sums, six words a pixel.
    sums: Option<wgpu::Buffer>,
    out8: Option<wgpu::Buffer>,
    texture: Option<wgpu::Texture>,
    size: (u32, u32),
    passes: u32,
    k_scale: f32,
    exposure: f32,
    /// Roots a batch sends, when the caller picks it instead of the picture's size.
    batch: Option<u32>,
    /// The batch size the last pass ended on.
    last_batch: Option<u32>,
    /// Records a batch has room for.
    room: u32,
    /// Speed-ups turned off (`Params::options`).
    options: u32,
}

fn storage_entry(binding: u32, read_only: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

impl LightEngine {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        // As many records (and tasks handed on) as one storage binding of the device holds, up to `RECORD_CAP`.
        let limits = device.limits();
        let binding = limits.max_storage_buffer_binding_size.min(limits.max_buffer_size);
        let per_record = u64::from(REC_WORDS) * 4 + u64::from(SPILL_WORDS) * 4 / u64::from(SPILL_PER);
        let room = (binding / per_record).min(u64::from(RECORD_CAP)) as u32;
        let trace_src = include_str!(concat!(env!("OUT_DIR"), "/light.wgsl"));
        let resolve_src = include_str!(concat!(env!("OUT_DIR"), "/resolve.wgsl"));
        let trace_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("light trace"),
            source: wgpu::ShaderSource::Wgsl(trace_src.into()),
        });
        let resolve_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("light resolve"),
            source: wgpu::ShaderSource::Wgsl(resolve_src.into()),
        });
        let mut entries = vec![uniform_entry(0)];
        for b in [1, 2, 4, 5, 6, 7] {
            entries.push(storage_entry(b, true));
        }
        entries.push(storage_entry(8, false));
        entries.push(storage_entry(10, false));
        let trace_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("light trace"),
            entries: &entries,
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("light trace"),
            bind_group_layouts: &[Some(&trace_layout)],
            immediate_size: 0,
        });
        let fill_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("light fill"),
            entries: &[uniform_entry(0), storage_entry(8, false), storage_entry(9, false)],
        });
        let fill_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("light fill"),
            bind_group_layouts: &[Some(&fill_layout)],
            immediate_size: 0,
        });
        let resolve_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("light resolve"),
            entries: &[
                uniform_entry(0),
                storage_entry(1, true),
                storage_entry(2, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba16Float,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
            ],
        });
        let rlayout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("light resolve"),
            bind_group_layouts: &[Some(&resolve_layout)],
            immediate_size: 0,
        });
        let resolve = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("light resolve"),
            layout: Some(&rlayout),
            module: &resolve_module,
            entry_point: Some("resolve_main"),
            compilation_options: Default::default(),
            cache: None,
        });
        let counters = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("light counters"),
            size: COUNTER_WORDS as u64 * 4,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let groups = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("light relay groups"),
            size: 12,
            usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            device,
            queue,
            trace_layout,
            trace_module,
            trace_pipeline_layout: layout,
            trace: None,
            relay: None,
            probe: None,
            resolve_layout,
            resolve,
            sums: None,
            out8: None,
            texture: None,
            size: (0, 0),
            passes: 0,
            k_scale: 1.0,
            exposure: 1.0,
            batch: None,
            last_batch: None,
            fill_layout,
            fill_pipeline_layout,
            fill: None,
            records: None,
            counters,
            groups,
            room,
            options: 0,
        }
    }

    /// Turns speed-ups off, for the tests that compare the picture with and without them: bit 0 saved strips (every
    /// reflected strip traced again from the light), bit 1 handing on (every root finishes on its own thread).
    #[doc(hidden)]
    pub fn set_options(&mut self, options: u32) {
        self.options = options;
    }

    fn pipeline(&self, entry: &str) -> wgpu::ComputePipeline {
        self.make_pipeline(&self.trace_pipeline_layout, entry)
    }

    fn make_pipeline(&self, layout: &wgpu::PipelineLayout, entry: &str) -> wgpu::ComputePipeline {
        self.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entry),
            layout: Some(layout),
            module: &self.trace_module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: None,
        })
    }

    /// The tracing pass's records (`trace/deposit.wgsl`), made once.
    fn records(&mut self) -> wgpu::Buffer {
        self.records
            .get_or_insert_with(|| {
                self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("light records"),
                    size: (u64::from(self.room) * u64::from(REC_WORDS)
                        + u64::from(self.room / SPILL_PER) * u64::from(SPILL_WORDS))
                    .max(4)
                        * 4,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            })
            .clone()
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    fn storage<T: bytemuck::Pod>(&self, label: &str, data: &[T]) -> wgpu::Buffer {
        let bytes: &[u8] = bytemuck::cast_slice(data);
        // An empty list still binds one (zeroed) element: the program's types need that much.
        let size = (bytes.len() as u64).max(std::mem::size_of::<T>() as u64).max(16).next_multiple_of(4);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        if !bytes.is_empty() {
            self.queue.write_buffer(&buffer, 0, bytes);
        }
        buffer
    }

    fn uniform(&self, params: &GParams) -> wgpu::Buffer {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("light params"),
            size: std::mem::size_of::<GParams>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buffer, 0, bytemuck::bytes_of(params));
        buffer
    }

    fn bind(&self, uniform: &wgpu::Buffer, packed: &Packed, tables: &[f32], out: &wgpu::Buffer) -> wgpu::BindGroup {
        // The poses are in the tables (`pack`): the card has room for eight storage buffers in one program.
        let bufs = [
            (1, self.storage("light pieces", &packed.pieces)),
            (2, self.storage("light segs", &packed.segs)),
            (4, self.storage("light nodes", &packed.nodes)),
            (5, self.storage("light materials", &packed.materials)),
            (6, self.storage("light lights", &packed.lights)),
            (7, self.storage("light tables", tables)),
        ];
        let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }];
        for (binding, b) in &bufs {
            entries.push(wgpu::BindGroupEntry { binding: *binding, resource: b.as_entire_binding() });
        }
        entries.push(wgpu::BindGroupEntry { binding: 8, resource: out.as_entire_binding() });
        entries.push(wgpu::BindGroupEntry { binding: 10, resource: self.counters.as_entire_binding() });
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("light trace"),
            layout: &self.trace_layout,
            entries: &entries,
        })
    }

    fn ensure_size(&mut self, w: u32, h: u32) {
        if self.size == (w, h) && self.sums.is_some() {
            return;
        }
        let pixels = u64::from(w) * u64::from(h);
        self.sums = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("light sums"),
            size: (pixels * 24).max(16),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
        self.out8 = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("light picture 8"),
            size: (pixels * 4).max(16),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        }));
        self.texture = Some(self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("light picture"),
            size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        }));
        self.size = (w, h);
        self.last_batch = None;
    }

    /// Clears the sums and draws one pass.
    pub fn draw(&mut self, scene: &LightScene, frame: &FrameDesc) -> DrawStats {
        self.ensure_size(frame.width, frame.height);
        let mut encoder =
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("light clear") });
        encoder.clear_buffer(self.sums.as_ref().expect("sized"), 0, None);
        self.queue.submit([encoder.finish()]);
        self.passes = 0;
        self.add_pass(scene, frame)
    }

    /// Adds one more pass to the sums (a new set of samples; the frame number and pass count choose them). Passes
    /// are meant to share the first pass's frame but for its number: the sums keep the first pass's scale. A pass of
    /// another picture size starts again, as [`draw`](Self::draw) does.
    pub fn add_pass(&mut self, scene: &LightScene, frame: &FrameDesc) -> DrawStats {
        if self.passes > 0 && self.size != (frame.width, frame.height) {
            return self.draw(scene, frame);
        }
        self.ensure_size(frame.width, frame.height);
        let roots = Roots { samples: frame.samples.max(1), slices: frame.slices };
        let packed = pack::pack(scene, frame.view, frame.width, frame.height, roots);
        let mut params = packed.params;
        if self.passes == 0 {
            self.k_scale = params.k_scale;
        }
        params.k_scale = self.k_scale;
        params.mode = match frame.draw {
            Draw::Strips => 0,
            Draw::Lines => 1,
        };
        params.nearest = u32::from(frame.moment_mode == MomentMode::Nearest);
        params.paths_per_root = frame.paths_per_root.clamp(1, 256);
        params.scatter_samples = frame.scatter_samples.clamp(1, 256);
        params.pass_seed =
            pcg(frame.frame as u32 ^ pcg((frame.frame >> 32) as u32 ^ pcg(self.passes.wrapping_add(0x51ed))));
        self.exposure = frame.exposure;
        if self.trace.is_none() {
            self.trace = Some(self.pipeline("trace_main"));
        }
        if self.relay.is_none() {
            self.relay = Some(self.pipeline("relay_main"));
        }
        if self.fill.is_none() {
            self.fill = Some(self.make_pipeline(&self.fill_pipeline_layout, "fill_main"));
        }
        let cap = self.room;
        let spill_cap = cap / SPILL_PER;
        params.record_cap = cap;
        params.spill_cap = spill_cap;
        let total = params.total_roots;
        let start = Instant::now();
        let uniform = self.uniform(&params);
        let records = self.records();
        let group = self.bind(&uniform, &packed, &packed.tables, &records);
        let fill_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("light fill"),
            layout: &self.fill_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 8, resource: records.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 9, resource: self.sums.as_ref().expect("sized").as_entire_binding() },
            ],
        });
        let first = self.batch.unwrap_or_else(|| batch_roots(frame.width, frame.height)).max(1);
        let most = self.batch.unwrap_or(MOST_BATCH_ROOTS).max(1);
        let mut batches = 0;
        let mut longest: f64 = 0.0;
        let (mut records_all, mut handed_on, mut most_work) = (0u64, 0u64, 0u32);
        // The picture never depends on how the roots are batched (each record carries its own seed, and whole
        // numbers add up the same in any order), so the batch follows the card: a root is one thread, and a thread
        // alone is slow (its steps wait on memory one after another), so the card is quick only with many roots at
        // once. After each batch the next is doubled while tracing took under half of `BATCH_MS`, halved when it took
        // longer, and kept to half the room at the records and hand-ons per root just seen; a batch that overflows
        // the room is sent again as two halves. A single root that overflows is sent again with hand-ons off, on its
        // own thread (one thread writes its records in order, and the root's work budget keeps them under the room).
        // A frame starts from the size the last one ended on.
        let mut size = self.last_batch.unwrap_or(first).min(most);
        let mut next = 0;
        let mut again: Vec<(u32, u32, bool)> = Vec::new();
        loop {
            let (offset, n, alone) = match again.pop() {
                Some(range) => range,
                None if next < total => {
                    let n = (total - next).min(size);
                    next += n;
                    (next - n, n, false)
                }
                None => break,
            };
            params.options = if alone { self.options | OPT_NO_HAND_ON } else { self.options };
            let t = Instant::now();
            params.root_offset = offset;
            params.n_records = 0;
            params.batch_roots = n;
            self.queue.write_buffer(&uniform, 0, bytemuck::bytes_of(&params));
            // The roots, then relay passes in rounds until no task is left waiting.
            let mut relays = 0;
            let head = loop {
                let mut encoder =
                    self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("light trace") });
                if relays == 0 {
                    encoder.clear_buffer(&self.counters, 0, None);
                    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("light trace"),
                        timestamp_writes: None,
                    });
                    pass.set_bind_group(0, &group, &[]);
                    pass.set_pipeline(self.trace.as_ref().expect("made"));
                    pass.dispatch_workgroups(n.div_ceil(64), 1, 1);
                }
                // A buffer can't be both a pass's storage and where its workgroups come from, so the relay's three
                // numbers are copied out between passes.
                for _ in 0..RELAY_ROUND {
                    {
                        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                            label: Some("light relay"),
                            timestamp_writes: None,
                        });
                        pass.set_bind_group(0, &group, &[]);
                        pass.set_pipeline(self.relay.as_ref().expect("made"));
                        pass.dispatch_workgroups(1, 1, 1);
                    }
                    encoder.copy_buffer_to_buffer(&self.counters, (C_GROUPS * 4) as u64, &self.groups, 0, 12);
                    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("light trace"),
                        timestamp_writes: None,
                    });
                    pass.set_bind_group(0, &group, &[]);
                    pass.set_pipeline(self.trace.as_ref().expect("made"));
                    pass.dispatch_workgroups_indirect(&self.groups, 0);
                }
                self.queue.submit([encoder.finish()]);
                relays += RELAY_ROUND;
                let head: Vec<u32> =
                    bytemuck::cast_slice(&self.read(&self.counters, COUNTER_WORDS as u64 * 4)).to_vec();
                let waiting = head[C_TO] < head[C_SPILLS].min(spill_cap);
                if !waiting || relays >= RELAY_MOST || head[C_RECORDS] > cap || head[C_SPILLS] > spill_cap {
                    break head;
                }
            };
            let written = head[C_RECORDS];
            if (written > cap || head[C_SPILLS] > spill_cap) && !alone {
                // Too many records or tasks handed on for the room: nothing was added to the picture; send the two
                // halves instead, or a lone root again on one thread.
                if n > 1 {
                    let half = n / 2;
                    again.push((offset + half, n - half, false));
                    again.push((offset, half, false));
                    size = half;
                } else {
                    again.push((offset, 1, true));
                }
                continue;
            }
            let trace_ms = t.elapsed().as_secs_f64() * 1000.0;
            records_all += u64::from(written);
            handed_on += u64::from(head[C_SPILLS]);
            most_work = most_work.max(head[C_MOST]);
            let mut want = u64::from(size);
            if trace_ms > BATCH_MS {
                want = u64::from(n / 2);
            } else if trace_ms < BATCH_MS * 0.5 && n >= size {
                want *= 2;
            }
            if written > 0 {
                want = want.min(u64::from(cap / 2) * u64::from(n) / u64::from(written));
            }
            if head[C_SPILLS] > 0 {
                want = want.min(u64::from(spill_cap / 2) * u64::from(n) / u64::from(head[C_SPILLS]));
            }
            size = want.clamp(1, u64::from(most)) as u32;
            let count = written.min(cap);
            if count > 0 {
                params.n_records = count;
                self.queue.write_buffer(&uniform, 0, bytemuck::bytes_of(&params));
                let mut encoder =
                    self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("light fill") });
                {
                    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("light fill"),
                        timestamp_writes: None,
                    });
                    pass.set_pipeline(self.fill.as_ref().expect("made"));
                    pass.set_bind_group(0, &fill_group, &[]);
                    pass.dispatch_workgroups(count.min(65_535), count.div_ceil(65_535), 1);
                }
                self.queue.submit([encoder.finish()]);
                // One batch at a time on the card: the next waits until this one is done.
                let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
            }
            batches += 1;
            longest = longest.max(t.elapsed().as_secs_f64() * 1000.0);
        }
        self.passes += 1;
        self.last_batch = Some(size);
        DrawStats {
            roots: total,
            gpu_ms: start.elapsed().as_secs_f64() * 1000.0,
            batches,
            longest_batch_ms: longest,
            records: records_all,
            handed_on,
            most_work,
        }
    }

    /// Sends `roots` roots a batch instead of the number the picture's size picks ([`batch_roots`]); `None` goes back.
    pub fn set_batch_roots(&mut self, roots: Option<u32>) {
        self.batch = roots;
    }

    /// Passes added since the last [`draw`](Self::draw).
    pub fn passes(&self) -> u32 {
        self.passes
    }

    fn read(&self, buffer: &wgpu::Buffer, bytes: u64) -> Vec<u8> {
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("light read"),
            size: bytes.max(16),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder =
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("light read") });
        encoder.copy_buffer_to_buffer(buffer, 0, &staging, 0, bytes.max(16));
        self.queue.submit([encoder.finish()]);
        staging.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        let out = staging.slice(..).get_mapped_range().expect("mapped").to_vec();
        out[..bytes as usize].to_vec()
    }

    /// The raw sums: six words a pixel.
    pub fn raw_sums(&self) -> Vec<u32> {
        let (w, h) = self.size;
        let bytes = u64::from(w) * u64::from(h) * 24;
        bytemuck::cast_slice(&self.read(self.sums.as_ref().expect("drawn"), bytes)).to_vec()
    }

    /// XYZ per pixel, light per square metre, the passes averaged.
    pub fn sums(&self) -> Vec<[f64; 3]> {
        let raw = self.raw_sums();
        let k = 1.0 / (f64::from(self.k_scale) * f64::from(self.passes.max(1)));
        raw.chunks_exact(6)
            .map(|c| std::array::from_fn(|i| (f64::from(c[2 * i + 1]) * 4_294_967_296.0 + f64::from(c[2 * i])) * k))
            .collect()
    }

    fn run_resolve(&self) {
        let (w, h) = self.size;
        let wb = cie::white_balance();
        let r: [f32; 8] = [
            f32::from_bits(w),
            f32::from_bits(h),
            (1.0 / (f64::from(self.k_scale) * f64::from(self.passes.max(1)))) as f32,
            self.exposure,
            wb[0] as f32,
            wb[1] as f32,
            wb[2] as f32,
            16.0,
        ];
        let uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("light resolve"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&uniform, 0, bytemuck::cast_slice(&r));
        let view = self.texture.as_ref().expect("drawn").create_view(&wgpu::TextureViewDescriptor::default());
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("light resolve"),
            layout: &self.resolve_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: self.sums.as_ref().expect("drawn").as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: self.out8.as_ref().expect("drawn").as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&view) },
            ],
        });
        let mut encoder =
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("light resolve") });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("light resolve"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.resolve);
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups(w.div_ceil(8), h.div_ceil(8), 1);
        }
        self.queue.submit([encoder.finish()]);
    }

    /// Sets the exposure the next picture is resolved with.
    pub fn set_exposure(&mut self, exposure: f32) {
        self.exposure = exposure;
    }

    /// Resolves the sums and reads the picture back as sRGB RGBA8, rows from the top.
    pub fn picture_srgb8(&mut self) -> Vec<u8> {
        self.run_resolve();
        let (w, h) = self.size;
        self.read(self.out8.as_ref().expect("drawn"), u64::from(w) * u64::from(h) * 4)
    }

    /// Resolves the sums and copies the picture as dithered sRGB8 (the bytes [`picture_srgb8`](Self::picture_srgb8)
    /// reads) into `texture`, an `Rgba8Unorm` texture of the picture's size made with `COPY_DST` (the editor's stage
    /// shows it). Nothing is read back: the copy is queued after the resolve on the engine's queue.
    ///
    /// # Panics
    /// When the picture's width is not a multiple of [`PICTURE_ALIGN`] (a copied row must be 256 bytes aligned) or the
    /// texture is another size.
    pub fn picture_into(&mut self, texture: &wgpu::Texture) {
        let (w, h) = self.size;
        assert!(
            w % PICTURE_ALIGN == 0,
            "a picture copied into a texture is a multiple of {PICTURE_ALIGN} wide, not {w}"
        );
        assert_eq!((texture.width(), texture.height()), (w, h), "the texture is the picture's size");
        self.run_resolve();
        let mut encoder =
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("light picture copy") });
        encoder.copy_buffer_to_texture(
            wgpu::TexelCopyBufferInfo {
                buffer: self.out8.as_ref().expect("drawn"),
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            },
            texture.as_image_copy(),
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([encoder.finish()]);
    }

    /// Resolves the sums into the linear Rgba16Float picture (for the shared finish).
    pub fn picture_texture(&mut self) -> &wgpu::Texture {
        self.run_resolve();
        self.texture.as_ref().expect("drawn")
    }

    /// Follows test rays on the card, each by its choice bits; their events in order.
    pub fn probe(&mut self, scene: &LightScene, rays: &[ProbeRay]) -> Vec<Vec<ProbeEvent>> {
        if rays.is_empty() {
            return Vec::new();
        }
        if self.probe.is_none() {
            self.probe = Some(self.pipeline("probe_main"));
        }
        let mut packed = pack::pack(scene, scene.whole_table(), 16, 16, Roots { samples: 1, slices: 1 });
        let mut params = packed.params;
        params.mode = 2;
        params.n_rays = rays.len() as u32;
        params.ray_offset = packed.tables.len() as u32;
        for r in rays {
            let words: [f32; RAY_WORDS] = [
                r.pos.x,
                r.pos.y,
                r.dir.x,
                r.dir.y,
                r.wavelength,
                r.moment,
                f32::from_bits(r.choices as u32),
                f32::from_bits((r.choices >> 32) as u32),
                f32::from_bits(r.seed),
                0.0,
                0.0,
                0.0,
            ];
            packed.tables.extend_from_slice(&words);
        }
        packed.lights = vec![GLight::default()];
        let words = rays.len() * PROBE_EVENTS * PROBE_WORDS;
        let out = self.storage("light probe", &vec![u32::MAX; words]);
        let uniform = self.uniform(&params);
        let tables = std::mem::take(&mut packed.tables);
        let group = self.bind(&uniform, &packed, &tables, &out);
        let mut encoder =
            self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("light probe") });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("light probe"),
                timestamp_writes: None,
            });
            pass.set_pipeline(self.probe.as_ref().expect("made"));
            pass.set_bind_group(0, &group, &[]);
            pass.dispatch_workgroups((rays.len() as u32).div_ceil(64), 1, 1);
        }
        self.queue.submit([encoder.finish()]);
        let raw: Vec<u32> = bytemuck::cast_slice(&self.read(&out, (words * 4) as u64)).to_vec();
        raw.chunks_exact(PROBE_EVENTS * PROBE_WORDS)
            .map(|ray| {
                ray.chunks_exact(PROBE_WORDS)
                    .take_while(|e| e[2] != u32::MAX)
                    .map(|e| ProbeEvent {
                        pos: Vec2::new(f32::from_bits(e[0]), f32::from_bits(e[1])),
                        kind: EventKind::from_code(e[2]),
                        piece: e[3] as i32,
                        energy: f32::from_bits(e[4]),
                        s_share: f32::from_bits(e[5]),
                        time_ns: f32::from_bits(e[6]),
                        medium_after: e[7] as i32,
                    })
                    .collect()
            })
            .collect()
    }
}
