//! Shield Phase 2c's tests, written before the code they test: the
//! ledger's currency limits (how fast a player's balance may grow, and
//! how high), the gains a game allows beyond them, and items that exist
//! twice.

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

/// Coins may grow by 60 a minute (one a second) and never past 1000;
/// a player's balance is their own from 10 seconds after it first shows.
fn coins_shield() -> Shield {
    let policy = Policy::parse(
        r#"{ "format_version": 1, "ledger": {
            "currencies": { "Coins": { "max_gain_per_minute": 60, "max": 1000 } }
        } }"#,
    )
    .unwrap();
    Shield::new(policy, SessionRef::default())
}

/// Ann's Coins start at 100 (a save loaded) and settle past the start.
fn settled(shield: &mut Shield) {
    assert_eq!(shield.check_currency(1, "Coins", 0.0, 0.0).finding, None);
    // Loading the save within the starting seconds isn't a gain.
    let loaded = shield.check_currency(1, "Coins", 100.0, 2.0);
    assert_eq!(loaded.value, 100.0);
    assert_eq!(loaded.finding, None);
    assert_eq!(shield.check_currency(1, "Coins", 100.0, 20.0).finding, None);
}

// ---- The ledger policy -------------------------------------------------------

#[test]
fn standard_has_no_ledger() {
    let ledger = Policy::standard().ledger;
    assert!(ledger.currencies.is_empty());
    assert_eq!(ledger.item_id_attribute, None);
    assert_eq!(ledger.starting_seconds, 10.0);
    // A currency the policy doesn't name is never touched.
    let mut shield = Shield::default();
    let check = shield.check_currency(1, "Coins", 1e12, 0.0);
    assert_eq!(check.value, 1e12);
    assert_eq!(check.finding, None);
}

#[test]
fn ledger_settings_are_checked_and_round_trip() {
    let policy = Policy::parse(
        r#"{ "format_version": 1, "ledger": {
            "currencies": { "Coins": { "max_gain_per_minute": 600 }, "Gems": { "max": 50 } },
            "item_id_attribute": "Serial",
            "starting_seconds": 30
        } }"#,
    )
    .unwrap();
    assert_eq!(
        policy.ledger.currencies["Coins"],
        CurrencyLimits {
            max_gain_per_minute: Some(600.0),
            max: None
        }
    );
    assert_eq!(policy.ledger.currencies["Gems"].max, Some(50.0));
    assert_eq!(policy.ledger.item_id_attribute.as_deref(), Some("Serial"));
    assert_eq!(policy.ledger.starting_seconds, 30.0);
    assert_eq!(Policy::parse(&policy.to_json()).unwrap(), policy);
    for (bad, field) in [
        (
            r#"{ "currencies": { "Coins": {} } }"#,
            "ledger.currencies.Coins",
        ),
        (
            r#"{ "currencies": { "Coins": { "max_gain_per_minute": 0 } } }"#,
            "ledger.currencies.Coins.max_gain_per_minute",
        ),
        (
            r#"{ "currencies": { "Coins": { "max": -1 } } }"#,
            "ledger.currencies.Coins.max",
        ),
        (
            r#"{ "currencies": { "": { "max": 1 } } }"#,
            "ledger.currencies.",
        ),
        (r#"{ "item_id_attribute": "" }"#, "ledger.item_id_attribute"),
        (r#"{ "starting_seconds": 301 }"#, "ledger.starting_seconds"),
        (r#"{ "starting_secs": 3 }"#, "starting_secs"),
    ] {
        let text = format!(r#"{{ "format_version": 1, "ledger": {bad} }}"#);
        let error = Policy::parse(&text).expect_err(&text);
        assert!(error.to_string().contains(field), "{text}: {error}");
    }
}

// ---- Currencies ----------------------------------------------------------------

#[test]
fn gains_within_the_rate_are_the_players_own() {
    let mut shield = coins_shield();
    settled(&mut shield);
    // A coin a second, for a minute: exactly the rate.
    for second in 1..=60 {
        let value = 100.0 + f64::from(second);
        let check = shield.check_currency(1, "Coins", value, 20.0 + f64::from(second));
        assert_eq!((check.value, check.finding), (value, None), "{second}");
    }
    // Spending is never limited.
    let spent = shield.check_currency(1, "Coins", 5.0, 81.0);
    assert_eq!((spent.value, spent.finding), (5.0, None));
}

#[test]
fn a_gain_faster_than_the_rate_is_held_to_it_and_refused_with_what_was_seen() {
    let mut shield = coins_shield();
    settled(&mut shield);
    // A forged "collect 900": only the minute's 60 it may still gain is
    // kept.
    let check = shield.check_currency(1, "Coins", 1000.0, 21.0);
    assert_eq!(check.value, 160.0);
    let finding = check.finding.expect("refused");
    assert_eq!(finding.rule.name, "net.ledger.gain");
    assert_eq!(finding.category, Category::Economy);
    assert_eq!(finding.reason, CURRENCY_TOO_FAST);
    let seen = finding.observed.unwrap();
    assert_eq!((seen.observed, seen.expected), (900.0, 60.0));
    assert_eq!(seen.unit, "Coins");
    assert_eq!(
        finding.context.get("currency"),
        Some(&EvidenceValue::Text("Coins".to_owned()))
    );
    // The check records nothing itself: the host reports it.
    assert!(shield.evidence().is_empty());
    // The budget is spent: a coin more a moment later is too fast too.
    let check = shield.check_currency(1, "Coins", 161.0, 21.1);
    assert!(check.value < 161.0, "{check:?}");
    assert!(check.finding.is_some());
    // A minute later it may grow again.
    let check = shield.check_currency(1, "Coins", check.value + 29.0, 51.1);
    assert_eq!(check.finding, None);
}

#[test]
fn only_the_first_gain_early_on_is_a_starting_balance() {
    let mut shield = coins_shield();
    shield.check_currency(1, "Coins", 0.0, 0.0);
    assert_eq!(shield.check_currency(1, "Coins", 100.0, 1.0).finding, None);
    // A forged "collect 900" straight after joining is held to the rate,
    // starting seconds or not.
    let check = shield.check_currency(1, "Coins", 1000.0, 2.0);
    assert_eq!(check.value, 160.0);
    assert!(check.finding.is_some());
}

#[test]
fn a_balance_past_the_most_is_held_to_it() {
    let mut shield = coins_shield();
    // Even a starting balance can't be more than the most.
    let check = shield.check_currency(1, "Coins", 5000.0, 0.0);
    assert_eq!(check.value, 1000.0);
    let finding = check.finding.expect("refused");
    assert_eq!(finding.rule.name, "net.ledger.max");
    assert_eq!(finding.reason, CURRENCY_OVER_MAX);
    assert_eq!(finding.observed.unwrap().expected, 1000.0);
}

#[test]
fn a_balance_that_isnt_a_number_goes_back_to_what_it_was() {
    let mut shield = coins_shield();
    settled(&mut shield);
    for bad in [f64::NAN, f64::INFINITY] {
        let check = shield.check_currency(1, "Coins", bad, 21.0);
        assert_eq!(check.value, 100.0);
        assert_eq!(check.finding.expect("refused").rule.name, "net.ledger.gain");
    }
}

#[test]
fn each_player_and_currency_has_its_own_balance_and_leaving_forgets_it() {
    let policy = Policy::parse(
        r#"{ "format_version": 1, "ledger": { "currencies": {
            "Coins": { "max_gain_per_minute": 60 }, "Gems": { "max_gain_per_minute": 6 }
        } } }"#,
    )
    .unwrap();
    let mut shield = Shield::new(policy, SessionRef::default());
    for (connection, currency) in [(1, "Coins"), (2, "Coins"), (1, "Gems")] {
        shield.check_currency(connection, currency, 0.0, 0.0);
    }
    assert_eq!(shield.check_currency(1, "Coins", 60.0, 20.0).finding, None);
    assert_eq!(shield.check_currency(2, "Coins", 60.0, 20.0).finding, None);
    assert!(
        shield
            .check_currency(1, "Gems", 60.0, 20.0)
            .finding
            .is_some()
    );
    // Ann leaves and comes back: her balance starts again.
    shield.forget_player(1);
    assert_eq!(shield.check_currency(1, "Gems", 60.0, 21.0).finding, None);
}

#[test]
fn a_gain_the_game_allows_goes_beyond_the_rate_once_and_is_kept_as_evidence() {
    let mut shield = coins_shield();
    settled(&mut shield);
    // The player bought 500 coins: the game says so first.
    shield
        .allow_gain(at(21.0), &ann(), "Coins", 500.0, 10.0)
        .unwrap();
    let check = shield.check_currency(1, "Coins", 600.0, 21.5);
    assert_eq!((check.value, check.finding), (600.0, None));
    // Used up: the next 500 is held to the rate.
    let check = shield.check_currency(1, "Coins", 1000.0, 22.0);
    assert!(check.finding.is_some());
    let note = shield
        .evidence()
        .recent()
        .find(|event| event.rule.name == ALLOW_GAIN)
        .expect("kept");
    assert_eq!(note.severity, Severity::Info);
    assert_eq!(note.outcome, Outcome::Allowed);
    assert_eq!(
        note.context.get("amount"),
        Some(&EvidenceValue::Number(500.0))
    );
    // One unused runs out.
    shield
        .allow_gain(at(30.0), &ann(), "Coins", 500.0, 1.0)
        .unwrap();
    let check = shield.check_currency(1, "Coins", check.value + 400.0, 40.0);
    assert!(check.finding.is_some());
}

#[test]
fn a_gain_allowance_is_checked() {
    let mut shield = coins_shield();
    for (currency, amount, seconds) in [
        ("Gold", 5.0, 1.0),
        ("Coins", 0.0, 1.0),
        ("Coins", f64::NAN, 1.0),
        ("Coins", 5.0, 0.0),
        ("Coins", 5.0, 1e9),
    ] {
        assert!(
            shield
                .allow_gain(at(1.0), &ann(), currency, amount, seconds)
                .is_err(),
            "{currency} {amount} {seconds}"
        );
    }
    assert!(shield.evidence().is_empty());
}

// ---- Items -----------------------------------------------------------------------

#[test]
fn an_item_held_twice_is_a_copy_and_the_one_held_before_stays() {
    let mut shield = Shield::default();
    assert!(
        shield
            .check_items(&[(10, "sword-1"), (11, "bow-1")])
            .is_empty()
    );
    // A copy of the sword turns up (in someone else's hands, or the same
    // player's): the copy is refused, whichever comes first.
    let copies = shield.check_items(&[(12, "sword-1"), (10, "sword-1"), (11, "bow-1")]);
    assert_eq!(copies.len(), 1);
    let (index, finding) = &copies[0];
    assert_eq!(*index, 0);
    assert_eq!(finding.rule.name, "net.ledger.duplicate");
    assert_eq!(finding.category, Category::Inventory);
    assert_eq!(finding.reason, ITEM_DUPLICATED);
    assert_eq!(
        finding.context.get("item"),
        Some(&EvidenceValue::Text("sword-1".to_owned()))
    );
    assert_eq!(
        finding.context.get("original"),
        Some(&EvidenceValue::Instance(10))
    );
    // Two new copies at once: the first stays.
    let copies = shield.check_items(&[(10, "sword-1"), (20, "gem-1"), (21, "gem-1")]);
    assert_eq!(copies.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [2]);
}

#[test]
fn an_item_that_changes_hands_or_is_remade_isnt_a_copy() {
    let mut shield = Shield::default();
    shield.check_items(&[(10, "sword-1")]);
    // Traded: the same item, held by someone else (the host passes items
    // by instance, whoever holds them).
    assert!(shield.check_items(&[(10, "sword-1")]).is_empty());
    // Remade: the old one is gone when the new one turns up.
    assert!(shield.check_items(&[(30, "sword-1")]).is_empty());
    // Dropped (not held) and picked up again.
    assert!(shield.check_items(&[]).is_empty());
    assert!(shield.check_items(&[(30, "sword-1")]).is_empty());
}
