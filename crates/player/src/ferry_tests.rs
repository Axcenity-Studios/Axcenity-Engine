//! Walking aboard a docked ferry (transit stage F2): from the quay down
//! a FerrySlip's ramp and over its apron onto the Ferry's car deck, up
//! its stair to the passenger deck, and in through the lounge's doorway,
//! each step on something solid at the height it should be.

use axcenity_core::{InstanceId, Value, Vector3};
use axcenity_procedural::Generators;

use super::*;

const FRAME: f32 = 1.0 / 60.0;
/// The quay's top, and the water 2 m under it, so the ramp slopes down
/// 0.6 m to a ferry's car deck 1.4 m over the water.
const QUAY: f32 = 10.0;
const WATER: f32 = QUAY - 2.0 / 0.35;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn position(world: &World, id: InstanceId) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .unwrap()
}

/// A quay along +Z of the origin and the sea along -Z, a slip on the
/// quay's edge reaching out along -Z, and a ferry put roughly in its
/// berth; and what made them, which keeps their models.
fn harbour() -> (World, Assets, Generators) {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let quay = world.create(ClassName::Part).unwrap();
    world.set_parent(quay, Some(world.workspace())).unwrap();
    set(&mut world, quay, "Anchored", Value::Bool(true));
    set(
        &mut world,
        quay,
        "Size",
        Value::Vector3(Vector3::new(200.0, 1.0, 150.0)),
    );
    set(
        &mut world,
        quay,
        "Position",
        Value::Vector3(Vector3::new(0.0, QUAY - 0.5, 75.0)),
    );
    let sea = world.create(ClassName::WaterVolume).unwrap();
    world.set_parent(sea, Some(world.workspace())).unwrap();
    set(
        &mut world,
        sea,
        "Size",
        Value::Vector3(Vector3::new(600.0, 40.0, 600.0)),
    );
    set(
        &mut world,
        sea,
        "Position",
        Value::Vector3(Vector3::new(0.0, WATER - 20.0, -300.0)),
    );
    let slip = world.create(ClassName::FerrySlip).unwrap();
    world.set_parent(slip, Some(world.workspace())).unwrap();
    set(
        &mut world,
        slip,
        "Position",
        Value::Vector3(Vector3::new(0.0, QUAY, 0.0)),
    );
    let ferry = world.create(ClassName::Ferry).unwrap();
    world.set_parent(ferry, Some(world.workspace())).unwrap();
    // A few metres off its berth, and turned a little: it lies in it.
    set(
        &mut world,
        ferry,
        "Position",
        Value::Vector3(Vector3::new(8.0, QUAY, -140.0)),
    );
    set(
        &mut world,
        ferry,
        "Orientation",
        Value::Vector3(Vector3::new(0.0, 12.0, 0.0)),
    );
    // Kept: its models go with it.
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    (world, assets, generators)
}

/// A person (1.75 m tall, about a shoulder's width across) standing on
/// the quay `z` units back from the slip's hinge.
fn person(world: &mut World, z: f32) -> InstanceId {
    let model = world.create(ClassName::Model).unwrap();
    world.set_name(model, "Character").unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    let body = world.create(ClassName::Part).unwrap();
    world.set_name(body, "Body").unwrap();
    world.set_parent(body, Some(model)).unwrap();
    set(
        world,
        body,
        "Size",
        Value::Vector3(Vector3::new(1.6, 5.0, 1.6)),
    );
    set(
        world,
        body,
        "Position",
        Value::Vector3(Vector3::new(0.0, QUAY + 2.6, z)),
    );
    let controller = world.create(ClassName::ThirdPersonController).unwrap();
    world.set_parent(controller, Some(model)).unwrap();
    body
}

const fn m(metres: f32) -> f32 {
    metres / 0.35
}

/// Where the docked ferry's middle lies along -Z from the slip's hinge:
/// past the ramp and its apron (less what of it lies on the car deck),
/// half the ferry on.
const MIDDLE: f32 = -m(22.0 + 2.2 - 0.6 + 31.0);
/// The car deck, 1.4 m over the water, and the passenger deck 5.6 m over
/// it.
const DECK: f32 = WATER + m(1.4);
const FLOOR: f32 = DECK + m(5.6);

/// A person walking about: `body`, stepped by the player's controllers.
struct Walker {
    world: World,
    assets: Assets,
    characters: Controllers,
    body: InstanceId,
}

impl Walker {
    fn at(&self) -> Vector3 {
        position(&self.world, self.body)
    }

    fn feet(&self) -> f32 {
        self.at().y - 2.5
    }

    fn step(&mut self, stick: [f32; 2]) {
        let input = MoveInput {
            stick,
            ..MoveInput::default()
        };
        self.characters
            .step(&mut self.world, &self.assets, input, FRAME);
    }

    /// Walks toward (`x`, `z`) on the stick (forward is -Z, right +X),
    /// slowing as it nears, for up to 30 s; stands a moment, and says
    /// where it ended up.
    fn walk_to(&mut self, x: f32, z: f32) -> Vector3 {
        for _ in 0..(30.0 / FRAME) as usize {
            let at = self.at();
            let (dx, dz) = (x - at.x, z - at.z);
            let away = (dx * dx + dz * dz).sqrt();
            if away < 0.1 {
                break;
            }
            let push = (away / 3.0).clamp(0.15, 1.0) / away;
            self.step([dx * push, -dz * push]);
        }
        for _ in 0..30 {
            self.step([0.0, 0.0]);
        }
        self.at()
    }
}

#[test]
fn a_person_walks_from_the_quay_onto_a_docked_ferry_up_its_stair_and_into_the_lounge() {
    let (mut world, assets, _generators) = harbour();
    let body = person(&mut world, 20.0);
    let mut walker = Walker {
        world,
        assets,
        characters: Controllers::default(),
        body,
    };
    let near = |at: Vector3, x: f32, z: f32| (at.x - x).abs() < 0.4 && (at.z - z).abs() < 0.4;

    // Down the slip's ramp, over its apron, and onto the car deck.
    let at = walker.walk_to(0.0, MIDDLE + m(18.0));
    assert!(near(at, 0.0, MIDDLE + m(18.0)), "didn't get aboard: {at:?}");
    assert!(
        (walker.feet() - DECK).abs() < 0.3,
        "on the car deck: {} vs {DECK}",
        walker.feet()
    );

    // Across to the foot of the stair by the casing (4.35 m across, world
    // -X here; its foot 15.7 m before the middle), and up it.
    let stair = -m(4.35);
    let at = walker.walk_to(stair, MIDDLE + m(17.0));
    assert!(
        near(at, stair, MIDDLE + m(17.0)),
        "at the stair's foot: {at:?}"
    );
    let at = walker.walk_to(stair, MIDDLE + m(8.3));
    assert!(
        near(at, stair, MIDDLE + m(8.3)),
        "didn't get up the stair: {at:?}"
    );
    assert!(
        (walker.feet() - FLOOR).abs() < 0.3,
        "on the passenger deck: {} vs {FLOOR}",
        walker.feet()
    );

    // Across the open deck to the lounge's doorway (6.5 m before the
    // middle), and in.
    let at = walker.walk_to(0.0, MIDDLE + m(7.8));
    assert!(near(at, 0.0, MIDDLE + m(7.8)), "at the doorway: {at:?}");
    let at = walker.walk_to(0.0, MIDDLE + m(4.0));
    assert!(
        near(at, 0.0, MIDDLE + m(4.0)),
        "didn't get into the lounge: {at:?}"
    );
    assert!(
        (walker.feet() - FLOOR).abs() < 0.3,
        "on the lounge floor: {} vs {FLOOR}",
        walker.feet()
    );
}

#[test]
fn the_lounges_walls_keep_a_person_in() {
    let (mut world, assets, _generators) = harbour();
    let body = person(&mut world, 0.0);
    set(
        &mut world,
        body,
        "Position",
        Value::Vector3(Vector3::new(0.0, FLOOR + 2.6, MIDDLE)),
    );
    let mut walker = Walker {
        world,
        assets,
        characters: Controllers::default(),
        body,
    };
    // In the lounge, by its middle, walking for its side (world +X is the
    // ferry's +Z side here, its wall's inside 6.5 m across): stopped there.
    let at = walker.walk_to(m(10.0), MIDDLE);
    assert!(at.x < m(6.5), "through the lounge's side: {at:?}");
    assert!(at.x > m(5.5), "short of the lounge's side: {at:?}");
    assert!(
        (walker.feet() - FLOOR).abs() < 0.3,
        "still on its floor: {at:?}"
    );
}

#[test]
fn a_car_driven_off_the_slip_rests_on_the_car_deck() {
    let (mut world, assets, _generators) = harbour();
    // A car-sized body (4.5 by 1.8 m, 1.4 m high, 1.3 t) let go just over
    // the car deck, between the casings, and one over the ramp.
    let car = |world: &mut World, z: f32, y: f32| {
        let id = world.create(ClassName::Part).unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
        set(
            world,
            id,
            "Size",
            Value::Vector3(Vector3::new(m(1.8), m(1.4), m(4.5))),
        );
        set(
            world,
            id,
            "Position",
            Value::Vector3(Vector3::new(0.0, y + m(0.7) + 1.0, z)),
        );
        id
    };
    let on_deck = car(&mut world, MIDDLE + m(12.0), DECK);
    let on_ramp = car(&mut world, -m(11.0), QUAY - m(0.3));
    let mut physics = Physics::with_assets(assets);
    for _ in 0..(3.0 / FRAME) as usize {
        physics.step(&mut world, f64::from(FRAME));
    }
    let bottom = |id| position(&world, id).y - m(0.7);
    assert!(
        (bottom(on_deck) - DECK).abs() < 0.2,
        "{} vs {DECK}",
        bottom(on_deck)
    );
    assert!(
        bottom(on_ramp) > QUAY - m(0.6) && bottom(on_ramp) < QUAY,
        "{}",
        bottom(on_ramp)
    );
}

/// Two slips 400 m apart across the sea, facing each other, and a ferry
/// docked at the first with the other as its Destination; and what made
/// them.
fn crossing() -> (World, Assets, Generators, InstanceId) {
    crossing_to(0.0)
}

/// [`crossing`] with the far slip `far_x` units across (so the way over
/// bends when it isn't 0).
fn crossing_to(far_x: f32) -> (World, Assets, Generators, InstanceId) {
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
    let half = m(200.0);
    let mut slip = |x: f32, z: f32, yaw: f32| {
        let id = world.create(ClassName::FerrySlip).unwrap();
        world.set_parent(id, Some(world.workspace())).unwrap();
        set(
            &mut world,
            id,
            "Position",
            Value::Vector3(Vector3::new(x, 4.0, z)),
        );
        set(
            &mut world,
            id,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, yaw, 0.0)),
        );
        id
    };
    let (_, other) = (slip(0.0, half, 0.0), slip(far_x, -half, 180.0));
    let ferry = world.create(ClassName::Ferry).unwrap();
    world.set_parent(ferry, Some(world.workspace())).unwrap();
    set(
        &mut world,
        ferry,
        "Position",
        Value::Vector3(Vector3::new(0.0, 0.0, half - 150.0)),
    );
    set(
        &mut world,
        ferry,
        "Destination",
        Value::Instance(Some(other)),
    );
    set(&mut world, ferry, "StopTime", Value::Number(120.0));
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    (world, assets, generators, ferry)
}

#[test]
fn a_person_and_a_parked_car_ride_across_on_the_car_deck_and_the_person_walks_off_at_the_other_slip()
 {
    let (mut world, assets, mut generators, ferry) = crossing();
    let hull = world.find_first_child(ferry, "Ferry").unwrap();
    let at = position(&world, hull);
    let size = world
        .get(hull)
        .unwrap()
        .property("Size")
        .and_then(Value::as_vector3)
        .unwrap();
    let deck = at.y - size.y / 2.0 + m(4.0);
    // A person standing on the car deck, and a car (4.5 by 1.8 m, 1.4 m
    // high) parked further along it.
    let body = person(&mut world, at.z + m(8.0));
    set(
        &mut world,
        body,
        "Position",
        Value::Vector3(Vector3::new(at.x - m(1.5), deck + 2.6, at.z + m(8.0))),
    );
    let car = world.create(ClassName::Part).unwrap();
    world.set_parent(car, Some(world.workspace())).unwrap();
    set(
        &mut world,
        car,
        "Size",
        Value::Vector3(Vector3::new(m(1.8), m(1.4), m(4.5))),
    );
    set(
        &mut world,
        car,
        "Position",
        Value::Vector3(Vector3::new(
            at.x + m(1.9),
            deck + m(0.7) + 0.5,
            at.z - m(10.0),
        )),
    );
    let mut characters = Controllers::default();
    let mut physics = Physics::with_assets(assets.clone());
    let start = 10_000.0;
    let mut t = 0.0f64;
    // In the player's frame order: characters, scripts (the ferries), the
    // kinematic hold, physics.
    let mut frame = |world: &mut World, t: &mut f64, stick: [f32; 2]| {
        let input = MoveInput {
            stick,
            ..MoveInput::default()
        };
        characters.step(world, &assets, input, FRAME);
        generators.run_ferries(world, start + *t, true, true);
        characters.keep_kinematic(world);
        physics.add_riders(characters.riders(world));
        physics.step(world, f64::from(FRAME));
        *t += f64::from(FRAME);
    };
    // Settled while it stands at the slip.
    while t < 4.0 {
        frame(&mut world, &mut t, [0.0, 0.0]);
    }
    let relative = |world: &World, id: InstanceId| {
        let (p, h) = (position(world, id), position(world, hull));
        Vector3::new(p.x - h.x, p.y - h.y, p.z - h.z)
    };
    let (person_was, car_was) = (relative(&world, body), relative(&world, car));
    assert!(
        (position(&world, body).y - 2.5 - deck).abs() < 0.3,
        "the person stands on the deck: {:?}",
        position(&world, body)
    );
    // Out across the water: it sets off 112 s in (its 120 s stop, the
    // first 8 of them gone as it set off) and is well on its way a minute
    // later.
    while t < 172.0 {
        frame(&mut world, &mut t, [0.0, 0.0]);
    }
    assert!(
        position(&world, hull).z < at.z - m(100.0),
        "{:?}",
        position(&world, hull)
    );
    let near = |a: Vector3, b: Vector3, by: f32| {
        (a.x - b.x).abs() < by && (a.y - b.y).abs() < by && (a.z - b.z).abs() < by
    };
    let (person_is, car_is) = (relative(&world, body), relative(&world, car));
    assert!(
        near(person_is, person_was, 0.5),
        "{person_was:?} -> {person_is:?}"
    );
    assert!(near(car_is, car_was, 0.5), "{car_was:?} -> {car_is:?}");

    // In at the other slip, and its ramp there down: off the ferry, up
    // the slip's ramp and onto the quay behind it.
    let berth = -m(200.0) + m(22.0 + 2.2 - 0.6 + 31.0);
    while (position(&world, hull).z - berth).abs() > 0.3 {
        frame(&mut world, &mut t, [0.0, 0.0]);
        assert!(t < 400.0, "it never got in: {:?}", position(&world, hull));
    }
    let arrived = t;
    while t < arrived + 10.0 {
        frame(&mut world, &mut t, [0.0, 0.0]);
    }
    let quay = -m(200.0) - m(10.0);
    let x = position(&world, body).x;
    for _ in 0..(60.0 / FRAME) as usize {
        let p = position(&world, body);
        let (dx, dz) = (x - p.x, quay - p.z);
        let away = (dx * dx + dz * dz).sqrt();
        if away < 0.2 {
            break;
        }
        let push = (away / 3.0).clamp(0.15, 1.0) / away;
        frame(&mut world, &mut t, [dx * push, -dz * push]);
    }
    let off = position(&world, body);
    assert!((off.z - quay).abs() < 0.5, "didn't get ashore: {off:?}");
    assert!(
        (off.y - 2.5 - 4.0).abs() < 0.3,
        "on the slip's approach: {off:?}"
    );
}

/// The ferry sails by the clock, so a slow frame (2.5 s here, every 5 s)
/// moves its hull further in one step than a part that was put somewhere.
/// A person standing on its car deck still goes with it all the way
/// across (the rider walk, 2026-12-30: at 7 frames a second the player
/// was left in the sea as it sailed).
#[test]
fn a_person_on_the_car_deck_stays_aboard_through_late_frames_as_it_sails() {
    stays_aboard_through_late_frames(0.0);
}

/// The same with the far slip well across, so it turns one way and back
/// on its way over, and on until it has docked and stood there.
#[test]
fn a_person_on_the_car_deck_stays_aboard_through_late_frames_round_a_bend_to_the_far_slip() {
    stays_aboard_through_late_frames(m(80.0));
}

fn stays_aboard_through_late_frames(far_x: f32) {
    let (mut world, assets, mut generators, ferry) = crossing_to(far_x);
    let hull = world.find_first_child(ferry, "Ferry").unwrap();
    let at = position(&world, hull);
    let size = world
        .get(hull)
        .unwrap()
        .property("Size")
        .and_then(Value::as_vector3)
        .unwrap();
    let deck = at.y - size.y / 2.0 + m(4.0);
    let body = person(&mut world, at.z + m(8.0));
    set(
        &mut world,
        body,
        "Position",
        Value::Vector3(Vector3::new(at.x - m(1.5), deck + 2.6, at.z + m(8.0))),
    );
    let mut characters = Controllers::default();
    let mut physics = Physics::with_assets(assets.clone());
    let start = 10_000.0;
    let mut t = 0.0f64;
    let mut frame = |world: &mut World, t: &mut f64, late: f64| {
        characters.step(world, &assets, MoveInput::default(), FRAME);
        *t += f64::from(FRAME) + late;
        generators.run_ferries(world, start + *t, true, true);
        characters.keep_kinematic(world);
        physics.add_riders(characters.riders(world));
        physics.step(world, f64::from(FRAME));
    };
    while t < 4.0 {
        frame(&mut world, &mut t, 0.0);
    }
    let relative = |world: &World| {
        let (p, h) = (position(world, body), position(world, hull));
        Vector3::new(p.x - h.x, p.y - h.y, p.z - h.z)
    };
    let was = relative(&world);
    let yaw = |world: &World| {
        world
            .get(hull)
            .unwrap()
            .property("Orientation")
            .and_then(Value::as_vector3)
            .unwrap()
            .y
    };
    let first_yaw = yaw(&world);
    let (mut turned, mut stood, mut last): (f32, f64, Vector3) = (0.0, 0.0, at);
    let mut late_at = 5.0;
    // Across to the other slip: it sets off 112 s in.
    let until = if far_x == 0.0 { 260.0 } else { 420.0 };
    while t < until {
        let late = if t >= late_at {
            late_at = t + 5.0;
            2.5
        } else {
            0.0
        };
        frame(&mut world, &mut t, late);
        if late > 0.0 {
            // It goes with the hull at the start of the next step.
            continue;
        }
        // Where it is in the hull's own frame (it turns as it bends).
        let now = relative(&world);
        let turn = (yaw(&world) - first_yaw).to_radians();
        let (sin, cos) = turn.sin_cos();
        let (ax, az) = (was.x * cos + was.z * sin, -was.x * sin + was.z * cos);
        assert!(
            (now.x - ax).hypot(now.z - az) < 3.0 && (now.y - was.y).abs() < 2.0,
            "{t:.1} s in the person is at {now:?} from the hull's middle, not {:?}",
            (ax, was.y, az)
        );
        turned = turned.max(turn.to_degrees().abs());
        let h = position(&world, hull);
        let still = (h.x - last.x).hypot(h.z - last.z) < 0.02 && h.z < at.z - m(250.0);
        stood = if still { stood + f64::from(FRAME) } else { 0.0 };
        last = h;
        // Two seconds of frames between late ones: it's docked.
        if far_x != 0.0 && stood > 2.0 {
            break;
        }
    }
    if far_x != 0.0 {
        assert!(turned > 10.0, "it turned only {turned}° on its way over");
        assert!(
            stood > 2.0,
            "it never stood at the far slip: at {:?} {t:.0} s in, from {at:?}",
            position(&world, hull)
        );
    }
    assert!(
        position(&world, hull).z < at.z - m(250.0),
        "the ferry got only to {:?}",
        position(&world, hull)
    );
}

#[test]
fn with_the_ferry_away_the_slips_gates_stop_a_person_at_the_ramps_tip() {
    // The rider walk, 2026-12-30: with the ferry away, a player walked
    // down the slip's ramp, off its tip and into the sea.
    let (mut world, assets, mut generators, ferry) = crossing();
    let hull = world.find_first_child(ferry, "Ferry").unwrap();
    let at = position(&world, hull);
    let start = 10_000.0;
    let mut t = 0.0f64;
    // Away across the water (it sets off 112 s in).
    while t < 172.0 {
        generators.run_ferries(&mut world, start + t, true, true);
        t += 1.0;
    }
    assert!(position(&world, hull).z < at.z - m(100.0));
    let quay = m(200.0);
    // Down its lanes and down its walkway, from 5 m back on the quay.
    for x in [0.0, m(5.5)] {
        let mut world = world.clone();
        let body = person(&mut world, quay + m(5.0));
        set(
            &mut world,
            body,
            "Position",
            Value::Vector3(Vector3::new(x, 4.0 + 2.6, quay + m(5.0))),
        );
        let mut characters = Controllers::default();
        let walk = MoveInput {
            stick: [0.0, 1.0],
            ..MoveInput::default()
        };
        for _ in 0..(30.0 / FRAME) as usize {
            characters.step(&mut world, &assets, walk, FRAME);
            generators.run_ferries(&mut world, start + t, true, true);
            t += f64::from(FRAME);
        }
        let stopped = position(&world, body);
        assert!(
            stopped.z > quay - m(22.0) && stopped.y > 4.0 - m(3.5),
            "walking down from x {x} the person got to {stopped:?}, past the ramp's tip at z {}",
            quay - m(22.0)
        );
    }
}
