//! A multi-room host in this process: the router, each room's own world
//! and `Network` (`host_routed`), and players' devices over the loopback.
//! What each player is sent comes only from their own room.

use std::time::Duration;

use axcenity_core::{ClassName, Value, World};
use axcenity_script::ScriptRuntime;

use super::*;
use crate::handshake::Message;
use crate::replication_tests::{Device, SECONDS, castle, info, player};
use crate::{Client, Network};

/// The router and its rooms' devices, all on this thread: a frame runs
/// the router, then each room.
struct Host {
    router: Router,
    rooms: Vec<(RoomId, Device)>,
    events: Vec<RouterEvent>,
    /// Each room's server Script (RP-04's tests).
    script: Option<&'static str>,
}

/// The castle, as a room hosts it: a part named after the room, so a
/// player's world shows which room it came from.
fn room_device(
    room: NewRoom,
    players_per_room: usize,
    script: Option<&'static str>,
) -> (RoomId, Device) {
    let castle = castle();
    let mut world = castle.world;
    marker(&mut world, room.port.room());
    let players = world.players();
    world
        .set_property(
            players,
            "MaxPlayers",
            Value::Number(players_per_room as f64),
        )
        .unwrap();
    let mut scripts = ScriptRuntime::new();
    scripts.set_dedicated();
    if let Some(source) = script {
        scripts.start_script(
            &mut world,
            castle.server_script,
            "scripts/main.server.lua",
            source,
        );
    }
    let mut network = Network::new(info());
    let id = room.port.room().clone();
    network.host_routed(&mut world, &mut scripts, room.port, None);
    let device = Device {
        world,
        scripts,
        network,
        output: Vec::new(),
    };
    (id, device)
}

fn marker(world: &mut World, room: &str) {
    let part = world.create(ClassName::Part).unwrap();
    world.set_name(part, format!("Marker-{room}")).unwrap();
    world.set_parent(part, Some(world.workspace())).unwrap();
}

impl Host {
    /// A host whose players' devices may change room by themselves.
    fn new(mode: ServerMode, max_rooms: usize, players_per_room: usize, idle: Duration) -> Host {
        Host::build(mode, max_rooms, players_per_room, idle, true, None)
    }

    fn build(
        mode: ServerMode,
        max_rooms: usize,
        players_per_room: usize,
        idle: Duration,
        players_change_rooms: bool,
        script: Option<&'static str>,
    ) -> Host {
        let mut n = 0;
        let manager = RoomManager::with_ids(
            RoomRules {
                mode,
                max_rooms,
                players_per_room,
                idle_timeout: idle,
                players_change_rooms,
            },
            Box::new(move || {
                n += 1;
                format!("room-{n}")
            }),
        );
        let router = Router::with_manager(
            RouterSettings {
                game: info(),
                port: None,
                password: None,
                certificate: None,
                turn_away: crate::TurnAway::default(),
                rules: manager.rules().clone(),
            },
            manager,
        )
        .unwrap();
        let mut host = Host {
            router,
            rooms: Vec::new(),
            events: Vec::new(),
            script,
        };
        host.start_rooms();
        host
    }

    fn start_rooms(&mut self) {
        let players_per_room = self.router.manager().rules().players_per_room;
        for room in self.router.take_new_rooms() {
            self.rooms
                .push(room_device(room, players_per_room, self.script));
        }
    }

    fn frame(&mut self) {
        self.router.update(Duration::from_secs_f64(SECONDS));
        self.events.extend(self.router.take_events());
        self.start_rooms();
        for (_, room) in &mut self.rooms {
            room.frame();
        }
        // A room the router closed shuts down; dropping its network tells
        // the router it's gone.
        self.rooms.retain_mut(|(_, room)| {
            if room.network.is_room_closed() {
                room.network.disconnect(&mut room.world, &mut room.scripts);
                false
            } else {
                true
            }
        });
    }

    fn connect(&mut self) -> Client {
        self.router.server_mut().connect_loopback()
    }

    fn room(&self, id: &str) -> &Device {
        &self.rooms.iter().find(|(room, _)| room == id).unwrap().1
    }
}

fn frames(host: &mut Host, players: &mut [Device], count: usize) {
    for _ in 0..count {
        host.frame();
        for player in players.iter_mut() {
            player.frame();
        }
    }
}

fn room_of(device: &Device) -> Option<String> {
    device.network.room().map(|(id, _)| id.to_owned())
}

/// The names of the Workspace's markers and of the Players on `device`.
fn markers(device: &Device) -> Vec<String> {
    let world = &device.world;
    let mut names: Vec<String> = world
        .get(world.workspace())
        .unwrap()
        .children()
        .iter()
        .filter_map(|id| world.get(*id))
        .map(|instance| instance.name().to_owned())
        .filter(|name| name.starts_with("Marker-"))
        .collect();
    names.sort();
    names
}

fn players(device: &Device) -> Vec<String> {
    let world = &device.world;
    let mut names: Vec<String> = world
        .get(world.players())
        .unwrap()
        .children()
        .iter()
        .filter_map(|id| world.get(*id))
        .map(|instance| instance.name().to_owned())
        .collect();
    names.sort();
    names
}

/// Players joining one after another, each given time to settle.
fn join(host: &mut Host, players: &mut Vec<Device>, user_ids: &[f64]) {
    for user_id in user_ids {
        let client = host.connect();
        players.push(player(client, *user_id));
        frames(host, players, 8);
    }
}

#[test]
fn players_fill_a_room_overflow_into_a_new_one_and_are_turned_away_when_all_are_full() {
    let mut host = Host::new(ServerMode::Instanced, 2, 2, Duration::from_secs(30));
    assert!(host.rooms.is_empty(), "instanced opens rooms on demand");
    let mut devices = Vec::new();
    join(
        &mut host,
        &mut devices,
        &[101.0, 102.0, 103.0, 104.0, 105.0],
    );
    let rooms: Vec<Option<String>> = devices.iter().map(room_of).collect();
    assert_eq!(
        rooms,
        [
            Some("room-1".to_owned()),
            Some("room-1".to_owned()),
            Some("room-2".to_owned()),
            Some("room-2".to_owned()),
            None,
        ]
    );
    assert!(
        devices[4].said("warning: The server is full."),
        "{:?}",
        devices[4].output
    );
    assert!(host.events.iter().any(|event| matches!(
        event,
        RouterEvent::Refused { reason, .. } if reason == "The server is full."
    )));
    assert_eq!(host.rooms.len(), 2);
    assert_eq!(host.router.manager().players(), 4);
    for (room, device) in &host.rooms {
        assert_eq!(players(device).len(), 2, "{room}");
    }
}

#[test]
fn a_rooms_world_and_players_reach_only_the_players_in_that_room() {
    let mut host = Host::new(ServerMode::Instanced, 2, 2, Duration::from_secs(30));
    let mut devices = Vec::new();
    join(&mut host, &mut devices, &[101.0, 102.0, 103.0, 104.0]);
    // Each room changes its world while the others play on.
    for (room, device) in &mut host.rooms {
        let gate = device
            .world
            .find_first_child(device.world.workspace(), "Gate")
            .unwrap();
        device
            .world
            .set_attribute(gate, "OpenedIn", Some(Value::String(room.clone())))
            .unwrap();
    }
    frames(&mut host, &mut devices, 8);
    for device in &devices {
        let room = room_of(device).unwrap();
        assert_eq!(markers(device), [format!("Marker-{room}")]);
        let gate = device
            .world
            .find_first_child(device.world.workspace(), "Gate")
            .unwrap();
        assert_eq!(
            device.world.get(gate).unwrap().attribute("OpenedIn"),
            Some(&Value::String(room.clone()))
        );
        assert_eq!(players(device).len(), 2, "{:?}", players(device));
    }
    // The room's Players and the device's agree, room by room.
    for (room, server) in &host.rooms {
        let theirs: Vec<&Device> = devices
            .iter()
            .filter(|device| room_of(device).as_deref() == Some(room.as_str()))
            .collect();
        assert_eq!(theirs.len(), 2);
        for device in theirs {
            assert_eq!(players(device), players(server));
        }
    }
}

#[test]
fn what_a_room_sends_a_player_in_another_room_is_dropped() {
    let mut host = Host::new(ServerMode::Instanced, 3, 2, Duration::from_secs(30));
    let mut devices = Vec::new();
    join(&mut host, &mut devices, &[101.0]);
    let id = host.router.connections_in("room-1")[0];
    // A room's port, as a room that sends late (the player has moved on).
    host.router.create_room(None).unwrap();
    let stray = host.router.take_new_rooms().pop().unwrap();
    assert_eq!(stray.port.room(), "room-2");
    let say = |room: &str, reason: &str| FromRoom::Send {
        room: room.to_owned(),
        messages: vec![(
            id,
            crate::transport::Channel::ReliableOrdered,
            Message::TransferRefused {
                reason: reason.to_owned(),
            }
            .to_bytes(),
        )],
    };
    stray
        .port
        .outbox
        .send(say("room-2", "from room 2"))
        .unwrap();
    stray
        .port
        .outbox
        .send(say("room-1", "from room 1"))
        .unwrap();
    frames(&mut host, &mut devices, 4);
    assert!(devices[0].said("warning: Couldn't move room: from room 1"));
    assert!(
        !devices[0]
            .output
            .iter()
            .any(|line| line.contains("from room 2")),
        "{:?}",
        devices[0].output
    );
}

#[test]
fn a_player_moves_room_on_the_same_connection_and_sees_only_the_new_rooms_world() {
    let mut host = Host::new(ServerMode::Instanced, 2, 4, Duration::from_secs(30));
    let mut devices = Vec::new();
    join(&mut host, &mut devices, &[101.0, 102.0]);
    assert_eq!(players(&devices[0]).len(), 2);
    devices[0].network.move_to_room(RoomRequest::New);
    frames(&mut host, &mut devices, 12);
    assert_eq!(room_of(&devices[0]).as_deref(), Some("room-2"));
    assert!(
        devices[0]
            .output
            .iter()
            .any(|line| line.starts_with("Moving to room") && line.ends_with("(room-2)...")),
        "{:?}",
        devices[0].output
    );
    let mover = host
        .events
        .iter()
        .find_map(|event| match event {
            RouterEvent::Moved { id, from, to } if from == "room-1" && to == "room-2" => Some(*id),
            _ => None,
        })
        .unwrap();
    // The same connection, now in room 2; no new one was made.
    assert_eq!(
        host.router.room_of(mover).map(String::as_str),
        Some("room-2")
    );
    assert_eq!(host.router.server_mut().connection_count(), 2);
    assert_eq!(markers(&devices[0]), ["Marker-room-2"]);
    assert_eq!(players(&devices[0]), players(host.room("room-2")));
    assert_eq!(players(&devices[0]).len(), 1);
    // The one left behind saw them go.
    assert_eq!(players(&devices[1]).len(), 1);
    assert_eq!(players(&devices[1]), players(host.room("room-1")));
    // And back, by the room's ID.
    devices[0]
        .network
        .move_to_room(RoomRequest::Id("room-1".to_owned()));
    frames(&mut host, &mut devices, 12);
    assert_eq!(room_of(&devices[0]).as_deref(), Some("room-1"));
    assert_eq!(markers(&devices[0]), ["Marker-room-1"]);
    assert_eq!(players(&devices[0]).len(), 2);
    assert_eq!(players(&devices[1]).len(), 2);
}

#[test]
fn a_move_that_cant_be_made_is_refused_and_the_player_stays() {
    let mut host = Host::new(ServerMode::Instanced, 1, 4, Duration::from_secs(30));
    let mut devices = Vec::new();
    join(&mut host, &mut devices, &[101.0]);
    devices[0].network.move_to_room(RoomRequest::New);
    frames(&mut host, &mut devices, 4);
    assert!(devices[0].said("warning: Couldn't move room: The server is full."));
    // The host's log hears the room the player stays in.
    assert!(
        host.events.iter().any(|event| matches!(
            event,
            RouterEvent::MoveRefused { room: Some(room), reason, .. }
                if room == "room-1" && reason == "The server is full."
        )),
        "{:?}",
        host.events
    );
    devices[0]
        .network
        .move_to_room(RoomRequest::Id("room-1".to_owned()));
    frames(&mut host, &mut devices, 4);
    assert!(devices[0].said("warning: Couldn't move room: You're in that room already."));
    assert_eq!(room_of(&devices[0]).as_deref(), Some("room-1"));
    assert_eq!(markers(&devices[0]), ["Marker-room-1"]);
    assert_eq!(players(host.room("room-1")).len(), 1);
}

#[test]
fn an_empty_room_closes_after_its_idle_timeout_and_its_server_stops() {
    let mut host = Host::new(ServerMode::Instanced, 2, 2, Duration::ZERO);
    let mut devices = Vec::new();
    join(&mut host, &mut devices, &[101.0]);
    assert_eq!(host.rooms.len(), 1);
    let mut gone = devices.pop().unwrap();
    gone.network.disconnect(&mut gone.world, &mut gone.scripts);
    frames(&mut host, &mut devices, 10);
    assert!(host.rooms.is_empty());
    assert!(host.router.is_empty());
    let closing = host
        .events
        .iter()
        .position(|event| *event == RouterEvent::Closing("room-1".to_owned()))
        .unwrap();
    let closed = host
        .events
        .iter()
        .position(|event| *event == RouterEvent::Closed("room-1".to_owned()))
        .unwrap();
    assert!(closing < closed);
    // The next player opens a fresh room.
    join(&mut host, &mut devices, &[102.0]);
    assert_eq!(room_of(&devices[0]).as_deref(), Some("room-2"));
}

#[test]
fn closing_a_room_by_hand_sends_its_players_away() {
    let mut host = Host::new(ServerMode::Instanced, 2, 2, Duration::from_secs(30));
    let mut devices = Vec::new();
    join(&mut host, &mut devices, &[101.0]);
    assert!(host.router.close_room("room-1"));
    assert!(!host.router.close_room("room-1"));
    // The room says why, and the router closes the connection a second
    // later.
    frames(&mut host, &mut devices, 70);
    assert!(host.rooms.is_empty());
    assert!(host.router.is_empty());
    assert_eq!(host.router.server_mut().connection_count(), 0);
}

#[test]
fn lobby_mode_starts_with_a_lobby_and_moving_from_it_opens_a_match() {
    let mut host = Host::new(ServerMode::Lobby, 3, 4, Duration::from_secs(30));
    assert_eq!(host.rooms.len(), 1, "the lobby is open from the start");
    let mut devices = Vec::new();
    join(&mut host, &mut devices, &[101.0, 102.0]);
    assert_eq!(room_of(&devices[0]).as_deref(), Some("room-1"));
    devices[0].network.move_to_room(RoomRequest::Any);
    frames(&mut host, &mut devices, 12);
    assert_eq!(room_of(&devices[0]).as_deref(), Some("room-2"));
    assert_eq!(
        host.router.manager().room("room-2").unwrap().kind,
        RoomKind::Match
    );
}

#[test]
fn a_plain_host_refuses_a_room_move_and_redirect_sends_a_player_elsewhere() {
    let (mut server, client) = crate::replication_tests::server();
    let mut devices = vec![player(client, 101.0)];
    crate::replication_tests::frames(&mut server, &mut devices, 5);
    devices[0].network.move_to_room(RoomRequest::New);
    crate::replication_tests::frames(&mut server, &mut devices, 4);
    assert!(devices[0].said("warning: Couldn't move room: This server has no other rooms."));
    assert!(server.network.is_hosting());
    // Redirect: the device leaves and joins the link (here a bad one, so
    // only its attempt shows).
    let player_instance = server.world.get(server.world.players()).unwrap().children()[0];
    assert!(server.network.redirect(player_instance, "not-a-join-link"));
    crate::replication_tests::frames(&mut server, &mut devices, 4);
    assert!(
        devices[0].said("The server sent this device to not-a-join-link."),
        "{:?}",
        devices[0].output
    );
}

#[test]
fn only_a_transfer_is_peeked_at_by_its_first_bytes() {
    let transfer = Message::TransferRoom {
        to: RoomRequest::Id("room-9".to_owned()),
    };
    assert!(super::router::transfer_peek(&transfer.encode(false)));
    assert!(super::router::transfer_peek(&transfer.encode(true)));
    for other in [
        Message::TransferRefused {
            reason: "no".to_owned(),
        },
        Message::Redirect {
            link: "x".to_owned(),
        },
        Message::InRoom {
            room: "a".to_owned(),
            name: "b".to_owned(),
        },
    ] {
        assert!(
            !super::router::transfer_peek(&other.encode(false)),
            "{other:?}"
        );
        assert!(
            !super::router::transfer_peek(&other.encode(true)),
            "{other:?}"
        );
    }
    assert!(!super::router::transfer_peek(&[]));
    assert!(!super::router::transfer_peek(&[1]));
}

/// RP-04: a room's server Script that moves the room's first player when
/// the test sets the Workspace's `Go` attribute (to a room request), with
/// data, and says what each arrival carried and each move that failed.
const TRAVEL: &str = r#"
local travel = game:GetService("TravelService")
local players = game:GetService("Players")
players.PlayerAdded:Connect(function(player)
    local data = travel:GetArrivalData(player)
    if data then
        print("arrived " .. player.Name .. " with " .. data.gold .. " gold from " .. data.from)
    else
        print("arrived " .. player.Name .. " fresh")
    end
end)
travel.MoveFailed:Connect(function(player, reason)
    print("failed " .. player.Name .. ": " .. reason)
end)
workspace:GetAttributeChangedSignal("Go"):Connect(function()
    local player = players:GetPlayers()[1]
    travel:MoveToRoom(player, workspace:GetAttribute("Go"), { gold = 5, from = "the lobby" })
end)
"#;

fn go(host: &mut Host, room: &str, to: &str) {
    let device = &mut host.rooms.iter_mut().find(|(id, _)| id == room).unwrap().1;
    let workspace = device.world.workspace();
    device
        .world
        .set_attribute(workspace, "Go", Some(Value::String(to.to_owned())))
        .unwrap();
}

#[test]
fn a_server_script_moves_a_player_to_another_room_with_data_only_that_room_reads() {
    let mut host = Host::build(
        ServerMode::Instanced,
        3,
        4,
        Duration::from_secs(30),
        false,
        Some(TRAVEL),
    );
    let mut devices = Vec::new();
    join(&mut host, &mut devices, &[101.0, 102.0]);
    assert!(host.room("room-1").said("arrived Player fresh"));
    go(&mut host, "room-1", "new");
    frames(&mut host, &mut devices, 16);
    assert_eq!(room_of(&devices[0]).as_deref(), Some("room-2"));
    assert_eq!(markers(&devices[0]), ["Marker-room-2"]);
    assert!(
        host.room("room-2")
            .said("arrived Player with 5 gold from the lobby"),
        "{:?}",
        host.room("room-2").output
    );
    assert_eq!(players(host.room("room-1")).len(), 1);
    // A move to a room that isn't open fails, and the player stays.
    go(&mut host, "room-2", "room-9");
    frames(&mut host, &mut devices, 8);
    assert!(
        host.room("room-2")
            .said("failed Player: That room isn't open."),
        "{:?}",
        host.room("room-2").output
    );
    assert_eq!(room_of(&devices[0]).as_deref(), Some("room-2"));
    assert_eq!(players(host.room("room-2")).len(), 1);
}

#[test]
fn a_device_asking_to_change_room_by_itself_is_refused_unless_the_game_allows_it() {
    let mut host = Host::build(
        ServerMode::Instanced,
        3,
        4,
        Duration::from_secs(30),
        false,
        None,
    );
    let mut devices = Vec::new();
    join(&mut host, &mut devices, &[101.0]);
    // A modified client sends TransferRoom by hand.
    devices[0].network.move_to_room(RoomRequest::New);
    frames(&mut host, &mut devices, 8);
    assert!(
        devices[0].said(&format!(
            "warning: Couldn't move room: {}",
            super::router::PLAYERS_DONT_CHANGE_ROOMS
        )),
        "{:?}",
        devices[0].output
    );
    assert_eq!(room_of(&devices[0]).as_deref(), Some("room-1"));
    assert_eq!(host.rooms.len(), 1, "no room was opened for it");
}
