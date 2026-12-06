//! Screen-space GI: light bounces off what stands near a surface onto it
//! (a red wall tints the floor at its foot), read from last frame's
//! picture, and nothing changes while it's off.

use super::*;

/// The floor just in front of the red block's sunlit face.
const AT_THE_WALL: Vec3 = Vec3::new(0.0, 0.0, -7.6);
/// The floor well away from the block.
const OPEN_FLOOR: Vec3 = Vec3::new(-4.0, 0.0, -4.0);

/// `block_on_floor` with the block red and its face toward the camera in
/// sunlight, as is the floor before it.
fn red_wall() -> DrawList {
    let mut list = block_on_floor();
    list.items[1].material.base_color = [0.8, 0.05, 0.05];
    list.sun.direction = Vec3::new(0.0, 0.6, 1.0);
    list.sun.intensity = 1.5;
    list.ambient.intensity = 0.3;
    list
}

/// High with ambient occlusion on and screen-space GI `on`.
fn with_gi(on: bool) -> GraphicsSettings {
    GraphicsSettings {
        screen_space_gi: Some(on),
        ..with_occlusion(crate::AmbientOcclusion::High)
    }
}

/// The colors `points` are drawn in, in the `frames`th frame of `list`
/// drawn with `settings` (the first has no last frame to gather from).
fn frame_colors(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    list: &DrawList,
    settings: &GraphicsSettings,
    frames: usize,
    points: &[Vec3],
) -> Vec<[u8; 3]> {
    let mut renderer = TextureRenderer::new(device, queue, PROBE_SIZE, PROBE_SIZE);
    renderer.set_graphics(settings);
    for _ in 0..frames {
        renderer.render(list).unwrap();
    }
    let pixels = renderer.read_pixels();
    points
        .iter()
        .map(|point| {
            let clip = view_projection(list, 1.0) * point.extend(1.0);
            let ndc = clip.truncate() / clip.w;
            let x = ((ndc.x * 0.5 + 0.5) * PROBE_SIZE as f32) as usize;
            let y = ((0.5 - ndc.y * 0.5) * PROBE_SIZE as f32) as usize;
            let at = (y * PROBE_SIZE as usize + x) * 4;
            [pixels[at], pixels[at + 1], pixels[at + 2]]
        })
        .collect()
}

/// How much redder than green a color is.
fn red_cast(color: [u8; 3]) -> i32 {
    i32::from(color[0]) - i32::from(color[1])
}

#[test]
fn a_red_wall_tints_the_floor_at_its_foot_and_leaves_open_floor_alone() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = red_wall();
    let points = [AT_THE_WALL, OPEN_FLOOR];
    let off = frame_colors((&device, &queue), &list, &with_gi(false), 3, &points);
    let on = frame_colors((&device, &queue), &list, &with_gi(true), 3, &points);
    assert!(off[0][1] > 60, "the floor is lit: {off:?}");
    assert!(
        red_cast(off[0]).abs() <= 3,
        "without it the floor stays white: {off:?}"
    );
    assert!(
        red_cast(on[0]) > red_cast(off[0]) + 8,
        "the wall's red bounces onto the floor: {on:?} vs {off:?}"
    );
    assert!(
        within(on[1], off[1], 2),
        "open floor is unchanged: {on:?} vs {off:?}"
    );

    // The first frame has no last frame to read: no bounce yet.
    let first = frame_colors((&device, &queue), &list, &with_gi(true), 1, &points);
    assert!(red_cast(first[0]) < red_cast(on[0]), "{first:?} vs {on:?}");

    // The world's occlusion strength 0 takes the bounce with it.
    let mut none = red_wall();
    none.ambient.occlusion = 0.0;
    let without = frame_colors((&device, &queue), &none, &with_gi(true), 3, &[AT_THE_WALL]);
    assert!(red_cast(without[0]).abs() <= 3, "{without:?}");
}

#[test]
fn screen_space_gi_keeps_its_targets_only_while_on() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = red_wall();
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let bounce = |renderer: &TextureRenderer| {
        renderer
            .scene
            .frame_targets
            .occlusion
            .as_ref()
            .map(|targets| {
                (
                    targets.raw_bounce_view.is_some(),
                    targets.blurred_layers.len(),
                )
            })
    };
    renderer.set_graphics(&with_gi(false));
    renderer.render(&list).unwrap();
    assert_eq!(bounce(&renderer), Some((false, 1)));
    for (step, on) in [true, false].iter().cycle().take(6).enumerate() {
        renderer.set_graphics(&with_gi(*on));
        renderer.render(&list).unwrap();
        renderer.render(&list).unwrap();
        assert_eq!(
            bounce(&renderer),
            Some((*on, if *on { 2 } else { 1 })),
            "step {step}"
        );
        assert_eq!(renderer.scene.occlusion_targets_alive(), 1, "step {step}");
    }
    // Without ambient occlusion it has nothing to ride on.
    renderer.set_graphics(&GraphicsSettings {
        screen_space_gi: Some(true),
        ..with_occlusion(crate::AmbientOcclusion::Off)
    });
    renderer.render(&list).unwrap();
    assert_eq!(bounce(&renderer), None);
}
