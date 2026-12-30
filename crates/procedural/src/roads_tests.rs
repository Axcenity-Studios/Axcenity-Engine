//! What a TerrainPath lays on the ground: surface, paint, curbs, sidewalks,
//! the ground it follows and what Apply does round them.

use std::sync::Arc;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, TerrainData, Value, Vector3, World};
use axcenity_terrain::Placement;
use glam::Vec3;

use crate::Generators;
use crate::paths::{PathSettings, SURFACE_RISE, apply_line, road_line};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A 256-unit terrain round the origin (129 samples, 2 apart) with these
/// heights, by world X and Z.
fn terrain(world: &mut World, height: impl Fn(f32, f32) -> f32) -> InstanceId {
    let workspace = world.workspace();
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(workspace)).unwrap();
    set(
        world,
        terrain,
        "Position",
        Value::Vector3(Vector3::default()),
    );
    set(
        world,
        terrain,
        "Size",
        Value::Vector3(Vector3::new(256.0, 100.0, 256.0)),
    );
    let mut data = TerrainData::flat(129, 129, 0.0).unwrap();
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..129 {
        for x in 0..129 {
            let (wx, wz) = (x as f32 * 2.0 - 128.0, z as f32 * 2.0 - 128.0);
            heights[z * 129 + x] = height(wx, wz) / 100.0;
        }
    }
    world.set_terrain(terrain, Arc::new(data));
    terrain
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

/// A two-lane street: asphalt 20 wide, a double yellow line, curbs and
/// 5-unit sidewalks.
fn street(world: &mut World, path: InstanceId) {
    set(world, path, "Width", Value::Number(20.0));
    set(
        world,
        path,
        "Surface",
        item("TerrainPathSurface", "Asphalt"),
    );
    set(
        world,
        path,
        "CenterLine",
        item("TerrainPathLine", "DoubleSolid"),
    );
    set(world, path, "Curbs", Value::Bool(true));
    set(world, path, "SidewalkWidth", Value::Number(5.0));
}

fn made(world: &World, path: InstanceId) -> Vec<(String, InstanceId)> {
    world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .map(|&id| (world.get(id).unwrap().name().to_owned(), id))
        .collect()
}

fn vector(world: &World, id: InstanceId, name: &str) -> Vec3 {
    let v = world
        .get(id)
        .unwrap()
        .property(name)
        .and_then(Value::as_vector3)
        .unwrap();
    Vec3::new(v.x, v.y, v.z)
}

#[test]
fn a_path_with_no_surface_lays_nothing_and_a_street_lays_its_pieces() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = road(&mut world, &[(-60.0, 5.0, 0.0), (60.0, 5.0, 0.0)]);
    let mut generators = Generators::default();
    generators.update(&mut world, &assets);
    assert!(made(&world, path).is_empty(), "a plain path is only paint");

    street(&mut world, path);
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let names: Vec<String> = made(&world, path).into_iter().map(|(n, _)| n).collect();
    assert_eq!(
        names,
        [
            "Surface",
            "Curbs",
            "Sidewalks",
            "SidewalksPale",
            "SidewalksDeep",
            "CenterLine",
            "StormDrainCurbBoxes",
            "StormDrainBoxTops",
            "StormDrains",
            "StormDrainTops",
            "StormDrainThroats",
            "StormDrainJoints",
            "StormDrainDirt"
        ]
    );
    let pieces = made(&world, path);
    let piece = |name: &str| pieces.iter().find(|(n, _)| n == name).unwrap().1;

    // The surface runs the road's length between the gutters, its top a
    // little above the line.
    let (center, size) = (
        vector(&world, piece("Surface"), "Position"),
        vector(&world, piece("Surface"), "Size"),
    );
    assert!((size.x - 120.0).abs() < 0.1, "{size}");
    assert!(
        (size.z - (20.0 - 2.0 * crate::paths::GUTTER)).abs() < 0.05,
        "{size}"
    );
    // Its crown: 2% (the default Camber) up from the gutters' lips.
    let top = center.y + size.y / 2.0;
    let crown = 0.02 * (10.0 - crate::paths::GUTTER);
    assert!((top - (5.0 + SURFACE_RISE + crown)).abs() < 1e-3, "{top}");
    // The curbs and sidewalks reach out to the span, standing higher.
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let walks = vector(&world, piece("Sidewalks"), "Size");
    assert!((walks.z - 2.0 * settings.span()).abs() < 0.05, "{walks}");
    let curbs =
        vector(&world, piece("Curbs"), "Position") + vector(&world, piece("Curbs"), "Size") / 2.0;
    assert!(
        (curbs.y - (5.0 + SURFACE_RISE + 0.45)).abs() < 1e-3,
        "{curbs}"
    );
    // Only the paint lets things through.
    let collides = |id| world.get(id).unwrap().property("CanCollide") == Some(&Value::Bool(true));
    assert!(collides(piece("Surface")) && collides(piece("Curbs")));
    assert!(!collides(piece("CenterLine")));

    // Nothing is made again until it changes.
    let before = made(&world, path);
    generators.update(&mut world, &assets);
    assert_eq!(made(&world, path), before);
    set(&mut world, path, "SidewalkWidth", Value::Number(0.0));
    generators.update(&mut world, &assets);
    let names: Vec<String> = made(&world, path).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names[..3], ["Surface", "Curbs", "CenterLine"]);
    assert!(
        names[3..].iter().all(|n| n.starts_with("StormDrain")),
        "{names:?}"
    );
}

#[test]
fn a_dashed_line_is_dashes_and_lanes_and_edges_get_white_lines() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = road(&mut world, &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)]);
    set(&mut world, path, "Width", Value::Number(40.0));
    set(
        &mut world,
        path,
        "Surface",
        item("TerrainPathSurface", "Asphalt"),
    );
    set(
        &mut world,
        path,
        "CenterLine",
        item("TerrainPathLine", "Dashed"),
    );
    set(&mut world, path, "LanesEachWay", Value::Number(2.0));
    set(&mut world, path, "EdgeLines", Value::Bool(true));
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let lines = crate::roads::painted_lines(&settings);
    // Each lane's middle lies halfway between the lines either side of it.
    let (middles, lane_width) = crate::roads::lane_middles(&settings);
    assert_eq!(middles.len(), 4);
    let mut offsets: Vec<f64> = lines.iter().map(|l| l.0).collect();
    offsets.sort_by(f64::total_cmp);
    let mut middles_sorted = middles.clone();
    middles_sorted.sort_by(f32::total_cmp);
    for (k, middle) in middles_sorted.iter().enumerate() {
        let between = (offsets[k] + offsets[k + 1]) / 2.0;
        assert!(
            (f64::from(*middle) - between).abs() < 1e-3,
            "{middle} vs {between}"
        );
    }
    assert!((f64::from(lane_width) - (offsets[1] - offsets[0])).abs() < 1e-3);
    // The middle, one between the two lanes each side, an edge each side.
    assert_eq!(lines.len(), 5);
    assert_eq!(
        lines.iter().filter(|l| l.1).count(),
        3,
        "dashed: middle and lanes"
    );
    let edge = lines.iter().map(|l| l.0).fold(0.0f64, f64::max);
    assert!((edge - 19.5).abs() < 1e-6, "{edge}");

    // Kept: dropping it forgets the models it made.
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let pieces = made(&world, path);
    // 200 units of 8.6 dashes 25.7 apart: 6 dashes, told apart by the
    // gaps between their corners along the road. The road is cut into
    // stretches, so it's all of them, each model placed where its part is
    // and sized as it is.
    let mut xs: Vec<f32> = pieces
        .iter()
        .filter(|(n, _)| n == "CenterLine")
        .flat_map(|&(_, id)| {
            let mesh = world
                .get(id)
                .unwrap()
                .property("MeshId")
                .and_then(Value::as_str)
                .unwrap()
                .to_owned();
            let model = assets.model_blocking(&mesh).unwrap();
            // (A model's corners are fitted to a unit box round its middle.)
            let (center, size) = (vector(&world, id, "Position"), vector(&world, id, "Size"));
            model
                .primitives
                .iter()
                .flat_map(|p| p.positions.iter().map(|c| c[0]))
                .map(|x| center.x + x * size.x)
                .collect::<Vec<_>>()
        })
        .collect();
    xs.sort_by(f32::total_cmp);
    // (Gaps are a tenth of the run, dashes and the joins in them far
    // less.)
    let run = xs.last().unwrap() - xs[0];
    let dashes = 1 + xs.windows(2).filter(|w| w[1] - w[0] > run / 10.0).count();
    assert_eq!(dashes, 6, "{xs:?}");
}

#[test]
fn following_the_ground_reads_it_beside_the_road_so_apply_doesnt_move_the_line() {
    let mut world = World::new();
    // A gentle hill across the road's way.
    let land = terrain(&mut world, |x, _| 20.0 + 10.0 * (x / 60.0).sin());
    let path = road(&mut world, &[(-90.0, 0.0, 0.0), (90.0, 0.0, 0.0)]);
    street(&mut world, path);
    set(&mut world, path, "FollowGround", Value::Bool(true));
    let line = road_line(&world, path, 1.0).unwrap();
    // On the ground (near enough, it's smoothed), not at the points' 0.
    let placement = Placement::of(world.get(land).unwrap()).unwrap();
    for p in &line {
        let ground = placement
            .ground_y(world.terrain(land).unwrap(), p.x, p.z)
            .unwrap();
        assert!((p.y - ground).abs() < 1.0, "{p} over {ground}");
    }
    // Apply lays the ground to it; the line read again is the same.
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let mut data = TerrainData::clone(world.terrain(land).unwrap());
    let applied = apply_line(&mut data, &placement, &line, &settings, None, None);
    assert!(applied.samples > 0);
    world.set_terrain(land, Arc::new(data));
    let again = road_line(&world, path, 1.0).unwrap();
    for (a, b) in line.iter().zip(&again) {
        assert!((a.y - b.y).abs() < 1e-3, "{a} then {b}");
    }
    // Under the surface the ground is at the line; behind the curb, at the
    // curb's top, so the sidewalk meets the verge.
    let data = world.terrain(land).unwrap();
    let mid = line[line.len() / 2];
    let ground = |z: f32| placement.ground_y(data, mid.x, mid.z + z).unwrap();
    assert!(
        (ground(0.0) - mid.y).abs() < 0.05,
        "{} {}",
        ground(0.0),
        mid.y
    );
    let verge = ground(settings.span() + 0.5) - mid.y;
    assert!(
        (verge - (SURFACE_RISE + 0.45 - 0.04)).abs() < 0.1,
        "{verge}"
    );
}

#[test]
fn on_hills_the_ground_apply_lays_stays_under_a_curving_roads_surface() {
    use crate::paths::PathPreset;
    // Paul's first road: ground standing up through the asphalt in streaks
    // and broken edge lines, and in wedges in front of a street's curbs.
    for preset in [
        PathPreset::Road,
        PathPreset::Street,
        PathPreset::CobblestoneStreet,
    ] {
        let mut world = World::new();
        let land = terrain(&mut world, |x, z| {
            20.0 + 6.0 * (x / 37.0).sin() * (z / 29.0).cos() + 3.0 * (z / 13.0 + x / 41.0).sin()
        });
        let path = road(
            &mut world,
            &[
                (-90.0, 20.0, -40.0),
                (-30.0, 20.0, 10.0),
                (20.0, 20.0, -20.0),
                (90.0, 20.0, 30.0),
            ],
        );
        for (name, value) in preset.properties() {
            set(&mut world, path, name, value);
        }
        set(&mut world, path, "FollowGround", Value::Bool(true));
        let placement = Placement::of(world.get(land).unwrap()).unwrap();
        let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
        let line = road_line(&world, path, 1.0).unwrap();
        let mut data = TerrainData::clone(world.terrain(land).unwrap());
        apply_line(&mut data, &placement, &line, &settings, None, None);
        // Across the surface, gutters too, to just inside the curbs (or
        // the edges), as the terrain's triangles draw it.
        let half = settings.width / 2.0 - 0.3;
        for i in 1..line.len() - 1 {
            let (a, b) = (line[i - 1], line[i + 1]);
            let way = glam::Vec2::new(b.x - a.x, b.z - a.z).normalize();
            let right = glam::Vec2::new(-way.y, way.x);
            let mut off = -half;
            while off <= half {
                let at = glam::Vec2::new(line[i].x, line[i].z) + right * off;
                if let Some(ground) = placement.ground_y(&data, at.x, at.y) {
                    let surface = line[i].y + SURFACE_RISE;
                    assert!(
                        ground < surface,
                        "{preset:?}: ground {ground} over the surface {surface} at {at} ({off} out)"
                    );
                }
                off += 0.5;
            }
        }
    }
}

#[test]
fn the_ground_stays_under_a_curbed_junctions_paving() {
    use crate::paths::PathPreset;
    // The road check's curbed junction: rolling ground, a straight street
    // and a street bending into its middle, applied one after the other.
    let ground = |x: f32, z: f32| {
        let (x, z) = (x - 170.0, z + 360.0);
        20.0 + 3.0 * (x / 37.0).sin() * (z / 53.0).cos() + 1.5 * ((x + z) / 23.0).sin()
    };
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let land = terrain(&mut world, ground);
    let placement = Placement::of(world.get(land).unwrap()).unwrap();
    let street = |world: &mut World, points: &[(f32, f32)]| {
        let points: Vec<(f32, f32, f32)> =
            points.iter().map(|&(x, z)| (x, ground(x, z), z)).collect();
        let path = road(world, &points);
        for (name, value) in PathPreset::Street.properties() {
            set(world, path, name, value);
        }
        set(world, path, "FollowGround", Value::Bool(true));
        path
    };
    let apply = |world: &mut World, path: InstanceId| {
        let mut settings = PathSettings::of(world.get(path).unwrap()).unwrap();
        settings.beside = crate::junctions::paved_beside(world, path);
        let line = road_line(world, path, 1.0).unwrap();
        let mut data = TerrainData::clone(world.terrain(land).unwrap());
        apply_line(&mut data, &placement, &line, &settings, None, None);
        world.set_terrain(land, Arc::new(data));
    };
    let through = street(&mut world, &[(-90.0, 0.0), (90.0, 0.0)]);
    apply(&mut world, through);
    let side = street(
        &mut world,
        &[(-60.0, 90.0), (-34.0, 58.0), (-12.0, 26.0), (0.0, 0.0)],
    );
    apply(&mut world, side);
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let data = world.terrain(land).unwrap();
    // Every upward face of both roads' surfaces, corners, curbs and
    // sidewalks.
    let mut faces: Vec<([Vec3; 3], String)> = Vec::new();
    for path in [through, side] {
        for &child in world.get(path).unwrap().children() {
            let part = world.get(child).unwrap();
            if !matches!(part.name(), "Surface" | "Corners" | "Curbs" | "Sidewalks") {
                continue;
            }
            let Some(Value::String(mesh)) = part.property("MeshId") else {
                continue;
            };
            let model = assets.model_blocking(mesh).unwrap();
            let vector = |n: &str| {
                let v = part.property(n).and_then(Value::as_vector3).unwrap();
                Vec3::new(v.x, v.y, v.z)
            };
            let (at, size) = (vector("Position"), vector("Size"));
            for primitive in &model.primitives {
                for t in primitive.indices.chunks(3) {
                    let v = [t[0], t[1], t[2]]
                        .map(|i| Vec3::from(primitive.positions[i as usize]) * size + at);
                    if (v[1] - v[0]).cross(v[2] - v[0]).normalize_or_zero().y > 0.5 {
                        faces.push((v, part.name().to_owned()));
                    }
                }
            }
        }
    }
    // Where the ground stands over the highest face over a spot, every
    // half unit.
    let mut tops: std::collections::HashMap<(i32, i32), (f32, String)> = Default::default();
    for ([a, b, c], name) in &faces {
        let (low, high) = (a.min(*b).min(*c), a.max(*b).max(*c));
        for gx in (low.x * 2.0).ceil() as i32..=(high.x * 2.0).floor() as i32 {
            for gz in (low.z * 2.0).ceil() as i32..=(high.z * 2.0).floor() as i32 {
                let p = glam::Vec2::new(gx as f32 / 2.0, gz as f32 / 2.0);
                let flat = |p: &Vec3| glam::Vec2::new(p.x, p.z);
                let (a2, b2, c2) = (flat(a), flat(b), flat(c));
                let d = (b2 - a2).perp_dot(c2 - a2);
                if d.abs() < 1e-9 {
                    continue;
                }
                let u = (p - a2).perp_dot(c2 - a2) / d;
                let v = (b2 - a2).perp_dot(p - a2) / d;
                if u < -1e-4 || v < -1e-4 || u + v > 1.0 + 1e-4 {
                    continue;
                }
                let y = a.y + (b.y - a.y) * u + (c.y - a.y) * v;
                let top = tops.entry((gx, gz)).or_insert((f32::MIN, String::new()));
                if y > top.0 {
                    *top = (y, name.clone());
                }
            }
        }
    }
    let mut worst = (0.0_f32, glam::Vec2::ZERO, String::new());
    for (&(gx, gz), (top, name)) in &tops {
        let p = glam::Vec2::new(gx as f32 / 2.0, gz as f32 / 2.0);
        if let Some(g) = placement.ground_y(data, p.x, p.y)
            && g - top > worst.0
        {
            worst = (g - top, p, name.clone());
        }
    }
    // (On main the ground stood up to 1.2 units over them. The side road
    // reads the ground under itself near the junction and its own Apply
    // moves that a little: up to 0.045 round its middle. The corner stood
    // 0.155 under the ground when it was long flat wedges; the bigger
    // road's curbs either side of the mouth and its far sidewalk up to
    // 0.25 when the side road's Apply reached round its end; the corners'
    // sidewalks 0.37 when Apply laid the verge's height under them; the
    // side road's gutters 0.09 before its paving sat a little deeper
    // there.)
    assert!(
        worst.0 < 0.05,
        "the ground stands {} over the {} at {}",
        worst.0,
        worst.2,
        worst.1
    );
}

#[test]
fn applying_a_side_road_leaves_the_height_of_the_road_it_joins_alone() {
    use crate::paths::PathPreset;
    // The road check's curbed junction: the side road levelled its corridor
    // where the through road reads the ground beside it, so the through
    // road sank by up to a unit there, under the ground Apply had laid for
    // it.
    let mut world = World::new();
    let land = terrain(&mut world, |x, z| {
        20.0 + 3.0 * (x / 37.0).sin() * (z / 53.0).cos() + 1.5 * ((x + z) / 23.0).sin() + 0.06 * z
    });
    let placement = Placement::of(world.get(land).unwrap()).unwrap();
    let street = |world: &mut World, points: &[(f32, f32)]| {
        let points: Vec<(f32, f32, f32)> = points.iter().map(|&(x, z)| (x, 20.0, z)).collect();
        let path = road(world, &points);
        for (name, value) in PathPreset::Street.properties() {
            set(world, path, name, value);
        }
        set(world, path, "FollowGround", Value::Bool(true));
        path
    };
    let apply = |world: &mut World, path: InstanceId| {
        let mut settings = PathSettings::of(world.get(path).unwrap()).unwrap();
        // As the editor applies it.
        settings.beside = crate::junctions::paved_beside(world, path);
        let line = road_line(world, path, 1.0).unwrap();
        let mut data = TerrainData::clone(world.terrain(land).unwrap());
        apply_line(&mut data, &placement, &line, &settings, None, None);
        world.set_terrain(land, Arc::new(data));
    };
    let through = street(&mut world, &[(-110.0, 0.0), (110.0, 0.0)]);
    let was = road_line(&world, through, 1.0).unwrap();
    apply(&mut world, through);
    let side = street(
        &mut world,
        &[(-60.0, 90.0), (-34.0, 58.0), (-12.0, 26.0), (0.0, 0.0)],
    );
    apply(&mut world, side);
    // Applying either again changes nothing more.
    apply(&mut world, through);
    apply(&mut world, side);
    apply(&mut world, side);
    let now = road_line(&world, through, 1.0).unwrap();
    assert_eq!(was.len(), now.len());
    let moved = was
        .iter()
        .zip(&now)
        .map(|(a, b)| (b.y - a.y).abs())
        .fold(0.0_f32, f32::max);
    assert!(moved < 0.1, "the through road moved {moved}");
}

#[test]
fn a_straight_street_is_paved_on_past_a_street_crossing_it() {
    // The road assets work's 2026-12-25 picture: a straight street's
    // asphalt stopped where a street crossed it and was gone on the far
    // side. Swept from two points, its surface is a few long triangles, and
    // the cut round the crossing street dropped all of one past it.
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let across = road(&mut world, &[(-200.0, 0.5, 0.0), (200.0, 0.5, 0.0)]);
    street(&mut world, across);
    let crossing = road(&mut world, &[(60.0, 0.5, -200.0), (60.0, 0.5, 200.0)]);
    street(&mut world, crossing);
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    // Each road's upward-facing surface between two x, seen from above.
    let paved = |path: InstanceId, from: f32, to: f32| -> f32 {
        let mut area = 0.0;
        for (piece, id) in made(&world, path) {
            if piece != "Surface" {
                continue;
            }
            let mesh = world
                .get(id)
                .unwrap()
                .property("MeshId")
                .and_then(Value::as_str)
                .unwrap()
                .to_owned();
            let model = assets.model_blocking(&mesh).unwrap();
            let (center, size) = (vector(&world, id, "Position"), vector(&world, id, "Size"));
            for primitive in &model.primitives {
                let at = |i: u32| center + Vec3::from(primitive.positions[i as usize]) * size;
                for triangle in primitive.indices.chunks(3) {
                    let [a, b, c] = [0, 1, 2].map(|k| at(triangle[k]));
                    let middle = (a.x + b.x + c.x) / 3.0;
                    let up = (b - a).cross(c - a).y / 2.0;
                    if (from..to).contains(&middle) && up > 1e-4 {
                        area += up;
                    }
                }
            }
        }
        area
    };
    // Its asphalt runs to the crossing street's gutters (at 60 ± its 10
    // half, less the gutter), each side of it, gutter to gutter across.
    let gutter = crate::paths::GUTTER;
    let across_width = 20.0 - 2.0 * gutter;
    let mouth = 10.0 - gutter;
    let near = paved(across, -200.0, 60.0);
    let far = paved(across, 60.0, 200.0);
    for (side, area, length) in [
        ("before", near, 200.0 + 60.0 - mouth),
        ("past", far, 200.0 - 60.0 - mouth),
    ] {
        let paved_length = area / across_width;
        assert!(
            (paved_length - length).abs() < 0.5,
            "{side} the crossing street: {paved_length} paved of {length}"
        );
    }
}

#[test]
fn a_trails_dip_sinks_its_middle_and_applying_again_sinks_it_no_further() {
    let mut world = World::new();
    let land = terrain(&mut world, |_, _| 10.0);
    let path = road(&mut world, &[(-80.0, 0.0, 0.0), (80.0, 0.0, 0.0)]);
    set(&mut world, path, "Width", Value::Number(4.0));
    set(&mut world, path, "Dip", Value::Number(0.3));
    set(&mut world, path, "FollowGround", Value::Bool(true));
    let placement = Placement::of(world.get(land).unwrap()).unwrap();
    let apply = |world: &mut World| {
        let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
        let line = road_line(world, path, 1.0).unwrap();
        let mut data = TerrainData::clone(world.terrain(land).unwrap());
        apply_line(&mut data, &placement, &line, &settings, None, None);
        world.set_terrain(land, Arc::new(data));
    };
    let at = |world: &World, z: f32| {
        placement
            .ground_y(world.terrain(land).unwrap(), 0.0, z)
            .unwrap()
    };
    apply(&mut world);
    let middle = at(&world, 0.0);
    assert!((middle - (10.0 - 0.3)).abs() < 0.05, "{middle}");
    assert!(
        (at(&world, 10.0) - 10.0).abs() < 1e-3,
        "outside it's untouched"
    );
    apply(&mut world);
    assert!(
        (at(&world, 0.0) - middle).abs() < 1e-3,
        "{}",
        at(&world, 0.0)
    );
}

#[test]
fn every_preset_sets_real_properties_and_is_told_apart() {
    use crate::paths::PathPreset;
    let mut world = World::new();
    let path = road(&mut world, &[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0)]);
    assert_eq!(PathPreset::of(world.get(path).unwrap()), None);
    for preset in PathPreset::ALL {
        for (name, value) in preset.properties() {
            set(&mut world, path, name, value);
        }
        assert_eq!(PathPreset::of(world.get(path).unwrap()), Some(preset));
        let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
        // Roads build their surface, and railways their track.
        assert_eq!(settings.builds(), preset.paved() || preset.rail());
        // The unpaved ones paint the ground with no markings.
        if !preset.paved() {
            assert_eq!(settings.center_line, crate::paths::Line::None);
            assert!(!settings.edge_lines && !settings.curbs);
        }
    }
}

#[test]
fn a_worn_road_lays_wear_decals_on_its_surface_against_its_curbs_and_down_a_trail() {
    use crate::wear_decals::WearDecal;
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let mut generators = Generators::default();
    let decals = |world: &World, path: InstanceId| -> Vec<(WearDecal, Vec3)> {
        made(world, path)
            .into_iter()
            .filter(|(name, _)| name == "Wear")
            .map(|(_, id)| {
                let instance = world.get(id).unwrap();
                assert_eq!(instance.class(), ClassName::ProjectedDecal);
                let texture = instance
                    .property("Texture")
                    .and_then(Value::as_str)
                    .unwrap();
                (
                    WearDecal::from_picture(texture).unwrap().0,
                    vector(world, id, "Position"),
                )
            })
            .collect()
    };
    // A street 120 long: no wear until it's asked for.
    let street_path = road(&mut world, &[(-60.0, 5.0, 0.0), (60.0, 5.0, 0.0)]);
    street(&mut world, street_path);
    generators.update(&mut world, &assets);
    assert!(decals(&world, street_path).is_empty());
    set(&mut world, street_path, "Wear", Value::Number(0.5));
    generators.update(&mut world, &assets);
    let worn = decals(&world, street_path);
    let on_asphalt = worn
        .iter()
        .filter(|(d, _)| {
            !matches!(
                d,
                WearDecal::CurbGravel | WearDecal::CurbLeaves | WearDecal::CurbLitter
            )
        })
        .count();
    let in_gutters = worn.len() - on_asphalt;
    assert!(on_asphalt >= 2 && in_gutters >= 10, "{worn:?}");
    // Every lane's wheel paths worn down it, each at its lane's middle.
    let settings = PathSettings::of(world.get(street_path).unwrap()).unwrap();
    let (lanes, _) = crate::roads::lane_middles(&settings);
    let ruts: Vec<&(WearDecal, Vec3)> = worn
        .iter()
        .filter(|(d, _)| *d == WearDecal::WheelRuts)
        .collect();
    assert!(ruts.len() >= 4, "{ruts:?}");
    for (_, at) in &ruts {
        assert!(
            lanes.iter().any(|middle| (at.z - middle).abs() < 0.01),
            "{at} off every lane's middle {lanes:?}"
        );
    }
    for middle in &lanes {
        assert!(
            ruts.iter().any(|(_, at)| (at.z - middle).abs() < 0.01),
            "lane at {middle} has no worn stretch"
        );
    }
    // All on the road, within its curbs.
    assert!(
        worn.iter()
            .all(|(_, at)| at.z.abs() <= 10.0 && at.x.abs() <= 61.0)
    );
    // Patches stand proud on their own raised mesh, and the leaves against
    // a curb lie on a bank of silt with the curb's damp foot behind: each
    // at its decal, its box the look's own size, needing no file read.
    let pieces = made(&world, street_path);
    let named = |name: &str| -> Vec<InstanceId> {
        pieces
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(_, id)| *id)
            .collect()
    };
    let raised_decals = worn.iter().filter(|(d, _)| {
        matches!(
            d,
            WearDecal::SealedPatch
                | WearDecal::ColdPatch
                | WearDecal::TrenchPatch
                | WearDecal::SealedCracks
        )
    });
    let raised = named("RaisedPatch");
    assert_eq!(raised.len(), raised_decals.clone().count(), "{worn:?}");
    let banks = named("DirtBank");
    let leaves = worn
        .iter()
        .filter(|(d, _)| *d == WearDecal::CurbLeaves)
        .count();
    assert_eq!(banks.len(), leaves);
    assert_eq!(named("CurbFoot").len(), leaves);
    for &part in raised.iter().chain(&banks) {
        let instance = world.get(part).unwrap();
        assert_eq!(instance.class(), ClassName::MeshPart);
        let mesh = instance.property("MeshId").and_then(Value::as_str).unwrap();
        assert!(mesh.starts_with("assets/decals/"), "{mesh}");
        assert_eq!(instance.property("CanCollide"), Some(&Value::Bool(false)));
        let at = vector(&world, part, "Position");
        assert!(
            worn.iter()
                .any(|(_, decal_at)| (at.x - decal_at.x).abs() < 6.0
                    && (at.z - decal_at.z).abs() < 3.0),
            "{at} by no decal"
        );
    }
    // Each its kind's box at its decal's scale (roads lay them at 80% to
    // 120% of their real size).
    for (decal, _) in raised_decals {
        let size = Vec3::from_array(decal.mesh_size(1.0).unwrap());
        assert!(
            raised.iter().any(|&part| {
                let got = vector(&world, part, "Size");
                let scale = got.x / size.x;
                (0.79..=1.21).contains(&scale) && (got - size * scale).abs().max_element() < 1e-3
            }),
            "no RaisedPatch the size of {decal:?}'s"
        );
    }
    // The same road wears the same way again.
    let again = {
        let mut other = World::new();
        let path = road(&mut other, &[(-60.0, 5.0, 0.0), (60.0, 5.0, 0.0)]);
        street(&mut other, path);
        set(&mut other, path, "Wear", Value::Number(0.5));
        Generators::default().update(&mut other, &assets);
        decals(&other, path)
    };
    assert_eq!(again, worn);
    // A worn trail is a dirt trail down its middle; a gravel road has none.
    let trail = road(&mut world, &[(-60.0, 5.0, 40.0), (60.0, 5.0, 40.0)]);
    set(&mut world, trail, "Width", Value::Number(3.0));
    set(&mut world, trail, "Layer", Value::String("Dirt".into()));
    set(&mut world, trail, "Wear", Value::Number(0.5));
    let gravel = road(&mut world, &[(-60.0, 5.0, 80.0), (60.0, 5.0, 80.0)]);
    set(&mut world, gravel, "Width", Value::Number(16.0));
    set(&mut world, gravel, "Layer", Value::String("Gravel".into()));
    set(&mut world, gravel, "Wear", Value::Number(0.5));
    generators.update(&mut world, &assets);
    let trail_decals = decals(&world, trail);
    assert!(!trail_decals.is_empty());
    assert!(trail_decals.iter().all(|(d, _)| *d == WearDecal::DirtTrail));
    // With no terrain here, it lays only its strip of gravel
    // (`bare_paths`), no wear.
    assert!(decals(&world, gravel).is_empty());
}

/// A TerrainPath set up as `preset`.
fn preset_road(world: &mut World, preset: crate::paths::PathPreset) -> InstanceId {
    let path = road(world, &[(-60.0, 0.0, 0.0), (60.0, 0.0, 0.0)]);
    for (name, value) in preset.properties() {
        set(world, path, name, value);
    }
    path
}

#[test]
fn a_long_street_has_manhole_covers_in_its_lanes_and_a_country_road_none() {
    use crate::paths::PathPreset;
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = road(&mut world, &[(-300.0, 0.0, 0.0), (300.0, 0.0, 0.0)]);
    for (name, value) in PathPreset::Street.properties() {
        set(&mut world, path, name, value);
    }
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    // Two, each in the middle of a lane, one each side, at about a
    // quarter and three quarters along.
    let usable = f64::from(settings.width) / 2.0 - f64::from(crate::paths::GUTTER);
    let across = (usable / 2.0) as f32;
    let places = crate::manholes::places(
        &settings,
        &[
            glam::DVec3::new(-300.0, 0.0, 0.0),
            glam::DVec3::new(300.0, 0.0, 0.0),
        ],
        false,
        &crate::junctions::Cuts::default(),
        &[],
    );
    assert_eq!(places.len(), 2, "{places:?}");
    // Long roads come in stretches, so the covers may be in several parts.
    let covers: Vec<_> = made(&world, path)
        .into_iter()
        .filter(|(name, _)| name == "Manholes")
        .map(|(_, id)| id)
        .collect();
    assert!(!covers.is_empty(), "manhole covers");
    // Worn tops and the tar round them are their own looks.
    let names: Vec<String> = made(&world, path).into_iter().map(|(n, _)| n).collect();
    for look in ["ManholeTops", "ManholeSeams"] {
        assert!(names.iter().any(|n| n == look), "{look} in {names:?}");
    }
    let mut corners: Vec<Vec3> = Vec::new();
    for &covers in &covers {
        let part = world.get(covers).unwrap();
        assert_eq!(part.property("CanCollide"), Some(&Value::Bool(false)));
        let mesh = part.property("MeshId").and_then(Value::as_str).unwrap();
        let model = assets.model_blocking(mesh).unwrap();
        let (at, size) = (
            vector(&world, covers, "Position"),
            vector(&world, covers, "Size"),
        );
        corners.extend(
            model.primitives[0]
                .positions
                .iter()
                .map(|&p| Vec3::from(p) * size + at),
        );
    }
    let top = crate::paths::SURFACE_RISE;
    for (along, side) in [(-150.0f32, 1.0f32), (150.0, -1.0)] {
        let mine: Vec<&Vec3> = corners
            .iter()
            .filter(|p| (p.x - along).abs() < 2.0)
            .collect();
        assert!(!mine.is_empty(), "{along}");
        // Round its middle, 850 mm across at most, right of the line
        // (+Z going +X) on the first.
        let middle_z = side * across;
        assert!(
            mine.iter()
                .all(|p| ((p.x - along).powi(2) + (p.z - middle_z).powi(2)).sqrt() < 1.22),
            "{along}"
        );
        // Flush with the road: proud by a few millimetres, its frame
        // sunk into it below, all tipped with the road's camber (its
        // default 2% up from the gutter's lip).
        let edge = settings.width / 2.0 - crate::paths::GUTTER;
        let over = |p: &Vec3| p.y - 0.02 * (edge - p.z.abs()).max(0.0);
        let highest = mine.iter().map(|p| over(p)).fold(f32::MIN, f32::max);
        assert!(highest > top && highest < top + 0.03, "{highest}");
    }

    // A country road (no curbs), or a street with Manholes off, has none.
    for (name, value) in PathPreset::Road.properties() {
        set(&mut world, path, name, value);
    }
    assert!(generators.update(&mut world, &assets).is_empty());
    assert!(
        made(&world, path)
            .iter()
            .all(|(name, _)| name != "Manholes")
    );
    for (name, value) in PathPreset::Street.properties() {
        set(&mut world, path, name, value);
    }
    set(&mut world, path, "Manholes", Value::Bool(false));
    assert!(generators.update(&mut world, &assets).is_empty());
    assert!(
        made(&world, path)
            .iter()
            .all(|(name, _)| name != "Manholes")
    );
}

/// Every corner of `path`'s pieces named `name`, in world units, with its
/// normal in the world.
fn corners_named(
    world: &World,
    assets: &Assets,
    path: InstanceId,
    name: &str,
) -> Vec<(Vec3, Vec3)> {
    let mut out = Vec::new();
    for (piece, id) in made(world, path) {
        if piece != name {
            continue;
        }
        let mesh = world
            .get(id)
            .unwrap()
            .property("MeshId")
            .and_then(Value::as_str)
            .unwrap()
            .to_owned();
        let model = assets.model_blocking(&mesh).unwrap();
        let (center, size) = (vector(world, id, "Position"), vector(world, id, "Size"));
        for primitive in &model.primitives {
            // Its model is a unit box scaled by `size`, so its normals are
            // scaled the other way.
            for (p, n) in primitive.positions.iter().zip(&primitive.normals) {
                let normal = (Vec3::from(*n) / size.max(Vec3::splat(1e-6))).normalize();
                out.push((center + Vec3::from(*p) * size, normal));
            }
        }
    }
    out
}

#[test]
fn a_road_falls_from_its_crown_to_its_edges_with_its_paint_on_it() {
    // Paul's 2026-12-24 brief: configurable camber, so rain runs off.
    for camber in [2.0_f32, 0.0] {
        let mut world = World::new();
        let assets = Assets::new(std::env::temp_dir());
        let path = road(&mut world, &[(-60.0, 0.0, 0.0), (60.0, 0.0, 0.0)]);
        set(&mut world, path, "Width", Value::Number(20.0));
        set(
            &mut world,
            path,
            "Surface",
            item("TerrainPathSurface", "Asphalt"),
        );
        set(
            &mut world,
            path,
            "CenterLine",
            item("TerrainPathLine", "Solid"),
        );
        set(&mut world, path, "EdgeLines", Value::Bool(true));
        set(&mut world, path, "Camber", Value::Number(f64::from(camber)));
        let mut generators = Generators::default();
        let problems = generators.update(&mut world, &assets);
        assert!(problems.is_empty(), "{problems:?}");
        let slope = camber / 100.0;
        // The surface's top 10 units out each way: up `slope` a unit in.
        let top = |x: f32| SURFACE_RISE + slope * (10.0 - x.abs());
        let surface = corners_named(&world, &assets, path, "Surface");
        let tops: Vec<_> = surface.iter().filter(|(at, _)| at.y > 0.0).collect();
        assert!(tops.len() > 20, "{}", tops.len());
        for (at, normal) in &tops {
            assert!((at.y - top(at.z)).abs() < 1e-3, "camber {camber}: {at}");
            // Its normal square to the slope, leaning out from the crown.
            if normal.y > 0.5 && at.z.abs() > 0.5 && at.z.abs() < 9.5 {
                let lean = normal.z * at.z.signum() / normal.y;
                assert!(
                    (lean - slope).abs() < 1e-3,
                    "camber {camber}: {at} {normal}"
                );
            }
        }
        assert!(
            tops.iter().any(|(at, _)| at.z.abs() < 1e-3),
            "a corner on the crown"
        );
        // The edges stay where they were.
        assert!(
            tops.iter()
                .any(|(at, _)| (at.z.abs() - 10.0).abs() < 1e-3
                    && (at.y - SURFACE_RISE).abs() < 1e-3)
        );
        // The paint stands on it: its top as high over the surface under
        // it as on a flat road, across the crown too.
        for name in ["CenterLine", "WhiteLines"] {
            let paint = corners_named(&world, &assets, path, name);
            let paint_tops: Vec<_> = paint.iter().filter(|(_, n)| n.y > 0.5).collect();
            assert!(!paint_tops.is_empty(), "{name}");
            for (at, _) in paint_tops {
                let over = at.y - top(at.z);
                assert!(
                    (over - crate::roads::LINE_RISE as f32).abs() < 1e-3,
                    "camber {camber}: {name} at {at} is {over} over"
                );
            }
        }
        // The crown line's paint bends over it.
        if camber > 0.0 {
            let centre = corners_named(&world, &assets, path, "CenterLine");
            assert!(centre.iter().any(|(at, n)| n.y > 0.5 && at.z.abs() < 1e-3));
        }
    }
}

#[test]
fn a_highway_is_divided_by_a_median_barrier_with_its_lanes_each_side() {
    use crate::paths::PathPreset;
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = preset_road(&mut world, PathPreset::Highway);
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    assert!(settings.median);
    let mut lines = crate::roads::painted_lines(&settings);
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    let offsets: Vec<f64> = lines.iter().map(|l| l.0).collect();
    // Edge, lane, yellow by the barrier, the same mirrored: nothing in the
    // middle, where the barrier stands.
    assert_eq!(lines.len(), 6, "{offsets:?}");
    assert!(lines.iter().all(|l| l.0.abs() > 2.0), "{offsets:?}");
    let yellow: Vec<f64> = lines.iter().filter(|l| !l.3 && !l.1).map(|l| l.0).collect();
    assert_eq!(yellow.len(), 2, "{offsets:?}");
    // Each lane about 3.8 m (11 units) wide.
    let (inner, lane, edge) = (yellow[1], lines[4].0, lines[5].0);
    assert!(((lane - inner) - (edge - lane)).abs() < 1e-6);
    assert!((lane - inner - 11.0).abs() < 0.5, "{offsets:?}");

    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let names: Vec<String> = made(&world, path).into_iter().map(|(n, _)| n).collect();
    for piece in ["Surface", "CenterLine", "WhiteLines", "MedianBarrier"] {
        assert!(names.iter().any(|n| n == piece), "{piece}: {names:?}");
    }
}

#[test]
fn cobblestones_are_stone_and_an_alley_is_bare_concrete() {
    use crate::paths::PathPreset;
    use axcenity_core::Material;
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let cobbles = preset_road(&mut world, PathPreset::CobblestoneStreet);
    let alley = preset_road(&mut world, PathPreset::Alley);
    world
        .set_parent(world.get(alley).unwrap().parent().unwrap(), None)
        .unwrap();
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    // A MeshPart's material is its model's (as footsteps read it).
    let material = |world: &World, path: InstanceId, name: &str| {
        let piece = made(world, path)
            .into_iter()
            .find(|(n, _)| n == name)
            .unwrap()
            .1;
        let mesh = world
            .get(piece)
            .unwrap()
            .property("MeshId")
            .and_then(Value::as_str)
            .unwrap();
        let model = assets.model_blocking(mesh).unwrap();
        model.primitives[0].material.name.clone()
    };
    let names: Vec<String> = made(&world, cobbles).into_iter().map(|(n, _)| n).collect();
    // Unpainted, with curbs, sidewalks and storm drains.
    assert_eq!(
        names,
        [
            "Surface",
            "Curbs",
            "Sidewalks",
            "SidewalksPale",
            "SidewalksDeep",
            "StormDrainCurbBoxes",
            "StormDrainBoxTops",
            "StormDrains",
            "StormDrainTops",
            "StormDrainThroats",
            "StormDrainJoints",
            "StormDrainDirt"
        ]
    );
    assert_eq!(
        material(&world, cobbles, "Surface"),
        Material::Granite.model_material_name()
    );

    let workspace = world.workspace();
    world
        .set_parent(world.get(cobbles).unwrap().parent().unwrap(), None)
        .unwrap();
    world
        .set_parent(world.get(alley).unwrap().parent().unwrap(), Some(workspace))
        .unwrap();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let names: Vec<String> = made(&world, alley).into_iter().map(|(n, _)| n).collect();
    // With no curbs, it slopes into the ground each side (`EDGE_BANK`).
    assert_eq!(names, ["Surface", "Bank"]);
    assert_eq!(
        material(&world, alley, "Surface"),
        Material::Concrete.model_material_name()
    );
    // Its banks are soil.
    assert_eq!(
        material(&world, alley, "Bank"),
        Material::Sand.model_material_name()
    );
}

#[test]
fn a_boardwalk_lays_separate_boards_across_it_over_a_deck_that_is_walked_on() {
    use crate::paths::PathPreset;
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = preset_road(&mut world, PathPreset::Boardwalk);
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let pieces = made(&world, path);
    let names: Vec<&str> = pieces.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["Surface", "Boards"]);
    let piece = |name: &str| pieces.iter().find(|(n, _)| n == name).unwrap().1;
    let property =
        |name: &str, property: &str| world.get(piece(name)).unwrap().property(property).cloned();
    assert_eq!(property("Boards", "CanCollide"), Some(Value::Bool(false)));
    assert_eq!(property("Surface", "CanCollide"), Some(Value::Bool(true)));
    // The deck's top just under the boards' tops.
    let top = |name: &str| {
        let (center, size) = (
            vector(&world, piece(name), "Position"),
            vector(&world, piece(name), "Size"),
        );
        center.y + size.y / 2.0
    };
    let gap = top("Boards") - top("Surface");
    assert!(gap > 0.0 && gap < 0.05, "{gap}");

    // 120 units of boards 0.45 apart: about 266, told apart by the gaps
    // along the road between their two faces, front and back (in the
    // model's own frame).
    let mesh = property("Boards", "MeshId")
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap();
    let model = assets.model_blocking(&mesh).unwrap();
    let mut xs: Vec<f32> = model
        .primitives
        .iter()
        .flat_map(|p| p.positions.iter().map(|c| c[0]))
        .collect();
    xs.sort_by(f32::total_cmp);
    let run = xs.last().unwrap() - xs[0];
    let faces = 1 + xs
        .windows(2)
        .filter(|w| w[1] - w[0] > run / 120.0 * 0.03)
        .count();
    let boards = faces / 2;
    assert!((260..=270).contains(&boards), "{boards}");
    // Not all one length, so their ends don't line up.
    let zs: Vec<f32> = model
        .primitives
        .iter()
        .flat_map(|p| p.positions.iter().map(|c| c[2]))
        .collect();
    let mut ends: Vec<i64> = zs.iter().map(|z| (z * 1e4).round() as i64).collect();
    ends.sort_unstable();
    ends.dedup();
    assert!(
        ends.len() > boards,
        "{} board ends for {boards} boards",
        ends.len()
    );
}

#[test]
fn a_boardwalks_railing_posts_and_board_gaps_follow_its_settings() {
    use crate::paths::PathPreset;
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = preset_road(&mut world, PathPreset::Boardwalk);
    set(
        &mut world,
        path,
        "BoardwalkRailing",
        item("TerrainPathBoardwalkRailing", "Railing"),
    );
    set(&mut world, path, "PlankGap", Value::Number(0.2));
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let pieces = made(&world, path);
    let piece = |name: &str| {
        pieces
            .iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("no {name} in {pieces:?}"))
            .1
    };
    for name in ["BoardwalkPosts", "BoardwalkRails"] {
        let collides = world
            .get(piece(name))
            .unwrap()
            .property("CanCollide")
            .cloned();
        assert_eq!(collides, Some(Value::Bool(true)), "{name}");
    }
    let top = |name: &str| {
        let (center, size) = (
            vector(&world, piece(name), "Position"),
            vector(&world, piece(name), "Size"),
        );
        center.y + size.y / 2.0
    };
    // A guard's height over the boards, its cap rail on the posts.
    let high = top("BoardwalkPosts") - top("Boards");
    assert!((high - 1.07 / 0.35).abs() < 0.02, "{high}");
    let cap = top("BoardwalkRails") - top("BoardwalkPosts");
    assert!((cap - 0.038 / 0.35).abs() < 0.02, "{cap}");
    // Along the model's X (the road's 120 units, scaled to its box):
    // clusters of corners split by gaps, so posts every 5 units (25 down
    // each side, both sides at the same places) and boards 0.6 apart.
    let clusters = |name: &str, gap: f32| {
        let mesh = world
            .get(piece(name))
            .unwrap()
            .property("MeshId")
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap();
        let model = assets.model_blocking(&mesh).unwrap();
        let mut xs: Vec<f32> = model
            .primitives
            .iter()
            .flat_map(|p| p.positions.iter().map(|c| c[0]))
            .collect();
        xs.sort_by(f32::total_cmp);
        let run = xs.last().unwrap() - xs[0];
        1 + xs
            .windows(2)
            .filter(|w| w[1] - w[0] > run / 120.0 * gap)
            .count()
    };
    assert_eq!(clusters("BoardwalkPosts", 1.0), 25);
    let boards = clusters("Boards", 0.1) / 2;
    assert!((195..=202).contains(&boards), "{boards}");

    // Low posts over the edge board, no rails up high.
    set(
        &mut world,
        path,
        "BoardwalkRailing",
        item("TerrainPathBoardwalkRailing", "Posts"),
    );
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let pieces = made(&world, path);
    let top = |name: &str| {
        let id = pieces.iter().find(|(n, _)| n == name).unwrap().1;
        let (center, size) = (vector(&world, id, "Position"), vector(&world, id, "Size"));
        center.y + size.y / 2.0
    };
    let high = top("BoardwalkPosts") - top("Boards");
    assert!((high - 0.6 / 0.35).abs() < 0.02, "{high}");
    assert!(top("BoardwalkRails") < top("Boards") + 0.14 / 0.35 + 0.02);

    // None: bare edges, as a saved boardwalk has.
    set(
        &mut world,
        path,
        "BoardwalkRailing",
        item("TerrainPathBoardwalkRailing", "None"),
    );
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let names: Vec<String> = made(&world, path).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["Surface", "Boards"]);
}

#[test]
fn a_long_road_is_cut_into_stretches_that_together_make_it() {
    use crate::roads::{CHUNK, chunks, outlines};
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = road(&mut world, &[(-200.0, 5.0, 0.0), (200.0, 5.0, 0.0)]);
    street(&mut world, path);
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let pieces = made(&world, path);
    let surfaces: Vec<_> = pieces.iter().filter(|(n, _)| n == "Surface").collect();
    // 400 units: six stretches of 66.7, each a part of the same name.
    assert_eq!(surfaces.len(), 6, "{pieces:?}");
    let mut reach = Vec::new();
    for &(_, id) in &surfaces {
        let (center, size) = (vector(&world, *id, "Position"), vector(&world, *id, "Size"));
        assert!(
            size.x <= 2.0 * CHUNK as f32 && size.x >= CHUNK as f32 * 0.9,
            "{size}"
        );
        reach.push((center.x - size.x / 2.0, center.x + size.x / 2.0));
    }
    reach.sort_by(|a, b| a.0.total_cmp(&b.0));
    // End to end with no gap.
    assert!((reach[0].0 + 200.0).abs() < 0.5 && (reach[5].1 - 200.0).abs() < 0.5);
    for pair in reach.windows(2) {
        assert!(pair[1].0 <= pair[0].1 + 0.01, "{reach:?}");
    }
    // Cut by hand: every triangle and collision piece lands in one.
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let line: Vec<glam::DVec3> = [-200.0, 200.0]
        .map(|x| glam::DVec3::new(x, 5.0, 0.0))
        .to_vec();
    let (_, outline, _) = outlines(&settings).swap_remove(0);
    let how = axcenity_mesh_edit::profile::Sweep::default();
    let body = axcenity_mesh_edit::profile::sweep(&outline, &line, &how).unwrap();
    let whole = crate::roads::Piece {
        name: "Surface",
        body: body.clone(),
        material: axcenity_core::Material::Concrete,
        color: axcenity_core::Color3::new(0.3, 0.3, 0.3),
        variant: String::new(),
        collides: true,
        shadow: true,
        retroreflection: 0.0,
    };
    let cut = chunks(whole, &line);
    assert_eq!(cut.len(), 6);
    // Every stretch collides, its piece of the solid cut to it.
    let solids: Vec<usize> = cut.iter().map(|p| p.body.pieces.len()).collect();
    assert!(solids.iter().all(|&n| n == 1), "{solids:?}");
    let triangles: usize = cut.iter().map(|p| p.body.indices.len()).sum();
    let collision: usize = cut.iter().map(|p| p.body.pieces.len()).sum();
    // Cut where they cross a stretch's end, so at least as many.
    assert!(triangles >= body.indices.len(), "{triangles}");
    assert!(collision >= body.pieces.len(), "{collision}");
    // And the same area of surface seen from above.
    let area = |body: &axcenity_mesh_edit::profile::Body| -> f64 {
        body.indices
            .chunks_exact(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| {
                    let p = body.positions[i as usize];
                    glam::DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]))
                });
                (b - a).cross(c - a).length() / 2.0
            })
            .sum()
    };
    let cut_area: f64 = cut.iter().map(|p| area(&p.body)).sum();
    assert!(
        (cut_area - area(&body)).abs() < 1e-3 * area(&body),
        "{cut_area}"
    );
    // A short road stays whole.
    let short = [line[0], glam::DVec3::new(-200.0 + CHUNK * 1.9, 5.0, 0.0)];
    let piece = crate::roads::Piece {
        body: body.clone(),
        ..cut.into_iter().next().unwrap()
    };
    assert_eq!(chunks(piece, &short).len(), 1);
}

#[test]
fn a_curb_and_its_gutter_pan_are_street_sized_and_the_same_on_roads_and_corners() {
    use axcenity_core::units::METRES_PER_UNIT;
    let mut world = World::new();
    let workspace = world.workspace();
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(workspace)).unwrap();
    set(&mut world, path, "Curbs", Value::Bool(true));
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let gutter = f64::from(crate::paths::GUTTER);
    let curb = crate::roads::curb_profile(&settings, 0.0, gutter);
    let metres = |units: f64| units * METRES_PER_UNIT;
    // The pan: 300 to 450 mm across, its lip flush with the surface and
    // falling to the curb face, about 1 in 12.
    let lip = curb[6];
    let foot = curb[5];
    assert!((0.3..=0.46).contains(&metres(foot.x - lip.x)), "{curb:?}");
    assert!((lip.y - f64::from(SURFACE_RISE)).abs() < 1e-9, "{curb:?}");
    let fall = (lip.y - foot.y) / (foot.x - lip.x);
    assert!((0.06..=0.1).contains(&fall), "{fall}");
    // The curb: about 150 mm above the pan's lip, and about 150 mm across.
    let top = curb.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    assert!((0.13..=0.18).contains(&metres(top - lip.y)), "{top}");
    assert!((0.13..=0.18).contains(&metres(curb[1].x)), "{curb:?}");
    // Apply keeps the ground under the pan all the way to its foot,
    // deeper than the surface stands over the line.
    let half = f64::from(settings.width) / 2.0;
    for step in 0..=20 {
        let away = half - gutter + gutter * f64::from(step) / 20.0;
        let pan = lip.y - fall * (away - (half - gutter));
        let ground = f64::from(settings.ground_offset(away as f32 - 1e-4));
        assert!(ground < pan - 0.01, "{away}: ground {ground}, pan {pan}");
    }
    // Even drawn straight between two samples of an ordinary terrain (2
    // units apart), the nearer just inside the surface (at the line), the
    // ground at the pan's foot stays under it, where a curb ramp comes
    // down to it.
    let foot_share = gutter / 2.0;
    let between = foot_share * f64::from(crate::paths::UNDER_PAN);
    assert!(between < foot.y - 0.01, "{between} {foot:?}");
    // A road's own edge is the same outline moved out to its face.
    let edge = crate::roads::outlines(&settings)
        .into_iter()
        .find(|(name, _, _)| *name == "Curbs")
        .unwrap()
        .1;
    let moved: Vec<_> = curb.iter().map(|p| *p + glam::DVec2::X * half).collect();
    assert_eq!(edge.len(), moved.len());
    for (a, b) in edge.iter().zip(&moved) {
        assert!(a.distance(*b) < 1e-9, "{edge:?} {moved:?}");
    }
}

#[test]
fn a_streets_surface_and_curbs_mark_where_water_gathers_lowest_at_the_curb() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = road(&mut world, &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)]);
    street(&mut world, path);
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    // Every corner of the surface and curbs, in world units, with its marks.
    let mut marked = Vec::new();
    for (name, id) in made(&world, path) {
        let mesh = world
            .get(id)
            .unwrap()
            .property("MeshId")
            .and_then(Value::as_str)
            .unwrap()
            .to_owned();
        let model = assets.model_blocking(&mesh).unwrap();
        let (center, size) = (vector(&world, id, "Position"), vector(&world, id, "Size"));
        for primitive in &model.primitives {
            let marks = matches!(name.as_str(), "Surface" | "Curbs");
            assert_eq!(primitive.material.lowness_data, marks, "{name}");
            if !marks {
                assert!(primitive.colors.is_empty(), "{name}");
                continue;
            }
            assert_eq!(primitive.colors.len(), primitive.positions.len(), "{name}");
            for (p, c) in primitive.positions.iter().zip(&primitive.colors) {
                let at = center + Vec3::from(*p) * size;
                marked.push((name.clone(), at, *c));
            }
        }
    }
    let rise = crate::paths::SURFACE_RISE;
    let near = |name: &str, z: f32, top: bool| {
        marked
            .iter()
            .filter(|(n, at, _)| {
                n == name && (at.z.abs() - z).abs() < 0.2 && (at.y > rise - 0.15) == top
            })
            .map(|(_, _, c)| *c)
            .collect::<Vec<_>>()
    };
    // Dry on the crown, a little low in the wheel paths (1.9 out: a 8.7
    // lane's middle less 0.85 m), lowest at the curb's foot, and its top dry.
    let crown = near("Surface", 0.0, true);
    assert!(
        !crown.is_empty() && crown.iter().all(|c| c[0] < 0.05),
        "{crown:?}"
    );
    let wheels = near("Surface", 1.92, true);
    assert!(
        !wheels.is_empty()
            && wheels
                .iter()
                .all(|c| c[1] > 0.8 && (c[0] - 0.3).abs() < 0.06),
        "{wheels:?}"
    );
    let lip = near("Curbs", 8.7, true);
    assert!(
        !lip.is_empty() && lip.iter().all(|c| (c[0] - 0.15).abs() < 0.05),
        "{lip:?}"
    );
    let foot: Vec<_> = marked
        .iter()
        .filter(|(n, at, _)| n == "Curbs" && (at.z.abs() - 10.0).abs() < 0.05 && at.y < rise)
        .map(|(_, _, c)| *c)
        .collect();
    assert!(
        !foot.is_empty() && foot.iter().all(|c| c[0] > 0.95),
        "{foot:?}"
    );
    let curb_top: Vec<_> = marked
        .iter()
        .filter(|(n, at, _)| n == "Curbs" && at.y > rise + 0.2)
        .map(|(_, _, c)| *c)
        .collect();
    assert!(
        !curb_top.is_empty() && curb_top.iter().all(|c| c[0] == 0.0),
        "{curb_top:?}"
    );
    // Without curbs, the edges are where it's lowest.
    let mut plain = crate::paths::PathSettings::of(world.get(path).unwrap()).unwrap();
    plain.curbs = false;
    let (edge, _) = crate::roads::lowness(&plain, 10.0, 0.0);
    assert!((edge - 0.5).abs() < 1e-6, "{edge}");
}

#[test]
fn a_worn_road_skids_round_its_sharp_corner_and_only_there() {
    use crate::wear_decals::WearDecal;
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    // Along X, a sharp corner at the origin, then along Z.
    let corner = road(
        &mut world,
        &[(-150.0, 0.0, 0.0), (0.0, 0.0, 0.0), (0.0, 0.0, 150.0)],
    );
    street(&mut world, corner);
    set(&mut world, corner, "Wear", Value::Number(1.0));
    set(&mut world, corner, "TireWear", Value::Number(1.0));
    Generators::default().update(&mut world, &assets);
    let skids: Vec<Vec3> = made(&world, corner)
        .into_iter()
        .filter(|(name, _)| name == "Wear")
        .filter_map(|(_, id)| {
            let texture = world.get(id)?.property("Texture").and_then(Value::as_str)?;
            (WearDecal::from_picture(texture)?.0 == WearDecal::BendSkids)
                .then(|| vector(&world, id, "Position"))
        })
        .collect();
    assert!(!skids.is_empty());
    // Round the corner, not down the straights either side of it.
    for at in &skids {
        assert!(at.x > -90.0 && at.z < 90.0, "{at}");
    }
}

#[test]
fn a_gravel_road_spills_its_gravel_onto_the_asphalt_it_runs_onto() {
    use crate::wear_decals::WearDecal;
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    // A street along X, 20 wide; a gravel road coming down to it from +Z
    // and on across it.
    let asphalt = road(&mut world, &[(-80.0, 0.0, 0.0), (80.0, 0.0, 0.0)]);
    street(&mut world, asphalt);
    let gravel = road(&mut world, &[(0.0, 0.0, 80.0), (0.0, 0.0, -80.0)]);
    set(&mut world, gravel, "Width", Value::Number(12.0));
    set(&mut world, gravel, "Layer", Value::String("Gravel".into()));
    let line: Vec<Vec3> = crate::paths::road_line(&world, gravel, crate::roads::SPACING).unwrap();
    // It runs onto the asphalt at both edges, onto it each time.
    let edges = crate::roads::onto_asphalt(&world, &line);
    assert_eq!(edges.len(), 2, "{edges:?}");
    for (at, onto) in &edges {
        assert!(
            (at.z.abs() - 10.0).abs() < 0.05 && at.x.abs() < 0.01,
            "{at}"
        );
        assert!(onto.z * at.z < 0.0, "{at} {onto}");
    }
    set(&mut world, gravel, "Wear", Value::Number(1.0));
    Generators::default().update(&mut world, &assets);
    let fans: Vec<Vec3> = made(&world, gravel)
        .into_iter()
        .filter_map(|(_, id)| {
            let texture = world.get(id)?.property("Texture").and_then(Value::as_str)?;
            (WearDecal::from_picture(texture)?.0 == WearDecal::GravelFan)
                .then(|| vector(&world, id, "Position"))
        })
        .collect();
    assert!(!fans.is_empty());
    // On the asphalt, just inside its edges.
    for at in &fans {
        assert!(
            at.z.abs() < 10.0 && at.z.abs() > 3.0 && at.x.abs() < 0.01,
            "{at}"
        );
    }
}

#[test]
fn a_concrete_paths_edges_slope_into_the_ground_and_a_curbed_streets_dont() {
    // Lawn round 3 (2026-12-29): standing straight down, a path's side
    // showed as a dark band wherever the ground stood a little lower.
    let (wide, down) = crate::roads::EDGE_BANK;
    for (preset, banked) in [
        (crate::paths::PathPreset::ConcretePath, true),
        (crate::paths::PathPreset::Street, false),
    ] {
        let mut world = World::new();
        let assets = Assets::new(std::env::temp_dir());
        let path = preset_road(&mut world, preset);
        let mut generators = Generators::default();
        let problems = generators.update(&mut world, &assets);
        assert!(problems.is_empty(), "{problems:?}");
        let banks = corners_named(&world, &assets, path, "Bank");
        if !banked {
            assert!(banks.is_empty(), "{preset:?}");
            continue;
        }
        // Its top: its surface at its edges.
        let top = corners_named(&world, &assets, path, "Surface")
            .iter()
            .filter(|(p, _)| (p.z.abs() - 3.0).abs() < 1e-3)
            .map(|(p, _)| p.y)
            .fold(f32::MIN, f32::max);
        for side in [-1.0_f32, 1.0] {
            let at = |z: f32| {
                banks
                    .iter()
                    .filter(|(p, _)| (p.z - z).abs() < 1e-3)
                    .map(|(p, _)| p.y)
                    .fold(f32::MIN, f32::max)
            };
            // From the surface's edge, as high, down to its foot.
            assert!((at(3.0 * side) - top).abs() < 1e-3, "{side}: {top}");
            let foot = at((3.0 + wide as f32) * side);
            assert!(
                (top - foot - down as f32).abs() < 1e-3,
                "{side}: {top} {foot}"
            );
        }
        // Only seen, so grass grows up through it.
        let bank = made(&world, path)
            .into_iter()
            .find(|(name, _)| name == "Bank")
            .unwrap()
            .1;
        let collides = world
            .get(bank)
            .unwrap()
            .property("CanCollide")
            .and_then(Value::as_bool);
        assert_eq!(collides, Some(false));
    }
}
