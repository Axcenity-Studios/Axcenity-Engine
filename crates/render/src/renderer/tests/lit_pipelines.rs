//! The scene's lit pipelines are built only as a frame first draws with
//! them (renderer/lit_pipelines.rs).

use super::*;

#[test]
fn a_picture_of_one_block_builds_one_lit_pipeline_and_draws_it_in_its_first_frame() {
    let Some((device, queue)) = test_device() else {
        return;
    };
    let at = Vec3::new(0.0, 0.0, -4.0);
    // Lit from all round, so the face the camera sees isn't dark.
    let lit = |items| DrawList {
        ambient: AmbientLight {
            intensity: 1.0,
            ..list_of(Vec::new()).ambient
        },
        ..list_of(items)
    };
    let list = lit(vec![item(Shape::Block, at, 1.0)]);
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    assert_eq!(renderer.scene.lit_pipelines.built_count(), 0);
    let block = pixel_at(&mut renderer, &list, at);
    assert_eq!(renderer.scene.lit_pipelines.built_count(), 1);
    let nothing = pixel_at(&mut renderer, &lit(Vec::new()), at);
    assert_ne!(block, nothing, "the block is drawn in the first frame");
    assert_eq!(renderer.scene.lit_pipelines.built_count(), 1);
}

#[test]
fn a_shown_view_lights_a_new_kind_as_standard_until_its_own_is_built_in_the_background() {
    use crate::draw_list::{ClothShading, Shading};
    use crate::renderer::lit_pipelines::{LitSlot, ShadingKind};
    let Some((device, queue)) = test_device() else {
        return;
    };
    let at = Vec3::new(0.0, 0.0, -4.0);
    let mut cloth = item(Shape::Block, at, 1.0);
    cloth.material.shading = Shading::Cloth(ClothShading::default());
    let list = DrawList {
        ambient: AmbientLight {
            intensity: 1.0,
            ..list_of(Vec::new()).ambient
        },
        ..list_of(vec![cloth])
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    renderer.prepare_pipelines();
    renderer.scene.lit_pipelines_as_shown = true;
    let built = renderer.scene.lit_pipelines.built_count();
    let empty = pixel_at(&mut renderer, &list_of(Vec::new()), at);
    // The first frame doesn't wait for the cloth's pipeline: the block is
    // lit as standard meanwhile.
    let first = pixel_at(&mut renderer, &list, at);
    assert_ne!(first, empty, "drawn in its first frame");
    assert!(
        !renderer
            .scene
            .lit_pipelines
            .is_built(ShadingKind::Cloth, LitSlot::Whole(false))
    );
    // Its own comes from the background in a while.
    let started = std::time::Instant::now();
    while !renderer
        .scene
        .lit_pipelines
        .is_built(ShadingKind::Cloth, LitSlot::Whole(false))
    {
        assert!(
            started.elapsed().as_secs() < 900,
            "the cloth's pipeline never came"
        );
        std::thread::sleep(std::time::Duration::from_millis(200));
        renderer.render(&list).unwrap();
    }
    // On a real GPU the other kinds' usual pipelines follow quietly, so
    // only a software one stops at the cloth's.
    let now = renderer.scene.lit_pipelines.built_count();
    if crate::renderer::gpu::is_software(&device) {
        assert_eq!(now, built + 1);
    } else {
        assert!(now > built, "{now} built, {built} before");
    }
}

#[test]
fn a_shown_view_lights_four_new_kinds_in_one_frame_as_standard_until_theirs_are_built() {
    use crate::draw_list::{ClothShading, HairShading, Shading, SkinShading};
    use crate::renderer::lit_pipelines::{LitSlot, ShadingKind};
    let Some((device, queue)) = test_device() else {
        return;
    };
    let kinds = [
        ShadingKind::Skin,
        ShadingKind::Hair,
        ShadingKind::Cloth,
        ShadingKind::Foliage,
    ];
    let places: Vec<Vec3> = (0..4)
        .map(|n| Vec3::new(n as f32 * 1.2 - 1.8, 0.0, -6.0))
        .collect();
    let blocks = places
        .iter()
        .zip(kinds)
        .map(|(&at, kind)| {
            let mut block = item(Shape::Block, at, 0.8);
            match kind {
                ShadingKind::Skin => block.material.shading = Shading::Skin(SkinShading::default()),
                ShadingKind::Hair => block.material.shading = Shading::Hair(HairShading::default()),
                ShadingKind::Cloth => {
                    block.material.shading = Shading::Cloth(ClothShading::default())
                }
                _ => block.material.translucency = 0.6,
            }
            block
        })
        .collect();
    let lit = |items| DrawList {
        ambient: AmbientLight {
            intensity: 1.0,
            ..list_of(Vec::new()).ambient
        },
        ..list_of(items)
    };
    let list = lit(blocks);
    // The pixels at `places` after drawing `list` once.
    let pixels_at = |renderer: &mut TextureRenderer, list: &DrawList| {
        renderer.render(list).unwrap();
        let pixels = renderer.read_pixels();
        places
            .iter()
            .map(|&point| {
                let clip = view_projection(list, 1.0) * point.extend(1.0);
                let ndc = clip.truncate() / clip.w;
                let x = ((ndc.x * 0.5 + 0.5) * 64.0) as usize;
                let y = ((0.5 - ndc.y * 0.5) * 64.0) as usize;
                <[u8; 4]>::try_from(&pixels[(y * 64 + x) * 4..][..4]).unwrap()
            })
            .collect::<Vec<_>>()
    };
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    renderer.prepare_pipelines();
    renderer.scene.lit_pipelines_as_shown = true;
    let built = renderer.scene.lit_pipelines.built_count();
    let empty = pixels_at(&mut renderer, &lit(Vec::new()));
    // The first frame waits for none of the four: each block is lit as
    // standard meanwhile.
    let first = pixels_at(&mut renderer, &list);
    for (n, kind) in kinds.iter().enumerate() {
        assert_ne!(
            first[n], empty[n],
            "the {kind:?} block is drawn in the first frame"
        );
    }
    assert_eq!(renderer.scene.lit_pipelines.built_count(), built);
    // Their own come from the background in a while, one each (on a real
    // GPU the quiet ones come too, so the count alone doesn't say).
    let own = |renderer: &TextureRenderer, kind| {
        LitSlot::ALL
            .into_iter()
            .any(|slot| renderer.scene.lit_pipelines.is_built(kind, slot))
    };
    let started = std::time::Instant::now();
    while !kinds.iter().all(|&kind| own(&renderer, kind)) {
        assert!(
            started.elapsed().as_secs() < 1800,
            "the four kinds' pipelines never all came"
        );
        std::thread::sleep(std::time::Duration::from_millis(200));
        renderer.render(&list).unwrap();
    }
    let last = pixels_at(&mut renderer, &list);
    for (n, kind) in kinds.iter().enumerate() {
        assert_ne!(
            last[n], empty[n],
            "the {kind:?} block is drawn with its own lighting"
        );
    }
    let now = renderer.scene.lit_pipelines.built_count();
    if crate::renderer::gpu::is_software(&device) {
        assert_eq!(now, built + kinds.len());
    } else {
        assert!(now >= built + kinds.len(), "{now} built, {built} before");
    }
}

#[test]
fn a_leaf_lit_as_standard_meanwhile_keeps_its_green_not_a_frosty_grey() {
    use std::sync::Arc;

    use crate::graphics::{AmbientOcclusion, AntiAliasing, Quality};
    use crate::renderer::lit_pipelines::{LitSlot, ShadingKind};
    let Some((device, queue)) = test_device() else {
        return;
    };
    const SIZE: u32 = 32;
    // A square of leaf cards, its cluster's shade mask full (as a crown's
    // outer clusters are), facing the camera under a pale sky.
    let leaf = Material {
        base_color: [0.25, 0.45, 0.15],
        roughness: 0.8,
        double_sided: true,
        translucency: 0.42,
        ..Material::default()
    };
    let mesh: Arc<dyn MeshSource> = Arc::new(PaintedFoliage::every_corner(
        Arc::new(Square),
        [1.0, 0.0, 0.0, 1.0],
    ));
    let middle = Vec3::new(0.0, 0.0, -10.0);
    let mut list = list_of(vec![DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::splat(4.0),
            glam::Quat::IDENTITY,
            middle,
        ),
        material: leaf,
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
    list.shadows.enabled = false;
    list.camera = Camera {
        position: Vec3::ZERO,
        look_at: middle,
        fov_y_degrees: 40.0,
    };
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    renderer.set_graphics(&GraphicsSettings {
        anti_aliasing: Some(AntiAliasing::Off),
        ambient_occlusion: Some(AmbientOcclusion::Off),
        contact_shadows: Some(false),
        ..msaa_preset(Quality::High)
    });
    renderer.prepare_pipelines();
    renderer.scene.lit_pipelines_as_shown = true;
    let middle_pixel = |renderer: &mut TextureRenderer| {
        renderer.render(&list).unwrap();
        let pixels = renderer.read_pixels();
        let at = (SIZE as usize / 2) * (SIZE as usize + 1) * 4;
        let linear = |byte: u8| (f32::from(byte) / 255.0).powf(2.2);
        Vec3::new(
            linear(pixels[at]),
            linear(pixels[at + 1]),
            linear(pixels[at + 2]),
        )
    };
    let stand_in = middle_pixel(&mut renderer);
    let foliage = |renderer: &TextureRenderer| {
        LitSlot::ALL.into_iter().any(|slot| {
            renderer
                .scene
                .lit_pipelines
                .is_built(ShadingKind::Foliage, slot)
        })
    };
    assert!(!foliage(&renderer), "the first frame is lit as standard");
    let started = std::time::Instant::now();
    while !foliage(&renderer) {
        assert!(
            started.elapsed().as_secs() < 1800,
            "the leaf's pipeline never came"
        );
        std::thread::sleep(std::time::Duration::from_millis(200));
        renderer.render(&list).unwrap();
    }
    let own = middle_pixel(&mut renderer);
    // Green over grey: how much its green stands above its red and blue.
    let green = |c: Vec3| (c.y - c.x.max(c.z)) / c.y.max(1e-4);
    assert!(
        green(stand_in) > 0.6 * green(own),
        "the stand-in {stand_in} is as green as the leaf's own lighting {own}, nearly"
    );
    // Without the light through it, the standard lighting is darker
    // (about half here), which reads as shade, not frost.
    assert!(
        stand_in.y < 1.6 * own.y && stand_in.y > 0.4 * own.y,
        "the stand-in {stand_in} is about as bright as the leaf's own {own}"
    );
}

/// The editor's Scene View is made two ways: on a thread while a project
/// loads, its standard pipelines built there (`prepare_pipelines`), or,
/// without that, in the frame that first draws it. And its settings can
/// change the samples per pixel before its first frame, which lets every
/// pipeline go. Until 2026-12-30 the background only started once the
/// standard kind's plain `Opaque` pipeline was built, which a scene of
/// solid items never draws with (they're `Whole`): a view made in its
/// frame, or whose samples changed, built every other kind in the frame
/// that first drew it, and nothing quietly (the reference PC's timing of
/// the terrain tools: no pipeline built in the background in a minute).
#[test]
fn a_shown_view_builds_in_the_background_however_it_was_made() {
    use crate::draw_list::{ClothShading, Shading};
    use crate::graphics::{AntiAliasing, Quality};
    use crate::renderer::lit_pipelines::{LitSlot, ShadingKind};
    let Some((device, queue)) = test_device() else {
        return;
    };
    let at = Vec3::new(0.0, 0.0, -4.0);
    let lit = |items| DrawList {
        ambient: AmbientLight {
            intensity: 1.0,
            ..list_of(Vec::new()).ambient
        },
        ..list_of(items)
    };
    let solid = lit(vec![item(Shape::Block, at, 1.0)]);
    let mut cloth = item(Shape::Block, at + Vec3::X, 1.0);
    cloth.material.shading = Shading::Cloth(ClothShading::default());
    let with_cloth = lit(vec![item(Shape::Block, at, 1.0), cloth]);
    let made_in_its_frame = || TextureRenderer::new(&device, &queue, 64, 64);
    let samples_changed = || {
        let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
        renderer.prepare_pipelines();
        renderer.set_graphics(&GraphicsSettings {
            anti_aliasing: Some(AntiAliasing::Msaa4),
            ..msaa_preset(Quality::High)
        });
        renderer
    };
    for (how, mut renderer) in [
        ("made in its first frame", made_in_its_frame()),
        ("samples changed before its first frame", samples_changed()),
    ] {
        renderer.scene.lit_pipelines_as_shown = true;
        // A few frames of solid items, as a project opens.
        for _ in 0..3 {
            renderer.render(&solid).unwrap();
        }
        // Then cloth appears: lit as standard in that frame, its own
        // built in the background.
        renderer.render(&with_cloth).unwrap();
        let cloth_built = |renderer: &TextureRenderer| {
            LitSlot::ALL.into_iter().any(|slot| {
                renderer
                    .scene
                    .lit_pipelines
                    .is_built(ShadingKind::Cloth, slot)
            })
        };
        assert!(
            !cloth_built(&renderer),
            "{how}: the cloth's pipeline was built in the frame that first drew it"
        );
        let started = std::time::Instant::now();
        while !cloth_built(&renderer) {
            assert!(
                started.elapsed().as_secs() < 900,
                "{how}: the cloth's pipeline never came"
            );
            std::thread::sleep(std::time::Duration::from_millis(200));
            renderer.render(&with_cloth).unwrap();
        }
    }
}
