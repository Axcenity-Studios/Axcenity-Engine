//! The ray traced scene's still-group cache (`ray_still_cache.rs`): a frame
//! that takes unchanged groups whole lays out the same slots, TLAS
//! instances, cut-out and surface rows as one that works every item out,
//! frame after frame, as the camera walks, stands, jumps and turns back,
//! and as the scene's groups and items change.

use std::sync::Arc;

use glam::{Mat4, Quat, Vec3};

use super::foliage_shadow_bench::{LeafCard, Leaves, next};
use super::*;
use crate::{ItemChunk, RayTracedReflections, RayTracedShadows, Sway};

const CELL: f32 = 32.0;
/// Cells across: the field is 448 units wide, past the 120-unit ray
/// tracing distance from anywhere in it.
const CELLS: i32 = 14;

/// A cell's painted items: grass cards (cut-outs with holes, swaying), and
/// small stones, some fading out by their cull distance.
fn painted(corner: Vec3, state: &mut u64, id: &mut u64) -> Vec<DrawItem> {
    let texture = Leaves::shared();
    let card: Arc<dyn MeshSource> = Arc::new(LeafCard);
    let at = |state: &mut u64| corner + Vec3::new(next(state) * CELL, 0.0, next(state) * CELL);
    let mut items = Vec::new();
    for _ in 0..40 {
        let place = at(state) + Vec3::new(0.0, 0.4, 0.0);
        let turn = Quat::from_rotation_y(next(state) * std::f32::consts::TAU);
        *id += 1;
        items.push(DrawItem {
            id: *id,
            shape: Shape::Mesh(card.clone()),
            transform: Mat4::from_scale_rotation_translation(Vec3::splat(0.8), turn, place),
            material: Material {
                base_color_texture: Some(texture.clone()),
                alpha_cutoff: 0.5,
                double_sided: true,
                ..Material::default()
            },
            sway: Some(Sway {
                base: -0.4,
                height: 0.8,
                strength: 1.0,
                flutter: 0.2,
            }),
            ..item(Shape::Block, Vec3::ZERO, 1.0)
        });
    }
    for stone in 0..12 {
        *id += 1;
        items.push(DrawItem {
            id: *id,
            transform: Mat4::from_scale_rotation_translation(
                Vec3::splat(0.3 + next(state) * 0.4),
                Quat::IDENTITY,
                at(state),
            ),
            cull_distance: if stone % 3 == 0 { 70.0 } else { 0.0 },
            ..item(Shape::Block, Vec3::ZERO, 1.0)
        });
    }
    items
}

fn field() -> DrawList {
    let mut state = 0x5eed;
    let mut id = 1;
    let half = CELL * CELLS as f32 * 0.5;
    let mut items = vec![DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(2.0 * half, 1.0, 2.0 * half),
            Quat::IDENTITY,
            Vec3::new(0.0, -0.5, 0.0),
        ),
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    }];
    let mut chunks = Vec::new();
    for cx in 0..CELLS {
        for cz in 0..CELLS {
            let corner = Vec3::new(cx as f32 * CELL - half, 0.0, cz as f32 * CELL - half);
            let mut cell = painted(corner, &mut state, &mut id);
            // A trunk in every other cell.
            if (cx + cz) % 2 == 0 {
                id += 1;
                cell.push(DrawItem {
                    id,
                    transform: Mat4::from_scale_rotation_translation(
                        Vec3::new(0.8, 7.0, 0.8),
                        Quat::IDENTITY,
                        corner + Vec3::new(CELL * 0.5, 3.5, CELL * 0.5),
                    ),
                    ..item(Shape::Cylinder, Vec3::ZERO, 1.0)
                });
            }
            chunks.push(ItemChunk::of(cell));
        }
    }
    // A crate of the list's own, carried along.
    id += 1;
    items.push(DrawItem {
        id,
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    });
    let mut list = list_of(items);
    list.chunks = chunks;
    list.sun.direction = Vec3::new(0.7, 0.75, 0.45).normalize();
    list.shadows.enabled = true;
    list.shadows.distance = 500.0;
    list.wind = Vec3::new(12.0, 0.0, 4.0);
    list
}

/// Where the camera is in frame `frame`: walking, standing, jumping,
/// walking back.
fn camera_at(frame: usize) -> Vec3 {
    let walk = |steps: usize| Vec3::new(-60.0 + steps as f32 * 0.9, 2.0, 10.0 + steps as f32 * 0.3);
    match frame {
        0..30 => walk(frame),
        30..40 => walk(30),
        40..50 => Vec3::new(90.0, 2.0, -70.0),
        _ => walk(30) - Vec3::new((frame - 50) as f32 * 1.7, 0.0, 0.0),
    }
}

#[test]
fn groups_taken_whole_lay_out_what_working_every_item_out_does() {
    let Some((device, queue)) = ray_test_device() else {
        eprintln!("skipped: no GPU with hardware ray tracing on this machine");
        return;
    };
    let mut list = field();
    let settings = crate::GraphicsSettings {
        shadow_quality: Some(ShadowQuality::Off),
        ray_traced_shadows: Some(RayTracedShadows::Low),
        ray_traced_reflections: Some(RayTracedReflections::Low),
        ray_tracing_distance: Some(120.0),
        ..crate::GraphicsSettings::default()
    };
    let mut cached = TextureRenderer::new(&device, &queue, 64, 64);
    let mut fresh = TextureRenderer::new(&device, &queue, 64, 64);
    cached.set_graphics(&settings);
    fresh.set_graphics(&settings);
    // Groups taken whole and worked out, standing and walking.
    let (mut standing, mut walking) = ([0; 2], [0; 2]);
    for frame in 0..70 {
        let position = camera_at(frame);
        list.camera = Camera {
            position,
            look_at: position + Vec3::new(10.0, -1.0, -20.0),
            fov_y_degrees: 70.0,
        };
        list.time = frame as f32 / 60.0;
        // The list's own items are what moves: a crate carried beside the
        // camera, from square to square.
        list.items[1].transform = Mat4::from_translation(position + Vec3::new(6.0, -1.0, -6.0));
        // The scene changes too: a group goes and comes back as a new one,
        // and a group's items are made again where they were.
        if frame == 34 {
            let gone = list.chunks.remove(100);
            list.chunks.push(gone);
        }
        if frame == 36 {
            let again: Vec<DrawItem> = list.chunks[3].items.to_vec();
            list.chunks[3] = ItemChunk::of(again);
        }
        cached.render(&list).unwrap();
        fresh.render(&list).unwrap();
        if frame == 0 {
            // The cache is off by default (`AXCENITY_RAY_GROUP_CACHE`):
            // on in one, off in the other.
            cached.scene.ray_scene.as_mut().expect("traced").still.off = false;
            fresh.scene.ray_scene.as_mut().expect("traced").still.off = true;
        }
        let (a, b) = (
            cached.scene.ray_scene.as_ref().expect("traced"),
            fresh.scene.ray_scene.as_ref().expect("traced"),
        );
        if let Err(difference) = a.same_as(b) {
            panic!("frame {frame}: {difference}");
        }
        let stats = cached.stats().ray_tracing;
        assert_eq!(fresh.stats().ray_tracing.groups_reused, 0);
        assert!(stats.instances > 0, "frame {frame}: nothing traced");
        // The first frame standing still and the one after the jump work
        // out what the camera moved to.
        let still = camera_at(frame) == camera_at(frame.wrapping_sub(1));
        let counts = if still { &mut standing } else { &mut walking };
        counts[0] += stats.groups_reused;
        counts[1] += stats.groups - stats.groups_reused;
    }
    // Standing, nearly every group is taken whole: not the carried crate's,
    // nor those the scene's changes touch. Walking, groups near the camera
    // change as items cross its distances, and a group is taken only when
    // every item of its square is as it was, so fewer are; but some are.
    assert!(
        standing[0] > 4 * standing[1] && walking[0] > 0,
        "standing: {standing:?}, walking: {walking:?} (taken whole, worked out)"
    );
}

/// A shown renderer reads new textures away from the frame
/// (`texture_jobs.rs`, RV1): once they're in, it lays out the same slots,
/// TLAS instances, cut-out and surface rows as one that reads them in the
/// frame, still-group cache and all.
#[test]
fn textures_read_away_from_the_frame_end_up_laid_out_as_read_in_it() {
    let Some((device, queue)) = ray_test_device() else {
        eprintln!("skipped: no GPU with hardware ray tracing on this machine");
        return;
    };
    let mut list = field();
    let settings = crate::GraphicsSettings {
        shadow_quality: Some(ShadowQuality::Off),
        ray_traced_shadows: Some(RayTracedShadows::Low),
        ray_traced_reflections: Some(RayTracedReflections::Low),
        ray_tracing_distance: Some(120.0),
        ..crate::GraphicsSettings::default()
    };
    let mut shown = TextureRenderer::new(&device, &queue, 64, 64);
    let mut offline = TextureRenderer::new(&device, &queue, 64, 64);
    shown.set_graphics(&settings);
    offline.set_graphics(&settings);
    shown.set_one_frame_ahead(true);
    let mut compared = 0;
    for frame in 0..70 {
        let position = camera_at(frame);
        list.camera = Camera {
            position,
            look_at: position + Vec3::new(10.0, -1.0, -20.0),
            fov_y_degrees: 70.0,
        };
        list.time = frame as f32 / 60.0;
        list.items[1].transform = Mat4::from_translation(position + Vec3::new(6.0, -1.0, -6.0));
        shown.render(&list).unwrap();
        offline.render(&list).unwrap();
        if frame < 3 {
            // Give the texture's thread time to finish.
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        if shown.stats().ray_tracing.textures_waiting > 0 || frame < 5 {
            continue;
        }
        let (a, b) = (
            shown.scene.ray_scene.as_ref().expect("traced"),
            offline.scene.ray_scene.as_ref().expect("traced"),
        );
        if let Err(difference) = a.same_as(b) {
            panic!("frame {frame}: {difference}");
        }
        let (a, b) = (shown.stats().ray_tracing, offline.stats().ray_tracing);
        assert_eq!(
            (a.instances, a.tlas_instances, a.groups, a.grouped),
            (b.instances, b.tlas_instances, b.groups, b.grouped),
            "frame {frame}"
        );
        compared += 1;
    }
    assert!(compared > 50, "compared {compared} frames");
}
