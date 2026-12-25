//! Wet scenery stays dark: a soaked bark top and the ground round it,
//! under a canopy and in the open, against the same dry. Paul's Overgrown
//! Street in rain (2026-12-25): "everything is appearing white off in the
//! distance", the ground "almost looking like snow" and a fallen log that
//! "looks like plastic". Wet bark, earth and leaves reflected the open sky
//! under the trees, and rain laid smooth water over every level top.

use super::*;
use crate::Weather;

const W: u32 = 192;
const H: u32 = 108;

/// A dark bark slab (10 × 3 units, roughness 0.85) on wide dark earth
/// (0.95), seen from above and to the front under a pale overcast sky
/// and a weak sun, in `wetness` with `rain` falling, under a whole canopy
/// of crowns or none (the weather field's channel 1).
fn bark_on_earth(wetness: f32, rain: f32, canopy: f32) -> DrawList {
    let block = |size: Vec3, position: Vec3, color: [f32; 3], roughness: f32| DrawItem {
        transform: Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, position),
        material: Material {
            base_color: color,
            roughness,
            ..Material::default()
        },
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    let mut list = list_of(vec![
        block(
            Vec3::new(200.0, 1.0, 200.0),
            Vec3::new(0.0, -0.5, 0.0),
            [0.09, 0.075, 0.05],
            0.95,
        ),
        block(
            Vec3::new(10.0, 1.0, 3.0),
            Vec3::new(0.0, 0.5, 0.0),
            [0.10, 0.07, 0.045],
            0.85,
        ),
    ]);
    list.sky = Sky {
        top_color: [0.55, 0.58, 0.62],
        horizon_color: [0.75, 0.77, 0.8],
        ground_color: [0.1; 3],
        environment_intensity: 1.0,
        image: None,
        ..Sky::default()
    };
    list.camera = Camera {
        position: Vec3::new(0.0, 2.6, 7.0),
        look_at: Vec3::new(0.0, 0.6, 0.0),
        fov_y_degrees: 60.0,
    };
    list.sun.direction = Vec3::new(0.4, 0.5, -0.6).normalize();
    list.sun.intensity = 1.0;
    list.ambient.intensity = 0.05;
    list.weather = Weather {
        wetness,
        rain,
        snow: 0.0,
        ..Weather::default()
    };
    let size = 64u32;
    let cells = (0..size * size)
        .map(|_| [-1.0e9, canopy * 0.45, 0.0, 0.0])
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
    list
}

/// The mean brightness of the slab's top and of the earth before it.
fn top_and_ground(renderer: &mut TextureRenderer, list: &DrawList) -> (f32, f32) {
    renderer.render(list).unwrap();
    renderer.render(list).unwrap();
    let pixels = renderer.read_pixels();
    let mean = |x: (u32, u32), y: (u32, u32)| {
        let mut sum = 0.0;
        let mut count = 0.0;
        for row in y.0..y.1 {
            for column in x.0..x.1 {
                let p = &pixels[((row * W + column) * 4) as usize..];
                sum += (p[0] as f32 + p[1] as f32 + p[2] as f32) / 3.0;
                count += 1.0;
            }
        }
        sum / count
    };
    (
        mean((W * 3 / 10, W * 7 / 10), (H * 40 / 100, H * 48 / 100)),
        mean((W / 10, W * 9 / 10), (H * 80 / 100, H * 95 / 100)),
    )
}

#[test]
fn soaked_bark_and_earth_stay_dark_under_crowns_and_hold_no_sheet_of_sky_in_the_open() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, W, H);
    renderer.set_graphics(&GraphicsSettings {
        screen_space_reflections: Some(false),
        ..msaa_default()
    });
    let (dry_top, dry_ground) = top_and_ground(&mut renderer, &bark_on_earth(0.0, 0.0, 1.0));
    let (damp_top, damp_ground) = top_and_ground(&mut renderer, &bark_on_earth(0.5, 0.0, 1.0));
    let (soaked_top, soaked_ground) = top_and_ground(&mut renderer, &bark_on_earth(1.0, 1.0, 1.0));
    let (open_top, _) = top_and_ground(&mut renderer, &bark_on_earth(1.0, 1.0, 0.0));
    eprintln!(
        "under crowns: top {dry_top:.1} dry, {damp_top:.1} damp, {soaked_top:.1} soaked; \
         ground {dry_ground:.1}, {damp_ground:.1}, {soaked_ground:.1}; soaked top in the open {open_top:.1}"
    );
    // Under the crowns the sky the wet surfaces mirror is mostly their
    // shade: damp, bark and earth are darker than dry (before 2026-12-25
    // the damp top was 1.3 times as bright, the soaked 1.44).
    assert!(damp_top <= dry_top, "damp bark {damp_top}, dry {dry_top}");
    assert!(
        damp_ground <= dry_ground,
        "damp earth {damp_ground}, dry {dry_ground}"
    );
    assert!(
        soaked_ground <= dry_ground,
        "soaked earth {soaked_ground}, dry {dry_ground}"
    );
    assert!(
        soaked_top < 1.2 * dry_top,
        "soaked bark {soaked_top}, dry {dry_top}: a sheet of the open sky under the trees"
    );
    // In the open a coarse top holds no mirror of puddles and smooth water
    // (2.7 times as bright as dry before).
    assert!(
        open_top < OPEN_MOST * dry_top,
        "soaked bark in the open {open_top}, dry {dry_top}"
    );
}

/// How much brighter than dry a soaked coarse top in the open may be: its
/// film still mirrors the bright overcast at a slant.
const OPEN_MOST: f32 = 2.2;
