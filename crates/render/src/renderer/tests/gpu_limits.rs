//! What each shader binds, against a smaller GPU's limits (cross-platform
//! expansion AXP1-F).
//!
//! Every shader the player can build is parsed with naga, and for each
//! entry point the resources it uses are counted the way wgpu counts them
//! against `wgpu::Limits` per shader stage: storage buffers, uniform
//! buffers, sampled and storage textures, samplers, acceleration
//! structures, bind groups and (for a vertex shader) vertex attributes.
//! Each must fit [`small_gpu`](crate::adapters::small_gpu)'s limits,
//! WebGPU's defaults. The table goes to the test's output, and to the file
//! named by `AXCENITY_GPU_REPORT` if set, for checking against a real
//! device's limits (`vulkaninfo`, Metal's feature set tables).
//!
//! These are the resources a shader reads: a bind group layout can make a
//! binding visible to more stages than read it, which wgpu counts too.
//! The render tests open their devices with `small_gpu`, so wgpu checks
//! every layout they make against the same limits.

use std::fmt::Write as _;
use std::path::Path;

use wgpu::naga;

use crate::renderer::gpu;

/// Every shader module the player builds, by the label it's made with.
/// The editor's debug views, Path Traced view and Ray Hits view (the
/// `debug-views` feature, which only the editor turns on) are left out.
fn shaders() -> Vec<(&'static str, String)> {
    let surface = |code: &str| format!("{}\n{code}", gpu::SCENE_TEMPLATE);
    let fixed: [(&str, &str); 38] = [
        ("scene", gpu::SCENE_SHADER),
        ("grass", gpu::GRASS_SHADER),
        ("grass placing", gpu::GRASS_PLACE_SHADER),
        ("water", gpu::WATER_SHADER),
        ("ray traced water", gpu::TRACED_WATER_SHADER),
        ("terrain", gpu::TERRAIN_SHADER),
        ("decals", gpu::DECAL_SHADER),
        ("sprites", gpu::SPRITE_SHADER),
        ("particles", gpu::PARTICLE_SHADER),
        ("volumetric fog", gpu::VOLUMETRIC_FOG_SHADER),
        ("cloud trace", gpu::CLOUD_TRACE_SHADER),
        ("sun rays", gpu::SUN_RAYS_SHADER),
        ("ray traced GI", gpu::RAY_GI_SHADER),
        ("ray traced GI (software)", gpu::RAY_GI_SOFTWARE_SHADER),
        ("ray traced reflections", gpu::RAY_REFLECTIONS_SHADER),
        ("screen reflections", gpu::SCREEN_REFLECTIONS_SHADER),
        ("ray sway", gpu::RAY_SWAY_SHADER),
        ("posing", gpu::POSING_SHADER),
        ("ray traced AO", gpu::RAY_AO_SHADER),
        ("environment bake", gpu::ENVIRONMENT_SHADER),
        ("post", include_str!("../../post.wgsl")),
        ("upscale", include_str!("../../upscale.wgsl")),
        ("FSR 3 upscaling", include_str!("../../fsr3.wgsl")),
        ("ambient occlusion", include_str!("../../ssao.wgsl")),
        ("edges", include_str!("../../edges.wgsl")),
        ("depth of field", include_str!("../../depth_of_field.wgsl")),
        ("temporal", include_str!("../../temporal.wgsl")),
        (
            "ray traced GI (scatter)",
            include_str!("../../ray_gi_scatter.wgsl"),
        ),
        ("depth start", include_str!("../../depth_start.wgsl")),
        ("ui", include_str!("../../ui.wgsl")),
        (
            "light probe sum",
            include_str!("../../light_probe_sum.wgsl"),
        ),
        (
            "ray traced cut-outs",
            include_str!("../../ray_cut_out_uvs.wgsl"),
        ),
        ("ray traced shadows", include_str!("../../ray_shadows.wgsl")),
        (
            "automatic exposure",
            include_str!("../../auto_exposure.wgsl"),
        ),
        ("grid", include_str!("../../grid.wgsl")),
        ("water copy", include_str!("../../water_copy.wgsl")),
        ("headset mirror", include_str!("../../mirror.wgsl")),
        (
            "camera probe mirror",
            include_str!("../../camera_probe.wgsl"),
        ),
    ];
    let mut shaders: Vec<_> = fixed
        .into_iter()
        .map(|(label, source)| (label, source.to_owned()))
        .collect();
    shaders.push((
        "cluster culling",
        include_str!("../../cluster_culling.wgsl").to_owned(),
    ));
    shaders.push((
        "depth pyramid",
        include_str!("../../depth_pyramid.wgsl").to_owned(),
    ));
    shaders.push((
        "headset panel",
        include_str!("../../eye_panel.wgsl").to_owned(),
    ));
    shaders.push((
        "auto focus",
        include_str!("../../auto_focus.wgsl").to_owned(),
    ));
    shaders.push((
        "material that doesn't compile",
        surface(include_str!("../../surface_error.wgsl")),
    ));
    shaders
}

/// What one entry point binds, per stage, as wgpu counts it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
struct Uses {
    storage_buffers: u32,
    uniform_buffers: u32,
    sampled_textures: u32,
    storage_textures: u32,
    samplers: u32,
    acceleration_structures: u32,
    bind_groups: u32,
    vertex_attributes: u32,
}

/// The resources each of `source`'s entry points uses: (entry point and
/// stage, uses).
fn uses_of(label: &str, source: &str) -> Vec<(String, Uses)> {
    let module = naga::front::wgsl::parse_str(source)
        .unwrap_or_else(|err| panic!("{label}: {}", err.emit_to_string(source)));
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap_or_else(|err| panic!("{label}: {}", err.emit_to_string(source)));
    module
        .entry_points
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let function = info.get_entry_point(index);
            let mut uses = Uses::default();
            for (handle, global) in module.global_variables.iter() {
                if function[handle].is_empty() {
                    continue;
                }
                let Some(binding) = &global.binding else {
                    continue;
                };
                uses.bind_groups = uses.bind_groups.max(binding.group + 1);
                // A binding array counts once per element.
                let (ty, count) = match module.types[global.ty].inner {
                    naga::TypeInner::BindingArray { base, size } => match size {
                        naga::ArraySize::Constant(size) => (base, size.get()),
                        _ => (base, 1),
                    },
                    _ => (global.ty, 1),
                };
                match global.space {
                    naga::AddressSpace::Storage { .. } => uses.storage_buffers += count,
                    naga::AddressSpace::Uniform => uses.uniform_buffers += count,
                    naga::AddressSpace::Handle => match module.types[ty].inner {
                        naga::TypeInner::Image {
                            class: naga::ImageClass::Storage { .. },
                            ..
                        } => uses.storage_textures += count,
                        naga::TypeInner::Image { .. } => uses.sampled_textures += count,
                        naga::TypeInner::Sampler { .. } => uses.samplers += count,
                        naga::TypeInner::AccelerationStructure { .. } => {
                            uses.acceleration_structures += count;
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
            if entry.stage == naga::ShaderStage::Vertex {
                uses.vertex_attributes = entry
                    .function
                    .arguments
                    .iter()
                    .map(|argument| locations(&module, argument.ty, argument.binding.as_ref()))
                    .sum();
            }
            (format!("{} ({:?})", entry.name, entry.stage), uses)
        })
        .collect()
}

/// How many vertex attributes an argument of type `ty` reads: one with a
/// `@location`, or each such member of a struct.
fn locations(
    module: &naga::Module,
    ty: naga::Handle<naga::Type>,
    binding: Option<&naga::Binding>,
) -> u32 {
    match binding {
        Some(naga::Binding::Location { .. }) => 1,
        Some(naga::Binding::BuiltIn(_)) => 0,
        None => match &module.types[ty].inner {
            naga::TypeInner::Struct { members, .. } => members
                .iter()
                .map(|member| locations(module, member.ty, member.binding.as_ref()))
                .sum(),
            _ => 0,
        },
    }
}

#[test]
fn every_shader_fits_a_small_gpus_limits() {
    let limits = crate::adapters::small_gpu().required_limits;
    // A phone's Vulkan driver can have fewer storage buffers a stage than
    // WebGPU's default (wgpu's downlevel limits have 4): the report marks
    // who would need changing on one.
    let downlevel = wgpu::Limits::downlevel_defaults();
    let mut report = String::from(
        "| Shader | Entry point | Storage buffers | Uniform buffers | Sampled textures | Storage textures | Samplers | Acceleration structures | Bind groups | Vertex attributes |\n\
         |---|---|---|---|---|---|---|---|---|---|\n",
    );
    let mut over = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (label, source) in shaders() {
        for (entry, uses) in uses_of(label, &source) {
            // The scene's template is in several modules: each entry point
            // is listed once, where it's first seen.
            if !seen.insert((entry.clone(), uses.clone())) {
                continue;
            }
            let mark = |count: u32, small: u32| {
                if count > small {
                    format!("**{count}**")
                } else {
                    count.to_string()
                }
            };
            writeln!(
                report,
                "| {label} | {entry} | {} | {} | {} | {} | {} | {} | {} | {} |",
                mark(
                    uses.storage_buffers,
                    downlevel.max_storage_buffers_per_shader_stage
                ),
                uses.uniform_buffers,
                uses.sampled_textures,
                mark(
                    uses.storage_textures,
                    downlevel.max_storage_textures_per_shader_stage
                ),
                uses.samplers,
                uses.acceleration_structures,
                uses.bind_groups,
                uses.vertex_attributes,
            )
            .unwrap();
            let checks = [
                (
                    "storage buffers",
                    uses.storage_buffers,
                    // A shader that traces hardware rays runs only on a
                    // device opened with ray queries, which asks for more
                    // (`adapters::with_ray_queries`).
                    if uses.acceleration_structures > 0 {
                        limits
                            .max_storage_buffers_per_shader_stage
                            .max(crate::adapters::RAY_TRACED_STORAGE_BUFFERS)
                    } else {
                        limits.max_storage_buffers_per_shader_stage
                    },
                ),
                (
                    "uniform buffers",
                    uses.uniform_buffers,
                    limits.max_uniform_buffers_per_shader_stage,
                ),
                (
                    "sampled textures",
                    uses.sampled_textures,
                    limits.max_sampled_textures_per_shader_stage,
                ),
                (
                    "storage textures",
                    uses.storage_textures,
                    limits.max_storage_textures_per_shader_stage,
                ),
                (
                    "samplers",
                    uses.samplers,
                    limits.max_samplers_per_shader_stage,
                ),
                ("bind groups", uses.bind_groups, limits.max_bind_groups),
                (
                    "vertex attributes",
                    uses.vertex_attributes,
                    limits.max_vertex_attributes,
                ),
            ];
            for (what, count, limit) in checks {
                if count > limit {
                    over.push(format!("{label} {entry}: {count} {what}, over {limit}"));
                }
            }
        }
    }
    println!("{report}");
    if let Some(path) = std::env::var_os("AXCENITY_GPU_REPORT") {
        std::fs::write(Path::new(&path), &report).unwrap();
    }
    assert!(
        over.is_empty(),
        "over a small GPU's limits:\n{}",
        over.join("\n")
    );
}

/// The shaders only the editor builds (the `debug-views` feature).
const EDITOR_ONLY: [&str; 6] = [
    "debug_views.wgsl",
    "path_tracer.wgsl",
    "path_traced_view.wgsl",
    "path_tracer_normals.wgsl",
    "ray_hits.wgsl",
    "sketch.wgsl",
];

/// Every WGSL file is in a shader [`shaders`] checks, so a new shader isn't
/// missed.
#[test]
fn the_report_covers_every_shader_file() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let shaders = shaders();
    let mut missed = Vec::new();
    for entry in std::fs::read_dir(&folder).unwrap().flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !name.ends_with(".wgsl") || EDITOR_ONLY.contains(&name.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        if !shaders.iter().any(|(_, source)| source.contains(&text)) {
            missed.push(name);
        }
    }
    missed.sort();
    assert!(missed.is_empty(), "not in the report's shaders: {missed:?}");
}

/// The tests' devices are the small GPU's: none of a desktop GPU's extras,
/// compute shaders on.
#[test]
fn the_test_device_is_the_small_gpu() {
    let Some((device, _queue)) = super::test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    assert_eq!(device.features(), wgpu::Features::empty());
    assert_eq!(device.limits(), wgpu::Limits::default());
    let capabilities = crate::graphics::read_capabilities(&device, None);
    assert!(capabilities.compute_shaders);
    assert!(!capabilities.timestamp_queries);
    assert!(!capabilities.ray_queries);
}
