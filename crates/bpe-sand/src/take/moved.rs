//! The grains a moment keeps, found on the card (`shaders/moved.wgsl`): each grain's quantized pose
//! against the last one kept, the changed ones packed in serial order and read back.

use crate::body::Sand;

const SHADER: &str = include_str!("shaders/moved.wgsl");

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    n: [u32; 4],
    q: [f32; 4],
}

/// One kept grain: its serial, quantized x and y, and its angle (low 16 bits) with bit 16 set when
/// it has gone.
pub(crate) type Kept = [u32; 4];

pub(crate) struct Moved {
    pipes: [wgpu::ComputePipeline; 3],
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    cap: u32,
    kept: wgpu::Buffer,
    sums: wgpu::Buffer,
    out: wgpu::Buffer,
}

fn storage(device: &wgpu::Device, label: &str, bytes: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes.max(16),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Moved {
    pub(crate) fn new(device: &wgpu::Device) -> Moved {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sand moved"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let entry = |binding: u32, ty: wgpu::BufferBindingType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let rw = wgpu::BufferBindingType::Storage { read_only: false };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sand moved"),
            entries: &[
                entry(0, wgpu::BufferBindingType::Uniform),
                entry(1, wgpu::BufferBindingType::Storage { read_only: true }),
                entry(2, rw),
                entry(3, rw),
                entry(4, rw),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sand moved"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipe = |name: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sand moved params"),
            size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let cap = 0;
        Moved {
            pipes: [pipe("cs_count"), pipe("cs_starts"), pipe("cs_pack")],
            layout,
            params,
            cap,
            kept: storage(device, "sand kept", 16),
            sums: storage(device, "sand moved sums", 16),
            out: storage(device, "sand moved out", 16),
        }
    }

    fn room(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, n: u32) {
        if n <= self.cap {
            return;
        }
        let cap = n.next_power_of_two().max(4096);
        let kept = storage(device, "sand kept", u64::from(cap) * 16);
        if self.cap > 0 {
            let mut encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sand kept") });
            encoder.copy_buffer_to_buffer(&self.kept, 0, &kept, 0, u64::from(self.cap) * 16);
            queue.submit([encoder.finish()]);
        }
        self.kept = kept;
        self.sums = storage(device, "sand moved sums", u64::from(cap / 256 + 1) * 4);
        self.out = storage(device, "sand moved out", (u64::from(cap) + 1) * 16);
        self.cap = cap;
    }

    /// The grains of `sand`'s first `n` serials that changed since the last moment (all living ones
    /// when `key`), quantized at `per_px` quanta a pixel. Waits for the card.
    pub(crate) fn run(&mut self, sand: &Sand, n: u32, key: bool, per_px: f32) -> Vec<Kept> {
        let gpu = sand.gpu();
        let (device, queue) = (gpu.device(), gpu.queue());
        self.room(device, queue, n.max(1));
        let blocks = n.div_ceil(256);
        // The kinds whose every shape is one circle in its middle: drawn the same at any angle.
        let round = sand.shapes().iter().enumerate().fold(0u32, |m, (k, shapes)| {
            let one = shapes.all().iter().all(|s| s.circles.len() == 1 && s.circles[0].at == glam::Vec2::ZERO);
            if one && k < 32 { m | 1 << k } else { m }
        });
        let params =
            Params { n: [n, u32::from(key), blocks, round], q: [per_px, 65_536.0 / std::f32::consts::TAU, 0.0, 0.0] };
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
        let grains = sand.buffers().grains;
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sand moved"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.params.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: grains.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: self.kept.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 3, resource: self.sums.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 4, resource: self.out.as_entire_binding() },
            ],
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sand moved") });
        {
            let mut pass =
                encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: None });
            pass.set_bind_group(0, &group, &[]);
            if blocks > 0 {
                pass.set_pipeline(&self.pipes[0]);
                pass.dispatch_workgroups(blocks, 1, 1);
            }
            pass.set_pipeline(&self.pipes[1]);
            pass.dispatch_workgroups(1, 1, 1);
            if blocks > 0 {
                pass.set_pipeline(&self.pipes[2]);
                pass.dispatch_workgroups(blocks, 1, 1);
            }
        }
        queue.submit([encoder.finish()]);
        let head = read(device, queue, &self.out, 0, 16);
        let count = u32::from_le_bytes([head[0], head[1], head[2], head[3]]).min(n);
        if count == 0 {
            return Vec::new();
        }
        let bytes = read(device, queue, &self.out, 16, u64::from(count) * 16);
        bytemuck::pod_collect_to_vec(&bytes)
    }
}

/// Reads `bytes` of `buffer` from `from` (waits for the card).
pub(crate) fn read(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    buffer: &wgpu::Buffer,
    from: u64,
    bytes: u64,
) -> Vec<u8> {
    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("sand take read"),
        size: bytes,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("sand take read") });
    encoder.copy_buffer_to_buffer(buffer, from, &staging, 0, bytes);
    queue.submit([encoder.finish()]);
    staging.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    staging.slice(..).get_mapped_range().expect("mapped").to_vec()
}
