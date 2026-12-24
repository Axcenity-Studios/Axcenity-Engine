//! Hosting and joining between two games in this process, over real UDP
//! on this computer and over the loopback.

use std::time::Duration;
use web_time::Instant;

use axcenity_core::{ClassName, Value, World};
use axcenity_script::{OutputKind, ScriptRuntime};

use super::*;
use crate::handshake::unique_name;
use axcenity_script::JoinInfo;

/// One running copy of a game: its world, scripts and network.
struct Game {
    world: World,
    scripts: ScriptRuntime,
    network: Network,
    /// Everything printed and logged, as text.
    output: Vec<String>,
}

const SECONDS: f64 = 1.0 / 60.0;

impl Game {
    /// A game of "Castle" at `version`, whose player on this device has
    /// joined. A host answers LAN searches on a free port, so tests running
    /// at once never share one (EA08-6); [`Game::searching`] finds it.
    fn new(version: &str) -> Game {
        Game::with_discovery(version, 0)
    }

    /// A game that searches the LAN on `host`'s discovery port.
    fn searching(version: &str, host: &Game) -> Game {
        let port = host
            .network
            .discovery_port()
            .expect("the host answers LAN searches");
        Game::with_discovery(version, port)
    }

    fn with_discovery(version: &str, discovery: u16) -> Game {
        let mut world = World::new();
        let mut scripts = ScriptRuntime::new();
        // Starting a LocalScript is when this device's player joins.
        let script = world.create(ClassName::LocalScript).unwrap();
        world
            .set_parent(script, Some(world.starter_player_scripts()))
            .unwrap();
        scripts.start_script(&mut world, script, "scripts/start.client.lua", "");
        let network = Network::new(GameInfo {
            name: "Castle".to_owned(),
            version: version.to_owned(),
        })
        .with_discovery_port(discovery);
        Game {
            world,
            scripts,
            network,
            output: Vec::new(),
        }
    }

    fn start(&mut self, path: &str, source: &str) {
        let (class, service) = if path.ends_with(".client.lua") {
            (ClassName::LocalScript, self.world.starter_player_scripts())
        } else {
            (ClassName::Script, self.world.server_script_service())
        };
        let script = self.world.create(class).unwrap();
        self.world.set_parent(script, Some(service)).unwrap();
        self.scripts
            .start_script(&mut self.world, script, path, source);
        self.collect();
    }

    /// One frame: network receive, scripts, network send.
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

    /// The names in `Players`, sorted.
    fn players(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .world
            .get(self.world.players())
            .unwrap()
            .children()
            .iter()
            .filter_map(|&id| self.world.get(id))
            .filter(|player| player.class() == ClassName::Player)
            .map(|player| player.name().to_owned())
            .collect();
        names.sort();
        names
    }

    fn said(&self, text: &str) -> bool {
        self.output.iter().any(|line| line.contains(text))
    }

    fn host_udp(&mut self) -> u16 {
        self.network
            .host(&mut self.world, &mut self.scripts, Some(0), None, true)
            .expect("a free port")
    }
}

/// Runs frames of both games (about 60 a second, as real UDP needs real
/// time) until `done`, or fails after five seconds.
fn run_until(a: &mut Game, b: &mut Game, what: &str, done: impl Fn(&Game, &Game) -> bool) {
    let start = Instant::now();
    while !done(a, b) {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "timed out waiting for {what}\nhost: {:?}\njoiner: {:?}",
            a.output,
            b.output
        );
        a.frame();
        b.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn two_players_on_one_computer_join_over_udp_and_see_each_other_in_players() {
    let mut host = Game::new("1.0");
    host.start(
        "scripts/welcome.server.lua",
        r#"game.Players.PlayerAdded:Connect(function(player)
            print("added " .. player.Name)
        end)"#,
    );
    let port = host.host_udp();
    let mut joiner = Game::new("1.0");
    joiner
        .network
        .join(
            &mut joiner.world,
            &mut joiner.scripts,
            &format!("127.0.0.1:{port}"),
            None,
        )
        .unwrap();

    run_until(&mut host, &mut joiner, "both rosters", |a, b| {
        a.players().len() == 2 && b.players().len() == 2
    });
    assert_eq!(host.players(), ["Player", "Player2"]);
    assert_eq!(joiner.players(), ["Player", "Player2"]);
    // The joiner's own player is the one the host numbered.
    let local = joiner.scripts.local_player().unwrap();
    assert_eq!(joiner.world.get(local).unwrap().name(), "Player2");
    assert!(joiner.network.is_joined());
    assert!(host.said("added Player2"), "{:?}", host.output);
    assert!(host.said("Player2 joined."), "{:?}", host.output);
}

#[test]
fn a_player_joins_over_a_websocket_as_a_web_page_does() {
    let mut host = Game::new("1.0");
    host.network.set_websocket_port(Some(0));
    host.host_udp();
    let port = host
        .network
        .hosted_websocket_port()
        .expect("a WebSocket port");
    let mut joiner = Game::new("1.0");
    joiner
        .network
        .join(
            &mut joiner.world,
            &mut joiner.scripts,
            &format!("ws://127.0.0.1:{port}"),
            None,
        )
        .unwrap();

    run_until(&mut host, &mut joiner, "both rosters", |a, b| {
        a.players().len() == 2 && b.players().len() == 2
    });
    assert!(joiner.network.is_joined());
    assert!(host.said("Player2 joined."), "{:?}", host.output);

    joiner
        .network
        .disconnect(&mut joiner.world, &mut joiner.scripts);
    run_until(&mut host, &mut joiner, "the leave", |a, _| {
        a.players().len() == 1
    });
}

#[test]
fn a_password_isnt_sent_over_ws_to_the_internet() {
    let mut joiner = Game::new("1.0");
    let joined = joiner.network.join(
        &mut joiner.world,
        &mut joiner.scripts,
        "ws://203.0.113.7:47801",
        Some("secret".to_owned()),
    );
    let said = format!("{joined:?} {:?}", joiner.output);
    assert!(said.contains("wss://"), "{said}");
}

#[test]
fn a_version_mismatch_is_refused_with_a_clear_reason_on_both_sides() {
    let mut host = Game::new("1.0");
    let port = host.host_udp();
    let mut joiner = Game::new("2.0");
    joiner.start(
        "scripts/menu.client.lua",
        r#"game:GetService("NetworkService").ConnectionFailed:Connect(function(reason)
            print("failed: " .. reason)
        end)"#,
    );
    joiner
        .network
        .join(
            &mut joiner.world,
            &mut joiner.scripts,
            &format!("127.0.0.1:{port}"),
            None,
        )
        .unwrap();

    run_until(&mut host, &mut joiner, "the refusal", |a, b| {
        b.said("failed:") && a.said("refused")
    });
    assert!(
        joiner.said(
            "failed: Version mismatch: the server runs version 1.0 of \"Castle\" and you have \
             version 2.0."
        ),
        "{:?}",
        joiner.output
    );
    assert!(
        host.said("refused a player with version 2.0 of \"Castle\": this server runs version 1.0"),
        "{:?}",
        host.output
    );
    assert_eq!(host.players(), ["Player"]);
    assert_eq!(joiner.players(), ["Player"]);
    assert!(!joiner.network.is_joined());
}

#[test]
fn a_script_joins_through_network_service_and_leaving_fires_player_removing() {
    let mut host = Game::new("1.0");
    host.start(
        "scripts/goodbye.server.lua",
        r#"game.Players.PlayerRemoving:Connect(function(player)
            print("removing " .. player.Name)
        end)"#,
    );
    let port = host.host_udp();
    let mut joiner = Game::new("1.0");
    joiner.start(
        "scripts/menu.client.lua",
        &format!(r#"game:GetService("NetworkService"):Join("127.0.0.1:{port}")"#),
    );
    run_until(&mut host, &mut joiner, "the join", |a, b| {
        a.players().len() == 2 && b.players().len() == 2
    });

    joiner.start(
        "scripts/leave.client.lua",
        r#"game:GetService("NetworkService"):Disconnect()"#,
    );
    run_until(&mut host, &mut joiner, "the leave", |a, b| {
        a.players().len() == 1 && b.players().len() == 1
    });
    assert!(host.said("removing Player2"), "{:?}", host.output);
    assert!(host.said("Player2 left."), "{:?}", host.output);
    assert_eq!(joiner.players(), ["Player2"]);
}

#[test]
fn the_loopback_joins_like_udp() {
    let mut host = Game::new("1.0");
    let mut joiner = Game::new("1.0");
    let client = host
        .network
        .host_in_memory(&mut host.world, &mut host.scripts, true);
    joiner
        .network
        .join_through(&mut joiner.world, &mut joiner.scripts, client, None);
    for _ in 0..10 {
        host.frame();
        joiner.frame();
    }
    assert_eq!(host.players(), ["Player", "Player2"]);
    assert_eq!(joiner.players(), ["Player", "Player2"]);

    // The host stops: the joiner is told, and the host leaves its Players.
    host.network.disconnect(&mut host.world, &mut host.scripts);
    for _ in 0..5 {
        host.frame();
        joiner.frame();
    }
    assert_eq!(host.players(), ["Player"]);
    assert_eq!(joiner.players(), ["Player2"]);
    assert!(
        joiner.said("The server closed the connection."),
        "{:?}",
        joiner.output
    );
}

#[test]
fn a_wrong_password_and_a_full_game_are_refused() {
    let mut host = Game::new("1.0");
    let players = host.world.players();
    host.world
        .set_property(players, "MaxPlayers", Value::Number(2.0))
        .unwrap();
    let port = host
        .network
        .host(
            &mut host.world,
            &mut host.scripts,
            Some(0),
            Some("moat".to_owned()),
            true,
        )
        .unwrap();
    let address = format!("127.0.0.1:{port}");

    let mut wrong = Game::new("1.0");
    let password = Some("drawbridge".to_owned());
    wrong
        .network
        .join(&mut wrong.world, &mut wrong.scripts, &address, password)
        .unwrap();
    run_until(&mut host, &mut wrong, "the refusal", |_, b| {
        b.said("Wrong password.")
    });

    let mut first = Game::new("1.0");
    let password = Some("moat".to_owned());
    first
        .network
        .join(&mut first.world, &mut first.scripts, &address, password)
        .unwrap();
    run_until(&mut host, &mut first, "the join", |a, _| {
        a.players().len() == 2
    });

    let mut second = Game::new("1.0");
    let password = Some("moat".to_owned());
    second
        .network
        .join(&mut second.world, &mut second.scripts, &address, password)
        .unwrap();
    run_until(&mut host, &mut second, "the refusal", |_, b| {
        b.said("The game is full (2 of 2 players).")
    });
}

#[test]
fn find_lan_games_lists_a_game_hosted_on_this_computer() {
    let mut host = Game::new("1.0");
    let port = host.host_udp();
    // The searcher uses the host's discovery port, as every game does.
    let mut searcher = Game::searching("1.0", &host);
    searcher.start(
        "scripts/browser.client.lua",
        r#"local games = game:GetService("NetworkService"):FindLanGames()
        for _, found in games do
            print(table.concat({ found.Name, found.Version, found.Address,
                tostring(found.Players), tostring(found.MaxPlayers), tostring(found.HasPassword) }, "|"))
        end
        print("searched " .. #games)"#,
    );
    run_until(&mut host, &mut searcher, "the search", |_, b| {
        b.said("searched")
    });
    let listed = searcher
        .output
        .iter()
        .find(|line| line.starts_with("Castle"))
        .unwrap_or_else(|| panic!("nothing found: {:?}", searcher.output));
    assert!(listed.starts_with("Castle|1.0|"), "{listed}");
    assert!(listed.ends_with(&format!(":{port}|1|8|false")), "{listed}");
    assert!(searcher.said("searched 1"), "{:?}", searcher.output);
}

/// This computer's address on its network, if it has one: the one its
/// packets to the internet would leave from (none are sent).
fn network_address() -> Option<std::net::Ipv4Addr> {
    let socket = std::net::UdpSocket::bind((std::net::Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect(("192.0.2.1", 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

/// Another computer on the LAN: its search reaches the host at this
/// computer's network address, as its broadcast does, not the loopback;
/// the game is listed at that address and can be joined there.
#[test]
fn a_search_from_the_network_lists_the_game_at_its_network_address_and_joins_it() {
    let Some(lan) = network_address() else {
        eprintln!("skipped: this computer has no network address");
        return;
    };
    let mut host = Game::new("1.0");
    let port = host.host_udp();
    let discovery = host.network.discovery_port().unwrap();
    let mut search = LanSearch::start(discovery, "Castle")
        .unwrap()
        .asking_only(lan);
    let found = loop {
        host.frame();
        if let Some(found) = search.update(Duration::from_secs_f64(SECONDS)) {
            break found;
        }
        std::thread::sleep(Duration::from_millis(16));
    };
    let [game] = found.as_slice() else {
        panic!("one game: {found:?}\nhost: {:?}", host.output);
    };
    assert_eq!(game.address, format!("{lan}:{port}"));
    assert_eq!((game.players, game.max_players), (1, 8));

    let mut joiner = Game::new("1.0");
    joiner
        .network
        .join(&mut joiner.world, &mut joiner.scripts, &game.address, None)
        .unwrap();
    run_until(&mut host, &mut joiner, "the join", |a, b| {
        a.players().len() == 2 && b.players().len() == 2
    });
}

/// The check by hand for a game on the LAN showing on another computer.
/// Host `crates/samples/projects/part` on one computer (`cargo run -p
/// axcenity-player -- --host crates/samples/projects/part`), then on another on the
/// same network run `cargo test -p axcenity-net -- --ignored --nocapture
/// a_game_hosted_on_another_computer`.
#[test]
#[ignore = "needs crates/samples/projects/part hosted on another computer on the LAN"]
fn a_game_hosted_on_another_computer_shows_in_a_lan_search() {
    let mut search = LanSearch::start(DISCOVERY_PORT, "Hello Part").unwrap();
    let found = loop {
        if let Some(found) = search.update(Duration::from_millis(50)) {
            break found;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    println!("found: {found:?}");
    let here = network_address().map(std::net::IpAddr::V4);
    assert!(
        found.iter().any(|game| {
            let ip = game.address.parse::<std::net::SocketAddr>().unwrap().ip();
            !ip.is_loopback() && Some(ip) != here
        }),
        "no game from another computer: {found:?}"
    );
}

#[test]
fn hosting_on_a_taken_port_fires_connection_failed() {
    let mut first = Game::new("1.0");
    let port = first.host_udp();
    let mut second = Game::new("1.0");
    second.start(
        "scripts/menu.client.lua",
        &format!(
            r#"local NetworkService = game:GetService("NetworkService")
            NetworkService.ConnectionFailed:Connect(function(reason) print(reason) end)
            NetworkService:Host({port})"#
        ),
    );
    second.frame();
    assert!(
        second.said(&format!("Can't host on port {port}")),
        "{:?}",
        second.output
    );
    assert!(!second.network.is_hosting());
}

#[test]
fn a_taken_name_gets_a_number() {
    let taken = ["Player", "Player2", "Knight"];
    assert_eq!(unique_name("Player", taken.iter().copied()), "Player3");
    assert_eq!(unique_name("Knight", taken.iter().copied()), "Knight2");
    assert_eq!(unique_name("Squire", taken.iter().copied()), "Squire");
    assert_eq!(unique_name("  ", taken.iter().copied()), "Player3");
}

/// `name`'s number in the repository's `releases/formats.toml`, which the
/// release tools copy into each release record.
fn released_format(name: &str) -> u32 {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../releases/formats.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    text.lines()
        .find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == name).then(|| value.trim().parse().unwrap())
        })
        .unwrap_or_else(|| panic!("releases/formats.toml has no `{name}`"))
}

#[test]
fn the_release_files_list_this_network_protocol() {
    assert_eq!(released_format("network_protocol"), PROTOCOL_VERSION);
}

#[test]
fn the_release_files_list_this_replay_format() {
    assert_eq!(released_format("replay"), crate::replay::REPLAY_VERSION);
}

#[test]
fn a_secured_host_keeps_its_certificate_and_its_join_link_joins_it() {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-net-cert-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    let mut host = Game::new("1.0");
    host.network.set_data_folder(Some(folder.clone()));
    let port = host.host_udp();
    host.collect();
    let fingerprint = host.network.fingerprint().expect("hosted secured");
    assert!(host.said(&format!("#{fingerprint}")), "{:?}", host.output);

    let mut joiner = Game::new("1.0");
    let link = crate::join_link(&format!("127.0.0.1:{port}"), &fingerprint);
    joiner
        .network
        .join(&mut joiner.world, &mut joiner.scripts, &link, None)
        .unwrap();
    run_until(&mut host, &mut joiner, "the secured join", |a, b| {
        a.players().len() == 2 && b.players().len() == 2
    });
    assert_eq!(host.network.tokens_issued(), 1);

    // Hosting again from the same data folder: the same certificate, so
    // players who joined before still trust it.
    host.network.disconnect(&mut host.world, &mut host.scripts);
    host.host_udp();
    assert_eq!(host.network.fingerprint(), Some(fingerprint));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_lan_host_is_not_secured_and_still_joins() {
    let mut host = Game::new("1.0");
    host.network.set_secure(false);
    let port = host.host_udp();
    host.collect();
    assert!(host.network.fingerprint().is_none());
    assert!(host.said("not secured"), "{:?}", host.output);
    let mut joiner = Game::new("1.0");
    joiner
        .network
        .join(
            &mut joiner.world,
            &mut joiner.scripts,
            &format!("127.0.0.1:{port}"),
            None,
        )
        .unwrap();
    run_until(&mut host, &mut joiner, "the LAN join", |a, b| {
        a.players().len() == 2 && b.players().len() == 2
    });
    assert_eq!(host.network.tokens_issued(), 0);
}

#[test]
fn a_secured_host_asks_its_router_to_forward_the_port_and_removes_it_on_stopping() {
    use crate::port_map::tests::{FakePmp, OUTSIDE, silent};
    let router = FakePmp::start(false);
    let mut host = Game::new("1.0");
    host.network.set_port_mapping(true);
    host.network.map_gateways = Some(crate::port_map::Gateways {
        ssdp: silent(),
        pmp: Some(vec![router.address]),
        wait: Duration::from_millis(100),
    });
    let port = host.host_udp();
    let start = Instant::now();
    while host.network.public_address().is_none() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "no mapping: {:?}",
            host.output
        );
        host.frame();
        std::thread::sleep(Duration::from_millis(10));
    }
    let outside = std::net::SocketAddr::from((OUTSIDE, port));
    assert_eq!(host.network.public_address(), Some(outside));
    let fingerprint = host.network.fingerprint().unwrap();
    assert!(
        host.said(&format!(
            "The router forwards {outside} to this game (PCP); players on the internet join \
             with axcenity://join/{outside}#{fingerprint}"
        )),
        "{:?}",
        host.output
    );
    host.network.disconnect(&mut host.world, &mut host.scripts);
    assert_eq!(host.network.public_address(), None);
    let removed = router
        .asked()
        .iter()
        .filter(|(_, _, lifetime)| *lifetime == 0)
        .count();
    assert_eq!(removed, 2, "UDP and TCP removed: {:?}", router.asked());
}

#[test]
fn a_lan_host_never_asks_its_router() {
    use crate::port_map::tests::FakePmp;
    let router = FakePmp::start(false);
    let mut host = Game::new("1.0");
    host.network.set_port_mapping(true);
    host.network.set_secure(false);
    host.network.map_gateways = Some(crate::port_map::Gateways {
        ssdp: crate::port_map::tests::silent(),
        pmp: Some(vec![router.address]),
        wait: Duration::from_millis(100),
    });
    host.host_udp();
    for _ in 0..20 {
        host.frame();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(router.asked().is_empty());
    assert!(!host.said("router"), "{:?}", host.output);
}

/// A relay on a free port, and a host of "Castle" on it with its code.
fn relayed_host() -> (axcenity_relay::Relay, String, Game) {
    let relay = axcenity_relay::Relay::start(axcenity_relay::RelaySettings {
        port: 0,
        ..Default::default()
    })
    .expect("a free port");
    let address = format!("127.0.0.1:{}", relay.port());
    let mut host = Game::new("1.0");
    host.network.set_relay(Some(address.clone()));
    host.host_udp();
    let start = Instant::now();
    while host.network.join_code().is_none() {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "no join code: {:?}",
            host.output
        );
        host.frame();
        std::thread::sleep(Duration::from_millis(10));
    }
    (relay, address, host)
}

#[test]
fn a_player_joins_by_code_through_the_relay() {
    let (relay, address, mut host) = relayed_host();
    let code = host.network.join_code().unwrap().to_owned();
    assert!(
        host.said(&format!("/{code}#")),
        "the join link: {:?}",
        host.output
    );
    let mut joiner = Game::new("1.0");
    joiner.network.set_relay(Some(address.clone()));
    // No direct path: everything goes through the relay.
    joiner.network.set_punching(false);
    let shown = format!("{}-{}", &code[..3], &code[3..]).to_lowercase();
    joiner
        .network
        .join(&mut joiner.world, &mut joiner.scripts, &shown, None)
        .unwrap();
    run_until(&mut host, &mut joiner, "the relayed join", |a, b| {
        a.players().len() == 2 && b.players().len() == 2
    });
    let relay_address: std::net::SocketAddr = address.parse().unwrap();
    assert_eq!(joiner.network.route(), Some(Route::Relayed(relay_address)));
    assert!(joiner.said("through the relay"), "{:?}", joiner.output);
    assert_eq!(relay.players(), 1);

    // The game goes on through the relay: a chat-free check that the
    // joiner still hears the host a second later.
    for _ in 0..60 {
        host.frame();
        joiner.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(joiner.network.is_joined());
}

#[test]
fn a_join_by_code_punches_a_direct_path_when_it_can() {
    let (_relay, address, mut host) = relayed_host();
    let code = host.network.join_code().unwrap().to_owned();
    let fingerprint = host.network.fingerprint().unwrap();
    let mut joiner = Game::new("1.0");
    // The host's link: the relay, the code and the fingerprint.
    let link = crate::join_link(&format!("{address}/{code}"), &fingerprint);
    joiner
        .network
        .join(&mut joiner.world, &mut joiner.scripts, &link, None)
        .unwrap();
    run_until(&mut host, &mut joiner, "the punched join", |a, b| {
        a.players().len() == 2 && b.players().len() == 2
    });
    // On one computer the host's address as the relay sees it is reachable.
    assert!(
        matches!(joiner.network.route(), Some(Route::Punched(_))),
        "{:?}",
        joiner.network.route()
    );
}

#[test]
fn a_wrong_code_or_fingerprint_is_refused_with_why() {
    let (_relay, address, mut host) = relayed_host();
    let code = host.network.join_code().unwrap().to_owned();
    let mut joiner = Game::new("1.0");
    joiner.start(
        "scripts/menu.client.lua",
        r#"game:GetService("NetworkService").ConnectionFailed:Connect(function(reason)
            print("failed: " .. reason)
        end)"#,
    );
    joiner.network.set_relay(Some(address.clone()));
    let other = if code == "ZZZZZZ" { "YYYYYY" } else { "ZZZZZZ" };
    joiner
        .network
        .join(&mut joiner.world, &mut joiner.scripts, other, None)
        .unwrap();
    run_until(&mut host, &mut joiner, "the refusal", |_, b| {
        b.said("failed:")
    });
    assert!(
        joiner.said("No game is hosted with the code"),
        "{:?}",
        joiner.output
    );

    let wrong = crate::join_link(&format!("{address}/{code}"), &"ab".repeat(32));
    joiner.output.clear();
    joiner
        .network
        .join(&mut joiner.world, &mut joiner.scripts, &wrong, None)
        .unwrap();
    run_until(&mut host, &mut joiner, "the wrong certificate", |_, b| {
        b.said("failed:")
    });
    assert!(
        joiner.said("isn't the one you expected"),
        "{:?}",
        joiner.output
    );

    // A code with no relay to look it up on.
    let mut lost = Game::new("1.0");
    let err = lost
        .network
        .join(&mut lost.world, &mut lost.scripts, &code, None)
        .unwrap_err();
    assert!(err.contains("which relay"), "{err}");
}

/// A LocalScript that prints what `GetJoinInfo` returns each time
/// `JoinInfoChanged` fires.
const JOIN_INFO_SCRIPT: &str = r#"local network = game:GetService("NetworkService")
network.JoinInfoChanged:Connect(function()
    local info = network:GetJoinInfo()
    print("join info: " .. tostring(info.Address) .. " " .. tostring(info.Link)
        .. " " .. tostring(info.Code) .. " " .. tostring(info.PublicAddress))
end)"#;

#[test]
fn a_host_tells_its_scripts_what_players_join_with() {
    let mut host = Game::new("1.0");
    host.start("scripts/menu.client.lua", JOIN_INFO_SCRIPT);
    let port = host.host_udp();
    host.frame();
    let info = host.network.join_info();
    let address = info.address.clone().expect("an address");
    assert!(address.ends_with(&format!(":{port}")), "{address}");
    let fingerprint = host.network.fingerprint().unwrap();
    assert_eq!(
        info.link.as_deref(),
        Some(crate::join_link(&address, &fingerprint).as_str())
    );
    assert_eq!(info.code, None);
    assert!(
        host.said(&format!(
            "join info: {address} axcenity://join/{address}#{fingerprint} nil nil"
        )),
        "{:?}",
        host.output
    );

    // The link joins.
    let mut joiner = Game::new("1.0");
    joiner
        .network
        .join(
            &mut joiner.world,
            &mut joiner.scripts,
            info.link.as_deref().unwrap(),
            None,
        )
        .unwrap();
    run_until(&mut host, &mut joiner, "the join by link", |a, b| {
        a.players().len() == 2 && b.players().len() == 2
    });
    // A joined device hosts nothing, so it has nothing to show.
    assert_eq!(joiner.network.join_info(), JoinInfo::default());

    // Stopping empties it, and the script hears so.
    host.network.disconnect(&mut host.world, &mut host.scripts);
    host.frame();
    assert!(host.said("join info: nil nil nil nil"), "{:?}", host.output);
}

#[test]
fn a_lan_host_has_an_address_but_no_link() {
    let mut host = Game::new("1.0");
    host.network.set_secure(false);
    let port = host.host_udp();
    host.frame();
    let info = host.network.join_info();
    assert!(info.address.unwrap().ends_with(&format!(":{port}")));
    assert_eq!(info.link, None);
}

#[test]
fn a_relayed_host_shows_its_code_and_a_link_through_the_relay() {
    let (_relay, address, host) = relayed_host();
    let code = host.network.join_code().unwrap().to_owned();
    let fingerprint = host.network.fingerprint().unwrap();
    let info = host.network.join_info();
    assert_eq!(
        info.code.as_deref(),
        Some(format!("{}-{}", &code[..3], &code[3..]).as_str())
    );
    assert_eq!(
        info.link,
        Some(crate::join_link(&format!("{address}/{code}"), &fingerprint))
    );
}

#[test]
fn hosting_in_memory_has_nothing_to_join_with() {
    let mut host = Game::new("1.0");
    let _own = host
        .network
        .host_in_memory(&mut host.world, &mut host.scripts, true);
    host.frame();
    assert_eq!(host.network.join_info(), JoinInfo::default());
}

/// Joins `host` on `port` as `user_id` and runs `line` on its console.
fn console_from(host: &mut Game, port: u16, discovery: u16, user_id: f64, line: &str) -> Game {
    let mut joiner = Game::with_discovery("1.0", discovery);
    joiner.scripts.set_user_id(user_id);
    joiner
        .network
        .join(
            &mut joiner.world,
            &mut joiner.scripts,
            &format!("127.0.0.1:{port}"),
            None,
        )
        .unwrap();
    run_until(host, &mut joiner, "the join", |a, _| a.players().len() == 2);
    assert!(joiner.network.send_console_command(line));
    for _ in 0..20 {
        host.frame();
        joiner.frame();
        std::thread::sleep(Duration::from_millis(5));
    }
    joiner
}

const GIVE: &str = r#"
local ConsoleService = game:GetService("ConsoleService")
ConsoleService.AllowedUserIds = {7}
ConsoleService:RegisterCommand("give", "Gives coins", function(player, amount)
    print("gave", player.Name, amount)
end)
"#;

#[test]
fn only_a_player_who_proved_their_user_id_runs_console_commands() {
    // Secured: the player's key proves UserId 7.
    let mut host = Game::with_discovery("1.0", 47950);
    host.start("scripts/console.server.lua", GIVE);
    let port = host.host_udp();
    console_from(&mut host, port, 47951, 7.0, "give 5");
    assert!(host.said("Player2 ran `give 5`"), "{:?}", host.output);

    // Not secured: anyone can say they're 7, so nobody is taken at their
    // word.
    let mut host = Game::with_discovery("1.0", 47952);
    host.start("scripts/console.server.lua", GIVE);
    host.network.set_secure(false);
    let port = host.host_udp();
    console_from(&mut host, port, 47953, 7.0, "give 9");
    assert!(!host.said("Player2 ran `give 9`"), "{:?}", host.output);
    assert!(
        host.said("warning: Player2 may not run `give 9`: their UserId isn't verified"),
        "{:?}",
        host.output
    );
}

#[test]
fn names_are_cleaned_and_bounded() {
    use crate::handshake::{MAX_HELLO_BYTES, Message, check_bounds, clean_name};
    assert_eq!(
        clean_name("Bob\nPlayer2 was flagged"),
        "BobPlayer2 was flagged"
    );
    assert_eq!(clean_name("Bo\u{200B}b"), "Bob");
    assert_eq!(clean_name("\u{202E}evil\u{202C} "), "evil");
    assert_eq!(clean_name("Zoë 🎮"), "Zoë 🎮");
    let hello = |name: &str, password: Option<&str>| Message::Hello {
        protocol: 0,
        game: String::new(),
        version: String::new(),
        name: name.to_owned(),
        password: password.map(str::to_owned),
        user_id: 0,
        defaults: 0,
        rejoin: 0,
        content: String::new(),
        room: String::new(),
    };
    assert!(check_bounds(Some(&hello(&"é".repeat(32), None)), 200).is_ok());
    let long = check_bounds(Some(&hello(&"x".repeat(10_000), None)), 10_100).unwrap_err();
    assert!(
        long.to_player.starts_with("That name is too long"),
        "{long:?}"
    );
    // Hidden characters don't count, so they can't pad a name either.
    let padded = format!("{}{}", "a".repeat(32), "\u{200B}".repeat(10));
    assert!(check_bounds(Some(&hello(&padded, None)), 200).is_ok());
    let password = check_bounds(Some(&hello("Bob", Some(&"p".repeat(129)))), 300).unwrap_err();
    assert!(password.to_player.starts_with("That password is too long"));
    let big = check_bounds(Some(&hello("Bob", None)), MAX_HELLO_BYTES + 1).unwrap_err();
    assert_eq!(big.to_player, "The join request is too big.");
}

/// A joiner named `name` on `discovery`, joining `address`.
fn joiner(name: &str, discovery: u16, address: &str) -> Game {
    let mut game = Game::with_discovery("1.0", discovery);
    game.scripts.rename_local_player(&mut game.world, name);
    game.network
        .join(&mut game.world, &mut game.scripts, address, None)
        .unwrap();
    game
}

#[test]
fn a_host_refuses_a_huge_name_and_cleans_the_others() {
    let mut host = Game::with_discovery("1.0", 47960);
    let port = host.host_udp();
    let address = format!("127.0.0.1:{port}");

    let mut huge = joiner(&"x".repeat(10_000), 47961, &address);
    run_until(&mut host, &mut huge, "the refusal", |_, b| {
        b.said("That name is too long")
    });

    let mut forger = joiner("Bob\nPlayer2 was flagged", 47962, &address);
    run_until(&mut host, &mut forger, "the join", |a, _| {
        a.players().contains(&"BobPlayer2 was flagged".to_owned())
    });

    let mut bob = joiner("Bob", 47963, &address);
    run_until(&mut host, &mut bob, "the join", |a, _| {
        a.players().contains(&"Bob".to_owned())
    });
    let mut lookalike = joiner("Bo\u{200B}b", 47964, &address);
    run_until(&mut host, &mut lookalike, "the join", |a, _| {
        a.players().contains(&"Bob2".to_owned())
    });
}

// ---- Axcenity Shield Phase 3: hosting requirements -------------------------

fn shield_profile(game: &mut Game, profile: &str) {
    let text = format!(r#"{{ "format_version": 1, "profile": "{profile}" }}"#);
    game.network
        .set_shield_policy(axcenity_shield::Policy::parse(&text).unwrap());
}

fn join_udp(joiner: &mut Game, port: u16) {
    joiner.start(
        "scripts/menu.client.lua",
        r#"game:GetService("NetworkService").ConnectionFailed:Connect(function(reason)
            print("failed: " .. reason)
        end)"#,
    );
    joiner
        .network
        .join(
            &mut joiner.world,
            &mut joiner.scripts,
            &format!("127.0.0.1:{port}"),
            None,
        )
        .unwrap();
}

#[test]
fn under_strict_a_secured_server_takes_a_player_whose_key_proves_them_and_moves_characters() {
    let mut host = Game::new("1.0");
    shield_profile(&mut host, "Strict");
    let port = host.host_udp();
    assert!(host.network.fingerprint().is_some(), "secured by default");
    let mut joiner = Game::new("1.0");
    join_udp(&mut joiner, port);
    run_until(&mut host, &mut joiner, "the join", |a, b| {
        a.players().len() == 2 && b.players().len() == 2
    });
    // The profile says what it does, and does it.
    host.output.extend(host.network.take_log());
    assert!(
        host.said("Shield's Strict profile: refusing unsecured joins from outside the local network, refusing players whose identity nothing proved, moving players' characters on the server, refusing players whose game content isn't the server's"),
        "{:?}",
        host.output
    );
    assert!(server_moves_characters(&host.world));
    // A Script can't turn it back off while the policy requires it.
    let players = host.world.players();
    host.world
        .set_property(
            players,
            "CharacterAuthority",
            Value::String("Client".to_owned()),
        )
        .unwrap();
    host.frame();
    assert!(server_moves_characters(&host.world));
    assert!(host.said("CharacterAuthority"), "{:?}", host.output);
    assert!(host.network.shield().evidence().is_empty());
}

#[test]
fn under_strict_an_unproved_player_is_refused_with_why_on_both_sides_and_kept_as_evidence() {
    let mut host = Game::new("1.0");
    host.network.set_secure(false);
    shield_profile(&mut host, "Strict");
    let port = host.host_udp();
    let mut joiner = Game::new("1.0");
    join_udp(&mut joiner, port);
    run_until(&mut host, &mut joiner, "the refusal", |a, b| {
        b.said("failed:") && a.said("verified_identity")
    });
    assert!(
        joiner.said("failed: This game only takes players whose identity is proved"),
        "{:?}",
        joiner.output
    );
    // The host was told up front that this would happen.
    assert!(
        host.said("this server isn't secured, so nothing proves who players are and Shield's Strict profile refuses everyone who joins over the network"),
        "{:?}",
        host.output
    );
    assert_eq!(host.players(), ["Player"]);
    assert!(!joiner.network.is_joined());
    let event = host
        .network
        .shield()
        .evidence()
        .recent()
        .find(|event| event.rule.name == axcenity_shield::JOIN_UNVERIFIED)
        .expect("kept as evidence");
    assert_eq!(event.outcome, axcenity_shield::Outcome::Rejected);
    assert_eq!(event.player.identity, axcenity_shield::Identity::Unverified);
    assert_eq!(host.network.flag_count(), 0);
}

#[test]
fn under_enhanced_an_unsecured_server_takes_players_on_its_local_network_and_says_so() {
    let mut host = Game::new("1.0");
    host.network.set_secure(false);
    shield_profile(&mut host, "Enhanced");
    let port = host.host_udp();
    host.output.extend(host.network.take_log());
    assert!(
        host.said("this server isn't secured, so Shield's Enhanced profile lets in only players on its local network"),
        "{:?}",
        host.output
    );
    let mut joiner = Game::new("1.0");
    join_udp(&mut joiner, port);
    run_until(&mut host, &mut joiner, "the join", |a, b| {
        a.players().len() == 2 && b.players().len() == 2
    });
    // Enhanced recommends server-moved characters; it doesn't require them.
    assert!(!server_moves_characters(&host.world));
}

#[test]
fn an_unsecured_connection_is_local_only_from_a_local_address_never_through_the_relay() {
    use crate::transport::unsecured_link;
    use axcenity_shield::Link;
    for local in [
        "127.0.0.1:5000",
        "192.168.1.20:5000",
        "10.0.0.3:5000",
        "[fe80::1]:5000",
    ] {
        assert_eq!(
            unsecured_link(Some(local.parse().unwrap())),
            Link::LocalNetwork,
            "{local}"
        );
    }
    for far in [
        "8.8.8.8:5000",
        "[2001:db8::1]:5000",
        "[fd61:7872::1:2]:5000",
    ] {
        assert_eq!(
            unsecured_link(Some(far.parse().unwrap())),
            Link::Internet,
            "{far}"
        );
    }
    assert_eq!(unsecured_link(None), Link::Internet);
}

#[path = "shield_abuse_tests.rs"]
mod abuse;

#[test]
fn a_script_ban_of_a_player_nothing_proved_kicks_them_instead() {
    // Shield Phase 8: an unsecured host's joiner could have said any
    // UserId, so a Script's ban takes them out but bans no one.
    let mut host = Game::new("1.0");
    host.network.set_secure(false);
    let port = host.host_udp();
    let mut joiner = Game::new("1.0");
    join_udp(&mut joiner, port);
    run_until(&mut host, &mut joiner, "the join", |a, b| {
        a.players().len() == 2 && b.players().len() == 2
    });
    host.scripts
        .run_command(
            &mut host.world,
            r#"local Shield = game:GetService("ShieldService")
            Shield:Ban(game:GetService("Players").Player2, "cheated", 1)"#,
        )
        .unwrap();
    run_until(&mut host, &mut joiner, "the kick", |a, _| {
        a.players().len() == 1
    });
    assert!(host.network.shield().bans().is_empty());
    let kept = host
        .network
        .shield()
        .evidence()
        .recent()
        .find(|event| event.rule.name == axcenity_shield::ACTION)
        .expect("kept as evidence");
    assert!(kept.reason.contains("nothing proved"), "{}", kept.reason);
    assert_eq!(
        kept.context.get("decided_by"),
        Some(&axcenity_shield::EvidenceValue::Text(
            axcenity_shield::SCRIPT.to_owned()
        ))
    );
    // The host's own player isn't Shield's to act on.
    host.scripts
        .run_command(
            &mut host.world,
            r#"game:GetService("ShieldService"):Kick(game:GetService("Players").Player, "me")"#,
        )
        .unwrap();
    host.frame();
    assert!(
        host.said("warning: ShieldService:Kick: the host's own player"),
        "{:?}",
        host.output
    );
}
