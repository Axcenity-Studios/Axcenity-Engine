//! Advanced physics AP1c: the CPU's waves (`core::water::waves`, which
//! floats ride) against the shader's (`render/src/water.wgsl`'s
//! `water_waves`, which the drawn surface's corners move by), at 1,000
//! points on the GPU.

use axcenity_core::water::waves::{CORNER_WAVES, WaveLook, waves};
use axcenity_render::wgpu;
use wgpu::util::DeviceExt;

use super::tests::test_gpu;

const SHADER: &str = include_str!("../../render/src/water.wgsl");

/// The shader's text from the line starting `from` up to the line starting
/// `to`.
fn between(from: &str, to: &str) -> &'static str {
    let start = SHADER
        .find(from)
        .unwrap_or_else(|| panic!("{from} not in water.wgsl"));
    let end = start
        + SHADER[start..]
            .find(to)
            .unwrap_or_else(|| panic!("{to} not in water.wgsl"));
    &SHADER[start..end]
}

/// `water_waves` with what it needs, and a compute entry point that runs
/// it at each point: (x, z, time, cell) in, the offset out.
fn compute_shader() -> String {
    format!(
        "{}{}{}
struct Looks {{ height: f32, length: f32, speed: f32, direction: f32, variation: f32,
    swell_height: f32, swell_length: f32, swell_direction: f32 }}
@group(0) @binding(0) var<storage, read> points: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> offsets: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> looks: Looks;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {{
    let i = id.x;
    if i >= arrayLength(&points) {{
        return;
    }}
    let p = points[i];
    let look = WaterLook(vec3<f32>(0.0), 1.0, looks.height, looks.length, looks.speed,
        looks.direction, 0.0, 0.0, looks.variation, vec2<f32>(0.0), looks.swell_height,
        looks.swell_length, looks.swell_direction);
    let waves = water_waves(p.xy, p.z, look, CORNER_WAVES, p.w);
    offsets[i] = vec4<f32>(waves.offset, 0.0);
}}
",
        between(
            "// Gravity, in units a second squared",
            "// A water material's values"
        ),
        between("struct WaterLook {", "fn water_look()"),
        between(
            "// Where the waves move a point of the surface resting",
            "struct WaterOut {"
        ),
    )
}

/// The GPU's offsets at `points` for `look`.
fn on_gpu(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    points: &[[f32; 4]],
    look: &WaveLook,
) -> Vec<[f32; 4]> {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("water waves test"),
        source: wgpu::ShaderSource::Wgsl(compute_shader().into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    let bytes = |values: &[f32]| {
        values
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<u8>>()
    };
    let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: &bytes(&points.concat()),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let looks = [
        look.height,
        look.length,
        look.speed,
        look.direction,
        look.variation,
        look.swell_height,
        look.swell_length,
        look.swell_direction,
    ];
    let looks = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: &bytes(&looks),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let size = (points.len() * 16) as u64;
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: input.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: output.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: looks.as_entire_binding(),
            },
        ],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(points.len().div_ceil(64) as u32, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&output, 0, &readback, 0, size);
    queue.submit([encoder.finish()]);
    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = slice.get_mapped_range().unwrap();
    data.chunks_exact(16)
        .map(|c| {
            std::array::from_fn(|i| f32::from_le_bytes(c[i * 4..i * 4 + 4].try_into().unwrap()))
        })
        .collect()
}

#[test]
fn the_cpus_waves_are_the_drawn_waves() {
    let Some((device, queue)) = test_gpu() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let looks = [
        WaveLook::default(),
        WaveLook {
            height: 2.0,
            length: 30.0,
            speed: 1.3,
            direction: 1.1,
            variation: 1.0,
            ..WaveLook::default()
        },
        WaveLook {
            height: 0.6,
            length: 6.0,
            speed: 0.7,
            direction: -2.0,
            variation: 0.0,
            ..WaveLook::default()
        },
        // A coastal sea: chop on a long swell from off to one side.
        WaveLook {
            height: 0.3,
            length: 22.0,
            speed: 1.0,
            direction: 0.3,
            variation: 0.8,
            swell_height: 1.1,
            swell_length: 170.0,
            swell_direction: -0.6,
        },
        // Swell alone, on otherwise still water.
        WaveLook {
            height: 0.0,
            swell_height: 0.8,
            swell_length: 90.0,
            swell_direction: 2.0,
            ..WaveLook::default()
        },
    ];
    // 1,000 points over a few hundred units, at times up to an hour in,
    // on grids from fine to coarse.
    let points: Vec<[f32; 4]> = (0..1000)
        .map(|i| {
            let i = i as f32;
            let x = (i * 37.17) % 400.0 - 200.0;
            let z = (i * 91.31) % 300.0 - 150.0;
            let time = (i * 3.71) % 3600.0;
            let cell = [0.0, 0.5, 2.0][i as usize % 3];
            [x, z, time, cell]
        })
        .collect();
    let mut worst = 0.0f32;
    for look in &looks {
        let gpu = on_gpu(&device, &queue, &points, look);
        for (point, gpu) in points.iter().zip(&gpu) {
            let cpu = waves([point[0], point[1]], point[2], look, CORNER_WAVES, point[3]).offset;
            for axis in 0..3 {
                let difference = (cpu[axis] - gpu[axis]).abs();
                worst = worst.max(difference);
                assert!(
                    difference < 0.01,
                    "{look:?} at {point:?}: CPU {cpu:?}, GPU {gpu:?}"
                );
            }
        }
    }
    eprintln!("largest difference {worst}");
}
