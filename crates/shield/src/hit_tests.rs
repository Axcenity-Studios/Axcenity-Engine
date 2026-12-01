//! Shield Phase 2b's hit tests, written before the code they test: where
//! targets were (the rewind history), and a device's claimed hit checked
//! against where its player saw the target, within the policy's limits.

use crate::*;

/// A target running along X at 20 units a second, recorded each frame
/// for two seconds: at time t it's at x = 20 t.
fn running_target(shield: &mut Shield) {
    for frame in 0..=120 {
        let t = f64::from(frame) / 60.0;
        shield.record_position(7, t, [20.0 * t, 0.0, 0.0]);
    }
}

fn claim(hit: [f64; 3], seconds_ago: f64) -> HitClaim {
    HitClaim {
        target: 7,
        target_radius: 1.5,
        shooter: [0.0, 0.0, -10.0],
        hit,
        seconds_ago,
        max_range: Some(100.0),
    }
}

#[test]
fn the_history_says_where_a_target_was_between_frames() {
    let mut shield = Shield::default();
    running_target(&mut shield);
    let was = shield.position_at(7, 1.5).unwrap();
    assert!((was[0] - 30.0).abs() < 1e-6, "{was:?}");
    // Between two frames: in between.
    let between = shield.position_at(7, 1.5 + 0.5 / 60.0).unwrap();
    assert!(
        (between[0] - (30.0 + 10.0 / 60.0)).abs() < 1e-6,
        "{between:?}"
    );
    assert_eq!(shield.position_at(8, 1.5), None, "never recorded");
}

#[test]
fn the_history_keeps_only_as_far_back_as_a_rewind_may_go() {
    let mut shield = Shield::default();
    running_target(&mut shield);
    let oldest = 2.0 - shield.policy().hits.max_rewind_seconds - 0.25;
    assert_eq!(shield.position_at(7, oldest - 0.05), None);
    assert!(shield.position_at(7, 1.9).is_some());
}

#[test]
fn a_hit_where_the_shooter_saw_the_target_is_accepted() {
    let mut shield = Shield::default();
    running_target(&mut shield);
    // At 2 s the target is at x = 40; the shooter's device, 0.2 s behind,
    // showed it at x = 36 and hit it there.
    let verdict = shield.check_hit(2.0, &claim([36.0, 0.5, 0.0], 0.2));
    assert_eq!(verdict, None);
    // Within the tolerance of its size.
    let verdict = shield.check_hit(2.0, &claim([36.0, 3.0, 0.0], 0.2));
    assert_eq!(verdict, None);
}

#[test]
fn a_hit_where_the_target_never_was_is_refused_with_what_was_seen() {
    let mut shield = Shield::default();
    running_target(&mut shield);
    // Hitting it where it is now, though the device can't have seen it
    // there yet, misses by 4 units: more than its size and the tolerance.
    let finding = shield
        .check_hit(2.0, &claim([40.0, 0.0, 0.0], 0.2))
        .expect("refused");
    assert_eq!(finding.rule.name, "net.hit.position");
    assert_eq!(finding.reason, HIT_REFUSED);
    let seen = finding.observed.unwrap();
    assert_eq!(seen.quantity, "distance from the target");
    assert!((seen.observed - 4.0).abs() < 0.01, "{seen:?}");
    assert_eq!(seen.expected, 1.5 + shield.policy().hits.tolerance);
    // The check never counts against the player by itself: the host
    // reports it.
    assert!(shield.evidence().is_empty());
}

#[test]
fn a_rewind_further_than_the_policy_allows_is_held_to_it() {
    let mut shield = Shield::default();
    running_target(&mut shield);
    // Claiming 2 seconds of lag to hit where the target was at the start.
    let finding = shield
        .check_hit(2.0, &claim([0.0, 0.0, 0.0], 2.0))
        .expect("refused");
    assert_eq!(finding.rule.name, "net.hit.position");
    let Some(EvidenceValue::Number(rewound)) = finding.context.get("rewound_seconds") else {
        panic!("{finding:?}");
    };
    assert_eq!(*rewound, shield.policy().hits.max_rewind_seconds);
}

#[test]
fn a_hit_out_of_range_is_refused() {
    let mut shield = Shield::default();
    running_target(&mut shield);
    let mut far = claim([36.0, 0.0, 0.0], 0.2);
    far.shooter = [36.0, 0.0, -150.0];
    let finding = shield.check_hit(2.0, &far).expect("refused");
    assert_eq!(finding.rule.name, "net.hit.range");
    let seen = finding.observed.unwrap();
    assert_eq!(seen.expected, 100.0);
}

#[test]
fn a_hit_on_a_target_with_no_history_is_refused() {
    let shield = Shield::default();
    let finding = shield
        .check_hit(2.0, &claim([0.0, 0.0, 0.0], 0.1))
        .expect("refused");
    assert_eq!(finding.rule.name, "net.hit.position");
}

#[test]
fn forgetting_a_target_drops_its_history() {
    let mut shield = Shield::default();
    running_target(&mut shield);
    shield.forget_target(7);
    assert_eq!(shield.position_at(7, 1.9), None);
    running_target(&mut shield);
    shield.record_position(8, 2.0, [0.0; 3]);
    shield.retain_targets(&|target| target == 8);
    assert_eq!(shield.position_at(7, 1.9), None);
    assert!(shield.position_at(8, 2.0).is_some());
}

#[test]
fn hit_settings_are_checked_and_round_trip() {
    let policy = Policy::parse(
        r#"{ "format_version": 1, "hits": { "max_rewind_seconds": 0.25, "tolerance": 3 } }"#,
    )
    .unwrap();
    assert_eq!(policy.hits.max_rewind_seconds, 0.25);
    assert_eq!(policy.hits.tolerance, 3.0);
    assert_eq!(Policy::parse(&policy.to_json()).unwrap(), policy);
    for bad in [
        r#"{ "max_rewind_seconds": 0 }"#,
        r#"{ "max_rewind_seconds": 5 }"#,
        r#"{ "tolerance": -1 }"#,
        r#"{ "tolerence": 1 }"#,
    ] {
        let text = format!(r#"{{ "format_version": 1, "hits": {bad} }}"#);
        let error = Policy::parse(&text).expect_err(&text);
        let message = error.to_string();
        assert!(
            message.contains("hits") || message.contains("tolerence"),
            "{text}: {error}"
        );
    }
}
