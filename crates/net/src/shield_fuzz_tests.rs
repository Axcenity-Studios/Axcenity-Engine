//! Shield Phase 4: damaged messages from a modified client, through a
//! hosted game end to end. `decode_fuzz_tests` checks each decoder alone;
//! here every kind of message a device sends goes, changed at random,
//! through the host's budgets, Shield's event schemas and cooldowns, the
//! game's Scripts, the ledger and the movement checks, as a real one
//! would. The host must never panic, must keep serving an honest player,
//! and must keep its evidence within the policy's bounds.
//!
//! Seeded, so a failure repeats. `AXCENITY_FUZZ_ROUNDS` scales it (a
//! fiftieth of it is sent here, since each takes part of a frame).

use axcenity_core::Value;

use crate::decode_fuzz_tests::{Rng, motion, mutate, rounds};
use crate::handshake::Message;
use crate::multiplayer_tests::{game, policy};
use crate::ownership::Owned;
use crate::predict::{Move, moves_to_bytes};
use crate::replication_tests::{Device, frames};
use crate::wire::{WireArg, WireKind, WireMessage};

/// A game that believes its NetworkEvents, as Phase 2c's forger found.
const TRUSTING: &str = r#"
game.Players.PlayerAdded:Connect(function(player)
    player:SetAttribute("Coins", 0)
end)
game.ReplicatedStorage.Shout.OnServerEvent:Connect(function(player, what, amount)
    if type(amount) == "number" then
        player:SetAttribute("Coins", (player:GetAttribute("Coins") or 0) + amount)
    end
    workspace:SetAttribute("Heard", (workspace:GetAttribute("Heard") or 0) + 1)
end)
game.ReplicatedStorage.Ask.OnServerInvoke = function(player, x)
    return x
end
"#;

/// Basic never kicks, so the damage keeps coming; everything else Shield
/// checks is on.
fn hostile_policy(server_moves: bool) -> axcenity_shield::Policy {
    policy(&format!(
        r#"{{ "format_version": 1, "profile": "Basic",
            "events": {{ "SharedStorage.Shout": {{
                "args": [ {{ "type": "string", "max_length": 16 }}, {{ "type": "number", "min": 0, "max": 10 }} ],
                "cooldown_seconds": 0.05 }} }},
            "ledger": {{ "currencies": {{ "Coins": {{ "max_gain_per_minute": 600, "max": 100000 }} }} }},
            "evidence": {{ "keep_events": 500 }},
            "requirements": {{ "server_moved_characters": {server_moves} }} }}"#
    ))
}

/// What a device sends the server, one of each kind.
fn samples(server: &Device) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
    let world = &server.world;
    let storage = world.replicated_storage();
    let shout = world.find_first_child(storage, "Shout").unwrap().to_bits();
    let ask = world.find_first_child(storage, "Ask").unwrap().to_bits();
    let remote = |remote, kind, args| {
        Message::Remote {
            message: WireMessage {
                remote,
                player: 0,
                kind,
                args,
            },
        }
        .to_bytes()
    };
    let reliable = vec![
        remote(
            shout,
            WireKind::Event,
            vec![WireArg::String(b"coins".to_vec()), WireArg::Number(5.0)],
        ),
        remote(
            ask,
            WireKind::Invoke { call: 1 },
            vec![WireArg::Number(1.0)],
        ),
        remote(shout, WireKind::Activate, vec![]),
        Message::Chat {
            text: "hello".to_owned(),
        }
        .to_bytes(),
        Message::Console {
            line: "give 5".to_owned(),
        }
        .to_bytes(),
        Message::StreamAround {
            request: 1,
            position: [0.0, 5.0, 0.0],
        }
        .to_bytes(),
    ];
    let owned = Owned {
        motion: motion(),
        running: true,
        seat: Some(42),
        pushes: vec![(7, [3.0, -1.5])],
    };
    let moves: Vec<Move> = (0..4)
        .map(|seq| Move {
            seq,
            seconds: 1.0 / 60.0,
            yaw: 0.25 * seq as f32,
            keys: 0b101,
            stick: Some([0.5, -0.5]),
        })
        .collect();
    let unreliable = vec![owned.to_bytes(), moves_to_bytes(&moves)];
    (reliable, unreliable)
}

fn attribute(device: &Device, id: axcenity_core::InstanceId, name: &str) -> Option<f64> {
    device
        .world
        .get(id)?
        .attribute(name)
        .and_then(Value::as_number)
}

/// The Players in the server's world.
fn players_in(server: &Device) -> Vec<axcenity_core::InstanceId> {
    server
        .world
        .get(server.world.players())
        .unwrap()
        .children()
        .to_vec()
}

fn heard(server: &Device) -> f64 {
    attribute(server, server.world.workspace(), "Heard").unwrap_or(0.0)
}

fn hosted_game_survives_damaged_messages(seed: u64, server_moves: bool) {
    // The honest player first, the modified client second.
    let (mut server, mut players) = game(TRUSTING, "", &[1.0, 2.0], None);
    server
        .network
        .set_shield_policy(hostile_policy(server_moves));
    frames(&mut server, &mut players, 10);
    let (reliable, unreliable) = samples(&server);
    let mut rng = Rng(seed);
    let sends = (rounds() / 50).max(200);
    for round in 0..sends {
        let attacker = &mut players[1].network;
        if rng.below(4) == 0 {
            let sample = &unreliable[round % unreliable.len()];
            attacker.send_raw(mutate(&mut rng, sample));
        } else {
            let sample = &reliable[round % reliable.len()];
            attacker.send_raw_reliable(mutate(&mut rng, sample));
        }
        if round % 10 == 9 {
            frames(&mut server, &mut players, 1);
        }
    }
    frames(&mut server, &mut players, 30);
    // The host kept going, and kept serving the honest player.
    assert!(players[0].network.is_joined(), "{:?}", server.output);
    assert_eq!(players_in(&server).len(), 2, "{:?}", server.output);
    let before = heard(&server);
    let honest = &mut players[0];
    honest
        .scripts
        .run_console_lua(
            &mut honest.world,
            r#"game.ReplicatedStorage.Shout:FireServer("coins", 1)"#,
        )
        .unwrap();
    frames(&mut server, &mut players, 10);
    assert!(heard(&server) > before, "the honest player is still heard");
    // The damage was noticed, and the evidence stays within its bounds.
    let shield = server.network.shield();
    assert!(server.network.flag_count() > 0);
    // Some got as far as the game's schema, and were refused there.
    assert!(
        shield
            .evidence()
            .recent()
            .any(|event| event.rule.name == "net.event.schema")
    );
    assert!(
        shield.evidence().len() <= 500,
        "{}",
        shield.evidence().len()
    );
    // No forged gain got past the ledger.
    let coins = players_in(&server)
        .into_iter()
        .filter_map(|player| attribute(&server, player, "Coins"))
        .fold(0.0, f64::max);
    assert!(coins <= 100_000.0, "{coins}");
}

#[test]
fn a_hosted_game_survives_damaged_messages_from_a_modified_client() {
    hosted_game_survives_damaged_messages(0x5eed_4001, false);
}

#[test]
fn a_hosted_game_that_moves_characters_survives_damaged_moves_too() {
    hosted_game_survives_damaged_messages(0x5eed_4002, true);
}
