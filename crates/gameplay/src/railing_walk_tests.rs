//! A character walking into a floor plan railing that turns a corner (a
//! raised porch's, up its end and along its front): the railing stops it
//! at its line, and it keeps standing on the deck, not on the railing's
//! bottom rail. (A rail swept round a corner as one model collided as
//! that model's hull, a box over everything inside the corner.) Its
//! unseen guard stops only characters: rays pass between the balusters,
//! and a running character still vaults it.

use axcenity_assets::Assets;
use axcenity_character::{Controllers, MoveInput};
use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, Vector3, World};
use axcenity_physics::{QueryParams, raycast};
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

/// A railing on its own on a floor plan, `height` high along X from -10
/// to 10 at `z`, on a wide ground slab whose top is at y 0; and the
/// railing.
fn railing_on_the_ground(z: f32, height: f32) -> (World, InstanceId) {
    let (world, railing, _) = railing_made(z, height, false);
    (world, railing)
}

/// [`railing_on_the_ground`], its plan `Breakable` or not, and the
/// generators that made it, to make it again.
fn railing_made(z: f32, height: f32, breakable: bool) -> (World, InstanceId, Generators) {
    let mut world = World::new();
    let workspace = world.workspace();
    let ground = child(&mut world, ClassName::Part, workspace);
    set(
        &mut world,
        ground,
        &[
            ("Size", Value::Vector3(Vector3::new(120.0, 1.0, 120.0))),
            ("Position", Value::Vector3(Vector3::new(0.0, -0.5, 0.0))),
            ("Anchored", Value::Bool(true)),
        ],
    );
    let plan = child(&mut world, ClassName::FloorPlan, workspace);
    set(&mut world, plan, &[("Breakable", Value::Bool(breakable))]);
    let railing = child(&mut world, ClassName::PlanRailing, plan);
    set(
        &mut world,
        railing,
        &[
            ("Start", Value::Vector2(Vector2::new(-10.0, z))),
            ("End", Value::Vector2(Vector2::new(10.0, z))),
            ("Height", Value::Number(height as f64)),
        ],
    );
    let assets = Assets::default();
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    (world, railing, generators)
}

/// A character's Model with a `size` body standing with its feet on the
/// ground at (x, z), and its controller.
fn character_at(world: &mut World, x: f32, z: f32, size: Vector3) -> (InstanceId, InstanceId) {
    let workspace = world.workspace();
    let model = child(world, ClassName::Model, workspace);
    let body = child(world, ClassName::Part, model);
    world.set_name(body, "Body").unwrap();
    set(
        world,
        body,
        &[
            ("Size", Value::Vector3(size)),
            (
                "Position",
                Value::Vector3(Vector3::new(x, size.y / 2.0 + 0.5, z)),
            ),
        ],
    );
    let controller = child(world, ClassName::ThirdPersonController, model);
    (body, controller)
}

fn position_of(world: &World, part: InstanceId) -> Vector3 {
    world
        .get(part)
        .unwrap()
        .property("Position")
        .unwrap()
        .as_vector3()
        .unwrap()
}

#[test]
fn a_character_walks_up_to_a_plan_railing_and_no_further() {
    // The character 4 in front of the railing walks into it (forward is
    // -Z).
    let (mut world, _) = railing_on_the_ground(0.0, 3.0);
    let (body, _) = character_at(&mut world, 0.3, 4.0, Vector3::new(2.0, 2.0, 2.0));
    let assets = Assets::default();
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
    let end = position_of(&world, body);
    println!("plan railing: end {end:?}");
    assert!(
        end.z > 0.5 && end.z < 2.0,
        "stopped at the railing: {end:?}"
    );
    assert!((end.y - 1.0).abs() < 0.05, "on the ground: {end:?}");
}

#[test]
fn a_ray_between_two_balusters_goes_through_a_railing() {
    let (world, railing) = railing_on_the_ground(0.0, 3.0);
    let assets = Assets::default();
    let parts = |name: &str| -> Vec<InstanceId> {
        world
            .descendants_iter(railing)
            .filter(|&id| world.get(id).is_some_and(|part| part.name() == name))
            .collect()
    };
    // The two balusters nearest the middle, and the gap between them at
    // half their height.
    let mut balusters: Vec<Vector3> = parts("Baluster")
        .into_iter()
        .map(|id| position_of(&world, id))
        .collect();
    balusters.sort_by(|a, b| a.x.abs().total_cmp(&b.x.abs()));
    balusters.truncate(2);
    assert_eq!(balusters.len(), 2, "balusters");
    let (a, b) = (balusters[0], balusters[1]);
    assert!((a.x - b.x).abs() < 0.5, "neighbours: {a:?} {b:?}");
    let gap = Vector3::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0, 3.0);
    let through = Vector3::new(0.0, 0.0, -6.0);
    let guards = parts("RailGuard");
    assert!(!guards.is_empty(), "a guard under the handrail");
    // A script's raycast (a bullet, a line of sight), as `RaycastParams`
    // makes it, in each way it can treat CanCollide.
    for respect_can_collide in [false, true] {
        let script = QueryParams {
            collision_group: Some(axcenity_core::DEFAULT_GROUP.to_owned()),
            respect_can_collide,
            respect_can_query: true,
            ..QueryParams::default()
        };
        let hit = raycast(&world, &assets, gap, through, &script);
        assert!(hit.is_none(), "a script's ray passes: {hit:?}");
    }
    // The third-person camera's and a sound's way to the listener.
    let camera = QueryParams {
        respect_can_collide: true,
        respect_can_query: true,
        ..QueryParams::default()
    };
    let sound = QueryParams {
        respect_can_collide: true,
        ..QueryParams::default()
    };
    for params in [camera, sound] {
        let hit = raycast(&world, &assets, gap, through, &params);
        assert!(hit.is_none(), "passes: {hit:?}");
    }
    // A character's own step meets the guard.
    let step = QueryParams {
        respect_can_collide: true,
        characters: true,
        ..QueryParams::default()
    };
    let hit = raycast(&world, &assets, gap, through, &step).expect("a character is stopped");
    assert!(guards.contains(&hit.instance), "by the guard: {hit:?}");
    // Nothing but characters bumps into it: thrown parts pass, and it
    // casts no shadow and fires no Touched.
    for &guard in &guards {
        let guard = world.get(guard).unwrap();
        for name in ["CanCollide", "CanQuery", "CanTouch", "CastShadow"] {
            assert_eq!(guard.property(name), Some(&Value::Bool(false)), "{name}");
        }
    }
}

#[test]
fn a_running_character_vaults_a_plan_railing() {
    // The vaulting tests' character: 5 high and 2 wide with MantleHeight 4,
    // running at a railing 2.5 high 20 ahead.
    let (mut world, _) = railing_on_the_ground(-20.0, 2.5);
    let (body, controller) = character_at(&mut world, 0.3, 0.0, Vector3::new(2.0, 5.0, 2.0));
    set(
        &mut world,
        controller,
        &[("MantleHeight", Value::Number(4.0))],
    );
    let assets = Assets::default();
    let mut controllers = Controllers::default();
    for _ in 0..5 {
        controllers.step(&mut world, &assets, MoveInput::default(), FRAME);
    }
    let run = MoveInput {
        forward: true,
        run: true,
        ..MoveInput::default()
    };
    let mut vaulted = false;
    for _ in 0..90 {
        controllers.step(&mut world, &assets, run, FRAME);
        vaulted |= controllers.vaulting(controller);
    }
    let end = position_of(&world, body);
    println!("vault: end {end:?}");
    assert!(vaulted, "it vaulted the railing");
    assert!(end.z < -21.0, "over to the far side: {end:?}");
    assert!((end.y - 2.5).abs() < 0.05, "on the ground: {end:?}");
}

#[test]
fn a_breakable_railing_stops_a_character_until_its_handrail_breaks() {
    let (mut world, railing, mut generators) = railing_made(0.0, 3.0, true);
    let assets = Assets::default();
    let (body, _) = character_at(&mut world, 0.3, 4.0, Vector3::new(2.0, 2.0, 2.0));
    let mut controllers = Controllers::default();
    let walk = MoveInput {
        forward: true,
        ..MoveInput::default()
    };
    let mut walk_for = |world: &mut World, frames: usize| {
        for _ in 0..frames {
            controllers.step(world, &assets, walk, FRAME);
        }
        position_of(world, body)
    };
    let stopped = walk_for(&mut world, 180);
    assert!(
        stopped.z > 0.5 && stopped.z < 2.0,
        "stopped while it stands: {stopped:?}"
    );
    // Its handrail breaks (as a Fracture's shatter notes it on the
    // railing) and the railing is made again, as Play does each frame.
    let handrail = world
        .get(railing)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| world.get(id).is_some_and(|part| part.name() == "Handrail"))
        .expect("a handrail");
    axcenity_core::breakable::note_broken_all(&mut world, &[handrail]);
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let through = walk_for(&mut world, 120);
    assert!(through.z < -1.0, "walks through the gap: {through:?}");
}
