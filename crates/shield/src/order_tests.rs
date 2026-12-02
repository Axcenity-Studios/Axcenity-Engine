//! Shield Phase 8's tests, written before the code they test: a game's
//! server Scripts order a warning, a restriction, a kick or a ban
//! (`ShieldService`), and each order goes through the same safeguards as
//! the policy's ladder (a ban needs a proved identity, a ban for good
//! needs sure evidence from two rules, the cap on actions a minute, dry
//! runs), and is kept as evidence with who decided it. Nothing a Script
//! orders lowers protection: there's no order to lift a ban or turn a
//! check off.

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

fn shield_with(json: &str) -> Shield {
    let policy = Policy::parse(json).unwrap_or_else(|error| panic!("{error}: {json}"));
    Shield::new(
        policy,
        SessionRef::new("s1", Hosting::Dedicated, Transport::Secured),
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

fn order(
    shield: &mut Shield,
    now: f64,
    who: &PlayerRef,
    order: Order,
    reason: &str,
) -> Result<Option<Action>, ShieldError> {
    shield.order(at(now), who, order, reason, SCRIPT)
}

#[test]
fn a_script_warns_restricts_and_bans_and_each_is_kept_as_decided_by_a_script() {
    let mut shield = Shield::default();
    let mallory = player(5, Identity::Key);

    let warned = order(
        &mut shield,
        1.0,
        &mallory,
        Order::Warn {
            message: "Stay inside the arena.".to_owned(),
        },
        "left the arena",
    )
    .unwrap();
    assert_eq!(
        warned,
        Some(Action::Warn {
            connection: 5,
            message: "Stay inside the arena.".to_owned()
        })
    );

    let restricted = order(
        &mut shield,
        2.0,
        &mallory,
        Order::Restrict {
            category: Category::Movement,
            seconds: 30.0,
        },
        "left the arena again",
    )
    .unwrap();
    assert!(
        matches!(
            restricted,
            Some(Action::Restrict {
                connection: 5,
                category: Category::Movement,
                seconds: 30.0,
                ..
            })
        ),
        "{restricted:?}"
    );
    assert!(shield.restricted(5, Category::Movement, 20.0));
    assert!(!shield.restricted(5, Category::Movement, 33.0));

    let banned = order(
        &mut shield,
        3.0,
        &mallory,
        Order::Ban { days: Some(2.0) },
        "used a known duplication exploit",
    )
    .unwrap();
    let Some(Action::Ban {
        connection: 5,
        ban,
        until_unix_ms,
        ..
    }) = banned
    else {
        panic!("{banned:?}")
    };
    assert_eq!(until_unix_ms, Some(at(3.0).unix_ms + 2 * DAY_MS));
    let kept = shield.bans().get(ban).expect("kept");
    assert_eq!(kept.decided_by, SCRIPT);
    // The Script's own words, not "their device …".
    assert_eq!(kept.reason, "used a known duplication exploit");

    let recorded = actions_recorded(&shield);
    let actions: Vec<&str> = recorded.iter().map(|event| text(event, "action")).collect();
    assert_eq!(actions, ["warn", "restrict", "ban"]);
    assert!(
        recorded
            .iter()
            .all(|event| text(event, "decided_by") == SCRIPT)
    );
    // Orders never count against the player themselves.
    assert!(recorded.iter().all(|event| event.score.is_none()));
    assert!(
        recorded[0].reason.contains("left the arena"),
        "{}",
        recorded[0].reason
    );
}

#[test]
fn a_script_kick_is_kept_and_starts_the_players_count_again() {
    let mut shield = Shield::default();
    let mallory = player(6, Identity::Unverified);
    for second in 0..3 {
        shield.report(at(f64::from(second)), &mallory, unreadable());
    }
    let kicked = order(&mut shield, 4.0, &mallory, Order::Kick, "griefed spawn").unwrap();
    assert!(
        matches!(
            kicked,
            Some(Action::Kick {
                connection: 6,
                count: 3,
                ..
            })
        ),
        "{kicked:?}"
    );
    // Two more flags don't reach Standard's five: the kick reset them.
    for second in 5..7 {
        assert_eq!(
            shield.report(at(f64::from(second)), &mallory, unreadable()),
            None
        );
    }
}

#[test]
fn a_script_ban_still_needs_a_proved_identity() {
    // Anyone can say any UserId without a key (ADR-0057 Q5): a Script
    // can't ban such a player either. They're kicked.
    let mut shield = Shield::default();
    let anon = player(7, Identity::Unverified);
    let action = order(
        &mut shield,
        1.0,
        &anon,
        Order::Ban { days: Some(1.0) },
        "cheated",
    )
    .unwrap();
    assert!(
        matches!(action, Some(Action::Kick { connection: 7, .. })),
        "{action:?}"
    );
    assert!(shield.bans().is_empty());
    let recorded = actions_recorded(&shield);
    assert_eq!(text(recorded[0], "action"), "kick");
    assert_eq!(text(recorded[0], "decided_by"), SCRIPT);
    assert!(
        recorded[0].reason.contains("nothing proved"),
        "{}",
        recorded[0].reason
    );
}

#[test]
fn a_script_ban_for_good_needs_sure_evidence_from_two_rules() {
    let mut shield = Shield::default();
    let mallory = player(8, Identity::Steam);
    // No evidence at all: a Script's word alone can't ban for good.
    let action = order(
        &mut shield,
        1.0,
        &mallory,
        Order::Ban { days: None },
        "cheated",
    )
    .unwrap();
    assert!(matches!(action, Some(Action::Kick { .. })), "{action:?}");
    assert!(shield.bans().is_empty());
    assert!(
        actions_recorded(&shield)[0].reason.contains("two rules"),
        "{:?}",
        actions_recorded(&shield)[0]
    );
    // Certain evidence from two rules in the window: banned for good.
    let mallory = player(9, Identity::Steam);
    shield.report(at(10.0), &mallory, unreadable());
    shield.report(at(11.0), &mallory, server_only());
    let action = order(
        &mut shield,
        12.0,
        &mallory,
        Order::Ban { days: None },
        "cheated",
    )
    .unwrap();
    let Some(Action::Ban {
        ban,
        until_unix_ms: None,
        ..
    }) = action
    else {
        panic!("{action:?}")
    };
    let kept = shield.bans().get(ban).expect("kept");
    // The flags it rests on travel with it.
    assert_eq!(kept.evidence.len(), 2);
}

#[test]
fn script_orders_count_toward_the_cap_and_a_dry_run_only_records() {
    let mut shield =
        shield_with(r#"{ "format_version": 1, "enforcement": { "most_actions_per_minute": 2 } }"#);
    let kicks: Vec<Option<Action>> = (1..=4)
        .map(|connection| {
            let who = player(connection, Identity::Key);
            order(
                &mut shield,
                f64::from(connection),
                &who,
                Order::Kick,
                "griefed",
            )
            .unwrap()
        })
        .collect();
    assert_eq!(kicks.iter().flatten().count(), 2, "{kicks:?}");
    assert!(
        shield
            .evidence()
            .recent()
            .any(|event| event.rule.name == ACTION_CAP)
    );

    let mut shield = shield_with(r#"{ "format_version": 1, "enforcement": { "dry_run": true } }"#);
    let mallory = player(5, Identity::Key);
    let action = order(
        &mut shield,
        1.0,
        &mallory,
        Order::Ban { days: Some(1.0) },
        "cheated",
    )
    .unwrap();
    assert_eq!(action, None);
    assert!(shield.bans().is_empty());
    let action = order(
        &mut shield,
        2.0,
        &mallory,
        Order::Restrict {
            category: Category::Network,
            seconds: 10.0,
        },
        "spammed",
    )
    .unwrap();
    assert_eq!(action, None);
    assert!(!shield.restricted(5, Category::Network, 3.0));
    let recorded = actions_recorded(&shield);
    assert_eq!(recorded.len(), 2);
    assert!(
        recorded
            .iter()
            .all(|event| event.context.get("dry_run") == Some(&EvidenceValue::Bool(true)))
    );
}

#[test]
fn bad_orders_are_refused_with_why_and_nothing_is_done() {
    let mut shield = Shield::default();
    let mallory = player(5, Identity::Key);
    let long = "x".repeat(501);
    let cases: Vec<(Order, &str, &str)> = vec![
        (Order::Kick, "  ", "reason"),
        (Order::Kick, &long, "reason"),
        (
            Order::Warn {
                message: String::new(),
            },
            "why",
            "message",
        ),
        (
            Order::Warn {
                message: "two\nlines".to_owned(),
            },
            "why",
            "message",
        ),
        (
            Order::Restrict {
                category: Category::Protocol,
                seconds: 10.0,
            },
            "why",
            "movement or network",
        ),
        (
            Order::Restrict {
                category: Category::Movement,
                seconds: 0.5,
            },
            "why",
            "1 to",
        ),
        (
            Order::Restrict {
                category: Category::Movement,
                seconds: f64::NAN,
            },
            "why",
            "1 to",
        ),
        (Order::Ban { days: Some(0.0) }, "why", "days"),
        (Order::Ban { days: Some(1e9) }, "why", "days"),
        (
            Order::Ban {
                days: Some(f64::INFINITY),
            },
            "why",
            "days",
        ),
    ];
    for (bad, reason, says) in cases {
        let shown = format!("{bad:?}");
        let error = order(&mut shield, 1.0, &mallory, bad, reason)
            .expect_err(&shown)
            .to_string();
        assert!(error.contains(says), "{shown}: {error}");
    }
    assert!(shield.evidence().is_empty());
    assert!(shield.bans().is_empty());
    assert!(!shield.restricted(5, Category::Movement, 2.0));
}

#[test]
fn an_order_from_a_policy_ladder_is_still_named_by_its_step() {
    // The ladder's own decisions keep their names.
    let mut shield = shield_with(
        r#"{ "format_version": 1, "enforcement": { "kick_after_flags": 0, "steps": [
            { "flags": 1, "action": "warn" }
        ] } }"#,
    );
    let mallory = player(5, Identity::Key);
    shield.report(at(1.0), &mallory, unreadable());
    assert_eq!(
        text(actions_recorded(&shield)[0], "decided_by"),
        "enforcement.steps[0]"
    );
}

#[test]
fn a_players_standing_is_read_for_scripts() {
    let mut shield = Shield::default();
    let mallory = player(5, Identity::Key);
    let other = player(6, Identity::Key);
    shield.report(at(1.0), &mallory, unreadable());
    shield.report(at(2.0), &other, server_only());
    shield.report(at(3.0), &mallory, server_only());
    let events = shield.player_evidence(5, 10);
    let rules: Vec<&str> = events
        .iter()
        .map(|event| event.rule.name.as_str())
        .collect();
    // Newest first, theirs only.
    assert_eq!(
        rules,
        ["net.protocol.server-only", "net.protocol.unreadable"]
    );
    assert_eq!(shield.player_evidence(5, 1).len(), 1);
    assert!(shield.score(5, 3.0) > 0.0);
}
