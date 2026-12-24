use std::ffi::OsString;

use super::*;
use crate::arguments::ENVIRONMENT;

fn parse(arguments: &[&str]) -> Result<Arguments> {
    Arguments::parse(arguments.iter().map(OsString::from))
}

#[test]
fn the_game_port_and_password_can_come_in_any_order() {
    let parsed = parse(&["--port", "4000", "games/castle", "--password", "moat"]).unwrap();
    assert_eq!(
        parsed,
        Arguments {
            game: Some(PathBuf::from("games/castle")),
            port: Some(4000),
            password: Some("moat".to_owned()),
            bench: None,
            bench_clients: 0,
            bench_report: None,
            max_players: None,
            kick_flags: None,
            stats: None,
            stats_file: None,
            insecure: false,
            data: None,
            store: None,
            hub: None,
            hub_join: None,
            hub_secret: None,
            hub_name: None,
            relay: None,
            no_port_map: false,
            websocket: None,
            emulate: None,
            character_authority: None,
            tick_rate: None,
            idle_tick_rate: None,
            health: None,
            json_log: false,
            lan_discovery: false,
            script_memory: None,
            shield_evidence: None,
            shield_replay: None,
            shield_policy: None,
            shield_dry_run: false,
            require_signed_by: None,
            shield_export: None,
            shield_rules: None,
            shield_rules_key: None,
            rcon: None,
            rcon_password: None,
            master_url: None,
            server_mode: None,
            one_world: false,
            max_rooms: None,
            players_per_room: None,
            idle_room_timeout: None,
            players_change_rooms: false,
        }
    );
    assert_eq!(
        parse(&["castle", "--require-signed-by", "0123456789ABCDEF"])
            .unwrap()
            .require_signed_by
            .as_deref(),
        Some("0123456789abcdef")
    );
    assert!(parse(&["castle", "--require-signed-by", "0123"]).is_err());
    assert!(parse(&["castle", "--require-signed-by", "not-hex-not-hex-not"]).is_err());
    // Shield Phase 10: a bundle needs the key it's checked with.
    let both = parse(&[
        "castle",
        "--shield-rules",
        "castle.shield-rules.json",
        "--shield-rules-key",
        "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3",
    ])
    .unwrap();
    assert_eq!(
        both.shield_rules.as_deref(),
        Some(std::path::Path::new("castle.shield-rules.json"))
    );
    assert!(both.shield_rules_key.is_some());
    assert!(parse(&["castle", "--shield-rules", "castle.shield-rules.json"]).is_err());
    assert!(parse(&["castle", "--shield-rules-key", "key.pub"]).is_err());
    assert!(parse(&["castle", "--shield-export"]).is_err());
    assert_eq!(
        parse(&["castle", "--shield-export", "out.shield-export.json"])
            .unwrap()
            .shield_export
            .as_deref(),
        Some(std::path::Path::new("out.shield-export.json"))
    );
    assert!(
        parse(&["castle", "--shield-dry-run"])
            .unwrap()
            .shield_dry_run
    );
    assert_eq!(
        parse(&["castle", "--script-memory", "2048"])
            .unwrap()
            .script_memory,
        Some(2048)
    );
    assert!(parse(&["castle", "--script-memory", "lots"]).is_err());
    // Shield Phase 5.
    assert_eq!(
        parse(&["castle", "--shield-evidence", "OFF"])
            .unwrap()
            .shield_evidence,
        Some(None)
    );
    assert_eq!(
        parse(&["castle", "--shield-evidence", "logs/shield"])
            .unwrap()
            .shield_evidence,
        Some(Some(PathBuf::from("logs/shield")))
    );
    assert!(parse(&["castle", "--shield-evidence"]).is_err());
    let replay = parse(&[
        "castle",
        "--shield-replay",
        "match.replay",
        "--shield-policy",
        "strict.json",
    ])
    .unwrap();
    assert_eq!(replay.shield_replay, Some(PathBuf::from("match.replay")));
    assert_eq!(replay.shield_policy, Some(PathBuf::from("strict.json")));
    let err = parse(&["castle", "--shield-policy", "strict.json"]).unwrap_err();
    assert!(
        err.to_string().contains("only goes with --shield-replay"),
        "{err}"
    );
    assert!(parse(&["castle", "--lan-discovery"]).unwrap().lan_discovery);
    let insecure = parse(&["castle", "--insecure", "--data", "keys"]).unwrap();
    assert!(insecure.insecure);
    assert!(parse(&["castle", "--no-port-map"]).unwrap().no_port_map);
    assert_eq!(
        parse(&["castle", "--store", "shared.sqlite3"])
            .unwrap()
            .store,
        Some(PathBuf::from("shared.sqlite3"))
    );
    assert!(parse(&["castle", "--store"]).is_err());
    // The panel's variable fills it in; a flag still wins.
    let store_env =
        |name: &str| (name == "AXC_STORE_PATH").then(|| "data/store.sqlite3".to_owned());
    let from_env =
        Arguments::parse_with_env(["castle"].iter().map(OsString::from), store_env).unwrap();
    assert_eq!(from_env.store, Some(PathBuf::from("data/store.sqlite3")));
    let flag_wins = Arguments::parse_with_env(
        ["castle", "--store", "mine.sqlite3"]
            .iter()
            .map(OsString::from),
        store_env,
    )
    .unwrap();
    assert_eq!(flag_wins.store, Some(PathBuf::from("mine.sqlite3")));
    // The game's hub (RP-03): one server runs it, the others join it,
    // all with the same secret.
    let no_env = |_: &str| None;
    let with = |words: &[&str]| Arguments::parse_with_env(words.iter().map(OsString::from), no_env);
    let host = with(&[
        "castle",
        "--hub",
        "0.0.0.0:47830",
        "--hub-secret",
        "twelve-chars!",
    ])
    .unwrap();
    assert_eq!(host.hub, "0.0.0.0:47830".parse().ok());
    assert_eq!(
        with(&["castle", "--hub", "47830", "--hub-secret", "twelve-chars!"])
            .unwrap()
            .hub,
        "127.0.0.1:47830".parse().ok()
    );
    let joiner = with(&[
        "castle",
        "--hub-join",
        "192.168.1.20:47830",
        "--hub-secret",
        "twelve-chars!",
        "--hub-name",
        "eu-1",
    ])
    .unwrap();
    assert_eq!(joiner.hub_join.as_deref(), Some("192.168.1.20:47830"));
    assert_eq!(joiner.hub_name.as_deref(), Some("eu-1"));
    let both = with(&[
        "castle",
        "--hub",
        "47830",
        "--hub-join",
        "192.168.1.20:47830",
        "--hub-secret",
        "twelve-chars!",
    ])
    .unwrap_err();
    assert!(both.to_string().contains("not both"), "{both}");
    let short = with(&["castle", "--hub", "47830", "--hub-secret", "short"]).unwrap_err();
    assert!(short.to_string().contains("--hub-secret"), "{short}");
    assert!(with(&["castle", "--hub-join", "192.168.1.20:47830"]).is_err());
    assert!(
        with(&[
            "castle",
            "--hub",
            "nowhere",
            "--hub-secret",
            "twelve-chars!"
        ])
        .is_err()
    );
    let hub_env = |name: &str| match name {
        "AXC_HUB_JOIN" => Some("10.0.0.5:47830".to_owned()),
        "AXC_HUB_SECRET" => Some("from-the-panel".to_owned()),
        "AXC_HUB_NAME" => Some("panel-1".to_owned()),
        _ => None,
    };
    let from_panel =
        Arguments::parse_with_env(["castle"].iter().map(OsString::from), hub_env).unwrap();
    assert_eq!(from_panel.hub_join.as_deref(), Some("10.0.0.5:47830"));
    assert_eq!(from_panel.hub_secret.as_deref(), Some("from-the-panel"));
    assert_eq!(from_panel.hub_name.as_deref(), Some("panel-1"));
    assert_eq!(
        parse(&["castle", "--health", "8080"]).unwrap().health,
        "127.0.0.1:8080".parse().ok()
    );
    assert!(parse(&["castle", "--health", "0.0.0.0"]).is_err());
    assert!(parse(&["castle", "--log-format", "JSON"]).unwrap().json_log);
    assert!(!parse(&["castle", "--log-format", "text"]).unwrap().json_log);
    assert!(parse(&["castle", "--log-format", "xml"]).is_err());
    let emulate = |text: &str| parse(&["castle", "--emulate", text]).map(|a| a.emulate);
    assert_eq!(
        emulate("75,10,2").unwrap(),
        Some(axcenity_net::Conditions {
            latency: std::time::Duration::from_millis(75),
            jitter: std::time::Duration::from_millis(10),
            loss: 0.02,
        })
    );
    assert_eq!(
        emulate("100").unwrap().unwrap().latency,
        std::time::Duration::from_millis(100)
    );
    for bad in ["", "fast", "75,10,150", "-5", "75,,2", "1,2,3,4"] {
        assert!(emulate(bad).is_err(), "{bad}");
    }

    assert_eq!(
        parse(&["castle", "--character-authority", "SERVER"])
            .unwrap()
            .character_authority
            .as_deref(),
        Some("Server")
    );
    assert!(parse(&["castle", "--character-authority", "both"]).is_err());
    assert_eq!(insecure.data, Some(PathBuf::from("keys")));
    assert!(parse(&["castle", "--data"]).is_err());
}

/// `packaging/server`'s systemd unit and Dockerfile (EA07-12) pass
/// only flags the server takes, so a rename can't break them unseen.
#[test]
fn the_service_samples_use_only_flags_the_server_takes() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packaging/server/");
    for file in ["axcenity-server.service", "Dockerfile"] {
        let text = std::fs::read_to_string(format!("{folder}{file}")).unwrap();
        let line = text
            .lines()
            .find(|line| line.starts_with("ExecStart=") || line.starts_with("ENTRYPOINT"))
            .unwrap_or_else(|| panic!("{file} starts no server"));
        let words: Vec<String> = line
            .split(|c: char| c.is_whitespace() || c == '"' || c == ',' || c == '[' || c == ']')
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect();
        let flags: Vec<&String> = words.iter().filter(|w| w.starts_with("--")).collect();
        assert!(flags.len() >= 4, "{file}: {flags:?}");
        for flag in &flags {
            assert!(
                USAGE.contains(flag.as_str()),
                "{file}: `{flag}` isn't in the usage"
            );
        }
        // The arguments after the program parse as the server's.
        let program = words
            .iter()
            .position(|w| w.ends_with("axcenity-server"))
            .unwrap();
        let parsed = Arguments::parse(words[program + 1..].iter().map(OsString::from))
            .unwrap_or_else(|err| panic!("{file}: {err}"));
        assert!(parsed.json_log && parsed.health.is_some(), "{file}");
    }
}

#[test]
fn the_pelican_egg_starts_the_server_with_flags_and_variables_it_takes() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../packaging/server/egg-axcenity-server.json"
    );
    let egg: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let startup = egg["startup"]
        .as_str()
        .unwrap()
        .replace("{{SERVER_PORT}}", "27015");
    let words: Vec<&str> = startup.split_whitespace().collect();
    assert_eq!(words[0], "./axcenity-server");
    let env = |name: &str| (name == "AXC_WORLD_PATH").then(|| "game".to_owned());
    let parsed = Arguments::parse_with_env(words[1..].iter().map(OsString::from), env).unwrap();
    assert_eq!(parsed.port, Some(27015));
    assert_eq!(parsed.game, Some(PathBuf::from("game")));
    // The panel waits for this before it shows the server as running.
    let done: serde_json::Value =
        serde_json::from_str(egg["config"]["startup"].as_str().unwrap()).unwrap();
    assert_eq!(done["done"], "[READY]");
    let variables = egg["variables"].as_array().unwrap();
    for variable in variables {
        let name = variable["env_variable"].as_str().unwrap();
        assert!(
            ENVIRONMENT.iter().any(|(known, _)| *known == name),
            "the egg sets {name}, which the server doesn't read"
        );
    }
    // Its defaults start the server, with rooms (instanced).
    let defaults = |name: &str| {
        variables
            .iter()
            .find(|variable| variable["env_variable"] == name)
            .and_then(|variable| variable["default_value"].as_str())
            .map(str::to_owned)
    };
    let parsed =
        Arguments::parse_with_env(words[1..].iter().map(OsString::from), defaults).unwrap();
    let rules = parsed.rooms().expect("the egg's servers have rooms");
    assert_eq!(rules, axcenity_net::rooms::RoomRules::default());
    // `single` is one world, whatever the room variables say.
    let single = |name: &str| match name {
        "AXC_SERVER_MODE" => Some("single".to_owned()),
        _ => defaults(name),
    };
    let parsed = Arguments::parse_with_env(words[1..].iter().map(OsString::from), single).unwrap();
    assert_eq!(parsed.rooms(), None);
}

#[test]
fn the_egg_imports_into_pelican_and_pterodactyl() {
    // Pterodactyl's importer stores every key a variable has, so a Pelican-only one
    // (`sort`, `field_type`) fails its import; Pelican doesn't need them. Each
    // variable keeps to the keys both panels read.
    const SHARED: [&str; 7] = [
        "name",
        "description",
        "env_variable",
        "default_value",
        "user_viewable",
        "user_editable",
        "rules",
    ];
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../packaging/server/egg-axcenity-server.json"
    );
    let egg: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(
        egg["meta"]["version"], "PTDL_v2",
        "the format both panels import"
    );
    for variable in egg["variables"].as_array().unwrap() {
        for key in variable.as_object().unwrap().keys() {
            assert!(
                SHARED.contains(&key.as_str()),
                "{}: `{key}` isn't a key both panels import",
                variable["env_variable"]
            );
        }
    }
}

#[test]
fn the_environment_fills_in_flags_the_command_line_leaves_out() {
    let env = |name: &str| {
        match name {
            "AXC_WORLD_PATH" => Some("/home/container/game"),
            "AXC_PORT" => Some("27015"),
            "AXC_TICK_RATE" => Some("30"),
            "AXC_RCON_PASSWORD" => Some("moat-and-walls"),
            "AXC_MASTER_URL" => Some("https://hub.example.com/beat"),
            _ => None,
        }
        .map(str::to_owned)
    };
    let parsed = Arguments::parse_with_env(Vec::<OsString>::new(), env).unwrap();
    assert_eq!(parsed.game, Some(PathBuf::from("/home/container/game")));
    assert_eq!((parsed.port, parsed.tick_rate), (Some(27015), Some(30)));
    // A password alone turns RCON on, on this machine's port 27025.
    assert_eq!(parsed.rcon, "127.0.0.1:27025".parse().ok());
    assert_eq!(parsed.rcon_password.as_deref(), Some("moat-and-walls"));
    assert_eq!(
        parsed.master_url.as_deref(),
        Some("https://hub.example.com/beat")
    );
    // The command line wins.
    let parsed = Arguments::parse_with_env(
        ["castle", "--port", "4000", "--rcon-port", "0.0.0.0:9000"]
            .iter()
            .map(OsString::from),
        env,
    )
    .unwrap();
    assert_eq!(parsed.game, Some(PathBuf::from("castle")));
    assert_eq!(parsed.port, Some(4000));
    assert_eq!(parsed.rcon, "0.0.0.0:9000".parse().ok());
    // A bad value names its variable.
    let err = Arguments::parse_with_env(Vec::<OsString>::new(), |name| {
        (name == "AXC_PORT").then(|| "lots".to_owned())
    })
    .unwrap_err();
    assert!(err.to_string().contains("AXC_PORT"), "{err}");
    // An RCON port needs a password.
    let err = Arguments::parse_with_env(
        ["castle", "--rcon-port", "27025"]
            .iter()
            .map(OsString::from),
        |_| None,
    )
    .unwrap_err();
    assert!(err.to_string().contains("RCON needs a password"), "{err}");
    let err = parse(&["castle", "--master-url", "hub.example.com"]).unwrap_err();
    assert!(err.to_string().contains("--master-url takes"), "{err}");
}

#[test]
fn room_flags_and_their_variables_turn_rooms_on() {
    use axcenity_net::rooms::ServerMode;
    let none = |_: &str| None;
    let one_world = Arguments::parse_with_env(["castle"].iter().map(OsString::from), none);
    assert_eq!(one_world.unwrap().rooms(), None);
    let env = |name: &str| {
        match name {
            "AXC_SERVER_MODE" => Some("lobby"),
            "AXC_MAX_ROOMS" => Some("4"),
            "AXC_PLAYERS_PER_ROOM" => Some("10"),
            "AXC_IDLE_ROOM_TIMEOUT" => Some("5"),
            _ => None,
        }
        .map(str::to_owned)
    };
    let rules = Arguments::parse_with_env(["castle"].iter().map(OsString::from), env)
        .unwrap()
        .rooms()
        .unwrap();
    assert_eq!(rules.mode, ServerMode::Lobby);
    assert_eq!((rules.max_rooms, rules.players_per_room), (4, 10));
    assert_eq!(rules.idle_timeout, Duration::from_secs(5));
    // Any room flag turns rooms on, instanced unless the mode is given;
    // the command line wins.
    let rules = Arguments::parse_with_env(
        ["castle", "--max-rooms", "2"].iter().map(OsString::from),
        none,
    )
    .unwrap()
    .rooms()
    .unwrap();
    assert_eq!(rules.mode, ServerMode::Instanced);
    assert_eq!((rules.max_rooms, rules.players_per_room), (2, 16));
    assert!(!rules.players_change_rooms, "only Scripts move players");
    let rules = Arguments::parse_with_env(
        ["castle", "--players-change-rooms"]
            .iter()
            .map(OsString::from),
        none,
    )
    .unwrap()
    .rooms()
    .unwrap();
    assert!(rules.players_change_rooms);
    let rules = Arguments::parse_with_env(
        ["castle", "--server-mode", "persistent"]
            .iter()
            .map(OsString::from),
        env,
    )
    .unwrap()
    .rooms()
    .unwrap();
    assert_eq!(rules.mode, ServerMode::Persistent);
    // What rooms don't do yet.
    for flag in [
        &["--bench", "60"][..],
        &["--max-players", "8"],
        &["--lan-discovery"],
    ] {
        let mut line = vec!["castle", "--server-mode", "instanced"];
        line.extend_from_slice(flag);
        let err = Arguments::parse_with_env(line.iter().map(OsString::from), none).unwrap_err();
        assert!(err.to_string().contains("doesn't go with rooms"), "{err}");
    }
    let err = parse(&["castle", "--server-mode", "match"]).unwrap_err();
    assert!(err.to_string().contains("--server-mode takes"), "{err}");
    let err = parse(&["castle", "--max-rooms", "0"]).unwrap_err();
    assert!(err.to_string().contains("--max-rooms takes"), "{err}");
}

#[test]
fn a_bad_port_says_what_it_takes() {
    let err = parse(&["castle", "--port", "lots"]).unwrap_err();
    assert!(err.to_string().contains("--port takes a number"), "{err}");
}

#[test]
fn tick_rates_take_frames_a_second_in_range() {
    let parsed = parse(&["castle", "--tick-rate", "30", "--idle-tick-rate", "10"]).unwrap();
    assert_eq!(
        parsed.rates().unwrap(),
        rate::Rates {
            tick: 30,
            idle: Some(10)
        }
    );
    assert_eq!(
        parse(&["castle"]).unwrap().rates().unwrap(),
        rate::Rates::default()
    );
    let err = parse(&["castle", "--tick-rate", "fast"]).unwrap_err();
    assert!(
        err.to_string()
            .contains("--tick-rate takes frames a second"),
        "{err}"
    );
    let err = parse(&["castle", "--tick-rate", "500"]).unwrap_err();
    assert!(err.to_string().contains("from 10 to 240"), "{err}");
    let err = parse(&["castle", "--idle-tick-rate", "90"]).unwrap_err();
    assert!(err.to_string().contains("to the tick rate (60)"), "{err}");
}

#[test]
fn bench_takes_a_frame_count() {
    assert_eq!(
        parse(&["castle", "--bench", "600"]).unwrap().bench,
        Some(600)
    );
    let err = parse(&["castle", "--bench", "0"]).unwrap_err();
    assert!(err.to_string().contains("--bench takes"), "{err}");
}

#[test]
fn bench_clients_go_with_bench() {
    let parsed = parse(&["castle", "--bench", "600", "--bench-clients", "8"]).unwrap();
    assert_eq!(parsed.bench_clients, 8);
    let err = parse(&["castle", "--bench-clients", "8"]).unwrap_err();
    assert!(err.to_string().contains("only goes with --bench"), "{err}");
    let parsed = parse(&["castle", "--bench", "600", "--bench-report", "reports"]).unwrap();
    assert_eq!(parsed.bench_report, Some(PathBuf::from("reports")));
    let err = parse(&["castle", "--bench-report", "reports"]).unwrap_err();
    assert!(err.to_string().contains("only goes with --bench"), "{err}");
}

#[test]
fn max_players_and_stats_take_numbers() {
    let parsed = parse(&["castle", "--max-players", "32", "--stats", "5"]).unwrap();
    assert_eq!((parsed.max_players, parsed.stats), (Some(32), Some(5.0)));
    let parsed = parse(&["castle", "--kick-flags", "0"]).unwrap();
    assert_eq!(parsed.kick_flags, Some(0));
    let err = parse(&["castle", "--kick-flags", "often"]).unwrap_err();
    assert!(err.to_string().contains("--kick-flags takes"), "{err}");
    let err = parse(&["castle", "--max-players", "0"]).unwrap_err();
    assert!(err.to_string().contains("--max-players takes"), "{err}");
    let err = parse(&["castle", "--stats-file", "s.jsonl"]).unwrap_err();
    assert!(err.to_string().contains("only goes with --stats"), "{err}");
}

#[test]
fn a_folder_holding_only_a_built_game_serves_that_game() {
    let root = std::env::temp_dir().join(format!("axc-game-file-in-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    // Build Game's server folder: `game/game.axgame`, no project file.
    let built = root.join("built/game");
    std::fs::create_dir_all(&built).unwrap();
    std::fs::write(built.join("game.axgame"), b"packed").unwrap();
    assert_eq!(game_file_in(built.clone()), built.join("game.axgame"));
    // A project folder is served as a project, even with a packed game
    // left in it.
    let project = root.join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join(axcenity_project::MANIFEST_FILE), b"{}").unwrap();
    std::fs::write(project.join("game.axgame"), b"packed").unwrap();
    assert_eq!(game_file_in(project.clone()), project);
    // A file, or a folder without one, is as given.
    let file = built.join("game.axgame");
    assert_eq!(game_file_in(file.clone()), file);
    assert_eq!(game_file_in(root.join("missing")), root.join("missing"));
    let _ = std::fs::remove_dir_all(&root);
}
