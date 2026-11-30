//! Terrain edits from server Scripts reach every player (scripting
//! coverage SC3): those already in the game, and those who join later.

use std::sync::Arc;

use axcenity_core::{ClassName, InstanceId, TerrainData, Value, Vector3, World};
use axcenity_script::ScriptRuntime;

use super::*;
use crate::replication_tests::{Device, castle, frames, info};
use crate::terrain_sync::{TerrainSync, chunk};

const EDITS: &str = r#"
local function edit()
    local ground = workspace.Ground
    ground:Raise(Vector3.new(0, 0, 0), 20, 6)
    ground:CutHole(Vector3.new(-40, 0, -40), 4)
    ground:SetWater(Vector3.new(40, 0, 40), 8, 30)
    ground:AddFoliage("plant:Bush", Vector3.new(10, 0, 10), { Scale = 2 })
    print("edited")
end
"#;

/// A 128-stud-square Terrain named Ground, 65 × 65 samples (2 × 2
/// chunks), flat at Y 10, as the game has it on every device.
fn add_ground(world: &mut World) -> InstanceId {
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_name(terrain, "Ground").unwrap();
    world
        .set_property(
            terrain,
            "Size",
            Value::Vector3(Vector3::new(128.0, 100.0, 128.0)),
        )
        .unwrap();
    world.set_terrain(terrain, Arc::new(TerrainData::flat(65, 65, 0.1).unwrap()));
    world.set_parent(terrain, Some(world.workspace())).unwrap();
    terrain
}

/// `axcenity-server` running `server` (after [`EDITS`]) for `before`
/// frames, then a player joining.
fn game(server: &str, before: usize) -> (Device, Vec<Device>, InstanceId) {
    let mut own = castle();
    let ground = add_ground(&mut own.world);
    let mut world = own.world;
    let mut scripts = ScriptRuntime::new();
    scripts.set_dedicated();
    scripts.start_script(
        &mut world,
        own.server_script,
        "scripts/main.server.lua",
        &format!("{EDITS}\n{server}"),
    );
    let mut network = Network::new(info()).with_discovery_port(47937);
    let link = network.host_in_memory(&mut world, &mut scripts, false);
    let mut server = Device {
        world,
        scripts,
        network,
        output: Vec::new(),
    };
    frames(&mut server, &mut [], before);

    let mut theirs = castle();
    assert_eq!(add_ground(&mut theirs.world), ground);
    let mut world = theirs.world;
    let mut scripts = ScriptRuntime::new();
    scripts.set_user_id(7.0);
    let mut network = Network::new(info());
    network.join_through(&mut world, &mut scripts, link, None);
    let player = Device {
        world,
        scripts,
        network,
        output: Vec::new(),
    };
    (server, vec![player], ground)
}

/// Whether both devices have the same landscape.
fn same_ground(a: &World, b: &World, ground: InstanceId) -> bool {
    let (a, b) = (a.terrain(ground).unwrap(), b.terrain(ground).unwrap());
    a.heights() == b.heights()
        && a.paint() == b.paint()
        && a.holes() == b.holes()
        && a.water() == b.water()
        && a.foliage() == b.foliage()
}

#[test]
fn a_server_scripts_terrain_edits_reach_a_player_in_the_game() {
    let (mut server, mut players, ground) = game(
        r#"game.Players.PlayerAdded:Connect(function()
            task.wait(0.2)
            edit()
        end)"#,
        0,
    );
    frames(&mut server, &mut players, 5);
    assert!(same_ground(&server.world, &players[0].world, ground));
    frames(&mut server, &mut players, 30);
    assert!(server.said("edited"), "{:?}", server.output);
    assert!(!same_ground(&castle_ground(), &server.world, ground));
    assert!(same_ground(&server.world, &players[0].world, ground));
    let data = players[0].world.terrain(ground).unwrap();
    assert!(data.holes().iter().any(|&hole| hole));
    assert_eq!(data.foliage().len(), 1);
}

#[test]
fn a_player_who_joins_later_gets_the_edits_made_before() {
    let (mut server, mut players, ground) = game("edit()", 3);
    assert!(server.said("edited"), "{:?}", server.output);
    assert!(!same_ground(&server.world, &players[0].world, ground));
    frames(&mut server, &mut players, 20);
    assert!(same_ground(&server.world, &players[0].world, ground));
}

/// The ground as every device loads it.
fn castle_ground() -> World {
    let mut own = castle();
    add_ground(&mut own.world);
    own.world
}

#[test]
fn each_player_gets_a_few_chunks_a_frame_each_as_it_is_when_sent() {
    let mut world = World::new();
    let ground = world.create(ClassName::Terrain).unwrap();
    // 161 × 161 samples: 5 × 5 chunks.
    world.set_terrain(ground, Arc::new(TerrainData::flat(161, 161, 0.0).unwrap()));
    world.set_parent(ground, Some(world.workspace())).unwrap();
    let every: Vec<_> = (0..5)
        .flat_map(|z| (0..5).map(move |x| (ground, x, z)))
        .collect();
    let mut sync = TerrainSync::default();
    sync.edited(&every, [1]);
    sync.joined(2, every[..3].to_vec());
    // Edited twice before it goes: sent once.
    sync.edited(&every[..1], [1, 2]);
    let first = sync.take(&world, 1);
    assert_eq!(first.len(), CHUNKS_PER_FRAME);
    assert_eq!(sync.waiting(1), 25 - CHUNKS_PER_FRAME);
    assert_eq!(sync.take(&world, 2).len(), 3);
    assert_eq!(sync.waiting(2), 0);
    // A chunk goes as it is when sent, and a Terrain that's gone isn't sent.
    world
        .terrain_mut(ground)
        .unwrap()
        .heights_mut_in(every_rect())[0] = 0.5;
    assert_eq!(chunk(&world, (ground, 0, 0)).unwrap().heights[0], 0.5);
    assert!(chunk(&world, (ground, 5, 0)).is_none());
    world.destroy(ground).unwrap();
    assert!(sync.take(&world, 1).is_empty());
    sync.retain(|peer| peer != 1);
    assert_eq!(sync.waiting(1), 0);
}

fn every_rect() -> axcenity_core::SampleRect {
    axcenity_core::SampleRect::new(0, 0, 1, 1)
}
