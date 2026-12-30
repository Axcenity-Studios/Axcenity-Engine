//! Boarding a parked airliner (transit stage A3): from the apron up its
//! boarding stairs, in through its open front door, and down the aisle
//! to a row of seats, each step on something solid at the height it
//! should be.

use axcenity_core::{InstanceId, Value, Vector3};
use axcenity_procedural::Generators;

use super::*;

const FRAME: f32 = 1.0 / 60.0;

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

const fn m(metres: f32) -> f32 {
    metres / 0.35
}

/// The cabin floor: level with the door's sill, 3.37 m over the apron.
const FLOOR: f32 = m(3.37);

/// An apron with an Airliner parked on it at the origin (its nose along
/// -Z, its doors on its left, -X), its stairs at its front door; and
/// what made it, which keeps its models.
fn apron() -> (World, Assets, Generators) {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let ground = world.create(ClassName::Part).unwrap();
    world.set_parent(ground, Some(world.workspace())).unwrap();
    set(&mut world, ground, "Anchored", Value::Bool(true));
    set(
        &mut world,
        ground,
        "Size",
        Value::Vector3(Vector3::new(400.0, 1.0, 400.0)),
    );
    set(
        &mut world,
        ground,
        "Position",
        Value::Vector3(Vector3::new(0.0, -0.5, 0.0)),
    );
    let plane = world.create(ClassName::Airliner).unwrap();
    world.set_parent(plane, Some(world.workspace())).unwrap();
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    (world, assets, generators)
}

/// A person (1.75 m tall, about a shoulder's width across) standing on
/// the apron at (`x`, `z`).
fn person(world: &mut World, x: f32, z: f32) -> InstanceId {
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
        Value::Vector3(Vector3::new(x, 2.6, z)),
    );
    let controller = world.create(ClassName::ThirdPersonController).unwrap();
    world.set_parent(controller, Some(model)).unwrap();
    body
}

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
fn a_person_climbs_the_stairs_walks_in_through_the_front_door_and_down_the_aisle() {
    let (mut world, assets, _generators) = apron();
    let (door, _) = axcenity_procedural::air::placed::front_door_spot();
    let (door_x, door_z) = (door.x as f32, door.z as f32);
    // Out past the stairs' foot on the apron, facing the door.
    let body = person(&mut world, door_x - m(10.0), door_z);
    let mut walker = Walker {
        world,
        assets,
        characters: Controllers::default(),
        body,
    };
    let near = |at: Vector3, x: f32, z: f32| (at.x - x).abs() < 0.4 && (at.z - z).abs() < 0.4;

    // Up the stairs onto their platform at the door.
    let platform = door_x - m(0.8);
    let at = walker.walk_to(platform, door_z);
    assert!(
        near(at, platform, door_z),
        "didn't climb the stairs: {at:?}"
    );
    assert!(
        (walker.feet() - FLOOR).abs() < 0.3,
        "on the platform: {} vs {FLOOR}",
        walker.feet()
    );

    // In through the door to the aisle's end.
    let at = walker.walk_to(0.0, door_z);
    assert!(
        near(at, 0.0, door_z),
        "didn't get in through the door: {at:?}"
    );
    assert!(
        (walker.feet() - FLOOR).abs() < 0.3,
        "on the cabin floor: {} vs {FLOOR}",
        walker.feet()
    );

    // Down the aisle to the eighth row (about 6.7 m back), staying on the
    // floor between the seats.
    let row = door_z + m(6.7);
    let at = walker.walk_to(0.0, row);
    assert!(near(at, 0.0, row), "didn't get down the aisle: {at:?}");
    assert!(
        (walker.feet() - FLOOR).abs() < 0.3,
        "on the aisle floor: {} vs {FLOOR}",
        walker.feet()
    );
}

#[test]
fn the_cabin_walls_keep_a_person_in_and_its_seats_out_of_the_aisle() {
    let (mut world, assets, _generators) = apron();
    let (door, _) = axcenity_procedural::air::placed::front_door_spot();
    let (door_x, door_z) = (door.x as f32, door.z as f32);
    // In the doors' space, then pushing for the right wall across it (no
    // door open on that side): stopped inside the body.
    let body = person(&mut world, 0.0, door_z);
    set(
        &mut world,
        body,
        "Position",
        Value::Vector3(Vector3::new(0.0, FLOOR + 2.6, door_z)),
    );
    let mut walker = Walker {
        world,
        assets,
        characters: Controllers::default(),
        body,
    };
    let at = walker.walk_to(-door_x + m(3.0), door_z);
    assert!(at.x < -door_x - 0.5, "went through the wall: {at:?}");
    assert!((walker.feet() - FLOOR).abs() < 0.3, "{}", walker.feet());
    // From the aisle, pushing across a row of seats: held in the aisle.
    let row = door_z + m(6.7);
    walker.walk_to(0.0, row);
    let at = walker.walk_to(m(1.5), row);
    assert!(at.x < m(0.6), "walked through the seats: {at:?}");
}

#[test]
fn a_person_turns_left_inside_the_front_door_and_walks_into_the_cockpit() {
    let (mut world, assets, _generators) = apron();
    let (door, _) = axcenity_procedural::air::placed::front_door_spot();
    let door_z = door.z as f32;
    // Just inside the front door, on the cabin floor.
    let body = person(&mut world, 0.0, door_z);
    set(
        &mut world,
        body,
        "Position",
        Value::Vector3(Vector3::new(0.0, FLOOR + 2.6, door_z)),
    );
    let mut walker = Walker {
        world,
        assets,
        characters: Controllers::default(),
        body,
    };
    let near = |at: Vector3, x: f32, z: f32| (at.x - x).abs() < 0.4 && (at.z - z).abs() < 0.4;
    // Left (toward the nose) through the cockpit's doorway, to stand
    // between the pilots' seats behind the pedestal: 3.35 m back from
    // the nose's tip, 19 m ahead of the plane's middle.
    let between = m(-19.0 + 3.35);
    let at = walker.walk_to(0.0, between);
    assert!(
        near(at, 0.0, between),
        "didn't get into the cockpit: {at:?}"
    );
    assert!(
        (walker.feet() - FLOOR).abs() < 0.3,
        "on the cockpit floor: {} vs {FLOOR}",
        walker.feet()
    );
    // Pushing on for the panel: held back by the pedestal and seats,
    // never through the nose.
    let at = walker.walk_to(0.0, m(-19.0 + 1.5));
    assert!(at.z > m(-19.0 + 3.0), "walked through the pedestal: {at:?}");
}
