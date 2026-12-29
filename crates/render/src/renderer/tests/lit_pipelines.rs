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
