//! Weather on surfaces: wet ones darker and glossier, snow on the tops of
//! things but not their walls, what's pressed into the snow showing as it's
//! shaped, and nothing changed or added while it's clear.

use super::*;
use crate::Weather;

/// The frame size [`pixel_at`] reads.
const SIZE: u32 = 64;

/// A 4-unit green block standing on a wide grey floor, under a high sun
/// beyond it, placed so the floor between the camera and the block
/// mirrors it (at (4, 0, 4)). Seen from above and to the side, so the
/// block's top and its +X wall both show.
fn block_on_floor() -> DrawList {
    block_on_floor_painted(crate::WeatherSurface::Auto)
}

/// [`block_on_floor`] with the block's `weather` (a part's
/// `WeatherSurface`); the floor's stays Auto.
fn block_on_floor_painted(surface: crate::WeatherSurface) -> DrawList {
    let block = |size: Vec3, position: Vec3, color: [f32; 3]| DrawItem {
        transform: Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, position),
        material: Material {
            base_color: color,
            ..Material::default()
        },
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    let mut list = list_of(vec![
        block(
            Vec3::new(200.0, 1.0, 200.0),
            Vec3::new(0.0, -0.5, 0.0),
            [0.5; 3],
        ),
        DrawItem {
            weather: surface,
            ..block(
                Vec3::splat(4.0),
                Vec3::new(0.0, 2.0, 0.0),
                [0.15, 0.45, 0.2],
            )
        },
    ]);
    list.camera = Camera {
        position: Vec3::new(9.0, 9.0, 9.0),
        look_at: Vec3::new(0.0, 1.0, 0.0),
        fov_y_degrees: 70.0,
    };
    list.sun.direction = Vec3::new(-5.0, 9.0, -5.0).normalize();
    list.sun.intensity = 2.0;
    list.ambient.intensity = 0.3;
    list
}

/// Where the block's top and +X wall are drawn.
const TOP: Vec3 = Vec3::new(0.0, 4.0, 0.0);
const WALL: Vec3 = Vec3::new(2.0, 2.0, 0.5);

fn brightness(pixel: [u8; 4]) -> u32 {
    pixel[..3].iter().map(|&c| u32::from(c)).sum()
}

/// The floor's pixels (not the black sky, nor the block, which is much
/// greener than it is red), as brightness.
fn floor_pixels(pixels: &[u8]) -> Vec<u32> {
    pixels
        .chunks(4)
        .filter(|pixel| pixel[0] > 4 && u32::from(pixel[1]) < u32::from(pixel[0]) + 8)
        .map(|pixel| brightness([pixel[0], pixel[1], pixel[2], 255]))
        .collect()
}

/// Screen-space reflections read last frame's picture, so a frame drawn
/// right after a change isn't yet settled: the tests here that compare
/// single frames draw without them (tests/screen_reflections.rs covers
/// them).
fn without_screen_reflections(renderer: &mut TextureRenderer) {
    renderer.set_graphics(&crate::GraphicsSettings {
        screen_space_reflections: Some(false),
        ..msaa_default()
    });
}

fn median(mut values: Vec<u32>) -> u32 {
    values.sort_unstable();
    values[values.len() / 2]
}

#[test]
fn wet_surfaces_are_darker_and_glossier() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    let mut list = block_on_floor();
    let dry_wall = brightness(pixel_at(&mut renderer, &list, WALL));
    let dry_floor = floor_pixels(&renderer.read_pixels());

    list.weather = Weather {
        wetness: 1.0,
        snow: 0.0,
        ..Weather::default()
    };
    let wet_wall = brightness(pixel_at(&mut renderer, &list, WALL));
    let wet_floor = floor_pixels(&renderer.read_pixels());
    assert!(wet_wall < dry_wall, "wall {dry_wall} dry, {wet_wall} wet");
    assert!(
        median(wet_floor.clone()) < median(dry_floor.clone()),
        "most of the floor is darker"
    );
    let peak = |pixels: &[u32]| pixels.iter().copied().max().unwrap();
    assert!(
        peak(&wet_floor) > peak(&dry_floor),
        "the sun's reflection is sharper and brighter: {} dry, {} wet",
        peak(&dry_floor),
        peak(&wet_floor)
    );
}

/// A wide dark floor (roughness 0.5) seen straight down from high above,
/// with the sun straight behind the camera, so each pixel shows the peak
/// of the sun's reflection, the brighter the smoother the floor is there:
/// wet by `wetness`, too little for puddles. The brightness of the pixels
/// in a ring round the middle, which all look out at the same angle, sorted.
fn floor_under_the_sun_ring(renderer: &mut TextureRenderer, wetness: f32) -> Vec<u32> {
    let floor = DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(400.0, 1.0, 400.0),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, -0.5, 0.0),
        ),
        material: Material {
            base_color: [0.03; 3],
            roughness: 0.5,
            ..Material::default()
        },
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    let mut list = list_of(vec![floor]);
    list.sun.direction = Vec3::Y;
    list.sun.intensity = 1.0;
    list.camera = Camera {
        position: Vec3::new(0.0, 200.0, 0.0),
        look_at: Vec3::new(0.0, 0.0, -0.001),
        fov_y_degrees: 14.0,
    };
    list.weather = Weather {
        wetness,
        snow: 0.0,
        ..Weather::default()
    };
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    let middle = SIZE as f32 / 2.0;
    let mut ring: Vec<u32> = (0..SIZE * SIZE)
        .filter(|&i| {
            let (x, y) = (
                (i % SIZE) as f32 + 0.5 - middle,
                (i / SIZE) as f32 + 0.5 - middle,
            );
            (19.0..26.0).contains(&x.hypot(y))
        })
        .map(|i| {
            let pixel = &pixels[i as usize * 4..][..4];
            brightness([pixel[0], pixel[1], pixel[2], 255])
        })
        .collect();
    ring.sort_unstable();
    ring
}

#[test]
fn wet_level_ground_is_glossy_in_places_and_only_damp_in_others() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    let spread = |light: &[u32]| {
        let low = light[light.len() / 10].max(1) as f32;
        let high = light[light.len() * 9 / 10] as f32;
        (low, high)
    };
    let (dry_low, dry_high) = spread(&floor_under_the_sun_ring(&mut renderer, 0.0));
    assert!(
        dry_high < dry_low * 1.1,
        "dry, it's alike all round: {dry_low} to {dry_high}"
    );
    let (low, high) = spread(&floor_under_the_sun_ring(&mut renderer, 0.3));
    eprintln!("dry: {dry_low} to {dry_high}, wet: {low} to {high}");
    assert!(
        high > low * 1.25,
        "wet, the glossy patches shine and the damp ones less: {low} to {high}"
    );
}

#[test]
fn snow_whitens_the_tops_of_things_but_not_their_walls() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    let bare_top = pixel_at(&mut renderer, &list, TOP);
    let bare_wall = pixel_at(&mut renderer, &list, WALL);

    let mut tops = Vec::new();
    for cover in [0.3, 1.0] {
        list.weather = Weather {
            wetness: 0.0,
            snow: cover,
            ..Weather::default()
        };
        tops.push(pixel_at(&mut renderer, &list, TOP));
        // Not whitened: within a level or two, since ambient occlusion,
        // reaching 4 units since RP1, sees the snow lift the top above it.
        let wall = pixel_at(&mut renderer, &list, WALL);
        assert!(
            wall.iter().zip(bare_wall).all(|(&a, b)| a.abs_diff(b) <= 2),
            "the wall stays bare at cover {cover}: {wall:?} vs {bare_wall:?}"
        );
    }
    let [light, deep] = [tops[0], tops[1]];
    // Snow is white: the green top turns as red and blue as it is green.
    let whiteness = |pixel: [u8; 4]| i32::from(pixel[0]) - i32::from(pixel[1]);
    assert!(
        whiteness(bare_top) < whiteness(light) && whiteness(light) < whiteness(deep),
        "{bare_top:?} bare, {light:?} light cover, {deep:?} deep"
    );
    assert!(brightness(deep) > brightness(bare_top) + 150, "{deep:?}");
}

#[test]
fn clear_weather_draws_the_same_frame_and_weather_adds_no_cost() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    let mut list = block_on_floor();
    // Each picture once screen-space GI's bounce has settled on it.
    let clear = settled_pixels(&mut renderer, &list);
    let clear_stats = renderer.stats();

    list.weather = Weather {
        wetness: 0.8,
        snow: 0.6,
        ..Weather::default()
    };
    renderer.render(&list).unwrap();
    assert!(renderer.read_pixels() != clear, "the weather shows");
    let stats = renderer.stats();
    assert_eq!(stats.draw_calls, clear_stats.draw_calls);
    assert_eq!(stats.target_bytes, clear_stats.target_bytes);

    list.weather = Weather::default();
    assert!(
        settled_pixels(&mut renderer, &list) == clear,
        "dry again, as before"
    );
}

#[test]
fn a_block_painted_interior_stays_bare_and_one_painted_exterior_takes_snow_under_a_roof() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    let snow = Weather {
        wetness: 0.0,
        snow: 1.0,
        snow_thickness: 0.5,
        ..Weather::default()
    };
    let bare_top = pixel_at(&mut renderer, &block_on_floor(), TOP);
    let mut list = block_on_floor();
    list.weather = snow;
    let snowy_top = pixel_at(&mut renderer, &list, TOP);
    assert!(brightness(snowy_top) > brightness(bare_top) + 150);

    // Painted Interior, the block keeps its top bare out in the open: no
    // snow on it, and no slab lifted.
    let mut list = block_on_floor_painted(crate::WeatherSurface::Interior);
    list.weather = snow;
    let interior_top = pixel_at(&mut renderer, &list, TOP);
    assert!(
        brightness(interior_top).abs_diff(brightness(bare_top)) <= 6,
        "painted Interior in the open: {interior_top:?}, bare {bare_top:?}"
    );

    // Under a roof over everything, an Auto block's top is bare and one
    // painted Exterior takes the snow as in the open.
    let size = 16u32;
    let roofed = Some(std::sync::Arc::new(crate::WeatherField {
        origin: [-8.0, -8.0],
        cell_size: 1.0,
        size,
        cells: vec![[12.0, 0.0, 0.0, 0.0]; (size * size) as usize],
        prints: None,
        far: None,
        shelter: None,
    }));
    let mut list = block_on_floor();
    list.weather = snow;
    list.weather_field = roofed.clone();
    let roofed_top = pixel_at(&mut renderer, &list, TOP);
    assert!(
        brightness(roofed_top).abs_diff(brightness(bare_top)) <= 6,
        "Auto under the roof: {roofed_top:?}, bare {bare_top:?}"
    );
    let mut list = block_on_floor_painted(crate::WeatherSurface::Exterior);
    list.weather = snow;
    list.weather_field = roofed;
    let exterior_top = pixel_at(&mut renderer, &list, TOP);
    assert!(
        brightness(exterior_top) > brightness(bare_top) + 150,
        "painted Exterior under the roof: {exterior_top:?}, open {snowy_top:?}"
    );
}

#[test]
fn a_characters_items_take_the_rain_but_no_snow() {
    // Paul's showcase video, 2026-12-14: walking through the snowy yard, a
    // character's hat, shoulders, back and legs turned white as snow
    // settled on them. A character's items (`DecalRole::Character`) stay
    // free of snow, slab and all, but still get wet in the rain.
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    let character = || {
        let mut list = block_on_floor();
        list.items[1].decal_role = crate::DecalRole::Character;
        list
    };
    let bare_top = pixel_at(&mut renderer, &character(), TOP);

    let snow = Weather {
        wetness: 0.0,
        snow: 1.0,
        snow_thickness: 0.5,
        ..Weather::default()
    };
    let mut list = block_on_floor();
    list.weather = snow;
    let snowy_block = pixel_at(&mut renderer, &list, TOP);
    assert!(
        brightness(snowy_block) > brightness(bare_top) + 150,
        "a plain block takes the snow"
    );
    let mut list = character();
    list.weather = snow;
    let snowy_character = pixel_at(&mut renderer, &list, TOP);
    assert!(
        brightness(snowy_character).abs_diff(brightness(bare_top)) <= 6,
        "a character's top in snow: {snowy_character:?}, bare {bare_top:?}"
    );

    let mut list = character();
    list.weather = Weather {
        wetness: 1.0,
        ..Weather::default()
    };
    let wet_character = pixel_at(&mut renderer, &list, TOP);
    assert!(
        brightness(wet_character) + 10 < brightness(bare_top),
        "a character still darkens in the rain: {wet_character:?}, dry {bare_top:?}"
    );
}

#[test]
fn weather_field_shelters_roof_and_manual_interior_from_snow() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    let bare_top = pixel_at(&mut renderer, &list, TOP);

    // Snow with no weather field whitens the block top.
    list.weather = Weather {
        wetness: 0.0,
        snow: 1.0,
        snow_thickness: 0.5,
        ..Weather::default()
    };
    let snowy_top = pixel_at(&mut renderer, &list, TOP);
    assert!(brightness(snowy_top) > brightness(bare_top) + 150);

    // A roof at y = 12 above the block top (y = 4) shelters it back to bare.
    let size = 16u32;
    let roof_cells = vec![[12.0, 0.0, 0.0, 0.0]; (size * size) as usize];
    list.weather_field = Some(std::sync::Arc::new(crate::WeatherField {
        origin: [-8.0, -8.0],
        cell_size: 1.0,
        size,
        cells: roof_cells,
        prints: None,
        far: None,
        shelter: None,
    }));
    let sheltered_top = pixel_at(&mut renderer, &list, TOP);
    assert_eq!(
        sheltered_top, bare_top,
        "a roof above the block keeps its top completely bare"
    );

    // Snow that slants in under the roof's edge (`weather_cell_drift`,
    // the scene's `weather/roof_drift.rs`: all of it, code 14) lies under it.
    let shelter_step = 1_048_576.0;
    let drifted = vec![[12.0, 0.0, 0.0, 14.0 * shelter_step]; (size * size) as usize];
    list.weather_field = Some(std::sync::Arc::new(crate::WeatherField {
        origin: [-8.0, -8.0],
        cell_size: 1.0,
        size,
        cells: drifted,
        prints: None,
        far: None,
        shelter: None,
    }));
    let drifted_top = pixel_at(&mut renderer, &list, TOP);
    assert!(
        brightness(drifted_top).abs_diff(brightness(snowy_top)) <= 6,
        "drift under the roof's edge: {drifted_top:?} against {snowy_top:?}"
    );

    // Solid cells (a wall's, code 15) are left out of the blend: the top
    // lies halfway between a solid column of cells and an open one, and
    // takes the open one's snow, not half of it.
    let mut walled = vec![[-1.0e9, 0.0, 0.0, 0.0]; (size * size) as usize];
    for (index, cell) in walled.iter_mut().enumerate() {
        if index % size as usize == 7 {
            *cell = [12.0, 0.0, 0.0, 15.0 * shelter_step];
        }
    }
    list.weather_field = Some(std::sync::Arc::new(crate::WeatherField {
        origin: [-8.0, -8.0],
        cell_size: 1.0,
        size,
        cells: walled,
        prints: None,
        far: None,
        shelter: None,
    }));
    let walled_top = pixel_at(&mut renderer, &list, TOP);
    assert!(
        brightness(walled_top).abs_diff(brightness(snowy_top)) <= 6,
        "beside a wall's cells: {walled_top:?} against {snowy_top:?}"
    );

    // Manual exterior override (+1.0) forces snow even under the roof.
    let forced_exterior = vec![[12.0, 1.0, 0.0, 0.0]; (size * size) as usize];
    list.weather_field = Some(std::sync::Arc::new(crate::WeatherField {
        origin: [-8.0, -8.0],
        cell_size: 1.0,
        size,
        cells: forced_exterior,
        prints: None,
        far: None,
        shelter: None,
    }));
    let forced_top = pixel_at(&mut renderer, &list, TOP);
    assert!(
        brightness(forced_top) > brightness(bare_top) + 150,
        "manual exterior override restores snow: {forced_top:?}"
    );

    // Manual interior override (-1.0) shelters even with open sky (-1e9).
    let forced_interior = vec![[-1.0e9, -1.0, 0.0, 0.0]; (size * size) as usize];
    list.weather_field = Some(std::sync::Arc::new(crate::WeatherField {
        origin: [-8.0, -8.0],
        cell_size: 1.0,
        size,
        cells: forced_interior,
        prints: None,
        far: None,
        shelter: None,
    }));
    let interior_top = pixel_at(&mut renderer, &list, TOP);
    assert_eq!(
        interior_top, bare_top,
        "manual interior paint keeps the surface bare"
    );
}

/// Past the near field the shaders read the far one (2026-12-06, Paul:
/// drifts and shelter showed only once the player came near): a roof the
/// far field knows keeps the block's top bare though the near field is
/// somewhere else, and where the near field reaches it decides.
#[test]
fn the_far_field_shelters_what_the_near_field_doesnt_reach() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    let bare_top = pixel_at(&mut renderer, &list, TOP);
    list.weather = Weather {
        wetness: 0.0,
        snow: 1.0,
        snow_thickness: 0.5,
        ..Weather::default()
    };
    let snowy_top = pixel_at(&mut renderer, &list, TOP);
    assert!(brightness(snowy_top) > brightness(bare_top) + 150);
    let field = |near_origin: [f32; 2]| {
        let size = 16u32;
        let far_size = 64u32;
        crate::WeatherField {
            origin: near_origin,
            cell_size: 1.0,
            size,
            // Open sky everywhere the near field covers.
            cells: vec![[-1.0e9, 0.0, 0.0, 0.0]; (size * size) as usize],
            prints: None,
            // A roof at y = 12 over everything the far field covers.
            far: Some(crate::WeatherFar {
                origin: [-64.0, -64.0],
                cell_size: 2.0,
                size: far_size,
                cells: std::sync::Arc::new(vec![
                    [12.0, 0.0, 0.0, 0.0];
                    (far_size * far_size) as usize
                ]),
                key: 1,
                version: 1,
            }),
            shelter: None,
        }
    };
    // The near field 40 units away: the far field's roof shelters the top.
    list.weather_field = Some(std::sync::Arc::new(field([40.0, 40.0])));
    let far_top = pixel_at(&mut renderer, &list, TOP);
    assert_eq!(far_top, bare_top, "the far field's roof keeps the top bare");
    // The near field over the block: its open sky decides.
    list.weather_field = Some(std::sync::Arc::new(field([-8.0, -8.0])));
    let near_top = pixel_at(&mut renderer, &list, TOP);
    assert!(
        brightness(near_top).abs_diff(brightness(snowy_top)) <= 6,
        "the near field wins where it reaches: {near_top:?} against {snowy_top:?}"
    );
}

/// Rain on terrain seen straight down, 16 units across: the far weather
/// field's cells west of x = 0 lie in deep hollows and east of it in none,
/// and the near field (west of x = 0 too) has `near_hollows` (in 63rds of
/// the deepest) in all its cells. Returns each column's brightness,
/// averaged over the middle rows.
const WETNESS: f32 = 0.6;
fn rain_over_far_hollows(renderer: &mut TextureRenderer, near_hollows: f32) -> Vec<f32> {
    rain_over_far_hollows_from(renderer, near_hollows, 30.0)
}

/// [`rain_over_far_hollows`] from `height` units up, the same 16 units
/// across.
fn rain_over_far_hollows_from(
    renderer: &mut TextureRenderer,
    near_hollows: f32,
    height: f32,
) -> Vec<f32> {
    // Hollows are the ground's: terrain's.
    let mut list = terrain_ground_with(|_| [-1.0e9, 0.0, 0.0, 0.0]);
    list.camera = Camera {
        position: Vec3::new(0.0, height, 0.01),
        look_at: Vec3::ZERO,
        fov_y_degrees: (2.0 * (8.0 / height).atan()).to_degrees(),
    };
    list.weather = Weather {
        wetness: WETNESS,
        ..Weather::default()
    };
    // The hollow's steps (0 to 63 of the deepest) in a cell's w, over 256.
    let deep = 63.0 * 256.0;
    let size = 16u32;
    // Wide enough that the middle is past where the hollows hand over to
    // noise patches toward its edge.
    let far_size = 128u32;
    let far_cells = (0..far_size * far_size)
        .map(|i| {
            let x = -128.0 + ((i % far_size) as f32 + 0.5) * 2.0;
            [-1.0e9, 0.0, 0.0, if x < 0.0 { deep } else { 0.0 }]
        })
        .collect();
    list.weather_field = Some(std::sync::Arc::new(crate::WeatherField {
        origin: [-16.0, -8.0],
        cell_size: 1.0,
        size,
        cells: vec![[-1.0e9, 0.0, 0.0, near_hollows * 256.0]; (size * size) as usize],
        prints: None,
        far: Some(crate::WeatherFar {
            origin: [-128.0, -128.0],
            cell_size: 2.0,
            size: far_size,
            cells: std::sync::Arc::new(far_cells),
            key: 1,
            version: 1,
        }),
        shelter: None,
    }));
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    (0..SIZE as usize)
        .map(|x| {
            let rows = 12..52usize;
            let sum: u32 = rows
                .clone()
                .map(|y| {
                    brightness(
                        pixels[(y * SIZE as usize + x) * 4..][..4]
                            .try_into()
                            .unwrap(),
                    )
                })
                .sum();
            sum as f32 / rows.len() as f32
        })
        .collect()
}

/// Paul, 2026-12-24 (and 2026-12-14 before it): "This edge next to the
/// manhole cover moves when I move". The near weather field's hollows
/// (finer, round the camera) were taken where it reached and the far
/// field's past it, and the two disagreed, so the water ended in a line
/// that moved with the camera; blending them over the near field's last 6
/// cells (2026-12-14) only softened it. The water now stands only in the
/// far field's hollows, which are anchored to the world: whatever the near
/// field round the camera holds, the ground's water is the same.
#[test]
fn rain_water_stands_in_the_same_hollows_wherever_the_camera_is() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    let flat = rain_over_far_hollows(&mut renderer, 0.0);
    let deep = rain_over_far_hollows(&mut renderer, 63.0);
    let side = |columns: &[f32], range: std::ops::Range<usize>| {
        range.clone().map(|x| columns[x]).sum::<f32>() / range.len() as f32
    };
    // Well west of x = 0 (deep far hollows) and well east of it.
    let (west, east) = (side(&flat, 2..20), side(&flat, 44..62));
    assert!(
        (west - east).abs() > 8.0,
        "the far field's hollows gather water: west {west}, east {east}"
    );
    let most = flat
        .iter()
        .zip(&deep)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0f32, f32::max);
    assert!(
        most < 1.0,
        "the near field's hollows change nothing: {most} ({flat:?} against {deep:?})"
    );
}

/// Paul, 2026-12-25: "the edge is further back its barely noticeable now
/// but at certain angles it can be noticed if the camera is zoomed out".
/// Puddles and gathered water faded out between 80 and 150 units from the
/// camera, so from high up they ended in a ring round it, and a zoomed-out
/// camera saw none. Now they stand as far as the wet film shines, only
/// their edges softer far off: from 260 units up the hollows still hold
/// water and the ground beside them doesn't.
#[test]
fn rain_puddles_stand_however_far_off_the_camera_is() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    let side = |columns: &[f32], range: std::ops::Range<usize>| {
        range.clone().map(|x| columns[x]).sum::<f32>() / range.len() as f32
    };
    let near = rain_over_far_hollows_from(&mut renderer, 0.0, 30.0);
    let far = rain_over_far_hollows_from(&mut renderer, 0.0, 260.0);
    let (near_west, near_east) = (side(&near, 2..20), side(&near, 44..62));
    let (far_west, far_east) = (side(&far, 2..20), side(&far, 44..62));
    assert!(
        (near_west - near_east).abs() > 8.0,
        "close up, the hollows hold water: west {near_west}, east {near_east}"
    );
    assert!(
        (far_west - far_east).abs() > 0.5 * (near_west - near_east).abs(),
        "from high up they still do: west {far_west}, east {far_east} \
         (close up {near_west}, {near_east})"
    );
}

/// A dark floor seen straight down, 16 units across, under snow, with a
/// weather field whose cells west of x = 0 are under a whole canopy (the
/// field's channel 1 at `CANOPY_CODE`) and east of it open.
/// The snow is 0.15 deep, a light snow the crowns hold up whole.
fn floor_half_under_a_crown(renderer: &mut TextureRenderer, snow: f32) -> Vec<u8> {
    floor_half_under_a_crown_with(renderer, snow, crate::DEFAULT_SNOW_SHARES, 0.15)
}

/// [`floor_half_under_a_crown`] with the snow's shares in the open and
/// under a whole canopy (`Weather::snow_shares`), `snow_thickness` deep.
/// The floor's top rises as a slab, which under a crown lies in patches as
/// on the ground beside it (`snow_cap_cover`). From 2026-12-14 to 12-26 a
/// slab was snow all over wherever it had risen, crown or not, and this
/// floor was white under the crown in a 0.3 snow.
fn floor_half_under_a_crown_with(
    renderer: &mut TextureRenderer,
    snow: f32,
    snow_shares: [f32; 2],
    snow_thickness: f32,
) -> Vec<u8> {
    let mut list = list_of(vec![DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(200.0, 1.0, 200.0),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, -0.5, 0.0),
        ),
        material: Material {
            base_color: [0.12; 3],
            ..Material::default()
        },
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    }]);
    list.camera = Camera {
        position: Vec3::new(0.0, 30.0, 0.01),
        look_at: Vec3::ZERO,
        fov_y_degrees: 30.0,
    };
    list.sun.direction = Vec3::new(-0.3, 1.0, -0.2).normalize();
    list.sun.intensity = 2.0;
    list.ambient.intensity = 0.4;
    list.weather = Weather {
        wetness: 0.0,
        snow,
        snow_thickness,
        snow_shares,
        ..Weather::default()
    };
    let size = 64u32;
    let cells = (0..size * size)
        .map(|i| {
            let x = (i % size) as f32 - 32.0 + 0.5;
            [-1.0e9, if x < 0.0 { 0.45 } else { 0.0 }, 0.0, 0.0]
        })
        .collect();
    list.weather_field = Some(std::sync::Arc::new(crate::WeatherField {
        origin: [-32.0, -32.0],
        cell_size: 1.0,
        size,
        cells,
        prints: None,
        far: None,
        shelter: None,
    }));
    settled_pixels(renderer, &list)
}

#[test]
fn snow_under_a_crown_lies_in_patches_and_not_as_a_grey_coat() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let bare_pixels = floor_half_under_a_crown(&mut renderer, 0.0);
    let shares = crate::DEFAULT_SNOW_SHARES;
    let light = floor_half_under_a_crown_with(&mut renderer, 1.0, shares, 0.15);
    let deep = floor_half_under_a_crown_with(&mut renderer, 1.0, shares, 1.0);
    // Each half's pixels, a few columns clear of the line between them.
    let side = SIZE as usize;
    let half = |pixels: &[u8], west: bool| -> Vec<u32> {
        (0..side * side)
            .filter(|i| {
                let x = i % side;
                if west {
                    x < side / 2 - 6
                } else {
                    x > side / 2 + 6
                }
            })
            .map(|i| brightness(pixels[i * 4..][..4].try_into().unwrap()))
            .collect()
    };
    let snow = median(half(&light, false));
    let bare = median(half(&bare_pixels, true));
    assert!(
        snow > bare + 300,
        "the open half is snowy: {snow} over {bare}"
    );
    let snowy = |values: &[u32]| {
        values.iter().filter(|&&b| b > (bare + snow) / 2).count() as f32 / values.len() as f32
    };
    let grey = |values: &[u32]| {
        let (low, high) = (bare + (snow - bare) / 4, snow - (snow - bare) / 4);
        values.iter().filter(|&&b| b > low && b < high).count() as f32 / values.len() as f32
    };
    assert!(snowy(&half(&light, false)) > 0.95);
    // In a light snow, which the crowns hold up, some of the floor under
    // them is snowy and some bare: about the share of the snow a whole
    // canopy leaves (0.35), in patches. In a deep one most of what falls
    // comes through (`CROWNS_HOLD`), so it's nearly closed over.
    let (under_light, under_deep) = (snowy(&half(&light, true)), snowy(&half(&deep, true)));
    eprintln!("under the crown: {under_light} snowy in a light snow, {under_deep} in a deep one");
    assert!(
        under_light > 0.1 && under_light < 0.6,
        "under the crown {under_light} is snowy in a light snow"
    );
    assert!(
        under_deep > 0.75 && under_deep > under_light + 0.3,
        "under the crown {under_deep} is snowy in a deep snow ({under_light} in a light one)"
    );
    // Patches, whole or none: few pixels are the grey of a thin coat.
    for (name, pixels) in [("light", &light), ("deep", &deep)] {
        let grey = grey(&half(pixels, true));
        assert!(grey < 0.3, "{grey} of it is grey in the {name} snow");
    }
}

/// A Climate's spring: the sun has melted the open's snow while the
/// crowns' shade keeps theirs (`Weather::snow_shares`, lighting.wgsl's
/// `weather_open_shares`), so the snow lies under the crown and not beside
/// it, the other way round from winter.
#[test]
fn a_climates_shade_keeps_its_snow_after_the_open_has_melted() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let bare = floor_half_under_a_crown(&mut renderer, 0.0);
    let spring = floor_half_under_a_crown_with(&mut renderer, 1.0, [0.0, 1.0], 0.15);
    let side = SIZE as usize;
    let half = |pixels: &[u8], west: bool| -> u32 {
        median(
            (0..side * side)
                .filter(|i| {
                    let x = i % side;
                    if west {
                        x < side / 2 - 6
                    } else {
                        x > side / 2 + 6
                    }
                })
                .map(|i| brightness(pixels[i * 4..][..4].try_into().unwrap()))
                .collect(),
        )
    };
    let bare_ground = half(&bare, false);
    assert!(
        half(&spring, true) > bare_ground + 300,
        "the shade is snowy: {} over {bare_ground}",
        half(&spring, true)
    );
    assert!(
        half(&spring, false) <= bare_ground + 20,
        "the open has melted: {} against {bare_ground}",
        half(&spring, false)
    );
}

/// A wide terrain of grey-green ground seen from straight above, 16 units
/// across, with a weather field whose cell at each `x` (the cell's middle)
/// is `cell(x)`.
fn terrain_ground_with(cell: impl Fn(f32) -> [f32; 4]) -> DrawList {
    let layers = std::sync::Arc::new(crate::TerrainLayers {
        id: 47,
        key: 47,
        layers: vec![crate::TerrainLayer {
            color: [0.3, 0.36, 0.28],
            roughness: 1.0,
            ..terrain::tests::layer()
        }],
        view: crate::TerrainView::Shaded,
        height_range: [0.0, 1.0],
        grid_origin: [-50.0, -50.0],
        grid_cell: [100.0, 100.0],
        on_mesh: false,
        aging: Vec::new(),
        shore: None,
    });
    let mut list = list_of(vec![DrawItem {
        shape: Shape::Mesh(std::sync::Arc::new(super::Ground)),
        transform: Mat4::from_scale(Vec3::new(5.0, 1.0, 5.0)),
        material: Material {
            terrain: Some(crate::TerrainSurface {
                layers,
                weights: [
                    std::sync::Arc::new(super::Weights(4700, [255, 0, 0, 0])),
                    std::sync::Arc::new(super::Weights(4701, [0; 4])),
                ],
                ground: None,
            }),
            ..Material::default()
        },
        uv_tile: 0.0,
        casts_shadow: false,
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    }]);
    list.camera = Camera {
        position: Vec3::new(0.0, 30.0, 0.01),
        look_at: Vec3::ZERO,
        fov_y_degrees: 30.0,
    };
    list.sun.direction = Vec3::new(-0.3, 1.0, -0.2).normalize();
    list.sun.intensity = 2.0;
    list.ambient.intensity = 0.4;
    let size = 64u32;
    let cells = (0..size * size)
        .map(|i| cell((i % size) as f32 - 32.0 + 0.5))
        .collect();
    // The far field holds the same, as the scene's does: the ground's
    // water stands in its hollows alone (`weather_hollows`). It reaches
    // far enough that the middle is past where they hand over to noise
    // patches toward its edge (`HOLLOW_HANDOVER`).
    let far_size = 128u32;
    let far_cells = (0..far_size * far_size)
        .map(|i| cell(((i % far_size) as f32 + 0.5) * 2.0 - 128.0))
        .collect();
    list.weather_field = Some(std::sync::Arc::new(crate::WeatherField {
        origin: [-32.0, -32.0],
        cell_size: 1.0,
        size,
        cells,
        prints: None,
        far: Some(crate::WeatherFar {
            origin: [-128.0, -128.0],
            cell_size: 2.0,
            size: far_size,
            cells: std::sync::Arc::new(far_cells),
            key: 2,
            version: 1,
        }),
        shelter: None,
    }));
    list
}

/// Fallen leaves (`Season::litter`) lie on the ground as reds, oranges and
/// browns over its grey-green, and snow covers them.
#[test]
fn leaf_litter_lies_on_the_ground_and_snow_covers_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let open = |_x: f32| [-1.0e9, 0.0, 0.0, 0.0];
    // How much redder than green the ground is, at its median.
    let mut warmth = |list: &DrawList| -> i32 {
        renderer.render(list).unwrap();
        let pixels = renderer.read_pixels();
        let mut values: Vec<i32> = pixels
            .chunks(4)
            .map(|p| i32::from(p[0]) - i32::from(p[1]))
            .collect();
        values.sort_unstable();
        values[values.len() / 2]
    };
    let bare = warmth(&terrain_ground_with(open));
    let mut littered = terrain_ground_with(open);
    littered.season.litter = 1.0;
    littered.season.litter_fresh = 1.0;
    let leaves = warmth(&littered);
    assert!(
        leaves > bare + 8,
        "leaves warm the ground: {leaves} against {bare}"
    );
    let mut old = littered.clone();
    old.season.litter_fresh = 0.0;
    let brown = warmth(&old);
    assert!(brown > bare, "old leaves are brown: {brown} against {bare}");
    let mut snowy = littered.clone();
    snowy.weather = Weather {
        snow: 1.0,
        snow_thickness: 0.3,
        ..Weather::default()
    };
    let covered = warmth(&snowy);
    assert!(
        covered < leaves - 8,
        "snow covers them: {covered} against {leaves}"
    );
}

/// Fallen leaves lie scattered, not in rows: seen from straight above,
/// how much of each column and each row of the picture is leaf doesn't rise
/// and fall with a beat. Until 2026-12-14 a leaf lay near the middle of each
/// cell of one square grid, and a strewn road looked like dotted paper (the
/// owner's Overgrown Street in autumn).
#[test]
fn fallen_leaves_lie_scattered_not_in_rows() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    const SIDE: usize = 256;
    let mut renderer = TextureRenderer::new(&device, &queue, SIDE as u32, SIDE as u32);
    let open = |_x: f32| [-1.0e9, 0.0, 0.0, 0.0];
    let mut list = terrain_ground_with(open);
    // Near enough that single leaves are drawn (not their far average),
    // and a few pixels each.
    list.camera.position = Vec3::new(0.0, 11.0, 0.01);
    renderer.render(&list).unwrap();
    let bare = renderer.read_pixels();
    list.season.litter = 0.4;
    list.season.litter_fresh = 1.0;
    renderer.render(&list).unwrap();
    let littered = renderer.read_pixels();
    super::card_set::evidence("leaf-litter", &littered, SIDE as u32, SIDE as u32);
    // A leaf is where the ground has changed.
    let leaf: Vec<bool> = bare
        .chunks(4)
        .zip(littered.chunks(4))
        .map(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 12))
        .collect();
    let share = leaf.iter().filter(|&&l| l).count() as f32 / leaf.len() as f32;
    assert!(
        (0.03..0.6).contains(&share),
        "some of the ground is leaves and some bare: {share}"
    );
    // The strongest beat in how full the columns (or rows) are: how alike
    // the profile is to itself moved along, over moves longer than a leaf.
    let beat = |profile: Vec<f32>| -> f32 {
        let mean = profile.iter().sum::<f32>() / profile.len() as f32;
        let centred: Vec<f32> = profile.iter().map(|v| v - mean).collect();
        let power: f32 = centred.iter().map(|v| v * v).sum::<f32>() / centred.len() as f32;
        (20..80)
            .map(|lag| {
                let pairs = centred.len() - lag;
                let sum: f32 = (0..pairs).map(|i| centred[i] * centred[i + lag]).sum();
                (sum / pairs as f32 / power.max(1e-9)).abs()
            })
            .fold(0.0, f32::max)
    };
    // The broad drifts (thicker here, thinner there) aren't a beat: take
    // each column against the average of those around it.
    let detail = |profile: Vec<f32>| -> Vec<f32> {
        (0..profile.len())
            .map(|i| {
                let from = i.saturating_sub(24);
                let to = (i + 25).min(profile.len());
                profile[i] - profile[from..to].iter().sum::<f32>() / (to - from) as f32
            })
            .collect()
    };
    let columns: Vec<f32> = (0..SIDE)
        .map(|x| (0..SIDE).filter(|y| leaf[y * SIDE + x]).count() as f32)
        .collect();
    let rows: Vec<f32> = (0..SIDE)
        .map(|y| (0..SIDE).filter(|x| leaf[y * SIDE + x]).count() as f32)
        .collect();
    // (The grid's beat was 0.91. Leaves lying in small heaps have one of
    // their own, at the heaps' spacing and well under that: up to about
    // 0.5 with leaves this size.)
    let strongest = beat(detail(columns)).max(beat(detail(rows)));
    assert!(
        strongest < 0.6,
        "leaves don't lie in rows: a beat of {strongest}"
    );
}

/// On the ground (a terrain), the bare ground between the patches of snow
/// under a crown is winter ground: dark mud and dead leaves, browner than
/// the grey-green ground is without snow. In the open it's snow.
#[test]
fn bare_ground_under_a_crown_in_snow_is_mud_and_dead_leaves() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = terrain_ground_with(|x| [0.0, if x < 0.0 { 0.45 } else { 0.0 }, 0.0, 0.0]);
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let side = SIZE as usize;
    let west = |pixels: &[u8]| -> Vec<[u8; 4]> {
        (0..side * side)
            .filter(|i| i % side < side / 2 - 6)
            .map(|i| pixels[i * 4..][..4].try_into().unwrap())
            .collect()
    };
    renderer.render(&list).unwrap();
    let summer = west(&renderer.read_pixels());
    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 0.3,
        ..Weather::default()
    };
    renderer.render(&list).unwrap();
    let winter = west(&renderer.read_pixels());
    let green = median(summer.iter().map(|&p| brightness(p)).collect());
    // The bare pixels under the crown: darker than the summer ground.
    let bare: Vec<[u8; 4]> = winter
        .into_iter()
        .filter(|&p| brightness(p) < green)
        .collect();
    assert!(
        bare.len() > side,
        "some ground under the crown is bare: {}",
        bare.len()
    );
    let warmth = |pixels: &[[u8; 4]]| {
        pixels
            .iter()
            .map(|p| i32::from(p[0]) - i32::from(p[1]))
            .sum::<i32>()
            / pixels.len() as i32
    };
    assert!(
        warmth(&bare) > warmth(&summer) + 3,
        "the bare ground is brown, not green: {} against {}",
        warmth(&bare),
        warmth(&summer)
    );
}

/// Under crowns that have dropped their leaves, the snow lies on the floor
/// nearly as in the open (`BARE_CROWN_KEEPS`): most of it as white as the
/// open snow, where under the same crowns in leaf most is bare mud. Paul's
/// Overgrown Street (2026-12-07) had a forest floor two thirds brown under
/// winter trees.
#[test]
fn bare_crowns_leave_the_floor_under_them_mostly_snow() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = terrain_ground_with(|x| [0.0, if x < 0.0 { 0.45 } else { 0.0 }, 0.0, 0.0]);
    list.weather = Weather {
        snow: 1.0,
        // A light snow, which crowns in leaf hold up (a deeper one falls
        // partly through them, `CROWNS_HOLD`).
        snow_thickness: crate::renderer::lighting::CROWNS_HOLD,
        ..Weather::default()
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let side = SIZE as usize;
    // The share of the floor under the crown (west) as white as nine
    // tenths of the open snow (east).
    let mut white_under_crown = |list: &DrawList| {
        renderer.render(list).unwrap();
        let pixels = renderer.read_pixels();
        let half = |west: bool| -> Vec<u32> {
            (0..side * side)
                .filter(|i| {
                    if west {
                        i % side < side / 2 - 6
                    } else {
                        i % side > side / 2 + 6
                    }
                })
                .map(|i| brightness(pixels[i * 4..][..4].try_into().unwrap()))
                .collect()
        };
        let open = median(half(false));
        let under = half(true);
        under.iter().filter(|&&b| b * 10 >= open * 9).count() as f32 / under.len() as f32
    };
    let in_leaf = white_under_crown(&list);
    list.season.bare = 1.0;
    let leafless = white_under_crown(&list);
    assert!(
        in_leaf < 0.4,
        "in leaf, most of the floor is bare: {in_leaf}"
    );
    assert!(
        leafless > 0.8,
        "bare crowns leave most of the floor snow: {leafless} (in leaf {in_leaf})"
    );
}

/// Soaked ground isn't one sheet of water: rain stands in the ground's
/// hollows (the far field's, half a unit deep in the west half here) as murky
/// puddles in brown mud, darker and browner than the level ground beside
/// them, which is only wet.
#[test]
fn rain_stands_in_the_hollows_of_the_ground_and_not_over_it_all() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // The hollow's depth is the field's fourth number's 256s, in 63rds of
    // a unit (`pack_ground` in the scene's weather).
    let hollow = 256.0 * (0.5f32 * 63.0).round();
    let mut list = terrain_ground_with(|x| [0.0, 0.0, 0.0, if x < 0.0 { hollow } else { 0.0 }]);
    list.weather = Weather {
        wetness: 1.0,
        ..Weather::default()
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    let side = SIZE as usize;
    let half = |west: bool| -> Vec<[u8; 4]> {
        (0..side * side)
            .filter(|i| {
                let x = i % side;
                if west {
                    x < side / 2 - 6
                } else {
                    x > side / 2 + 6
                }
            })
            .map(|i| pixels[i * 4..][..4].try_into().unwrap())
            .collect()
    };
    let (west, east) = (half(true), half(false));
    let lit = |pixels: &[[u8; 4]]| median(pixels.iter().map(|&p| brightness(p)).collect());
    let warmth = |pixels: &[[u8; 4]]| {
        pixels
            .iter()
            .map(|p| i32::from(p[0]) - i32::from(p[1]))
            .sum::<i32>()
            / pixels.len() as i32
    };
    // Most of the hollow is darker than the darkest tenth of the level
    // ground (the rest is the sun's glint on its rougher patches and bits
    // of leaf floating on it).
    let mut level_ground: Vec<u32> = east.iter().map(|&p| brightness(p)).collect();
    level_ground.sort_unstable();
    let darkest_tenth = level_ground[level_ground.len() / 10];
    let darker = west
        .iter()
        .filter(|&&p| brightness(p) < darkest_tenth)
        .count() as f32
        / west.len() as f32;
    assert!(
        darker > 0.5,
        "the hollow's murky water is darker than the wet level ground: {darker} of it is"
    );
    assert!(
        warmth(&west) > warmth(&east),
        "and browner: {} against {}",
        warmth(&west),
        warmth(&east)
    );
    // The level ground is wet, not under water: as bright as wet ground
    // with no hollows in it anywhere.
    let level = terrain_ground_with(|_| [0.0; 4]);
    renderer
        .render(&DrawList {
            weather: list.weather,
            ..level
        })
        .unwrap();
    let flat = renderer.read_pixels();
    let flat_east: Vec<[u8; 4]> = (0..side * side)
        .filter(|i| i % side > side / 2 + 6)
        .map(|i| flat[i * 4..][..4].try_into().unwrap())
        .collect();
    assert!(
        lit(&east).abs_diff(lit(&flat_east)) * 10 < lit(&flat_east),
        "level ground beside a hollow is as wet as level ground anywhere: {} against {}",
        lit(&east),
        lit(&flat_east)
    );
}

/// Rain runs down a trunk from its crown (stemflow): a wall under a canopy
/// darkens with rain as much as one in the open, though the crown keeps
/// some rain off the ground under it. Each is measured against itself dry,
/// since a crown's bounced light (`canopy_bounce`) lifts what's under it,
/// and under a sky: under the black one the test had until 2026-12-29, a
/// wet wall in the open mirrored black while one under a crown mirrored its
/// lit underside, and came out lighter (149 against 142).
#[test]
fn rain_runs_down_a_trunk_under_its_crown() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    let field = |canopy: f32| {
        let size = 64u32;
        Some(std::sync::Arc::new(crate::WeatherField {
            origin: [-32.0, -32.0],
            cell_size: 1.0,
            size,
            cells: vec![[-1.0e9, canopy, 0.0, 0.0]; (size * size) as usize],
            prints: None,
            far: None,
            shelter: None,
        }))
    };
    let mut list = block_on_floor();
    list.sky = crate::Sky::default();
    let mut wall = |list: &DrawList| brightness(settled_pixel_at(&mut renderer, list, WALL));
    let rain = Weather {
        wetness: 1.0,
        ..Weather::default()
    };
    let mut darkening = |canopy: f32| {
        list.weather_field = field(canopy);
        list.weather = Weather::default();
        let dry = wall(&list);
        list.weather = rain;
        let wet = wall(&list);
        (dry, wet)
    };
    let (dry, open) = darkening(0.0);
    let (dry_under, under) = darkening(0.45);
    eprintln!("wall: dry {dry}, wet {open}; under a crown dry {dry_under}, wet {under}");
    assert!(
        open < dry,
        "a wall in the rain is darker: {open} against {dry}"
    );
    let (in_open, in_shade) = (dry - open, dry_under.saturating_sub(under));
    assert!(
        in_open.abs_diff(in_shade) * 10 < in_open,
        "and as much darker under a crown: by {in_shade} ({dry_under} to {under}), \
         by {in_open} in the open ({dry} to {open})"
    );
}

#[test]
fn snow_footprints_visibly_compact_snow() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    list.weather = Weather {
        wetness: 0.0,
        snow: 1.0,
        snow_thickness: 0.6,
        ..Weather::default()
    };
    let size = 16u32;
    let open = vec![[-1.0e9, 0.0, 0.0, 0.0]; (size * size) as usize];
    list.weather_field = Some(std::sync::Arc::new(crate::WeatherField {
        origin: [-8.0, -8.0],
        cell_size: 1.0,
        size,
        cells: open,
        prints: None,
        far: None,
        shelter: None,
    }));
    let untouched = pixel_at(&mut renderer, &list, TOP);

    // Stamp a deep footprint across the top of the block.
    let stamped = vec![[-1.0e9, 0.0, 1.0, 0.0]; (size * size) as usize];
    list.weather_field = Some(std::sync::Arc::new(crate::WeatherField {
        origin: [-8.0, -8.0],
        cell_size: 1.0,
        size,
        cells: stamped,
        prints: None,
        far: None,
        shelter: None,
    }));
    let compressed = pixel_at(&mut renderer, &list, TOP);
    assert!(
        brightness(compressed) < brightness(untouched),
        "footprints compact and darken snow: untouched {untouched:?}, compressed {compressed:?}"
    );
}

#[test]
fn falling_rain_rings_the_water_and_wet_surfaces_are_still_without_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    let mut list = block_on_floor();
    // Each frame once screen-space GI's bounce has settled on it.
    let mut frame_at = |list: &mut DrawList, time: f32| {
        list.time = time;
        settled_pixels(&mut renderer, list)
    };
    // Wet after the rain: nothing on it moves.
    list.weather = Weather {
        wetness: 1.0,
        ..Weather::default()
    };
    let after = frame_at(&mut list, 0.0);
    assert!(after == frame_at(&mut list, 0.4), "standing water is still");
    // While it rains, drops ring the water, and the rings spread.
    list.weather.rain = 1.0;
    let ringed = frame_at(&mut list, 0.4);
    assert!(ringed != after, "falling rain rings the water");
    assert!(
        ringed != frame_at(&mut list, 0.55),
        "the rings spread as time passes"
    );
    // Rain that isn't wetting anything (sheltered, or dried at once) rings nothing.
    list.weather.wetness = 0.0;
    let dry = frame_at(&mut list, 0.4);
    assert!(dry == frame_at(&mut list, 0.55), "no water, no rings");
}

#[test]
fn snow_lies_on_a_plants_crown_though_its_leaves_face_sideways() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    // The block as a bush: its +X side near the top, which as a wall
    // stays bare (`WALL`, lower down, does either way).
    let high = Vec3::new(2.0, 3.7, 0.5);
    let snowy = Weather {
        snow: 1.0,
        ..Weather::default()
    };
    let mut whitened = Vec::new();
    for translucency in [0.0, 0.4] {
        let mut list = block_on_floor();
        list.items[1].material.translucency = translucency;
        let bare = pixel_at(&mut renderer, &list, high);
        list.weather = snowy;
        let covered = pixel_at(&mut renderer, &list, high);
        whitened.push(brightness(covered) as i32 - brightness(bare) as i32);
    }
    let [wall, crown] = [whitened[0], whitened[1]];
    // (But for the shade of the slab of snow now standing on its top.)
    assert!(
        wall.abs() <= 6,
        "a wall stays bare right up to its top: {wall}"
    );
    assert!(
        crown > 60,
        "the top of a plant's crown is snowed on: {crown} brighter"
    );
}

/// Snow settles round a low plant's foot, between its stems, up to the
/// snow's surface and a little over: the ground's height comes from the
/// weather field, so without one nothing changes.
#[test]
fn snow_settles_round_a_plants_foot_and_not_up_its_side() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    // The block as a bush on open ground at y = 0 (no floor drawn, so its
    // foot shows), its +X side at the foot and well up it.
    let mut list = block_on_floor();
    list.items.remove(0);
    list.items[0].material.translucency = 0.4;
    let (foot, side) = (Vec3::new(2.0, 0.3, 0.5), WALL);
    let bare = [
        pixel_at(&mut renderer, &list, foot),
        pixel_at(&mut renderer, &list, side),
    ];
    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 1.0,
        ..Weather::default()
    };
    let unknown_ground = pixel_at(&mut renderer, &list, foot);
    let size = 16u32;
    list.weather_field = Some(std::sync::Arc::new(crate::WeatherField {
        origin: [-8.0, -8.0],
        cell_size: 1.0,
        size,
        cells: vec![[0.0, 0.0, 0.0, 0.0]; (size * size) as usize],
        prints: None,
        far: None,
        shelter: None,
    }));
    let snowy = [
        pixel_at(&mut renderer, &list, foot),
        pixel_at(&mut renderer, &list, side),
    ];
    let whiter = |a: [u8; 4], b: [u8; 4]| brightness(a) as i32 - brightness(b) as i32;
    assert!(
        whiter(snowy[0], bare[0]) > 150,
        "snow round its foot: {:?} from {:?}",
        snowy[0],
        bare[0]
    );
    assert!(
        whiter(snowy[1], bare[1]).abs() < 40,
        "but not up its side: {:?} from {:?}",
        snowy[1],
        bare[1]
    );
    assert!(
        whiter(unknown_ground, bare[0]) < 60,
        "nor without a field to say where the ground is: {unknown_ground:?}"
    );
}

/// A frame of `list` from a camera level with the block's top, looking at
/// it from the side: the pixel just above the top's far edge, and the
/// pixel a little higher, clear of any snow.
fn above_the_block(renderer: &mut TextureRenderer, list: &DrawList) -> ([u8; 4], [u8; 4]) {
    let mut list = list.clone();
    list.camera = Camera {
        position: Vec3::new(14.0, 4.3, 0.0),
        look_at: Vec3::new(0.0, 4.3, 0.0),
        fov_y_degrees: 40.0,
    };
    // (The whitest of a few heights up the slab's side: its foot is ragged,
    // the thing's own side showing in places, and its depth differs from
    // place to place, from 0.6 to 1.15 of what lies on things.)
    let slab = [4.2, 4.3, 4.4, 4.5, 4.58]
        .map(|height| pixel_at(renderer, &list, Vec3::new(2.0, height, 0.0)))
        .into_iter()
        .max_by_key(|pixel| pixel[..3].iter().copied().min())
        .unwrap();
    let clear = pixel_at(renderer, &list, Vec3::new(2.0, 5.6, 0.0));
    (slab, clear)
}

#[test]
fn thick_snow_stands_on_a_block_as_a_slab_with_sides() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    // Seen from the side, level with its top: above the top is sky.
    let (bare, sky) = above_the_block(&mut renderer, &list);
    assert_eq!(bare, sky, "nothing stands on the bare block");

    // A unit of snow: 0.7 of it lies on things. The +X wall's top edge is
    // at y 4; 0.3 above it is the side of the slab, white, and not the sky
    // seen through a slit between the lifted top and the wall.
    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 1.0,
        ..Weather::default()
    };
    let (slab, clear) = above_the_block(&mut renderer, &list);
    assert_eq!(clear, sky, "the slab is no deeper than the snow");
    // (It faces away from the sun, so it's snow in the shade: pale and
    // without the block's green.)
    assert!(
        slab[..3].iter().all(|&channel| channel > 90)
            && slab[1].abs_diff(slab[0]) < 12
            && slab[1].abs_diff(slab[2]) < 12,
        "the side of the slab is snow: {slab:?} (sky {sky:?})"
    );

    // Snow with no thickness is the layer of white it was: nothing rises.
    list.weather.snow_thickness = 0.0001;
    let (thin, _) = above_the_block(&mut renderer, &list);
    assert_eq!(thin, sky, "a dusting has no sides");

    // What's see-through, cut out or swaying isn't lifted.
    list.weather.snow_thickness = 1.0;
    list.items[1].sway = Some(crate::Sway {
        base: 0.0,
        height: 4.0,
        strength: 0.5,
        flutter: 0.0,
    });
    let (swaying, _) = above_the_block(&mut renderer, &list);
    assert_eq!(swaying, sky, "a plant keeps its shape");
}

/// A house and a windowsill as one model, as a house drawn whole is: the
/// house 4 by 3 by 4 standing on the ground at the origin, and a sill
/// 0.4 deep and 2 long standing out from its +X wall, its top 1.6 up.
/// Made in the unit box and stretched by the item's transform
/// ([`HOUSE_SIZE`]), as a MeshPart's model is.
struct HouseWithSill {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

const HOUSE_SIZE: Vec3 = Vec3::new(5.0, 3.0, 4.0);

impl HouseWithSill {
    fn new() -> Self {
        let mut mesh = Self {
            positions: Vec::new(),
            normals: Vec::new(),
            indices: Vec::new(),
        };
        // In the world, then into the unit box the transform stretches.
        let middle = Vec3::new(0.5, 1.5, 0.0);
        let to_unit = |p: Vec3| (p - middle) / HOUSE_SIZE;
        mesh.add_box(
            to_unit(Vec3::new(-2.0, 0.0, -2.0)),
            to_unit(Vec3::new(2.0, 3.0, 2.0)),
        );
        mesh.add_box(
            to_unit(Vec3::new(2.0, 1.4, -1.0)),
            to_unit(Vec3::new(2.4, 1.6, 1.0)),
        );
        mesh
    }

    /// A box from `low` to `high`, four corners a face.
    fn add_box(&mut self, low: Vec3, high: Vec3) {
        for axis in 0..3 {
            for side in [-1.0_f32, 1.0] {
                let mut n = Vec3::ZERO;
                n[axis] = side;
                let mut u = Vec3::ZERO;
                u[(axis + 1) % 3] = 1.0;
                let v = n.cross(u);
                let middle = (low + high) * 0.5;
                let half = (high - low) * 0.5;
                let first = self.positions.len() as u32;
                for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    self.positions
                        .push((middle + (n + u * a + v * b) * half).to_array());
                    self.normals.push(n.to_array());
                }
                self.indices
                    .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
            }
        }
    }
}

impl MeshSource for HouseWithSill {
    fn key(&self) -> u64 {
        0x5111_0001
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &[]
    }
    fn indices(&self) -> &[u32] {
        &self.indices
    }
}

/// Snow on a windowsill of a house drawn as one model is a thin cap, not
/// the roof's slab (`SNOW_LEDGE_ROOM`, renderer/snow_caps.rs's `ledges`):
/// the item's box is the whole house, so before 2026-12-07 a sill a hand
/// wide took the snow as deep as the roof did (Paul's Overgrown Street: grey
/// slabs on every sill).
#[test]
fn snow_on_a_sill_of_a_house_drawn_whole_is_a_thin_cap() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    list.items[1] = DrawItem {
        shape: Shape::Mesh(Arc::new(HouseWithSill::new())),
        transform: Mat4::from_scale_rotation_translation(
            HOUSE_SIZE,
            glam::Quat::IDENTITY,
            Vec3::new(0.5, 1.5, 0.0),
        ),
        ..list.items[1].clone()
    };
    // From in front of the sill's end and below it, looking up: past the
    // sill and over the roof is sky.
    list.camera = Camera {
        position: Vec3::new(2.2, 1.2, 12.0),
        look_at: Vec3::new(1.2, 2.5, 0.0),
        fov_y_degrees: 40.0,
    };
    let over_sill = Vec3::new(2.2, 1.85, 0.0);
    let over_roof = Vec3::new(0.0, 3.25, 1.9);
    let sky = pixel_at(&mut renderer, &list, over_sill);
    assert_eq!(pixel_at(&mut renderer, &list, over_roof), sky);

    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 1.0,
        ..Weather::default()
    };
    // The roof takes its slab: the snow stands over it.
    let roof = pixel_at(&mut renderer, &list, over_roof);
    assert_ne!(roof, sky, "the roof's slab");
    // The sill, 0.4 deep, takes at most 0.14 of snow: a quarter unit over
    // it is clear.
    let sill = pixel_at(&mut renderer, &list, over_sill);
    assert_eq!(sill, sky, "over the sill is clear: {sill:?}, roof {roof:?}");
}

/// Snow on a post stands about as high as the post is wide, not as deep as
/// on a broad top (`SNOW_CAP_ROOM`): a picket 0.4 units across under a unit
/// of snow got a slab 0.7 high, a white tower on every picket of a fence.
#[test]
fn snow_on_a_narrow_post_is_no_taller_than_the_post_is_wide() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    // The block made a post 0.4 across and 4 high.
    list.items[1].transform = Mat4::from_scale_rotation_translation(
        Vec3::new(0.4, 4.0, 0.4),
        glam::Quat::IDENTITY,
        Vec3::new(0.0, 2.0, 0.0),
    );
    list.camera = Camera {
        position: Vec3::new(5.0, 4.2, 0.0),
        look_at: Vec3::new(0.0, 4.2, 0.0),
        fov_y_degrees: 30.0,
    };
    let above = |renderer: &mut TextureRenderer, list: &DrawList, height: f32| {
        pixel_at(renderer, list, Vec3::new(0.2, height, 0.0))
    };
    let sky = above(&mut renderer, &list, 4.45);
    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 1.0,
        ..Weather::default()
    };
    // At most 0.6 of 0.4 (0.24) stands on it: 0.45 over the top is sky.
    assert_eq!(
        above(&mut renderer, &list, 4.45),
        sky,
        "no tower of snow on the post"
    );
    // But some does: just over its top is snow, not sky.
    let cap = [4.03, 4.06, 4.09, 4.12, 4.16]
        .map(|height| above(&mut renderer, &list, height))
        .into_iter()
        .max_by_key(|pixel| pixel[..3].iter().copied().min())
        .unwrap();
    assert_ne!(cap, sky, "a cap of snow on the post");
}

/// A slab of snow's sides lean in, as a heap's do (`SNOW_CAP_LEAN`): seen
/// from the side against the sky, the snow on a block is as wide as the
/// block at its foot and narrower toward its top. Until 2026-12-14 its
/// sides stood upright, a block cut from a sheet (Paul: "snow accumulation
/// looks too rigid and sharp not like realistic snow with softer edges").
#[test]
fn a_slab_of_snows_sides_lean_in() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    const SIDE: usize = 256;
    let mut renderer = TextureRenderer::new(&device, &queue, SIDE as u32, SIDE as u32);
    let mut list = block_on_floor();
    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 1.0,
        ..Weather::default()
    };
    renderer.render(&list).unwrap();
    super::card_set::evidence(
        "snow-slab",
        &renderer.read_pixels(),
        SIDE as u32,
        SIDE as u32,
    );
    // From far off and level with the block's top (y 4), nearly without
    // perspective: a pixel is `unit` units.
    let level = 4.4;
    list.camera = Camera {
        position: Vec3::new(60.0, level, 0.0),
        look_at: Vec3::new(0.0, level, 0.0),
        fov_y_degrees: 6.0,
    };
    let unit = 2.0 * 60.0 * 3f32.to_radians().tan() / SIDE as f32;
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    super::card_set::evidence("snow-slab-side", &pixels, SIDE as u32, SIDE as u32);
    let sky = pixels[..4].to_vec();
    // How wide what stands against the sky is at world height `y`, in units.
    let wide = |y: f32| -> f32 {
        let row = (SIDE as f32 / 2.0 - (y - level) / unit) as usize;
        (0..SIDE)
            .filter(|x| pixels[(row * SIDE + x) * 4..][..4] != sky[..])
            .count() as f32
            * unit
    };
    // The slab's top: the highest row with snow over the block's middle.
    let top = (1..60)
        .map(|step| 4.0 + step as f32 * 0.02)
        .take_while(|&y| {
            let row = (SIDE as f32 / 2.0 - (y - level) / unit) as usize;
            pixels[(row * SIDE + SIDE / 2) * 4..][..4] != sky[..]
        })
        .last()
        .expect("snow on the block");
    let rise = top - 4.0;
    assert!(rise > 0.3, "a slab on the block: {rise}");
    let (foot, shoulder) = (wide(4.0 + 0.06), wide(4.0 + 0.7 * rise));
    assert!(
        (3.8..4.3).contains(&foot),
        "as wide as the block at its foot: {foot}"
    );
    assert!(
        shoulder < foot - 0.3 && shoulder > 2.0,
        "narrower toward its top: {shoulder} against {foot} (it rose {rise})"
    );
}

/// Two pickets in one model, as a fence is: thin posts at either end of a
/// unit box, each with a flat top and steep bevels down its two Z sides.
/// Seen in the mesh's own space the bevels don't face up; stretched as the
/// item is (8 by 2 by 8), they do.
struct BevelledPickets {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

impl BevelledPickets {
    fn new() -> Self {
        let mut mesh = Self {
            positions: Vec::new(),
            normals: Vec::new(),
            indices: Vec::new(),
        };
        let (half, top, shoulder, flat) = (0.02_f32, 0.5_f32, 0.46_f32, 0.012_f32);
        for x in [-0.45_f32, 0.45] {
            let (x0, x1) = (x - half, x + half);
            // The flat top, the bevels down to the shoulders, the four sides.
            mesh.quad([
                [x0, top, flat],
                [x1, top, flat],
                [x1, top, -flat],
                [x0, top, -flat],
            ]);
            mesh.quad([
                [x0, shoulder, half],
                [x1, shoulder, half],
                [x1, top, flat],
                [x0, top, flat],
            ]);
            mesh.quad([
                [x1, shoulder, -half],
                [x0, shoulder, -half],
                [x0, top, -flat],
                [x1, top, -flat],
            ]);
            mesh.quad([
                [x0, -0.5, half],
                [x1, -0.5, half],
                [x1, shoulder, half],
                [x0, shoulder, half],
            ]);
            mesh.quad([
                [x1, -0.5, -half],
                [x0, -0.5, -half],
                [x0, shoulder, -half],
                [x1, shoulder, -half],
            ]);
            mesh.quad([
                [x1, -0.5, half],
                [x1, -0.5, -half],
                [x1, top, -half],
                [x1, top, half],
            ]);
            mesh.quad([
                [x0, -0.5, -half],
                [x0, -0.5, half],
                [x0, top, half],
                [x0, top, -half],
            ]);
        }
        mesh
    }

    /// A flat quad, its corners counter-clockwise seen from outside.
    fn quad(&mut self, corners: [[f32; 3]; 4]) {
        let [a, b, c, _] = corners.map(Vec3::from);
        let normal = (b - a).cross(c - a).normalize();
        let first = self.positions.len() as u32;
        for corner in corners {
            self.positions.push(corner);
            self.normals.push(normal.to_array());
        }
        self.indices
            .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
}

impl MeshSource for BevelledPickets {
    fn key(&self) -> u64 {
        0x0B0C_5E11
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &[]
    }
    fn indices(&self) -> &[u32] {
        &self.indices
    }
}

/// Snow on a picket stands no higher than the picket is thin, even where
/// the model is stretched: the bevels under a picket's top don't face up
/// in the model's own space (where its ledges are found), but do on the
/// stretched item, and they take no snow. Until 2026-12-14 they rose by the
/// whole depth of the snow, a sliver a foot high over every picket of Paul's
/// Overgrown Street fence ("Snow does not stack up to a foot on a small
/// surface").
#[test]
fn snow_on_a_stretched_models_pickets_stays_as_thin_as_their_tops() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    const SIDE: usize = 256;
    let mut renderer = TextureRenderer::new(&device, &queue, SIDE as u32, SIDE as u32);
    let mut list = block_on_floor();
    // The model 8 by 2 by 8, standing on the floor: each picket 0.32 thick,
    // its top at y 2, its bevels dropping 0.32 over 0.064.
    list.items[1].shape = Shape::Mesh(std::sync::Arc::new(BevelledPickets::new()));
    list.items[1].transform = Mat4::from_scale_rotation_translation(
        Vec3::new(8.0, 2.0, 8.0),
        glam::Quat::IDENTITY,
        Vec3::new(0.0, 1.0, 0.0),
    );
    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 1.0,
        ..Weather::default()
    };
    // From far off along X and level with the pickets' tops, nearly
    // without perspective: a pixel is `unit` units.
    let level = 2.0;
    list.camera = Camera {
        position: Vec3::new(60.0, level, 0.0),
        look_at: Vec3::new(0.0, level, 0.0),
        fov_y_degrees: 6.0,
    };
    let unit = 2.0 * 60.0 * 3f32.to_radians().tan() / SIDE as f32;
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    super::card_set::evidence("snow-pickets-side", &pixels, SIDE as u32, SIDE as u32);
    let sky = pixels[..4].to_vec();
    // The highest row anything stands against the sky over the pickets.
    let highest = (0..SIDE)
        .find(|&row| (0..SIDE).any(|x| pixels[(row * SIDE + x) * 4..][..4] != sky[..]))
        .expect("the pickets against the sky");
    let over = (SIDE as f32 / 2.0 - highest as f32) * unit;
    assert!(
        over < 0.15,
        "the snow over the pickets stands no higher than a picket is thick (0.32), \
         and well under the snow's depth: {over} over the top"
    );
    assert!(over > -0.05, "the pickets' tops are in view: {over}");
}

/// The first snow doesn't change what a thing looks like under it: its own
/// texture stays until the slab has risen (`SNOW_CAP_WHOLE`). Until
/// 2026-12-14 a thing's maps were swapped for its average colour the moment
/// its corners rose at all, at a cover of 0.2, with no snow on it yet:
/// stones lying in sand turned one flat dark colour as snow began to fall
/// (Paul's Desert Homestead: "phantom rocks which appear when the snow
/// shows up").
#[test]
fn a_dusting_of_snow_leaves_a_things_own_texture_showing() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    let mut list = block_on_floor();
    list.items[1].material.base_color = [1.0; 3];
    list.items[1].material.base_color_texture = Some(Checker::texture(4747, 4));
    // Places on the block's top, a light or a dark square of the checker
    // under each.
    let places: Vec<Vec3> = (0..5)
        .flat_map(|x| {
            (0..5).map(move |z| Vec3::new(x as f32 * 0.7 - 1.4, 4.0, z as f32 * 0.7 - 1.4))
        })
        .collect();
    let mut top = |cover: f32| -> Vec<u32> {
        list.weather = Weather {
            snow: cover,
            snow_thickness: 1.0,
            ..Weather::default()
        };
        places
            .iter()
            .map(|&place| brightness(pixel_at(&mut renderer, &list, place)))
            .collect()
    };
    let (before, after) = (top(0.19), top(0.21));
    let spread = before.iter().max().unwrap() - before.iter().min().unwrap();
    assert!(spread > 60, "the checker shows on the top: {before:?}");
    let changed = before
        .iter()
        .zip(&after)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap();
    assert!(
        changed < spread / 4,
        "the top looks the same a little more snow on: {before:?} then {after:?}"
    );
}

#[test]
fn snow_lifts_nothing_under_shelter_and_draws_no_skirt_in_clear_weather() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    let (_, sky) = above_the_block(&mut renderer, &list);
    renderer.render(&list).unwrap();
    let clear_triangles = renderer.stats().triangles;
    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 1.0,
        ..Weather::default()
    };
    // The skirts are drawn, but aren't counted as the meshes' triangles.
    renderer.render(&list).unwrap();
    assert_eq!(renderer.stats().triangles, clear_triangles);

    // A roof over everything at y 30: the block's top is under it. The
    // field is 16 cells across so the block is more than 6 cells in from
    // its edge, where the near field fades into the far one (open here, as
    // there is none). Until 2026-12-25 it was 8 across, all of it that
    // edge: the block stood 45% in the open and took a slab.
    let size = 16;
    list.weather_field = Some(std::sync::Arc::new(crate::WeatherField {
        origin: [-80.0, -80.0],
        cell_size: 10.0,
        size,
        cells: vec![[30.0, 0.0, 0.0, 0.0]; (size * size) as usize],
        prints: None,
        far: None,
        shelter: None,
    }));
    let (sheltered, _) = above_the_block(&mut renderer, &list);
    assert_eq!(sheltered, sky, "no snow, no slab under a roof");
}

/// A mirror floor (as smooth as standing water) seen low across it, with a
/// weather field whose cells west of x = 0 are under a whole canopy and
/// east of it open: the mean brightness of the floor's left and right
/// thirds, low in the picture.
fn smooth_floor_half_under_a_crown(renderer: &mut TextureRenderer) -> (f32, f32) {
    let mut list = list_of(vec![DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(200.0, 1.0, 200.0),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, -0.5, 0.0),
        ),
        // A mirror, so all it shows is what it reflects.
        material: Material {
            base_color: [1.0; 3],
            roughness: 0.0,
            metalness: 1.0,
            ..Material::default()
        },
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    }]);
    list.camera = Camera {
        position: Vec3::new(0.0, 1.5, 12.0),
        look_at: Vec3::new(0.0, 0.0, -8.0),
        fov_y_degrees: 50.0,
    };
    list.sky = Sky::default();
    list.sky.environment_intensity = 1.0;
    list.sun.direction = Vec3::new(0.3, 1.0, 0.2).normalize();
    list.sun.intensity = 3.0;
    list.ambient.intensity = 0.0;
    list.shadows.enabled = false;
    // Rain's wetness: the weather field counts only while it's wet or
    // snowing.
    list.weather = Weather {
        wetness: 0.5,
        ..Weather::default()
    };
    let size = 64u32;
    let cells = (0..size * size)
        .map(|i| {
            let x = (i % size) as f32 - 32.0 + 0.5;
            [-1.0e9, if x < 0.0 { 0.45 } else { 0.0 }, 0.0, 0.0]
        })
        .collect();
    list.weather_field = Some(std::sync::Arc::new(crate::WeatherField {
        origin: [-32.0, -32.0],
        cell_size: 1.0,
        size,
        cells,
        prints: None,
        far: None,
        shelter: None,
    }));
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    let (w, h) = (64usize, 64usize);
    let mean = |from: usize, to: usize| {
        let mut sum = 0.0;
        let mut count = 0.0;
        for y in h * 6 / 10..h * 9 / 10 {
            for x in from..to {
                let p = &pixels[(y * w + x) * 4..];
                sum += (p[0] as f32 + p[1] as f32 + p[2] as f32) / 3.0;
                count += 1.0;
            }
        }
        sum / count
    };
    (mean(2, w / 3), mean(w * 2 / 3, w - 2))
}

#[test]
fn a_smooth_floor_under_crowns_mirrors_their_shade_and_not_the_open_sky() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    let (under, open) = smooth_floor_half_under_a_crown(&mut renderer);
    assert!(
        under < open * 0.6,
        "under the crowns {under}, in the open {open}: water among trees mirrored the open sky"
    );
}

/// A weather box `half_size` around `middle`, with these shares of the
/// world's wetness and snow inside it.
fn weather_box(middle: Vec3, half_size: Vec3, wetness: f32, snow: f32) -> crate::WeatherBox {
    crate::WeatherBox {
        to_box: Mat4::from_translation(middle).inverse(),
        half_size,
        blend: 1.0,
        wetness,
        snow,
    }
}

/// A box around the block and the air over it, clear of the floor's part
/// that [`OPEN_FLOOR`] is on.
fn box_over_the_block(wetness: f32, snow: f32) -> crate::WeatherBox {
    weather_box(
        Vec3::new(0.0, 4.0, 0.0),
        Vec3::new(3.5, 3.0, 3.5),
        wetness,
        snow,
    )
}

/// A place on the floor in the sun, out of every box the tests make. (The
/// floor is one wide block, and snow lifts a block by its corners, which
/// are far out in the open: don't look for shelter on it.)
const OPEN_FLOOR: Vec3 = Vec3::new(-2.0, 0.0, 6.0);

/// A roof at y = 12 over everything, as the sky-visibility field has it.
fn roof_over_everything() -> std::sync::Arc<crate::WeatherField> {
    let size = 16u32;
    std::sync::Arc::new(crate::WeatherField {
        origin: [-8.0, -8.0],
        cell_size: 1.0,
        size,
        cells: vec![[12.0, 0.0, 0.0, 0.0]; (size * size) as usize],
        prints: None,
        far: None,
        shelter: None,
    })
}

#[test]
fn a_weather_box_keeps_the_snow_off_what_is_in_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    let bare_top = pixel_at(&mut renderer, &list, TOP);
    let bare_floor = pixel_at(&mut renderer, &list, OPEN_FLOOR);

    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 0.5,
        ..Weather::default()
    };
    let snowy_top = pixel_at(&mut renderer, &list, TOP);
    assert!(brightness(snowy_top) > brightness(bare_top) + 150);

    // Under open sky, a box with no snow in it: the block's top is bare
    // again, and the floor outside it is as white as it was.
    list.weather_boxes = vec![box_over_the_block(1.0, 0.0)];
    assert_eq!(
        pixel_at(&mut renderer, &list, TOP),
        bare_top,
        "no snow lies in the box"
    );
    let floor = pixel_at(&mut renderer, &list, OPEN_FLOOR);
    assert!(
        brightness(floor) > brightness(bare_floor) + 100,
        "the floor outside the box is snowed on: {bare_floor:?} bare, {floor:?} now"
    );
}

#[test]
fn a_weather_box_puts_snow_back_under_a_roof() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    let bare_top = pixel_at(&mut renderer, &list, TOP);

    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 0.5,
        ..Weather::default()
    };
    list.weather_field = Some(roof_over_everything());
    assert_eq!(
        pixel_at(&mut renderer, &list, TOP),
        bare_top,
        "the roof keeps the block's top bare"
    );

    // An open-sided shed: the snow blows in under its roof.
    list.weather_boxes = vec![box_over_the_block(1.0, 1.0)];
    let top = pixel_at(&mut renderer, &list, TOP);
    assert!(
        brightness(top) > brightness(bare_top) + 150,
        "the box's snow lies under the roof: {bare_top:?} bare, {top:?} in the box"
    );
    // A box somewhere else changes nothing here.
    list.weather_boxes = vec![weather_box(
        Vec3::new(40.0, 4.0, 0.0),
        Vec3::splat(3.0),
        1.0,
        1.0,
    )];
    assert_eq!(
        pixel_at(&mut renderer, &list, TOP),
        bare_top,
        "outside a box the roof still shelters"
    );
}

#[test]
fn a_weather_box_keeps_what_is_in_it_dry() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    // Two places on the floor in the sun, either side of the block.
    let porch = Vec3::new(6.0, 0.0, -2.0);
    let dry_porch = pixel_at(&mut renderer, &list, porch);
    let dry_open = pixel_at(&mut renderer, &list, OPEN_FLOOR);

    list.weather = Weather {
        wetness: 1.0,
        ..Weather::default()
    };
    let wet_porch = pixel_at(&mut renderer, &list, porch);
    let wet_open = pixel_at(&mut renderer, &list, OPEN_FLOOR);
    assert!(
        brightness(wet_porch) < brightness(dry_porch)
            && brightness(wet_open) < brightness(dry_open),
        "wet, both are darker: {dry_porch:?} to {wet_porch:?}, {dry_open:?} to {wet_open:?}"
    );

    // A dry box over one of them.
    list.weather_boxes = vec![weather_box(porch, Vec3::new(2.0, 2.0, 2.0), 0.0, 0.0)];
    assert_eq!(
        pixel_at(&mut renderer, &list, porch),
        dry_porch,
        "the floor in the box is as it is dry"
    );
    assert_eq!(
        pixel_at(&mut renderer, &list, OPEN_FLOOR),
        wet_open,
        "the floor outside it is as wet as it was"
    );
}

#[test]
fn where_weather_boxes_overlap_the_later_one_wins() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    let bare_top = pixel_at(&mut renderer, &list, TOP);
    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 0.5,
        ..Weather::default()
    };
    let snowy_top = pixel_at(&mut renderer, &list, TOP);

    let (bare, snowy) = (box_over_the_block(0.0, 0.0), box_over_the_block(1.0, 1.0));
    list.weather_boxes = vec![bare, snowy];
    // Within a rounding step: the box sets a whole share of snow, while the
    // open's share is worked out from the sky (`weather_open_shares`), so
    // it can land a hair off 1 (as in
    // `the_frame_takes_the_nearest_weather_boxes_in_order_and_none_in_clear_weather`).
    let boxed_top = pixel_at(&mut renderer, &list, TOP);
    assert!(
        boxed_top
            .iter()
            .zip(snowy_top)
            .all(|(&got, want)| got.abs_diff(want) <= 1),
        "the later box's snow lies, as in the open: {boxed_top:?} against {snowy_top:?}"
    );
    list.weather_boxes = vec![snowy, bare];
    assert_eq!(
        pixel_at(&mut renderer, &list, TOP),
        bare_top,
        "the later box keeps it off"
    );
}

#[test]
fn a_weather_box_with_twice_the_snow_lifts_the_slab_twice_as_high() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    // The camera `above_the_block` uses, and the pixel a unit over the
    // block's far edge: over the slab a unit of snow leaves on it (0.7
    // deep), inside the one twice the snow does (1.4).
    let mut over_the_slab = |list: &DrawList| {
        let mut list = list.clone();
        list.camera = Camera {
            position: Vec3::new(14.0, 4.3, 0.0),
            look_at: Vec3::new(0.0, 4.3, 0.0),
            fov_y_degrees: 40.0,
        };
        pixel_at(&mut renderer, &list, Vec3::new(2.0, 5.0, 0.0))
    };
    let sky = over_the_slab(&list);
    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 1.0,
        ..Weather::default()
    };
    assert_eq!(over_the_slab(&list), sky, "a unit of snow ends below it");
    list.weather_boxes = vec![box_over_the_block(1.0, 1.0)];
    assert_eq!(over_the_slab(&list), sky, "and so does a box's whole share");

    list.weather_boxes = vec![box_over_the_block(1.0, 2.0)];
    let slab = over_the_slab(&list);
    assert!(
        slab[..3].iter().all(|&channel| channel > 90)
            && slab[1].abs_diff(slab[0]) < 12
            && slab[1].abs_diff(slab[2]) < 12,
        "twice the snow stands that high: {slab:?} (sky {sky:?})"
    );
}

/// Paul's porch steps (2026-12-14): under a porch roof the drift's partial
/// share lifted a slab on each step that was white only in patches, the
/// step's flat average colour between them and dark veins where they ended.
/// A slab that has risen is snow all over, thinner where the share is less.
#[test]
fn a_slab_under_a_partial_share_is_snow_all_over_not_patches() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    let mut list = block_on_floor();
    list.camera = Camera {
        position: Vec3::new(0.0, 14.0, 0.01),
        look_at: Vec3::new(0.0, 4.0, 0.0),
        fov_y_degrees: 30.0,
    };
    let top = |renderer: &mut TextureRenderer, list: &DrawList| -> Vec<u32> {
        renderer.render(list).unwrap();
        let pixels = renderer.read_pixels();
        let mut out = Vec::new();
        for y in 18..46usize {
            for x in 18..46usize {
                out.push(brightness(
                    pixels[(y * SIZE as usize + x) * 4..][..4]
                        .try_into()
                        .unwrap(),
                ));
            }
        }
        out
    };
    let bare = top(&mut renderer, &list);
    let bare_mean = bare.iter().sum::<u32>() / bare.len() as u32;
    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 0.5,
        ..Weather::default()
    };
    list.weather_boxes = vec![box_over_the_block(1.0, 0.5)];
    let half = top(&mut renderer, &list);
    let darkest = *half.iter().min().unwrap();
    assert!(
        darkest > bare_mean + 250,
        "every pixel of the slab's top is snow: darkest {darkest}, bare {bare_mean}"
    );
}

#[test]
fn the_frame_takes_the_nearest_weather_boxes_in_order_and_none_in_clear_weather() {
    let mut list = block_on_floor();
    list.camera.position = Vec3::new(0.0, 5.0, 0.0);
    // Ten boxes in a row along x, 100 units apart, each with its place in
    // the row as its wetness; the camera is inside the first.
    let row = |count: usize| -> Vec<crate::WeatherBox> {
        (0..count)
            .map(|place| {
                weather_box(
                    Vec3::new(place as f32 * 100.0, 0.0, 0.0),
                    Vec3::splat(10.0),
                    place as f32 * 0.1,
                    2.0,
                )
            })
            .collect()
    };
    list.weather_boxes = row(10);
    let graphics = EffectiveGraphics::default();
    let clear = frame_uniform(&list, 1.0, &graphics);
    assert_eq!(clear.precipitation[2], 0.0, "no weather, no boxes");
    // Within a rounding step: the crowns' share is worked out from the
    // open's (`climate_uniform`), so it can land a hair off 0.35.
    let expected = [1.0, 0.35, 0.0, 0.0];
    assert!(
        clear
            .climate
            .iter()
            .zip(expected)
            .all(|(got, want)| (got - want).abs() < 1e-6),
        "the snow's shares default to a whole share in the open, 0.35 under crowns: {:?}",
        clear.climate
    );

    list.weather.snow = 1.0;
    let frame = frame_uniform(&list, 1.0, &graphics);
    assert_eq!(frame.precipitation[2], crate::MAX_WEATHER_BOXES as f32);
    let wetness: Vec<f32> = frame.weather_boxes.iter().map(|b| b.values[0]).collect();
    let expected: Vec<f32> = (0..8).map(|place| place as f32 * 0.1).collect();
    assert_eq!(wetness, expected, "the eight nearest, in the list's order");
    assert_eq!(frame.weather_boxes[0].extent, [10.0, 10.0, 10.0, 1.0]);
    assert_eq!(frame.weather_boxes[0].values, [0.0, 2.0, 0.0, 0.0]);

    // From the far end of the row it's the last eight, still in order.
    list.camera.position = Vec3::new(900.0, 5.0, 0.0);
    let frame = frame_uniform(&list, 1.0, &graphics);
    let wetness: Vec<f32> = frame.weather_boxes.iter().map(|b| b.values[0]).collect();
    let expected: Vec<f32> = (2..10).map(|place| place as f32 * 0.1).collect();
    assert_eq!(wetness, expected);

    // Numbers that aren't finite never reach the shader: a box that has no
    // place is left out, and a share or fade that isn't a number counts as
    // none; shares are held to 2.
    let mut boxes = row(3);
    boxes[0].to_box = Mat4::from_translation(Vec3::new(f32::NAN, 0.0, 0.0));
    boxes[1].half_size = Vec3::new(f32::INFINITY, 1.0, 1.0);
    boxes[2].wetness = f32::NAN;
    boxes[2].snow = 9.0;
    boxes[2].blend = f32::NAN;
    list.weather_boxes = boxes;
    let frame = frame_uniform(&list, 1.0, &graphics);
    assert_eq!(frame.precipitation[2], 1.0);
    assert_eq!(frame.weather_boxes[0].values, [0.0, 2.0, 0.0, 0.0]);
    assert_eq!(frame.weather_boxes[0].extent, [10.0, 10.0, 10.0, 0.0]);
    assert!(
        bytemuck::bytes_of(&frame)
            .chunks_exact(4)
            .skip(std::mem::offset_of!(FrameUniform, weather_boxes) / 4)
            .all(|bytes| f32::from_le_bytes(bytes.try_into().unwrap()).is_finite())
    );
}

/// A field of open sky over the block (16 units a side, from -8), whose
/// four cells round the origin say prints are near, and a whole print map
/// (from -32) with a square pressed right through the snow in it: a unit a
/// side, round the origin. `fill` is how far prints have filled in: the
/// cells are stamped that much higher, so the square is a whole depth deep
/// whatever it is.
fn field_with_a_square_print(fill: f32, key: u64) -> crate::WeatherField {
    let size = 16u32;
    let mut cells = vec![[-1.0e9, 0.0, 0.0, 0.0]; (size * size) as usize];
    for (x, z) in [(7, 7), (8, 7), (7, 8), (8, 8)] {
        cells[(z * size + x) as usize][2] = 0.25;
    }
    let side = crate::WEATHER_PRINT_SIZE as usize;
    let per = crate::WEATHER_PRINT_CELLS_PER_STUD;
    let mut print = vec![0.0; side * side];
    let pressed = ((1.0 + fill) * crate::WEATHER_PRINT_LEVELS) as u32;
    for z in 0..side {
        for x in 0..side {
            let at = |cell: usize| (cell as f32 + 0.5) / per - 32.0;
            if at(x).abs() < 0.5 && at(z).abs() < 0.5 {
                print[z * side + x] = crate::WeatherPrintCells::pack(pressed, 0);
            }
        }
    }
    crate::WeatherField {
        origin: [-8.0, -8.0],
        cell_size: 1.0,
        size,
        cells,
        prints: Some(crate::WeatherPrints {
            fill,
            cells: std::sync::Arc::new(crate::WeatherPrintCells {
                key,
                version: 1,
                origin: [-32.0, -32.0],
                cells_per_stud: per,
                size: side as u32,
                cells: print,
                row_versions: vec![1; side],
            }),
        }),
        far: None,
        shelter: None,
    }
}

/// Trodden snow isn't moulded: a print's floor is lumpier than the
/// untrodden snow round it (collapsed unevenly, with loose clumps in it),
/// and a boot's print (the field's channel 3 says which way its sole
/// pointed) has a tread across it that a crate's print hasn't.
#[test]
fn trodden_snow_is_lumpy_and_a_boots_print_has_a_tread() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    list.weather = Weather {
        wetness: 0.0,
        snow: 1.0,
        snow_thickness: 0.5,
        ..Weather::default()
    };
    // Straight down onto the print's floor from five units.
    list.camera = Camera {
        position: Vec3::new(0.0, 9.5, 0.01),
        look_at: Vec3::new(0.0, 4.35, 0.0),
        fov_y_degrees: 10.0,
    };
    // The spread of brightness over the middle of the picture (the
    // print's floor), as a standard deviation.
    let mut spread = |field: crate::WeatherField| {
        list.weather_field = Some(std::sync::Arc::new(field));
        renderer.render(&list).unwrap();
        let pixels = renderer.read_pixels();
        let side = SIZE as usize;
        let values: Vec<f32> = (0..side * side)
            .filter(|i| (i % side).abs_diff(side / 2) < 14 && (i / side).abs_diff(side / 2) < 14)
            .map(|i| brightness(pixels[i * 4..][..4].try_into().unwrap()) as f32)
            .collect();
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        (values.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / values.len() as f32).sqrt()
    };
    let mut blank = field_with_a_square_print(0.0, 1);
    blank.prints = None;
    for cell in &mut blank.cells {
        cell[2] = 0.0;
    }
    let untrodden = spread(blank);
    let crate_print = spread(field_with_a_square_print(0.0, 2));
    // The sole pointed toward +X (code 1: no turn).
    let mut boot = field_with_a_square_print(0.0, 3);
    for (x, z) in [(7, 7), (8, 7), (7, 8), (8, 8)] {
        boot.cells[z * 16 + x][3] = 16384.0;
    }
    let boot_print = spread(boot);
    eprintln!("spread: untrodden {untrodden}, crate {crate_print}, boot {boot_print}");
    assert!(
        crate_print > untrodden * 1.15,
        "a print's floor is lumpier than untrodden snow: {crate_print} against {untrodden}"
    );
    assert!(
        boot_print > crate_print * 1.3,
        "a boot's print has a tread: {boot_print} against {crate_print}"
    );
}

#[test]
fn a_print_shows_as_its_own_shape_and_not_a_quarter_stud_outside_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    list.weather = Weather {
        wetness: 0.0,
        snow: 1.0,
        snow_thickness: 0.5,
        ..Weather::default()
    };
    // Looking down on the block's top from close by: a pixel is about a
    // twentieth of a unit. The snow stands 0.35 on it.
    list.camera = Camera {
        position: Vec3::new(0.0, 9.5, 0.6),
        look_at: Vec3::new(0.0, 4.35, 0.0),
        fov_y_degrees: 30.0,
    };
    let on_top = |x: f32, z: f32| Vec3::new(x, 4.35, z);
    // Inside the square, on its east and west walls, and a quarter unit
    // outside it on each side.
    let places = [
        on_top(0.0, 0.0),
        on_top(0.5, 0.0),
        on_top(-0.5, 0.0),
        on_top(0.75, 0.0),
        on_top(-0.75, 0.0),
        on_top(0.0, 0.75),
        on_top(0.0, -0.75),
        // More of its floor: lumpy and strewn with clumps, it's packed
        // snow on average, not at every point.
        on_top(0.2, 0.2),
        on_top(-0.2, 0.2),
        on_top(0.2, -0.2),
        on_top(-0.2, -0.2),
    ];
    let mut look = |list: &DrawList| places.map(|place| pixel_at(&mut renderer, list, place));
    let floor = |pixels: &[[u8; 4]; 11]| {
        let mut sum = [0u32; 3];
        for pixel in [0, 7, 8, 9, 10].map(|i| pixels[i]) {
            for c in 0..3 {
                sum[c] += u32::from(pixel[c]);
            }
        }
        sum.map(|c| (c / 5) as u8)
    };

    // Untrodden: the same field, with nothing pressed.
    let mut blank = field_with_a_square_print(0.0, 1);
    blank.prints = None;
    for cell in &mut blank.cells {
        cell[2] = 0.0;
    }
    list.weather_field = Some(std::sync::Arc::new(blank));
    let untrodden = look(&list);

    for fill in [0.0, 0.25] {
        list.weather_field = Some(std::sync::Arc::new(field_with_a_square_print(fill, 2)));
        let printed = look(&list);
        // Its floor is packed snow: darker, and bluer.
        let blue = |pixel: [u8; 3]| i32::from(pixel[2]) - i32::from(pixel[0]);
        let (pressed, open) = (floor(&printed), floor(&untrodden));
        let lit = |pixel: [u8; 3]| brightness([pixel[0], pixel[1], pixel[2], 255]);
        // (Less than a smooth floor would be: loose clumps of fresh snow
        // lie in it.)
        assert!(
            lit(pressed) + 12 < lit(open),
            "floor {pressed:?}, untrodden {open:?}"
        );
        assert!(blue(pressed) > blue(open), "{pressed:?}");
        // Its walls tip the snow: the sun is in the west (-X), so the east
        // wall, which faces it, is lit and the west wall is in its own shade.
        assert!(
            brightness(printed[1]) > brightness(printed[2]) + 40,
            "east wall {:?}, west wall {:?}",
            printed[1],
            printed[2]
        );
        assert!(brightness(printed[2]) + 20 < brightness(untrodden[2]));
        // A quarter of a unit outside it the snow is as it was. (The field's
        // one-unit cells say a print is near all the way out there.)
        for outside in 3..7 {
            let (was, is) = (untrodden[outside], printed[outside]);
            assert!(
                (0..3).all(|c| was[c].abs_diff(is[c]) <= 1),
                "{:?} beside the print, {:?} untrodden",
                is,
                was
            );
        }
    }

    // Filled in by a whole depth, nothing shows.
    list.weather_field = Some(std::sync::Arc::new(field_with_a_square_print(0.0, 3)));
    if let Some(field) = &mut list.weather_field
        && let Some(prints) = &mut std::sync::Arc::make_mut(field).prints
    {
        prints.fill = 1.0;
    }
    let filled = look(&list);
    assert!(brightness(filled[0]).abs_diff(brightness(untrodden[0])) <= 3);

    // Without the print map the field's cell is all there is: the old,
    // one-unit prints, which darken the snow a quarter unit outside too.
    let mut coarse = field_with_a_square_print(0.0, 4);
    coarse.prints = None;
    list.weather_field = Some(std::sync::Arc::new(coarse));
    let old = look(&list);
    assert!(brightness(old[3]) < brightness(untrodden[3]));
}

#[test]
fn the_print_map_is_uploaded_only_when_it_changes() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 0.5,
        ..Weather::default()
    };
    let side = u64::from(crate::WEATHER_PRINT_SIZE);
    let (row, whole) = (side * 4, side * side * 4);
    let field = field_with_a_square_print(0.0, 7);
    list.weather_field = Some(std::sync::Arc::new(field.clone()));
    renderer.render(&list).unwrap();
    assert_eq!(renderer.scene.weather_print_bytes, whole, "all of it, once");

    // The same cells again, and filled in further: nothing is written.
    renderer.render(&list).unwrap();
    let mut filling = field.clone();
    filling.prints.as_mut().unwrap().fill = 0.4;
    list.weather_field = Some(std::sync::Arc::new(filling));
    renderer.render(&list).unwrap();
    assert_eq!(renderer.scene.weather_print_bytes, whole);

    // Three rows change, two of them together: those are written.
    let mut pressed = field.clone();
    {
        let cells = std::sync::Arc::make_mut(&mut pressed.prints.as_mut().unwrap().cells);
        cells.version = 2;
        for changed in [100, 101, 300] {
            cells.row_versions[changed] = 2;
        }
    }
    list.weather_field = Some(std::sync::Arc::new(pressed.clone()));
    renderer.render(&list).unwrap();
    assert_eq!(renderer.scene.weather_print_bytes, whole + 3 * row);
    renderer.render(&list).unwrap();
    assert_eq!(renderer.scene.weather_print_bytes, whole + 3 * row);

    // Another map (another host's, or after a reset) is written whole, and
    // so is this one after a frame with none.
    list.weather_field = Some(std::sync::Arc::new(field_with_a_square_print(0.0, 8)));
    renderer.render(&list).unwrap();
    assert_eq!(renderer.scene.weather_print_bytes, 2 * whole + 3 * row);
    let mut none = field.clone();
    none.prints = None;
    list.weather_field = Some(std::sync::Arc::new(none));
    renderer.render(&list).unwrap();
    list.weather_field = Some(std::sync::Arc::new(field_with_a_square_print(0.0, 8)));
    renderer.render(&list).unwrap();
    assert_eq!(renderer.scene.weather_print_bytes, 3 * whole + 3 * row);

    // Clear weather writes nothing, whatever the field holds.
    list.weather = Weather::default();
    list.weather_field = Some(std::sync::Arc::new(field_with_a_square_print(0.0, 9)));
    renderer.render(&list).unwrap();
    assert_eq!(renderer.scene.weather_print_bytes, 3 * whole + 3 * row);
}

/// Run with `cargo test -p axcenity-render print_map_upload_cost -- --ignored
/// --nocapture`: the time the renderer takes to hand the print map's changed
/// rows to the GPU's queue (the copy into wgpu's staging buffer; the GPU's
/// own copy at the frame's submit isn't timed apart from the frame), when
/// all of it changed, when a print's rows did, and when nothing did.
#[test]
#[ignore = "a measurement, not a check"]
fn print_map_upload_cost() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 0.5,
        ..Weather::default()
    };
    let mut field = field_with_a_square_print(0.0, 20);
    list.weather_field = Some(std::sync::Arc::new(field.clone()));
    renderer.render(&list).unwrap();
    let frames = 200u64;
    let all = crate::WEATHER_PRINT_SIZE as usize;
    // How many rows change each frame.
    for rows in [all, 64, 16, 0, all, 64, 16, 0] {
        let mut spent = std::time::Duration::ZERO;
        let before = renderer.scene.weather_print_bytes;
        for _ in 0..frames {
            let cells = std::sync::Arc::make_mut(&mut field.prints.as_mut().unwrap().cells);
            if rows > 0 {
                cells.version += 1;
                let version = cells.version;
                cells.row_versions[..rows].fill(version);
            }
            let started = web_time::Instant::now();
            renderer
                .scene
                .upload_weather_prints(cells, field.cells.len());
            spent += started.elapsed();
            // The frame submits what was written (and finds nothing more
            // to write: it's given the same cells).
            list.weather_field = Some(std::sync::Arc::new(field.clone()));
            renderer.render(&list).unwrap();
        }
        println!(
            "{rows} rows a frame: {:.1} us a frame, {:.1} KiB written a frame",
            spent.as_secs_f64() * 1e6 / frames as f64,
            (renderer.scene.weather_print_bytes - before) as f64 / frames as f64 / 1024.0
        );
    }
}

#[test]
fn lightning_flashes_light_the_open_and_throw_the_suns_shadows() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    // The floor in the open, and in the block's shadow (the sun is behind
    // the block, so its shadow falls toward the camera).
    let open = Vec3::new(7.0, 0.0, -1.0);
    let shaded = Vec3::new(3.0, 0.0, 3.0);
    let look = |renderer: &mut TextureRenderer, list: &DrawList| {
        (
            brightness(pixel_at(renderer, list, open)),
            brightness(pixel_at(renderer, list, shaded)),
        )
    };
    let (calm_open, calm_shaded) = look(&mut renderer, &list);
    assert!(calm_shaded < calm_open, "the block shades the floor");

    // None by default, whatever the time.
    for time in [0.0, 1.3, 7.7] {
        list.time = time;
        assert_eq!(look(&mut renderer, &list), (calm_open, calm_shaded));
    }

    // A flash in every beat: over ten seconds some frames are lit by one
    // and some fall between two.
    list.weather = Weather {
        lightning: 1.0,
        ..Weather::default()
    };
    let (mut brightest, mut its_shadow, mut dark_frames) = (0, 0, 0);
    for step in 0..200 {
        list.time = step as f32 * 0.05;
        let (lit, shadow) = look(&mut renderer, &list);
        assert!(lit + 2 >= calm_open, "a flash only adds light");
        if lit <= calm_open + 2 {
            dark_frames += 1;
        }
        if lit > brightest {
            (brightest, its_shadow) = (lit, shadow);
        }
    }
    assert!(
        brightest > calm_open + 40,
        "a flash lights the open floor: {calm_open} calm, {brightest} at its brightest"
    );
    assert!(
        dark_frames > 40,
        "{dark_frames} of 200 frames between flashes"
    );
    // The stroke's light is shadowed as the sun's is: the shaded floor
    // gains only the cloud's share of it.
    let (gain, shadow_gain) = (
        brightest - calm_open,
        its_shadow.saturating_sub(calm_shaded),
    );
    assert!(
        shadow_gain * 3 < gain * 2,
        "the open floor gained {gain}, the block's shadow {shadow_gain}"
    );
}

#[test]
fn wind_drives_snow_onto_the_wall_that_faces_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = block_on_floor();
    let bare = pixel_at(&mut renderer, &list, WALL);
    list.weather = Weather {
        snow: 1.0,
        ..Weather::default()
    };
    let whiteness = |pixel: [u8; 4]| i32::from(pixel[0]) - i32::from(pixel[1]);
    // In still air the +X wall is bare (as
    // `snow_whitens_the_tops_of_things_but_not_their_walls` checks); a gale
    // from +X plasters it, and one from -X, which it's in the lee of, doesn't.
    list.wind = Vec3::new(-25.0, 0.0, 0.0);
    let windward = pixel_at(&mut renderer, &list, WALL);
    assert!(
        whiteness(windward) > whiteness(bare) + 12,
        "{bare:?} bare, {windward:?} facing a gale"
    );
    list.wind = Vec3::new(25.0, 0.0, 0.0);
    // Within a level or two, as in `snow_whitens_the_tops_of_things_but_not_their_walls`.
    let lee = pixel_at(&mut renderer, &list, WALL);
    assert!(
        lee.iter().zip(bare).all(|(&a, b)| a.abs_diff(b) <= 2),
        "the lee wall stays bare: {lee:?} vs {bare:?}"
    );
}

/// Run with `cargo test -p axcenity-render --release weather_looks_cost --
/// --ignored --nocapture`: the GPU's time for a 1920 × 1080 frame of blocks on
/// a floor under each of the weather's looks, against the same frame in clear
/// weather: an overcast (the sky's light greyed), a storm, a storm with
/// lightning (the mean and the slowest frame, since a flash lights a few
/// frames in a hundred), snow in still air and snow in a gale.
#[test]
#[ignore = "a measurement, not a check"]
fn weather_looks_cost() {
    let Some((adapter, device, queue)) = timed_device() else {
        return;
    };
    let mut list = blocks_for_cost();

    let overcast = crate::Clouds {
        cover: 0.9,
        density: 0.7,
        ..crate::Clouds::default()
    };
    let storm = Weather {
        wetness: 1.0,
        rain: 1.0,
        ..Weather::default()
    };
    let snow = Weather {
        snow: 1.0,
        snow_thickness: 0.5,
        snowfall: 0.6,
        ..Weather::default()
    };
    let gale = Vec3::new(20.0, 0.0, -8.0);
    let looks: [(&str, crate::Clouds, Weather, Vec3); 6] = [
        (
            "clear",
            crate::Clouds::default(),
            Weather::default(),
            Vec3::ZERO,
        ),
        ("overcast", overcast, Weather::default(), Vec3::ZERO),
        ("storm", overcast, storm, gale),
        (
            "storm with lightning",
            overcast,
            Weather {
                lightning: 1.0,
                ..storm
            },
            gale,
        ),
        ("snow, still air", overcast, snow, Vec3::ZERO),
        ("snow in a gale", overcast, snow, gale),
    ];
    println!("{}", adapter.get_info().name);
    println!("look                    median ms   mean ms   slowest ms");
    for (name, clouds, weather, wind) in looks {
        list.clouds = clouds;
        list.weather = weather;
        list.wind = wind;
        let (median, mean, slowest) = gpu_frame_times(&device, &queue, &mut list);
        println!("{name:<22}  {median:>9.3}  {mean:>8.3}  {slowest:>11.3}");
    }
}

/// A device that times its passes, or `None` (and why) on a machine without.
fn timed_device() -> Option<(wgpu::Adapter, wgpu::Device, wgpu::Queue)> {
    let instance = crate::adapters::instance();
    let Ok(adapter) = pollster::block_on(crate::adapters::adapter(&instance, None)) else {
        eprintln!("skipped: no graphics adapter on this machine");
        return None;
    };
    if !adapter.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
        eprintln!("skipped: the adapter has no timestamps");
        return None;
    }
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_features: wgpu::Features::TIMESTAMP_QUERY,
        ..Default::default()
    }))
    .unwrap();
    Some((adapter, device, queue))
}

/// The cost tests' frame: a thousand blocks on a 400-unit floor under a
/// sun, with shadows and post-processing.
fn blocks_for_cost() -> DrawList {
    let mut items = vec![DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(400.0, 1.0, 400.0),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, -0.5, 0.0),
        ),
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    }];
    for x in -16..16_i32 {
        for z in 0..32 {
            let height = 1.0 + (x * 7 + z * 3).rem_euclid(5) as f32;
            items.push(DrawItem {
                transform: Mat4::from_scale_rotation_translation(
                    Vec3::new(2.0, height, 2.0),
                    glam::Quat::IDENTITY,
                    Vec3::new(x as f32 * 3.0, height * 0.5, -z as f32 * 3.0),
                ),
                ..item(Shape::Block, Vec3::ZERO, 1.0)
            });
        }
    }
    let mut list = list_of(items);
    list.camera = Camera {
        position: Vec3::new(0.0, 7.0, 14.0),
        look_at: Vec3::new(0.0, 2.0, -30.0),
        fov_y_degrees: 60.0,
    };
    list.sky = crate::Sky::default();
    list.shadows.enabled = true;
    list.post.enabled = true;
    list.sun.direction = Vec3::new(-5.0, 9.0, 4.0).normalize();
    list.ambient.intensity = 0.3;
    list
}

/// The median, mean and slowest in a hundred of `list`'s GPU frame times
/// at 1920 × 1080, in ms, past 30 frames to settle.
fn gpu_frame_times(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    list: &mut DrawList,
) -> (f64, f64, f64) {
    let mut renderer = TextureRenderer::new(device, queue, 1920, 1080);
    let mut frames = Vec::new();
    for frame in 0..330 {
        list.time = frame as f32 / 30.0;
        renderer.render(list).unwrap();
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        if let (true, Some(gpu)) = (frame >= 30, renderer.stats().gpu_time) {
            frames.push(gpu.as_secs_f64() * 1000.0);
        }
    }
    frames.sort_by(f64::total_cmp);
    let mean = frames.iter().sum::<f64>() / frames.len().max(1) as f64;
    (
        frames[frames.len() / 2],
        mean,
        frames[frames.len() * 99 / 100],
    )
}

/// Run with `cargo test -p axcenity-render --release sky_occlusion_cost --
/// --ignored --nocapture`: the GPU's time for [`weather_looks_cost`]'s clear
/// frame without a weather field (as before sky occlusion, or with
/// Lighting's `SkyOcclusion` off) against the same with the field that
/// clear weather now keeps and sky occlusion reading it, a roof over every
/// third block.
#[test]
#[ignore = "a measurement, not a check"]
fn sky_occlusion_cost() {
    let Some((adapter, device, queue)) = timed_device() else {
        return;
    };
    let mut list = blocks_for_cost();
    let size = 64u32;
    let origin = [-32.0, -48.0];
    let cells = (0..size * size)
        .map(|index| {
            let (x, z) = ((index % size) as i32, (index / size) as i32);
            let roofed = (x / 3 + z / 3) % 3 == 0;
            [if roofed { 6.0 } else { 0.0 }, 0.0, 0.0, 0.0]
        })
        .collect();
    let field = std::sync::Arc::new(crate::WeatherField {
        origin,
        cell_size: 1.0,
        size,
        cells,
        prints: None,
        far: None,
        shelter: None,
    });
    println!("{}", adapter.get_info().name);
    println!("frame                   median ms   mean ms   slowest ms");
    for (name, occlusion, field) in [
        ("no field", 0.0, None),
        ("field, occlusion off", 0.0, Some(field.clone())),
        ("field, occlusion on", 1.0, Some(field)),
    ] {
        list.ambient.sky_occlusion = occlusion;
        list.weather_field = field;
        let (median, mean, slowest) = gpu_frame_times(&device, &queue, &mut list);
        println!("{name:<22}  {median:>9.3}  {mean:>8.3}  {slowest:>11.3}");
    }
}

/// A unit cube with each face's own corners and normals (a caller's mesh,
/// faceted, so every edge needs a skirt under snow).
struct FacetedCube;

impl FacetedCube {
    fn corners() -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>) {
        let mut positions = Vec::new();
        let mut normals = Vec::new();
        let mut indices = Vec::new();
        for axis in 0..3 {
            for side in [-1.0f32, 1.0] {
                let mut normal = [0.0; 3];
                normal[axis] = side;
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                let first = positions.len() as u32;
                for (a, b) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                    let mut p = [0.0; 3];
                    p[axis] = 0.5 * side;
                    p[u] = a;
                    p[v] = b;
                    positions.push(p);
                    normals.push(normal);
                }
                let quad = if side > 0.0 {
                    [0, 1, 2, 0, 2, 3]
                } else {
                    [0, 2, 1, 0, 3, 2]
                };
                indices.extend(quad.iter().map(|i| first + i));
            }
        }
        (positions, normals, indices)
    }
}

/// The cube's positions, normals, indices and texture coordinates.
type CubeCorners = (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>, Vec<[f32; 2]>);

static FACETED_CUBE: std::sync::LazyLock<CubeCorners> = std::sync::LazyLock::new(|| {
    let (positions, normals, indices) = FacetedCube::corners();
    let uvs = vec![[0.0; 2]; positions.len()];
    (positions, normals, indices, uvs)
});

impl MeshSource for FacetedCube {
    fn key(&self) -> u64 {
        0xfac_e7ed
    }
    fn positions(&self) -> &[[f32; 3]] {
        &FACETED_CUBE.0
    }
    fn normals(&self) -> &[[f32; 3]] {
        &FACETED_CUBE.1
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &FACETED_CUBE.3
    }
    fn indices(&self) -> &[u32] {
        &FACETED_CUBE.2
    }
}

#[test]
fn a_shown_renderer_adds_a_meshs_snow_skirt_a_few_frames_later() {
    // A window's renderer makes a caller's mesh's skirt on a worker (for a
    // big mesh it took tens of milliseconds of the frame that first drew
    // it), and the slab's sides come in a few frames later, as an offline
    // renderer draws them at once.
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = block_on_floor();
    list.items[1].shape = Shape::Mesh(Arc::new(FacetedCube));
    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 1.0,
        ..Weather::default()
    };
    let mut offline = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let (slab, clear) = above_the_block(&mut offline, &list);
    assert_ne!(
        slab, clear,
        "the offline renderer draws the slab's side at once"
    );
    let mut shown = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    shown.set_one_frame_ahead(true);
    let arrived = (0..120).find(|_| above_the_block(&mut shown, &list).0 == slab);
    assert!(arrived.is_some(), "the skirt never came");
}

/// Black on the left half, white on the right (an ambient occlusion map
/// with a crack down one half), 64 texels square so its mips keep the two
/// halves apart.
struct Halves(Vec<u8>);

impl Halves {
    fn new() -> Self {
        Self(
            (0..64 * 64)
                .flat_map(|i| {
                    let shade = if i % 64 < 32 { 0 } else { 255 };
                    [shade, shade, shade, 255]
                })
                .collect(),
        )
    }
}

impl crate::TextureSource for Halves {
    fn key(&self) -> u64 {
        0x4a11_7e55
    }
    fn size(&self) -> (u32, u32) {
        (64, 64)
    }
    fn rgba(&self) -> &[u8] {
        &self.0
    }
}

/// A black, rough floor whose ambient occlusion map is dark across one
/// half, under a sky bright at the horizon and dark overhead, seen low and
/// along it, so a smooth floor mirrors the bright horizon and a rough one
/// the sky's average.
fn floor_with_a_crack(wetness: f32) -> DrawList {
    let mut material = Material {
        base_color: [0.0; 3],
        roughness: 0.85,
        ..Material::default()
    };
    material.maps.occlusion = Some(crate::ChannelMap {
        texture: Arc::new(Halves::new()),
        channel: crate::Channel::Red,
        invert: false,
    });
    material.maps.occlusion_strength = 1.0;
    // A square lying flat, its texture once across it: the crack is the
    // half toward -X.
    let floor = DrawItem {
        shape: Shape::Mesh(Arc::new(Square)),
        transform: Mat4::from_scale_rotation_translation(
            Vec3::splat(40.0),
            glam::Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2),
            Vec3::ZERO,
        ),
        material,
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    let mut list = list_of(vec![floor]);
    list.sky = Sky {
        top_color: [0.05; 3],
        horizon_color: [1.0; 3],
        ground_color: [0.05; 3],
        environment_intensity: 1.0,
        image: None,
        ..Sky::default()
    };
    list.camera = Camera {
        position: Vec3::new(0.0, 5.0, 12.0),
        look_at: Vec3::new(0.0, 0.0, 0.0),
        fov_y_degrees: 70.0,
    };
    list.sun.intensity = 0.0;
    list.ambient.intensity = 0.0;
    list.weather = Weather {
        wetness,
        snow: 0.0,
        ..Weather::default()
    };
    list
}

#[test]
fn water_gathers_in_a_surfaces_cracks_first_and_they_shine_where_the_rest_has_a_sheen() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    let linear = |p: [u8; 4]| {
        let rgb = linear_color([p[0], p[1], p[2]].map(|c| f32::from(c) / 255.0));
        rgb.x + rgb.y + rgb.z
    };
    let (left, right) = (Vec3::new(-6.0, 0.0, 2.0), Vec3::new(6.0, 0.0, 2.0));
    let mut seen = Vec::new();
    // Soaked: the floor is rough (0.85), and a rough, porous surface
    // soaks the water up and gathers it only in its deepest cracks, and
    // only once soaked (`WET_GATHER_SPREAD`, since 2026-12-25). At half
    // wetness its crack held none.
    for wetness in [0.0, 1.0] {
        let list = floor_with_a_crack(wetness);
        seen.push([
            linear(settled_pixel_at(&mut renderer, &list, left)),
            linear(settled_pixel_at(&mut renderer, &list, right)),
        ]);
    }
    let [dry, wet] = [seen[0], seen[1]];
    let (crack, raised) = (0, 1);
    assert!(
        dry[crack] < dry[raised] * 0.5,
        "the crack is dark dry: {dry:?}"
    );
    let gain = |side: usize| wet[side] / dry[side].max(1e-4);
    assert!(
        gain(crack) > gain(raised) * 1.5,
        "the crack's water shines more than the raised half's film: dry {dry:?}, wet {wet:?}"
    );
    assert!(
        gain(raised) > 1.0,
        "the raised half has a sheen: dry {dry:?}, wet {wet:?}"
    );
}

#[test]
fn no_wet_pixel_is_brighter_than_the_sky_it_mirrors() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut list = floor_with_a_crack(1.0);
    // Looking out over it, the sky in the frame's top half.
    list.camera.look_at = Vec3::new(0.0, 5.0, 0.0);
    for _ in 0..3 {
        renderer.render(&list).unwrap();
    }
    let pixels = renderer.read_pixels();
    let rows: Vec<&[u8]> = pixels.chunks(SIZE as usize * 4).collect();
    let brightest = |rows: &[&[u8]]| {
        rows.iter()
            .flat_map(|row| row.chunks(4))
            .map(|p| brightness([p[0], p[1], p[2], 255]))
            .max()
            .unwrap()
    };
    let half = SIZE as usize / 2;
    let sky = brightest(&rows[..half]);
    let floor = brightest(&rows[half + 2..]);
    assert!(sky > 300, "the horizon is bright: {sky}");
    assert!(floor <= sky, "floor {floor}, sky {sky}");
}

#[test]
fn wet_ground_with_no_snow_cover_has_no_snow_on_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    // A dark floor lit evenly, so nothing but the surface's own colour
    // shows, and snow would show plainly.
    let mut list = block_on_floor();
    list.items[0].material.base_color = [0.05; 3];
    list.sun.intensity = 0.0;
    list.ambient.intensity = 1.0;
    renderer.render(&list).unwrap();
    let dry = renderer.read_pixels();
    for wetness in [0.1, 0.5] {
        list.weather = Weather {
            wetness,
            snow: 0.0,
            ..Weather::default()
        };
        renderer.render(&list).unwrap();
        let wet = renderer.read_pixels();
        // Snow's ragged edge used to lie white patches over level ground
        // whenever any weather was on (a grey floor turned near white).
        // Wet, the far floor seen at a glancing angle has a sheen of the
        // flat light, a little brighter than dry, never as white as snow.
        // The near half of the frame, seen from above.
        let near = (SIZE * SIZE * 2) as usize;
        let whiter = dry[near..]
            .chunks(4)
            .zip(wet[near..].chunks(4))
            .filter(|(d, w)| {
                brightness([w[0], w[1], w[2], 255]) > brightness([d[0], d[1], d[2], 255]) + 45
            })
            .count();
        assert_eq!(
            whiter, 0,
            "at wetness {wetness}, {whiter} pixels whiter than dry"
        );
    }
}

/// Flat terrain ground from -4 to 4 units on X and Z, its corners an eighth
/// of a unit apart, all marked as split over trodden snow (tangent `w` 2,
/// scene `weather/trodden.rs`) or none of them (`w` 1).
struct FineGround {
    key: u64,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    tangents: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl FineGround {
    fn new(key: u64, fine: bool) -> Self {
        let n = 64u32;
        let mut ground = FineGround {
            key,
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            tangents: Vec::new(),
            indices: Vec::new(),
        };
        for z in 0..=n {
            for x in 0..=n {
                let at = |i: u32| i as f32 / n as f32 * 8.0 - 4.0;
                ground.positions.push([at(x), 0.0, at(z)]);
                ground.normals.push([0.0, 1.0, 0.0]);
                ground.uvs.push([x as f32 / n as f32, z as f32 / n as f32]);
                ground.tangents.push(if fine {
                    [0.0, 0.0, 0.0, 2.0]
                } else {
                    [1.0, 0.0, 0.0, 1.0]
                });
            }
        }
        let at = |x: u32, z: u32| z * (n + 1) + x;
        for z in 0..n {
            for x in 0..n {
                let (a, b, c, d) = (at(x, z), at(x, z + 1), at(x + 1, z), at(x + 1, z + 1));
                ground.indices.extend_from_slice(&[a, b, c, b, d, c]);
            }
        }
        ground
    }
}

impl MeshSource for FineGround {
    fn key(&self) -> u64 {
        self.key
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &self.uvs
    }
    fn tangents(&self) -> &[[f32; 4]] {
        &self.tangents
    }
    fn indices(&self) -> &[u32] {
        &self.indices
    }
}

/// Paul (2026-12-06): "the snow should conform around the moving
/// character". Terrain split small over trodden snow is pressed into the
/// print's own shape, so a print is a real hole: a red post standing in a
/// unit-wide print is seen down to a fifth of a unit over the ground,
/// where the same ground unsplit (pressed by its unit's average only)
/// covers it with half a unit of snow.
#[test]
fn split_terrain_is_pressed_into_the_prints_shape() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let ground = |fine: bool| {
        let layers = Arc::new(crate::TerrainLayers {
            id: 91,
            key: 91,
            layers: vec![crate::TerrainLayer {
                color: [0.33, 0.27, 0.19],
                ..terrain::tests::layer()
            }],
            view: crate::TerrainView::Shaded,
            height_range: [0.0, 1.0],
            grid_origin: [-4.0, -4.0],
            grid_cell: [8.0, 8.0],
            on_mesh: false,
            aging: Vec::new(),
            shore: None,
        });
        DrawItem {
            shape: Shape::Mesh(Arc::new(FineGround::new(
                if fine { 9102 } else { 9101 },
                fine,
            ))),
            transform: Mat4::IDENTITY,
            material: Material {
                terrain: Some(crate::TerrainSurface {
                    layers,
                    weights: [
                        Arc::new(Weights(9111, [255, 0, 0, 0])),
                        Arc::new(Weights(9112, [0; 4])),
                    ],
                    ground: None,
                }),
                ..Material::default()
            },
            ..item(Shape::Block, Vec3::ZERO, 1.0)
        }
    };
    let post = DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(0.3, 2.0, 0.3),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, 1.0, 0.0),
        ),
        material: Material {
            base_color: [0.9, 0.04, 0.04],
            ..Material::default()
        },
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    // On the post's +X face a fifth of a unit up, seen from 60° over the
    // level: the line of sight meets the snow's untrodden height (half a
    // unit) a third of a unit out, inside the print.
    let target = Vec3::new(0.15, 0.2, 0.0);
    let look = |fine: bool, renderer: &mut TextureRenderer| {
        let mut list = list_of(vec![ground(fine), post.clone()]);
        list.weather = Weather {
            wetness: 0.0,
            snow: 1.0,
            snow_thickness: 0.5,
            ..Weather::default()
        };
        list.weather_field = Some(Arc::new(field_with_a_square_print(0.0, 5)));
        list.camera = Camera {
            position: target + Vec3::new(0.5, 0.866, 0.0) * 6.0,
            look_at: target,
            fov_y_degrees: 20.0,
        };
        list.sun.direction = Vec3::new(5.0, 9.0, 2.0).normalize();
        list.sun.intensity = 2.0;
        list.ambient.intensity = 0.3;
        pixel_at(renderer, &list, target)
    };
    let red = |pixel: [u8; 4]| i32::from(pixel[0]) - i32::from(pixel[1]).max(i32::from(pixel[2]));
    let (coarse, fine) = (look(false, &mut renderer), look(true, &mut renderer));
    eprintln!("coarse {coarse:?}, fine {fine:?}");
    assert!(red(fine) > 60, "the post shows down in the print: {fine:?}");
    assert!(red(coarse) < 30, "unsplit, the snow covers it: {coarse:?}");
}

/// A car-shaped model: a body and a cabin, every top face in a fine grid
/// as a real model's is (so the slab's corners rise place by place), made
/// in the unit box and stretched by [`CAR_SIZE`].
struct CarShape {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

const CAR_SIZE: Vec3 = Vec3::new(4.4, 1.9, 1.8);

impl CarShape {
    fn new() -> Self {
        let mut mesh = Self {
            positions: Vec::new(),
            normals: Vec::new(),
            indices: Vec::new(),
        };
        let middle = Vec3::new(0.0, 0.95, 0.0);
        let to_unit = |p: Vec3| (p - middle) / CAR_SIZE;
        mesh.add_box(
            to_unit(Vec3::new(-2.2, 0.35, -0.9)),
            to_unit(Vec3::new(2.2, 1.15, 0.9)),
        );
        if std::env::var("AXCENITY_CAR").as_deref() != Ok("body") {
            mesh.add_box(
                to_unit(Vec3::new(-1.1, 1.15, -0.8)),
                to_unit(Vec3::new(1.0, 1.9, 0.8)),
            );
        }
        mesh
    }

    /// A box from `low` to `high`, each face a grid of 0.15-unit quads.
    fn add_box(&mut self, low: Vec3, high: Vec3) {
        for axis in 0..3 {
            for side in [-1.0_f32, 1.0] {
                let mut n = Vec3::ZERO;
                n[axis] = side;
                let (ua, va) = ((axis + 1) % 3, (axis + 2) % 3);
                let span = (high - low) * CAR_SIZE;
                let (nu, nv) = (
                    (span[ua] / 0.15).ceil().max(1.0) as u32,
                    (span[va] / 0.15).ceil().max(1.0) as u32,
                );
                let first = self.positions.len() as u32;
                for j in 0..=nv {
                    for i in 0..=nu {
                        let mut p = if side > 0.0 { high } else { low };
                        p[ua] = low[ua] + (high[ua] - low[ua]) * i as f32 / nu as f32;
                        p[va] = low[va] + (high[va] - low[va]) * j as f32 / nv as f32;
                        // Exactly where the neighbouring face puts it,
                        // unless AXCENITY_CAR_LOOSE leaves the sums' last bits.
                        if std::env::var("AXCENITY_CAR_LOOSE").is_err() {
                            p = (p * 65536.0).round() / 65536.0;
                        }
                        self.positions.push(p.to_array());
                        self.normals.push(n.to_array());
                    }
                }
                for j in 0..nv {
                    for i in 0..nu {
                        let a = first + j * (nu + 1) + i;
                        let (b, c, d) = (a + 1, a + nu + 2, a + nu + 1);
                        if side > 0.0 {
                            self.indices.extend([a, b, c, a, c, d]);
                        } else {
                            self.indices.extend([a, c, b, a, d, c]);
                        }
                    }
                }
            }
        }
    }
}

impl MeshSource for CarShape {
    fn key(&self) -> u64 {
        0xCA5_0001
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &[]
    }
    fn indices(&self) -> &[u32] {
        &self.indices
    }
}

/// Pictures of a car in a unit of snow, for looking at by eye: set
/// AXCENITY_SNAPSHOTS to a folder. (cargo test -p axcenity-render --lib
/// car_in_snow_picture -- --ignored)
#[test]
#[ignore = "writes pictures to look at"]
fn car_in_snow_picture() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let folder =
        std::path::PathBuf::from(std::env::var("AXCENITY_SNAPSHOTS").unwrap_or("/tmp".into()));
    let thickness: f32 = std::env::var("AXCENITY_SNOW")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1.0);
    let (w, h) = (640, 360);
    let mut renderer = TextureRenderer::new(&device, &queue, w, h);
    let mut list = block_on_floor();
    list.items[1] = DrawItem {
        shape: Shape::Mesh(Arc::new(CarShape::new())),
        transform: Mat4::from_scale_rotation_translation(
            CAR_SIZE,
            glam::Quat::IDENTITY,
            Vec3::new(0.0, 0.95, 0.0),
        ),
        material: Material {
            base_color: [0.35, 0.12, 0.1],
            ..Material::default()
        },
        ..list.items[1].clone()
    };
    list.weather = Weather {
        snow: 1.0,
        snow_thickness: thickness,
        ..Weather::default()
    };
    for (name, position, look_at) in [
        ("side", Vec3::new(1.0, 1.6, 7.5), Vec3::new(0.0, 1.4, 0.0)),
        ("corner", Vec3::new(5.5, 2.6, 4.5), Vec3::new(0.0, 1.3, 0.0)),
        ("low", Vec3::new(4.0, 1.3, 2.6), Vec3::new(0.0, 1.9, 0.0)),
        ("hood", Vec3::new(-3.2, 1.5, 3.0), Vec3::new(-1.6, 1.2, 0.0)),
    ] {
        list.camera = Camera {
            position,
            look_at,
            fov_y_degrees: 40.0,
        };
        for _ in 0..8 {
            renderer.render(&list).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let pixels = renderer.read_pixels();
        let tag = std::env::var("AXCENITY_CAR").unwrap_or_default();
        let path = folder.join(format!("car-snow-{tag}{thickness}-{name}.ppm"));
        let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
        ppm.extend(pixels.chunks(4).flat_map(|p| [p[0], p[1], p[2]]));
        std::fs::write(&path, ppm).unwrap();
        eprintln!("wrote {}", path.display());
    }
}

/// Porch steps as a house drawn whole has them (Paul's Desert Homestead):
/// two boxes, the upper behind the lower, each with its long edges rounded
/// in three segments and shaded smooth (one normal a corner, as a bevel
/// modifier leaves them), in front of a deck that makes the item's box as
/// big as a house. Made in world units, then into the unit box the item's
/// transform stretches ([`STEPS_SIZE`]).
struct RoundedSteps {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

const STEPS_SIZE: Vec3 = Vec3::new(10.0, 2.0, 8.0);
const STEPS_MIDDLE: Vec3 = Vec3::new(0.0, 0.6, -1.0);
/// The steps' tops (y) and fronts (z): the lower one's, then the upper's.
const STEP_TOPS: [(f32, f32); 2] = [(0.45, 1.85), (0.92, 0.95)];

impl RoundedSteps {
    fn new() -> Self {
        let mut mesh = Self {
            positions: Vec::new(),
            normals: Vec::new(),
            indices: Vec::new(),
        };
        let radius = 0.05;
        for (top, front) in STEP_TOPS {
            mesh.add_step(
                Vec3::new(-2.4, -0.4, front - 0.95),
                Vec3::new(2.4, top, front),
                radius,
            );
        }
        // The deck the steps go up to, a plain box.
        mesh.add_step(Vec3::new(-4.9, -0.4, -5.0), Vec3::new(4.9, 1.4, 0.0), 0.0);
        mesh
    }

    /// A box from `low` to `high`, every edge of its top and its upright
    /// corners rounded by `radius` in three segments and shaded smooth (one
    /// normal a corner, as a bevel modifier leaves them; the bevel's rings
    /// at 0, 30, 60 and 90 degrees, their normals between their segments'),
    /// its sides straight down to its foot. No bottom: it stands in the
    /// floor. A radius of 0 is a plain box, its faces flat.
    fn add_step(&mut self, low: Vec3, high: Vec3, radius: f32) {
        if radius <= 0.0 {
            return self.add_box(low, high);
        }
        // The way a ring faces: `along` and `across` are its angle from
        // the top toward each side (degrees, signed by the side).
        let way = |along: f32, across: f32| {
            let slope = |angle: f32| angle.signum() * angle.abs().min(89.0).to_radians().tan();
            Vec3::new(slope(along), 1.0, slope(across)).normalize()
        };
        // The grid over the top: each side's rings from its edge (90) in.
        let rings: [(f32, f32); 8] = [
            (-90.0, -82.5),
            (-60.0, -60.0),
            (-30.0, -30.0),
            (-0.0, -7.5),
            (0.0, 7.5),
            (30.0, 30.0),
            (60.0, 60.0),
            (90.0, 82.5),
        ];
        let inner = |at: f32, lo: f32, hi: f32| {
            if at < 0.0 || (at == 0.0 && at.is_sign_negative()) {
                lo + radius
            } else {
                hi - radius
            }
        };
        let first = self.positions.len() as u32;
        for &(ax, nx) in &rings {
            for &(az, nz) in &rings {
                let middle = Vec3::new(
                    inner(ax, low.x, high.x),
                    high.y - radius,
                    inner(az, low.z, high.z),
                );
                self.positions
                    .push((middle + way(ax, az) * radius).to_array());
                self.normals.push(way(nx, nz).to_array());
            }
        }
        for i in 0..7u32 {
            for j in 0..7u32 {
                let at = |i: u32, j: u32| first + i * 8 + j;
                self.indices.extend([
                    at(i, j),
                    at(i, j + 1),
                    at(i + 1, j + 1),
                    at(i, j),
                    at(i + 1, j + 1),
                    at(i + 1, j),
                ]);
            }
        }
        // The sides: round the grid's edge, from each of its corners down.
        let mut edge: Vec<(u32, u32)> = Vec::new();
        edge.extend((0..8).map(|j| (0, j)));
        edge.extend((1..8).map(|i| (i, 7)));
        edge.extend((0..7).rev().map(|j| (7, j)));
        edge.extend((1..7).rev().map(|i| (i, 0)));
        let start = self.positions.len() as u32;
        for &(i, j) in &edge {
            let top = (first + i * 8 + j) as usize;
            let [x, _, z] = self.positions[top];
            let n = self.normals[top];
            let level = Vec3::new(n[0], 0.0, n[2]).normalize();
            self.positions.push([x, high.y - radius, z]);
            self.normals.push(level.to_array());
            self.positions.push([x, low.y, z]);
            self.normals.push(level.to_array());
        }
        let count = edge.len() as u32;
        for k in 0..count {
            let next = (k + 1) % count;
            let (a, b) = (start + 2 * k, start + 2 * next);
            self.indices.extend([a, a + 1, b + 1, a, b + 1, b]);
        }
        // The grid's edge to the sides' tops.
        for k in 0..count {
            let next = (k + 1) % count;
            let (i, j) = edge[k as usize];
            let (ni, nj) = edge[next as usize];
            let (a, b) = (first + i * 8 + j, first + ni * 8 + nj);
            let (c, d) = (start + 2 * k, start + 2 * next);
            self.indices.extend([a, c, d, a, d, b]);
        }
    }

    /// A box from `low` to `high`, its faces flat (no bottom).
    fn add_box(&mut self, low: Vec3, high: Vec3) {
        let quad = |mesh: &mut Self, corners: [Vec3; 4], normal: Vec3| {
            let first = mesh.positions.len() as u32;
            for corner in corners {
                mesh.positions.push(corner.to_array());
                mesh.normals.push(normal.to_array());
            }
            mesh.indices
                .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        };
        let (l, h) = (low, high);
        let v = Vec3::new;
        quad(
            self,
            [
                v(l.x, h.y, l.z),
                v(l.x, h.y, h.z),
                v(h.x, h.y, h.z),
                v(h.x, h.y, l.z),
            ],
            Vec3::Y,
        );
        quad(
            self,
            [
                v(l.x, l.y, h.z),
                v(h.x, l.y, h.z),
                v(h.x, h.y, h.z),
                v(l.x, h.y, h.z),
            ],
            Vec3::Z,
        );
        quad(
            self,
            [
                v(h.x, l.y, l.z),
                v(l.x, l.y, l.z),
                v(l.x, h.y, l.z),
                v(h.x, h.y, l.z),
            ],
            Vec3::NEG_Z,
        );
        quad(
            self,
            [
                v(h.x, l.y, h.z),
                v(h.x, l.y, l.z),
                v(h.x, h.y, l.z),
                v(h.x, h.y, h.z),
            ],
            Vec3::X,
        );
        quad(
            self,
            [
                v(l.x, l.y, l.z),
                v(l.x, l.y, h.z),
                v(l.x, h.y, h.z),
                v(l.x, h.y, l.z),
            ],
            Vec3::NEG_X,
        );
    }

    /// Into the unit box the item's transform stretches.
    fn fitted(mut self) -> Self {
        for p in &mut self.positions {
            *p = ((Vec3::from(*p) - STEPS_MIDDLE) / STEPS_SIZE).to_array();
        }
        self
    }
}

impl MeshSource for RoundedSteps {
    fn key(&self) -> u64 {
        0x57E9_0001
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &[]
    }
    fn indices(&self) -> &[u32] {
        &self.indices
    }
}

/// [`RoundedSteps`] on the floor, brown stone, seen from in front of and
/// above the lower step's lip, as Paul's porch shot is.
fn rounded_steps_on_floor() -> DrawList {
    let mut list = block_on_floor();
    list.items[1] = DrawItem {
        shape: Shape::Mesh(Arc::new(RoundedSteps::new().fitted())),
        transform: Mat4::from_scale_rotation_translation(
            STEPS_SIZE,
            glam::Quat::IDENTITY,
            STEPS_MIDDLE,
        ),
        material: Material {
            base_color: [0.32, 0.27, 0.22],
            ..Material::default()
        },
        ..list.items[1].clone()
    };
    list.camera = Camera {
        position: Vec3::new(0.6, 2.6, 7.0),
        look_at: Vec3::new(-0.6, 0.5, 1.3),
        fov_y_degrees: 34.0,
    };
    list.sun.direction = Vec3::new(-0.3, 0.8, 0.6).normalize();
    list.sun.intensity = 1.2;
    list
}

/// The brightness of each pixel of a `side`-square frame, a row at a time.
fn brightness_map(pixels: &[u8]) -> Vec<u32> {
    pixels
        .chunks(4)
        .map(|pixel| brightness([pixel[0], pixel[1], pixel[2], 255]))
        .collect()
}

/// In each column of rows `rows` of a `side`-square brightness map, every
/// unbroken run of snow (brighter than `snow`) at least 12 rows long, less
/// two rows at either end: what a step's snow is seen as from above and in
/// front, its top and its side one run down to the dark stone under it.
fn snow_runs(map: &[u32], side: usize, rows: std::ops::Range<usize>, snow: u32) -> Vec<Vec<u32>> {
    let mut runs = Vec::new();
    for x in (side / 12..side - side / 64).step_by(4) {
        let column: Vec<u32> = rows.clone().map(|y| map[y * side + x]).collect();
        let mut at = 0;
        while at < column.len() {
            if column[at] <= snow {
                at += 1;
                continue;
            }
            let start = at;
            while at < column.len() && column[at] > snow {
                at += 1;
            }
            if at - start >= 12 {
                runs.push(column[start + 2..at - 2].to_vec());
            }
        }
    }
    runs
}

/// Snow on a porch step whose edges are rounded (a house model's, shaded
/// smooth) is one cushion: its top runs into its rounded side with no line
/// between. Until 2026-12-15 the corners at the rim of the rounded edge were
/// drawn in (`SNOW_CAP_LEAN`) past the edge's next ring inward, which
/// wasn't, so the snow's top folded back over itself: a thin sheet stood
/// out over the slab's side with a dark seam under its edge, the sheet's
/// underside (Paul's porch steps, 2026-12-15: "a strange plane on top of the
/// snow itself"). Each column of the steps' snow, top and side, is now
/// even: nowhere darker than 0.85 of its own middle.
#[test]
fn snow_on_a_rounded_step_is_one_cushion_without_a_sheet_over_its_edge() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    const SIDE: usize = 512;
    let mut renderer = TextureRenderer::new(&device, &queue, SIDE as u32, SIDE as u32);
    let mut list = rounded_steps_on_floor();
    for (thickness, share) in [(0.35, 1.0), (0.6, 1.0), (0.6, 0.5)] {
        list.weather = Weather {
            snow: 1.0,
            snow_thickness: thickness,
            ..Weather::default()
        };
        list.weather_boxes = if share < 1.0 {
            vec![weather_box(
                Vec3::new(0.0, 1.0, 1.0),
                Vec3::new(6.0, 3.0, 6.0),
                1.0,
                share,
            )]
        } else {
            Vec::new()
        };
        renderer.render(&list).unwrap();
        let pixels = renderer.read_pixels();
        super::card_set::evidence(
            &format!("rounded-steps-{thickness}-{share}"),
            &pixels,
            SIDE as u32,
            SIDE as u32,
        );
        // The two steps' snow, top and side, between the deck's foot and
        // the floor in front (rows 90 to 330 of 512).
        let runs = snow_runs(&brightness_map(&pixels), SIDE, 90..330, 270);
        assert!(
            runs.len() > 100,
            "the steps' snow is seen: {} runs",
            runs.len()
        );
        let seamed = runs
            .iter()
            .filter(|run| {
                let least = *run.iter().min().unwrap();
                least * 100 < median(run.to_vec()) * 85
            })
            .count();
        // (A column or two at a step's end may cross its corner.)
        assert!(
            seamed * 50 <= runs.len(),
            "{seamed} of {} columns of the steps' snow (thickness {thickness}, share {share}) \
             have a dark line across them",
            runs.len()
        );
    }
}

/// Under a partial share (where a porch roof's shelter begins) the foot of
/// the snow on a step's front is one even line along the step, not tongues
/// with the stone showing between them (`SNOW_CAP_FOOT`; Paul's porch steps,
/// 2026-12-15: "it looks jagged").
#[test]
fn the_foot_of_the_snow_on_a_step_is_even() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    const SIDE: usize = 512;
    let mut renderer = TextureRenderer::new(&device, &queue, SIDE as u32, SIDE as u32);
    let mut list = rounded_steps_on_floor();
    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 0.6,
        ..Weather::default()
    };
    list.weather_boxes = vec![weather_box(
        Vec3::new(0.0, 1.0, 1.0),
        Vec3::new(6.0, 3.0, 6.0),
        1.0,
        0.5,
    )];
    renderer.render(&list).unwrap();
    let map = brightness_map(&renderer.read_pixels());
    // Down each column over the upper step: the row where its snow (the
    // first run of it 12 rows long) ends on the stone.
    let feet: Vec<(f32, f32)> = (60..SIDE - 12)
        .step_by(2)
        .filter_map(|x| {
            let mut run = 0;
            (100..260).find_map(|y| {
                if map[y * SIDE + x] > 270 {
                    run += 1;
                    None
                } else if run >= 12 {
                    Some((x as f32, y as f32))
                } else {
                    run = 0;
                    None
                }
            })
        })
        .collect();
    assert!(
        feet.len() > 150,
        "the upper step's foot is seen: {}",
        feet.len()
    );
    // Off the straight line through them (least squares), in pixels.
    let n = feet.len() as f32;
    let (sx, sy) = feet
        .iter()
        .fold((0.0, 0.0), |(a, b), &(x, y)| (a + x, b + y));
    let (mx, my) = (sx / n, sy / n);
    let slope = feet.iter().map(|&(x, y)| (x - mx) * (y - my)).sum::<f32>()
        / feet.iter().map(|&(x, _)| (x - mx) * (x - mx)).sum::<f32>();
    let off = (feet
        .iter()
        .map(|&(x, y)| (y - my - slope * (x - mx)).powi(2))
        .sum::<f32>()
        / n)
        .sqrt();
    assert!(
        off < 1.5,
        "the foot strays {off} pixels off a straight line"
    );
}

/// The ground where a roof's shelter begins (no crown over it) in snow:
/// thinner snow, and where it's bare the ground's own colour, not the dark
/// mud and dead leaves of the ground under a crown (`snow_patches`). Until
/// 2026-12-15 any partial share lay in patches metres across with mud
/// between them: brown blotches at the foot of Paul's porch steps.
#[test]
fn ground_under_a_roofs_edge_in_snow_has_no_mud() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // West of x 0 a roof 3.9 over the ground lets about a fifth of the
    // snow in (`weather_cell_exposure`); east is open.
    let mut list = terrain_ground_with(|x| [if x < 0.0 { 3.9 } else { -1.0e9 }, 0.0, 0.0, 0.0]);
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let side = SIZE as usize;
    let west = |pixels: &[u8]| -> Vec<[u8; 4]> {
        (0..side * side)
            .filter(|i| i % side < side / 2 - 6)
            .map(|i| pixels[i * 4..][..4].try_into().unwrap())
            .collect()
    };
    renderer.render(&list).unwrap();
    let summer = west(&renderer.read_pixels());
    list.weather = Weather {
        snow: 1.0,
        snow_thickness: 0.6,
        ..Weather::default()
    };
    renderer.render(&list).unwrap();
    let winter = west(&renderer.read_pixels());
    let green = median(summer.iter().map(|&p| brightness(p)).collect());
    // None as dark as mud (damp at the snow's edge is lighter), and none
    // brown as dead leaves are (redder than green; the ground is greener,
    // the snow a bluish white).
    let darker = winter
        .iter()
        .filter(|&&p| brightness(p) * 10 < green * 6)
        .count();
    let browner = winter
        .iter()
        .filter(|&&p| i32::from(p[0]) > i32::from(p[1]) + 6)
        .count();
    assert!(
        darker == 0 && browner == 0,
        "under the roof's edge {darker} pixels are as dark as mud and {browner} brown, of {}",
        winter.len()
    );
}

/// Rain where a roof's shelter begins (no crown over it) wets the ground
/// evenly, by its share (`wet_patches`), not in dark wet blotches beside dry
/// ones as under a crown. Until 2026-12-15 a sheltered porch in the rain
/// was blotched dark and light.
#[test]
fn ground_under_a_roofs_edge_in_rain_is_wet_evenly() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = terrain_ground_with(|x| [if x < 0.0 { 3.5 } else { -1.0e9 }, 0.0, 0.0, 0.0]);
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    let side = SIZE as usize;
    let half = |pixels: &[u8], west: bool| -> Vec<u32> {
        (0..side * side)
            .filter(|i| {
                if west {
                    i % side < side / 2 - 6
                } else {
                    i % side > side / 2 + 6
                }
            })
            .map(|i| brightness(pixels[i * 4..][..4].try_into().unwrap()))
            .collect()
    };
    renderer.render(&list).unwrap();
    let dry = median(half(&renderer.read_pixels(), true));
    list.weather = Weather {
        wetness: 0.9,
        ..Weather::default()
    };
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    let mut under = half(&pixels, true);
    let open = median(half(&pixels, false));
    under.sort_unstable();
    let (low, high) = (under[under.len() / 20], under[under.len() * 19 / 20]);
    // Wetter than dry ground and drier than the open, and even: the
    // lightest twentieth and the darkest within a twentieth of each other.
    assert!(
        open < under[under.len() / 2] && under[under.len() / 2] < dry,
        "half wet: {} between the open's {open} and the dry {dry}",
        under[under.len() / 2]
    );
    assert!(
        high * 100 < low * 105,
        "evenly wet: from {low} to {high} (dry {dry}, open {open})"
    );
}

/// Sky occlusion (Lighting's `SkyOcclusion`, lighting.wgsl's `sky_open`):
/// under a roof the weather field knows of, the sky's light and the flat
/// ambient light are mostly kept off a surface, so a room isn't lit as if
/// it stood in the open; in the open, or with it off, nothing changes, and
/// a cell painted Exterior is open whatever is over it.
#[test]
fn a_roof_in_the_weather_field_keeps_the_skys_light_off_what_is_under_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    let field = |roof: f32, painted: f32| {
        let size = 32u32;
        Some(std::sync::Arc::new(crate::WeatherField {
            origin: [-16.0, -16.0],
            cell_size: 1.0,
            size,
            cells: vec![[roof, painted, 0.0, 0.0]; (size * size) as usize],
            prints: None,
            far: None,
            shelter: None,
        }))
    };
    // Lit by the sky and the ambient light alone.
    let mut lit = |occlusion: f32, field: Option<std::sync::Arc<crate::WeatherField>>| {
        let mut list = block_on_floor();
        list.sun.intensity = 0.0;
        list.ambient.sky_occlusion = occlusion;
        list.weather_field = field;
        (
            brightness(pixel_at(&mut renderer, &list, TOP)),
            brightness(pixel_at(&mut renderer, &list, WALL)),
        )
    };
    let (top, wall) = lit(0.0, None);
    let (roofed_top, roofed_wall) = lit(1.0, field(12.0, 0.0));
    let (off_top, off_wall) = lit(0.0, field(12.0, 0.0));
    let (open_top, open_wall) = lit(1.0, field(-1.0e9, 0.0));
    let (exterior_top, exterior_wall) = lit(1.0, field(12.0, 1.0));
    eprintln!(
        "top and wall: {top} {wall}; roofed {roofed_top} {roofed_wall}; off {off_top} {off_wall}; \
         open {open_top} {open_wall}; painted Exterior {exterior_top} {exterior_wall}"
    );
    assert!(
        roofed_top * 2 < top && roofed_wall * 2 < wall,
        "darker under the roof: {roofed_top} {roofed_wall} against {top} {wall}"
    );
    for (name, (t, w)) in [
        ("off", (off_top, off_wall)),
        ("open", (open_top, open_wall)),
        ("painted Exterior", (exterior_top, exterior_wall)),
    ] {
        assert!(
            t.abs_diff(top) <= 6 && w.abs_diff(wall) <= 6,
            "{name}: {t} {w} against {top} {wall}"
        );
    }
}

/// Fallen-leaf decals on the ground lie under the snow: where snow lies
/// on the ground, a decal painted on it is buried and the ground's own
/// snow shows unchanged, shaded as the ground's maps shade it. Until
/// 2026-12-23 a decal drew snow of its own over itself, lit without the
/// ground's occlusion map, so it lay paler than the ground's snow round
/// it: Paul's Overgrown Street, under falling snow, was strewn with round,
/// pale blotches wherever its 49 leaf decals lay.
#[test]
fn leaf_decals_on_the_ground_are_buried_by_the_snow() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&crate::GraphicsSettings {
        ambient_occlusion: Some(crate::graphics::AmbientOcclusion::Off),
        ..msaa_preset(crate::graphics::Quality::High)
    });
    let leaves = crate::Decal {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(6.0, 6.0, 2.0),
            glam::Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            Vec3::ZERO,
        ),
        texture: None,
        color: [0.35, 0.22, 0.1],
        opacity: 1.0,
        fade_angle: 90.0,
        ignore_characters: true,
        only_on_snow: false,
        surface: Default::default(),
    };
    // Ground shaded by its own occlusion map, as a road's is.
    let mut ground = terrain_ground_with(|_x| [-1.0e9, 0.0, 0.0, 0.0]);
    if let Some(terrain) = &mut ground.items[0].material.terrain {
        let mut layers = (*terrain.layers).clone();
        layers.id = 48;
        layers.key = 48;
        // A road's occlusion map: dark in its cracks and pits.
        layers.layers[0].occlusion = Some(crate::ChannelMap {
            texture: std::sync::Arc::new(super::Painted::new(32, |x, y| {
                let pit = (x * 7 + y * 13) % 5 == 0;
                let value = if pit { 40 } else { 150 };
                [value, value, value, 255]
            })),
            channel: crate::Channel::Red,
            invert: false,
        });
        layers.layers[0].tile_size = 2.0;
        terrain.layers = std::sync::Arc::new(layers);
    }
    ground.camera.position = Vec3::new(0.0, 11.0, 0.01);
    // How many pixels the decal changes, under `weather`.
    let mut changed = |weather: Weather| -> usize {
        let mut list = ground.clone();
        list.weather = weather;
        renderer.render(&list).unwrap();
        let bare = renderer.read_pixels();
        list.decals = vec![leaves.clone()];
        renderer.render(&list).unwrap();
        let strewn = renderer.read_pixels();
        bare.chunks(4)
            .zip(strewn.chunks(4))
            .filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 4))
            .count()
    };
    let shown = changed(Weather::default());
    assert!(
        shown > 300,
        "the leaves show on bare ground: {shown} pixels"
    );
    // Paul's: snow falling and lying, a thin coat of it.
    let buried = changed(Weather {
        snow: 1.0,
        snow_thickness: 0.06,
        wetness: 0.5,
        snowfall: 1.0,
        ..Weather::default()
    });
    eprintln!("{shown} pixels changed on bare ground, {buried} under snow");
    assert!(
        buried < 40,
        "{buried} pixels of the leaves show through the snow lying over them"
    );
}

/// A flat 1 × 1 sheet in its own space (y 0, x and z from -0.5 to 0.5) cut
/// into a grid, whose corners mark where water gathers as a road's do
/// (`MeshSource::lowness`): low (1) on the west half and the crown (0) on
/// the east, or no marks at all.
struct RoadSheet {
    key: u64,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    indices: Vec<u32>,
    lowness: Vec<[f32; 4]>,
}

impl RoadSheet {
    fn new(key: u64, marked: bool) -> Self {
        const CELLS: u32 = 16;
        let mut sheet = RoadSheet {
            key,
            positions: Vec::new(),
            normals: Vec::new(),
            indices: Vec::new(),
            lowness: Vec::new(),
        };
        for row in 0..=CELLS {
            for column in 0..=CELLS {
                let x = column as f32 / CELLS as f32 - 0.5;
                let z = row as f32 / CELLS as f32 - 0.5;
                sheet.positions.push([x, 0.0, z]);
                sheet.normals.push([0.0, 1.0, 0.0]);
                if marked {
                    let low = if x < -0.01 { 1.0 } else { 0.0 };
                    sheet.lowness.push([low, 0.0, 0.0, 0.0]);
                }
            }
        }
        let at = |row: u32, column: u32| row * (CELLS + 1) + column;
        for row in 0..CELLS {
            for column in 0..CELLS {
                let (a, b) = (at(row, column), at(row, column + 1));
                let (c, d) = (at(row + 1, column), at(row + 1, column + 1));
                // Counter-clockwise seen from above.
                sheet.indices.extend([a, c, b, b, c, d]);
            }
        }
        sheet
    }

    /// The same sheet with every corner `low` (a wide wheel path's).
    fn even(key: u64, low: f32) -> Self {
        let mut sheet = RoadSheet::new(key, true);
        sheet.lowness.fill([low, 0.0, 0.0, 0.0]);
        sheet
    }
}

impl MeshSource for RoadSheet {
    fn key(&self) -> u64 {
        self.key
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &[]
    }
    fn tangents(&self) -> &[[f32; 4]] {
        &[]
    }
    fn indices(&self) -> &[u32] {
        &self.indices
    }
    fn lowness(&self) -> &[[f32; 4]] {
        &self.lowness
    }
}

/// A road whose mesh marks its low spots (a gutter, wheel paths, the dip
/// round a manhole: `MeshSource::lowness`, its model's `COLOR_0` marked
/// `axcenity_lowness`) holds rain there, not in noise patches over the
/// whole surface, crown and all (Paul, 2026-12-24: puddles "in the lower
/// gutter pans along curbs, shallow tire ruts, and flat manhole
/// depressions" instead of "random noise across the crown of the road").
/// So its low half and its crown look unalike, where a sheet without marks
/// looks alike on both halves.
#[test]
fn rain_gathers_where_a_road_marks_it_low_and_not_on_its_crown() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // As `floor_with_a_crack`: a black road seen at a slant under a dark
    // sky with a bright horizon, so standing water shows by what it mirrors.
    let road = |marked: bool| {
        let mut list = list_of(vec![DrawItem {
            transform: Mat4::from_scale(Vec3::new(40.0, 1.0, 40.0)),
            material: Material {
                base_color: [0.0; 3],
                roughness: 0.85,
                ..Material::default()
            },
            ..item(
                Shape::Mesh(std::sync::Arc::new(RoadSheet::new(
                    0x60_77e5 + u64::from(marked),
                    marked,
                ))),
                Vec3::ZERO,
                1.0,
            )
        }]);
        list.sky = Sky {
            top_color: [0.05; 3],
            horizon_color: [1.0; 3],
            ground_color: [0.05; 3],
            environment_intensity: 1.0,
            image: None,
            ..Sky::default()
        };
        list.camera = Camera {
            position: Vec3::new(0.0, 5.0, 12.0),
            look_at: Vec3::ZERO,
            fov_y_degrees: 70.0,
        };
        list.sun.intensity = 0.0;
        list.ambient.intensity = 0.0;
        list.weather = Weather {
            wetness: 0.75,
            ..Weather::default()
        };
        list
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    let side = SIZE as usize;
    // The two halves' median brightness, leaving out the middle columns.
    let halves = |renderer: &mut TextureRenderer, list: &DrawList| {
        renderer.render(list).unwrap();
        let pixels = renderer.read_pixels();
        let half = |west: bool| {
            median(
                (0..side * side)
                    .filter(|i| {
                        let x = i % side;
                        if west {
                            x < side / 2 - 6
                        } else {
                            x > side / 2 + 6
                        }
                    })
                    .map(|i| brightness(pixels[i * 4..][..4].try_into().unwrap()))
                    .collect(),
            )
        };
        (half(true), half(false))
    };
    let (marked_low, marked_crown) = halves(&mut renderer, &road(true));
    let (plain_west, plain_east) = halves(&mut renderer, &road(false));
    eprintln!("marked: low {marked_low}, crown {marked_crown}; plain: {plain_west}, {plain_east}");
    // Measured 2026-12-24 on lavapipe: marked, low 171 and crown 51 (damp
    // and as rough as dry, so darker); without marks, 171 and 171.
    assert!(
        plain_west.abs_diff(plain_east) * 10 < plain_east.max(1),
        "without marks both halves puddle alike: {plain_west} against {plain_east}"
    );
    assert!(
        marked_low.abs_diff(marked_crown) * 5 > marked_crown.max(1),
        "with them the low half holds water and the crown doesn't: {marked_low} against \
         {marked_crown}"
    );
}

/// Marks change only across a road, so water standing wherever they pass a
/// threshold would lie in even strips with straight edges the length of
/// it (on a generated street every wheel path was one; the coordinator,
/// 2026-12-24: "no straight line is visible from eye level"). Instead it
/// pools in stretches with damp road between them: a sheet marked all
/// alike, as low as a wheel path, is neither all under water nor all dry.
#[test]
fn a_wheel_paths_water_pools_in_stretches_not_one_even_strip() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = list_of(vec![DrawItem {
        transform: Mat4::from_scale(Vec3::new(40.0, 1.0, 40.0)),
        material: Material {
            base_color: [0.0; 3],
            roughness: 0.85,
            ..Material::default()
        },
        ..item(
            Shape::Mesh(std::sync::Arc::new(RoadSheet::even(0x60_77f0, 0.3))),
            Vec3::ZERO,
            1.0,
        )
    }]);
    list.sky = Sky {
        top_color: [0.05; 3],
        horizon_color: [1.0; 3],
        ground_color: [0.05; 3],
        environment_intensity: 1.0,
        image: None,
        ..Sky::default()
    };
    list.camera = Camera {
        position: Vec3::new(0.0, 5.0, 12.0),
        look_at: Vec3::ZERO,
        fov_y_degrees: 70.0,
    };
    list.sun.intensity = 0.0;
    list.ambient.intensity = 0.0;
    list.weather = Weather {
        wetness: 0.9,
        ..Weather::default()
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    without_screen_reflections(&mut renderer);
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    let side = SIZE as usize;
    // The sheet's pixels: the lower half of the frame, under the horizon.
    let seen: Vec<u32> = (side * side / 2..side * side)
        .map(|i| brightness(pixels[i * 4..][..4].try_into().unwrap()))
        .collect();
    let (least, most) = (*seen.iter().min().unwrap(), *seen.iter().max().unwrap());
    let pooled = seen.iter().filter(|&&b| b * 2 > least + most).count() as f32 / seen.len() as f32;
    eprintln!("brightness {least} to {most}; {pooled} of the sheet under water");
    // Measured 2026-12-24 on lavapipe: 42 to 204, 0.10 under water (the
    // deepest stretches of a wheel path).
    assert!(
        most > least + 40,
        "pools and damp road look alike: {least} to {most}"
    );
    assert!(
        (0.05..0.85).contains(&pooled),
        "the water lies in pools with damp road between them: {pooled} of the sheet"
    );
}
