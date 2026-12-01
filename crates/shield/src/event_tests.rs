//! Shield Phase 2b's tests, written before the code they test: a game's
//! NetworkEvent and NetworkFunction schemas (`shield.json`'s `events`),
//! what they accept, and their cooldowns.

use crate::*;

const BUY: &str = "SharedStorage.Shop.Buy";

fn shop() -> Policy {
    Policy::parse(
        r#"{
          "format_version": 1,
          "events": {
            "SharedStorage.Shop.Buy": {
              "args": [
                { "type": "string", "max_length": 16, "one_of": ["sword", "shield"] },
                { "type": "number", "min": 1, "max": 99, "integer": true },
                { "type": "instance", "class": "Part", "optional": true }
              ],
              "cooldown_seconds": 0.5
            },
            "SharedStorage.Aim": {
              "args": [
                { "type": "vector3", "max_length": 1.01 },
                { "type": "boolean" },
                { "type": "table", "max_entries": 4 },
                { "type": "enumitem", "enum": "KeyCode" },
                { "type": "any" }
              ]
            }
          }
        }"#,
    )
    .unwrap()
}

fn text(s: &str) -> Arg {
    Arg::String(s.to_owned())
}

fn part() -> Arg {
    Arg::Instance {
        class: Some("Part".to_owned()),
    }
}

#[test]
fn no_schema_means_every_event_is_accepted_as_before() {
    let mut shield = Shield::default();
    assert!(Policy::standard().events.is_empty());
    for args in [vec![], vec![Arg::Number(1e9), text("anything")]] {
        assert_eq!(shield.check_event(1, BUY, &args, 0.0), None);
    }
}

#[test]
fn arguments_that_fit_the_schema_are_accepted() {
    let mut shield = Shield::new(shop(), SessionRef::default());
    let fits = [text("sword"), Arg::Number(3.0), part()];
    assert_eq!(shield.check_event(1, BUY, &fits, 0.0), None);
    // The last is optional: left out, or nil.
    assert_eq!(
        shield.check_event(1, BUY, &[text("shield"), Arg::Number(99.0)], 1.0),
        None
    );
    assert_eq!(
        shield.check_event(1, BUY, &[text("shield"), Arg::Number(1.0), Arg::Nil], 2.0),
        None
    );
    let aim = [
        Arg::Vector3([0.0, 0.6, 0.8]),
        Arg::Bool(true),
        Arg::Table { entries: 4 },
        Arg::EnumItem {
            enum_name: "KeyCode".to_owned(),
            item: "E".to_owned(),
        },
        Arg::Other,
    ];
    assert_eq!(shield.check_event(1, "SharedStorage.Aim", &aim, 0.0), None);
}

#[test]
fn arguments_that_dont_fit_are_refused_and_say_which() {
    let mut shield = Shield::new(shop(), SessionRef::default());
    let cases: [(Vec<Arg>, &str); 9] = [
        // The price-or-damage exploit: a number out of range.
        (vec![text("sword"), Arg::Number(250.0)], "argument 2"),
        (vec![text("sword"), Arg::Number(1.5)], "whole number"),
        (vec![text("sword"), Arg::Number(f64::NAN)], "argument 2"),
        (vec![text("bomb"), Arg::Number(1.0)], "argument 1"),
        (vec![text(&"x".repeat(17)), Arg::Number(1.0)], "argument 1"),
        (vec![Arg::Number(1.0), Arg::Number(1.0)], "a string"),
        (vec![text("sword")], "argument 2"),
        (
            vec![
                text("sword"),
                Arg::Number(1.0),
                Arg::Instance {
                    class: Some("Model".to_owned()),
                },
            ],
            "Part",
        ),
        (
            vec![
                text("sword"),
                Arg::Number(1.0),
                part(),
                Arg::Nil,
                Arg::Bool(true),
            ],
            "at most 3",
        ),
    ];
    for (n, (args, says)) in cases.into_iter().enumerate() {
        let finding = shield
            .check_event(1, BUY, &args, n as f64 * 10.0)
            .unwrap_or_else(|| panic!("{args:?} was accepted"));
        assert_eq!(finding.rule.name, "net.event.schema");
        assert_eq!(finding.reason, EVENT_REFUSED);
        assert!(finding.severity > Severity::Info);
        let Some(EvidenceValue::Text(detail)) = finding.context.get("detail") else {
            panic!("{finding:?}");
        };
        assert!(detail.contains(says), "{args:?}: {detail}");
        assert_eq!(
            finding.context.get("event"),
            Some(&EvidenceValue::Text(BUY.to_owned()))
        );
    }
    let aim_wrong = [
        Arg::Vector3([0.0, 5.0, 0.0]),
        Arg::Bool(true),
        Arg::Table { entries: 5 },
        Arg::EnumItem {
            enum_name: "Material".to_owned(),
            item: "Wood".to_owned(),
        },
        Arg::Other,
    ];
    let finding = shield
        .check_event(1, "SharedStorage.Aim", &aim_wrong, 0.0)
        .expect("refused");
    let Some(EvidenceValue::Text(detail)) = finding.context.get("detail") else {
        panic!();
    };
    assert!(detail.contains("argument 1"), "{detail}");
}

#[test]
fn a_cooldown_allows_a_late_pair_but_not_a_stream() {
    let mut shield = Shield::new(shop(), SessionRef::default());
    let buy = [text("sword"), Arg::Number(1.0)];
    // Two arriving together (one held up by the network) are fine.
    assert_eq!(shield.check_event(1, BUY, &buy, 10.0), None);
    assert_eq!(shield.check_event(1, BUY, &buy, 10.01), None);
    let third = shield.check_event(1, BUY, &buy, 10.02).expect("too soon");
    assert_eq!(third.rule.name, "net.event.cooldown");
    assert_eq!(third.reason, EVENT_TOO_FAST);
    // Another player's are their own.
    assert_eq!(shield.check_event(2, BUY, &buy, 10.02), None);
    // Half a second later one more is allowed.
    assert_eq!(shield.check_event(1, BUY, &buy, 10.53), None);
    assert!(shield.check_event(1, BUY, &buy, 10.54).is_some());
    // At the cooldown's pace, forever.
    for n in 1..100 {
        assert_eq!(
            shield.check_event(1, BUY, &buy, 11.0 + f64::from(n) * 0.5),
            None,
            "fire {n}"
        );
    }
}

#[test]
fn a_refused_schema_check_doesnt_spend_the_cooldown() {
    let mut shield = Shield::new(shop(), SessionRef::default());
    for n in 0..5 {
        assert!(
            shield
                .check_event(1, BUY, &[Arg::Nil], f64::from(n) * 0.001)
                .is_some()
        );
    }
    let buy = [text("sword"), Arg::Number(1.0)];
    assert_eq!(shield.check_event(1, BUY, &buy, 0.01), None);
}

#[test]
fn a_player_who_leaves_starts_again_with_a_full_cooldown() {
    let mut shield = Shield::new(shop(), SessionRef::default());
    let buy = [text("sword"), Arg::Number(1.0)];
    for _ in 0..2 {
        assert_eq!(shield.check_event(1, BUY, &buy, 0.0), None);
    }
    assert!(shield.check_event(1, BUY, &buy, 0.0).is_some());
    shield.forget_player(1);
    assert_eq!(shield.check_event(1, BUY, &buy, 0.0), None);
}

#[test]
fn a_schema_with_a_typo_or_a_bad_range_is_refused() {
    let bad = [
        (r#"{ "type": "numbr" }"#, "events.SharedStorage.Shop.Buy"),
        (
            r#"{ "type": "number", "minimum": 1 }"#,
            "events.SharedStorage.Shop.Buy",
        ),
        (r#"{ "type": "number", "min": 5, "max": 1 }"#, "args[1]"),
        (
            r#"{ "type": "string", "max_length": -1 }"#,
            "events.SharedStorage.Shop.Buy",
        ),
        (r#"{ "type": "vector3", "max_length": 0 }"#, "args[1]"),
    ];
    for (arg, field) in bad {
        let text =
            format!(r#"{{ "format_version": 1, "events": {{ "{BUY}": {{ "args": [{arg}] }} }} }}"#);
        let error = Policy::parse(&text).expect_err(&text);
        assert!(error.to_string().contains(field), "{text}: {error}");
    }
    let text = format!(
        r#"{{ "format_version": 1, "events": {{ "{BUY}": {{ "cooldown_seconds": 0 }} }} }}"#
    );
    let error = Policy::parse(&text).expect_err("no cooldown of 0");
    assert!(error.to_string().contains("cooldown_seconds"), "{error}");
    let text = r#"{ "format_version": 1, "events": { "": {} } }"#;
    assert!(Policy::parse(text).is_err(), "an event needs a path");
}

#[test]
fn schemas_round_trip_through_the_file() {
    let policy = shop();
    assert_eq!(Policy::parse(&policy.to_json()).unwrap(), policy);
}
