//! Win or lose (the game jobs walk, 2026-12-30): the server decides who
//! wins and loses, each player sees their own result, and Play again
//! really starts the game over (coins, counts, health, enemies, the
//! spawn, doors and platforms), every time.

use axcenity_core::input::{InputEvent, InputKind};
use axcenity_core::{ClassName, EnumItem, InstanceId, KeyCode, Value, Vector3, World};
use axcenity_script::ScriptRuntime;

use crate::game_result::{LOST_MESSAGE, PLAY_AGAIN_REQUEST, play_again_button};
use crate::pickups::stat;
use crate::{script_runtime, step_health};

const FRAME: f64 = 1.0 / 60.0;

fn frame(runtime: &mut ScriptRuntime, world: &mut World, events: &[InputEvent]) {
    runtime.input_events(world, events);
    runtime.step_prompts(world, FRAME);
    runtime.step(world, FRAME);
    step_health(runtime, world, FRAME);
}

fn frames(runtime: &mut ScriptRuntime, world: &mut World, count: usize) {
    for _ in 0..count {
        frame(runtime, world, &[]);
    }
}

fn press_enter(runtime: &mut ScriptRuntime, world: &mut World) {
    let key = |pressed| InputKind::Key {
        key: KeyCode::Return,
        pressed,
    };
    frame(runtime, world, &[InputEvent::new(key(true))]);
    frame(runtime, world, &[InputEvent::new(key(false))]);
    frames(runtime, world, 3);
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn flag(world: &World, id: InstanceId, name: &str) -> bool {
    world.get(id).unwrap().property(name) == Some(&Value::Bool(true))
}

fn number(world: &World, id: InstanceId, name: &str) -> f64 {
    world
        .get(id)
        .unwrap()
        .property(name)
        .unwrap()
        .as_number()
        .unwrap()
}

fn text(world: &World, id: InstanceId, name: &str) -> String {
    let value = world.get(id).unwrap().property(name).unwrap();
    value.as_str().unwrap().to_owned()
}

fn enum_item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

fn child(world: &mut World, class: ClassName, name: &str, parent: InstanceId) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

fn block(world: &mut World, name: &str, parent: InstanceId, at: Vector3) -> InstanceId {
    let part = child(world, ClassName::Part, name, parent);
    set(world, part, "Position", Value::Vector3(at));
    set(
        world,
        part,
        "Size",
        Value::Vector3(Vector3::new(2.0, 2.0, 2.0)),
    );
    set(world, part, "Anchored", Value::Bool(true));
    set(world, part, "CanCollide", Value::Bool(false));
    part
}

fn instance(world: &World, id: InstanceId, name: &str) -> Option<InstanceId> {
    world.get(id).unwrap().property(name).unwrap().as_instance()
}

/// The Win or Lose screen as the editor inserts it, with its GameResult.
struct Shown {
    screen: InstanceId,
    result: InstanceId,
    heading: InstanceId,
    card: InstanceId,
}

fn win_or_lose(world: &mut World, win_when: &str) -> Shown {
    let workspace = world.workspace();
    let screen = child(world, ClassName::ScreenGui, "Win or Lose", workspace);
    let panel = child(world, ClassName::Frame, "Panel", screen);
    let card = child(world, ClassName::Frame, "Card", panel);
    set(world, card, "Class", Value::String("game-card".to_owned()));
    let heading = child(world, ClassName::TextLabel, "Result", card);
    child(world, ClassName::TextButton, "PlayAgain", card);
    let result = child(world, ClassName::GameResult, "GameResult", screen);
    set(world, result, "WinWhen", enum_item("GameWinWhen", win_when));
    Shown {
        screen,
        result,
        heading,
        card,
    }
}

/// `player`'s character: a Model with a Body part and a Health, far from
/// everything.
fn character(world: &mut World, player: InstanceId, at: Vector3) -> InstanceId {
    let workspace = world.workspace();
    let model = child(world, ClassName::Model, "Character", workspace);
    block(world, "Body", model, at);
    child(world, ClassName::Health, "Health", model);
    set(world, player, "Character", Value::Instance(Some(model)));
    model
}

fn character_of(world: &World, player: InstanceId) -> InstanceId {
    instance(world, player, "Character").expect("the player has a character")
}

fn health_of(world: &World, player: InstanceId) -> InstanceId {
    let model = character_of(world, player);
    world.all_below(model, |class| class == ClassName::Health)[0]
}

/// Puts `player`'s character's parts at `at`.
fn walk_to(world: &mut World, player: InstanceId, at: Vector3) {
    let model = character_of(world, player);
    for part in world.all_below(model, |class| class.is_base_part()) {
        set(world, part, "Position", Value::Vector3(at));
    }
}

fn started(world: &mut World) -> (ScriptRuntime, InstanceId) {
    let mut runtime = script_runtime();
    runtime.step(world, 0.0);
    let player = runtime.local_player().unwrap();
    character(world, player, Vector3::new(0.0, 2.0, 50.0));
    (runtime, player)
}

/// A Script that says what the GameResult fires.
fn listen(runtime: &mut ScriptRuntime, world: &mut World) {
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    runtime.start_script(
        world,
        script,
        "scripts/result.server.lua",
        r#"
local result = workspace:FindFirstChild("Win or Lose").GameResult
result.Won:Connect(function(player) print("won", player.Name) end)
result.Lost:Connect(function(player) print("lost", player.Name) end)
"#,
    );
}

fn said(runtime: &mut ScriptRuntime) -> Vec<String> {
    runtime
        .take_output()
        .into_iter()
        .map(|line| line.text.replace('\t', " "))
        .collect()
}

#[test]
fn touching_the_finish_wins_and_the_winner_sees_you_win() {
    let mut world = World::new();
    let shown = win_or_lose(&mut world, "TouchPart");
    let workspace = world.workspace();
    let finish = block(
        &mut world,
        "Finish",
        workspace,
        Vector3::new(20.0, 2.0, 0.0),
    );
    set(
        &mut world,
        shown.result,
        "WinPart",
        Value::Instance(Some(finish)),
    );
    let (mut runtime, player) = started(&mut world);
    listen(&mut runtime, &mut world);
    frames(&mut runtime, &mut world, 3);
    assert!(
        !flag(&world, shown.result, "IsShowing"),
        "hidden while playing"
    );
    assert!(!flag(&world, shown.screen, "Enabled"));

    walk_to(&mut world, player, Vector3::new(20.0, 2.0, 0.0));
    frames(&mut runtime, &mut world, 3);
    assert_eq!(instance(&world, shown.result, "Winner"), Some(player));
    assert!(flag(&world, shown.result, "IsShowing"));
    assert!(flag(&world, shown.screen, "Enabled"));
    assert_eq!(text(&world, shown.heading, "Text"), "You win!");
    assert_eq!(
        text(&world, shown.card, "Class"),
        "game-card game-won",
        "winning looks gold"
    );
    let button = play_again_button(&world, shown.result).unwrap();
    assert_eq!(text(&world, button, "Text"), "Play again");
    assert!(runtime.movement_locked(&world), "held still on the result");
    let name = world.get(player).unwrap().name().to_owned();
    assert!(said(&mut runtime).contains(&format!("won {name}")));
}

#[test]
fn running_out_of_health_loses_and_says_you_lose() {
    let mut world = World::new();
    let shown = win_or_lose(&mut world, "Never");
    let (mut runtime, player) = started(&mut world);
    listen(&mut runtime, &mut world);
    frames(&mut runtime, &mut world, 2);
    let health = health_of(&world, player);
    set(&mut world, health, "Health", Value::Number(0.0));
    frames(&mut runtime, &mut world, 3);
    assert!(flag(&world, shown.result, "IsShowing"));
    assert_eq!(text(&world, shown.heading, "Text"), "You lose");
    assert_eq!(
        text(&world, shown.card, "Class"),
        "game-card game-lost",
        "losing looks red"
    );
    assert_eq!(instance(&world, shown.result, "Winner"), None);
    let name = world.get(player).unwrap().name().to_owned();
    assert!(said(&mut runtime).contains(&format!("lost {name}")));
}

#[test]
fn knocking_out_the_enemies_wins_and_a_script_can_call_win() {
    let mut world = World::new();
    let shown = win_or_lose(&mut world, "KnockOutEnemies");
    let workspace = world.workspace();
    let enemy = child(&mut world, ClassName::Model, "Enemy Fighter", workspace);
    block(&mut world, "Body", enemy, Vector3::new(10.0, 2.0, 0.0));
    let enemy_health = child(&mut world, ClassName::Health, "Health", enemy);
    let fighter = child(&mut world, ClassName::Fighter, "Fighter", enemy);
    set(
        &mut world,
        fighter,
        "ControlledBy",
        enum_item("FighterControl", "Computer"),
    );
    let (mut runtime, player) = started(&mut world);
    frames(&mut runtime, &mut world, 2);
    set(&mut world, enemy_health, "Health", Value::Number(0.0));
    frames(&mut runtime, &mut world, 3);
    assert_eq!(
        instance(&world, shown.result, "Winner"),
        Some(player),
        "every enemy is out"
    );
}

/// What Play again has to put back, in one world: a coin and its
/// counter, a door that opened, a platform that moved, a wall that broke,
/// a ball thrown since, an enemy knocked out and the player hurt.
struct Game {
    shown: Shown,
    coin: InstanceId,
    counter: InstanceId,
    door: InstanceId,
    platform: InstanceId,
    enemy_health: InstanceId,
}

fn game(world: &mut World) -> Game {
    let shown = win_or_lose(world, "TouchPart");
    let workspace = world.workspace();
    let finish = block(world, "Finish", workspace, Vector3::new(20.0, 2.0, 0.0));
    set(
        world,
        shown.result,
        "WinPart",
        Value::Instance(Some(finish)),
    );
    let coin = block(world, "Coin", workspace, Vector3::new(10.0, 2.0, 0.0));
    child(world, ClassName::Pickup, "Pickup", coin);
    let score = child(world, ClassName::ScreenGui, "Score", workspace);
    let counter = child(world, ClassName::Counter, "Counter", score);
    let door = block(world, "Door", workspace, Vector3::new(0.0, 2.0, -10.0));
    let platform = block(world, "Platform", workspace, Vector3::new(0.0, 0.0, -20.0));
    block(world, "Wall", workspace, Vector3::new(-10.0, 2.0, 0.0));
    let enemy = child(world, ClassName::Model, "Enemy Fighter", workspace);
    block(world, "Body", enemy, Vector3::new(-20.0, 2.0, 0.0));
    let enemy_health = child(world, ClassName::Health, "Health", enemy);
    let fighter = child(world, ClassName::Fighter, "Fighter", enemy);
    set(
        world,
        fighter,
        "ControlledBy",
        enum_item("FighterControl", "Computer"),
    );
    let spawn = child(world, ClassName::SpawnLocation, "SpawnPoint", workspace);
    set(
        world,
        spawn,
        "Position",
        Value::Vector3(Vector3::new(0.0, 0.5, 30.0)),
    );
    set(world, spawn, "Anchored", Value::Bool(true));
    Game {
        shown,
        coin,
        counter,
        door,
        platform,
        enemy_health,
    }
}

fn position(world: &World, id: InstanceId) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property("Position")
        .unwrap()
        .as_vector3()
        .unwrap()
}

#[test]
fn play_again_starts_everything_over_every_time() {
    let mut world = World::new();
    let game = game(&mut world);
    let (mut runtime, player) = started(&mut world);
    frames(&mut runtime, &mut world, 2);
    let workspace = world.workspace();
    for round in 1..=3 {
        assert_eq!(number(&world, game.shown.result, "Round"), round as f64);
        let pickup = world.find_first_child(game.coin, "Pickup").unwrap();
        assert!(
            !flag(&world, pickup, "IsCollected"),
            "round {round}: the coin is back"
        );
        assert_eq!(
            stat(&world, player, "Coins"),
            0.0,
            "round {round}: count at 0"
        );
        assert_eq!(position(&world, game.door), Vector3::new(0.0, 2.0, -10.0));
        assert_eq!(
            position(&world, game.platform),
            Vector3::new(0.0, 0.0, -20.0)
        );
        let wall = world.find_first_child(workspace, "Wall");
        assert!(wall.is_some(), "round {round}: the broken wall is back");
        assert!(world.find_first_child(workspace, "Ball").is_none());
        let enemy = world.find_first_child(workspace, "Enemy Fighter").unwrap();
        let enemy_health = world.find_first_child(enemy, "Health").unwrap();
        assert_eq!(number(&world, enemy_health, "Health"), 100.0);
        assert_eq!(
            world.all_of(ClassName::Fighter).count(),
            1,
            "one enemy, not two"
        );
        let health = health_of(&world, player);
        assert_eq!(number(&world, health, "Health"), 100.0, "round {round}");
        assert!(!flag(&world, game.shown.result, "IsShowing"));

        // Play: take the coin, open the door, the platform moves, the wall
        // breaks, a ball is thrown, the enemy is knocked out and the
        // player hurt, then reach the finish.
        walk_to(&mut world, player, Vector3::new(10.0, 2.0, 0.0));
        frames(&mut runtime, &mut world, 2);
        assert_eq!(stat(&world, player, "Coins"), 1.0);
        set(
            &mut world,
            game.door,
            "Position",
            Value::Vector3(Vector3::new(3.0, 2.0, -10.0)),
        );
        set(
            &mut world,
            game.platform,
            "Position",
            Value::Vector3(Vector3::new(0.0, 6.0, -20.0)),
        );
        let wall = world.find_first_child(workspace, "Wall").unwrap();
        world.destroy(wall).unwrap();
        block(&mut world, "Ball", workspace, Vector3::new(5.0, 9.0, 5.0));
        set(&mut world, enemy_health, "Health", Value::Number(0.0));
        let health = health_of(&world, player);
        set(&mut world, health, "Health", Value::Number(40.0));
        walk_to(&mut world, player, Vector3::new(20.0, 2.0, 0.0));
        frames(&mut runtime, &mut world, 3);
        assert_eq!(instance(&world, game.shown.result, "Winner"), Some(player));
        assert!(flag(&world, game.shown.result, "IsShowing"));

        press_enter(&mut runtime, &mut world);
        frames(&mut runtime, &mut world, 3);
    }
    assert!(world.contains(game.coin) && world.contains(game.counter));
    assert!(
        !world.contains(game.enemy_health),
        "the knocked out enemy was replaced"
    );
}

#[test]
fn two_players_the_winner_sees_you_win_and_the_other_who_won() {
    let mut server_world = World::new();
    let game = game(&mut server_world);
    let mut server = script_runtime();
    server.step(&mut server_world, 0.0);
    let mut players = Vec::new();
    for (name, z) in [("Ana", 40.0), ("Ben", 60.0)] {
        let player = server_world.create(ClassName::Player).unwrap();
        server_world.set_name(player, name).unwrap();
        let list = server_world.players();
        server_world.set_parent(player, Some(list)).unwrap();
        character(&mut server_world, player, Vector3::new(0.0, 2.0, z));
        players.push(player);
    }
    let (ana, ben) = (players[0], players[1]);
    frames(&mut server, &mut server_world, 2);

    // Ben's device follows the server.
    let mut device_world = World::new();
    let mut device = script_runtime();
    device.become_client(&mut device_world, server_world.clone(), ben);
    frames(&mut device, &mut device_world, 2);
    assert!(!flag(&device_world, game.shown.result, "IsShowing"));

    // Ben takes the coin; then Ana reaches the finish. The server decides.
    walk_to(&mut server_world, ben, Vector3::new(10.0, 2.0, 0.0));
    frames(&mut server, &mut server_world, 2);
    assert_eq!(stat(&server_world, ben, "Coins"), 1.0);
    assert_eq!(
        stat(&server_world, ana, "Coins"),
        0.0,
        "counts are per player"
    );
    walk_to(&mut server_world, ana, Vector3::new(20.0, 2.0, 0.0));
    frames(&mut server, &mut server_world, 2);
    assert_eq!(
        instance(&server_world, game.shown.result, "Winner"),
        Some(ana)
    );

    // What replication brings Ben's device: Ana won.
    set(
        &mut device_world,
        game.shown.result,
        "Winner",
        Value::Instance(Some(ana)),
    );
    frames(&mut device, &mut device_world, 2);
    assert!(flag(&device_world, game.shown.result, "IsShowing"));
    assert_eq!(text(&device_world, game.shown.heading, "Text"), "Ana wins!");

    // Ben presses Play again: his device asks the server, which starts
    // the game over for both.
    press_enter(&mut device, &mut device_world);
    let asks = device.take_remote_messages();
    assert!(
        asks.iter().any(|m| matches!(&m.kind, axcenity_script::MessageKind::Request { name } if name == PLAY_AGAIN_REQUEST)),
        "the device asks the server"
    );
    server.receive_remote_messages(asks);
    frames(&mut server, &mut server_world, 3);
    assert_eq!(number(&server_world, game.shown.result, "Round"), 2.0);
    assert_eq!(instance(&server_world, game.shown.result, "Winner"), None);
    assert_eq!(stat(&server_world, ben, "Coins"), 0.0);

    // The new round reaches Ben's device, which starts over too.
    set(
        &mut device_world,
        game.shown.result,
        "Winner",
        Value::Instance(None),
    );
    set(
        &mut device_world,
        game.shown.result,
        "Round",
        Value::Number(2.0),
    );
    frames(&mut device, &mut device_world, 2);
    assert!(!flag(&device_world, game.shown.result, "IsShowing"));

    // Ben loses alone: the server tells his device, and Play again
    // brings him back while Ana plays on.
    let ben_health = health_of(&server_world, ben);
    set(&mut server_world, ben_health, "Health", Value::Number(0.0));
    frames(&mut server, &mut server_world, 2);
    let told = server.take_remote_messages();
    assert!(told.iter().any(|m| m.player == ben
        && matches!(&m.kind, axcenity_script::MessageKind::Request { name } if name == LOST_MESSAGE)));
    device.receive_remote_messages(told.into_iter().filter(|m| m.player == ben).collect());
    frames(&mut device, &mut device_world, 2);
    assert!(flag(&device_world, game.shown.result, "IsShowing"));
    assert_eq!(text(&device_world, game.shown.heading, "Text"), "You lose");
    press_enter(&mut device, &mut device_world);
    assert!(!flag(&device_world, game.shown.result, "IsShowing"));
    server.receive_remote_messages(device.take_remote_messages());
    frames(&mut server, &mut server_world, 3);
    assert_eq!(
        number(&server_world, game.shown.result, "Round"),
        2.0,
        "Ana plays on"
    );
    let ben_health = health_of(&server_world, ben);
    assert_eq!(
        number(&server_world, ben_health, "Health"),
        100.0,
        "Ben is back"
    );
}

#[test]
fn play_again_shows_the_title_screen_again() {
    let mut world = World::new();
    let shown = win_or_lose(&mut world, "Never");
    let workspace = world.workspace();
    let screen = child(&mut world, ClassName::ScreenGui, "Title Screen", workspace);
    let panel = child(&mut world, ClassName::Frame, "Panel", screen);
    child(&mut world, ClassName::TextButton, "Start", panel);
    let title = child(&mut world, ClassName::TitleScreen, "TitleScreen", screen);
    let (mut runtime, player) = started(&mut world);
    frames(&mut runtime, &mut world, 2);
    press_enter(&mut runtime, &mut world);
    assert!(!flag(&world, title, "IsShowing"), "Start pressed");
    let health = health_of(&world, player);
    set(&mut world, health, "Health", Value::Number(0.0));
    frames(&mut runtime, &mut world, 3);
    assert!(
        flag(&world, shown.result, "IsShowing"),
        "lost, alone: the round is over"
    );
    press_enter(&mut runtime, &mut world);
    assert_eq!(number(&world, shown.result, "Round"), 2.0);
    assert!(!flag(&world, shown.result, "IsShowing"));
    assert!(
        flag(&world, title, "IsShowing"),
        "the game starts from its title again"
    );
    let health = health_of(&world, player);
    assert!(
        flag(&world, health, "Invulnerable"),
        "safe until Start again"
    );
}

/// The first-game walk (2026-12-30): two players shared five coins, and
/// the one with three was told "You got them all!" while the other read
/// "Player reached the goal". Coins found together are worded for both,
/// and with Win or Lose counting them, both see that they won.
#[test]
fn coins_found_together_are_worded_for_everyone() {
    let mut server_world = World::new();
    let shown = win_or_lose(&mut server_world, "CounterGoal");
    let workspace = server_world.workspace();
    let mut coins = Vec::new();
    for x in [10.0, 25.0, 40.0] {
        let coin = block(
            &mut server_world,
            "Coin",
            workspace,
            Vector3::new(x, 2.0, 0.0),
        );
        child(&mut server_world, ClassName::Pickup, "Pickup", coin);
        coins.push(coin);
    }
    let score = child(&mut server_world, ClassName::ScreenGui, "Score", workspace);
    let counter = child(&mut server_world, ClassName::Counter, "Counter", score);
    let mut server = script_runtime();
    server.step(&mut server_world, 0.0);
    let mut players = Vec::new();
    for (name, z) in [("Ana", 40.0), ("Ben", 60.0)] {
        let player = server_world.create(ClassName::Player).unwrap();
        server_world.set_name(player, name).unwrap();
        let list = server_world.players();
        server_world.set_parent(player, Some(list)).unwrap();
        character(&mut server_world, player, Vector3::new(0.0, 2.0, z));
        players.push(player);
    }
    let (ana, ben) = (players[0], players[1]);
    frames(&mut server, &mut server_world, 2);
    let mut device_world = World::new();
    let mut device = script_runtime();
    device.become_client(&mut device_world, server_world.clone(), ben);
    frames(&mut device, &mut device_world, 2);

    // Ana takes two coins, Ben the last one.
    for (who, coin) in [(ana, coins[0]), (ana, coins[1]), (ben, coins[2])] {
        let at = position(&server_world, coin);
        walk_to(&mut server_world, who, at);
        frames(&mut server, &mut server_world, 2);
        walk_to(&mut server_world, who, Vector3::new(0.0, 2.0, 80.0));
        frames(&mut server, &mut server_world, 1);
    }
    assert_eq!(stat(&server_world, ana, "Coins"), 2.0);
    assert_eq!(stat(&server_world, ben, "Coins"), 1.0);
    assert!(crate::pickups::found_together(&server_world, counter));
    assert_eq!(
        instance(&server_world, shown.result, "Winner"),
        Some(ana),
        "Winner stays who found the most, for scripts"
    );

    // What replication brings Ben's device: both see that they won.
    for (id, name) in [(shown.result, "Winner"), (counter, "ReachedBy")] {
        set(&mut device_world, id, name, Value::Instance(Some(ana)));
    }
    for (player, coins) in [(ana, 2.0), (ben, 1.0)] {
        let value = device_world
            .find_first_child(player, "leaderstats")
            .and_then(|stats| device_world.find_first_child(stats, "Coins"));
        match value {
            Some(value) => set(&mut device_world, value, "Value", Value::Number(coins)),
            None => {
                let stats = child(&mut device_world, ClassName::Folder, "leaderstats", player);
                let value = child(&mut device_world, ClassName::IntValue, "Coins", stats);
                set(&mut device_world, value, "Value", Value::Number(coins));
            }
        }
    }
    frames(&mut device, &mut device_world, 2);
    assert!(flag(&device_world, shown.result, "IsShowing"));
    assert_eq!(text(&device_world, shown.heading, "Text"), "You win!");

    // With no Win or Lose counting the coins, the Counter says it for both.
    set(
        &mut server_world,
        shown.result,
        "WinWhen",
        enum_item("GameWinWhen", "Never"),
    );
    for player in [Some(ana), Some(ben)] {
        assert_eq!(
            crate::pickups::counter_text(&server_world, counter, player),
            "All 3 found together!"
        );
    }
}
