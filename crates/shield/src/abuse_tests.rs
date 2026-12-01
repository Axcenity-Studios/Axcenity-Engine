//! Shield Phase 4's tests, written before the code they test: refused
//! joins kept as protocol evidence, addresses that keep being refused
//! cooled off, and a player's flags and balances carried over a rejoin.

use std::net::IpAddr;

use crate::*;

fn at(game_seconds: f64) -> Moment {
    Moment {
        game_seconds,
        unix_ms: 1_764_600_000_000 + (game_seconds * 1000.0) as u64,
    }
}

fn address(text: &str) -> IpAddr {
    text.parse().unwrap()
}

fn player(connection: u32) -> PlayerRef {
    PlayerRef {
        connection,
        user_id: 4242,
        name: "Mallory".to_owned(),
        identity: Identity::Key,
    }
}

fn flag(shield: &mut Shield, connection: u32, seconds: f64) -> Option<Action> {
    let finding = Finding::new(
        RuleId::new("net.movement.teleport", 1),
        Category::Movement,
        Severity::Medium,
        Confidence::High,
        "teleported",
    );
    shield.report(at(seconds), &player(connection), finding)
}

// --- Protocol events -------------------------------------------------

#[test]
fn a_refused_join_request_is_protocol_evidence_with_its_address_that_never_counts() {
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    shield.record_protocol_refusal(
        at(2.0),
        Some(address("203.0.113.9")),
        &ProtocolRefusal {
            rule: JOIN_NOT_A_REQUEST,
            category: Category::Protocol,
            for_host: "refused a player whose first message wasn't a join request".to_owned(),
        },
    );
    let event = shield.evidence().recent().next().expect("kept");
    assert_eq!(event.rule.name, JOIN_NOT_A_REQUEST);
    assert_eq!(event.category, Category::Protocol);
    assert_eq!(event.outcome, Outcome::Rejected);
    assert_eq!(event.severity, Severity::Info);
    assert_eq!(
        event.context.get("address"),
        Some(&EvidenceValue::Text("203.0.113.9".to_owned()))
    );
    assert!(shield.take_actions().is_empty());
}

#[test]
fn every_protocol_rule_has_a_dotted_name() {
    for rule in PROTOCOL_RULES {
        assert!(
            rule.starts_with("net.join.") || rule.starts_with("shield."),
            "{rule}"
        );
        assert!(RuleId::new(rule, 1).name.len() <= 64, "{rule}");
    }
}

// --- Cooling off addresses -------------------------------------------

#[test]
fn only_enhanced_and_strict_cool_addresses_off() {
    for profile in [Profile::Basic, Profile::Standard, Profile::Custom] {
        assert_eq!(Policy::profile(profile).cool_off.refusals, 0, "{profile:?}");
    }
    for profile in [Profile::Enhanced, Profile::Strict] {
        let cool_off = Policy::profile(profile).cool_off;
        assert_eq!(cool_off.refusals, 10, "{profile:?}");
        assert_eq!(cool_off.window_seconds, 60.0);
        assert_eq!(cool_off.seconds, 300.0);
    }
}

#[test]
fn an_address_refused_too_often_cools_off_for_the_policys_time() {
    let policy = Policy::profile(Profile::Enhanced).cool_off;
    let mut guard = AddressGuard::default();
    let from = address("203.0.113.9");
    for n in 0..9 {
        assert_eq!(
            guard.refused(&policy, from, f64::from(n)),
            None,
            "refusal {n}"
        );
        assert_eq!(guard.cooling(from, f64::from(n)), None);
    }
    let started = guard
        .refused(&policy, from, 9.0)
        .expect("the tenth cools it off");
    assert_eq!(started.address, from);
    assert_eq!(started.refusals, 10);
    assert_eq!(started.seconds, 300.0);
    assert_eq!(guard.cooling(from, 10.0), Some(299.0));
    // Another address is untouched.
    assert_eq!(guard.cooling(address("203.0.113.10"), 10.0), None);
    // Refusals while it cools don't make it longer.
    assert_eq!(guard.refused(&policy, from, 100.0), None);
    assert_eq!(guard.cooling(from, 308.0), Some(1.0));
    // Then it's let back, with its count started again.
    assert_eq!(guard.cooling(from, 309.0), None);
    assert_eq!(guard.refused(&policy, from, 310.0), None);
}

#[test]
fn refusals_spread_wider_than_the_window_never_cool_an_address_off() {
    let policy = Policy::profile(Profile::Strict).cool_off;
    let mut guard = AddressGuard::default();
    let from = address("2001:db8::7");
    // One every 7 seconds: never 10 within a minute.
    for n in 0..100 {
        assert_eq!(
            guard.refused(&policy, from, f64::from(n) * 7.0),
            None,
            "{n}"
        );
    }
}

#[test]
fn without_a_cool_off_nothing_is_counted() {
    let policy = Policy::standard().cool_off;
    let mut guard = AddressGuard::default();
    let from = address("203.0.113.9");
    for n in 0..1000 {
        assert_eq!(guard.refused(&policy, from, f64::from(n) * 0.01), None);
    }
    assert_eq!(guard.cooling(from, 10.0), None);
    assert_eq!(guard.addresses(), 0);
}

#[test]
fn this_computer_is_never_cooled_off_unless_a_test_asks() {
    let policy = Policy::profile(Profile::Strict).cool_off;
    let mut guard = AddressGuard::default();
    for from in [address("127.0.0.1"), address("::1")] {
        for n in 0..50 {
            assert_eq!(guard.refused(&policy, from, f64::from(n) * 0.1), None);
        }
        assert_eq!(guard.cooling(from, 5.0), None);
    }
    guard.spare_this_computer(false);
    let from = address("127.0.0.1");
    let started = (0..10).find_map(|n| guard.refused(&policy, from, f64::from(n)));
    assert!(started.is_some());
    assert!(guard.cooling(from, 10.0).is_some());
}

#[test]
fn many_addresses_take_bounded_memory() {
    let policy = Policy::profile(Profile::Strict).cool_off;
    let mut guard = AddressGuard::default();
    for n in 0..200_000u32 {
        let from = IpAddr::from(std::net::Ipv6Addr::from(
            u128::from(n) | (0x2001_0db8 << 96),
        ));
        guard.refused(&policy, from, f64::from(n) * 0.0001);
    }
    assert!(guard.addresses() <= MOST_ADDRESSES, "{}", guard.addresses());
}

#[test]
fn a_cool_off_in_shield_json_reads_validates_and_writes_back() {
    let policy = Policy::parse(
        r#"{ "format_version": 1, "network": { "cool_off": { "refusals": 4, "window_seconds": 30, "seconds": 90 } } }"#,
    )
    .unwrap();
    assert_eq!(
        policy.cool_off,
        CoolOffPolicy {
            refusals: 4,
            window_seconds: 30.0,
            seconds: 90.0
        }
    );
    assert_eq!(Policy::parse(&policy.to_json()).unwrap(), policy);
    // Turned off in a profile that has it.
    let off = Policy::parse(
        r#"{ "format_version": 1, "profile": "Strict", "network": { "cool_off": { "refusals": 0 } } }"#,
    )
    .unwrap();
    assert_eq!(off.cool_off.refusals, 0);
    assert_eq!(off.cool_off.seconds, 300.0);
    for (file, field) in [
        (
            r#"{ "refusals": 3, "window_seconds": 0 }"#,
            "network.cool_off.window_seconds",
        ),
        (
            r#"{ "refusals": 3, "seconds": -1 }"#,
            "network.cool_off.seconds",
        ),
        (
            r#"{ "refusals": 3, "seconds": 1e9 }"#,
            "network.cool_off.seconds",
        ),
        (r#"{ "refusals": 100000 }"#, "network.cool_off.refusals"),
    ] {
        let text = format!(r#"{{ "format_version": 1, "network": {{ "cool_off": {file} }} }}"#);
        match Policy::parse(&text) {
            Err(PolicyError::Invalid { field: got, .. }) => assert_eq!(got, field, "{file}"),
            other => panic!("{file}: {other:?}"),
        }
    }
    assert!(
        Policy::parse(r#"{ "format_version": 1, "network": { "cool_off": { "refusal": 3 } } }"#)
            .is_err()
    );
}

// --- Carried over a rejoin -------------------------------------------

#[test]
fn flags_carry_over_a_rejoin_by_the_same_proved_player() {
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    for n in 0..4 {
        assert_eq!(flag(&mut shield, 7, f64::from(n)), None);
    }
    shield.player_left(at(4.0), 7, Some(4242));
    let carried = shield.player_joined(at(6.0), &player(8), Some(4242));
    assert_eq!(carried.flags, 4);
    // The fifth flag on the new connection is the fifth in the window.
    let kick = flag(&mut shield, 8, 7.0).expect("kicked");
    assert!(
        matches!(
            kick,
            Action::Kick {
                connection: 8,
                count: 5,
                ..
            }
        ),
        "{kick:?}"
    );
    // The rejoin is kept as evidence that doesn't count.
    assert!(
        shield
            .evidence()
            .recent()
            .any(|event| event.rule.name == REJOIN_CARRIED && event.severity == Severity::Info)
    );
}

#[test]
fn nothing_carries_for_an_unproved_player_or_once_the_window_passed() {
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    for n in 0..4 {
        flag(&mut shield, 7, f64::from(n));
    }
    shield.player_left(at(4.0), 7, None);
    assert_eq!(
        shield.player_joined(at(5.0), &player(8), None),
        Carried::default()
    );
    assert_eq!(flag(&mut shield, 8, 6.0), None);

    for n in 0..4 {
        flag(&mut shield, 9, 10.0 + f64::from(n));
    }
    shield.player_left(at(14.0), 9, Some(77));
    // 60 seconds on from the flags, they no longer count.
    let carried = shield.player_joined(at(75.0), &player(10), Some(77));
    assert_eq!(carried.flags, 0);
    assert_eq!(flag(&mut shield, 10, 76.0), None);
}

#[test]
fn a_kicked_player_starts_again_as_before() {
    let mut shield = Shield::new(Policy::standard(), SessionRef::default());
    let kick = (0..5).find_map(|n| flag(&mut shield, 7, f64::from(n)));
    assert!(kick.is_some());
    shield.player_left(at(5.0), 7, Some(4242));
    assert_eq!(
        shield.player_joined(at(6.0), &player(8), Some(4242)).flags,
        0
    );
}

fn coins() -> Policy {
    Policy::parse(
        r#"{ "format_version": 1, "ledger": { "currencies": { "Coins": { "max_gain_per_minute": 60 } } } }"#,
    )
    .unwrap()
}

#[test]
fn a_rejoin_gets_back_its_balance_free_but_no_more() {
    let mut shield = Shield::new(coins(), SessionRef::default());
    let mallory = player(7);
    // First join: the save loads 500, free.
    assert_eq!(
        shield
            .check_currency(mallory.connection, "Coins", 0.0, 0.0)
            .value,
        0.0
    );
    assert_eq!(
        shield
            .check_currency(mallory.connection, "Coins", 500.0, 1.0)
            .value,
        500.0
    );
    shield.player_left(at(5.0), 7, Some(4242));
    let back = player(8);
    shield.player_joined(at(6.0), &back, Some(4242));
    // The game makes their Player again and loads the same save: free.
    assert_eq!(
        shield
            .check_currency(back.connection, "Coins", 0.0, 6.0)
            .value,
        0.0
    );
    let loaded = shield.check_currency(back.connection, "Coins", 500.0, 6.5);
    assert_eq!((loaded.value, loaded.finding.is_some()), (500.0, false));
    // A forged million straight after is held to the rate.
    let forged = shield.check_currency(back.connection, "Coins", 1_000_500.0, 7.0);
    assert!(forged.finding.is_some());
    assert!(forged.value < 600.0, "{}", forged.value);
}

#[test]
fn rejoining_doesnt_hand_out_a_fresh_starting_gain() {
    let mut shield = Shield::new(coins(), SessionRef::default());
    let first = player(7);
    shield.check_currency(first.connection, "Coins", 0.0, 0.0);
    shield.player_left(at(1.0), 7, Some(4242));
    let back = player(8);
    shield.player_joined(at(2.0), &back, Some(4242));
    shield.check_currency(back.connection, "Coins", 0.0, 2.0);
    // They had nothing: a million on rejoining is a gain like any other.
    let forged = shield.check_currency(back.connection, "Coins", 1_000_000.0, 2.5);
    assert!(forged.finding.is_some());
    assert!(forged.value <= 60.0, "{}", forged.value);
}

#[test]
fn departed_players_take_bounded_memory() {
    let mut shield = Shield::new(coins(), SessionRef::default());
    for n in 0..(MOST_DEPARTED as u64 + 500) {
        let who = PlayerRef {
            user_id: n + 1,
            ..player(n as u32)
        };
        shield.check_currency(who.connection, "Coins", 10.0, n as f64);
        shield.player_left(at(n as f64), n as u32, Some(n + 1));
    }
    assert!(shield.departed() <= MOST_DEPARTED);
}

// --- A damaged shield.json --------------------------------------------

#[test]
fn a_damaged_shield_json_is_an_error_never_a_panic() {
    let full = Policy::parse(
        r#"{ "format_version": 1, "profile": "Strict",
            "events": { "SharedStorage.Shop.Buy": {
                "args": [ { "type": "string", "one_of": ["sword"] }, { "type": "number", "min": 1, "max": 99, "integer": true } ],
                "cooldown_seconds": 0.5 } },
            "ledger": { "currencies": { "Coins": { "max_gain_per_minute": 120, "max": 5000 } }, "item_id_attribute": "Serial" },
            "network": { "cool_off": { "refusals": 5 } } }"#,
    )
    .unwrap()
    .to_json();
    // xorshift64*, as `net`'s fuzz tests: no dependency.
    let mut state = 0x5eed_4003_u64;
    let mut next = move || {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        state.wrapping_mul(0x2545_f491_4f6c_dd1d)
    };
    let pieces = [
        "-1",
        "1e308",
        "NaN",
        "\"\"",
        "null",
        "[]",
        "{}",
        "true",
        "0",
        "99999999999999999999",
    ];
    let mut read = 0;
    for _ in 0..20_000 {
        let mut text = full.clone().into_bytes();
        for _ in 0..1 + next() % 3 {
            let at = (next() as usize) % (text.len() + 1);
            match next() % 4 {
                0 if at < text.len() => text[at] = next() as u8,
                1 => text.truncate(at),
                2 => {
                    let piece = pieces[(next() as usize) % pieces.len()];
                    text.splice(at..at, piece.bytes());
                }
                _ if at < text.len() => {
                    text.remove(at);
                }
                _ => {}
            }
        }
        let text = String::from_utf8_lossy(&text);
        if Policy::parse(&text).is_ok() {
            read += 1;
        }
    }
    assert!(read > 0, "some damage still reads");
}
