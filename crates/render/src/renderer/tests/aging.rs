//! A Weathering's look (`Material::aging`, aging.wgsl): moss greens a wall
//! near its foot, rust reddens metal, grime darkens, peeling paint shows
//! the pale plaster under a dark paint, and none changes nothing.

use glam::{Mat4, Quat, Vec3};

use super::*;

/// A wall 3 units tall and 4 wide facing the camera, its foot on the
/// ground, lit by a sun over the camera's shoulder, with `aging`.
fn wall(
    renderer: &mut TextureRenderer,
    color: [f32; 3],
    metalness: f32,
    aging: Option<Aging>,
) -> Vec<u8> {
    let mut wall = item(Shape::Block, Vec3::new(0.0, 0.0, -5.0), 1.0);
    wall.transform = Mat4::from_scale_rotation_translation(
        Vec3::new(4.0, 3.0, 0.5),
        Quat::IDENTITY,
        Vec3::new(0.0, 0.0, -5.0),
    );
    wall.casts_shadow = false;
    wall.material = Material {
        base_color: color,
        metalness,
        roughness: if metalness > 0.5 { 0.4 } else { 0.8 },
        aging,
        ..Material::default()
    };
    let mut list = list_of(vec![wall]);
    list.sun = Sun {
        direction: Vec3::new(0.2, 0.4, 1.0).normalize(),
        color: [1.0; 3],
        intensity: 2.0,
    };
    list.ambient.intensity = 0.4;
    renderer.render(&list).unwrap();
    renderer.read_pixels()
}

/// The wall's pixels' mean red, green and blue (black pixels are the sky).
fn mean(pixels: &[u8]) -> [f32; 3] {
    let mut sum = [0.0_f32; 3];
    let mut count = 0.0_f32;
    for p in pixels.chunks_exact(4) {
        if u16::from(p[0]) + u16::from(p[1]) + u16::from(p[2]) < 6 {
            continue;
        }
        for (total, &channel) in sum.iter_mut().zip(p) {
            *total += f32::from(channel);
        }
        count += 1.0;
    }
    sum.map(|total| total / count.max(1.0))
}

/// How many of the wall's pixels are brighter than `level` on every channel.
fn bright_pixels(pixels: &[u8], level: u8) -> usize {
    pixels
        .chunks_exact(4)
        .filter(|p| p[0] > level && p[1] > level && p[2] > level)
        .count()
}

/// Whether two pictures are the same but for a renderer's frame-to-frame
/// noise (a few bytes a step or two apart).
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(&a, &b)| a.abs_diff(b) <= 3)
}

fn only(set: impl FnOnce(&mut Aging)) -> Option<Aging> {
    let mut aging = Aging {
        damp_height: 3.0,
        ..Aging::default()
    };
    set(&mut aging);
    Some(aging)
}

#[test]
fn a_weathering_greens_rusts_dirties_and_peels_a_wall_and_none_changes_nothing() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // One renderer for every picture: lavapipe runs out of memory with a
    // renderer each.
    let gpu = &mut TextureRenderer::new(&device, &queue, 64, 64);
    let stone = [0.5, 0.48, 0.45];
    let plain = wall(gpu, stone, 0.0, None);
    assert!(
        same(&wall(gpu, stone, 0.0, Some(Aging::default())), &plain),
        "an aging of nothing draws as before"
    );

    let mossy = wall(gpu, stone, 0.0, only(|aging| aging.moss = 1.0));
    let (before, after) = (mean(&plain), mean(&mossy));
    eprintln!("moss: {before:?} -> {after:?}");
    assert!(
        after[1] / after[0] > 1.1 * before[1] / before[0],
        "moss greens the wall's foot"
    );

    let grey_metal = [0.55, 0.55, 0.56];
    let bare = wall(gpu, grey_metal, 1.0, None);
    let rusty = wall(gpu, grey_metal, 1.0, only(|aging| aging.rust = 1.0));
    let (before, after) = (mean(&bare), mean(&rusty));
    eprintln!("rust: {before:?} -> {after:?}");
    assert!(
        after[0] / after[2].max(1.0) > 1.3 * before[0] / before[2].max(1.0),
        "rust reddens metal"
    );
    // Rust is only on metal: the stone wall takes none.
    assert!(same(
        &wall(gpu, stone, 0.0, only(|aging| aging.rust = 1.0)),
        &plain
    ));

    let dirty = wall(gpu, stone, 0.0, only(|aging| aging.grime = 1.0));
    let (before, after) = (mean(&plain), mean(&dirty));
    eprintln!("grime: {before:?} -> {after:?}");
    assert!(after.iter().sum::<f32>() < 0.95 * before.iter().sum::<f32>());

    let dark_paint = [0.08, 0.12, 0.2];
    let painted = wall(gpu, dark_paint, 0.0, None);
    let peeling = wall(gpu, dark_paint, 0.0, only(|aging| aging.peel = 1.0));
    let (before, after) = (bright_pixels(&painted, 90), bright_pixels(&peeling, 90));
    eprintln!("peel: {before} -> {after} pale pixels");
    assert!(after > before + 40, "the plaster under the paint shows");
}
