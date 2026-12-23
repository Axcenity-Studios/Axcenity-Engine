//! Advanced physics AP3b: Progressive Fractures break a little at a time.

use std::path::PathBuf;

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector3, World};

use super::*;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn v(x: f32, y: f32, z: f32) -> Vector3 {
    Vector3::new(x, y, z)
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vec3 {
    to_vec3(
        world
            .get(id)
            .unwrap()
            .property(name)
            .and_then(Value::as_vector3)
            .unwrap(),
    )
}

fn anchored(world: &World, id: InstanceId) -> bool {
    world.get(id).unwrap().property("Anchored") == Some(&Value::Bool(true))
}

fn part(world: &mut World, name: &str, position: Vector3, size: Vector3) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_name(id, name).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    set(world, id, "Position", Value::Vector3(position));
    set(world, id, "Size", Value::Vector3(size));
    id
}

fn project(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-physics-progressive-{name}-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// A world with an anchored floor and a 12×8×1 wall standing on it at the
/// origin (anchored or not), with `pieces` pieces generated in its
/// Progressive Fracture.
fn wall(name: &str, pieces: f64, anchored: bool) -> (World, Physics, InstanceId, InstanceId) {
    let folder = project(name);
    let mut world = World::new();
    let floor = part(&mut world, "Floor", v(0.0, -0.5, 0.0), v(80.0, 1.0, 80.0));
    set(&mut world, floor, "Anchored", Value::Bool(true));
    let wall = part(&mut world, "Wall", v(0.0, 4.0, 0.0), v(12.0, 8.0, 1.0));
    set(&mut world, wall, "Anchored", Value::Bool(anchored));
    let fracture = world.create(ClassName::Fracture).unwrap();
    world.set_parent(fracture, Some(wall)).unwrap();
    set(&mut world, fracture, "Pieces", Value::Number(pieces));
    set(&mut world, fracture, "Seed", Value::Number(5.0));
    set(
        &mut world,
        fracture,
        "DamageMode",
        Value::EnumItem(EnumItem {
            enum_name: "FractureDamageMode".to_owned(),
            item: "Progressive".to_owned(),
        }),
    );
    let assets = Assets::new(&folder);
    let path = axcenity_mesh_edit::generate(&world, &assets, &folder, fracture).unwrap();
    set(&mut world, fracture, "PiecesId", Value::String(path));
    let physics = Physics::with_assets(assets);
    (world, physics, wall, fracture)
}

fn run(physics: &mut Physics, world: &mut World, seconds: f64) {
    for _ in 0..(seconds * 60.0).round() as u32 {
        physics.step(world, 1.0 / 60.0);
    }
}

/// The pieces of the Fracture's state, by piece, once broken.
fn pieces(physics: &Physics, fracture: InstanceId) -> Vec<Option<InstanceId>> {
    physics.progressive[&fracture].piece_ids()
}

#[test]
fn a_weak_hit_only_adds_damage() {
    let (mut world, mut physics, wall, fracture) = wall("weak", 48.0, true);
    run(&mut physics, &mut world, 0.1);
    assert!(physics.damage(&mut world, fracture, v(0.0, 4.0, 0.5), 20.0));
    assert_eq!(world.get(wall).unwrap().parent(), Some(world.workspace()));
    assert!(physics.take_shattered().is_empty());
    let damage = physics.progressive[&fracture].damage();
    assert!(damage.iter().any(|&d| d > 0.0));
    assert!(damage.iter().all(|&d| d < 20.0 + 1e-3));
    assert!(pieces(&physics, fracture).is_empty());
}

#[test]
fn a_hard_hit_lets_go_only_the_pieces_near_it() {
    let (mut world, mut physics, wall, fracture) = wall("local", 48.0, true);
    run(&mut physics, &mut world, 0.1);
    let point = Vec3::new(-3.0, 5.0, 0.5);
    assert!(physics.damage(&mut world, fracture, to_vector3(point), 900.0));
    assert_eq!(physics.take_shattered(), vec![fracture]);
    assert_eq!(world.get(wall).unwrap().parent(), None);
    let state = &physics.progressive[&fracture];
    let reach = 2.0 * state.radius_for_tests();
    let ids = pieces(&physics, fracture);
    assert_eq!(ids.len(), 48);
    let mut let_go = 0;
    for id in ids.iter().map(|id| id.unwrap()) {
        let center = vector(&world, id, "Position");
        if !anchored(&world, id) {
            let_go += 1;
            assert!(
                center.distance(point) < 2.0 * reach,
                "a piece {} away was let go",
                center.distance(point)
            );
        } else {
            assert_eq!(
                world.get(id).unwrap().property("AssemblyLinearVelocity"),
                Some(&Value::Vector3(v(0.0, 0.0, 0.0)))
            );
        }
    }
    assert!(let_go > 0 && let_go < 24, "{let_go} pieces let go");

    // They fall; the rest stays where it was.
    let before: Vec<(InstanceId, Vec3)> = ids
        .iter()
        .map(|id| (id.unwrap(), vector(&world, id.unwrap(), "Position")))
        .collect();
    run(&mut physics, &mut world, 0.5);
    for (id, at) in before {
        if !world.contains(id) {
            continue;
        }
        let now = vector(&world, id, "Position");
        if anchored(&world, id) {
            assert_eq!(now, at);
        }
    }
}

#[test]
fn taking_its_supports_away_drops_the_rest_as_one_welded_piece() {
    let (mut world, mut physics, _, fracture) = wall("supports", 48.0, true);
    run(&mut physics, &mut world, 0.1);
    // A corner knocked off breaks the wall into its pieces.
    physics.damage(&mut world, fracture, v(6.0, 8.0, 0.5), 900.0);
    run(&mut physics, &mut world, 2.0 / 60.0);
    let supports = physics.progressive[&fracture].supports().to_vec();
    let ids: Vec<InstanceId> = pieces(&physics, fracture)
        .into_iter()
        .map(Option::unwrap)
        .collect();
    let standing: Vec<InstanceId> = ids
        .iter()
        .copied()
        .filter(|&id| anchored(&world, id))
        .collect();
    assert!(standing.len() > 30);
    for (index, &id) in ids.iter().enumerate() {
        if supports[index] {
            assert!(anchored(&world, id), "support Piece{}", index + 1);
        }
    }
    // Something takes the bottom away (a script here).
    for (index, &id) in ids.iter().enumerate() {
        if supports[index] {
            world.destroy(id).unwrap();
        }
    }
    let rest: Vec<InstanceId> = standing
        .into_iter()
        .filter(|&id| world.contains(id))
        .collect();
    let start: Vec<Vec3> = rest
        .iter()
        .map(|&id| vector(&world, id, "Position"))
        .collect();
    run(&mut physics, &mut world, 2.0 / 60.0);
    // What stood is let go as one welded body, not loose pieces.
    assert!(rest.iter().all(|&id| !anchored(&world, id)));
    let welds = assembly::welds(&world);
    let groups = assembly::group(&rest, &welds);
    assert_eq!(groups.len(), 1, "one body");
    assert_eq!(
        welds
            .iter()
            .filter(|(a, b)| rest.contains(a) && rest.contains(b))
            .count(),
        rest.len() - 1
    );
    run(&mut physics, &mut world, 0.4);
    let end: Vec<Vec3> = rest
        .iter()
        .map(|&id| vector(&world, id, "Position"))
        .collect();
    assert!(
        end[0].y < start[0].y - 0.3,
        "it fell: {} -> {}",
        start[0],
        end[0]
    );
    for i in 1..rest.len() {
        let (was, is) = (start[i] - start[0], end[i] - end[0]);
        assert!(
            (was.length() - is.length()).abs() < 1e-2,
            "pieces of one body stay apart as they were"
        );
    }
}

#[test]
fn no_more_than_max_releases_per_step_are_let_go() {
    let (mut world, mut physics, _, fracture) = wall("budget", 48.0, true);
    set(
        &mut world,
        fracture,
        "MaxReleasesPerStep",
        Value::Number(4.0),
    );
    set(&mut world, fracture, "Strength", Value::Number(1.0));
    run(&mut physics, &mut world, 0.1);
    // Every piece far past its Strength: each is its own group.
    for x in [-5.0, -2.5, 0.0, 2.5, 5.0] {
        for y in [1.0, 4.0, 7.0] {
            physics.damage(&mut world, fracture, v(x, y, 0.0), 1e6);
        }
    }
    let let_go = |world: &World, physics: &Physics| {
        pieces(physics, fracture)
            .into_iter()
            .flatten()
            .filter(|&id| !anchored(world, id))
            .count()
    };
    assert_eq!(let_go(&world, &physics), 4);
    run(&mut physics, &mut world, 1.0 / 60.0);
    assert_eq!(let_go(&world, &physics), 8);
    run(&mut physics, &mut world, 1.0);
    // Supports past their Strength go too.
    assert_eq!(let_go(&world, &physics), 48);
}

#[test]
fn let_go_pieces_fade_out_and_the_oldest_go_past_max_active_pieces() {
    let (mut world, mut physics, _, fracture) = wall("debris", 48.0, true);
    set(&mut world, fracture, "DebrisLifetime", Value::Number(0.5));
    set(&mut world, fracture, "MaxActivePieces", Value::Number(3.0));
    set(&mut world, fracture, "Strength", Value::Number(1.0));
    run(&mut physics, &mut world, 0.1);
    physics.damage(&mut world, fracture, v(0.0, 7.0, 0.0), 1e6);
    run(&mut physics, &mut world, 1.0 / 60.0);
    let alive = |world: &World, physics: &Physics| {
        pieces(physics, fracture)
            .into_iter()
            .flatten()
            .filter(|&id| world.contains(id) && !anchored(world, id))
            .count()
    };
    assert!(alive(&world, &physics) <= 3);
    run(&mut physics, &mut world, 2.0);
    // Everything let go is gone; the supports stay.
    assert_eq!(alive(&world, &physics), 0);
    assert!(
        pieces(&physics, fracture)
            .into_iter()
            .flatten()
            .any(|id| world.contains(id) && anchored(&world, id))
    );
}

#[test]
fn a_loose_part_keeps_its_largest_group() {
    let (mut world, _, wall, fracture) = wall("loose", 24.0, false);
    set(&mut world, wall, "Size", Value::Vector3(v(4.0, 4.0, 4.0)));
    set(
        &mut world,
        wall,
        "Position",
        Value::Vector3(v(0.0, 2.0, 0.0)),
    );
    let folder = project("loose-again");
    let assets = Assets::new(&folder);
    let path = axcenity_mesh_edit::generate(&world, &assets, &folder, fracture).unwrap();
    set(&mut world, fracture, "PiecesId", Value::String(path));
    let mut physics = Physics::with_assets(assets);
    run(&mut physics, &mut world, 0.2);
    assert!(physics.damage(&mut world, fracture, v(2.0, 3.5, 0.0), 400.0));
    let ids: Vec<InstanceId> = pieces(&physics, fracture).into_iter().flatten().collect();
    assert_eq!(ids.len(), 24);
    assert!(ids.iter().all(|&id| !anchored(&world, id)));
    // A corner came off; the rest is one welded body.
    let welds = assembly::welds(&world);
    let groups = assembly::group(&ids, &welds);
    assert!(groups.len() > 1);
    assert!(groups.iter().map(Vec::len).max().unwrap() > 12);
    // It lasts: only what broke off ages away.
    set(&mut world, fracture, "DebrisLifetime", Value::Number(5.0));
    run(&mut physics, &mut world, 6.5);
    let left: Vec<InstanceId> = ids
        .iter()
        .copied()
        .filter(|&id| world.contains(id))
        .collect();
    assert_eq!(left.len(), groups.iter().map(Vec::len).max().unwrap());
}

#[test]
fn a_thrown_ball_breaks_a_progressive_wall_and_bounces_off() {
    let (mut world, mut physics, wall, fracture) = wall("thrown", 48.0, true);
    let ball = part(&mut world, "Ball", v(0.0, 5.0, 6.0), v(2.0, 2.0, 2.0));
    set(
        &mut world,
        ball,
        "Shape",
        Value::PartType(axcenity_core::PartType::Ball),
    );
    set(
        &mut world,
        ball,
        "AssemblyLinearVelocity",
        Value::Vector3(v(0.0, 0.0, -120.0)),
    );
    run(&mut physics, &mut world, 0.5);
    assert_eq!(physics.take_shattered(), vec![fracture]);
    assert_eq!(world.get(wall).unwrap().parent(), None);
    let ids: Vec<InstanceId> = pieces(&physics, fracture).into_iter().flatten().collect();
    let still = ids.iter().filter(|&&id| anchored(&world, id)).count();
    assert!(still > 24, "most of the wall stands: {still} of 48");
    assert!(still < 48, "something broke off");
}

#[test]
fn breaking_is_the_same_every_time() {
    let outcome = || {
        let (mut world, mut physics, _, fracture) = wall("same", 48.0, true);
        run(&mut physics, &mut world, 0.1);
        physics.damage(&mut world, fracture, v(-3.0, 5.0, 0.5), 900.0);
        physics.damage(&mut world, fracture, v(2.0, 2.0, 0.5), 700.0);
        run(&mut physics, &mut world, 0.5);
        pieces(&physics, fracture)
            .into_iter()
            .map(|id| {
                id.filter(|&id| world.contains(id))
                    .map(|id| (anchored(&world, id), vector(&world, id, "Position")))
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(outcome(), outcome());
}

#[test]
fn damage_does_nothing_to_a_shatter_fracture_and_shatter_lets_everything_go() {
    let (mut world, mut physics, _, fracture) = wall("modes", 24.0, true);
    set(
        &mut world,
        fracture,
        "DamageMode",
        Value::EnumItem(EnumItem {
            enum_name: "FractureDamageMode".to_owned(),
            item: "Shatter".to_owned(),
        }),
    );
    assert!(!physics.damage(&mut world, fracture, v(0.0, 4.0, 0.5), 1e6));

    let (mut world, mut physics, wall, fracture) = wall("shatter-all", 24.0, true);
    run(&mut physics, &mut world, 0.1);
    assert!(physics.shatter(&mut world, fracture, None, 0.0));
    assert_eq!(world.get(wall).unwrap().parent(), None);
    let ids: Vec<InstanceId> = pieces(&physics, fracture).into_iter().flatten().collect();
    assert_eq!(ids.len(), 24);
    assert!(ids.iter().all(|&id| !anchored(&world, id)));
    assert!(assembly::welds(&world).is_empty());
}

#[test]
fn the_editor_sees_where_the_pieces_are_and_what_holds_them() {
    let (mut world, physics, wall, fracture) = wall("view", 24.0, true);
    let view = fracture_connections(&world, &physics.assets, fracture).unwrap();
    assert!(view.connected);
    assert_eq!(view.pieces.len(), 24);
    assert!(!view.links.is_empty() && !view.supports.is_empty());
    // Inside the 12×8×1 wall at (0, 4, 0), the supports at its bottom.
    for at in &view.pieces {
        assert!(at.x.abs() < 6.0 && at.y > 0.0 && at.y < 8.0 && at.z.abs() < 0.5);
    }
    for &support in &view.supports {
        assert!(view.pieces[support as usize].y < 4.0);
    }
    // Moving the part moves them.
    set(
        &mut world,
        wall,
        "Position",
        Value::Vector3(v(10.0, 4.0, 0.0)),
    );
    let moved = fracture_connections(&world, &physics.assets, fracture).unwrap();
    assert!((moved.pieces[0].x - view.pieces[0].x - 10.0).abs() < 1e-4);
    assert_eq!((moved.links, moved.supports), (view.links, view.supports));
}

/// AP3's budget: a 200-piece wall's worst step as it breaks, in release:
/// `cargo test -p axcenity-physics --release --lib -- --ignored
/// bench_a_200_piece_wall_breaking --nocapture`.
#[test]
#[ignore]
fn bench_a_200_piece_wall_breaking() {
    let (mut world, mut physics, _, fracture) = wall("bench", 200.0, true);
    // The first step reads the pieces and makes their shapes (AP3c).
    let start = web_time::Instant::now();
    physics.step(&mut world, 1.0 / 60.0);
    let prepare = start.elapsed().as_secs_f64() * 1000.0;
    run(&mut physics, &mut world, 0.2);
    let mut worst: f64 = 0.0;
    let mut first = 0.0;
    for (index, point) in [v(-4.0, 6.0, 0.5), v(3.0, 2.0, 0.5), v(0.0, 4.0, 0.5)]
        .into_iter()
        .enumerate()
    {
        let start = web_time::Instant::now();
        physics.damage(&mut world, fracture, point, 3000.0);
        physics.step(&mut world, 1.0 / 60.0);
        let took = start.elapsed().as_secs_f64() * 1000.0;
        if index == 0 {
            first = took;
        }
        worst = worst.max(took);
        for _ in 0..30 {
            let start = web_time::Instant::now();
            physics.step(&mut world, 1.0 / 60.0);
            worst = worst.max(start.elapsed().as_secs_f64() * 1000.0);
        }
    }
    let ids = pieces(&physics, fracture);
    let free = ids
        .iter()
        .flatten()
        .filter(|&&id| world.contains(id) && !anchored(&world, id))
        .count();
    println!(
        "BENCH 200-piece wall: first step (reading the pieces) {prepare:.3} ms, first break step {first:.3} ms, worst step {worst:.3} ms, {free} pieces let go"
    );
}

/// A world with an anchored floor and a wooden picket, 0.4 × 8 × 0.4,
/// standing at the origin: Progressive in 4 pieces, `Threshold` 45 (Make
/// Breakable's for wood).
fn picket(name: &str) -> (World, Physics, InstanceId) {
    let folder = project(name);
    let mut world = World::new();
    let floor = part(&mut world, "Floor", v(0.0, -0.5, 0.0), v(80.0, 1.0, 80.0));
    set(&mut world, floor, "Anchored", Value::Bool(true));
    let picket = part(&mut world, "Picket", v(0.0, 4.0, 0.0), v(0.4, 8.0, 0.4));
    set(&mut world, picket, "Anchored", Value::Bool(true));
    let fracture = world.create(ClassName::Fracture).unwrap();
    world.set_parent(fracture, Some(picket)).unwrap();
    set(&mut world, fracture, "Pieces", Value::Number(4.0));
    set(&mut world, fracture, "Threshold", Value::Number(45.0));
    set(
        &mut world,
        fracture,
        "DamageMode",
        Value::EnumItem(EnumItem {
            enum_name: "FractureDamageMode".to_owned(),
            item: "Progressive".to_owned(),
        }),
    );
    let assets = Assets::new(&folder);
    let path = axcenity_mesh_edit::generate(&world, &assets, &folder, fracture).unwrap();
    set(&mut world, fracture, "PiecesId", Value::String(path));
    let physics = Physics::with_assets(assets);
    (world, physics, fracture)
}

#[test]
fn a_heavy_block_ploughs_through_a_picket_a_light_ball_at_its_speed_does_not() {
    // A truck-sized block at 25 units a second, under the picket's
    // Threshold, hits it at about its middle.
    let (mut world, mut physics, fracture) = picket("heavy");
    let block = part(&mut world, "Block", v(0.0, 5.0, 6.0), v(6.0, 3.0, 10.0));
    set(
        &mut world,
        block,
        "AssemblyLinearVelocity",
        Value::Vector3(v(0.0, 0.0, -25.0)),
    );
    run(&mut physics, &mut world, 0.15);
    assert_eq!(
        physics.take_shattered(),
        vec![fracture],
        "the picket breaks"
    );
    let on = vector(&world, block, "AssemblyLinearVelocity").z;
    assert!(on < -20.0, "the block goes on, not stopped dead: {on}");

    // A ball at the same speed, about the picket's weight, bounces off.
    let (mut world, mut physics, _) = picket("light");
    let ball = part(&mut world, "Ball", v(0.0, 5.0, 1.2), v(1.4, 1.4, 1.4));
    set(
        &mut world,
        ball,
        "Shape",
        Value::PartType(axcenity_core::PartType::Ball),
    );
    set(
        &mut world,
        ball,
        "AssemblyLinearVelocity",
        Value::Vector3(v(0.0, 0.0, -25.0)),
    );
    run(&mut physics, &mut world, 0.15);
    assert!(physics.take_shattered().is_empty(), "the picket stands");
    assert!(
        vector(&world, ball, "AssemblyLinearVelocity").z > 0.0,
        "the ball bounces back"
    );
}

/// The showcase's PC re-shoot (2026-12-21): the truck stopped at the
/// fence with the posts at its wings and the pickets in front of it whole.
/// A truck's rounded wing meets a post at a slant, and only the speed
/// along where they touched counted, so the post turned it aside and held
/// it back unbroken. A boulder 37 times the picket's weight that clips
/// its edge at 25 units a second, where they touch at about 70° off its
/// path, snaps it and goes on, as when it hits it square.
#[test]
fn a_heavy_boulder_glancing_off_a_picket_snaps_it() {
    for offset in [1.6f32, 2.08, 2.15] {
        let (mut world, mut physics, fracture) = picket(&format!("glance-{offset}"));
        let workspace = world.workspace();
        set(&mut world, workspace, "Gravity", Value::Number(0.0));
        let boulder = part(&mut world, "Boulder", v(offset, 5.0, 4.0), v(4.0, 4.0, 4.0));
        set(
            &mut world,
            boulder,
            "Shape",
            Value::PartType(axcenity_core::PartType::Ball),
        );
        set(
            &mut world,
            boulder,
            "AssemblyLinearVelocity",
            Value::Vector3(v(0.0, 0.0, -25.0)),
        );
        run(&mut physics, &mut world, 0.4);
        assert_eq!(
            physics.take_shattered(),
            vec![fracture],
            "{offset} to the side: the picket breaks"
        );
        let on = vector(&world, boulder, "AssemblyLinearVelocity");
        assert!(
            on.z < -20.0 && on.x.abs() < 3.0,
            "{offset} to the side: the boulder goes on: {on:?}"
        );
    }
}

/// A picket fence as Make Breakable leaves it (every part Wood, its
/// Fracture by `core::breakable::properties`): two posts 12 units apart,
/// two rails between them and 9 pickets on the rails.
fn fence(name: &str) -> (World, Physics, Vec<InstanceId>) {
    let folder = project(name);
    let mut world = World::new();
    let floor = part(&mut world, "Floor", v(0.0, -0.5, 0.0), v(120.0, 1.0, 120.0));
    set(&mut world, floor, "Anchored", Value::Bool(true));
    let mut parts = vec![
        part(&mut world, "PostL", v(-6.25, 2.5, 0.0), v(0.5, 5.0, 0.5)),
        part(&mut world, "PostR", v(6.25, 2.5, 0.0), v(0.5, 5.0, 0.5)),
        part(&mut world, "RailLow", v(0.0, 1.2, 0.35), v(12.0, 0.3, 0.2)),
        part(&mut world, "RailHigh", v(0.0, 3.6, 0.35), v(12.0, 0.3, 0.2)),
    ];
    for k in -4..=4 {
        let x = k as f32 * 1.2;
        parts.push(part(
            &mut world,
            "Picket",
            v(x, 2.25, 0.525),
            v(0.4, 4.5, 0.15),
        ));
    }
    let assets = Assets::new(&folder);
    let mut fractures = Vec::new();
    for (seed, &id) in parts.iter().enumerate() {
        set(&mut world, id, "Anchored", Value::Bool(true));
        set(
            &mut world,
            id,
            "Material",
            Value::Material(axcenity_core::Material::Wood),
        );
        let size = vector(&world, id, "Size");
        let fracture = world.create(ClassName::Fracture).unwrap();
        for (property, value) in axcenity_core::breakable::properties(
            axcenity_core::Material::Wood,
            v(size.x, size.y, size.z),
            None,
            seed as u32,
        ) {
            set(&mut world, fracture, property, value);
        }
        world.set_parent(fracture, Some(id)).unwrap();
        let path = axcenity_mesh_edit::generate(&world, &assets, &folder, fracture).unwrap();
        set(&mut world, fracture, "PiecesId", Value::String(path));
        fractures.push(fracture);
    }
    let physics = Physics::with_assets(assets);
    (world, physics, fractures)
}

/// The showcase's re-shoot (2026-12-20): the truck stopped dead at a
/// picket fence Make Breakable had made, at 35 and 46 units a second, one
/// or two pickets coming loose and the fence standing (only the rail's
/// pieces by the bumper's deepest point broke). A truck-sized block at
/// 35 and at 46 goes through it and on.
#[test]
fn a_truck_goes_through_a_breakable_picket_fence() {
    for speed in [35.0, 46.0] {
        let (mut world, mut physics, _) = fence(&format!("fence-{speed}"));
        // Its wheels roll: no ground under it to drag, so no gravity.
        let workspace = world.workspace();
        set(&mut world, workspace, "Gravity", Value::Number(0.0));
        let truck = part(&mut world, "Truck", v(0.0, 1.6, 7.5), v(6.0, 3.0, 10.0));
        set(
            &mut world,
            truck,
            "AssemblyLinearVelocity",
            Value::Vector3(v(0.0, 0.0, -speed)),
        );
        run(&mut physics, &mut world, 0.6);
        let at = vector(&world, truck, "Position").z;
        let on = vector(&world, truck, "AssemblyLinearVelocity").z;
        eprintln!("at {speed}: the truck is at z {at}, going {on}");
        assert!(at < -3.0, "at {speed} the truck got through: at z {at}");
        assert!(on < -0.5 * speed, "at {speed} it goes on: {on}");
    }
}

/// The showcase's PC re-shoot (2026-12-21): a support struck past
/// `Strength` holds nothing up, but that was only looked at when a link
/// broke, so one whose links had gone already stayed put however hard it
/// was hit (the end of a fence's bottom rail, alone after the truck's
/// first hit, stopped the truck dead). A picket's foot, left alone by a
/// light hit above it, is knocked loose by a hard one.
#[test]
fn a_support_left_alone_is_knocked_loose_by_a_hard_hit() {
    let (mut world, mut physics, fracture) = picket("lone-support");
    run(&mut physics, &mut world, 0.1);
    // Light: breaks the links above the foot, under `Strength`.
    assert!(physics.damage(&mut world, fracture, v(0.0, 2.0, 0.0), 60.0));
    run(&mut physics, &mut world, 0.1);
    let state = &physics.progressive[&fracture];
    let foot = state
        .supports()
        .iter()
        .position(|&support| support)
        .expect("the picket stands on its foot");
    assert!(
        state.damage()[foot] < 200.0,
        "the light hit left the foot under Strength: {}",
        state.damage()[foot]
    );
    let foot = pieces(&physics, fracture)[foot].unwrap();
    assert!(
        anchored(&world, foot),
        "the foot stands after the light hit"
    );
    let low = vector(&world, foot, "Position");
    // Hard: past `Strength` at the foot.
    assert!(physics.damage(&mut world, fracture, to_vector3(low), 400.0));
    assert!(
        !anchored(&world, foot),
        "the hard hit knocks the foot loose"
    );
}

/// The fence of the showcase's Desert Homestead shoot (the video's shoot
/// script lays it out on the terrain like this): four posts 3 units
/// apart, two rails and 13 pickets, every part WoodPlanks in 4 pieces as
/// Make Breakable leaves it, on an anchored floor whose top is at -0.6.
fn shoot_fence(name: &str) -> (World, Physics, Vec<InstanceId>) {
    let folder = project(name);
    let mut world = World::new();
    let floor = part(
        &mut world,
        "Floor",
        v(24.0, -1.1, 30.0),
        v(120.0, 1.0, 120.0),
    );
    set(&mut world, floor, "Anchored", Value::Bool(true));
    let mut rows = vec![
        ("Post", v(18.0, 0.934, 37.0), v(0.4, 3.2, 0.4)),
        ("Post", v(21.0, 0.813, 37.0), v(0.4, 3.2, 0.4)),
        ("Post", v(24.0, 0.999, 37.0), v(0.4, 3.2, 0.4)),
        ("Post", v(27.0, 0.95, 37.0), v(0.4, 3.2, 0.4)),
        ("Rail", v(22.5, 0.549, 37.0), v(9.4, 0.3, 0.15)),
        ("Rail", v(22.5, 1.849, 37.0), v(9.4, 0.3, 0.15)),
    ];
    let heights = [
        0.834, 0.824, 0.747, 0.717, 0.728, 0.795, 0.849, 0.886, 0.899, 0.882, 0.851, 0.814, 0.84,
    ];
    for (k, y) in heights.into_iter().enumerate() {
        let x = 18.35 + 0.7 * k as f32;
        rows.push(("Picket", v(x, y, 37.12), v(0.45, 2.9, 0.1)));
    }
    let assets = Assets::new(&folder);
    let mut fractures = Vec::new();
    for (seed, (name, at, size)) in rows.into_iter().enumerate() {
        let id = part(&mut world, name, at, size);
        set(&mut world, id, "Anchored", Value::Bool(true));
        let material = axcenity_core::Material::WoodPlanks;
        set(&mut world, id, "Material", Value::Material(material));
        let fracture = world.create(ClassName::Fracture).unwrap();
        for (property, value) in axcenity_core::breakable::properties(
            material,
            v(size.x, size.y, size.z),
            None,
            seed as u32 + 1,
        ) {
            set(&mut world, fracture, property, value);
        }
        set(&mut world, fracture, "Pieces", Value::Number(4.0));
        world.set_parent(fracture, Some(id)).unwrap();
        let path = axcenity_mesh_edit::generate(&world, &assets, &folder, fracture).unwrap();
        set(&mut world, fracture, "PiecesId", Value::String(path));
        fractures.push(fracture);
    }
    (world, Physics::with_assets(assets), fractures)
}

/// The showcase's PC re-shoot (2026-12-21): the truck still stopped at
/// that fence, at 49 and at 35 units a second. Two faults:
/// - A support struck past `Strength` holds nothing up, but that was only
///   looked at when a link broke: one whose links had all gone already
///   stayed put however hard it was hit, and the end of the bottom rail,
///   alone after the first hit, stopped the truck dead.
/// - Each standing part the truck broke stopped it in the step it hit it,
///   before the hit after the step let it go, and its speed was given back
///   but not the way it would have gone: it crept through the fence's
///   parts one a step, a quarter of a second at 49 units a second.
///
/// A block the truck's size and weight goes through it at both speeds as
/// if it were hardly there.
#[test]
fn a_truck_goes_through_the_showcase_fence_without_slowing() {
    for speed in [49.0f32, 35.0] {
        let (mut world, mut physics, fractures) = shoot_fence(&format!("shoot-fence-{speed}"));
        // Its wheels roll: nothing under it to drag, so no gravity.
        let workspace = world.workspace();
        set(&mut world, workspace, "Gravity", Value::Number(0.0));
        let start = 20.0;
        let truck = part(&mut world, "Truck", v(24.17, 2.5, start), v(6.9, 4.5, 14.6));
        set(
            &mut world,
            truck,
            "AssemblyLinearVelocity",
            Value::Vector3(v(0.0, 0.0, speed)),
        );
        let seconds = 0.8;
        run(&mut physics, &mut world, seconds);
        let at = vector(&world, truck, "Position");
        let on = vector(&world, truck, "AssemblyLinearVelocity");
        let travelled = at.z - start;
        let broken = physics.take_shattered().len();
        eprintln!(
            "at {speed}: travelled {travelled} in {seconds} s, going {on:?}, {broken} parts broken"
        );
        assert!(
            broken >= fractures.len() / 2,
            "at {speed} it broke through: {broken} of {} parts",
            fractures.len()
        );
        assert!(
            travelled > 0.97 * speed * seconds as f32,
            "at {speed} it went on without stopping: {travelled} units in {seconds} s"
        );
        assert!(on.z > 0.9 * speed, "at {speed} it keeps its speed: {on:?}");
        assert!(on.x.abs() < 2.0, "at {speed} it keeps its way: {on:?}");
        // Nothing it went through still stands in its way: it broke
        // through, it didn't pass through.
        let in_the_way = |id: InstanceId| {
            let middle = vector(&world, id, "Position");
            anchored(&world, id)
                && (middle.x - 24.17).abs() < 3.2
                && middle.y > 0.35
                && middle.y < 4.6
        };
        let standing: Vec<InstanceId> = fractures
            .iter()
            .flat_map(|&fracture| match physics.progressive.get(&fracture) {
                Some(state) if state.is_split() => {
                    state.piece_ids().into_iter().flatten().collect()
                }
                _ => world
                    .get(fracture)
                    .and_then(|f| f.parent())
                    .into_iter()
                    .collect::<Vec<_>>(),
            })
            .filter(|&id| world.contains(id) && in_the_way(id))
            .collect();
        assert!(
            standing.is_empty(),
            "at {speed} nothing it went through stands: {} still in its way",
            standing.len()
        );
    }
}
