//! Advanced physics AP3b/AP3c: a Progressive Fracture broken on the server
//! looks the same on every device, players who join later included.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};
use axcenity_physics::Physics;

use crate::replication_tests::{SECONDS, frames, player, three_players};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

/// What a device has of the wall's pieces: each piece by name, whether
/// it's anchored and where it is (to a hundredth), and each weld as the
/// names of its two pieces.
type Pieces = (Vec<(String, bool, [i64; 3])>, Vec<(String, String)>);

fn pieces(world: &World) -> Pieces {
    let Some(model) = world.find_first_child(world.workspace(), "WallPieces") else {
        return (Vec::new(), Vec::new());
    };
    let name = |id: InstanceId| world.get(id).unwrap().name().to_owned();
    let mut parts = Vec::new();
    let mut welds = Vec::new();
    for &piece in world.get(model).unwrap().children() {
        let instance = world.get(piece).unwrap();
        let at = instance
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap();
        parts.push((
            name(piece),
            instance.property("Anchored") == Some(&Value::Bool(true)),
            [at.x, at.y, at.z].map(|c| (c * 100.0).round() as i64),
        ));
        for &child in instance.children() {
            let weld = world.get(child).unwrap();
            if weld.class() != ClassName::WeldConstraint {
                continue;
            }
            let part = |key| match weld.property(key) {
                Some(Value::Instance(Some(id))) => name(*id),
                _ => String::new(),
            };
            welds.push((part("Part0"), part("Part1")));
        }
    }
    parts.sort();
    welds.sort();
    (parts, welds)
}

#[test]
fn a_progressive_break_reaches_every_device_and_players_who_join_later() {
    let (mut server, mut players) = three_players();
    // A wall on a floor of its own, far from the castle.
    let folder = std::env::temp_dir().join(format!(
        "axcenity-net-progressive-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let world = &mut server.world;
    let workspace = world.workspace();
    let floor = world.create(ClassName::Part).unwrap();
    world.set_name(floor, "WallFloor").unwrap();
    set(
        world,
        floor,
        "Position",
        Value::Vector3(Vector3::new(300.0, -0.5, 0.0)),
    );
    set(
        world,
        floor,
        "Size",
        Value::Vector3(Vector3::new(40.0, 1.0, 40.0)),
    );
    set(world, floor, "Anchored", Value::Bool(true));
    world.set_parent(floor, Some(workspace)).unwrap();
    let wall = world.create(ClassName::Part).unwrap();
    world.set_name(wall, "Wall").unwrap();
    set(
        world,
        wall,
        "Position",
        Value::Vector3(Vector3::new(300.0, 4.0, 0.0)),
    );
    set(
        world,
        wall,
        "Size",
        Value::Vector3(Vector3::new(12.0, 8.0, 1.0)),
    );
    set(world, wall, "Anchored", Value::Bool(true));
    world.set_parent(wall, Some(workspace)).unwrap();
    let fracture = world.create(ClassName::Fracture).unwrap();
    set(world, fracture, "Pieces", Value::Number(48.0));
    set(
        world,
        fracture,
        "DamageMode",
        Value::EnumItem(EnumItem {
            enum_name: "FractureDamageMode".to_owned(),
            item: "Progressive".to_owned(),
        }),
    );
    world.set_parent(fracture, Some(wall)).unwrap();
    let assets = Assets::new(&folder);
    let path = axcenity_mesh_edit::generate(world, &assets, &folder, fracture).unwrap();
    set(world, fracture, "PiecesId", Value::String(path));
    let mut physics = Physics::with_assets(assets);
    physics.step(&mut server.world, SECONDS);
    frames(&mut server, &mut players, 5);
    assert!(players[0].world.contains(wall));

    let sent = |server: &crate::replication_tests::Device| -> u64 {
        server
            .network
            .stats()
            .iter()
            .filter_map(|peer| peer.loopback_bytes_sent)
            .sum()
    };
    let before = sent(&server);
    // A hit near the top corner, then a second lower down, a frame apart.
    physics.damage(
        &mut server.world,
        fracture,
        Vector3::new(305.0, 7.0, 0.5),
        900.0,
    );
    for _ in 0..3 {
        physics.step(&mut server.world, SECONDS);
        frames(&mut server, &mut players, 1);
    }
    physics.damage(
        &mut server.world,
        fracture,
        Vector3::new(296.0, 3.0, 0.5),
        900.0,
    );
    for _ in 0..3 {
        physics.step(&mut server.world, SECONDS);
        frames(&mut server, &mut players, 1);
    }
    // Anchored pieces stay put everywhere; moving ones follow the motion
    // stream, so only who is anchored and the welds are compared.
    let shape = |(parts, welds): Pieces| {
        let parts: Vec<(String, bool)> = parts
            .into_iter()
            .map(|(name, anchored, _)| (name, anchored))
            .collect();
        (parts, welds)
    };
    let anchored_at = |(parts, _): &Pieces| -> Vec<(String, [i64; 3])> {
        parts
            .iter()
            .filter(|(_, anchored, _)| *anchored)
            .map(|(name, _, at)| (name.clone(), *at))
            .collect()
    };
    let same_everywhere = |server: &crate::replication_tests::Device,
                           players: &[crate::replication_tests::Device]| {
        let expect = pieces(&server.world);
        for player in players {
            let seen = pieces(&player.world);
            assert_eq!(anchored_at(&seen), anchored_at(&expect));
            assert_eq!(shape(seen), shape(expect.clone()));
        }
        expect
    };
    let expect = same_everywhere(&server, &players);
    assert_eq!(expect.0.len(), 48, "the wall broke into its pieces");
    assert!(expect.0.iter().any(|(_, anchored, _)| *anchored));
    assert!(expect.0.iter().any(|(_, anchored, _)| !anchored));
    for player in &players {
        assert_eq!(player.world.get(wall).and_then(|wall| wall.parent()), None);
    }

    // The bottom taken away: what stood on it falls, welded.
    let model = server
        .world
        .find_first_child(server.world.workspace(), "WallPieces")
        .unwrap();
    let bottom: Vec<InstanceId> = server
        .world
        .get(model)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&piece| {
            let instance = server.world.get(piece).unwrap();
            let vector = |name| instance.property(name).and_then(Value::as_vector3).unwrap();
            // Every piece resting on the floor: physics counts one whose
            // box is within 0.15 of it (`held::TOUCH`), not only one cut
            // flush with it (until 2026-12-23 this took those within 0.05
            // and left some of the wall's supports standing, holding the
            // rest up, since physics took boxes that near as supports on
            // 2026-12-22).
            vector("Position").y - vector("Size").y / 2.0 < 0.16
        })
        .collect();
    for piece in bottom {
        server.world.destroy(piece).unwrap();
    }
    for _ in 0..3 {
        physics.step(&mut server.world, SECONDS);
        frames(&mut server, &mut players, 1);
    }
    let bytes = (sent(&server) - before) / players.len() as u64;
    println!("a 48-piece wall broken by two hits, then its bottom taken: {bytes} bytes a player");
    let expect = same_everywhere(&server, &players);
    assert!(!expect.1.is_empty(), "what fell is welded");
    assert!(expect.0.iter().all(|(_, anchored, _)| !anchored));

    // Someone joining now gets the same.
    let client = server.network.connect_loopback().unwrap();
    players.push(player(client, 104.0));
    for _ in 0..5 {
        physics.step(&mut server.world, SECONDS);
        frames(&mut server, &mut players, 1);
    }
    let expect = pieces(&server.world);
    let late = pieces(&players[3].world);
    assert_eq!(anchored_at(&late), anchored_at(&expect));
    assert_eq!(shape(late), shape(expect));
    let _ = std::fs::remove_dir_all(&folder);
}
