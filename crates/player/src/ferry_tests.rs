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
