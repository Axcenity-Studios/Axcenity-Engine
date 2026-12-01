//! Shield Phase 2a's tests, written before the code they test: the
//! movement policy (`shield.json`'s `movement`) and the exceptions a game
//! grants a player (`Shield::allow_movement`, `Shield::expect_teleport`).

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

fn bob() -> PlayerRef {
    PlayerRef {
        connection: 2,
        user_id: 7,
        name: "Bob".to_owned(),
        identity: Identity::Steam,
    }
}

// ---- The movement policy ---------------------------------------------------

#[test]
fn standard_movement_is_todays_numbers() {
    // MP3b's and Phase 66's constants (`ownership.rs`, `movement.rs`).
    let movement = Policy::standard().movement;
    assert_eq!(movement.speed_tolerance, 1.15);
    assert_eq!(movement.teleport_distance, 30.0);
    assert_eq!(movement.owned_part_speed, 400.0);
    assert!(!movement.owned_part_walls, "a check Standard didn't make");
    assert_eq!(movement.strikes, 40);
    assert_eq!(movement.strikes_back_per_second, 4.0);
    assert_eq!(movement, MovementPolicy::STANDARD);
    assert_eq!(MovementPolicy::default(), MovementPolicy::STANDARD);
}

#[test]
fn stricter_profiles_check_owned_parts_for_walls() {
    assert!(Policy::profile(Profile::Enhanced).movement.owned_part_walls);
    assert!(Policy::profile(Profile::Strict).movement.owned_part_walls);
    for profile in [Profile::Basic, Profile::Standard, Profile::Custom] {
        assert_eq!(Policy::profile(profile).movement, MovementPolicy::STANDARD);
    }
}

#[test]
fn a_games_movement_settings_change_only_what_they_name() {
    let policy = Policy::parse(
        r#"{ "format_version": 1, "movement": { "teleport_distance": 80, "owned_part_walls": true } }"#,
    )
    .unwrap();
    assert_eq!(policy.movement.teleport_distance, 80.0);
    assert!(policy.movement.owned_part_walls);
    assert_eq!(policy.movement.speed_tolerance, 1.15);
    assert_eq!(policy.movement.strikes, 40);
    // A developer can turn off a profile's wall check for parts.
    let policy = Policy::parse(
        r#"{ "format_version": 1, "profile": "Strict", "movement": { "owned_part_walls": false } }"#,
    )
    .unwrap();
    assert!(!policy.movement.owned_part_walls);
}

#[test]
fn movement_settings_round_trip_through_the_file() {
    let mut policy = Policy::profile(Profile::Custom);
    policy.movement.speed_tolerance = 1.5;
    policy.movement.strikes = 12;
    assert_eq!(Policy::parse(&policy.to_json()).unwrap(), policy);
}

#[test]
fn movement_settings_out_of_range_are_refused() {
    for (field, value) in [
        ("speed_tolerance", "0.9"),
        ("speed_tolerance", "5"),
        ("teleport_distance", "0"),
        ("teleport_distance", "20000"),
        ("owned_part_speed", "-1"),
        ("owned_part_speed", "1e9"),
        ("strikes", "0"),
        ("strikes", "100000"),
        ("strikes_back_per_second", "0"),
        ("strikes_back_per_second", "5000"),
    ] {
        let text = format!(r#"{{ "format_version": 1, "movement": {{ "{field}": {value} }} }}"#);
        let error = Policy::parse(&text).expect_err(&text);
        assert!(
            matches!(&error, PolicyError::Invalid { field: f, .. } if f == &format!("movement.{field}")),
            "{text}: {error:?}"
        );
    }
    let error = Policy::parse(r#"{ "format_version": 1, "movement": { "teleport": 10 } }"#)
        .expect_err("a typo");
    assert!(error.to_string().contains("teleport"), "{error}");
}

// ---- Exceptions --------------------------------------------------------------

fn jetpack() -> MovementAllowance {
    MovementAllowance {
        speed: Some(60.0),
        fly: true,
        through_walls: false,
    }
}

#[test]
fn a_player_has_no_exceptions_until_the_game_grants_one() {
    let shield = Shield::default();
    assert_eq!(shield.movement_allowance(1, 0.0), MovementAllowance::NONE);
    assert!(!shield.teleport_expected(1, 0.0));
}

#[test]
fn an_exception_lasts_as_long_as_granted_and_only_for_its_player() {
    let mut shield = Shield::default();
    shield
        .allow_movement(at(10.0), &ann(), jetpack(), 5.0)
        .unwrap();
    assert_eq!(shield.movement_allowance(1, 10.0), jetpack());
    assert_eq!(shield.movement_allowance(1, 14.9), jetpack());
    assert_eq!(shield.movement_allowance(1, 15.1), MovementAllowance::NONE);
    assert_eq!(shield.movement_allowance(2, 12.0), MovementAllowance::NONE);
}

#[test]
fn exceptions_granted_together_add_up() {
    let mut shield = Shield::default();
    shield
        .allow_movement(at(0.0), &ann(), jetpack(), 10.0)
        .unwrap();
    let ghost = MovementAllowance {
        speed: Some(30.0),
        fly: false,
        through_walls: true,
    };
    shield.allow_movement(at(1.0), &ann(), ghost, 2.0).unwrap();
    // Together: the faster speed, flight and walls.
    assert_eq!(
        shield.movement_allowance(1, 2.0),
        MovementAllowance {
            speed: Some(60.0),
            fly: true,
            through_walls: true,
        }
    );
    // The short one ends; the long one stays.
    assert_eq!(shield.movement_allowance(1, 5.0), jetpack());
}

#[test]
fn an_expected_teleport_is_used_once() {
    let mut shield = Shield::default();
    shield.expect_teleport(at(3.0), &ann(), 2.0).unwrap();
    assert!(shield.teleport_expected(1, 4.0));
    assert!(!shield.teleport_expected(2, 4.0));
    assert!(shield.take_teleport(1, 4.0));
    assert!(!shield.teleport_expected(1, 4.0), "one teleport each time");
    assert!(!shield.take_teleport(1, 4.0));
    // Not used in time: gone.
    shield.expect_teleport(at(10.0), &ann(), 2.0).unwrap();
    assert!(!shield.take_teleport(1, 12.5));
}

#[test]
fn exceptions_are_kept_as_evidence_and_never_count_against_the_player() {
    let mut policy = Policy::standard();
    policy.enforcement.kick_after_flags = 1;
    let mut shield = Shield::new(policy, SessionRef::default());
    shield
        .allow_movement(at(1.0), &ann(), jetpack(), 5.0)
        .unwrap();
    shield.expect_teleport(at(2.0), &ann(), 1.0).unwrap();
    assert!(shield.take_actions().is_empty());
    let events: Vec<&SecurityEvent> = shield.evidence().for_user(4242).collect();
    assert_eq!(events.len(), 2);
    let teleport = events[0];
    assert_eq!(teleport.rule.name, "shield.expect-teleport");
    assert_eq!(teleport.severity, Severity::Info);
    assert_eq!(teleport.outcome, Outcome::Allowed);
    let granted = events[1];
    assert_eq!(granted.rule.name, "shield.allow-movement");
    assert_eq!(granted.category, Category::Movement);
    assert_eq!(
        granted.context.get("speed"),
        Some(&EvidenceValue::Number(60.0))
    );
    assert_eq!(granted.context.get("fly"), Some(&EvidenceValue::Bool(true)));
    assert_eq!(
        granted.context.get("seconds"),
        Some(&EvidenceValue::Number(5.0))
    );
    // Neither counts as a flag: the next real one is the first.
    let action = shield.report(
        at(3.0),
        &ann(),
        Finding::new(
            RuleId::new("net.movement.speed", 1),
            Category::Movement,
            Severity::Medium,
            Confidence::Medium,
            "moved its character faster than it can go",
        ),
    );
    assert!(matches!(action, Some(Action::Kick { count: 1, .. })));
}

#[test]
fn exceptions_out_of_range_are_refused_and_change_nothing() {
    let mut shield = Shield::default();
    for (allowance, seconds) in [
        (jetpack(), 0.0),
        (jetpack(), -1.0),
        (jetpack(), f64::NAN),
        (jetpack(), 90_000.0),
        (
            MovementAllowance {
                speed: Some(0.0),
                ..MovementAllowance::NONE
            },
            1.0,
        ),
        (
            MovementAllowance {
                speed: Some(f64::INFINITY),
                ..MovementAllowance::NONE
            },
            1.0,
        ),
    ] {
        let error = shield
            .allow_movement(at(0.0), &ann(), allowance, seconds)
            .expect_err(&format!("{allowance:?} for {seconds}"));
        assert!(
            matches!(error, ShieldError::InvalidAllowance(_)),
            "{error:?}"
        );
    }
    assert!(shield.expect_teleport(at(0.0), &ann(), 0.0).is_err());
    assert!(shield.expect_teleport(at(0.0), &ann(), 120.0).is_err());
    assert_eq!(shield.movement_allowance(1, 0.0), MovementAllowance::NONE);
    assert!(shield.evidence().is_empty());
}

#[test]
fn a_player_who_leaves_loses_their_exceptions() {
    let mut shield = Shield::default();
    shield
        .allow_movement(at(0.0), &ann(), jetpack(), 60.0)
        .unwrap();
    shield.expect_teleport(at(0.0), &ann(), 5.0).unwrap();
    shield
        .allow_movement(at(0.0), &bob(), jetpack(), 60.0)
        .unwrap();
    shield.forget_player(1);
    // A new player on the same connection starts with none.
    assert_eq!(shield.movement_allowance(1, 1.0), MovementAllowance::NONE);
    assert!(!shield.teleport_expected(1, 1.0));
    assert_eq!(shield.movement_allowance(2, 1.0), jetpack());
}
