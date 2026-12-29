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
    assert_eq!(renderer.scene.lit_pipelines.built_count(), built + 1);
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
    // Their own come from the background in a while, one each.
    let started = std::time::Instant::now();
    while renderer.scene.lit_pipelines.built_count() < built + kinds.len() {
        assert!(
            started.elapsed().as_secs() < 1800,
            "the four kinds' pipelines never all came"
        );
        std::thread::sleep(std::time::Duration::from_millis(200));
        renderer.render(&list).unwrap();
    }
    for kind in kinds {
        let own = LitSlot::ALL
            .into_iter()
            .any(|slot| renderer.scene.lit_pipelines.is_built(kind, slot));
        assert!(own, "{kind:?} has its own pipeline");
    }
    let last = pixels_at(&mut renderer, &list);
    for (n, kind) in kinds.iter().enumerate() {
        assert_ne!(
            last[n], empty[n],
            "the {kind:?} block is drawn with its own lighting"
        );
    }
    assert_eq!(
        renderer.scene.lit_pipelines.built_count(),
        built + kinds.len()
    );
}
