//! A film of the Hand Combat sample's two fighters moving freely, to judge
//! their footwork beside real boxers: the sample's own sparring partner
//! (its script) and the player, who circles it a little out of reach and
//! steps in to punch now and then. One camera, from the side at chest
//! height, close, following the two.

use super::strips::run;
use super::*;

/// The film's length in seconds.
const LENGTH: f32 = 12.0;
/// Pictures a second (the game steps at 60, every second step is drawn).
const RATE: usize = 30;
/// Units the player keeps from the partner while it circles: just out of
/// a jab's reach, as the partner does.
const KEEP: f32 = 3.4;
/// When the player throws (seconds), how many blows (1 to 3), and when
/// it holds its guard up.
const THROWS: &[(f32, u32)] = &[(1.4, 1), (3.1, 2), (5.2, 1), (6.6, 3), (9.4, 1), (10.6, 2)];
const GUARD: (f32, f32) = (7.9, 8.8);

/// Draws the film as `NNNN.png` in `AXCENITY_CLIP` (default
/// `target/footwork-clip`), 30 pictures a second at 1280 × 720:
/// `cargo test -p axcenity-player --lib write_footwork_clip -- --ignored`.
/// With `AXCENITY_STRIPS_DRY` set it prints where the two are instead.
#[test]
#[ignore = "films the sample's fighters moving; run by hand to watch it"]
fn write_footwork_clip() {
    use axcenity_render::glam::Vec3;
    use axcenity_render::{Camera, GraphicsSettings, Quality, TextureRenderer};
    let dry = std::env::var_os("AXCENITY_STRIPS_DRY").is_some();
    let out = std::env::var_os("AXCENITY_CLIP").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/footwork-clip"),
        PathBuf::from,
    );
    fs::create_dir_all(&out).unwrap();
    let folder = built_game(COMBAT, "footwork-clip");
    let saves = temp("footwork-clip", "saves");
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
    // The sample's own partner steps in once the player has a character.
    for _ in 0..240 {
        frame(&mut app, &[], MoveInput::default());
        if opponent(&app.sim.world).is_some() {
            break;
        }
    }
    let me = character_of(&app.sim.world, player(&app.sim.world, "Player")).unwrap();
    let them = opponent(&app.sim.world).expect("the sparring partner");
    for (character, z) in [(me, 5.0 + KEEP + 0.4), (them, 5.0)] {
        let world = &mut app.sim.world;
        let at = character_at(world, character);
        move_character(world, character, Vector3::new(-at.x, 3.5 - at.y, z - at.z));
    }
    // Enough health that neither is knocked out while the film runs, and
    // the controls panel out of the way of the legs.
    run(
        &mut app,
        "film",
        "for _, name in { \"Player\", \"Opponent\" } do\n\
         local health = (game:GetService(\"Players\"):GetPlayers()[1].Character.Name == name \
         and game:GetService(\"Players\"):GetPlayers()[1].Character or world:FindFirstChild(name))\
         :FindFirstChildWhichIsA(\"Health\")\n\
         health.MaxHealth = 10000 health.Health = 10000 end\n\
         world.Hud.Controls.Visible = false",
    );
    for _ in 0..60 {
        frame(&mut app, &[], MoveInput::default());
    }
    let steps = (LENGTH * 60.0) as usize;
    let mut thrown = 0;
    let mut guard = false;
    let mut way = 1.0f32;
    let mut camera: Option<Camera> = None;
    for step in 0..steps {
        let seconds = step as f32 / 60.0;
        let mut events = Vec::new();
        if let Some(&(_, blows)) = THROWS.get(thrown).filter(|(at, _)| *at <= seconds) {
            let presses: String = (0..blows)
                .map(|n| {
                    format!(
                        "task.delay({}, function() me:Attack() end) ",
                        0.32 * n as f32
                    )
                })
                .collect();
            run(
                &mut app,
                &format!("throw{thrown}"),
                &format!(
                    "local me = game:GetService(\"Players\"):GetPlayers()[1].Character\n\
                     me = me:FindFirstChildOfClass(\"Fighter\")\n{presses}"
                ),
            );
            thrown += 1;
        }
        let guarding = seconds >= GUARD.0 && seconds < GUARD.1;
        if guarding != guard {
            events.push(key(KeyCode::F, guarding));
            guard = guarding;
        }
        // Circling the partner a little out of reach, one way and then the
        // other every two seconds (the stick is the camera's way round).
        if step % 120 == 0 && step > 0 {
            way = -way;
        }
        let (a, b) = {
            let world = &app.sim.world;
            let (a, b) = (character_at(world, me), character_at(world, them));
            (Vec3::new(a.x, a.y, a.z), Vec3::new(b.x, b.y, b.z))
        };
        let stick = {
            let out = Vec3::new(a.x - b.x, 0.0, a.z - b.z);
            let round = Vec3::Y.cross(out).normalize_or_zero() * way * 0.35;
            let back = out.normalize_or_zero() * ((KEEP - out.length()) * 0.4).clamp(-0.4, 0.4);
            let walk = round + back;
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
        // From the side of the line between the two, at chest height,
        // following them slowly so the picture doesn't swing.
        let middle = (a + b) / 2.0;
        let line = Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or(Vec3::Z);
        let side = Vec3::new(line.z, 0.0, -line.x);
        let side = camera.map_or(side, |c| {
            let was = Vec3::new(c.position.x - c.look_at.x, 0.0, c.position.z - c.look_at.z)
                .normalize_or(side);
            // Stay on the side the camera is on.
            let side = if side.dot(was) < 0.0 { -side } else { side };
            was.lerp(side, 0.02).normalize_or(side)
        });
        let chest = Vec3::new(middle.x, middle.y + 0.3, middle.z);
        let look = camera.map_or(chest, |c| c.look_at.lerp(chest, 0.05));
        camera = Some(Camera {
            position: look + side * 12.5 + Vec3::Y * 0.6,
            look_at: look,
            fov_y_degrees: 30.0,
        });
        if step % (60 / RATE) != 0 {
            continue;
        }
        let world = &app.sim.world;
        let name = format!("{:04}", step / (60 / RATE));
        if dry {
            eprintln!(
                "{name} {seconds:.2}: player {} at {:.2?}; partner {} at {:.2?}; apart {:.2}; controls {:?}",
                health(world, me),
                character_at(world, me),
                health(world, them),
                character_at(world, them),
                Vec3::new(a.x - b.x, 0.0, a.z - b.z).length(),
                world
                    .find_first_child(world.workspace(), "Hud")
                    .and_then(|hud| world.find_first_child(hud, "Controls"))
                    .and_then(|c| world.get(c)?.property("TextTransparency").cloned()),
            );
            continue;
        }
        let (list, _) = axcenity_scene::build_draw_list_with_ui_interaction(
            world,
            &app.sim.assets,
            camera.unwrap(),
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
