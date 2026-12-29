//! Hand combat's rules: an attack's phases, buffered presses into combos,
//! cancels only after the blow, hit stop, stuns, blocks, parries, which
//! way a blow comes from, and picking a target.

use glam::Vec3;

use crate::combat::{
    Attack, BUFFER_SECONDS, Defender, Fighter, FighterEvent, HitFrom, Moveset, Outcome,
    PARRY_SECONDS, Phase, Press, Striker, Timing, Weight, coming_from, lunge_to, pick_target,
    resolve,
};

const FRAME: f32 = 1.0 / 60.0;

/// Every attack 0.6 s long, hitting from 0.15 to 0.25 s.
fn timing(_: &Attack) -> Option<Timing> {
    Some(Timing {
        duration: 0.6,
        window_start: 0.15,
        window_end: 0.25,
    })
}

/// Steps `fighter` for `seconds` a frame at a time and returns what it did.
fn run(fighter: &mut Fighter, seconds: f32) -> Vec<FighterEvent> {
    let mut events = Vec::new();
    let frames = (seconds / FRAME).round() as usize;
    for _ in 0..frames {
        events.extend(fighter.step(FRAME, &timing));
    }
    events
}

fn started(events: &[FighterEvent]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|event| match event {
            FighterEvent::Started { attack } => Some(attack.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn an_attack_winds_up_hits_in_its_window_and_recovers() {
    let mut fighter = Fighter::new(Moveset::unarmed());
    fighter.press(Press::Attack);
    let mut events = fighter.step(FRAME, &timing);
    assert_eq!(started(&events), ["Jab"]);
    assert!(!fighter.can_hit(), "winding up");
    events.extend(run(&mut fighter, 0.15));
    assert!(
        fighter.can_hit(),
        "in the window at {:?}",
        fighter.clip_time()
    );
    events.extend(run(&mut fighter, 0.15));
    assert!(!fighter.can_hit(), "recovering");
    events.extend(run(&mut fighter, 0.4));
    assert_eq!(fighter.phase, Phase::Ready);
    let kinds: Vec<_> = events
        .iter()
        .map(|e| match e {
            FighterEvent::Started { .. } => "start",
            FighterEvent::WindowOpened { .. } => "open",
            FighterEvent::WindowClosed { .. } => "close",
            FighterEvent::Ended { .. } => "end",
            FighterEvent::Recovered => "recovered",
        })
        .collect();
    assert_eq!(kinds, ["start", "open", "close", "end"]);
}

#[test]
fn an_early_press_is_kept_and_chains_once_the_blow_has_landed() {
    let mut fighter = Fighter::new(Moveset::unarmed());
    fighter.press(Press::Attack);
    run(&mut fighter, 0.05);
    // Pressed again during the wind-up: it waits for the window's end.
    fighter.press(Press::Attack);
    let events = run(&mut fighter, 0.17);
    assert!(
        started(&events).is_empty(),
        "not before the Jab's blow: {events:?}"
    );
    let events = run(&mut fighter, 0.05);
    assert_eq!(started(&events), ["Cross"], "{events:?}");
    let Phase::Attacking { attack, time, .. } = &fighter.phase else {
        panic!("{:?}", fighter.phase);
    };
    assert_eq!(attack, "Cross");
    // It started at the Jab's window end (0.25 s), not before.
    assert!(*time < 0.03, "{time}");
}

#[test]
fn a_press_too_early_is_forgotten() {
    // A press during the wind-up of an attack whose window ends later than
    // the buffer keeps a press.
    const { assert!(BUFFER_SECONDS < 0.6) };
    let slow = |_: &Attack| {
        Some(Timing {
            duration: 1.5,
            window_start: 0.6,
            window_end: 0.8,
        })
    };
    let mut fighter = Fighter::new(Moveset::unarmed());
    fighter.press(Press::Attack);
    fighter.step(FRAME, &slow);
    fighter.press(Press::Attack);
    let mut chained = Vec::new();
    for _ in 0..90 {
        chained.extend(fighter.step(FRAME, &slow));
    }
    assert!(started(&chained).is_empty(), "{chained:?}");
}

#[test]
fn a_combo_goes_jab_cross_hook_and_a_heavy_press_branches() {
    let mut fighter = Fighter::new(Moveset::unarmed());
    let mut all = Vec::new();
    for _ in 0..3 {
        fighter.press(Press::Attack);
        all.extend(run(&mut fighter, 0.3));
    }
    assert_eq!(started(&all), ["Jab", "Cross", "Hook"]);
    // The hook chains into nothing: a further press waits for Ready and
    // starts a new Jab only if it's still fresh.
    run(&mut fighter, 1.0);
    let mut fighter = Fighter::new(Moveset::unarmed());
    fighter.press(Press::Attack);
    run(&mut fighter, 0.1);
    fighter.press(Press::Heavy);
    let events = run(&mut fighter, 0.3);
    assert_eq!(started(&events), ["Hook"], "the Jab's heavy follow-up");
}

#[test]
fn hit_stop_holds_the_attack_still() {
    let mut fighter = Fighter::new(Moveset::unarmed());
    fighter.press(Press::Attack);
    run(&mut fighter, 0.18);
    let before = fighter.clip_time().unwrap();
    fighter.freeze(Weight::Medium.hit_stop());
    assert!(!fighter.can_hit(), "no hits during hit stop");
    run(&mut fighter, Weight::Medium.hit_stop() - FRAME / 2.0);
    assert!((fighter.clip_time().unwrap() - before).abs() < 1e-4);
    run(&mut fighter, 0.05);
    assert!(fighter.clip_time().unwrap() > before);
}

#[test]
fn a_stun_cuts_an_attack_and_wears_off() {
    let mut fighter = Fighter::new(Moveset::unarmed());
    fighter.press(Press::Attack);
    run(&mut fighter, 0.1);
    fighter.stun(Weight::Medium.stun(), Weight::Medium);
    assert!(fighter.attack().is_none());
    fighter.press(Press::Attack);
    let events = run(&mut fighter, Weight::Medium.stun() - 0.05);
    assert!(started(&events).is_empty(), "no attacks while stunned");
    let events = run(&mut fighter, 0.1);
    assert!(events.contains(&FighterEvent::Recovered));
    // A shorter stun doesn't cut a longer one short.
    fighter.stun(1.0, Weight::Heavy);
    fighter.stun(0.2, Weight::Light);
    assert!(matches!(fighter.phase, Phase::Stunned { left, .. } if left == 1.0));
}

#[test]
fn a_block_cuts_recovery_short_but_not_the_wind_up() {
    let mut fighter = Fighter::new(Moveset::unarmed());
    fighter.press(Press::Attack);
    run(&mut fighter, 0.05);
    fighter.set_block(true);
    run(&mut fighter, 0.05);
    assert!(fighter.attack().is_some(), "still winding up");
    run(&mut fighter, 0.2);
    assert!(fighter.is_blocking(), "{:?}", fighter.phase);
    fighter.set_block(false);
    run(&mut fighter, FRAME);
    assert_eq!(fighter.phase, Phase::Ready);
    // The heavy charge doesn't let a block cut it.
    let mut fighter = Fighter::new(Moveset::unarmed());
    fighter.press(Press::Heavy);
    run(&mut fighter, 0.3);
    fighter.set_block(true);
    run(&mut fighter, 0.1);
    assert_eq!(fighter.attack().map(|a| a.name.as_str()), Some("Charge"));
}

#[test]
fn a_blow_comes_from_the_side_it_travels_from() {
    let facing = Vec3::NEG_Z;
    // Travelling +Z hits the face: from the front.
    assert_eq!(coming_from(facing, Vec3::Z), HitFrom::Front);
    assert_eq!(coming_from(facing, Vec3::NEG_Z), HitFrom::Back);
    // Travelling -X comes from +X: the right of someone facing -Z.
    assert_eq!(coming_from(facing, Vec3::NEG_X), HitFrom::Right);
    assert_eq!(coming_from(facing, Vec3::X), HitFrom::Left);
}

fn jab() -> Attack {
    Moveset::unarmed().attack("Jab").unwrap().clone()
}

#[test]
fn a_block_from_the_front_stops_a_blow_and_a_timely_one_parries() {
    let facing = Vec3::NEG_Z;
    let toward_face = Vec3::Z;
    let open = Defender {
        facing,
        block_age: None,
        invulnerable: false,
    };
    assert!(matches!(
        resolve(&jab(), toward_face, &open),
        Outcome::Hit {
            weight: Weight::Light,
            from: HitFrom::Front,
            ..
        }
    ));
    let blocking = Defender {
        block_age: Some(1.0),
        ..open
    };
    assert!(matches!(
        resolve(&jab(), toward_face, &blocking),
        Outcome::Blocked { broke: false, .. }
    ));
    // A block doesn't cover the back.
    assert!(matches!(
        resolve(&jab(), Vec3::NEG_Z, &blocking),
        Outcome::Hit {
            from: HitFrom::Back,
            ..
        }
    ));
    let just_raised = Defender {
        block_age: Some(PARRY_SECONDS * 0.5),
        ..open
    };
    assert!(matches!(
        resolve(&jab(), toward_face, &just_raised),
        Outcome::Parried { .. }
    ));
    // A heavy blow breaks the guard; an unblockable one ignores it.
    let mut hook = jab();
    hook.weight = Weight::Heavy;
    match resolve(&hook, toward_face, &blocking) {
        Outcome::Blocked { damage, broke, .. } => {
            assert!(broke && damage > 0.0 && damage < hook.damage);
        }
        other => panic!("{other:?}"),
    }
    let mut grab = jab();
    grab.unblockable = true;
    assert!(matches!(
        resolve(&grab, toward_face, &blocking),
        Outcome::Hit { .. }
    ));
    let dodging = Defender {
        invulnerable: true,
        ..open
    };
    assert_eq!(resolve(&jab(), toward_face, &dodging), Outcome::Missed);
}

#[test]
fn the_target_picked_is_near_and_ahead() {
    let me = Vec3::ZERO;
    let facing = Vec3::NEG_Z;
    let candidates = [
        ("behind", Vec3::new(0.0, 0.0, 1.0)),
        ("far ahead", Vec3::new(0.0, 0.0, -6.0)),
        ("ahead", Vec3::new(0.3, 0.0, -1.5)),
        ("aside", Vec3::new(1.5, 0.0, -0.2)),
    ];
    assert_eq!(
        pick_target(me, facing, &candidates, 4.0, 60.0),
        Some("ahead")
    );
    assert_eq!(pick_target(me, facing, &candidates[..2], 4.0, 60.0), None);
}

#[test]
fn a_lunge_closes_to_reach_but_no_further_than_it_may() {
    let target = Vec3::new(0.0, 0.0, -3.0);
    let to = lunge_to(Vec3::ZERO, target, 0.8, 1.0).unwrap();
    assert!(to.distance(Vec3::new(0.0, 0.0, -1.0)) < 1e-5, "{to}");
    let to = lunge_to(Vec3::ZERO, target, 0.8, 5.0).unwrap();
    assert!(to.distance(Vec3::new(0.0, 0.0, -2.2)) < 1e-5, "{to}");
    assert_eq!(
        lunge_to(Vec3::ZERO, Vec3::new(0.0, 0.0, -0.7), 0.8, 2.0),
        None
    );
}

#[test]
fn every_built_in_moveset_chains_to_attacks_it_has() {
    for moveset in [Moveset::unarmed(), Moveset::sword()] {
        for name in moveset.first.iter().chain(&moveset.heavy) {
            assert!(moveset.attack(name).is_some(), "{name}");
        }
        for attack in &moveset.attacks {
            for next in attack.next.iter().chain(&attack.heavy_next) {
                assert!(moveset.attack(next).is_some(), "{} -> {next}", attack.name);
            }
            assert!(attack.damage > 0.0 && attack.speed > 0.0);
        }
    }
    assert_eq!(
        Striker::from_name("RightWeapon"),
        Some(Striker::RightWeapon)
    );
    assert_eq!(Weight::from_name("Heavy"), Some(Weight::Heavy));
}
