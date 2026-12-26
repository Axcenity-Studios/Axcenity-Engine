//! A third-person camera zoomed all the way in sees from the character's
//! eyes (`Controllers::place_eyes`): the posed eye bones of the default
//! character, which the head carries as it animates, and from there the
//! head itself is not in the way of the view: it's drawn only into
//! shadows (`Controllers::at_its_eyes`, `TerrainCache::set_headless`).

use axcenity_anim::Animators;
use axcenity_character::{Controllers, MoveInput};
use axcenity_core::{ClassName, Value, World};
use axcenity_render::glam::Vec3;
use axcenity_render::{Camera, GraphicsSettings, Quality, TextureRenderer};

use super::character_capture::{Stage, Stance, repository_library, stage_world};

const FRAME: f32 = 1.0 / 60.0;

/// The default character staged (`stage_world`, playing Idle), its
/// camera zoomed all the way in, after `frames` frames of the game's
/// order: the controllers, the Animators, then the eyes.
fn zoomed_in(stage: &Stage, frames: usize) -> (World, Animators, Controllers) {
    looking(stage, frames, None)
}

/// [`zoomed_in`], the mouse turned in the first frame to look `pitch`
/// degrees up (down negative), when given.
fn looking(stage: &Stage, frames: usize, pitch: Option<f32>) -> (World, Animators, Controllers) {
    let default = axcenity_gameplay::description::default_description(
        &axcenity_gameplay::description::library(&stage.assets),
        axcenity_avatar::DEFAULT_BASE,
    );
    let (mut world, mut animators) =
        stage_world(&stage.assets, &default, Stance::Idle, &[]).expect("the stage");
    let controller = world.all_below(world.workspace(), |class| {
        class == ClassName::ThirdPersonController
    })[0];
    world
        .set_property(controller, "CameraDistance", Value::Number(0.5))
        .unwrap();
    // Held still, so the camera looks exactly where the mouse turned it
    // (the default character's body camera breathes).
    world
        .set_property(controller, "BodyCamera", Value::Number(0.0))
        .unwrap();
    let mut controllers = Controllers::default();
    for frame in 0..frames {
        let mut input = MoveInput::default();
        if frame == 0
            && let Some(pitch) = pitch
        {
            // Play starts 18° down; the mouse turns 0.003 radians a pixel.
            input.look_dy = (-18.0 - pitch).to_radians() / 0.003;
        }
        controllers.step(&mut world, &stage.assets, input, FRAME);
        controllers.keep_kinematic(&mut world);
        animators.update(&mut world, &stage.assets, f64::from(FRAME));
        controllers.place_eyes(&world, &stage.assets, animators.poses());
    }
    (world, animators, controllers)
}

#[test]
fn zoomed_all_the_way_in_the_camera_is_at_the_default_characters_eyes() {
    let stage = Stage::new("eyes", &repository_library()).expect("the stage");
    let (world, _, controllers) = looking(&stage, 30, Some(0.0));
    assert!(controllers.zoomed_to_eyes(&world));
    let view = controllers.view(&world).unwrap();
    // A 1.75 m body (5 units) has its eyes about 1.63 m up (4.66 units),
    // and they're in front of the middle of its head, which faces -Z.
    assert!(
        view.position.y > 4.4 && view.position.y < 4.9,
        "eyes {} units up",
        view.position.y
    );
    assert!(
        view.position.z < -0.1 && view.position.z > -0.7,
        "eyes {} units ahead",
        -view.position.z
    );
    assert!(view.position.x.abs() < 0.1, "{:?}", view.position);
    // Idle moves the head: the eyes move with it.
    let (world_later, _, later) = zoomed_in(&stage, 75);
    let moved = later.view(&world_later).unwrap().position;
    assert_ne!(moved, view.position, "the eyes ride on the posed head");
}

/// What the eyes see at `pitch` degrees (up positive), as RGBA, with the
/// character drawn or left out.
fn seen(
    device: &axcenity_render::wgpu::Device,
    queue: &axcenity_render::wgpu::Queue,
    stage: &Stage,
    pitch: f32,
    with_character: bool,
) -> Vec<u8> {
    let (mut world, animators, controllers) = looking(stage, 30, Some(pitch));
    let view = controllers.view(&world).unwrap();
    assert!(
        (view.orientation.x - pitch).abs() < 0.01,
        "{:?}",
        view.orientation
    );
    let at = Vec3::new(view.position.x, view.position.y, view.position.z);
    let (sin, cos) = pitch.to_radians().sin_cos();
    let camera = Camera {
        position: at,
        look_at: at + Vec3::new(0.0, sin, -cos),
        fov_y_degrees: 70.0,
    };
    if !with_character {
        for part in world.all_below(world.workspace(), |class| class.is_base_part()) {
            if world.get(part).is_some_and(|p| p.name() != "Floor") {
                let _ = world.set_property(part, "Transparency", Value::Number(1.0));
            }
        }
    }
    let mut renderer = TextureRenderer::new(device, queue, SIZE.0, SIZE.1);
    renderer.set_graphics(&GraphicsSettings::preset(Quality::High));
    let mut cache = axcenity_scene::TerrainCache::new();
    // As the player draws it: the head only into shadows.
    cache.set_headless(controllers.at_its_eyes(&world));
    for _ in 0..12 {
        let list = axcenity_scene::build_draw_list_posed(
            &world,
            &stage.assets,
            camera,
            animators.poses(),
            &mut cache,
        );
        renderer.render(&list).unwrap();
    }
    renderer.read_pixels()
}

const SIZE: (u32, u32) = (320, 180);

#[test]
fn from_the_eyes_looking_ahead_or_up_nothing_of_the_head_is_in_the_way() {
    let Some((device, queue)) = super::bench_tests::bench_gpu() else {
        return;
    };
    let stage = Stage::new("eyes-view", &repository_library()).expect("the stage");
    let evidence = std::env::var_os("AXCENITY_EYES_DIR").map(std::path::PathBuf::from);
    for pitch in [0.0, 30.0, 75.0, 85.0, -60.0, -85.0] {
        let with = seen(&device, &queue, &stage, pitch, true);
        if let Some(folder) = &evidence {
            let _ = std::fs::create_dir_all(folder);
            let path = folder.join(format!("eyes-{pitch}.png"));
            super::character_capture::save_png(&path, SIZE.0, SIZE.1, &with).unwrap();
        }
        if pitch < 0.0 {
            // Looking down, the body is seen, as it should be.
            continue;
        }
        let without = seen(&device, &queue, &stage, pitch, false);
        let differ = with
            .chunks(4)
            .zip(without.chunks(4))
            .filter(|(a, b)| a[..3].iter().zip(&b[..3]).any(|(x, y)| x.abs_diff(*y) > 24))
            .count();
        let share = differ as f64 / f64::from(SIZE.0 * SIZE.1);
        assert!(
            share < 0.02,
            "looking {pitch}°: {:.1}% of the view is the head",
            share * 100.0
        );
    }
}

/// The highest corner above the eyes, in units, of what the camera sees of
/// the character in `list` (its items not drawn only into shadows), posed
/// on the CPU by their skins' joints (blend shapes left out).
fn highest_seen_above(list: &axcenity_render::DrawList, eyes: Vec3) -> f32 {
    let mut highest = f32::NEG_INFINITY;
    for item in &list.items {
        if item.decal_role != axcenity_render::DecalRole::Character
            || list.shadow_only.contains(&item.id)
        {
            continue;
        }
        let axcenity_render::Shape::Mesh(mesh) = &item.shape else {
            continue;
        };
        let joints = item.skin.as_ref().map(|skin| skin.joints());
        for (corner, position) in mesh.positions().iter().enumerate() {
            let rest = Vec3::from(*position);
            let posed = match (joints, mesh.skin_joints().get(corner)) {
                (Some(matrices), Some(on)) => {
                    let weights = mesh.skin_weights()[corner];
                    let (mut sum, mut total) = (Vec3::ZERO, 0.0);
                    for (&joint, &weight) in on.iter().zip(&weights) {
                        let Some(matrix) = matrices.get(usize::from(joint)) else {
                            continue;
                        };
                        if weight > 0.0 {
                            sum += matrix.transform_point3(rest) * weight;
                            total += weight;
                        }
                    }
                    if total > 1e-6 { sum / total } else { rest }
                }
                _ => rest,
            };
            let at = item.transform.transform_point3(posed);
            highest = highest.max(at.y - eyes.y);
        }
    }
    highest
}

#[test]
fn at_the_eyes_the_camera_sees_the_body_without_the_head_and_the_head_still_casts_its_shadow() {
    let stage = Stage::new("eyes-headless", &repository_library()).expect("the stage");
    let (world, animators, controllers) = looking(&stage, 30, Some(0.0));
    let character = controllers
        .at_its_eyes(&world)
        .expect("the camera is at the eyes");
    let view = controllers.view(&world).unwrap();
    let eyes = Vec3::new(view.position.x, view.position.y, view.position.z);
    let camera = Camera {
        position: eyes,
        look_at: eyes + Vec3::new(0.0, 0.9, -0.1),
        fov_y_degrees: 70.0,
    };
    let mut cache = axcenity_scene::TerrainCache::new();
    let draw = |cache: &mut axcenity_scene::TerrainCache| {
        axcenity_scene::build_draw_list_posed(
            &world,
            &stage.assets,
            camera,
            animators.poses(),
            cache,
        )
    };
    // Drawn whole, the forehead (and brows, lashes, hair) rise above the
    // eyes all round the camera: looking up, it saw them from inside.
    let whole = draw(&mut cache);
    assert!(whole.shadow_only.is_empty());
    let above = highest_seen_above(&whole, eyes);
    assert!(above > 0.2, "the head rises {above} units above the eyes");

    cache.set_headless(Some(character));
    let headless = draw(&mut cache);
    let above = highest_seen_above(&headless, eyes);
    assert!(above < 0.05, "still seen {above} units above the eyes");
    // Every item of the character still casts its shadow, as before (the
    // shadow keeps its head), each once: the camera's copies cast none.
    let casting = |list: &axcenity_render::DrawList| {
        list.items
            .iter()
            .filter(|item| item.decal_role == axcenity_render::DecalRole::Character)
            .filter(|item| item.casts_shadow)
            .count()
    };
    assert!(casting(&whole) > 0);
    assert_eq!(casting(&headless), casting(&whole));
    // Only into shadows: the body, its face parts (and the briefs, below
    // the head, as they were).
    let only: Vec<_> = headless
        .items
        .iter()
        .filter(|item| headless.shadow_only.contains(&item.id))
        .collect();
    assert_eq!(only.len(), casting(&whole) - 1);
    // The camera's one copy is the body's, under the body's own ID.
    let copies: Vec<_> = headless
        .items
        .iter()
        .filter(|item| item.decal_role == axcenity_render::DecalRole::Character)
        .filter(|item| !item.casts_shadow)
        .collect();
    let body = world.find_first_child(character, "Body").unwrap();
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0].id, axcenity_scene::item_id(body));
}
