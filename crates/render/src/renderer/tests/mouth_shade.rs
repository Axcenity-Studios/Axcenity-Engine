//! The inside of a mouth (`Material::mouth_shade`): a surface as bright as
//! it is in front of where the shade starts, its ambient light darkened to
//! the darkest share behind where it ends, and the sun's light as much,
//! whichever way it comes in.

use glam::{Mat4, Quat, Vec3};

use super::*;

/// The middle pixel's red, green and blue.
fn middle(pixels: &[u8], size: u32) -> [u32; 3] {
    let at = ((size / 2 * size + size / 2) * 4) as usize;
    [0, 1, 2].map(|c| u32::from(pixels[at + c]))
}

/// A pale plate 20 units ahead of the camera, facing it (its unit mesh's
/// front face lies at +0.5 along its +Z), drawn with `shade`, lit by the
/// ambient light only or by a sun shining from `sun`. The middle pixel's
/// colour, summed.
fn plate(gpu: (&wgpu::Device, &wgpu::Queue), shade: Option<MouthShade>, sun: Option<Vec3>) -> u32 {
    plate_colour(gpu, shade, sun).iter().sum()
}

/// The same plate's middle pixel's red, green and blue.
fn plate_colour(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    shade: Option<MouthShade>,
    sun: Option<Vec3>,
) -> [u32; 3] {
    let at = Vec3::new(0.0, 0.0, -20.0);
    let mut plate = item(Shape::Block, at, 1.0);
    plate.transform =
        Mat4::from_scale_rotation_translation(Vec3::new(6.0, 6.0, 0.2), Quat::IDENTITY, at);
    plate.casts_shadow = false;
    plate.material = Material {
        base_color: [0.8, 0.78, 0.74],
        roughness: 0.6,
        mouth_shade: shade,
        ..Material::default()
    };
    let mut list = list_of(vec![plate]);
    match sun {
        Some(direction) => {
            list.sun = Sun {
                direction: direction.normalize(),
                color: [1.0; 3],
                intensity: 1.5,
            };
            list.ambient.intensity = 0.0;
        }
        None => {
            list.sun.intensity = 0.0;
            list.ambient.intensity = 0.6;
        }
    }
    const SIZE: u32 = 64;
    let mut renderer = TextureRenderer::new(device, queue, SIZE, SIZE);
    renderer.render(&list).unwrap();
    middle(&renderer.read_pixels(), SIZE)
}

/// A shade darkening to 0.15 from 0.1 to 0.3 behind a front `behind` in
/// front of the plate's face (0: the face is at the front).
fn shade_with_face(behind: f32) -> Option<MouthShade> {
    Some(MouthShade {
        darkest: 0.15,
        front: 0.5 + behind,
        from: 0.1,
        to: 0.3,
    })
}

#[test]
fn a_mouths_inside_darkens_behind_its_front_evenly() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let gpu = (&device, &queue);
    for sun in [None, Some(Vec3::new(0.0, 0.0, 1.0))] {
        let plain = plate(gpu, None, sun);
        // In front of where it starts (the front teeth): as it is.
        assert_eq!(plate(gpu, shade_with_face(0.0), sun), plain, "sun {sun:?}");
        assert_eq!(plate(gpu, shade_with_face(0.09), sun), plain, "sun {sun:?}");
    }

    // Deep inside: its ambient light down to 0.15 (in sRGB about 0.4),
    // and the sun's as far, so a lit side and a shaded one keep their
    // balance (with the sun darkened less, each cusp of a back tooth read
    // lit or black: speckled grey lumps, 2026-12-30).
    let ambient = plate(gpu, None, None);
    let ambient_deep = plate(gpu, shade_with_face(0.5), None);
    let ahead = Some(Vec3::new(0.0, 0.0, 1.0));
    let sun = plate(gpu, None, ahead);
    let sun_deep = plate(gpu, shade_with_face(0.5), ahead);
    eprintln!("ambient {ambient} deep {ambient_deep}; sun ahead {sun} deep {sun_deep}");
    assert!(ambient > 0 && sun > 0);
    assert!(
        ambient_deep * 10 < ambient * 6,
        "{ambient_deep} vs {ambient}"
    );
    assert!(ambient_deep > 0, "not black");
    assert!(
        sun_deep * 10 < sun * 6 && sun_deep > 0,
        "{sun_deep} vs {sun}"
    );
    // Halfway: between the two.
    let ambient_half = plate(gpu, shade_with_face(0.2), None);
    assert!(ambient_deep < ambient_half && ambient_half < ambient);

    // The sun coming in at a slant is darkened by the same share as head
    // on: no harder fall-off across a tooth's slopes.
    let slant = Some(Vec3::new(0.0, 0.8, 0.6));
    let (lit, lit_deep) = (
        plate(gpu, None, slant),
        plate(gpu, shade_with_face(0.5), slant),
    );
    eprintln!("sun at a slant {lit} deep {lit_deep}");
    let (at_slant, head_on) = (lit_deep as f32 / lit as f32, sun_deep as f32 / sun as f32);
    assert!(
        (at_slant - head_on).abs() < 0.08,
        "at a slant {lit_deep}/{lit}, head on {sun_deep}/{sun}"
    );
}

/// The light deep in a mouth is warm (it comes off the cheeks' and gums'
/// red walls): the plate's red over its blue grows with depth, and in
/// front of where the shade starts its colour is as it is.
#[test]
fn a_mouths_inside_goes_warm_with_depth() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let gpu = (&device, &queue);
    let warmth = |[r, _, b]: [u32; 3]| r as f32 / b.max(1) as f32;
    for sun in [None, Some(Vec3::new(0.0, 0.0, 1.0))] {
        let plain = plate_colour(gpu, None, sun);
        let front = plate_colour(gpu, shade_with_face(0.05), sun);
        let half = plate_colour(gpu, shade_with_face(0.2), sun);
        let deep = plate_colour(gpu, shade_with_face(0.5), sun);
        eprintln!("sun {sun:?}: plain {plain:?} front {front:?} half {half:?} deep {deep:?}");
        assert_eq!(front, plain, "sun {sun:?}");
        assert!(warmth(half) > warmth(plain) + 0.02, "{half:?} vs {plain:?}");
        assert!(warmth(deep) > warmth(half) + 0.02, "{deep:?} vs {half:?}");
        // Warm, not red: its green stays between its red and blue.
        assert!(deep[0] > deep[1] && deep[1] > deep[2], "{deep:?}");
    }
}
