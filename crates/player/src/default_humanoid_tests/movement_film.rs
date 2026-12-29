//! Films the movement thread's work for review (not checks): a new
//! project's player, dressed as a new project dresses it, walking up and
//! standing at ease (from three-quarters in front, and closer, from the
//! waist up), jogging and stopping, and sliding from a run (from the
//! side). Each scene goes to
//! `<AXCENITY_FILM_DIR>/<scene>` as `frame_NNNN.png` at 30 frames a second:
//!
//! ```text
//! AXCENITY_FILM_DIR=/tmp/movement cargo test -p axcenity-player --release -- --ignored film_movement --nocapture
//! ```
//!
//! `AXCENITY_FILM_SIZE` (default 960x540), `AXCENITY_FILM_QUALITY` (Low,
//! Medium or High; default Low), `AXCENITY_FILM_SCENES` (names, comma
//! separated; default all) and `AXCENITY_FILM_STEP` (default 2: every other
//! 60th of a second) as in the reactions film.

use axcenity_core::{ClassName, PartType, Vector3};
use axcenity_render::glam::Vec3;
use axcenity_render::{Camera, GraphicsSettings, Quality, TextureRenderer};

use super::*;

/// Where the camera is, from where the character's root part is.
type Framing = fn(Vec3) -> Camera;

struct Scene {
    name: &'static str,
    /// How long each input is held, in 60ths of a second.
    plan: Vec<(usize, MoveInput)>,
    framing: Framing,
}

fn scenes() -> Vec<Scene> {
    let jog = MoveInput {
        run: true,
        ..walk()
    };
    let still = MoveInput::default();
    // It walks toward -Z. The standing scenes: two seconds standing, three
    // walking, and six standing after the stop (the arms settle in that
    // time), filmed from in front and to its right.
    let stand = vec![(120, still), (180, walk()), (360, still)];
    vec![
        Scene {
            name: "stand",
            plan: stand.clone(),
            framing: |root| Camera {
                position: root + Vec3::new(3.2, 0.6, -6.0),
                look_at: root + Vec3::new(0.0, -0.1, 0.0),
                fov_y_degrees: 40.0,
            },
        },
        // The same, from the waist up: the elbows' bend and the hands
        // beside the hips.
        Scene {
            name: "stand-close",
            plan: stand,
            framing: |root| Camera {
                position: root + Vec3::new(1.4, 0.9, -2.6),
                look_at: root + Vec3::new(0.0, 0.55, 0.0),
                fov_y_degrees: 40.0,
            },
        },
        // Two seconds standing, three jogging (Run builds to a sprint),
        // Crouch pressed: a slide from the run (`RunSlide`, on in a new
        // project), and two seconds after it, from its right.
        Scene {
            name: "slide",
            plan: vec![
                (120, still),
                (180, jog),
                (
                    1,
                    MoveInput {
                        crouch: true,
                        ..jog
                    },
                ),
                (150, still),
            ],
            framing: |root| Camera {
                position: root + Vec3::new(7.0, 0.8, -1.0),
                look_at: root + Vec3::new(0.0, -0.3, -0.6),
                fov_y_degrees: 40.0,
            },
        },
        // Two seconds standing, four jogging, the stop, and three standing,
        // from its right, keeping up with it.
        Scene {
            name: "jog-stop",
            plan: vec![(120, still), (240, jog), (180, still)],
            framing: |root| Camera {
                position: root + Vec3::new(7.0, 0.8, -1.0),
                look_at: root + Vec3::new(0.0, 0.0, -0.6),
                fov_y_degrees: 40.0,
            },
        },
    ]
}

#[test]
#[ignore = "films for review; needs a GPU and AXCENITY_FILM_DIR"]
fn film_movement() {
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
        let folder = out.join(scene.name);
        std::fs::create_dir_all(&folder).unwrap();
        film(&scene, &folder, &mut renderer, size);
        eprintln!("filmed {}", folder.display());
    }
}

fn film(scene: &Scene, folder: &std::path::Path, renderer: &mut TextureRenderer, size: (u32, u32)) {
    let mut game = Game::dressed(&format!("movement-film-{}", scene.name));
    // Feet find the ground under them, as in the player.
    game.animators = Animators::with_ground(axcenity_character::foot_ground);
    let floor = game.world.create(ClassName::Part).unwrap();
    for (name, value) in [
        ("Anchored", Value::Bool(true)),
        ("Shape", Value::PartType(PartType::Block)),
        ("Size", Value::Vector3(Vector3::new(400.0, 1.0, 400.0))),
        ("Position", Value::Vector3(Vector3::new(0.0, -0.5, 0.0))),
    ] {
        game.world.set_property(floor, name, value).unwrap();
    }
    game.world
        .set_parent(floor, Some(game.world.workspace()))
        .unwrap();
    game.frames(25, MoveInput::default());
    let character = game.character();
    let root = game
        .world
        .find_first_child(character, "HumanoidRootPart")
        .unwrap();
    let mut cache = axcenity_scene::TerrainCache::new();
    let step = std::env::var("AXCENITY_FILM_STEP")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|&step| step > 0)
        .unwrap_or(2);
    let mut frame = 0usize;
    for &(count, input) in &scene.plan {
        for _ in 0..count {
            game.frames(1, input);
            if frame % step == 0 {
                let at = game.vector(root, "Position");
                let list = axcenity_scene::build_draw_list_posed(
                    &game.world,
                    &game.assets,
                    (scene.framing)(Vec3::new(at.x, at.y, at.z)),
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
