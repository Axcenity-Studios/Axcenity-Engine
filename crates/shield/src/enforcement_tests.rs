//! Shield Phase 6's tests, written before the code they test: an
//! enforcement ladder in the policy (warn, restrict, kick, ban) taken by
//! flag counts or risk scores, bans kept with the evidence they rest on
//! and lifted with a reason, safeguards (a ban needs a proved identity, a
//! ban for good needs sure evidence from two rules, a cap on actions a
//! minute), dry runs, and each player's history read back from evidence
//! files. Standard decides exactly as before.

use crate::*;

const DAY_MS: u64 = 24 * 60 * 60 * 1000;
const START_MS: u64 = 1_764_600_000_000;

fn at(game_seconds: f64) -> Moment {
    Moment {
        game_seconds,
        unix_ms: START_MS + (game_seconds * 1000.0) as u64,
    }
}

fn player(connection: u32, identity: Identity) -> PlayerRef {
    PlayerRef {
        connection,
        user_id: 4200 + u64::from(connection),
        name: format!("Mallory{connection}"),
        identity,
    }
}

fn speed() -> Finding {
    Finding::new(
        rule_id("net.movement.speed"),
        Category::Movement,
        Severity::Medium,
        Confidence::Medium,
        "moved its character faster than it can go",
    )
}

fn unreadable() -> Finding {
    Finding::new(
        rule_id("net.protocol.unreadable"),
        Category::Protocol,
        Severity::Medium,
        Confidence::Certain,
        "sent a message no game client sends",
    )
}

fn server_only() -> Finding {
    Finding::new(
        rule_id("net.protocol.server-only"),
        Category::Protocol,
        Severity::Medium,
        Confidence::Certain,
        "sent a message only a server sends",
    )
}

fn shield_with(json: &str) -> Shield {
    let policy = Policy::parse(json).unwrap_or_else(|error| panic!("{error}: {json}"));
    Shield::new(
        policy,
        SessionRef::new("s1", Hosting::Dedicated, Transport::Secured),
    )
}

/// Reports `finding` about `who` once a second from `from`, `times` times:
/// the actions Shield decided on, with when.
fn flag_times(
    shield: &mut Shield,
    who: &PlayerRef,
    finding: &dyn Fn() -> Finding,
    from: f64,
    times: usize,
) -> Vec<(f64, Action)> {
    (0..times)
        .filter_map(|i| {
            let now = from + i as f64;
            shield
                .report(at(now), who, finding())
                .map(|action| (now, action))
        })
        .collect()
}

fn actions_recorded(shield: &Shield) -> Vec<&SecurityEvent> {
    let mut events: Vec<&SecurityEvent> = shield
        .evidence()
        .recent()
        .filter(|event| event.rule.name == ACTION)
        .collect();
    events.reverse();
    events
}

fn text<'a>(event: &'a SecurityEvent, key: &str) -> &'a str {
    match event.context.get(key) {
        Some(EvidenceValue::Text(text)) => text,
        other => panic!("{key} is {other:?} in {event:?}"),
    }
}

// --- Standard is unchanged --------------------------------------------

#[test]
fn standard_has_no_ladder_cap_or_dry_run_and_kicks_at_five_as_before() {
    let policy = Policy::standard();
    assert!(policy.enforcement.steps.is_empty());
    assert!(!policy.enforcement.dry_run);
    assert_eq!(policy.enforcement.most_actions_per_minute, 0);
    let mut shield = Shield::default();
    let mallory = player(7, Identity::Key);
    let actions = flag_times(&mut shield, &mallory, &speed, 0.0, 12);
    // A kick at the 5th flag and the 10th, nothing else, as MP3 did.
    assert_eq!(actions.len(), 2, "{actions:?}");
    assert!(matches!(
        actions[0],
        (
            4.0,
            Action::Kick {
                connection: 7,
                count: 5,
                ..
            }
        )
    ));
    assert!(matches!(actions[1], (9.0, Action::Kick { count: 5, .. })));
    // The kick is in the evidence now, decided by the old rule.
    let recorded = actions_recorded(&shield);
    assert_eq!(recorded.len(), 2);
    assert_eq!(text(recorded[0], "action"), "kick");
    assert_eq!(
        text(recorded[0], "decided_by"),
        "enforcement.kick_after_flags"
    );
    assert_eq!(recorded[0].category, Category::Shield);
    assert_eq!(recorded[0].severity, Severity::Info);
    assert_eq!(recorded[0].player.user_id, mallory.user_id);
    // It cites the five flags it counted.
    let cited = text(recorded[0], "evidence");
    assert_eq!(cited.split(',').count(), 5, "{cited}");
    assert!(shield.bans().is_empty());
}

// --- The ladder -------------------------------------------------------

#[test]
fn a_ladder_warns_then_restricts_then_kicks_as_flags_add_up() {
    let mut shield = shield_with(
        r#"{ "format_version": 1, "enforcement": { "kick_after_flags": 0, "steps": [
            { "flags": 2, "action": "warn", "message": "Slow down." },
            { "flags": 3, "category": "movement", "action": "restrict", "seconds": 20 },
            { "flags": 4, "action": "kick" }
        ] } }"#,
    );
    let mallory = player(3, Identity::Key);
    let actions = flag_times(&mut shield, &mallory, &speed, 10.0, 4);
    assert_eq!(actions.len(), 3, "{actions:?}");
    assert_eq!(
        actions[0],
        (
            11.0,
            Action::Warn {
                connection: 3,
                message: "Slow down.".to_owned()
            }
        )
    );
    match &actions[1] {
        (
            12.0,
            Action::Restrict {
                connection: 3,
                category: Category::Movement,
                seconds,
                ..
            },
        ) => assert_eq!(*seconds, 20.0),
        other => panic!("{other:?}"),
    }
    assert!(matches!(
        actions[2],
        (
            13.0,
            Action::Kick {
                connection: 3,
                count: 4,
                ..
            }
        )
    ));
    // Restricted for 20 seconds from the third flag, in movement only.
    assert!(shield.restricted(3, Category::Movement, 31.9));
    assert!(!shield.restricted(3, Category::Movement, 32.1));
    assert!(!shield.restricted(3, Category::Network, 20.0));
    assert!(!shield.restricted(4, Category::Movement, 20.0));
    let decided: Vec<&str> = actions_recorded(&shield)
        .iter()
        .map(|event| text(event, "decided_by"))
        .collect();
    assert_eq!(
        decided,
        [
            "enforcement.steps[0]",
            "enforcement.steps[1]",
            "enforcement.steps[2]"
        ]
    );
}

#[test]
fn a_step_fires_once_a_window_and_the_strongest_due_step_wins() {
    let mut shield = shield_with(
        r#"{ "format_version": 1, "enforcement": { "kick_after_flags": 0,
            "flag_window_seconds": 30, "steps": [
            { "flags": 1, "action": "warn" },
            { "flags": 1, "category": "protocol", "action": "kick" }
        ] } }"#,
    );
    let mallory = player(1, Identity::Key);
    // Movement flags: warned once, not at each flag.
    let actions = flag_times(&mut shield, &mallory, &speed, 0.0, 5);
    assert_eq!(actions.len(), 1, "{actions:?}");
    assert!(matches!(actions[0].1, Action::Warn { .. }));
    // A protocol flag takes both steps: the kick wins.
    let kicked = shield.report(at(6.0), &mallory, unreadable());
    assert!(matches!(kicked, Some(Action::Kick { .. })), "{kicked:?}");
    // Past the window, the warning can come again.
    let again = flag_times(&mut shield, &mallory, &speed, 40.0, 2);
    assert_eq!(again.len(), 1, "{again:?}");
}

#[test]
fn a_score_step_takes_a_player_whose_flags_weigh_enough() {
    // Each speed flag weighs 1.5 (Medium, Medium confidence).
    let mut shield = shield_with(
        r#"{ "format_version": 1, "enforcement": { "kick_after_flags": 0, "steps": [
            { "score": 5.5, "action": "kick" }
        ] } }"#,
    );
    let mallory = player(2, Identity::Key);
    let actions = flag_times(&mut shield, &mallory, &speed, 0.0, 6);
    assert_eq!(actions.len(), 1, "{actions:?}");
    // The 4th flag makes nearly 6 (each halves over 5 minutes).
    assert_eq!(actions[0].0, 3.0);
}

// --- Bans -------------------------------------------------------------

fn ban_ladder() -> Shield {
    shield_with(
        r#"{ "format_version": 1, "enforcement": { "kick_after_flags": 0, "steps": [
            { "flags": 3, "action": "ban", "days": 2 }
        ] } }"#,
    )
}

#[test]
fn a_ban_step_bans_a_proved_player_with_the_evidence_it_rests_on() {
    let mut shield = ban_ladder();
    let mallory = player(5, Identity::Key);
    let actions = flag_times(&mut shield, &mallory, &speed, 100.0, 3);
    let (when, action) = &actions[0];
    let Action::Ban {
        connection,
        ban,
        until_unix_ms,
        reason,
    } = action
    else {
        panic!("{actions:?}")
    };
    assert_eq!((*when, *connection), (102.0, 5));
    assert_eq!(*until_unix_ms, Some(at(102.0).unix_ms + 2 * DAY_MS));
    assert!(reason.contains("faster"), "{reason}");
    let kept = shield.bans().get(*ban).expect("kept");
    assert_eq!(
        kept.target,
        BanTarget::Player {
            user_id: mallory.user_id,
            name: mallory.name.clone(),
            identity: Identity::Key
        }
    );
    assert_eq!(kept.decided_by, "enforcement.steps[0]");
    assert_eq!(kept.session, "s1");
    // The flags it rests on travel with it, so it outlives the evidence
    // files' retention.
    assert_eq!(kept.evidence.len(), 3);
    assert!(
        kept.evidence
            .iter()
            .all(|event| event.rule.name == "net.movement.speed")
    );
    // In force until it runs out.
    let now = at(102.0).unix_ms;
    assert!(shield.bans().for_player(mallory.user_id, now).is_some());
    assert!(
        shield
            .bans()
            .for_player(mallory.user_id, now + 2 * DAY_MS)
            .is_none()
    );
    assert!(shield.bans().for_player(9999, now).is_none());
    // What a refused join says, to them and in the host's log.
    let to_player = kept.to_player();
    assert!(to_player.contains("banned"), "{to_player}");
    assert!(to_player.contains("UTC"), "{to_player}");
}

#[test]
fn an_unproved_player_is_kicked_not_banned() {
    // Anyone can say any UserId without a key (ADR-0057 Q5).
    let mut shield = ban_ladder();
    let anon = player(6, Identity::Unverified);
    let actions = flag_times(&mut shield, &anon, &speed, 0.0, 3);
    assert!(
        matches!(actions[..], [(2.0, Action::Kick { connection: 6, .. })]),
        "{actions:?}"
    );
    assert!(shield.bans().is_empty());
    let recorded = actions_recorded(&shield);
    assert_eq!(text(recorded[0], "action"), "kick");
    assert!(
        recorded[0].reason.contains("nothing proved"),
        "{}",
        recorded[0].reason
    );
}

#[test]
fn a_ban_for_good_needs_sure_evidence_from_two_rules() {
    let forever = r#"{ "format_version": 1, "enforcement": { "kick_after_flags": 0, "steps": [
        { "flags": 3, "action": "ban" }
    ] } }"#;
    // Three speed flags: one rule, and only Medium confidence. Kicked.
    let mut shield = shield_with(forever);
    let mallory = player(8, Identity::Steam);
    let actions = flag_times(&mut shield, &mallory, &speed, 0.0, 3);
    assert!(
        matches!(actions[..], [(_, Action::Kick { .. })]),
        "{actions:?}"
    );
    assert!(shield.bans().is_empty());
    assert!(
        actions_recorded(&shield)[0].reason.contains("two rules"),
        "{:?}",
        actions_recorded(&shield)[0]
    );
    // Certain evidence from two rules: banned for good.
    let mut shield = shield_with(forever);
    shield.report(at(0.0), &mallory, unreadable());
    shield.report(at(1.0), &mallory, server_only());
    let action = shield.report(at(2.0), &mallory, unreadable());
    let Some(Action::Ban {
        ban,
        until_unix_ms: None,
        ..
    }) = action
    else {
        panic!("{action:?}")
    };
    assert!(
        shield
            .bans()
            .for_player(mallory.user_id, u64::MAX / 2)
            .is_some_and(|kept| kept.id == ban)
    );
}

#[test]
fn a_ban_is_lifted_with_a_reason_and_the_lifting_is_kept() {
    let mut shield = ban_ladder();
    let mallory = player(5, Identity::Key);
    let actions = flag_times(&mut shield, &mallory, &speed, 0.0, 3);
    let Some((_, Action::Ban { ban, .. })) = actions.first() else {
        panic!("{actions:?}")
    };
    let ban = *ban;
    assert!(shield.lift_ban(at(50.0), ban, "", "console").is_err());
    shield
        .lift_ban(at(50.0), ban, "a lag spike, checked the replay", "console")
        .unwrap();
    let kept = shield.bans().get(ban).unwrap();
    let lifted = kept.lifted.as_ref().expect("lifted, not deleted");
    assert_eq!(lifted.by, "console");
    assert_eq!(lifted.reason, "a lag spike, checked the replay");
    assert!(
        shield
            .bans()
            .for_player(mallory.user_id, at(51.0).unix_ms)
            .is_none()
    );
    // Lifting twice, or a ban that isn't there, is an error.
    assert!(shield.lift_ban(at(51.0), ban, "again", "console").is_err());
    assert!(shield.lift_ban(at(51.0), 999, "who", "console").is_err());
    let recorded = actions_recorded(&shield);
    let last = recorded.last().unwrap();
    assert_eq!(text(last, "action"), "lift");
    assert_eq!(text(last, "decided_by"), "console");
}

#[test]
fn a_host_bans_a_player_or_an_address_range_by_hand() {
    let mut shield = Shield::default();
    let mallory = player(9, Identity::Key);
    shield.report(at(0.0), &mallory, speed());
    let id = shield
        .ban(
            at(1.0),
            BanTarget::Player {
                user_id: mallory.user_id,
                name: mallory.name.clone(),
                identity: mallory.identity,
            },
            "aimbot, seen by two moderators",
            "console",
            Some(7.0),
        )
        .unwrap();
    let kept = shield.bans().get(id).unwrap();
    assert_eq!(kept.until_unix_ms, Some(at(1.0).unix_ms + 7 * DAY_MS));
    // It cites what Shield had on them.
    assert_eq!(kept.evidence.len(), 1);
    // Banning them again while it's in force is an error, not a second ban.
    assert!(
        shield
            .ban(at(2.0), kept.target.clone(), "again", "console", Some(1.0))
            .is_err()
    );
    // An unproved player can't be banned by UserId.
    let anon = BanTarget::Player {
        user_id: 77,
        name: "Anon".to_owned(),
        identity: Identity::Unverified,
    };
    assert!(shield.ban(at(3.0), anon, "spam", "console", None).is_err());
    // An address range covers what keys can't.
    let range: AddressRange = "203.0.113.0/24".parse().unwrap();
    let id = shield
        .ban(
            at(4.0),
            BanTarget::Addresses { range },
            "new keys every join",
            "console",
            Some(1.0),
        )
        .unwrap();
    let now = at(5.0).unix_ms;
    let inside: std::net::IpAddr = "203.0.113.77".parse().unwrap();
    let outside: std::net::IpAddr = "203.0.114.1".parse().unwrap();
    assert_eq!(
        shield.bans().for_address(inside, now).map(|ban| ban.id),
        Some(id)
    );
    assert!(shield.bans().for_address(outside, now).is_none());
    // A reason is needed; a range too wide to be a household or a
    // network, or a time that isn't one, is refused.
    let wide: AddressRange = "10.0.0.0/8".parse().unwrap();
    assert!(
        shield
            .ban(
                at(6.0),
                BanTarget::Addresses { range: wide },
                "everyone",
                "console",
                None
            )
            .is_err()
    );
    assert!(
        shield
            .ban(
                at(6.0),
                BanTarget::Addresses {
                    range: "198.51.100.0/24".parse().unwrap()
                },
                "  ",
                "console",
                None
            )
            .is_err()
    );
    assert!(
        shield
            .ban(
                at(6.0),
                BanTarget::Addresses {
                    range: "198.51.100.0/24".parse().unwrap()
                },
                "x",
                "console",
                Some(-1.0)
            )
            .is_err()
    );
}

#[test]
fn address_ranges_read_and_write_back() {
    for (text, back) in [
        ("192.0.2.7", "192.0.2.7/32"),
        ("192.0.2.7/24", "192.0.2.0/24"),
        ("2001:db8::1/48", "2001:db8::/48"),
        ("::1", "::1/128"),
    ] {
        let range: AddressRange = text.parse().unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(range.to_string(), back);
    }
    for bad in ["", "nope", "192.0.2.1/33", "192.0.2.1/x", "::1/129"] {
        assert!(bad.parse::<AddressRange>().is_err(), "{bad}");
    }
    let v6: AddressRange = "2001:db8::/48".parse().unwrap();
    assert!(v6.contains("2001:db8:0:ffff::1".parse().unwrap()));
    assert!(!v6.contains("2001:db9::1".parse().unwrap()));
    assert!(!v6.contains("192.0.2.1".parse().unwrap()));
}

#[test]
fn a_ban_list_reads_back_what_it_wrote_and_refuses_a_damaged_file() {
    let mut shield = ban_ladder();
    let mallory = player(5, Identity::Key);
    flag_times(&mut shield, &mallory, &speed, 0.0, 3);
    shield
        .ban(
            at(9.0),
            BanTarget::Addresses {
                range: "198.51.100.0/24".parse().unwrap(),
            },
            "bots",
            "console",
            None,
        )
        .unwrap();
    let text = shield.bans().to_json();
    let back = BanList::from_json(&text).unwrap();
    assert_eq!(&back, shield.bans());
    // New bans after reading carry on from the highest number.
    let mut more = back.clone();
    let next = more
        .add(NewBan {
            target: BanTarget::Player {
                user_id: 1,
                name: "A".to_owned(),
                identity: Identity::Steam,
            },
            reason: "x".to_owned(),
            decided_by: "console".to_owned(),
            at: at(10.0),
            days: None,
            session: "s2".to_owned(),
            evidence: Vec::new(),
        })
        .unwrap();
    assert!(back.all().iter().all(|ban| ban.id < next));
    // A file that doesn't read stops a host with why: a silently empty
    // ban list would let every banned player back in.
    for damaged in [
        "",
        "{",
        r#"{ "format_version": 99, "bans": [] }"#,
        r#"{ "format_version": 1, "bans": [], "extra": 1 }"#,
    ] {
        assert!(BanList::from_json(damaged).is_err(), "{damaged}");
    }
    // A missing file is no bans.
    let folder =
        std::env::temp_dir().join(format!("shield-bans-{}", axcenity_platform::process_id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(BAN_FILE);
    assert!(BanList::load(&path).unwrap().is_empty());
    shield.bans().save(&path).unwrap();
    assert_eq!(&BanList::load(&path).unwrap(), shield.bans());
    std::fs::write(&path, "not json").unwrap();
    assert!(BanList::load(&path).is_err());
    let _ = std::fs::remove_dir_all(&folder);
}

// --- Rejoin -----------------------------------------------------------

#[test]
fn a_restriction_and_the_steps_taken_carry_over_a_rejoin() {
    let mut shield = shield_with(
        r#"{ "format_version": 1, "enforcement": { "kick_after_flags": 0, "steps": [
            { "flags": 1, "action": "warn" },
            { "flags": 2, "category": "movement", "action": "restrict", "seconds": 60 }
        ] } }"#,
    );
    let mallory = player(4, Identity::Key);
    assert_eq!(flag_times(&mut shield, &mallory, &speed, 0.0, 2).len(), 2);
    shield.player_left(at(5.0), 4, Some(mallory.user_id));
    let back = player(11, Identity::Key);
    let back = PlayerRef {
        user_id: mallory.user_id,
        ..back
    };
    shield.player_joined(at(6.0), &back, Some(mallory.user_id));
    // Still restricted on the new connection, and not warned again.
    assert!(shield.restricted(11, Category::Movement, 10.0));
    assert!(!shield.restricted(4, Category::Movement, 10.0));
    let again = shield.report(at(7.0), &back, speed());
    assert!(!matches!(again, Some(Action::Warn { .. })), "{again:?}");
}

// --- Safeguards -------------------------------------------------------

#[test]
fn past_the_cap_shield_stops_acting_and_says_so_once() {
    let mut shield = shield_with(
        r#"{ "format_version": 1, "enforcement": { "kick_after_flags": 1,
            "most_actions_per_minute": 3 } }"#,
    );
    let kicks: Vec<Option<Action>> = (0..6)
        .map(|connection| {
            let who = player(connection, Identity::Key);
            shield.report(at(1.0 + f64::from(connection)), &who, speed())
        })
        .collect();
    assert_eq!(kicks.iter().flatten().count(), 3, "{kicks:?}");
    let capped: Vec<&SecurityEvent> = shield
        .evidence()
        .recent()
        .filter(|event| event.rule.name == ACTION_CAP)
        .collect();
    assert_eq!(capped.len(), 1, "one alert a minute, not one a player");
    let notes = shield.take_notes();
    assert!(
        notes
            .iter()
            .any(|note| note.contains("most_actions_per_minute")),
        "{notes:?}"
    );
    // A minute on, it acts again.
    let late = shield.report(at(70.0), &player(20, Identity::Key), speed());
    assert!(late.is_some());
}

#[test]
fn a_dry_run_records_what_it_would_have_done_and_does_nothing() {
    let mut shield = shield_with(
        r#"{ "format_version": 1, "enforcement": { "dry_run": true, "steps": [
            { "flags": 2, "action": "warn" },
            { "flags": 3, "action": "ban", "days": 1 }
        ] } }"#,
    );
    let mallory = player(5, Identity::Key);
    let actions = flag_times(&mut shield, &mallory, &speed, 0.0, 12);
    assert!(actions.is_empty(), "{actions:?}");
    assert!(shield.bans().is_empty());
    let recorded = actions_recorded(&shield);
    assert!(recorded.len() >= 2);
    assert!(
        recorded
            .iter()
            .all(|event| event.context.get("dry_run") == Some(&EvidenceValue::Bool(true)))
    );
    assert_eq!(text(recorded[0], "action"), "warn");
    assert_eq!(text(recorded[1], "action"), "ban");
    let notes = shield.take_notes();
    assert!(
        notes
            .iter()
            .any(|note| note.contains("dry run") && note.contains("Mallory5")),
        "{notes:?}"
    );
}

// --- The policy file --------------------------------------------------

#[test]
fn a_ladder_reads_back_from_its_json_and_bad_steps_are_refused_with_where() {
    let json = r#"{ "format_version": 1, "enforcement": {
        "steps": [
            { "flags": 2, "action": "warn", "message": "Careful." },
            { "flags": 3, "category": "network", "action": "restrict", "seconds": 30 },
            { "score": 20, "action": "ban", "days": 1 }
        ],
        "dry_run": true, "most_actions_per_minute": 10 } }"#;
    let policy = Policy::parse(json).unwrap();
    assert_eq!(policy.enforcement.steps.len(), 3);
    assert_eq!(policy.enforcement.steps[2].action, Penalty::Ban);
    assert_eq!(Policy::parse(&policy.to_json()).unwrap(), policy);
    let refused = |enforcement: &str| -> String {
        let json = format!(r#"{{ "format_version": 1, "enforcement": {enforcement} }}"#);
        match Policy::parse(&json) {
            Err(error) => error.to_string(),
            Ok(_) => panic!("{json} was accepted"),
        }
    };
    for (enforcement, names) in [
        (r#"{ "steps": [{ "action": "warn" }] }"#, "steps[0]"),
        (
            r#"{ "steps": [{ "flags": 0, "action": "warn" }] }"#,
            "steps[0].flags",
        ),
        (
            r#"{ "steps": [{ "score": -1, "action": "kick" }] }"#,
            "steps[0].score",
        ),
        (
            r#"{ "steps": [{ "flags": 2, "action": "restrict", "category": "movement" }] }"#,
            "steps[0].seconds",
        ),
        (
            r#"{ "steps": [{ "flags": 2, "action": "restrict", "seconds": 10 }] }"#,
            "steps[0].category",
        ),
        (
            r#"{ "steps": [{ "flags": 2, "action": "restrict", "seconds": 10, "category": "economy" }] }"#,
            "steps[0].category",
        ),
        (
            r#"{ "steps": [{ "flags": 2, "action": "kick", "days": 1 }] }"#,
            "steps[0].days",
        ),
        (
            r#"{ "steps": [{ "flags": 2, "action": "ban", "days": 0 }] }"#,
            "steps[0].days",
        ),
        (
            r#"{ "steps": [{ "flags": 2, "action": "kick", "message": "x" }] }"#,
            "steps[0].message",
        ),
        (
            r#"{ "steps": [{ "flags": 2, "action": "warn", "category": "shield" }] }"#,
            "steps[0].category",
        ),
        (
            r#"{ "steps": [{ "flags": 2, "action": "smite" }] }"#,
            "enforcement",
        ),
        (r#"{ "most_actions_per_minute": 100000 }"#, "most_actions"),
    ] {
        let error = refused(enforcement);
        assert!(error.contains(names), "{enforcement}: {error}");
    }
}

#[test]
fn stricter_profiles_warn_cap_and_strict_bans_repeat_offenders() {
    let enhanced = Policy::profile(Profile::Enhanced);
    assert_eq!(enhanced.enforcement.kick_after_flags, 5);
    assert!(
        enhanced
            .enforcement
            .steps
            .iter()
            .any(|step| step.action == Penalty::Warn)
    );
    assert!(enhanced.enforcement.most_actions_per_minute > 0);
    assert!(
        !enhanced
            .enforcement
            .steps
            .iter()
            .any(|step| step.action == Penalty::Ban)
    );
    let strict = Policy::profile(Profile::Strict);
    let ban = strict
        .enforcement
        .steps
        .iter()
        .find(|step| step.action == Penalty::Ban)
        .expect("Strict bans");
    // A day, never for good, and only on a score two kicks' worth of
    // flags make.
    assert_eq!(ban.days, Some(1.0));
    assert!(ban.score.is_some_and(|score| score >= 15.0));
    for profile in Profile::ALL {
        Policy::profile(profile).validate().unwrap();
    }
}

// --- History ----------------------------------------------------------

#[test]
fn a_players_history_is_read_back_from_the_evidence_files() {
    let folder = std::env::temp_dir().join(format!(
        "shield-history-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mallory = player(5, Identity::Key);
    for session in ["one", "two"] {
        let mut shield =
            shield_with(r#"{ "format_version": 1, "enforcement": { "kick_after_flags": 3 } }"#);
        shield.set_session(SessionRef::new(
            session,
            Hosting::Dedicated,
            Transport::Secured,
        ));
        shield.set_sink(ThreadSink::spawn(
            EvidenceFile::create(&folder, session).unwrap().0,
            64,
        ));
        flag_times(&mut shield, &mallory, &speed, 0.0, 3);
        shield.report(at(4.0), &player(6, Identity::Key), speed());
    }
    // Not a file of Shield's: left alone.
    std::fs::write(folder.join("notes.txt"), "hello").unwrap();
    let history = player_history(&folder, mallory.user_id).unwrap();
    assert_eq!(history.sessions, 2);
    assert_eq!(history.flags, 6);
    assert_eq!(history.kicks, 2);
    assert_eq!(history.bans, 0);
    assert!(history.peak_score > 4.0, "{history:?}");
    assert!(history.names.contains("Mallory5"));
    assert!(history.first_unix_ms.is_some());
    let lines = history.lines();
    assert!(
        lines.iter().any(|line| line.contains("2 session")),
        "{lines:?}"
    );
    // Someone never seen has an empty history.
    let nobody = player_history(&folder, 1).unwrap();
    assert_eq!(nobody.sessions, 0);
    let _ = std::fs::remove_dir_all(&folder);
}
