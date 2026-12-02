//! The engine's passes on the card: the shader, the entry points and the bindings each uses, and
//! their pipelines.

/// The shader: its parts joined in order (common.wgsl declares what the rest use).
pub(crate) const SOURCE: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/grid.wgsl"),
    include_str!("shaders/contact.wgsl"),
    include_str!("shaders/move.wgsl"),
    include_str!("shaders/sleep.wgsl"),
    include_str!("shaders/born.wgsl"),
);

/// A pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum P {
    Args,
    CountM,
    CountS,
    SumAM,
    SumBM,
    SumCM,
    SumAS,
    SumBS,
    SumCS,
    ScatterM,
    ScatterS,
    OrderM,
    OrderS,
    StillArgs,
    Contact,
    Move,
    TopsClear,
    Touch,
    Sleep,
    Report,
    BornCheck,
    BornPlace,
    #[cfg_attr(not(feature = "test-scenes"), allow(dead_code))]
    Cands,
    ListReset,
    WakeAll,
    Relist,
}

/// The bindings: 0 the frame's numbers, 1 the grains, 2 their forces (and touches), 3 the shapes,
/// 4 and 5 the sideways springs (last step's, this step's), 6 the solid field, 7 the grids and the
/// awake list, 8 the counts, flags and tops (whole numbers changed together), 9 the frame's
/// births, 10 the candidates a test reads, 11 the workgroups of the passes the card sizes itself.
pub(crate) const ENTRIES: &[(&str, &[u32])] = &[
    ("cs_args", &[8, 11]),
    ("cs_count_m", &[0, 1, 7, 8]),
    ("cs_count_s", &[0, 1, 8]),
    ("cs_sum_a_m", &[0, 7, 8]),
    ("cs_sum_b_m", &[0, 7]),
    ("cs_sum_c_m", &[0, 7]),
    ("cs_sum_a_s", &[0, 7, 8]),
    ("cs_sum_b_s", &[0, 7]),
    ("cs_sum_c_s", &[0, 7]),
    ("cs_scatter_m", &[0, 1, 7, 8]),
    ("cs_scatter_s", &[0, 1, 7, 8]),
    ("cs_order_m", &[0, 1, 7]),
    ("cs_order_s", &[0, 1, 7]),
    ("cs_still_args", &[0, 8, 11]),
    ("cs_contact", &[0, 1, 2, 3, 4, 5, 6, 7, 8]),
    ("cs_move", &[0, 1, 2, 3, 6, 7, 8]),
    ("cs_tops_clear", &[0, 8]),
    ("cs_touch", &[0, 1, 2, 3, 6, 7, 8]),
    ("cs_sleep", &[0, 1, 2, 3, 7, 8]),
    ("cs_report", &[0, 8]),
    ("cs_born_check", &[0, 1, 3, 6, 7, 9]),
    ("cs_born_place", &[0, 1, 2, 7, 8, 9]),
    ("cs_cands", &[0, 1, 3, 7, 8, 10]),
    ("cs_list_reset", &[8]),
    ("cs_wake_all", &[0, 1, 8]),
    ("cs_relist", &[0, 1, 7, 8]),
];

/// The most storage buffers a pass binds (wgpu's default limit for a stage).
#[cfg(test)]
const MOST_STORAGE: usize = 8;

fn binding_type(b: u32) -> wgpu::BindingType {
    match b {
        0 => wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        3 | 4 | 6 => wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        _ => wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: false },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
    }
}

pub(crate) struct Pipelines {
    pub(crate) list: Vec<(wgpu::ComputePipeline, wgpu::BindGroupLayout)>,
}

impl Pipelines {
    pub(crate) fn new(device: &wgpu::Device) -> Pipelines {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sand"),
            source: wgpu::ShaderSource::Wgsl(SOURCE.into()),
        });
        let list = ENTRIES
            .iter()
            .map(|(name, bindings)| {
                let entries: Vec<wgpu::BindGroupLayoutEntry> = bindings
                    .iter()
                    .map(|&b| wgpu::BindGroupLayoutEntry {
                        binding: b,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: binding_type(b),
                        count: None,
                    })
                    .collect();
                let group = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some(name),
                    entries: &entries,
                });
                let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some(name),
                    bind_group_layouts: &[Some(&group)],
                    immediate_size: 0,
                });
                let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(name),
                    layout: Some(&layout),
                    module: &module,
                    entry_point: Some(name),
                    compilation_options: Default::default(),
                    cache: None,
                });
                (pipeline, group)
            })
            .collect();
        Pipelines { list }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pass_has_its_entry_and_fits_the_limits() {
        assert_eq!(ENTRIES.len(), P::Relist as usize + 1);
        assert_eq!(ENTRIES[P::Contact as usize].0, "cs_contact");
        assert_eq!(ENTRIES[P::BornPlace as usize].0, "cs_born_place");
        assert_eq!(ENTRIES[P::StillArgs as usize].0, "cs_still_args");
        for (name, bindings) in ENTRIES {
            let storage = bindings.iter().filter(|&&b| b != 0).count();
            assert!(storage <= MOST_STORAGE, "{name} binds {storage} storage buffers");
            assert!(SOURCE.contains(&format!("fn {name}(")), "{name}");
        }
    }
}
