//! Upscaling (roadmap G9): below a render scale of 1 the finished picture is
//! upscaled to the output with FSR 1-style EASU and RCAS (`upscale.wgsl`),
//! which keeps edges closer to a full-size frame than stretching does. With
//! TAA on, TAA upscales instead (stage 2, `fs_taau`), from the jittered
//! frames before, and only RCAS sharpens after it.

use super::*;

fn scaled(render_scale: f32, anti_aliasing: crate::AntiAliasing) -> GraphicsSettings {
    GraphicsSettings {
        render_scale: Some(render_scale),
        anti_aliasing: Some(anti_aliasing),
        ..msaa_default()
    }
}

/// The red channel of each pixel.
fn reds(pixels: &[u8]) -> Vec<u8> {
    pixels.chunks(4).map(|pixel| pixel[0]).collect()
}

/// `small` (`width` × `height` reds) stretched to twice its size with
/// bilinear filtering, sampling where the GPU's linear sampler would.
fn stretched(small: &[u8], (width, height): (u32, u32)) -> Vec<u8> {
    let at = |x: i64, y: i64| {
        let x = x.clamp(0, width as i64 - 1);
        let y = y.clamp(0, height as i64 - 1);
        f32::from(small[(y * width as i64 + x) as usize])
    };
    let mut out = Vec::new();
    for y in 0..height * 2 {
        for x in 0..width * 2 {
            let sx = (x as f32 + 0.5) / 2.0 - 0.5;
            let sy = (y as f32 + 0.5) / 2.0 - 0.5;
            let (x0, y0) = (sx.floor(), sy.floor());
            let (fx, fy) = (sx - x0, sy - y0);
            let (x0, y0) = (x0 as i64, y0 as i64);
            let top = at(x0, y0) * (1.0 - fx) + at(x0 + 1, y0) * fx;
            let bottom = at(x0, y0 + 1) * (1.0 - fx) + at(x0 + 1, y0 + 1) * fx;
            out.push((top * (1.0 - fy) + bottom * fy).round() as u8);
        }
    }
    out
}

fn difference(a: &[u8], b: &[u8]) -> u64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum()
}

#[test]
fn half_scale_is_upscaled_closer_to_full_size_than_stretching() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = tilted_block();
    let (width, height) = (160, 96);
    let draw = |size: (u32, u32), settings: &GraphicsSettings| {
        let mut renderer = TextureRenderer::new(&device, &queue, size.0, size.1);
        renderer.set_graphics(settings);
        renderer.render(&list).unwrap();
        reds(&renderer.read_pixels())
    };
    let off = crate::AntiAliasing::Off;
    let full = draw((width, height), &scaled(1.0, off));
    let small = draw((width / 2, height / 2), &scaled(1.0, off));
    let upscaled = draw((width, height), &scaled(0.5, off));
    let stretched = stretched(&small, (width / 2, height / 2));
    let (upscaled_off, stretched_off) =
        (difference(&upscaled, &full), difference(&stretched, &full));
    assert!(
        upscaled_off < stretched_off,
        "upscaled is {upscaled_off} from full size, stretched {stretched_off}"
    );
    // The block is still where it was: its bright pixels nearly all match.
    let bright = |reds: &[u8]| reds.iter().filter(|&&red| red > 200).count();
    let (a, b) = (bright(&full), bright(&upscaled));
    assert!(
        a.abs_diff(b) * 20 < a,
        "{a} bright pixels at full size, {b} upscaled"
    );
}

#[test]
fn only_a_scale_below_one_makes_upscaling_targets_and_they_are_freed() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = tilted_block();
    let mut renderer = TextureRenderer::new(&device, &queue, 96, 64);
    let alive =
        |renderer: &TextureRenderer| Arc::strong_count(&renderer.scene.targets_alive.upscale) - 1;
    for (scale, anti_aliasing, upscaled) in [
        (1.0, crate::AntiAliasing::Fxaa, false),
        (0.5, crate::AntiAliasing::Fxaa, true),
        (0.75, crate::AntiAliasing::Off, true),
        (0.67, crate::AntiAliasing::Msaa4, true),
        (1.5, crate::AntiAliasing::Fxaa, false),
        (1.0, crate::AntiAliasing::Off, false),
    ] {
        renderer.set_graphics(&scaled(scale, anti_aliasing));
        renderer.render(&list).unwrap();
        let targets = &renderer.scene.frame_targets;
        assert_eq!(targets.upscale.is_some(), upscaled, "at {scale}");
        assert_eq!(alive(&renderer), usize::from(upscaled), "at {scale}");
        // With FXAA, it smooths the picture at the size it's drawn at.
        assert_eq!(
            renderer.scene.anti_aliasing_targets_alive().1,
            usize::from(anti_aliasing == crate::AntiAliasing::Fxaa)
        );
        let pixels = renderer.read_pixels();
        let block = pixels.chunks(4).filter(|pixel| pixel[0] > 245).count();
        assert!(
            block > 200,
            "at {scale} with {anti_aliasing:?}: the block is drawn ({block} pixels)"
        );
    }
}

#[test]
fn flat_colors_come_through_upscaling_unchanged() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // The middle of a big lit block, away from its edges.
    let list = list_of(vec![big_block()]);
    let draw = |scale| {
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.set_graphics(&scaled(scale, crate::AntiAliasing::Off));
        renderer.render(&list).unwrap();
        renderer.read_pixels()
    };
    let (full, upscaled) = (draw(1.0), draw(0.5));
    let middle = |pixels: &[u8]| -> Vec<u8> {
        (28..36)
            .flat_map(|y| (28..36).map(move |x| (y * 64 + x) * 4))
            .flat_map(|at| pixels[at..at + 3].to_vec())
            .collect()
    };
    for (a, b) in middle(&full).iter().zip(middle(&upscaled)) {
        assert!(a.abs_diff(b) <= 2, "{a} vs {b}");
    }
}

/// Draws `list` at `size` with `settings` for `frames` frames, and reads the
/// last.
fn after_frames(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    list: &DrawList,
    size: (u32, u32),
    settings: &GraphicsSettings,
    frames: u32,
) -> Vec<u8> {
    let mut renderer = TextureRenderer::new(device, queue, size.0, size.1);
    renderer.set_graphics(settings);
    for _ in 0..frames {
        renderer.render(list).unwrap();
    }
    renderer.read_pixels()
}

/// Stage 2: at half scale, TAA's upscale over a few dozen frames comes
/// closer to the full-size TAA frame than the spatial upscale of one frame,
/// and it keeps the block where it was.
#[test]
fn taa_upscales_half_scale_closer_to_full_size_than_the_spatial_upscale() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let gpu = (&device, &queue);
    let list = tilted_block();
    let size = (160, 96);
    let taa = crate::AntiAliasing::Taa;
    let full = reds(&after_frames(gpu, &list, size, &scaled(1.0, taa), 24));
    let temporal = reds(&after_frames(gpu, &list, size, &scaled(0.5, taa), 48));
    let spatial = reds(&after_frames(
        gpu,
        &list,
        size,
        &scaled(0.5, crate::AntiAliasing::Fxaa),
        1,
    ));
    let (temporal_off, spatial_off) = (difference(&temporal, &full), difference(&spatial, &full));
    assert!(
        temporal_off < spatial_off,
        "TAA's upscale is {temporal_off} from full size, the spatial one {spatial_off}"
    );
    let bright = |reds: &[u8]| reds.iter().filter(|&&red| red > 200).count();
    let (a, b) = (bright(&full), bright(&temporal));
    assert!(
        a.abs_diff(b) * 20 < a,
        "{a} bright pixels at full size, {b} upscaled by TAA"
    );
}

/// Stage 2's targets: below 1 with TAA, TAA's history and its result are
/// at the output's size, there's no spatial upscale target (only the
/// sharpen), and bloom starts from the output's size. They go at full size.
#[test]
fn taa_upscales_with_output_sized_history_and_no_spatial_upscale() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = tilted_block();
    let (width, height) = (96, 64);
    let mut renderer = TextureRenderer::new(&device, &queue, width, height);
    for (scale, upscales) in [(0.5, true), (1.0, false), (0.75, true), (1.5, false)] {
        renderer.set_graphics(&scaled(scale, crate::AntiAliasing::Taa));
        renderer.render(&list).unwrap();
        let targets = &renderer.scene.frame_targets;
        let temporal = targets.temporal.as_ref().expect("TAA's targets");
        assert_eq!(temporal.upscales(), upscales, "at {scale}");
        assert_eq!(temporal.upscaled_view().is_some(), upscales, "at {scale}");
        assert_eq!(targets.upscale.is_some(), upscales, "at {scale}");
        if let Some(upscale) = &targets.upscale {
            assert!(upscale.upscaled.is_none(), "TAA upscaled already");
            assert_eq!(
                targets.size,
                (
                    (width as f32 * scale) as u32,
                    (height as f32 * scale) as u32
                )
            );
        }
        let first_bloom = targets.levels[0].texture().size();
        let source = if upscales {
            (width, height)
        } else {
            targets.size
        };
        assert_eq!(
            (first_bloom.width, first_bloom.height),
            (source.0 / 2, source.1 / 2),
            "at {scale}"
        );
        let pixels = renderer.read_pixels();
        let block = pixels.chunks(4).filter(|pixel| pixel[0] > 245).count();
        let most = pixels.chunks(4).map(|pixel| pixel[0]).max();
        assert!(
            block > 200,
            "at {scale}: the block is drawn ({block} pixels, the brightest {most:?})"
        );
    }
}

/// Stage 2: the middle of a flat block comes through TAA's upscale as it
/// does at full size.
#[test]
fn flat_colors_come_through_taa_upscaling_unchanged() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = list_of(vec![big_block()]);
    let draw = |scale| {
        after_frames(
            (&device, &queue),
            &list,
            (64, 64),
            &scaled(scale, crate::AntiAliasing::Taa),
            12,
        )
    };
    let (full, upscaled) = (draw(1.0), draw(0.5));
    let middle = |pixels: &[u8]| -> Vec<u8> {
        (28..36)
            .flat_map(|y| (28..36).map(move |x| (y * 64 + x) * 4))
            .flat_map(|at| pixels[at..at + 3].to_vec())
            .collect()
    };
    for (a, b) in middle(&full).iter().zip(middle(&upscaled)) {
        assert!(a.abs_diff(b) <= 2, "{a} vs {b}");
    }
}

#[test]
fn flat_colors_come_through_fsr3_upscaling_unchanged() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = list_of(vec![big_block()]);
    let draw = |scale| {
        after_frames(
            (&device, &queue),
            &list,
            (64, 64),
            &GraphicsSettings {
                upscaler: Some(crate::Upscaler::Fsr3),
                ..scaled(scale, crate::AntiAliasing::Taa)
            },
            12,
        )
    };
    let (full, upscaled) = (draw(1.0), draw(0.5));
    let middle = |pixels: &[u8]| -> Vec<u8> {
        (28..36)
            .flat_map(|y| (28..36).map(move |x| (y * 64 + x) * 4))
            .flat_map(|at| pixels[at..at + 3].to_vec())
            .collect()
    };
    for (a, b) in middle(&full).iter().zip(middle(&upscaled)) {
        assert!(a.abs_diff(b) <= 2, "{a} vs {b}");
    }
}

/// GPU time of upscaling at 0.67 and 0.5 scale, for `docs/rendering/post.md`:
/// `cargo test -p axcenity-render --release --lib -- --ignored
/// bench_upscaling --nocapture` on a device with timestamps.
///
/// For each output size it draws a field of blocks at full size, then at
/// each scale twice: upscaled to the output, and at the smaller size
/// itself. The upscaled frame less the small one is what the upscale
/// costs; the full-size frame less the upscaled one is what the scale saves.
/// It runs for each upscaler: FSR 1 and Light with FXAA (EASU and RCAS, or
/// Light's one pass), Temporal and FSR 3 with TAA (TAA's own upscale at the
/// output's size, or FSR 3's passes in its place, then RCAS). The native
/// frames are drawn with the same anti-aliasing.
#[test]
#[ignore]
fn bench_upscaling() {
    let instance = crate::adapters::instance();
    let Ok(adapter) = pollster::block_on(crate::adapters::adapter(&instance, None)) else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    if !adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
        eprintln!("skipped: the adapter has no timestamps");
        return;
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: wgpu::Features::TIMESTAMP_QUERY,
        ..Default::default()
    }))
    .unwrap();
    let mut items = vec![big_block()];
    for x in -12..12 {
        for z in 0..24 {
            items.push(item(
                Shape::Block,
                Vec3::new(
                    x as f32 * 1.5,
                    -2.0 + (x * z % 3) as f32 * 0.5,
                    -4.0 - z as f32 * 1.5,
                ),
                1.0,
            ));
        }
    }
    let mut list = list_of(items);
    list.shadows.enabled = true;
    list.post.enabled = true;
    list.ambient.intensity = 0.3;
    // Median GPU frame and post-processing (which includes the upscale).
    let measure = |size: (u32, u32), scale: f32, upscaler: crate::Upscaler| {
        let anti_aliasing = if upscaler.temporal(false) {
            crate::AntiAliasing::Taa
        } else {
            crate::AntiAliasing::Fxaa
        };
        let mut renderer = TextureRenderer::new(&device, &queue, size.0, size.1);
        renderer.set_graphics(&GraphicsSettings {
            upscaler: Some(upscaler),
            ..scaled(scale, anti_aliasing)
        });
        let (mut frames, mut posts) = (Vec::new(), Vec::new());
        for frame in 0..230 {
            renderer.render(&list).unwrap();
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            let stats = renderer.stats();
            if frame >= 30
                && let (Some(gpu), Some(post)) =
                    (stats.gpu_time, stats.pass_time(FramePass::PostProcessing))
            {
                frames.push(gpu.as_secs_f64() * 1000.0);
                posts.push(post.as_secs_f64() * 1000.0);
            }
        }
        let median = |values: &mut Vec<f64>| {
            values.sort_by(f64::total_cmp);
            values[values.len() / 2]
        };
        (median(&mut frames), median(&mut posts))
    };
    println!("{}", adapter.get_info().name);
    for upscaler in [
        crate::Upscaler::Fsr1,
        crate::Upscaler::Light,
        crate::Upscaler::Temporal,
        crate::Upscaler::Fsr3,
    ] {
        println!(
            "{}: output     scale  frame ms  post ms  | same size native: frame  post | upscale cost  saved vs 1.0",
            upscaler.label()
        );
        for size in [(1920, 1080), (2560, 1440), (3840, 2160)] {
            let (full, full_post) = measure(size, 1.0, upscaler);
            println!(
                "{:>4}x{:<4}  1.00  {full:>8.3}  {full_post:>7.3}  |",
                size.0, size.1
            );
            for scale in [0.67_f32, 0.5] {
                let (frame, post) = measure(size, scale, upscaler);
                let small = (
                    (size.0 as f32 * scale).round() as u32,
                    (size.1 as f32 * scale).round() as u32,
                );
                let (native, native_post) = measure(small, 1.0, upscaler);
                println!(
                    "{:>4}x{:<4}  {scale:.2}  {frame:>8.3}  {post:>7.3}  | {:>4}x{:<4} {native:>6.3} {native_post:>6.3} | {:>11.3}  {:>11.3}",
                    size.0,
                    size.1,
                    small.0,
                    small.1,
                    frame - native,
                    full - frame,
                );
            }
        }
    }
}

#[test]
fn dynamic_resolution_lowers_the_scene_and_keeps_the_output_size() {
    // Dynamic resolution needs the GPU's times: a device with timestamps.
    let instance = crate::adapters::instance();
    let Ok(adapter) = pollster::block_on(crate::adapters::adapter(&instance, None)) else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    if !adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
        eprintln!("skipped: the adapter has no timestamps");
        return;
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: wgpu::Features::TIMESTAMP_QUERY,
        ..Default::default()
    }))
    .unwrap();
    let (width, height) = (192, 128);
    let mut renderer = TextureRenderer::new(&device, &queue, width, height);
    // A frame rate no GPU here holds at this size: it comes down.
    let settings = GraphicsSettings {
        dynamic_resolution: Some(crate::DynamicResolution {
            target_fps: 360.0,
            min_scale: 0.5,
            max_scale: 1.0,
        }),
        ..msaa_default()
    };
    renderer.set_graphics(&settings);
    assert_eq!(
        renderer.graphics().render_scale,
        1.0,
        "it starts at the highest"
    );
    let list = tilted_block();
    let mut scales = Vec::new();
    for _ in 0..80 {
        renderer.render(&list).unwrap();
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        scales.push(renderer.steer_resolution(None).unwrap());
        if renderer
            .stats()
            .gpu_time
            .is_some_and(|time| time.as_secs_f32() < 0.002)
        {
            eprintln!("skipped: this GPU draws it inside 2 ms");
            return;
        }
    }
    let (scale, _, average) = renderer.resolution_steering().unwrap();
    assert!(scale < 1.0, "{scales:?}");
    assert!(average < 1.0 && average >= scale);
    assert!(scales.iter().all(|&scale| (0.5..=1.0).contains(&scale)));
    // The scene is drawn at the scale; the picture stays the output's size.
    renderer.render(&list).unwrap();
    let expected = scene::scene_size(
        (width, height),
        renderer.graphics(),
        renderer.capabilities(),
    );
    assert_eq!(renderer.scene.frame_targets.size, expected);
    assert!(expected.0 < width);
    assert_eq!(renderer.read_pixels().len(), (width * height * 4) as usize);
    // New settings keep the scale it found, within their range.
    renderer.set_graphics(&GraphicsSettings {
        shadow_distance: Some(50.0),
        ..settings.clone()
    });
    assert_eq!(renderer.graphics().render_scale, scale);
    // Off, the render scale is the settings' again.
    renderer.set_graphics(&msaa_default());
    assert_eq!(renderer.graphics().render_scale, 1.0);
    assert!(renderer.resolution_steering().is_none());
    assert_eq!(renderer.steer_resolution(None), None);
}

/// The upscaler setting (docs/rendering/upscaling.md): FSR 1 chosen with
/// TAA keeps TAA at the scene's size and upscales spatially; Temporal
/// chosen with FXAA turns TAA on and upscales with it.
#[test]
fn the_upscaler_setting_picks_the_spatial_or_temporal_upscale() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = tilted_block();
    let mut renderer = TextureRenderer::new(&device, &queue, 96, 64);
    for (upscaler, anti_aliasing, temporal) in [
        (crate::Upscaler::Fsr1, crate::AntiAliasing::Taa, false),
        (crate::Upscaler::Temporal, crate::AntiAliasing::Fxaa, true),
        (crate::Upscaler::Automatic, crate::AntiAliasing::Taa, true),
        (crate::Upscaler::Automatic, crate::AntiAliasing::Fxaa, false),
        (crate::Upscaler::Fsr3, crate::AntiAliasing::Fxaa, true),
        (crate::Upscaler::Light, crate::AntiAliasing::Taa, false),
        (crate::Upscaler::Light, crate::AntiAliasing::Fxaa, false),
    ] {
        renderer.set_graphics(&GraphicsSettings {
            upscaler: Some(upscaler),
            ..scaled(0.5, anti_aliasing)
        });
        renderer.render(&list).unwrap();
        let targets = &renderer.scene.frame_targets;
        let upscale = targets.upscale.as_ref().expect("an upscale target");
        let taa = targets.temporal.as_ref().is_some_and(|t| t.has_taa());
        assert_eq!(
            taa,
            anti_aliasing == crate::AntiAliasing::Taa || temporal,
            "{upscaler:?}"
        );
        assert_eq!(
            targets.temporal.as_ref().is_some_and(|t| t.upscales()),
            temporal,
            "{upscaler:?} with {anti_aliasing:?}"
        );
        assert_eq!(
            targets.temporal.as_ref().is_some_and(|t| t.uses_fsr3()),
            upscaler == crate::Upscaler::Fsr3,
            "{upscaler:?}"
        );
        // FSR 1's EASU target only where TAA didn't upscale and the Light
        // upscale's one pass doesn't need it.
        let light = upscaler == crate::Upscaler::Light;
        assert_eq!(targets.light_upscale, light, "{upscaler:?}");
        assert_eq!(
            upscale.upscaled.is_none(),
            temporal || light,
            "{upscaler:?}"
        );
        let pixels = renderer.read_pixels();
        let block = pixels.chunks(4).filter(|pixel| pixel[0] > 245).count();
        assert!(block > 200, "{upscaler:?}: the block is drawn ({block})");
    }
}

/// The upscale sharpness reaches RCAS: at 1 the block's edges are steeper
/// than at 0, and FSR's default 0.9 is between.
#[test]
fn the_upscale_sharpness_changes_how_much_rcas_sharpens() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = tilted_block();
    let draw = |sharpness: Option<f32>| {
        let mut renderer = TextureRenderer::new(&device, &queue, 160, 96);
        renderer.set_graphics(&GraphicsSettings {
            upscale_sharpness: sharpness,
            ..scaled(0.5, crate::AntiAliasing::Off)
        });
        renderer.render(&list).unwrap();
        reds(&renderer.read_pixels())
    };
    // How steep the picture is: the sum of each pixel's step to the next.
    let steepness = |reds: &[u8]| -> u64 {
        reds.windows(2)
            .map(|pair| u64::from(pair[0].abs_diff(pair[1])))
            .sum()
    };
    let soft = steepness(&draw(Some(0.0)));
    let default = steepness(&draw(None));
    let sharp = steepness(&draw(Some(1.0)));
    assert!(
        soft < default && default < sharp,
        "steepness at 0 {soft}, default {default}, 1 {sharp}"
    );
}

/// A 256² texture of fixed noise, fine enough that a half-size scene
/// picks a smaller mip of it than the output would.
struct Noise(Vec<u8>);

impl Noise {
    fn new() -> Self {
        let rgba = (0..256u32 * 256)
            .flat_map(|i| {
                let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
                x ^= x >> 15;
                x = x.wrapping_mul(0x2c1b_3c6d);
                x ^= x >> 12;
                let v = (x & 0xff) as u8;
                [v, v, v, 255]
            })
            .collect();
        Noise(rgba)
    }
}

impl TextureSource for Noise {
    fn key(&self) -> u64 {
        77_501
    }
    fn size(&self) -> (u32, u32) {
        (256, 256)
    }
    fn rgba(&self) -> &[u8] {
        &self.0
    }
}

/// The mip bias (docs/rendering/upscaling.md): a fine texture drawn at
/// half scale keeps detail closer to the full-size frame's with it than
/// without, and a full-size frame is the same either way.
#[test]
fn the_mip_bias_keeps_fine_texture_detail_when_upscaling() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = list_of(vec![DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(Arc::new(Ground)),
        transform: Mat4::IDENTITY,
        material: Material {
            base_color: [1.0; 3],
            roughness: 1.0,
            base_color_texture: Some(Arc::new(Noise::new())),
            ..Material::default()
        },
        uv_tile: 0.0,
        casts_shadow: false,
        id: 0,
        cull_distance: 0.0,
        skin: None,
        sway: None,
        decal_role: Default::default(),
        weather: Default::default(),
    }]);
    list.camera.position = Vec3::new(0.0, 7.0, 0.0);
    list.camera.look_at = Vec3::new(0.0, 0.0, -0.01);
    list.ambient.intensity = 1.0;
    let draw = |scale: f32, biased: bool| {
        crate::renderer::upscaling::NO_MIP_BIAS.with(|off| off.set(!biased));
        let mut renderer = TextureRenderer::new(&device, &queue, 128, 128);
        renderer.set_graphics(&scaled(scale, crate::AntiAliasing::Off));
        renderer.render(&list).unwrap();
        let pixels = renderer.read_pixels();
        crate::renderer::upscaling::NO_MIP_BIAS.with(|off| off.set(false));
        pixels
    };
    // The spread of the middle's brightness: how much detail it shows.
    let spread = |pixels: &[u8]| {
        let values: Vec<f32> = (32..96)
            .flat_map(|y| (32..96).map(move |x| (y * 128 + x) * 4))
            .map(|at| f32::from(pixels[at + 1]))
            .collect();
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        (values.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / values.len() as f32).sqrt()
    };
    assert_eq!(draw(1.0, true), draw(1.0, false), "full size is unchanged");
    let full = spread(&draw(1.0, true));
    let biased = spread(&draw(0.5, true));
    let unbiased = spread(&draw(0.5, false));
    assert!(
        (full - biased).abs() < (full - unbiased).abs(),
        "detail at full size {full}, half scale with the bias {biased}, without {unbiased}"
    );
}
