//! Surface textures keep only the levels some view of them can read
//! (`texture_need.rs`): a far item's texture goes down to what its pixels
//! read, and the picture is the same as with every level kept; nearer, the
//! levels come back.

use std::sync::Arc;

use glam::{Mat4, Quat, Vec3};

use super::*;

const SIZE: u32 = 64;

/// A 256² texture of 2-texel squares in four colours, so every mip level
/// differs from the next, under its own key.
struct Checker(Vec<u8>, u64);

/// The checker's usual key.
const CHECKER: u64 = 0xC4EC_4E70;

impl Checker {
    fn new(key: u64) -> Self {
        let colours = [
            [230, 40, 40, 255],
            [40, 200, 60, 255],
            [30, 60, 220, 255],
            [240, 240, 240, 255],
        ];
        let mut rgba = Vec::with_capacity(256 * 256 * 4);
        for y in 0..256u32 {
            for x in 0..256u32 {
                rgba.extend(colours[(((x / 2) + 3 * (y / 2)) % 4) as usize]);
            }
        }
        Self(rgba, key)
    }
}

impl TextureSource for Checker {
    fn key(&self) -> u64 {
        self.1
    }
    fn size(&self) -> (u32, u32) {
        (256, 256)
    }
    fn rgba(&self) -> &[u8] {
        &self.0
    }
}

/// The checkered square (4 studs wide, facing the camera) `distance` studs
/// ahead, lit by the default sun, casting a shadow if `shadow`, its
/// checker under `key`.
fn square_at(distance: f32, shadow: bool, key: u64) -> DrawList {
    let mut item = item(Shape::Mesh(Arc::new(Square)), Vec3::ZERO, 1.0);
    item.transform = Mat4::from_scale_rotation_translation(
        Vec3::splat(4.0),
        Quat::IDENTITY,
        Vec3::new(0.0, 0.0, -distance),
    );
    item.material.base_color_texture = Some(Arc::new(Checker::new(key)));
    item.casts_shadow = shadow;
    list_of(vec![item])
}

/// `list` drawn a few frames (so a look at the list has been made since
/// anything moved), its pixels and the levels left out of the checker
/// under `key`.
fn drawn(renderer: &mut TextureRenderer, list: &DrawList, key: u64) -> (Vec<u8>, u32) {
    for _ in 0..12 {
        renderer.render(list).unwrap();
    }
    let dropped = renderer
        .scene
        .textures
        .get(&key)
        .and_then(|cached| cached.gpu.as_ref())
        .map_or(0, |gpu| gpu.dropped);
    (renderer.read_pixels(), dropped)
}

/// What a renderer drew of the far square and then the near one: each
/// picture, the checker's levels left out and the texture bytes held.
struct FarThenNear {
    far: (Vec<u8>, u32, u64),
    near: (Vec<u8>, u32),
}

fn far_then_near(device: &wgpu::Device, queue: &wgpu::Queue, keep_all: bool) -> FarThenNear {
    let mut renderer = TextureRenderer::new(device, queue, SIZE, SIZE);
    renderer.scene.texture_needs.keep_all = keep_all;
    // 40 studs away a pixel spans about 56 texels: level 5 is read.
    let (pixels, dropped) = drawn(&mut renderer, &square_at(40.0, false, CHECKER), CHECKER);
    let far = (pixels, dropped, renderer.stats().texture_bytes);
    let near = drawn(&mut renderer, &square_at(2.5, false, CHECKER), CHECKER);
    FarThenNear { far, near }
}

#[test]
fn a_far_textures_unread_levels_go_and_the_picture_stays_the_same() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    // One renderer at a time (each is dropped before the next is made).
    let sized = far_then_near(&device, &queue, false);
    let whole = far_then_near(&device, &queue, true);
    let (dropped, kept) = (sized.far.1, whole.far.1);
    assert_eq!(kept, 0);
    assert!(dropped >= 3, "{dropped} levels left out");
    assert!(
        sized.far.2 < whole.far.2 / 8,
        "{} against {}",
        sized.far.2,
        whole.far.2
    );
    assert_eq!(sized.far.0, whole.far.0, "the same picture far away");
    // Near, every level comes back at once, and the picture is the same.
    assert_eq!(sized.near.1, 0);
    assert_eq!(sized.near.0, whole.near.0, "the same picture near");
}

#[test]
fn a_cut_out_casters_alpha_keeps_the_levels_its_shadow_maps_read() {
    let Some((device, queue)) = test_device() else {
        eprintln!("skipped: no graphics adapter on this machine");
        return;
    };
    let cut_out = |mut list: DrawList| {
        list.items[0].material.alpha_cutoff = 0.5;
        list
    };
    // One renderer (lavapipe's memory), each case's checker its own
    // texture.
    let mut renderer = TextureRenderer::new(&device, &queue, SIZE, SIZE);
    let mut dropped = |list: DrawList, key: u64| drawn(&mut renderer, &list, key).1;
    let plain = dropped(cut_out(square_at(40.0, false, 1)), 1);
    let casting = dropped(cut_out(square_at(40.0, true, 2)), 2);
    assert!(casting < plain, "casting {casting}, not casting {plain}");
    // A solid caster's shadow reads none of its textures.
    let solid = dropped(square_at(40.0, true, 3), 3);
    assert_eq!(
        solid, plain,
        "a solid caster drops as many as one casting nothing"
    );
}
