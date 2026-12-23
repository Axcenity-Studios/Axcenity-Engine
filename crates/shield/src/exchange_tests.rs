//! Shield Phase 10, written before the code: a server's evidence and bans
//! go to another as an export file that refuses damage, only bans of
//! identities that mean the same everywhere are taken in, and a rule
//! bundle is believed only when the key the server names signed it, and
//! only when it tightens.

use crate::*;

const NOW: u64 = 1_764_700_000_000;
const DAY: u64 = 24 * 60 * 60 * 1000;

fn at(unix_ms: u64) -> Moment {
    Moment {
        game_seconds: 0.0,
        unix_ms,
    }
}

fn player(user_id: u64, name: &str, identity: Identity) -> BanTarget {
    BanTarget::Player {
        user_id,
        name: name.to_owned(),
        identity,
    }
}

/// A server's bans: a Steam player, a key-proved one, an address range,
/// a Steam ban since lifted and one that ended.
fn their_bans() -> BanList {
    let mut bans = BanList::default();
    let ban = |bans: &mut BanList, target, reason: &str, days, issued| {
        bans.add(NewBan {
            target,
            reason: reason.to_owned(),
            decided_by: "enforcement.steps[2]".to_owned(),
            at: at(issued),
            days,
            session: "their-session".to_owned(),
            evidence: Vec::new(),
        })
        .unwrap()
    };
    ban(
        &mut bans,
        player(76_561_001, "Mallory", Identity::Steam),
        "speed hacking",
        Some(30.0),
        NOW - DAY,
    );
    ban(
        &mut bans,
        player(5_001, "Trudy", Identity::Key),
        "duplicated items",
        None,
        NOW - DAY,
    );
    ban(
        &mut bans,
        BanTarget::Addresses {
            range: "192.0.2.0/24".parse().unwrap(),
        },
        "a flood",
        Some(1.0),
        NOW - DAY,
    );
    let lifted = ban(
        &mut bans,
        player(76_561_002, "Oscar", Identity::Steam),
        "a mistake",
        None,
        NOW - DAY,
    );
    bans.lift(lifted, "console", "it was lag", at(NOW - DAY / 2))
        .unwrap();
    ban(
        &mut bans,
        player(76_561_003, "Eve", Identity::Steam),
        "aimbot",
        Some(1.0),
        NOW - 3 * DAY,
    );
    bans
}

/// A session's evidence: a few flags on Mallory.
fn their_events() -> Vec<SecurityEvent> {
    let session = SessionRef::new("their-session", Hosting::Dedicated, Transport::Secured);
    let mut shield = Shield::new(Policy::standard(), session);
    let mallory = PlayerRef {
        connection: 1,
        user_id: 76_561_001,
        name: "Mallory".to_owned(),
        identity: Identity::Steam,
    };
    for second in 0..3u32 {
        shield.report(
            Moment {
                game_seconds: f64::from(second) * 1.5,
                unix_ms: NOW - DAY + u64::from(second) * 1500,
            },
            &mallory,
            Finding::new(
                rule_id("net.movement.speed"),
                Category::Movement,
                Severity::Medium,
                Confidence::Medium,
                "moved its character faster than it can go",
            )
            .with("speed", EvidenceValue::Number(41.25 + f64::from(second))),
        );
    }
    shield.evidence().recent().cloned().collect::<Vec<_>>()
}

fn about() -> ExportAbout {
    ExportAbout {
        engine: "0.3.0".to_owned(),
        source: "Castle (server 0123-4567-89ab-cdef)".to_owned(),
        game: "Castle".to_owned(),
        profile: Profile::Enhanced,
        revision: 4,
        content: Some("ab".repeat(32)),
        signature: Some("signed by developer key 0123456789abcdef".to_owned()),
        written_unix_ms: NOW,
    }
}

fn export() -> ShieldExport {
    ShieldExport::new(about(), their_events(), their_bans().all().to_vec(), false)
}

#[test]
fn an_export_round_trips_with_its_manifest() {
    let export = export();
    assert_eq!(export.manifest.format, EXPORT_FORMAT);
    assert_eq!(export.manifest.format_version, EXPORT_FORMAT_VERSION);
    assert_eq!(export.manifest.events, 3);
    assert_eq!(export.manifest.bans, 5);
    assert_eq!(
        export.manifest.sessions,
        vec![ExportSession {
            id: "their-session".to_owned(),
            events: 3
        }]
    );
    assert_eq!(export.manifest.events_sha256.len(), 64);
    let text = export.to_json();
    let back = ShieldExport::from_json(&text).unwrap();
    assert_eq!(back, export);
    assert!(text.ends_with('\n'));
    let words = back.describe().join("\n");
    assert!(
        words.contains("Castle (server 0123-4567-89ab-cdef)"),
        "{words}"
    );
    assert!(words.contains("3 event(s) from 1 session(s)"), "{words}");
    assert!(words.contains("5 ban(s)"), "{words}");
    assert!(words.contains("Enhanced profile, revision 4"), "{words}");
}

#[test]
fn a_damaged_or_edited_export_is_refused() {
    let text = export().to_json();
    let refused = |text: &str| ShieldExport::from_json(text).unwrap_err().to_string();

    // An event's number changed after it was written.
    let edited = text.replacen("41.25", "1.25", 1);
    assert_ne!(edited, text);
    assert!(refused(&edited).contains("events"), "{}", refused(&edited));

    // A ban's reason changed.
    let edited = text.replacen("speed hacking", "nothing at all", 1);
    assert!(refused(&edited).contains("bans"), "{}", refused(&edited));

    // A ban taken out, its count left.
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    value["bans"].as_array_mut().unwrap().pop();
    let edited = serde_json::to_string(&value).unwrap();
    assert!(refused(&edited).contains("bans"), "{}", refused(&edited));

    // Cut short in the middle.
    assert!(ShieldExport::from_json(&text[..text.len() / 2]).is_err());

    // Something that isn't an export, or one from a newer engine.
    assert!(refused(r#"{"format_version":1}"#).contains("isn't"));
    let newer = text.replacen(
        &format!("\"format_version\": {EXPORT_FORMAT_VERSION}"),
        "\"format_version\": 99",
        1,
    );
    assert!(refused(&newer).contains("newer"), "{}", refused(&newer));
    // A field nobody knows.
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    value["manifest"]["trusted"] = serde_json::Value::Bool(true);
    assert!(ShieldExport::from_json(&serde_json::to_string(&value).unwrap()).is_err());
}

#[test]
fn importing_takes_only_steam_bans_in_force_and_never_twice() {
    let export = export();
    let mut ours = BanList::default();
    let report = ours.import(&export.manifest.source, &export.bans, NOW);
    assert_eq!(report.added.len(), 1, "{report:?}");
    let ban = ours.get(report.added[0]).unwrap();
    assert!(ban.in_force(NOW));
    assert!(
        matches!(
            ban.target,
            BanTarget::Player {
                user_id: 76_561_001,
                identity: Identity::Steam,
                ..
            }
        ),
        "{ban:?}"
    );
    assert_eq!(ban.reason, "speed hacking");
    assert_eq!(
        ban.until_unix_ms,
        Some(NOW - DAY + 30 * DAY),
        "its end is kept"
    );
    assert!(
        ban.decided_by
            .starts_with("imported from Castle (server 0123-4567-89ab-cdef)"),
        "{}",
        ban.decided_by
    );
    // Why each other one stayed out.
    let skipped = report.skipped.join("\n");
    assert_eq!(report.skipped.len(), 4, "{skipped}");
    assert!(
        skipped.contains("Trudy") && skipped.contains("only on the server"),
        "{skipped}"
    );
    assert!(
        skipped.contains("192.0.2.0/24") && skipped.contains("addresses"),
        "{skipped}"
    );
    assert!(
        skipped.contains("Oscar") && skipped.contains("lifted"),
        "{skipped}"
    );
    assert!(
        skipped.contains("Eve") && skipped.contains("ended"),
        "{skipped}"
    );

    // Again: nothing new.
    let again = ours.import(&export.manifest.source, &export.bans, NOW);
    assert!(again.added.is_empty(), "{again:?}");
    // Lifted here, then imported again: it stays lifted.
    ours.lift(report.added[0], "console", "appealed", at(NOW))
        .unwrap();
    let after_lift = ours.import(&export.manifest.source, &export.bans, NOW + 1);
    assert!(after_lift.added.is_empty(), "{after_lift:?}");
    assert!(
        after_lift
            .skipped
            .iter()
            .any(|why| why.contains("imported before"))
    );
}

#[test]
fn a_shield_import_is_recorded_and_saved_with_the_bans() {
    let session = SessionRef::new("ours", Hosting::Dedicated, Transport::Secured);
    let mut shield = Shield::new(Policy::standard(), session);
    let before = shield.ban_revision();
    let export = export();
    let report = shield.import_bans(at(NOW), &export.manifest.source, &export.bans);
    assert_eq!(report.added.len(), 1);
    assert!(shield.ban_revision() > before, "a host saves them");
    assert!(shield.bans().for_player(76_561_001, NOW).is_some());
    let noted = shield
        .evidence()
        .recent()
        .any(|event| event.reason.contains("imported 1 ban(s) from Castle"));
    assert!(noted, "the import is kept as evidence");
}

/// A minisign key pair, as `minisign -G` would make one, and its public
/// key as the server is told it.
fn keys() -> (minisign::KeyPair, String) {
    let keys = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
    let public = keys.pk.to_base64();
    (keys, public)
}

fn sign(keys: &minisign::KeyPair, bytes: &[u8]) -> String {
    minisign::sign(
        Some(&keys.pk),
        &keys.sk,
        std::io::Cursor::new(bytes),
        Some("axcenity shield rules"),
        None,
    )
    .unwrap()
    .to_string()
}

fn bundle_json(rules: &str) -> String {
    format!(
        r#"{{
  "format_version": 1,
  "name": "Castle community rules",
  "version": 3,
  "issued_unix_ms": {NOW},
  "rules": {rules},
  "blocked_content": {{ "{hash}": "a known speed-hack build" }},
  "revoked_keys": {{ "fedcba9876543210": "a leaked developer key" }}
}}"#,
        hash = "2".repeat(64)
    )
}

#[test]
fn a_bundle_signed_by_the_named_key_is_taken() {
    let (keys, public) = keys();
    let json = bundle_json(r#"{ "game.dash": { "enabled": true, "flag_every_seconds": 2 } }"#);
    let signature = sign(&keys, json.as_bytes());
    let bundle = RuleBundle::verify(json.as_bytes(), &signature, &public).unwrap();
    assert_eq!(bundle.name, "Castle community rules");
    assert_eq!(bundle.version, 3);
    assert!(bundle.blocks_content(&"2".repeat(64)));
    assert!(!bundle.blocks_content(&"3".repeat(64)));
    assert_eq!(
        bundle.revokes_key("FEDCBA9876543210aaaa"),
        Some("a leaked developer key"),
        "a key is matched by its first digits, in either case"
    );
    assert_eq!(bundle.revokes_key("0123456789abcdef"), None);
    // A minisign public key file's text works too.
    let file = format!("untrusted comment: minisign public key\n{public}\n");
    assert!(RuleBundle::verify(json.as_bytes(), &signature, &file).is_ok());
}

#[test]
fn a_bundle_signed_by_another_key_or_edited_after_signing_is_refused() {
    let (keys, public) = keys();
    let (_, someone_else) = self::keys();
    let json = bundle_json("{}");
    let signature = sign(&keys, json.as_bytes());

    let error = RuleBundle::verify(json.as_bytes(), &signature, &someone_else).unwrap_err();
    assert!(matches!(error, BundleError::Signature(_)), "{error}");
    let edited = json.replace("a known speed-hack build", "a fine build");
    let error = RuleBundle::verify(edited.as_bytes(), &signature, &public).unwrap_err();
    assert!(matches!(error, BundleError::Signature(_)), "{error}");
    assert!(error.to_string().contains("signature"), "{error}");
    // Not a key, not a signature.
    assert!(RuleBundle::verify(json.as_bytes(), &signature, "not a key").is_err());
    assert!(RuleBundle::verify(json.as_bytes(), "not a signature", &public).is_err());
}

#[test]
fn a_signed_bundle_that_isnt_one_is_refused_with_why() {
    let (keys, public) = keys();
    let refused = |json: &str| {
        let signature = sign(&keys, json.as_bytes());
        RuleBundle::verify(json.as_bytes(), &signature, &public)
            .unwrap_err()
            .to_string()
    };
    let bad_hash = bundle_json("{}").replace(&"2".repeat(64), "not-a-hash");
    assert!(
        refused(&bad_hash).contains("blocked_content"),
        "{}",
        refused(&bad_hash)
    );
    let short_key = bundle_json("{}").replace("fedcba9876543210", "fedc");
    assert!(
        refused(&short_key).contains("revoked_keys"),
        "{}",
        refused(&short_key)
    );
    let newer = bundle_json("{}").replace("\"format_version\": 1", "\"format_version\": 9");
    assert!(refused(&newer).contains("newer"), "{}", refused(&newer));
    let unknown = bundle_json("{}").replace("\"version\": 3", "\"version\": 3, \"script\": \"x\"");
    assert!(
        refused(&unknown).contains("script"),
        "{}",
        refused(&unknown)
    );
    let nameless = bundle_json("{}").replace("Castle community rules", " ");
    assert!(
        refused(&nameless).contains("name"),
        "{}",
        refused(&nameless)
    );
}

fn applied(policy: &Policy, rules: &str) -> Result<Policy, BundleError> {
    let (keys, public) = keys();
    let json = bundle_json(rules);
    let signature = sign(&keys, json.as_bytes());
    RuleBundle::verify(json.as_bytes(), &signature, &public)
        .unwrap()
        .apply(policy)
}

#[test]
fn a_bundle_only_tightens_the_games_policy() {
    let mut game = Policy::standard();
    game.rules.insert(
        "game.dash".to_owned(),
        RuleSetting {
            enabled: false,
            flag_every_seconds: Some(5.0),
        },
    );
    game.rules.insert(
        "net.movement.speed".to_owned(),
        RuleSetting {
            enabled: true,
            flag_every_seconds: Some(4.0),
        },
    );

    // Turning a rule on and flagging sooner is taken.
    let tighter = applied(
        &game,
        r#"{ "game.dash": { "enabled": true, "flag_every_seconds": 2 } }"#,
    )
    .unwrap();
    assert!(tighter.rules["game.dash"].enabled);
    assert_eq!(tighter.flag_every_seconds("game.dash"), 2.0);
    assert_eq!(
        tighter.rules["net.movement.speed"],
        game.rules["net.movement.speed"]
    );
    assert!(weakened(&game, &tighter).is_empty());

    // Turning one off, or flagging less often, is refused with why.
    let error = applied(&game, r#"{ "net.movement.speed": { "enabled": false } }"#).unwrap_err();
    assert!(matches!(error, BundleError::Loosens { .. }), "{error}");
    assert!(error.to_string().contains("net.movement.speed"), "{error}");
    let error = applied(
        &game,
        r#"{ "net.movement.speed": { "flag_every_seconds": 60 } }"#,
    )
    .unwrap_err();
    assert!(error.to_string().contains("net.movement.speed"), "{error}");
    // A setting the policy refuses is refused too.
    let error = applied(&game, r#"{ "game.dash": { "flag_every_seconds": -1 } }"#).unwrap_err();
    assert!(matches!(error, BundleError::Invalid(_)), "{error}");
}

#[test]
fn a_bundle_says_what_it_changes() {
    let (keys, public) = keys();
    let json = bundle_json(r#"{ "game.dash": { "enabled": true, "flag_every_seconds": 2 } }"#);
    let signature = sign(&keys, json.as_bytes());
    let bundle = RuleBundle::verify(json.as_bytes(), &signature, &public).unwrap();
    let mut game = Policy::standard();
    game.rules.insert(
        "game.dash".to_owned(),
        RuleSetting {
            enabled: false,
            flag_every_seconds: None,
        },
    );
    let words = bundle.changes(&game).join("\n");
    assert!(words.contains("turns game.dash on"), "{words}");
    assert!(
        words.contains("makes game.dash flag at most every 2 s"),
        "{words}"
    );
    assert!(words.contains("refuses 1 known-bad build"), "{words}");
    assert!(words.contains("1 revoked developer key"), "{words}");
}

#[test]
fn a_bundles_bans_are_imported_like_an_exports() {
    let (keys, public) = keys();
    let bans = serde_json::to_string(&their_bans().all()[..1]).unwrap();
    let json = bundle_json("{}").replace(
        "\"rules\": {}",
        &format!("\"rules\": {{}}, \"bans\": {bans}"),
    );
    let signature = sign(&keys, json.as_bytes());
    let bundle = RuleBundle::verify(json.as_bytes(), &signature, &public).unwrap();
    assert_eq!(bundle.bans.len(), 1);
    let mut ours = BanList::default();
    let report = ours.import(&bundle.source(), &bundle.bans, NOW);
    assert_eq!(report.added.len(), 1);
    assert!(
        ours.all()[0]
            .decided_by
            .starts_with("imported from rule bundle Castle community rules"),
        "{}",
        ours.all()[0].decided_by
    );
}

#[test]
fn evidence_is_gathered_for_an_export_newest_sessions_first_up_to_a_limit() {
    let folder =
        std::env::temp_dir().join(format!("shield-export-{}", axcenity_platform::process_id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let events = their_events();
    let mut lines = String::new();
    for event in &events {
        lines.push_str(&event.to_json());
        lines.push('\n');
    }
    lines.push_str("{\"note\":\"full\"}\n");
    std::fs::write(folder.join("shield-older.jsonl"), &lines).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(folder.join("shield-newer.jsonl"), &lines).unwrap();
    std::fs::write(folder.join("notes.txt"), "not evidence").unwrap();

    let all = gather_evidence(&folder, u64::MAX).unwrap();
    assert_eq!(all.events.len(), 6);
    assert_eq!(all.files, 2);
    assert!(!all.cut_short);
    // Only room for one file: the newest is kept.
    let one = gather_evidence(&folder, lines.len() as u64 + 1).unwrap();
    assert_eq!(one.files, 1);
    assert!(one.cut_short);
    assert_eq!(one.events.len(), 3);
    // An export written there reads back through the same door.
    let export = ShieldExport::new(about(), all.events, Vec::new(), all.cut_short);
    let path = folder.join("castle.shield-export.json");
    std::fs::write(&path, export.to_json()).unwrap();
    assert_eq!(read_export_file(&path).unwrap(), export);
    std::fs::write(&path, "{").unwrap();
    assert!(read_export_file(&path).is_err());
    assert!(
        gather_evidence(&folder.join("missing"), u64::MAX)
            .unwrap()
            .events
            .is_empty()
    );
    std::fs::remove_dir_all(folder).unwrap();
}
