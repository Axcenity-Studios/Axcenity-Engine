//! Films the character reactions for review (not checks): a hand on a wall
//! while walking past and a look at something beside the path, a vault, a
//! hang that shimmies and climbs up, and a face close-up through a sprint
//! and a hit. Each scene is filmed twice, with the new project's
//! `CharacterReactions` off and on, into `<AXCENITY_FILM_DIR>/<scene>-off`
//! and `-on` as `frame_NNNN.png` at 30 frames a second:
//!
//! ```text
//! AXCENITY_FILM_DIR=/tmp/reactions cargo test -p axcenity-player --release -- --ignored film_character_reactions --nocapture
//! ```
//!
//! `AXCENITY_FILM_SIZE` (default 960x540), `AXCENITY_FILM_QUALITY` (Low,
//! Medium or High; default Low) and `AXCENITY_FILM_SCENES` (names, comma
//! separated; default all) as in the combat film. `AXCENITY_FILM_STEP`
//! (default 2: every other 60th of a second) films fewer frames for a quick
//! look at the framing.

use axcenity_core::{ClassName, PartType, Vector3};
use axcenity_render::glam::Vec3;
use axcenity_render::{Camera, GraphicsSettings, Quality, TextureRenderer};

use super::*;

/// Where the camera is, from where the character's root and head are.
type Framing = fn(Vec3, Vec3) -> Camera;

struct Scene {
    name: &'static str,
    /// Anchored blocks, as (size, centre).
    boxes: Vec<([f32; 3], [f32; 3])>,
    /// How long each input is held, in 60ths of a second.
    plan: Vec<(usize, MoveInput)>,
    /// The frame from which the controller's LookTarget is the second box.
    look_at: Option<usize>,
    /// The frame on which the character's Health drops to 55.
    hit_at: Option<usize>,
    framing: Framing,
}

fn scenes() -> Vec<Scene> {
    let jog = MoveInput {
        run: true,
        ..walk()
    };
    let still = MoveInput::default();
    vec![
        // A wall along the path's left (it walks toward -Z, its left is
        // -X), and a block beside the path to look at.
        Scene {
            name: "wall",
            boxes: vec![
                ([1.0, 8.0, 40.0], [-1.55, 4.0, -18.0]),
                ([0.8, 0.8, 0.8], [3.5, 4.2, -14.0]),
            ],
            plan: vec![(30, still), (240, walk()), (60, still)],
            look_at: Some(150),
            hit_at: None,
            // Behind and to the right, above the shoulder: the left hand
            // on the wall and the head turning to the block.
            framing: |root, _| Camera {
                position: root + Vec3::new(4.5, 4.5, 9.0),
                look_at: root + Vec3::new(-0.8, 0.0, -2.0),
                fov_y_degrees: 40.0,
            },
        },
        // A waist-high wall jogged into.
        Scene {
            name: "vault",
            boxes: vec![([20.0, 2.9, 0.4], [0.0, 1.45, -9.0])],
            plan: vec![(30, still), (150, jog), (40, still)],
            look_at: None,
            hit_at: None,
            // From its right, keeping up with it.
            framing: |root, _| Camera {
                position: Vec3::new(9.0, root.y + 2.0, root.z + 2.0),
                look_at: Vec3::new(0.0, root.y + 0.5, root.z - 1.0),
                fov_y_degrees: 40.0,
            },
        },
        // A jump to a ledge 7 up, a hang, along it to the left, and a jump
        // that climbs up and walks on.
        Scene {
            name: "hang",
            boxes: vec![([16.0, 7.0, 10.0], [0.0, 3.5, -6.0])],
            plan: vec![
                (40, still),
                (
                    1,
                    MoveInput {
                        jump: true,
                        ..walk()
                    },
                ),
                (30, walk()),
                (50, still),
                (
                    60,
                    MoveInput {
                        left: true,
                        ..still
                    },
                ),
                (30, still),
                (
                    1,
                    MoveInput {
                        jump: true,
                        ..still
                    },
                ),
                (110, walk()),
            ],
            look_at: None,
            hit_at: None,
            // From the front-right, a little above it, keeping up with it.
            framing: |root, _| Camera {
                position: root + Vec3::new(8.0, 2.0, 8.0),
                look_at: root + Vec3::new(0.0, 1.0, -1.0),
                fov_y_degrees: 40.0,
            },
        },
        // Eight seconds of sprinting, a stop to get its breath, and a hit.
        Scene {
            name: "face",
            boxes: vec![],
            plan: vec![(30, still), (480, jog), (240, still)],
            look_at: None,
            hit_at: Some(690),
            // In front of the face, running backward with it.
            framing: |_, head| Camera {
                position: head + Vec3::new(0.35, 0.1, -2.4),
                look_at: head + Vec3::new(0.0, 0.05, 0.0),
                fov_y_degrees: 25.0,
            },
        },
    ]
}

#[test]
#[ignore = "films for review; needs a GPU and AXCENITY_FILM_DIR"]
fn film_character_reactions() {
    let Some(out) = std::env::var_os("AXCENITY_FILM_DIR").map(std::path::PathBuf::from) else {
        return;
    };
    let Some((device, queue)) = crate::tests::test_gpu() else {
        eprintln!("no GPU");
        return;
    };
    let size: (u32, u32) = std::env::var("AXCENITY_FILM_SIZE")
        .ok()
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or((960, 540));
    let only: Option<Vec<String>> = std::env::var("AXCENITY_FILM_SCENES").ok().map(|names| {
        names
            .split(',')
            .map(|name| name.trim().to_owned())
            .collect()
    });
    let mut renderer = TextureRenderer::new(&device, &queue, size.0, size.1);
    renderer.set_graphics(&GraphicsSettings::preset(
        match std::env::var("AXCENITY_FILM_QUALITY").as_deref() {
            Ok("Medium") => Quality::Medium,
            Ok("High") => Quality::High,
            _ => Quality::Low,
        },
    ));
    for scene in scenes() {
        if only
            .as_ref()
            .is_some_and(|only| !only.iter().any(|name| name == scene.name))
        {
            continue;
        }
        for on in [false, true] {
            let folder = out.join(format!("{}-{}", scene.name, if on { "on" } else { "off" }));
            std::fs::create_dir_all(&folder).unwrap();
            film(&scene, on, &folder, &mut renderer, size);
            eprintln!("filmed {}", folder.display());
        }
    }
}

fn film(
    scene: &Scene,
    on: bool,
    folder: &std::path::Path,
    renderer: &mut TextureRenderer,
    size: (u32, u32),
) {
    let mut game = Game::new(&format!("film-{}", scene.name));
    // Hands and feet find what's under and beside them, as in the player.
    game.animators = Animators::with_ground(axcenity_character::foot_ground);
    let starter = game.world.starter_player();
    game.world
        .set_property(starter, "CharacterReactions", Value::Bool(on))
        .unwrap();
    let mut look_part = None;
    let floor = ([400.0, 1.0, 400.0], [0.0, -0.5, 0.0]);
    for (index, (size, centre)) in scene.boxes.iter().chain([&floor]).enumerate() {
        let part = game.world.create(ClassName::Part).unwrap();
        for (name, value) in [
            ("Anchored", Value::Bool(true)),
            ("Shape", Value::PartType(PartType::Block)),
            (
                "Size",
                Value::Vector3(Vector3::new(size[0], size[1], size[2])),
            ),
            (
                "Position",
                Value::Vector3(Vector3::new(centre[0], centre[1], centre[2])),
            ),
        ] {
            game.world.set_property(part, name, value).unwrap();
        }
        game.world
            .set_parent(part, Some(game.world.workspace()))
            .unwrap();
        if scene.look_at.is_some() && index == 1 {
            game.world
                .set_property(part, "CanCollide", Value::Bool(false))
                .unwrap();
            look_part = Some(part);
        }
    }
    game.frames(25, MoveInput::default());
    let character = game.character();
    let root = game
        .world
        .find_first_child(character, "HumanoidRootPart")
        .unwrap();
    let body = game.world.find_first_child(character, "Body").unwrap();
    let controller = game
        .world
        .find_first_child(character, "ThirdPersonController")
        .unwrap();
    let health = game.world.find_first_child(character, "Health");
    let model = game.assets.model_blocking(MODEL).unwrap();
    let rig = model.rig.clone().unwrap();
    let head_bone = rig.bone("Head").unwrap();
    let mut cache = axcenity_scene::TerrainCache::new();
    let step = std::env::var("AXCENITY_FILM_STEP")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|&step| step > 0)
        .unwrap_or(2);
    let mut frame = 0usize;
    for &(count, input) in &scene.plan {
        for _ in 0..count {
            if scene.look_at == Some(frame) {
                game.world
                    .set_property(controller, "LookTarget", Value::Instance(look_part))
                    .unwrap();
            }
            if let (true, Some(health)) = (scene.hit_at == Some(frame), health) {
                game.world
                    .set_property(health, "Health", Value::Number(55.0))
                    .unwrap();
            }
            game.frames(1, input);
            if frame.is_multiple_of(step) {
                let at = game.vector(root, "Position");
                let at = Vec3::new(at.x, at.y, at.z);
                let posed = game.animators.poses().get(&body).cloned();
                let head = axcenity_anim::ragdoll::bone_in_world(
                    &game.world,
                    body,
                    &rig,
                    posed.as_deref(),
                    head_bone,
                )
                .map_or(at, |head| head.w_axis.truncate());
                let list = axcenity_scene::build_draw_list_posed(
                    &game.world,
                    &game.assets,
                    (scene.framing)(at, head),
                    game.animators.poses(),
                    &mut cache,
                );
                renderer.render(&list).unwrap();
                crate::tests::write_png(
                    &folder.join(format!("frame_{:04}.png", frame / step)),
                    &renderer.read_pixels(),
                    size,
                );
            }
            frame += 1;
        }
    }
}
