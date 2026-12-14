//! Screen-space reflections (renderer/screen_reflections.rs): a smooth
//! floor shows a glowing block that's on the screen, from the second frame
//! (they read last frame's picture), a floor under a roof doesn't mirror
//! the bright sky the roof hides, a rough floor is left as it was, and
//! turning them off frees the pass and draws as before. At Medium, wet
//! weather turns them on (and the camera's probe) and drying turns them off.

use super::*;

/// The frame size, square.
const SIZE: u32 = 96;

fn screen_reflections(on: bool) -> crate::GraphicsSettings {
    crate::GraphicsSettings {
        anti_aliasing: Some(crate::AntiAliasing::Off),
        screen_space_reflections: Some(on),
        ..msaa_default()
    }
}

fn block(size: Vec3, position: Vec3, material: Material) -> DrawItem {
    DrawItem {
        transform: Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, position),
        material,
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    }
}

/// A black floor of `roughness` under a black sky, and a glowing red block
/// standing on it ahead of the camera, which looks along the floor at it:
/// the floor in front of the block mirrors it on the screen.
fn floor_and_red_block(roughness: f32) -> DrawList {
    let floor = block(
        Vec3::new(60.0, 1.0, 60.0),
        Vec3::new(0.0, -0.5, 0.0),
        Material {
            base_color: [0.02; 3],
            roughness,
            ..Material::default()
        },
    );
    let red = block(
        Vec3::new(8.0, 3.0, 1.0),
        Vec3::new(0.0, 1.5, -8.0),
        Material {
            base_color: [0.0; 3],
            emissive: [1.0, 0.0, 0.0],
            ..Material::default()
        },
    );
    let mut list = list_of(vec![floor, red]);
    list.camera = Camera {
        position: Vec3::new(0.0, 2.0, 6.0),
        look_at: Vec3::new(0.0, 0.0, -6.0),
        fov_y_degrees: 60.0,
    };
    list.sun.intensity = 0.0;
    list.ambient.intensity = 0.0;
    list.shadows.enabled = false;
    list
}

/// Where `point` is drawn in a `SIZE`-square frame of `list`, in pixels.
fn on_screen(list: &DrawList, point: Vec3) -> (usize, usize) {
    let clip = view_projection(list, 1.0) * point.extend(1.0);
    let ndc = clip.truncate() / clip.w;
    (
        ((ndc.x * 0.5 + 0.5) * SIZE as f32) as usize,
        ((0.5 - ndc.y * 0.5) * SIZE as f32) as usize,
    )
}

fn pixel(pixels: &[u8], (x, y): (usize, usize)) -> [u8; 4] {
    pixels[(y * SIZE as usize + x) * 4..][..4]
        .try_into()
        .unwrap()
}

/// Draws `list` `frames` times and reads the last.
fn frames(renderer: &mut TextureRenderer, list: &DrawList, frames: usize) -> Vec<u8> {
    for _ in 0..frames {
        renderer.render(list).unwrap();
    }
    renderer.read_pixels()
}

/// Where the floor mirrors the red block's middle: the camera's line to
/// the block's mirror image (below the floor) crosses the floor there.
fn mirror_point(list: &DrawList) -> Vec3 {
    let eye = list.camera.position;
    let image = Vec3::new(0.0, -1.5, -8.0);
    eye + (image - eye) * (eye.y / (eye.y - image.y))
}

#[test]
fn a_smooth_floor_mirrors_a_block_on_the_screen_from_the_second_frame() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = floor_and_red_block(0.05);
    let at = on_screen(&list, mirror_point(&list));
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&screen_reflections(false));
    let off = pixel(&frames(&mut renderer, &list, 2), at);
    renderer.set_graphics(&screen_reflections(true));
    // The first frame has no last frame to read.
    let first = pixel(&frames(&mut renderer, &list, 1), at);
    assert_eq!(first, off, "nothing on the first frame");
    let on = pixel(&frames(&mut renderer, &list, 2), at);
    assert!(renderer.scene.screen_reflections.is_some());
    assert!(
        on[0] > off[0] + 40 && on[0] > on[1] + 40,
        "the floor shows the red block: {off:?} -> {on:?}"
    );
    // Its reflection, not the block: the floor just beside the image's
    // sides stays dark.
    let beside = on_screen(&list, mirror_point(&list) + Vec3::new(3.2, 0.0, 0.0));
    let aside = pixel(&renderer.read_pixels(), beside);
    assert!(aside[0] < 20, "beside the reflection: {aside:?}");
}

#[test]
fn a_rough_floor_draws_as_with_them_off() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // Rougher than the cutoff, and nothing shades the sky: no sun.
    let list = floor_and_red_block(0.8);
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&screen_reflections(false));
    let off = frames(&mut renderer, &list, 2);
    renderer.set_graphics(&screen_reflections(true));
    let on = frames(&mut renderer, &list, 3);
    assert!(renderer.scene.screen_reflections.is_some());
    assert_eq!(on, off);
}

#[test]
fn turning_them_off_frees_the_pass_and_draws_as_before() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = floor_and_red_block(0.05);
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&screen_reflections(false));
    let before = frames(&mut renderer, &list, 2);
    assert!(renderer.scene.screen_reflections.is_none());
    let bytes = renderer.stats().target_bytes;
    renderer.set_graphics(&screen_reflections(true));
    assert_ne!(frames(&mut renderer, &list, 3), before);
    renderer.set_graphics(&screen_reflections(false));
    // As many frames as `before`: screen-space GI (on at the default
    // preset) reads the frame before, and starts again when the targets
    // are made anew.
    assert_eq!(frames(&mut renderer, &list, 2), before);
    assert!(renderer.scene.screen_reflections.is_none());
    assert_eq!(
        renderer.stats().target_bytes,
        bytes,
        "its buffers are freed"
    );
}

/// A black, smooth floor under a bright sky and a high sun, seen from
/// above looking down, with a wide roof `roof` high over the left half of
/// what's seen (above the frame, so the screen can't find it).
fn floor_under_a_bright_sky(roof: bool) -> DrawList {
    let floor = block(
        Vec3::new(200.0, 1.0, 200.0),
        Vec3::new(0.0, -0.5, 0.0),
        Material {
            base_color: [0.0; 3],
            roughness: 0.08,
            ..Material::default()
        },
    );
    let mut items = vec![floor];
    if roof {
        items.push(block(
            Vec3::new(30.0, 0.5, 60.0),
            Vec3::new(-15.0, 9.0, -10.0),
            Material {
                base_color: [0.3; 3],
                ..Material::default()
            },
        ));
    }
    let mut list = list_of(items);
    list.sky = Sky {
        top_color: [0.9, 0.92, 0.95],
        horizon_color: [1.0; 3],
        ground_color: [0.3; 3],
        environment_intensity: 1.0,
        image: None,
        ..Sky::default()
    };
    list.camera = Camera {
        position: Vec3::new(0.0, 6.0, 8.0),
        look_at: Vec3::new(0.0, 0.0, -4.0),
        fov_y_degrees: 50.0,
    };
    // Straight overhead, so the roof's shadow lies right under it.
    list.sun.direction = Vec3::new(0.2, 1.0, 0.3).normalize();
    list.sun.intensity = 1.0;
    list.ambient.intensity = 0.0;
    list
}

#[test]
fn a_floor_under_a_roof_does_not_mirror_the_sky_the_roof_hides() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let under = |list: &DrawList| on_screen(list, Vec3::new(-3.5, 0.0, -2.0));
    let open = |list: &DrawList| on_screen(list, Vec3::new(3.5, 0.0, -2.0));
    // Linear light, summed.
    let brightness = |p: [u8; 4]| {
        let rgb = [p[0], p[1], p[2]].map(|c| f32::from(c) / 255.0);
        let linear = linear_color(rgb);
        linear.x + linear.y + linear.z
    };
    let roofed = floor_under_a_bright_sky(true);
    let clip = view_projection(&roofed, 1.0) * Vec3::new(-6.0, 8.75, -2.0).extend(1.0);
    assert!(clip.y / clip.w > 1.0, "the roof is above the frame");
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);

    // Off: the roof's shadow aside, the floor under it mirrors the sky as
    // brightly as the open floor beside it (the bright blotches).
    renderer.set_graphics(&screen_reflections(false));
    let pixels = frames(&mut renderer, &roofed, 2);
    let (off_under, off_open) = (
        pixel(&pixels, under(&roofed)),
        pixel(&pixels, open(&roofed)),
    );
    assert!(
        brightness(off_under) > brightness(off_open) * 0.8,
        "without them the sky shows under the roof: {off_under:?}, open {off_open:?}"
    );

    renderer.set_graphics(&screen_reflections(true));
    let pixels = frames(&mut renderer, &roofed, 3);
    let (on_under, on_open) = (
        pixel(&pixels, under(&roofed)),
        pixel(&pixels, open(&roofed)),
    );
    assert!(
        brightness(on_under) < brightness(off_under) * 0.5,
        "under the roof the sky's reflection is shaded: {off_under:?} -> {on_under:?}"
    );
    assert!(
        brightness(on_open) > brightness(off_open) * 0.9,
        "the open floor still mirrors the sky: {off_open:?} -> {on_open:?}"
    );
}

/// Ray traced GI's probes know what the roof hides even where the screen
/// doesn't show it: with them, and no screen-space reflections, the rough
/// floor under the roof reflects about as much of the sky as reaches it (a
/// forest's floor and leaves under its canopy went grey with the sky
/// they couldn't see), while the open floor still mirrors it.
#[test]
fn light_probes_shade_the_sky_a_roof_hides_in_reflections() {
    let Some((device, queue)) = ray_test_device() else {
        eprintln!("skipped: no GPU with hardware ray tracing on this machine");
        return;
    };
    let under = |list: &DrawList| on_screen(list, Vec3::new(-3.5, 0.0, -2.0));
    let open = |list: &DrawList| on_screen(list, Vec3::new(3.5, 0.0, -2.0));
    let brightness = |p: [u8; 4]| {
        let rgb = [p[0], p[1], p[2]].map(|c| f32::from(c) / 255.0);
        let linear = linear_color(rgb);
        linear.x + linear.y + linear.z
    };
    // Rough: a smooth floor's sharp reflection is left to the rays and the
    // screen, the probes' light being soft.
    let mut roofed = floor_under_a_bright_sky(true);
    roofed.items[0].material.roughness = 0.6;
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let gi = |on: bool| crate::GraphicsSettings {
        ray_traced_global_illumination: Some(if on {
            crate::RayTracedGlobalIllumination::Medium
        } else {
            crate::RayTracedGlobalIllumination::Off
        }),
        ..screen_reflections(false)
    };
    renderer.set_graphics(&gi(false));
    let pixels = frames(&mut renderer, &roofed, 2);
    let (off_under, off_open) = (
        pixel(&pixels, under(&roofed)),
        pixel(&pixels, open(&roofed)),
    );
    renderer.set_graphics(&gi(true));
    let pixels = frames(&mut renderer, &roofed, 48);
    let (on_under, on_open) = (
        pixel(&pixels, under(&roofed)),
        pixel(&pixels, open(&roofed)),
    );
    // Linear: off, both mirror the sky alike (0.033 and 0.037); on, the
    // floor under the roof keeps under a quarter of it and the open floor,
    // which the roof hides half the sky from, about half (0.0075, 0.017).
    assert!(
        brightness(on_under) < brightness(off_under) * 0.35,
        "under the roof the sky's reflection is shaded: {off_under:?} -> {on_under:?}"
    );
    assert!(
        brightness(on_open) > brightness(off_open) * 0.35
            && brightness(on_under) < brightness(on_open) * 0.6,
        "the open floor keeps more of the sky: {off_open:?} -> {on_open:?}, under {on_under:?}"
    );
}

#[test]
fn at_medium_wet_weather_turns_them_and_the_camera_probe_on_and_drying_turns_them_off() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = floor_and_red_block(0.05);
    let at = on_screen(&list, mirror_point(&list));
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&crate::GraphicsSettings {
        anti_aliasing: Some(crate::AntiAliasing::Off),
        ..crate::GraphicsSettings::preset(crate::Quality::Medium)
    });
    let mut drawn = |renderer: &mut TextureRenderer, wetness: f32| {
        list.weather.wetness = wetness;
        let pixels = frames(renderer, &list, 3);
        let graphics = renderer.graphics();
        let on = (
            graphics.screen_space_reflections,
            graphics.camera_reflection_probe,
        );
        assert_eq!(on.0, renderer.scene.screen_reflections.is_some());
        assert_eq!(on.1, renderer.scene.camera_probe.is_some());
        (on, pixel(&pixels, at))
    };
    // Dry, Medium draws neither: the floor shows no block.
    let (on, dry) = drawn(&mut renderer, 0.0);
    assert_eq!(on, (false, false));
    // A little damp, still not.
    assert_eq!(drawn(&mut renderer, 0.1).0, (false, false));
    // Wet, both: the wet floor mirrors the red block.
    let (on, wet) = drawn(&mut renderer, 1.0);
    assert_eq!(on, (true, true));
    assert!(
        wet[0] > dry[0] + 40 && wet[0] > wet[1] + 40,
        "the wet floor shows the red block: {dry:?} -> {wet:?}"
    );
    // Drying, they stay on until it's nearly dry, so they don't flicker.
    assert_eq!(drawn(&mut renderer, 0.1).0, (true, true));
    let (on, dried) = drawn(&mut renderer, 0.0);
    assert_eq!(on, (false, false));
    assert_eq!(dried, dry, "dry again draws as before");
}
