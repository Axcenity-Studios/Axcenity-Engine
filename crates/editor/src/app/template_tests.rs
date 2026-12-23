//! A project made from each template, and from the Arena sample (the genre
//! templates' last, a sample since 2026-12-23), plays in the editor with
//! nothing in Output but what its scripts print, and its game tests pass in
//! the Tests panel with the results `axcenity-test` gives.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use axcenity_core::input::{InputEvent, InputKind};
use axcenity_core::{KeyCode, UserInputType};
use axcenity_project::Template;
use axcenity_testing::{Runner, Selection};

use super::tests::play_for;
use super::*;
use crate::game_tests::TestState;
use crate::output::OutputKind;
use crate::play::PlayView;

/// What a test's project is made from: a New Project template, or one of
/// the engine's sample projects.
#[derive(Clone, Copy, Debug)]
enum Game {
    Template(Template),
    Sample(&'static str),
}

/// The multiplayer acceptance game (production readiness).
const ARENA: Game = Game::Sample("arena");

/// Every game the tests play: Ground and the Arena. (Empty has nowhere to
/// spawn, and says so in Output when it plays, as it should.)
const GAMES: [Game; 2] = [Game::Template(Template::Ground), ARENA];

impl Game {
    fn name(self) -> &'static str {
        match self {
            Game::Template(template) => template.command_name(),
            Game::Sample(name) => name,
        }
    }
}

/// A new project made from `game` in a fresh temporary folder.
fn new_project(game: Game, test: &str) -> PathBuf {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-editor-{test}-{}-{}",
        game.name(),
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    match game {
        Game::Template(template) => {
            axcenity_project::create_project_from(&parent, "My Game", template).unwrap()
        }
        Game::Sample(name) => axcenity_project::create_project_from_sample(
            &parent,
            "My Game",
            &axcenity_samples::project(name),
        )
        .unwrap(),
    }
}

/// Output's warnings and errors.
fn problems(app: &EditorApp) -> Vec<String> {
    app.output
        .lines()
        .iter()
        .filter(|line| matches!(line.kind, OutputKind::Warning | OutputKind::Error))
        // A machine with no sound device (a headless test box) plays the
        // game silent with this one warning: that's about the machine, not
        // the template.
        .filter(|line| !line.text.ends_with("The game plays without sound."))
        .map(|line| line.text.clone())
        .collect()
}

fn key(key: KeyCode, pressed: bool) -> InputEvent {
    InputEvent::new(InputKind::Key { key, pressed })
}

/// Plays for a few seconds: walking, a click in the middle of the view,
/// and the pause menu opened and closed.
fn plays_without_problems(game: Game) {
    let name = game.name();
    let folder = new_project(game, "template-play");
    let mut app = EditorApp::new(Some(&folder));
    assert!(problems(&app).is_empty(), "{}: {:#?}", name, problems(&app));
    app.play();
    assert!(app.playing(), "{}: {:#?}", name, app.output.lines());
    play_for(&mut app, 1.0);
    let click = |pressed| {
        InputEvent::new(InputKind::MouseButton {
            button: UserInputType::MouseButton1,
            pressed,
            position: [400.0, 300.0],
        })
    };
    let presses = [
        vec![key(KeyCode::W, true)],
        vec![key(KeyCode::W, false), click(true)],
        vec![click(false), key(KeyCode::Escape, true)],
        vec![key(KeyCode::Escape, false)],
        vec![key(KeyCode::Escape, true)],
        vec![key(KeyCode::Escape, false)],
    ];
    for events in presses {
        app.play_frame(1.0 / 60.0, &events, None, None);
        play_for(&mut app, 0.5);
    }
    play_for(&mut app, 2.0);
    assert!(app.playing(), "{}: {:#?}", name, app.output.lines());
    // The game ran: the player has a character, and the menu's LocalScript
    // claimed the menu for them.
    let game = shown(&app.world, &app.play);
    let player = game.get(game.players()).unwrap().children()[0];
    assert!(
        matches!(
            game.get(player).unwrap().property("Character"),
            Some(axcenity_core::Value::Instance(Some(_)))
        ),
        "{}",
        name
    );
    let menu = game.find_first_child(game.workspace(), "GameMenu").unwrap();
    assert_eq!(
        game.get(menu).unwrap().attribute("Owner"),
        Some(&axcenity_core::Value::String("Player".into())),
        "{}",
        name
    );
    assert!(problems(&app).is_empty(), "{}: {:#?}", name, problems(&app));
    app.stop();
    let _ = std::fs::remove_dir_all(folder.parent().unwrap());
}

#[test]
fn every_new_projects_game_plays_in_the_editor_without_errors() {
    for game in GAMES {
        plays_without_problems(game);
    }
}

#[test]
fn every_new_projects_tests_pass_in_the_tests_panel_as_on_the_command_line() {
    for game in GAMES {
        let folder = new_project(game, "template-tests");
        let mut app = EditorApp::new(Some(&folder));
        app.run_tests(Selection::All);
        let started = Instant::now();
        while app.game_tests.running() {
            assert!(
                started.elapsed() < Duration::from_secs(300),
                "the run never finished"
            );
            std::thread::sleep(Duration::from_millis(20));
            app.game_tests.poll();
        }
        let panel: Vec<(String, String, bool)> = app
            .game_tests
            .files
            .iter()
            .flat_map(|file| &file.tests)
            .map(|test| {
                let passed = match &test.state {
                    TestState::Passed => true,
                    TestState::Failed(failure) => {
                        panic!(
                            "{}: {}: {}",
                            game.name(),
                            test.case.title(),
                            failure.message
                        )
                    }
                    other => panic!("{} did not run: {other:?}", test.case.title()),
                };
                (test.case.file.clone(), test.case.title(), passed)
            })
            .collect();
        let command_line: Vec<_> = Runner::open(&folder)
            .unwrap()
            .run(&Selection::All, &mut |_| {})
            .into_iter()
            .map(|result| (result.file.clone(), result.title(), result.passed()))
            .collect();
        assert_eq!(panel, command_line, "{}", game.name());
        let wanted = if matches!(game, Game::Sample(_)) {
            8
        } else {
            1
        };
        assert!(panel.len() >= wanted, "{}: {panel:?}", game.name());
        let _ = std::fs::remove_dir_all(folder.parent().unwrap());
    }
}

/// The round 5 shoot: on a new Ground project, a Screen with a health bar
/// was cleared with three Ctrl+Z and Delete, and the template's GameMenu
/// went too. Neither undoing nor deleting another Screen may touch it.
#[test]
fn undoing_and_deleting_a_screen_of_ones_own_keeps_the_game_menu() {
    let folder = new_project(Game::Template(Template::Ground), "game-menu-kept");
    let mut app = EditorApp::new(Some(&folder));
    let game_menu = |app: &EditorApp| {
        app.world
            .find_first_child(app.world.workspace(), "GameMenu")
    };
    assert!(game_menu(&app).is_some(), "the template places it");
    assert_eq!(
        app.history.undo_labels(),
        Vec::<&str>::new(),
        "opening is no step"
    );
    let screen = super::tests::inserted(&mut app, Insertable::ScreenGui, None);
    app.history.seal();
    super::tests::inserted(&mut app, Insertable::ProgressBar, Some(screen));
    app.history.seal();
    for _ in 0..3 {
        app.undo();
    }
    assert!(
        game_menu(&app).is_some(),
        "undo: {:?}",
        app.history.undo_labels()
    );
    let screen = super::tests::inserted(&mut app, Insertable::ScreenGui, None);
    app.history.seal();
    app.select_from_viewport(Some(screen));
    app.delete_selected();
    assert!(app.world.get(screen).is_none_or(|i| i.parent().is_none()));
    assert!(game_menu(&app).is_some(), "delete");
    let _ = std::fs::remove_dir_all(folder.parent().unwrap());
}

/// The Player called `name` in `world`.
fn player_named(world: &World, name: &str) -> InstanceId {
    world
        .find_first_child(world.players(), name)
        .unwrap_or_else(|| panic!("{name} has joined"))
}

fn character_of(world: &World, player: InstanceId) -> Option<InstanceId> {
    world.get(player)?.property("Character")?.as_instance()
}

/// The Tool in `name`'s character's hand (its Inventory's Equipped).
fn in_hand(world: &World, name: &str) -> Option<InstanceId> {
    let player = world.find_first_child(world.players(), name)?;
    let inventory = world.find_first_child(character_of(world, player)?, "Inventory")?;
    world.get(inventory)?.property("Equipped")?.as_instance()
}

/// `player`'s scoreboard value `stat`, where this world has it.
fn stat(world: &World, player: InstanceId, stat: &str) -> Option<f64> {
    let stats = world.find_first_child(player, "scoreboard")?;
    let value = world.find_first_child(stats, stat)?;
    world.get(value)?.property("Value")?.as_number()
}

/// Where `character`'s first part is.
fn character_at(world: &World, character: InstanceId) -> axcenity_core::Vector3 {
    let parts = axcenity_character::body_parts(world, character);
    world
        .get(parts[0])
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

/// Moves every part of `character` by `offset`, as a teleport would.
fn move_character(world: &mut World, character: InstanceId, offset: axcenity_core::Vector3) {
    for part in axcenity_character::body_parts(world, character) {
        let at = world
            .get(part)
            .unwrap()
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap();
        world
            .set_property(
                part,
                "Position",
                Value::Vector3(axcenity_core::Vector3::new(
                    at.x + offset.x,
                    at.y + offset.y,
                    at.z + offset.z,
                )),
            )
            .unwrap();
    }
}

fn click(pressed: bool) -> InputEvent {
    InputEvent::new(InputKind::MouseButton {
        button: UserInputType::MouseButton1,
        pressed,
        position: [640.0, 360.0],
    })
}

/// One editor Play frame, with `input` for the shown device.
fn frame(app: &mut EditorApp, input: &[InputEvent]) {
    app.play_frame(1.0 / 60.0, input, None, None);
}

/// The server's world and client 2's.
fn worlds(app: &EditorApp) -> (&World, &World) {
    let play = app.play.as_ref().unwrap();
    (play.server().world(), play.device(1).unwrap().world())
}

/// Plays frames until `done`, for at most `seconds`.
fn play_until(app: &mut EditorApp, seconds: f64, what: &str, done: &dyn Fn(&EditorApp) -> bool) {
    for _ in 0..(seconds * 60.0) as u32 {
        if done(app) {
            return;
        }
        frame(app, &[]);
    }
    assert!(done(app), "{what} within {seconds} s: {:#?}", problems(app));
}

/// Production readiness P3.3: Play with two clients in the editor, the
/// keyboard and mouse given to client 2 (the Playtest tab's device
/// picker), uses the paths a joined computer does: client 2's Sword swings
/// at the first player, and its prompt key reaches the server's
/// InteractPrompt, as `--join` does in the player (template test
/// `joined_players_swing_their_swords_at_each_other_on_a_host_and_a_dedicated_server`).
#[test]
fn client_2_in_editor_play_swings_its_sword_and_uses_prompts() {
    let folder = new_project(ARENA, "play-client-2");
    std::fs::write(
        folder.join("scripts/PromptProbe.server.lua"),
        "local probe = Instance.new(\"Part\")\n\
         probe.Name = \"PromptProbe\"\n\
         probe.Anchored = true\n\
         probe.CanCollide = false\n\
         probe.Position = Vector3.new(0, -200, 0)\n\
         probe.Parent = world\n\
         local prompt = Instance.new(\"InteractPrompt\")\n\
         prompt.HoldDuration = 0\n\
         prompt.RequiresLineOfSight = false\n\
         prompt.Parent = probe\n\
         prompt.Triggered:Connect(function(player)\n\
         \tprint(\"prompt used by \" .. player.Name)\n\
         end)\n",
    )
    .unwrap();
    let mut app = EditorApp::new(Some(&folder));
    app.play_settings.clients = 2;
    app.play();
    assert!(app.playing(), "{:#?}", problems(&app));
    let play = app.play.as_mut().unwrap();
    play.set_view(PlayView::Client(1));
    let (first, second) = ("Player", "Player2");
    play_until(
        &mut app,
        10.0,
        "both players have a Sword in hand",
        &|app| {
            let (server, client) = worlds(app);
            [server, client]
                .iter()
                .all(|world| in_hand(world, first).is_some() && in_hand(world, second).is_some())
        },
    );
    let names: Vec<String> = app
        .play
        .as_ref()
        .unwrap()
        .views()
        .into_iter()
        .map(|(_, n)| n)
        .collect();
    assert_eq!(
        names,
        ["Server", first, second],
        "client 2 plays as {second}"
    );
    {
        let (server, _) = worlds(&app);
        let team = |name| {
            server
                .get(player_named(server, name))
                .unwrap()
                .property("Team")
                .cloned()
        };
        assert_ne!(
            team(first),
            team(second),
            "the Arena puts them on two teams"
        );
    }
    // Spawn ForceFields last three seconds.
    for _ in 0..240 {
        frame(&mut app, &[]);
    }

    // The prompt: the server puts it beside client 2's character, and
    // client 2 presses E.
    {
        let world = app.play.as_mut().unwrap().server_mut().world_mut();
        let character = character_of(world, player_named(world, second)).unwrap();
        let at = character_at(world, character);
        let probe = world
            .find_first_child(world.workspace(), "PromptProbe")
            .unwrap();
        world
            .set_property(
                probe,
                "Position",
                Value::Vector3(axcenity_core::Vector3::new(at.x + 2.0, at.y, at.z)),
            )
            .unwrap();
    }
    play_until(&mut app, 2.0, "client 2 sees the prompt", &|app| {
        !app.play.as_ref().unwrap().prompts().is_empty()
    });
    frame(&mut app, &[key(KeyCode::E, true)]);
    frame(&mut app, &[key(KeyCode::E, false)]);
    let used = format!("prompt used by {second}");
    play_until(
        &mut app,
        2.0,
        "the server heard client 2's prompt",
        &|app| app.output.lines().iter().any(|line| line.text == used),
    );

    // The Sword: the server puts client 2 beside the first player, and
    // client 2 clicks every third of a second.
    {
        let world = app.play.as_mut().unwrap().server_mut().world_mut();
        let (mine, theirs) = (
            character_of(world, player_named(world, second)).unwrap(),
            character_of(world, player_named(world, first)).unwrap(),
        );
        let (to, from) = (character_at(world, theirs), character_at(world, mine));
        move_character(
            world,
            mine,
            axcenity_core::Vector3::new(to.x - from.x, to.y - from.y, to.z + 3.0 - from.z),
        );
    }
    play_until(&mut app, 2.0, "client 2's device took the move", &|app| {
        let (_, world) = worlds(app);
        let (mine, theirs) = (
            character_of(world, player_named(world, second)).unwrap(),
            character_of(world, player_named(world, first)).unwrap(),
        );
        let (a, b) = (character_at(world, mine), character_at(world, theirs));
        (a.x - b.x).hypot(a.z - b.z) < 4.0
    });
    for _ in 0..12 {
        frame(&mut app, &[]);
    }
    let knocked_out = |app: &EditorApp| {
        let (server, _) = worlds(app);
        stat(server, player_named(server, second), "Kills") >= Some(1.0)
            && stat(server, player_named(server, first), "Deaths") == Some(1.0)
    };
    let mut frames = 0u32;
    while !knocked_out(&app) {
        assert!(
            frames < 300,
            "{first} knocked out by client 2's swings within 5 s: {:#?}",
            problems(&app)
        );
        let input = match frames % 20 {
            0 => vec![click(true)],
            1 => vec![click(false)],
            _ => Vec::new(),
        };
        frame(&mut app, &input);
        frames += 1;
    }

    // The hotbar drawn is client 2's own, and its key 1 puts the Sword away
    // on the server too.
    {
        let hotbar = app.play.as_ref().unwrap().hotbar();
        let (_, client) = worlds(&app);
        assert_eq!(
            hotbar.and_then(|inventory| client.get(inventory)?.parent()),
            character_of(client, player_named(client, second)),
            "the hotbar of client 2's character"
        );
    }
    frame(&mut app, &[key(KeyCode::One, true)]);
    frame(&mut app, &[key(KeyCode::One, false)]);
    play_until(
        &mut app,
        2.0,
        "the server put client 2's Sword away",
        &|app| in_hand(worlds(app).0, second).is_none(),
    );
    assert!(
        in_hand(worlds(&app).0, first).is_some(),
        "the first player's Sword stays in hand"
    );
    app.stop();
    let _ = std::fs::remove_dir_all(folder.parent().unwrap());
}
