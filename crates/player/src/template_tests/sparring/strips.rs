//! Frame-by-frame pictures of the Hand Combat sample's blows from the side,
//! to look at how each one lands: the sparring partner (driven by a script
//! here, not the sample's own) throws each move at the player.

use super::*;

/// One move to draw: the script that throws it (`f` is the sparring
/// partner's Fighter), how many frames to draw it over, whether the
/// player holds up their guard against it, and whether the camera is on
/// the player's face (to see it wince) instead of beside the two.
struct Move {
    name: &'static str,
    script: &'static str,
    frames: usize,
    guard: bool,
    face: bool,
}

const MOVES: &[Move] = &[
    Move {
        name: "jab",
        script: "f:Attack()",
        frames: 45,
        guard: false,
        face: false,
    },
    Move {
        name: "jab-cross-hook",
        script: "f:Attack() task.delay(0.3, function() f:Attack() end) \
                 task.delay(0.65, function() f:Attack() end)",
        frames: 105,
        guard: false,
        face: false,
    },
    Move {
        name: "charge",
        script: "f:HeavyAttack()",
        frames: 90,
        guard: false,
        face: false,
    },
    Move {
        name: "guard",
        script: "f:Attack() task.delay(0.3, function() f:Attack() end)",
        frames: 60,
        guard: true,
        face: false,
    },
    Move {
        name: "wince",
        script: "f:Attack() task.delay(0.3, function() f:Attack() end)",
        frames: 60,
        guard: false,
        face: true,
    },
    // A cross thrown stepping sideways: the hips turn into it and the rear
    // heel comes up as when it's thrown standing.
    Move {
        name: "cross-on-the-move",
        script: "local c = f.Parent:FindFirstChild(\"ThirdPersonController\") \
                 c.MoveDirection = Vector3.new(0.5, 0, 0) \
                 task.delay(0.25, function() f:Attack(\"Cross\") end) \
                 task.delay(1.0, function() c.MoveDirection = Vector3.new(0, 0, 0) end)",
        frames: 75,
        guard: false,
        face: false,
    },
    // Two adults, 1.90 m and 1.65 m: the shorter's punches can't reach up
    // to the taller's head, so they go to its body, which folds. Last,
    // since the two keep these heights.
    Move {
        name: "body",
        script: "local function sized(character, look, height) \
                     local d = world.Looks[look]:Clone() \
                     d.Data = string.gsub(d.Data, '\"hand_size\": 0%.94', \
                         '\"height\": ' .. height .. ', \"hand_size\": 0.94') \
                     character:FindFirstChildOfClass(\"Humanoid\"):ApplyDescription(d) \
                 end \
                 local me = game:GetService(\"Players\"):GetPlayers()[1].Character \
                 sized(me, \"BlueCorner\", 1.086) \
                 sized(f.Parent, \"RedCorner\", 0.943) \
                 task.delay(0.5, function() f:Attack() end) \
                 task.delay(0.8, function() f:Attack() end)",
        frames: 120,
        guard: false,
        face: false,
    },
];

/// The sparring partner, as the sample makes it, standing still facing the
/// player until a script makes it fight.
pub(super) const PARTNER: &str = r#"
local PlayerSetup = game:GetService("PlayerSetup")
local model = PlayerSetup:WaitForChild("StarterCharacter"):Clone()
model.Name = "Opponent"
local humanoid = Instance.new("Humanoid")
humanoid.RagdollOnDeath = true
humanoid.Parent = model
local fighter = Instance.new("Fighter")
fighter.PlayerControlled = false
fighter.Parent = model
local root = model:FindFirstChild("HumanoidRootPart")
local lift = model:GetPivot().Position.Y - (root.Position.Y - root.Size.Y / 2)
model:PivotTo(Transform.new(Vector3.new(0, lift, 3)))
model.Parent = world
-- In red, as the sample's own sparring partner is.
humanoid:ApplyDescription(world.Looks.RedCorner)
-- A few steps toward the player turn it to face them.
local controller = model:FindFirstChild("ThirdPersonController")
controller.MoveDirection = Vector3.new(0, 0, 1)
task.delay(0.3, function()
    controller.MoveDirection = Vector3.new(0, 0, 0)
end)
"#;

pub(super) fn run(app: &mut App, name: &str, source: &str) {
    let world = &mut app.sim.world;
    let script = world.create(ClassName::Script).unwrap();
    let workspace = world.workspace();
    world.set_parent(script, Some(workspace)).unwrap();
    app.sim
        .scripts
        .start_script(world, script, &format!("scripts/{name}.server.lua"), source);
}

pub(super) fn state(world: &World, character: InstanceId) -> String {
    world
        .find_first_child(character, "Fighter")
        .and_then(|fighter| {
            world
                .get(fighter)?
                .property("State")?
                .as_str()
                .map(str::to_owned)
        })
        .unwrap_or_default()
}

/// Draws each of [`MOVES`] every third frame from the side, as
/// `<move>-NN.png` in `AXCENITY_STRIPS` (default
/// `target/combat-strips`): `cargo test -p axcenity-player --lib
/// write_combat_strips -- --ignored`. With `AXCENITY_STRIPS_DRY` set it
/// draws nothing and prints what each picture would show (no GPU needed).
/// `AXCENITY_STRIPS_ONLY` (names, by commas) draws only those moves.
#[test]
#[ignore = "draws the sample's blows frame by frame; run by hand to look at them"]
fn write_combat_strips() {
    use axcenity_render::glam::Vec3;
    use axcenity_render::{Camera, GraphicsSettings, Quality, TextureRenderer};
    let dry = std::env::var_os("AXCENITY_STRIPS_DRY").is_some();
    let out = std::env::var_os("AXCENITY_STRIPS").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/combat-strips"),
        PathBuf::from,
    );
    fs::create_dir_all(&out).unwrap();
    // The sample without its own sparring partner, whose fighting is random.
    let folder = built_game(COMBAT, "combat-strips");
    fs::remove_file(folder.join("scripts/Opponent.server.lua")).unwrap();
    let saves = temp("combat-strips", "saves");
    let (mut app, _) = App::open_game(&folder, &saves, 1.0, Start::Alone);
    let gpu = (!dry).then(|| super::super::super::tests::test_gpu().expect("a GPU to draw with"));
    let mut renderer = gpu.as_ref().map(|(device, queue)| {
        let mut renderer = TextureRenderer::new(device, queue, VIEW.0, VIEW.1);
        renderer.set_graphics(&GraphicsSettings::preset(Quality::Medium));
        renderer
    });
    let mut terrain = axcenity_scene::TerrainCache::new();
    let frame = |app: &mut App, events: &[InputEvent]| {
        let problems = app.game_frame(events, MoveInput::default());
        assert!(problems.is_empty(), "{problems:#?}");
    };
    for _ in 0..30 {
        frame(&mut app, &[]);
    }
    run(&mut app, "Partner", PARTNER);
    for _ in 0..60 {
        frame(&mut app, &[]);
    }
    let me = character_of(&app.sim.world, player(&app.sim.world, "Player")).unwrap();
    let them = opponent(&app.sim.world).expect("the sparring partner");
    // `AXCENITY_STRIPS_ONLY=wince` draws only the moves of those names.
    let only = std::env::var("AXCENITY_STRIPS_ONLY").ok();
    for one in MOVES {
        if only
            .as_deref()
            .is_some_and(|only| !only.split(',').any(|name| name == one.name))
        {
            continue;
        }
        // Both back to full health, facing each other a step apart.
        for character in [me, them] {
            let world = &mut app.sim.world;
            let health = world.find_first_child(character, "Health").unwrap();
            world
                .set_property(health, "Health", Value::Number(100.0))
                .unwrap();
        }
        // The same spots each time: the player where it spawned and the
        // partner 4 units ahead (they turn to square up to each other).
        for (character, z) in [(me, 9.0), (them, 5.0)] {
            let world = &mut app.sim.world;
            let at = character_at(world, character);
            move_character(world, character, Vector3::new(-at.x, 3.5 - at.y, z - at.z));
        }
        for _ in 0..60 {
            frame(&mut app, &[]);
        }
        if one.guard {
            frame(&mut app, &[key(KeyCode::F, true)]);
            for _ in 0..30 {
                frame(&mut app, &[]);
            }
        }
        run(
            &mut app,
            one.name,
            &format!(
                "local f = world.Opponent:FindFirstChildOfClass(\"Fighter\")\n{}",
                one.script
            ),
        );
        for index in 0..one.frames {
            frame(&mut app, &[]);
            if index % 3 != 0 {
                continue;
            }
            let world = &app.sim.world;
            let (a, b) = (character_at(world, me), character_at(world, them));
            let (a, b) = (Vec3::new(a.x, a.y, a.z), Vec3::new(b.x, b.y, b.z));
            let name = format!("{}-{:02}", one.name, index / 3);
            if dry {
                let turn = |c: InstanceId| {
                    let root = world.find_first_child(c, "HumanoidRootPart").unwrap();
                    world
                        .get(root)
                        .unwrap()
                        .property("Orientation")
                        .and_then(Value::as_vector3)
                        .unwrap()
                        .y
                };
                eprintln!(
                    "{name}: player {} {} at {a:.2} turned {:.0}; partner {} at {b:.2} turned {:.0}",
                    state(world, me),
                    health(world, me),
                    turn(me),
                    state(world, them),
                    turn(them),
                );
                continue;
            }
            // From the side, square to the line between them.
            let middle = (a + b) / 2.0;
            let line = Vec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or_zero();
            let side = Vec3::new(line.z, 0.0, -line.x);
            let camera = if one.face {
                // In front of the player's face, three quarters on, from
                // between the two and out to the side (the partner is
                // behind the camera), following the player as it's
                // knocked back.
                let head = a + Vec3::Y * 1.9;
                Camera {
                    position: head + line * 2.0 + side * 2.4 + Vec3::Y * 0.1,
                    look_at: head,
                    fov_y_degrees: 22.0,
                }
            } else {
                Camera {
                    position: middle + side * 12.0 + Vec3::Y * 0.5,
                    look_at: middle - Vec3::Y * 0.3,
                    fov_y_degrees: 30.0,
                }
            };
            let list = axcenity_scene::build_draw_list_posed(
                world,
                &app.sim.assets,
                camera,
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
        if one.guard {
            frame(&mut app, &[key(KeyCode::F, false)]);
        }
        for _ in 0..150 {
            frame(&mut app, &[]);
        }
    }
    let _ = fs::remove_dir_all(&folder);
    let _ = fs::remove_dir_all(&saves);
}
