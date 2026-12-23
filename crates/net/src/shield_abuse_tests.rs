//! Shield Phase 4 over real UDP: join requests a host refuses are kept as
//! protocol evidence with their address, an address refused too often is
//! turned away for a while (Enhanced and Strict), and a proved player who
//! leaves and rejoins keeps their flags.

use std::time::Duration;
use web_time::Instant;

use axcenity_core::ClassName;
use axcenity_shield::{ADDRESS_COOL_OFF, EvidenceValue, JOIN_NOT_A_REQUEST};

use super::{Game, join_udp, shield_profile};
use crate::transport::{Channel, Client};

/// A connection that sends bytes that aren't a join request, and runs
/// until the host ends it.
fn junk_until_refused(host: &mut Game, port: u16) {
    let mut client = Client::connect(&format!("127.0.0.1:{port}")).unwrap();
    let start = Instant::now();
    let mut sent = false;
    while client.ended().is_none() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "never refused: {:?}",
            host.output
        );
        client.update(Duration::from_secs_f64(super::SECONDS));
        if client.is_connected() && !sent {
            client.send(Channel::ReliableOrdered, b"not a join request".to_vec());
            sent = true;
        }
        client.flush();
        host.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn unsecured_host(profile: &str) -> (Game, u16) {
    let mut host = Game::new("1.0");
    host.network.set_secure(false);
    host.network.spare_this_computer(false);
    shield_profile(&mut host, profile);
    let port = host.host_udp();
    (host, port)
}

#[test]
fn a_junk_join_request_is_kept_as_protocol_evidence_with_its_address() {
    let (mut host, port) = unsecured_host("Standard");
    junk_until_refused(&mut host, port);
    assert!(
        host.said("refused a player whose first message wasn't a join request from 127.0.0.1:"),
        "{:?}",
        host.output
    );
    let event = host
        .network
        .shield()
        .evidence()
        .recent()
        .find(|event| event.rule.name == JOIN_NOT_A_REQUEST)
        .expect("kept as evidence");
    assert_eq!(
        event.context.get("address"),
        Some(&EvidenceValue::Text("127.0.0.1".to_owned()))
    );
    assert_eq!(event.category, axcenity_shield::Category::Protocol);
    assert_eq!(host.network.flag_count(), 0);
}

#[test]
fn under_enhanced_an_address_refused_ten_times_is_turned_away_and_told_why() {
    let (mut host, port) = unsecured_host("Enhanced");
    for _ in 0..10 {
        junk_until_refused(&mut host, port);
    }
    assert!(
        host.said("turned 127.0.0.1 away for 300 seconds: 10 join requests from it were refused within 60 seconds"),
        "{:?}",
        host.output
    );
    assert!(
        host.network
            .shield()
            .evidence()
            .recent()
            .any(|event| event.rule.name == ADDRESS_COOL_OFF)
    );
    // Even a real player from there is turned away now, and told why.
    let mut joiner = Game::new("1.0");
    join_udp(&mut joiner, port);
    super::run_until(&mut host, &mut joiner, "the refusal", |_, b| {
        b.said("failed:")
    });
    assert!(
        joiner.said(
            "failed: Too many join requests from your address were refused: try again in 5 minutes."
        ),
        "{:?}",
        joiner.output
    );
    assert_eq!(host.players(), ["Player"]);
    assert_eq!(host.network.flag_count(), 0);
}

#[test]
fn under_standard_no_address_is_ever_turned_away() {
    let (mut host, port) = unsecured_host("Standard");
    for _ in 0..12 {
        junk_until_refused(&mut host, port);
    }
    let mut joiner = Game::new("1.0");
    join_udp(&mut joiner, port);
    super::run_until(&mut host, &mut joiner, "the join", |a, b| {
        a.players().len() == 2 && b.players().len() == 2
    });
    assert!(!host.said("turned 127.0.0.1 away"));
}

/// Fires the host's `Shout` faster than a game client does, so its device
/// is flagged once a second.
const SPAMMER: &str = r#"
local shout = game:GetService("SharedStorage"):WaitForChild("Shout")
while true do
    for _ = 1, 20 do
        shout:FireServer("spam")
    end
    task.wait()
end
"#;

/// A player with the key kept in `folder` and UserId 4242, spamming.
fn spammer(folder: &std::path::Path, port: u16, script: axcenity_core::InstanceId) -> Game {
    let mut joiner = Game::new("1.0");
    joiner.network.set_data_folder(Some(folder.to_path_buf()));
    joiner.scripts.set_user_id(4242.0);
    // The host's LocalScript, as this device runs it once it joins.
    joiner.network.set_client_scripts(vec![crate::ScriptCode {
        instance: script,
        path: "scripts/spam.client.lua".to_owned(),
        source: SPAMMER.to_owned(),
    }]);
    join_udp(&mut joiner, port);
    joiner
}

/// Frames until `done`, or fails after `seconds`.
fn run_for(
    host: &mut Game,
    joiner: &mut Game,
    seconds: u64,
    what: &str,
    done: impl Fn(&Game) -> bool,
) {
    let start = Instant::now();
    while !done(host) {
        assert!(
            start.elapsed() < Duration::from_secs(seconds),
            "timed out waiting for {what}\nhost: {:?}\njoiner: {:?}",
            host.output,
            joiner.output
        );
        host.frame();
        joiner.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_proved_player_who_leaves_and_rejoins_keeps_their_flags() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-carry-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    let mut host = Game::new("1.0");
    let shout = host.world.create(ClassName::RemoteEvent).unwrap();
    host.world.set_name(shout, "Shout").unwrap();
    host.world
        .set_parent(shout, Some(host.world.replicated_storage()))
        .unwrap();
    let script = host.world.create(ClassName::LocalScript).unwrap();
    host.world
        .set_parent(script, Some(host.world.starter_player_scripts()))
        .unwrap();
    let port = host.host_udp();
    let mut first = spammer(&folder, port, script);
    run_for(&mut host, &mut first, 15, "three flags", |host| {
        host.network.flag_count() >= 3
    });
    let flags = host.network.flag_count();
    assert!(flags < 5, "{flags}");
    first
        .network
        .disconnect(&mut first.world, &mut first.scripts);
    run_for(&mut host, &mut first, 5, "them to leave", |host| {
        host.players().len() == 1
    });
    // Back with the same key: the flags they left with still count, so
    // fewer new ones kick them.
    let mut back = spammer(&folder, port, script);
    run_for(&mut host, &mut back, 15, "the kick", |host| {
        host.said("flagged 5 times in a minute")
    });
    assert!(
        host.said(&format!(
            "rejoined: {flags} flags from their last connection still count"
        )),
        "{:?}",
        host.output
    );
    assert!(
        host.network.flag_count() < flags + 5,
        "{}",
        host.network.flag_count()
    );
    let _ = std::fs::remove_dir_all(&folder);
}
