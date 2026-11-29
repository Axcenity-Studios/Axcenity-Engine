//! The graphics card for a performance report and the hardware report
//! (initiative PI-2b and PI-9): what wgpu says the adapter is and can do,
//! as `axcenity_perf_report::Gpu`, plain data the server-side crates can
//! read without wgpu.

use axcenity_perf_report::{Gpu, Limit};

/// The card behind `adapter`: its name, driver, memory, every optional
/// feature it offers and the limits that size the engine's work. What the
/// card offers, not only what the engine's device turned on.
pub fn gpu_report(adapter: &wgpu::Adapter) -> Gpu {
    let info = adapter.get_info();
    let limits = adapter.limits();
    let video_memory = crate::video_memory::of(&info);
    let limit = |name: &str, value: u64| Limit {
        name: name.to_owned(),
        value,
    };
    Gpu {
        name: info.name.clone(),
        vendor_id: info.vendor,
        device_id: info.device,
        kind: match info.device_type {
            wgpu::DeviceType::DiscreteGpu => "discrete",
            wgpu::DeviceType::IntegratedGpu => "integrated",
            wgpu::DeviceType::VirtualGpu => "virtual",
            wgpu::DeviceType::Cpu => "software",
            wgpu::DeviceType::Other => "other",
        }
        .to_owned(),
        backend: format!("{:?}", info.backend),
        driver: info.driver.clone(),
        driver_info: info.driver_info.clone(),
        video_memory_bytes: video_memory,
        texture_budget_bytes: video_memory
            .map(|bytes| u64::from(crate::texture_budget_for(bytes)) << 20),
        features: adapter
            .features()
            .iter_names()
            .map(|(name, _)| name.to_owned())
            .collect(),
        limits: vec![
            limit(
                "max_texture_dimension_2d",
                limits.max_texture_dimension_2d.into(),
            ),
            limit(
                "max_texture_array_layers",
                limits.max_texture_array_layers.into(),
            ),
            limit("max_bind_groups", limits.max_bind_groups.into()),
            limit(
                "max_sampled_textures_per_shader_stage",
                limits.max_sampled_textures_per_shader_stage.into(),
            ),
            limit(
                "max_storage_buffers_per_shader_stage",
                limits.max_storage_buffers_per_shader_stage.into(),
            ),
            limit(
                "max_storage_buffer_binding_size",
                limits.max_storage_buffer_binding_size,
            ),
            limit("max_buffer_size", limits.max_buffer_size),
            limit(
                "max_compute_invocations_per_workgroup",
                limits.max_compute_invocations_per_workgroup.into(),
            ),
            limit(
                "max_compute_workgroups_per_dimension",
                limits.max_compute_workgroups_per_dimension.into(),
            ),
            limit(
                "max_compute_workgroup_storage_size",
                limits.max_compute_workgroup_storage_size.into(),
            ),
        ],
        // Below 100% render scale the picture is scaled up with FSR 1
        // (EASU, then RCAS sharpening) on every backend the engine runs.
        upscalers: vec!["FSR 1 (EASU + RCAS)".to_owned()],
    }
}
