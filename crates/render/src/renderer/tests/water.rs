//! Water: the pool floor seen through it, bent by its waves and tinted by
//! its depth; the sky and nearby parts reflected; drawing alongside fog,
//! weather, clouds and wind; and scaling down on Low.

use super::super::water::WaterMode;
use super::*;
use crate::graphics::{AntiAliasing, Quality};
use crate::{Atmosphere, Clouds, Fog, GraphicsSettings, Water, Weather, water_surface};
use glam::Vec2;

/// The frame size, square.
const SIZE: u32 = 128;

/// A 40-unit square of water whose surface is at y = 0.
fn water(wave_height: f32) -> DrawItem {
    DrawItem {
        shape: Shape::Mesh(water_surface()),
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(40.0, 1.0, 40.0),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, -0.5, 0.0),
        ),
        material: Material {
            base_color: [1.0; 3],
            water: Some(Water {
                deep_color: [0.0, 0.1, 0.3],
                clarity: 2.0,
                wave_height,
                wave_length: 6.0,
                foam: 0.0,
                refraction: 0.4,
                ..Water::default()
            }),
            ..Material::default()
        },
        casts_shadow: false,
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    }
}

fn block(size: Vec3, position: Vec3, color: [f32; 3]) -> DrawItem {
    DrawItem {
        transform: Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, position),
        material: Material {
            base_color: color,
            ..Material::default()
        },
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    }
}

/// Where the shallow floor's top is, and the deep floor's.
const SHALLOW: f32 = -0.6;
const DEEP: f32 = -8.0;

/// A pool under a high sun: a white floor 0.6 units down on its left half
/// (x < 0), striped black every 2 units along X, and one 8 units down on
/// its right half, with water over both (or not), seen from above its
/// near edge.
fn pool(with_water: Option<f32>) -> DrawList {
    let mut items = vec![
        block(
            Vec3::new(20.0, 1.0, 40.0),
            Vec3::new(-10.0, SHALLOW - 0.5, 0.0),
            [1.0; 3],
        ),
        block(
            Vec3::new(20.0, 1.0, 40.0),
            Vec3::new(10.0, DEEP - 0.5, 0.0),
            [1.0; 3],
        ),
    ];
    for stripe in -10..0 {
        items.push(block(
            Vec3::new(0.5, 0.02, 40.0),
            Vec3::new(stripe as f32 * 2.0, SHALLOW, 0.0),
            [0.0; 3],
        ));
    }
    items.extend(with_water.map(water));
    let mut list = list_of(items);
    list.camera = Camera {
        position: Vec3::new(0.0, 8.0, 16.0),
        look_at: Vec3::new(0.0, -2.0, -2.0),
        fov_y_degrees: 60.0,
    };
    list.sun.direction = Vec3::new(0.3, 1.0, 0.2).normalize();
    list.sun.intensity = 2.0;
    list.ambient.intensity = 0.4;
    list.shadows.enabled = false;
    list
}

/// A shallow floor point between two stripes, a stripe, and a deep floor point.
const BETWEEN: Vec3 = Vec3::new(-5.0, SHALLOW, 2.0);
const STRIPE: Vec3 = Vec3::new(-6.0, SHALLOW + 0.01, 2.0);
const FAR_FLOOR: Vec3 = Vec3::new(8.0, DEEP, 2.0);

fn graphics(quality: Quality) -> GraphicsSettings {
    GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ..msaa_preset(quality)
    }
}

/// Where `point` is drawn in a `SIZE`-square frame of `list`, in pixels.
fn on_screen(list: &DrawList, point: Vec3) -> Vec2 {
    let clip = view_projection(list, 1.0) * point.extend(1.0);
    let ndc = clip.truncate() / clip.w;
    Vec2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5) * SIZE as f32
}

fn pixel(pixels: &[u8], at: Vec2) -> [u8; 4] {
    let (x, y) = (at.x as usize, at.y as usize);
    pixels[(y * SIZE as usize + x) * 4..][..4]
        .try_into()
        .unwrap()
}

/// Draws `list` and gives back the pixels of `points` in it.
fn pixels_of<const N: usize>(
    renderer: &mut TextureRenderer,
    list: &DrawList,
    points: [Vec3; N],
) -> [[u8; 4]; N] {
    renderer.render(list).unwrap();
    let pixels = renderer.read_pixels();
    points.map(|point| pixel(&pixels, on_screen(list, point)))
}

fn brightness(pixel: [u8; 4]) -> i32 {
    pixel[..3].iter().map(|&c| i32::from(c)).sum()
}

/// How many pixels inside the rows `rows` differ by more than 8 in some
/// channel between `a` and `b`.
fn changed_pixels(a: &[u8], b: &[u8], rows: std::ops::Range<usize>) -> usize {
    let row = SIZE as usize * 4;
    a[rows.start * row..rows.end * row]
        .chunks(4)
        .zip(b[rows.start * row..rows.end * row].chunks(4))
        .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 8))
        .count()
}

#[test]
fn a_pool_floor_shows_through_the_water_bent_by_its_waves_and_deeper_water_is_tinted() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&graphics(Quality::Medium));

    let [between_dry, stripe_dry, deep_dry] =
        pixels_of(&mut renderer, &pool(None), [BETWEEN, STRIPE, FAR_FLOOR]);
    let [between, stripe, deep] = pixels_of(
        &mut renderer,
        &pool(Some(0.0)),
        [BETWEEN, STRIPE, FAR_FLOOR],
    );
    assert!(
        brightness(deep_dry) > 300 && brightness(between_dry) > 300,
        "the dry floor is lit white: {between_dry:?}, {deep_dry:?}"
    );
    // Through still, shallow water the floor and its stripes still show.
    assert!(
        brightness(between) > brightness(between_dry) / 2,
        "{between_dry:?} -> {between:?}"
    );
    assert!(
        brightness(between) > brightness(stripe) + 150,
        "the stripes show through: {between:?} against {stripe:?} (dry {stripe_dry:?})"
    );
    // Eight units down, the floor is mostly lost to the water's deep blue.
    assert!(
        brightness(deep) < brightness(between) / 3,
        "deep water is darker: {between:?} shallow, {deep:?} deep"
    );
    assert!(deep[2] > deep[0] + 10, "and tinted blue: {deep:?}");

    // Still water stays still; waves move what's seen through them.
    // The rows the shallow floor shows in (on the left), all water.
    let shallow_rows = {
        let list = pool(None);
        let top = on_screen(&list, Vec3::new(-6.0, SHALLOW, -6.0)).y as usize;
        let bottom = on_screen(&list, Vec3::new(-6.0, SHALLOW, 8.0)).y as usize;
        top..bottom.min(SIZE as usize)
    };
    let frame_at = |renderer: &mut TextureRenderer, wave_height: f32, time: f32| {
        let mut list = pool(Some(wave_height));
        list.time = time;
        renderer.render(&list).unwrap();
        renderer.read_pixels()
    };
    let still = frame_at(&mut renderer, 0.0, 0.0);
    let still_later = frame_at(&mut renderer, 0.0, 1.3);
    assert!(still == still_later, "still water doesn't change");
    let waves = frame_at(&mut renderer, 0.3, 0.0);
    let waves_later = frame_at(&mut renderer, 0.3, 1.3);
    let area = shallow_rows.len() * SIZE as usize;
    let bent = changed_pixels(&still, &waves, shallow_rows.clone());
    let moving = changed_pixels(&waves, &waves_later, shallow_rows);
    assert!(
        bent * 10 > area && moving * 10 > area,
        "waves bend the floor seen through the water: {bent} and {moving} of {area} pixels"
    );
}

/// Deep water with no floor (nothing but the sky under it), seen low
/// across it, and a red glowing block standing out of it 10 units away.
fn open_water(sky: bool, red_block: bool) -> DrawList {
    let mut items = vec![water(0.0)];
    if red_block {
        let mut red = block(
            Vec3::new(6.0, 4.0, 1.0),
            Vec3::new(0.0, 2.0, -10.0),
            [0.0; 3],
        );
        red.material.emissive = [1.0, 0.0, 0.0];
        items.push(red);
    }
    let mut list = list_of(items);
    list.camera = Camera {
        position: Vec3::new(0.0, 2.0, 12.0),
        look_at: Vec3::new(0.0, 1.0, -10.0),
        fov_y_degrees: 60.0,
    };
    list.sun.direction = Vec3::new(0.0, 1.0, 1.0).normalize();
    list.sun.intensity = 1.0;
    list.ambient.intensity = 0.2;
    list.shadows.enabled = false;
    if sky {
        list.sky.top_color = [0.2, 0.45, 1.0];
        list.sky.horizon_color = [0.6, 0.75, 1.0];
        list.sky.ground_color = [0.6, 0.75, 1.0];
        list.sky.environment_intensity = 1.0;
    }
    list
}

/// Where the water mirrors the red block's middle: below it, as far under
/// the surface as the middle is above it.
const MIRRORED_BLOCK: Vec3 = Vec3::new(0.0, -2.0, -10.0);

#[test]
fn water_reflects_the_sky_and_at_high_the_parts_nearby() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&graphics(Quality::Medium));
    let surface = Vec3::new(4.0, 0.0, -4.0);
    let [dark] = pixels_of(&mut renderer, &open_water(false, false), [surface]);
    let [blue] = pixels_of(&mut renderer, &open_water(true, false), [surface]);
    assert!(
        brightness(blue) > brightness(dark) + 60 && blue[2] > blue[0] + 20,
        "the water reflects a blue sky: {dark:?} -> {blue:?}"
    );

    // Medium reflects only the sky (black here), High what's on screen too.
    let [medium] = pixels_of(&mut renderer, &open_water(false, true), [MIRRORED_BLOCK]);
    renderer.set_graphics(&msaa_preset(Quality::High));
    let [high] = pixels_of(&mut renderer, &open_water(false, true), [MIRRORED_BLOCK]);
    assert!(
        high[0] > medium[0] + 40 && high[0] > high[1] + 40,
        "at High the water reflects the red block: {medium:?} -> {high:?}"
    );
    // Away from the block's reflection the water stays dark.
    let [beside] = pixels_of(
        &mut renderer,
        &open_water(false, true),
        [Vec3::new(14.0, -2.0, -10.0)],
    );
    assert!(beside[0] < beside[2] + 10, "{beside:?}");
}

/// Wavy water in a grey-walled pool under a blue sky over dark ground, seen
/// low across it: many far faces of its waves reflect down, toward the
/// ground, and at High find the pool's walls on the screen.
fn walled_pool() -> DrawList {
    let grey = [0.6, 0.6, 0.58];
    let mut list = list_of(vec![
        water(1.2),
        block(Vec3::new(40.0, 4.0, 1.0), Vec3::new(0.0, 0.0, -14.0), grey),
        block(Vec3::new(1.0, 4.0, 28.0), Vec3::new(-14.0, 0.0, 0.0), grey),
        block(Vec3::new(1.0, 4.0, 28.0), Vec3::new(14.0, 0.0, 0.0), grey),
    ]);
    list.camera = Camera {
        position: Vec3::new(3.0, 2.5, 12.0),
        look_at: Vec3::new(-2.0, 0.0, -10.0),
        fov_y_degrees: 60.0,
    };
    list.sun.direction = Vec3::new(0.3, 1.0, 0.4).normalize();
    list.sun.intensity = 2.0;
    list.ambient.intensity = 0.3;
    list.shadows.enabled = false;
    list.sky.top_color = [0.2, 0.45, 1.0];
    list.sky.horizon_color = [0.6, 0.75, 1.0];
    list.sky.ground_color = [0.15, 0.15, 0.15];
    list.sky.environment_intensity = 1.0;
    list
}

/// Pixels warmer than they are blue: nothing in `walled_pool` is (its
/// walls are a cool grey, its sky and water blue).
fn warm_pixels(pixels: &[u8]) -> usize {
    pixels
        .chunks(4)
        .filter(|p| i32::from(p[0]) > i32::from(p[2]) + 10)
        .count()
}

#[test]
fn reflections_found_on_the_screen_never_turn_the_water_red() {
    // What a far face finds on the screen takes the place of what it already
    // reflects (the ground, down there), not of the sky by the horizon:
    // taking the sky's blue out of the ground drove it below zero, and the
    // Aquatic sample's wave pool showed red and yellow blotches at High.
    // Nothing here is warm, so each warm pixel is one of those.
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&graphics(Quality::High));
    renderer.render(&walled_pool()).unwrap();
    let pixels = renderer.read_pixels();
    let warm = warm_pixels(&pixels);
    // 61 before the fix (2026-12-22).
    assert_eq!(
        warm, 0,
        "{warm} pixels of the pool turned red or yellow at High"
    );
}

#[test]
fn water_draws_with_fog_weather_clouds_and_wind_and_isnt_snowed_on() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&msaa_preset(Quality::Ultra));
    let points = [BETWEEN, FAR_FLOOR];
    let [_, clear] = pixels_of(&mut renderer, &pool(Some(0.0)), points);

    // Snow whitens surfaces facing up, but not the water.
    let mut snowy = pool(Some(0.0));
    snowy.weather = Weather {
        wetness: 1.0,
        snow: 1.0,
        ..Weather::default()
    };
    let [_, snowed] = pixels_of(&mut renderer, &snowy, points);
    assert!(
        clear.iter().zip(snowed).all(|(a, b)| a.abs_diff(b) <= 3),
        "deep water isn't whitened by snow: {clear:?} -> {snowed:?}"
    );

    // White fog fades the water into it.
    let mut foggy = pool(Some(0.0));
    foggy.fog = Fog {
        color: Some([1.0; 3]),
        start: 0.0,
        end: 40.0,
        ..Fog::default()
    };
    let [_, fogged] = pixels_of(&mut renderer, &foggy, points);
    assert!(
        brightness(fogged) > brightness(clear) + 60,
        "fog lightens the water: {clear:?} -> {fogged:?}"
    );

    // Everything at once: an atmosphere's sky, distance and volumetric
    // height fog, clouds, rain, and wind swaying a reed standing in the
    // water, over waves. It draws, and the water is still seen tinted.
    let mut stormy = pool(Some(0.3));
    let mut reed = block(
        Vec3::new(0.3, 4.0, 0.3),
        Vec3::new(-3.0, 1.0, -2.0),
        [0.3, 0.5, 0.2],
    );
    reed.sway = Some(crate::Sway {
        base: SHALLOW,
        height: 4.0,
        strength: 1.0,
        flutter: 0.0,
    });
    stormy.items.push(reed);
    stormy.sky.atmosphere = Some(Atmosphere::default());
    stormy.sky.environment_intensity = 1.0;
    stormy.fog = Fog {
        color: Some([0.6, 0.6, 0.65]),
        start: 20.0,
        end: 200.0,
        density: 0.01,
        height: 0.0,
        falloff: 10.0,
        sun_scattering: 1.0,
        ..Fog::default()
    };
    stormy.clouds = Clouds {
        cover: 0.6,
        density: 0.8,
        color: [1.0; 3],
        wind: Vec3::new(10.0, 0.0, 0.0),
    };
    stormy.weather = Weather {
        wetness: 1.0,
        snow: 0.0,
        ..Weather::default()
    };
    stormy.wind = Vec3::new(10.0, 0.0, 0.0);
    stormy.time = 3.0;
    let [shallow, deep] = pixels_of(&mut renderer, &stormy, points);
    assert_eq!(
        renderer.scene.volumetric_fogs_alive(),
        1,
        "volumetric fog is on"
    );
    assert_eq!(renderer.scene.water_copies_alive(), 1);
    assert!(
        brightness(shallow) > brightness(deep) && deep[2] >= deep[0],
        "the storm's water: {shallow:?} shallow, {deep:?} deep"
    );
}

#[test]
fn water_scales_down_on_low_and_costs_nothing_without_water() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let caps = crate::Capabilities::default();
    let mode =
        |quality, list: &DrawList| WaterMode::of(list, &msaa_preset(quality).effective(&caps));
    let wet = pool(Some(0.0));
    assert_eq!(mode(Quality::Low, &wet), WaterMode::Blended);
    assert_eq!(mode(Quality::Medium, &wet), WaterMode::Refracted);
    assert_eq!(mode(Quality::High, &wet), WaterMode::Reflected);
    assert_eq!(mode(Quality::Ultra, &wet), WaterMode::Reflected);
    assert_eq!(mode(Quality::Ultra, &pool(None)), WaterMode::None);

    // Low: the water is blended over the floor, with no copy of the scene.
    renderer.set_graphics(&msaa_preset(Quality::Low));
    let [dry] = pixels_of(&mut renderer, &pool(None), [FAR_FLOOR]);
    let dry_bytes = renderer.stats().target_bytes;
    let [blended] = pixels_of(&mut renderer, &wet, [FAR_FLOOR]);
    assert_eq!(renderer.scene.water_copies_alive(), 0);
    assert_eq!(
        renderer.stats().target_bytes,
        dry_bytes,
        "no target for water at Low"
    );
    assert!(
        brightness(blended) < brightness(dry) && blended[2] > blended[0],
        "the water is drawn over the floor: {dry:?} -> {blended:?}"
    );

    // From Medium there's one copy while water is drawn, and none after.
    for quality in [Quality::Medium, Quality::High, Quality::Ultra] {
        renderer.set_graphics(&msaa_preset(quality));
        renderer.render(&wet).unwrap();
        assert_eq!(renderer.scene.water_copies_alive(), 1, "{quality:?}");
        renderer.render(&pool(None)).unwrap();
        assert_eq!(renderer.scene.water_copies_alive(), 0, "{quality:?}");
    }
    // Switching back and forth leaves no copy behind.
    for _ in 0..10 {
        renderer.render(&wet).unwrap();
        renderer.set_graphics(&msaa_preset(Quality::Low));
        renderer.render(&wet).unwrap();
        renderer.set_graphics(&msaa_preset(Quality::High));
    }
    renderer.render(&pool(None)).unwrap();
    assert_eq!(renderer.scene.water_copies_alive(), 0);
}

#[test]
fn water_is_drawn_after_solid_items_and_before_other_see_through_ones() {
    let mut glass = block(Vec3::ONE, Vec3::new(0.0, 1.0, 4.0), [1.0; 3]);
    glass.material.opacity = 0.5;
    let mut list = pool(Some(0.2));
    list.items.insert(0, glass);
    let plan = plan(&list);
    let see_through: Vec<_> = plan
        .batches
        .iter()
        .skip_while(|batch| !batch.transparent)
        .map(|batch| batch.water)
        .collect();
    assert_eq!(see_through, [true, false], "water, then the glass");
    assert!(
        plan.casters
            .iter()
            .flatten()
            .all(|caster| caster.mesh != MeshKey::of(&list.items.last().unwrap().shape)),
        "water casts no shadow"
    );
}

/// LE5: with hardware ray tracing, water reflecting the screen traces a ray
/// where the screen has nothing, so a part above the view shows in the
/// water, and only then.
#[test]
fn ray_traced_water_reflects_what_is_off_the_screen() {
    let Some((device, queue)) = ray_test_device() else {
        eprintln!("skipped: no graphics adapter with ray queries on this machine");
        return;
    };
    // Looking down at the water, with a glowing red block high above it:
    // above the top of the frame, but its reflection on screen.
    let mut list = open_water(false, false);
    list.camera.look_at = Vec3::new(0.0, -4.0, -10.0);
    let mut red = block(
        Vec3::new(12.0, 4.0, 1.0),
        Vec3::new(0.0, 10.0, -10.0),
        [0.0; 3],
    );
    red.material.emissive = [1.0, 0.0, 0.0];
    list.items.push(red);
    let block_on_screen = on_screen(&list, Vec3::new(0.0, 8.0, -10.0));
    assert!(block_on_screen.y < 0.0, "the block is above the frame");
    let mirrored = Vec3::new(0.0, -10.0, -10.0);

    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&traced_graphics(Quality::High));
    assert!(WaterMode::of(&list, renderer.graphics()).traces_rays(renderer.graphics()));
    let [traced] = pixels_of(&mut renderer, &list, [mirrored]);
    assert!(renderer.scene.water.traced().is_some());
    assert!(renderer.stats().ray_tracing.instances >= 1);

    // Without ray queries: only the screen's reflection, which can't see it.
    let mut plain = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    plain.set_graphics(&traced_graphics(Quality::High));
    plain.limit_capabilities(&crate::Capabilities {
        ray_queries: false,
        ..*plain.capabilities()
    });
    let [screen_only] = pixels_of(&mut plain, &list, [mirrored]);
    assert!(plain.scene.water.traced().is_none());
    assert!(
        traced[0] > screen_only[0] + 40 && traced[0] > traced[1] + 40,
        "rays find the red block off the screen: {screen_only:?} -> {traced:?}"
    );

    // Medium reflects only the sky, and traces nothing.
    renderer.set_graphics(&traced_graphics(Quality::Medium));
    let [medium] = pixels_of(&mut renderer, &list, [mirrored]);
    assert!(renderer.scene.water.traced().is_none());
    assert!(medium[0] + 40 < traced[0], "{medium:?} vs {traced:?}");
}

/// `quality`'s preset with ray traced reflections on (Medium), which water's
/// rays (LE5) go with.
fn traced_graphics(quality: Quality) -> GraphicsSettings {
    GraphicsSettings {
        ray_traced_reflections: Some(crate::RayTracedReflections::Medium),
        ..graphics(quality)
    }
}

/// Every ray traced effect is its own setting, off at every preset
/// (ADR-0025): a device that can ray trace, with ray traced reflections
/// off, draws water reflecting the screen without building a ray traced
/// scene for it (Desert Homestead's river cost 3.2 ms of GPU and 3.1 ms of
/// the frame's thread that way, 2026-11-26).
#[test]
fn water_traces_no_rays_while_ray_traced_reflections_are_off() {
    let Some((device, queue)) = ray_test_device() else {
        eprintln!("skipped: no graphics adapter with ray queries on this machine");
        return;
    };
    let list = open_water(false, true);
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    for quality in [Quality::High, Quality::Ultra] {
        renderer.set_graphics(&graphics(quality));
        let mode = WaterMode::of(&list, renderer.graphics());
        assert_eq!(mode, WaterMode::Reflected);
        assert!(!mode.traces_rays(renderer.graphics()), "{quality:?}");
        renderer.render(&list).unwrap();
        assert!(renderer.scene.water.traced().is_none(), "{quality:?}");
        assert_eq!(
            renderer.stats().ray_tracing,
            crate::RayTracingStats::default(),
            "{quality:?}: no ray traced scene"
        );
    }
}

#[test]
fn a_rebuilt_water_mesh_draws_immediately_with_background_uploads() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    struct DynamicWaterQuad {
        key: u64,
        positions: [[f32; 3]; 4],
        normals: [[f32; 3]; 4],
        uvs: [[f32; 2]; 4],
        tangents: [[f32; 4]; 4],
        indices: [u32; 6],
    }
    impl MeshSource for DynamicWaterQuad {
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
    let mesh = std::sync::Arc::new(DynamicWaterQuad {
        key: 0xDEAD_BEEF_1234_5678,
        positions: [
            [-0.5, 0.5, -0.5],
            [-0.5, 0.5, 0.5],
            [0.5, 0.5, -0.5],
            [0.5, 0.5, 0.5],
        ],
        normals: [[0.0, 1.0, 0.0]; 4],
        uvs: [[0.0, 0.0], [0.0, 1.0], [1.0, 0.0], [1.0, 1.0]],
        tangents: [[1.0, 0.0, 0.0, -1.0]; 4],
        indices: [0, 1, 2, 2, 1, 3],
    });
    let mut list = pool(None);
    let mut item = water(0.0);
    item.shape = Shape::Mesh(mesh);
    list.items.push(item);

    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&graphics(Quality::Medium));
    renderer.set_background_uploads(true);
    let [dry] = pixels_of(&mut renderer, &pool(None), [FAR_FLOOR]);
    let [wet] = pixels_of(&mut renderer, &list, [FAR_FLOOR]);
    assert!(
        brightness(wet) < brightness(dry) / 2 && wet[2] > wet[0] + 10,
        "rebuilt painted water must draw on the very first frame (no flicker): dry {dry:?}, wet {wet:?}"
    );
}

/// Rings spreading from what moves through the water (2026-12-20) shape
/// and foam the surface round them, and only there; a ring that's over is
/// gone.
#[test]
fn rings_on_the_water_ripple_and_foam_its_surface_round_where_they_started() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&graphics(Quality::Medium));
    // Seen from above (at a glancing angle a pixel spans more than the
    // rings' waves, and they fade as the waves' own do), with the sun
    // where the still water mirrors it at the rings' middle.
    let mut calm = open_water(true, false);
    calm.camera = Camera {
        position: Vec3::new(0.0, 8.0, 2.0),
        look_at: Vec3::new(0.0, 0.0, -4.0),
        fov_y_degrees: 60.0,
    };
    calm.sun.direction = Vec3::new(0.0, 0.8, -0.6);
    calm.sun.intensity = 3.0;
    let with = |age: f32| {
        let mut list = calm.clone();
        list.water_ripples.push(crate::WaterRipple {
            center: Vec3::new(0.0, 0.0, -4.0),
            age,
            height: 0.1,
            size: 3.0,
        });
        list
    };
    renderer.render(&calm).unwrap();
    let still = renderer.read_pixels();
    let all = 0..SIZE as usize;
    for (age, least) in [(0.25, 300), (0.8, 200)] {
        renderer.render(&with(age)).unwrap();
        let rippled = renderer.read_pixels();
        let changed = changed_pixels(&still, &rippled, all.clone());
        assert!(changed > least, "{changed} pixels changed {age} s in");
        // Far from it nothing does.
        for far in [Vec3::new(0.0, 0.0, -11.0), Vec3::new(-4.5, 0.0, -10.0)] {
            let far = on_screen(&calm, far);
            assert!(far.x >= 0.0 && far.x < SIZE as f32 && far.y >= 0.0 && far.y < SIZE as f32);
            assert_eq!(
                pixel(&still, far),
                pixel(&rippled, far),
                "far from it at {far}"
            );
        }
    }
    // Past its life it's left out.
    renderer
        .render(&with(crate::WATER_RIPPLE_LIFE + 0.1))
        .unwrap();
    assert_eq!(renderer.read_pixels(), still);
}

/// A ground map two texels wide over the pool's water (X -20 to 20):
/// dry on its left, nothing found on its right.
struct HalfDry;

impl TextureSource for HalfDry {
    fn key(&self) -> u64 {
        0x0064_7279_6861_6c66
    }
    fn size(&self) -> (u32, u32) {
        (2, 1)
    }
    fn rgba(&self) -> &[u8] {
        &[0, 0, 0, 255, 255, 255, 255, 255]
    }
    fn exact(&self) -> bool {
        true
    }
}

/// The ground map calms the waves where it says the water is shallow,
/// and where it found nothing the water is as without one, from Low (no
/// copy of the scene, and pictures drawn a level smaller: the map stays
/// whole) up.
#[test]
fn a_ground_map_calms_the_waves_where_the_water_is_shallow_and_nowhere_else() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut rough = pool(Some(0.8));
    // Murky, so the waves show over the white floor: 0.6 units of clear
    // water seen through its bent path (2026-12-29) let the floor show
    // through nearly as if dry, so calming them changed few pixels.
    for item in &mut rough.items {
        if let Some(water) = item.material.water.as_mut() {
            water.clarity = 0.5;
        }
    }
    let mut mapped = rough.clone();
    for item in &mut mapped.items {
        if item.material.water.is_some() {
            item.material.water_ground = Some(crate::WaterGround {
                texture: Arc::new(HalfDry),
                min: [-20.0, -20.0],
                size: [40.0, 40.0],
            });
        }
    }
    // Points of the water's surface on its left (the dry texel's middle
    // and a little past) and right (where nothing was found).
    let on = |point: Vec3| {
        let at = on_screen(&rough, point);
        at.x >= 0.0 && at.y >= 0.0 && at.x < SIZE as f32 && at.y < SIZE as f32
    };
    for corner in [[-10.0, -12.0], [-10.0, -5.0], [12.0, -12.0], [12.0, -5.0]] {
        assert!(
            on(Vec3::new(corner[0], 0.0, corner[1])),
            "{corner:?} is seen"
        );
    }
    let points =
        |x: f32| (0..24).map(move |i| Vec3::new(x + (i % 3) as f32, 0.0, -12.0 + (i / 3) as f32));
    for quality in [Quality::Low, Quality::Medium] {
        renderer.set_graphics(&graphics(quality));
        renderer.render(&rough).unwrap();
        let before = renderer.read_pixels();
        renderer.render(&mapped).unwrap();
        let after = renderer.read_pixels();
        let changed = |x: f32| {
            points(x)
                .filter(|&point| {
                    let at = on_screen(&rough, point);
                    let (a, b) = (pixel(&before, at), pixel(&after, at));
                    a.iter().zip(b).any(|(a, b)| a.abs_diff(b) > 4)
                })
                .count()
        };
        let calmed = changed(-10.0);
        assert!(
            calmed >= 8,
            "{quality:?}: the dry side calmed at {calmed} of 24 points"
        );
        assert_eq!(changed(10.0), 0, "{quality:?}: nothing known on the right");
    }
}

/// A shore seen from high up: its foam band is broken into flecks only
/// where they're several pixels across. Until 2026-12-22 the flecks, about
/// a unit across, were drawn however small they got, so from Lumen Pier's
/// aerial the band was a speckle of single pixels and square cells.
#[test]
fn shore_foam_seen_from_high_up_is_no_speckle_of_single_pixels() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&graphics(Quality::Medium));
    // A beach sloping into the sea along +X, 1 unit down for every 25.
    let beach = DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(400.0, 1.0, 400.0),
            glam::Quat::from_rotation_z(-0.04),
            Vec3::new(0.0, -0.5, 0.0),
        ),
        material: Material {
            base_color: [0.4, 0.35, 0.3],
            ..Material::default()
        },
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    let mut sea = water(0.0);
    sea.transform = Mat4::from_scale_rotation_translation(
        Vec3::new(400.0, 1.0, 400.0),
        glam::Quat::IDENTITY,
        Vec3::new(0.0, -0.5, 0.0),
    );
    if let Some(water) = &mut sea.material.water {
        water.foam = 1.5;
    }
    let mut list = list_of(vec![beach, sea]);
    list.sun.direction = Vec3::new(0.3, 1.0, 0.2).normalize();
    list.ambient.intensity = 0.4;
    list.shadows.enabled = false;
    // How much each foam pixel differs from the one below it, on average,
    // from `height` up: along the band (the shore runs up the screen), so
    // its edges don't count.
    let mut speckle = |height: f32| {
        list.camera = Camera {
            position: Vec3::new(30.0, height, 0.01),
            look_at: Vec3::new(30.0, 0.0, 0.0),
            fov_y_degrees: 60.0,
        };
        renderer.render(&list).unwrap();
        let pixels = renderer.read_pixels();
        let at = |x: usize, y: usize| brightness(pixel(&pixels, Vec2::new(x as f32, y as f32)));
        let (mut sum, mut count) = (0, 0);
        for y in 0..SIZE as usize - 1 {
            for x in 0..SIZE as usize {
                let here = at(x, y);
                // The foam band's pixels and their neighbours: lighter than
                // the beach and the sea.
                if here.max(at(x, y + 1)) > 330 {
                    sum += (here - at(x, y + 1)).abs();
                    count += 1;
                }
            }
        }
        assert!(
            count > 100,
            "the foam band is seen from {height} up: {count}"
        );
        sum as f32 / count as f32
    };
    let near = speckle(40.0);
    let high = speckle(160.0);
    eprintln!("speckle: {near} from 40 up, {high} from 160 up");
    // Against the near view's, or at the least 40: since 2026-12-31 the
    // near band is a smooth line (16) where it was blotchy (39), while
    // from 160 up the thin line, zigzagging across rows of pixels as the
    // swash comes in out of step along the shore, measured 39 before and
    // 36 after (32 with the torn patches behind it, near 14). Single
    // pixel flecks measured over 100.
    assert!(
        high < (near * 1.5).max(40.0),
        "from 160 up the foam's neighbouring pixels differ by {high} on average, from 40 up by {near}"
    );
}

/// A pile standing in deep water, seen from just above the surface, gets a
/// thin collar of foam where the water meets it and is seen bent through
/// the water below it, not foamed and see-through down to where the view
/// meets it, as a beach would be. Until 2026-12-22 the depth the shore
/// reads (along the view, leaned by the view's slope) counted a pile a few
/// units off as shallow water: Lumen Pier's piles stood in pale boxes with
/// flat tops and white feet at the waterline (Paul's PC, 2026-12-22).
#[test]
fn a_pile_in_deep_water_isnt_foamed_like_a_beach() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&graphics(Quality::Medium));
    let scene = |foam: f32| {
        let mut sea = water(0.15);
        if let Some(water) = &mut sea.material.water {
            water.foam = foam;
            water.clarity = 6.0;
        }
        let pile = block(
            Vec3::new(0.8, 10.0, 0.8),
            Vec3::new(0.0, -1.0, -4.0),
            [0.35, 0.3, 0.25],
        );
        // The floor 6 units down: far too deep for the shore's foam.
        let floor = block(
            Vec3::new(40.0, 1.0, 40.0),
            Vec3::new(0.0, -6.5, 0.0),
            [0.5, 0.45, 0.35],
        );
        let mut list = list_of(vec![floor, pile, sea]);
        list.camera = Camera {
            position: Vec3::new(0.0, 0.6, 4.0),
            look_at: Vec3::new(0.0, 0.0, -4.0),
            fov_y_degrees: 40.0,
        };
        list.sun.direction = Vec3::new(0.3, 1.0, 0.4).normalize();
        list.sun.intensity = 1.5;
        list.ambient.intensity = 0.4;
        list.sky.top_color = [0.2, 0.45, 1.0];
        list.sky.horizon_color = [0.6, 0.75, 1.0];
        list.sky.ground_color = [0.3, 0.35, 0.4];
        list.sky.environment_intensity = 1.0;
        list
    };
    renderer.render(&scene(0.0)).unwrap();
    renderer.render(&scene(0.0)).unwrap();
    let bare = renderer.read_pixels();
    renderer.render(&scene(0.5)).unwrap();
    let foamed = renderer.read_pixels();
    // Foam half a unit deep: only a collar round the pile's foot.
    let row = SIZE as usize * 4;
    let half = SIZE as usize / 2;
    let whitened = foamed[half * row..]
        .chunks(4)
        .zip(bare[half * row..].chunks(4))
        .filter(|(a, b)| {
            brightness([a[0], a[1], a[2], 255]) > brightness([b[0], b[1], b[2], 255]) + 24
        })
        .count();
    eprintln!("{whitened} pixels of the water's lower half foamed");
    assert!(
        whitened < 40,
        "{whitened} pixels of the water in front of the pile foamed, as if it were a beach"
    );
}

/// A boat's wake (2026-12-29, the ferry): open water seen from high up,
/// a 30-unit hull heading along -Z at 15 units a second, its bow at Z -20
/// and its trail back to Z 200.
fn wake_water(with_wake: bool) -> DrawList {
    let mut sea = water(0.0);
    sea.transform = Mat4::from_scale_rotation_translation(
        Vec3::new(600.0, 1.0, 600.0),
        glam::Quat::IDENTITY,
        Vec3::new(0.0, -0.5, 0.0),
    );
    let mut list = open_water(true, false);
    list.items = vec![sea];
    list.camera = Camera {
        position: Vec3::new(0.0, 190.0, 110.0),
        look_at: Vec3::new(0.0, 0.0, 40.0),
        fov_y_degrees: 70.0,
    };
    list.sun.direction = Vec3::new(0.3, 0.9, 0.3).normalize();
    list.sun.intensity = 2.0;
    if with_wake {
        list.water_wakes.push(crate::WaterWake {
            bow: Vec3::new(0.0, 0.0, -20.0),
            heading: [0.0, -1.0],
            length: 30.0,
            beam: 10.0,
            speed: 15.0,
            churn: 0.0,
            trail: (0..23)
                .map(|k| crate::WakePoint {
                    at: Vec3::new(0.0, 0.0, -20.0 + 10.0 * k as f32),
                    age: 10.0 * k as f32 / 15.0,
                    speed: 15.0,
                })
                .collect(),
        });
    }
    list
}

/// Behind a boat its wake whitens a band its beam wide behind the stern
/// and shapes waves out in a V a third as wide as it's long; ahead of it,
/// and outside the V, the water is as it was.
#[test]
fn a_boats_wake_foams_behind_its_stern_and_spreads_in_a_v_and_nowhere_else() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&graphics(Quality::Medium));
    let calm = wake_water(false);
    let waked = wake_water(true);
    renderer.render(&calm).unwrap();
    let still = renderer.read_pixels();
    renderer.render(&waked).unwrap();
    let after = renderer.read_pixels();
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS") {
        let path = std::path::Path::new(&folder).join("water-wake.rgba");
        std::fs::write(path, &after).unwrap();
    }
    let all = 0..SIZE as usize;
    assert!(changed_pixels(&still, &after, all) > 400, "the wake shows");
    // The band behind the stern is whiter.
    let band = [Vec3::new(0.0, 0.0, 40.0), Vec3::new(0.0, 0.0, 70.0)];
    for at in band {
        let (s, a) = (
            pixel(&still, on_screen(&calm, at)),
            pixel(&after, on_screen(&calm, at)),
        );
        assert!(
            brightness(a) > brightness(s) + 30,
            "foam at {at}: {s:?} then {a:?}"
        );
    }
    // Ahead of the bow and well outside the V (100 behind the bow, the
    // arms are 40 out), nothing.
    for at in [
        Vec3::new(0.0, 0.0, -70.0),
        Vec3::new(95.0, 0.0, 80.0),
        Vec3::new(-95.0, 0.0, 80.0),
    ] {
        let p = on_screen(&calm, at);
        assert!(
            p.x >= 0.0 && p.y >= 0.0 && p.x < SIZE as f32 && p.y < SIZE as f32,
            "{at} on screen"
        );
        assert_eq!(pixel(&still, p), pixel(&after, p), "nothing at {at}");
    }
    // Over its life it's gone.
    let mut old = waked.clone();
    for point in &mut old.water_wakes[0].trail {
        point.age += crate::WATER_WAKE_LIFE;
    }
    old.water_wakes[0].speed = 0.0;
    renderer.render(&old).unwrap();
    let gone = renderer.read_pixels();
    let rows = (SIZE as usize / 2)..SIZE as usize;
    assert!(
        changed_pixels(&still, &gone, rows) < 40,
        "a long-gone wake leaves nothing"
    );
}
