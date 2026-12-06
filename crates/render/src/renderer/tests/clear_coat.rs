//! A material's clear coat (`Material::clear_coat`): a varnish over the
//! surface that reflects the light sharply and white on top of a matte
//! colour, dims what's under it by what it reflects, and changes nothing
//! when there's none.

use glam::{Mat4, Quat, Vec3};

use super::*;

/// A matte red ball under a sun shining from over the camera's shoulder,
/// in an otherwise black world, with a coat of `coat` at `roughness`.
fn ball((device, queue): (&wgpu::Device, &wgpu::Queue), coat: f32, roughness: f32) -> Vec<u8> {
    let mut ball = item(Shape::Sphere, Vec3::new(0.0, 0.0, -4.0), 1.0);
    ball.transform = Mat4::from_scale_rotation_translation(
        Vec3::splat(2.0),
        Quat::IDENTITY,
        Vec3::new(0.0, 0.0, -4.0),
    );
    ball.casts_shadow = false;
    ball.material = Material {
        base_color: [0.6, 0.08, 0.06],
        roughness: 0.8,
        clear_coat: coat,
        clear_coat_roughness: roughness,
        ..Material::default()
    };
    let mut list = list_of(vec![ball]);
    list.sun = Sun {
        direction: Vec3::new(0.3, 0.4, 1.0).normalize(),
        color: [1.0; 3],
        intensity: 2.0,
    };
    list.ambient.intensity = 0.1;
    let mut renderer = TextureRenderer::new(device, queue, 96, 96);
    renderer.render(&list).unwrap();
    renderer.read_pixels()
}

/// The whitest pixel: the highest of each pixel's lowest channel.
fn whitest(pixels: &[u8]) -> u8 {
    pixels
        .chunks_exact(4)
        .map(|p| p[0].min(p[1]).min(p[2]))
        .max()
        .unwrap_or(0)
}

/// How many pixels are mostly red.
fn red_pixels(pixels: &[u8]) -> usize {
    pixels
        .chunks_exact(4)
        .filter(|p| p[0] > 30 && u16::from(p[0]) > 2 * u16::from(p[1]))
        .count()
}

/// The sum of every pixel's red, green and blue.
fn total(pixels: &[u8]) -> u64 {
    pixels
        .chunks_exact(4)
        .map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2]))
        .sum()
}

#[test]
fn a_clear_coat_adds_a_sharp_white_highlight_over_a_matte_colour_and_none_changes_nothing() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let gpu = (&device, &queue);
    let plain = ball(gpu, 0.0, 0.05);
    // No coat: its roughness changes nothing.
    assert!(ball(gpu, 0.0, 0.6) == plain, "no coat draws as before");

    let coated = ball(gpu, 1.0, 0.05);
    let (before, after) = (whitest(&plain), whitest(&coated));
    eprintln!(
        "whitest {before} -> {after}, total {} -> {}",
        total(&plain),
        total(&coated)
    );
    // Matte red has no white in it; the coat's highlight is the sun's own
    // colour.
    assert!(
        before < 60,
        "a matte red ball has no white highlight: {before}"
    );
    assert!(after > 200, "the coat reflects the sun white: {after}");
    // Most of it is still the same red: the coat is clear.
    let (red_before, red_after) = (red_pixels(&plain), red_pixels(&coated));
    assert!(
        red_after * 10 > red_before * 9,
        "the colour shows through the coat: {red_after} of {red_before} red pixels"
    );

    // A rougher coat spreads its highlight: wider and dimmer.
    let rough = ball(gpu, 1.0, 0.5);
    let spread = whitest(&rough);
    assert!(
        spread < after,
        "a rough coat's highlight is dimmer: {spread} vs {after}"
    );

    // Half a coat reflects less than a whole one.
    let half = ball(gpu, 0.5, 0.05);
    let half_white = whitest(&half);
    assert!(
        half_white < after || after == 255,
        "half a coat: {half_white} vs {after}"
    );
    assert!(
        half_white > before + 50,
        "half a coat still shines: {half_white}"
    );
}
