//! Point light shadows (six faces per light, as many lights as the shadow
//! quality allows) and contact shadows (a short march toward the light
//! through the prepass's depth).

use super::*;

/// The frame size these tests draw at.
const SIZE: u32 = 128;

fn block(middle: Vec3, size: Vec3) -> DrawItem {
    let mut block = item(Shape::Block, middle, 1.0);
    block.transform = Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, middle);
    block.material.base_color = [0.8; 3];
    block.material.roughness = 1.0;
    block
}

/// Where `point` is drawn in a `SIZE`² frame of `list`, as (column, row).
fn screen_of(list: &DrawList, point: Vec3) -> (usize, usize) {
    let clip = view_projection(list, 1.0) * point.extend(1.0);
    let ndc = clip.truncate() / clip.w;
    let x = ((ndc.x * 0.5 + 0.5) * SIZE as f32) as usize;
    let y = ((0.5 - ndc.y * 0.5) * SIZE as f32) as usize;
    (x, y)
}

/// A frame of `list`, as rows of RGBA pixels.
fn frame(renderer: &mut TextureRenderer, list: &DrawList) -> Vec<u8> {
    renderer.render(list).unwrap();
    renderer.read_pixels()
}

fn red_at(pixels: &[u8], (x, y): (usize, usize)) -> u8 {
    pixels[(y * SIZE as usize + x) * 4]
}

/// A point light at the middle, a 2-unit block 3 units from it along
/// `side`, and a wall 8 units out that way, seen from just beside the
/// block looking at the wall. Lit by the light alone.
fn wall_behind_a_block(side: Vec3) -> (DrawList, Vec3) {
    // Across the wall, and a different way for the camera to stand.
    let across = if side.y.abs() > 0.5 { Vec3::X } else { Vec3::Y };
    let wall_size = Vec3::splat(24.0) - side.abs() * 23.0;
    let wall = block(side * 8.0, wall_size);
    let blocker = block(side * 3.0, Vec3::splat(2.0));
    let mut list = list_of(vec![wall, blocker]);
    list.sun.intensity = 0.0;
    list.lights.push(Light {
        brightness: 12.0,
        ..shadowing_point_light(Vec3::ZERO, 20.0)
    });
    // The wall's face toward the light, where the block's shadow falls.
    let shaded = side * 7.5;
    list.camera = Camera {
        position: side * 5.0 + across * 2.5,
        look_at: shaded,
        fov_y_degrees: 70.0,
    };
    (list, shaded)
}

#[test]
fn a_shadow_casting_point_light_shadows_a_part_on_every_side_of_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let sides = [
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Vec3::NEG_Z,
    ];
    for side in sides {
        let (mut list, shaded) = wall_behind_a_block(side);
        let pixel = screen_of(&list, shaded);
        let shadowed = red_at(&frame(&mut renderer, &list), pixel);
        assert_eq!(renderer.scene.point_shadow_maps_alive(), 1, "{side}");

        list.items[1].casts_shadow = false;
        let lit = red_at(&frame(&mut renderer, &list), pixel);
        assert!(
            lit > shadowed + 40,
            "the block shadows the wall toward {side}: {shadowed} vs {lit}"
        );

        // With `Shadows` false there's none, and no point shadow map.
        list.items[1].casts_shadow = true;
        list.lights[0].point_shadows = None;
        let unshadowed = red_at(&frame(&mut renderer, &list), pixel);
        assert!(
            unshadowed.abs_diff(lit) <= 2,
            "{side}: {unshadowed} vs {lit}"
        );
        assert!(renderer.scene.point_shadow_map.is_none());
        assert_eq!(renderer.scene.point_shadow_maps_alive(), 0);
    }
}

#[test]
fn a_still_lamp_keeps_its_shadow_faces_until_its_light_or_a_caster_changes() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let (mut list, shaded) = wall_behind_a_block(Vec3::NEG_Z);
    let pixel = screen_of(&list, shaded);
    // Without screen-space GI, whose bounce builds up over the first frames
    // (`GI_SETTLES`), so a frame is the same whenever it's drawn.
    let settings = GraphicsSettings {
        screen_space_gi: Some(false),
        ..msaa_default()
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&settings);
    let lamp = |renderer: &TextureRenderer| {
        let stats = renderer.stats();
        (stats.lamp_views_kept, stats.lamp_shadow_draws > 0)
    };
    let drawn = frame(&mut renderer, &list);
    assert_eq!(lamp(&renderer), (0, true), "a new map draws every face");
    // Nothing changed: all six faces kept, and the same picture.
    let kept = frame(&mut renderer, &list);
    assert_eq!(lamp(&renderer), (6, false));
    assert!(
        kept == drawn,
        "a kept face draws what drawing it again would"
    );

    // The block moves out of the way: the faces that see it are drawn
    // again, and its shadow leaves the wall.
    list.items[1].transform.w_axis.x += 6.0;
    let moved = frame(&mut renderer, &list);
    let (still, drew) = lamp(&renderer);
    assert!(drew && still < 6, "{still} kept");
    assert!(
        red_at(&moved, pixel) > red_at(&drawn, pixel) + 40,
        "the moved block's shadow went with it"
    );
    let mut fresh = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    fresh.set_graphics(&settings);
    assert!(
        frame(&mut fresh, &list) == moved,
        "as a renderer drawing it afresh"
    );

    // The light moves: every face is drawn again.
    list.lights[0].position.x += 0.25;
    frame(&mut renderer, &list);
    assert_eq!(lamp(&renderer), (0, true));

    // A plant swaying in the wind moves every frame: it's drawn every
    // frame over a kept copy of the still casters (the wall), which aren't
    // drawn again.
    list.wind = Vec3::new(8.0, 0.0, 0.0);
    list.items[1].transform.w_axis.x -= 6.0;
    list.items[1].sway = Some(crate::Sway {
        base: -4.0,
        height: 2.0,
        strength: 1.0,
        flutter: 0.0,
    });
    frame(&mut renderer, &list);
    for _ in 0..3 {
        list.time += 0.4;
        let swaying = frame(&mut renderer, &list);
        assert_eq!(lamp(&renderer), (6, true), "only the plant drawn");
        let mut fresh = TextureRenderer::new(&device, &queue, SIZE, SIZE);
        fresh.set_graphics(&settings);
        assert!(frame(&mut fresh, &list) == swaying, "as drawing them all");
    }
    // Without wind it stays still: drawn once more without the copy, then
    // kept again.
    list.wind = Vec3::ZERO;
    frame(&mut renderer, &list);
    let (still, drew) = lamp(&renderer);
    assert!(drew && still < 6, "{still} kept");
    frame(&mut renderer, &list);
    assert_eq!(lamp(&renderer), (6, false));
}

#[test]
fn only_the_nearest_shadow_casting_point_lights_get_shadow_faces() {
    let mut list = list_of(vec![]);
    let point = |z: f32, shadows: bool| Light {
        point_shadows: shadows.then_some(crate::PointShadows { near: [0.0; 6] }),
        highlights: Default::default(),
        radius: 0.0,
        ..point_light(Vec3::new(0.0, 0.0, z), 5.0)
    };
    // Farthest first, so the order they're listed in doesn't decide.
    list.lights = vec![point(-15.0, true), point(-10.0, true), point(-5.0, false)];
    let planned = plan_lights(&list, 1.0, (64, 64), ShadowQuality::Medium);
    let places: Vec<(f32, f32)> = planned
        .lights
        .iter()
        .map(|light| (light.position_range[2], light.shadow[0]))
        .collect();
    // Medium gives one point light its faces: the nearest that casts.
    assert_eq!(places, [(-5.0, -1.0), (-10.0, 0.0), (-15.0, -1.0)]);
    assert_eq!(planned.point_shadows.len(), 1);
    assert!(planned.lights[1].shadow[1] > 0.0, "texel width per unit");

    let high = plan_lights(&list, 1.0, (64, 64), ShadowQuality::High);
    assert_eq!(high.point_shadows.len(), 2);
    // Each face looks its own way: a point straight out along an axis is
    // in the middle of that face's view, in front of the light.
    let faces = high.point_shadows[0].faces;
    let light = Vec3::new(0.0, 0.0, -10.0);
    let axes = [
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Vec3::NEG_Z,
    ];
    for (face, axis) in faces.iter().zip(axes) {
        let clip = *face * (light + axis * 2.0).extend(1.0);
        let ndc = clip.truncate() / clip.w;
        assert!(ndc.x.abs() < 1e-4 && ndc.y.abs() < 1e-4, "{axis}: {ndc}");
        assert!(ndc.z > 0.0 && ndc.z < 1.0, "{axis}: {ndc}");
    }

    let low = plan_lights(&list, 1.0, (64, 64), ShadowQuality::Low);
    assert!(low.point_shadows.is_empty());
    assert!(low.lights.iter().all(|light| light.shadow[0] == -1.0));
}

#[test]
fn low_shadows_allocate_no_point_shadow_map() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let (list, _) = wall_behind_a_block(Vec3::NEG_Z);
    let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
    let point_map = |renderer: &TextureRenderer| {
        let map = renderer.scene.point_shadow_map.as_ref()?;
        Some((map.size, map.layers.len()))
    };
    renderer.render(&list).unwrap();
    let high = crate::PointShadowMapSize {
        size: 512,
        lights: 2,
    };
    assert_eq!(point_map(&renderer), Some((high, 12)), "six faces each");

    for quality in ShadowQuality::ALL.iter().cycle().take(20) {
        renderer.set_graphics(&with_shadows(*quality));
        renderer.render(&list).unwrap();
        let expected = quality.point_map();
        assert_eq!(point_map(&renderer).map(|(size, _)| size), expected);
        assert_eq!(
            renderer.scene.point_shadow_maps_alive(),
            usize::from(expected.is_some())
        );
    }
}

/// A 1-unit block resting on a wide floor, in sun from the right (+X) and
/// above at 45°, seen from the left (the shaded side) and above.
fn block_resting_on_a_floor() -> DrawList {
    let floor = block(Vec3::new(0.0, -0.5, 0.0), Vec3::new(40.0, 1.0, 40.0));
    let small = block(Vec3::new(0.0, 0.5, 0.0), Vec3::ONE);
    let mut list = list_of(vec![floor, small]);
    list.sun.direction = Vec3::new(1.0, 1.0, 0.0);
    list.camera = Camera {
        position: Vec3::new(-3.0, 2.5, 1.5),
        look_at: Vec3::new(-0.6, 0.2, 0.0),
        fov_y_degrees: 70.0,
    };
    list
}

/// High, with the shadow maps at `shadows` and contact shadows `on` or off.
fn with_contact(shadows: ShadowQuality, on: bool) -> GraphicsSettings {
    GraphicsSettings {
        contact_shadows: Some(on),
        ..with_shadows(shadows)
    }
}

/// The pixels (column, row) that differ by more than 2 levels in any color
/// between two frames.
fn changed(a: &[u8], b: &[u8]) -> Vec<(usize, usize)> {
    let width = SIZE as usize;
    (0..a.len() / 4)
        .filter(|&i| (0..3).any(|c| a[i * 4 + c].abs_diff(b[i * 4 + c]) > 2))
        .map(|i| (i % width, i / width))
        .collect()
}

#[test]
fn contact_shadows_darken_the_gap_by_a_resting_part_and_off_removes_only_that() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = block_resting_on_a_floor();
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    // The floor a tenth of a unit from the block's shaded side, and far
    // from it. Without TAA contact shadows reach only
    // `STILL_CONTACT_REACH` (0.3 units) toward the sun, and toward this
    // sun the block's side is 0.14 units from here.
    let gap = screen_of(&list, Vec3::new(-0.6, 0.0, 0.0));
    let open = screen_of(&list, Vec3::new(-1.5, 0.0, -2.0));
    // Around the block and its gap: a contact shadow reaches 1 unit toward
    // the sun, so nothing changes past this box.
    let corners = (0..8).map(|corner| {
        let pick = |bit: i32, low: f32, high: f32| if corner & bit == 0 { low } else { high };
        Vec3::new(pick(1, -1.6, 0.6), pick(2, 0.0, 1.1), pick(4, -0.6, 0.6))
    });
    let screen: Vec<(usize, usize)> = corners.map(|corner| screen_of(&list, corner)).collect();
    let near_block = |(x, y): (usize, usize)| {
        let (left, right) = (
            screen.iter().map(|p| p.0).min(),
            screen.iter().map(|p| p.0).max(),
        );
        let (top, bottom) = (
            screen.iter().map(|p| p.1).min(),
            screen.iter().map(|p| p.1).max(),
        );
        (left.unwrap().saturating_sub(2)..=right.unwrap() + 2).contains(&x)
            && (top.unwrap().saturating_sub(2)..=bottom.unwrap() + 2).contains(&y)
    };

    // Each picture once screen-space GI's bounce has settled on it
    // (`GI_SETTLES`). No shadow maps, so only contact shadows can darken
    // the gap.
    renderer.set_graphics(&with_contact(ShadowQuality::Off, true));
    let on = settled_pixels(&mut renderer, &list);
    assert!(
        renderer.scene.frame_targets.occlusion.is_some(),
        "the prepass is drawn"
    );
    renderer.set_graphics(&with_contact(ShadowQuality::Off, false));
    let off = settled_pixels(&mut renderer, &list);
    assert!(
        red_at(&on, gap) + 30 < red_at(&off, gap),
        "the gap darkens: {} vs {}",
        red_at(&on, gap),
        red_at(&off, gap)
    );
    assert!(red_at(&on, open).abs_diff(red_at(&off, open)) <= 1);
    let differ = changed(&on, &off);
    assert!(!differ.is_empty());
    assert!(
        differ.iter().all(|&pixel| near_block(pixel)),
        "only around the block: {differ:?}"
    );

    // With the sun's shadow maps too, turning them off still changes
    // nothing away from the block.
    renderer.set_graphics(&with_contact(ShadowQuality::High, true));
    let on = settled_pixels(&mut renderer, &list);
    renderer.set_graphics(&with_contact(ShadowQuality::High, false));
    let off = settled_pixels(&mut renderer, &list);
    assert!(
        changed(&on, &off).iter().all(|&pixel| near_block(pixel)),
        "only around the block"
    );

    // The world's ShadowsEnabled turns them off too.
    let mut unshadowed = list.clone();
    unshadowed.shadows.enabled = false;
    renderer.set_graphics(&with_contact(ShadowQuality::Off, true));
    let world_off = settled_pixels(&mut renderer, &unshadowed);
    renderer.set_graphics(&with_contact(ShadowQuality::Off, false));
    assert!(changed(&world_off, &settled_pixels(&mut renderer, &unshadowed)).is_empty());
}

#[test]
fn contact_shadows_alone_draw_the_prepass_but_not_ambient_occlusion() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = block_resting_on_a_floor();
    let mut renderer = TextureRenderer::new(&device, &queue, 32, 32);
    let settings = |occlusion, contact| GraphicsSettings {
        ambient_occlusion: Some(occlusion),
        contact_shadows: Some(contact),
        screen_space_reflections: Some(false),
        ..with_shadows(ShadowQuality::Off)
    };
    use crate::AmbientOcclusion::{High, Off};
    renderer.set_graphics(&settings(Off, false));
    renderer.render(&list).unwrap();
    let plain = renderer.stats().draw_calls;
    assert_eq!(renderer.scene.occlusion_targets_alive(), 0);

    renderer.set_graphics(&settings(Off, true));
    renderer.render(&list).unwrap();
    assert_eq!(renderer.scene.occlusion_targets_alive(), 1);
    assert_eq!(
        renderer.stats().draw_calls,
        plain + 1,
        "the prepass draws the solid batch again"
    );

    // Ambient occlusion on as well adds no more draws (its passes are
    // full-screen), and off again frees the targets.
    renderer.set_graphics(&settings(High, true));
    renderer.render(&list).unwrap();
    assert_eq!(renderer.scene.occlusion_targets_alive(), 1);
    renderer.set_graphics(&settings(Off, false));
    renderer.render(&list).unwrap();
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    assert_eq!(renderer.scene.occlusion_targets_alive(), 0);
    assert_eq!(renderer.stats().draw_calls, plain);
}

/// `with_contact(High, true)` with `anti_aliasing` and motion blur, so
/// (for a list with `lens.motion_blur`) the motion target's history
/// counts frames even without TAA.
fn soft_edges_with(anti_aliasing: crate::AntiAliasing) -> GraphicsSettings {
    GraphicsSettings {
        anti_aliasing: Some(anti_aliasing),
        motion_blur: Some(crate::graphics::MotionBlurQuality::High),
        ..with_contact(ShadowQuality::High, true)
    }
}

#[test]
fn without_taa_soft_and_contact_shadow_edges_draw_the_same_pixels_every_frame() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // The block's soft sun shadow and its contact shadow both turn their
    // samples by a per-pixel noise. Nothing averages it without TAA, so
    // it must stay put, or their edges flicker.
    let mut list = block_resting_on_a_floor();
    list.lens.motion_blur = Some(0.5);
    for anti_aliasing in [
        crate::AntiAliasing::Off,
        crate::AntiAliasing::Fxaa,
        crate::AntiAliasing::Msaa4,
    ] {
        let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
        renderer.set_graphics(&soft_edges_with(anti_aliasing));
        // Once screen-space GI's bounce has built up (`GI_SETTLES`).
        let first = settled_pixels(&mut renderer, &list);
        // Frames are counted, so a noise that moved would move here.
        assert!(
            renderer.scene.history.frame_index() > 0,
            "{anti_aliasing:?}"
        );
        assert_eq!(
            renderer.scene.shading_noise_step(),
            0.0,
            "{anti_aliasing:?}"
        );
        let second = frame(&mut renderer, &list);
        assert!(
            first == second,
            "{anti_aliasing:?}: {} pixels changed between still frames",
            changed(&first, &second).len()
        );
    }
}

#[test]
fn with_taa_the_shadow_noise_moves_every_frame() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = block_resting_on_a_floor();
    list.lens.motion_blur = Some(0.5);
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&soft_edges_with(crate::AntiAliasing::Taa));
    let steps: Vec<f32> = (0..4)
        .map(|_| {
            frame(&mut renderer, &list);
            renderer.scene.shading_noise_step()
        })
        .collect();
    for pair in steps.windows(2) {
        assert_ne!(pair[0], pair[1], "the noise moves each frame: {steps:?}");
    }
}

/// How many pixels of `pixels` within `columns` and `rows` stand out
/// from the four around them by more than `levels` of red: lone bright or
/// dark dots, the stipple a fixed per-pixel noise leaves.
fn lone_dots(
    pixels: &[u8],
    columns: std::ops::Range<usize>,
    rows: std::ops::Range<usize>,
    levels: u8,
) -> usize {
    let red = |x: usize, y: usize| i32::from(red_at(pixels, (x, y)));
    let levels = i32::from(levels);
    let mut dots = 0;
    for y in rows.start.max(1)..rows.end.min(SIZE as usize - 1) {
        for x in columns.start.max(1)..columns.end.min(SIZE as usize - 1) {
            let here = red(x, y);
            let around = [red(x - 1, y), red(x + 1, y), red(x, y - 1), red(x, y + 1)];
            if around.iter().all(|&a| here - a > levels)
                || around.iter().all(|&a| a - here > levels)
            {
                dots += 1;
            }
        }
    }
    dots
}

/// A floor, a block resting on it and a slab held 3 units over it, seen
/// from above. The slab's sun shadow, drawn in the frame's upper left,
/// has soft edges, and the block's contact shadow a short one.
fn soft_shadows_on_a_floor() -> DrawList {
    let mut list = block_resting_on_a_floor();
    list.items
        .push(block(Vec3::new(-2.0, 3.0, -1.0), Vec3::new(2.0, 0.2, 2.0)));
    list.sun.direction = Vec3::new(0.3, 1.0, 0.2);
    list.camera = Camera {
        position: Vec3::new(-2.5, 6.0, 2.0),
        look_at: Vec3::new(-2.0, 0.0, -0.5),
        fov_y_degrees: 60.0,
    };
    list
}

#[test]
fn without_taa_soft_shadow_edges_are_smooth_not_dotted() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // MSAA, as a VR headset draws. The shadow filters used to turn their
    // samples by a per-pixel noise that only TAA averages away, which left
    // the edge as single bright and dark pixels (Paul's Quest run,
    // 2026-12-23: the hand's shadow looked pixelated and the skin dotted).
    // 14 such dots here then; now none.
    let list = soft_shadows_on_a_floor();
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(crate::AntiAliasing::Msaa4),
        ..with_contact(ShadowQuality::High, true)
    });
    let pixels = frame(&mut renderer, &list);
    let size = SIZE as usize;
    let dots = lone_dots(&pixels, 0..size * 3 / 4, 0..size / 2, 4);
    assert!(dots <= 2, "{dots} lone dots in the slab's soft shadow");
}

/// A lamp 4 up over a wide floor, in a room 6 across (x and z from -3 to
/// 3) with one doorway 2 wide and 3 tall in its +X wall, drawn as data
/// alone (no walls), seen from high above; or in no room.
fn lamp_in_a_room(renderer: &mut TextureRenderer, room: bool) -> (Vec<u8>, DrawList) {
    let floor = block(Vec3::new(0.0, -0.5, 0.0), Vec3::new(40.0, 1.0, 40.0));
    let mut list = list_of(vec![floor]);
    list.sun.intensity = 0.0;
    list.lights.push(Light {
        brightness: 8.0,
        // A bulb 0.3 across: the doorway's wedge has a soft edge.
        radius: 0.15,
        room: room.then_some(0),
        ..shadowing_point_light(Vec3::new(0.0, 4.0, 0.0), 30.0)
    });
    list.lamp_rooms.push(crate::LampRoom {
        outline: vec![[-3.0, -3.0], [3.0, -3.0], [3.0, 3.0], [-3.0, 3.0]],
        floor: 0.0,
        ceiling: 6.0,
        openings: vec![crate::LampOpening {
            corner: Vec3::new(3.0, 0.0, -1.0),
            along: Vec3::new(0.0, 0.0, 2.0),
            up: Vec3::new(0.0, 3.0, 0.0),
            open: 1.0,
        }],
        keeps_out_of: Vec::new(),
    });
    list.camera = Camera {
        position: Vec3::new(0.0, 26.0, 0.01),
        look_at: Vec3::ZERO,
        fov_y_degrees: 60.0,
    };
    (frame(renderer, &list), list)
}

#[test]
fn a_lamp_in_a_room_lights_past_its_walls_only_through_its_doorway() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    // Low has no lamp shadow maps: the room alone keeps the light in.
    renderer.set_graphics(&with_shadows(ShadowQuality::Low));
    let (free, list) = lamp_in_a_room(&mut renderer, false);
    let (kept, _) = lamp_in_a_room(&mut renderer, true);
    let at = |pixels: &[u8], x: f32, z: f32| red_at(pixels, screen_of(&list, Vec3::new(x, 0.0, z)));
    let places = [
        ("inside", 1.0, 1.5),
        ("through the doorway", 6.0, 0.0),
        ("past the doorway's side", 6.0, 4.0),
        ("behind the far wall", -6.0, 0.0),
        ("past the side wall", 0.0, 6.0),
    ];
    let seen: Vec<(&str, u8, u8)> = (places.iter())
        .map(|&(name, x, z)| (name, at(&free, x, z), at(&kept, x, z)))
        .collect();
    eprintln!("{seen:?}");
    for &(name, free, kept) in &seen {
        assert!(free > 20, "{name} is lit by the lamp in no room: {seen:?}");
        let lit = name == "inside" || name == "through the doorway";
        if lit {
            assert!(
                u16::from(kept) + 2 >= u16::from(free),
                "{name} is lit as before: {seen:?}"
            );
        } else {
            assert!(
                u32::from(kept) * 4 < u32::from(free),
                "{name} is dark: {seen:?}"
            );
        }
    }
    // The wedge's edge is soft: across it, 10 units out, the floor goes
    // from lit to dark over more than a pixel or two (a bulb this size,
    // three times as far past the doorway as the lamp is before it, gives
    // an edge about a unit wide; a pixel here is a third of a unit).
    let (column, _) = screen_of(&list, Vec3::new(10.0, 0.0, 0.0));
    let along: Vec<u8> = (0..SIZE as usize)
        .map(|y| red_at(&kept, (column, y)))
        .collect();
    let most = *along.iter().max().unwrap();
    let between = (along.iter())
        .filter(|&&red| red > most / 10 && red < most - most / 10)
        .count();
    assert!(between >= 4, "a soft edge both sides, not a cut: {along:?}");
}

/// What stands in a room's opening, on its plane, takes the room's lamps
/// (2026-12-31, the bedroom's glass garden doors lost the bedside lamp's
/// highlight: their glass stands on the wall's middle line, the room's
/// outline, so it was neither in the room nor past the opening). Here the
/// floor's top is the plane of a 4-unit square opening in the floor of a
/// room that starts half a unit above it.
#[test]
fn a_surface_on_a_rooms_opening_is_lit_by_its_lamp() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&with_shadows(ShadowQuality::Low));
    let (free, mut list) = lamp_in_a_room(&mut renderer, false);
    list.lights[0].room = Some(0);
    list.lamp_rooms[0].floor = 0.5;
    list.lamp_rooms[0].openings = vec![crate::LampOpening {
        corner: Vec3::new(-2.0, 0.0, -2.0),
        along: Vec3::new(4.0, 0.0, 0.0),
        up: Vec3::new(0.0, 0.0, 4.0),
        open: 1.0,
    }];
    let kept = frame(&mut renderer, &list);
    let at = |pixels: &[u8], x: f32, z: f32| red_at(pixels, screen_of(&list, Vec3::new(x, 0.0, z)));
    let on = (at(&free, 0.5, 0.5), at(&kept, 0.5, 0.5));
    let beside = (at(&free, 2.6, 0.5), at(&kept, 2.6, 0.5));
    eprintln!("on the opening {on:?}, beside it {beside:?} (no room, room)");
    assert!(
        u16::from(on.1) + 2 >= u16::from(on.0),
        "lit on the opening: {on:?}"
    );
    assert!(
        u32::from(beside.1) * 4 < u32::from(beside.0),
        "dark beside it: {beside:?}"
    );
}

#[test]
fn a_lamp_in_plain_sight_takes_a_layer_from_nearer_ones_in_other_rooms_and_keeps_it() {
    // Seen from the middle of a room, a lamp 6 units ahead; two nearer
    // lamps behind the camera, in a room it isn't in (upstairs).
    let mut list = list_of(Vec::new());
    list.camera = Camera {
        position: Vec3::new(0.0, 2.0, 0.0),
        look_at: Vec3::new(0.0, 2.0, -6.0),
        fov_y_degrees: 60.0,
    };
    list.lamp_rooms.push(crate::LampRoom {
        outline: vec![[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]],
        floor: 10.0,
        ceiling: 19.0,
        openings: Vec::new(),
        keeps_out_of: Vec::new(),
    });
    let lamp = |at: Vec3, room: Option<u32>, id: u64| Light {
        room,
        id,
        ..shadowing_point_light(at, 14.0)
    };
    list.lights = vec![
        lamp(Vec3::new(0.0, 3.0, -6.0), None, 1),
        lamp(Vec3::new(1.0, 12.0, 1.0), Some(0), 2),
        lamp(Vec3::new(-1.0, 12.0, 1.0), Some(0), 3),
    ];
    let mut slots = crate::renderer::lamp_choice::LampSlots::default();
    // Medium: one point light's layers.
    let shadowed = |planned: &crate::renderer::lighting::PlannedLights| {
        (planned.lights.iter())
            .map(|raw| raw.shadow[0] >= 0.0)
            .collect::<Vec<bool>>()
    };
    let planned = plan_lights_kept(
        &list,
        1.0,
        (256, 256),
        ShadowQuality::Medium,
        &mut slots,
        None,
    );
    // The lights are listed nearest first: the two upstairs, then it.
    let in_sight = (planned.lights.iter())
        .position(|raw| raw.position_range[2] < -5.0)
        .unwrap();
    let held = shadowed(&planned);
    assert!(
        held[in_sight],
        "the lamp in sight holds the layer: {held:?}"
    );
    assert_eq!(held.iter().filter(|&&h| h).count(), 1);

    // The camera turns to face the stairs up: the upstairs lamps now light
    // more of the view, but the lamp in sight keeps its layer for a while.
    list.camera.look_at = Vec3::new(0.0, 6.0, 4.0);
    for frame in 1..=10 {
        let planned = plan_lights_kept(
            &list,
            1.0,
            (256, 256),
            ShadowQuality::Medium,
            &mut slots,
            Some(1.0 / 60.0),
        );
        let held = shadowed(&planned);
        let at = (planned.lights.iter())
            .position(|raw| raw.position_range[2] < -5.0)
            .unwrap();
        assert!(
            held[at],
            "frame {frame}: kept, not swapped at once: {held:?}"
        );
    }
}

/// A lamp outdoors by a room keeps out of it but for its doorway
/// (2026-12-31, the furnished house's porch and garden lamps lit its rooms
/// through their walls once they had no shadow map).
#[test]
fn a_lamp_outdoors_lights_a_room_only_through_its_doorway() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&with_shadows(ShadowQuality::Low));
    let (_, mut list) = lamp_in_a_room(&mut renderer, false);
    // Out past the doorway (x 3, z -1 to 1), 4 units up.
    list.lights[0].position = Vec3::new(7.0, 4.0, 0.0);
    let free = frame(&mut renderer, &list);
    list.lights[0].room = Some(1);
    list.lamp_rooms.push(crate::LampRoom {
        keeps_out_of: vec![0],
        ..Default::default()
    });
    let kept = frame(&mut renderer, &list);
    let at = |pixels: &[u8], x: f32, z: f32| red_at(pixels, screen_of(&list, Vec3::new(x, 0.0, z)));
    let places = [
        ("outside", 7.0, 4.0),
        ("in through the doorway", 1.5, 0.0),
        ("inside, out of the doorway's wedge", 1.0, 2.5),
    ];
    let seen: Vec<(&str, u8, u8)> = (places.iter())
        .map(|&(name, x, z)| (name, at(&free, x, z), at(&kept, x, z)))
        .collect();
    eprintln!("{seen:?}");
    for &(name, free, kept) in &seen {
        assert!(
            free > 20,
            "{name} is lit by the lamp kept out of no room: {seen:?}"
        );
        if name.starts_with("inside") {
            assert!(
                u32::from(kept) * 4 < u32::from(free),
                "{name} is dark: {seen:?}"
            );
        } else {
            assert!(
                u16::from(kept) + 2 >= u16::from(free),
                "{name} is lit as before: {seen:?}"
            );
        }
    }
}
