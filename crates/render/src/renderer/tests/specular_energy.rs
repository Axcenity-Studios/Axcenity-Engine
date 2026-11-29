//! Energy compensation for the Standard model's specular lobe
//! (`specular_energy_at` in lighting.wgsl): its table is GGX's own
//! single-scattering albedo, and with it a rough metal gives back the
//! light a single bounce lost, while a smooth one is left as it was.

use super::*;

/// The single-scattering albedo of GGX with Smith's height-correlated
/// masking, for a white f0, seen at `mu` (the cosine to the viewer) with
/// perceptual `roughness` (alpha is its square): the lobe's light leaving
/// over the hemisphere, by stratified importance sampling of the normal
/// distribution (`steps` × `steps` samples, the same every run).
fn specular_albedo(mu: f64, roughness: f64, steps: usize) -> f64 {
    // At the very edge every lobe loses everything: the first column is
    // read a little above it.
    let mu = mu.max(0.02);
    let alpha = (roughness * roughness).max(1e-4);
    let a2 = alpha * alpha;
    let view = [(1.0 - mu * mu).sqrt(), 0.0, mu];
    let lambda = |cos: f64| {
        let cos = cos.clamp(1e-6, 1.0);
        let tan2 = (1.0 - cos * cos) / (cos * cos);
        ((1.0 + a2 * tan2).sqrt() - 1.0) / 2.0
    };
    let mut total = 0.0;
    for i in 0..steps {
        for j in 0..steps {
            let u1 = (i as f64 + 0.5) / steps as f64;
            let u2 = (j as f64 + 0.5) / steps as f64;
            let cos_h = ((1.0 - u1) / (1.0 + (a2 - 1.0) * u1)).sqrt();
            let sin_h = (1.0 - cos_h * cos_h).max(0.0).sqrt();
            let phi = std::f64::consts::TAU * u2;
            let h = [sin_h * phi.cos(), sin_h * phi.sin(), cos_h];
            let v_dot_h = view[0] * h[0] + view[1] * h[1] + view[2] * h[2];
            let n_dot_l = 2.0 * v_dot_h * h[2] - view[2];
            if v_dot_h <= 0.0 || n_dot_l <= 0.0 {
                continue;
            }
            let masking = 1.0 / (1.0 + lambda(mu) + lambda(n_dot_l));
            // f × n·l over the sample's density, with D cancelled.
            total += masking * v_dot_h / (mu * cos_h);
        }
    }
    total / (steps * steps) as f64
}

#[test]
fn the_specular_albedo_table_is_ggx_integrated() {
    let (rows, columns) = (8, 16);
    let table: Vec<f64> = (0..rows)
        .flat_map(|row| {
            let roughness = row as f64 / (rows - 1) as f64;
            (0..columns).map(move |column| {
                specular_albedo(column as f64 / (columns - 1) as f64, roughness, 256).min(1.0)
            })
        })
        .collect();
    let source = include_str!("../../lighting.wgsl");
    let marker = "SPECULAR_ALBEDO: array<f32, 128> = array<f32, 128>(";
    let start = source.find(marker).unwrap() + marker.len();
    let end = start + source[start..].find(");").unwrap();
    let held: Vec<f64> = source[start..end]
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.parse().unwrap())
        .collect();
    let wrong = held.len() != table.len()
        || held
            .iter()
            .zip(&table)
            .any(|(held, made)| (held - made).abs() > 0.002);
    if wrong {
        let text: Vec<String> = table
            .chunks(columns)
            .map(|row| {
                let values: Vec<String> = row.iter().map(|v| format!("{v:.4}")).collect();
                format!("    {},", values.join(", "))
            })
            .collect();
        panic!(
            "lighting.wgsl's specular table is out of date; it should be:\n{}",
            text.join("\n")
        );
    }
    // A mirror loses nothing; the roughest lobe head-on keeps about a third.
    assert!(table[columns - 1] > 0.99);
    assert!((0.25..0.4).contains(&table[rows * columns - 1]));
}

/// The middle pixel's brightness (0 to 765) of a white metal sphere of
/// `roughness` filling the view, lit only by an even ambient light.
fn white_metal_in_even_light(renderer: &mut TextureRenderer, roughness: f32) -> i32 {
    let mut sphere = item(Shape::Sphere, Vec3::new(0.0, 0.0, -4.0), 1.0);
    sphere.transform = Mat4::from_scale_rotation_translation(
        Vec3::splat(4.0),
        glam::Quat::IDENTITY,
        Vec3::new(0.0, 0.0, -4.0),
    );
    sphere.material = Material {
        base_color: [1.0; 3],
        metalness: 1.0,
        roughness,
        ..Material::default()
    };
    let mut list = list_of(vec![sphere]);
    list.sun.intensity = 0.0;
    list.shadows.enabled = false;
    list.ambient.intensity = 0.5;
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    let middle = (32 * 64 + 32) * 4;
    pixels[middle..middle + 3]
        .iter()
        .map(|&c| i32::from(c))
        .sum()
}

#[test]
fn a_white_metal_reflects_all_of_an_even_light_however_rough() {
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
    let mirror = white_metal_in_even_light(&mut renderer, 0.05);
    // A single bounce of the roughest lobe gave back under half of it.
    for roughness in [0.3, 0.6, 1.0] {
        let rough = white_metal_in_even_light(&mut renderer, roughness);
        assert!(
            (rough - mirror).abs() <= 6,
            "roughness {roughness}: {rough} against a mirror's {mirror}"
        );
    }
    assert!(mirror > 300, "lit: {mirror}");
}
