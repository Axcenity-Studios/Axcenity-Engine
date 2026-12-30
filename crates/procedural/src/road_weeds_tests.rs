//! Weeds in a road's cracks: none until asked, more the weedier, standing
//! on what's laid (the gutter, the slabs, the curb's back), clear of where
//! another road comes in, the same each time.

use std::sync::Arc;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, TerrainData, Value, Vector3, World};
use glam::Vec3;

use super::KINDS;
use crate::Generators;
use crate::paths::{CURB_WIDTH, GUTTER, SURFACE_RISE};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// Flat ground at height 0 round the origin.
fn ground(world: &mut World) {
    let workspace = world.workspace();
    let terrain = world.create(ClassName::Terrain).unwrap();
    world.set_parent(terrain, Some(workspace)).unwrap();
    set(
        world,
        terrain,
        "Position",
        Value::Vector3(Vector3::new(0.0, -50.0, 0.0)),
    );
    set(
        world,
        terrain,
        "Size",
        Value::Vector3(Vector3::new(512.0, 100.0, 512.0)),
    );
    world.set_terrain(terrain, Arc::new(TerrainData::flat(129, 129, 0.5).unwrap()));
}

/// A street (asphalt 20 wide, curbs, 5-unit sidewalks) through `points`,
/// at `weeds`.
fn street(world: &mut World, points: &[(f32, f32)], weeds: f64) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for &(x, z) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, z)),
        );
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    set(world, path, "Width", Value::Number(20.0));
    set(
        world,
        path,
        "Surface",
        item("TerrainPathSurface", "Asphalt"),
    );
    set(world, path, "Curbs", Value::Bool(true));
    set(world, path, "SidewalkWidth", Value::Number(5.0));
    set(world, path, "Weeds", Value::Number(weeds));
    path
}

/// The weeds `path` grew: each one's foot (its box's bottom middle) and
/// its model.
fn weeds(world: &World, path: InstanceId) -> Vec<(Vec3, String)> {
    world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .filter_map(|&id| {
            let part = world.get(id).unwrap();
            if part.name() != crate::road_weeds::PIECE {
                return None;
            }
            let v = |name| {
                let v = part.property(name).and_then(Value::as_vector3).unwrap();
                Vec3::new(v.x, v.y, v.z)
            };
            let mesh = part
                .property("MeshId")
                .and_then(Value::as_str)
                .unwrap()
                .to_owned();
            let kind = KINDS
                .iter()
                .find(|w| w.model == mesh)
                .expect("one of the weeds");
            // The box's bottom is its foot's height plus the model's own
            // low point (a hair under its foot) at its scale.
            let (position, size) = (v("Position"), v("Size"));
            let scale = size.y / (kind.max.y - kind.min.y);
            let foot_y = position.y - (kind.min.y + kind.max.y) / 2.0 * scale;
            Some((Vec3::new(position.x, foot_y, position.z), mesh))
        })
        .collect()
}

fn grown(points: &[(f32, f32)], weedy: f64) -> Vec<(Vec3, String)> {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    ground(&mut world);
    let path = street(&mut world, points, weedy);
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    weeds(&world, path)
}

#[test]
fn a_street_grows_no_weeds_until_asked_and_more_the_weedier() {
    let line = [(-100.0, 0.0), (100.0, 0.0)];
    assert!(grown(&line, 0.0).is_empty(), "none at 0");
    let some = grown(&line, 0.3).len();
    let many = grown(&line, 1.0).len();
    assert!(some > 20, "{some} at 30%");
    assert!(many > 2 * some, "{many} at 100%, {some} at 30%");
    // Never more than a few a metre of street at its weediest (about
    // 70 m of it, both sides).
    assert!(many < 3000, "{many}");
}

#[test]
fn weeds_stand_on_the_gutter_the_curb_and_the_slabs_not_in_the_road() {
    let found = grown(&[(-100.0, 0.0), (100.0, 0.0)], 0.8);
    let half = 10.0;
    let curb_top = SURFACE_RISE + 0.45; // the default CurbHeight
    let (mut gutter, mut walk) = (0, 0);
    for (foot, mesh) in &found {
        let across = foot.z.abs();
        // Only on what's laid: from the asphalt's gutter seam out to the
        // sidewalk's back (a part's middle is a little off its foot).
        assert!(
            across >= half - GUTTER - 0.3 && across <= half + CURB_WIDTH + 5.0 + 0.3,
            "{foot} across the street"
        );
        // On it: the gutter's top (a little over the road's line) or the
        // curb's and the slabs' (a curb high), never under or floating.
        if across < half {
            assert!(
                foot.y > -0.1 && foot.y < SURFACE_RISE + 0.2,
                "{foot} in the gutter"
            );
            gutter += 1;
        } else {
            assert!(
                foot.y > curb_top - 0.2 && foot.y < curb_top + 0.2,
                "{foot} on the walk ({curb_top})"
            );
            walk += 1;
        }
        // The gutter's and joints' crack weeds are low ones.
        if across < half + CURB_WIDTH + 4.5 {
            assert!(
                !mesh.contains("SowThistle"),
                "{foot}: a sow thistle in a crack"
            );
        }
    }
    assert!(
        gutter > 20 && walk > 20,
        "{gutter} in the gutter, {walk} on the walk"
    );
    // Most of the gutter's at the curb's face, where the grit gathers.
    let at_face = found
        .iter()
        .filter(|(foot, _)| (foot.z.abs() - (half - 0.08)).abs() < 0.3)
        .count();
    assert!(
        at_face * 3 > gutter,
        "{at_face} of {gutter} at the curb's face"
    );
}

#[test]
fn weeds_keep_out_of_where_another_street_comes_in_and_grow_the_same_each_time() {
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    ground(&mut world);
    let across = street(&mut world, &[(-150.0, 0.0), (150.0, 0.0)], 1.0);
    let _side = street(&mut world, &[(40.0, 0.0), (40.0, 150.0)], 0.0);
    let problems = Generators::default().update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let found = weeds(&world, across);
    assert!(!found.is_empty());
    // The side street's mouth on the right (+Z) side: 40 ± its half width,
    // where the curb and sidewalk open for it.
    for (foot, _) in &found {
        if foot.z > 0.0 {
            assert!(
                (foot.x - 40.0).abs() > 8.0,
                "{foot} in the side street's mouth"
            );
        }
    }
    // The same road grows the same weeds.
    let mut again = World::new();
    ground(&mut again);
    let across_again = street(&mut again, &[(-150.0, 0.0), (150.0, 0.0)], 1.0);
    let _ = street(&mut again, &[(40.0, 0.0), (40.0, 150.0)], 0.0);
    Generators::default().update(&mut again, &assets);
    assert_eq!(found, weeds(&again, across_again));
}
