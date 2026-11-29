//! See-through surfaces keep what they reflect (`see_through_specular` in
//! lighting.wgsl): their opacity fades the light entering them, not the
//! light bouncing off them, so clear glass still shows its reflection.

use super::*;

/// The middle pixel's brightness (0 to 765) of a black, smooth pane of
/// `opacity` filling the view in front of a black background, lit only by
/// an even ambient light: all it shows is what it reflects.
fn black_pane(renderer: &mut TextureRenderer, opacity: f32) -> i32 {
    let mut pane = item(Shape::Block, Vec3::new(0.0, 0.0, -4.0), 1.0);
    pane.transform = Mat4::from_scale_rotation_translation(
        Vec3::new(20.0, 20.0, 0.2),
        glam::Quat::IDENTITY,
        Vec3::new(0.0, 0.0, -4.0),
    );
    pane.material = Material {
        base_color: [0.0; 3],
        roughness: 0.1,
        opacity,
        ..Material::default()
    };
    let mut list = list_of(vec![pane]);
    list.sun.intensity = 0.0;
    list.shadows.enabled = false;
    list.ambient.intensity = 6.0;
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    let middle = (32 * 64 + 32) * 4;
    pixels[middle..middle + 3]
        .iter()
        .map(|&c| i32::from(c))
        .sum()
}

#[test]
fn clear_glass_reflects_as_much_as_solid_glass() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    renderer.set_graphics(&crate::GraphicsSettings {
        anti_aliasing: Some(crate::graphics::AntiAliasing::Off),
        ambient_occlusion: Some(crate::graphics::AmbientOcclusion::Off),
        ..crate::GraphicsSettings::default()
    });
    let solid = black_pane(&mut renderer, 1.0);
    assert!(solid > 30, "the pane reflects: {solid}");
    for opacity in [0.1, 0.5] {
        let clear = black_pane(&mut renderer, opacity);
        assert!(
            (clear - solid).abs() <= 6,
            "opacity {opacity}: {clear} against solid glass's {solid}"
        );
    }
}
