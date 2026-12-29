//! A film of two computer fighters (`Fighter.ControlledBy` "Computer")
//! fighting each other with no script of their own, on two very different
//! bodies: a tall heavy one and a small slim one. Made from the Hand
//! Combat sample with its own sparring partner's script left out; the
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
fighter("Heavy", "BlueCorner",
	'"height": 1.12, "fat": 0.85, "muscle": 0.6, "shoulder_width": 1.08, "waist_width": 1.1', start.Position.Z - 4, 0.7)
fighter("Slim", "RedCorner",
	'"height": 0.84, "fat": -0.8, "muscle": -0.5, "shoulder_width": 0.94, "hand_size": 0.94', start.Position.Z + 4, 0.7)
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
    let heavy = world
        .find_first_child(world.workspace(), "Heavy")
        .expect("Heavy");
    let slim = world
        .find_first_child(world.workspace(), "Slim")
        .expect("Slim");
    let steps = (LENGTH * 60.0) as usize;
    let mut camera: Option<Camera> = None;
    for step in 0..steps {
        let seconds = step as f32 / 60.0;
        frame(&mut app);
        let (a, b) = {
            let world = &app.sim.world;
            let (a, b) = (character_at(world, heavy), character_at(world, slim));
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
                "{name} {seconds:.2}: heavy {} {} at {:.2?}; slim {} {} at {:.2?}; apart {:.2}",
                health(world, heavy),
                state(world, heavy),
                character_at(world, heavy),
                health(world, slim),
                state(world, slim),
                character_at(world, slim),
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
