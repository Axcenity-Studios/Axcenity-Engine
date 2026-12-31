//! Pickups and Counters (the game jobs walk, 2026-12-30: ten coins and a
//! count needed a script). The server decides who takes a coin, counts
//! per player and settles the goal.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};
use axcenity_script::ScriptRuntime;

use crate::pickups::{self, counter_text, stat};
use crate::{script_runtime, step_health};

const FRAME: f64 = 1.0 / 60.0;

fn frames(runtime: &mut ScriptRuntime, world: &mut World, seconds: f64) {
    for _ in 0..(seconds / FRAME).round().max(1.0) as usize {
        runtime.step(world, FRAME);
        step_health(runtime, world, FRAME);
    }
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
    world
        .get(id)
        .unwrap()
        .property(name)
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned()
}

fn enum_item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

fn block(world: &mut World, parent: InstanceId, at: Vector3, size: f32) -> InstanceId {
    let part = world.create(ClassName::Part).unwrap();
    set(world, part, "Position", Value::Vector3(at));
    set(
        world,
        part,
        "Size",
        Value::Vector3(Vector3::new(size, size, size)),
    );
    set(world, part, "Anchored", Value::Bool(true));
    set(world, part, "CanCollide", Value::Bool(false));
    world.set_parent(part, Some(parent)).unwrap();
    part
}

/// A coin `x` units along: a part with a Pickup and a sparkle emitter.
fn coin(world: &mut World, x: f32) -> (InstanceId, InstanceId) {
    let workspace = world.workspace();
    let part = block(world, workspace, Vector3::new(x, 2.0, 0.0), 2.0);
    world.set_name(part, "Coin").unwrap();
    let pickup = world.create(ClassName::Pickup).unwrap();
    world.set_parent(pickup, Some(part)).unwrap();
    let sparkle = world.create(ClassName::ParticleEmitter).unwrap();
    world.set_name(sparkle, "Sparkle").unwrap();
    world.set_parent(sparkle, Some(part)).unwrap();
    (part, pickup)
}

/// `player`'s character: a Model with one Body part far from the coins.
fn character(world: &mut World, player: InstanceId) -> InstanceId {
    let model = world.create(ClassName::Model).unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    let body = block(world, model, Vector3::new(0.0, 2.0, 50.0), 2.0);
    world.set_name(body, "Body").unwrap();
    set(world, player, "Character", Value::Instance(Some(model)));
    body
}

fn second_player(world: &mut World, name: &str) -> InstanceId {
    let player = world.create(ClassName::Player).unwrap();
    world.set_name(player, name).unwrap();
    world.set_parent(player, Some(world.players())).unwrap();
    player
}

fn walk_to(world: &mut World, body: InstanceId, x: f32) {
    set(
        world,
        body,
        "Position",
        Value::Vector3(Vector3::new(x, 2.0, 0.0)),
    );
}

fn counter(world: &mut World) -> InstanceId {
    let screen = world.create(ClassName::ScreenGui).unwrap();
    world.set_parent(screen, Some(world.workspace())).unwrap();
    let counter = world.create(ClassName::Counter).unwrap();
    world.set_parent(counter, Some(screen)).unwrap();
    counter
}

fn started(world: &mut World) -> (ScriptRuntime, InstanceId, InstanceId) {
    let mut runtime = script_runtime();
    runtime.step(world, 0.0);
    let player = runtime.local_player().unwrap();
    let body = character(world, player);
    (runtime, player, body)
}

#[test]
fn walking_into_a_coin_counts_it_hides_it_and_the_counter_shows_it() {
    let mut world = World::new();
    let coins: Vec<_> = (0..10).map(|i| coin(&mut world, i as f32 * 6.0)).collect();
    let counter = counter(&mut world);
    let (mut runtime, player, body) = started(&mut world);
    frames(&mut runtime, &mut world, 0.1);
    assert_eq!(
        number(&world, counter, "Total"),
        10.0,
        "all of them by default"
    );
    assert_eq!(text(&world, counter, "Text"), "Coins 0 / 10");

    walk_to(&mut world, body, 0.0);
    frames(&mut runtime, &mut world, 0.1);
    let (part, pickup) = coins[0];
    assert!(flag(&world, pickup, "IsCollected"));
    assert_eq!(number(&world, part, "Transparency"), 1.0, "hidden");
    assert_eq!(stat(&world, player, "Coins"), 1.0);
    let stats = world.find_first_child(player, pickups::STATS).unwrap();
    assert!(
        world.find_first_child(stats, "Coins").is_some(),
        "on the leaderboard"
    );
    assert_eq!(text(&world, counter, "Text"), "Coins 1 / 10");

    frames(&mut runtime, &mut world, 0.5);
    assert_eq!(
        stat(&world, player, "Coins"),
        1.0,
        "standing in it counts once"
    );

    for &(part, _) in &coins[1..] {
        let at = world
            .get(part)
            .unwrap()
            .property("Position")
            .unwrap()
            .as_vector3()
            .unwrap();
        walk_to(&mut world, body, at.x);
        frames(&mut runtime, &mut world, 0.05);
    }
    assert_eq!(stat(&world, player, "Coins"), 10.0);
    let reached = world
        .get(counter)
        .unwrap()
        .property("ReachedBy")
        .unwrap()
        .as_instance();
    assert_eq!(reached, Some(player));
    assert_eq!(text(&world, counter, "Text"), "You got them all!");
}

#[test]
fn two_players_cannot_take_one_coin_and_each_counts_their_own() {
    let mut world = World::new();
    let (_, first) = coin(&mut world, 0.0);
    let (_, second) = coin(&mut world, 12.0);
    let counter = counter(&mut world);
    let (mut runtime, me, my_body) = started(&mut world);
    let friend = second_player(&mut world, "Friend");
    let friend_body = character(&mut world, friend);
    frames(&mut runtime, &mut world, 0.05);

    // Both walk into the same coin in the same frame: one gets it.
    walk_to(&mut world, my_body, 0.0);
    walk_to(&mut world, friend_body, 0.5);
    frames(&mut runtime, &mut world, 0.05);
    assert!(flag(&world, first, "IsCollected"));
    assert_eq!(
        stat(&world, me, "Coins") + stat(&world, friend, "Coins"),
        1.0
    );

    walk_to(&mut world, my_body, 40.0);
    walk_to(&mut world, friend_body, 12.0);
    frames(&mut runtime, &mut world, 0.05);
    assert!(flag(&world, second, "IsCollected"));
    assert!(
        stat(&world, friend, "Coins") >= 1.0,
        "the second coin was theirs alone"
    );
    assert_eq!(
        stat(&world, me, "Coins") + stat(&world, friend, "Coins"),
        2.0
    );

    // All gone: whoever has the most reached it; a tie goes to the first.
    let winner = world
        .get(counter)
        .unwrap()
        .property("ReachedBy")
        .unwrap()
        .as_instance();
    let mine = stat(&world, me, "Coins");
    let theirs = stat(&world, friend, "Coins");
    let expected = if theirs > mine { friend } else { me };
    assert_eq!(winner, Some(expected));
    let other = if expected == me { friend } else { me };
    if mine > 0.0 && theirs > 0.0 {
        // Found together: worded for both (the first-game walk).
        for player in [me, friend] {
            assert_eq!(
                counter_text(&world, counter, Some(player)),
                "All 2 found together!"
            );
        }
    } else {
        assert_eq!(
            counter_text(&world, counter, Some(other)),
            format!("{} reached the goal", world.get(expected).unwrap().name())
        );
        assert_eq!(
            counter_text(&world, counter, Some(expected)),
            "You got them all!"
        );
    }

    // When reaching the goal wins the game, Win or Lose says so, not the
    // Counter as well: it keeps counting.
    let workspace = world.workspace();
    let result = world.create(ClassName::GameResult).unwrap();
    world
        .set_property(
            result,
            "WinWhen",
            Value::EnumItem(EnumItem {
                enum_name: "GameWinWhen".to_owned(),
                item: "CounterGoal".to_owned(),
            }),
        )
        .unwrap();
    world.set_parent(result, Some(workspace)).unwrap();
    assert!(counter_text(&world, counter, Some(expected)).starts_with("Coins "));
}

#[test]
fn with_a_number_the_first_player_to_reach_it_wins_and_coins_come_back() {
    let mut world = World::new();
    let (part, pickup) = coin(&mut world, 0.0);
    set(&mut world, pickup, "RespawnTime", Value::Number(1.0));
    let counter = counter(&mut world);
    assert!(
        pickups::needs_a_number(&world, counter),
        "all of them never happens"
    );
    set(
        &mut world,
        counter,
        "Goal",
        enum_item("CounterGoal", "Number"),
    );
    set(&mut world, counter, "GoalNumber", Value::Number(2.0));
    assert!(!pickups::needs_a_number(&world, counter));
    let (mut runtime, player, body) = started(&mut world);

    walk_to(&mut world, body, 0.0);
    frames(&mut runtime, &mut world, 0.1);
    assert_eq!(stat(&world, player, "Coins"), 1.0);
    assert_eq!(text(&world, counter, "Text"), "Coins 1 / 2");
    walk_to(&mut world, body, 40.0);
    frames(&mut runtime, &mut world, 0.5);
    assert!(flag(&world, pickup, "IsCollected"), "not back yet");
    frames(&mut runtime, &mut world, 0.6);
    assert!(
        !flag(&world, pickup, "IsCollected"),
        "back after RespawnTime"
    );
    assert_eq!(number(&world, part, "Transparency"), 0.0, "shown again");

    walk_to(&mut world, body, 0.0);
    frames(&mut runtime, &mut world, 0.1);
    assert_eq!(stat(&world, player, "Coins"), 2.0);
    let reached = world
        .get(counter)
        .unwrap()
        .property("ReachedBy")
        .unwrap()
        .as_instance();
    assert_eq!(reached, Some(player));
}

#[test]
fn starting_over_puts_the_coins_back_and_the_count_to_zero() {
    let mut world = World::new();
    let (part, pickup) = coin(&mut world, 0.0);
    let counter = counter(&mut world);
    let (mut runtime, player, body) = started(&mut world);
    for _ in 0..2 {
        walk_to(&mut world, body, 0.0);
        frames(&mut runtime, &mut world, 0.1);
        assert_eq!(stat(&world, player, "Coins"), 1.0);
        assert!(
            world
                .get(counter)
                .unwrap()
                .property("ReachedBy")
                .unwrap()
                .as_instance()
                .is_some()
        );
        walk_to(&mut world, body, 40.0);
        runtime.start_over(&mut world);
        frames(&mut runtime, &mut world, 0.05);
        assert!(!flag(&world, pickup, "IsCollected"));
        assert_eq!(number(&world, part, "Transparency"), 0.0);
        assert_eq!(stat(&world, player, "Coins"), 0.0);
        assert_eq!(text(&world, counter, "Text"), "Coins 0 / 1");
    }
}

#[test]
fn a_script_hears_collected_and_goal_reached_on_the_server() {
    let mut world = World::new();
    coin(&mut world, 0.0);
    let counter = counter(&mut world);
    world.set_name(counter, "Count").unwrap();
    let (mut runtime, player, body) = started(&mut world);
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    runtime.start_script(
        &mut world,
        script,
        "scripts/coins.lua",
        r#"
local coin = world.Coin
coin.Pickup.Collected:Connect(function(player)
    print("collected by", player.Name, player.leaderstats.Coins.Value)
end)
local count = world:FindFirstChildWhichIsA("Screen").Count
count.GoalReached:Connect(function(player)
    print("goal reached by", player.Name, count.Total)
end)
"#,
    );
    frames(&mut runtime, &mut world, 0.05);
    walk_to(&mut world, body, 0.0);
    frames(&mut runtime, &mut world, 0.1);
    let name = world.get(player).unwrap().name().to_owned();
    let lines: Vec<String> = runtime
        .take_output()
        .into_iter()
        .map(|line| line.text.replace('\t', " "))
        .collect();
    assert!(
        lines.contains(&format!("collected by {name} 1")),
        "{lines:?}"
    );
    assert!(
        lines.contains(&format!("goal reached by {name} 1")),
        "{lines:?}"
    );
}
