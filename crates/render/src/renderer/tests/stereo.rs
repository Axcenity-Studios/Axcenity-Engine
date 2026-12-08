//! A headset's two eyes (VR play): `ScenePipeline::draw_eyes` draws each
//! eye as a camera standing at that eye would, and does what doesn't
//! depend on the eye (the shadow maps, the frame's count) once for both.

use super::*;
use crate::EyeView;

/// Each eye's picture in these tests.
const SIZE: (u32, u32) = (160, 176);

/// How far apart the eyes are: 64 mm at the default humanoid's scale.
const EYES_APART: f32 = 0.064 * (5.0 / 1.75);

fn block(middle: Vec3, size: Vec3) -> DrawItem {
    let mut block = item(Shape::Block, middle, 1.0);
    block.transform = Mat4::from_scale_rotation_translation(size, glam::Quat::IDENTITY, middle);
    block.material.base_color = [0.8; 3];
    block.material.roughness = 1.0;
    block
}

/// A wall ahead with a block before it whose sun shadow falls on the
/// wall, a block within arm's reach, and a lamp that casts shadows too.
fn room() -> DrawList {
    let wall = block(Vec3::new(0.0, 0.0, -10.0), Vec3::new(30.0, 30.0, 1.0));
    let blocker = block(Vec3::new(4.0, 0.0, -6.0), Vec3::splat(5.0));
    let near = block(Vec3::new(-0.4, -0.3, -1.6), Vec3::splat(0.4));
    let mut list = list_of(vec![wall, blocker, near]);
    list.sun.direction = Vec3::new(1.0, 0.3, 1.0);
    list.shadows.softness = 0.0;
    list.lights.push(Light {
        brightness: 6.0,
        ..shadowing_point_light(Vec3::new(-4.0, 2.0, -5.0), 20.0)
    });
    list
}

/// The eyes of a head at the origin looking down -Z, tilted a little, as
/// a headset gives them: off-centre pictures, wider outward.
fn eyes() -> [EyeView; 2] {
    let orientation = glam::Quat::from_rotation_z(0.05) * glam::Quat::from_rotation_y(0.1);
    let eye = |side: f32, left: f32, right: f32| EyeView {
        position: orientation * Vec3::new(side * EYES_APART * 0.5, 0.0, 0.0),
        orientation,
        left,
        right,
        up: 0.75,
        down: -0.85,
    };
    [eye(-1.0, -0.9, 0.7), eye(1.0, -0.7, 0.9)]
}

/// A renderer drawing as a headset's does.
fn headset_renderer(device: &wgpu::Device, queue: &wgpu::Queue) -> TextureRenderer {
    let mut renderer = TextureRenderer::new(device, queue, SIZE.0, SIZE.1);
    renderer.set_graphics(&GraphicsSettings::default().for_headset());
    renderer
}

/// `list` drawn alone from `eye`, as a camera standing there.
fn alone(renderer: &mut TextureRenderer, list: &DrawList, eye: &EyeView) -> Vec<u8> {
    let mut list = list.clone();
    (list.camera, list.view) = eye.camera(list.camera.fov_y_degrees);
    renderer.render(&list).unwrap();
    renderer.read_pixels()
}

/// Both eyes of `list` drawn as a headset's frame: the left into the
/// renderer's own texture and the right into `right`, another like it.
fn draw_both(
    renderer: &mut TextureRenderer,
    list: &mut DrawList,
    eyes: &[EyeView; 2],
    right: &wgpu::TextureView,
) {
    renderer
        .scene
        .draw_eyes(list, eyes, [&renderer.draw_view, right], SIZE)
        .unwrap();
}

/// The mean difference a channel between two pictures, and the share of
/// their pixels with a channel more than 24 apart.
fn difference(a: &[u8], b: &[u8]) -> (f32, f32) {
    assert_eq!(a.len(), b.len());
    let total: u64 = (a.iter().zip(b))
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    let far = (a.chunks_exact(4).zip(b.chunks_exact(4)))
        .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 24))
        .count();
    (
        total as f32 / a.len() as f32,
        far as f32 / (a.len() / 4) as f32,
    )
}

#[test]
fn each_eye_is_drawn_as_a_camera_standing_there_would_draw_it() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = room();
    let eyes = eyes();
    let flat = list.camera.position;
    let mut renderer = headset_renderer(&device, &queue);
    let alone_left = alone(&mut renderer, &list, &eyes[0]);
    let alone_right = alone(&mut renderer, &list, &eyes[1]);
    // Shadows are a good part of the picture, so an eye without them, or
    // with another view's, would show below.
    let mut bare = list.clone();
    bare.shadows.enabled = false;
    bare.lights[0].point_shadows = None;
    let bare = alone(&mut renderer, &bare, &eyes[1]);
    let (_, shadowed) = difference(&alone_right, &bare);
    assert!(shadowed > 0.03, "shadows cover {shadowed} of the picture");
    let (mut texture, right_view, _) = create_target_texture(&device, SIZE.0, SIZE.1);
    draw_both(&mut renderer, &mut list, &eyes, &right_view);
    assert_eq!(list.camera.position, flat, "the list comes back as it was");
    let left = renderer.read_pixels();
    // The right eye's texture read back in the renderer's own place.
    std::mem::swap(&mut renderer.texture, &mut texture);
    let right = renderer.read_pixels();

    // The first eye does everything a frame does: exactly a frame from there.
    let (mean, far) = difference(&left, &alone_left);
    assert!(
        mean < 0.05 && far == 0.0,
        "left eye: {mean} a channel, {far}"
    );
    // The second reads shadow maps fitted to the first, 18 cm of the
    // world's units away: the same picture (here to the last bit, as the
    // cascades are placed by whole texels), or but for a texel at a
    // shadow's edge.
    let (mean, far) = difference(&right, &alone_right);
    assert!(
        mean < 0.3 && far < 0.005,
        "right eye: {mean} a channel, {far}"
    );
    // And they aren't one picture twice: the near block sits apart.
    let (mean, far) = difference(&left, &right);
    assert!(mean > 1.0 && far > 0.02, "the eyes match: {mean}, {far}");
}

#[test]
fn the_second_eye_keeps_the_shadow_maps_and_the_frame_the_first_drew() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let mut list = room();
    let eyes = eyes();
    let mut renderer = headset_renderer(&device, &queue);
    let (_texture, right_view, _) = create_target_texture(&device, SIZE.0, SIZE.1);
    // A frame drawn alone draws the sun's casters and the lamp's six faces.
    renderer.render(&list).unwrap();
    let alone = renderer.scene.counts;
    assert!(alone.shadow_casters_drawn > 0 && alone.lamp_shadow_draws > 0);
    let frame = renderer.scene.frame;
    for _ in 0..3 {
        draw_both(&mut renderer, &mut list, &eyes, &right_view);
        // The counts are the second eye's: no shadow map drawn again.
        let second = renderer.scene.counts;
        assert_eq!(second.shadow_casters_drawn, 0);
        assert_eq!(second.lamp_shadow_draws, 0);
        assert_eq!(second.lamp_views_kept, 6, "every face of the lamp kept");
    }
    assert_eq!(renderer.scene.frame, frame + 3, "two eyes are one frame");
    assert_eq!(renderer.scene.eye, EyeTurn::Whole);
    // And a frame drawn alone afterwards draws its shadows as before.
    renderer.render(&list).unwrap();
    assert!(renderer.scene.counts.shadow_casters_drawn > 0);
}
