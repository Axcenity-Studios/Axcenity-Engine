//! Shield Phase 5's tests, written before the code they test: one
//! catalogue of the engine's rules and their versions, flag cooldowns a
//! policy sets per rule, each player's decaying risk score, and evidence
//! written to JSON Lines files that are removed after the policy's
//! retention.

use std::time::Duration;

use crate::*;

fn at(game_seconds: f64) -> Moment {
    Moment {
        game_seconds,
        unix_ms: 1_764_600_000_000 + (game_seconds * 1000.0) as u64,
    }
}

fn player(connection: u32) -> PlayerRef {
    PlayerRef {
        connection,
        user_id: 4242,
        name: "Mallory".to_owned(),
        identity: Identity::Key,
    }
}

fn finding(name: &str, severity: Severity, confidence: Confidence) -> Finding {
    Finding::new(
        rule_id(name),
        Category::Movement,
        severity,
        confidence,
        "moved its character faster than it can go",
    )
}

fn scratch(name: &str) -> std::path::PathBuf {
    let folder =
        std::env::temp_dir().join(format!("shield-{name}-{}", axcenity_platform::process_id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

// --- The rule catalogue -----------------------------------------------

#[test]
fn every_rule_the_engine_records_under_is_in_the_catalogue_once() {
    let mut names: Vec<&str> = ENGINE_RULES.iter().map(|rule| rule.name).collect();
    names.sort_unstable();
    let count = names.len();
    names.dedup();
    assert_eq!(names.len(), count, "a rule is catalogued once");
    for rule in ENGINE_RULES {
        assert!(
            RuleId::checked(rule.name, rule.version).is_ok(),
            "{}",
            rule.name
        );
        assert!(
            rule.name.starts_with("net.") || rule.name.starts_with("shield."),
            "{}: the engine's rules are net.* and shield.*",
            rule.name
        );
        assert!(!rule.what.is_empty(), "{}: say what it checks", rule.name);
    }
    let shields_own = [
        RULE_ERROR,
        ALLOW_MOVEMENT,
        EXPECT_TELEPORT,
        ALLOW_GAIN,
        REJOIN_CARRIED,
        JOIN_UNSECURED,
        JOIN_UNVERIFIED,
        JOIN_CONTENT,
        CONTENT_DIFFERS,
        CONTENT_SIGNATURE,
        SCRIPT_HTTP,
        "net.event.schema",
        "net.event.cooldown",
        "net.ledger.gain",
        "net.ledger.max",
        "net.ledger.duplicate",
        "net.hit.range",
        "net.hit.position",
    ];
    for name in shields_own.into_iter().chain(PROTOCOL_RULES) {
        assert!(engine_rule(name).is_some(), "{name} isn't in the catalogue");
    }
    assert!(engine_rule("game.dash").is_none());
}

#[test]
fn shield_records_each_rule_at_its_catalogued_version() {
    // Every event Shield makes itself carries the catalogue's version, so
    // raising one there is all it takes.
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    shield.record_protocol_refusal(
        at(1.0),
        None,
        &ProtocolRefusal {
            rule: JOIN_SILENT,
            category: Category::Protocol,
            for_host: "never said who they were".to_owned(),
        },
    );
    shield.expect_teleport(at(2.0), &player(1), 1.0).unwrap();
    for event in shield.evidence().recent() {
        let catalogued = engine_rule(&event.rule.name).expect("catalogued");
        assert_eq!(event.rule.version, catalogued.version, "{}", event.rule);
        assert_eq!(event.category, catalogued.category, "{}", event.rule);
    }
}

// --- Flag cooldowns in the policy -------------------------------------

#[test]
fn a_flag_waits_a_second_for_each_reason_unless_the_policy_says_otherwise() {
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    let speed = "net.movement.speed";
    assert_eq!(shield.policy().flag_every_seconds(speed), 1.0);
    assert!(shield.flag_due(1, speed, "moved too fast", 10.0));
    assert!(!shield.flag_due(1, speed, "moved too fast", 10.5));
    // Another reason, or another player, has its own wait.
    assert!(shield.flag_due(1, "net.movement.wall", "went through a wall", 10.5));
    assert!(shield.flag_due(2, speed, "moved too fast", 10.5));
    assert!(shield.flag_due(1, speed, "moved too fast", 11.0));
    // A player who left starts again (a rejoin is a new connection).
    shield.forget_player(1);
    assert!(shield.flag_due(1, speed, "moved too fast", 11.1));
}

#[test]
fn a_policy_sets_how_often_a_rule_may_flag() {
    let policy = Policy::parse(
        r#"{ "format_version": 1, "rules": {
            "net.movement.speed": { "flag_every_seconds": 3 },
            "net.rate.chat": { "flag_every_seconds": 0.25, "enabled": true }
        } }"#,
    )
    .unwrap();
    assert_eq!(policy.flag_every_seconds("net.movement.speed"), 3.0);
    assert_eq!(policy.flag_every_seconds("net.rate.chat"), 0.25);
    assert_eq!(policy.flag_every_seconds("net.movement.wall"), 1.0);
    // `enabled` is still optional, and on.
    assert!(policy.rule_enabled("net.movement.speed"));
    let mut shield = Shield::new(policy.clone(), SessionRef::default());
    assert!(shield.flag_due(1, "net.movement.speed", "too fast", 0.0));
    assert!(!shield.flag_due(1, "net.movement.speed", "too fast", 2.9));
    assert!(shield.flag_due(1, "net.movement.speed", "too fast", 3.0));
    // Written out and read back the same.
    assert_eq!(Policy::parse(&policy.to_json()).unwrap(), policy);
}

#[test]
fn a_flag_cooldown_out_of_range_or_for_no_engine_rule_is_an_error() {
    for (text, field) in [
        (
            r#"{ "net.movement.speed": { "flag_every_seconds": 0 } }"#,
            "rules.net.movement.speed.flag_every_seconds",
        ),
        (
            r#"{ "net.movement.speed": { "flag_every_seconds": -1 } }"#,
            "rules.net.movement.speed.flag_every_seconds",
        ),
        (
            r#"{ "net.movement.speed": { "flag_every_seconds": 7200 } }"#,
            "rules.net.movement.speed.flag_every_seconds",
        ),
        // A misspelt engine rule would quietly change nothing.
        (
            r#"{ "net.movement.sped": { "enabled": false } }"#,
            "rules.net.movement.sped",
        ),
        (
            r#"{ "shield.nothing": { "flag_every_seconds": 2 } }"#,
            "rules.shield.nothing",
        ),
        (
            r#"{ "net.movement.speed": { "flag_evry_seconds": 2 } }"#,
            "flag_evry_seconds",
        ),
    ] {
        let file = format!(r#"{{ "format_version": 1, "rules": {text} }}"#);
        let err = Policy::parse(&file).unwrap_err().to_string();
        assert!(err.contains(field), "{text}: {err}");
    }
    // A game's own rules may be named anything else.
    assert!(
        Policy::parse(
            r#"{ "format_version": 1, "rules": { "game.dash": { "flag_every_seconds": 5 } } }"#
        )
        .is_ok()
    );
}

#[test]
fn settings_for_the_engines_own_rules_are_not_unknown() {
    let policy = Policy::parse(
        r#"{ "format_version": 1, "rules": {
            "net.movement.speed": { "flag_every_seconds": 2 },
            "game.nothing": { "enabled": false }
        } }"#,
    )
    .unwrap();
    let shield = Shield::new(policy, SessionRef::default());
    assert_eq!(
        shield.settings_for_unknown_rules(),
        vec!["game.nothing".to_owned()]
    );
}

// --- Risk scores ------------------------------------------------------

#[test]
fn a_players_score_weighs_each_flag_by_severity_and_confidence() {
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    assert_eq!(shield.score(1, 0.0), 0.0);
    shield.report(
        at(1.0),
        &player(1),
        finding("net.movement.speed", Severity::Medium, Confidence::Medium),
    );
    let medium = shield.score(1, 1.0);
    assert!(medium > 0.0);
    shield.report(
        at(1.0),
        &player(2),
        finding(
            "net.protocol.unreadable",
            Severity::High,
            Confidence::Certain,
        ),
    );
    assert!(shield.score(2, 1.0) > medium, "surer and worse weighs more");
    // Information never adds to it.
    shield.expect_teleport(at(1.0), &player(3), 1.0).unwrap();
    assert_eq!(shield.score(3, 1.0), 0.0);
    // The event says what the score came to.
    let event = shield
        .evidence()
        .recent()
        .find(|event| event.player.connection == 2)
        .unwrap();
    assert_eq!(event.score, Some(shield.score(2, 1.0)));
    let note = shield.evidence().recent().next().unwrap();
    assert_eq!(note.score, None, "information doesn't score");
    let scores = shield.scores(1.0);
    assert_eq!(scores.iter().map(|(c, _)| *c).collect::<Vec<_>>(), [1, 2]);
}

#[test]
fn a_score_halves_every_half_life_and_never_kicks_by_itself() {
    let mut policy = Policy::standard();
    policy.enforcement.kick_after_flags = 0;
    let mut shield = Shield::new(policy, SessionRef::default());
    for n in 0..50 {
        let action = shield.report(
            at(f64::from(n)),
            &player(1),
            finding(
                "net.protocol.unreadable",
                Severity::Critical,
                Confidence::Certain,
            ),
        );
        assert_eq!(action, None, "Phase 5 scores; it doesn't act on them");
    }
    let now = 49.0;
    let score = shield.score(1, now);
    let later = shield.score(1, now + SCORE_HALF_LIFE_SECONDS);
    assert!((later - score / 2.0).abs() < 1e-9, "{score} then {later}");
    // Long gone, it's forgotten.
    assert!(shield.score(1, now + 100.0 * SCORE_HALF_LIFE_SECONDS) < 1e-6);
}

#[test]
fn a_score_carries_over_a_rejoin_and_goes_when_the_player_is_forgotten() {
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    shield.report(
        at(1.0),
        &player(7),
        finding("net.movement.speed", Severity::Medium, Confidence::Medium),
    );
    let before = shield.score(7, 2.0);
    shield.player_left(at(2.0), 7, Some(4242));
    assert_eq!(shield.score(7, 2.0), 0.0);
    shield.player_joined(at(2.0), &player(8), Some(4242));
    assert_eq!(shield.score(8, 2.0), before);
    shield.forget_player(8);
    assert_eq!(shield.score(8, 2.0), 0.0);
    // No key, nothing carried.
    shield.report(
        at(3.0),
        &player(9),
        finding("net.movement.speed", Severity::Medium, Confidence::Medium),
    );
    shield.player_left(at(3.0), 9, None);
    shield.player_joined(at(3.0), &player(10), Some(4242));
    assert_eq!(shield.score(10, 3.0), 0.0);
}

// --- Evidence files ---------------------------------------------------

#[test]
fn evidence_goes_to_a_json_lines_file_for_the_session() {
    let folder = scratch("evidence-file");
    let session = SessionRef::new("00c0ffee00c0ffee", Hosting::Dedicated, Transport::Unsecured);
    let (file, path) = EvidenceFile::create(&folder, &session.id).unwrap();
    assert_eq!(path, folder.join("shield-00c0ffee00c0ffee.jsonl"));
    let mut shield = Shield::new(Policy::standard(), session);
    shield.set_sink(ThreadSink::spawn(file, 64));
    shield.report(
        at(1.0),
        &player(1),
        finding("net.movement.speed", Severity::Medium, Confidence::Medium),
    );
    shield.expect_teleport(at(2.0), &player(1), 1.0).unwrap();
    drop(shield);
    let text = std::fs::read_to_string(&path).unwrap();
    let events: Vec<SecurityEvent> = text
        .lines()
        .map(|line| SecurityEvent::from_json(line).unwrap())
        .collect();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].rule.name, "net.movement.speed");
    assert_eq!(events[0].session, "00c0ffee00c0ffee");
    assert!(events[0].score.is_some());
    assert_eq!(events[1].rule.name, EXPECT_TELEPORT);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_session_id_never_leaves_the_evidence_folder() {
    let folder = scratch("evidence-name");
    let (_, path) = EvidenceFile::create(&folder, "../../etc/passwd").unwrap();
    assert_eq!(path.parent(), Some(folder.as_path()));
    let name = path.file_name().unwrap().to_str().unwrap();
    assert!(
        name.starts_with("shield-") && name.ends_with(".jsonl"),
        "{name}"
    );
    assert!(!name.contains('/') && !name.contains(".."), "{name}");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn an_evidence_file_stops_at_its_size_limit_and_says_so() {
    let folder = scratch("evidence-limit");
    let (file, path) = EvidenceFile::create(&folder, "limit").unwrap();
    let mut file = file.with_limit(2_000);
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    for n in 0..40 {
        shield.report(
            at(f64::from(n)),
            &player(1),
            finding("net.movement.speed", Severity::Medium, Confidence::Medium),
        );
    }
    for event in shield.evidence().recent() {
        file.write(event);
    }
    file.flush();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.len() <= 2_000 + 512, "{}", text.len());
    let last = text.lines().last().unwrap();
    assert!(
        last.contains("evidence file is full"),
        "the file ends by saying it's full: {last}"
    );
    assert!(file.skipped() > 0);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn evidence_files_older_than_the_retention_are_removed_and_nothing_else() {
    let folder = scratch("evidence-retention");
    let old = folder.join("shield-old.jsonl");
    let new = folder.join("shield-new.jsonl");
    let notes = folder.join("notes.jsonl");
    let other = folder.join("shield-old.txt");
    for path in [&old, &new, &notes, &other] {
        std::fs::write(path, "{}\n").unwrap();
    }
    let now = axcenity_platform::system_now();
    let fifteen_days_ago = now - Duration::from_secs(15 * 24 * 60 * 60);
    for path in [&old, &notes, &other] {
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(fifteen_days_ago)
            .unwrap();
    }
    let removed = remove_expired_evidence(&folder, 14, now).unwrap();
    assert_eq!(removed, 1);
    assert!(!old.exists());
    assert!(new.exists() && notes.exists() && other.exists());
    // A folder that isn't there yet has nothing to remove.
    assert_eq!(
        remove_expired_evidence(&folder.join("missing"), 14, now).unwrap(),
        0
    );
    std::fs::remove_dir_all(folder).unwrap();
}
