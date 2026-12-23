//! RP-03's checks: publish and subscribe between three servers (in
//! process and over TCP on loopback) within 500 ms, presence that clears
//! when a server dies, a wrong secret refused, and the limits.

use std::time::Duration;
use web_time::Instant;

use serde_json::json;

use super::*;

const SECRET: &str = "a long enough secret";

/// Polls `client` until `done` says what it collected is enough, or 3 s.
fn wait_for(
    client: &HubClient,
    seen: &mut Vec<Event>,
    done: impl Fn(&[Event]) -> bool,
) -> Duration {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(3) {
        seen.extend(client.poll());
        if done(seen) {
            return start.elapsed();
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("waited 3 s; saw {seen:?}");
}

fn messages(events: &[Event], topic: &str) -> Vec<Json> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Message { topic: t, data, .. } if t == topic => Some(data.clone()),
            _ => None,
        })
        .collect()
}

/// The presence `events` leave behind, replayed in order.
fn presence(events: &[Event]) -> BTreeMap<String, Presence> {
    let mut known = BTreeMap::new();
    for event in events {
        match event {
            Event::Reset | Event::Lost => known.clear(),
            Event::Presence {
                key,
                presence: Some(p),
            } => {
                known.insert(key.clone(), p.clone());
            }
            Event::Presence {
                key,
                presence: None,
            } => {
                known.remove(key);
            }
            Event::Message { .. } | Event::Reply { .. } => {}
        }
    }
    known
}

#[test]
fn rooms_in_one_process_hear_a_topic_they_subscribed_to_and_only_that() {
    let hub = Hub::new();
    let lobby = hub.connect("lobby");
    let match1 = hub.connect("match-1");
    let match2 = hub.connect("match-2");
    match1
        .send(Request::Subscribe {
            topic: "news".into(),
        })
        .unwrap();
    match2
        .send(Request::Subscribe {
            topic: "other".into(),
        })
        .unwrap();
    lobby
        .send(Request::Publish {
            topic: "news".into(),
            data: json!({ "text": "double xp", "until": 3 }),
        })
        .unwrap();
    let got: Vec<Event> = match1.poll();
    let Some(Event::Message { data, from, .. }) =
        got.iter().find(|e| matches!(e, Event::Message { .. }))
    else {
        panic!("{got:?}");
    };
    assert_eq!(
        (data, from.as_str()),
        (&json!({ "text": "double xp", "until": 3 }), "lobby")
    );
    assert!(messages(&match2.poll(), "news").is_empty());
    assert!(
        messages(&lobby.poll(), "news").is_empty(),
        "the lobby didn't subscribe"
    );
}

#[test]
fn three_servers_over_tcp_hear_each_other_within_half_a_second() {
    let hub = Hub::new();
    let listener = hub.listen("127.0.0.1:0".parse().unwrap(), SECRET).unwrap();
    let address = listener.address().to_string();
    let servers: Vec<HubClient> = (1..=3)
        .map(|n| HubClient::connect(&address, SECRET, &format!("server-{n}")))
        .collect();
    for server in &servers {
        server
            .send(Request::Subscribe {
                topic: "global".into(),
            })
            .unwrap();
    }
    // Connected and subscribed (each subscribe is sent again on connect).
    let start = Instant::now();
    while hub.peer_count() < 3 || servers.iter().any(|s| !s.is_connected()) {
        assert!(start.elapsed() < Duration::from_secs(5), "not connected");
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(100));
    servers[0]
        .send(Request::Publish {
            topic: "global".into(),
            data: json!("the event starts"),
        })
        .unwrap();
    for server in &servers {
        let mut seen = Vec::new();
        let took = wait_for(server, &mut seen, |seen| {
            !messages(seen, "global").is_empty()
        });
        assert!(took < Duration::from_millis(500), "{took:?}");
        assert_eq!(messages(&seen, "global"), [json!("the event starts")]);
    }
}

#[test]
fn presence_is_shared_and_clears_when_the_server_that_set_it_dies() {
    let hub = Hub::new();
    let listener = hub.listen("127.0.0.1:0".parse().unwrap(), SECRET).unwrap();
    let address = listener.address().to_string();
    let watcher = hub.connect("lobby");
    let remote = HubClient::connect(&address, SECRET, "match-1");
    let room = hub.connect("match-2");
    remote
        .send(Request::SetPresence {
            key: "player:101".into(),
            data: json!({ "room": "match-1" }),
            seconds: None,
        })
        .unwrap();
    room.send(Request::SetPresence {
        key: "player:102".into(),
        data: json!({ "room": "match-2" }),
        seconds: None,
    })
    .unwrap();
    room.send(Request::SetPresence {
        key: "event".into(),
        data: json!(true),
        seconds: Some(0.2),
    })
    .unwrap();
    let mut seen = Vec::new();
    wait_for(&watcher, &mut seen, |seen| presence(seen).len() == 3);
    let known = presence(&seen);
    assert_eq!(known["player:101"].server, "match-1");
    assert_eq!(known["player:101"].data, json!({ "room": "match-1" }));
    // A server connecting later hears what's there now.
    let late = hub.connect("late");
    assert_eq!(presence(&late.poll()).len(), 3);
    // Time runs out on one; the remote server dies and its entry goes;
    // the room's own stays.
    wait_for(&watcher, &mut seen, |seen| {
        !presence(seen).contains_key("event")
    });
    drop(remote);
    wait_for(&watcher, &mut seen, |seen| {
        !presence(seen).contains_key("player:101")
    });
    assert_eq!(presence(&seen).keys().collect::<Vec<_>>(), ["player:102"]);
    drop(room);
    wait_for(&watcher, &mut seen, |seen| presence(seen).is_empty());
}

#[test]
fn a_wrong_secret_is_refused_and_a_short_one_never_listens() {
    let hub = Hub::new();
    assert!(hub.listen("127.0.0.1:0".parse().unwrap(), "short").is_err());
    let listener = hub.listen("127.0.0.1:0".parse().unwrap(), SECRET).unwrap();
    let intruder = HubClient::connect(&listener.address().to_string(), "not the secret!", "x");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(hub.peer_count(), 0);
    intruder
        .send(Request::SetPresence {
            key: "k".into(),
            data: json!(1),
            seconds: None,
        })
        .unwrap();
    let watcher = hub.connect("lobby");
    std::thread::sleep(Duration::from_millis(100));
    assert!(presence(&watcher.poll()).is_empty());
}

#[test]
fn limits_are_errors_and_a_flood_is_cut_to_the_budget() {
    let hub = Hub::new();
    let server = hub.connect("lobby");
    let big = json!("x".repeat(MAX_DATA_BYTES));
    assert!(matches!(
        server.send(Request::Publish {
            topic: "t".into(),
            data: big
        }),
        Err(HubError::TooBig(_))
    ));
    assert!(matches!(
        server.send(Request::Subscribe {
            topic: String::new()
        }),
        Err(HubError::BadName(_))
    ));
    assert_eq!(
        server.send(Request::SetPresence {
            key: "k".into(),
            data: json!(1),
            seconds: Some(0.0)
        }),
        Err(HubError::BadSeconds)
    );
    server
        .send(Request::Subscribe { topic: "t".into() })
        .unwrap();
    let refused = (0..300)
        .filter(|n| {
            server
                .send(Request::Publish {
                    topic: "t".into(),
                    data: json!(n),
                })
                .is_err()
        })
        .count();
    assert!((190..=200).contains(&refused), "{refused}");
    assert!(messages(&server.poll(), "t").len() <= 110);
}
