//! The time of year (`DrawList::season`, seasons S3): a deciduous tree's
//! leaves turn and fall by their clusters' shade mask, a low plant's dry,
//! evergreen leaves and bark stay as they are, and high summer changes
//! nothing.

use std::sync::Arc;

use glam::Vec3;

use super::*;
use crate::graphics::{AmbientOcclusion, AntiAliasing, Quality};
use crate::{GraphicsSettings, Season};

const SIZE: u32 = 64;

/// A square `size` units across, facing the camera 3 sizes away under an
/// overcast sky with no sun, in `material`, every corner with `foliage`
/// (or none), at time of year `season`: its middle pixel's linear colour.
fn lit(
    renderer: &mut TextureRenderer,
    material: &Material,
    foliage: Option<[f32; 4]>,
    size: f32,
    season: Season,
) -> Vec3 {
    let mesh: Arc<dyn MeshSource> = match foliage {
        Some(foliage) => Arc::new(PaintedFoliage::every_corner(Arc::new(Square), foliage)),
        None => Arc::new(Square),
    };
    let middle = Vec3::new(0.0, 0.0, -3.0 * size);
    let mut list = list_of(vec![DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::splat(size),
            glam::Quat::IDENTITY,
            middle,
        ),
        material: material.clone(),
        casts_shadow: false,
        ..item(Shape::Mesh(mesh), Vec3::ZERO, 1.0)
    }]);
    list.sky = Sky {
        top_color: [0.78, 0.8, 0.8],
        horizon_color: [0.72, 0.74, 0.74],
        ground_color: [0.12, 0.13, 0.1],
        environment_intensity: 1.0,
        ..Sky::default()
    };
    list.sun.intensity = 0.0;
    list.shadows.enabled = false;
    list.season = season;
    list.camera = Camera {
        position: Vec3::ZERO,
        look_at: middle,
        fov_y_degrees: 40.0,
    };
    renderer.render(&list).unwrap();
    let pixels = renderer.read_pixels();
    let at = (SIZE as usize / 2) * (SIZE as usize + 1) * 4;
    // The frame is sRGB.
    let linear = |byte: u8| (f32::from(byte) / 255.0).powf(2.2);
    Vec3::new(
        linear(pixels[at]),
        linear(pixels[at + 1]),
        linear(pixels[at + 2]),
    )
}

fn renderer(device: &wgpu::Device, queue: &wgpu::Queue) -> TextureRenderer {
    let mut renderer = TextureRenderer::new(device, queue, SIZE, SIZE);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ambient_occlusion: Some(AmbientOcclusion::Off),
        contact_shadows: Some(false),
        ..msaa_preset(Quality::High)
    });
    renderer
}

fn leaf() -> Material {
    Material {
        base_color: [0.25, 0.45, 0.15],
        roughness: 0.8,
        double_sided: true,
        translucency: 0.42,
        ..Material::default()
    }
}

/// Red over green: how far toward autumn's colours it is.
fn warmth(c: Vec3) -> f32 {
    c.x / c.y.max(1e-4)
}

/// A tree's height: tall enough to turn, not dry.
const TREE: f32 = 12.0;
/// A low plant's: dries, doesn't turn.
const LOW: f32 = 1.0;

#[test]
fn autumn_turns_a_trees_leaves_and_winter_drops_them_but_not_bark_or_evergreens() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    let cluster = Some([1.0, 0.0, 0.0, 0.5]);
    let summer = lit(&mut renderer, &leaf(), cluster, TREE, Season::default());
    let autumn = Season {
        turned: 1.0,
        ..Season::default()
    };
    let turned = lit(&mut renderer, &leaf(), cluster, TREE, autumn);
    assert!(
        warmth(turned) > 2.0 * warmth(summer),
        "an autumn leaf {turned} against summer's {summer}"
    );
    // Evergreen leaves keep their green.
    let evergreen = Material {
        evergreen: true,
        ..leaf()
    };
    let kept = lit(&mut renderer, &evergreen, cluster, TREE, autumn);
    assert!(
        (kept - summer).abs().max_element() < 0.01,
        "an evergreen leaf in autumn {kept} against summer's {summer}"
    );

    // Half the clusters fallen: one with a mask under a half is gone (the
    // sky shows), one over stays.
    let half_bare = Season {
        bare: 0.5,
        ..autumn
    };
    let sky = lit(
        &mut renderer,
        &leaf(),
        Some([1.0, 0.0, 0.0, 0.25]),
        TREE,
        half_bare,
    );
    let left = lit(
        &mut renderer,
        &leaf(),
        Some([1.0, 0.0, 0.0, 0.75]),
        TREE,
        half_bare,
    );
    assert!(
        sky.y > 0.3 && (sky - left).abs().max_element() > 0.1,
        "a fallen cluster shows {sky}, a kept one {left}"
    );
    // A leaf without foliage data only changes colour.
    let plain = lit(&mut renderer, &leaf(), None, TREE, half_bare);
    assert!(
        (plain - sky).abs().max_element() > 0.1,
        "a leaf without data {plain} against the sky {sky}"
    );
    // Bark with a mask stays, whatever the season.
    let bark = Material {
        base_color: [0.3, 0.2, 0.12],
        roughness: 0.9,
        ..Material::default()
    };
    let bare = Season {
        bare: 1.0,
        ..autumn
    };
    let summer_bark = lit(&mut renderer, &bark, cluster, TREE, Season::default());
    let winter_bark = lit(&mut renderer, &bark, cluster, TREE, bare);
    assert!(
        (summer_bark - winter_bark).abs().max_element() < 0.01,
        "bark in winter {winter_bark} against summer's {summer_bark}"
    );
}

#[test]
fn a_low_plant_dries_and_high_summer_changes_nothing() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    let green = lit(&mut renderer, &leaf(), None, LOW, Season::default());
    let dry = lit(
        &mut renderer,
        &leaf(),
        None,
        LOW,
        Season {
            dry: 1.0,
            ..Season::default()
        },
    );
    assert!(
        warmth(dry) > 1.5 * warmth(green),
        "a dry low plant {dry} against green {green}"
    );
    // Turning is a tree's: a low plant hardly changes.
    let turned = lit(
        &mut renderer,
        &leaf(),
        None,
        LOW,
        Season {
            turned: 1.0,
            ..Season::default()
        },
    );
    assert!(
        warmth(turned) < 1.2 * warmth(green),
        "a low plant in autumn {turned} against summer's {green}"
    );
    // Spring's leaves are lighter.
    let fresh = lit(
        &mut renderer,
        &leaf(),
        None,
        TREE,
        Season {
            fresh: 1.0,
            ..Season::default()
        },
    );
    let summer = lit(&mut renderer, &leaf(), None, TREE, Season::default());
    assert!(
        fresh.y > summer.y,
        "a spring leaf {fresh} against summer's {summer}"
    );
}

/// A species' season shift (`Material::season_shift`): one that feels the
/// cold sooner is further turned partway through autumn, one later less.
#[test]
fn an_early_species_turns_before_a_late_one() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut renderer = renderer(&device, &queue);
    let cluster = Some([1.0, 0.0, 0.0, 0.5]);
    let early_autumn = Season {
        turned: 0.45,
        ..Season::default()
    };
    let shifted = |shift: f32| Material {
        season_shift: shift,
        ..leaf()
    };
    let early = lit(&mut renderer, &shifted(1.0), cluster, TREE, early_autumn);
    let usual = lit(&mut renderer, &shifted(0.0), cluster, TREE, early_autumn);
    let late = lit(&mut renderer, &shifted(-1.0), cluster, TREE, early_autumn);
    assert!(
        warmth(early) > warmth(usual) * 1.2,
        "early {early} against usual {usual}"
    );
    assert!(
        warmth(late) < warmth(usual) * 0.9,
        "late {late} against usual {usual}"
    );
}
