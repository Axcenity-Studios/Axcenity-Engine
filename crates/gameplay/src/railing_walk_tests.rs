//! A character walking into a floor plan railing that turns a corner (a
//! raised porch's, up its end and along its front): the railing stops it
//! at its line, and it keeps standing on the deck, not on the railing's
//! bottom rail. (A rail swept round a corner as one model collided as
//! that model's hull, a box over everything inside the corner.)

use axcenity_assets::Assets;
use axcenity_character::{Controllers, MoveInput};
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, Vector3, World};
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

/// A 30 by 20 house with a raised porch 6 deep along its east wall (x 30,
/// z 2 to 18) railed round its open sides, in `style`, with no posts,
/// roof or steps; and the top of its deck.
fn porch(style: &str) -> (World, f32) {
    let mut world = World::new();
    let workspace = world.workspace();
    let plan = child(&mut world, ClassName::FloorPlan, workspace);
    let corners = [(0.0, 0.0), (30.0, 0.0), (30.0, 20.0), (0.0, 20.0)];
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
    }
    let porch = child(&mut world, ClassName::PlanPorch, plan);
    set(
        &mut world,
        porch,
        &[
            ("Start", Value::Vector2(Vector2::new(30.0, 2.0))),
            ("End", Value::Vector2(Vector2::new(30.0, 18.0))),
            ("Raised", Value::Bool(true)),
            ("Railings", Value::Bool(true)),
            ("Posts", Value::Bool(false)),
            ("Roof", Value::Bool(false)),
            ("Steps", Value::Bool(false)),
            (
                "RailingStyle",
                Value::EnumItem(EnumItem {
                    enum_name: "PlanRailingStyle".to_owned(),
                    item: style.to_owned(),
                }),
            ),
        ],
    );
    let assets = Assets::default();
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let made = world.get(porch).unwrap().children().to_vec();
    let top = made
        .iter()
        .filter_map(|&id| {
            let part = world.get(id)?;
            part.name().contains("Deck").then_some(())?;
            let at = part.property("Position")?.as_vector3()?;
            let size = part.property("Size")?.as_vector3()?;
            Some(at.y + size.y / 2.0)
        })
        .fold(f32::MIN, f32::max);
    assert!(top > f32::MIN, "a deck");
    (world, top)
}

#[test]
fn a_railing_round_a_porch_corner_stops_a_character_on_the_deck() {
    for style in ["Porch", "Metal", "Cable"] {
        walk_into_the_corner(style);
    }
}

/// From the deck's middle out towards its corner at x 36, z 2 (the
/// railing runs up the porch's end at z about 2 and along its front at x
/// about 36).
fn walk_into_the_corner(style: &str) {
    let (mut world, deck) = porch(style);
    let workspace = world.workspace();
    let model = child(&mut world, ClassName::Model, workspace);
    let body = child(&mut world, ClassName::Part, model);
    world.set_name(body, "Body").unwrap();
    set(
        &mut world,
        body,
        &[
            ("Size", Value::Vector3(Vector3::new(2.0, 2.0, 2.0))),
            (
                "Position",
                Value::Vector3(Vector3::new(33.0, deck + 1.5, 8.0)),
            ),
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
    for _ in 0..30 {
        controllers.step(&mut world, &assets, MoveInput::default(), FRAME);
    }
    let start = position(&world);
    assert!(
        (start.y - (deck + 1.0)).abs() < 0.1,
        "{style}: stands on the deck at first: {start:?}, deck {deck}"
    );
    // Walk towards the corner (forward is -Z, right +X) for 4 seconds.
    let walk = MoveInput {
        forward: true,
        right: true,
        ..MoveInput::default()
    };
    let mut path = Vec::new();
    for _ in 0..240 {
        controllers.step(&mut world, &assets, walk, FRAME);
        path.push(position(&world));
    }
    let end = *path.last().unwrap();
    let highest = path.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    println!("{style}: start {start:?}, end {end:?}, highest {highest}, deck {deck}");
    assert!(
        highest < deck + 1.0 + 0.05,
        "{style}: never climbed onto the railing: highest {highest}, deck {deck}, {path:?}"
    );
    assert!(
        end.x > 34.0 && end.z < 5.0,
        "{style}: walked out to the corner: {end:?}"
    );
    assert!(
        end.x < 36.6 && end.z > 2.0,
        "{style}: kept in by the railing: {end:?}"
    );
}

#[test]
fn a_character_walks_up_to_a_plan_railing_and_no_further() {
    // A railing on its own on a floor plan, along X at z 0, on a ground
    // slab; the character 4 in front of it walks into it (forward is -Z).
    let mut world = World::new();
    let workspace = world.workspace();
    let ground = child(&mut world, ClassName::Part, workspace);
    set(
        &mut world,
        ground,
        &[
            ("Size", Value::Vector3(Vector3::new(60.0, 1.0, 60.0))),
            ("Position", Value::Vector3(Vector3::new(0.0, -0.5, 0.0))),
            ("Anchored", Value::Bool(true)),
        ],
    );
    let plan = child(&mut world, ClassName::FloorPlan, workspace);
    let railing = child(&mut world, ClassName::PlanRailing, plan);
    set(
        &mut world,
        railing,
        &[
            ("Start", Value::Vector2(Vector2::new(-5.0, 0.0))),
            ("End", Value::Vector2(Vector2::new(5.0, 0.0))),
        ],
    );
    let assets = Assets::default();
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let model = child(&mut world, ClassName::Model, workspace);
    let body = child(&mut world, ClassName::Part, model);
    world.set_name(body, "Body").unwrap();
    set(
        &mut world,
        body,
        &[
            ("Size", Value::Vector3(Vector3::new(2.0, 2.0, 2.0))),
            ("Position", Value::Vector3(Vector3::new(0.3, 1.5, 4.0))),
        ],
    );
    child(&mut world, ClassName::ThirdPersonController, model);
    let mut controllers = Controllers::default();
    let walk = MoveInput {
        forward: true,
        ..MoveInput::default()
    };
    for _ in 0..30 {
        controllers.step(&mut world, &assets, MoveInput::default(), FRAME);
    }
    for _ in 0..180 {
        controllers.step(&mut world, &assets, walk, FRAME);
    }
    let end = world
        .get(body)
        .unwrap()
        .property("Position")
        .unwrap()
        .as_vector3()
        .unwrap();
    println!("plan railing: end {end:?}");
    assert!(
        end.z > 0.5 && end.z < 2.0,
        "stopped at the railing: {end:?}"
    );
    assert!((end.y - 1.0).abs() < 0.05, "on the ground: {end:?}");
}
