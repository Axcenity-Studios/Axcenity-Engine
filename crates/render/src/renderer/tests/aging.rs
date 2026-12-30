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
    wall_under(renderer, color, metalness, aging, None)
}

/// [`wall`] with `field` as the weather field round it.
fn wall_under(
    renderer: &mut TextureRenderer,
    color: [f32; 3],
    metalness: f32,
    aging: Option<Aging>,
    field: Option<std::sync::Arc<crate::WeatherField>>,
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
    list.weather_field = field;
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

/// A weather field round the wall whose every cell is under a roof 200
/// units up that lets none of the sky in: a room's inside.
fn shut_in() -> std::sync::Arc<crate::WeatherField> {
    let size = 64u32;
    std::sync::Arc::new(crate::WeatherField {
        origin: [-128.0, -128.0],
        cell_size: 4.0,
        size,
        cells: vec![[200.0, 0.0, 0.0, 0.0]; (size * size) as usize],
        prints: None,
        far: None,
        shelter: None,
    })
}

/// What the weather can't reach (the field says the wall is under a roof
/// and shut in, as a room's walls are) takes only the Weathering's
/// `Indoors` share: a wall in a room peels far less than one out in the
/// weather, and with `Indoors` 1 as much. (Until 2026-12-30 a room's trim
/// peeled as the outside did: the aging read the rain falling now, all
/// out in it in dry weather.)
#[test]
fn a_wall_the_weather_cant_reach_ages_by_its_indoors_share() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let gpu = &mut TextureRenderer::new(&device, &queue, 64, 64);
    let dark_paint = [0.08, 0.12, 0.2];
    let peeling = |indoors: f32| {
        only(|aging| {
            aging.peel = 1.0;
            aging.indoors = indoors;
        })
    };
    let mut pale = |aging: Option<Aging>, field: Option<std::sync::Arc<crate::WeatherField>>| {
        bright_pixels(&wall_under(gpu, dark_paint, 0.0, aging, field), 40)
    };
    let inside_new = pale(None, Some(shut_in()));
    let inside = pale(peeling(0.2), Some(shut_in()));
    let inside_on_purpose = pale(peeling(1.0), Some(shut_in()));
    let outside_new = pale(None, None);
    let outside = pale(peeling(0.2), None);
    eprintln!(
        "pale pixels: inside {inside_new} new, {inside} at 0.2, {inside_on_purpose} at 1; \
         outside {outside_new} new, {outside} at 0.2"
    );
    // Out in the weather it peels whatever `Indoors` says.
    assert!(outside > outside_new + 40, "outside peels");
    // Inside, a fifth of the share: far fewer flakes than at the whole.
    let some = inside.saturating_sub(inside_new);
    let all = inside_on_purpose.saturating_sub(inside_new);
    assert!(all > 40, "aged on purpose, the inside peels: {all}");
    assert!(some * 4 < all, "a room peels far less: {some} of {all}");
}

/// How often the wall's peeled pixels (brighter than `level`) change to
/// paint and back: along its rows, then down its columns.
fn changes(pixels: &[u8], size: u32, level: u8) -> (usize, usize) {
    let peeled = |x: u32, y: u32| {
        let p = &pixels[((y * size + x) * 4) as usize..][..3];
        p.iter().all(|&c| c > level)
    };
    let (mut across, mut down) = (0, 0);
    for y in 0..size - 1 {
        for x in 0..size - 1 {
            across += usize::from(peeled(x, y) != peeled(x + 1, y));
            down += usize::from(peeled(x, y) != peeled(x, y + 1));
        }
    }
    (across, down)
}

#[test]
fn paint_on_wood_peels_in_strips_along_its_grain() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let size = 96;
    let gpu = &mut TextureRenderer::new(&device, &queue, size, size);
    let dark_paint = [0.08, 0.1, 0.25];
    let mut peeled_along = |grain: [f32; 3]| {
        let pixels = wall(
            gpu,
            dark_paint,
            0.0,
            only(|aging| {
                aging.peel = 0.27;
                aging.wood_under = true;
                aging.grain = Some(grain);
            }),
        );
        changes(&pixels, size, 60)
    };
    // Up the wall (a picket), then along it (a rail), at a share that
    // leaves some paint low on the wall too: the whole wall stands in the
    // band near the ground where paint peels most. (Peeling also grows
    // toward the ground, which adds changes down the wall: measured 640
    // across and 188 down with the grain up, 148 and 710 along.)
    // (As long as half the wall, 3 tall and 4 wide, so its ends are its
    // edges.)
    let (up_across, up_down) = peeled_along([0.0, 1.5, 0.0]);
    let (along_across, along_down) = peeled_along([2.0, 0.0, 0.0]);
    eprintln!("grain up: {up_across} across, {up_down} down; along: {along_across}, {along_down}");
    assert!(
        up_across > 0 && along_down > 0,
        "some paint peels and some stays"
    );
    assert!(
        up_down * 3 < up_across * 2,
        "grain up: strips run up the wall ({up_down} changes down, {up_across} across)"
    );
    assert!(
        along_across * 3 < along_down * 2,
        "grain along: strips run along it ({along_across} changes across, {along_down} down)"
    );
}
