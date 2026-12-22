//! The Light upscale's pass (`upscale.wgsl`'s `fs_light`) on its own, fed
//! made-up pictures, so it runs on a software GPU too: the pass the frame
//! draws (`PostPasses::light`), with the bind group `FrameTargets` makes.

use crate::renderer::post::fullscreen_pass;
use crate::renderer::tests::test_device;
use crate::renderer::types::{PostPasses, UPSCALE_FORMAT};

const SCENE: u32 = 32;
const OUTPUT: u32 = 64;
/// The output: sRGB, as a window's is, so `fs_light`'s linear values are
/// stored encoded again and compare with the source's bytes.
const OUTPUT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// `picture` (sRGB-encoded grey levels, `SCENE` × `SCENE`, row by row)
/// upscaled to `OUTPUT` × `OUTPUT` by the Light pass at `sharpness`, as grey
/// levels from 0 to 1.
fn light_upscale(picture: &[f32], sharpness: f32) -> Option<Vec<f32>> {
    let (device, queue) = test_device()?;
    let post = PostPasses::new(&device, OUTPUT_FORMAT, false);
    post.write_upscale(
        &queue,
        (
            axcenity_render_types::sharpness_stops(sharpness),
            axcenity_render_types::light_edge_sharpness(sharpness),
        ),
    );
    let texture = |size, format, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    };
    let source = texture(
        SCENE,
        UPSCALE_FORMAT,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    );
    let bytes: Vec<u8> = picture
        .iter()
        .flat_map(|&grey| {
            let level = (grey.clamp(0.0, 1.0) * 255.0).round() as u8;
            [level, level, level, 255]
        })
        .collect();
    queue.write_texture(
        source.as_image_copy(),
        &bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(SCENE * 4),
            rows_per_image: None,
        },
        source.size(),
    );
    let output = texture(
        OUTPUT,
        OUTPUT_FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let view = |texture: &wgpu::Texture| texture.create_view(&Default::default());
    let source_view = view(&source);
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &post.upscale_layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&source_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&post.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: post.upscale_settings.as_entire_binding(),
            },
        ],
    });
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(OUTPUT * OUTPUT * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    fullscreen_pass(
        &mut encoder,
        "light upscale",
        &view(&output),
        wgpu::LoadOp::Clear(wgpu::Color::BLACK),
        &post.light,
        &[&group],
    );
    encoder.copy_texture_to_buffer(
        output.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(OUTPUT * 4),
                rows_per_image: None,
            },
        },
        output.size(),
    );
    queue.submit([encoder.finish()]);
    readback.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let grey = readback
        .slice(..)
        .get_mapped_range()
        .unwrap()
        .chunks(4)
        .map(|pixel| f32::from(pixel[0]) / 255.0)
        .collect();
    Some(grey)
}

/// A dark-to-light edge tilted a little off vertical, as grey levels at
/// `size` × `size`: each pixel is the share of it on the light side
/// (worked out from 8 × 8 points), so the smaller picture is the bigger one
/// averaged.
fn edge(size: u32) -> Vec<f32> {
    let scale = OUTPUT as f32 / size as f32;
    let light = |x: f32, y: f32| x > 30.0 + 0.3 * (y - 32.0);
    (0..size * size)
        .map(|index| {
            let (px, py) = ((index % size) as f32, (index / size) as f32);
            let mut inside = 0;
            for sy in 0..8 {
                for sx in 0..8 {
                    let x = (px + (sx as f32 + 0.5) / 8.0) * scale;
                    let y = (py + (sy as f32 + 0.5) / 8.0) * scale;
                    inside += usize::from(light(x, y));
                }
            }
            0.15 + 0.7 * inside as f32 / 64.0
        })
        .collect()
}

/// `picture` (`SCENE` × `SCENE`) stretched to `OUTPUT` × `OUTPUT` by
/// bilinear filtering, edges clamped: what an upscale that knows nothing
/// about edges gives.
fn bilinear(picture: &[f32]) -> Vec<f32> {
    let at = |x: i32, y: i32| {
        let clamp = |v: i32| v.clamp(0, SCENE as i32 - 1) as u32;
        picture[(clamp(y) * SCENE + clamp(x)) as usize]
    };
    (0..OUTPUT * OUTPUT)
        .map(|index| {
            let scale = SCENE as f32 / OUTPUT as f32;
            let x = ((index % OUTPUT) as f32 + 0.5) * scale - 0.5;
            let y = ((index / OUTPUT) as f32 + 0.5) * scale - 0.5;
            let (fx, fy) = (x - x.floor(), y - y.floor());
            let (x, y) = (x.floor() as i32, y.floor() as i32);
            let top = at(x, y) * (1.0 - fx) + at(x + 1, y) * fx;
            let bottom = at(x, y + 1) * (1.0 - fx) + at(x + 1, y + 1) * fx;
            top * (1.0 - fy) + bottom * fy
        })
        .collect()
}

/// The mean absolute difference of two pictures.
fn error(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum::<f32>() / a.len() as f32
}

#[test]
fn a_flat_colour_comes_through_the_light_upscale_unchanged() {
    let flat = vec![0.6; (SCENE * SCENE) as usize];
    let Some(upscaled) = light_upscale(&flat, crate::DEFAULT_UPSCALE_SHARPNESS) else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let worst = upscaled
        .iter()
        .map(|grey| (grey - 0.6).abs())
        .fold(0.0, f32::max);
    assert!(worst <= 1.5 / 255.0, "worst difference {worst}");
}

/// Near an edge the Light upscale sharpens what bilinear filtering
/// blurs: its picture is nearer the edge drawn at the output's size, more
/// so at full sharpness, and at none it's no worse than bilinear.
#[test]
fn the_light_upscale_keeps_edges_sharper_than_bilinear_filtering() {
    let scene = edge(SCENE);
    let full = edge(OUTPUT);
    let Some(default) = light_upscale(&scene, crate::DEFAULT_UPSCALE_SHARPNESS) else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let soft = light_upscale(&scene, 0.0).unwrap();
    let stretched = error(&bilinear(&scene), &full);
    let light = error(&default, &full);
    let unsharpened = error(&soft, &full);
    eprintln!("bilinear {stretched:.4}, light {light:.4}, light unsharpened {unsharpened:.4}");
    assert!(
        light < 0.85 * stretched,
        "light {light} against bilinear {stretched}"
    );
    assert!(
        unsharpened < stretched * 1.05,
        "{unsharpened} against {stretched}"
    );
    assert!(
        light < unsharpened,
        "sharpness sharpens: {light} against {unsharpened}"
    );
    // Held within the nearest texels' range: nothing darker or lighter
    // than the picture's own levels.
    let (low, high) = default.iter().fold((1.0f32, 0.0f32), |(low, high), &g| {
        (low.min(g), high.max(g))
    });
    assert!(
        low >= 0.15 - 2.0 / 255.0 && high <= 0.85 + 2.0 / 255.0,
        "{low}..{high}"
    );
}
