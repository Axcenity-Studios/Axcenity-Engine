//! Phase 46: Humanoids over their pieces, in the player's frame order with
//! physics and Animators.

use std::path::Path;

use axcenity_anim::ragdoll;
use axcenity_core::{ClassName, Value, Vector3};

use super::*;

const FRAME: f32 = 1.0 / 60.0;

/// An Instance made with these properties, in `parent`.
fn make(
    world: &mut World,
    class: ClassName,
    name: &str,
    parent: InstanceId,
    properties: Vec<(&str, Value)>,
) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    for (property, value) in properties {
        world.set_property(id, property, value).unwrap();
    }
    world.set_parent(id, Some(parent)).unwrap();
    id
}

fn v(x: f32, y: f32, z: f32) -> Value {
    Value::Vector3(Vector3::new(x, y, z))
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_vector3)
        .unwrap()
}

/// A 60-unit floor.
fn floor(world: &mut World) {
    let workspace = world.workspace();
    make(
        world,
        ClassName::Part,
        "Floor",
        workspace,
        vec![
            ("Size", v(60.0, 1.0, 60.0)),
            ("Position", v(0.0, -0.5, 0.0)),
            ("Anchored", Value::Bool(true)),
        ],
    );
}

/// A Model named `name` with a 2×5×1 Body standing at (x, z), and a
/// ThirdPersonController. Returns the Model and its controller.
fn character(world: &mut World, name: &str, x: f32, z: f32) -> (InstanceId, InstanceId) {
    let workspace = world.workspace();
    let model = make(world, ClassName::Model, name, workspace, Vec::new());
    make(
        world,
        ClassName::Part,
        "Body",
        model,
        vec![("Size", v(2.0, 5.0, 1.0)), ("Position", v(x, 2.5, z))],
    );
    let controller = make(
        world,
        ClassName::ThirdPersonController,
        "ThirdPersonController",
        model,
        Vec::new(),
    );
    (model, controller)
}

/// The player's frame, from the controllers to the Animators.
struct Game {
    world: World,
    scripts: ScriptRuntime,
    assets: Assets,
    characters: Controllers,
    physics: Physics,
    animators: Animators,
    printed: Vec<String>,
}

impl Game {
    fn new(world: World, assets: Assets) -> Self {
        let mut scripts = axcenity_sim::script_runtime();
        scripts.set_assets(assets.clone());
        Self {
            world,
            scripts,
            physics: Physics::with_assets(assets.clone()),
            animators: Animators::new(),
            assets,
            characters: Controllers::default(),
            printed: Vec::new(),
        }
    }

    fn run(&mut self, source: &str) {
        let script = self.world.create(ClassName::Script).unwrap();
        let service = self.world.server_script_service();
        self.world.set_parent(script, Some(service)).unwrap();
        self.scripts
            .start_script(&mut self.world, script, "scripts/Test.server.lua", source);
        self.take_printed();
    }

    fn frame(&mut self) {
        let seconds = f64::from(FRAME);
        self.characters
            .step(&mut self.world, &self.assets, MoveInput::default(), FRAME);
        let landings = self.characters.take_landings();
        axcenity_gameplay::fire_landed(&mut self.scripts, &mut self.world, &landings);
        axcenity_gameplay::step_humanoids(
            &mut self.scripts,
            &mut self.world,
            &self.characters,
            seconds,
        );
        self.scripts.step(&mut self.world, seconds);
        self.characters.keep_kinematic(&mut self.world);
        self.physics.step(&mut self.world, seconds);
        axcenity_gameplay::step_health(&mut self.scripts, &mut self.world, seconds);
        self.animators
            .update(&mut self.world, &self.assets, seconds);
        self.take_printed();
    }

    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.frame();
        }
    }

    fn take_printed(&mut self) {
        for line in self.scripts.take_output() {
            assert!(
                !matches!(line.kind, OutputKind::Error),
                "script error: {}",
                line.text
            );
            self.printed.push(line.text.replace('\t', " "));
        }
    }

    fn count(&self, line: &str) -> usize {
        self.printed
            .iter()
            .filter(|printed| *printed == line)
            .count()
    }
}

#[test]
fn walk_speed_is_one_value_on_the_humanoid_and_the_controller() {
    let mut world = World::new();
    floor(&mut world);
    let (model, controller) = character(&mut world, "Hero", 0.0, 0.0);
    let humanoid = make(&mut world, ClassName::Humanoid, "Avatar", model, Vec::new());
    let mut game = Game::new(world, Assets::default());
    game.run(
        r#"
        local hero = workspace.Hero
        local humanoid = hero.Avatar
        humanoid.WalkSpeed = 20
        print("controller", hero.ThirdPersonController.WalkSpeed)
        hero.ThirdPersonController.WalkSpeed = 12
        print("humanoid", humanoid.WalkSpeed)
        hero.Health.HealthChanged:Connect(function(new, old) print("changed", new, old) end)
        humanoid.Health = 40
        print("health", hero.Health.Health, humanoid.MaxHealth)
        "#,
    );
    // HealthChanged fires once the script has run, as a Health's own does.
    assert_eq!(
        game.printed,
        [
            "controller 20",
            "humanoid 12",
            "health 40 100",
            "changed 40 100"
        ]
    );
    let world = &game.world;
    assert_eq!(
        world.get(controller).unwrap().property("WalkSpeed"),
        Some(&Value::Number(12.0))
    );
    // The Humanoid itself keeps no copy.
    let own = world.get(humanoid).unwrap();
    assert!(own.property("WalkSpeed").is_none() && own.property("Health").is_none());
    // It made the pieces the Model lacked, once.
    let classes: Vec<ClassName> = world
        .get(model)
        .unwrap()
        .children()
        .iter()
        .map(|&child| world.get(child).unwrap().class())
        .collect();
    for class in [
        ClassName::ThirdPersonController,
        ClassName::Health,
        ClassName::Inventory,
        ClassName::Animator,
    ] {
        assert_eq!(
            classes.iter().filter(|&&c| c == class).count(),
            1,
            "{class}"
        );
    }
}

#[test]
fn an_avatars_health_and_walk_speed_signals_fire_and_a_bar_can_bind_to_it() {
    let mut world = World::new();
    floor(&mut world);
    let (model, _) = character(&mut world, "Hero", 0.0, 0.0);
    make(&mut world, ClassName::Humanoid, "Avatar", model, Vec::new());
    let workspace = world.workspace();
    let screen = make(
        &mut world,
        ClassName::ScreenGui,
        "Hud",
        workspace,
        Vec::new(),
    );
    make(
        &mut world,
        ClassName::ProgressBar,
        "Bar",
        screen,
        Vec::new(),
    );
    let mut game = Game::new(world, Assets::default());
    // The UI Designer's "Show health" code once bound to the Avatar, which
    // failed: "Health is not a property of Avatar".
    game.run(
        r#"
        local hero = workspace.Hero
        local avatar = hero.Avatar
        avatar:GetPropertyChangedSignal("Health"):Connect(function()
            print("health", avatar.Health)
        end)
        avatar:GetPropertyChangedSignal("WalkSpeed"):Connect(function()
            print("speed", avatar.WalkSpeed)
        end)
        workspace.Hud.Bar:Bind(avatar, "Health", "MaxHealth")
        hero.Health.Health = 40
        avatar.WalkSpeed = 9
        "#,
    );
    game.frames(2);
    assert_eq!(game.count("health 40"), 1, "{:?}", game.printed);
    assert_eq!(game.count("speed 9"), 1, "{:?}", game.printed);
    // It follows the Health as it regenerates.
    game.run(
        r#"local bar = workspace.Hud.Bar
        print("bar", bar.Value > 40 and bar.Value == workspace.Hero.Health.Health, bar.MaxValue)"#,
    );
    assert_eq!(game.count("bar true 100"), 1, "{:?}", game.printed);
}

#[test]
fn an_npc_with_a_humanoid_walks_round_a_wall_to_a_move_to_point() {
    let mut world = World::new();
    floor(&mut world);
    let workspace = world.workspace();
    // The player's character, first, receives the (empty) input.
    character(&mut world, "Player", -20.0, 20.0);
    let (npc, _) = character(&mut world, "NPC", 0.0, 10.0);
    make(&mut world, ClassName::Humanoid, "Avatar", npc, Vec::new());
    // A wall across the straight line: only a path gets round it.
    make(
        &mut world,
        ClassName::Part,
        "Wall",
        workspace,
        vec![
            ("Size", v(12.0, 8.0, 1.0)),
            ("Position", v(0.0, 4.0, 0.0)),
            ("Anchored", Value::Bool(true)),
        ],
    );
    let mut game = Game::new(world, Assets::default());
    game.run(
        r#"
        local humanoid = workspace.NPC.Avatar
        humanoid.MoveToFinished:Connect(function(reached) print("finished", reached) end)
        humanoid:MoveTo(Vector3.new(0, 0, -10))
        "#,
    );
    let body = game.world.find_first_child(npc, "Body").unwrap();
    let mut frames = 0;
    while game.printed.is_empty() && frames < 600 {
        game.frame();
        frames += 1;
    }
    assert_eq!(game.printed, ["finished true"], "after {frames} frames");
    let at = vector(&game.world, body, "Position");
    assert!(
        (at.x).hypot(at.z + 10.0) <= 0.6,
        "it stands at the point: {at:?}"
    );
    // It went round: 20 units straight would take 1.25 s at 16 a second.
    assert!(frames > 80, "{frames} frames");
    // Arrived, it stays.
    game.frames(30);
    assert_eq!(game.printed, ["finished true"]);
    let still = vector(&game.world, body, "Position");
    assert!((still.x - at.x).abs() < 1e-3 && (still.z - at.z).abs() < 1e-3);
}

#[test]
fn a_jump_goes_through_jumping_freefall_and_landed_to_running() {
    let mut world = World::new();
    floor(&mut world);
    character(&mut world, "Player", -20.0, 20.0);
    let (npc, _) = character(&mut world, "NPC", 0.0, 0.0);
    make(&mut world, ClassName::Humanoid, "Avatar", npc, Vec::new());
    let mut game = Game::new(world, Assets::default());
    game.run(
        r#"
        local humanoid = workspace.NPC.Avatar
        humanoid.StateChanged:Connect(function(old, new) print(old.Name, new.Name) end)
        "#,
    );
    // It settles first; that isn't a landing.
    game.frames(10);
    assert!(game.printed.is_empty(), "{:?}", game.printed);
    game.run("workspace.NPC.Avatar:Jump()");
    game.frames(120);
    assert_eq!(
        game.printed,
        [
            "Running Jumping",
            "Jumping Freefall",
            "Freefall Landed",
            "Landed Running"
        ]
    );
}

#[test]
fn a_character_asked_to_move_in_deep_water_swims() {
    let mut world = World::new();
    floor(&mut world);
    character(&mut world, "Player", -20.0, 20.0);
    let (npc, _) = character(&mut world, "NPC", 0.0, 0.0);
    make(&mut world, ClassName::Humanoid, "Avatar", npc, Vec::new());
    // Water 8 deep round the NPC (its chest is 3.5 up).
    let workspace = world.workspace();
    make(
        &mut world,
        ClassName::WaterVolume,
        "Pool",
        workspace,
        vec![("Size", v(20.0, 8.0, 20.0)), ("Position", v(0.0, 4.0, 0.0))],
    );
    let mut game = Game::new(world, Assets::default());
    game.run(
        r#"
        local humanoid = workspace.NPC.Avatar
        humanoid.StateChanged:Connect(function(old, new) print(old.Name, new.Name) end)
        "#,
    );
    // Not asked to move, it isn't stepped (Phase 46).
    game.frames(10);
    assert!(game.printed.is_empty(), "{:?}", game.printed);
    // Jump is a swim up in water: it swims, never jumping or falling.
    game.run("workspace.NPC.Avatar:Jump()");
    game.frames(180);
    assert_eq!(game.printed, ["Running Swimming"]);
    game.run("print(workspace.NPC.Avatar:GetState().Name)");
    assert_eq!(game.printed.last().map(String::as_str), Some("Swimming"));
}

/// A floor and the default humanoid on it, with a Ragdoll
/// built, a Health and a Humanoid with RagdollOnDeath.
fn dummy() -> (Game, InstanceId, InstanceId, InstanceId) {
    let assets =
        Assets::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character"));
    let mut world = World::new();
    floor(&mut world);
    let workspace = world.workspace();
    let model = make(&mut world, ClassName::Model, "Dummy", workspace, Vec::new());
    let mesh = make(
        &mut world,
        ClassName::MeshPart,
        "Body",
        model,
        vec![
            (
                "MeshId",
                Value::String("assets/models/Humanoid/Humanoid.glb".into()),
            ),
            ("Size", v(2.8823, 3.784847, 0.6858)),
            ("Position", v(0.0, 1.8924235, 0.0)),
            ("Anchored", Value::Bool(true)),
        ],
    );
    let ragdoll = make(&mut world, ClassName::Ragdoll, "Ragdoll", mesh, Vec::new());
    ragdoll::build(&mut world, &assets, ragdoll).unwrap();
    let humanoid = make(
        &mut world,
        ClassName::Humanoid,
        "Avatar",
        model,
        vec![("RagdollOnDeath", Value::Bool(true))],
    );
    (Game::new(world, assets), model, ragdoll, humanoid)
}

#[test]
fn killing_a_character_with_ragdoll_on_death_ragdolls_it_and_fires_died_once() {
    let (mut game, _model, ragdoll, _humanoid) = dummy();
    game.frames(5);
    let head = ragdoll::body_of(&game.world, ragdoll, "Head").unwrap();
    let standing = vector(&game.world, head, "Position").y;
    game.run(
        r#"
        local humanoid = workspace.Dummy.Avatar
        humanoid.Died:Connect(function() print("died") end)
        humanoid.StateChanged:Connect(function(old, new) print("state", new.Name) end)
        -- Two killing blows in one frame, and more later.
        humanoid:TakeDamage(60)
        humanoid:TakeDamage(60)
        "#,
    );
    game.frames(2);
    game.run("workspace.Dummy.Avatar:TakeDamage(10) workspace.Dummy.Health.Health = 0");
    game.frames(120);
    assert_eq!(game.count("died"), 1, "{:?}", game.printed);
    assert_eq!(game.count("state Dead"), 1, "{:?}", game.printed);
    assert_eq!(
        game.world.get(ragdoll).unwrap().property("Enabled"),
        Some(&Value::Bool(true))
    );
    let lying = vector(&game.world, head, "Position").y;
    assert!(
        lying < standing - 1.0,
        "the head fell from {standing} to {lying}"
    );
    game.run("print(workspace.Dummy.Avatar:GetState() == Enum.HumanoidStateType.Dead)");
    assert_eq!(game.printed.last().map(String::as_str), Some("true"));
}

#[test]
fn a_model_with_only_the_pieces_works_the_same_as_one_with_a_humanoid() {
    let mut world = World::new();
    floor(&mut world);
    character(&mut world, "Player", -20.0, 20.0);
    let mut bodies = Vec::new();
    let mut healths = Vec::new();
    for (name, x) in [("WithHumanoid", 0.0), ("PiecesOnly", 10.0)] {
        let (model, _) = character(&mut world, name, x, 0.0);
        healths.push(make(
            &mut world,
            ClassName::Health,
            "Health",
            model,
            Vec::new(),
        ));
        bodies.push(world.find_first_child(model, "Body").unwrap());
    }
    let with = world
        .find_first_child(world.workspace(), "WithHumanoid")
        .unwrap();
    make(&mut world, ClassName::Humanoid, "Avatar", with, Vec::new());
    let mut game = Game::new(world, Assets::default());
    game.run(
        r#"
        local humanoid = workspace.WithHumanoid.Avatar
        local pieces = workspace.PiecesOnly
        for _, model in { workspace.WithHumanoid, pieces } do
            model.Health.HealthChanged:Connect(function(new, old)
                print(model.Name, "changed", new, old)
            end)
        end
        humanoid.WalkSpeed = 10
        pieces.ThirdPersonController.WalkSpeed = 10
        humanoid:Move(Vector3.new(1, 0, -1))
        pieces.ThirdPersonController.MoveDirection = Vector3.new(1, 0, -1)
        humanoid:TakeDamage(30)
        pieces.Health:TakeDamage(30)
        "#,
    );
    game.frames(60);
    assert_eq!(
        game.printed,
        ["WithHumanoid changed 70 100", "PiecesOnly changed 70 100"]
    );
    let a = vector(&game.world, bodies[0], "Position");
    let b = vector(&game.world, bodies[1], "Position");
    assert!(
        (b.x - a.x - 10.0).abs() < 1e-3 && (b.z - a.z).abs() < 1e-3 && (b.y - a.y).abs() < 1e-3,
        "{a:?} and {b:?}"
    );
    // They walked (diagonally, at 10 a second) and turned the same way.
    assert!(a.z < -6.0 && a.x > 6.0, "{a:?}");
    let (ta, tb) = (
        vector(&game.world, bodies[0], "Orientation"),
        vector(&game.world, bodies[1], "Orientation"),
    );
    assert!(
        (ta.y - tb.y).abs() < 1e-3 && (ta.y + 45.0).abs() < 1e-2,
        "{ta:?}"
    );
    for health in healths {
        assert_eq!(
            game.world.get(health).unwrap().property("Health"),
            Some(&Value::Number(70.0))
        );
    }
}

#[test]
fn a_humanoid_plays_its_animators_idle_walk_run_jump_and_fall_states() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-humanoid-states-{}",
        axcenity_platform::process_id()
    ));
    std::fs::create_dir_all(&folder).unwrap();
    // The states Insert ▸ Character's state machine has, with empty clips.
    let states: Vec<String> = ["Idle", "Walk", "Run", "Jump", "Fall", "Sit"]
        .iter()
        .map(|name| {
            format!(
                r#"{{ "name": "{name}", "motion": {{ "clip": "" }}, "speed": 1.0, "position": [0.0, 0.0] }}"#
            )
        })
        .collect();
    std::fs::write(
        folder.join("hero.statemachine.json"),
        format!(
            r#"{{ "format_version": 2, "default_state": "Idle", "states": [{}] }}"#,
            states.join(", ")
        ),
    )
    .unwrap();
    let mut world = World::new();
    floor(&mut world);
    character(&mut world, "Player", -20.0, 20.0);
    let (npc, _) = character(&mut world, "NPC", 0.0, 0.0);
    make(&mut world, ClassName::Humanoid, "Avatar", npc, Vec::new());
    let body = world.find_first_child(npc, "Body").unwrap();
    let animator = make(
        &mut world,
        ClassName::Animator,
        "Animator",
        body,
        vec![(
            "StateMachine",
            Value::String("hero.statemachine.json".to_owned()),
        )],
    );
    let mut game = Game::new(world, Assets::new(&folder));
    // Each state the Animator plays, in order, without repeats.
    let mut played: Vec<String> = Vec::new();
    let mut watch = |game: &mut Game, frames: usize| {
        for _ in 0..frames {
            game.frame();
            let now = game.world.animator(animator).unwrap().current_state.clone();
            if played.last() != Some(&now) {
                played.push(now);
            }
        }
    };
    watch(&mut game, 20);
    // Walking 15 units at WalkSpeed, then standing.
    game.run("workspace.NPC.Avatar:MoveTo(Vector3.new(0, 0, -15))");
    watch(&mut game, 120);
    // Running back at RunSpeed.
    game.run(
        r#"
        workspace.NPC.ThirdPersonController.Movement = "Run"
        workspace.NPC.Avatar:MoveTo(Vector3.new(0, 0, 15))
        "#,
    );
    watch(&mut game, 120);
    game.run("workspace.NPC.Avatar:Jump()");
    watch(&mut game, 120);
    assert_eq!(
        played,
        [
            "Idle", "Walk", "Idle", "Run", "Idle", "Jump", "Fall", "Idle"
        ]
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// An Animator with a Number parameter `Speed` is kept at how fast its
/// Humanoid walks, eased; a Walk that's a blend tree by Speed plays for
/// running too, so walk mixes into run instead of switching state.
#[test]
fn a_humanoid_keeps_its_animators_speed_and_a_blended_walk_plays_while_it_runs() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-humanoid-speed-{}",
        axcenity_platform::process_id()
    ));
    std::fs::create_dir_all(&folder).unwrap();
    let states: Vec<String> = ["Idle", "Run", "Jump", "Fall"]
        .iter()
        .map(|name| {
            format!(
                r#"{{ "name": "{name}", "motion": {{ "clip": "" }}, "speed": 1.0, "position": [0.0, 0.0] }}"#
            )
        })
        .chain([r#"{ "name": "Walk", "motion": { "blend_tree": { "parameter": "Speed", "children": [
            { "clip": "", "threshold": 16.0 }, { "clip": "", "threshold": 32.0, "speed": 1.3 } ] } },
            "speed": 1.0, "position": [0.0, 0.0] }"#
            .to_owned()])
        .collect();
    std::fs::write(
        folder.join("hero.statemachine.json"),
        format!(
            r#"{{ "format_version": 2, "default_state": "Idle",
                "parameters": [{{ "type": "Number", "name": "Speed", "default": 0.0 }}],
                "states": [{}] }}"#,
            states.join(", ")
        ),
    )
    .unwrap();
    let mut world = World::new();
    floor(&mut world);
    character(&mut world, "Player", -20.0, 20.0);
    let (npc, _) = character(&mut world, "NPC", 0.0, 0.0);
    make(&mut world, ClassName::Humanoid, "Avatar", npc, Vec::new());
    let body = world.find_first_child(npc, "Body").unwrap();
    let animator = make(
        &mut world,
        ClassName::Animator,
        "Animator",
        body,
        vec![(
            "StateMachine",
            Value::String("hero.statemachine.json".to_owned()),
        )],
    );
    let mut game = Game::new(world, Assets::new(&folder));
    let speed = |game: &Game| match game
        .world
        .animator(animator)
        .unwrap()
        .parameters
        .get("Speed")
    {
        Some(axcenity_core::Parameter::Number(value)) => *value,
        other => panic!("{other:?}"),
    };
    let state = |game: &Game| game.world.animator(animator).unwrap().current_state.clone();
    for _ in 0..20 {
        game.frame();
    }
    assert!(speed(&game).abs() < 1e-3, "standing: {}", speed(&game));
    // Running: Speed eases up to RunSpeed (32), and Walk plays throughout.
    game.run(
        r#"
        workspace.NPC.ThirdPersonController.Movement = "Run"
        workspace.NPC.Avatar:MoveTo(Vector3.new(0, 0, -28))
        "#,
    );
    let mut speeds = Vec::new();
    for _ in 0..40 {
        game.frame();
        speeds.push(speed(&game));
        if speeds.len() > 2 {
            assert_ne!(state(&game), "Run", "a blended Walk covers running");
        }
    }
    assert_eq!(state(&game), "Walk");
    assert!(
        (speed(&game) - 32.0).abs() < 0.5,
        "running: {}",
        speed(&game)
    );
    // Eased: it rose over a few frames, not in one (the first frame
    // settles the NPC before it walks).
    let moving = speeds.iter().find(|&&s| s > 0.0).copied().unwrap_or(0.0);
    assert!(moving > 0.0 && moving < 10.0, "{speeds:?}");
    // On legs made shorter (`BodyHeight` 0.8, `LegLength` 0.9), it's how
    // fast the clips' build would go to take the same strides
    // (2026-12-30): 32 / 0.72.
    for (name, value) in [("BodyHeight", 0.8), ("LegLength", 0.9)] {
        game.world
            .set_attribute(body, name, Some(Value::Number(value)))
            .unwrap();
    }
    for _ in 0..10 {
        game.frame();
    }
    assert!(
        (speed(&game) - 32.0 / 0.72).abs() < 0.7,
        "short legs: {}",
        speed(&game)
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// With a Land state that goes back to Idle by itself (the default
/// character's), a Humanoid that comes down standing still plays it, and
/// is in Idle again when it has played; one that comes down moving goes
/// straight on walking.
#[test]
fn a_humanoid_that_lands_standing_still_plays_its_animators_land_state() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-humanoid-lands-{}",
        axcenity_platform::process_id()
    ));
    std::fs::create_dir_all(&folder).unwrap();
    let states: Vec<String> = ["Idle", "Walk", "Run", "Jump", "Fall", "Land"]
        .iter()
        .map(|name| {
            let returns = if *name == "Land" {
                r#", "returns": { "to": "Idle", "when": "finished", "blend": 0.2 }"#
            } else {
                ""
            };
            format!(
                r#"{{ "name": "{name}", "motion": {{ "clip": "" }}, "speed": 1.0, "position": [0.0, 0.0]{returns} }}"#
            )
        })
        .collect();
    std::fs::write(
        folder.join("hero.statemachine.json"),
        format!(
            r#"{{ "format_version": 2, "default_state": "Idle", "states": [{}] }}"#,
            states.join(", ")
        ),
    )
    .unwrap();
    let mut world = World::new();
    floor(&mut world);
    character(&mut world, "Player", -20.0, 20.0);
    let (npc, _) = character(&mut world, "NPC", 0.0, 0.0);
    make(&mut world, ClassName::Humanoid, "Avatar", npc, Vec::new());
    let body = world.find_first_child(npc, "Body").unwrap();
    let animator = make(
        &mut world,
        ClassName::Animator,
        "Animator",
        body,
        vec![(
            "StateMachine",
            Value::String("hero.statemachine.json".to_owned()),
        )],
    );
    let mut game = Game::new(world, Assets::new(&folder));
    let mut played: Vec<String> = Vec::new();
    let mut watch = |game: &mut Game, frames: usize| {
        for _ in 0..frames {
            game.frame();
            let now = game.world.animator(animator).unwrap().current_state.clone();
            if played.last() != Some(&now) {
                played.push(now);
            }
        }
    };
    watch(&mut game, 20);
    game.run("workspace.NPC.Avatar:Jump()");
    watch(&mut game, 240);
    // Jumping while it walks: it comes down walking, with no Land.
    // (15 units take it 56 frames: it is still on its way as it lands.)
    game.run("workspace.NPC.Avatar:MoveTo(Vector3.new(0, 0, -15))");
    watch(&mut game, 10);
    game.run("workspace.NPC.Avatar:Jump()");
    watch(&mut game, 40);
    assert_eq!(
        played,
        [
            "Idle", "Jump", "Fall", "Land", "Idle", "Walk", "Jump", "Fall", "Walk"
        ]
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// MM2: a Humanoid gives its Animator where its controller means to go, and
/// the Animators predict a path from it; a script's `SetTrajectory` takes
/// over until `ClearTrajectory`.
#[test]
fn a_walking_humanoid_has_a_predicted_path_a_script_can_set() {
    let mut world = World::new();
    floor(&mut world);
    character(&mut world, "Player", -20.0, 20.0);
    let (npc, _) = character(&mut world, "NPC", 0.0, 0.0);
    make(&mut world, ClassName::Humanoid, "Avatar", npc, Vec::new());
    let body = world.find_first_child(npc, "Body").unwrap();
    let animator = make(
        &mut world,
        ClassName::Animator,
        "Animator",
        body,
        Vec::new(),
    );
    let mut game = Game::new(world, Assets::default());
    game.frames(20);
    let path = |game: &Game| {
        game.world
            .animator(animator)
            .unwrap()
            .trajectory
            .clone()
            .expect("a path")
            .points
    };
    let standing = path(&game);
    let far = |points: &[axcenity_core::TrajectoryPoint]| {
        let (now, last) = (points[0].position, points[points.len() - 1].position);
        (last.x - now.x, last.z - now.z)
    };
    assert!(
        far(&standing).0.abs() < 1e-3,
        "standing still: {standing:?}"
    );
    // Far enough that it's still at full speed (16 units to go or more).
    game.run("workspace.NPC.Avatar:MoveTo(Vector3.new(25, 0, 0))");
    game.frames(30);
    let (dx, dz) = far(&path(&game));
    // WalkSpeed 16 toward +X: most of 16 units in the next second.
    assert!(dx > 12.0 && dz.abs() < 1.0, "{dx} {dz}");

    game.run(
        r#"
        local animator = workspace.NPC.Body.Animator
        animator:SetTrajectory(Vector3.new(0, 0, -4))
        task.wait(2)
        local path = animator:GetTrajectory()
        print(#path, path[1].Time, math.floor(path[#path].Time + 0.5))
        print(math.floor(path[#path].Position.Z - path[1].Position.Z + 0.5), path[#path].Facing.Z < -0.99)
        animator:ClearTrajectory()
        "#,
    );
    game.frames(150);
    assert_eq!(game.count("4 0 1"), 1, "{:?}", game.printed);
    assert_eq!(game.count("-4 true"), 1, "{:?}", game.printed);
    // Cleared: the Humanoid's walk again.
    let intent = game.world.animator(animator).unwrap().intent.unwrap();
    assert!(!intent.from_script);
}

/// The default character as Insert ▸ Character makes it (no Ragdoll of its
/// own) on a floor, with `RagdollOnDeath` as given.
fn default_dummy(ragdoll_on_death: bool) -> (Game, InstanceId) {
    let assets =
        Assets::new(Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/character"));
    let mut world = World::new();
    floor(&mut world);
    let model = axcenity_project::default_character(&mut world, Vector3::new(0.0, 0.0, 0.0));
    let workspace = world.workspace();
    world.set_parent(model, Some(workspace)).unwrap();
    let avatar = world.find_first_child(model, "Avatar").unwrap();
    world
        .set_property(avatar, "RagdollOnDeath", Value::Bool(ragdoll_on_death))
        .unwrap();
    (Game::new(world, assets), model)
}

/// Found in the showcase's session C shoot: the default character with
/// `RagdollOnDeath` didn't ragdoll at Health 0, it vanished (its Body,
/// colliding with nothing, was let go and fell through the floor).
#[test]
fn the_default_character_ragdolls_on_death_and_never_falls_through_the_floor() {
    for ragdoll_on_death in [true, false] {
        let (mut game, model) = default_dummy(ragdoll_on_death);
        game.frames(10);
        let body = game.world.find_first_child(model, "Body").unwrap();
        let ragdoll = ragdoll::ragdoll_of(&game.world, body);
        assert_eq!(
            ragdoll.is_some(),
            ragdoll_on_death,
            "built for RagdollOnDeath only"
        );
        let head = ragdoll.map(|r| ragdoll::body_of(&game.world, r, "Head").unwrap());
        let standing = head.map(|head| vector(&game.world, head, "Position").y);
        game.run("workspace.Character.Avatar:TakeDamage(1000)");
        game.frames(180);
        let y = vector(&game.world, body, "Position").y;
        assert!(
            y > -1.0,
            "RagdollOnDeath {ragdoll_on_death}: the body fell to {y}"
        );
        if let (Some(ragdoll), Some(head), Some(standing)) = (ragdoll, head, standing) {
            assert_eq!(
                game.world.get(ragdoll).unwrap().property("Enabled"),
                Some(&Value::Bool(true))
            );
            let lying = vector(&game.world, head, "Position").y;
            assert!(
                lying < standing - 1.0,
                "the head fell from {standing} to {lying}"
            );
            assert!(lying > -0.5, "and lies on the floor: {lying}");
        }
    }
}

/// Found in the showcase's session C shoot: Insert > Character's six
/// welded parts with `RagdollOnDeath` stood stiff at Health 0 (its welds
/// let go, the stacked torso and head stayed on the legs). Now its welds
/// become ball sockets and it folds to the floor in one piece.
#[test]
fn a_character_of_welded_parts_ragdolls_on_death_in_one_piece() {
    let mut world = World::new();
    floor(&mut world);
    let model = axcenity_character::rig::character(&mut world, Vector3::new(0.0, 0.0, 0.0), "");
    let workspace = world.workspace();
    world.set_parent(model, Some(workspace)).unwrap();
    let avatar = world.find_first_child(model, "Avatar").unwrap();
    world
        .set_property(avatar, "RagdollOnDeath", Value::Bool(true))
        .unwrap();
    let mut game = Game::new(world, Assets::default());
    game.frames(10);
    let part = |game: &Game, name| game.world.find_first_child(model, name).unwrap();
    let (head, torso) = (part(&game, "Head"), part(&game, "Torso"));
    let standing = vector(&game.world, head, "Position").y;
    game.run("workspace.Character.Avatar:TakeDamage(1000)");
    // A push, as a hit would give it.
    game.run("workspace.Character.Torso.AssemblyLinearVelocity = Vector3.new(0, 1, -6)");
    game.frames(240);
    let lying = vector(&game.world, head, "Position").y;
    assert!(
        lying < standing - 2.0,
        "the head fell from {standing} to {lying}"
    );
    assert!(lying > -0.5, "and lies on the floor: {lying}");
    // Still in one piece: each limb is a ball socket on the torso.
    let at = |id| vector(&game.world, id, "Position");
    let middle = at(torso);
    for name in ["Head", "Left Arm", "Right Arm", "Left Leg", "Right Leg"] {
        let limb = at(part(&game, name));
        let apart = ((limb.x - middle.x).powi(2)
            + (limb.y - middle.y).powi(2)
            + (limb.z - middle.z).powi(2))
        .sqrt();
        assert!(apart < 3.0, "{name} is {apart} from the torso");
    }
}
