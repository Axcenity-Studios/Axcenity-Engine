//! Weathering stage 3 in multiplayer: a breakable floor plan's pane broken
//! on the server is broken on every device, and stays broken for a player
//! who joins later. What a plan makes is never sent; each device makes
//! its own, so the break travels as the opening's `BrokenPieces` and the
//! pieces as a Model beside it, whose MeshIds every device must be able
//! to load.

use axcenity_assets::Assets;
use axcenity_core::breakable::broken_pieces;
use axcenity_core::{ClassName, InstanceId, Value, Vector2, World};
use axcenity_physics::Physics;

use crate::replication_tests::{Device, SECONDS, frames, player, three_players};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// Gives `device` its own assets, as each computer has: what a plan cuts
/// in memory on one isn't on another.
fn own_assets(device: &mut Device, name: &str) -> Assets {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-net-breakable-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let assets = Assets::new(&folder);
    device.scripts.set_assets(assets.clone());
    assets
}

/// The window's panes on a device, by whether they're whole.
fn panes(world: &World, window: InstanceId) -> usize {
    world.get(window).map_or(0, |window| {
        window
            .children()
            .iter()
            .filter(|&&id| world.get(id).unwrap().name() == "Glass")
            .count()
    })
}

/// The pieces on a device (MeshParts in a Model in the plan), and how
/// many of them its assets can load.
fn pieces(world: &World, assets: &Assets, plan: InstanceId) -> (usize, usize) {
    let mut count = 0;
    let mut loads = 0;
    for id in world.descendants(plan) {
        let instance = world.get(id).unwrap();
        if instance.class() != ClassName::MeshPart {
            continue;
        }
        let in_model = instance
            .parent()
            .and_then(|parent| world.get(parent))
            .is_some_and(|parent| parent.class() == ClassName::Model);
        if !in_model {
            continue;
        }
        count += 1;
        if let Some(Value::String(mesh)) = instance.property("MeshId")
            && assets.model_blocking(mesh).is_some()
        {
            loads += 1;
        }
    }
    (count, loads)
}

#[test]
fn a_pane_broken_on_the_server_is_broken_on_every_device_and_for_a_late_joiner() {
    let (mut server, mut players) = three_players();
    let server_assets = own_assets(&mut server, "server");
    let mut assets: Vec<Assets> = players
        .iter_mut()
        .enumerate()
        .map(|(i, player)| own_assets(player, &format!("player{i}")))
        .collect();

    // A breakable house of one room with a two-pane window, far from the
    // castle.
    let world = &mut server.world;
    let workspace = world.workspace();
    let plan = world.create(ClassName::FloorPlan).unwrap();
    world.set_name(plan, "House").unwrap();
    world.set_parent(plan, Some(workspace)).unwrap();
    set(
        world,
        plan,
        "Position",
        Value::Vector3(axcenity_core::Vector3::new(300.0, 0.0, 0.0)),
    );
    set(world, plan, "Breakable", Value::Bool(true));
    let corners = [(0.0, 0.0), (16.0, 0.0), (16.0, 12.0), (0.0, 12.0)];
    let mut walls = Vec::new();
    for i in 0..4 {
        let wall = world.create(ClassName::PlanWall).unwrap();
        world.set_name(wall, format!("Wall{i}")).unwrap();
        world.set_parent(wall, Some(plan)).unwrap();
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        set(world, wall, "Start", Value::Vector2(Vector2::new(a.0, a.1)));
        set(world, wall, "End", Value::Vector2(Vector2::new(b.0, b.1)));
        walls.push(wall);
    }
    let window = world.create(ClassName::PlanOpening).unwrap();
    world.set_name(window, "Window").unwrap();
    world.set_parent(window, Some(plan)).unwrap();
    set(world, window, "Wall", Value::Instance(Some(walls[0])));
    set(world, window, "Offset", Value::Number(8.0));
    set(world, window, "PanesAcross", Value::Number(2.0));
    frames(&mut server, &mut players, 5);
    assert_eq!(panes(&server.world, window), 2, "the server made the panes");
    for player in &players {
        assert_eq!(panes(&player.world, window), 2, "each device makes its own");
    }

    // The server breaks one pane.
    let mut physics = Physics::with_assets(server_assets.clone());
    physics.step(&mut server.world, SECONDS);
    let pane = server
        .world
        .get(window)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| server.world.get(id).unwrap().name() == "Glass")
        .unwrap();
    let fracture = server
        .world
        .get(pane)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| server.world.get(id).unwrap().class() == ClassName::Fracture)
        .unwrap();
    assert!(physics.shatter(&mut server.world, fracture, None, 50.0));
    for _ in 0..10 {
        physics.step(&mut server.world, SECONDS);
        frames(&mut server, &mut players, 1);
    }
    let broken = broken_pieces(server.world.get(window).unwrap());
    assert_eq!(broken.len(), 1, "{broken:?}");
    let (made, loads) = pieces(&server.world, &server_assets, plan);
    assert!(made > 1 && loads == made, "{made} pieces, {loads} load");
    for (player, assets) in players.iter().zip(&assets) {
        assert_eq!(broken_pieces(player.world.get(window).unwrap()), broken);
        assert_eq!(panes(&player.world, window), 1, "one pane left everywhere");
        assert_eq!(pieces(&player.world, assets, plan), (made, made));
    }

    // The other pane breaks too: nothing left of the window that a new
    // device could cut the pieces from.
    let pane = server
        .world
        .get(window)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| server.world.get(id).unwrap().name() == "Glass")
        .unwrap();
    let fracture = server
        .world
        .get(pane)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| server.world.get(id).unwrap().class() == ClassName::Fracture)
        .unwrap();
    assert!(physics.shatter(&mut server.world, fracture, None, 50.0));
    for _ in 0..10 {
        physics.step(&mut server.world, SECONDS);
        frames(&mut server, &mut players, 1);
    }
    let broken = broken_pieces(server.world.get(window).unwrap());
    assert_eq!(broken.len(), 2, "{broken:?}");
    let (made, _) = pieces(&server.world, &server_assets, plan);
    for (player, assets) in players.iter().zip(&assets) {
        assert_eq!(panes(&player.world, window), 0);
        assert_eq!(pieces(&player.world, assets, plan), (made, made));
    }

    // A player who joins now sees the window broken, and its pieces.
    let client = server.network.connect_loopback().unwrap();
    let mut late = player(client, 104.0);
    assets.push(own_assets(&mut late, "late"));
    players.push(late);
    for _ in 0..10 {
        physics.step(&mut server.world, SECONDS);
        frames(&mut server, &mut players, 1);
    }
    let late = players.last().unwrap();
    assert_eq!(broken_pieces(late.world.get(window).unwrap()), broken);
    assert_eq!(
        panes(&late.world, window),
        0,
        "the late joiner's window is broken"
    );
    assert_eq!(
        pieces(&late.world, assets.last().unwrap(), plan),
        (made, made),
        "the late joiner can load the pieces"
    );
}
