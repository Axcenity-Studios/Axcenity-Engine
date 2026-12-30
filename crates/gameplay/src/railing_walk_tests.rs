//! A character walking into a floor plan railing that turns a corner (a
//! raised porch's, up its end and along its front): the railing stops it
//! at its line, and it keeps standing on the deck, not on the railing's
//! bottom rail. (A rail swept round a corner as one model collided as
//! that model's hull, a box over everything inside the corner.) Its
//! unseen guard stops only characters: rays pass between the balusters,
//! and a running character still vaults it. Real hits on a breakable
//! porch railing (and a window) break what they reach and no more.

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
    let (world, top, ..) = porch_made(style, false, &Assets::default());
    (world, top)
}

/// [`porch`], its plan `Breakable` or not and made with `assets`, with
/// the porch and the generators that made it, to make it again.
fn porch_made(
    style: &str,
    breakable: bool,
    assets: &Assets,
) -> (World, f32, InstanceId, Generators) {
    let mut world = World::new();
    let workspace = world.workspace();
    let plan = child(&mut world, ClassName::FloorPlan, workspace);
    set(&mut world, plan, &[("Breakable", Value::Bool(breakable))]);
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
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, assets);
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
    (world, top, porch, generators)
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

/// The parts named `name` that `item` made.
fn made_named(world: &World, item: InstanceId, name: &str) -> Vec<InstanceId> {
    world
        .get(item)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| world.get(id).is_some_and(|part| part.name() == name))
        .collect()
}

/// How a porch's front handrail is broken in [`breaks_open`].
enum Hit {
    /// A shot at the front's middle (`Fracture:Shatter`, as a gun's
    /// `break_hit` calls it) with this force.
    Shot(f32),
    /// A blast (`Physics::blast`, a grenade's) just inside the front's
    /// middle: this radius and force.
    Blast(f32, f32),
}

/// Breaks a breakable porch's front handrail with `hit` through the
/// physics' own shatter, lets the pieces fly and fall for two seconds,
/// makes the porch again as Play does each frame, and checks that what
/// broke stays gone, that the guards left are those under a handrail
/// that stands, and that a character walks out where the front's guard
/// was. Returns the keys that broke and how many guards are left.
fn breaks_open(hit: Hit) -> (Vec<String>, usize) {
    let assets = Assets::new(std::env::temp_dir().join("railing-hit"));
    let (mut world, deck, porch, mut generators) = porch_made("Porch", true, &assets);
    assert_eq!(
        made_named(&world, porch, "RailGuard").len(),
        3,
        "a guard a side"
    );
    let count = |world: &World, name: &str| made_named(world, porch, name).len();
    let names = ["Handrail", "BottomRail", "Baluster", "Post", "RailSupport"];
    let before: Vec<usize> = names.iter().map(|name| count(&world, name)).collect();
    // A character on the deck walking out at the front (+X).
    let walk = MoveInput {
        right: true,
        ..MoveInput::default()
    };
    let walk_out = |world: &mut World| {
        let (body, _) = character_at(world, 33.0, 10.0, Vector3::new(2.0, 2.0, 2.0));
        let lift = Vector3::new(33.0, deck + 1.5, 10.0);
        set(world, body, &[("Position", Value::Vector3(lift))]);
        let mut controllers = Controllers::default();
        for _ in 0..30 {
            controllers.step(world, &assets, MoveInput::default(), FRAME);
        }
        for _ in 0..180 {
            controllers.step(world, &assets, walk, FRAME);
        }
        let end = position_of(world, body);
        let model = world.get(body).unwrap().parent().unwrap();
        world.destroy(model).unwrap();
        end
    };
    let stopped = walk_out(&mut world);
    assert!(stopped.x < 36.6, "held in while it stands: {stopped:?}");
    let front = made_named(&world, porch, "Handrail")
        .into_iter()
        .max_by(|&a, &b| {
            position_of(&world, a)
                .x
                .total_cmp(&position_of(&world, b).x)
        })
        .unwrap();
    let rail = position_of(&world, front);
    let mut physics = axcenity_physics::Physics::with_assets(assets.clone());
    physics.step(&mut world, FRAME as f64);
    let broke = match hit {
        Hit::Shot(force) => {
            let fracture = world
                .get(front)
                .unwrap()
                .children()
                .iter()
                .copied()
                .find(|&id| world.get(id).unwrap().class() == ClassName::Fracture)
                .expect("the handrail breaks");
            let at = Vector3::new(rail.x, rail.y, 10.0);
            usize::from(physics.shatter(&mut world, fracture, Some(at), force))
        }
        Hit::Blast(radius, force) => {
            let at = Vector3::new(rail.x - 0.5, rail.y - 0.5, 10.0);
            physics.blast(&mut world, at, radius, force)
        }
    };
    assert!(broke > 0, "it broke");
    for _ in 0..120 {
        physics.step(&mut world, FRAME as f64);
    }
    let broken = axcenity_core::breakable::broken_pieces(world.get(porch).unwrap());
    assert!(
        broken.iter().any(|key| key.starts_with("Handrail#")),
        "{broken:?}"
    );
    let started = std::time::Instant::now();
    let problems = generators.update(&mut world, &assets);
    let took = started.elapsed();
    assert!(problems.is_empty(), "{problems:?}");
    let started = std::time::Instant::now();
    assert!(generators.update(&mut world, &assets).is_empty());
    println!(
        "{} broke; made again in {took:?}, then {:?} a frame",
        broken.len(),
        started.elapsed()
    );
    // What broke stays gone.
    for (name, before) in names.iter().zip(before) {
        let gone = broken
            .iter()
            .filter(|key| key.split('#').next() == Some(name))
            .count();
        assert_eq!(count(&world, name), before - gone, "{name}: {broken:?}");
    }
    // A guard stands under each handrail left, and none elsewhere.
    let guards = made_named(&world, porch, "RailGuard");
    let rails = made_named(&world, porch, "Handrail");
    for &guard in &guards {
        let top = position_of(&world, guard);
        let under = rails.iter().any(|&rail| {
            let at = position_of(&world, rail);
            (at.x - top.x).abs() < 0.3 || (at.z - top.z).abs() < 0.3
        });
        assert!(under, "a guard with no handrail over it at {top:?}");
    }
    assert!(
        guards
            .iter()
            .all(|&guard| position_of(&world, guard).x < 35.0),
        "the front's guard went"
    );
    let through = walk_out(&mut world);
    assert!(through.x > 37.0, "walks out through the gap: {through:?}");
    (broken, guards.len())
}

#[test]
fn a_shot_that_breaks_a_porch_handrail_opens_the_railing_there_only() {
    // A rifle's shot: about 2,000 joules, so a Shatter force of 100.
    let (broken, guards) = breaks_open(Hit::Shot(100.0));
    assert_eq!(guards, 2, "the ends hold: {broken:?}");
}

#[test]
fn a_blast_that_breaks_a_porch_railing_lets_people_through_what_broke() {
    // A small blast at the front's middle breaks what it reaches; the
    // pieces it makes don't break what they were made touching, so the
    // ends stand (until 2026-12-29 it took the whole railing).
    let (broken, guards) = breaks_open(Hit::Blast(1.2, 400.0));
    assert_eq!(
        guards,
        2,
        "the ends hold: {} broke, {broken:?}",
        broken.len()
    );
}

#[test]
fn a_shot_through_one_pane_of_a_breakable_window_leaves_the_others() {
    // A two-across window on a breakable house's first wall; a rifle's
    // shot breaks one pane, whose pieces are made touching the window's
    // other parts.
    let assets = Assets::new(std::env::temp_dir().join("window-hit"));
    let mut world = World::new();
    let workspace = world.workspace();
    let plan = child(&mut world, ClassName::FloorPlan, workspace);
    set(&mut world, plan, &[("Breakable", Value::Bool(true))]);
    let corners = [(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)];
    let mut walls = Vec::new();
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
        walls.push(wall);
    }
    let window = child(&mut world, ClassName::PlanOpening, plan);
    set(
        &mut world,
        window,
        &[
            ("Wall", Value::Instance(Some(walls[0]))),
            (
                "Kind",
                Value::EnumItem(EnumItem {
                    enum_name: "PlanOpeningKind".to_owned(),
                    item: "Window".to_owned(),
                }),
            ),
            ("Offset", Value::Number(5.0)),
            ("PanesAcross", Value::Number(2.0)),
        ],
    );
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let panes = made_named(&world, window, "Glass");
    assert!(panes.len() >= 2, "{} panes", panes.len());
    let mut physics = axcenity_physics::Physics::with_assets(assets.clone());
    physics.step(&mut world, FRAME as f64);
    let fracture = world
        .get(panes[0])
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| world.get(id).unwrap().class() == ClassName::Fracture)
        .expect("the pane breaks");
    let at = position_of(&world, panes[0]);
    assert!(physics.shatter(&mut world, fracture, Some(at), 100.0));
    for _ in 0..120 {
        physics.step(&mut world, FRAME as f64);
    }
    let broken = axcenity_core::breakable::broken_pieces(world.get(window).unwrap());
    assert_eq!(broken.len(), 1, "only the pane shot: {broken:?}");
    assert!(generators.update(&mut world, &assets).is_empty());
    assert_eq!(made_named(&world, window, "Glass").len(), panes.len() - 1);
}
