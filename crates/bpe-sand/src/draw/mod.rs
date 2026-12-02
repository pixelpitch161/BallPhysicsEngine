//! The sand drawn on the card (the spec's section 4): grains as small lit stones over a plain back
//! and the solids, from a live body's grains ([`crate::GrainBuffers`]) or a take's moment
//! ([`TakeMoment`]), which is put on the card laid out as the body's so both are drawn by one path
//! (`shaders/grains.wgsl`). [`palette`]: the sketch's colours. [`sets`] (feature `test-scenes`):
//! grains laid out by hand for the drawing's tests and its pinned picture.

use std::sync::Arc;

use bpe_water::draw::View;
use bpe_water::{Layout, SolidField};

use crate::grain::{ALIVE, GrainGpu};
use crate::kind::SandKind;
use crate::shape::Shapes;
use crate::take::{TakeMoment, per_px};
use crate::{GrainBuffers, numbers::SHAPES};

pub mod palette;
#[cfg(feature = "test-scenes")]
pub mod sets;

pub use bpe_water::draw::plain::OUTPUT;
pub use palette::Palette;

/// The float picture the grains are summed in.
const SUMMED: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const GRAIN_BYTES: u64 = std::mem::size_of::<GrainGpu>() as u64;

/// One kind of sand's look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct KindLook {
    pub palette: Palette,
}

/// How a Sand is drawn: its back, its solids' colour (sRGB, 0 to 1) and each kind's look.
#[derive(Clone, Debug, PartialEq)]
pub struct SandLook {
    pub back: [f32; 3],
    pub solid: [f32; 3],
    pub kinds: Vec<KindLook>,
}

impl SandLook {
    /// Every kind in `palette`, on its back with its solids.
    pub fn of(palette: Palette, kinds: usize) -> SandLook {
        SandLook {
            back: palette.back(),
            solid: palette::solid(palette),
            kinds: vec![KindLook { palette }; kinds.max(1)],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct DrawU {
    view: [f32; 4],
    lay: [f32; 4],
    n: [u32; 4],
    pic: [f32; 4],
    back: [f32; 4],
    solid: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Head {
    n: [u32; 4],
    f: [f32; 4],
}

/// The drawing's pipelines, made once a card.
pub struct SandDrawGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    grains: wgpu::RenderPipeline,
    show: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl std::fmt::Debug for SandDrawGpu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SandDrawGpu")
    }
}

impl SandDrawGpu {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Arc<SandDrawGpu> {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sand draw"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/grains.wgsl").into()),
        });
        let buffer = |binding: u32, ty: wgpu::BufferBindingType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let read = wgpu::BufferBindingType::Storage { read_only: true };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sand draw"),
            entries: &[
                buffer(0, wgpu::BufferBindingType::Uniform),
                buffer(1, read),
                buffer(2, read),
                buffer(3, read),
                buffer(4, read),
                buffer(5, read),
                buffer(6, read),
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sand draw"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |name: &str, vs: &str, fs: &str, target: wgpu::ColorTargetState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(target)],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let grains = pipeline(
            "sand draw grains",
            "vs_grain",
            "fs_grain",
            wgpu::ColorTargetState {
                format: SUMMED,
                blend: Some(wgpu::BlendState { color: add, alpha: add }),
                write_mask: wgpu::ColorWrites::ALL,
            },
        );
        let show = pipeline(
            "sand draw show",
            "vs_full",
            "fs_show",
            wgpu::ColorTargetState { format: OUTPUT, blend: None, write_mask: wgpu::ColorWrites::ALL },
        );
        Arc::new(SandDrawGpu { device: device.clone(), queue: queue.clone(), grains, show, layout })
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }
}

fn storage(device: &wgpu::Device, label: &str, bytes: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes.max(16),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn filled(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, bytes: &[u8]) -> wgpu::Buffer {
    let buffer = storage(device, label, bytes.len() as u64);
    queue.write_buffer(&buffer, 0, bytes);
    buffer
}

/// The field as the drawing reads it: each node's distance (world px).
fn field_bytes(field: &SolidField) -> Vec<u8> {
    let far = 64.0 * field.layout.cell;
    let d: Vec<f32> = field.distance.iter().map(|d| d.clamp(-far, far)).collect();
    bytemuck::cast_slice(&d).to_vec()
}

/// Each kind's shapes as the drawing reads them: per kind and shape (the round one last) its
/// circles, hull and area; and the hulls' points, counter-clockwise with y up.
fn shape_tables(kinds: &[SandKind]) -> (Vec<Head>, Vec<[f32; 2]>) {
    let mut heads = Vec::new();
    let mut points = Vec::new();
    for kind in kinds {
        let shapes = Shapes::make(kind);
        let list: Vec<&crate::shape::Shape> =
            shapes.all().iter().chain(std::iter::repeat(shapes.round())).take(SHAPES + 1).collect();
        for (k, shape) in list.into_iter().enumerate() {
            let shape = if k == SHAPES { shapes.round() } else { shape };
            let first = points.len() as u32;
            let mut hull: Vec<[f32; 2]> = shape.hull.iter().map(|p| [p.x, p.y]).collect();
            let twice: f32 = (0..hull.len())
                .map(|i| {
                    let (a, b) = (hull[i], hull[(i + 1) % hull.len()]);
                    a[0] * b[1] - a[1] * b[0]
                })
                .sum();
            if twice < 0.0 {
                hull.reverse();
            }
            points.extend_from_slice(&hull);
            heads.push(Head {
                n: [shape.circles.len() as u32, first, hull.len() as u32, 0],
                f: [shape.area, shape.reach, 0.0, 0.0],
            });
        }
    }
    (heads, points)
}

/// The colour tables: the sand tones, the stone tones, then each kind's palette's levels; and per
/// kind whether it is Natural and where its palette starts.
fn colour_tables(look: &SandLook, kinds: usize) -> (Vec<[u32; 4]>, Vec<[f32; 4]>) {
    let mut colours: Vec<[f32; 4]> = palette::SAND_TONES
        .iter()
        .chain(palette::STONE_TONES.iter())
        .map(|c| [f32::from(c[0]), f32::from(c[1]), f32::from(c[2]), 0.0])
        .collect();
    let mut table = Vec::with_capacity(kinds);
    for k in 0..kinds.max(1) {
        let kind = look.kinds.get(k).or(look.kinds.last()).copied().unwrap_or_default();
        match kind.palette.table() {
            None => table.push([0, 0, 0, 0]),
            Some(levels) => {
                table.push([1, colours.len() as u32, 0, 0]);
                colours.extend(levels.iter().map(|c| [c[0], c[1], c[2], 0.0]));
            }
        }
    }
    (table, colours)
}

struct Pictures {
    width: u32,
    height: u32,
    summed: wgpu::TextureView,
    output: wgpu::Texture,
    output_view: wgpu::TextureView,
}

/// A Sand's drawing: its solids, its kinds' shapes, and its pictures.
pub struct SandDraw {
    gpu: Arc<SandDrawGpu>,
    layout: Layout,
    per_px: f32,
    kinds: usize,
    field: wgpu::Buffer,
    heads: wgpu::Buffer,
    hull: wgpu::Buffer,
    uniform: wgpu::Buffer,
    pictures: Option<Pictures>,
    /// A moment's grains, laid out as a body's (made on the first moment drawn).
    moment: Option<(wgpu::Buffer, u32)>,
}

impl std::fmt::Debug for SandDraw {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let size = self.pictures.as_ref().map(|p| (p.width, p.height));
        write!(f, "SandDraw({} kinds, picture {size:?})", self.kinds)
    }
}

impl SandDraw {
    /// A drawing of a Sand of `kinds` on `field` (the body's own course).
    pub fn new(gpu: Arc<SandDrawGpu>, field: &SolidField, kinds: &[SandKind]) -> SandDraw {
        let (device, queue) = (&gpu.device, &gpu.queue);
        let (heads, points) = shape_tables(kinds);
        let l = field.layout;
        SandDraw {
            layout: l,
            per_px: per_px((l.cols.max(1) - 1) as f32 * l.cell, (l.rows.max(1) - 1) as f32 * l.cell),
            kinds: kinds.len(),
            field: filled(device, queue, "sand draw field", &field_bytes(field)),
            heads: filled(device, queue, "sand draw shapes", bytemuck::cast_slice(&heads)),
            hull: filled(device, queue, "sand draw hulls", bytemuck::cast_slice(&points)),
            uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sand draw numbers"),
                size: std::mem::size_of::<DrawU>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            pictures: None,
            moment: None,
            gpu,
        }
    }

    /// The course changed (its layout must be the body's own).
    pub fn set_field(&mut self, field: &SolidField) {
        self.field = filled(&self.gpu.device, &self.gpu.queue, "sand draw field", &field_bytes(field));
        self.layout = field.layout;
    }

    pub fn gpu(&self) -> &Arc<SandDrawGpu> {
        &self.gpu
    }

    fn pictures_for(&mut self, width: u32, height: u32) {
        if self.pictures.as_ref().is_some_and(|p| p.width == width && p.height == height) {
            return;
        }
        let device = &self.gpu.device;
        let texture = |label: &str, format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let attach = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let summed = texture("sand draw summed", SUMMED, attach | wgpu::TextureUsages::TEXTURE_BINDING);
        let output = texture(
            "sand draw picture",
            OUTPUT,
            attach | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        self.pictures = Some(Pictures {
            width,
            height,
            summed: summed.create_view(&Default::default()),
            output_view: output.create_view(&Default::default()),
            output,
        });
    }

    /// Draws a body's grains (`grains.count` of them, gone ones skipped) as `look` says.
    pub fn draw(&mut self, grains: &GrainBuffers, view: &View, look: &SandLook) {
        self.draw_buffer(grains.grains, grains.count, view, look);
    }

    /// Draws a take's moment: its grains are put on the card laid out as a body's, so it draws
    /// exactly as the body did at that frame.
    pub fn draw_moment(&mut self, moment: &TakeMoment, view: &View, look: &SandLook) {
        let n = moment.poses.len().min(moment.looks.len());
        let grains: Vec<GrainGpu> = (0..n)
            .map(|i| {
                let (p, l) = (moment.poses[i], moment.looks[i]);
                let alive = p.iter().all(|v| v.is_finite());
                GrainGpu {
                    pose: if alive { [p[0], p[1], p[2], l.size] } else { [0.0; 4] },
                    vel: [0.0; 4],
                    info: [
                        u32::from(l.kind) | u32::from(l.shape) << 8 | u32::from(l.level) << 16,
                        if alive { ALIVE } else { 0 },
                        0,
                        0,
                    ],
                }
            })
            .collect();
        let need = grains.len().max(1) as u32;
        if self.moment.as_ref().is_none_or(|(_, cap)| *cap < need) {
            let cap = need.next_power_of_two().max(1024);
            self.moment = Some((storage(&self.gpu.device, "sand draw moment", u64::from(cap) * GRAIN_BYTES), cap));
        }
        let buffer = self.moment.take().expect("made above");
        self.gpu.queue.write_buffer(&buffer.0, 0, bytemuck::cast_slice(&grains));
        self.draw_buffer(&buffer.0, n as u32, view, look);
        self.moment = Some(buffer);
    }

    fn draw_buffer(&mut self, grains: &wgpu::Buffer, count: u32, view: &View, look: &SandLook) {
        let (width, height) = (view.width.max(1), view.height.max(1));
        self.pictures_for(width, height);
        let gpu = self.gpu.clone();
        let (device, queue) = (&gpu.device, &gpu.queue);
        let l = self.layout;
        let u = DrawU {
            view: [view.lo.x, view.lo.y, view.scale, self.per_px],
            lay: [l.origin.x, l.origin.y, l.cell, 65_536.0 / std::f32::consts::TAU],
            n: [l.cols, l.rows, count, 0],
            pic: [width as f32, height as f32, 0.0, 0.0],
            back: [look.back[0], look.back[1], look.back[2], 1.0],
            solid: [look.solid[0], look.solid[1], look.solid[2], 1.0],
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        let (kinds, colours) = colour_tables(look, self.kinds);
        let kinds = filled(device, queue, "sand draw kinds", bytemuck::cast_slice(&kinds));
        let colours = filled(device, queue, "sand draw colours", bytemuck::cast_slice(&colours));
        let p = self.pictures.as_ref().expect("made above");
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sand draw"),
            layout: &gpu.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: grains.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: kinds.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: colours.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 4, resource: self.heads.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 5, resource: self.hull.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 6, resource: self.field.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(&p.summed) },
            ],
        });
        // The grains pass may not read the picture it sums into: it gets a bind group whose
        // texture is the output's (never read by the grains' shaders).
        let grains_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sand draw grains"),
            layout: &gpu.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: grains.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: kinds.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: colours.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 4, resource: self.heads.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 5, resource: self.hull.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 6, resource: self.field.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(&p.output_view) },
            ],
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sand draw") });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sand draw grains"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &p.summed,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if count > 0 {
                pass.set_pipeline(&gpu.grains);
                pass.set_bind_group(0, &grains_group, &[]);
                pass.draw(0..6, 0..count);
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sand draw show"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &p.output_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&gpu.show);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
    }

    /// The last picture drawn (rgba8 holding sRGB).
    pub fn output(&self) -> Option<&wgpu::Texture> {
        self.pictures.as_ref().map(|p| &p.output)
    }

    /// The last picture drawn, read back: rgba8, sRGB, rows packed (empty before any draw).
    pub fn read(&self) -> Vec<u8> {
        let Some(p) = self.pictures.as_ref() else { return Vec::new() };
        let device = &self.gpu.device;
        let row = (p.width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sand draw read"),
            size: u64::from(row) * u64::from(p.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sand draw read") });
        encoder.copy_texture_to_buffer(
            p.output.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
            },
            wgpu::Extent3d { width: p.width, height: p.height, depth_or_array_layers: 1 },
        );
        self.gpu.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::wait_indefinitely()).expect("the card");
        let data = slice.get_mapped_range().expect("the picture is mapped");
        let mut out = Vec::with_capacity((p.width * p.height * 4) as usize);
        for y in 0..p.height as usize {
            let start = y * row as usize;
            out.extend_from_slice(&data[start..start + p.width as usize * 4]);
        }
        out
    }
}
