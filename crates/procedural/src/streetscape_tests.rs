//! The walking side of a street: sidewalk slabs, planting strips, tree
//! grates and curb ramps.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_mesh_edit::profile::Sweep;
use glam::{DVec2, DVec3, Vec3};

use crate::Generators;
use crate::paths::{CURB_WIDTH, PathSettings, SURFACE_RISE};
use crate::streetscape::{self, JOINT_SPACING};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A Spline through `points` with a TerrainPath in it, set up as a street
/// `width` across with curbs and 5-unit sidewalks.
fn street(world: &mut World, points: &[(f32, f32, f32)], width: f64) -> InstanceId {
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
    set(world, path, "Width", Value::Number(width));
    set(
        world,
        path,
        "Surface",
        item("TerrainPathSurface", "Asphalt"),
    );
    set(world, path, "Curbs", Value::Bool(true));
    set(world, path, "SidewalkWidth", Value::Number(5.0));
    path
}

fn child(world: &World, path: InstanceId, name: &str) -> Option<InstanceId> {
    world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .copied()
        .find(|&id| world.get(id).unwrap().name() == name)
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

/// A made piece's corners in the world.
fn corners(world: &World, assets: &Assets, id: InstanceId) -> Vec<Vec3> {
    let Some(Value::String(mesh)) = world.get(id).unwrap().property("MeshId") else {
        panic!("no mesh");
    };
    let model = assets.model_blocking(mesh).unwrap();
    let (at, size) = (vector(world, id, "Position"), vector(world, id, "Size"));
    model
        .primitives
        .iter()
        .flat_map(|p| p.positions.iter())
        .map(|q| at + Vec3::from(*q) * size)
        .collect()
}

#[test]
fn a_sidewalk_is_poured_as_slabs_with_joints_every_one_and_a_half_metres() {
    let run = [DVec3::ZERO, DVec3::new(30.0, 0.0, 0.0)];
    let outline = [
        DVec2::new(10.0, -1.0),
        DVec2::new(15.0, -1.0),
        DVec2::new(15.0, 0.5),
        DVec2::new(10.0, 0.5),
    ];
    let tones = streetscape::slabs(&outline, &run, false, &Sweep::default(), None).unwrap();
    // The slabs are shared among the tones, more than one of them used.
    assert!(tones.iter().filter(|t| !t.indices.is_empty()).count() > 1);
    let positions: Vec<[f32; 3]> = tones.iter().flat_map(|t| t.positions.clone()).collect();
    // Seven slabs over 30 units (4.29 apart), each its own solid.
    let count = (30.0 / JOINT_SPACING).round();
    assert_eq!(count, 7.0);
    let pitch = 30.0 / count;
    // No corner of a slab stands inside a joint.
    for k in 1..count as usize {
        let joint = k as f64 * pitch;
        assert!(
            positions.iter().all(|p| {
                let x = f64::from(p[0]);
                x <= joint - 0.039 || x >= joint - 1e-3
            }),
            "a slab reaches into the joint at {joint}"
        );
    }
    // The top's edges are rounded, as tooled: corners stand on a 12 mm
    // quarter circle, some between the side's top and the top's edge.
    let edge = 0.012 / 0.35;
    let rounded = |p: &[f32; 3]| {
        let (x, y) = (f64::from(p[2]), f64::from(p[1]));
        let (cx, cy) = (15.0 - edge, 0.5 - edge);
        let r = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
        x > cx + 1e-4 && y > cy + 1e-4 && (r - edge).abs() < 1e-4
    };
    assert!(positions.iter().any(rounded));
    // The slabs still run the whole length.
    let far = positions.iter().map(|p| p[0]).fold(f32::MIN, f32::max);
    assert!((far - 30.0).abs() < 1e-3, "{far}");
}

#[test]
fn a_paver_strip_stands_between_curb_and_sidewalk_with_tree_grates() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = street(&mut world, &[(-60.0, 0.0, 0.0), (60.0, 0.0, 0.0)], 20.0);
    set(&mut world, path, "Verge", Value::Number(4.0));
    set(
        &mut world,
        path,
        "VergeSurface",
        item("TerrainPathVerge", "Pavers"),
    );
    set(&mut world, path, "TreeGrateSpacing", Value::Number(25.0));
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");

    // The span reaches past the strip and the sidewalk.
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let curb_back = 10.0 + CURB_WIDTH;
    assert!((settings.span() - (curb_back + 4.0 + 5.0)).abs() < 1e-4);
    let verge = child(&world, path, "Verge").expect("a paver strip");
    let walk = child(&world, path, "Sidewalks").unwrap();
    let verge_z: Vec<f32> = corners(&world, &assets, verge)
        .iter()
        .map(|p| p.z.abs())
        .collect();
    let walk_z: Vec<f32> = corners(&world, &assets, walk)
        .iter()
        .map(|p| p.z.abs())
        .collect();
    let (lo, hi) = (
        verge_z.iter().copied().fold(f32::MAX, f32::min),
        verge_z.iter().copied().fold(f32::MIN, f32::max),
    );
    assert!((lo - curb_back).abs() < 0.01 && (hi - (curb_back + 4.0)).abs() < 0.01);
    let walk_lo = walk_z.iter().copied().fold(f32::MAX, f32::min);
    assert!((walk_lo - (curb_back + 4.0)).abs() < 0.01, "{walk_lo}");
    // Its pavers' top is the curb's.
    let top = corners(&world, &assets, verge)
        .iter()
        .map(|p| p.y)
        .fold(f32::MIN, f32::max);
    assert!((top - (SURFACE_RISE + 0.45)).abs() < 1e-3, "{top}");

    // Grates 25 apart each side, a pit under each, the strip open there.
    let grates = child(&world, path, "TreeGrates").expect("tree grates");
    assert!(child(&world, path, "TreePits").is_some());
    let at = corners(&world, &assets, grates);
    let spots = |side: f32| {
        let mut xs: Vec<i32> = at
            .iter()
            .filter(|p| p.z * side > 0.0)
            .map(|p| (p.x / 25.0).round() as i32)
            .collect();
        xs.sort_unstable();
        xs.dedup();
        xs
    };
    assert_eq!(spots(1.0), [-2, -1, 0, 1, 2], "{:?}", spots(1.0));
    assert_eq!(spots(-1.0), [-2, -1, 0, 1, 2]);
    // The strip is open over the middle grate, its pavers laid up to the
    // grate's frame on each side of it, and the frame stands round it.
    let pavers = corners(&world, &assets, verge);
    let middle = curb_back + 2.0;
    let (half, hole) = (0.6 / 0.35, 0.6 / 0.35 + 0.05 / 0.35);
    assert!(
        !pavers
            .iter()
            .any(|p| p.x.abs() < half - 0.01 && (p.z - middle).abs() < half - 0.01 && p.y > 0.3),
        "the strip is open over the middle grate"
    );
    assert!(
        pavers.iter().any(|p| p.x.abs() < hole + 0.01
            && (p.z - middle).abs() > hole - 0.01
            && p.y > 0.3
            && p.z > 0.0),
        "pavers beside the middle grate"
    );
    let frames = child(&world, path, "TreeGrateFrames").expect("grate frames");
    let frame = corners(&world, &assets, frames);
    assert!(frame.iter().any(|p| (p.x.abs() - hole).abs() < 0.01));
}

/// A made piece's triangles in the world.
fn triangles(world: &World, assets: &Assets, id: InstanceId) -> Vec<[Vec3; 3]> {
    let Some(Value::String(mesh)) = world.get(id).unwrap().property("MeshId") else {
        panic!("no mesh");
    };
    let model = assets.model_blocking(mesh).unwrap();
    let (at, size) = (vector(world, id, "Position"), vector(world, id, "Size"));
    model
        .primitives
        .iter()
        .flat_map(|p| {
            p.indices.chunks(3).map(|t| {
                std::array::from_fn(|k| at + Vec3::from(p.positions[t[k] as usize]) * size)
            })
        })
        .collect()
}

#[test]
fn a_grates_bars_never_meet_face_to_face_at_its_top() {
    for shape in ["Square", "Round"] {
        let mut world = World::new();
        let assets = Assets::new(std::env::temp_dir());
        let path = street(&mut world, &[(-60.0, 0.0, 0.0), (60.0, 0.0, 0.0)], 20.0);
        set(&mut world, path, "Verge", Value::Number(4.0));
        set(
            &mut world,
            path,
            "VergeSurface",
            item("TerrainPathVerge", "Pavers"),
        );
        set(&mut world, path, "TreeGrateSpacing", Value::Number(25.0));
        set(
            &mut world,
            path,
            "TreeGrateShape",
            item("TerrainPathTreeGrate", shape),
        );
        let mut generators = Generators::default();
        assert!(generators.update(&mut world, &assets).is_empty());
        let middle = 10.0 + CURB_WIDTH + 2.0;
        let grate = triangles(&world, &assets, child(&world, path, "TreeGrates").unwrap());
        let near: Vec<[Vec3; 3]> = grate
            .into_iter()
            .filter(|t| {
                t.iter()
                    .all(|p| p.x.abs() < 2.0 && (p.z - middle).abs() < 2.0)
            })
            .collect();
        let top = near.iter().flatten().map(|p| p.y).fold(f32::MIN, f32::max);
        // Faces at the grate's top, seen from above.
        let tops: Vec<[Vec3; 3]> = near
            .into_iter()
            .filter(|t| t.iter().all(|p| (p.y - top).abs() < 1e-4))
            .collect();
        assert!(!tops.is_empty());
        let inside = |t: &[Vec3; 3], x: f32, z: f32| {
            let side = |a: Vec3, b: Vec3| (b.x - a.x) * (z - a.z) - (b.z - a.z) * (x - a.x);
            let s = [side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0])];
            s.iter().all(|&v| v > 1e-6) || s.iter().all(|&v| v < -1e-6)
        };
        // No point of the top is covered by two faces there (one bar's
        // through another's), on a grid off the bars' edges.
        let mut x = -1.7 + 0.003_17;
        while x < 1.7 {
            let mut z = middle - 1.7 + 0.002_91;
            while z < middle + 1.7 {
                let over = tops.iter().filter(|t| inside(t, x, z)).count();
                assert!(over <= 1, "{shape}: {over} faces meet at ({x}, {z})");
                z += 0.013;
            }
            x += 0.013;
        }
    }
}

#[test]
fn a_round_grate_sits_in_a_round_frame_with_pavers_round_it() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = street(&mut world, &[(-60.0, 0.0, 0.0), (60.0, 0.0, 0.0)], 20.0);
    set(&mut world, path, "Verge", Value::Number(4.0));
    set(
        &mut world,
        path,
        "VergeSurface",
        item("TerrainPathVerge", "Pavers"),
    );
    set(&mut world, path, "TreeGrateSpacing", Value::Number(25.0));
    set(
        &mut world,
        path,
        "TreeGrateShape",
        item("TerrainPathTreeGrate", "Round"),
    );
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let middle = 10.0 + CURB_WIDTH + 2.0;
    let half = 0.6 / 0.35;
    let ring = |id: InstanceId| -> Vec<f32> {
        corners(&world, &assets, id)
            .iter()
            .filter(|p| p.x.abs() < 3.0 && p.z > 0.0)
            .map(|p| (p.x * p.x + (p.z - middle) * (p.z - middle)).sqrt())
            .collect()
    };
    // The grate's outer edge and its frame are round: their corners lie on
    // circles round the trunk, none past the frame.
    let grate = ring(child(&world, path, "TreeGrates").unwrap());
    let edge = grate.iter().copied().fold(f32::MIN, f32::max);
    assert!((edge - half).abs() < 0.01, "{edge}");
    let frame = ring(child(&world, path, "TreeGrateFrames").unwrap());
    let rim = frame.iter().copied().fold(f32::MIN, f32::max);
    assert!((rim - (half + 0.05 / 0.35)).abs() < 0.01, "{rim}");
    // Pavers fill the square round it right up to the frame.
    let verge = child(&world, path, "Verge").unwrap();
    let pavers = ring(verge);
    let nearest = pavers.iter().copied().fold(f32::MAX, f32::min);
    assert!((nearest - rim).abs() < 0.01, "{nearest}");
    // Every paver, in the strip and round the grate, lies in the same
    // courses: its texture is where it is along the road and out from it.
    let Some(Value::String(mesh)) = world.get(verge).unwrap().property("MeshId") else {
        panic!("no mesh");
    };
    let model = assets.model_blocking(mesh).unwrap();
    let (at, size) = (
        vector(&world, verge, "Position"),
        vector(&world, verge, "Size"),
    );
    for primitive in &model.primitives {
        for (q, uv) in primitive.positions.iter().zip(&primitive.uvs) {
            let p = at + Vec3::from(*q) * size;
            assert!((uv[0] * 8.0 - (p.x + 60.0)).abs() < 0.01, "{p} at {uv:?}");
            assert!((uv[1] * 8.0 - p.z.abs()).abs() < 0.01, "{p} at {uv:?}");
        }
    }
}

#[test]
fn a_grass_strip_has_soil_along_its_edges_and_mulch_stays_above_the_ground() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = street(&mut world, &[(-60.0, 0.0, 0.0), (60.0, 0.0, 0.0)], 20.0);
    set(&mut world, path, "Verge", Value::Number(4.0));
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    let soil = child(&world, path, "VergeSoil").expect("soil edges");
    assert_eq!(
        world.get(soil).unwrap().property("CanCollide"),
        Some(&Value::Bool(false))
    );
    let curb_back = 10.0 + CURB_WIDTH;
    let at = corners(&world, &assets, soil);
    let inner = at.iter().map(|p| p.z.abs()).fold(f32::MAX, f32::min);
    let outer = at.iter().map(|p| p.z.abs()).fold(f32::MIN, f32::max);
    assert!((inner - curb_back).abs() < 0.01 && (outer - (curb_back + 4.0)).abs() < 0.01);
    // Above the ground Apply lays there, just under the concrete's top.
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let ground = settings.ground_offset(curb_back + 2.0);
    let top = at.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    assert!(
        top > ground + 0.02 && top < ground + 0.04,
        "{top} over {ground}"
    );
    // Its edge on the grass's side wanders, and dips under the ground.
    let edges: Vec<f32> = at
        .iter()
        .filter(|p| p.z > 0.0 && p.z < curb_back + 1.0 && p.y < ground)
        .map(|p| p.z - curb_back)
        .collect();
    let (least, most) = edges
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &w| (a.min(w), b.max(w)));
    let soil = (0.05 / 0.35) as f32;
    assert!(least >= soil * 0.5 - 1e-3 && most <= soil * 1.5 + 1e-3);
    assert!(most - least > soil * 0.3, "{least} to {most}");
    // The sidewalk is drawn in its broom-finished concrete.
    let walk = child(&world, path, "Sidewalks").unwrap();
    assert_eq!(
        world.get(walk).unwrap().property("MaterialVariant"),
        Some(&Value::String(streetscape::SIDEWALK_MATERIAL.into()))
    );

    // A mulch strip: Apply's ground stays under the mulch's top.
    set(
        &mut world,
        path,
        "VergeSurface",
        item("TerrainPathVerge", "Mulch"),
    );
    assert!(generators.update(&mut world, &assets).is_empty());
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let mulch = child(&world, path, "Verge").expect("a mulch strip");
    let top = corners(&world, &assets, mulch)
        .iter()
        .map(|p| p.y)
        .fold(f32::MIN, f32::max);
    assert!(settings.ground_offset(curb_back + 2.0) < top - 0.01);
    assert!(child(&world, path, "VergeSoil").is_none());
}

#[test]
fn a_grass_strip_is_the_ground_with_no_strip_laid() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = street(&mut world, &[(-60.0, 0.0, 0.0), (60.0, 0.0, 0.0)], 20.0);
    set(&mut world, path, "Verge", Value::Number(4.0));
    let mut generators = Generators::default();
    assert!(generators.update(&mut world, &assets).is_empty());
    assert!(child(&world, path, "Verge").is_none());
    let walk = child(&world, path, "Sidewalks").unwrap();
    let inner = corners(&world, &assets, walk)
        .iter()
        .map(|p| p.z.abs())
        .fold(f32::MAX, f32::min);
    assert!((inner - (10.0 + CURB_WIDTH + 4.0)).abs() < 0.01, "{inner}");
}

/// Each pad's points: the pads of one piece split where they lie apart
/// (more than 0.4 units from any point of another).
fn pads_apart(points: &[Vec3]) -> Vec<Vec<Vec3>> {
    groups(points, 0.4)
}

/// `points` split where they lie apart: more than `gap` units (seen from
/// above) from any point of another group.
fn groups(points: &[Vec3], gap: f32) -> Vec<Vec<Vec3>> {
    let flat = |q: Vec3| glam::Vec2::new(q.x, q.z);
    let mut group: Vec<usize> = (0..points.len()).collect();
    fn root(group: &mut [usize], mut i: usize) -> usize {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    }
    for i in 0..points.len() {
        for j in i + 1..points.len() {
            if flat(points[i]).distance(flat(points[j])) < gap {
                let (a, b) = (root(&mut group, i), root(&mut group, j));
                group[a] = b;
            }
        }
    }
    let mut pads: std::collections::BTreeMap<usize, Vec<Vec3>> = Default::default();
    for (i, &p) in points.iter().enumerate() {
        let r = root(&mut group, i);
        pads.entry(r).or_default().push(p);
    }
    pads.into_values().collect()
}

#[test]
fn each_end_of_each_crosswalk_gets_a_ramp_and_pad_facing_it() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let (major, minor) = tee(&mut world);
    for road in [major, minor] {
        set(&mut world, road, "Crosswalks", Value::Bool(true));
    }
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    // The street's crosswalk stands far enough out to end at the corners'
    // curbs (its bars from z `near` to `far`): a pad at each end, within
    // the crosswalk, not at the corners' middles across both crossings
    // (2026-12-29).
    let bars = corners(
        &world,
        &assets,
        child(&world, minor, "Crosswalks").expect("the street's crosswalk"),
    );
    let (near, far) = bars.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
        (lo.min(p.z), hi.max(p.z))
    });
    assert!(near > 16.0 && far - near < 9.0, "{near} to {far}");
    let minor_pads = pads_apart(&corners(
        &world,
        &assets,
        child(&world, minor, "TactilePads").expect("the street's pads"),
    ));
    let centres = |pads: &[Vec<Vec3>]| -> Vec<Vec3> {
        pads.iter()
            .map(|pad| pad.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / pad.len() as f32)
            .collect()
    };
    assert_eq!(
        minor_pads.len(),
        2,
        "one at each end of the street's crosswalk: {:?}",
        centres(&minor_pads)
    );
    for pad in &minor_pads {
        assert!(
            pad.iter().all(|p| p.z > near && p.z < far),
            "within its crosswalk ({near} to {far}): {pad:?}"
        );
        assert!(pad.iter().all(|p| p.x.abs() > 10.0), "behind the curb");
    }
    // The avenue's crosswalks, one each side of the street's mouth just
    // past its corners, and across from it: a pad at each end of each,
    // on the avenue's straight curbs, within its crosswalk.
    let major_pads = pads_apart(&corners(
        &world,
        &assets,
        child(&world, major, "TactilePads").expect("the avenue's pads"),
    ));
    let middles: Vec<Vec3> = major_pads
        .iter()
        .map(|pad| pad.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / pad.len() as f32)
        .collect();
    assert_eq!(
        major_pads.len(),
        4,
        "two crosswalks, a pad at each end: {middles:?}"
    );
    for pad in &major_pads {
        let across = pad.iter().map(|p| p.z.abs());
        assert!(
            across
                .clone()
                .all(|z| z > 15.0 + CURB_WIDTH && z < 15.0 + CURB_WIDTH + 3.0)
        );
        assert!(
            pad.iter().all(|p| p.x.abs() > 22.0 && p.x.abs() < 31.6),
            "within its crosswalk"
        );
    }
    assert!(
        major_pads.iter().any(|pad| pad[0].z > 0.0) && major_pads.iter().any(|pad| pad[0].z < 0.0)
    );
    assert!(
        major_pads.iter().any(|pad| pad[0].x > 0.0) && major_pads.iter().any(|pad| pad[0].x < 0.0)
    );
    // The avenue's curb comes down to a lip at each.
    let curbs = corners(&world, &assets, child(&world, major, "Curbs").unwrap());
    let curb_top = SURFACE_RISE + 0.45;
    for pad in &major_pads {
        let middle = pad.iter().fold(Vec3::ZERO, |sum, p| sum + *p) / pad.len() as f32;
        let lowest_top = curbs
            .iter()
            .filter(|p| (p.x - middle.x).abs() < 1.0 && (p.z.abs() - 15.0).abs() < 0.3 && p.y > 0.0)
            .map(|p| p.y)
            .fold(f32::MIN, f32::max);
        assert!(lowest_top < curb_top - 0.3, "{lowest_top}");
    }
}

#[test]
fn a_tee_of_two_streets_as_the_road_tool_lays_them_has_a_pad_at_each_crosswalk_end() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let main = street(&mut world, &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)], 22.0);
    let side = street(&mut world, &[(0.0, 0.0, 100.0), (0.0, 0.0, 0.0)], 22.0);
    for road in [main, side] {
        for (name, value) in crate::paths::PathPreset::Street.properties() {
            set(&mut world, road, name, value);
        }
    }
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let pads = |road| {
        child(&world, road, "TactilePads").map_or(Vec::new(), |pads| corners(&world, &assets, pads))
    };
    // The main street's crosswalks' far ends lie on its own straight
    // curb: a pad each.
    assert_eq!(pads_apart(&pads(main)).len(), 2);
    // Both streets' crosswalks end near each corner, on its arc, which
    // the side street lays (both 22 wide; the side street's curb face at
    // x 11, the main street's at z 11): one dropped curb round each
    // corner, with a pad down to the side street's crosswalk (z 12 to
    // 20.6, running along X) and one down to the main street's (x 12 to
    // 20.6 out, running along Z). Their backs meet where the two ramps
    // share the corner's landing.
    let side_pads = pads(side);
    for sign in [1.0, -1.0] {
        let x = |p: &Vec3| p.x * sign;
        assert!(
            side_pads
                .iter()
                .any(|p| x(p) > 11.0 && x(p) < 15.5 && p.z > 16.5 && p.z < 20.6)
        );
        assert!(
            side_pads
                .iter()
                .any(|p| x(p) > 16.5 && x(p) < 20.6 && p.z > 11.0 && p.z < 15.5)
        );
        assert!(
            side_pads
                .iter()
                .filter(|p| x(p) > 0.0)
                .all(|p| x(p) > 11.0 && p.z > 11.0)
        );
    }
}

/// A 30-wide avenue along X and a 20-wide street coming up to it from +Z,
/// both with curbs and sidewalks.
#[test]
fn at_a_sixty_degree_tee_every_crosswalk_ends_at_a_curb_with_a_ramp_at_each_end() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    // Two like streets, the second coming in at 60 degrees: every way
    // stops, and each crosswalk stands just past where the other street's
    // edge leaves it. At the sharp corner the arc swings far out from
    // there, and both crosswalks once ended in the middle of the corner's
    // paving with no ramp at either (2026-12-30).
    let main = street(&mut world, &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)], 22.0);
    let (c, s) = (60f32.to_radians().cos(), 60f32.to_radians().sin());
    let side = street(
        &mut world,
        &[(-90.0 * c, 0.0, -90.0 * s), (0.0, 0.0, 0.0)],
        22.0,
    );
    for road in [main, side] {
        set(&mut world, road, "Crosswalks", Value::Bool(true));
    }
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    // (Every piece of that name each road makes.)
    let all = |name: &str| -> Vec<Vec3> {
        [main, side]
            .into_iter()
            .flat_map(|road| world.get(road).unwrap().children().to_vec())
            .filter(|&id| world.get(id).unwrap().name() == name)
            .flat_map(|piece| corners(&world, &assets, piece))
            .collect()
    };
    let flat = |q: Vec3| glam::Vec2::new(q.x, q.z);
    let middle =
        |points: &[Vec3]| points.iter().map(|&p| flat(p)).sum::<glam::Vec2>() / points.len() as f32;
    let pads: Vec<glam::Vec2> = pads_apart(&all("TactilePads"))
        .iter()
        .map(|pad| middle(pad))
        .collect();
    let curbs: Vec<glam::Vec2> = all("Curbs").into_iter().map(flat).collect();
    // Each crosswalk's bars, apart from the others' (a bar's corners are
    // its length, 8.6, apart along its road).
    let bars = all("Crosswalks");
    let walks: Vec<Vec<glam::Vec2>> = groups(&bars, 8.7)
        .into_iter()
        .map(|walk| walk.into_iter().map(flat).collect())
        .collect();
    assert_eq!(walks.len(), 3, "three crosswalks");
    assert_eq!(pads.len(), 6, "a pad at each end of each: {pads:?}");
    for walk in &walks {
        // Along its road: the way it's narrowest (its bars' length).
        let extent = |w: glam::Vec2| {
            let (lo, hi) = walk
                .iter()
                .map(|p| p.dot(w))
                .fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
            hi - lo
        };
        let along = (0..360)
            .map(|d| glam::Vec2::from_angle((d as f32 / 2.0).to_radians()))
            .min_by(|a, b| extent(*a).total_cmp(&extent(*b)))
            .unwrap();
        let across = glam::Vec2::new(along.y, -along.x);
        // Its middle: halfway between its sides each way.
        let half_way = |w: glam::Vec2| {
            let (lo, hi) = walk
                .iter()
                .map(|p| p.dot(w))
                .fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
            (lo + hi) / 2.0
        };
        let mid = across * half_way(across) + along * half_way(along);
        for sign in [1.0, -1.0] {
            let end = *walk
                .iter()
                .max_by(|a, b| {
                    ((**a - mid).dot(across) * sign).total_cmp(&((**b - mid).dot(across) * sign))
                })
                .unwrap();
            // Its end within the gutter and a little of a curb.
            let curb = curbs
                .iter()
                .map(|q| q.distance(end))
                .fold(f32::MAX, f32::min);
            assert!(curb < 4.0, "a crosswalk end at {end} is {curb} from a curb");
            // And a pad just behind it, inside the crosswalk.
            let reach = (end - mid).dot(across) * sign;
            let behind = pads.iter().any(|q| {
                let out = (*q - mid).dot(across) * sign - reach;
                (*q - mid).dot(along).abs() < 4.3 && out > 0.0 && out < 5.0
            });
            assert!(
                behind,
                "no pad behind the crosswalk end at {end} (middle {mid}, across {across}): {pads:?}"
            );
        }
    }
}

fn tee(world: &mut World) -> (InstanceId, InstanceId) {
    let major = street(world, &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)], 30.0);
    let minor = street(world, &[(0.0, 0.0, 100.0), (0.0, 0.0, 0.0)], 20.0);
    (major, minor)
}

#[test]
fn curbed_corners_get_a_ramp_down_to_the_gutter_with_a_tactile_pad() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let (_, minor) = tee(&mut world);
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let pads = child(&world, minor, "TactilePads").expect("tactile pads");
    let pad = corners(&world, &assets, pads);
    // One pad at each of the two corners, out at the corners' middles.
    assert!(pad.iter().any(|p| p.x > 5.0) && pad.iter().any(|p| p.x < -5.0));
    assert!(
        pad.iter().all(|p| p.z > 15.0 && p.x.abs() < 30.0),
        "near the mouth"
    );
    // Yellow, and nothing to trip on.
    let Some(Value::String(mesh)) = world.get(pads).unwrap().property("MeshId") else {
        panic!("no mesh");
    };
    let color = assets.model_blocking(mesh).unwrap().primitives[0]
        .material
        .base_color;
    assert!(color[0] > 0.7 && color[2] < 0.05, "{color:?}");
    assert_eq!(
        world.get(pads).unwrap().property("CanCollide"),
        Some(&Value::Bool(false))
    );
    // The curb comes down to a lip over the gutter at the ramp: the
    // lowest curb top near a pad is far below the curb's height.
    let curbs = corners(&world, &assets, child(&world, minor, "Curbs").unwrap());
    let middle = pad
        .iter()
        .copied()
        .filter(|p| p.x > 0.0)
        .fold(Vec3::ZERO, |sum, p| sum + p)
        / pad.iter().filter(|p| p.x > 0.0).count() as f32;
    let flat = |p: Vec3| glam::Vec2::new(p.x, p.z);
    let near: Vec<&Vec3> = curbs
        .iter()
        .filter(|p| flat(**p).distance(flat(middle)) < 2.5 && p.y > 0.0)
        .collect();
    let curb_top = SURFACE_RISE + 0.45;
    let highest = near.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    assert!(
        highest < curb_top - 0.3,
        "the curb by the pad stands {highest}, the curb's top is {curb_top}"
    );

    // Off, the corners keep their curb.
    set(&mut world, minor, "CurbRamps", Value::Bool(false));
    assert!(generators.update(&mut world, &assets).is_empty());
    assert!(child(&world, minor, "TactilePads").is_none());
}

#[test]
fn where_a_street_meets_a_bending_one_the_corners_asphalt_meets_both_without_a_seam() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    // A street bending through a tee, the side street bending into it, as
    // the road tool lays them (the roads thread's tee). The corners'
    // surfaces were laid with straight sides from the arcs, and the bent
    // edges came away from them by up to 0.25: an open seam showing the
    // crossing's core under it, or the ground (2026-12-30).
    let main = street(
        &mut world,
        &[(-60.0, 0.0, 0.0), (0.0, 0.0, 2.0), (60.0, 0.0, 0.0)],
        22.0,
    );
    let side = street(
        &mut world,
        &[(4.0, 0.0, 66.0), (8.0, 0.0, 34.0), (0.0, 0.0, 2.0)],
        22.0,
    );
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let mut faces: Vec<([Vec3; 3], String)> = Vec::new();
    for road in [main, side] {
        for &id in world.get(road).unwrap().children() {
            let piece = world.get(id).unwrap();
            if matches!(piece.property("MeshId"), Some(Value::String(_))) {
                let name = piece.name().to_owned();
                faces.extend(
                    triangles(&world, &assets, id)
                        .into_iter()
                        .map(|t| (t, name.clone())),
                );
            }
        }
    }
    // What's seen from above at x, z.
    let seen = |x: f32, z: f32| -> Option<&str> {
        let mut best: Option<(f32, &str)> = None;
        for (t, name) in &faces {
            let [a, b, c] = *t;
            let d = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
            if d.abs() < 1e-9 {
                continue;
            }
            let w0 = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / d;
            let w1 = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / d;
            if w0 < 0.0 || w1 < 0.0 || w0 + w1 > 1.0 {
                continue;
            }
            let y = w0 * a.y + w1 * b.y + (1.0 - w0 - w1) * c.y;
            if best.is_none_or(|(h, _)| y > h) {
                best = Some((y, name));
            }
        }
        best.map(|(_, name)| name)
    };
    // Across the main street's edge in the side street's mouth and either
    // side of it, 0.01 apart: nowhere more than 0.03 of the core or of
    // nothing shows.
    for x in (0..=16).map(|k| -26.0 + 52.0 * k as f32 / 16.0) {
        let mut open = 0;
        for k in 0..=250 {
            let z = 9.5 + 0.01 * k as f32;
            if matches!(seen(x, z), None | Some("CrossingFill")) {
                open += 1;
                assert!(open <= 3, "a seam at x {x} from z {:.2}", z - 0.03);
            } else {
                open = 0;
            }
        }
    }
}
