//! An Airliner parked on its wheels at its Position, its nose along its
//! front, with stairs up to its front door that people can climb, and
//! solid where people would bump it but open under its wings.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, Value, Vector3, World};
use glam::DVec3;

use super::airliner::{AIRLINER_LENGTH, BODY_Y, wing_lead_z, wing_trail_z};
use super::airliner_skin::front_door;
use super::airliner_stairs::{RISE_MOST, flight};
use super::placed::{FRONT_DOOR, parked};
use crate::Generators;

fn vector(world: &World, id: axcenity_core::InstanceId, name: &str) -> Vector3 {
    world
        .get(id)
        .unwrap()
        .property(name)
        .unwrap()
        .as_vector3()
        .unwrap()
}

#[test]
fn an_airliner_stands_on_its_wheels_at_its_position_its_nose_along_its_front() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let id = world.create(ClassName::Airliner).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    let at = Vector3::new(10.0, 5.0, -20.0);
    world
        .set_property(id, "Position", Value::Vector3(at))
        .unwrap();
    world
        .set_property(
            id,
            "Orientation",
            Value::Vector3(Vector3::new(0.0, 90.0, 0.0)),
        )
        .unwrap();
    // Kept to the end: it forgets the models it made when dropped.
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let children = world.get(id).unwrap().children().to_vec();
    let named = |name: &str| {
        children
            .iter()
            .copied()
            .filter(|&c| world.get(c).unwrap().name() == name)
            .collect::<Vec<_>>()
    };
    // The airliner, and its seats: a part for each row's three either
    // side of the aisle, copies of a model shared by the rows.
    let airliner = named("Airliner");
    assert_eq!(airliner.len(), 1, "one airliner part");
    let seats = named("AirlinerSeats");
    assert_eq!(seats.len(), 54, "27 rows, either side");
    // The cockpit's furniture, a model of its own; it and the seats are
    // drawn only near.
    let cockpit = named("AirlinerCockpit");
    assert_eq!(cockpit.len(), 1, "one cockpit part");
    assert_eq!(children.len(), 56);
    for &near in cockpit.iter().chain(&seats) {
        let mesh = world
            .get(near)
            .unwrap()
            .property("MeshId")
            .and_then(Value::as_str)
            .unwrap()
            .to_owned();
        let model = assets.model_blocking(&mesh).unwrap();
        assert_eq!(
            model.drawn_within,
            super::placed::INSIDE_DRAWN_WITHIN,
            "{mesh}"
        );
    }
    let meshes: std::collections::BTreeSet<String> = seats
        .iter()
        .map(|&s| {
            world
                .get(s)
                .unwrap()
                .property("MeshId")
                .and_then(Value::as_str)
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(
        meshes.len(),
        4,
        "leaning and upright rows, left and right of the aisle"
    );
    let part = airliner[0];
    // Each row stands on the cabin floor inside the body, which runs
    // along X here.
    let plane = vector(&world, part, "Position");
    let floor = at.y + (super::cabin::FLOOR / 0.35) as f32;
    for &row in &seats {
        let p = vector(&world, row, "Position");
        assert!(
            (p.z - plane.z).abs() < (1.9 / 0.35) as f32
                && (p.x - plane.x).abs() < (AIRLINER_LENGTH / 2.0 / 0.35) as f32,
            "a row outside the body: {p:?}"
        );
        assert!(p.y > floor && p.y < floor + (1.2 / 0.35) as f32, "{p:?}");
    }
    let middle = vector(&world, part, "Position");
    let size = vector(&world, part, "Size");
    // Its lowest point (its tyres, and the stairs' wheels) on its
    // Position's level.
    let model = parked(true).model().unwrap();
    let bottom = middle.y + 0.0 - model.size[1] / 2.0;
    assert!((bottom - at.y).abs() < 0.02, "{bottom}");
    // Its own length is the plane's, along its front.
    let length = f64::from(size.z) * 0.35;
    assert!((length - AIRLINER_LENGTH).abs() < 0.5, "{length}");
    // Solid, as its own pieces.
    assert_eq!(
        world.get(part).unwrap().property("CanCollide"),
        Some(&Value::Bool(true))
    );
    // Turned a quarter, its nose (and so its front door) is toward -X.
    let door = world
        .get(part)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&c| world.get(c).unwrap().name() == FRONT_DOOR)
        .expect("a FrontDoor attachment");
    assert_eq!(world.get(door).unwrap().class(), ClassName::Attachment);
    let local = vector(&world, door, "Position");
    let center = DVec3::from(model.center.map(f64::from));
    let expected = front_door() / 0.35 - center;
    assert!(
        (f64::from(local.z) - expected.z).abs() < 0.01
            && (f64::from(local.x) - expected.x).abs() < 0.01,
        "{local:?} vs {expected:?}"
    );
}

#[test]
fn the_stairs_climb_to_the_front_doors_sill_a_low_step_at_a_time() {
    let flight = flight();
    let door = front_door();
    // The platform just under the sill, and every step no higher than a
    // person (or a character, 0.35 m) steps.
    assert!(
        door.y - flight.top > 0.0 && door.y - flight.top < 0.05,
        "{} {}",
        door.y,
        flight.top
    );
    assert!(flight.rise <= RISE_MOST, "{}", flight.rise);
    assert!((flight.rise * flight.steps as f64 - flight.top).abs() < 1e-9);
    // Out from the door's side (its left, -X) and down to the ground,
    // clear of the wing's root.
    assert!(flight.platform_edge < door.x && flight.foot() < flight.platform_edge);
    assert!(flight.door_z < wing_lead_z(0.0), "{}", flight.door_z);
    // The stairs come apart from the plane when turned off.
    let named = |stairs: bool| {
        parked(stairs)
            .parts
            .iter()
            .any(|part| part.name == "AirlinerStairs")
    };
    assert!(named(true) && !named(false));
}

/// Whether `point` (metres) is inside the box round any solid piece.
fn in_any_piece(stairs: bool, point: DVec3) -> bool {
    let fixture = parked(stairs);
    let solid = fixture
        .parts
        .iter()
        .find(|part| part.name == "AirlinerSolid")
        .unwrap();
    solid.body.pieces.iter().any(|piece| {
        let corners: Vec<DVec3> = piece
            .iter()
            .map(|p| DVec3::from(p.map(f64::from)) * 0.35)
            .collect();
        let lo = corners.iter().copied().fold(DVec3::MAX, DVec3::min);
        let hi = corners.iter().copied().fold(DVec3::MIN, DVec3::max);
        point.cmpge(lo).all() && point.cmple(hi).all()
    })
}

#[test]
fn people_bump_its_body_but_walk_under_its_wings() {
    // Its skin, what's under its cabin floor and its nose are solid; its
    // aisle isn't.
    let floor = super::cabin::FLOOR;
    assert!(in_any_piece(false, DVec3::new(1.92, BODY_Y, 0.0)));
    assert!(in_any_piece(false, DVec3::new(0.0, floor - 0.3, 0.0)));
    assert!(in_any_piece(false, DVec3::new(0.0, BODY_Y, -17.0)));
    assert!(!in_any_piece(false, DVec3::new(0.0, floor + 1.0, -5.0)));
    // The front door's opening is open with the stairs at it, and shut
    // without.
    let door = front_door();
    let (z0, z1) = super::airliner_door::opening();
    let doorway = DVec3::new(door.x + 0.06, floor + 1.0, (z0 + z1) / 2.0);
    assert!(!in_any_piece(true, doorway));
    assert!(in_any_piece(false, doorway));
    // A person's head under the wing, between the engine and the tip, is
    // clear (the wing's slabs don't reach the ground).
    for side in [-1.0, 1.0] {
        let s = 10.0;
        let z = (wing_lead_z(s) + wing_trail_z(s)) / 2.0;
        assert!(!in_any_piece(false, DVec3::new(side * s, 1.8, z)));
    }
    // The stairs' platform and a step on the way up are solid.
    let flight = flight();
    assert!(in_any_piece(
        true,
        DVec3::new(door.x - 0.5, flight.top - 0.01, flight.door_z)
    ));
    assert!(in_any_piece(
        true,
        DVec3::new(
            (flight.foot() + flight.platform_edge) / 2.0,
            flight.top / 2.0 - 0.05,
            flight.door_z
        )
    ));
}
