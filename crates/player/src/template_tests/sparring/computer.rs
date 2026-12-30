//! A film of two computer fighters (`Fighter.ControlledBy` "Computer")
//! fighting each other with no script of their own, on two adults of
//! different heights: about 1.90 m and 1.65 m tall (the base is 1.75 m).
//! Made from the Hand Combat sample with its own sparring partner's script
//! left out; the
//! player's character stands aside with no Fighter. One camera, from the
//! side at chest height, following the two.

use super::strips::{run, state};
use super::*;

/// The film's length in seconds.
const LENGTH: f32 = 14.0;
/// Pictures a second (the game steps at 60, every second step is drawn).
const RATE: usize = 30;

/// The two, set up by a script as a game would: copies of the
/// StarterCharacter wearing the sample's looks with their body changed,
/// each with a Fighter the computer controls.
const SETUP: &str = r#"
local PlayerSetup = game:GetService("PlayerSetup")
local me = game:GetService("Players"):GetPlayers()[1].Character
me:FindFirstChildOfClass("Fighter"):Destroy()
me:PivotTo(Transform.new(me:GetPivot().Position + Vector3.new(60, 0, 60)))
local start = world:WaitForChild("OpponentStart")
local looks = world:WaitForChild("Looks")
local function fighter(name, look, body, z, skill)
	local model = PlayerSetup:WaitForChild("StarterCharacter"):Clone()
	model.Name = name
	local root = model:FindFirstChild("HumanoidRootPart")
	local lift = model:GetPivot().Position.Y - (root.Position.Y - root.Size.Y / 2)
	model:PivotTo(Transform.new(Vector3.new(start.Position.X, start.Position.Y + lift, z)))
	local humanoid = Instance.new("Humanoid")
	humanoid.Parent = model
	local fighter = Instance.new("Fighter")
	fighter.ControlledBy = Enum.FighterControl.Computer
	fighter.Skill = skill
	fighter.FallWhenKnockedOut = true
	fighter.Parent = model
	model.Parent = world
	local description = looks[look]:Clone()
	description.Data = string.gsub(description.Data, '"hand_size": 0%.94', body)
	humanoid:ApplyDescription(description)
	model:FindFirstChild("ThirdPersonController").FootPlacement = true
	local health = model:FindFirstChildWhichIsA("Health")
	health.MaxHealth = 10000
	health.Health = 10000
end
fighter("Tall", "BlueCorner",
	'"height": 1.086, "fat": 0.4, "muscle": 0.4, "hand_size": 0.94', start.Position.Z - 4, 0.7)
fighter("Short", "RedCorner",
	'"height": 0.943, "muscle": 0.2, "hand_size": 0.94', start.Position.Z + 4, 0.7)
world.Hud.Enabled = false
"#;

/// Draws the film as `NNNN.png` in `AXCENITY_CLIP` (default
/// `target/computer-clip`), 30 pictures a second at 1280 × 720:
/// `cargo test -p axcenity-player --lib write_computer_fighters_clip --
/// --ignored`. With `AXCENITY_STRIPS_DRY` set it prints where the two
/// are instead.
#[test]
#[ignore = "films two computer fighters; run by hand to watch it"]
fn write_computer_fighters_clip() {
    use axcenity_render::glam::Vec3;
    use axcenity_render::{Camera, GraphicsSettings, Quality, TextureRenderer};
    let dry = std::env::var_os("AXCENITY_STRIPS_DRY").is_some();
    let out = std::env::var_os("AXCENITY_CLIP").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/computer-clip"),
        PathBuf::from,
    );
    fs::create_dir_all(&out).unwrap();
    let folder = built_game(COMBAT, "computer-clip");
    // No sparring partner of the sample's own: the two below fight alone.
    let _ = fs::remove_file(folder.join("scripts/Opponent.server.lua"));
    let saves = temp("computer-clip", "saves");
    let (mut app, _) = App::open_game(&folder, &saves, 1.0, Start::Alone);
    let gpu = (!dry).then(|| super::super::super::tests::test_gpu().expect("a GPU to draw with"));
    let mut renderer = gpu.as_ref().map(|(device, queue)| {
        let mut renderer = TextureRenderer::new(device, queue, VIEW.0, VIEW.1);
        renderer.set_graphics(&GraphicsSettings::preset(Quality::Medium));
        renderer
    });
    let mut terrain = axcenity_scene::TerrainCache::new();
    let frame = |app: &mut App| {
        let problems = app.game_frame(&[], MoveInput::default());
        assert!(problems.is_empty(), "{problems:#?}");
    };
    for _ in 0..240 {
        frame(&mut app);
        let me = player(&app.sim.world, "Player");
        if character_of(&app.sim.world, me).is_some_and(|character| {
            app.sim
                .world
                .find_first_child(character, "Fighter")
                .is_some()
        }) {
            break;
        }
    }
    run(&mut app, "two_fighters", SETUP);
    for _ in 0..30 {
        frame(&mut app);
    }
    let world = &app.sim.world;
    let tall = world
        .find_first_child(world.workspace(), "Tall")
        .expect("Tall");
    let short = world
        .find_first_child(world.workspace(), "Short")
        .expect("Short");
    let steps = (LENGTH * 60.0) as usize;
    let mut camera: Option<Camera> = None;
    for step in 0..steps {
        let seconds = step as f32 / 60.0;
        frame(&mut app);
        let (a, b) = {
            let world = &app.sim.world;
            let (a, b) = (character_at(world, tall), character_at(world, short));
            (Vec3::new(a.x, a.y, a.z), Vec3::new(b.x, b.y, b.z))
        };
        // From the side of the line between the two, at chest height,
        // following them slowly so the picture doesn't swing.
        let middle = (a + b) / 2.0;
        let line = Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or(Vec3::Z);
        let side = Vec3::new(line.z, 0.0, -line.x);
        let side = camera.map_or(side, |c| {
            let was = Vec3::new(c.position.x - c.look_at.x, 0.0, c.position.z - c.look_at.z)
                .normalize_or(side);
            let side = if side.dot(was) < 0.0 { -side } else { side };
            was.lerp(side, 0.02).normalize_or(side)
        });
        let chest = Vec3::new(middle.x, middle.y + 0.3, middle.z);
        let look = camera.map_or(chest, |c| c.look_at.lerp(chest, 0.05));
        camera = Some(Camera {
            position: look + side * 13.5 + Vec3::Y * 0.6,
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
                "{name} {seconds:.2}: tall {} {} at {:.2?}; short {} {} at {:.2?}; apart {:.2}",
                health(world, tall),
                state(world, tall),
                character_at(world, tall),
                health(world, short),
                state(world, short),
                character_at(world, short),
                Vec3::new(a.x - b.x, 0.0, a.z - b.z).length(),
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
}

/// The player (about 1.65 m) and an enemy (about 1.90 m) as Insert >
/// Enemy Fighter makes one: a copy of the StarterCharacter with a Fighter
/// the computer controls, falling when knocked out, its feet planted.
const PLAYER_AND_ENEMY: &str = r#"
local PlayerSetup = game:GetService("PlayerSetup")
local me = game:GetService("Players"):GetPlayers()[1].Character
local looks = world:WaitForChild("Looks")
local function look(name, body)
	local description = looks[name]:Clone()
	description.Data = string.gsub(description.Data, '"hand_size": 0%.94', body)
	return description
end
me:FindFirstChildOfClass("Humanoid"):ApplyDescription(look("BlueCorner", '"height": 0.943, "hand_size": 0.94'))
local start = world:WaitForChild("OpponentStart")
local enemy = PlayerSetup:WaitForChild("StarterCharacter"):Clone()
enemy.Name = "Enemy"
local root = enemy:FindFirstChild("HumanoidRootPart")
local lift = enemy:GetPivot().Position.Y - (root.Position.Y - root.Size.Y / 2)
enemy:PivotTo(Transform.new(start.Position + Vector3.new(0, lift, 0)))
local humanoid = Instance.new("Humanoid")
humanoid.Parent = enemy
local fighter = Instance.new("Fighter")
fighter.ControlledBy = Enum.FighterControl.Computer
fighter.FallWhenKnockedOut = true
fighter.Parent = enemy
enemy.Parent = world
humanoid:ApplyDescription(look("RedCorner", '"height": 1.086, "fat": 0.3, "muscle": 0.4, "hand_size": 0.94'))
enemy:FindFirstChild("ThirdPersonController").FootPlacement = true
for _, character in { me, enemy } do
	local health = character:FindFirstChildWhichIsA("Health")
	health.MaxHealth = 10000
	health.Health = 10000
end
world.Hud.Enabled = false
"#;

/// The player fighting an Enemy Fighter, from the game's own camera, as
/// Paul would play it: the player circles a little out of reach and
/// throws now and then, the enemy fights by itself. Draws `NNNN.png` in
/// `AXCENITY_CLIP` (default `target/enemy-clip`):
/// `cargo test -p axcenity-player --lib write_player_vs_enemy_clip --
/// --ignored`. With `AXCENITY_STRIPS_DRY` set it prints where the two are.
#[test]
#[ignore = "films a player against an Enemy Fighter; run by hand to watch it"]
fn write_player_vs_enemy_clip() {
    use axcenity_render::glam::Vec3;
    use axcenity_render::{Camera, GraphicsSettings, Quality, TextureRenderer};
    /// Units the player keeps from the enemy while it circles.
    const KEEP: f32 = 3.6;
    /// What the player does when (seconds), on its Fighter `me`: every kind
    /// of blow in one fight. The 1.65 m player's punches can't reach up to
    /// the 1.90 m enemy's head, so they go to its body; the enemy's land
    /// on the player's head, or on its guard while it holds it up; the
    /// shoulder charge at the end knocks the enemy down.
    const ACTS: &[(f32, &str)] = &[
        (
            1.6,
            "me:Attack() task.delay(0.32, function() me:Attack() end)",
        ),
        (
            3.3,
            "me:Block(true) task.delay(1.6, function() me:Block(false) end)",
        ),
        (
            5.6,
            "me:Attack() task.delay(0.32, function() me:Attack() end) \
             task.delay(0.64, function() me:Attack() end)",
        ),
        (
            7.8,
            "me:Block(true) task.delay(1.6, function() me:Block(false) end)",
        ),
        (10.2, "me:Attack()"),
        (11.6, "me:HeavyAttack()"),
    ];
    const LONG: f32 = 14.5;
    let dry = std::env::var_os("AXCENITY_STRIPS_DRY").is_some();
    let out = std::env::var_os("AXCENITY_CLIP").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/enemy-clip"),
        PathBuf::from,
    );
    fs::create_dir_all(out.join("game")).unwrap();
    fs::create_dir_all(out.join("side")).unwrap();
    let folder = built_game(COMBAT, "enemy-clip");
    let _ = fs::remove_file(folder.join("scripts/Opponent.server.lua"));
    let saves = temp("enemy-clip", "saves");
    let (mut app, _) = App::open_game(&folder, &saves, 1.0, Start::Alone);
    let gpu = (!dry).then(|| super::super::super::tests::test_gpu().expect("a GPU to draw with"));
    let mut renderer = gpu.as_ref().map(|(device, queue)| {
        let mut renderer = TextureRenderer::new(device, queue, VIEW.0, VIEW.1);
        renderer.set_graphics(&GraphicsSettings::preset(Quality::Medium));
        renderer
    });
    let mut terrain = axcenity_scene::TerrainCache::new();
    let frame = |app: &mut App, input: MoveInput| {
        let problems = app.game_frame(&[], input);
        assert!(problems.is_empty(), "{problems:#?}");
    };
    for _ in 0..240 {
        frame(&mut app, MoveInput::default());
        let me = player(&app.sim.world, "Player");
        if character_of(&app.sim.world, me)
            .is_some_and(|c| app.sim.world.find_first_child(c, "Fighter").is_some())
        {
            break;
        }
    }
    run(&mut app, "player_and_enemy", PLAYER_AND_ENEMY);
    for _ in 0..30 {
        frame(&mut app, MoveInput::default());
    }
    let me = character_of(&app.sim.world, player(&app.sim.world, "Player")).unwrap();
    let world = &app.sim.world;
    let enemy = world
        .find_first_child(world.workspace(), "Enemy")
        .expect("the enemy");
    let mut thrown = 0;
    let mut way = 1.0f32;
    let mut side: Option<Camera> = None;
    for step in 0..(LONG * 60.0) as usize {
        let seconds = step as f32 / 60.0;
        if let Some(&(_, presses)) = ACTS.get(thrown).filter(|(at, _)| *at <= seconds) {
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
        if step % 150 == 0 && step > 0 {
            way = -way;
        }
        let (a, b) = {
            let world = &app.sim.world;
            let (a, b) = (character_at(world, me), character_at(world, enemy));
            (Vec3::new(a.x, a.y, a.z), Vec3::new(b.x, b.y, b.z))
        };
        let stick = {
            let out = Vec3::new(a.x - b.x, 0.0, a.z - b.z);
            let round = Vec3::Y.cross(out).normalize_or_zero() * way * 0.3;
            let back = out.normalize_or_zero() * ((KEEP - out.length()) * 0.4).clamp(-0.4, 0.4);
            let walk = round + back;
            let shown = app.shown_camera();
            let ahead = (shown.look_at - shown.position)
                .with_y(0.0)
                .normalize_or_zero();
            let right = Vec3::new(-ahead.z, 0.0, ahead.x);
            [walk.dot(right), walk.dot(ahead)]
        };
        frame(
            &mut app,
            MoveInput {
                stick,
                ..MoveInput::default()
            },
        );
        if step % 2 != 0 {
            continue;
        }
        // A side view too, as in the computer fighters' film: across the
        // line between the two, following them slowly.
        let middle = (a + b) / 2.0;
        let line = Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or(Vec3::Z);
        let across = Vec3::new(line.z, 0.0, -line.x);
        let across = side.map_or(across, |c: Camera| {
            let was = Vec3::new(c.position.x - c.look_at.x, 0.0, c.position.z - c.look_at.z)
                .normalize_or(across);
            let across = if across.dot(was) < 0.0 {
                -across
            } else {
                across
            };
            was.lerp(across, 0.02).normalize_or(across)
        });
        let chest = Vec3::new(middle.x, middle.y + 0.3, middle.z);
        let look = side.map_or(chest, |c| c.look_at.lerp(chest, 0.05));
        side = Some(Camera {
            position: look + across * 13.5 + Vec3::Y * 0.6,
            look_at: look,
            fov_y_degrees: 30.0,
        });
        if step % 2 != 0 {
            continue;
        }
        let world = &app.sim.world;
        let name = format!("{:04}", step / 2);
        if dry {
            // How far the player's front is off the enemy, in degrees
            // (positive: the enemy is to its left).
            let off = facing(world, me).map_or(f32::NAN, |ahead| {
                let to = Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or_zero();
                ahead.cross(to).y.atan2(ahead.dot(to)).to_degrees()
            });
            eprintln!(
                "{name} {seconds:.2}: player {} {} {:?} off {off:.0} at {:.2?}; enemy {} {} {:?} at {:.2?}; apart {:.2}",
                health(world, me),
                state(world, me),
                reacting(world, me),
                character_at(world, me),
                health(world, enemy),
                state(world, enemy),
                reacting(world, enemy),
                character_at(world, enemy),
                Vec3::new(a.x - b.x, 0.0, a.z - b.z).length(),
            );
            continue;
        }
        let renderer = renderer.as_mut().unwrap();
        for (view, camera) in [("game", app.shown_camera()), ("side", side.unwrap())] {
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
            renderer.render(&list).unwrap();
            super::super::super::tests::write_png(
                &out.join(view).join(format!("{name}.png")),
                &renderer.read_pixels(),
                VIEW,
            );
        }
    }
}

/// The reactions `character` plays now (`Boxing...` and the knockdown).
fn reacting(world: &World, character: InstanceId) -> Vec<String> {
    let Some(animator) = world
        .find_first_child(character, "Body")
        .and_then(|body| world.find_first_child(body, "Animator"))
        .and_then(|animator| world.animator(animator))
    else {
        return Vec::new();
    };
    animator
        .tracks
        .iter()
        .filter(|&&track| world.animation_track(track).is_some_and(|t| t.playing))
        .filter_map(|&track| Some(world.get(track)?.name().to_owned()))
        .filter(|name| {
            name.starts_with("BoxingHit") || name == "BoxingBlocked" || name == "KnockedDown"
        })
        .collect()
}

/// Which way `character`'s root part faces across the ground (its
/// `Orientation` turns about Y first, and its front is -Z).
fn facing(world: &World, character: InstanceId) -> Option<axcenity_render::glam::Vec3> {
    let root = world.find_first_child(character, "HumanoidRootPart")?;
    let turn = world.get(root)?.property("Orientation")?.as_vector3()?;
    let yaw = turn.y.to_radians();
    Some(axcenity_render::glam::Vec3::new(
        -yaw.sin(),
        0.0,
        -yaw.cos(),
    ))
}
