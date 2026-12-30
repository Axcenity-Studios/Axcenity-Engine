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
    assert_eq!(
        names,
        [
            "Guardrails",
            "GuardrailSoil",
            "GuardrailGrass",
            "GuardrailPosts",
            "GuardrailBlockouts",
            "GuardrailBolts"
        ]
    );
    // Galvanized steel, the posts and bolts weathered.
    assert_eq!(pieces[0].variant, road_props::GALVANIZED_MATERIAL);
    assert_eq!(pieces[3].variant, road_props::WEATHERED_MATERIAL);
    let rails = points(&pieces[0]);
    // Both sides, 2 units past the asphalt's edge (10 out), the beam's
    // crests towards the road.
    let right: Vec<&DVec3> = rails.iter().filter(|p| p.z > 0.0).collect();
    let left: Vec<&DVec3> = rails.iter().filter(|p| p.z < 0.0).collect();
    assert!(!right.is_empty() && !left.is_empty());
    // (The nearest steel is a splice's lapped panel, one thickness in
    // front of the rail.)
    let lapped = 12.0 - 6.0 / 350.0;
    let nearest = right.iter().map(|p| p.z).fold(f64::MAX, f64::min);
    assert!((nearest - lapped).abs() < 2e-3, "{nearest}");
    let nearest = left.iter().map(|p| -p.z).fold(f64::MAX, f64::min);
    assert!((nearest - lapped).abs() < 2e-3, "{nearest}");
    // In the middle the W-beam is 310 mm tall, its top 787 mm up (AASHTO
    // M180 at today's mounting height); at the ends it goes into the
    // ground, flaring away from the road.
    // (A straight sweep keeps only its ends' points: the bends' tops,
    // where the mitre tilts the beam a little.)
    let mm = 1.0 / 350.0;
    let middle: Vec<&&DVec3> = right.iter().filter(|p| p.x.abs() < 90.01).collect();
    let low = middle.iter().map(|p| p.y).fold(f64::MAX, f64::min);
    let high = middle.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    assert!(
        (low - (5.0 + 477.0 * mm)).abs() < 0.02 && (high - (5.0 + 787.0 * mm)).abs() < 0.02,
        "{low} {high}"
    );
    let first = right.iter().map(|p| p.x).fold(f64::MAX, f64::min);
    let end: Vec<&&DVec3> = right.iter().filter(|p| p.x < first + 0.5).collect();
    let top = end.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    let flare = end.iter().map(|p| p.z).fold(f64::MAX, f64::min);
    assert!(first < -99.0, "{first}");
    assert!(top < 4.5, "the beam's end is buried: {top}");
    assert!(flare > 12.9, "the end flares away from the road: {flare}");
    // W6×9 posts 1.905 m apart each side, an I of three bars each, behind
    // their blockouts (an I as well); everything collides but the soil and
    // the bolts.
    let posts = &pieces[3];
    let count = posts.body.pieces.len() / 3;
    assert!((64..=70).contains(&count), "{count} posts");
    let behind = points(posts)
        .iter()
        .filter(|p| p.z > 0.0)
        .map(|p| p.z)
        .fold(f64::MAX, f64::min);
    let blockout = (83.0 + 20.0 + 200.0) * mm;
    assert!((behind - (12.0 + blockout)).abs() < 1e-3, "{behind}");
    // A blockout on each, but for the short posts hidden behind the rail
    // where it bends down.
    let blockouts = pieces[4].body.pieces.len() / 3;
    assert!(
        blockouts < count && blockouts + 8 >= count,
        "{blockouts} of {count}"
    );
    // Posts and blockouts stand over the rail's top, so their I shows.
    let rail_top = 5.0 + 787.0 * mm;
    let post_top = points(posts).iter().map(|p| p.y).fold(f64::MIN, f64::max);
    let block_top = points(&pieces[4])
        .iter()
        .map(|p| p.y)
        .fold(f64::MIN, f64::max);
    assert!(
        post_top > rail_top + 0.1 && block_top > rail_top + 0.05,
        "{post_top} {block_top}"
    );
    let colliding: Vec<bool> = pieces.iter().map(|p| p.collides).collect();
    assert_eq!(colliding, [true, false, false, true, true, false]);
    // Each end goes into a heap of soil on the ground, a hand high, with
    // tufts of grass round it.
    let soil = points(&pieces[1]);
    assert!(soil.iter().any(|p| p.x < -90.0) && soil.iter().any(|p| p.x > 90.0));
    assert!(
        soil.iter().all(|p| p.y > 4.9 && p.y < 5.45),
        "on the ground"
    );
    let heap = soil.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    assert!(heap > 5.25, "heaped up: {heap}");
    assert!(!pieces[2].body.indices.is_empty());
    for piece in &pieces {
        eprintln!(
            "{}: {} triangles per 100 units of road (both sides)",
            piece.name,
            piece.body.indices.len() / 3 / 2
        );
    }

    // Where the ground falls away beside the road (1.5 under its line),
    // the ends reach down into it, and the soil lies on it.
    let low = road_props::pieces(
        &path_settings,
        &props,
        &line,
        false,
        &Cuts::default(),
        |_| Some(3.5),
    )
    .unwrap();
    let rails = points(&low[0]);
    let deepest = rails.iter().map(|p| p.y).fold(f64::MAX, f64::min);
    assert!(deepest < 3.5 - 0.3, "the end is buried: {deepest}");
    let soil = points(&low[1]);
    assert!(
        soil.iter().all(|p| p.y > 3.4 && p.y < 3.95),
        "on the low ground"
    );
}

#[test]
fn a_rounded_end_curls_the_rail_back_away_from_the_road() {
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
        "BarrierEnds",
        item("TerrainPathBarrierEnds", "Rounded"),
    );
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
    let names: Vec<&str> = pieces.iter().map(|p| p.name).collect();
    assert_eq!(
        names,
        [
            "Guardrails",
            "GuardrailPosts",
            "GuardrailBlockouts",
            "GuardrailBolts"
        ]
    );
    // Level to its ends, which curl round past them and back, away from
    // the road: a 300 mm curl to the crests.
    let mm = 1.0 / 350.0;
    let rail = points(&pieces[0]);
    let level: Vec<&DVec3> = rail.iter().filter(|p| p.x.abs() < 99.9).collect();
    let low = level.iter().map(|p| p.y).fold(f64::MAX, f64::min);
    assert!((low - (5.0 + 477.0 * mm)).abs() < 0.02, "{low}");
    // The shoe is a flat sheet as tall as the rail, lapped over its face
    // a splice's length and bolted there.
    let shoe: Vec<&DVec3> = rail.iter().filter(|p| p.x < -100.1).collect();
    let shoe_low = shoe.iter().map(|p| p.y).fold(f64::MAX, f64::min);
    let shoe_high = shoe.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    assert!((shoe_low - low).abs() < 1.0 * mm, "{shoe_low}");
    assert!(
        (shoe_high - low - 310.0 * mm).abs() < 1.0 * mm,
        "{shoe_high}"
    );
    let near = rail.iter().map(|p| p.z).fold(f64::MAX, f64::min);
    let lapped = rail
        .iter()
        .filter(|p| p.z < near + 1.0 * mm)
        .map(|p| p.x)
        .fold(f64::MIN, f64::max);
    assert!(lapped > -100.0 + 300.0 * mm, "{lapped}");
    let bolts = points(&pieces[3]);
    let on_lap = bolts
        .iter()
        .filter(|p| p.x > -100.0 && p.x < -100.0 + 300.0 * mm && p.z < near)
        .count();
    assert!(on_lap > 0, "no bolts on the lap");
    let past = rail.iter().map(|p| p.x).fold(f64::MAX, f64::min);
    assert!(past < -100.0 - 250.0 * mm, "{past}");
    let back = rail
        .iter()
        .filter(|p| p.x < -99.8)
        .map(|p| p.z)
        .fold(f64::MIN, f64::max);
    assert!(back > 12.0 + 600.0 * mm, "{back}");
}

#[test]
fn a_thrie_beam_ends_in_extruder_heads_with_chevron_plates() {
    let mut world = World::new();
    let path = road(&mut world, &[(-100.0, 5.0, 0.0), (100.0, 5.0, 0.0)]);
    country(&mut world, path);
    set(
        &mut world,
        path,
        "Barrier",
        item("TerrainPathBarrier", "ThrieBeam"),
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
        "BarrierEnds",
        item("TerrainPathBarrierEnds", "ExtruderHead"),
    );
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
    let named = |name: &str| {
        pieces
            .iter()
            .find(|p| p.name == name)
            .unwrap_or_else(|| panic!("no {name}"))
    };
    // A 508 mm beam of three crests, its top 864 mm up, all along: it
    // isn't turned down.
    let mm = 1.0 / 350.0;
    let rail = points(named("Guardrails"));
    let low = rail.iter().map(|p| p.y).fold(f64::MAX, f64::min);
    let high = rail.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    assert!((low - (5.0 + 356.0 * mm)).abs() < 1e-3, "{low}");
    assert!((high - (5.0 + 864.0 * mm)).abs() < 1e-3, "{high}");
    // A head at each end, its plate facing along the road away from the
    // rail, striped in yellow and black.
    let heads = points(named("GuardrailTerminals"));
    let west = heads.iter().map(|p| p.x).fold(f64::MAX, f64::min);
    let east = heads.iter().map(|p| p.x).fold(f64::MIN, f64::max);
    assert!(west < -99.9 && east > 99.9, "{west} {east}");
    let yellow = named("GuardrailChevrons");
    let black = named("GuardrailChevronsDark");
    assert!(!yellow.body.indices.is_empty() && !black.body.indices.is_empty());
    // The yellow is reflective sheeting, the black isn't.
    assert!(yellow.retroreflection > 0.5 && black.retroreflection == 0.0);
    // The impact faces face along the road; the markers on the rail
    // behind them face the road.
    let along: Vec<f32> = yellow
        .body
        .normals
        .iter()
        .map(|n| n[0])
        .filter(|x| x.abs() > 0.99)
        .collect();
    assert!(along.iter().any(|&x| x < 0.0) && along.iter().any(|&x| x > 0.0));
    assert!(yellow.body.normals.iter().any(|n| n[2] < -0.99));
    // Every stripe's triangles face the way its normals say (a clipped
    // band's first corners can lie in a line).
    for stripe in [yellow, black] {
        let p = points(stripe);
        for t in stripe.body.indices.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| p[i as usize]);
            let n = stripe.body.normals[t[0] as usize];
            let n = DVec3::new(f64::from(n[0]), f64::from(n[1]), f64::from(n[2]));
            assert!((b - a).cross(c - a).dot(n) >= 0.0, "a stripe faces away");
        }
    }
    // Under each head a post with a ground strut, and an anchor cable.
    assert!(named("GuardrailPosts").collides && !named("GuardrailBolts").collides);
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
    let names: Vec<&str> = pieces.iter().map(|p| p.name).collect();
    assert_eq!(
        names,
        [
            "ConcreteBarriers",
            "ConcreteBarrierHoles",
            "ConcreteBarrierJoints",
            "ConcreteBarrierPins",
            "BarrierReflectorClips",
            "BarrierReflectors"
        ]
    );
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
    let tops = all
        .iter()
        .filter(|p| (p.y - 813.0 / 350.0).abs() < 1e-3)
        .count();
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
    assert_eq!(pieces[0].name, "MedianBarrier");
    let middle = points(&pieces[0]);
    assert!(middle.iter().all(|p| p.z.abs() < 1.0));
    assert!(middle.iter().all(|p| p.x < -7.99 || p.x > 7.99));
}

#[test]
fn a_glare_screen_stands_on_the_median_barriers_top_turned_to_the_road() {
    let mut world = World::new();
    let path = road(&mut world, &[(-100.0, 0.0, 0.0), (100.0, 0.0, 0.0)]);
    country(&mut world, path);
    set(&mut world, path, "MedianBarrier", Value::Bool(true));
    set(&mut world, path, "MedianGlareScreen", Value::Bool(true));
    let (path_settings, props) = settings(&world, path);
    let line = straight(-100.0, 100.0);
    let mut cuts = Cuts::default();
    cuts.paint.push((95.0, 105.0));
    let pieces = road_props::pieces(&path_settings, &props, &line, false, &cuts, |_| None).unwrap();
    let find = |name: &str| pieces.iter().find(|p| p.name == name).expect(name);
    let paddles = points(find("GlareScreenPaddles"));
    let channels = points(find("GlareScreenChannels"));
    let mm = 1.0 / 350.0;
    let line_y = straight(-100.0, 100.0)[0].y + f64::from(crate::paths::SURFACE_RISE);
    // On the barrier's top (813 mm) in its 60 mm channel, 760 mm tall.
    let low = paddles.iter().map(|p| p.y).fold(f64::MAX, f64::min) - line_y;
    let high = paddles.iter().map(|p| p.y).fold(f64::MIN, f64::max) - line_y;
    assert!((low - 843.0 * mm).abs() < 2.0 * mm, "{}", low / mm);
    assert!((high - 1603.0 * mm).abs() < 2.0 * mm, "{}", high / mm);
    let channel_low = channels.iter().map(|p| p.y).fold(f64::MAX, f64::min) - line_y;
    assert!(
        (channel_low - 813.0 * mm).abs() < 2.0 * mm,
        "{}",
        channel_low / mm
    );
    // Down the middle, stopping where the barrier does.
    assert!(paddles.iter().all(|p| p.z.abs() < 150.0 * mm));
    assert!(paddles.iter().all(|p| p.x < -7.99 || p.x > 7.99));
    // About 2 ft apart: 36 corners a paddle.
    let count = paddles.len() / 36;
    let room = (200.0 - 16.0) * 350.0 / 610.0;
    assert!((count as f64 - room).abs() < 12.0, "{count}");
    // Each turned about 20° to the road: its width spans across a little.
    let first = &paddles[..36];
    let across = first.iter().map(|p| p.z).fold(f64::MIN, f64::max)
        - first.iter().map(|p| p.z).fold(f64::MAX, f64::min);
    let turned = (230.0 * 20f64.to_radians().sin() + 10.0 * 20f64.to_radians().cos()) * mm;
    assert!((across - turned).abs() < 2.0 * mm, "{}", across / mm);
    // Nothing without the barrier.
    set(&mut world, path, "MedianBarrier", Value::Bool(false));
    let (path_settings, props) = settings(&world, path);
    let pieces = road_props::pieces(&path_settings, &props, &line, false, &cuts, |_| None).unwrap();
    assert!(pieces.iter().all(|p| !p.name.starts_with("GlareScreen")));
}

#[test]
fn concrete_barriers_are_precast_jersey_segments_pinned_and_flared() {
    let mut world = World::new();
    let path = road(&mut world, &[(-100.0, 5.0, 0.0), (100.0, 5.0, 0.0)]);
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
    let mm = 1.0 / 350.0;
    let concrete = find("ConcreteBarriers");
    assert_eq!(concrete.variant, road_props::PRECAST_CONCRETE_MATERIAL);
    assert!(concrete.collides && !find("BarrierReflectors").collides);
    // 18 segments of about 3.8 m, each a few convex pieces round its
    // slots, pinned at the 17 joints between them.
    let segments = 18;
    let pins = points(find("ConcreteBarrierPins"));
    let heads: Vec<f64> = pins
        .iter()
        .filter(|p| p.y > 5.0 + 840.0 * mm)
        .map(|p| p.x)
        .collect();
    let mut joints = heads.clone();
    joints.sort_by(f64::total_cmp);
    joints.dedup_by(|a, b| (*a - *b).abs() < 1.0);
    assert_eq!(joints.len(), segments - 1, "{joints:?}");
    assert!(concrete.body.pieces.len() >= segments * 7);
    // 810 mm tall over the ground; slots through the foot 100 and 150 mm
    // high, open on the road side.
    let all = points(concrete);
    let top = all.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    assert!(
        (top - 5.0 - 813.0 * mm).abs() < 1e-6,
        "{}",
        (top - 5.0) / mm
    );
    for high in [100.0, 150.0] {
        assert!(all.iter().any(|p| (p.y - 5.0 - high * mm).abs() < 1e-6));
    }
    // Straight on the straight, its toe 12 units out, but flaring away
    // from the road over the last two segments, at about 10:1.
    let toe = |x: f64| {
        all.iter()
            .filter(|p| (p.x - x).abs() < 0.6 && (p.y - 5.0 - 76.0 * mm).abs() < 1e-6)
            .map(|p| p.z)
            .fold(f64::MAX, f64::min)
    };
    assert!((toe(0.0) - 12.0).abs() < 1e-6, "{}", toe(0.0));
    let flare = toe(-99.5) - 12.0;
    assert!((flare - 2.0 * 200.0 / 18.0 / 10.0).abs() < 0.1, "{flare}");
    // A reflector on each segment's top, its lens facing the traffic
    // coming on in the lane beside it: on the right, back along the line.
    let lenses = find("BarrierReflectors");
    assert!(lenses.body.normals.iter().all(|n| n[0] < -0.95));
    // The lenses shine back at headlights; the concrete and the clips
    // don't.
    assert_eq!(lenses.retroreflection, 1.0);
    assert_eq!(find("ConcreteBarriers").retroreflection, 0.0);
    assert_eq!(find("BarrierReflectorClips").retroreflection, 0.0);
    // On the left, the traffic beside it comes on along the line.
    set(
        &mut world,
        path,
        "BarrierSides",
        item("TerrainPathSides", "Left"),
    );
    let (left_settings, left_props) = settings(&world, path);
    let left = road_props::pieces(
        &left_settings,
        &left_props,
        &straight(-100.0, 100.0),
        false,
        &Cuts::default(),
        |_| None,
    )
    .unwrap();
    let left_lenses = left.iter().find(|p| p.name == "BarrierReflectors").unwrap();
    assert!(left_lenses.body.normals.iter().all(|n| n[0] > 0.95));
    assert_eq!(lenses.body.positions.len(), segments * 12);
    let triangles = |name: &str| find(name).body.indices.len() / 3 / segments;
    eprintln!(
        "triangles a Jersey segment: concrete {}, holes {}, pin {}, reflector clip {}, lens {}",
        triangles("ConcreteBarriers"),
        triangles("ConcreteBarrierHoles"),
        triangles("ConcreteBarrierPins"),
        triangles("BarrierReflectorClips"),
        triangles("BarrierReflectors")
    );
}

#[test]
fn concrete_barrier_ends_facing_traffic_get_crash_cushions() {
    let mut world = World::new();
    let path = road(&mut world, &[(-100.0, 5.0, 0.0), (100.0, 5.0, 0.0)]);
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
        "BarrierCushions",
        item("TerrainPathCushions", "SandBarrels"),
    );
    let mm = 1.0 / 350.0;
    let lay = |world: &World| {
        let (path_settings, props) = settings(world, path);
        road_props::pieces(
            &path_settings,
            &props,
            &straight(-100.0, 100.0),
            false,
            &Cuts::default(),
            |_| None,
        )
        .unwrap()
    };
    let centres = |piece: &crate::roads::Piece| -> Vec<DVec3> {
        piece
            .body
            .pieces
            .iter()
            .map(|hull| {
                let sum = hull.iter().fold(DVec3::ZERO, |s, p| {
                    s + DVec3::new(p[0] as f64, p[1] as f64, p[2] as f64)
                });
                sum / hull.len() as f64
            })
            .collect()
    };
    let pieces = lay(&world);
    let find = |name: &str| pieces.iter().find(|p| p.name == name).unwrap();
    // Traffic on the right comes on along the line and on the left back
    // along it: nine barrels before each barrier's first end, in rows of
    // 3, 3, 2 and 1 from the barrier out, each 0.9 m across, on its side
    // of the road and none in the lanes.
    let barrels = centres(find("SandBarrels"));
    assert!(find("SandBarrels").collides && !find("SandBarrelLids").collides);
    assert_eq!(barrels.len(), 18, "{barrels:?}");
    let right: Vec<&DVec3> = barrels.iter().filter(|c| c.x < -100.0).collect();
    let left: Vec<&DVec3> = barrels.iter().filter(|c| c.x > 100.0).collect();
    assert_eq!((right.len(), left.len()), (9, 9));
    assert!(right.iter().all(|c| c.z > 12.0) && left.iter().all(|c| c.z < -12.0));
    assert!(right.iter().all(|c| c.x > -100.0 - 4.5 * 965.0 * mm));
    let across = 2.0
        * points(find("SandBarrels"))
            .iter()
            .filter(|p| (p.x - right[0].x).abs() < 1.3 && (p.z - right[0].z).abs() < 1.3)
            .map(|p| p.z - right[0].z)
            .fold(0.0, f64::max);
    assert!((across / mm - 910.0).abs() < 15.0, "{}", across / mm);
    let row = |c: &DVec3| ((-100.0 - c.x) / (965.0 * mm)).floor() as usize;
    let mut rows = [0; 4];
    for c in &right {
        rows[row(c)] += 1;
    }
    assert_eq!(rows, [3, 3, 2, 1]);
    // The cushioned end stays straight; the other still flares away.
    let concrete = points(find("ConcreteBarriers"));
    let toe = |x: f64| {
        concrete
            .iter()
            .filter(|p| (p.x - x).abs() < 0.6 && (p.y - 5.0 - 76.0 * mm).abs() < 1e-6 && p.z > 0.0)
            .map(|p| p.z)
            .fold(f64::MAX, f64::min)
    };
    assert!((toe(-99.5) - 12.0).abs() < 1e-6, "{}", toe(-99.5));
    assert!(toe(99.5) > 12.5, "{}", toe(99.5));
    let triangles = |piece: &str| find(piece).body.indices.len() / 3;
    eprintln!(
        "triangles nine sand barrels: barrels {}, lids {}",
        triangles("SandBarrels") / 2,
        triangles("SandBarrelLids") / 2
    );

    // A steel crash cushion: six bays of telescoping thrie-beam panels
    // reaching 5.5 m from the end, a striped nose facing the traffic.
    set(
        &mut world,
        path,
        "BarrierCushions",
        item("TerrainPathCushions", "CrashCushion"),
    );
    let pieces = lay(&world);
    let find = |name: &str| pieces.iter().find(|p| p.name == name).unwrap();
    assert!(pieces.iter().all(|p| p.name != "SandBarrels"));
    let panels = points(find("CrashCushionPanels"));
    let first: Vec<&DVec3> = panels.iter().filter(|p| p.x < 0.0).collect();
    let reach = first.iter().map(|p| -100.0 - p.x).fold(0.0, f64::max);
    assert!((reach - 6.0 * 915.0 * mm).abs() < 0.3, "{}", reach / mm);
    let middle = 12.0 + 305.0 * mm;
    assert!(first.iter().all(|p| (p.z - middle).abs() < 420.0 * mm));
    let stripes = find("CrashCushionStripes");
    // Rounded in plan, its stripes wrapping round the front.
    let front: Vec<(&[f32; 3], &[f32; 3])> = stripes
        .body
        .positions
        .iter()
        .zip(&stripes.body.normals)
        .filter(|(p, _)| p[0] < 0.0)
        .collect();
    assert!(front.iter().all(|(_, n)| n[0] < 0.01 && n[1].abs() < 1e-6));
    assert!(front.iter().any(|(_, n)| n[0] < -0.99));
    let nose = points(stripes);
    assert!(
        nose.iter()
            .filter(|p| p.x < 0.0)
            .all(|p| p.x < -100.0 - 6.0 * 915.0 * mm + 0.01)
    );
    let tip = nose.iter().map(|p| p.x).fold(f64::MAX, f64::min);
    assert!(
        (tip + 100.0 + (6.0 * 915.0 + 420.0) * mm).abs() < 0.05,
        "{tip}"
    );
    // Its nose's sheeting shines back at headlights.
    assert!(find("CrashCushionNoses").retroreflection > 0.5);
    let triangles = |piece: &str| find(piece).body.indices.len() / 3 / 2;
    eprintln!(
        "triangles a crash cushion: panels {}, frames {}, nose {}, stripes {}",
        triangles("CrashCushionPanels"),
        triangles("CrashCushionFrames"),
        triangles("CrashCushionNoses"),
        triangles("CrashCushionStripes")
    );

    // A median meets traffic at both its ends: barrels centred on it.
    set(
        &mut world,
        path,
        "Barrier",
        item("TerrainPathBarrier", "None"),
    );
    set(&mut world, path, "MedianBarrier", Value::Bool(true));
    set(
        &mut world,
        path,
        "BarrierCushions",
        item("TerrainPathCushions", "SandBarrels"),
    );
    let pieces = lay(&world);
    let barrels = centres(pieces.iter().find(|p| p.name == "SandBarrels").unwrap());
    assert_eq!(barrels.len(), 10);
    let sum = barrels.iter().fold(DVec3::ZERO, |s, c| s + *c);
    assert!(sum.z.abs() < 1e-6 && barrels.iter().all(|c| c.x.abs() > 100.0));
}

#[test]
fn tall_concrete_barriers_are_f_shapes_and_constant_slopes() {
    let mut world = World::new();
    let path = road(&mut world, &[(-100.0, 5.0, 0.0), (100.0, 5.0, 0.0)]);
    country(&mut world, path);
    set(
        &mut world,
        path,
        "BarrierSides",
        item("TerrainPathSides", "Right"),
    );
    let mm = 1.0 / 350.0;
    let lay = |world: &mut World, barrier: &str| {
        set(world, path, "Barrier", item("TerrainPathBarrier", barrier));
        let (path_settings, props) = settings(world, path);
        road_props::pieces(
            &path_settings,
            &props,
            &straight(-100.0, 100.0),
            false,
            &Cuts::default(),
            |_| None,
        )
        .unwrap()
    };
    let top = |pieces: &[crate::roads::Piece]| {
        let concrete = pieces
            .iter()
            .find(|p| p.name == "ConcreteBarriers")
            .unwrap();
        points(concrete)
            .iter()
            .map(|p| p.y)
            .fold(f64::MIN, f64::max)
    };
    let count = |pieces: &[crate::roads::Piece], name: &str| {
        pieces
            .iter()
            .find(|p| p.name == name)
            .map_or(0, |p| p.body.indices.len())
    };
    // The F-shape: 1070 mm tall in 6.1 m segments, slotted and pinned like
    // the Jersey, its toe's slope breaking at 255 mm.
    let pieces = lay(&mut world, "FShape");
    assert!((top(&pieces) - 5.0 - 1070.0 * mm).abs() < 1e-6);
    let concrete = points(
        pieces
            .iter()
            .find(|p| p.name == "ConcreteBarriers")
            .unwrap(),
    );
    assert!(
        concrete
            .iter()
            .any(|p| (p.y - 5.0 - 255.0 * mm).abs() < 1e-6)
    );
    let pins = points(
        pieces
            .iter()
            .find(|p| p.name == "ConcreteBarrierPins")
            .unwrap(),
    );
    let mut joints: Vec<f64> = pins
        .iter()
        .filter(|p| p.y > 5.0 + 1090.0 * mm)
        .map(|p| p.x)
        .collect();
    joints.sort_by(f64::total_cmp);
    joints.dedup_by(|a, b| (*a - *b).abs() < 1.0);
    // 200 units over 6.1 m segments: 11, so 10 joints.
    assert_eq!(joints.len(), 10, "{joints:?}");
    assert!(count(&pieces, "ConcreteBarrierHoles") > 0);
    // Wider at the foot than the Jersey, standing just as far out.
    let toe = concrete
        .iter()
        .filter(|p| p.x.abs() < 50.0 && p.y > 5.0)
        .map(|p| p.z)
        .fold(f64::MAX, f64::min);
    assert!((toe - 12.0).abs() < 1e-6, "{toe}");

    // The constant slope: 1070 mm, one plane up each face, cast in place
    // with no slots, holes or pins, a sawn joint every 6.1 m.
    let pieces = lay(&mut world, "ConstantSlope");
    assert!((top(&pieces) - 5.0 - 1070.0 * mm).abs() < 1e-6);
    assert_eq!(count(&pieces, "ConcreteBarrierPins"), 0);
    assert_eq!(count(&pieces, "ConcreteBarrierHoles"), 0);
    let concrete = pieces
        .iter()
        .find(|p| p.name == "ConcreteBarriers")
        .unwrap();
    let low = 5.0 + 0.1;
    let high = 5.0 + 1000.0 * mm;
    let face: Vec<&[f32; 3]> = concrete
        .body
        .positions
        .iter()
        .zip(&concrete.body.normals)
        .filter(|(p, n)| f64::from(p[1]) > low && f64::from(p[1]) < high && n[2] < -0.5)
        .map(|(_, n)| n)
        .collect();
    assert!(!face.is_empty());
    assert!(face.iter().all(|n| (n[1] - 0.187).abs() < 0.01), "{face:?}");
    let triangles = |pieces: &[crate::roads::Piece]| count(pieces, "ConcreteBarriers") / 3;
    eprintln!(
        "triangles 200 units of concrete barrier: constant slope {}",
        triangles(&pieces)
    );
}

/// How many of `piece`'s triangles turn their backs on their own corners'
/// normals (drawn from inside, they'd vanish from outside).
fn backwards(piece: &crate::roads::Piece) -> usize {
    let body = &piece.body;
    let at = |i: u32| DVec3::from(body.positions[i as usize].map(f64::from));
    let normal = |i: u32| DVec3::from(body.normals[i as usize].map(f64::from));
    body.indices
        .chunks(3)
        .filter(|t| {
            let face = (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0]));
            face.length() > 1e-12 && face.dot(normal(t[0]) + normal(t[1]) + normal(t[2])) < 0.0
        })
        .count()
}

#[test]
fn cable_barriers_string_four_ropes_on_posts_down_to_anchors() {
    let mut world = World::new();
    let path = road(&mut world, &[(-100.0, 5.0, 0.0), (100.0, 5.0, 0.0)]);
    country(&mut world, path);
    set(
        &mut world,
        path,
        "Barrier",
        item("TerrainPathBarrier", "Cable"),
    );
    set(
        &mut world,
        path,
        "BarrierSides",
        item("TerrainPathSides", "Right"),
    );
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
    let mm = 1.0 / 350.0;
    // Four ropes, at 530, 650, 770 and 890 mm in the middle, two each side
    // of the posts.
    let ropes = points(find("CableBarrierRopes"));
    // (A straight rope keeps only the rings where it bends.)
    let middle: Vec<&DVec3> = ropes.iter().filter(|p| p.x.abs() < 70.5).collect();
    for high in [530.0, 650.0, 770.0, 890.0] {
        assert!(
            middle
                .iter()
                .any(|p| (p.y - 5.0 - high * mm).abs() < 10.0 * mm),
            "no rope at {high} mm"
        );
    }
    let top = middle.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    assert!(
        (top - 5.0 - (890.0 + 9.5) * mm).abs() < 2.0 * mm,
        "{}",
        (top - 5.0) / mm
    );
    // Down to the anchors' tops at the ends.
    let end_top = ropes
        .iter()
        .filter(|p| p.x < -99.9)
        .map(|p| p.y)
        .fold(f64::MIN, f64::max);
    assert!(end_top - 5.0 < 200.0 * mm, "{}", (end_top - 5.0) / mm);
    // Posts about 3.2 m apart between the anchors, each in a socket, each
    // colliding; two anchor blocks.
    let posts = find("CableBarrierPosts");
    assert!(posts.collides && find("CableBarrierRopes").collides);
    let count = posts.body.pieces.len();
    let expected = ((200.0 - 2.0 * 0.45 * 10500.0 * mm) / (3200.0 * mm)).round() as usize + 1;
    assert_eq!(count, expected);
    assert_eq!(find("CableBarrierAnchors").body.pieces.len(), 2);
    // On its side of the road, behind the shoulder.
    assert!(ropes.iter().all(|p| p.z > 11.5));
    for piece in &pieces {
        assert_eq!(backwards(piece), 0, "{} faces inward", piece.name);
    }
    // Its post bands are reflective sheeting.
    assert!(find("CableBarrierBands").retroreflection > 0.5);
    let triangles = |name: &str| find(name).body.indices.len() / 3;
    eprintln!(
        "triangles 200 units of cable barrier: ropes {}, posts {}, bands {}, sockets {}, anchors {}",
        triangles("CableBarrierRopes"),
        triangles("CableBarrierPosts"),
        triangles("CableBarrierBands"),
        triangles("CableBarrierSockets"),
        triangles("CableBarrierAnchors")
    );
}

#[test]
fn water_filled_barriers_are_orange_and_white_segments_pinned_and_chained() {
    let mut world = World::new();
    let path = road(&mut world, &[(-100.0, 5.0, 0.0), (100.0, 5.0, 0.0)]);
    country(&mut world, path);
    set(
        &mut world,
        path,
        "Barrier",
        item("TerrainPathBarrier", "WaterFilled"),
    );
    set(
        &mut world,
        path,
        "BarrierSides",
        item("TerrainPathSides", "Right"),
    );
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
    let mm: f64 = 1.0 / 350.0;
    // 1.83 m segments by turns orange and white: 200 units is 38 of them.
    let segments = (200.0 / (1830.0 * mm)).round() as usize;
    let orange = find("WaterBarriersOrange");
    let white = find("WaterBarriersWhite");
    assert!(orange.collides && white.collides);
    let tops = |piece: &crate::roads::Piece| {
        let mut xs: Vec<f64> = points(piece)
            .iter()
            .filter(|p| (p.y - 5.0 - 810.0 * mm).abs() < 1e-6)
            .map(|p| p.x)
            .collect();
        xs.sort_by(f64::total_cmp);
        // A segment's two ends are 5 units apart, the next of its colour 10.
        xs.dedup_by(|a, b| (*a - *b).abs() < 6.0);
        xs.len()
    };
    assert_eq!(
        tops(orange) + tops(white),
        segments,
        "{} {}",
        tops(orange),
        tops(white)
    );
    assert_eq!(tops(orange), segments.div_ceil(2));
    // 810 mm tall, 460 mm across, two fork pockets through each foot.
    let all = points(orange);
    let top = all.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    assert!((top - 5.0 - 810.0 * mm).abs() < 1e-6);
    let across = all.iter().map(|p| p.z).fold(f64::MIN, f64::max)
        - all.iter().map(|p| p.z).fold(f64::MAX, f64::min);
    assert!(
        across < 460.0 * mm + 1e-6 && across > 450.0 * mm,
        "{}",
        across / mm
    );
    assert!(all.iter().any(|p| (p.y - 5.0 - 170.0 * mm).abs() < 1e-6));
    // Windows through the middle (their tops at 570 mm) and the notch in
    // the top (740 mm).
    for high in [570.0, 740.0] {
        assert!(
            all.iter().any(|p| (p.y - 5.0 - high * mm).abs() < 1e-6),
            "{high}"
        );
    }
    assert_eq!(orange.variant, road_props::ORANGE_PLASTIC_MATERIAL);
    assert_eq!(white.variant, road_props::WHITE_PLASTIC_MATERIAL);
    // A pin and a chain at each of the joints between them.
    let pins = find("WaterBarrierPins");
    let pin_triangles = pins.body.indices.len() / 3;
    assert!(pin_triangles > 0 && pin_triangles % (segments - 1) == 0);
    assert!(!find("WaterBarrierChains").body.indices.is_empty());
    for piece in &pieces {
        assert_eq!(backwards(piece), 0, "{} faces inward", piece.name);
    }
    let triangles = |name: &str| find(name).body.indices.len() / 3 / segments;
    eprintln!(
        "triangles a water-filled segment: body {}, cap {}, pin {}, chain {}",
        (triangles("WaterBarriersOrange") + triangles("WaterBarriersWhite")),
        triangles("WaterBarrierCaps"),
        triangles("WaterBarrierPins"),
        triangles("WaterBarrierChains")
    );
}

#[test]
fn sign_gantries_span_the_road_on_frames_with_mounts_over_each_lane() {
    let mm: f64 = 1.0 / 350.0;
    for (kind, ways) in [("SignBridge", 2), ("Cantilever", 1)] {
        let mut world = World::new();
        let path = road(&mut world, &[(-100.0, 5.0, 0.0), (100.0, 5.0, 0.0)]);
        country(&mut world, path);
        set(&mut world, path, "Width", Value::Number(40.0));
        set(&mut world, path, "LanesEachWay", Value::Number(2.0));
        set(&mut world, path, "EdgeLines", Value::Bool(true));
        set(
            &mut world,
            path,
            "Gantries",
            item("TerrainPathGantries", kind),
        );
        set(&mut world, path, "GantrySpacing", Value::Number(100.0));
        set(&mut world, path, "GantryCatwalk", Value::Bool(true));
        set(
            &mut world,
            path,
            "StreetLights",
            item("TerrainPathLights", "Arm"),
        );
        set(&mut world, path, "StreetLightSpacing", Value::Number(50.0));
        let (path_settings, props) = settings(&world, path);
        // Gantries alone are enough for the road to lay its props.
        let only = PropSettings {
            lights: road_props::Lights::None,
            ..props.clone()
        };
        assert!(only.any());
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
        let find = |name: &str| pieces.iter().find(|p| p.name == name).unwrap();
        let frames = find("GantryFrames");
        assert!(frames.collides);
        assert_eq!(frames.variant, road_props::GALVANIZED_MATERIAL);
        // Two gantries, 100 units apart, half a spacing in.
        let frame = points(frames);
        for x in [-50.0, 50.0] {
            assert!(frame.iter().any(|p| (p.x - x).abs() < 2.0), "{kind} at {x}");
        }
        // The truss tops out at 7.9 m, the columns just over it.
        let top = frame.iter().map(|p| p.y).fold(f64::MIN, f64::max) - 5.0;
        assert!(
            top > 7900.0 * mm && top < 8300.0 * mm,
            "{kind} {}",
            top / mm
        );
        // A frame each side (or one, on the right), its pedestal clear of
        // the road's edge, and a cantilever reaching just past the middle.
        let bases = points(find("GantryBases"));
        assert!(bases.iter().all(|p| p.z.abs() > 20.0), "{kind}");
        assert_eq!(bases.iter().any(|p| p.z < 0.0), ways == 2, "{kind}");
        if ways == 1 {
            assert!(frame.iter().all(|p| p.z > 0.5), "{kind}");
        }
        assert!(!find("GantryBolts").body.indices.is_empty());
        let walks = points(find("GantryCatwalks"));
        // The catwalk out in front (the side traffic going along the line
        // comes from), its brackets back to the back chord, its floor 1 m
        // under the bottom chord.
        assert!(walks.iter().all(|p| {
            let off = p.x - if p.x < 0.0 { -50.0 } else { 50.0 };
            (-5.0..1.8).contains(&off)
        }));
        let floor = walks.iter().map(|p| p.y).fold(f64::MAX, f64::min) - 5.0;
        assert!(floor > 5200.0 * mm && floor < 5400.0 * mm, "{}", floor / mm);
        // Streetlights keep clear of the gantries.
        let lights =
            road_props::streetlights(&path_settings, &props, &line, false, &Cuts::default());
        assert!(!lights.is_empty());
        for light in &lights {
            assert!((light.foot.x.abs() - 50.0).abs() > 7.9, "{:?}", light.foot);
        }
        // A mount over each lane each gantry serves: on the bottom chord's
        // front face, 6.4 m clear, facing the lane's traffic.
        let mounts =
            road_props::gantry_mounts(&path_settings, &props, &line, false, &Cuts::default());
        assert_eq!(mounts.len(), 2 * ways * 2, "{kind}");
        for mount in &mounts {
            assert!(
                (mount.clearance - 6400.0 * mm).abs() < 0.05,
                "{}",
                mount.clearance
            );
            let chord = mount.at.y - 5.0 - 0.06;
            assert!((chord - 6457.0 * mm).abs() < 0.01, "{}", chord / mm);
            assert!((mount.at.z - mount.lane.centre).abs() < 1e-6);
            let gantry_x = if mount.at.x < 0.0 { -50.0 } else { 50.0 };
            let out = (mount.at - DVec3::new(gantry_x, mount.at.y, mount.at.z)).dot(mount.facing);
            assert!((out - 600.0 * mm).abs() < 1e-6, "{}", out / mm);
            let going = if mount.lane.way == 0 { 1.0 } else { -1.0 };
            assert_eq!(mount.facing.x, -going);
            assert!(mount.lane.centre * going > 0.0);
            assert!(mount.along.z > 0.99);
        }
        let middle = |way: usize, index: usize| {
            mounts
                .iter()
                .find(|m| m.lane.way == way && m.lane.index == index)
                .unwrap()
                .lane
                .centre
                .abs()
        };
        assert!(middle(0, 0) < middle(0, 1));
        for piece in &pieces {
            assert_eq!(backwards(piece), 0, "{kind}: {} faces inward", piece.name);
        }
        let triangles = |name: &str| find(name).body.indices.len() / 3 / 2;
        eprintln!(
            "triangles a {kind} gantry over a 14 m road: frame {}, pedestals {}, bolts {}, catwalk {}",
            triangles("GantryFrames"),
            triangles("GantryBases"),
            triangles("GantryBolts"),
            triangles("GantryCatwalks"),
        );
    }
}

#[test]
fn gantry_signs_hang_over_each_lane_and_boards_read_left_to_right() {
    let mm: f64 = 1.0 / 350.0;
    let make = |kind: &str, message: Option<&str>| {
        let mut world = World::new();
        let path = road(&mut world, &[(-100.0, 5.0, 0.0), (100.0, 5.0, 0.0)]);
        country(&mut world, path);
        set(&mut world, path, "Width", Value::Number(40.0));
        set(&mut world, path, "LanesEachWay", Value::Number(2.0));
        set(
            &mut world,
            path,
            "Gantries",
            item("TerrainPathGantries", kind),
        );
        set(&mut world, path, "GantrySpacing", Value::Number(100.0));
        set(&mut world, path, "GantryLaneSignals", Value::Bool(true));
        set(&mut world, path, "GantryMessageBoard", Value::Bool(true));
        if let Some(message) = message {
            set(
                &mut world,
                path,
                "GantryMessage",
                Value::String(message.into()),
            );
        }
        let (path_settings, props) = settings(&world, path);
        let line = straight(-100.0, 100.0);
        let mounts =
            road_props::gantry_mounts(&path_settings, &props, &line, false, &Cuts::default());
        let mut pieces = road_props::pieces(
            &path_settings,
            &props,
            &line,
            false,
            &Cuts::default(),
            |_| None,
        )
        .unwrap();
        // The LEDs and faces come with their own far copies, a gantry's
        // each: the far one lighter, its LEDs grown into solid shapes.
        for copied in road_props::own_copies(&path_settings, &props, &line, false, &Cuts::default())
        {
            let [middle, far] = &copied.lods[..] else {
                panic!("{} has {} copies", copied.piece.name, copied.lods.len());
            };
            let triangles = |body: &axcenity_mesh_edit::profile::Body| body.indices.len() / 3;
            assert!(triangles(far) <= triangles(middle));
            assert!(triangles(middle) <= triangles(&copied.piece.body));
            if copied.piece.name.ends_with("Lights") {
                assert!(triangles(far) * 4 < triangles(&copied.piece.body));
            }
            pieces.push(copied.piece);
        }
        (mounts, pieces)
    };
    let (mounts, pieces) = make("SignBridge", None);
    // Every gantry's pieces of a name, as one.
    let find = |name: &str| {
        let all: Vec<&crate::roads::Piece> = pieces.iter().filter(|p| p.name == name).collect();
        assert!(!all.is_empty(), "no {name}");
        let mut body = axcenity_mesh_edit::profile::Body::default();
        for piece in &all {
            let base = body.positions.len() as u32;
            body.positions.extend(&piece.body.positions);
            body.normals.extend(&piece.body.normals);
            body.uvs.extend(&piece.body.uvs);
            body.indices
                .extend(piece.body.indices.iter().map(|i| i + base));
        }
        crate::roads::Piece {
            name: all[0].name,
            body,
            material: all[0].material,
            color: all[0].color,
            variant: String::new(),
            collides: all[0].collides,
            shadow: all[0].shadow,
            retroreflection: all[0].retroreflection,
        }
    };
    for piece in &pieces {
        assert_eq!(backwards(piece), 0, "{} faces inward", piece.name);
    }
    // A signal over each lane: its box under the bottom chord, its foot
    // over 17 ft clear, its green arrow's LEDs over the lane's middle.
    let heads = find("GantrySignalHeads");
    assert!(heads.collides);
    let heads = points(&heads);
    let foot = heads.iter().map(|p| p.y).fold(f64::MAX, f64::min) - 5.0;
    assert!(foot > 5180.0 * mm && foot < 5700.0 * mm, "{}", foot / mm);
    let top = heads.iter().map(|p| p.y).fold(f64::MIN, f64::max) - 5.0;
    assert!(top < 6400.0 * mm, "{}", top / mm);
    let arrows = points(&find("GantrySignalLights"));
    assert_eq!(
        find("GantrySignalLights").material,
        axcenity_core::Material::Neon
    );
    for mount in &mounts {
        let near: Vec<&DVec3> = arrows
            .iter()
            .filter(|p| (p.x - mount.at.x).abs() < 1.0 && (p.z - mount.lane.centre).abs() < 1.2)
            .collect();
        assert!(near.len() > 100, "{:?}", mount.lane);
        let mean = near.iter().map(|p| p.z).sum::<f64>() / near.len() as f64;
        assert!((mean - mount.lane.centre).abs() < 0.05, "{mean}");
    }
    // A board over each way's lanes on each gantry, clear of the road and
    // in front of the truss, lit with the default message.
    let boards = find("GantryBoards");
    assert!(boards.collides);
    let board = points(&boards);
    let low = board.iter().map(|p| p.y).fold(f64::MAX, f64::min) - 5.0;
    assert!(low > 5800.0 * mm && low < 6400.0 * mm, "{}", low / mm);
    assert!(!find("GantryBoardLights").body.indices.is_empty());
    assert!(board.iter().any(|p| p.z > 3.0) && board.iter().any(|p| p.z < -3.0));
    // An empty message leaves the boards dark.
    let (_, dark) = make("SignBridge", Some(""));
    assert!(dark.iter().all(|p| p.name != "GantryBoardLights"));
    assert!(dark.iter().any(|p| p.name == "GantryBoards"));
    // "L" reads the right way round to a driver coming along the line
    // (going +X, their right +Z): its upright on their left, its foot
    // along the bottom.
    let (_, one) = make("Cantilever", Some("L"));
    let lights = points(one.iter().find(|p| p.name == "GantryBoardLights").unwrap());
    let near: Vec<&DVec3> = lights.iter().filter(|p| p.x < 0.0).collect();
    let (zs, ys): (Vec<f64>, Vec<f64>) = near.iter().map(|p| (p.z, p.y)).unzip();
    let middle = |v: &[f64]| {
        let (lo, hi) = v
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
        (lo + hi) / 2.0
    };
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    assert!(
        mean(&zs) < middle(&zs) - 0.05,
        "{} {}",
        mean(&zs),
        middle(&zs)
    );
    assert!(mean(&ys) < middle(&ys) - 0.02);
    // Lines split at "/", at most three, cut to the board.
    assert_eq!(
        road_props::board_lines("one/two/three/four", 4),
        ["ONE", "TWO", "THRE"]
    );
}

/// A closed lane's signals show a red X instead of the green arrow, on
/// every gantry, and the rest stay open; the lanes are written and read
/// as `R1`, `L2` and so on. Each way's boards show its own message.
#[test]
fn a_closed_lanes_signals_show_a_red_x_and_each_way_has_its_message() {
    assert_eq!(
        road_props::closed_lanes("R2, l1,x3,R0,L"),
        vec![(0, 1), (1, 0)]
    );
    assert_eq!(
        road_props::closed_lanes_text(&[(1, 0), (0, 1), (0, 1)]),
        "R2, L1"
    );
    let mut world = World::new();
    let path = road(&mut world, &[(-100.0, 5.0, 0.0), (100.0, 5.0, 0.0)]);
    country(&mut world, path);
    set(&mut world, path, "Width", Value::Number(40.0));
    set(&mut world, path, "LanesEachWay", Value::Number(2.0));
    set(
        &mut world,
        path,
        "Gantries",
        item("TerrainPathGantries", "SignBridge"),
    );
    set(&mut world, path, "GantrySpacing", Value::Number(100.0));
    set(&mut world, path, "GantryLaneSignals", Value::Bool(true));
    set(
        &mut world,
        path,
        "GantryClosedLanes",
        Value::String("R2".into()),
    );
    // Each way's boards can say their own thing; the way back says the
    // first's when it has nothing of its own.
    set(
        &mut world,
        path,
        "GantryMessage",
        Value::String("RIGHT LANE CLOSED".into()),
    );
    let (_, props) = settings(&world, path);
    assert_eq!(props.gantry_message_for(1), "RIGHT LANE CLOSED");
    set(
        &mut world,
        path,
        "GantryMessageBack",
        Value::String("LEFT LANE CLOSED".into()),
    );
    let (path_settings, props) = settings(&world, path);
    assert_eq!(props.gantry_message_for(0), "RIGHT LANE CLOSED");
    assert_eq!(props.gantry_message_for(1), "LEFT LANE CLOSED");
    let line = straight(-100.0, 100.0);
    let mounts = road_props::gantry_mounts(&path_settings, &props, &line, false, &Cuts::default());
    let copies = road_props::own_copies(&path_settings, &props, &line, false, &Cuts::default());
    let lit = |name: &str| -> Vec<DVec3> {
        copies
            .iter()
            .filter(|c| c.piece.name == name)
            .flat_map(|c| points(&c.piece))
            .collect()
    };
    let (green, red) = (lit("GantrySignalLights"), lit("GantrySignalClosedLights"));
    let over = |lights: &[DVec3], mount: &road_props::GantryMount| {
        lights
            .iter()
            .filter(|p| (p.x - mount.at.x).abs() < 1.0 && (p.z - mount.lane.centre).abs() < 1.2)
            .count()
    };
    assert_eq!(mounts.len(), 8, "two gantries, four lanes each");
    for mount in &mounts {
        let closed = (mount.lane.way, mount.lane.index) == (0, 1);
        assert_eq!(over(&red, mount) > 50, closed, "{:?}", mount.lane);
        assert_eq!(over(&green, mount) > 50, !closed, "{:?}", mount.lane);
    }
    assert!(
        copies
            .iter()
            .filter(|c| c.piece.name == "GantrySignalClosedLights")
            .all(|c| c.piece.material == axcenity_core::Material::Neon)
    );
}

#[test]
fn mileposts_stand_every_tenth_of_a_mile_reading_mile_over_stacked_digits() {
    let mm: f64 = 1.0 / 350.0;
    let mile = 1609.344 / 0.35;
    // Posts (by their x along the road) and each one's triangles of face.
    let posts_of = |pieces: &[crate::roads::Piece], faces: &str| {
        let find = |name: &str| pieces.iter().find(|p| p.name == name).unwrap();
        let mut xs: Vec<f64> = points(find("MilepostPosts")).iter().map(|p| p.x).collect();
        xs.sort_by(f64::total_cmp);
        let mut posts: Vec<f64> = Vec::new();
        for x in xs {
            if posts.last().is_none_or(|&last| x - last > 5.0) {
                posts.push(x);
            }
        }
        let face = find(faces);
        let p = points(face);
        let counts: Vec<usize> = posts
            .iter()
            .map(|&x| {
                face.body
                    .indices
                    .chunks(3)
                    .filter(|t| (p[t[0] as usize].x - x).abs() < 1.0)
                    .count()
            })
            .collect();
        (posts, counts)
    };
    let mut world = World::new();
    let path = road(&mut world, &[(0.0, 5.0, 0.0), (3000.0, 5.0, 0.0)]);
    country(&mut world, path);
    set(
        &mut world,
        path,
        "Mileposts",
        item("TerrainPathMileposts", "Tenths"),
    );
    set(&mut world, path, "MilepostStart", Value::Number(9.8));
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
        item("TerrainPathSides", "Left"),
    );
    let (path_settings, mut props) = settings(&world, path);
    // Mileposts alone are enough for the road to lay its props.
    let only = PropSettings {
        barrier: road_props::Barrier::None,
        ..props.clone()
    };
    assert!(only.any());
    let line = straight(0.0, 3000.0);
    let lay = |props: &PropSettings| {
        road_props::pieces(
            &path_settings,
            props,
            &line,
            false,
            &Cuts::default(),
            |_| None,
        )
        .unwrap()
    };
    let pieces = lay(&props);
    let (posts, faces) = posts_of(&pieces, "MilepostFaces");
    // 9.8 at the start (moved a unit in), then every tenth to 10.4.
    assert_eq!(posts.len(), 7, "{posts:?}");
    for (k, x) in posts.iter().enumerate() {
        let want = (k as f64 * 0.1 * mile).max(1.0);
        assert!((x - want).abs() < 1.5, "post {k} at {x}, not {want}");
    }
    // MILE, 9, .8: a rounded top and foot and a line between, on both
    // sides of a two-way road's post; 10.0 has a line more.
    assert_eq!(faces[0], 2 * (10 + 2 + 10));
    assert_eq!(faces[2], 2 * (10 + 2 + 2 + 10));
    let find = |name: &str| pieces.iter().find(|p| p.name == name).unwrap();
    let face = find("MilepostFaces");
    assert!(face.retroreflection > 0.5);
    assert!(
        face.body
            .uvs
            .iter()
            .flatten()
            .all(|&t| (0.0..=1.0).contains(&t))
    );
    let p = points(face);
    // On the right of the road (+Z going +X), its foot 4 feet over the
    // road's edge, 9 inches a line.
    assert!(
        p.iter().all(|p| p.z > 10.0 && p.z < 16.0),
        "faces off the edge"
    );
    let foot = 5.0 + f64::from(crate::paths::SURFACE_RISE) + 1219.0 * mm;
    let low = p.iter().map(|p| p.y).fold(f64::MAX, f64::min);
    assert!((low - foot).abs() < 0.02, "plate foot at {low}, not {foot}");
    let first: Vec<&DVec3> = p.iter().filter(|p| p.x < 5.0).collect();
    let top = first.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    assert!(
        (top - low - 27.0 * 25.4 * mm).abs() < 0.02,
        "plate {}",
        top - low
    );
    // Back to back: read both ways.
    let normals = &face.body.normals;
    assert!(normals.iter().any(|n| n[0] < -0.99) && normals.iter().any(|n| n[0] > 0.99));
    for name in ["MilepostPosts", "MilepostPlates", "MilepostBolts"] {
        assert_eq!(find(name).variant, road_props::GALVANIZED_MATERIAL);
        assert!(!find(name).collides);
    }
    assert_eq!(backwards(face), 0);
    let triangles = |pieces: &[crate::roads::Piece]| {
        pieces
            .iter()
            .filter(|p| p.name.starts_with("Milepost"))
            .map(|p| p.body.indices.len() / 3)
            .sum::<usize>()
    };
    eprintln!(
        "mileposts: {} triangles each",
        triangles(&pieces) / posts.len()
    );

    // A bridge where one stands moves it up to 50 feet off, or leaves it
    // out.
    props.light_gaps = vec![
        (mile * 0.1 - 10.0, mile * 0.1 + 10.0),
        (mile * 0.3 - 60.0, mile * 0.3 + 60.0),
    ];
    let (moved, _) = posts_of(&lay(&props), "MilepostFaces");
    assert_eq!(moved.len(), 6, "{moved:?}");
    assert!(
        (moved[1] - (mile * 0.1 + 11.0)).abs() < 1.5
            || (moved[1] - (mile * 0.1 - 11.0)).abs() < 1.5
    );

    // Whole miles only, on a divided road: bigger plates on each side,
    // across from one another.
    set(
        &mut world,
        path,
        "Mileposts",
        item("TerrainPathMileposts", "Miles"),
    );
    set(&mut world, path, "MilepostStart", Value::Number(0.5));
    set(&mut world, path, "MedianBarrier", Value::Bool(true));
    set(&mut world, path, "Width", Value::Number(50.0));
    let (path_settings, props) = settings(&world, path);
    let line = straight(0.0, 5000.0);
    let pieces = road_props::pieces(
        &path_settings,
        &props,
        &line,
        false,
        &Cuts::default(),
        |_| None,
    )
    .unwrap();
    let large = pieces
        .iter()
        .find(|p| p.name == "MilepostFacesLarge")
        .unwrap();
    let p = points(large);
    // Mile 1, half a mile in: MILE over 1, 12 inches a line.
    assert!(p.iter().all(|p| (p.x - 0.5 * mile).abs() < 1.0));
    assert!(p.iter().any(|p| p.z > 0.0) && p.iter().any(|p| p.z < 0.0));
    let right: Vec<&DVec3> = p.iter().filter(|p| p.z > 0.0).collect();
    let (low, top) = (
        right.iter().map(|p| p.y).fold(f64::MAX, f64::min),
        right.iter().map(|p| p.y).fold(f64::MIN, f64::max),
    );
    assert!((top - low - 24.0 * 25.4 * mm).abs() < 0.02);
    // Each faces its own side's traffic: the right one back along +X.
    let n = &large.body.normals;
    for (q, n) in p.iter().zip(n) {
        assert!(if q.z > 0.0 { n[0] < -0.99 } else { n[0] > 0.99 });
    }
}

#[test]
fn cobra_heads_and_high_masts_stand_on_footings_at_real_heights() {
    let mm: f64 = 1.0 / 350.0;
    // Each kind, its base, its height, lamps a light, and half its base
    // plate's side.
    for (kind, base, top, per_light, plate) in [
        ("Arm", "Cover", 9100.0, 1, 200.0),
        ("Arm", "Plate", 9100.0, 1, 200.0),
        ("HighMast", "Cover", 30000.0, 6, 520.0),
    ] {
        let mut world = World::new();
        let path = road(&mut world, &[(-100.0, 5.0, 0.0), (100.0, 5.0, 0.0)]);
        country(&mut world, path);
        set(
            &mut world,
            path,
            "StreetLights",
            item("TerrainPathLights", kind),
        );
        set(
            &mut world,
            path,
            "StreetLightSides",
            item("TerrainPathSides", "Right"),
        );
        set(&mut world, path, "StreetLightSpacing", Value::Number(100.0));
        set(
            &mut world,
            path,
            "StreetLightBase",
            item("TerrainPathLightBases", base),
        );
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
        let lights = road_props::streetlights(
            &path_settings,
            &props,
            &straight(-100.0, 100.0),
            false,
            &Cuts::default(),
        );
        assert_eq!(lights.len(), 2, "{kind}");
        let poles = find("StreetLightPoles");
        assert!(poles.collides);
        assert_eq!(poles.variant, road_props::GALVANIZED_MATERIAL);
        let high = points(poles).iter().map(|p| p.y).fold(f64::MIN, f64::max) - 5.0;
        assert!(
            high > top * mm && high < (top + 700.0) * mm,
            "{kind} {}",
            high / mm
        );
        // On a concrete foundation standing proud of the ground, with a
        // base plate and nuts on it.
        let bases = points(find("StreetLightBases"));
        let over = bases.iter().map(|p| p.y).fold(f64::MIN, f64::max) - 5.0;
        assert!(
            over > 90.0 * mm && over < 160.0 * mm,
            "{kind} {}",
            over / mm
        );
        assert!(bases.iter().any(|p| p.y < 5.0 - 1.0));
        // Wide enough to carry the plate's corners, and round.
        let foot = lights[0].foot;
        let reach = bases
            .iter()
            .filter(|p| p.distance(foot) < 3.0)
            .map(|p| (p.x - foot.x).hypot(p.z - foot.z))
            .fold(0.0, f64::max);
        assert!(
            reach > (plate * 2f64.sqrt() + 50.0) * mm,
            "{kind} {}",
            reach / mm
        );
        // A cobra head's cover hides its plate and bolts; else they show.
        let covered = kind == "Arm" && base == "Cover";
        let nuts = points(find("StreetLightBolts"))
            .into_iter()
            .any(|p| p.distance(foot) < 3.0 && p.y < foot.y + 250.0 * mm);
        assert_eq!(nuts, !covered, "{kind} {base}");
        if covered {
            let low = points(poles)
                .into_iter()
                .filter(|p| p.distance(foot) < 3.0 && p.y < foot.y + 600.0 * mm)
                .map(|p| (p.x - foot.x).abs().max((p.z - foot.z).abs()))
                .fold(0.0, f64::max);
            assert!(low > plate * mm, "the cover reaches {}", low / mm);
        }
        // Its lamps: one lens a cobra head, six floodlights a mast.
        let lamps = find("StreetLightLamps");
        assert_eq!(lamps.body.indices.len() % (lights.len() * per_light), 0);
        for piece in &pieces {
            assert_eq!(backwards(piece), 0, "{kind}: {} faces inward", piece.name);
        }
        let triangles = |name: &str| find(name).body.indices.len() / 3 / lights.len();
        eprintln!(
            "triangles a {kind} on a {base}: pole {}, base {}, bolts {}, head {}, lamps {}",
            triangles("StreetLightPoles"),
            triangles("StreetLightBases"),
            triangles("StreetLightBolts"),
            triangles("StreetLightHeads"),
            triangles("StreetLightLamps"),
        );
    }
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

/// A roadside fence runs along each side out past the road's edge, its
/// good side away from the road, braced at the ends of each stretch, and
/// stops well short of a side road's mouth; a noise wall's panels are
/// level. Made from Generators, it stands as the road's own parts.
#[test]
fn a_roadside_fence_runs_out_past_each_side_and_leaves_side_roads_open() {
    use crate::building::Look;
    let mut world = World::new();
    let assets = Assets::new(std::env::temp_dir());
    let path = road(&mut world, &[(-100.0, 5.0, 0.0), (100.0, 5.0, 0.0)]);
    country(&mut world, path);
    set(
        &mut world,
        path,
        "RoadsideFence",
        item("TerrainPathRoadsideFence", "WovenWire"),
    );
    let (path_settings, props) = settings(&world, path);
    assert!(props.any());
    let line = straight(-100.0, 100.0);
    let no_ground = |_: DVec2| None;
    let blocks = road_props::fence_blocks(
        &path_settings,
        &props,
        &line,
        false,
        &Cuts::default(),
        &no_ground,
    );
    let out = f64::from(path_settings.span()) + props.fence_offset;
    let named = |name: &str| -> Vec<&crate::building::Block> {
        blocks.iter().filter(|b| b.name == name).collect()
    };
    // T-posts on the fence's line each side, wooden end and brace posts
    // just behind it (toward the road).
    let posts = named("FencePost");
    for side in [1.0f32, -1.0] {
        let mine: Vec<_> = posts.iter().filter(|p| p.center.z * side > 0.0).collect();
        assert!(mine.len() > 18, "{}", mine.len());
        for post in &mine {
            let z = f64::from(post.center.z.abs());
            assert!(z > out - 0.5 && z < out + 0.1, "{z} {out}");
            assert!(post.center.x.abs() < 100.5);
        }
        let wooden = mine
            .iter()
            .filter(|p| f64::from(p.center.z.abs()) < out - 0.1)
            .count();
        assert_eq!(wooden, 4, "two ends and their brace posts");
    }
    // Wire bays each side, standing on the road's height off the
    // terrain.
    let bays = named("WovenWire");
    assert!(bays.len() >= 36, "{}", bays.len());
    assert!(bays.iter().all(|b| (b.center.y - 5.0).abs() < 3.0));
    assert!(
        bays.iter()
            .all(|b| matches!(&b.look, Look::Swept(swept) if swept.wire.is_some()))
    );
    // A side road joining on the right: the right fence stops short of
    // its mouth, as far again back as the fence stands out; the left runs
    // on.
    let mut cuts = Cuts::default();
    cuts.edge[0] = vec![(95.0, 115.0)];
    let blocks = road_props::fence_blocks(&path_settings, &props, &line, false, &cuts, &no_ground);
    let right: Vec<f32> = blocks
        .iter()
        .filter(|b| b.name == "FencePost" && b.center.z > 0.0)
        .map(|b| b.center.x + 100.0)
        .collect();
    let margin = 3.0 + out as f32;
    assert!(
        right
            .iter()
            .all(|&x| x < 95.0 - margin + 0.5 || x > 115.0 + margin - 0.5)
    );
    assert!(right.iter().any(|&x| x < 95.0 - margin && x > 60.0));
    let left = blocks
        .iter()
        .filter(|b| b.name == "FencePost" && b.center.z < 0.0)
        .any(|b| (b.center.x + 100.0 - 105.0).abs() < 8.0);
    assert!(left);
    // A noise wall: H-posts and level courses of panels.
    set(
        &mut world,
        path,
        "RoadsideFence",
        item("TerrainPathRoadsideFence", "NoiseWall"),
    );
    set(
        &mut world,
        path,
        "RoadsideFenceSides",
        item("TerrainPathSides", "Left"),
    );
    let (path_settings, props) = settings(&world, path);
    let slope = |p: DVec2| Some(5.0 + p.x * 0.05);
    let wall = road_props::fence_blocks(
        &path_settings,
        &props,
        &line,
        false,
        &Cuts::default(),
        &slope,
    );
    let panels: Vec<_> = wall.iter().filter(|b| b.name == "NoisePanel").collect();
    assert!(!panels.is_empty());
    assert!(wall.iter().all(|b| b.center.z < 0.0), "the left side only");
    for panel in &panels {
        // Level, sunk into the ground under its lower end.
        let low = 5.0 + (panel.center.x - panel.size.x / 2.0) * 0.05;
        let foot = panel.center.y - panel.size.y / 2.0;
        assert!(foot <= low + 4.2 / 0.35, "{foot} {low}");
        assert!(panel.rotation.to_euler(glam::EulerRot::YXZ).2.abs() < 1e-4);
    }
    // Made from Generators: its parts under the road, wire and all.
    set(
        &mut world,
        path,
        "RoadsideFence",
        item("TerrainPathRoadsideFence", "WovenWire"),
    );
    let mut generators = Generators::default();
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let made = names(&world, path);
    for name in ["WovenWire", "FencePost", "FencePostTop", "BraceWire"] {
        assert!(made.iter().any(|n| n == name), "{name} in {made:?}");
    }
    // Wire isn't painted; a Board (Ranch) fence's painted wood peels to
    // wood, as a floor plan's does.
    let under = |world: &World| -> Vec<(String, Option<Value>)> {
        world
            .get(path)
            .unwrap()
            .children()
            .iter()
            .map(|&id| world.get(id).unwrap())
            .filter(|part| part.name().starts_with("Fence"))
            .map(|part| {
                let paint = part
                    .attribute(axcenity_core::weathering::UNDER_PAINT)
                    .cloned();
                (part.name().to_owned(), paint)
            })
            .collect()
    };
    assert!(under(&world).iter().all(|(_, paint)| paint.is_none()));
    set(
        &mut world,
        path,
        "RoadsideFence",
        item("TerrainPathRoadsideFence", "Ranch"),
    );
    let problems = generators.update(&mut world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
    let boards = under(&world);
    assert!(boards.iter().any(|(name, _)| name == "FenceBoard"), "{boards:?}");
    let wood = Value::String("Wood".into());
    assert!(
        boards.iter().all(|(_, paint)| paint.as_ref() == Some(&wood)),
        "{boards:?}"
    );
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
    // The bands are reflective sheeting; the post is plain plastic.
    assert!(find("DelineatorBands").retroreflection > 0.5 && posts.retroreflection == 0.0);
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
    assert!((band_low - low - 840.0 * mm).abs() < 1.0 * mm);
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
