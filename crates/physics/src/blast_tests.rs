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

/// What's left must balance on what still holds it (2026-12-22): a blast
/// at one post's foot takes that post out, and the roof, its middle far
/// past the post left, tips off it and comes down. Before, any support
/// left held all of it up: on the showcase's Desert shed a corner of wall
/// held the whole roof.
#[test]
fn a_roof_left_on_one_post_tips_off_it() {
    let (mut world, mut physics, [left, right, roof]) = shed("blast-shed-one-post");
    let foot = Vec3::new(-4.0, 1.0, -1.5);
    // Out of the roof's reach (5 units off) and the other post's (7.6).
    physics.blast(&mut world, to_vector3(foot), 3.0, 200_000.0);
    run(&mut physics, &mut world, 2.0);
    assert_eq!(
        standing(&physics, left),
        0,
        "the post blown out still stands"
    );
    assert!(standing(&physics, right) > 0, "the other post fell too");
    assert_eq!(standing(&physics, roof), 0, "the roof's pieces still hang");
    let fallen = height_of(&world, &physics, roof);
    assert!(fallen < 5.0, "the roof only came down to {fallen}");
}

/// A roof left on three of its four posts balances on them: a blast at
/// one post's foot takes that post out and the roof stays up.
#[test]
fn a_roof_left_on_three_posts_of_four_stays_up() {
    let folder = project("blast-four-posts");
    let mut world = World::new();
    anchored_part(&mut world, "Floor", v(0.0, -0.5, 0.0), v(80.0, 1.0, 80.0));
    let assets = Assets::new(&folder);
    let mut posts = Vec::new();
    for (x, z) in [(-3.5, -3.5), (3.5, -3.5), (3.5, 3.5), (-3.5, 3.5)] {
        let post = anchored_part(&mut world, "Post", v(x, 3.0, z), v(1.0, 6.0, 1.0));
        set(
            &mut world,
            post,
            "Material",
            Value::Material(Material::Brick),
        );
        let made = fracture(&mut world, &assets, &folder, post, 12.0, "Progressive", 0.0);
        set(&mut world, made, "Strength", Value::Number(200.0));
        posts.push(made);
    }
    let roof = anchored_part(&mut world, "Roof", v(0.0, 6.5, 0.0), v(9.0, 1.0, 9.0));
    set(
        &mut world,
        roof,
        "Material",
        Value::Material(Material::Brick),
    );
    let roof = fracture(&mut world, &assets, &folder, roof, 16.0, "Progressive", 0.0);
    set(&mut world, roof, "Strength", Value::Number(200.0));
    let mut physics = Physics::with_assets(assets);
    run(&mut physics, &mut world, 0.1);
    // Out of the roof's reach (5 units off) and the other posts' (7.6).
    physics.blast(
        &mut world,
        to_vector3(Vec3::new(-5.0, 1.0, -5.0)),
        3.0,
        200_000.0,
    );
    run(&mut physics, &mut world, 2.0);
    assert_eq!(
        standing(&physics, posts[0]),
        0,
        "the post blown out still stands"
    );
    for &post in &posts[1..] {
        assert!(standing(&physics, post) > 0, "another post fell too");
    }
    let kept = height_of(&world, &physics, roof);
    assert!((kept - 6.5).abs() < 0.05, "the roof came down to {kept}");
}

/// The showcase's Desert shed (round 5 shoot `desert_c.py --shed`): a 7 ×
/// 6 plank shed on its floor, walls 6.5 high and 0.35 thick, a door shut
/// in a gap with a lintel over it and a metal roof laid 0.1 over the
/// walls, every part made breakable by its Material as Make Breakable
/// does. The parts by name.
fn plank_shed(name: &str) -> (World, Physics, Vec<(&'static str, InstanceId, InstanceId)>) {
    plank_shed_cut(name, 0)
}

/// [`plank_shed`] with its parts cut from seeds `seeds` on.
fn plank_shed_cut(
    name: &str,
    seeds: u32,
) -> (World, Physics, Vec<(&'static str, InstanceId, InstanceId)>) {
    let folder = project(name);
    let mut world = World::new();
    anchored_part(
        &mut world,
        "Ground",
        v(0.0, -0.5, 0.0),
        v(120.0, 1.0, 120.0),
    );
    let (w, d, h, t) = (7.0f32, 6.0f32, 6.5f32, 0.35f32);
    let door = 2.6f32;
    let side = (w - door) / 2.0;
    let wall_y = h / 2.0 + 0.4;
    let parts: Vec<(&'static str, Vector3, Vector3, Material)> = vec![
        (
            "Floor",
            v(0.0, 0.2, 0.0),
            v(w, 0.4, d),
            Material::WoodPlanks,
        ),
        (
            "Back",
            v(0.0, wall_y, -d / 2.0 + t / 2.0),
            v(w, h, t),
            Material::WoodPlanks,
        ),
        (
            "Left",
            v(-w / 2.0 + t / 2.0, wall_y, 0.0),
            v(t, h, d - 2.0 * t),
            Material::WoodPlanks,
        ),
        (
            "Right",
            v(w / 2.0 - t / 2.0, wall_y, 0.0),
            v(t, h, d - 2.0 * t),
            Material::WoodPlanks,
        ),
        (
            "FrontLeft",
            v(-w / 2.0 + side / 2.0, wall_y, d / 2.0 - t / 2.0),
            v(side, h, t),
            Material::WoodPlanks,
        ),
        (
            "FrontRight",
            v(w / 2.0 - side / 2.0, wall_y, d / 2.0 - t / 2.0),
            v(side, h, t),
            Material::WoodPlanks,
        ),
        (
            "Lintel",
            v(0.0, h - 0.5 + 0.4, d / 2.0 - t / 2.0),
            v(door, 1.0, t),
            Material::WoodPlanks,
        ),
        // As the showcase's shoot script lays it: 0.1 over the walls.
        (
            "Roof",
            v(0.0, h + 0.4 + 0.25, 0.2),
            v(w + 0.8, 0.3, d + 1.0),
            Material::Metal,
        ),
        // Shut, a hair under the lintel; made breakable with the rest, as
        // Make Breakable on the shed's Model does.
        (
            "Door",
            v(0.0, (h - 1.0) / 2.0 + 0.4, d / 2.0 - t / 2.0),
            v(door - 0.1, h - 1.05, t * 0.8),
            Material::WoodPlanks,
        ),
    ];
    let assets = Assets::new(&folder);
    let mut made = Vec::new();
    for (seed, (name, at, size, material)) in parts.into_iter().enumerate() {
        let id = anchored_part(&mut world, name, at, size);
        set(&mut world, id, "Material", Value::Material(material));
        let fracture = world.create(axcenity_core::ClassName::Fracture).unwrap();
        for (property, value) in
            axcenity_core::breakable::properties(material, size, None, seeds + seed as u32)
        {
            set(&mut world, fracture, property, value);
        }
        world.set_parent(fracture, Some(id)).unwrap();
        let path = axcenity_mesh_edit::generate(&world, &assets, &folder, fracture).unwrap();
        set(&mut world, fracture, "PiecesId", Value::String(path));
        made.push((name, id, fracture));
    }
    let mut physics = Physics::with_assets(assets);
    run(&mut physics, &mut world, 0.1);
    (world, physics, made)
}

/// The showcase's last re-shoot of the shed (2026-12-21, the Desert shoot
/// copy run headless): the roof still hung, in nine pieces, over nothing.
/// Its pieces were cut while it lay 0.1 over the walls, so the maker made
/// every lowest piece a support (all nine of a flat roof), and the shoot
/// then laid it flush on the walls. Seven rested on the walls and went
/// with them; the two in the middle rested on nothing and held for good.
#[test]
fn a_roof_cut_over_its_walls_and_then_laid_on_them_falls() {
    let standing = |physics: &Physics, fracture: InstanceId| {
        physics
            .progressive
            .get(&fracture)
            .map_or(0, |s| s.standing().iter().filter(|&&s| s).count())
    };
    let mut checked = 0;
    for cut in 0..4u32 {
        let (mut world, mut physics, parts) =
            plank_shed_cut(&format!("blast-shed-laid-{cut}"), cut * 10);
        let (_, roof, fracture) = *parts.iter().find(|p| p.0 == "Roof").unwrap();
        let at = world
            .get(roof)
            .and_then(|r| r.property("Position"))
            .and_then(Value::as_vector3)
            .unwrap();
        set(
            &mut world,
            roof,
            "Position",
            Value::Vector3(v(at.x, at.y - 0.1, at.z)),
        );
        physics.progressive.remove(&fracture);
        run(&mut physics, &mut world, 0.1);
        physics.blast(
            &mut world,
            to_vector3(Vec3::new(0.0, 1.5, 0.0)),
            4.0,
            8_000.0,
        );
        run(&mut physics, &mut world, 2.0);
        let walls: usize = parts
            .iter()
            .filter(|(name, ..)| !matches!(*name, "Roof" | "Floor"))
            .map(|(_, _, fracture)| standing(&physics, *fracture))
            .sum();
        if walls > 0 {
            continue;
        }
        checked += 1;
        assert_eq!(standing(&physics, fracture), 0, "cut {cut}: the roof hangs");
    }
    assert!(checked >= 3, "only {checked} cuts blew every wall out");
}

/// The showcase's re-shoot of the shed fix (2026-12-21): the roof still
/// hung after the blast. Its walls' pieces past `MaxReleasesPerStep` went
/// in the steps after the blast, still anchored when the roof was looked
/// under, and it wasn't looked under again. With a small budget, most of
/// the walls go late, and the roof comes down after them all the same.
#[test]
fn a_roof_falls_on_walls_whose_pieces_go_after_the_blast() {
    for budget in [4.0, 1.0] {
        let (mut world, mut physics, parts) = plank_shed(&format!("blast-shed-budget-{budget}"));
        for (name, _, fracture) in &parts {
            if *name != "Roof" {
                set(
                    &mut world,
                    *fracture,
                    "MaxReleasesPerStep",
                    Value::Number(budget),
                );
            }
        }
        let roof = parts.iter().find(|p| p.0 == "Roof").unwrap().2;
        physics.blast(
            &mut world,
            to_vector3(Vec3::new(0.0, 1.5, 0.0)),
            4.0,
            8_000.0,
        );
        assert!(
            physics.progressive.values().any(|p| p.is_waiting()),
            "pieces wait for the budget"
        );
        run(&mut physics, &mut world, 3.0);
        let state = physics.progressive.get(&roof).expect("the roof broke");
        assert!(
            state.standing().iter().all(|&s| !s),
            "budget {budget}: the roof hangs"
        );
        // Where most of the roof lies (the middle piece: one may slip
        // through the ground).
        let mut heights: Vec<f32> = state
            .piece_ids()
            .into_iter()
            .flatten()
            .map(|id| position(&world, id).y)
            .collect();
        heights.sort_by(f32::total_cmp);
        let middle = heights[heights.len() / 2];
        assert!(
            middle < 2.0,
            "budget {budget}: the roof came down to {middle}"
        );
    }
}

/// The showcase's re-shoot (2026-12-20, after the posts-and-roof fix): a
/// blast in the Desert shed blew its walls out, and its roof and the
/// lintel over the door still hung over the gap. The lintel had nothing
/// under it, so it had no supports for the blast to take away, and it and
/// the roof lying on it held each other up. A small blast at one wall's
/// foot leaves the roof on the rest.
#[test]
fn a_blast_in_a_plank_shed_brings_its_roof_and_lintel_down() {
    let standing_of = |physics: &Physics, fracture: InstanceId| {
        physics
            .progressive
            .get(&fracture)
            .map_or(usize::MAX, |s| s.standing().iter().filter(|&&s| s).count())
    };
    let find = |parts: &[(&str, InstanceId, InstanceId)], name: &str| {
        parts
            .iter()
            .find(|(n, ..)| *n == name)
            .map(|p| p.2)
            .unwrap()
    };
    let (mut world, mut physics, parts) = plank_shed("blast-plank-shed");
    physics.blast(
        &mut world,
        to_vector3(Vec3::new(0.0, 1.5, 0.0)),
        4.0,
        8_000.0,
    );
    run(&mut physics, &mut world, 2.0);
    for wall in ["Back", "Left", "Right", "FrontLeft", "FrontRight"] {
        assert_eq!(
            standing_of(&physics, find(&parts, wall)),
            0,
            "{wall} stands"
        );
    }
    assert_eq!(
        standing_of(&physics, find(&parts, "Lintel")),
        0,
        "the lintel hangs"
    );
    assert_eq!(
        standing_of(&physics, find(&parts, "Roof")),
        0,
        "the roof hangs"
    );
    let fallen = height_of(&world, &physics, find(&parts, "Roof"));
    assert!(fallen < 4.0, "the roof came down to {fallen}");

    let (mut world, mut physics, parts) = plank_shed("blast-plank-shed-small");
    physics.blast(
        &mut world,
        to_vector3(Vec3::new(0.0, 0.8, -2.4)),
        1.5,
        3_000.0,
    );
    run(&mut physics, &mut world, 2.0);
    let roof = find(&parts, "Roof");
    let all = physics
        .progressive
        .get(&roof)
        .map_or(9, |s| s.standing().len());
    assert_eq!(
        standing_of(&physics, roof),
        all,
        "the roof stays on the walls"
    );
    let kept = height_of(&world, &physics, roof);
    assert!((kept - 7.15).abs() < 0.05, "the roof stayed at {kept}");
}

/// The showcase's re-shoot of the shed fix (2026-12-21, on the PC): the
/// roof still hung whole after the blast. The shoot lays it 0.1 over the
/// walls, past where the pieces' maker counts a touch, so it rested on
/// its lowest pieces, in the air, and the blast only took away the ones
/// a ball round each reached the walls from (how far depended on the
/// cut). And with the door under the lintel blown away, the lintel and
/// the wall's top beside it held each other up. However the shed is cut,
/// once its walls are gone the roof comes down.
#[test]
fn a_roof_laid_over_its_walls_falls_however_the_shed_is_cut() {
    let standing = |physics: &Physics, fracture: InstanceId| {
        physics
            .progressive
            .get(&fracture)
            .map_or(0, |s| s.standing().iter().filter(|&&s| s).count())
    };
    let mut checked = 0;
    for cut in 0..12u32 {
        let (mut world, mut physics, parts) =
            plank_shed_cut(&format!("blast-shed-cut-{cut}"), cut * 10);
        physics.blast(
            &mut world,
            to_vector3(Vec3::new(0.0, 1.5, 0.0)),
            4.0,
            8_000.0,
        );
        run(&mut physics, &mut world, 2.0);
        let walls: usize = parts
            .iter()
            .filter(|(name, ..)| !matches!(*name, "Roof" | "Floor"))
            .map(|(_, _, fracture)| standing(&physics, *fracture))
            .sum();
        // A corner of wall left on the floor doesn't hold it up: the
        // roof tips off it (until 2026-12-22 it held the whole roof).
        if walls == 0 {
            checked += 1;
        }
        let roof = parts.iter().find(|p| p.0 == "Roof").unwrap().2;
        assert_eq!(
            standing(&physics, roof),
            0,
            "cut {cut}: the roof hangs ({walls} wall pieces stand)"
        );
    }
    assert!(checked >= 10, "only {checked} cuts blew every wall out");
}
