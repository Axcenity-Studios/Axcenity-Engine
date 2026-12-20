//! Destruction D3: blasts break and throw what is around them.

use axcenity_core::{InstanceId, Material, Value, World};

use super::*;
use crate::blast::MAX_PUSH_SPEED;
use crate::load_tests::{
    anchored_part, crate_on, fracture, part, project, run, set, standing, v, y,
};

/// A 12 × 8 × 1 anchored brick wall on the floor with 48 Progressive
/// pieces and no LoadStrength.
fn wall(name: &str) -> (World, Physics, InstanceId) {
    let folder = project(name);
    let mut world = World::new();
    anchored_part(&mut world, "Floor", v(0.0, -0.5, 0.0), v(80.0, 1.0, 80.0));
    let wall = anchored_part(&mut world, "Wall", v(0.0, 4.0, 0.0), v(12.0, 8.0, 1.0));
    set(
        &mut world,
        wall,
        "Material",
        Value::Material(Material::Brick),
    );
    let assets = Assets::new(&folder);
    let fracture = fracture(&mut world, &assets, &folder, wall, 48.0, "Progressive", 0.0);
    set(&mut world, fracture, "Strength", Value::Number(200.0));
    let mut physics = Physics::with_assets(assets);
    run(&mut physics, &mut world, 0.1);
    (world, physics, fracture)
}

const FORCE: f32 = 20_000.0;

fn velocity(world: &World, id: InstanceId) -> Vec3 {
    world
        .get(id)
        .unwrap()
        .property("AssemblyLinearVelocity")
        .and_then(Value::as_vector3)
        .map_or(Vec3::ZERO, to_vec3)
}

fn position(world: &World, id: InstanceId) -> Vec3 {
    world
        .get(id)
        .unwrap()
        .property("Position")
        .and_then(Value::as_vector3)
        .map_or(Vec3::ZERO, to_vec3)
}

#[test]
fn a_blast_breaks_the_wall_near_it_and_throws_the_pieces_away() {
    let (mut world, mut physics, fracture) = wall("blast-wall");
    // In front of the wall's left half, reaching about half of it.
    let point = Vec3::new(-2.0, 4.0, -2.0);
    assert_eq!(physics.blast(&mut world, to_vector3(point), 4.5, FORCE), 1);
    assert_eq!(physics.take_shattered(), vec![fracture]);
    let ids: Vec<InstanceId> = physics.progressive[&fracture]
        .piece_ids()
        .into_iter()
        .flatten()
        .collect();
    let before: Vec<Vec3> = ids.iter().map(|&id| position(&world, id)).collect();
    run(&mut physics, &mut world, 0.5);
    let state = &physics.progressive[&fracture];
    let left = standing(&physics, fracture);
    assert!(left > 12 && left < 48, "{left} pieces stand");
    // Only what it reached was let go, and most of that flew away from
    // it, out the back of the wall.
    let mut thrown = 0;
    let mut away = 0;
    for ((id, standing), at) in ids.iter().zip(state.standing()).zip(&before) {
        if standing {
            continue;
        }
        assert!(
            at.distance(point) < 4.5 + 2.0,
            "a piece at {at:?} was let go"
        );
        thrown += 1;
        if !world.contains(*id) {
            continue;
        }
        let now = position(&world, *id);
        if (now - *at).dot(*at - point) > 0.5 && now.z > 0.5 {
            away += 1;
        }
    }
    assert!(
        thrown > 0 && away * 2 > thrown,
        "{away} of {thrown} flew away"
    );
}

#[test]
fn a_blast_that_holes_a_wall_throws_the_bricks_it_lets_go() {
    // The destruction sample's bomb, on the ground 2 units in front of the
    // wall: a hole, not the whole wall.
    let (mut world, mut physics, fracture) = wall("blast-hole");
    let point = Vec3::new(0.0, 0.5, -2.5);
    physics.blast(&mut world, to_vector3(point), 5.0, 8000.0);
    let state = &physics.progressive[&fracture];
    let mut speeds = Vec::new();
    for (id, standing) in state.piece_ids().into_iter().zip(state.standing()) {
        if let (Some(id), false) = (id, standing) {
            speeds.push(velocity(&world, id).length());
        }
    }
    assert!(!speeds.is_empty());
    let mut sorted = speeds.clone();
    sorted.sort_by(f32::total_cmp);
    let middling = sorted[sorted.len() / 2];
    // Thrown by what they weigh and the face they show, not by the whole
    // wall's weight (before: half of them under 11 units a second, which
    // read as a crack), and never faster than a loose body is pushed.
    assert!(middling > 20.0, "{speeds:?}");
    assert!(
        speeds.iter().all(|&speed| speed <= MAX_PUSH_SPEED + 1e-3),
        "{speeds:?}"
    );
}

#[test]
fn a_blast_shatters_glass_in_reach_but_not_beyond() {
    let folder = project("blast-glass");
    let mut world = World::new();
    anchored_part(&mut world, "Floor", v(0.0, -0.5, 0.0), v(80.0, 1.0, 80.0));
    let assets = Assets::new(&folder);
    let pane = |world: &mut World, x: f32| {
        let pane = anchored_part(world, "Pane", v(x, 2.0, 0.0), v(4.0, 3.0, 0.2));
        set(world, pane, "Material", Value::Material(Material::Glass));
        let fracture = fracture(world, &assets, &folder, pane, 8.0, "Shatter", 0.0);
        (pane, fracture)
    };
    let (near, near_fracture) = pane(&mut world, 3.0);
    let (far, _) = pane(&mut world, 20.0);
    let mut physics = Physics::with_assets(assets);
    run(&mut physics, &mut world, 0.1);
    assert_eq!(physics.blast(&mut world, v(0.0, 2.0, 0.0), 8.0, 2000.0), 1);
    assert_eq!(physics.take_shattered(), vec![near_fracture]);
    assert_eq!(world.get(near).unwrap().parent(), None);
    assert_eq!(world.get(far).unwrap().parent(), Some(world.workspace()));
}

#[test]
fn a_blast_pushes_loose_things_away_and_leaves_far_ones() {
    let folder = project("blast-push");
    let mut world = World::new();
    anchored_part(&mut world, "Floor", v(0.0, -0.5, 0.0), v(80.0, 1.0, 80.0));
    let near = crate_on(&mut world, v(3.0, 1.0, 0.0), 2.0, Material::Wood);
    let far = crate_on(&mut world, v(-15.0, 1.0, 0.0), 2.0, Material::Wood);
    let mut physics = Physics::with_assets(Assets::new(&folder));
    run(&mut physics, &mut world, 0.5);
    assert_eq!(physics.blast(&mut world, v(0.0, 0.5, 0.0), 6.0, 500.0), 0);
    run(&mut physics, &mut world, 0.2);
    let thrown = velocity(&world, near);
    assert!(thrown.x > 1.0, "the near crate moves at {thrown:?}");
    assert!(velocity(&world, far).length() < 0.1);
    assert!(y(&world, far) < 1.1);
    let _ = part;
}

#[test]
fn a_blast_with_no_reach_or_force_does_nothing() {
    let (mut world, mut physics, fracture) = wall("blast-none");
    assert_eq!(physics.blast(&mut world, v(0.0, 2.0, -1.0), 0.0, 3000.0), 0);
    assert_eq!(physics.blast(&mut world, v(0.0, 2.0, -1.0), 4.0, 0.0), 0);
    assert_eq!(
        physics.blast(&mut world, v(0.0, 2.0, -1.0), f32::NAN, 3000.0),
        0
    );
    assert!(physics.take_shattered().is_empty());
    assert!(!physics.progressive.contains_key(&fracture));
}

/// A 9 × 1 × 3 roof on two 1 × 6 × 1 brick posts, every part a
/// Progressive Fracture (posts 12 pieces, roof 12), on the floor.
fn shed(name: &str) -> (World, Physics, [InstanceId; 3]) {
    let folder = project(name);
    let mut world = World::new();
    anchored_part(&mut world, "Floor", v(0.0, -0.5, 0.0), v(80.0, 1.0, 80.0));
    let left = anchored_part(&mut world, "Left", v(-4.0, 3.0, 0.0), v(1.0, 6.0, 1.0));
    let right = anchored_part(&mut world, "Right", v(4.0, 3.0, 0.0), v(1.0, 6.0, 1.0));
    let roof = anchored_part(&mut world, "Roof", v(0.0, 6.5, 0.0), v(9.0, 1.0, 3.0));
    let assets = Assets::new(&folder);
    let mut fractures = [left, right, roof].map(|part| {
        set(
            &mut world,
            part,
            "Material",
            Value::Material(Material::Brick),
        );
        part
    });
    for (slot, part) in fractures.iter_mut().zip([left, right, roof]) {
        *slot = fracture(&mut world, &assets, &folder, part, 12.0, "Progressive", 0.0);
        set(&mut world, *slot, "Strength", Value::Number(200.0));
    }
    let mut physics = Physics::with_assets(assets);
    run(&mut physics, &mut world, 0.1);
    (world, physics, fractures)
}

/// The middle height of what's left of a Fracture: its part, or its
/// pieces still in the game.
fn height_of(world: &World, physics: &Physics, fracture: InstanceId) -> f32 {
    match physics.progressive.get(&fracture) {
        Some(state) if state.is_split() => {
            let ids: Vec<InstanceId> = state.piece_ids().into_iter().flatten().collect();
            ids.iter().map(|&id| position(world, id).y).sum::<f32>() / ids.len().max(1) as f32
        }
        _ => {
            let part = world.get(fracture).unwrap().parent().unwrap();
            position(world, part).y
        }
    }
}

/// What rested on what a blast broke away falls: a blast low between a
/// shed's posts, out of the roof's reach, takes the posts out, and the
/// roof that rested on them comes down (it hung in the air before
/// 2026-12-20). A blast that leaves the posts standing leaves the roof.
#[test]
fn a_roof_falls_when_a_blast_takes_out_the_posts_it_rests_on() {
    let (mut world, mut physics, [left, right, roof]) = shed("blast-shed");
    let low = Vec3::new(0.0, 1.0, -1.5);
    // Out of the roof's reach: its nearest point is 5.2 units off.
    assert!(physics.blast(&mut world, to_vector3(low), 4.8, 200_000.0) >= 2);
    run(&mut physics, &mut world, 1.5);
    for post in [left, right] {
        assert_eq!(standing(&physics, post), 0, "a post still stands");
    }
    assert_eq!(standing(&physics, roof), 0, "the roof's pieces still hang");
    let fallen = height_of(&world, &physics, roof);
    assert!(fallen < 3.0, "the roof came down to {fallen}");

    // A small blast far from the posts breaks nothing they hold.
    let (mut world, mut physics, [_, _, roof]) = shed("blast-shed-small");
    physics.blast(
        &mut world,
        to_vector3(Vec3::new(0.0, 1.0, -1.5)),
        1.5,
        2_000.0,
    );
    run(&mut physics, &mut world, 1.0);
    let kept = height_of(&world, &physics, roof);
    assert!((kept - 6.5).abs() < 0.05, "the roof stayed at {kept}");
}
