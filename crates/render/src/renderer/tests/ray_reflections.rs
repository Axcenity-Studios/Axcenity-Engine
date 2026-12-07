//! Ray traced reflections (RL4, renderer/ray_reflections.rs): a glossy
//! floor shows what's off the screen above it, a rough one is left to the
//! reflection probes, Low traces at half size, and turning them off (or a
//! GPU without ray queries) frees the pass and draws as before.

use super::*;
use crate::{RayTracedReflections, Weather};

/// The frame size, square.
const SIZE: u32 = 96;

fn skipped() {
    eprintln!("skipped: no GPU with hardware ray tracing on this machine");
}

fn reflections(setting: RayTracedReflections) -> crate::GraphicsSettings {
    crate::GraphicsSettings {
        anti_aliasing: Some(crate::AntiAliasing::Off),
        ray_traced_reflections: Some(setting),
        ..msaa_default()
    }
}

/// A white metal floor of `roughness` under a black sky, seen from low
/// over it, looking down, with a glowing red block high above it: above
/// the top of the frame, but where the floor mirrors it on screen.
fn mirror_floor(roughness: f32) -> DrawList {
    let block = |size: Vec3, position: Vec3, material: Material| DrawItem {
        transform: Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, position),
        material,
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    let floor = block(
        Vec3::new(40.0, 1.0, 40.0),
        Vec3::new(0.0, -0.5, 0.0),
        Material {
            base_color: [1.0; 3],
            metalness: 1.0,
            roughness,
            ..Material::default()
        },
    );
    let red = block(
        Vec3::new(12.0, 4.0, 1.0),
        Vec3::new(0.0, 10.0, -10.0),
        Material {
            base_color: [0.0; 3],
            emissive: [1.0, 0.0, 0.0],
            ..Material::default()
        },
    );
    let mut list = list_of(vec![floor, red]);
    list.camera = Camera {
        position: Vec3::new(0.0, 2.0, 12.0),
        look_at: Vec3::new(0.0, -4.0, -10.0),
        fov_y_degrees: 60.0,
    };
    list.sun.direction = Vec3::new(0.0, 1.0, 1.0).normalize();
    list.sun.intensity = 0.0;
    list.ambient.intensity = 0.2;
    list.shadows.enabled = false;
    list
}

/// Where `point` is drawn in a `SIZE`-square frame of `list`, in pixels.
fn on_screen(list: &DrawList, point: Vec3) -> (f32, f32) {
    let clip = view_projection(list, 1.0) * point.extend(1.0);
    let ndc = clip.truncate() / clip.w;
    (
        (ndc.x * 0.5 + 0.5) * SIZE as f32,
        (0.5 - ndc.y * 0.5) * SIZE as f32,
    )
}

/// The pixel where the floor mirrors the red block's middle.
fn mirrored(renderer: &mut TextureRenderer, list: &DrawList) -> [u8; 4] {
    renderer.render(list).unwrap();
    let pixels = renderer.read_pixels();
    let (x, y) = on_screen(list, Vec3::new(0.0, -10.0, -10.0));
    let at = (y as usize * SIZE as usize + x as usize) * 4;
    pixels[at..at + 4].try_into().unwrap()
}

#[test]
fn a_mirror_floor_shows_the_red_block_off_the_screen_above_it() {
    let Some((device, queue)) = ray_test_device() else {
        return skipped();
    };
    let list = mirror_floor(0.0);
    let (_, block_y) = on_screen(&list, Vec3::new(0.0, 8.0, -10.0));
    assert!(block_y < 0.0, "the block is above the frame");
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&reflections(RayTracedReflections::Off));
    let probes = mirrored(&mut renderer, &list);
    for setting in [RayTracedReflections::Medium, RayTracedReflections::Low] {
        renderer.set_graphics(&reflections(setting));
        let traced = mirrored(&mut renderer, &list);
        assert!(renderer.scene.ray_reflections.is_some());
        assert!(renderer.stats().ray_tracing.instances >= 2);
        assert!(
            traced[0] > probes[0] + 60 && traced[0] > traced[1] + 60,
            "{setting:?}: rays find the red block: {probes:?} -> {traced:?}"
        );
    }
}

#[test]
fn a_rough_floor_is_left_to_the_reflection_probes() {
    let Some((device, queue)) = ray_test_device() else {
        return skipped();
    };
    // Rougher than High's cutoff (0.5).
    let list = mirror_floor(0.8);
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&reflections(RayTracedReflections::Off));
    renderer.render(&list).unwrap();
    let probes = renderer.read_pixels();
    renderer.set_graphics(&reflections(RayTracedReflections::High));
    renderer.render(&list).unwrap();
    assert!(renderer.scene.ray_reflections.is_some());
    assert_eq!(renderer.read_pixels(), probes);
}

#[test]
fn turning_them_off_frees_the_pass_and_draws_as_before() {
    let Some((device, queue)) = ray_test_device() else {
        return skipped();
    };
    let list = mirror_floor(0.0);
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&reflections(RayTracedReflections::Off));
    renderer.render(&list).unwrap();
    let before = renderer.read_pixels();
    renderer.set_graphics(&reflections(RayTracedReflections::High));
    renderer.render(&list).unwrap();
    assert_ne!(renderer.read_pixels(), before);
    renderer.set_graphics(&reflections(RayTracedReflections::Off));
    renderer.render(&list).unwrap();
    assert!(renderer.scene.ray_reflections.is_none());
    assert_eq!(
        renderer.stats().ray_tracing,
        crate::RayTracingStats::default()
    );
    assert_eq!(renderer.read_pixels(), before);
}

#[test]
fn without_ray_queries_they_are_off_with_a_note() {
    let Some((device, queue)) = test_device() else {
        return skipped();
    };
    let list = mirror_floor(0.0);
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&reflections(RayTracedReflections::Off));
    renderer.render(&list).unwrap();
    let before = renderer.read_pixels();
    renderer.set_graphics(&reflections(RayTracedReflections::High));
    renderer.render(&list).unwrap();
    assert_eq!(
        renderer.graphics().ray_traced_reflections,
        RayTracedReflections::Off
    );
    assert!(
        renderer
            .graphics()
            .notes
            .iter()
            .any(|note| note.contains("reflections are off"))
    );
    assert!(renderer.scene.ray_reflections.is_none());
    assert_eq!(renderer.read_pixels(), before);
}

/// A white mirror wall standing on ground of `ground` color, seen from a
/// little above, looking down at its foot: it mirrors the ground between.
fn mirror_wall(ground: [f32; 3], sun: f32, ambient: f32) -> DrawList {
    let block = |size: Vec3, position: Vec3, material: Material| DrawItem {
        transform: Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, position),
        material,
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    let earth = block(
        Vec3::new(60.0, 1.0, 60.0),
        Vec3::new(0.0, -0.5, 0.0),
        Material {
            base_color: ground,
            roughness: 0.9,
            ..Material::default()
        },
    );
    let wall = block(
        Vec3::new(20.0, 8.0, 0.5),
        Vec3::new(0.0, 4.0, -6.0),
        Material {
            base_color: [1.0; 3],
            metalness: 1.0,
            roughness: 0.0,
            ..Material::default()
        },
    );
    let mut list = list_of(vec![earth, wall]);
    list.camera = Camera {
        position: Vec3::new(0.0, 3.0, 6.0),
        look_at: Vec3::new(0.0, 1.0, -6.0),
        fov_y_degrees: 50.0,
    };
    list.sun.direction = Vec3::new(0.3, 1.0, 0.5).normalize();
    list.sun.intensity = sun;
    list.ambient.intensity = ambient;
    list.shadows.enabled = false;
    list
}

/// The ground in front of the wall, and the wall's foot mirroring it, as
/// the sum of their red, green and blue.
fn ground_and_mirrored(renderer: &mut TextureRenderer, list: &DrawList) -> (u32, u32) {
    renderer.render(list).unwrap();
    let pixels = renderer.read_pixels();
    let at = |point: Vec3| {
        let (x, y) = on_screen(list, point);
        let at = (y as usize * SIZE as usize + x as usize) * 4;
        pixels[at..at + 3]
            .iter()
            .map(|&c| u32::from(c))
            .sum::<u32>()
    };
    (
        at(Vec3::new(0.0, 0.0, -2.0)),
        at(Vec3::new(0.0, 0.6, -5.74)),
    )
}

/// Paul's Overgrown Street feedback (2026-12-07): a glossy picket fence
/// was black at its foot. Rays don't give the hit's normal, and the ground
/// a nearly level ray met was lit as if it faced back along the ray,
/// upright and away from the sun.
#[test]
fn a_mirror_wall_shows_the_sunlit_ground_at_its_foot() {
    let Some((device, queue)) = ray_test_device() else {
        return skipped();
    };
    let list = mirror_wall([0.3; 3], 1.0, 0.0);
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&reflections(RayTracedReflections::Off));
    let (_, probes) = ground_and_mirrored(&mut renderer, &list);
    renderer.set_graphics(&reflections(RayTracedReflections::High));
    let (ground, mirrored) = ground_and_mirrored(&mut renderer, &list);
    assert!(renderer.scene.ray_reflections.is_some());
    eprintln!("ground {ground}, mirrored {mirrored} (probes {probes})");
    assert!(ground > 60, "the ground is lit: {ground}");
    assert!(
        mirrored > probes + 40 && mirrored * 10 > ground * 6,
        "the wall mirrors the sunlit ground: {mirrored} vs {ground}"
    );
}

/// The same fence in the snow: the rays have no snow, so they found the
/// dark earth under it. A mirror wall on dark ground under whole snow
/// cover shows the snow in front of it.
#[test]
fn a_glossy_wall_in_the_snow_mirrors_the_snow_not_the_earth_under_it() {
    let Some((device, queue)) = ray_test_device() else {
        return skipped();
    };
    let mut list = mirror_wall([0.04, 0.03, 0.02], 1.0, 0.3);
    list.weather = Weather {
        wetness: 0.0,
        snow: 1.0,
        ..Weather::default()
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&reflections(RayTracedReflections::High));
    let (snow, mirrored) = ground_and_mirrored(&mut renderer, &list);
    assert!(renderer.scene.ray_reflections.is_some());
    list.weather = Weather::default();
    let (earth, mirrored_earth) = ground_and_mirrored(&mut renderer, &list);
    eprintln!("snow {snow}, mirrored {mirrored}; earth {earth}, mirrored {mirrored_earth}");
    assert!(snow > earth + 200, "the ground is snowy: {snow} vs {earth}");
    assert!(
        mirrored > mirrored_earth + 60 && mirrored * 10 > snow * 9,
        "the wall mirrors the snow, not the dark earth: {mirrored} vs {mirrored_earth}, snow {snow}"
    );
}
