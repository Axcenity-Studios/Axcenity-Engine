//! Shield's Phase 1 tests, written before the code they test: policy
//! parsing and validation, profiles, events and their JSON, evidence,
//! rule registration and checks, enforcement, telemetry and start-up.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::*;

fn at(seconds: f64) -> Moment {
    Moment {
        game_seconds: seconds,
        unix_ms: 1_764_600_000_000 + (seconds * 1000.0) as u64,
    }
}

fn ann() -> PlayerRef {
    PlayerRef {
        connection: 1,
        user_id: 4242,
        name: "Ann".to_owned(),
        identity: Identity::Key,
    }
}

fn speed_finding() -> Finding {
    Finding::new(
        RuleId::new("net.movement.speed", 1),
        Category::Movement,
        Severity::Medium,
        Confidence::Medium,
        "moved its character faster than it can go",
    )
    .observed(Observation::new("speed", 31.0, 18.4, "units/s"))
    .with("position", EvidenceValue::Vector([1.0, 2.0, 3.0]))
}

// ---- Policy files ----------------------------------------------------------

#[test]
fn no_file_is_the_standard_profile() {
    let folder =
        std::env::temp_dir().join(format!("shield-none-{}", axcenity_platform::process_id()));
    std::fs::create_dir_all(&folder).unwrap();
    let policy = Policy::load(&folder).unwrap();
    assert_eq!(policy, Policy::standard());
    assert_eq!(policy.profile, Profile::Standard);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_file_is_read_from_the_project_folder() {
    let folder =
        std::env::temp_dir().join(format!("shield-file-{}", axcenity_platform::process_id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join(POLICY_FILE),
        r#"{ "format_version": 1, "profile": "Basic" }"#,
    )
    .unwrap();
    assert_eq!(Policy::load(&folder).unwrap().profile, Profile::Basic);
    std::fs::write(folder.join(POLICY_FILE), "{ not json").unwrap();
    let error = Policy::load(&folder).unwrap_err();
    assert!(error.to_string().contains("shield.json"), "{error}");
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_smallest_file_names_only_its_format() {
    let policy = Policy::parse(r#"{ "format_version": 1 }"#).unwrap();
    assert_eq!(policy, Policy::standard());
}

#[test]
fn every_profile_parses_by_name() {
    for (name, profile) in [
        ("Basic", Profile::Basic),
        ("Standard", Profile::Standard),
        ("Enhanced", Profile::Enhanced),
        ("Strict", Profile::Strict),
        ("Custom", Profile::Custom),
    ] {
        let text = format!(r#"{{ "format_version": 1, "profile": "{name}" }}"#);
        let policy = Policy::parse(&text).unwrap();
        assert_eq!(policy.profile, profile, "{name}");
        assert_eq!(policy, Policy::profile(profile), "{name}");
    }
}

#[test]
fn overrides_change_only_what_they_name() {
    let policy = Policy::parse(
        r#"{
            "format_version": 1,
            "profile": "Standard",
            "revision": 7,
            "network": { "budgets": { "chat": { "per_second": 4, "burst": 12 } } },
            "enforcement": { "kick_after_flags": 8, "flag_window_seconds": 30 },
            "evidence": { "keep_events": 50, "retention_days": 3 },
            "rules": { "net.rate.chat": { "enabled": false } }
        }"#,
    )
    .unwrap();
    let standard = Policy::standard();
    assert_eq!(policy.revision, 7);
    assert_eq!(policy.network.chat, Budget::new(4.0, 12.0));
    assert_eq!(policy.network.remote, standard.network.remote);
    assert_eq!(policy.network.bytes, standard.network.bytes);
    assert_eq!(policy.enforcement.kick_after_flags, 8);
    assert_eq!(policy.enforcement.flag_window_seconds, 30.0);
    assert_eq!(policy.evidence.keep_events, 50);
    assert_eq!(policy.evidence.retention_days, 3);
    assert!(!policy.rule_enabled("net.rate.chat"));
    assert!(policy.rule_enabled("net.rate.remote"));
}

#[test]
fn a_policy_written_out_reads_back_the_same() {
    let mut policy = Policy::profile(Profile::Strict);
    policy.revision = 3;
    policy.network.stream = Budget::new(20.0, 40.0);
    policy.rules.insert(
        "game.dash".to_owned(),
        RuleSetting {
            enabled: false,
            ..RuleSetting::default()
        },
    );
    let text = policy.to_json();
    assert_eq!(Policy::parse(&text).unwrap(), policy);
}

// ---- Invalid policies ------------------------------------------------------

fn invalid(text: &str) -> PolicyError {
    Policy::parse(text).expect_err(text)
}

#[test]
fn damaged_json_says_where() {
    let error = invalid("{ \"format_version\": 1,\n  \"profile\": }");
    assert!(
        matches!(error, PolicyError::Json { line: 2, .. }),
        "{error:?}"
    );
}

#[test]
fn the_format_version_is_required_and_a_newer_one_is_refused() {
    assert!(matches!(invalid("{}"), PolicyError::Json { .. }));
    let error = invalid(r#"{ "format_version": 99 }"#);
    assert!(
        matches!(error, PolicyError::TooNew { found: 99, .. }),
        "{error:?}"
    );
    assert!(error.to_string().contains("newer"), "{error}");
    assert!(matches!(
        invalid(r#"{ "format_version": 0 }"#),
        PolicyError::Invalid { .. }
    ));
}

#[test]
fn a_typo_is_an_error_not_a_silent_default() {
    // A misspelt field would otherwise leave the default in place without
    // the developer knowing.
    let error = invalid(r#"{ "format_version": 1, "enforcment": {} }"#);
    assert!(error.to_string().contains("enforcment"), "{error}");
    let error = invalid(
        r#"{ "format_version": 1, "network": { "budgets": { "chats": { "per_second": 1, "burst": 1 } } } }"#,
    );
    assert!(error.to_string().contains("chats"), "{error}");
}

#[test]
fn an_unknown_profile_names_the_known_ones() {
    let error = invalid(r#"{ "format_version": 1, "profile": "Paranoid" }"#);
    assert!(matches!(error, PolicyError::UnknownProfile(_)), "{error:?}");
    let message = error.to_string();
    for name in ["Basic", "Standard", "Enhanced", "Strict", "Custom"] {
        assert!(message.contains(name), "{message}");
    }
}

#[test]
fn budgets_must_be_positive_finite_and_hold_a_seconds_worth() {
    for (per_second, burst) in [
        ("0", "10"),
        ("-1", "10"),
        ("1e13", "1e14"),
        ("10", "5"),
        ("10", "0"),
    ] {
        let text = format!(
            r#"{{ "format_version": 1, "network": {{ "budgets": {{ "remote": {{ "per_second": {per_second}, "burst": {burst} }} }} }} }}"#
        );
        let error = Policy::parse(&text).expect_err(&text);
        assert!(
            matches!(&error, PolicyError::Invalid { field, .. } if field.starts_with("network.budgets.remote")),
            "{text}: {error:?}"
        );
    }
}

#[test]
fn enforcement_and_evidence_settings_are_checked() {
    assert!(matches!(
        invalid(r#"{ "format_version": 1, "enforcement": { "flag_window_seconds": 0 } }"#),
        PolicyError::Invalid { field, .. } if field == "enforcement.flag_window_seconds"
    ));
    assert!(matches!(
        invalid(r#"{ "format_version": 1, "evidence": { "keep_events": 0 } }"#),
        PolicyError::Invalid { field, .. } if field == "evidence.keep_events"
    ));
    assert!(matches!(
        invalid(r#"{ "format_version": 1, "evidence": { "keep_events": 100000000 } }"#),
        PolicyError::Invalid { field, .. } if field == "evidence.keep_events"
    ));
    // 0 kicks never: allowed (scripts still hear every flag).
    let policy =
        Policy::parse(r#"{ "format_version": 1, "enforcement": { "kick_after_flags": 0 } }"#)
            .unwrap();
    assert_eq!(policy.enforcement.kick_after_flags, 0);
}

#[test]
fn rule_names_in_a_policy_must_be_rule_names() {
    let error =
        invalid(r#"{ "format_version": 1, "rules": { "Bad Name!": { "enabled": false } } }"#);
    assert!(matches!(error, PolicyError::Invalid { .. }), "{error:?}");
}

// ---- Profiles --------------------------------------------------------------

#[test]
fn standard_profile_is_todays_behaviour() {
    // The numbers `net` used before Shield (MP3a `limits.rs`, `KICK_FLAGS`).
    let policy = Policy::standard();
    let network = &policy.network;
    assert_eq!(network.bytes, Budget::new(256.0 * 1024.0, 1024.0 * 1024.0));
    assert_eq!(network.remote, Budget::new(240.0, 600.0));
    assert_eq!(network.chat, Budget::new(2.0, 8.0));
    assert_eq!(network.console, Budget::new(5.0, 20.0));
    assert_eq!(network.stream, Budget::new(10.0, 30.0));
    assert_eq!(network.datagram, Budget::new(180.0, 360.0));
    assert_eq!(policy.enforcement.kick_after_flags, 5);
    assert_eq!(policy.enforcement.flag_window_seconds, 60.0);
    assert_eq!(policy.requirements, Requirements::default());
    assert!(policy.requirements_in_words().is_empty());
    // Hosts never turned an address away before Shield (Phase 4).
    assert_eq!(policy.cool_off.refusals, 0);
}

#[test]
fn basic_never_kicks_and_stricter_profiles_say_what_they_will_require() {
    assert_eq!(
        Policy::profile(Profile::Basic).enforcement.kick_after_flags,
        0
    );
    // Budgets keep the server safe whatever the profile.
    assert_eq!(
        Policy::profile(Profile::Basic).network,
        Policy::standard().network
    );
    let enhanced = Policy::profile(Profile::Enhanced);
    assert!(enhanced.requirements.secure_connections);
    assert!(!enhanced.requirements.verified_identity);
    let strict = Policy::profile(Profile::Strict);
    assert!(strict.requirements.secure_connections);
    assert!(strict.requirements.verified_identity);
    assert!(strict.requirements.server_moved_characters);
    // Hosts say what these make them do (Phase 3).
    assert_eq!(strict.requirements_in_words().len(), 4);
    assert_eq!(Policy::profile(Profile::Custom), {
        let mut custom = Policy::standard();
        custom.profile = Profile::Custom;
        custom
    });
}

#[test]
fn every_traffic_kind_has_a_reason_and_room_for_a_game_client() {
    let network = Policy::standard().network;
    for kind in Traffic::ALL {
        assert!(!kind.reason().is_empty());
        let budget = network.budget(kind);
        assert!(budget.burst >= budget.per_second, "{kind:?}");
    }
    assert!(network.budget(Traffic::Datagram).per_second >= 120.0);
    assert!(network.budget(Traffic::Bytes).per_second >= 64.0 * 1024.0);
}

// ---- Rule IDs --------------------------------------------------------------

#[test]
fn rule_ids_are_lowercase_dotted_names_with_a_version() {
    for good in ["net.rate.chat", "game.dash-limit", "a", "combat.hit_range2"] {
        assert!(RuleId::checked(good, 1).is_ok(), "{good}");
    }
    for bad in [
        "",
        "Net.rate",
        "has space",
        "trailing.",
        ".leading",
        "x".repeat(65).as_str(),
    ] {
        assert!(RuleId::checked(bad, 1).is_err(), "{bad:?}");
    }
    assert!(RuleId::checked("net.rate.chat", 0).is_err());
    assert_eq!(
        RuleId::new("net.rate.chat", 2).to_string(),
        "net.rate.chat@2"
    );
}

// ---- Events and their JSON -------------------------------------------------

#[test]
fn an_event_carries_everything_the_brief_asks_for() {
    let mut shield = Shield::new(
        Policy::standard(),
        SessionRef::new("s-1", Hosting::Dedicated, Transport::Secured),
    );
    shield.report(at(12.5), &ann(), speed_finding());
    let event = shield.evidence().recent().next().unwrap().clone();
    assert_eq!(event.session, "s-1");
    assert_eq!(event.player, ann());
    assert_eq!(event.category, Category::Movement);
    assert_eq!(event.rule, RuleId::new("net.movement.speed", 1));
    assert_eq!(event.at, at(12.5));
    assert_eq!(event.severity, Severity::Medium);
    assert_eq!(event.confidence, Confidence::Medium);
    let observed = event.observed.as_ref().unwrap();
    assert_eq!((observed.observed, observed.expected), (31.0, 18.4));
    assert_eq!(
        event.context.get("position"),
        Some(&EvidenceValue::Vector([1.0, 2.0, 3.0]))
    );
    assert_eq!(event.outcome, Outcome::Reported);
    // Kept for the policy's 14 days by default.
    assert_eq!(
        event.retention.keep_until_unix_ms,
        Some(at(12.5).unix_ms + 14 * 24 * 60 * 60 * 1000)
    );
    assert_eq!(event.policy_revision, 0);
}

#[test]
fn events_go_to_json_and_back_unchanged() {
    let mut shield = Shield::new(
        Policy::standard(),
        SessionRef::new("s-1", Hosting::Listen, Transport::Steam),
    );
    let finding = speed_finding()
        .with("seat", EvidenceValue::Instance(77))
        .with("running", EvidenceValue::Bool(true))
        .with("state", EvidenceValue::Text("Freefall".to_owned()));
    shield.report(at(1.0), &ann(), finding);
    let event = shield.evidence().recent().next().unwrap().clone();
    let json = event.to_json();
    assert!(json.contains("\"category\":\"movement\""), "{json}");
    assert!(
        json.contains("\"rule\":{\"name\":\"net.movement.speed\",\"version\":1}"),
        "{json}"
    );
    assert!(json.contains("\"identity\":\"key\""), "{json}");
    assert_eq!(SecurityEvent::from_json(&json).unwrap(), event);
}

#[test]
fn severities_and_confidences_are_ordered() {
    assert!(Severity::Info < Severity::Low);
    assert!(Severity::Low < Severity::Medium);
    assert!(Severity::High < Severity::Critical);
    assert!(Confidence::Low < Confidence::Medium);
    assert!(Confidence::High < Confidence::Certain);
}

// ---- Evidence --------------------------------------------------------------

#[test]
fn evidence_keeps_the_newest_events_up_to_the_policy_and_counts_the_rest() {
    let mut policy = Policy::standard();
    policy.evidence.keep_events = 3;
    policy.enforcement.kick_after_flags = 0;
    let mut shield = Shield::new(policy, SessionRef::default());
    for i in 0..5 {
        shield.report(at(f64::from(i)), &ann(), speed_finding());
    }
    let evidence = shield.evidence();
    assert_eq!(evidence.len(), 3);
    assert_eq!(evidence.evicted(), 2);
    let times: Vec<f64> = evidence.recent().map(|e| e.at.game_seconds).collect();
    assert_eq!(times, vec![4.0, 3.0, 2.0], "newest first");
    // Each event has its own number, in order, even after eviction.
    let ids: Vec<u64> = evidence.recent().map(|e| e.id).collect();
    assert_eq!(ids, vec![5, 4, 3]);
}

#[test]
fn evidence_is_found_by_player() {
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    let mut bob = ann();
    bob.connection = 2;
    bob.user_id = 7;
    bob.name = "Bob".to_owned();
    shield.report(at(1.0), &ann(), speed_finding());
    shield.report(at(2.0), &bob, speed_finding());
    shield.report(at(3.0), &ann(), speed_finding());
    assert_eq!(shield.evidence().for_user(4242).count(), 2);
    assert_eq!(shield.evidence().for_user(7).count(), 1);
    assert_eq!(shield.evidence().for_user(1).count(), 0);
}

// ---- Rules and checks ------------------------------------------------------

/// A developer's rule: dashes may be at most `limit` units.
struct DashLimit {
    limit: f64,
    calls: Arc<Mutex<u32>>,
}

impl Rule for DashLimit {
    fn id(&self) -> RuleId {
        RuleId::new("game.dash", 2)
    }
    fn category(&self) -> Category {
        Category::Movement
    }
    fn check(&mut self, _input: &RuleInput, claim: &Claim) -> Result<Verdict, String> {
        *self.calls.lock().unwrap() += 1;
        let Some(distance) = claim.number("distance") else {
            return Err("a dash claim needs a distance".to_owned());
        };
        if distance <= self.limit {
            Ok(Verdict::Pass)
        } else {
            Ok(Verdict::Fail(
                Failure::new(
                    Severity::Low,
                    Confidence::High,
                    "dashed further than a dash goes",
                )
                .observed(Observation::new("distance", distance, self.limit, "units")),
            ))
        }
    }
}

fn dash(distance: f64) -> Claim {
    Claim::new(Category::Movement, "dash").fact("distance", EvidenceValue::Number(distance))
}

fn dash_rule(limit: f64) -> (Box<DashLimit>, Arc<Mutex<u32>>) {
    let calls = Arc::new(Mutex::new(0));
    (
        Box::new(DashLimit {
            limit,
            calls: calls.clone(),
        }),
        calls,
    )
}

#[test]
fn a_registered_rule_allows_legitimate_claims_and_rejects_others_with_evidence() {
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    let (rule, calls) = dash_rule(10.0);
    shield.register(rule).unwrap();
    assert_eq!(shield.check(at(1.0), &ann(), &dash(8.0)), Decision::Allow);
    assert!(shield.evidence().is_empty(), "nothing to report");
    let decision = shield.check(at(2.0), &ann(), &dash(25.0));
    assert_eq!(
        decision,
        Decision::Reject {
            rule: RuleId::new("game.dash", 2),
            reason: "dashed further than a dash goes".to_owned()
        }
    );
    let event = shield.evidence().recent().next().unwrap();
    assert_eq!(event.outcome, Outcome::Rejected);
    assert_eq!(event.rule.version, 2);
    assert_eq!(event.observed.as_ref().unwrap().observed, 25.0);
    assert_eq!(
        event.context.get("distance"),
        Some(&EvidenceValue::Number(25.0)),
        "the claim's facts are kept"
    );
    assert_eq!(*calls.lock().unwrap(), 2);
}

#[test]
fn a_rule_only_sees_claims_of_its_category() {
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    let (rule, calls) = dash_rule(10.0);
    shield.register(rule).unwrap();
    let trade =
        Claim::new(Category::Economy, "trade").fact("distance", EvidenceValue::Number(99.0));
    assert_eq!(shield.check(at(1.0), &ann(), &trade), Decision::Allow);
    assert_eq!(*calls.lock().unwrap(), 0);
}

#[test]
fn a_rule_name_registers_once_and_can_be_removed() {
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    shield.register(dash_rule(10.0).0).unwrap();
    let error = shield.register(dash_rule(5.0).0).unwrap_err();
    assert!(
        matches!(error, ShieldError::DuplicateRule(ref name) if name == "game.dash"),
        "{error:?}"
    );
    assert_eq!(shield.rules(), vec![RuleId::new("game.dash", 2)]);
    assert!(shield.unregister("game.dash"));
    assert!(!shield.unregister("game.dash"));
    assert!(shield.rules().is_empty());
    assert_eq!(shield.check(at(1.0), &ann(), &dash(99.0)), Decision::Allow);
}

#[test]
fn a_rule_with_a_bad_name_is_refused() {
    struct Bad;
    impl Rule for Bad {
        fn id(&self) -> RuleId {
            RuleId {
                name: "Not OK".to_owned(),
                version: 1,
            }
        }
        fn category(&self) -> Category {
            Category::Custom
        }
        fn check(&mut self, _: &RuleInput, _: &Claim) -> Result<Verdict, String> {
            Ok(Verdict::Pass)
        }
    }
    assert!(matches!(
        Shield::new(Policy::standard(), SessionRef::default()).register(Box::new(Bad)),
        Err(ShieldError::BadRuleId(_))
    ));
}

#[test]
fn the_policy_can_turn_a_rule_off() {
    let mut policy = Policy::standard();
    policy.rules.insert(
        "game.dash".to_owned(),
        RuleSetting {
            enabled: false,
            ..RuleSetting::default()
        },
    );
    let mut shield = Shield::new(policy, SessionRef::default());
    let (rule, calls) = dash_rule(10.0);
    shield.register(rule).unwrap();
    assert_eq!(shield.check(at(1.0), &ann(), &dash(99.0)), Decision::Allow);
    assert_eq!(*calls.lock().unwrap(), 0);
    // A setting for a rule nobody registered is worth a warning.
    let mut policy = Policy::standard();
    policy.rules.insert(
        "game.nothing".to_owned(),
        RuleSetting {
            enabled: false,
            ..RuleSetting::default()
        },
    );
    let mut shield = Shield::new(policy, SessionRef::default());
    shield.register(dash_rule(1.0).0).unwrap();
    assert_eq!(
        shield.settings_for_unknown_rules(),
        vec!["game.nothing".to_owned()]
    );
}

#[test]
fn a_rule_that_errors_lets_the_claim_through_and_says_so() {
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    shield.register(dash_rule(10.0).0).unwrap();
    let claim = Claim::new(Category::Movement, "dash");
    assert_eq!(shield.check(at(1.0), &ann(), &claim), Decision::Allow);
    let event = shield.evidence().recent().next().unwrap();
    assert_eq!(event.rule.name, "shield.rule-error");
    assert_eq!(event.severity, Severity::Info);
    assert!(event.reason.contains("game.dash"), "{}", event.reason);
    assert!(
        event.reason.contains("needs a distance"),
        "{}",
        event.reason
    );
    // A rule's own mistake never counts towards a kick.
    let mut policy = Policy::standard();
    policy.enforcement.kick_after_flags = 1;
    let mut shield = Shield::new(policy, SessionRef::default());
    shield.register(dash_rule(10.0).0).unwrap();
    for i in 0..5 {
        shield.check(at(f64::from(i)), &ann(), &claim);
    }
    assert!(shield.take_actions().is_empty());
}

#[test]
fn checks_are_deterministic() {
    let run = || {
        let mut shield = Shield::new(
            Policy::standard(),
            SessionRef::new("s", Hosting::Dedicated, Transport::Secured),
        );
        shield.register(dash_rule(10.0).0).unwrap();
        let mut out = Vec::new();
        for (i, distance) in [3.0, 12.0, 9.9, 10.1, 50.0].into_iter().enumerate() {
            out.push(shield.check(at(i as f64), &ann(), &dash(distance)));
        }
        let events: Vec<String> = shield
            .evidence()
            .recent()
            .map(SecurityEvent::to_json)
            .collect();
        (out, events)
    };
    assert_eq!(run(), run());
}

// ---- Enforcement -----------------------------------------------------------

#[test]
fn the_fifth_flag_in_a_minute_kicks_as_before() {
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    for i in 0..4 {
        assert_eq!(
            shield.report(at(f64::from(i) * 10.0), &ann(), speed_finding()),
            None
        );
    }
    let action = shield.report(at(45.0), &ann(), speed_finding());
    assert_eq!(
        action,
        Some(Action::Kick {
            connection: 1,
            count: 5,
            reason: "moved its character faster than it can go".to_owned(),
        })
    );
    // Counting starts again after a kick.
    assert_eq!(shield.report(at(46.0), &ann(), speed_finding()), None);
}

#[test]
fn flags_older_than_the_window_dont_count() {
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    for i in 0..10 {
        // One every 15 s: never five in a minute.
        assert_eq!(
            shield.report(at(f64::from(i) * 15.0), &ann(), speed_finding()),
            None
        );
    }
}

#[test]
fn players_are_counted_apart_and_forgotten_when_they_leave() {
    let mut policy = Policy::standard();
    policy.enforcement.kick_after_flags = 2;
    let mut shield = Shield::new(policy, SessionRef::default());
    let mut bob = ann();
    bob.connection = 2;
    assert_eq!(shield.report(at(1.0), &ann(), speed_finding()), None);
    assert_eq!(shield.report(at(2.0), &bob, speed_finding()), None);
    shield.forget_player(1);
    assert_eq!(shield.report(at(3.0), &ann(), speed_finding()), None);
    assert!(matches!(
        shield.report(at(4.0), &bob, speed_finding()),
        Some(Action::Kick { connection: 2, .. })
    ));
}

#[test]
fn zero_never_kicks_and_rejected_checks_count_too() {
    let mut policy = Policy::standard();
    policy.enforcement.kick_after_flags = 0;
    let mut shield = Shield::new(policy, SessionRef::default());
    for i in 0..20 {
        assert_eq!(
            shield.report(at(f64::from(i)), &ann(), speed_finding()),
            None
        );
    }
    let mut policy = Policy::standard();
    policy.enforcement.kick_after_flags = 2;
    let mut shield = Shield::new(policy, SessionRef::default());
    shield.register(dash_rule(1.0).0).unwrap();
    shield.check(at(1.0), &ann(), &dash(5.0));
    shield.check(at(2.0), &ann(), &dash(5.0));
    assert!(matches!(
        shield.take_actions().as_slice(),
        [Action::Kick {
            connection: 1,
            count: 2,
            ..
        }]
    ));
    assert!(shield.take_actions().is_empty());
}

#[test]
fn info_findings_are_kept_but_never_count_towards_a_kick() {
    let mut policy = Policy::standard();
    policy.enforcement.kick_after_flags = 1;
    let mut shield = Shield::new(policy, SessionRef::default());
    let note = Finding::new(
        RuleId::new("net.protocol.version", 1),
        Category::Protocol,
        Severity::Info,
        Confidence::Certain,
        "joined with an older engine",
    );
    assert_eq!(shield.report(at(1.0), &ann(), note), None);
    assert_eq!(shield.evidence().len(), 1);
}

// ---- Telemetry -------------------------------------------------------------

#[derive(Clone, Default)]
struct Collect(Arc<Mutex<Vec<SecurityEvent>>>);

impl EventSink for Collect {
    fn write(&mut self, event: &SecurityEvent) {
        self.0.lock().unwrap().push(event.clone());
    }
}

struct Slow(Arc<Mutex<u32>>);

impl EventSink for Slow {
    fn write(&mut self, _event: &SecurityEvent) {
        std::thread::sleep(Duration::from_millis(200));
        *self.0.lock().unwrap() += 1;
    }
}

#[test]
fn events_reach_the_sink_on_its_own_thread() {
    let collect = Collect::default();
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    shield.set_sink(ThreadSink::spawn(collect.clone(), 16));
    shield.report(at(1.0), &ann(), speed_finding());
    shield.report(at(2.0), &ann(), speed_finding());
    drop(shield); // flushes and joins
    let got = collect.0.lock().unwrap();
    assert_eq!(got.len(), 2);
    assert_eq!(got[0].at, at(1.0));
}

#[test]
fn a_slow_sink_never_holds_a_check_and_drops_are_counted() {
    let written = Arc::new(Mutex::new(0));
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    shield.policy_mut().enforcement.kick_after_flags = 0;
    shield.set_sink(ThreadSink::spawn(Slow(written.clone()), 2));
    let started = web_time::Instant::now();
    for i in 0..50 {
        shield.report(at(f64::from(i)), &ann(), speed_finding());
    }
    assert!(
        started.elapsed() < Duration::from_millis(150),
        "{:?}",
        started.elapsed()
    );
    let dropped = shield.sink_dropped();
    assert!(dropped >= 45, "{dropped}");
    assert_eq!(
        shield.evidence().len(),
        50,
        "evidence in memory keeps them all"
    );
}

// ---- Start-up --------------------------------------------------------------

#[test]
fn a_new_shield_starts_quiet() {
    let shield = Shield::default();
    assert_eq!(shield.policy(), &Policy::standard());
    assert!(shield.evidence().is_empty());
    assert!(shield.rules().is_empty());
    assert_eq!(shield.session(), &SessionRef::default());
    assert_eq!(shield.sink_dropped(), 0);
}

#[test]
fn changing_the_policy_keeps_evidence_and_rules() {
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    shield.register(dash_rule(10.0).0).unwrap();
    shield.report(at(1.0), &ann(), speed_finding());
    let mut basic = Policy::profile(Profile::Basic);
    basic.revision = 2;
    shield.set_policy(basic.clone());
    assert_eq!(shield.policy(), &basic);
    assert_eq!(shield.evidence().len(), 1);
    assert_eq!(shield.rules().len(), 1);
    shield.report(at(2.0), &ann(), speed_finding());
    assert_eq!(
        shield.evidence().recent().next().unwrap().policy_revision,
        2
    );
}

#[test]
fn a_session_names_its_model_and_transport() {
    let mut shield = Shield::default();
    shield.set_session(SessionRef::new(
        "abc",
        Hosting::Listen,
        Transport::Unsecured,
    ));
    assert_eq!(shield.session().hosting, Hosting::Listen);
    assert!(!shield.session().transport.is_authenticated());
    assert!(Transport::Secured.is_authenticated());
    assert!(Transport::Steam.is_authenticated());
    shield.report(at(1.0), &ann(), speed_finding());
    assert_eq!(shield.evidence().recent().next().unwrap().session, "abc");
}

#[test]
fn shield_is_send_so_a_host_may_move_it_to_another_thread() {
    fn send<T: Send>() {}
    send::<Shield>();
    let _ = BTreeMap::<u8, u8>::new();
}
