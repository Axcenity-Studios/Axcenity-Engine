//! A night's sky and its lights: stars as points, mostly faint, none on the
//! horizon; bloom that keeps a lamp's glow close round it.

use super::*;

/// The frame size these tests draw at.
const SIZE: usize = 160;

/// How bright each pixel is (the sum of its channels), row by row.
fn brightness(pixels: &[u8]) -> Vec<f32> {
    pixels
        .chunks(4)
        .map(|pixel| pixel[..3].iter().map(|&c| f32::from(c)).sum())
        .collect()
}

fn draw(device: &wgpu::Device, queue: &wgpu::Queue, list: &DrawList) -> Vec<f32> {
    let mut renderer = TextureRenderer::new(device, queue, SIZE as u32, SIZE as u32);
    renderer.render(list).unwrap();
    brightness(&renderer.read_pixels())
}

/// A black night sky with the stars out, seen looking toward `look_at`.
fn night_toward(look_at: Vec3) -> DrawList {
    let mut list = list_of(Vec::new());
    list.sky.stars = 1.0;
    list.sun.intensity = 0.0;
    list.camera = Camera {
        position: Vec3::ZERO,
        look_at,
        fov_y_degrees: 70.0,
    };
    list
}

/// The pixels brighter than every one round them: the stars' middles.
fn peaks(light: &[f32]) -> Vec<(usize, usize, f32)> {
    let at = |x: usize, y: usize| light[y * SIZE + x];
    let mut found = Vec::new();
    for y in 1..SIZE - 1 {
        for x in 1..SIZE - 1 {
            let here = at(x, y);
            // (Past the dither's shade of noise.)
            if here < 20.0 {
                continue;
            }
            let round = [
                (0, 1),
                (2, 1),
                (1, 0),
                (1, 2),
                (0, 0),
                (2, 0),
                (0, 2),
                (2, 2),
            ];
            if round
                .iter()
                .all(|&(dx, dy)| at(x + dx - 1, y + dy - 1) < here)
            {
                found.push((x, y, here));
            }
        }
    }
    found
}

#[test]
fn stars_are_points_mostly_faint_and_none_on_the_horizon() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let overhead = draw(&device, &queue, &night_toward(Vec3::new(0.0, 1.0, -0.01)));
    let stars = peaks(&overhead);
    assert!(stars.len() > 40, "a sky full of stars: {}", stars.len());

    // Points: round a star's middle, its light is mostly gone a pixel away.
    let mut wide = 0;
    for &(x, y, peak) in &stars {
        let round = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
        wide += round
            .iter()
            .filter(|&&(rx, ry)| overhead[ry * SIZE + rx] > peak * 0.6)
            .count();
    }
    let per_star = wide as f32 / stars.len() as f32;
    assert!(
        per_star < 0.8,
        "points, not blobs: {per_star} bright neighbours a star"
    );

    // Mostly faint, a few bright.
    let mut light: Vec<f32> = stars.iter().map(|star| star.2).collect();
    light.sort_by(f32::total_cmp);
    let median = light[light.len() / 2];
    let brightest = light[light.len() - 1];
    let bright = light.iter().filter(|&&l| l > brightest * 0.5).count();
    assert!(
        median < brightest * 0.35 && bright * 10 < light.len(),
        "mostly faint: median {median}, brightest {brightest}, {bright} of {} past half",
        light.len()
    );

    // Toward the horizon they fade out: none in the lowest rows above it.
    let level = draw(&device, &queue, &night_toward(Vec3::new(0.0, 0.0, -1.0)));
    // Rows 80 to 85 look out from 0 to about 2.5 degrees up.
    let low: f32 = (SIZE / 2 - 5..SIZE / 2)
        .flat_map(|y| level[y * SIZE..][..SIZE].iter().copied())
        .fold(0.0, f32::max);
    assert!(low < 20.0, "no stars on the horizon: {low}");
}

#[test]
fn bloom_keeps_its_light_close_to_a_lamp() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let lamp = DrawItem {
        material: Material {
            base_color: [0.0; 3],
            emissive: [12.0, 12.0, 12.0],
            ..Material::default()
        },
        transform: Mat4::from_scale_rotation_translation(
            Vec3::splat(0.5),
            glam::Quat::IDENTITY,
            Vec3::new(0.0, 0.0, -10.0),
        ),
        ..big_block()
    };
    let mut list = list_of(vec![lamp]);
    list.post.enabled = true;
    list.post.bloom_enabled = true;
    list.post.bloom_intensity = 0.35;
    list.post.bloom_threshold = 1.0;
    let light = draw(&device, &queue, &list);
    let row = SIZE / 2;
    let at = |x: usize| light[row * SIZE + x];
    // The lamp is pixels 77 to 82; 74 is just outside, 44 far out.
    let lamp_edge = (0..SIZE)
        .find(|&x| at(x) > 700.0)
        .expect("the lamp is drawn");
    let near = at(lamp_edge - 4);
    let far = at(lamp_edge - 34);
    eprintln!("edge {lamp_edge}, near {near}, far {far}");
    assert!(near > 30.0, "it glows past its edge: {near}");
    assert!(
        far * 2.5 < near,
        "the glow dies away: {far} far against {near} near"
    );
}
