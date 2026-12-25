//! The sun's light bounced in under plants' crowns (lighting.wgsl's
//! `canopy_bounce`): a shaded forest floor with ray traced GI off and no
//! light probes is lifted, and warmer, by the sunlit ground round it
//! (Taiga's pines, 2026-12-25: the shade took only the sky's blue light),
//! while a roofed room under the same crowns, and the same floor at night,
//! stay as they were.

use super::*;

const W: u32 = 160;
const H: u32 = 90;

/// A grey floor seen from above, shaded from the sun by a wide sheet high
/// over it (as a forest's crowns shade its floor), with the weather field
/// saying `canopy` of the ground round it is under crowns. `roofed` makes
/// every cell a closed room's (a roof 3 units up letting no sky in), and
/// `night` puts the sun under the horizon.
fn shaded_floor(canopy: f32, roofed: bool, night: bool) -> DrawList {
    let block = |size: Vec3, position: Vec3, color: [f32; 3]| DrawItem {
        transform: Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, position),
        material: Material {
            base_color: color,
            roughness: 0.95,
            ..Material::default()
        },
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    let mut list = list_of(vec![
        block(
            Vec3::new(200.0, 1.0, 200.0),
            Vec3::new(0.0, -0.5, 0.0),
            [0.35; 3],
        ),
        // The shade: high enough to leave the sky's light to the field.
        block(
            Vec3::new(60.0, 0.5, 60.0),
            Vec3::new(0.0, 12.0, 0.0),
            [0.1; 3],
        ),
    ]);
    list.sky = Sky {
        top_color: [0.35, 0.5, 0.8],
        horizon_color: [0.7, 0.75, 0.85],
        ground_color: [0.1; 3],
        // A clear day's sky gives a few times less light than the sun.
        environment_intensity: 0.5,
        image: None,
        ..Sky::default()
    };
    list.camera = Camera {
        position: Vec3::new(0.0, 3.0, 4.0),
        look_at: Vec3::new(0.0, 0.0, 0.0),
        fov_y_degrees: 50.0,
    };
    list.sun.direction = if night {
        Vec3::new(0.3, -0.4, -0.6).normalize()
    } else {
        Vec3::new(0.3, 0.8, -0.4).normalize()
    };
    list.sun.intensity = 3.0;
    list.ambient.intensity = 0.02;
    let size = 64u32;
    // Unknown cells are open to the sky; a roofed one's top is 3 units up
    // with no sky under it.
    let top = if roofed { 3.0 } else { -1.0e9 };
    let cells = (0..size * size)
        .map(|_| [top, canopy * 0.45, 0.0, 0.0])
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

/// The floor's mean colour in the middle of the frame, 0 to 255 a channel.
fn floor_color(renderer: &mut TextureRenderer, list: &DrawList) -> [f32; 3] {
    for _ in 0..3 {
        renderer.render(list).unwrap();
    }
    let pixels = renderer.read_pixels();
    let mut sum = [0.0; 3];
    let mut count = 0.0;
    for row in H * 3 / 10..H * 7 / 10 {
        for column in W * 3 / 10..W * 7 / 10 {
            let p = &pixels[((row * W + column) * 4) as usize..];
            for channel in 0..3 {
                sum[channel] += p[channel] as f32;
            }
            count += 1.0;
        }
    }
    sum.map(|channel| channel / count)
}

fn mean(color: [f32; 3]) -> f32 {
    color.iter().sum::<f32>() / 3.0
}

#[test]
fn a_shaded_floor_under_crowns_is_lit_by_the_suns_bounce_and_a_room_isnt() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, W, H);
    renderer.set_graphics(&GraphicsSettings {
        screen_space_reflections: Some(false),
        ..msaa_default()
    });
    let open = floor_color(&mut renderer, &shaded_floor(0.0, false, false));
    let crowns = floor_color(&mut renderer, &shaded_floor(0.7, false, false));
    let room = floor_color(&mut renderer, &shaded_floor(0.0, true, false));
    let room_crowns = floor_color(&mut renderer, &shaded_floor(0.7, true, false));
    let night = floor_color(&mut renderer, &shaded_floor(0.0, false, true));
    let night_crowns = floor_color(&mut renderer, &shaded_floor(0.7, false, true));
    eprintln!(
        "shaded floor: no crowns {open:?}, under crowns {crowns:?}; roofed {room:?}, \
         roofed under crowns {room_crowns:?}; night {night:?}, night under crowns {night_crowns:?}"
    );
    // Under the crowns the sun's bounce lifts the shade, gently, and warms
    // it: more red against blue than the sky's light alone gives.
    assert!(
        mean(crowns) > mean(open) * 1.05 + 0.5,
        "under crowns {crowns:?}, without {open:?}"
    );
    assert!(
        mean(crowns) < mean(open) * 2.0 + 4.0,
        "a gentle lift: under crowns {crowns:?}, without {open:?}"
    );
    let warmth = |color: [f32; 3]| color[0] / color[2].max(1.0);
    assert!(
        warmth(crowns) > warmth(open),
        "warmer under crowns: {crowns:?} against {open:?}"
    );
    // A roofed room under the same crowns, and the floor at night, take
    // none of it.
    assert!(
        (mean(room_crowns) - mean(room)).abs() <= 0.5,
        "a room under crowns {room_crowns:?}, without {room:?}"
    );
    assert!(
        (mean(night_crowns) - mean(night)).abs() <= 0.5,
        "at night under crowns {night_crowns:?}, without {night:?}"
    );
}
