//! A material's retroreflection (`Material::retroreflection`): sign
//! sheeting shines straight back at a lamp beside the eye, many times
//! brighter than paint, looks ordinary lit from the side, only brightens a
//! little with the sun behind the camera, and changes nothing at 0.

use glam::{Mat4, Quat, Vec3};

use super::*;

/// The middle pixel's red, green and blue added up.
fn middle(pixels: &[u8], size: u32) -> u32 {
    let at = ((size / 2 * size + size / 2) * 4) as usize;
    pixels[at..at + 3].iter().map(|&c| u32::from(c)).sum()
}

/// A red sign 20 units ahead of the camera, facing it, with
/// `retroreflection`, lit only by a lamp at `lamp` (if any) and a sun
/// shining from `sun` (if any), in an otherwise black world. The middle
/// pixel's colour, summed.
fn sign(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    retroreflection: f32,
    lamp: Option<Vec3>,
    sun: Option<Vec3>,
) -> u32 {
    let at = Vec3::new(0.0, 0.0, -20.0);
    let mut plate = item(Shape::Block, at, 1.0);
    plate.transform =
        Mat4::from_scale_rotation_translation(Vec3::new(6.0, 6.0, 0.2), Quat::IDENTITY, at);
    plate.casts_shadow = false;
    plate.material = Material {
        base_color: [0.7, 0.05, 0.05],
        roughness: 0.6,
        retroreflection,
        ..Material::default()
    };
    let mut list = list_of(vec![plate]);
    list.sun.intensity = 0.0;
    if let Some(direction) = sun {
        list.sun = Sun {
            direction: direction.normalize(),
            color: [1.0; 3],
            intensity: 2.0,
        };
    }
    list.ambient.intensity = 0.0;
    if let Some(position) = lamp {
        list.lights.push(Light {
            brightness: 2.0,
            ..point_light(position, 60.0)
        });
    }
    const SIZE: u32 = 64;
    let mut renderer = TextureRenderer::new(device, queue, SIZE, SIZE);
    renderer.render(&list).unwrap();
    middle(&renderer.read_pixels(), SIZE)
}

#[test]
fn sheeting_shines_back_at_a_lamp_by_the_eye_and_looks_ordinary_otherwise() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let gpu = (&device, &queue);
    // A headlight a little below and beside the camera (about 2°).
    let headlight = Some(Vec3::new(0.4, -0.6, 0.0));
    let paint = sign(gpu, 0.0, headlight, None);
    let sheeting = sign(gpu, 1.0, headlight, None);
    eprintln!("headlight: paint {paint}, sheeting {sheeting}");
    assert!(paint > 0, "the lamp lights the painted sign");
    assert!(
        sheeting > paint * 4,
        "sheeting shines back at the headlight: {sheeting} vs {paint}"
    );

    // Lit from well off to the side, it's as paint is.
    let side = Some(Vec3::new(14.0, 0.0, -12.0));
    let (paint_side, sheeting_side) = (sign(gpu, 0.0, side, None), sign(gpu, 1.0, side, None));
    eprintln!("side: paint {paint_side}, sheeting {sheeting_side}");
    assert!(
        sheeting_side.abs_diff(paint_side) <= 3,
        "from the side it's ordinary: {sheeting_side} vs {paint_side}"
    );

    // The sun right behind the camera brightens it only a little.
    let behind = Some(Vec3::new(0.02, 0.03, 1.0));
    let (paint_sun, sheeting_sun) = (sign(gpu, 0.0, None, behind), sign(gpu, 1.0, None, behind));
    eprintln!("sun behind: paint {paint_sun}, sheeting {sheeting_sun}");
    assert!(
        sheeting_sun >= paint_sun && sheeting_sun < paint_sun * 3,
        "by day it isn't blazing: {sheeting_sun} vs {paint_sun}"
    );
    // A sun anywhere else changes nothing.
    let high = Some(Vec3::new(0.3, 1.0, 0.4));
    assert_eq!(
        sign(gpu, 1.0, None, high),
        sign(gpu, 0.0, None, high),
        "a high sun lights it as paint"
    );
}
