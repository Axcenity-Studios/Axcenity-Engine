//! Roads off the ground: a bridge passing over a road without meeting it,
//! and what Apply does to the ground under an embankment and a bridge.

use std::sync::Arc;

use axcenity_core::{ClassName, InstanceId, TerrainData, Value, Vector3, World};
use axcenity_terrain::Placement;

use crate::junctions::{self, Paved};
use crate::paths::{PathSettings, apply_line_held, road_line, road_line_held};
use crate::roads::SPACING;

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A Spline through `points` (each with its Elevation) with an asphalt
/// TerrainPath in it, `width` across.
fn road(world: &mut World, points: &[(f32, f32, f32, &str)], width: f32) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for &(x, y, z, elevation) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, y, z)),
        );
        set(world, point, "Elevation", item("RoadElevation", elevation));
        world.set_parent(point, Some(spline)).unwrap();
    }
    let path = world.create(ClassName::TerrainPath).unwrap();
    world.set_parent(path, Some(spline)).unwrap();
    set(world, path, "Width", Value::Number(f64::from(width)));
    set(
        world,
        path,
        "Surface",
        item("TerrainPathSurface", "Asphalt"),
    );
    path
}

/// A 256-unit flat terrain round the origin, 10 high.
fn flat(world: &mut World) -> InstanceId {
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
    world.set_terrain(terrain, Arc::new(TerrainData::flat(129, 129, 0.1).unwrap()));
    terrain
}

/// What `road` meets, laid out as the road maker does.
fn meetings(world: &World, road: InstanceId) -> (junctions::Cuts, usize) {
    let me = Paved::of(world, road, SPACING).unwrap();
    let all = Paved::all(world, SPACING);
    let (cuts, meetings) = junctions::layout(&me, &all, |paved, along| {
        let line = road_line(world, paved.id, SPACING).unwrap();
        junctions::height_at(paved, &line, along)
    });
    (cuts, meetings.len())
}

#[test]
fn a_bridge_passes_over_the_road_it_crosses_without_meeting_it() {
    let mut world = World::new();
    let avenue = road(
        &mut world,
        &[(-100.0, 0.0, 0.0, "Ground"), (100.0, 0.0, 0.0, "Ground")],
        30.0,
    );
    let bridge = road(
        &mut world,
        &[
            (0.0, 0.0, 100.0, "Ground"),
            (0.0, 20.0, 50.0, "Bridge"),
            (0.0, 20.0, -50.0, "Bridge"),
            (0.0, 0.0, -100.0, "Ground"),
        ],
        20.0,
    );
    // Over the avenue it stays up at its curve's height (a little over
    // its points', as a smooth curve swings past them).
    let line = road_line(&world, bridge, SPACING).unwrap();
    let over = line
        .iter()
        .min_by(|a, b| a.z.abs().total_cmp(&b.z.abs()))
        .unwrap();
    assert!(over.y > 19.5 && over.y < 23.0, "{over}");
    // Neither leaves anything out for the other.
    let (cuts, met) = meetings(&world, bridge);
    assert_eq!(met, 0);
    assert!(cuts.is_empty(), "{cuts:?}");
    let (cuts, met) = meetings(&world, avenue);
    assert_eq!(met, 0);
    assert!(cuts.is_empty(), "{cuts:?}");

    // The same road on the ground, at the avenue's height, meets it.
    let street = road(
        &mut world,
        &[(40.0, 0.0, 100.0, "Ground"), (40.0, 0.0, -100.0, "Ground")],
        20.0,
    );
    let (cuts, met) = meetings(&world, street);
    assert_eq!(met, 2, "it crosses: a mouth on each side");
    assert!(!cuts.sink.is_empty());
}

#[test]
fn a_bridge_and_a_road_at_its_height_meet() {
    // Two bridges crossing at the same height make a junction up there.
    let mut world = World::new();
    let lift = |x: f32, z: f32, e| (x, 20.0, z, e);
    road(
        &mut world,
        &[lift(-100.0, 0.0, "Bridge"), lift(100.0, 0.0, "Bridge")],
        30.0,
    );
    let other = road(
        &mut world,
        &[lift(0.0, 100.0, "Bridge"), lift(0.0, -100.0, "Bridge")],
        20.0,
    );
    let (_, met) = meetings(&world, other);
    assert_eq!(met, 2);
}

#[test]
fn automatic_points_lie_on_the_ground_or_hold_the_road_up_by_their_height() {
    use axcenity_core::spline::Elevation::{Bridge, Ground, Tunnel};
    let mut world = World::new();
    let land = flat(&mut world);
    // Two points raised 4 over flat ground 10 high: held up (on fill, as
    // it isn't high enough for a span), the ends on the ground.
    let path = road(
        &mut world,
        &[
            (-120.0, 10.0, 0.0, "Automatic"),
            (-60.0, 14.0, 0.0, "Automatic"),
            (60.0, 14.0, 0.0, "Automatic"),
            (120.0, 10.0, 0.0, "Automatic"),
        ],
        20.0,
    );
    set(&mut world, path, "Falloff", Value::Number(6.0));
    set(&mut world, path, "FollowGround", Value::Bool(true));
    let spline = world.get(path).unwrap().parent().unwrap();
    let picked = |world: &World| {
        let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
        crate::paths::point_elevations(world, &settings, spline)
    };
    assert_eq!(picked(&world), [Ground, Bridge, Bridge, Ground]);
    let middle = road_line(&world, path, 1.0).unwrap()[120];
    assert!(middle.y > 13.5 && middle.y < 15.5, "{middle}");
    // Apply fills the ground up under it, which doesn't bring it down to
    // the ground: the line stays, and so does what holds it up.
    let (moved, _) = moved_by_apply(&mut world, land, path);
    assert!(moved < 0.05, "the line moved {moved} after Apply");
    assert_eq!(picked(&world), [Ground, Bridge, Bridge, Ground]);

    // All on the ground: the same line as a road on the ground's.
    let mut lines = Vec::new();
    for elevation in ["Automatic", "Ground"] {
        let mut world = World::new();
        flat(&mut world);
        let path = road(
            &mut world,
            &[
                (-100.0, 10.4, 60.0, elevation),
                (0.0, 9.7, 60.0, elevation),
                (100.0, 10.2, 60.0, elevation),
            ],
            20.0,
        );
        set(&mut world, path, "FollowGround", Value::Bool(true));
        lines.push(road_line(&world, path, 1.0).unwrap());
    }
    assert_eq!(lines[0], lines[1]);

    // Deep under the ground: a tunnel.
    let mut world = World::new();
    flat(&mut world);
    let deep = road(
        &mut world,
        &[
            (-100.0, 10.0, -60.0, "Automatic"),
            (0.0, -15.0, -60.0, "Automatic"),
            (100.0, 10.0, -60.0, "Automatic"),
        ],
        20.0,
    );
    let settings = PathSettings::of(world.get(deep).unwrap()).unwrap();
    let spline = world.get(deep).unwrap().parent().unwrap();
    assert_eq!(
        crate::paths::point_elevations(&world, &settings, spline),
        [Ground, Tunnel, Ground]
    );
}

#[test]
fn an_embankment_fills_the_ground_with_sloped_sides_and_a_bridge_leaves_it() {
    for (elevation, filled) in [("Embankment", true), ("Bridge", false)] {
        let mut world = World::new();
        let land = flat(&mut world);
        let path = road(
            &mut world,
            &[
                (-110.0, 10.0, 0.0, "Ground"),
                (-50.0, 30.0, 0.0, elevation),
                (50.0, 30.0, 0.0, elevation),
                (110.0, 10.0, 0.0, "Ground"),
            ],
            10.0,
        );
        set(&mut world, path, "FollowGround", Value::Bool(true));
        let (line, held) = road_line_held(&world, path, 1.0).unwrap();
        // At the curve's height (a smooth curve swings a little past its
        // points').
        let middle = line[line.len() / 2];
        assert!(middle.y > 29.5 && middle.y < 33.0, "{middle}");
        // The ends are on the ground.
        assert!((line[0].y - 10.0).abs() < 0.1, "{}", line[0]);

        let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
        let placement = Placement::of(world.get(land).unwrap()).unwrap();
        let mut data = TerrainData::clone(world.terrain(land).unwrap());
        apply_line_held(&mut data, &placement, &line, &held, &settings, None, None);
        let ground = |z: f32| placement.ground_y(&data, 0.0, z).unwrap();
        if filled {
            // Up to the road under it, then 1 in 2 down its side, and the
            // ground as it was past the foot.
            let top = middle.y;
            assert!((ground(0.0) - top).abs() < 0.1, "{} {top}", ground(0.0));
            let side = ground(5.0 + 10.0);
            assert!((side - (top - 5.0)).abs() < 0.6, "{side} {top}");
            assert!((ground(5.0 + 50.0) - 10.0).abs() < 1e-3);
        } else {
            assert!((ground(0.0) - 10.0).abs() < 1e-3, "{}", ground(0.0));
        }
    }
}

#[test]
fn apply_holds_the_ground_up_behind_a_retaining_wall() {
    let mut world = World::new();
    // Flat at 10 on the road's left (-Z), climbing on its right (+Z) from
    // 12 units out.
    let land = flat(&mut world);
    let mut data = TerrainData::clone(world.terrain(land).unwrap());
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..129 {
        for x in 0..129 {
            let wz = z as f32 * 2.0 - 128.0;
            heights[z * 129 + x] = (10.0 + (wz - 12.0).max(0.0) * 0.8) / 100.0;
        }
    }
    world.set_terrain(land, Arc::new(data));
    let path = road(
        &mut world,
        &[(-100.0, 10.0, 0.0, "Ground"), (100.0, 10.0, 0.0, "Ground")],
        20.0,
    );
    set(&mut world, path, "Falloff", Value::Number(8.0));
    let placement = Placement::of(world.get(land).unwrap()).unwrap();
    let apply = |world: &World, walls: bool| {
        let mut settings = PathSettings::of(world.get(path).unwrap()).unwrap();
        if walls {
            settings.walls = [Some(12.9), Some(12.9)];
        }
        let (line, held) = road_line_held(world, path, 1.0).unwrap();
        let mut data = TerrainData::clone(world.terrain(land).unwrap());
        apply_line_held(&mut data, &placement, &line, &held, &settings, None, None);
        data
    };
    let ground = |data: &TerrainData, z: f32| placement.ground_y(data, 0.0, z).unwrap();
    let before = TerrainData::clone(world.terrain(land).unwrap());
    // Without walls the falloff blends the bank down towards the road.
    let open = apply(&world, false);
    assert!(ground(&open, 14.0) < ground(&before, 14.0) - 0.5);
    // With them, the bank behind the wall's back stays where it was, and
    // the flat side (no higher than the road) is shaped as before.
    let walled = apply(&world, true);
    assert!((ground(&walled, 14.0) - ground(&before, 14.0)).abs() < 1e-3);
    assert!((ground(&walled, -16.0) - ground(&open, -16.0)).abs() < 1e-3);
    // In front of the wall the road's ground is laid as before.
    assert!((ground(&walled, 4.0) - ground(&open, 4.0)).abs() < 1e-3);
}

/// `path`'s line, then the ground applied under it and the line read
/// again: how far any point of it moved.
fn moved_by_apply(world: &mut World, land: InstanceId, path: InstanceId) -> (f32, Vec<glam::Vec3>) {
    let placement = Placement::of(world.get(land).unwrap()).unwrap();
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let (line, held) = road_line_held(world, path, 1.0).unwrap();
    let mut data = TerrainData::clone(world.terrain(land).unwrap());
    apply_line_held(&mut data, &placement, &line, &held, &settings, None, None);
    world.set_terrain(land, Arc::new(data));
    let again = road_line(world, path, 1.0).unwrap();
    assert_eq!(line.len(), again.len());
    let moved = line
        .iter()
        .zip(&again)
        .map(|(a, b)| (a.y - b.y).abs())
        .fold(0.0, f32::max);
    (moved, again)
}

#[test]
fn a_ramp_that_follows_the_ground_stays_put_once_its_embankment_is_applied() {
    let mut world = World::new();
    let land = flat(&mut world);
    let path = road(
        &mut world,
        &[
            (-120.0, 10.0, 0.0, "Ground"),
            (-60.0, 30.0, 0.0, "Embankment"),
            (60.0, 30.0, 0.0, "Embankment"),
            (120.0, 10.0, 0.0, "Ground"),
        ],
        20.0,
    );
    set(&mut world, path, "Falloff", Value::Number(6.0));
    set(&mut world, path, "FollowGround", Value::Bool(true));
    let (moved, _) = moved_by_apply(&mut world, land, path);
    assert!(moved < 0.05, "the line moved {moved} after Apply");
}

#[test]
fn a_cutting_down_to_a_tunnel_stays_put_and_out_of_the_ground_once_applied() {
    let mut world = World::new();
    // A hill 55 high over the middle, falling to the plain (10) by 80 out.
    let land = flat(&mut world);
    let mut data = TerrainData::clone(world.terrain(land).unwrap());
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..129 {
        for x in 0..129 {
            let wx = (x as f32 * 2.0 - 128.0).abs();
            let height = 10.0 + 45.0 * (1.0 - ((wx - 30.0) / 50.0).clamp(0.0, 1.0));
            heights[z * 129 + x] = height / 100.0;
        }
    }
    world.set_terrain(land, Arc::new(data));
    let path = road(
        &mut world,
        &[
            (-120.0, 10.0, 0.0, "Ground"),
            (-50.0, 10.0, 0.0, "Tunnel"),
            (50.0, 10.0, 0.0, "Tunnel"),
            (120.0, 10.0, 0.0, "Ground"),
        ],
        20.0,
    );
    set(&mut world, path, "Falloff", Value::Number(6.0));
    set(&mut world, path, "FollowGround", Value::Bool(true));
    let (moved, line) = moved_by_apply(&mut world, land, path);
    assert!(moved < 0.1, "the line moved {moved} after Apply");
    // In the cutting in front of each portal (where the hill stood less
    // than a tunnel's cover over it) the road is above the ground Apply
    // cut, not buried in it.
    let hill = |x: f32| 10.0 + 45.0 * (1.0 - ((x.abs() - 30.0) / 50.0).clamp(0.0, 1.0));
    let placement = Placement::of(world.get(land).unwrap()).unwrap();
    let data = world.terrain(land).unwrap();
    let cutting: Vec<_> = line
        .iter()
        .filter(|p| hill(p.x) > p.y + 1.0 && hill(p.x) - p.y < crate::elevation::TUNNEL_COVER - 1.0)
        .collect();
    assert!(cutting.len() > 10, "{}", cutting.len());
    // (but for the cells opened under each portal's face)
    let mut drawn = 0;
    for point in cutting {
        let Some(ground) = placement.ground_y(data, point.x, point.z) else {
            continue;
        };
        drawn += 1;
        assert!(ground < point.y + 0.2, "buried at {point}: ground {ground}");
    }
    assert!(drawn > 10, "{drawn}");
}

#[test]
fn a_raised_road_keeps_the_ground_level_under_its_barriers_before_its_sides_slope() {
    let mut world = World::new();
    let land = flat(&mut world);
    let path = road(
        &mut world,
        &[
            (-110.0, 10.0, 0.0, "Ground"),
            (-50.0, 30.0, 0.0, "Embankment"),
            (50.0, 30.0, 0.0, "Embankment"),
            (110.0, 10.0, 0.0, "Ground"),
        ],
        20.0,
    );
    set(
        &mut world,
        path,
        "Barrier",
        item("TerrainPathBarrier", "Guardrail"),
    );
    let instance = world.get(path).unwrap();
    let shelf = crate::road_props::shelf_sides(instance);
    let mut settings = PathSettings::of(instance).unwrap();
    // Out past the guardrail, 2 past the road's edge.
    assert!(shelf.iter().all(|&s| s > 10.0 + 2.0), "{shelf:?}");
    settings.shelf = shelf;
    let (line, held) = road_line_held(&world, path, 1.0).unwrap();
    let top = line[line.len() / 2].y;
    let placement = Placement::of(world.get(land).unwrap()).unwrap();
    let mut data = TerrainData::clone(world.terrain(land).unwrap());
    apply_line_held(&mut data, &placement, &line, &held, &settings, None, None);
    let ground = |z: f32| placement.ground_y(&data, 0.0, z).unwrap();
    for z in [12.0, shelf[1] - 0.5] {
        assert!((ground(z) - top).abs() < 0.2, "at {z}: {} {top}", ground(z));
        assert!(
            (ground(-z) - top).abs() < 0.2,
            "at -{z}: {} {top}",
            ground(-z)
        );
    }
    // Then 1 in 2 down to the plain.
    let side = ground(shelf[1] + 10.0);
    assert!((side - (top - 5.0)).abs() < 0.8, "{side} {top}");
}
