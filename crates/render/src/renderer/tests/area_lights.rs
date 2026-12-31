//! Lights with a size (`LampLobes` in lighting.wgsl): a rect light lit over
//! its whole rectangle, and a point light with a bulb (`Light::radius`).
//! A shiny surface shows a rect light where it's reflected, a big panel
//! close to a wall lights it no brighter than its radiance allows, and a
//! bulb spreads its highlight wider and dimmer.

use glam::{Mat4, Quat, Vec3};

use super::*;

/// A flat floor 40 units wide whose top is at y = 0, of `material`.
fn floor(material: Material) -> DrawItem {
    DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(40.0, 1.0, 40.0),
            Quat::IDENTITY,
            Vec3::new(0.0, -0.5, 0.0),
        ),
        material,
        casts_shadow: false,
        ..big_block()
    }
}

/// A shiny white metal floor, seen from 2 up and 4 back, looking at the
/// origin, lit only by `lights`: the frame's pixels, 64 × 64.
fn shiny_floor(renderer: &mut TextureRenderer, roughness: f32, lights: Vec<Light>) -> Vec<u8> {
    let mut list = list_of(vec![floor(Material {
        base_color: [1.0; 3],
        metalness: 1.0,
        roughness,
        ..Material::default()
    })]);
    list.sun.intensity = 0.0;
    list.camera = Camera {
        position: Vec3::new(0.0, 2.0, 4.0),
        look_at: Vec3::ZERO,
        fov_y_degrees: 70.0,
    };
    list.lights = lights;
    renderer.render(&list).unwrap();
    renderer.read_pixels()
}

fn middle(pixels: &[u8]) -> [u8; 4] {
    pixels[(32 * 64 + 32) * 4..][..4].try_into().unwrap()
}

/// A rect light facing down from 3 units up, centered at `(0, 3, z)`,
/// `width` across X and `depth` along Z.
fn ceiling_panel(z: f32, width: f32, depth: f32, brightness: f32) -> Light {
    Light {
        position: Vec3::new(0.0, 3.0, z),
        color: [1.0; 3],
        brightness,
        range: 60.0,
        cone: None,
        // Its width runs along X; its height, square to that and to the way
        // it faces, along Z.
        rect: Some(RectArea {
            direction: Vec3::NEG_Y,
            right: Vec3::X,
            width,
            height: depth,
        }),
        point_shadows: None,
        highlights: Default::default(),
        radius: 0.0,
        room: None,
        id: 0,
        carried: false,
    }
}

#[test]
fn a_rect_lights_bulb_and_size_go_into_its_raw_light() {
    let mut point = point_light(Vec3::ZERO, 10.0);
    assert_eq!(light_raw(&point).rect, [0.0; 4], "a point has no size");
    point.radius = 0.5;
    assert_eq!(light_raw(&point).rect, [0.0, 0.0, 0.0, 0.5]);
    point.radius = f32::NAN;
    assert_eq!(light_raw(&point).rect, [0.0; 4], "a broken radius is none");
    // A rect light's size is its rectangle: the radius isn't read.
    let mut panel = ceiling_panel(0.0, 4.0, 2.0, 1.0);
    panel.radius = 3.0;
    assert_eq!(light_raw(&panel).rect, [2.0, 0.0, 0.0, 1.0]);
}

/// A shiny floor reflects a long ceiling panel where the mirror image of
/// the panel is, not as a dot straight under its nearest point: the
/// camera's reflection off the floor's middle rises toward z = -6, which
/// the panel reaches, while the panel's nearest point to the floor's
/// middle is straight above it.
#[test]
fn a_shiny_floor_reflects_a_rect_light_where_its_reflection_falls() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let gpu = &mut TextureRenderer::new(&device, &queue, 64, 64);
    // From z = -8 to 2: over the floor's middle, and reaching the mirror
    // point at z = -6.
    let reflected = middle(&shiny_floor(
        gpu,
        0.2,
        vec![ceiling_panel(-3.0, 6.0, 10.0, 1.2)],
    ));
    // From z = -2 to 2: still over the middle, but the reflection misses it.
    let missed = middle(&shiny_floor(
        gpu,
        0.2,
        vec![ceiling_panel(0.0, 6.0, 4.0, 0.48)],
    ));
    eprintln!("reflected {reflected:?}, missed {missed:?}");
    assert!(
        (120..250).contains(&reflected[0]),
        "the panel shows in the floor: {reflected:?}"
    );
    assert!(
        missed[0] + 60 < reflected[0],
        "where the reflection misses the panel it's dark: {missed:?} vs {reflected:?}"
    );
}

/// A mirror-like floor shows a panel's radiance, its brightness over its
/// area: a panel twice the area at twice the brightness looks the same in
/// it, and one of the same brightness spread over twice the area half as
/// bright.
#[test]
fn a_rect_lights_reflection_is_as_bright_as_its_radiance() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let gpu = &mut TextureRenderer::new(&device, &queue, 64, 64);
    let mut value = |light| f32::from(middle(&shiny_floor(gpu, 0.1, vec![light]))[0]);
    let base = value(ceiling_panel(-6.0, 4.0, 4.0, 0.25));
    let doubled = value(ceiling_panel(-6.0, 8.0, 4.0, 0.5));
    let spread = value(ceiling_panel(-6.0, 8.0, 4.0, 0.25));
    eprintln!("base {base}, twice the area and brightness {doubled}, twice the area {spread}");
    assert!(
        (60.0..250.0).contains(&base),
        "the panel is reflected, not clipped: {base}"
    );
    assert!(
        (doubled - base).abs() < base * 0.2,
        "same radiance, same reflection: {base} vs {doubled}"
    );
    assert!(spread < base * 0.9, "half the radiance is dimmer: {spread}");
}

/// A matte wall's middle, 64 × 64 pixels, lit by `light` alone.
fn lit_wall(renderer: &mut TextureRenderer, light: Light) -> [u8; 4] {
    let mut wall = big_block_at(Vec3::new(0.0, 0.0, -12.0));
    wall.transform = Mat4::from_scale_rotation_translation(
        Vec3::new(60.0, 60.0, 4.0),
        Quat::IDENTITY,
        Vec3::new(0.0, 0.0, -12.0),
    );
    wall.casts_shadow = false;
    let mut list = list_of(vec![wall]);
    list.sun.intensity = 0.0;
    list.lights.push(light);
    renderer.render(&list).unwrap();
    middle(&renderer.read_pixels())
}

/// A panel facing the wall (whose front is at z = -10), `distance` units
/// from it, `size` across.
fn facing_panel(distance: f32, size: f32, brightness: f32) -> Light {
    Light {
        position: Vec3::new(0.0, 0.0, -10.0 + distance),
        color: [1.0; 3],
        brightness,
        range: 80.0,
        cone: None,
        rect: Some(RectArea {
            direction: Vec3::NEG_Z,
            right: Vec3::X,
            width: size,
            height: size,
        }),
        point_shadows: None,
        highlights: Default::default(),
        radius: 0.0,
        room: None,
        id: 0,
        carried: false,
    }
}

/// Far off, a small panel lights a wall as a point light of its
/// brightness does; up close, a big one lights it as evenly as a window,
/// about as brightly at half a unit as at one, never more than its
/// radiance allows.
#[test]
fn a_rect_light_lights_like_a_point_far_off_and_like_a_window_up_close() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let gpu = &mut TextureRenderer::new(&device, &queue, 64, 64);
    let mut point = point_light(Vec3::new(0.0, 0.0, -2.0), 80.0);
    point.brightness = 2.0;
    let as_point = lit_wall(gpu, point);
    let as_panel = lit_wall(gpu, facing_panel(8.0, 0.5, 2.0));
    eprintln!("point {as_point:?}, small panel {as_panel:?}");
    assert!(
        (40..250).contains(&as_point[0]),
        "the point lights the wall, not clipped: {as_point:?}"
    );
    assert!(
        as_point[0].abs_diff(as_panel[0]) <= 8,
        "far off a small panel is a point: {as_point:?} vs {as_panel:?}"
    );

    let half = lit_wall(gpu, facing_panel(0.5, 30.0, 12.0));
    let one = lit_wall(gpu, facing_panel(1.0, 30.0, 12.0));
    eprintln!("a big panel half a unit off {half:?}, one unit off {one:?}");
    assert!(
        (40..250).contains(&half[0]),
        "the panel lights the wall, not clipped: {half:?}"
    );
    assert!(
        half[0].abs_diff(one[0]) <= 10,
        "a window lights a wall evenly near it: {half:?} vs {one:?}"
    );
}

/// The highlight a light makes on the shiny floor: how bright its
/// brightest pixel is and how many pixels are lit past a quarter of that.
fn highlight(pixels: &[u8]) -> (u8, usize) {
    let peak = pixels.chunks_exact(4).map(|p| p[0]).max().unwrap_or(0);
    let lit = pixels.chunks_exact(4).filter(|p| p[0] > peak / 4).count();
    (peak, lit)
}

/// A point light with a bulb spreads its highlight on a shiny floor into
/// the bulb's reflection: wider and no brighter than a point's.
#[test]
fn a_point_lights_bulb_spreads_its_highlight() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let gpu = &mut TextureRenderer::new(&device, &queue, 64, 64);
    // Where the camera's reflection off the floor's middle goes.
    let mut light = point_light(Vec3::new(0.0, 3.0, -6.0), 40.0);
    light.brightness = 0.1;
    let point = highlight(&shiny_floor(gpu, 0.4, vec![light]));
    light.radius = 2.0;
    let bulb = highlight(&shiny_floor(gpu, 0.4, vec![light]));
    eprintln!("point {point:?}, bulb {bulb:?}");
    assert!(
        (100..250).contains(&point.0),
        "a point makes a highlight, not clipped: {point:?}"
    );
    assert!(
        bulb.1 * 2 > point.1 * 3,
        "the bulb's highlight is wider: {point:?} vs {bulb:?}"
    );
    assert!(bulb.0 <= point.0, "and no brighter: {point:?} vs {bulb:?}");
}
