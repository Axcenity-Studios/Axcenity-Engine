//! Tests for EA07-5: RemoteFunction questions don't pile up without bound,
//! and a server's `InvokeClient` gives up after `InvokeTimeout` or when the
//! player leaves.

use axcenity_core::{ClassName, InstanceId, Value, World};

use super::*;

fn start(runtime: &mut ScriptRuntime, world: &mut World, path: &str, source: &str) {
    let script = world.create(ClassName::Script).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    runtime.start_script(world, script, path, source);
}

/// A world with a RemoteFunction called `Ask` in SharedStorage.
fn world_with_ask() -> (World, InstanceId) {
    let mut world = World::new();
    let ask = world.create(ClassName::RemoteFunction).unwrap();
    world.set_name(ask, "Ask").unwrap();
    world
        .set_parent(ask, Some(world.replicated_storage()))
        .unwrap();
    (world, ask)
}

fn lines(runtime: &mut ScriptRuntime) -> Vec<String> {
    runtime
        .take_output()
        .into_iter()
        .map(|line| line.text.replace('\t', " "))
        .collect()
}

const ASK_ANN: &str = r#"
local ann = game.Players:WaitForChild("Ann")
print(pcall(game.SharedStorage.Ask.InvokeClient, game.SharedStorage.Ask, ann))
"#;

#[test]
fn invoke_client_gives_up_after_invoke_timeout_and_zero_waits_for_ever() {
    let (mut world, ask) = world_with_ask();
    assert_eq!(
        world.get(ask).unwrap().property("InvokeTimeout"),
        Some(&Value::Number(30.0)),
        "the default"
    );
    world
        .set_property(ask, "InvokeTimeout", Value::Number(2.0))
        .unwrap();
    let mut runtime = ScriptRuntime::new();
    runtime.add_remote_player(&mut world, "Ann", "Ann", 7.0);
    start(&mut runtime, &mut world, "scripts/ask.server.lua", ASK_ANN);
    runtime.step(&mut world, 0.0);
    assert_eq!(runtime.take_remote_messages().len(), 1, "the question");
    runtime.step(&mut world, 1.5);
    runtime.step(&mut world, 0.0);
    assert_eq!(lines(&mut runtime), Vec::<String>::new(), "still waiting");
    runtime.step(&mut world, 1.0);
    runtime.step(&mut world, 0.0);
    assert_eq!(
        lines(&mut runtime),
        ["false InvokeClient: no answer from Ann in 2 s (Ask.InvokeTimeout)"]
    );

    // 0: as before, it waits until Ann answers.
    world
        .set_property(ask, "InvokeTimeout", Value::Number(0.0))
        .unwrap();
    start(&mut runtime, &mut world, "scripts/ask2.server.lua", ASK_ANN);
    runtime.step(&mut world, 0.0);
    for _ in 0..10 {
        runtime.step(&mut world, 60.0);
    }
    assert_eq!(lines(&mut runtime), Vec::<String>::new());
}

#[test]
fn invoke_client_raises_an_error_when_the_player_leaves() {
    let (mut world, _) = world_with_ask();
    let mut runtime = ScriptRuntime::new();
    let ann = runtime.add_remote_player(&mut world, "Ann", "Ann", 7.0);
    start(&mut runtime, &mut world, "scripts/ask.server.lua", ASK_ANN);
    runtime.step(&mut world, 0.0);
    runtime.remove_player(&mut world, ann);
    assert_eq!(
        lines(&mut runtime),
        ["false InvokeClient: Ann left before answering"]
    );
}

fn question(ask: InstanceId, player: InstanceId, call: u64) -> Message {
    Message {
        to: Side::Server,
        remote: ask,
        player,
        kind: MessageKind::Invoke { call },
        args: vec![RemoteValue::Integer(call as i64)],
    }
}

#[test]
fn questions_waiting_for_on_server_invoke_are_capped_and_the_player_is_flagged() {
    let (mut world, ask) = world_with_ask();
    let mut runtime = ScriptRuntime::new();
    let ann = runtime.add_remote_player(&mut world, "Ann", "Ann", 7.0);
    let bob = runtime.add_remote_player(&mut world, "Bob", "Bob", 8.0);
    let extra = 8;
    let sent = MAX_UNANSWERED as u64 + extra;
    runtime.receive_remote_messages((0..sent).map(|call| question(ask, ann, call)).collect());
    runtime.receive_remote_messages(vec![question(ask, bob, 0)]);
    runtime.step(&mut world, 0.0);

    // The oldest are answered with an error, so Ann's device stops waiting.
    let refused = runtime.take_remote_messages();
    assert_eq!(refused.len() as u64, extra, "{refused:?}");
    for (call, message) in refused.iter().enumerate() {
        assert_eq!(message.to, Side::Client);
        assert_eq!(message.player, ann);
        let MessageKind::Reply {
            call: answered,
            error: Some(error),
        } = &message.kind
        else {
            panic!("{message:?}");
        };
        assert_eq!(*answered, call as u64);
        assert_eq!(
            error,
            "Ask has no OnServerInvoke, and 32 questions were already waiting for it"
        );
    }
    assert_eq!(runtime.take_remote_flags(), [ann], "once, and not Bob");
    // More the next frame: not flagged again within the second.
    runtime.receive_remote_messages(vec![question(ask, ann, sent)]);
    runtime.step(&mut world, 0.1);
    assert_eq!(runtime.take_remote_messages().len(), 1);
    assert_eq!(runtime.take_remote_flags(), []);

    // Once it's set, the 32 kept (the newest) and Bob's are answered.
    start(
        &mut runtime,
        &mut world,
        "scripts/answer.server.lua",
        "game.SharedStorage.Ask.OnServerInvoke = function(player, n) return n end",
    );
    runtime.step(&mut world, 0.0);
    let answers = runtime.take_remote_messages();
    let mut calls: Vec<(String, u64)> = answers
        .iter()
        .map(|message| {
            let MessageKind::Reply { call, error: None } = message.kind else {
                panic!("{message:?}");
            };
            (world.get(message.player).unwrap().name().to_owned(), call)
        })
        .collect();
    calls.sort();
    let mut expected: Vec<(String, u64)> = (extra + 1..=sent)
        .map(|call| ("Ann".to_owned(), call))
        .collect();
    expected.push(("Bob".to_owned(), 0));
    assert_eq!(calls, expected);
}

#[test]
fn a_leaving_players_waiting_questions_are_dropped() {
    let (mut world, ask) = world_with_ask();
    let mut runtime = ScriptRuntime::new();
    let ann = runtime.add_remote_player(&mut world, "Ann", "Ann", 7.0);
    runtime.receive_remote_messages((0..3).map(|call| question(ask, ann, call)).collect());
    runtime.step(&mut world, 0.0);
    runtime.remove_player(&mut world, ann);
    start(
        &mut runtime,
        &mut world,
        "scripts/answer.server.lua",
        "game.SharedStorage.Ask.OnServerInvoke = function(player, n) print('answered', n) return n end",
    );
    runtime.step(&mut world, 0.0);
    assert_eq!(lines(&mut runtime), Vec::<String>::new());
    assert_eq!(runtime.take_remote_messages(), []);
}
