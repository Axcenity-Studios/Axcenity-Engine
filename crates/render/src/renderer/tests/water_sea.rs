//! The sea's surface itself, as `water.wgsl`'s `water_waves` shapes it for
//! a pixel, worked out at many points on the GPU (no frame drawn, so no
//! sun or glitter path stands in for it): the wind's patches gather the
//! chop into calm slicks and rough gusts, and the waves too small for a
//! pixel turn into roughness rather than vanishing.

use wgpu::util::DeviceExt;

use super::test_device;

const SHADER: &str = include_str!("../../water.wgsl");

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

/// `water_waves` for a pixel (all its waves) at each point: (x, z, time,
/// pixel size) in; the normal's x, y, z and the unseen slopes out.
fn compute_shader() -> String {
    format!(
        "{}{}{}
struct Looks {{ height: f32, length: f32, variation: f32, pad: f32 }}
@group(0) @binding(0) var<storage, read> points: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> out: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read> looks: Looks;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {{
    let i = id.x;
    if i >= arrayLength(&points) {{
        return;
    }}
    let p = points[i];
    let look = WaterLook(vec3<f32>(0.0), 1.0, looks.height, looks.length, 1.0, 0.0, 0.0, 0.0,
        looks.variation, vec2<f32>(0.0), 0.0, 160.0, 0.0, vec3<f32>(0.0), 0.0, 0.0, 0.0);
    let waves = water_waves(p.xy, p.z, look, ALL_WAVES, p.w);
    out[i] = vec4<f32>(waves.normal, waves.unseen);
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

/// The surface at `points` of a sea `height` high, `length` long and
/// `variation` varied.
fn surface(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    points: &[[f32; 4]],
    (height, length, variation): (f32, f32, f32),
) -> Vec<[f32; 4]> {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("water sea test"),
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
    let looks = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: &bytes(&[height, length, variation, 0.0]),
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

/// A square of `side` × `side` points `apart` units apart, at `time`, each
/// a pixel `cell` units across.
fn grid(side: usize, apart: f32, time: f32, cell: f32) -> Vec<[f32; 4]> {
    (0..side * side)
        .map(|i| {
            let (x, z) = ((i % side) as f32, (i / side) as f32);
            [x * apart, z * apart, time, cell]
        })
        .collect()
}

/// How much the surface's slope varies (its variance, both ways) in each
/// `block` × `block` square of a `side`-point grid.
fn block_roughness(normals: &[[f32; 4]], side: usize, block: usize) -> Vec<f32> {
    let mut out = Vec::new();
    for by in (0..=side - block).step_by(block) {
        for bx in (0..=side - block).step_by(block) {
            let slopes: Vec<[f32; 2]> = (by..by + block)
                .flat_map(|y| (bx..bx + block).map(move |x| y * side + x))
                .map(|i| {
                    let n = normals[i];
                    [n[0] / n[1], n[2] / n[1]]
                })
                .collect();
            let count = slopes.len() as f32;
            let mean = slopes
                .iter()
                .fold([0.0; 2], |m, s| [m[0] + s[0], m[1] + s[1]]);
            let mean = [mean[0] / count, mean[1] / count];
            out.push(
                slopes
                    .iter()
                    .map(|s| (s[0] - mean[0]).powi(2) + (s[1] - mean[1]).powi(2))
                    .sum::<f32>()
                    / count,
            );
        }
    }
    out
}

/// The spread of `values` as a share of their average.
fn spread(values: &[f32]) -> f32 {
    let mean = values.iter().sum::<f32>() / values.len() as f32;
    let deviation =
        (values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / values.len() as f32).sqrt();
    deviation / mean.max(1e-9)
}

#[test]
fn varied_waves_gather_into_rougher_and_calmer_patches() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // 420 units of sea, 30 of its biggest waves across, in squares of
    // about two and a half of them; every wave drawn (fine pixels).
    const SIDE: usize = 280;
    const BLOCK: usize = 24;
    let points = grid(SIDE, 1.5, 3.0, 0.02);
    let even = block_roughness(
        &surface(&device, &queue, &points, (0.8, 14.0, 0.0)),
        SIDE,
        BLOCK,
    );
    let varied = block_roughness(
        &surface(&device, &queue, &points, (0.8, 14.0, 1.0)),
        SIDE,
        BLOCK,
    );
    let (even_spread, varied_spread) = (spread(&even), spread(&varied));
    eprintln!("spread of the squares' roughness: {even_spread} even, {varied_spread} varied");
    assert!(
        varied_spread > 3.0 * even_spread,
        "varied waves differ more from place to place: {even_spread} even, {varied_spread} varied"
    );
    // A slick is glassy beside a gust.
    let calmest = varied.iter().copied().fold(f32::MAX, f32::min);
    let roughest = varied.iter().copied().fold(0.0, f32::max);
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
    eprintln!(
        "calmest {calmest}, roughest {roughest}; average {} even, {} varied",
        mean(&even),
        mean(&varied)
    );
    assert!(
        calmest < 0.3 * roughest,
        "the calmest square {calmest}, the roughest {roughest}"
    );
}

#[test]
fn waves_too_small_for_a_pixel_turn_into_roughness() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    const SIDE: usize = 96;
    let look = (0.5, 12.0, 0.8);
    let drawn = |cell: f32| {
        let out = surface(&device, &queue, &grid(SIDE, 0.7, 2.0, cell), look);
        let slope = spread_free_variance(&out);
        let unseen = out.iter().map(|o| o[3]).sum::<f32>() / out.len() as f32;
        (slope, unseen)
    };
    let (near_slope, near_unseen) = drawn(0.02);
    let (far_slope, far_unseen) = drawn(3.0);
    eprintln!(
        "near {near_slope} drawn, {near_unseen} unseen; far {far_slope} drawn, {far_unseen} unseen"
    );
    // Close up nearly every wave is drawn; far off most are too small,
    // and what they'd have tilted is kept as unseen slope instead.
    assert!(
        near_unseen < 0.1 * near_slope,
        "near: {near_slope} drawn, {near_unseen} unseen"
    );
    assert!(
        far_slope < 0.6 * near_slope,
        "far drawn {far_slope}, near {near_slope}"
    );
    assert!(
        far_unseen > 0.3 * (near_slope - far_slope),
        "far: {far_unseen} unseen for {} lost",
        near_slope - far_slope
    );
}

/// The slope variance of a whole set of normals.
fn spread_free_variance(normals: &[[f32; 4]]) -> f32 {
    let slopes: Vec<[f32; 2]> = normals.iter().map(|n| [n[0] / n[1], n[2] / n[1]]).collect();
    let count = slopes.len() as f32;
    let mean = slopes
        .iter()
        .fold([0.0; 2], |m, s| [m[0] + s[0], m[1] + s[1]]);
    let mean = [mean[0] / count, mean[1] / count];
    slopes
        .iter()
        .map(|s| (s[0] - mean[0]).powi(2) + (s[1] - mean[1]).powi(2))
        .sum::<f32>()
        / count
}
