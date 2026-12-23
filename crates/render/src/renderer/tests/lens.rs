//! Lens effects: depth of field, a vignette, film grain, chromatic
//! aberration, sharpening and lens flare each change the frame as they say, and cost
//! nothing (no targets, no change to the frame) while absent or turned off
//! in the graphics settings.

use super::*;
use crate::graphics::{AmbientOcclusion, AntiAliasing, DepthOfFieldQuality, Quality};
use crate::{DepthOfField, FilmGrain, GraphicsSettings, LensEffects, Shading, Vignette};

/// The frame size, square: a fifth of 1080, so a grain size of 5 is 1 pixel.
const SIZE: u32 = 216;

/// High, with nothing else that keeps the prepass alive.
fn settings() -> GraphicsSettings {
    GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ambient_occlusion: Some(AmbientOcclusion::Off),
        contact_shadows: Some(false),
        screen_space_reflections: Some(false),
        volumetric_fog: Some(false),
        ..msaa_preset(Quality::High)
    }
}

fn renderer(device: &wgpu::Device, queue: &wgpu::Queue) -> TextureRenderer {
    TextureRenderer::with_graphics(device, queue, (SIZE, SIZE), settings())
}

/// The same settings with every lens effect's own setting off.
fn lens_off() -> GraphicsSettings {
    GraphicsSettings {
        depth_of_field: Some(DepthOfFieldQuality::Off),
        vignette: Some(false),
        film_grain: Some(false),
        chromatic_aberration: Some(false),
        sharpen: Some(false),
        sun_rays: Some(false),
        lens_flare: Some(false),
        ..settings()
    }
}

fn draw(renderer: &mut TextureRenderer, list: &DrawList) -> Vec<u8> {
    renderer.render(list).unwrap();
    renderer.read_pixels()
}

fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 3] {
    pixels[((y * SIZE + x) * 4) as usize..][..3]
        .try_into()
        .unwrap()
}

/// An unlit box of `color` (sRGB), `size` units, at `center`.
fn card(color: [f32; 3], center: Vec3, size: Vec3) -> DrawItem {
    DrawItem {
        transform: Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, center),
        material: Material {
            base_color: color,
            shading: Shading::Unlit,
            ..Material::default()
        },
        ..big_block()
    }
}

/// An unlit card of `color` filling the view.
fn filled(color: [f32; 3]) -> DrawList {
    list_of(vec![card(
        color,
        Vec3::new(0.0, 0.0, -5.0),
        Vec3::new(20.0, 20.0, 0.1),
    )])
}

fn with_lens(mut list: DrawList, lens: LensEffects) -> DrawList {
    list.lens = lens;
    list
}

#[test]
fn a_vignette_darkens_or_tints_toward_the_corners() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    let white = filled([1.0; 3]);
    let plain = draw(&mut renderer, &white);
    let middle = SIZE / 2;
    assert_eq!(pixel(&plain, middle, middle), [255; 3]);
    assert_eq!(pixel(&plain, 0, 0), [255; 3]);

    let vignette = |color| LensEffects {
        vignette: Some(Vignette {
            intensity: 1.0,
            size: 0.5,
            color,
        }),
        ..LensEffects::default()
    };
    let dark = draw(&mut renderer, &with_lens(white.clone(), vignette([0.0; 3])));
    assert_eq!(
        pixel(&dark, middle, middle),
        [255; 3],
        "the middle is untouched"
    );
    assert!(pixel(&dark, 0, 0)[0] < 10, "{:?}", pixel(&dark, 0, 0));
    // The middle of an edge is on the way: darker than the middle, lighter
    // than the corner.
    let edge = pixel(&dark, 0, middle)[0];
    assert!((60..230).contains(&edge), "{edge}");

    let red = draw(
        &mut renderer,
        &with_lens(white.clone(), vignette([1.0, 0.0, 0.0])),
    );
    let corner = pixel(&red, SIZE - 1, SIZE - 1);
    assert!(
        corner[0] > 245 && corner[1] < 10 && corner[2] < 10,
        "{corner:?}"
    );

    // Turned off in the settings, it changes nothing.
    renderer.set_graphics(&lens_off());
    assert_eq!(
        draw(&mut renderer, &with_lens(white, vignette([0.0; 3]))),
        plain
    );
}

#[test]
fn film_grain_adds_moving_noise_and_keeps_the_average() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    let grey = filled([0.5; 3]);
    let plain = draw(&mut renderer, &grey);
    let reds = |pixels: &[u8]| -> Vec<f32> {
        pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| f32::from(p[0]))
            .collect()
    };
    let spread = |values: &[f32]| {
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / values.len() as f32;
        (mean, variance.sqrt())
    };
    // 0.5 is 127.5 in 8 bits: GPUs round it to 127 or 128.
    let (mean, deviation) = spread(&reds(&plain));
    assert!(
        (mean - 127.5).abs() <= 0.5 && deviation < 0.5,
        "{mean} {deviation}"
    );

    let grain = |size| LensEffects {
        film_grain: Some(FilmGrain {
            intensity: 0.5,
            size,
        }),
        ..LensEffects::default()
    };
    let grainy = with_lens(grey.clone(), grain(5.0));
    let first = draw(&mut renderer, &grainy);
    let (mean, deviation) = spread(&reds(&first));
    assert!((mean - 127.5).abs() < 3.0, "the average stays: {mean}");
    assert!(deviation > 6.0, "noisy: {deviation}");
    let second = draw(&mut renderer, &grainy);
    let moved = first
        .as_chunks::<4>()
        .0
        .iter()
        .zip(second.as_chunks::<4>().0)
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        moved > (SIZE * SIZE / 2) as usize,
        "the grain moves each frame: {moved}"
    );

    // Bigger grains: 25 at 1080 is 5 pixels here, so the pixels of one
    // 5 × 5 cell match.
    let coarse = draw(&mut renderer, &with_lens(grey.clone(), grain(25.0)));
    assert_eq!(pixel(&coarse, 0, 0), pixel(&coarse, 4, 4));
    assert_eq!(pixel(&coarse, 5, 5), pixel(&coarse, 9, 9));

    renderer.set_graphics(&lens_off());
    assert_eq!(draw(&mut renderer, &grainy), plain);
}

#[test]
fn chromatic_aberration_parts_red_and_blue_toward_the_edges() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    // A white card whose right edge is 80% of the way across, on black.
    let half_width = 5.0 * 35f32.to_radians().tan();
    let edge = 0.6 * half_width;
    let list = list_of(vec![card(
        [1.0; 3],
        Vec3::new(edge - 5.0, 0.0, -5.0),
        Vec3::new(10.0, 20.0, 0.1),
    )]);
    let row = SIZE / 2;
    let parted = |pixels: &[u8]| {
        (0..SIZE)
            .map(|x| pixel(pixels, x, row))
            .filter(|p| p[0].abs_diff(p[2]) > 100)
            .count()
    };
    let plain = draw(&mut renderer, &list);
    assert_eq!(parted(&plain), 0);

    let aberrated = with_lens(
        list.clone(),
        LensEffects {
            chromatic_aberration: Some(5.0),
            ..LensEffects::default()
        },
    );
    let shown = draw(&mut renderer, &aberrated);
    // 5 parts them by 5% of the width at the edges: 0.03 here, 6 pixels.
    assert!(parted(&shown) >= 4, "{}", parted(&shown));
    // Just inside the edge, red is read from farther out (black) and blue
    // from farther in (white).
    let inside = pixel(&shown, (SIZE as f32 * 0.8) as u32 - 3, row);
    assert!(inside[0] < 60 && inside[2] > 200, "{inside:?}");
    // The middle doesn't move.
    assert_eq!(pixel(&shown, SIZE / 2, row), pixel(&plain, SIZE / 2, row));

    renderer.set_graphics(&lens_off());
    assert_eq!(draw(&mut renderer, &aberrated), plain);
}

#[test]
fn sharpening_steepens_edges_and_leaves_flat_areas() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    // A light grey card over the left half, in front of a darker one.
    let list = list_of(vec![
        card(
            [0.6; 3],
            Vec3::new(-5.0, 0.0, -5.0),
            Vec3::new(10.0, 20.0, 0.1),
        ),
        card(
            [0.3; 3],
            Vec3::new(0.0, 0.0, -6.0),
            Vec3::new(20.0, 20.0, 0.1),
        ),
    ]);
    let row = SIZE / 2;
    let plain = draw(&mut renderer, &list);
    let (light, dark) = (pixel(&plain, 20, row)[0], pixel(&plain, SIZE - 20, row)[0]);
    assert!(
        light.abs_diff(153) <= 1 && dark.abs_diff(77) <= 1,
        "{light} {dark}"
    );

    let sharpened = with_lens(
        list.clone(),
        LensEffects {
            sharpen: Some(1.0),
            ..LensEffects::default()
        },
    );
    let shown = draw(&mut renderer, &sharpened);
    let values: Vec<u8> = (0..SIZE).map(|x| pixel(&shown, x, row)[0]).collect();
    let brightest = *values.iter().max().unwrap();
    let darkest = *values.iter().min().unwrap();
    assert!(
        brightest > light + 20,
        "the light side of the edge: {brightest}"
    );
    assert!(darkest + 20 < dark, "the dark side of the edge: {darkest}");
    // Away from the edge, nothing changes.
    assert_eq!(values[20], light);
    assert_eq!(values[(SIZE - 20) as usize], dark);

    renderer.set_graphics(&lens_off());
    assert_eq!(draw(&mut renderer, &sharpened), plain);
}

/// Four white bars `distance` units away, left of the middle (`side` -1) or
/// right of it (1), on black. Each is a tenth of the view's half-width wide
/// whatever the distance (about 11 pixels), with a gap as wide between.
fn bars(distance: f32, side: f32) -> Vec<DrawItem> {
    let width = distance * 35f32.to_radians().tan() / 10.0;
    (0..4)
        .map(|i| {
            let x = side * width * (2 + 2 * i) as f32;
            card(
                [1.0; 3],
                Vec3::new(x, 0.0, -distance),
                Vec3::new(width, distance, 0.1),
            )
        })
        .collect()
}

/// The difference between the brightest and darkest red in `row` between
/// `from` and `to`.
fn contrast(pixels: &[u8], row: u32, (from, to): (u32, u32)) -> u8 {
    let values: Vec<u8> = (from..to).map(|x| pixel(pixels, x, row)[0]).collect();
    values.iter().max().unwrap() - values.iter().min().unwrap()
}

#[test]
fn depth_of_field_blurs_out_of_focus_surfaces_and_leaves_focused_ones_sharp() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    // The bars look the same near and far, so only the blur tells them apart.
    let mut items = bars(10.0, -1.0);
    items.extend(bars(60.0, 1.0));
    let list = list_of(items);
    let row = SIZE / 2;
    let (left, right) = ((0, SIZE / 2), (SIZE / 2, SIZE));
    let plain = draw(&mut renderer, &list);
    assert!(contrast(&plain, row, left) > 250);
    assert!(contrast(&plain, row, right) > 250);

    let blur = |focus_distance, in_focus_radius| LensEffects {
        depth_of_field: Some(DepthOfField {
            focus_distance,
            in_focus_radius,
            near_intensity: 1.0,
            far_intensity: 1.0,
            auto_focus: false,
            blades: 0,
            blade_rotation: 0.0,
            lens: None,
        }),
        ..LensEffects::default()
    };
    // In focus near: the near bars stay sharp, the far ones blur.
    let focused_near = with_lens(list.clone(), blur(10.0, 3.0));
    let shown = draw(&mut renderer, &focused_near);
    assert!(contrast(&shown, row, left) > 250, "near stays sharp");
    let blurred_edges = |pixels: &[u8], (from, to): (u32, u32)| {
        (from..to)
            .filter(|&x| (30..225).contains(&pixel(pixels, x, row)[0]))
            .count()
    };
    assert!(
        blurred_edges(&shown, right) > blurred_edges(&plain, right) + 8,
        "far blurs: {} vs {}",
        blurred_edges(&shown, right),
        blurred_edges(&plain, right)
    );
    // Sharp surfaces don't smear into the blurred sky around them.
    assert!(blurred_edges(&shown, left) <= blurred_edges(&plain, left) + 8);

    // In focus far: the far bars stay as they were, the near ones blur.
    let focused_far = with_lens(list.clone(), blur(60.0, 10.0));
    let shown = draw(&mut renderer, &focused_far);
    assert!(
        blurred_edges(&shown, left) > blurred_edges(&plain, left) + 8,
        "near blurs: {} vs {}",
        blurred_edges(&shown, left),
        blurred_edges(&plain, left)
    );
    let far_middle = |pixels: &[u8]| {
        (right.0..right.1)
            .map(|x| pixel(pixels, x, row)[0])
            .collect::<Vec<_>>()
    };
    let unchanged = far_middle(&shown)
        .iter()
        .zip(far_middle(&plain))
        .filter(|(a, b)| a.abs_diff(*b) <= 2)
        .count();
    assert!(
        unchanged as u32 > (right.1 - right.0) * 9 / 10,
        "far stays sharp: {unchanged}"
    );

    // Off in the settings, nothing is blurred.
    renderer.set_graphics(&lens_off());
    assert_eq!(draw(&mut renderer, &focused_near), plain);
}

#[test]
fn lens_effects_cost_nothing_while_absent_or_turned_off() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    let list = filled([0.5; 3]);
    let plain = draw(&mut renderer, &list);
    let held = |renderer: &TextureRenderer| {
        (
            renderer.scene.depth_of_field_targets_alive(),
            renderer.scene.occlusion_targets_alive(),
            renderer.stats().target_bytes,
        )
    };
    let start = held(&renderer);
    assert_eq!((start.0, start.1), (0, 0), "no targets without effects");

    let everything = with_lens(
        list.clone(),
        LensEffects {
            depth_of_field: Some(DepthOfField {
                focus_distance: 1.0,
                in_focus_radius: 0.5,
                near_intensity: 1.0,
                far_intensity: 1.0,
                auto_focus: false,
                blades: 0,
                blade_rotation: 0.0,
                lens: None,
            }),
            vignette: Some(Vignette {
                intensity: 0.5,
                size: 0.5,
                color: [0.0; 3],
            }),
            film_grain: Some(FilmGrain {
                intensity: 0.3,
                size: 1.0,
            }),
            chromatic_aberration: Some(0.5),
            sharpen: Some(0.5),
            motion_blur: None,
            motion_blur_camera: None,
            sun_rays: Some(crate::SunRays {
                intensity: 0.5,
                spread: 0.5,
            }),
            lens_flare: Some(crate::LensFlare {
                intensity: 0.5,
                dirt: 0.5,
            }),
        },
    );
    assert_ne!(draw(&mut renderer, &everything), plain);
    let used = held(&renderer);
    assert_eq!(
        (used.0, used.1),
        (1, 1),
        "depth of field's target and the prepass"
    );
    assert!(used.2 > start.2);

    // Taken away, everything they held is freed and the frame is as before.
    assert_eq!(draw(&mut renderer, &list), plain);
    assert_eq!(held(&renderer), start);

    // Depth of field that blurs nothing makes no target.
    let still = with_lens(
        list.clone(),
        LensEffects {
            depth_of_field: Some(DepthOfField {
                focus_distance: 1.0,
                in_focus_radius: 0.5,
                near_intensity: 0.0,
                far_intensity: 0.0,
                auto_focus: false,
                blades: 0,
                blade_rotation: 0.0,
                lens: None,
            }),
            ..LensEffects::default()
        },
    );
    assert_eq!(draw(&mut renderer, &still), plain);
    assert_eq!(held(&renderer), start);

    // With every lens setting off, the world's effects cost nothing.
    renderer.set_graphics(&lens_off());
    assert_eq!(draw(&mut renderer, &everything), plain);
    assert_eq!(held(&renderer), start);
    // Low depth of field still blurs, with fewer samples.
    renderer.set_graphics(&GraphicsSettings {
        depth_of_field: Some(DepthOfFieldQuality::Low),
        ..lens_off()
    });
    draw(&mut renderer, &everything);
    assert_eq!(held(&renderer).0, 1);
}

/// How strongly a lit spot's outline has `k`-fold symmetry: the size of
/// its lit pixels' `k`th angular harmonic around their middle, weighted by
/// distance to the `k`th power, from 0 (round) up (a filled square's 4th
/// is about 0.44, a hexagon's 6th about 0.21). Under a sparse gather a
/// small light's spot is speckled, which this reads through. `size` is the
/// frame's width and height.
fn spot_symmetry(pixels: &[u8], size: u32, k: i32) -> f32 {
    let lit: Vec<(f32, f32)> = (0..size)
        .flat_map(|y| (0..size).map(move |x| (x, y)))
        .filter(|&(x, y)| pixels[((y * size + x) * 4) as usize] > 40)
        .map(|(x, y)| (x as f32, y as f32))
        .collect();
    assert!(lit.len() > 100, "a wide spot shows: {} pixels", lit.len());
    let count = lit.len() as f32;
    let middle = (
        lit.iter().map(|p| p.0).sum::<f32>() / count,
        lit.iter().map(|p| p.1).sum::<f32>() / count,
    );
    let (mut re, mut im, mut whole) = (0.0f32, 0.0f32, 0.0f32);
    for (x, y) in &lit {
        let (dx, dy) = (x - middle.0, y - middle.1);
        let reach = (dx * dx + dy * dy).sqrt().powi(k);
        let angle = dy.atan2(dx) * k as f32;
        re += reach * angle.cos();
        im += reach * angle.sin();
        whole += reach;
    }
    (re * re + im * im).sqrt() / whole
}

#[test]
fn a_blurred_point_of_light_takes_the_apertures_shape() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // Big enough for a blur 15 pixels wide (`MAX_BLUR` of the height).
    const BIG: u32 = 1080;
    let mut renderer = TextureRenderer::new(&device, &queue, BIG, BIG);
    renderer.set_graphics(&settings());
    let mut lamp = card(
        [1.0; 3],
        Vec3::new(0.0, 0.0, -40.0),
        Vec3::new(0.2, 0.2, 0.1),
    );
    lamp.material.emissive = [60.0; 3];
    let list = list_of(vec![lamp]);
    let shaped = |blades, blade_rotation| {
        with_lens(
            list.clone(),
            LensEffects {
                depth_of_field: Some(DepthOfField {
                    focus_distance: 3.0,
                    in_focus_radius: 0.5,
                    near_intensity: 1.0,
                    far_intensity: 1.0,
                    auto_focus: false,
                    blades,
                    blade_rotation,
                    lens: None,
                }),
                ..LensEffects::default()
            },
        )
    };
    let round = draw(&mut renderer, &shaped(0, 0.0));
    let square = draw(&mut renderer, &shaped(4, 0.0));
    let hexagon = draw(&mut renderer, &shaped(6, 0.0));
    let fourfold = |pixels: &[u8]| spot_symmetry(pixels, BIG, 4);
    let sixfold = |pixels: &[u8]| spot_symmetry(pixels, BIG, 6);
    eprintln!(
        "4-fold: round {} square {} hexagon {}; 6-fold: round {} square {} hexagon {}",
        fourfold(&round),
        fourfold(&square),
        fourfold(&hexagon),
        sixfold(&round),
        sixfold(&square),
        sixfold(&hexagon)
    );
    assert!(
        fourfold(&round) < 0.1 && sixfold(&round) < 0.1,
        "round is round"
    );
    assert!(fourfold(&square) > 0.2, "four blades draw a square");
    assert!(
        sixfold(&hexagon) > sixfold(&round) + 0.06 && fourfold(&hexagon) < 0.1,
        "six blades draw a hexagon"
    );
    // 1 or 2 blades is round.
    assert_eq!(draw(&mut renderer, &shaped(2, 30.0)), round);
}

/// A dark wall with a small glowing card up and to the left: bloom spreads
/// its light, and a lens flare mirrors it through the middle.
fn bright_corner() -> DrawList {
    let mut lamp = card(
        [1.0; 3],
        Vec3::new(-0.8, 0.8, -4.9),
        Vec3::new(0.3, 0.3, 0.1),
    );
    lamp.material.shading = Shading::Standard;
    lamp.material.emissive = [8.0; 3];
    let mut list = list_of(vec![
        card(
            [0.04; 3],
            Vec3::new(0.0, 0.0, -5.0),
            Vec3::new(20.0, 20.0, 0.1),
        ),
        lamp,
    ]);
    list.post.enabled = true;
    list.post.bloom_enabled = true;
    list
}

/// The summed brightness of the square `half` pixels round `(x, y)`.
fn brightness_near(pixels: &[u8], (x, y): (u32, u32), half: u32) -> u32 {
    let mut sum = 0;
    for py in y - half..=y + half {
        for px in x - half..=x + half {
            sum += pixel(pixels, px, py)
                .iter()
                .map(|&c| u32::from(c))
                .sum::<u32>();
        }
    }
    sum
}

#[test]
fn a_lens_flare_mirrors_bright_light_through_the_middle_and_dirt_lights_up_by_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    let flare = |intensity, dirt| {
        with_lens(
            bright_corner(),
            LensEffects {
                lens_flare: Some(crate::LensFlare { intensity, dirt }),
                ..LensEffects::default()
            },
        )
    };
    let plain = draw(&mut renderer, &bright_corner());
    // Where the lamp is, and the point mirrored through the middle.
    let sum = |i: u32| {
        let [r, g, b] = pixel(&plain, i % SIZE, i / SIZE);
        u32::from(r) + u32::from(g) + u32::from(b)
    };
    let brightest = (0..SIZE * SIZE).map(sum).max().unwrap();
    let lit: Vec<u32> = (0..SIZE * SIZE).filter(|&i| sum(i) == brightest).collect();
    let lamp = (
        lit.iter().map(|i| i % SIZE).sum::<u32>() / lit.len() as u32,
        lit.iter().map(|i| i / SIZE).sum::<u32>() / lit.len() as u32,
    );
    assert!(
        lamp.0 < SIZE / 2 && lamp.1 < SIZE / 2,
        "the lamp is up and left: {lamp:?}"
    );
    let mirrored = (SIZE - 1 - lamp.0, SIZE - 1 - lamp.1);

    assert!(
        draw(&mut renderer, &flare(0.0, 0.0)) == plain,
        "a flare of no strength changes nothing"
    );
    let flared = draw(&mut renderer, &flare(1.0, 0.0));
    let dirty = draw(&mut renderer, &flare(0.0, 1.0));
    let (before, after) = (
        brightness_near(&plain, mirrored, 6),
        brightness_near(&flared, mirrored, 6),
    );
    assert!(
        after > before + before / 4,
        "a ghost shows across the middle: {before} -> {after}"
    );
    // Far from the line through the lamp and the middle, the ghosts only
    // pick up the bloom's faint wide glow.
    let corner = (8, SIZE - 9);
    let (corner_before, corner_after) = (
        brightness_near(&plain, corner, 6),
        brightness_near(&flared, corner, 6),
    );
    assert!(
        corner_after.saturating_sub(corner_before) * 8 < after - before,
        "the ghost is where the lamp's mirror is: corner {corner_before} -> {corner_after}"
    );

    // Dirt lights up where the bloom's light reaches, and nowhere else.
    let total = |pixels: &[u8]| pixels.iter().map(|&c| u64::from(c)).sum::<u64>();
    assert!(
        total(&dirty) > total(&plain),
        "smudges round the lamp light up"
    );
    assert_eq!(
        brightness_near(&dirty, corner, 6),
        brightness_near(&plain, corner, 6),
        "dark corners stay clean"
    );

    // Its own setting off, or bloom off, draws none.
    renderer.set_graphics(&GraphicsSettings {
        lens_flare: Some(false),
        ..settings()
    });
    assert!(
        draw(&mut renderer, &flare(1.0, 1.0)) == plain,
        "the setting turns it off"
    );
    renderer.set_graphics(&settings());
    let mut no_bloom = flare(1.0, 1.0);
    no_bloom.post.bloom_enabled = false;
    let mut plain_no_bloom = bright_corner();
    plain_no_bloom.post.bloom_enabled = false;
    assert!(
        draw(&mut renderer, &no_bloom) == draw(&mut renderer, &plain_no_bloom),
        "without bloom there's no flare"
    );
}

/// Depth of field focused at `focus_distance` (3 units either side sharp),
/// blurring near and far fully, focusing by itself if `auto_focus`.
fn focused(focus_distance: f32, auto_focus: bool) -> LensEffects {
    LensEffects {
        depth_of_field: Some(DepthOfField {
            focus_distance,
            in_focus_radius: 3.0,
            near_intensity: 1.0,
            far_intensity: 1.0,
            auto_focus,
            ..DepthOfField::default()
        }),
        ..LensEffects::default()
    }
}

/// How many pixels of `row` between `from` and `to` are partly blurred:
/// neither near black nor near white.
fn soft_pixels(pixels: &[u8], row: u32, (from, to): (u32, u32)) -> usize {
    (from..to)
        .filter(|&x| (30..225).contains(&pixel(pixels, x, row)[0]))
        .count()
}

/// Something blurred nearer than the focus spreads over the sharp field
/// behind it, as a lens draws a close fence post: the field's pixels just
/// past the near card's edge take some of its darkness, the card's own
/// edge lets the field show through, and the field farther off stays as
/// it was.
#[test]
fn a_blurred_near_surface_spreads_softly_over_the_sharp_field_behind_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    // A white field 40 units off, and a black card 2 units off covering
    // the view's left half.
    let list = list_of(vec![
        card(
            [1.0; 3],
            Vec3::new(0.0, 0.0, -40.0),
            Vec3::new(200.0, 200.0, 0.1),
        ),
        card(
            [0.0; 3],
            Vec3::new(-5.0, 0.0, -2.0),
            Vec3::new(10.0, 10.0, 0.1),
        ),
    ]);
    let row = SIZE / 2;
    let plain = draw(&mut renderer, &list);
    let edge = (0..SIZE)
        .find(|&x| pixel(&plain, x, row)[0] > 128)
        .expect("the field shows right of the card");
    let shown = draw(
        &mut renderer,
        &with_lens(list.clone(), focused(40.0, false)),
    );
    let (field_before, field_after) = (pixel(&plain, edge, row)[0], pixel(&shown, edge, row)[0]);
    eprintln!(
        "edge at {edge}: field {field_before} -> {field_after}, card {} -> {}",
        pixel(&plain, edge - 1, row)[0],
        pixel(&shown, edge - 1, row)[0]
    );
    assert!(
        field_after + 20 < field_before,
        "the blurred card spreads over the field: {field_before} -> {field_after}"
    );
    assert!(
        pixel(&shown, edge - 1, row)[0] > pixel(&plain, edge - 1, row)[0] + 20,
        "the field shows through the card's soft edge"
    );
    // Farther from the edge than the widest blur, the field is sharp.
    let far = (edge + 12)..SIZE;
    assert!(
        far.clone()
            .all(|x| pixel(&shown, x, row)[0].abs_diff(pixel(&plain, x, row)[0]) <= 2),
        "the field away from the card is untouched"
    );
}

/// The share of the way auto focus moves a frame doesn't depend on the
/// frame rate: two frames of 1/120 s go as far as one of 1/60 s.
#[test]
fn auto_focus_eases_by_time_not_by_frames() {
    use super::super::lens::{AUTO_FOCUS_SECONDS, auto_focus_share};
    assert_eq!(auto_focus_share(None), 1.0, "a first frame snaps");
    let one = auto_focus_share(Some(1.0 / 60.0));
    let half = auto_focus_share(Some(1.0 / 120.0));
    let two_halves = 1.0 - (1.0 - half) * (1.0 - half);
    assert!((one - two_halves).abs() < 1e-5, "{one} vs {two_halves}");
    let settled = auto_focus_share(Some(AUTO_FOCUS_SECONDS));
    assert!((settled - (1.0 - (-1.0f32).exp())).abs() < 1e-5);
    assert_eq!(auto_focus_share(Some(f32::NAN)), 1.0);
}

/// With auto focus, what's in the middle of the view is sharp whatever
/// FocusDistance says, and the focus follows when that changes.
#[test]
fn auto_focus_focuses_on_what_is_in_the_middle_of_the_view() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    let row = SIZE / 2;
    let (left, right) = ((0, SIZE / 2 - 8), (SIZE / 2 + 8, SIZE));
    // Near bars on the left, far ones on the right, and a small card in
    // the middle at `middle` units.
    let scene = |middle: f32| {
        let mut items = bars(10.0, -1.0);
        items.extend(bars(60.0, 1.0));
        items.push(card(
            [0.5; 3],
            Vec3::new(0.0, 0.0, -middle),
            Vec3::splat(middle * 0.05),
        ));
        list_of(items)
    };
    let plain_near = soft_pixels(&draw(&mut renderer, &scene(10.0)), row, left);
    // FocusDistance says 60, but the middle is 10 units off.
    let mut list = with_lens(scene(10.0), focused(60.0, true));
    list.time = 1.0;
    let near = draw(&mut renderer, &list);
    eprintln!(
        "middle near: near bars {} soft (plain {plain_near}), far bars {}",
        soft_pixels(&near, row, left),
        soft_pixels(&near, row, right)
    );
    assert!(
        soft_pixels(&near, row, left) <= plain_near + 4,
        "the near bars are sharp"
    );
    assert!(soft_pixels(&near, row, right) > 8, "the far bars blur");

    // The middle moves to 60 units: a second on, the focus has followed.
    let mut list = with_lens(scene(60.0), focused(60.0, true));
    list.time = 1.1;
    draw(&mut renderer, &list);
    list.time = 2.1;
    let far = draw(&mut renderer, &list);
    eprintln!(
        "middle far: near bars {} soft, far bars {}",
        soft_pixels(&far, row, left),
        soft_pixels(&far, row, right)
    );
    assert!(soft_pixels(&far, row, left) > 8, "now the near bars blur");
    assert!(
        soft_pixels(&far, row, right) <= 4,
        "and the far ones are sharp"
    );
}

/// Under TAA, depth of field is drawn first and TAA reads its blurred
/// copy: the picture still blurs what's out of focus, and settles.
#[test]
fn depth_of_field_blurs_under_taa() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::with_graphics(
        &device,
        &queue,
        (SIZE, SIZE),
        GraphicsSettings {
            anti_aliasing: Some(AntiAliasing::Taa),
            ..settings()
        },
    );
    let mut items = bars(10.0, -1.0);
    items.extend(bars(60.0, 1.0));
    let list = list_of(items);
    let row = SIZE / 2;
    let right = (SIZE / 2, SIZE);
    let mut plain = Vec::new();
    for _ in 0..8 {
        plain = draw(&mut renderer, &list);
    }
    let blurred = with_lens(list.clone(), focused(10.0, false));
    let mut shown = Vec::new();
    for _ in 0..8 {
        shown = draw(&mut renderer, &blurred);
    }
    let (before, after) = (
        soft_pixels(&plain, row, right),
        soft_pixels(&shown, row, right),
    );
    eprintln!("far bars' soft pixels under TAA: {before} -> {after}");
    assert!(
        after > before + 8,
        "the far bars blur under TAA: {before} -> {after}"
    );
    assert_eq!(renderer.scene.depth_of_field_targets_alive(), 1);
}
