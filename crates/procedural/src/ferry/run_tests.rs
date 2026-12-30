//! A Ferry with a Destination sails between its two slips on its
//! timetable, its ramps coming down at each, and what's on its car deck
//! goes with it.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use super::*;
use crate::Generators;
use crate::ferry::placed;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_vector3)
        .unwrap()
}

/// Two slips 400 m apart across a sea whose surface is at Y 0, facing
/// each other (the first on a quay at +Z, its ramp out along -Z, the
/// other at -Z, its ramp out along +Z), and a ferry put near the first
/// with the other as its Destination.
fn crossing() -> (World, Assets, Generators, InstanceId, [InstanceId; 2]) {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let sea = world.create(ClassName::WaterVolume).unwrap();
    world.set_parent(sea, Some(world.workspace())).unwrap();
    set(
        &mut world,
        sea,
        "Position",
        Value::Vector3(Vector3::new(0.0, -20.0, 0.0)),
    );
    set(
        &mut world,
        sea,
        "Size",
        Value::Vector3(Vector3::new(800.0, 40.0, 2400.0)),
    );
    let mut slip = |z: f32, yaw: f32| {
        let id = world.create(ClassName::FerrySlip).unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
        set(
            &mut world,
            id,
            "Position",
            Value::Vector3(Vector3::new(0.0, 4.0, z)),
        );
        set(
            &mut world,
            id,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, yaw, 0.0)),
        );
        id
    };
    let half = m(200.0) as f32;
    let slips = [slip(half, 0.0), slip(-half, 180.0)];
    let ferry = world.create(ClassName::Ferry).unwrap();
    world.set_parent(ferry, Some(world.workspace())).unwrap();
    set(
        &mut world,
        ferry,
        "Position",
        Value::Vector3(Vector3::new(5.0, 0.0, half - 150.0)),
    );
    set(
        &mut world,
        ferry,
        "Destination",
        Value::Instance(Some(slips[1])),
    );
    set(&mut world, ferry, "StopTime", Value::Number(40.0));
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    (world, assets, generators, ferry, slips)
}

fn part(world: &World, ferry: InstanceId, name: &str) -> InstanceId {
    world.find_first_child(ferry, name).unwrap()
}

#[test]
fn a_ferry_sails_to_its_destination_and_back_its_ramps_coming_down_at_each_slip() {
    let (mut world, _assets, mut generators, ferry, _slips) = crossing();
    let hull = part(&world, ferry, "Ferry");
    let ramps = [
        part(&world, ferry, "FerryRamp1"),
        part(&world, ferry, "FerryRamp2"),
    ];
    let half = m(200.0) as f32;
    // The berths' middles: 54.6 m out from each slip's hinge.
    let out = m(22.0 + 2.2 - 0.6 + 31.0) as f32;
    let (first, other) = (half - out, -half + out);
    let start = vector(&world, hull, "Position");
    assert!((start.z - first).abs() < 3.0, "{start:?}");
    // Its -X end's ramp (the first slip's) is down, the other up: the
    // first's tip below the deck, the other's above.
    let deck = |world: &World| {
        vector(world, hull, "Position").y - vector(world, hull, "Size").y / 2.0
            + m(FERRY_DEPTH) as f32
    };
    let ramp_y = |world: &World, k: usize| vector(world, ramps[k], "Position").y;
    assert!(ramp_y(&world, 0) < ramp_y(&world, 1));

    let set_off = 10_000.0;
    let mut at = |world: &mut World, t: f64| {
        generators.run_ferries(world, set_off + t, true, true);
        vector(world, hull, "Position")
    };
    at(&mut world, 0.0);
    assert_eq!(
        world.get(ferry).unwrap().property("Departed"),
        Some(&Value::Number(set_off))
    );
    // Still there, ramp down, until its stop is done (40 s from its ramp
    // starting down, 8 s before it set off).
    assert!((at(&mut world, 20.0).z - first).abs() < 3.0);
    assert!(ramp_y(&world, 0) < deck(&world));
    // On its way, both ramps up, along the line between the slips.
    let between = at(&mut world, 70.0);
    assert!(
        between.z < first - 50.0 && between.z > other + 50.0,
        "{between:?}"
    );
    assert!(ramp_y(&world, 0) > deck(&world) && ramp_y(&world, 1) > deck(&world));
    // In at the other, its +X end first, and that ramp down.
    let mut t = 70.0;
    let arrived = loop {
        t += 1.0;
        let p = at(&mut world, t);
        if (p.z - other).abs() < 0.5 {
            break t;
        }
        assert!(t < 2000.0, "it never got there: {p:?}");
    };
    at(&mut world, arrived + 12.0);
    assert!(ramp_y(&world, 1) < deck(&world));
    assert!(ramp_y(&world, 0) > deck(&world));
    // And back, in at the first again.
    let mut back = arrived + 12.0;
    loop {
        back += 1.0;
        let p = at(&mut world, back);
        if (p.z - first).abs() < 0.5 {
            break;
        }
        assert!(back < arrived + 2000.0, "it never came back: {p:?}");
    }
    // The trip takes as long each way.
    let there = arrived - 32.0;
    let again = back - arrived - 40.0;
    assert!((there - again).abs() < 3.0, "{there} vs {again}");
}

#[test]
fn while_editing_a_ferry_with_a_destination_stands_at_its_first_slip() {
    let (mut world, _assets, mut generators, ferry, _) = crossing();
    let hull = part(&world, ferry, "Ferry");
    let before = vector(&world, hull, "Position");
    generators.run_ferries(&mut world, 10_000.0, false, false);
    generators.run_ferries(&mut world, 10_500.0, false, false);
    assert_eq!(vector(&world, hull, "Position"), before);
    assert_eq!(
        world.get(ferry).unwrap().property("Departed"),
        Some(&Value::Number(0.0))
    );
}

#[test]
fn a_loose_part_on_its_car_deck_goes_with_it() {
    let (mut world, _assets, mut generators, ferry, _) = crossing();
    let hull = part(&world, ferry, "Ferry");
    let deck = vector(&world, hull, "Position");
    let keel = deck.y - (vector(&world, hull, "Size").y / 2.0);
    let crate_ = world.create(ClassName::Part).unwrap();
    world.set_parent(crate_, Some(world.workspace())).unwrap();
    set(&mut world, crate_, "Anchored", Value::Bool(false));
    let on = Vector3::new(
        deck.x + 3.0,
        keel + m(FERRY_DEPTH) as f32 + 2.0,
        deck.z - 20.0,
    );
    set(&mut world, crate_, "Position", Value::Vector3(on));
    // And one on the quay, left alone.
    let ashore = world.create(ClassName::Part).unwrap();
    world.set_parent(ashore, Some(world.workspace())).unwrap();
    set(&mut world, ashore, "Anchored", Value::Bool(false));
    set(
        &mut world,
        ashore,
        "Position",
        Value::Vector3(Vector3::new(0.0, 6.0, 900.0)),
    );
    for t in 0..240 {
        generators.run_ferries(&mut world, 10_000.0 + f64::from(t), true, true);
    }
    let hull_now = vector(&world, hull, "Position");
    let crate_now = vector(&world, crate_, "Position");
    assert!(hull_now.z < deck.z - 50.0, "{hull_now:?}");
    let (was, is) = (
        Vector3::new(on.x - deck.x, on.y - deck.y, on.z - deck.z),
        Vector3::new(
            crate_now.x - hull_now.x,
            crate_now.y - hull_now.y,
            crate_now.z - hull_now.z,
        ),
    );
    let gap = ((was.x - is.x).powi(2) + (was.z - is.z).powi(2)).sqrt();
    // The same place on the deck (it may have turned a little with it).
    assert!(gap < 2.0, "{was:?} vs {is:?}");
    assert_eq!(
        vector(&world, ashore, "Position"),
        Vector3::new(0.0, 6.0, 900.0)
    );
}

#[test]
fn a_ferry_without_a_destination_is_one_part_and_its_details_as_before() {
    let (mut world, assets, mut generators, ferry, _) = crossing();
    set(&mut world, ferry, "Destination", Value::Instance(None));
    generators.update(&mut world, &assets);
    assert_eq!(world.get(ferry).unwrap().children().len(), 2);
    // A ferry whose Destination is the slip it lies at stays put too.
    let slips = world.all_below(world.workspace(), |c| c == ClassName::FerrySlip);
    set(
        &mut world,
        ferry,
        "Destination",
        Value::Instance(Some(slips[0])),
    );
    generators.update(&mut world, &assets);
    assert_eq!(world.get(ferry).unwrap().children().len(), 2);
}

#[test]
fn its_speed_rises_and_falls_gently_and_it_covers_the_whole_way() {
    let timing = Timing::of(60.0, 22.0, 0.0);
    let length = m(400.0);
    let total = timing.sail(length);
    assert!((timing.along(length, total) - length).abs() < 1e-6);
    assert_eq!(timing.along(length, 0.0), 0.0);
    let mut last = 0.0;
    let mut fastest: f64 = 0.0;
    for k in 1..=200 {
        let s = timing.along(length, total * f64::from(k) / 200.0);
        assert!(s >= last - 1e-9);
        fastest = fastest.max((s - last) / (total / 200.0));
        last = s;
    }
    assert!(fastest <= timing.speed * 1.01, "{fastest} {}", timing.speed);
    // A short hop never reaches its top speed, and still gets there.
    let short = m(20.0);
    assert!((timing.along(short, timing.sail(short)) - short).abs() < 1e-6);
}

/// The crossing's sea taken away and these boxes of water (middle,
/// size, units) put in its place, made again.
fn with_seas(boxes: &[(Vector3, Vector3)]) -> (World, InstanceId, InstanceId) {
    let (mut world, assets, mut generators, ferry, slips) = crossing();
    for sea in world.all_below(world.workspace(), |c| c == ClassName::WaterVolume) {
        world.destroy(sea).unwrap();
    }
    for &(at, size) in boxes {
        let sea = world.create(ClassName::WaterVolume).unwrap();
        world.set_parent(sea, Some(world.workspace())).unwrap();
        set(&mut world, sea, "Position", Value::Vector3(at));
        set(&mut world, sea, "Size", Value::Vector3(size));
    }
    generators.update(&mut world, &assets);
    (world, ferry, slips[1])
}

#[test]
fn a_route_over_open_water_deep_enough_is_clear_and_runs_slip_to_slip() {
    let (world, _assets, _generators, ferry, slips) = crossing();
    let check = placed::route_check(&world, ferry).unwrap();
    assert_eq!(check.problem, None);
    let half = m(200.0);
    let out = m(22.0 + 2.2 - 0.6 + 31.0);
    let (first, last) = (check.line[0], *check.line.last().unwrap());
    assert!((first.z - (half - out)).abs() < 1.0 && (last.z + half - out).abs() < 1.0);
    // On the water all the way.
    assert!(
        check.line.iter().all(|p| p.y.abs() < 0.01),
        "{:?}",
        check.line
    );
    // To the slip it lies at, it can't.
    let back = placed::route_to(&world, ferry, slips[0]).unwrap();
    assert_eq!(back.problem, Some(placed::RouteProblem::SameSlip));
}

#[test]
fn land_between_the_slips_or_shallow_water_keeps_a_ferry_in_its_slip_and_says_why() {
    // Water only near each slip (out to 250 units from each), dry land
    // between.
    let near = |z: f32| {
        (
            Vector3::new(0.0, -20.0, z),
            Vector3::new(800.0, 40.0, 500.0),
        )
    };
    let (world, ferry, _) = with_seas(&[near(m(200.0) as f32), near(-m(200.0) as f32)]);
    let check = placed::route_check(&world, ferry).unwrap();
    assert!(
        matches!(check.problem, Some(placed::RouteProblem::Land { at }) if at.z.abs() < m(200.0) - 245.0),
        "{:?}",
        check.problem
    );
    // It stands in its slip as one part and its details, and says so.
    assert_eq!(world.get(ferry).unwrap().children().len(), 2);

    // Water everywhere, but only 2 m deep.
    let (world, ferry, _) = with_seas(&[(
        Vector3::new(0.0, -m(1.0) as f32, 0.0),
        Vector3::new(800.0, m(2.0) as f32, 2400.0),
    )]);
    let check = placed::route_check(&world, ferry).unwrap();
    match check.problem {
        Some(placed::RouteProblem::Shallow { metres, .. }) => {
            assert!((metres - 2.0).abs() < 0.11, "{metres}")
        }
        other => panic!("{other:?}"),
    }
    assert!(check.problem.unwrap().words().contains("Too shallow"));
}

#[test]
fn a_far_slip_whose_ramp_faces_land_says_to_turn_it() {
    // The sea stops short of where a ferry would lie at the far slip.
    let (world, ferry, far) = with_seas(&[(
        Vector3::new(0.0, -20.0, m(100.0) as f32),
        Vector3::new(800.0, 40.0, m(400.0) as f32),
    )]);
    let check = placed::route_to(&world, ferry, far).unwrap();
    assert_eq!(check.problem, Some(placed::RouteProblem::BerthDry));
}

#[test]
fn it_rises_rolls_and_pitches_slightly_at_sea_and_less_at_a_slip() {
    let route = Route::new(
        glam::DVec3::ZERO,
        glam::DVec3::Z,
        glam::DVec3::Z * m(300.0),
        glam::DVec3::Z,
        [0.0, 0.0],
    );
    let timing = Timing::of(40.0, 22.0, 0.0);
    let mut most = [[0.0f64; 3]; 2];
    let sail = timing.sail(route.length());
    for k in 0..4000 {
        let t = f64::from(k) * 0.05;
        let place = place(&route, &timing, [true, true], t);
        let at_slip = place.along <= 0.0 || place.along >= route.length();
        let into = (t + SWING).rem_euclid(2.0 * (40.0 + sail));
        let at_sea = into > 40.0 + 1.0 && into < 40.0 + sail - 1.0;
        for (i, v) in place.ride.iter().enumerate() {
            if at_slip {
                most[0][i] = most[0][i].max(v.abs());
            } else if at_sea {
                most[1][i] = most[1][i].max(v.abs());
            }
        }
        // The keel stays under the water at its draught, give or take the
        // rise.
        let (keel, _) = frame(&route, &place);
        assert!((keel.y + m(FERRY_DRAUGHT)).abs() < m(0.1), "{keel}");
    }
    let [slip, sea] = most;
    assert!(sea[0] > 0.03 && sea[0] <= 0.06, "rise {sea:?}");
    assert!(sea[1] > 0.4 && sea[1] <= 0.7, "roll {sea:?}");
    assert!(sea[2] > 0.1 && sea[2] <= 0.2, "pitch {sea:?}");
    for i in 0..3 {
        assert!(
            slip[i] <= sea[i] * 0.31 && slip[i] > 0.0,
            "{slip:?} {sea:?}"
        );
    }
}

#[test]
fn its_engines_hum_louder_at_sea_its_horn_blows_as_it_leaves_and_each_ramp_sounds_as_it_swings() {
    let (mut world, assets, mut generators, ferry, _slips) = crossing();
    let hull = part(&world, ferry, "Ferry");
    let ramps = [
        part(&world, ferry, "FerryRamp1"),
        part(&world, ferry, "FerryRamp2"),
    ];
    let engine = world.find_first_child(hull, "FerryEngine").unwrap();
    let horn = world.find_first_child(hull, "FerryHorn").unwrap();
    let ramp_sounds = ramps.map(|r| world.find_first_child(r, "FerryRampSound").unwrap());
    for file in [
        super::super::sounds::ENGINE,
        super::super::sounds::HORN,
        super::super::sounds::RAMP,
    ] {
        assert!(assets.read_file(file).is_ok(), "{file}");
    }
    let number = |world: &World, id: InstanceId, name: &str| {
        world
            .get(id)
            .unwrap()
            .property(name)
            .and_then(Value::as_number)
            .unwrap()
    };
    let playing = |world: &World, id: InstanceId| {
        world
            .get(id)
            .unwrap()
            .property("Playing")
            .and_then(Value::as_bool)
            .unwrap()
    };
    let started = |world: &mut World, id: InstanceId| {
        let was = playing(world, id);
        let _ = world.set_property(id, "Playing", Value::Bool(false));
        was
    };
    // Nothing plays while editing.
    assert!(!playing(&world, engine) && !playing(&world, horn));

    let set_off = 10_000.0;
    let mut horns = Vec::new();
    let mut swings = [Vec::new(), Vec::new()];
    let (mut at_slip, mut at_sea) = (f64::MAX, 0.0f64);
    let mut t = 0.0;
    while t < 400.0 {
        generators.run_ferries(&mut world, set_off + t, true, true);
        if started(&mut world, horn) {
            horns.push(t);
        }
        for k in 0..2 {
            if started(&mut world, ramp_sounds[k]) {
                swings[k].push(t);
            }
        }
        if t > 1.0 {
            assert!(playing(&world, engine), "the engines run all the while");
            let volume = number(&world, engine, "Volume");
            if t < 20.0 {
                at_slip = at_slip.min(volume);
            }
            at_sea = at_sea.max(volume);
        }
        t += 0.5;
    }
    assert!(
        at_sea > at_slip + 0.3,
        "{at_slip} at the slip, {at_sea} at sea"
    );
    // The horn as it leaves each slip: a few times, never twice together.
    assert!(horns.len() >= 2, "{horns:?}");
    assert!(horns.windows(2).all(|w| w[1] - w[0] > 60.0), "{horns:?}");
    // Each ramp sounds as it starts down and as it starts up.
    for (k, swung) in swings.iter().enumerate() {
        assert!(swung.len() >= 2, "ramp {k}: {swung:?}");
        assert!(
            swung.windows(2).all(|w| w[1] - w[0] >= super::SWING - 0.5),
            "ramp {k}: {swung:?}"
        );
    }
}
