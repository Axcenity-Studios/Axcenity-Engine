//! What a TerrainPath stands along its edges: guardrails, barriers,
//! streetlights and their lights, retaining walls.

use std::sync::Arc;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, TerrainData, Value, Vector3, World};
use glam::{DVec2, DVec3};

use crate::Generators;
use crate::junctions::Cuts;
use crate::paths::PathSettings;
use crate::road_props::{self, PropSettings};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A Spline through `points` with a TerrainPath in it.
fn road(world: &mut World, points: &[(f32, f32, f32)]) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for &(x, y, z) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, y, z)),
        );
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    path
}

/// A country road 20 wide: asphalt, no curbs.
fn country(world: &mut World, path: InstanceId) {
    set(world, path, "Width", Value::Number(20.0));
    set(
        world,
        path,
        "Surface",
        item("TerrainPathSurface", "Asphalt"),
    );
}

fn settings(world: &World, path: InstanceId) -> (PathSettings, PropSettings) {
    let instance = world.get(path).unwrap();
    (
        PathSettings::of(instance).unwrap(),
        PropSettings::of(instance).unwrap(),
    )
}

/// A straight line along X at height 5, a point every unit.
fn straight(from: f64, to: f64) -> Vec<DVec3> {
    let n = (to - from).round() as usize;
    (0..=n)
        .map(|k| DVec3::new(from + k as f64, 5.0, 0.0))
        .collect()
}

fn points(piece: &crate::roads::Piece) -> Vec<DVec3> {
    piece
        .body
        .positions
        .iter()
        .map(|p| DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2])))
        .collect()
}

fn names(world: &World, path: InstanceId) -> Vec<String> {
    world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .map(|&id| world.get(id).unwrap().name().to_owned())
        .collect()
}

#[test]
fn guardrails_stand_past_each_shoulder_with_posts_and_ends_bent_into_the_ground() {
    let mut world = World::new();
    let path = road(&mut world, &[(-100.0, 5.0, 0.0), (100.0, 5.0, 0.0)]);
    country(&mut world, path);
    set(
        &mut world,
        path,
        "Barrier",
        item("TerrainPathBarrier", "Guardrail"),
    );
    let (path_settings, props) = settings(&world, path);
    let line = straight(-100.0, 100.0);
    let pieces = road_props::pieces(
        &path_settings,
        &props,
        &line,
        false,
        &Cuts::default(),
        |_| None,
    )
    .unwrap();
    let names: Vec<&str> = pieces.iter().map(|p| p.name).collect();
    assert_eq!(names, ["Guardrails", "GuardrailPosts"]);
    let rails = points(&pieces[0]);
    // Both sides, 2 units past the asphalt's edge (10 out), the beam's
    // face towards the road.
    let right: Vec<&DVec3> = rails.iter().filter(|p| p.z > 0.0).collect();
    let left: Vec<&DVec3> = rails.iter().filter(|p| p.z < 0.0).collect();
    assert!(!right.is_empty() && !left.is_empty());
    let nearest = right.iter().map(|p| p.z).fold(f64::MAX, f64::min);
    assert!((nearest - 12.0).abs() < 1e-3, "{nearest}");
    let nearest = left.iter().map(|p| -p.z).fold(f64::MAX, f64::min);
    assert!((nearest - 12.0).abs() < 1e-3, "{nearest}");
    // In the middle the beam stands about 42 cm to 73 cm up; at the ends it
    // goes into the ground.
    // (A straight sweep keeps only its ends' points: the ramps' tops.)
    let middle: Vec<&&DVec3> = right.iter().filter(|p| p.x.abs() < 91.0).collect();
    let low = middle.iter().map(|p| p.y).fold(f64::MAX, f64::min);
    let high = middle.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    assert!(
        (low - 6.2).abs() < 1e-3 && (high - 7.09).abs() < 1e-3,
        "{low} {high}"
    );
    let first = right.iter().map(|p| p.x).fold(f64::MAX, f64::min);
    let end = right
        .iter()
        .filter(|p| p.x < first + 0.5)
        .map(|p| p.y)
        .fold(f64::MIN, f64::max);
    assert!(first < -99.0, "{first}");
    assert!(end < 5.0, "the beam's end is buried: {end}");
    // Posts every 5.4 units each side, behind the beam, standing into the
    // ground; each post and its block collide as their own pieces.
    let posts = &pieces[1];
    let count = posts.body.pieces.len() / 2;
    assert!((60..=70).contains(&count), "{count} posts");
    let behind = points(posts)
        .iter()
        .filter(|p| p.z > 0.0)
        .map(|p| p.z)
        .fold(f64::MAX, f64::min);
    assert!(behind > 12.2, "{behind}");
    assert!(pieces.iter().all(|p| p.collides));
}

#[test]
fn barriers_keep_to_their_sides_and_stop_where_a_side_road_joins() {
    let mut world = World::new();
    let path = road(&mut world, &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)]);
    country(&mut world, path);
    set(
        &mut world,
        path,
        "Barrier",
        item("TerrainPathBarrier", "ConcreteBarrier"),
    );
    set(
        &mut world,
        path,
        "BarrierSides",
        item("TerrainPathSides", "Right"),
    );
    let (path_settings, props) = settings(&world, path);
    let line: Vec<DVec3> = straight(-100.0, 100.0)
        .into_iter()
        .map(|p| p - DVec3::Y * 5.0)
        .collect();
    // A side road joins on the right from 90 to 110 along.
    let mut cuts = Cuts::default();
    cuts.kerb[0].push((90.0, 110.0));
    let pieces = road_props::pieces(&path_settings, &props, &line, false, &cuts, |_| None).unwrap();
    assert_eq!(pieces.len(), 1);
    assert_eq!(pieces[0].name, "ConcreteBarriers");
    let all = points(&pieces[0]);
    assert!(all.iter().all(|p| p.z > 11.9), "only on the right");
    // Nothing across the mouth (with the margin), segments either side.
    assert!(
        all.iter().all(|p| p.x < -12.99 || p.x > 12.99),
        "a barrier crosses the side road's mouth"
    );
    assert!(all.iter().any(|p| p.x < -90.0) && all.iter().any(|p| p.x > 90.0));
    // In 3.8 m segments, each its own solid: about 200 / 11 of them, less
    // the mouth.
    let tops = all.iter().filter(|p| (p.y - 2.3).abs() < 1e-3).count();
    assert!(tops > 0);
    // The median barrier stops where the paint does.
    set(
        &mut world,
        path,
        "Barrier",
        item("TerrainPathBarrier", "None"),
    );
    set(&mut world, path, "MedianBarrier", Value::Bool(true));
    let (path_settings, props) = settings(&world, path);
    cuts.paint.push((95.0, 105.0));
    let pieces = road_props::pieces(&path_settings, &props, &line, false, &cuts, |_| None).unwrap();
    assert_eq!(pieces.len(), 1);
    let middle = points(&pieces[0]);
    assert!(middle.iter().all(|p| p.z.abs() < 1.0));
    assert!(middle.iter().all(|p| p.x < -7.99 || p.x > 7.99));
}

#[test]
fn streetlights_stand_every_spacing_and_shine_real_lights() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    // A gravel road lays nothing of its own, but its lights stand.
    let path = road(&mut world, &[(-200.0, 0.0, 0.0), (200.0, 0.0, 0.0)]);
    set(&mut world, path, "Width", Value::Number(16.0));
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    assert!(names(&world, path).is_empty());
    set(
        &mut world,
        path,
        "StreetLights",
        item("TerrainPathLights", "Arm"),
    );
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let made = names(&world, path);
    for name in ["StreetLightPoles", "StreetLightHeads", "StreetLightLamps"] {
        assert!(made.iter().any(|n| n == name), "{made:?}");
    }
    // 400 units, 90 apart from 45 in: 4 a side, facing each other.
    let lights: Vec<InstanceId> = world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .copied()
        .filter(|&id| world.get(id).unwrap().name() == "StreetLight")
        .collect();
    assert_eq!(lights.len(), 8);
    for &light in &lights {
        let light = world.get(light).unwrap();
        assert_eq!(light.class(), ClassName::SpotLight);
        let at = light
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap();
        let down = light
            .property("Direction")
            .and_then(Value::as_vector3)
            .unwrap();
        // Hanging over the road from its arm, high up, shining down.
        assert!(at.z.abs() < 8.0, "{at:?}");
        assert!(at.y > 20.0, "{at:?}");
        assert!(down.y < -0.9, "{down:?}");
    }
    // The lamp glows in the lights' colour.
    let lamp = world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| world.get(id).unwrap().name() == "StreetLightLamps")
        .unwrap();
    let mesh = world
        .get(lamp)
        .unwrap()
        .property("MeshId")
        .and_then(Value::as_str)
        .unwrap()
        .to_owned();
    let model = assets.model_blocking(&mesh).unwrap();
    let glow = model.primitives[0].material.emissive;
    assert!(glow[0] > 0.5 && glow[0] > glow[2], "{glow:?}");

    // Staggered: still 4 a side, the left's halfway between the right's.
    set(
        &mut world,
        path,
        "StreetLightSides",
        item("TerrainPathSides", "Staggered"),
    );
    let (path_settings, props) = settings(&world, path);
    let line: Vec<DVec3> = straight(-200.0, 200.0)
        .into_iter()
        .map(|p| p - DVec3::Y * 5.0)
        .collect();
    let lights = road_props::streetlights(&path_settings, &props, &line, false, &Cuts::default());
    let mut right: Vec<f64> = lights
        .iter()
        .filter(|l| l.foot.z > 0.0)
        .map(|l| l.foot.x)
        .collect();
    let mut left: Vec<f64> = lights
        .iter()
        .filter(|l| l.foot.z < 0.0)
        .map(|l| l.foot.x)
        .collect();
    right.sort_by(f64::total_cmp);
    left.sort_by(f64::total_cmp);
    assert_eq!(right.len(), 4);
    assert_eq!(left.len(), 4);
    assert!((right[0] - -155.0).abs() < 1e-6 && (left[0] - -110.0).abs() < 1e-6);
    // Lanterns light with PointLights; off, nothing's left.
    set(
        &mut world,
        path,
        "StreetLights",
        item("TerrainPathLights", "Lantern"),
    );
    generators.update(&mut world, &assets);
    let lantern = world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| world.get(id).unwrap().name() == "StreetLight")
        .unwrap();
    assert_eq!(world.get(lantern).unwrap().class(), ClassName::PointLight);
    set(
        &mut world,
        path,
        "StreetLights",
        item("TerrainPathLights", "None"),
    );
    generators.update(&mut world, &assets);
    assert!(names(&world, path).is_empty());
}

#[test]
fn streetlights_stand_on_the_sidewalk_and_skip_junctions() {
    let mut world = World::new();
    let path = road(&mut world, &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)]);
    country(&mut world, path);
    set(&mut world, path, "Curbs", Value::Bool(true));
    set(&mut world, path, "SidewalkWidth", Value::Number(5.0));
    set(
        &mut world,
        path,
        "StreetLights",
        item("TerrainPathLights", "Lantern"),
    );
    set(&mut world, path, "StreetLightSpacing", Value::Number(20.0));
    let (path_settings, props) = settings(&world, path);
    let line: Vec<DVec3> = straight(-100.0, 100.0)
        .into_iter()
        .map(|p| p - DVec3::Y * 5.0)
        .collect();
    let mut cuts = Cuts::default();
    cuts.kerb[1].push((85.0, 115.0));
    let lights = road_props::streetlights(&path_settings, &props, &line, false, &cuts);
    for light in &lights {
        // On the sidewalk (10.45 to 15.45 out), near the curb, on its top.
        let out = light.foot.z.abs();
        assert!(out > 10.45 && out < 15.45, "{out}");
        assert!(
            (light.foot.y - (0.06 + 0.45)).abs() < 1e-6,
            "{}",
            light.foot.y
        );
    }
    // 10, 30, ... 190 along on the right; on the left, not at 90 or 110.
    assert_eq!(lights.iter().filter(|l| l.foot.z > 0.0).count(), 10);
    assert_eq!(lights.iter().filter(|l| l.foot.z < 0.0).count(), 8);
}

#[test]
fn retaining_walls_hold_back_ground_higher_than_the_road() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    // A 256-unit terrain, 2 units a sample: flat at 5 on the left of the
    // road (-Z), climbing on its right (+Z) from 12 units out.
    let workspace = world.workspace();
    let land = world.create(ClassName::Terrain).unwrap();
    world.set_parent(land, Some(workspace)).unwrap();
    set(
        &mut world,
        land,
        "Position",
        Value::Vector3(Vector3::default()),
    );
    set(
        &mut world,
        land,
        "Size",
        Value::Vector3(Vector3::new(256.0, 100.0, 256.0)),
    );
    let mut data = TerrainData::flat(129, 129, 0.0).unwrap();
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..129 {
        for x in 0..129 {
            let wz = z as f32 * 2.0 - 128.0;
            heights[z * 129 + x] = (5.0 + (wz - 12.0).max(0.0) * 0.8) / 100.0;
        }
    }
    world.set_terrain(land, Arc::new(data));
    let path = road(&mut world, &[(-100.0, 5.0, 0.0), (100.0, 5.0, 0.0)]);
    country(&mut world, path);
    set(&mut world, path, "RetainingWalls", Value::Bool(true));
    let (path_settings, props) = settings(&world, path);
    let ground = road_props::ground_reader(&world);
    // The ground's read where Apply doesn't change it: 15 out, 2.4 up.
    let read = ground(DVec2::new(0.0, 15.0)).unwrap();
    assert!((read - 7.4).abs() < 0.05, "{read}");
    let line = straight(-100.0, 100.0);
    let pieces = road_props::pieces(
        &path_settings,
        &props,
        &line,
        false,
        &Cuts::default(),
        &ground,
    )
    .unwrap();
    assert_eq!(pieces.len(), 1);
    assert_eq!(pieces[0].name, "RetainingWalls");
    let wall = points(&pieces[0]);
    // Only on the right, 1.5 past the asphalt's edge, as tall as the
    // ground behind it and a little over.
    assert!(wall.iter().all(|p| p.z > 11.4));
    let top = wall.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    assert!((top - (7.4 + 0.4)).abs() < 0.1, "{top}");
    // Its triangles face out of it: it closes round a positive volume.
    assert!(pieces[0].body.volume() > 0.0, "{}", pieces[0].body.volume());
    // Cast in panels with expansion joints set back between them.
    let feet: Vec<&DVec3> = wall
        .iter()
        .filter(|p| (p.y - (5.0 - 1.5)).abs() < 1e-3)
        .collect();
    assert!(feet.iter().any(|p| (p.z - 11.5).abs() < 1e-3));
    assert!(feet.iter().any(|p| (p.z - 11.58).abs() < 1e-3), "no joints");
    // What Apply holds: the walls' backs, 1.5 + 1.4 past the edge.
    let sides = road_props::wall_sides(world.get(path).unwrap());
    assert_eq!(sides, [Some(12.9), Some(12.9)]);

    // Made from Generators too, and made again when the ground changes.
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    assert!(names(&world, path).iter().any(|n| n == "RetainingWalls"));
    world.set_terrain(land, Arc::new(TerrainData::flat(129, 129, 0.05).unwrap()));
    generators.update(&mut world, &assets);
    assert!(!names(&world, path).iter().any(|n| n == "RetainingWalls"));
}

#[test]
fn a_left_wall_closes_round_a_positive_volume_too() {
    let mut world = World::new();
    let path = road(&mut world, &[(-50.0, 5.0, 0.0), (50.0, 5.0, 0.0)]);
    country(&mut world, path);
    set(&mut world, path, "RetainingWalls", Value::Bool(true));
    let (path_settings, props) = settings(&world, path);
    let line = straight(-50.0, 50.0);
    // Ground high on the left only.
    let pieces = road_props::pieces(
        &path_settings,
        &props,
        &line,
        false,
        &Cuts::default(),
        |at: DVec2| Some(if at.y < 0.0 { 12.0 } else { 5.0 }),
    )
    .unwrap();
    assert_eq!(pieces.len(), 1);
    assert!(points(&pieces[0]).iter().all(|p| p.z < -11.4));
    assert!(pieces[0].body.volume() > 0.0, "{}", pieces[0].body.volume());
}

#[test]
fn a_road_without_props_is_made_as_before() {
    let mut world = World::new();
    let path = road(&mut world, &[(-50.0, 0.0, 0.0), (50.0, 0.0, 0.0)]);
    country(&mut world, path);
    let (_, props) = settings(&world, path);
    assert!(!props.any());
    assert_eq!(
        road_props::wall_sides(world.get(path).unwrap()),
        [None, None]
    );
}

/// Where each post of `piece` stands, seen from above: its corners
/// grouped by the post they belong to (posts stand units apart).
fn post_spots(piece: &crate::roads::Piece) -> Vec<DVec2> {
    let mut spots: Vec<(DVec2, usize)> = Vec::new();
    for p in points(piece) {
        let flat = DVec2::new(p.x, p.z);
        match spots.iter_mut().find(|(s, _)| s.distance(flat) < 0.6) {
            Some((s, n)) => {
                *s = (*s * *n as f64 + flat) / (*n + 1) as f64;
                *n += 1;
            }
            None => spots.push((flat, 1)),
        }
    }
    spots.into_iter().map(|(s, _)| s).collect()
}

#[test]
fn delineators_mark_the_edges_without_a_barrier_closer_on_curves() {
    let mut world = World::new();
    let path = road(&mut world, &[(-100.0, 5.0, 0.0), (100.0, 5.0, 0.0)]);
    country(&mut world, path);
    set(
        &mut world,
        path,
        "Barrier",
        item("TerrainPathBarrier", "Guardrail"),
    );
    set(
        &mut world,
        path,
        "BarrierSides",
        item("TerrainPathSides", "Right"),
    );
    set(
        &mut world,
        path,
        "Delineators",
        item("TerrainPathDelineators", "WhitePosts"),
    );
    set(&mut world, path, "DelineatorSpacing", Value::Number(40.0));
    let (path_settings, props) = settings(&world, path);
    let pieces = road_props::pieces(
        &path_settings,
        &props,
        &straight(-100.0, 100.0),
        false,
        &Cuts::default(),
        |_| None,
    )
    .unwrap();
    let find = |name: &str| pieces.iter().find(|p| p.name == name).unwrap();
    let posts = find("DelineatorPosts");
    assert!(!posts.collides && !find("DelineatorBands").collides);
    assert_eq!(
        find("DelineatorBases").material,
        axcenity_core::Material::Rubber
    );
    // Only on the left, which has no guardrail, 2.5 units past the
    // asphalt, every 40 units from 20 in.
    let spots = post_spots(posts);
    let xs: Vec<f64> = spots.iter().map(|s| s.x.round()).collect();
    assert_eq!(xs, [-80.0, -40.0, 0.0, 40.0, 80.0]);
    assert!(spots.iter().all(|s| (s.y + 12.5).abs() < 0.01), "{spots:?}");
    // 1.23 m tall from its base, its bands near the top.
    let mm = 1.0 / 350.0;
    let ys: Vec<f64> = points(posts).iter().map(|p| p.y).collect();
    let (low, high) = (
        ys.iter().copied().fold(f64::MAX, f64::min),
        ys.iter().copied().fold(f64::MIN, f64::max),
    );
    assert!(
        (high - low - 1190.0 * mm).abs() < 1.0 * mm,
        "{}",
        (high - low) / mm
    );
    let band_low = points(find("DelineatorBands"))
        .iter()
        .map(|p| p.y)
        .fold(f64::MAX, f64::min);
    assert!((band_low - low - 920.0 * mm).abs() < 1.0 * mm);
    let triangles = |name: &str| find(name).body.indices.len() / 3 / spots.len();
    eprintln!(
        "triangles a flexible post: post {}, bands {}, base {}",
        triangles("DelineatorPosts"),
        triangles("DelineatorBands"),
        triangles("DelineatorBases")
    );

    // Round a half circle of 100 units (35 m), they close up to the
    // MUTCD's 3√(R − 50) feet: about 21 units.
    set(&mut world, path, "DelineatorSpacing", Value::Number(140.0));
    set(
        &mut world,
        path,
        "Delineators",
        item("TerrainPathDelineators", "SnowPoles"),
    );
    let (path_settings, props) = settings(&world, path);
    let bend: Vec<DVec3> = (0..=200)
        .map(|k| {
            let a = std::f64::consts::PI * k as f64 / 200.0;
            DVec3::new(100.0 * a.cos(), 5.0, 100.0 * a.sin())
        })
        .collect();
    let pieces = road_props::pieces(
        &path_settings,
        &props,
        &bend,
        false,
        &Cuts::default(),
        |_| None,
    )
    .unwrap();
    let names: Vec<&str> = pieces.iter().map(|p| p.name).collect();
    assert!(names.contains(&"DelineatorPosts") && !names.contains(&"DelineatorBases"));
    let poles = pieces.iter().find(|p| p.name == "DelineatorPosts").unwrap();
    // On the left (the guardrail keeps the right), outside the bend.
    let spots = post_spots(poles);
    assert!(spots.len() >= 10, "{spots:?}");
    assert!(spots.iter().all(|s| (s.length() - 112.5).abs() < 0.01));
    let gap = spots[1].angle_to(spots[2]).abs() * 100.0;
    assert!((gap - 21.0).abs() < 1.5, "{gap}");
    // A snow pole stands 1.83 m out of the ground (and 0.3 m into it).
    let ys: Vec<f64> = points(poles).iter().map(|p| p.y).collect();
    let span =
        ys.iter().copied().fold(f64::MIN, f64::max) - ys.iter().copied().fold(f64::MAX, f64::min);
    assert!((span - 2132.0 * mm).abs() < 1.0 * mm, "{}", span / mm);
}
