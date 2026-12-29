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
