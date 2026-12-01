//! What preparing the ray traced scene costs the frame's thread, run by
//! hand: a field of about 110,000 painted items in 32-unit groups (cut-out
//! grass cards swaying in the wind, small stones) with a few hundred trees
//! of their own, traced by shadows and reflections. Prints the median of
//! each `RayCpuStep` and of the whole "Ray traced scene" section over the
//! measured frames, so a change to `RayScene::prepare` can be compared on
//! one machine (PI-18, `docs/rendering/ray-tracing.md`, "Timing").
//!
//! `cargo test -p axcenity-render --release -- --ignored
//! bench_ray_scene_preparation --nocapture --test-threads 1`. On lavapipe
//! the GPU's work shares the CPU, so compare runs on one machine only.
//! Its plants come in long runs of one mesh and look, kinder than a real
//! scene's mix: a cut that wins here may not in Overgrown Street (R14b), so
//! check one on the desktop before keeping it.
//!
//! Two switches for the still-group cache (`ray_still_cache.rs`):
//! `AXCENITY_BENCH_STILL_TREES=1` puts the trees in their square's group
//! of items, as the player's still groups do (`scene::still_groups`), and
//! `AXCENITY_BENCH_WALK=<units>` moves the camera that far each frame.

use std::sync::Arc;
use std::time::Duration;

use glam::{Mat4, Quat, Vec3};

use super::foliage_shadow_bench::{LeafCard, Leaves, next};
use super::*;
use crate::{CpuSection, ItemChunk, RayCpuStep, RayTracedReflections, RayTracedShadows, Sway};

const CELL: f32 = 32.0;
const CELLS: i32 = 8;
const GRASS_PER_CELL: usize = 1_550;
const STONES_PER_CELL: usize = 160;
const TREES_PER_CELL: usize = 6;

fn field() -> DrawList {
    let texture = Leaves::shared();
    let card: Arc<dyn MeshSource> = Arc::new(LeafCard);
    let mut state = 0x5eed;
    let half = CELL * CELLS as f32 * 0.5;
    let ground = DrawItem {
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(2.0 * half, 1.0, 2.0 * half),
            Quat::IDENTITY,
            Vec3::new(0.0, -0.5, 0.0),
        ),
        ..item(Shape::Block, Vec3::ZERO, 1.0)
    };
    let mut items = vec![ground];
    let mut chunks = Vec::new();
    let mut id = 1;
    for cx in 0..CELLS {
        for cz in 0..CELLS {
            let corner = Vec3::new(cx as f32 * CELL - half, 0.0, cz as f32 * CELL - half);
            let at =
                |state: &mut u64| corner + Vec3::new(next(state) * CELL, 0.0, next(state) * CELL);
            let mut painted = Vec::with_capacity(GRASS_PER_CELL + STONES_PER_CELL);
            for _ in 0..GRASS_PER_CELL {
                let place = at(&mut state) + Vec3::new(0.0, 0.4, 0.0);
                let turn = Quat::from_rotation_y(next(&mut state) * std::f32::consts::TAU);
                id += 1;
                painted.push(DrawItem {
                    id,
                    shape: Shape::Mesh(card.clone()),
                    transform: Mat4::from_scale_rotation_translation(
                        Vec3::new(0.8, 0.8, 0.8),
                        turn,
                        place,
                    ),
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
                    cull_distance: 90.0,
                    ..item(Shape::Block, Vec3::ZERO, 1.0)
                });
            }
            for _ in 0..STONES_PER_CELL {
                id += 1;
                painted.push(DrawItem {
                    id,
                    transform: Mat4::from_scale_rotation_translation(
                        Vec3::splat(0.3 + next(&mut state) * 0.4),
                        Quat::IDENTITY,
                        at(&mut state),
                    ),
                    cull_distance: 120.0,
                    ..item(Shape::Block, Vec3::ZERO, 1.0)
                });
            }
            let trees_held = std::env::var_os("AXCENITY_BENCH_STILL_TREES").is_some();
            let trees = if trees_held { &mut painted } else { &mut items };
            for _ in 0..TREES_PER_CELL {
                let base = at(&mut state);
                id += 1;
                trees.push(DrawItem {
                    id,
                    transform: Mat4::from_scale_rotation_translation(
                        Vec3::new(0.8, 7.0, 0.8),
                        Quat::IDENTITY,
                        base + Vec3::new(0.0, 3.5, 0.0),
                    ),
                    ..item(Shape::Cylinder, Vec3::ZERO, 1.0)
                });
                id += 1;
                trees.push(DrawItem {
                    id,
                    transform: Mat4::from_scale_rotation_translation(
                        Vec3::splat(4.0),
                        Quat::IDENTITY,
                        base + Vec3::new(0.0, 8.0, 0.0),
                    ),
                    sway: Some(Sway {
                        base: 6.0,
                        height: 4.0,
                        strength: 0.3,
                        flutter: 0.1,
                    }),
                    ..item(Shape::Sphere, Vec3::ZERO, 1.0)
                });
            }
            chunks.push(ItemChunk::of(painted));
        }
    }
    let mut list = list_of(items);
    list.chunks = chunks;
    list.camera = Camera {
        position: Vec3::new(3.0, 2.0, 5.0),
        look_at: Vec3::new(20.0, 1.0, -30.0),
        fov_y_degrees: 70.0,
    };
    list.sun.direction = Vec3::new(0.7, 0.75, 0.45).normalize();
    list.shadows.enabled = true;
    list.shadows.distance = 500.0;
    list.wind = Vec3::new(12.0, 0.0, 4.0);
    list
}

#[test]
#[ignore = "times the frame's thread; run by hand"]
fn bench_ray_scene_preparation() {
    let Some((device, queue)) = ray_test_device() else {
        eprintln!("skipped: no GPU with hardware ray tracing on this machine");
        return;
    };
    let mut list = field();
    let mut renderer = TextureRenderer::new(&device, &queue, 64, 64);
    renderer.set_graphics(&crate::GraphicsSettings {
        shadow_quality: Some(ShadowQuality::Off),
        ray_traced_shadows: Some(RayTracedShadows::Low),
        ray_traced_reflections: Some(RayTracedReflections::Low),
        ray_tracing_distance: Some(250.0),
        ..crate::GraphicsSettings::default()
    });
    let frames: usize = std::env::var("AXCENITY_BENCH_FRAMES")
        .ok()
        .and_then(|frames| frames.parse().ok())
        .unwrap_or(40);
    let mut steps: Vec<Vec<Duration>> = vec![Vec::new(); RayCpuStep::COUNT];
    let mut sections = Vec::new();
    let walk: f32 = std::env::var("AXCENITY_BENCH_WALK")
        .ok()
        .and_then(|units| units.parse().ok())
        .unwrap_or(0.0);
    let (start, look) = (
        list.camera.position,
        list.camera.look_at - list.camera.position,
    );
    for frame in 0..frames + 10 {
        list.time = frame as f32 / 60.0;
        list.camera.position = start + Vec3::new(1.0, 0.0, -1.0).normalize() * walk * frame as f32;
        list.camera.look_at = list.camera.position + look;
        renderer.render(&list).unwrap();
        // The GPU's work done before the next frame starts: on lavapipe it
        // runs on the same cores.
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        if frame == 0 {
            renderer
                .scene
                .ray_scene
                .as_mut()
                .expect("traced")
                .times_cpu_steps = true;
        }
        // The first frames build every mesh, group and bundle.
        if frame < 10 {
            continue;
        }
        let stats = renderer.stats();
        for (times, time) in steps.iter_mut().zip(stats.ray_cpu_times) {
            times.push(time.unwrap_or_default());
        }
        sections.push(stats.cpu_time(CpuSection::RayScene));
    }
    let median = |mut times: Vec<Duration>| {
        times.sort_unstable();
        times[times.len() / 2].as_secs_f64() * 1000.0
    };
    let stats = renderer.stats().ray_tracing;
    println!(
        "traced {} items: {} groups ({} taken whole), {} bundles ({} built), {} bent",
        stats.instances,
        stats.groups,
        stats.groups_reused,
        stats.bundles,
        stats.bundles_built,
        stats.bent
    );
    for (step, times) in RayCpuStep::ALL.into_iter().zip(steps) {
        println!("{:<36} {:>8.3} ms", step.label(), median(times));
    }
    println!(
        "{:<36} {:>8.3} ms",
        "Ray traced scene (section)",
        median(sections)
    );
}
