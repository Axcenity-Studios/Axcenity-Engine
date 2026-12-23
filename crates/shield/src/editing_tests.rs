//! Shield Phase 9, written before the code: the editor's Security section
//! edits `shield.json` through `PolicyDraft`, every change read back by
//! `Policy::parse` before it's kept; `weakened` says in words what a
//! change turns off or loosens, so nothing the section does weakens a
//! check silently; and an evidence file reads back for viewing.

use std::collections::BTreeMap;

use crate::*;

fn draft(text: &str) -> PolicyDraft {
    PolicyDraft::read(text).unwrap()
}

fn changed(draft: &PolicyDraft, change: Change) -> PolicyDraft {
    draft.change(change).unwrap()
}

fn warn_at(flags: u32) -> Step {
    Step {
        flags: Some(flags),
        score: None,
        category: None,
        action: Penalty::Warn,
        seconds: None,
        days: None,
        message: None,
    }
}

fn ban_at(score: f64, days: Option<f64>) -> Step {
    Step {
        flags: None,
        score: Some(score),
        category: None,
        action: Penalty::Ban,
        seconds: None,
        days,
        message: None,
    }
}

fn number_arg() -> ArgSchema {
    ArgSchema::Number {
        optional: false,
        min: Some(1.0),
        max: Some(10.0),
        integer: true,
    }
}

// --- The draft --------------------------------------------------------

#[test]
fn a_project_without_a_policy_file_starts_as_standard() {
    let draft = PolicyDraft::new();
    assert_eq!(draft.policy(), &Policy::standard());
    assert!(draft.own_settings().is_empty());
    // What it saves reads back as the same policy.
    assert_eq!(Policy::parse(&draft.text()).unwrap(), Policy::standard());
}

#[test]
fn a_change_is_written_into_the_file_and_reads_back() {
    let draft = changed(&PolicyDraft::new(), Change::Profile(Profile::Enhanced));
    let draft = changed(&draft, Change::DryRun(true));
    let draft = changed(&draft, Change::KickAfterFlags(8));
    let draft = changed(&draft, Change::MostActionsPerMinute(30));
    let draft = changed(&draft, Change::MatchingContent(ContentCheck::Require));
    let policy = Policy::parse(&draft.text()).unwrap();
    assert_eq!(&policy, draft.policy());
    assert_eq!(policy.profile, Profile::Enhanced);
    assert!(policy.enforcement.dry_run);
    assert_eq!(policy.enforcement.kick_after_flags, 8);
    assert_eq!(policy.enforcement.most_actions_per_minute, 30);
    assert_eq!(policy.requirements.matching_content, ContentCheck::Require);
    // Enhanced's own settings still apply where the file says nothing.
    assert!(policy.requirements.secure_connections);
    assert!(draft.text().ends_with('\n'));
}

#[test]
fn requirements_and_the_flag_window_are_set_one_at_a_time() {
    let draft = changed(&PolicyDraft::new(), Change::SecureConnections(true));
    let draft = changed(&draft, Change::VerifiedIdentity(true));
    let draft = changed(&draft, Change::ServerMovedCharacters(true));
    let draft = changed(&draft, Change::FlagWindowSeconds(30.0));
    assert_eq!(draft.policy().requirements.in_words().len(), 3);
    assert_eq!(draft.policy().enforcement.flag_window_seconds, 30.0);
    assert_eq!(draft.own_settings().len(), 4);
    let looser = changed(&draft, Change::VerifiedIdentity(false));
    assert_eq!(
        weakened(draft.policy(), looser.policy()),
        vec!["Stops refusing players whose identity nothing proved.".to_owned()]
    );
}

#[test]
fn a_change_keeps_what_the_section_doesnt_show() {
    let draft = draft(
        r#"{
            "format_version": 1,
            "revision": 7,
            "movement": { "strikes": 12 },
            "rules": { "net.rate.chat": { "flag_every_seconds": 5 } },
            "evidence": { "retention_days": 30 }
        }"#,
    );
    let draft = changed(&draft, Change::KickAfterFlags(3));
    let policy = Policy::parse(&draft.text()).unwrap();
    assert_eq!(policy.revision, 7);
    assert_eq!(policy.movement.strikes, 12);
    assert_eq!(policy.evidence.retention_days, 30);
    assert_eq!(policy.flag_every_seconds("net.rate.chat"), 5.0);
    assert_eq!(policy.enforcement.kick_after_flags, 3);
}

#[test]
fn a_change_the_policy_refuses_is_an_error_naming_the_field_and_changes_nothing() {
    let before = PolicyDraft::new();
    let error = before
        .change(Change::Steps(vec![Step {
            flags: Some(2),
            score: None,
            category: None,
            action: Penalty::Restrict,
            seconds: None,
            days: None,
            message: None,
        }]))
        .unwrap_err();
    assert!(
        matches!(&error, PolicyError::Invalid { field, .. } if field.starts_with("enforcement.steps")),
        "{error}"
    );
    let error = before
        .change(Change::Currency {
            name: "Gold".to_owned(),
            limits: Some(CurrencyLimits::default()),
        })
        .unwrap_err();
    assert!(
        error.to_string().contains("ledger.currencies.Gold"),
        "{error}"
    );
    assert_eq!(before.text(), PolicyDraft::new().text());
}

#[test]
fn a_damaged_file_is_an_error_with_where_it_is() {
    let error = PolicyDraft::read("{ \"format_version\": 1,\n  \"profile\": }").unwrap_err();
    assert!(
        matches!(error, PolicyError::Json { line: 2, .. }),
        "{error}"
    );
    let error = PolicyDraft::read(r#"{ "format_version": 1, "profile": "Loose" }"#).unwrap_err();
    assert_eq!(error, PolicyError::UnknownProfile("Loose".to_owned()));
}

#[test]
fn steps_events_and_currencies_are_added_changed_and_removed() {
    let draft = changed(
        &PolicyDraft::new(),
        Change::Steps(vec![warn_at(2), ban_at(20.0, Some(3.0))]),
    );
    assert_eq!(draft.policy().enforcement.steps.len(), 2);
    let schema = EventSchema {
        args: vec![number_arg()],
        cooldown_seconds: Some(0.5),
    };
    let draft = changed(
        &draft,
        Change::Event {
            name: "SharedStorage.Shop.Buy".to_owned(),
            schema: Some(schema.clone()),
        },
    );
    assert_eq!(
        draft.policy().events.get("SharedStorage.Shop.Buy"),
        Some(&schema)
    );
    let draft = changed(
        &draft,
        Change::Currency {
            name: "Gold".to_owned(),
            limits: Some(CurrencyLimits {
                max_gain_per_minute: Some(500.0),
                max: None,
            }),
        },
    );
    let draft = changed(&draft, Change::ItemIdAttribute(Some("Serial".to_owned())));
    assert_eq!(
        draft.policy().ledger.item_id_attribute.as_deref(),
        Some("Serial")
    );
    assert!(draft.policy().ledger.currencies.contains_key("Gold"));
    let draft = changed(
        &draft,
        Change::Event {
            name: "SharedStorage.Shop.Buy".to_owned(),
            schema: None,
        },
    );
    let draft = changed(
        &draft,
        Change::Currency {
            name: "Gold".to_owned(),
            limits: None,
        },
    );
    assert!(draft.policy().events.is_empty());
    assert!(draft.policy().ledger.currencies.is_empty());
    assert_eq!(&Policy::parse(&draft.text()).unwrap(), draft.policy());
}

#[test]
fn own_settings_are_listed_and_can_give_way_to_the_profile() {
    let draft = changed(&PolicyDraft::new(), Change::Steps(vec![warn_at(4)]));
    let draft = changed(&draft, Change::Profile(Profile::Strict));
    // The developer's own steps win over Strict's ladder, and the section
    // says so.
    assert_eq!(draft.policy().enforcement.steps, vec![warn_at(4)]);
    assert_eq!(draft.own_settings(), vec!["enforcement.steps".to_owned()]);
    let draft = changed(&draft, Change::UseProfileSettings);
    assert_eq!(draft.policy(), &Policy::profile(Profile::Strict));
    assert!(draft.own_settings().is_empty());
}

// --- What a change weakens -------------------------------------------

#[test]
fn a_stronger_profile_weakens_nothing() {
    for (from, to) in [
        (Profile::Basic, Profile::Standard),
        (Profile::Standard, Profile::Enhanced),
        (Profile::Enhanced, Profile::Strict),
        (Profile::Standard, Profile::Strict),
    ] {
        let lost = weakened(&Policy::profile(from), &Policy::profile(to));
        assert!(lost.is_empty(), "{from} to {to}: {lost:?}");
    }
}

#[test]
fn moving_to_a_looser_profile_says_what_it_turns_off() {
    let lost = weakened(
        &Policy::profile(Profile::Strict),
        &Policy::profile(Profile::Standard),
    );
    for words in [
        "refusing unsecured joins from outside the local network",
        "refusing players whose identity nothing proved",
        "moving players' characters on the server",
        "refusing players whose game content isn't the server's",
        "owned parts",
        "turning away",
        "ban",
        "warn",
    ] {
        assert!(
            lost.iter().any(|line| line.contains(words)),
            "{words:?} missing from {lost:?}"
        );
    }
    let lost = weakened(
        &Policy::profile(Profile::Standard),
        &Policy::profile(Profile::Basic),
    );
    assert!(lost.iter().any(|line| line.contains("kick")), "{lost:?}");
}

#[test]
fn every_loosening_of_the_sections_settings_is_named() {
    let strict = Policy::profile(Profile::Strict);
    let mut cases: Vec<(&str, Policy)> = Vec::new();
    let mut p = strict.clone();
    p.enforcement.dry_run = true;
    cases.push(("dry run", p));
    let mut p = strict.clone();
    p.enforcement.kick_after_flags = 9;
    cases.push(("9 flags", p));
    let mut p = strict.clone();
    p.enforcement.flag_window_seconds = 10.0;
    cases.push(("10 s", p));
    let mut p = strict.clone();
    p.enforcement.most_actions_per_minute = 0;
    cases.push(("cap", p));
    let mut p = strict.clone();
    p.enforcement.steps[1].days = Some(0.5);
    cases.push(("ban", p));
    let mut p = strict.clone();
    p.enforcement.steps[1].score = Some(40.0);
    cases.push(("ban", p));
    let mut p = strict.clone();
    p.requirements.matching_content = ContentCheck::Record;
    cases.push(("refusing players whose game content", p));
    let mut p = strict.clone();
    p.movement.speed_tolerance = 2.0;
    cases.push(("speed", p));
    let mut p = strict.clone();
    p.movement.teleport_distance = 80.0;
    cases.push(("teleport", p));
    let mut p = strict.clone();
    p.movement.strikes = 400;
    cases.push(("strikes", p));
    let mut p = strict.clone();
    p.network.chat.per_second = 50.0;
    cases.push(("chat", p));
    let mut p = strict.clone();
    p.hits.tolerance = 10.0;
    cases.push(("hit", p));
    let mut p = strict.clone();
    p.cool_off.refusals = 0;
    cases.push(("turning away", p));
    let mut p = strict.clone();
    p.rules.insert(
        "net.rate.chat".to_owned(),
        RuleSetting {
            enabled: false,
            flag_every_seconds: None,
        },
    );
    cases.push(("net.rate.chat", p));
    for (words, after) in cases {
        let lost = weakened(&strict, &after);
        assert!(
            lost.iter().any(|line| line.contains(words)),
            "{words:?} missing from {lost:?}"
        );
    }
}

#[test]
fn loosening_events_and_the_ledger_is_named_and_tightening_is_not() {
    let mut before = Policy::standard();
    before.events.insert(
        "SharedStorage.Shop.Buy".to_owned(),
        EventSchema {
            args: vec![number_arg()],
            cooldown_seconds: Some(1.0),
        },
    );
    before.ledger.currencies.insert(
        "Gold".to_owned(),
        CurrencyLimits {
            max_gain_per_minute: Some(100.0),
            max: Some(1000.0),
        },
    );
    before.ledger.item_id_attribute = Some("Serial".to_owned());

    let mut faster = before.clone();
    faster
        .events
        .get_mut("SharedStorage.Shop.Buy")
        .unwrap()
        .cooldown_seconds = Some(0.1);
    let mut anything = before.clone();
    anything
        .events
        .get_mut("SharedStorage.Shop.Buy")
        .unwrap()
        .args = vec![ArgSchema::Any];
    let mut unchecked = before.clone();
    unchecked.events.clear();
    let mut richer = before.clone();
    richer.ledger.currencies.get_mut("Gold").unwrap().max = None;
    let mut no_gold = before.clone();
    no_gold.ledger.currencies.clear();
    let mut no_copies = before.clone();
    no_copies.ledger.item_id_attribute = None;
    for (words, after) in [
        ("SharedStorage.Shop.Buy", faster),
        ("SharedStorage.Shop.Buy", anything),
        ("SharedStorage.Shop.Buy", unchecked),
        ("Gold", richer),
        ("Gold", no_gold),
        ("copies", no_copies),
    ] {
        let lost = weakened(&before, &after);
        assert!(
            lost.iter().any(|line| line.contains(words)),
            "{words:?} missing from {lost:?}"
        );
    }

    // Tighter: a slower cooldown, a lower limit, a new event, a step
    // sooner, a ban for longer.
    let mut tighter = before.clone();
    tighter
        .events
        .get_mut("SharedStorage.Shop.Buy")
        .unwrap()
        .cooldown_seconds = Some(2.0);
    tighter.ledger.currencies.get_mut("Gold").unwrap().max = Some(500.0);
    tighter.events.insert(
        "SharedStorage.Chat.Emote".to_owned(),
        EventSchema::default(),
    );
    tighter.enforcement.kick_after_flags = 3;
    tighter.enforcement.steps = vec![warn_at(1), ban_at(10.0, None)];
    assert_eq!(weakened(&before, &tighter), Vec::<String>::new());
}

#[test]
fn a_step_is_said_in_words() {
    assert_eq!(step_in_words(&warn_at(2)), "warn at 2 flags");
    assert_eq!(
        step_in_words(&ban_at(15.0, Some(1.0))),
        "ban for 1 day at a risk score of 15"
    );
    assert_eq!(
        step_in_words(&ban_at(15.0, None)),
        "ban for good at a risk score of 15"
    );
    let restrict = Step {
        flags: Some(3),
        score: None,
        category: Some(Category::Movement),
        action: Penalty::Restrict,
        seconds: Some(30.0),
        days: None,
        message: None,
    };
    assert_eq!(
        step_in_words(&restrict),
        "restrict movement for 30 s at 3 movement flags"
    );
}

#[test]
fn each_profile_says_what_it_does() {
    let mut said = BTreeMap::new();
    for profile in Profile::ALL {
        let about = profile.about();
        assert!(!about.is_empty());
        said.insert(about, profile);
    }
    assert_eq!(said.len(), Profile::ALL.len(), "each its own words");
    assert!(Profile::Standard.about().contains("before Shield"));
}

// --- An evidence file, read back ---------------------------------------

#[test]
fn an_evidence_file_reads_back_newest_last_and_skips_notes() {
    let folder =
        std::env::temp_dir().join(format!("shield-view-{}", axcenity_platform::process_id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let session = SessionRef::new("view", Hosting::Dedicated, Transport::Unsecured);
    let (file, path) = EvidenceFile::create(&folder, &session.id).unwrap();
    let mut shield = Shield::new(Policy::standard(), session);
    shield.set_sink(ThreadSink::spawn(file, 64));
    let mallory = PlayerRef {
        connection: 1,
        user_id: 7,
        name: "Mallory".to_owned(),
        identity: Identity::Key,
    };
    for second in 0..5 {
        let at = Moment {
            game_seconds: f64::from(second) * 2.0,
            unix_ms: 1_764_600_000_000 + u64::from(second as u32) * 2000,
        };
        shield.report(
            at,
            &mallory,
            Finding::new(
                rule_id("net.movement.speed"),
                Category::Movement,
                Severity::Medium,
                Confidence::Medium,
                "moved its character faster than it can go",
            ),
        );
    }
    drop(shield);
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("{\"note\":\"this evidence file is full\"}\nnot json\n");
    std::fs::write(&path, text).unwrap();

    let read = read_evidence_file(&path, 3).unwrap();
    // Five flags, and the kick the fifth made.
    assert_eq!(read.events_in_file, 6);
    assert_eq!(read.events[2].rule.name, ACTION);
    assert_eq!(read.events.len(), 3, "the newest few");
    assert_eq!(read.events[2].at.game_seconds, 8.0, "newest last");
    assert_eq!(read.other_lines, 2);
    assert!(!read.cut_short);
    assert!(read_evidence_file(&folder.join("missing.jsonl"), 3).is_err());
    std::fs::remove_dir_all(folder).unwrap();
}

// --- Arguments in words -----------------------------------------------

#[test]
fn arguments_are_typed_as_words_and_keep_their_limits() {
    let label = ArgSchema::String {
        optional: true,
        max_length: Some(20),
        one_of: None,
    };
    let args = vec![number_arg(), label.clone()];
    assert_eq!(args_in_words(&args), "number, string?");
    assert_eq!(args_in_words(&[]), "");
    // The same kinds: their limits stay.
    assert_eq!(args_from_words("number, string?", &args).unwrap(), args);
    assert_eq!(args_from_words(" Number ,string? ", &args).unwrap(), args);
    // Optional changed: the limits stay, too.
    let required = args_from_words("number, string", &args).unwrap();
    assert_eq!(
        required[1],
        ArgSchema::String {
            optional: false,
            max_length: Some(20),
            one_of: None
        }
    );
    // A kind changed: that argument starts without limits.
    let changed = args_from_words("number, vector3, instance?", &args).unwrap();
    assert_eq!(changed[0], number_arg());
    assert_eq!(
        changed[1],
        ArgSchema::Vector3 {
            optional: false,
            max_length: None
        }
    );
    assert_eq!(
        changed[2],
        ArgSchema::Instance {
            optional: true,
            class: None
        }
    );
    assert_eq!(args_from_words("", &args).unwrap(), Vec::<ArgSchema>::new());
    assert_eq!(
        args_from_words("any, boolean, table, enumitem", &[])
            .unwrap()
            .len(),
        4
    );
    let error = args_from_words("number, colour", &[]).unwrap_err();
    assert!(error.contains("colour"), "{error}");
    assert!(args_from_words("number,,string", &[]).is_err());
}
