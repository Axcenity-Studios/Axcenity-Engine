//! Shield Phase 8's tests, written before `ShieldService`: server Scripts
//! queue exceptions and orders for the host, read each player's standing
//! as the host shares it, pause in `ValidateHit` until the host judges the
//! hit, and hear `PlayerFlagged` and `ActionTaken`. ClientScripts can't
//! reach any of it, and nothing in it lowers protection.

use axcenity_core::{ClassName, InstanceId, Vector3, World};

use super::*;

fn start(runtime: &mut ScriptRuntime, world: &mut World, path: &str, source: &str) {
    let (class, service) = if path.ends_with(".client.lua") {
        (ClassName::LocalScript, world.starter_player_scripts())
    } else {
        (ClassName::Script, world.server_script_service())
    };
    let script = world.create(class).unwrap();
    world.set_parent(script, Some(service)).unwrap();
    runtime.start_script(world, script, path, source);
}

fn lines(runtime: &mut ScriptRuntime) -> Vec<String> {
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Print => line.text,
            OutputKind::Error => format!("error: {}", line.text),
            OutputKind::Warning => format!("warning: {}", line.text),
        })
        .collect()
}

/// A world with a Player called `Mallory` and a Part called `Target`.
fn world_with_player() -> (World, InstanceId, InstanceId) {
    let mut world = World::new();
    let player = world.create(ClassName::Player).unwrap();
    world.set_name(player, "Mallory").unwrap();
    world.set_parent(player, Some(world.players())).unwrap();
    let target = world.create(ClassName::Part).unwrap();
    world.set_name(target, "Target").unwrap();
    world.set_parent(target, Some(world.workspace())).unwrap();
    (world, player, target)
}

#[test]
fn a_server_script_queues_exceptions_and_orders_for_the_host() {
    let (mut world, player, _) = world_with_player();
    let mut runtime = ScriptRuntime::new();
    assert!(!runtime.uses_shield(), "nothing asked for it yet");
    start(
        &mut runtime,
        &mut world,
        "scripts/Rules.server.lua",
        r#"
        local Shield = game:GetService("ShieldService")
        local mallory = game:GetService("Players").Mallory
        Shield:AllowMovement(mallory, { Speed = 40, Fly = true }, 3)
        Shield:AllowMovement(mallory, { ThroughWalls = true }, 1.5)
        Shield:ExpectTeleport(mallory, 2)
        Shield:AllowGain(mallory, "Coins", 100, 5)
        Shield:Warn(mallory, "Stay inside the arena.")
        Shield:Restrict(mallory, "Movement", 30, "left the arena")
        Shield:Restrict(mallory, "Network", 10, "spammed the shop")
        Shield:Kick(mallory, "griefed spawn")
        Shield:Ban(mallory, "used a duplication exploit", 2)
        Shield:Ban(mallory, "used a duplication exploit again")
        print("queued")
        "#,
    );
    assert_eq!(lines(&mut runtime), ["queued"]);
    assert!(runtime.uses_shield());
    assert_eq!(
        runtime.take_shield_requests(),
        [
            ShieldRequest::AllowMovement {
                player,
                speed: Some(40.0),
                fly: true,
                through_walls: false,
                seconds: 3.0,
            },
            ShieldRequest::AllowMovement {
                player,
                speed: None,
                fly: false,
                through_walls: true,
                seconds: 1.5,
            },
            ShieldRequest::ExpectTeleport {
                player,
                seconds: 2.0
            },
            ShieldRequest::AllowGain {
                player,
                currency: "Coins".to_owned(),
                amount: 100.0,
                seconds: 5.0,
            },
            ShieldRequest::Warn {
                player,
                message: "Stay inside the arena.".to_owned(),
            },
            ShieldRequest::Restrict {
                player,
                category: ShieldCategory::Movement,
                seconds: 30.0,
                reason: "left the arena".to_owned(),
            },
            ShieldRequest::Restrict {
                player,
                category: ShieldCategory::Network,
                seconds: 10.0,
                reason: "spammed the shop".to_owned(),
            },
            ShieldRequest::Kick {
                player,
                reason: "griefed spawn".to_owned(),
            },
            ShieldRequest::Ban {
                player,
                reason: "used a duplication exploit".to_owned(),
                days: Some(2.0),
            },
            ShieldRequest::Ban {
                player,
                reason: "used a duplication exploit again".to_owned(),
                days: None,
            },
        ]
    );
    assert!(runtime.take_shield_requests().is_empty(), "taken once");
}

#[test]
fn wrong_arguments_are_errors_that_say_what_to_pass() {
    let (mut world, _, target) = world_with_player();
    let mut runtime = ScriptRuntime::new();
    let _ = target;
    start(
        &mut runtime,
        &mut world,
        "scripts/Wrong.server.lua",
        r#"
        local Shield = game:GetService("ShieldService")
        local mallory = game:GetService("Players").Mallory
        local part = workspace.Target
        local function try(f, ...)
            local ok, err = pcall(f, Shield, ...)
            print(ok, err)
        end
        try(Shield.Kick, part, "no")
        try(Shield.Kick, mallory, "")
        try(Shield.AllowMovement, mallory, { Sped = 3 }, 1)
        try(Shield.AllowMovement, mallory, { Speed = -1 }, 1)
        try(Shield.AllowMovement, mallory, {}, 1)
        try(Shield.AllowMovement, mallory, { Fly = true }, 0)
        try(Shield.Restrict, mallory, "Protocol", 10, "why")
        try(Shield.Ban, mallory, "why", 0)
        try(Shield.AllowGain, mallory, "Coins", 0 / 0, 5)
        "#,
    );
    let out = lines(&mut runtime);
    assert_eq!(out.len(), 9, "{out:?}");
    assert!(out.iter().all(|line| line.starts_with("false")), "{out:?}");
    let says = [
        "a Player",
        "reason",
        "Sped",
        "Speed",
        "Speed, Fly or ThroughWalls",
        "seconds",
        "\"Movement\" or \"Network\"",
        "days",
        "amount",
    ];
    for (line, word) in out.iter().zip(says) {
        assert!(line.contains(word), "{word}: {line}");
    }
    assert!(runtime.take_shield_requests().is_empty());
}

#[test]
fn a_client_script_cannot_reach_shield_service() {
    let (mut world, _, _) = world_with_player();
    let mut runtime = ScriptRuntime::new();
    start(
        &mut runtime,
        &mut world,
        "scripts/Sneaky.client.lua",
        r#"
        print(pcall(function() return game:GetService("ShieldService") end))
        print(pcall(function() return game.ShieldService end))
        print(pcall(function() return game:FindService("ShieldService") end))
        "#,
    );
    let out = lines(&mut runtime);
    assert!(out[0].starts_with("false"), "{out:?}");
    assert!(
        out[0].contains("ShieldService only works in a Script"),
        "{out:?}"
    );
    assert!(out[1].starts_with("false"), "{out:?}");
    assert!(out[2].starts_with("false"), "{out:?}");
    assert!(runtime.take_shield_requests().is_empty());
    assert!(!runtime.uses_shield());
}

#[test]
fn nothing_in_shield_service_lowers_protection() {
    let (mut world, _, _) = world_with_player();
    let mut runtime = ScriptRuntime::new();
    start(
        &mut runtime,
        &mut world,
        "scripts/Lower.server.lua",
        r#"
        local Shield = game:GetService("ShieldService")
        for _, name in { "Unban", "LiftBan", "Disable", "SetPolicy", "ClearEvidence",
                         "Unrestrict", "SetEnabled" } do
            print(name, pcall(function() return Shield[name] end))
        end
        print(pcall(function() Shield.Enabled = false end))
        print(pcall(function() Shield.Kick = nil end))
        "#,
    );
    let out = lines(&mut runtime);
    assert_eq!(out.len(), 9, "{out:?}");
    for line in &out {
        assert!(line.contains("false"), "{line}");
    }
    assert!(out[0].contains("ShieldService has no Unban"), "{out:?}");
}

#[test]
fn a_script_reads_each_players_standing_as_the_host_shares_it() {
    let (mut world, player, _) = world_with_player();
    let mut runtime = ScriptRuntime::new();
    start(
        &mut runtime,
        &mut world,
        "scripts/Read.server.lua",
        r#"
        local Shield = game:GetService("ShieldService")
        local mallory = game:GetService("Players").Mallory
        print(Shield:GetRiskScore(mallory), #Shield:GetEvidence(mallory),
            Shield:IsRestricted(mallory, "Movement"))
        "#,
    );
    assert_eq!(lines(&mut runtime), ["0\t0\tfalse"]);
    runtime.set_shield_standing(vec![(
        player,
        ShieldStanding {
            score: 2.5,
            restricted_movement: true,
            restricted_network: false,
            evidence: vec![ShieldEvidence {
                rule: "net.movement.speed".to_owned(),
                category: "Movement".to_owned(),
                severity: "Medium".to_owned(),
                confidence: "Medium".to_owned(),
                reason: "moved its character faster than it can go".to_owned(),
                outcome: "Reported".to_owned(),
                time: 12.5,
            }],
        },
    )]);
    start(
        &mut runtime,
        &mut world,
        "scripts/Read2.server.lua",
        r#"
        local Shield = game:GetService("ShieldService")
        local mallory = game:GetService("Players").Mallory
        local events = Shield:GetEvidence(mallory)
        print(Shield:GetRiskScore(mallory), #events, Shield:IsRestricted(mallory, "Movement"),
            Shield:IsRestricted(mallory, "Network"))
        print(events[1].Rule, events[1].Category, events[1].Severity, events[1].Time)
        -- A copy: changing it changes nothing Shield holds.
        events[1].Rule = "nothing"
        print(Shield:GetEvidence(mallory)[1].Rule)
        "#,
    );
    assert_eq!(
        lines(&mut runtime),
        [
            "2.5\t1\ttrue\tfalse",
            "net.movement.speed\tMovement\tMedium\t12.5",
            "net.movement.speed"
        ]
    );
}

#[test]
fn validate_hit_pauses_the_script_until_the_host_judges_it() {
    let (mut world, player, target) = world_with_player();
    let mut runtime = ScriptRuntime::new();
    start(
        &mut runtime,
        &mut world,
        "scripts/Hits.server.lua",
        r#"
        local Shield = game:GetService("ShieldService")
        local mallory = game:GetService("Players").Mallory
        task.spawn(function()
            print("judged", Shield:ValidateHit(mallory, workspace.Target, Vector3.new(1, 2, 3), 50))
        end)
        print("waiting")
        "#,
    );
    assert_eq!(lines(&mut runtime), ["waiting"]);
    let requests = runtime.take_shield_requests();
    let [
        ShieldRequest::ValidateHit {
            call,
            shooter,
            target: hit_target,
            hit,
            max_range,
        },
    ] = requests.as_slice()
    else {
        panic!("{requests:?}")
    };
    assert_eq!((*shooter, *hit_target), (player, target));
    assert_eq!(*hit, Vector3::new(1.0, 2.0, 3.0));
    assert_eq!(*max_range, Some(50.0));
    runtime.finish_hit_check(&mut world, *call, false);
    assert_eq!(lines(&mut runtime), ["judged\tfalse"]);
    // An answer for a call nobody waits on does nothing.
    runtime.finish_hit_check(&mut world, *call, true);
    assert!(lines(&mut runtime).is_empty());
}

#[test]
fn flags_and_actions_fire_shield_service_signals() {
    let (mut world, player, _) = world_with_player();
    let mut runtime = ScriptRuntime::new();
    start(
        &mut runtime,
        &mut world,
        "scripts/Watch.server.lua",
        r#"
        local Shield = game:GetService("ShieldService")
        Shield.PlayerFlagged:Connect(function(player, reason, rule)
            print("flagged", player.Name, reason, rule)
        end)
        Shield.ActionTaken:Connect(function(player, action, reason, decidedBy)
            print("action", player.Name, action, reason, decidedBy)
        end)
        game:GetService("Players").PlayerFlagged:Connect(function(player, reason)
            print("players", player.Name, reason)
        end)
        "#,
    );
    runtime.fire_player_flagged(
        &mut world,
        player,
        "moved its character faster than it can go",
        "net.movement.speed",
    );
    runtime.fire_shield_action(
        &mut world,
        player,
        "kick",
        "moved its character faster than it can go",
        "enforcement.kick_after_flags",
    );
    let mut out = lines(&mut runtime);
    out.sort();
    assert_eq!(
        out,
        [
            "action\tMallory\tkick\tmoved its character faster than it can go\tenforcement.kick_after_flags",
            "flagged\tMallory\tmoved its character faster than it can go\tnet.movement.speed",
            "players\tMallory\tmoved its character faster than it can go",
        ]
    );
}
