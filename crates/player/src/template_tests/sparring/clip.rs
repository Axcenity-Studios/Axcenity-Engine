//! A short film of the Hand Combat sample at normal speed, to see how a
//! fight plays: the player circles, throws a jab, cross and hook, holds
//! the guard against two blows, then charges the sparring partner down
//! and watches it get up. The first part is from the game's own camera,
//! the charge from the side.

use super::strips::{PARTNER, run, state};
use super::*;

/// Seconds at which the side view takes over from the game's camera.
const SIDE_FROM: f32 = 5.6;
/// The film's length in seconds.
const LENGTH: f32 = 10.5;
/// Pictures a second (the game steps at 60, every second step is drawn).
const RATE: usize = 30;

/// What happens at a moment of the film.
enum Cue {
    /// A Script that runs (`me` and `them` are the two Fighters).
    Script(&'static str),
    /// The Block key (F) held down or let go.
    Guard(bool),
}

/// The film's cues: seconds from the start, and what happens then.
const CUES: &[(f32, Cue)] = &[
    (
        2.0,
        Cue::Script(
            "me:Attack() task.delay(0.3, function() me:Attack() end) \
             task.delay(0.65, function() me:Attack() end)",
        ),
    ),
    (3.6, Cue::Guard(true)),
    (
        3.9,
        Cue::Script("them:Attack() task.delay(0.35, function() them:Attack() end)"),
    ),
    (5.2, Cue::Guard(false)),
    (6.0, Cue::Script("me:HeavyAttack()")),
];

/// Draws the film as `NNNN.png` in `AXCENITY_CLIP` (default
/// `target/combat-clip`), 30 pictures a second at 1280 × 720:
/// `cargo test -p axcenity-player --lib write_combat_clip -- --ignored`,
/// then `ffmpeg -framerate 30 -i target/combat-clip/%04d.png -pix_fmt
/// yuv420p combat.mp4`. With `AXCENITY_STRIPS_DRY` set it prints the two
/// fighters' states instead (no GPU needed).
#[test]
#[ignore = "films the sample's fight; run by hand to watch it"]
fn write_combat_clip() {
    use axcenity_render::glam::Vec3;
    use axcenity_render::{Camera, GraphicsSettings, Quality, TextureRenderer};
    let dry = std::env::var_os("AXCENITY_STRIPS_DRY").is_some();
    let out = std::env::var_os("AXCENITY_CLIP").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/combat-clip"),
        PathBuf::from,
    );
    fs::create_dir_all(&out).unwrap();
    let folder = built_game(COMBAT, "combat-clip");
    fs::remove_file(folder.join("scripts/Opponent.server.lua")).unwrap();
    let saves = temp("combat-clip", "saves");
    let (mut app, _) = App::open_game(&folder, &saves, 1.0, Start::Alone);
    let gpu = (!dry).then(|| super::super::super::tests::test_gpu().expect("a GPU to draw with"));
    let mut renderer = gpu.as_ref().map(|(device, queue)| {
        let mut renderer = TextureRenderer::new(device, queue, VIEW.0, VIEW.1);
        renderer.set_graphics(&GraphicsSettings::preset(Quality::Medium));
        renderer
    });
    let mut terrain = axcenity_scene::TerrainCache::new();
    let frame = |app: &mut App, events: &[InputEvent], input: MoveInput| {
        let problems = app.game_frame(events, input);
        assert!(problems.is_empty(), "{problems:#?}");
    };
    for _ in 0..30 {
        frame(&mut app, &[], MoveInput::default());
    }
    run(&mut app, "Partner", PARTNER);
    for _ in 0..60 {
        frame(&mut app, &[], MoveInput::default());
    }
    let me = character_of(&app.sim.world, player(&app.sim.world, "Player")).unwrap();
    let them = opponent(&app.sim.world).expect("the sparring partner");
    for (character, z) in [(me, 9.0), (them, 5.0)] {
        let world = &mut app.sim.world;
        let at = character_at(world, character);
        move_character(world, character, Vector3::new(-at.x, 3.5 - at.y, z - at.z));
    }
    for _ in 0..90 {
        frame(&mut app, &[], MoveInput::default());
    }
    let steps = (LENGTH * 60.0) as usize;
    let mut cue = 0;
    let mut side: Option<Camera> = None;
    for step in 0..steps {
        let seconds = step as f32 / 60.0;
        let mut events = Vec::new();
        while let Some((_, what)) = CUES.get(cue).filter(|(at, _)| *at <= seconds) {
            match what {
                Cue::Script(source) => run(
                    &mut app,
                    &format!("cue{cue}"),
                    &format!(
                        "local me = game:GetService(\"Players\"):GetPlayers()[1].Character\n\
                         me = me:FindFirstChildOfClass(\"Fighter\")\n\
                         local them = world.Opponent:FindFirstChildOfClass(\"Fighter\")\n{source}"
                    ),
                ),
                Cue::Guard(down) => events.push(key(KeyCode::F, *down)),
            }
            cue += 1;
        }
        // Circling the partner at a walk, to the right and back again,
        // keeping 4 units off (the stick is the camera's way round).
        let way = if seconds < 0.9 {
            1.0
        } else if seconds < 1.8 {
            -1.0
        } else {
            0.0
        };
        let stick = {
            let world = &app.sim.world;
            let (a, b) = (character_at(world, me), character_at(world, them));
            let out = Vec3::new(a.x - b.x, 0.0, a.z - b.z);
            let round = Vec3::Y.cross(out).normalize_or_zero() * way;
            let back = out.normalize_or_zero() * (4.0 - out.length()) * 0.5 * way.abs();
            let walk = (round + back) * 0.5;
            let shown = app.shown_camera();
            let ahead = (shown.look_at - shown.position)
                .with_y(0.0)
                .normalize_or_zero();
            let right = Vec3::new(-ahead.z, 0.0, ahead.x);
            [walk.dot(right), walk.dot(ahead)]
        };
        let input = MoveInput {
            stick,
            ..MoveInput::default()
        };
        frame(&mut app, &events, input);
        if step % (60 / RATE) != 0 {
            continue;
        }
        let world = &app.sim.world;
        let name = format!("{:04}", step / (60 / RATE));
        if dry {
            eprintln!(
                "{name} {seconds:.2}: player {} {} at {:.2?}; partner {} {} at {:.2?}",
                state(world, me),
                health(world, me),
                character_at(world, me),
                state(world, them),
                health(world, them),
                character_at(world, them),
            );
            continue;
        }
        let camera = if seconds < SIDE_FROM {
            app.shown_camera()
        } else {
            // From the side, held still where the charge starts, a little
            // toward where the partner will fall.
            *side.get_or_insert_with(|| {
                let (a, b) = (character_at(world, me), character_at(world, them));
                let (a, b) = (Vec3::new(a.x, a.y, a.z), Vec3::new(b.x, b.y, b.z));
                let line = Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or_zero();
                let side = Vec3::new(line.z, 0.0, -line.x);
                let middle = (a + b) / 2.0 + line * 1.0;
                Camera {
                    position: middle + side * 12.0 + Vec3::Y * 0.8,
                    look_at: middle - Vec3::Y * 0.4,
                    fov_y_degrees: 34.0,
                }
            })
        };
        let (list, _) = axcenity_scene::build_draw_list_with_ui_interaction(
            world,
            &app.sim.assets,
            camera,
            VIEW,
            &app.stylesheets,
            axcenity_scene::UiFrame {
                interaction: &mut Default::default(),
                input: Default::default(),
                seconds: 0.0,
                seen_from: None,
            },
            app.sim.animators.poses(),
            &mut terrain,
        );
        let renderer = renderer.as_mut().unwrap();
        renderer.render(&list).unwrap();
        super::super::super::tests::write_png(
            &out.join(format!("{name}.png")),
            &renderer.read_pixels(),
            VIEW,
        );
    }
    let _ = fs::remove_dir_all(&folder);
    let _ = fs::remove_dir_all(&saves);
}
