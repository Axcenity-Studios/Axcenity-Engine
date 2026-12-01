//! Games over Steam (player-hosted SH3), with fake Steam: every account is
//! in this process, so hosting, joining and leaving run as on real Steam
//! without a Steam client.

use std::rc::Rc;
use std::time::Duration;

use axcenity_core::{ClassName, Value, World};
use axcenity_script::{OutputKind, ScriptRuntime};
use axcenity_steam::{FakeSteamNetwork, Steam};

use super::*;

const SECONDS: f64 = 1.0 / 60.0;

/// One copy of "Castle" signed in to fake Steam as `name`.
struct Game {
    world: World,
    scripts: ScriptRuntime,
    network: Network,
    steam: Rc<Steam>,
    output: Vec<String>,
}

impl Game {
    fn new(steam: &FakeSteamNetwork, name: &str) -> Game {
        let mut world = World::new();
        let mut scripts = ScriptRuntime::new();
        let script = world.create(ClassName::LocalScript).unwrap();
        world
            .set_parent(script, Some(world.starter_player_scripts()))
            .unwrap();
        scripts.start_script(&mut world, script, "scripts/start.client.lua", "");
        let steam = Rc::new(Steam::with_backend(Box::new(steam.sign_in(name))));
        let mut network = Network::new(GameInfo {
            name: "Castle".to_owned(),
            version: "1.0".to_owned(),
        })
        // Steam games never answer LAN searches; a port nobody uses anyway.
        .with_discovery_port(47_950);
        network.set_steam(Some(steam.clone()));
        Game {
            world,
            scripts,
            network,
            steam,
            output: Vec::new(),
        }
    }

    fn start(&mut self, path: &str, source: &str) {
        let script = self.world.create(ClassName::LocalScript).unwrap();
        self.world
            .set_parent(script, Some(self.world.starter_player_scripts()))
            .unwrap();
        self.scripts
            .start_script(&mut self.world, script, path, source);
        self.collect();
    }

    fn frame(&mut self) {
        self.network
            .receive(&mut self.world, &mut self.scripts, SECONDS);
        self.scripts.step(&mut self.world, SECONDS);
        self.network.send(&mut self.world, &mut self.scripts);
        self.collect();
    }

    fn collect(&mut self) {
        for line in self.scripts.take_output() {
            self.output.push(match line.kind {
                OutputKind::Print => line.text,
                OutputKind::Error => format!("error: {}", line.text),
                OutputKind::Warning => format!("warning: {}", line.text),
            });
        }
        self.output.extend(self.network.take_log());
    }

    fn players(&self) -> Vec<(String, f64)> {
        let mut players: Vec<(String, f64)> = self
            .world
            .get(self.world.players())
            .unwrap()
            .children()
            .iter()
            .filter_map(|&id| self.world.get(id))
            .filter(|player| player.class() == ClassName::Player)
            .map(|player| {
                let user_id = match player.property("UserId") {
                    Some(Value::Number(id)) => *id,
                    _ => -1.0,
                };
                (player.name().to_owned(), user_id)
            })
            .collect();
        players.sort_by(|a, b| a.0.cmp(&b.0));
        players
    }

    fn said(&self, text: &str) -> bool {
        self.output.iter().any(|line| line.contains(text))
    }

    fn host(&mut self) -> u16 {
        let port = self
            .network
            .host(&mut self.world, &mut self.scripts, None, None, true)
            .expect("hosting on Steam");
        self.collect();
        port
    }

    fn join(&mut self, host: &Game) {
        let target = format!("steam:{}", host.steam.user());
        self.network
            .join(&mut self.world, &mut self.scripts, &target, None)
            .expect("joining over Steam");
    }
}

/// Frames of every game until `done`, or a failure after 600 frames
/// (fake Steam needs no real time).
fn run_until(games: &mut [&mut Game], what: &str, done: impl Fn(&[&mut Game]) -> bool) {
    for _ in 0..600 {
        if done(games) {
            return;
        }
        for game in games.iter_mut() {
            game.frame();
        }
        // renet's clocks move with the frame's length, not the wall's.
        std::thread::sleep(Duration::from_micros(200));
    }
    let output: Vec<&Vec<String>> = games.iter().map(|game| &game.output).collect();
    panic!("timed out waiting for {what}: {output:#?}");
}

#[test]
fn a_friend_joins_a_game_hosted_on_steam_with_steam_names_and_accounts() {
    let steam = FakeSteamNetwork::new(480);
    let mut alice = Game::new(&steam, "Alice");
    let mut bob = Game::new(&steam, "Bob");
    // Steam only: no UDP port to forward or let through a firewall.
    assert_eq!(alice.host(), 0);
    assert_eq!(alice.network.port(), None);
    assert!(
        alice.said(&format!("players join with steam:{}", alice.steam.user())),
        "{:?}",
        alice.output
    );
    // Friends join through the game's lobby once Steam made it.
    let lobby = lobby_of(&mut alice);
    assert_eq!(
        alice.network.join_info().link,
        Some(format!("steam-lobby:{lobby}"))
    );

    bob.join(&alice);
    run_until(&mut [&mut alice, &mut bob], "Bob's join", |games| {
        games.iter().all(|game| game.players().len() == 2)
    });
    let bob_id = f64::from(bob.steam.user().account_id());
    // Bob's device never said his account (its UserId is 0): the host took
    // it from the Steam connection.
    assert_eq!(bob.scripts.user_id(), 0.0);
    assert!(
        alice.players().contains(&("Bob".to_owned(), bob_id)),
        "{:?}",
        alice.players()
    );
    assert!(
        bob.players().iter().any(|(name, _)| name == "Alice"),
        "{:?}",
        bob.players()
    );
    assert!(bob.said("over Steam"), "{:?}", bob.output);
    assert_eq!(bob.network.route(), Some(Route::Steam));
    // The host plays under its Steam name too.
    assert!(
        alice.players().iter().any(|(name, _)| name == "Alice"),
        "{:?}",
        alice.players()
    );
    assert!(steam.packets_sent() > 0);
}

#[test]
fn joining_a_steam_account_that_isnt_hosting_says_why() {
    let steam = FakeSteamNetwork::new(480);
    let alice = Game::new(&steam, "Alice");
    let mut bob = Game::new(&steam, "Bob");
    bob.start(
        "scripts/menu.client.lua",
        r#"game:GetService("NetworkService").ConnectionFailed:Connect(function(reason)
            print("failed: " .. reason)
        end)"#,
    );
    bob.join(&alice);
    run_until(&mut [&mut bob], "the failure", |games| {
        games[0].said("failed: ")
    });
    assert!(
        bob.said("failed: Nobody is hosting on that Steam account."),
        "{:?}",
        bob.output
    );
}

#[test]
fn a_full_game_on_steam_refuses_with_the_handshakes_words() {
    let steam = FakeSteamNetwork::new(480);
    let mut alice = Game::new(&steam, "Alice");
    let players = alice.world.players();
    alice
        .world
        .set_property(players, "MaxPlayers", Value::Number(1.0))
        .unwrap();
    alice.host();
    let mut bob = Game::new(&steam, "Bob");
    bob.start(
        "scripts/menu.client.lua",
        r#"game:GetService("NetworkService").ConnectionFailed:Connect(function(reason)
            print("failed: " .. reason)
        end)"#,
    );
    bob.join(&alice);
    run_until(&mut [&mut alice, &mut bob], "the refusal", |games| {
        games[1].said("failed: ")
    });
    assert!(bob.said("The game is full"), "{:?}", bob.output);
}

#[test]
fn the_host_stopping_ends_the_game_for_its_players_with_why() {
    let steam = FakeSteamNetwork::new(480);
    let mut alice = Game::new(&steam, "Alice");
    let mut bob = Game::new(&steam, "Bob");
    bob.network.set_rejoin_seconds(0.0);
    alice.host();
    bob.join(&alice);
    run_until(&mut [&mut alice, &mut bob], "Bob's join", |games| {
        games.iter().all(|game| game.players().len() == 2)
    });
    alice
        .network
        .disconnect(&mut alice.world, &mut alice.scripts);
    run_until(&mut [&mut alice, &mut bob], "Bob told", |games| {
        games[1].said("The server closed the connection.")
    });
    run_until(&mut [&mut alice, &mut bob], "Bob alone", |games| {
        games[1].players().len() == 1
    });
    assert!(!bob.said("Trying to rejoin"), "{:?}", bob.output);
}

#[test]
fn a_player_who_leaves_goes_from_the_hosts_players() {
    let steam = FakeSteamNetwork::new(480);
    let mut alice = Game::new(&steam, "Alice");
    let mut bob = Game::new(&steam, "Bob");
    alice.host();
    bob.join(&alice);
    run_until(&mut [&mut alice, &mut bob], "Bob's join", |games| {
        games.iter().all(|game| game.players().len() == 2)
    });
    bob.network.disconnect(&mut bob.world, &mut bob.scripts);
    run_until(&mut [&mut alice, &mut bob], "Bob gone", |games| {
        games[0].players().len() == 1
    });
}

#[test]
fn a_lost_steam_connection_rejoins_the_same_host() {
    let steam = FakeSteamNetwork::new(480);
    let mut alice = Game::new(&steam, "Alice");
    let mut bob = Game::new(&steam, "Bob");
    alice.host();
    bob.join(&alice);
    run_until(&mut [&mut alice, &mut bob], "Bob's join", |games| {
        games.iter().all(|game| game.players().len() == 2)
    });
    steam.cut(bob.steam.user(), "The connection timed out.");
    run_until(&mut [&mut alice, &mut bob], "Bob rejoining", |games| {
        games[1].said("Rejoined the game.")
    });
    assert!(bob.said("Trying to rejoin"), "{:?}", bob.output);
    assert_eq!(alice.players().len(), 2);
}

#[test]
fn hosting_on_steam_and_udp_together_takes_both() {
    let steam = FakeSteamNetwork::new(480);
    let mut alice = Game::new(&steam, "Alice");
    alice.network.set_steam_direct(true);
    alice.network.set_secure(false);
    let port = alice
        .network
        .host(&mut alice.world, &mut alice.scripts, Some(0), None, true)
        .unwrap();
    assert_ne!(port, 0);
    let mut bob = Game::new(&steam, "Bob");
    bob.join(&alice);
    // Carol has no Steam, and joins by address.
    let mut carol = Game::new(&steam, "Carol");
    carol.network.set_steam(None);
    carol
        .network
        .join(
            &mut carol.world,
            &mut carol.scripts,
            &format!("127.0.0.1:{port}"),
            None,
        )
        .unwrap();
    let start = std::time::Instant::now();
    while !(alice.players().len() == 3 && bob.players().len() == 3 && carol.players().len() == 3) {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "{:?}\n{:?}\n{:?}",
            alice.output,
            bob.output,
            carol.output
        );
        alice.frame();
        bob.frame();
        carol.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_steam_target_needs_steam_and_a_steam_id() {
    let steam = FakeSteamNetwork::new(480);
    let mut bob = Game::new(&steam, "Bob");
    let error = bob
        .network
        .join(&mut bob.world, &mut bob.scripts, "steam:alice", None)
        .unwrap_err();
    assert!(error.contains("isn't a Steam host"), "{error}");
    bob.network.set_steam(None);
    let error = bob
        .network
        .join(
            &mut bob.world,
            &mut bob.scripts,
            "steam:76561197960287930",
            None,
        )
        .unwrap_err();
    assert!(error.contains("isn't running on Steam"), "{error}");
}

/// The lobby `game` hosts in, once Steam made it.
fn lobby_of(game: &mut Game) -> axcenity_steam::SteamId {
    for _ in 0..10 {
        if let Some(lobby) = game.network.steam_lobby() {
            return lobby;
        }
        game.frame();
    }
    panic!("no lobby: {:?}", game.output);
}

#[test]
fn a_host_on_steam_opens_a_lobby_friends_join_through_and_invite_to() {
    let steam = FakeSteamNetwork::new(480);
    let mut alice = Game::new(&steam, "Alice");
    alice.start(
        "scripts/invite.client.lua",
        r#"local network = game:GetService("NetworkService")
        print("steam running: " .. tostring(network.SteamRunning))
        network.JoinInfoChanged:Connect(function()
            local link = network:GetJoinInfo().Link
            if link and string.sub(link, 1, 12) == "steam-lobby:" then
                print("link: " .. link)
                network:InviteFriends()
            end
        end)"#,
    );
    alice.host();
    let lobby = lobby_of(&mut alice);
    alice.frame();
    assert!(alice.said("Steam lobby ready"), "{:?}", alice.output);
    assert!(
        alice.said(&format!("link: steam-lobby:{lobby}")),
        "{:?}",
        alice.output
    );
    // The lobby says which game and who hosts; friends see it to join.
    assert_eq!(
        steam.lobby_data(lobby, "axcenity_game").as_deref(),
        Some("Castle")
    );
    assert_eq!(
        steam.lobby_data(lobby, "axcenity_host"),
        Some(alice.steam.user().to_string())
    );
    assert_eq!(
        steam.rich_presence(alice.steam.user(), "connect"),
        Some(format!("+connect_lobby {lobby}"))
    );
    assert_eq!(steam.invites_opened(alice.steam.user()), [lobby]);

    let mut bob = Game::new(&steam, "Bob");
    bob.network
        .join(
            &mut bob.world,
            &mut bob.scripts,
            &format!("steam-lobby:{lobby}"),
            None,
        )
        .unwrap();
    run_until(&mut [&mut alice, &mut bob], "Bob's join", |games| {
        games.iter().all(|game| game.players().len() == 2)
    });
    assert!(bob.said("Joining Steam lobby"), "{:?}", bob.output);
    assert_eq!(
        steam.lobby_members(lobby),
        [alice.steam.user(), bob.steam.user()]
    );
    // Bob's friends can join the same game through him.
    assert_eq!(
        steam.rich_presence(bob.steam.user(), "connect"),
        Some(format!("+connect_lobby {lobby}"))
    );

    // Alice stops: Bob's game ends, both leave the lobby, and nobody shows
    // a game to join.
    bob.network.set_rejoin_seconds(0.0);
    alice
        .network
        .disconnect(&mut alice.world, &mut alice.scripts);
    run_until(&mut [&mut alice, &mut bob], "the lobby gone", |_| {
        steam.lobby_members(lobby).is_empty()
    });
    assert_eq!(steam.rich_presence(alice.steam.user(), "connect"), None);
    assert_eq!(steam.rich_presence(bob.steam.user(), "connect"), None);
}

#[test]
fn accepting_an_invite_in_a_running_game_joins_the_friend() {
    let steam = FakeSteamNetwork::new(480);
    let mut alice = Game::new(&steam, "Alice");
    let mut bob = Game::new(&steam, "Bob");
    alice.host();
    let lobby = lobby_of(&mut alice);
    // Bob is hosting a game of his own when he accepts: he stops it.
    bob.host();
    steam.request_join(bob.steam.user(), lobby);
    run_until(&mut [&mut alice, &mut bob], "Bob's join", |games| {
        games[0].players().len() == 2 && games[1].network.is_joined()
    });
    assert!(bob.said("joining a friend's game"), "{:?}", bob.output);
    assert!(bob.said("Stopped hosting."), "{:?}", bob.output);
}

#[test]
fn a_lobby_of_another_game_or_version_is_refused_before_joining() {
    let steam = FakeSteamNetwork::new(480);
    let mut alice = Game::new(&steam, "Alice");
    alice.host();
    let lobby = lobby_of(&mut alice);
    let mut bob = Game::new(&steam, "Bob");
    bob.start(
        "scripts/menu.client.lua",
        r#"game:GetService("NetworkService").ConnectionFailed:Connect(function(reason)
            print("failed: " .. reason)
        end)"#,
    );
    // App ID 480 is shared by every developer testing on it.
    steam.set_lobby_data(lobby, "axcenity_game", "Tower");
    let target = format!("steam-lobby:{lobby}");
    bob.network
        .join(&mut bob.world, &mut bob.scripts, &target, None)
        .unwrap();
    run_until(&mut [&mut alice, &mut bob], "the refusal", |games| {
        games[1].said("failed: ")
    });
    assert!(
        bob.said("failed: That Steam lobby is for \"Tower\", not \"Castle\"."),
        "{:?}",
        bob.output
    );
    assert_eq!(steam.lobby_members(lobby), [alice.steam.user()]);

    steam.set_lobby_data(lobby, "axcenity_game", "Castle");
    steam.set_lobby_data(lobby, "axcenity_version", "2.0");
    bob.output.clear();
    bob.network
        .join(&mut bob.world, &mut bob.scripts, &target, None)
        .unwrap();
    run_until(&mut [&mut alice, &mut bob], "the refusal", |games| {
        games[1].said("failed: ")
    });
    assert!(
        bob.said("failed: Version mismatch: the host runs version 2.0"),
        "{:?}",
        bob.output
    );
    // No connection was made: the host never saw Bob.
    assert_eq!(alice.players().len(), 1);
}

#[test]
fn a_gone_lobby_and_a_bad_lobby_target_say_why() {
    let steam = FakeSteamNetwork::new(480);
    let mut bob = Game::new(&steam, "Bob");
    bob.start(
        "scripts/menu.client.lua",
        r#"game:GetService("NetworkService").ConnectionFailed:Connect(function(reason)
            print("failed: " .. reason)
        end)"#,
    );
    bob.network
        .join(
            &mut bob.world,
            &mut bob.scripts,
            "steam-lobby:109775240917319999",
            None,
        )
        .unwrap();
    run_until(&mut [&mut bob], "the failure", |games| {
        games[0].said("failed: ")
    });
    assert!(
        bob.said("failed: That Steam lobby is gone"),
        "{:?}",
        bob.output
    );
    let error = bob
        .network
        .join(&mut bob.world, &mut bob.scripts, "steam-lobby:castle", None)
        .unwrap_err();
    assert!(error.contains("isn't a Steam lobby"), "{error}");
    bob.network.set_steam(None);
    let error = bob
        .network
        .join(
            &mut bob.world,
            &mut bob.scripts,
            "steam-lobby:109775240917319999",
            None,
        )
        .unwrap_err();
    assert!(error.contains("isn't running on Steam"), "{error}");
}
