//! Engineering audit EA07-14: a burst of changes bigger than a channel
//! holds goes in parts that wait for room, a big world's join snapshot
//! goes in parts, and a world too big to send refuses the player with a
//! reason, instead of renet dropping everyone.

use axcenity_core::{ClassName, Value};
use axcenity_script::ScriptRuntime;

use super::*;
use crate::replicate::Op;
use crate::replication_tests::{Device, castle, frames, info};

/// A dedicated server with the castle and `parts` Parts named `P1`...,
/// each with `attribute` as its attribute `Note`, running `source`.
fn server_with(parts: usize, attribute: &str, source: &str) -> (Device, Client) {
    let crate::replication_tests::Castle {
        mut world,
        server_script,
        ..
    } = castle();
    for n in 1..=parts {
        let part = world.create(ClassName::Part).unwrap();
        world.set_name(part, format!("P{n}")).unwrap();
        world
            .set_attribute(part, "Note", Some(Value::String(attribute.to_owned())))
            .unwrap();
        world.set_parent(part, Some(world.workspace())).unwrap();
    }
    let mut scripts = ScriptRuntime::new();
    scripts.set_dedicated();
    scripts.start_script(&mut world, server_script, "scripts/main.server.lua", source);
    let mut network = Network::new(info()).with_discovery_port(47941);
    let client = network.host_in_memory(&mut world, &mut scripts, false);
    let device = Device {
        world,
        scripts,
        network,
        output: Vec::new(),
    };
    (device, client)
}

#[test]
fn a_script_changing_100_000_properties_at_once_keeps_both_players_and_they_catch_up_in_2_seconds()
{
    // 2,000 parts with 50 attributes each, set in one frame when asked.
    let (mut server, first) = server_with(
        2_000,
        "",
        r#"
task.delay(1, function()
    for _, part in game.Workspace:GetChildren() do
        if part:IsA("Part") and part.Name ~= "Gate" then
            for n = 1, 50 do
                part:SetAttribute("A" .. n, string.rep("-", 30) .. "value number " .. n .. " of " .. part.Name)
            end
        end
    end
    print("changed")
end)
"#,
    );
    let mut players = vec![crate::replication_tests::player(first, 101.0)];
    frames(&mut server, &mut players, 5);
    let second = server.network.connect_loopback().unwrap();
    players.push(crate::replication_tests::player(second, 102.0));
    frames(&mut server, &mut players, 30);
    assert!(players.iter().all(|player| player.network.is_joined()));

    while !server.said("changed") {
        frames(&mut server, &mut players, 1);
    }
    let mut frames_taken = 0;
    let last = server
        .world
        .find_first_child(server.world.workspace(), "P2000")
        .unwrap();
    let caught_up = |players: &[Device]| {
        players.iter().all(|player| {
            player
                .world
                .get(last)
                .and_then(|part| part.attribute("A50").cloned())
                == Some(Value::String(format!(
                    "{}value number 50 of P2000",
                    "-".repeat(30)
                )))
        })
    };
    while !caught_up(&players) && frames_taken < 240 {
        frames(&mut server, &mut players, 1);
        frames_taken += 1;
    }
    assert!(
        players.iter().all(|player| player.network.is_joined()),
        "nobody was dropped: {:?}",
        players[0].output
    );
    assert!(caught_up(&players), "every replica caught up");
    assert!(frames_taken <= 120, "caught up in {frames_taken} frames");
    // Every replica has every attribute the server has.
    for player in &players {
        let parts = server
            .world
            .get(server.world.workspace())
            .unwrap()
            .children()
            .to_vec();
        for part in parts {
            let Some(theirs) = player.world.get(part) else {
                continue;
            };
            let ours = server.world.get(part).unwrap();
            assert_eq!(theirs.attributes(), ours.attributes());
        }
    }
}

#[test]
fn a_60_000_part_world_over_the_channel_is_joined_in_parts() {
    // 60,000 parts with 100 bytes each: a snapshot of about 9 MB.
    let note = "x".repeat(100);
    let (mut server, first) = server_with(60_000, &note, "");
    let mut players = vec![crate::replication_tests::player(first, 101.0)];
    let workspace = server.world.workspace();
    let all = server.world.get(workspace).unwrap().children().len();
    let has = |player: &Device| player.world.get(workspace).unwrap().children().len();
    // The castle the device loaded has only the Gate until the snapshot
    // comes, whole.
    let mut frames_taken = 0;
    while has(&players[0]) == 1 {
        assert!(frames_taken < 600, "{:?}", players[0].output);
        frames(&mut server, &mut players, 1);
        frames_taken += 1;
    }
    assert_eq!(has(&players[0]), all, "the whole world at once");
    assert!(players[0].network.is_joined());
    let replica = &players[0].world;
    let last = server.world.find_first_child(workspace, "P60000").unwrap();
    assert_eq!(
        replica.get(last).unwrap().attribute("Note"),
        Some(&Value::String(note))
    );
    assert!(
        players[0].said("Joined \"Castle\" as Player."),
        "{:?}",
        players[0].output
    );
}

#[test]
fn a_world_too_big_to_send_refuses_the_player_with_a_reason() {
    // 1,000 parts with 50 KB each: a snapshot over the 48 MB most.
    let note = "x".repeat(50 * 1024);
    let (mut server, first) = server_with(1_000, &note, "");
    let mut players = vec![crate::replication_tests::player(first, 101.0)];
    frames(&mut server, &mut players, 30);
    assert!(
        players[0].output.iter().any(|line| line
            == "warning: This game's world is too big to send (48.9 MB). Its maker can turn on StreamingEnabled."),
        "{:?}",
        players[0].output
    );
}

#[test]
fn an_update_splits_into_parts_in_order_with_the_rest_on_the_last() {
    use crate::replicate::{Update, WireAnimator};
    let ops: Vec<Op> = (1..=1000).map(|id| Op::Destroy { id }).collect();
    let update = Update {
        ops: ops.clone(),
        time: 2.5,
        animators: vec![WireAnimator {
            id: 7,
            ..WireAnimator::default()
        }],
        streamed_in: vec![9],
        ..Update::default()
    };
    // Each Destroy is 2 or 3 bytes in postcard.
    let parts = update.clone().split(300);
    assert!(parts.len() > 5, "{} parts", parts.len());
    let joined: Vec<Op> = parts.iter().flat_map(|part| part.ops.clone()).collect();
    assert_eq!(joined, ops);
    for part in &parts {
        assert_eq!(part.time, 2.5);
        assert!(postcard::to_stdvec(&part.ops).unwrap().len() <= 302);
    }
    let (last, rest) = parts.split_last().unwrap();
    assert_eq!(last.animators.len(), 1);
    assert_eq!(last.streamed_in, [9]);
    assert!(
        rest.iter()
            .all(|part| part.animators.is_empty() && part.streamed_in.is_empty())
    );
    // Small enough: one part, the same update.
    assert_eq!(update.clone().split(usize::MAX), [update]);
}

#[test]
fn a_reference_to_an_instance_in_a_later_part_is_set_once_it_arrives() {
    use crate::replicate::{Replicator, apply};
    let mut world = axcenity_core::World::new();
    let workspace = world.workspace();
    // The ObjectValue comes first; the Part it names comes after 300
    // folders, so in a later part.
    let pointer = world.create(ClassName::ObjectValue).unwrap();
    world.set_parent(pointer, Some(workspace)).unwrap();
    for n in 0..300 {
        let folder = world.create(ClassName::Folder).unwrap();
        world.set_name(folder, format!("Folder{n}")).unwrap();
        world.set_parent(folder, Some(workspace)).unwrap();
    }
    let target = world.create(ClassName::Part).unwrap();
    world.set_parent(target, Some(workspace)).unwrap();
    world
        .set_property(pointer, "Value", Value::Instance(Some(target)))
        .unwrap();

    let mut replicator = Replicator::default();
    replicator.frame(&world);
    let parts = replicator.snapshot(&world).split(2_000);
    assert!(parts.len() > 2, "{} parts", parts.len());
    let mut device = world.empty_replica();
    for part in &parts {
        apply(&mut device, part);
    }
    assert_eq!(
        device.get(pointer).unwrap().property("Value"),
        Some(&Value::Instance(Some(target)))
    );
    assert!(device.contains(target));
}
