//! Wide soft sun shadows drawn without TAA (MSAA, as Character Studio's
//! preview and a VR headset draw): the soft edge must fall off smoothly,
//! not as copies of the caster's outline (Paul, 2026-12-23: faint
//! sawtooth shapes beside a character's leg shadows in Character Studio).

use super::*;

/// The frame size these tests draw at.
const SIZE: u32 = 256;

fn block(middle: Vec3, size: Vec3) -> DrawItem {
    let mut block = item(Shape::Block, middle, 1.0);
    block.transform = Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, middle);
    block.material.base_color = [0.8; 3];
    block.material.roughness = 1.0;
    block
}

/// Two legs and a body standing on a floor, under a low sun, with Character
/// Studio's Neutral softness, seen from above the shadow they cast.
fn legs_on_a_floor() -> DrawList {
    let floor = block(Vec3::new(0.0, -0.5, 0.0), Vec3::new(40.0, 1.0, 40.0));
    let left = block(Vec3::new(-0.35, 1.1, 0.0), Vec3::new(0.3, 2.2, 0.3));
    let right = block(Vec3::new(0.35, 1.1, 0.0), Vec3::new(0.3, 2.2, 0.3));
    let body = block(Vec3::new(0.0, 2.9, 0.0), Vec3::new(1.0, 1.4, 0.45));
    let mut list = list_of(vec![floor, left, right, body]);
    list.sun.direction = Vec3::new(-0.8, 0.55, 0.25).normalize();
    list.shadows.softness = 0.6;
    list.ambient.intensity = 0.3;
    list.camera = Camera {
        position: Vec3::new(3.5, 6.0, 4.0),
        look_at: Vec3::new(2.6, 0.0, -0.4),
        fov_y_degrees: 60.0,
    };
    list
}

fn frame(renderer: &mut TextureRenderer, list: &DrawList) -> Vec<u8> {
    renderer.render(list).unwrap();
    renderer.read_pixels()
}

/// Writes `pixels` as a PPM picture into `AXCENITY_SHADOW_STILLS`, if set.
fn keep(name: &str, pixels: &[u8]) {
    let Some(folder) = std::env::var_os("AXCENITY_SHADOW_STILLS") else {
        return;
    };
    let mut out = format!("P6\n{SIZE} {SIZE}\n255\n").into_bytes();
    for pixel in pixels.chunks_exact(4) {
        out.extend_from_slice(&pixel[..3]);
    }
    let _ = std::fs::write(
        std::path::Path::new(&folder).join(format!("{name}.ppm")),
        out,
    );
}

#[test]
#[ignore = "writes pictures: set AXCENITY_SHADOW_STILLS"]
fn soft_shadow_stills() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let list = legs_on_a_floor();
    for (name, anti_aliasing, frames, contact) in [
        ("msaa", crate::AntiAliasing::Msaa4, 1, true),
        ("msaa-no-contact", crate::AntiAliasing::Msaa4, 1, false),
        ("taa", crate::AntiAliasing::Taa, 32, true),
    ] {
        // One renderer at a time: lavapipe's pipelines are big.
        if std::env::var("AXCENITY_SHADOW_MODE").is_ok_and(|mode| mode != name) {
            continue;
        }
        let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
        renderer.set_graphics(&GraphicsSettings {
            anti_aliasing: Some(anti_aliasing),
            contact_shadows: Some(contact),
            ..msaa_default()
        });
        let mut pixels = Vec::new();
        for _ in 0..frames {
            pixels = frame(&mut renderer, &list);
        }
        keep(name, &pixels);
    }
}

/// How often the red channel turns back on itself along the rows of
/// `pixels` within `columns` and `rows`, counting only steps of 2 levels or
/// more: a smooth soft edge runs one way, a sawtooth or copies of an
/// outline go up and down.
fn wiggles(pixels: &[u8], columns: std::ops::Range<usize>, rows: std::ops::Range<usize>) -> usize {
    let red = |x: usize, y: usize| i32::from(pixels[(y * SIZE as usize + x) * 4]);
    let mut turns = 0;
    for y in rows {
        let mut last_rise: Option<bool> = None;
        for x in columns.start..columns.end - 1 {
            let step = red(x + 1, y) - red(x, y);
            if step.abs() < 2 {
                continue;
            }
            let rise = step > 0;
            if last_rise.is_some_and(|last| last != rise) {
                turns += 1;
            }
            last_rise = Some(rise);
        }
    }
    turns
}

#[test]
fn without_taa_a_legs_soft_shadow_has_no_sawtooth_beside_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // MSAA, as Character Studio's preview draws, with contact shadows on.
    // The legs' shadow runs across the frame's upper middle. Its edge had
    // a sawtooth from the contact shadows' still steps and faint copies of
    // the legs from the soft filter's 16 still samples: 398 turns here
    // then, 45 to 52 after PR 1358, and 35 since its steps are blocked by degrees
    // (the specks along the edge by the leg went).
    let list = legs_on_a_floor();
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(crate::AntiAliasing::Msaa4),
        contact_shadows: Some(true),
        ..msaa_default()
    });
    let pixels = frame(&mut renderer, &list);
    keep("legs-msaa", &pixels);
    let turns = wiggles(&pixels, 60..250, 80..135);
    eprintln!("edge turns: {turns}");
    assert!(
        turns <= 100,
        "the shadow's edge turns back on itself {turns} times"
    );
}
