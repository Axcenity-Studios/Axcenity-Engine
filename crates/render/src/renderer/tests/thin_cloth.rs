//! Light through thin cloth that doesn't hang (a material file's
//! `translucency`: an awning, a blind; `Material::thin_cloth`): lit as a
//! drape, so seen from its shady side it glows in its own colour, not in
//! a leaf's yellow green.

use glam::Vec3;

use super::*;
use crate::GraphicsSettings;
use crate::graphics::{AntiAliasing, Quality};

/// The frame size, square.
const SIZE: u32 = 64;

/// An orange card (a thin block) at the origin facing +Z, the sun high
/// behind it, no sky, seen from its shady side: its middle's linear red
/// and green.
fn through(device: &wgpu::Device, queue: &wgpu::Queue, translucency: f32, thin: bool) -> Vec3 {
    seen(device, queue, translucency, (thin, false), false)
}

/// The orange card, as thin cloth or (`glass`) thin glass, seen from its
/// shady side or (`sunny`) the side the sun is on: its middle's linear
/// colour.
fn seen(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    translucency: f32,
    (thin, glass): (bool, bool),
    sunny: bool,
) -> Vec3 {
    let card = DrawItem {
        transform: glam::Mat4::from_scale(Vec3::new(8.0, 8.0, 0.05)),
        material: Material {
            base_color: [0.85, 0.35, 0.08],
            roughness: 0.8,
            translucency,
            thin_cloth: thin,
            thin_glass: glass,
            ..Material::default()
        },
        casts_shadow: false,
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    let mut list = list_of(vec![card]);
    list.sky = Sky {
        top_color: [0.0; 3],
        horizon_color: [0.0; 3],
        ground_color: [0.0; 3],
        environment_intensity: 0.0,
        ..Sky::default()
    };
    list.sun.direction = Vec3::new(0.0, -0.3, -1.0).normalize();
    list.sun.intensity = 2.0;
    list.ambient.intensity = 0.0;
    list.shadows.enabled = false;
    list.camera = Camera {
        position: Vec3::new(0.0, -3.0, if sunny { -10.0 } else { 10.0 }),
        look_at: Vec3::ZERO,
        fov_y_degrees: 30.0,
    };
    let mut renderer = TextureRenderer::new(device, queue, SIZE, SIZE);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ..msaa_preset(Quality::High)
    });
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    let at = (SIZE as usize / 2 * SIZE as usize + SIZE as usize / 2) * 4;
    lighting::linear_color([
        f32::from(pixels[at]) / 255.0,
        f32::from(pixels[at + 1]) / 255.0,
        f32::from(pixels[at + 2]) / 255.0,
    ])
}

#[test]
fn thin_cloth_lit_from_behind_glows_in_its_own_colour() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let solid = through(&device, &queue, 0.0, false);
    let cloth = through(&device, &queue, 0.4, true);
    let leaf = through(&device, &queue, 0.4, false);
    eprintln!("solid {solid}, thin cloth {cloth}, as a leaf {leaf}");
    assert!(
        cloth.x > solid.x + 0.02,
        "light comes through: {cloth} vs {solid}"
    );
    // Orange stays orange: red well over green, as the cloth's own colour
    // has it. A leaf's light through turns it toward yellow green.
    assert!(cloth.x > cloth.y * 1.8, "its own colour: {cloth}");
    assert!(
        cloth.x / cloth.y.max(1e-4) > leaf.x / leaf.y.max(1e-4),
        "not a leaf's: {cloth} vs {leaf}"
    );
}

#[test]
fn thin_glass_glows_from_the_shady_side_and_is_dark_from_the_sunny_one() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let cloth = seen(&device, &queue, 1.0, (true, false), false);
    let glass = seen(&device, &queue, 1.0, (true, true), false);
    let cloth_front = seen(&device, &queue, 1.0, (true, false), true);
    let glass_front = seen(&device, &queue, 1.0, (true, true), true);
    eprintln!(
        "behind: cloth {cloth}, glass {glass}; sunny side: cloth {cloth_front}, glass {glass_front}"
    );
    // From the shady side its colour is the sun's light through it, as
    // bright as cloth's or brighter (no reflection holds it back) and as
    // orange.
    assert!(glass.x >= cloth.x * 0.95, "glows: {glass} vs {cloth}");
    assert!(glass.x > glass.y * 1.8, "its own colour: {glass}");
    // From the sunny side its face keeps little of the sun: far darker
    // than cloth there, and darker than it glows from behind.
    assert!(
        glass_front.x < cloth_front.x * 0.3,
        "dark: {glass_front} vs {cloth_front}"
    );
    assert!(glass_front.x < glass.x * 0.5, "{glass_front} vs {glass}");
}
