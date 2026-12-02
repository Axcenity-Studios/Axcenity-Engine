//! Shield Phase 7 through a hosted game, written before the code: a
//! player's device says which build of the game it loaded (its content
//! hash), and the host's `requirements.matching_content` lets an edited
//! copy in, notes it, or refuses it with why; the same build always joins.

use axcenity_script::ScriptRuntime;
use axcenity_shield::{CONTENT_DIFFERS, JOIN_CONTENT, SecurityEvent};

use crate::Network;
use crate::multiplayer_tests::{COUNTING_SERVER, game, policy, saw};
use crate::replication_tests::{Device, castle, frames, info};
use crate::transport::Client;

const OURS: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const EDITED: &str = "2222222222222222222222222222222222222222222222222222222222222222";

/// A player whose device loaded a game whose content hash is `content`.
fn player_with(link: Client, user_id: f64, content: Option<&str>) -> Device {
    let castle = castle();
    let mut world = castle.world;
    let mut scripts = ScriptRuntime::new();
    scripts.set_user_id(user_id);
    let mut network = Network::new(info());
    network.set_content(content.map(str::to_owned));
    network.join_through(&mut world, &mut scripts, link, None);
    Device {
        world,
        scripts,
        network,
        output: Vec::new(),
    }
}

/// The host, its game's content `OURS`, under `requirements`.
fn host(requirements: &str) -> Device {
    let (mut server, _) = game(COUNTING_SERVER, "", &[], None);
    server.network.set_shield_policy(policy(&format!(
        r#"{{ "format_version": 1, "requirements": {requirements} }}"#
    )));
    server.network.set_content(Some(OURS.to_owned()));
    server
}

fn joins(server: &mut Device, user_id: f64, content: Option<&str>) -> Device {
    let link = server.network.connect_loopback().unwrap();
    let mut players = vec![player_with(link, user_id, content)];
    frames(server, &mut players, 60);
    players.pop().unwrap()
}

fn kept(server: &Device, rule: &str) -> Vec<SecurityEvent> {
    server
        .network
        .shield()
        .evidence()
        .recent()
        .filter(|event| event.rule.name == rule)
        .cloned()
        .collect()
}

#[test]
fn a_game_that_requires_matching_content_refuses_an_edited_copy_and_lets_the_build_in() {
    let mut server = host(r#"{ "matching_content": "require" }"#);
    let edited = joins(&mut server, 31.0, Some(EDITED));
    assert!(saw(
        &server,
        "refusing players whose game content isn't the server's"
    ));
    assert!(!edited.network.is_joined());
    assert!(
        saw(&edited, "Download the game again"),
        "their device says why: {:?}",
        edited.output
    );
    assert!(
        server
            .output
            .iter()
            .any(|line| line.contains("Refused") && line.contains("matching_content")),
        "{:?}",
        server.output
    );
    let refused = kept(&server, JOIN_CONTENT);
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].player.user_id, 31);
    // The same build joins.
    let same = joins(&mut server, 32.0, Some(OURS));
    assert!(same.network.is_joined(), "{:?}", same.output);
}

#[test]
fn a_game_that_records_content_lets_an_edited_copy_in_and_keeps_it_as_evidence() {
    let mut server = host(r#"{ "matching_content": "record" }"#);
    let edited = joins(&mut server, 41.0, Some(EDITED));
    assert!(edited.network.is_joined(), "{:?}", edited.output);
    assert!(saw(&server, "Shield noted Player"), "{:?}", server.output);
    let noted = kept(&server, CONTENT_DIFFERS);
    assert_eq!(noted.len(), 1);
    assert_eq!(noted[0].player.user_id, 41);
    // Never a flag: nothing counts towards a kick.
    assert_eq!(server.network.flag_count(), 0);
    // The same build isn't noted.
    let same = joins(&mut server, 42.0, Some(OURS));
    assert!(same.network.is_joined());
    assert_eq!(kept(&server, CONTENT_DIFFERS).len(), 1);
}

#[test]
fn standard_checks_no_ones_content() {
    let (mut server, _) = game(COUNTING_SERVER, "", &[], None);
    server.network.set_content(Some(OURS.to_owned()));
    let edited = joins(&mut server, 51.0, Some(EDITED));
    assert!(edited.network.is_joined());
    assert!(kept(&server, CONTENT_DIFFERS).is_empty());
    assert!(kept(&server, JOIN_CONTENT).is_empty());
    assert!(!saw(&server, "Shield noted"));
}

#[test]
fn a_host_without_a_content_hash_says_it_checks_no_one() {
    let (mut server, _) = game(COUNTING_SERVER, "", &[], None);
    server.network.set_shield_policy(policy(
        r#"{ "format_version": 1, "requirements": { "matching_content": "require" } }"#,
    ));
    let mut none: Vec<Device> = Vec::new();
    frames(&mut server, &mut none, 1);
    assert!(
        saw(&server, "checks no one's"),
        "never silently: {:?}",
        server.output
    );
    let edited = joins(&mut server, 61.0, Some(EDITED));
    assert!(edited.network.is_joined());
}

/// Shield Phase 10: a rule bundle's known-bad builds are refused whatever
/// the game's `matching_content` says, with why; any other build joins.
#[test]
fn a_known_bad_build_a_rule_bundle_names_is_refused_even_under_standard() {
    let (mut server, _) = game(COUNTING_SERVER, "", &[], None);
    server.network.set_content(Some(OURS.to_owned()));
    let mut blocked = std::collections::BTreeMap::new();
    blocked.insert(EDITED.to_owned(), "a known speed-hack build".to_owned());
    server.network.set_blocked_content(blocked);
    let edited = joins(&mut server, 71.0, Some(EDITED));
    assert!(!edited.network.is_joined());
    assert!(
        saw(&edited, "known-bad build"),
        "their device says why: {:?}",
        edited.output
    );
    assert!(
        server
            .output
            .iter()
            .any(|line| line.contains("Refused") && line.contains("a known speed-hack build")),
        "{:?}",
        server.output
    );
    let refused = kept(&server, JOIN_CONTENT);
    assert_eq!(refused.len(), 1);
    assert_eq!(refused[0].player.user_id, 71);
    // Another edited build isn't on the list: Standard lets it in.
    let other = "3".repeat(64);
    let other = joins(&mut server, 72.0, Some(&other));
    assert!(other.network.is_joined(), "{:?}", other.output);
    let same = joins(&mut server, 73.0, Some(OURS));
    assert!(same.network.is_joined(), "{:?}", same.output);
}

/// A list set before hosting holds once the host starts.
#[test]
fn known_bad_builds_set_before_hosting_hold_once_it_starts() {
    let castle = castle();
    let mut world = castle.world;
    let mut scripts = ScriptRuntime::new();
    let mut network = Network::new(info());
    let mut blocked = std::collections::BTreeMap::new();
    blocked.insert(EDITED.to_owned(), "a cheat build".to_owned());
    network.set_blocked_content(blocked);
    network.host_in_memory(&mut world, &mut scripts, false);
    let mut server = Device {
        world,
        scripts,
        network,
        output: Vec::new(),
    };
    let edited = joins(&mut server, 81.0, Some(EDITED));
    assert!(!edited.network.is_joined());
}
