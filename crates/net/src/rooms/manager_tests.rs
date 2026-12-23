//! The room manager's rules on their own (multi-room server).

use std::time::Duration;
use web_time::Instant;

use super::manager::*;

/// A manager whose rooms are called room-1, room-2...
fn manager(mode: ServerMode, max_rooms: usize, players_per_room: usize) -> RoomManager {
    let mut n = 0;
    RoomManager::with_ids(
        RoomRules {
            mode,
            max_rooms,
            players_per_room,
            idle_timeout: Duration::from_secs(30),
            players_change_rooms: false,
        },
        Box::new(move || {
            n += 1;
            format!("room-{n}")
        }),
    )
}

#[test]
fn the_first_player_opens_a_room_others_fill_it_and_overflow_opens_another() {
    let now = Instant::now();
    let mut rooms = manager(ServerMode::Instanced, 2, 3);
    assert!(
        rooms.start(now).is_empty(),
        "instanced opens nothing at start"
    );
    assert_eq!(
        rooms.place(&RoomRequest::Any, None, now),
        Ok(Placement::Opened("room-1".to_owned()))
    );
    for _ in 0..2 {
        assert_eq!(
            rooms.place(&RoomRequest::Any, None, now),
            Ok(Placement::Existing("room-1".to_owned()))
        );
    }
    assert_eq!(
        rooms.place(&RoomRequest::Any, None, now),
        Ok(Placement::Opened("room-2".to_owned()))
    );
    for _ in 0..2 {
        rooms.place(&RoomRequest::Any, None, now).unwrap();
    }
    // Both full, and no third may open: ServerFull.
    assert_eq!(
        rooms.place(&RoomRequest::Any, None, now),
        Err(PlaceError::ServerFull)
    );
    assert_eq!(rooms.players(), 6);
    assert_eq!(rooms.room_slots_available(), 0);
    // A seat given back is taken again, in the oldest room with one.
    rooms.leave("room-1", now);
    assert_eq!(
        rooms.place(&RoomRequest::Any, None, now),
        Ok(Placement::Existing("room-1".to_owned()))
    );
}

#[test]
fn an_empty_room_closes_after_the_idle_timeout_and_not_before() {
    let start = Instant::now();
    let mut rooms = manager(ServerMode::Instanced, 4, 4);
    rooms.place(&RoomRequest::Any, None, start).unwrap();
    rooms.place(&RoomRequest::Any, None, start).unwrap();
    // Occupied rooms never close.
    assert!(rooms.closing(start + Duration::from_secs(600)).is_empty());
    let left = start + Duration::from_secs(10);
    rooms.leave("room-1", left);
    assert!(rooms.closing(left).is_empty(), "one player is still in it");
    rooms.leave("room-1", left);
    assert!(rooms.closing(left + Duration::from_secs(29)).is_empty());
    assert_eq!(
        rooms.closing(left + Duration::from_secs(30)),
        ["room-1".to_owned()]
    );
    assert!(rooms.rooms().is_empty());
    // A room opened by hand and never used closes too.
    let made = rooms.create(None, start).unwrap();
    assert_eq!(rooms.closing(start + Duration::from_secs(31)), [made]);
}

#[test]
fn a_finished_room_takes_no_one_new_and_closes_as_soon_as_its_empty() {
    let now = Instant::now();
    let mut rooms = manager(ServerMode::Instanced, 4, 4);
    rooms.place(&RoomRequest::Any, None, now).unwrap();
    assert!(rooms.finish("room-1"));
    assert_eq!(
        rooms.place(&RoomRequest::Id("room-1".to_owned()), None, now),
        Err(PlaceError::RoomFull("room-1".to_owned()))
    );
    // Quick join skips it.
    assert_eq!(
        rooms.place(&RoomRequest::Any, None, now),
        Ok(Placement::Opened("room-2".to_owned()))
    );
    rooms.leave("room-1", now);
    assert_eq!(rooms.closing(now), ["room-1".to_owned()]);
}

#[test]
fn lobby_mode_lands_players_in_the_lobby_and_quick_join_from_it_finds_a_match() {
    let now = Instant::now();
    let mut rooms = manager(ServerMode::Lobby, 3, 2);
    assert_eq!(rooms.start(now), ["room-1".to_owned()]);
    assert_eq!(rooms.rooms()[0].kind, RoomKind::Lobby);
    assert_eq!(
        rooms.place(&RoomRequest::Any, None, now),
        Ok(Placement::Existing("room-1".to_owned()))
    );
    // Leaving the lobby for any room opens a match, not another lobby.
    assert_eq!(
        rooms.place(&RoomRequest::Any, Some("room-1"), now),
        Ok(Placement::Opened("room-2".to_owned()))
    );
    assert_eq!(rooms.room("room-2").unwrap().kind, RoomKind::Match);
    // The lobby stays open empty; the match doesn't.
    rooms.leave("room-1", now);
    rooms.leave("room-2", now);
    assert_eq!(
        rooms.closing(now + Duration::from_secs(60)),
        ["room-2".to_owned()]
    );
}

#[test]
fn persistent_rooms_never_close_by_themselves() {
    let now = Instant::now();
    let mut rooms = manager(ServerMode::Persistent, 2, 2);
    assert_eq!(rooms.start(now), ["room-1".to_owned()]);
    assert!(rooms.closing(now + Duration::from_secs(86_400)).is_empty());
    let new = rooms.place(&RoomRequest::New, None, now).unwrap();
    rooms.leave(new.room(), now);
    assert!(rooms.closing(now + Duration::from_secs(86_400)).is_empty());
}

#[test]
fn a_room_asked_for_by_id_must_be_open_and_have_a_seat() {
    let now = Instant::now();
    let mut rooms = manager(ServerMode::Instanced, 1, 1);
    assert_eq!(
        rooms.place(&RoomRequest::Id("nowhere".to_owned()), None, now),
        Err(PlaceError::NoSuchRoom("nowhere".to_owned()))
    );
    rooms.place(&RoomRequest::New, None, now).unwrap();
    assert_eq!(
        rooms.place(&RoomRequest::Id("room-1".to_owned()), None, now),
        Err(PlaceError::RoomFull("room-1".to_owned()))
    );
    assert_eq!(
        rooms.place(&RoomRequest::New, None, now),
        Err(PlaceError::ServerFull)
    );
    assert_eq!(PlaceError::ServerFull.for_player(), "The server is full.");
}

#[test]
fn requests_read_from_a_hellos_text_and_modes_from_flags() {
    assert_eq!(RoomRequest::from_text(""), RoomRequest::Any);
    assert_eq!(RoomRequest::from_text(" ANY "), RoomRequest::Any);
    assert_eq!(RoomRequest::from_text("new"), RoomRequest::New);
    assert_eq!(
        RoomRequest::from_text("3f0c"),
        RoomRequest::Id("3f0c".to_owned())
    );
    assert_eq!(ServerMode::parse("Lobby"), Some(ServerMode::Lobby));
    assert_eq!(
        ServerMode::parse("persistent"),
        Some(ServerMode::Persistent)
    );
    assert_eq!(ServerMode::parse("match"), None);
}

#[test]
fn room_ids_are_version_4_uuids() {
    let a = fresh_room_id();
    let b = fresh_room_id();
    assert_ne!(a, b);
    assert_eq!(a.len(), 36);
    let parts: Vec<&str> = a.split('-').collect();
    assert_eq!(
        parts.iter().map(|p| p.len()).collect::<Vec<_>>(),
        [8, 4, 4, 4, 12]
    );
    assert!(parts[2].starts_with('4'), "{a}");
    assert!(matches!(&parts[3][..1], "8" | "9" | "a" | "b"), "{a}");
}
