//! The one loaded game shared by every room: each room's thread holds the
//! template through its `Arc`, and a room's world shares the template's
//! big read-only data (Terrain heights and paint, the asset caches)
//! instead of copying it.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use axcenity_assets::Assets;
use axcenity_core::ClassName;
use axcenity_net::rooms::{RoomRules, Router, RouterEvent, RouterSettings, ServerMode};

use super::rooms::*;
use super::template::{RoomStart, WorldTemplate, from_project};

fn part_template() -> WorldTemplate {
    let folder = format!("{}/../samples/projects/part", env!("CARGO_MANIFEST_DIR"));
    let project = axcenity_project::load(std::path::Path::new(&folder)).unwrap();
    let start = project.manifest.start_level.clone();
    let mut world = project.world.clone();
    axcenity_core::data_layers::start(&mut world);
    from_project(
        &project.folder,
        &project.scripts,
        project.input_map.clone(),
        world,
        BTreeMap::from([(start.clone(), project.world.clone())]),
        start,
        Assets::new(&project.folder),
    )
}

fn terrains(world: &axcenity_core::World) -> Vec<axcenity_core::InstanceId> {
    world
        .descendants_iter(world.workspace())
        .filter(|&id| world.get(id).map(|i| i.class()) == Some(ClassName::Terrain))
        .collect()
}

#[test]
fn a_rooms_world_shares_the_templates_terrain_and_asset_caches() {
    let template = part_template();
    let ground = terrains(&template.world);
    assert!(!ground.is_empty(), "the part sample has a Terrain");
    let rooms: Vec<_> = (0..3)
        .map(|n| {
            template.sim(&RoomStart {
                id: Some(format!("room-{n}")),
                template: None,
            })
        })
        .collect();
    for room in &rooms {
        for &terrain in &ground {
            let theirs = room.world.terrain(terrain).unwrap();
            let ours = template.world.terrain(terrain).unwrap();
            assert!(Arc::ptr_eq(theirs, ours), "the heights aren't copied");
        }
        assert!(room.assets.same_as(&template.assets));
    }
    // Each room is its own world: a change in one is in no other.
    let workspace = rooms[0].world.workspace();
    let room_id = |n: usize| {
        rooms[n]
            .world
            .get(workspace)
            .unwrap()
            .attribute("RoomId")
            .cloned()
    };
    assert_eq!(
        room_id(0),
        Some(axcenity_core::Value::String("room-0".to_owned()))
    );
    assert_eq!(
        room_id(2),
        Some(axcenity_core::Value::String("room-2".to_owned()))
    );
    assert!(
        template
            .world
            .get(workspace)
            .unwrap()
            .attribute("RoomId")
            .is_none()
    );
}

#[test]
fn every_open_room_holds_the_template_and_lets_go_when_it_closes() {
    let template = Arc::new(part_template());
    let rules = RoomRules {
        mode: ServerMode::Instanced,
        max_rooms: 4,
        players_per_room: 2,
        idle_timeout: Duration::from_secs(30),
        players_change_rooms: false,
    };
    let mut router = Router::new(RouterSettings {
        game: axcenity_net::GameInfo {
            name: "Hello Part".to_owned(),
            version: "1.0".to_owned(),
        },
        port: None,
        password: None,
        certificate: None,
        turn_away: axcenity_net::TurnAway::default(),
        rules,
    })
    .unwrap();
    let (reports, _from_rooms) = mpsc::channel();
    let shared = Shared::for_tests(template.clone(), reports);
    assert_eq!(Arc::strong_count(&template), 2);
    let mut threads = Vec::new();
    for n in 1..=3 {
        router.create_room(None).unwrap();
        for new in router.take_new_rooms() {
            threads.push(spawn_for_tests(&shared, new));
        }
        assert_eq!(Arc::strong_count(&template), 2 + n);
    }
    // Closing the rooms stops their threads, which let the template go.
    router.close_all();
    let until = Instant::now() + Duration::from_secs(30);
    let mut closed = 0;
    while closed < 3 {
        assert!(Instant::now() < until, "the rooms never closed");
        router.update(Duration::from_millis(5));
        closed += router
            .take_events()
            .iter()
            .filter(|event| matches!(event, RouterEvent::Closed(_)))
            .count();
        std::thread::sleep(Duration::from_millis(5));
    }
    for thread in threads {
        thread.join().unwrap();
    }
    drop(shared);
    assert_eq!(Arc::strong_count(&template), 1);
}

#[test]
fn a_servers_rooms_share_the_games_hub_under_their_own_names() {
    let mut template = part_template();
    template.hub_name = "eu-1".to_owned();
    let super::template::HubLink::Own(hub) = &template.hub else {
        panic!("a server runs its own hub unless told to join another");
    };
    let hub = hub.clone();
    let rooms: Vec<_> = (0..2)
        .map(|n| {
            template.sim(&RoomStart {
                id: Some(format!("room-{n}")),
                template: None,
            })
        })
        .collect();
    assert_eq!(hub.peer_count(), 2, "each room is on the hub");
    let mut names = hub.peer_names();
    names.sort();
    assert_eq!(names, ["eu-1/room-0", "eu-1/room-1"]);
    // A closed room leaves the hub.
    drop(rooms);
    assert_eq!(hub.peer_count(), 0);
}
