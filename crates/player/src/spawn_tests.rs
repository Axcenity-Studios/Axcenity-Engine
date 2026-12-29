//! Phase 47: players, spawns, teams and the leaderboard, in the player's
//! frame order with physics.

use std::path::Path;

use axcenity_core::input::{InputEvent, InputKind};
use axcenity_core::{ClassName, Color3, InstanceId, KeyCode, STARTER_CHARACTER, Value, Vector3};
use axcenity_render::UiDrawItem;
use axcenity_script::CameraState;

use super::tests::TempCopy;
use super::*;

const FRAME: f32 = 1.0 / 60.0;
const RED: Color3 = Color3::new(0.85, 0.2, 0.2);
const BLUE: Color3 = Color3::new(0.2, 0.4, 0.9);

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

/// A 120-unit floor.
fn floor(world: &mut World) {
    let workspace = world.workspace();
    make(
        world,
        ClassName::Part,
        "Floor",
        workspace,
        vec![
            ("Size", v(120.0, 1.0, 120.0)),
            ("Position", v(0.0, -0.5, 0.0)),
            ("Anchored", Value::Bool(true)),
        ],
    );
}

/// A SpawnLocation standing on the floor at (x, z).
fn spawn(world: &mut World, name: &str, x: f32, z: f32, team: Option<Color3>) -> InstanceId {
    let workspace = world.workspace();
    let mut properties = vec![("Position", v(x, 0.5, z))];
    if let Some(color) = team {
        properties.push(("Neutral", Value::Bool(false)));
        properties.push(("TeamColor", Value::Color3(color)));
    }
    make(world, ClassName::SpawnLocation, name, workspace, properties)
}

/// The player's frame, from the controllers to the Animators.
struct Game {
    world: World,
    scripts: ScriptRuntime,
    assets: Assets,
    characters: Controllers,
    physics: Physics,
    animators: Animators,
    stylesheets: Vec<axcenity_ui::Stylesheet>,
    printed: Vec<String>,
}

impl Game {
    fn new(world: World) -> Self {
        let assets = Assets::default();
        let mut scripts = axcenity_sim::script_runtime();
        scripts.set_assets(assets.clone());
        Self {
            world,
            scripts,
            physics: Physics::with_assets(assets.clone()),
            animators: Animators::new(),
            assets,
            characters: Controllers::default(),
            stylesheets: Vec::new(),
            printed: Vec::new(),
        }
    }

    /// spawn from a copy, its scripts started as the player does.
    fn example(test: &str) -> Self {
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/spawn");
        let folder = TempCopy::of(
            &example,
            &format!(
                "axcenity-player-spawn-{test}-{}",
                axcenity_platform::process_id()
            ),
        );
        let project = axcenity_project::load(&folder).unwrap();
        let mut world = project.world;
        axcenity_project::load_starter_character(&folder, &mut world).unwrap();
        let mut game = Self::new(world);
        for script in &project.scripts {
            game.scripts.start_script(
                &mut game.world,
                script.instance,
                &script.path,
                &script.source,
            );
        }
        game.take_printed();
        game
    }

    fn frame(&mut self, events: &[InputEvent]) {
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
        self.scripts.step_players(&mut self.world, seconds);
        self.scripts.input_events(&mut self.world, events);
        self.scripts.step(&mut self.world, seconds);
        self.characters.keep_kinematic(&mut self.world);
        self.physics.step(&mut self.world, seconds);
        axcenity_gameplay::step_health(&mut self.scripts, &mut self.world, seconds);
        self.scripts.heartbeat(&mut self.world, seconds);
        self.animators
            .update(&mut self.world, &self.assets, seconds);
        self.take_printed();
    }

    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.frame(&[]);
        }
    }

    /// Runs Lua on the server, as the editor's Console does.
    fn command(&mut self, source: &str) {
        self.scripts.run_command(&mut self.world, source).unwrap();
        self.take_printed();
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

    fn player(&self) -> InstanceId {
        self.scripts.local_player().expect("the player joined")
    }

    fn character(&self) -> Option<InstanceId> {
        match self.world.get(self.player())?.property("Character")? {
            Value::Instance(character) => *character,
            _ => None,
        }
    }

    /// The middle of the bottom of the character's parts' boxes.
    fn feet(&self) -> Vector3 {
        let character = self.character().expect("the player has a character");
        let parts = axcenity_character::body_parts(&self.world, character);
        assert!(!parts.is_empty());
        let mut low = Vector3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
        let mut high = Vector3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for part in parts {
            let (at, size) = (
                vector(&self.world, part, "Position"),
                vector(&self.world, part, "Size"),
            );
            low = Vector3::new(
                low.x.min(at.x - size.x / 2.0),
                low.y.min(at.y - size.y / 2.0),
                low.z.min(at.z - size.z / 2.0),
            );
            high = Vector3::new(
                high.x.max(at.x + size.x / 2.0),
                high.y.max(at.y + size.y / 2.0),
                high.z.max(at.z + size.z / 2.0),
            );
        }
        Vector3::new((low.x + high.x) / 2.0, low.y, (low.z + high.z) / 2.0)
    }

    /// The SpawnLocation the character stands on, if any.
    fn standing_on(&self) -> Option<InstanceId> {
        let feet = self.feet();
        self.world
            .descendants(self.world.workspace())
            .into_iter()
            .filter(|&id| {
                self.world
                    .get(id)
                    .is_some_and(|i| i.class() == ClassName::SpawnLocation)
            })
            .find(|&spawn| {
                let at = vector(&self.world, spawn, "Position");
                let size = vector(&self.world, spawn, "Size");
                (feet.x - at.x).abs() <= size.x / 2.0
                    && (feet.z - at.z).abs() <= size.z / 2.0
                    && (feet.y - (at.y + size.y / 2.0)).abs() < 0.2
            })
    }

    fn leaderboard(&self) -> Vec<String> {
        if !self.scripts.leaderboard_shown() {
            return Vec::new();
        }
        axcenity_ui::leaderboard_items(&self.world, &self.stylesheets, 800, 450)
            .into_iter()
            .filter_map(|item| match item {
                UiDrawItem::Text(text) => Some(text.text),
                _ => None,
            })
            .collect()
    }
}

fn child_of_class(world: &World, parent: InstanceId, class: ClassName) -> Option<InstanceId> {
    world
        .get(parent)?
        .children()
        .iter()
        .copied()
        .find(|&child| world.get(child).is_some_and(|c| c.class() == class))
}

#[test]
fn with_no_script_play_spawns_the_starter_character_on_a_spawn_location_and_respawns_there() {
    let mut world = World::new();
    floor(&mut world);
    let pad = spawn(&mut world, "Pad", 30.0, 10.0, None);
    world
        .set_property(pad, "Duration", Value::Number(0.5))
        .unwrap();
    let players = world.players();
    world
        .set_property(players, "RespawnTime", Value::Number(1.0))
        .unwrap();
    let mut game = Game::new(world);
    game.frame(&[]);

    // The character Insert > Character makes, named after the player, on
    // the pad, with a spawn shield.
    let first = game.character().expect("Play spawned a character");
    let world = &game.world;
    assert_eq!(world.get(first).unwrap().parent(), Some(world.workspace()));
    assert_eq!(world.get(first).unwrap().name(), "Player");
    for name in ["Torso", "Head", "Avatar", "ThirdPersonController", "Health"] {
        assert!(world.find_first_child(first, name).is_some(), "{name}");
    }
    assert_eq!(game.standing_on(), Some(pad));
    assert_eq!(axcenity_character::player_character(world), Some(first));
    assert!(child_of_class(world, first, ClassName::ForceField).is_some());

    // The ForceField blocks damage until its Duration is up.
    game.command("workspace.Player.Avatar:TakeDamage(30)");
    game.frame(&[]);
    let health = game.world.find_first_child(first, "Health").unwrap();
    let health_now = |game: &Game| {
        game.world
            .get(health)
            .unwrap()
            .property("Health")
            .and_then(Value::as_number)
            .unwrap()
    };
    assert_eq!(health_now(&game), 100.0);
    game.frames(40);
    assert!(child_of_class(&game.world, first, ClassName::ForceField).is_none());
    game.command("workspace.Player.Avatar:TakeDamage(30)");
    assert_eq!(health_now(&game), 70.0);

    // It dies, and RespawnTime later a new one stands on the pad.
    game.command(
        r#"
        local player = game.Players.Player
        player.CharacterRemoving:Connect(function(c) print("removing", c.Name, c.Parent) end)
        player.CharacterAdded:Connect(function(c) print("added", c.Name, c.Parent.Name) end)
        player.Character.Avatar.Health = 0
        "#,
    );
    game.frames(30);
    assert_eq!(game.character(), Some(first), "not before RespawnTime");
    game.frames(40);
    let second = game.character().expect("it respawned");
    assert_ne!(second, first);
    assert!(!game.world.contains(first), "the old one is destroyed");
    assert_eq!(game.standing_on(), Some(pad));
    assert_eq!(game.printed, ["removing Player nil", "added Player World"]);
}

#[test]
fn a_starter_character_model_in_starter_player_is_what_spawns() {
    let mut world = World::new();
    floor(&mut world);
    let pad = spawn(&mut world, "Pad", -12.0, 4.0, None);
    // As hosts put `StarterPlayer.StarterCharacter`'s prefab.
    let starter = world.starter_player();
    let model = make(
        &mut world,
        ClassName::Model,
        STARTER_CHARACTER,
        starter,
        Vec::new(),
    );
    make(
        &mut world,
        ClassName::Part,
        "Robot",
        model,
        vec![
            ("Size", v(3.0, 6.0, 3.0)),
            ("Position", v(50.0, 20.0, 50.0)),
        ],
    );
    make(
        &mut world,
        ClassName::ThirdPersonController,
        "ThirdPersonController",
        model,
        Vec::new(),
    );
    let mut game = Game::new(world);
    game.frame(&[]);
    let character = game.character().unwrap();
    assert!(game.world.find_first_child(character, "Robot").is_some());
    assert_eq!(game.standing_on(), Some(pad));
    // The original stays in StarterPlayer for the next spawn.
    assert!(game.world.contains(model));
}

/// StarterPlayer's CharacterReactions (on in new projects) has each
/// player's character react to its surroundings; off, the character is as
/// its prefab made it.
#[test]
fn character_reactions_turn_on_the_feet_lean_look_hands_and_a_face_that_answers() {
    let spawned = |reactions: bool| {
        let mut world = World::new();
        floor(&mut world);
        spawn(&mut world, "Pad", -12.0, 4.0, None);
        let starter = world.starter_player();
        world
            .set_property(starter, "CharacterReactions", Value::Bool(reactions))
            .unwrap();
        let model = make(
            &mut world,
            ClassName::Model,
            STARTER_CHARACTER,
            starter,
            Vec::new(),
        );
        make(
            &mut world,
            ClassName::Part,
            "HumanoidRootPart",
            model,
            vec![("Size", v(2.0, 5.0, 1.0)), ("Position", v(0.0, 2.5, 0.0))],
        );
        let body = make(&mut world, ClassName::MeshPart, "Body", model, Vec::new());
        make(
            &mut world,
            ClassName::Animator,
            "Animator",
            body,
            Vec::new(),
        );
        make(
            &mut world,
            ClassName::ThirdPersonController,
            "ThirdPersonController",
            model,
            vec![("BodyLean", Value::Number(0.5))],
        );
        let mut game = Game::new(world);
        game.frame(&[]);
        let character = game.character().unwrap();
        let world = &game.world;
        let controller = world
            .find_first_child(character, "ThirdPersonController")
            .unwrap();
        let property = |id: InstanceId, name: &str| world.get(id).unwrap().property(name).cloned();
        let body = world.find_first_child(character, "Body").unwrap();
        let face = world.find_first_child(body, "Face");
        (
            ["FootPlacement", "LookAround", "HandPlacement", "BodyLean"]
                .map(|name| property(controller, name)),
            face.map(|face| (property(face, "Reactions"), property(face, "Liveliness"))),
        )
    };
    let (controller, face) = spawned(true);
    assert_eq!(
        controller,
        [
            Some(Value::Bool(true)),
            Some(Value::Bool(true)),
            Some(Value::Bool(true)),
            // A prefab's own lean is kept.
            Some(Value::Number(0.5)),
        ]
    );
    assert_eq!(
        face,
        Some((Some(Value::Number(1.0)), Some(Value::Number(0.7)))),
        "a face added to the Animator's MeshPart"
    );
    let (controller, face) = spawned(false);
    assert_eq!(
        controller,
        [
            Some(Value::Bool(false)),
            Some(Value::Bool(false)),
            Some(Value::Bool(false)),
            Some(Value::Number(0.5)),
        ]
    );
    assert_eq!(face, None);
}

/// PlayerSetup's CharacterFighting (off by default) gives each player's
/// character a Fighter that falls when knocked out; a Fighter the prefab
/// has is kept as it is, and off, nothing is added.
#[test]
fn character_fighting_gives_each_players_character_a_fighter() {
    let spawned = |fighting: Option<bool>, own: bool| {
        let mut world = World::new();
        floor(&mut world);
        spawn(&mut world, "Pad", -12.0, 4.0, None);
        let starter = world.starter_player();
        if let Some(fighting) = fighting {
            world
                .set_property(starter, "CharacterFighting", Value::Bool(fighting))
                .unwrap();
        }
        let model = make(
            &mut world,
            ClassName::Model,
            STARTER_CHARACTER,
            starter,
            Vec::new(),
        );
        make(
            &mut world,
            ClassName::Part,
            "HumanoidRootPart",
            model,
            vec![("Size", v(2.0, 5.0, 1.0)), ("Position", v(0.0, 2.5, 0.0))],
        );
        if own {
            make(&mut world, ClassName::Fighter, "Boxer", model, Vec::new());
        }
        make(
            &mut world,
            ClassName::ThirdPersonController,
            "ThirdPersonController",
            model,
            Vec::new(),
        );
        let mut game = Game::new(world);
        game.frame(&[]);
        let character = game.character().unwrap();
        let world = &game.world;
        let fighters: Vec<(String, Option<Value>)> = world
            .get(character)
            .unwrap()
            .children()
            .iter()
            .filter_map(|&child| world.get(child))
            .filter(|child| child.class() == ClassName::Fighter)
            .map(|f| {
                (
                    f.name().to_owned(),
                    f.property("FallWhenKnockedOut").cloned(),
                )
            })
            .collect();
        let feet = world
            .find_first_child(character, "ThirdPersonController")
            .and_then(|c| world.get(c)?.property("FootPlacement").cloned());
        (fighters, feet)
    };
    let (on, off) = (Some(Value::Bool(true)), Some(Value::Bool(false)));
    assert_eq!(
        spawned(Some(true), false),
        (vec![("Fighter".to_owned(), on.clone())], on.clone()),
        "a Fighter that falls, and the feet planted"
    );
    assert_eq!(
        spawned(Some(true), true),
        (vec![("Boxer".to_owned(), off.clone())], on.clone()),
        "the prefab's own Fighter is kept as it is"
    );
    assert_eq!(spawned(Some(false), false), (vec![], off.clone()));
    assert_eq!(spawned(None, false), (vec![], off), "off by default");
}

#[test]
fn a_script_inside_the_starter_character_runs_in_each_character_it_spawns_as() {
    let mut world = World::new();
    floor(&mut world);
    spawn(&mut world, "Pad", -12.0, 4.0, None);
    let starter = world.starter_player();
    let model = make(
        &mut world,
        ClassName::Model,
        STARTER_CHARACTER,
        starter,
        Vec::new(),
    );
    make(
        &mut world,
        ClassName::Part,
        "Robot",
        model,
        vec![("Size", v(3.0, 6.0, 3.0))],
    );
    make(
        &mut world,
        ClassName::Script,
        "Hello",
        model,
        vec![(
            "SourceFile",
            Value::String("objects/Robot/Hello.server.lua".to_owned()),
        )],
    );
    let mut game = Game::new(world);
    // Hosts pass the code of the StarterCharacter's scripts (G2).
    game.scripts.know_code(
        "objects/Robot/Hello.server.lua",
        "print('hello from', script.Parent.Name)",
    );
    game.frames(2);
    let player_name = game.world.get(game.player()).unwrap().name().to_owned();
    assert_eq!(game.printed, [format!("hello from {player_name}")]);
    // Not the original in StarterPlayer.
    game.command("game.Players:GetPlayers()[1]:LoadCharacter()");
    game.frames(2);
    assert_eq!(game.printed.len(), 2, "{:?}", game.printed);
}

#[test]
fn a_character_placed_in_the_workspace_becomes_the_players_and_respawns_as_it_was() {
    let mut world = World::new();
    floor(&mut world);
    let workspace = world.workspace();
    let hero = make(&mut world, ClassName::Model, "Hero", workspace, Vec::new());
    make(
        &mut world,
        ClassName::Part,
        "Body",
        hero,
        vec![("Size", v(2.0, 5.0, 1.0)), ("Position", v(7.0, 2.5, -3.0))],
    );
    make(&mut world, ClassName::Humanoid, "Avatar", hero, Vec::new());
    let players = world.players();
    world
        .set_property(players, "RespawnTime", Value::Number(0.5))
        .unwrap();
    let mut game = Game::new(world);
    game.frame(&[]);
    assert_eq!(game.character(), Some(hero), "no second character");
    let characters = game
        .world
        .descendants(game.world.workspace())
        .into_iter()
        .filter(|&id| {
            game.world
                .get(id)
                .is_some_and(|i| i.class() == ClassName::Humanoid)
        })
        .count();
    assert_eq!(characters, 1);

    game.command("workspace.Hero.Avatar.Health = 0");
    game.frames(40);
    let again = game.character().unwrap();
    assert_ne!(again, hero);
    assert_eq!(game.world.get(again).unwrap().name(), "Player");
    let feet = game.feet();
    assert!(
        (feet.x - 7.0).abs() < 0.01 && (feet.z + 3.0).abs() < 0.01,
        "{feet:?}"
    );
}

#[test]
fn a_player_on_the_red_team_spawns_only_on_red_spawn_locations() {
    let mut world = World::new();
    floor(&mut world);
    let teams = world.teams();
    let red = make(
        &mut world,
        ClassName::Team,
        "Red",
        teams,
        vec![("TeamColor", Value::Color3(RED))],
    );
    make(
        &mut world,
        ClassName::Team,
        "Blue",
        teams,
        vec![
            ("TeamColor", Value::Color3(BLUE)),
            ("AutoAssignable", Value::Bool(false)),
        ],
    );
    let reds: Vec<InstanceId> = (0..3)
        .map(|i| spawn(&mut world, "Red", -40.0, -30.0 + 30.0 * i as f32, Some(RED)))
        .collect();
    for i in 0..3 {
        spawn(
            &mut world,
            "Blue",
            40.0,
            -30.0 + 30.0 * i as f32,
            Some(BLUE),
        );
    }
    spawn(&mut world, "Anyone", 0.0, 0.0, None);
    let mut game = Game::new(world);
    game.frame(&[]);

    // Joining put it on Red, the only AutoAssignable team.
    let player = game.player();
    let get = |game: &Game, name: &str| game.world.get(player).unwrap().property(name).cloned();
    assert_eq!(get(&game, "Team"), Some(Value::Instance(Some(red))));
    assert_eq!(get(&game, "Neutral"), Some(Value::Bool(false)));
    game.command(
        "local red = game.Teams.Red print(#red:GetPlayers(), red:GetPlayers()[1] == game.Players.Player)",
    );
    assert_eq!(game.printed.last().unwrap(), "1 true");

    let mut used = Vec::new();
    for _ in 0..40 {
        let on = game.standing_on().expect("on a SpawnPoint");
        assert!(reds.contains(&on), "a red player spawned off a red pad");
        used.push(on);
        game.command("game.Players.Player:LoadCharacter()");
        game.frame(&[]);
    }
    // Chosen at random among them.
    used.sort();
    used.dedup();
    assert!(used.len() > 1, "always the same pad");

    // A neutral player spawns only on the Neutral pad.
    game.command("game.Players.Player.Team = nil game.Players.Player:LoadCharacter()");
    assert_eq!(get(&game, "Neutral"), Some(Value::Bool(true)));
    let anyone = game.standing_on().unwrap();
    assert_eq!(game.world.get(anyone).unwrap().name(), "Anyone");
}

#[test]
fn with_no_spawn_location_the_character_is_at_the_origin_with_a_warning() {
    let mut world = World::new();
    floor(&mut world);
    let mut game = Game::new(world);
    game.frame(&[]);
    let feet = game.feet();
    assert!(feet.x.abs() < 0.01 && feet.y.abs() < 0.01 && feet.z.abs() < 0.01);
    assert!(
        game.printed
            .iter()
            .any(|line| line.contains("no enabled SpawnPoint")),
        "{:?}",
        game.printed
    );
}

#[test]
fn coins_in_leaderstats_show_on_the_leaderboard_and_update() {
    let mut game = Game::example("coins");
    game.frame(&[]);
    assert_eq!(
        game.printed,
        ["Player joined, on the Red team", "Player spawned"]
    );
    let on = game.standing_on().unwrap();
    assert_eq!(game.world.get(on).unwrap().name(), "RedSpawn");
    assert_eq!(game.leaderboard(), ["Player", "Coins", "Player", "0"]);

    // The script adds a coin when the character reaches the coin.
    let character = game.character().unwrap();
    let coin = game
        .world
        .find_first_child(game.world.workspace(), "Coin")
        .unwrap();
    let at = vector(&game.world, coin, "Position");
    let feet = game.feet();
    for part in axcenity_character::body_parts(&game.world, character) {
        let p = vector(&game.world, part, "Position");
        game.world
            .set_property(
                part,
                "Position",
                v(p.x + at.x - feet.x, p.y, p.z + at.z - feet.z),
            )
            .unwrap();
    }
    game.frames(2);
    assert_eq!(game.leaderboard(), ["Player", "Coins", "Player", "1"]);

    // Tab hides it, and shows it again.
    let tab = |down: bool| {
        InputEvent::new(InputKind::Key {
            key: KeyCode::Tab,
            pressed: down,
        })
    };
    game.frame(&[tab(true)]);
    game.frame(&[tab(false)]);
    assert!(game.leaderboard().is_empty());
    game.frame(&[tab(true)]);
    game.frame(&[tab(false)]);
    assert_eq!(game.leaderboard().len(), 4);
}

/// spawn after spawning, from the character's camera with the
/// leaderboard over it: saved as `spawn-leaderboard.png` when
/// `AXCENITY_SNAPSHOTS` names a folder.
#[test]
fn hello_spawn_draws_the_leaderboard_over_the_game() {
    use axcenity_render::TextureRenderer;
    let instance = axcenity_render::adapters::instance();
    let Ok(adapter) = pollster::block_on(axcenity_render::adapters::adapter(&instance, None))
    else {
        return;
    };
    let Ok((device, queue)) = pollster::block_on(adapter.request_device(&Default::default()))
    else {
        return;
    };
    let mut game = Game::example("snapshot");
    game.frames(30);
    let view = game
        .characters
        .view(&game.world)
        .expect("a character camera");
    let camera = game
        .scripts
        .step_camera(&game.world, 0.0)
        .view(CameraState {
            position: view.position,
            orientation: view.orientation,
        })
        .render_camera();
    let (width, height) = (640, 360);
    let mut draw_list = axcenity_scene::build_draw_list_with_ui(
        &game.world,
        &game.assets,
        camera,
        (width, height),
        &game.stylesheets,
    );
    let board = axcenity_ui::leaderboard_items(&game.world, &game.stylesheets, width, height);
    assert!(!board.is_empty());
    draw_list.ui.extend(board);
    let mut renderer = TextureRenderer::new(&device, &queue, width, height);
    renderer.render(&draw_list).unwrap();
    let pixels = renderer.read_pixels();
    if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(PathBuf::from) {
        let file = fs::File::create(folder.join("spawn-leaderboard.png")).unwrap();
        let mut encoder = png::Encoder::new(file, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&pixels)
            .unwrap();
    }
    // Inside the board's top right, the translucent dark panel darkens
    // the sky beside it.
    let brightness = |x: u32, y: u32| {
        let i = ((y * width + x) * 4) as usize;
        pixels[i..i + 3].iter().map(|&c| u32::from(c)).sum::<u32>()
    };
    let (panel, sky) = (brightness(width - 24, 24), brightness(width - 6, 24));
    assert!(panel + 150 < sky, "panel {panel}, sky {sky}");
}

/// A Terrain like a new project's (512 wide, 128 tall, the middle of its
/// bottom at `y`), its flat ground at 0.3 of its height, with a round
/// hill `rise` (of its height) higher over the origin.
fn hill(world: &mut World, y: f32, rise: f32) -> InstanceId {
    let workspace = world.workspace();
    let terrain = make(
        world,
        ClassName::Terrain,
        "Terrain",
        workspace,
        vec![
            ("Position", v(0.0, y, 0.0)),
            ("Size", v(512.0, 128.0, 512.0)),
        ],
    );
    // Samples are 8 units apart, the middle one on the origin: the hill
    // is about 40 units across.
    const SAMPLES: usize = 65;
    let mut data = axcenity_core::TerrainData::flat(SAMPLES, SAMPLES, 0.3).unwrap();
    let rect = data.bounds();
    for (index, height) in data.heights_mut_in(rect).iter_mut().enumerate() {
        let (x, z) = (
            (index % SAMPLES) as f32 - 32.0,
            (index / SAMPLES) as f32 - 32.0,
        );
        *height = 0.3 + rise * (-(x * x + z * z) / 6.0).exp();
    }
    assert!(world.set_terrain(terrain, std::sync::Arc::new(data)));
    terrain
}

/// The ground's height at the origin of a [`hill`] at `y`: the middle
/// sample's height, of the Terrain's 128.
fn ground_at_origin(y: f32, rise: f32) -> f32 {
    y + (0.3 + rise) * 128.0
}

/// The Health of the player's character.
fn health(game: &Game) -> f64 {
    let character = game.character().expect("the player has a character");
    let health = child_of_class(&game.world, character, ClassName::Health).unwrap();
    game.world
        .get(health)
        .unwrap()
        .property("Health")
        .and_then(Value::as_number)
        .unwrap()
}

/// Moves the player's character down by `drop` units.
fn drop_character(game: &mut Game, drop: f32) {
    let character = game.character().unwrap();
    for part in axcenity_character::body_parts(&game.world, character) {
        let at = vector(&game.world, part, "Position");
        game.world
            .set_property(part, "Position", v(at.x, at.y - drop, at.z))
            .unwrap();
    }
}

#[test]
fn with_only_terrain_and_no_spawn_point_the_character_stands_on_its_ground_and_stays() {
    // A new project with its base plate taken away and Terrain in its
    // place: the character used to stand at the origin inside the
    // ground, fall through it and on for ever.
    for (case, rise) in [("flat", 0.0), ("on a hill", 0.2)] {
        let mut world = World::new();
        hill(&mut world, -32.0, rise);
        let ground = ground_at_origin(-32.0, rise);
        assert!(ground > 0.0, "{case}: the ground is above the origin");
        let mut game = Game::new(world);
        // The first frame spawns it before physics has met the Terrain.
        game.frame(&[]);
        let feet = game.feet();
        assert!(
            (feet.y - ground).abs() < 0.3,
            "{case}: at once on the ground {ground}, not inside it: {feet:?}"
        );
        game.frames(180);
        let feet = game.feet();
        assert!(
            feet.x.hypot(feet.z) < 1.0,
            "{case}: it stayed put: {feet:?}"
        );
        assert!(
            (feet.y - ground).abs() < 0.3,
            "{case}: three seconds on, still on the ground {ground}: {feet:?}"
        );
        assert_eq!(health(&game), 100.0, "{case}");
    }
}

#[test]
fn a_character_that_falls_out_of_the_world_respawns_on_the_spawn_point() {
    let mut world = World::new();
    floor(&mut world);
    let pad = spawn(&mut world, "Pad", 20.0, 0.0, None);
    let players = world.players();
    world
        .set_property(players, "RespawnTime", Value::Number(0.5))
        .unwrap();
    // The default is 500 below; nearer here so the test needn't wait for it.
    assert_eq!(
        world.get(players).unwrap().property("FallOutHeight"),
        Some(&Value::Number(-500.0))
    );
    world
        .set_property(players, "FallOutHeight", Value::Number(-50.0))
        .unwrap();
    let mut game = Game::new(world);
    game.frame(&[]);
    let first = game.character().unwrap();
    assert_eq!(game.standing_on(), Some(pad));

    // Off the floor's edge and down: not out yet above -50.
    drop_character(&mut game, 40.0);
    game.frame(&[]);
    assert_eq!(health(&game), 100.0, "falling, but not out yet");
    // Below it, it dies, and RespawnTime later stands on the pad again.
    drop_character(&mut game, 20.0);
    game.frame(&[]);
    assert_eq!(health(&game), 0.0, "fell out of the world");
    game.frames(40);
    let second = game.character().expect("it respawned");
    assert_ne!(second, first);
    assert_eq!(game.standing_on(), Some(pad));
    assert_eq!(health(&game), 100.0);
}

#[test]
fn a_character_on_terrain_deeper_than_the_fall_out_height_doesnt_fall_out() {
    // A world built far down: its Terrain's bottom is at -1,036, its
    // ground about -998, below FallOutHeight's -500, so the height falls
    // back to 100 under the bottom.
    let mut world = World::new();
    hill(&mut world, -1036.0, 0.0);
    let ground = ground_at_origin(-1036.0, 0.0);
    assert!(ground < -500.0);
    let pad = spawn(&mut world, "Pad", 0.0, 0.0, None);
    world
        .set_property(pad, "Position", v(0.0, ground + 0.5, 0.0))
        .unwrap();
    let mut game = Game::new(world);
    game.frames(60);
    assert_eq!(game.standing_on(), Some(pad));
    assert_eq!(health(&game), 100.0, "standing on the lowest ground");
    drop_character(&mut game, 120.0);
    game.frame(&[]);
    assert_eq!(health(&game), 100.0, "under the ground, above the limit");
    drop_character(&mut game, 30.0);
    game.frame(&[]);
    assert_eq!(health(&game), 0.0, "100 under the Terrain's bottom is out");
}
