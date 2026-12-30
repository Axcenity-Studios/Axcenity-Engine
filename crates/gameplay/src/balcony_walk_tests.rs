//! A character walking out of an upstairs door onto a floor plan's
//! balcony (a slab, a deck on brackets): over the door's sill and the step down onto the slab, then
//! standing there, neither falling through nor caught at the doorway.

use axcenity_assets::Assets;
use axcenity_character::{Controllers, MoveInput};
use axcenity_core::{ClassName, InstanceId, Value, Vector2, Vector3, World};
use axcenity_procedural::Generators;

const FRAME: f32 = 1.0 / 60.0;

fn child(world: &mut World, class: ClassName, parent: InstanceId) -> InstanceId {
    let id = world.create(class).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    id
}

fn set(world: &mut World, id: InstanceId, properties: &[(&str, Value)]) {
    for (name, value) in properties {
        world.set_property(id, name, value.clone()).unwrap();
    }
}

fn item(enum_name: &str, name: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: name.to_owned(),
    })
}

/// A 20 by 20 house whose level 11 up has a room and a door 4 wide in
/// the middle of its front wall (along X at z 0, outside towards -Z),
/// standing open, with a balcony of `kind` 8 wide and 4 deep in front of
/// it; and the top of what's walked on out there.
fn house(kind: &str) -> (World, f32) {
    let mut world = World::new();
    let workspace = world.workspace();
    let corners = [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)];
    let house = child(&mut world, ClassName::FloorPlan, workspace);
    let up = child(&mut world, ClassName::FloorPlan, house);
    set(
        &mut world,
        up,
        &[("Position", Value::Vector3(Vector3::new(0.0, 11.0, 0.0)))],
    );
    let mut front = None;
    for plan in [house, up] {
        for i in 0..4 {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            let wall = child(&mut world, ClassName::PlanWall, plan);
            set(
                &mut world,
                wall,
                &[
                    ("Start", Value::Vector2(Vector2::new(a.0, a.1))),
                    ("End", Value::Vector2(Vector2::new(b.0, b.1))),
                ],
            );
            if plan == up && i == 0 {
                front = Some(wall);
            }
        }
        let room = child(&mut world, ClassName::PlanRoom, plan);
        set(
            &mut world,
            room,
            &[("Point", Value::Vector2(Vector2::new(10.0, 10.0)))],
        );
    }
    let front = front.unwrap();
    let door = child(&mut world, ClassName::PlanOpening, up);
    set(
        &mut world,
        door,
        &[
            ("Wall", Value::Instance(Some(front))),
            ("Kind", item("PlanOpeningKind", "Door")),
            ("Offset", Value::Number(10.0)),
            ("Width", Value::Number(4.0)),
            ("Sill", Value::Number(0.0)),
            ("Open", Value::Number(90.0)),
        ],
    );
    let balcony = child(&mut world, ClassName::PlanBalcony, up);
    set(
        &mut world,
        balcony,
        &[
            ("Wall", Value::Instance(Some(front))),
            ("Kind", item("PlanBalconyKind", kind)),
            ("Offset", Value::Number(10.0)),
            ("Width", Value::Number(8.0)),
            ("Depth", Value::Number(4.0)),
        ],
    );
    let assets = Assets::default();
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    // The slab's top: the highest top of the parts it's made of.
    let slab = world.get(balcony).unwrap().children().to_vec();
    let top = slab
        .iter()
        .filter_map(|&id| {
            let part = world.get(id)?;
            matches!(part.name(), "BalconySlab" | "BalconyBoard").then_some(())?;
            let at = part.property("Position")?.as_vector3()?;
            let size = part.property("Size")?.as_vector3()?;
            Some(at.y + size.y / 2.0)
        })
        .fold(f32::MIN, f32::max);
    (world, top)
}

#[test]
fn a_character_walks_out_of_an_upstairs_door_onto_a_balcony_and_stands_there() {
    for kind in ["Slab", "Brackets"] {
        walk_out(kind);
    }
}

/// Out of the door onto a balcony of `kind`, then standing still there.
fn walk_out(kind: &str) {
    let (mut world, slab_top) = house(kind);
    assert!(
        slab_top > 10.0 && slab_top <= 11.0,
        "the slab's top is a little under the floor: {slab_top}"
    );
    let workspace = world.workspace();
    let model = child(&mut world, ClassName::Model, workspace);
    let body = child(&mut world, ClassName::Part, model);
    world.set_name(body, "Body").unwrap();
    // Inside, 3 back from the door, on the upstairs floor.
    set(
        &mut world,
        body,
        &[
            ("Size", Value::Vector3(Vector3::new(2.0, 2.0, 2.0))),
            ("Position", Value::Vector3(Vector3::new(10.0, 12.5, 4.0))),
        ],
    );
    child(&mut world, ClassName::ThirdPersonController, model);
    let assets = Assets::default();
    let mut controllers = Controllers::default();
    let position = |world: &World| {
        world
            .get(body)
            .unwrap()
            .property("Position")
            .unwrap()
            .as_vector3()
            .unwrap()
    };
    // Settle on the floor, then walk out towards -Z for 3 seconds.
    for _ in 0..30 {
        controllers.step(&mut world, &assets, MoveInput::default(), FRAME);
    }
    let start = position(&world);
    assert!(
        (start.y - 12.0).abs() < 0.3,
        "on the floor inside: {start:?}"
    );
    let walk = MoveInput {
        forward: true,
        ..MoveInput::default()
    };
    let mut path = Vec::new();
    for _ in 0..180 {
        controllers.step(&mut world, &assets, walk, FRAME);
        path.push(position(&world));
    }
    let lowest = path.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    let end = *path.last().unwrap();
    // Out past the wall (0.5 thick about z 0) onto the slab, its railing
    // stopping it short of the edge at -4.
    assert!(
        end.z < -1.5,
        "walked out onto the balcony: {end:?} {path:?}"
    );
    assert!(end.z > -4.0, "kept on by the railing: {end:?}");
    assert!(
        lowest > slab_top + 1.0 - 0.3,
        "never sank below the slab: lowest {lowest}, slab {slab_top}"
    );
    // Then standing still out there, it stays put.
    for _ in 0..60 {
        controllers.step(&mut world, &assets, MoveInput::default(), FRAME);
    }
    let still = position(&world);
    println!(
        "{kind}: start {start:?}, end {end:?}, lowest {lowest}, still {still:?}, floor {slab_top}"
    );
    assert!(
        (still.y - (slab_top + 1.0)).abs() < 0.05 && (still.z - end.z).abs() < 0.5,
        "stands on the slab: {still:?}, slab {slab_top}"
    );
}
