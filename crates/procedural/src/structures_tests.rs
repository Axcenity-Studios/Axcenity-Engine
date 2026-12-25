//! Bridges, tunnels and riprap a road's structures lay.

use std::sync::Arc;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, TerrainData, Value, Vector3, World};
use glam::{DVec2, DVec3};

use crate::Generators;
use crate::paths::{PathSettings, road_line_held};
use crate::road_props::{self, PropSettings};
use crate::roads::{Copied, Piece, SPACING};
use crate::structures::{self, Part, StructureSettings};

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    world.set_property(id, name, value).unwrap();
}

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(axcenity_core::EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A 256-unit terrain round the origin, `height` units high at each world
/// X (the same all along Z).
fn terrain(world: &mut World, height: impl Fn(f32) -> f32) -> InstanceId {
    let workspace = world.workspace();
    let land = world.create(ClassName::Terrain).unwrap();
    world.set_parent(land, Some(workspace)).unwrap();
    set(world, land, "Position", Value::Vector3(Vector3::default()));
    set(
        world,
        land,
        "Size",
        Value::Vector3(Vector3::new(256.0, 100.0, 256.0)),
    );
    let mut data = TerrainData::flat(129, 129, 0.0).unwrap();
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..129 {
        for x in 0..129 {
            heights[z * 129 + x] = height(x as f32 * 2.0 - 128.0) / 100.0;
        }
    }
    world.set_terrain(land, Arc::new(data));
    land
}

/// A Spline along X through `points` (X, height, Elevation) with an
/// asphalt TerrainPath in it, 20 wide.
fn road(world: &mut World, points: &[(f32, f32, &str)]) -> InstanceId {
    let workspace = world.workspace();
    let spline = world.create(ClassName::Spline).unwrap();
    world.set_parent(spline, Some(workspace)).unwrap();
    for &(x, y, elevation) in points {
        let point = world.create(ClassName::SplinePoint).unwrap();
        set(
            world,
            point,
            "Position",
            Value::Vector3(Vector3::new(x, y, 0.0)),
        );
        set(world, point, "Elevation", item("RoadElevation", elevation));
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
    path
}

/// A valley 30 deep across the road, its floor 40 across.
fn valley(x: f32) -> f32 {
    let t = ((x.abs() - 20.0) / 50.0).clamp(0.0, 1.0);
    30.0 * t * t * (3.0 - 2.0 * t)
}

/// A hill 40 high over the road's middle, down to 10 either side.
fn hill(x: f32) -> f32 {
    let t = ((x.abs() - 40.0) / 50.0).clamp(0.0, 1.0);
    40.0 - 30.0 * t * t * (3.0 - 2.0 * t)
}

/// A bridge over the valley, its ends on the ground at 30.
fn bridge(world: &mut World) -> InstanceId {
    let path = road(
        world,
        &[
            (-120.0, 30.0, "Ground"),
            (-70.0, 30.0, "Bridge"),
            (70.0, 30.0, "Bridge"),
            (120.0, 30.0, "Ground"),
        ],
    );
    set(world, path, "FollowGround", Value::Bool(true));
    path
}

/// A tunnel through the hill, level at 10.
fn tunnel(world: &mut World) -> InstanceId {
    road(
        world,
        &[
            (-120.0, 10.0, "Ground"),
            (-60.0, 10.0, "Tunnel"),
            (60.0, 10.0, "Tunnel"),
            (120.0, 10.0, "Ground"),
        ],
    )
}

fn ground_of(world: &World) -> impl Fn(DVec2) -> Option<f64> + use<> {
    road_props::ground_reader(world)
}

/// The structure pieces `path` lays, as the road maker lays them.
fn structure(world: &World, path: InstanceId) -> Vec<Piece> {
    let instance = world.get(path).unwrap();
    let settings = PathSettings::of(instance).unwrap();
    let kinds = StructureSettings::of(instance).unwrap();
    let props = PropSettings::of(instance).filter(PropSettings::any);
    let (line, held) = road_line_held(world, path, SPACING).unwrap();
    let line: Vec<DVec3> = line.into_iter().map(|p| p.as_dvec3()).collect();
    let mut copied = Vec::new();
    let mut pieces = structures::pieces(
        &settings,
        &kinds,
        props.as_ref(),
        &line,
        &held,
        &ground_of(world),
        &mut copied,
    )
    .unwrap();
    // (riprap's stones too, with their far copies checked on their own)
    pieces.extend(copied.into_iter().map(|c| c.piece));
    pieces
}

/// The pieces `path` lays with their own far copies, and those copies.
fn copied(world: &World, path: InstanceId) -> Vec<Copied> {
    let instance = world.get(path).unwrap();
    let settings = PathSettings::of(instance).unwrap();
    let kinds = StructureSettings::of(instance).unwrap();
    let props = PropSettings::of(instance).filter(PropSettings::any);
    let (line, held) = road_line_held(world, path, SPACING).unwrap();
    let line: Vec<DVec3> = line.into_iter().map(|p| p.as_dvec3()).collect();
    let mut copied = Vec::new();
    structures::pieces(
        &settings,
        &kinds,
        props.as_ref(),
        &line,
        &held,
        &ground_of(world),
        &mut copied,
    )
    .unwrap();
    copied
}

fn named<'a>(pieces: &'a [Piece], name: &str) -> &'a Piece {
    pieces
        .iter()
        .find(|p| p.name == name)
        .unwrap_or_else(|| panic!("no {name} in {:?}", names_of(pieces)))
}

fn names_of(pieces: &[Piece]) -> Vec<&'static str> {
    pieces.iter().map(|p| p.name).collect()
}

fn points(piece: &Piece) -> impl Iterator<Item = DVec3> + '_ {
    piece
        .body
        .positions
        .iter()
        .map(|p| DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2])))
}

/// The children of `path` (what the road maker made), by name.
fn made(world: &World, path: InstanceId) -> Vec<String> {
    world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .map(|&id| world.get(id).unwrap().name().to_owned())
        .collect()
}

fn update(world: &mut World) {
    let assets = Assets::new(std::env::temp_dir());
    let problems = Generators::default().update(world, &assets);
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn a_bridge_over_gently_rolling_ground_stays_on_its_fill() {
    // The road held 3.5 to 5 units over waves of ground: never high enough
    // anywhere to need a span, so no deck, only its ramps' fill.
    let mut world = World::new();
    terrain(&mut world, |x| 25.75 - 0.75 * (x / 6.0).cos());
    let path = bridge(&mut world);
    let pieces = structure(&world, path);
    assert!(
        pieces.iter().all(|p| !p.name.starts_with("Bridge")),
        "{:?}",
        names_of(&pieces)
    );
}

#[test]
fn a_girder_bridge_spans_the_valley_on_piers_between_two_abutments() {
    let mut world = World::new();
    terrain(&mut world, valley);
    let path = bridge(&mut world);
    let (line, held) = road_line_held(&world, path, SPACING).unwrap();
    let line: Vec<DVec3> = line.into_iter().map(|p| p.as_dvec3()).collect();
    // One span over the valley, starting where the road stands 3 over
    // the ground.
    let parts = structures::stretches(&line, &held, &ground_of(&world));
    let spans: Vec<_> = parts.iter().filter(|s| s.part == Part::Span).collect();
    assert_eq!(spans.len(), 1, "{parts:?}");
    let (a, b) = (line[spans[0].from], line[spans[0].to]);
    assert!(a.x < -40.0 && b.x > 40.0, "{a} {b}");
    assert!(a.y - f64::from(valley(a.x as f32)) > 3.0);

    let pieces = structure(&world, path);
    for name in [
        "BridgeDeck",
        "BridgeGirders",
        "BridgePiers",
        "BridgeParapets",
        "BridgeAbutments",
    ] {
        named(&pieces, name);
    }
    // The deck's top is just under the road's surface, all along.
    let deck = named(&pieces, "BridgeDeck");
    let top = points(deck).map(|p| p.y).fold(f64::MIN, f64::max);
    let road_top = line.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    assert!((top - road_top).abs() < 0.2, "{top} {road_top}");
    // Piers stand in the valley, their feet under its floor: the span is
    // over 90 long, so at least two piers 45 apart at most.
    let piers = named(&pieces, "BridgePiers");
    let lowest = points(piers).map(|p| p.y).fold(f64::MAX, f64::min);
    assert!(lowest < 0.0 && lowest > -3.0, "{lowest}");
    let feet: Vec<f64> = points(piers).filter(|p| p.y < 0.0).map(|p| p.x).collect();
    assert!(
        feet.iter().any(|&x| x < -5.0) && feet.iter().any(|&x| x > 5.0),
        "{feet:?}"
    );
    // A parapet along each edge, standing over the deck, past the road.
    let parapets = named(&pieces, "BridgeParapets");
    let (right, left) =
        points(parapets).fold((f64::MIN, f64::MAX), |(r, l), p| (r.max(p.z), l.min(p.z)));
    assert!(right > 10.5 && left < -10.5, "{right} {left}");

    // The road maker lays them as parts of the road.
    update(&mut world);
    let children = made(&world, path);
    for name in ["Surface", "BridgeDeck", "BridgePiers", "BridgeAbutments"] {
        assert!(children.iter().any(|n| n == name), "{children:?}");
    }
}

#[test]
fn every_bridge_kind_lays_its_own_structure() {
    for (kind, expect) in [
        ("Girder", &["BridgeGirders", "BridgePiers"][..]),
        ("Viaduct", &["BridgeGirders", "BridgePiers"]),
        ("Arch", &["BridgeArches", "ArchRings", "StoneParapets"]),
        ("Truss", &["BridgeTruss"]),
        (
            "Suspension",
            &["BridgeTowers", "BridgeCables", "BridgeGirders"],
        ),
    ] {
        let mut world = World::new();
        terrain(&mut world, valley);
        let path = bridge(&mut world);
        set(&mut world, path, "Bridge", item("TerrainPathBridge", kind));
        let pieces = structure(&world, path);
        for name in expect.iter().chain(&["BridgeAbutments"]) {
            named(&pieces, name);
        }
        // Each is closed (its faces face out) and collides.
        for piece in &pieces {
            assert!(piece.body.volume() > 0.0, "{kind} {}", piece.name);
            assert!(!piece.body.pieces.is_empty(), "{kind} {}", piece.name);
        }
        if kind == "Arch" {
            // Half-circle arches as high as fit under the road, on stone
            // piers down into the valley's floor.
            let rings = named(&pieces, "ArchRings");
            let (low, high) =
                points(rings).fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
            assert!(low > 5.0 && high < 30.0 && high - low > 8.0, "{low} {high}");
            let walls = named(&pieces, "BridgeArches");
            let foot = points(walls).map(|p| p.y).fold(f64::MAX, f64::min);
            assert!(foot < 0.0, "{foot}");
            assert!(!names_of(&pieces).contains(&"BridgeDeck"));
        }
        if kind == "Suspension" {
            // Its cables go into anchorages on the ground past each end of
            // the deck, sunk under the ground there (30 high).
            let deck = points(named(&pieces, "BridgeGirders"))
                .map(|p| p.x.abs())
                .fold(0.0, f64::max);
            let past: Vec<DVec3> = points(named(&pieces, "BridgeTowers"))
                .filter(|p| p.x.abs() > deck + 8.0)
                .collect();
            assert!(past.iter().any(|p| p.x < 0.0) && past.iter().any(|p| p.x > 0.0));
            assert!(past.iter().all(|p| p.x.abs() < deck + 25.0));
            assert!(past.iter().map(|p| p.y).fold(f64::MAX, f64::min) < 30.0);
            let cables = points(named(&pieces, "BridgeCables"))
                .map(|p| p.x.abs())
                .fold(0.0, f64::max);
            assert!(cables > deck + 8.0, "{cables} {deck}");
        }
        update(&mut world);
    }
}

#[test]
fn a_tunnel_has_a_lining_portals_lamps_and_lights_under_the_hill() {
    for kind in ["Mountain", "Box"] {
        let mut world = World::new();
        terrain(&mut world, hill);
        let path = tunnel(&mut world);
        set(&mut world, path, "Tunnel", item("TerrainPathTunnel", kind));
        let pieces = structure(&world, path);
        for name in [
            "TunnelLining",
            "TunnelPortals",
            "TunnelWalkways",
            "TunnelLamps",
            "PortalTrim",
        ] {
            named(&pieces, name);
        }
        assert_eq!(
            names_of(&pieces).contains(&"PortalWings"),
            kind == "Mountain"
        );
        // The lining keeps under the hill wherever it runs.
        let lining = named(&pieces, "TunnelLining");
        for p in points(lining) {
            assert!(p.y < f64::from(hill(p.x as f32)), "{kind} {p}");
        }
        // The portals stand where the hill is 18 over the road, one each
        // end, reaching up to the hill's slope.
        let portals = named(&pieces, "TunnelPortals");
        let xs: Vec<f64> = points(portals).map(|p| p.x).collect();
        assert!(xs.iter().any(|&x| x < -40.0) && xs.iter().any(|&x| x > 40.0));
        assert!(
            xs.iter().all(|&x| x.abs() > 40.0 && x.abs() < 90.0),
            "{kind}"
        );
        let top = points(portals).map(|p| p.y).fold(f64::MIN, f64::max);
        assert!(top > 10.0 + 18.0, "{kind} {top}");
        // A collar stands out of each face round the opening, and a
        // coping tops it.
        let face = xs.iter().map(|x| x.abs()).fold(0.0, f64::max);
        let trim = named(&pieces, "PortalTrim");
        let out = points(trim).map(|p| p.x.abs()).fold(0.0, f64::max);
        assert!(out > face + 0.5, "{kind} {out} {face}");
        let cap = points(trim).map(|p| p.y).fold(f64::MIN, f64::max);
        assert!(cap > top, "{kind} {cap} {top}");

        update(&mut world);
        let lights: Vec<Vector3> = world
            .get(path)
            .unwrap()
            .children()
            .iter()
            .map(|&id| world.get(id).unwrap())
            .filter(|i| i.name() == "TunnelLight")
            .map(|i| i.property("Position").and_then(Value::as_vector3).unwrap())
            .collect();
        assert!(lights.len() >= 3, "{kind} {}", lights.len());
        for at in &lights {
            assert!(at.y > 10.0 && at.y < hill(at.x) - 3.0, "{kind} {at:?}");
        }
        // Off: neither lamps nor lights.
        set(&mut world, path, "TunnelLights", Value::Bool(false));
        assert!(!names_of(&structure(&world, path)).contains(&"TunnelLamps"));
        update(&mut world);
        assert!(!made(&world, path).iter().any(|n| n == "TunnelLight"));
    }
}

/// Applies `path` to the only terrain, as the editor's Apply does.
/// Returns how many samples and cells it changed.
fn apply(world: &mut World, path: InstanceId) -> usize {
    let land = world.all_below(world.workspace(), |c| c == ClassName::Terrain)[0];
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let placement = axcenity_terrain::Placement::of(world.get(land).unwrap()).unwrap();
    let (line, held) = road_line_held(world, path, 0.5).unwrap();
    let mut data = TerrainData::clone(world.terrain(land).unwrap());
    let before = data.clone();
    crate::paths::apply_line_held(&mut data, &placement, &line, &held, &settings, None, None);
    let changed = (0..data.heights().len())
        .filter(|&i| {
            data.heights()[i] != before.heights()[i]
                || data.is_hole(i % 129, i / 129) != before.is_hole(i % 129, i / 129)
        })
        .count();
    world.set_terrain(land, Arc::new(data));
    changed
}

#[test]
fn apply_holes_a_tunnels_mouths_and_nothing_else() {
    let mut world = World::new();
    let land = terrain(&mut world, hill);
    let path = tunnel(&mut world);
    let pieces = structure(&world, path);
    assert!(apply(&mut world, path) > 0);
    let data = world.terrain(land).unwrap().clone();
    // Cells by world X (each 2 wide, from -128) along the road's middle.
    let holed: Vec<f32> = (0..128)
        .filter(|&x| data.is_hole(x, 64))
        .map(|x| x as f32 * 2.0 - 128.0)
        .collect();
    // A few cells at each end of the bore, none in the cutting or over
    // the deep middle.
    assert!(!holed.is_empty(), "no holes");
    assert!(
        holed.iter().all(|x| x.abs() > 40.0 && x.abs() < 80.0),
        "{holed:?}"
    );
    assert!(
        holed.iter().any(|&x| x < 0.0) && holed.iter().any(|&x| x > 0.0),
        "{holed:?}"
    );
    // Each portal stands over its holes, and the floor runs out over them.
    let portal_x: Vec<f64> = points(named(&pieces, "TunnelPortals"))
        .map(|p| p.x)
        .collect();
    let (near, far) = portal_x.iter().fold((f64::MAX, f64::MIN), |(a, b), &x| {
        (a.min(x.abs()), b.max(x.abs()))
    });
    for x in &holed {
        let x = f64::from(x.abs());
        assert!(x + 1.0 > near - 4.0 && x < far + 2.0, "{x} {near} {far}");
    }
    // Only within the lining's width across the road (half 10 + walkway
    // 1.8 + lining 1.4).
    let widest = (0..128)
        .flat_map(|z| (0..128).map(move |x| (x, z)))
        .filter(|&(x, z)| data.is_hole(x, z))
        .map(|(_, z)| (z as f32 * 2.0 - 128.0 + 1.0).abs())
        .fold(0.0, f32::max);
    assert!(widest < 13.3, "{widest}");
    // The road and its tunnel are what they were, and a second Apply
    // changes nothing more.
    assert_eq!(names_of(&structure(&world, path)), names_of(&pieces));
    assert_eq!(apply(&mut world, path), 0);
}

#[test]
fn riprap_lines_an_embankments_sides_only_when_asked() {
    let mut world = World::new();
    terrain(&mut world, |_| 10.0);
    let path = road(
        &mut world,
        &[
            (-120.0, 10.0, "Ground"),
            (-60.0, 20.0, "Embankment"),
            (60.0, 20.0, "Embankment"),
            (120.0, 10.0, "Ground"),
        ],
    );
    set(&mut world, path, "FollowGround", Value::Bool(true));
    assert!(structure(&world, path).is_empty());
    set(
        &mut world,
        path,
        "EmbankmentSides",
        item("TerrainPathEmbankment", "Riprap"),
    );
    let pieces = structure(&world, path);
    let riprap = named(&pieces, "Riprap");
    // Down each side 1 in 2 from the road's edge (10 out) to the ground
    // 10 under it: about 20 further out.
    let (right, left) = points(riprap)
        .filter(|p| p.x.abs() < 5.0)
        .fold((f64::MIN, f64::MAX), |(r, l), p| (r.max(p.z), l.min(p.z)));
    assert!(right > 28.0 && right < 35.0, "{right}");
    assert!(left < -28.0 && left > -35.0, "{left}");
    // Rough: its corners and stones don't all lie on one slope (it
    // falls 1 in 2 out from the road).
    let off_slope: Vec<f64> = points(riprap)
        .chain(points(named(&pieces, "RiprapStones")))
        .filter(|p| p.x.abs() < 5.0 && p.z > 14.0 && p.z < 24.0)
        .map(|p| p.y + p.z / 2.0)
        .collect();
    let spread = off_slope.iter().fold(f64::MIN, |a, &b| a.max(b))
        - off_slope.iter().fold(f64::MAX, |a, &b| a.min(b));
    assert!(spread > 1.0, "{spread}");
    // Loose stones from the debris generator lie down both sides, from
    // below the soil at the top out to the foot, and don't collide. They
    // come in sections along the road, each in the stone's material file,
    // with two simpler copies made of each stone's own simpler copy.
    let copies = copied(&world, path);
    let sections: Vec<&Piece> = copies.iter().map(|c| &c.piece).collect();
    let lods: Vec<&Vec<axcenity_mesh_edit::profile::Body>> =
        copies.iter().map(|c| &c.lods).collect();
    assert!(sections.len() >= 4, "{}", sections.len());
    let stone_points = || sections.iter().flat_map(|s| points(s));
    let (near, far) = stone_points()
        .filter(|p| p.x.abs() < 40.0)
        .fold((f64::MAX, 0.0_f64), |(a, b), p| {
            (a.min(p.z.abs()), b.max(p.z.abs()))
        });
    assert!(near > 10.5 && far > 26.0 && far < 38.0, "{near} {far}");
    assert!(stone_points().any(|p| p.z < 0.0) && stone_points().any(|p| p.z > 0.0));
    let soil = named(&pieces, "RiprapSoil");
    let soil_out = points(soil)
        .filter(|p| p.x.abs() < 5.0)
        .map(|p| p.z.abs())
        .fold(0.0, f64::max);
    assert!(soil_out > 11.0 && soil_out < 13.5, "{soil_out}");
    for (section, lods) in sections.iter().zip(&lods) {
        assert!(!section.collides);
        assert_eq!(section.variant, structures::RIPRAP_STONE_MATERIAL);
        let triangles = |body: &axcenity_mesh_edit::profile::Body| body.indices.len() / 3;
        assert_eq!(lods.len(), 2);
        let (full, middle, far) = (
            triangles(&section.body),
            triangles(&lods[0]),
            triangles(&lods[1]),
        );
        assert!(
            full >= 2 * middle && middle >= 2 * far && far > 0,
            "{full} {middle} {far}"
        );
        assert!(full <= 65_536, "{full}");
    }
    // Small stones (0.3 to 0.6 m), so thousands of them on a 120-unit
    // causeway.
    let stones_seen = lods.iter().map(|l| l[1].positions.len()).sum::<usize>();
    assert!(stones_seen > 2000, "{stones_seen}");
    // Packed: no spot of the slope is far from a stone.
    let near_stone: Vec<DVec2> = stone_points().map(|p| DVec2::new(p.x, p.z)).collect();
    for z in 13..26 {
        for x in -20..20 {
            let spot = DVec2::new(f64::from(x), f64::from(z));
            assert!(
                near_stone.iter().any(|p| p.distance(spot) < 0.8),
                "bare slope at {spot}"
            );
        }
    }
    // Thinner riprap lays fewer of the slope's stones (the same ones,
    // by their own rolls) but all of the foot's.
    let count =
        |copies: &[Copied]| -> usize { copies.iter().map(|c| c.lods[1].positions.len()).sum() };
    let packed = count(&copies);
    set(&mut world, path, "RiprapDensity", Value::Number(0.4));
    let thin = copied(&world, path);
    let fewer = count(&thin) as f64 / packed as f64;
    assert!(fewer > 0.35 && fewer < 0.65, "{fewer}");
    let farthest = |copies: &[Copied]| {
        copies
            .iter()
            .flat_map(|c| points(&c.piece))
            .filter(|p| p.x.abs() < 40.0)
            .map(|p| p.z.abs())
            .fold(0.0, f64::max)
    };
    assert!((farthest(&thin) - farthest(&copies)).abs() < 0.5);
    set(&mut world, path, "RiprapDensity", Value::Number(1.0));

    // Once Apply has filled the embankment, the same stone lies on it.
    let land = world.all_below(world.workspace(), |c| c == ClassName::Terrain)[0];
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let placement = axcenity_terrain::Placement::of(world.get(land).unwrap()).unwrap();
    let (line, held) = road_line_held(&world, path, 0.5).unwrap();
    let mut data = TerrainData::clone(world.terrain(land).unwrap());
    crate::paths::apply_line_held(&mut data, &placement, &line, &held, &settings, None, None);
    world.set_terrain(land, Arc::new(data));
    let pieces = structure(&world, path);
    let after = points(named(&pieces, "Riprap"))
        .filter(|p| p.x.abs() < 5.0)
        .map(|p| p.z)
        .fold(f64::MIN, f64::max);
    assert!((after - right).abs() < 2.0, "{after} {right}");
}

/// Applies `path` to the only terrain with the level shelf the editor
/// keeps for its barrier's posts (`road_props::shelf_sides`).
fn apply_with_shelf(world: &mut World, path: InstanceId) {
    let land = world.all_below(world.workspace(), |c| c == ClassName::Terrain)[0];
    let mut settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    settings.shelf = road_props::shelf_sides(world.get(path).unwrap());
    let placement = axcenity_terrain::Placement::of(world.get(land).unwrap()).unwrap();
    let (line, held) = road_line_held(world, path, 0.5).unwrap();
    let mut data = TerrainData::clone(world.terrain(land).unwrap());
    crate::paths::apply_line_held(&mut data, &placement, &line, &held, &settings, None, None);
    world.set_terrain(land, Arc::new(data));
}

#[test]
fn gabions_step_down_an_embankments_sides_in_wire_baskets_of_stone() {
    let mut world = World::new();
    terrain(&mut world, |_| 10.0);
    let path = road(
        &mut world,
        &[
            (-120.0, 10.0, "Ground"),
            (-60.0, 20.0, "Embankment"),
            (60.0, 20.0, "Embankment"),
            (120.0, 10.0, "Ground"),
        ],
    );
    set(&mut world, path, "FollowGround", Value::Bool(true));
    set(
        &mut world,
        path,
        "EmbankmentSides",
        item("TerrainPathEmbankment", "Gabions"),
    );
    let pieces = structure(&world, path);
    let names = names_of(&pieces);
    assert!(
        names.contains(&"Gabions") && names.contains(&"GabionSoil"),
        "{names:?}"
    );
    assert!(!names.contains(&"Riprap"), "{names:?}");
    // The road's edge is 10 out and over 10 above the ground (its line
    // swings a little high between the points); its sides fall 1 in 2.
    // Courses 0.5 m (1.43 units) high: their tops step down, each 2.86
    // further out, the highest under the road's edge.
    let (line, _) = road_line_held(&world, path, SPACING).unwrap();
    let road = f64::from(line.iter().find(|p| p.x.abs() < 1.0).unwrap().y);
    let core = named(&pieces, "Gabions");
    assert!(core.collides);
    // (dark, the gaps between the stones)
    assert!(core.variant.is_empty());
    let middle: Vec<DVec3> = points(core).filter(|p| p.x.abs() < 3.0).collect();
    let top = middle.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    assert!(top < road - 0.8 && top > road - 1.5, "{top} {road}");
    let mut tops: Vec<i64> = middle
        .iter()
        .filter(|p| p.z > 0.0)
        .map(|p| (p.y * 10.0).round() as i64)
        .collect();
    tops.sort_unstable();
    tops.dedup();
    // Every course's top and bottom, about 1.43 apart, down to the ground.
    let levels = tops.len();
    assert!(levels >= 8, "{tops:?}");
    let lowest = middle.iter().map(|p| p.y).fold(f64::MAX, f64::min);
    assert!(lowest < 10.5, "{lowest}");
    // Out to where the side meets the ground, about 20 past the edge.
    let (right, left) = middle
        .iter()
        .fold((f64::MIN, f64::MAX), |(r, l), p| (r.max(p.z), l.min(p.z)));
    let foot = 10.0 + 2.0 * (road - 10.0);
    assert!(right > foot - 1.0 && right < foot + 4.0, "{right} {foot}");
    assert!(left < 1.0 - foot && left > -foot - 4.0, "{left} {foot}");
    // Every spot of the slope from the soil to its foot is under a
    // basket: its top stands over the slope there.
    for z in 13..(foot as i32 - 1) {
        let z = f64::from(z) + 0.5;
        let slope = road - (z - 10.0) / 2.0;
        let over = middle
            .iter()
            // (within a tread's half depth: a core has corners only at
            // its front and back)
            .filter(|p| (p.z - z).abs() < 1.5)
            .map(|p| p.y)
            .fold(f64::MIN, f64::max);
        // (the core half a stone behind the mesh)
        assert!(
            over > slope - 0.35,
            "bare slope at {z}: {over} under {slope}"
        );
    }
    // Stones and wire in sections along each side, with simpler copies;
    // the wire in the roadside's galvanized steel.
    let copies = copied(&world, path);
    let wire: Vec<&Copied> = copies
        .iter()
        .filter(|c| c.piece.name == "GabionWire")
        .collect();
    let stones: Vec<&Copied> = copies
        .iter()
        .filter(|c| c.piece.name == "GabionStones")
        .collect();
    assert!(
        wire.len() >= 4 && stones.len() >= 4,
        "{} {}",
        wire.len(),
        stones.len()
    );
    let triangles = |body: &axcenity_mesh_edit::profile::Body| body.indices.len() / 3;
    for c in wire.iter().chain(&stones) {
        assert!(!c.piece.collides);
        assert_eq!(c.lods.len(), 2);
        let (full, middle, far) = (
            triangles(&c.piece.body),
            triangles(&c.lods[0]),
            triangles(&c.lods[1]),
        );
        assert!(
            full > middle && middle > far && far > 0,
            "{full} {middle} {far}"
        );
        assert!(full <= 400_000, "{full}");
    }
    assert!(
        wire.iter()
            .all(|c| c.piece.variant == road_props::DULL_GALVANIZED_MATERIAL)
    );
    assert!(
        stones
            .iter()
            .all(|c| c.piece.variant == structures::RIPRAP_STONE_MATERIAL)
    );
    // The stones stand half out of the dark core, so they read as stones.
    let stone_top = stones
        .iter()
        .flat_map(|c| points(&c.piece))
        .filter(|p| p.x.abs() < 3.0)
        .map(|p| p.y)
        .fold(f64::MIN, f64::max);
    assert!(stone_top > top + 0.15, "{stone_top} {top}");
    // The stones lie just behind the mesh: none stands out of a basket.
    for c in &stones {
        for p in points(&c.piece).filter(|p| p.x.abs() < 3.0 && p.z > 12.0) {
            // (A tread stands at most a course, 1.43, over the slope.)
            let highest = road - (p.z - 10.0) / 2.0 + 1.43;
            assert!(p.y < highest, "stone out of its basket at {p}");
        }
    }

    // Once Apply has filled the embankment (keeping its shelf for a
    // barrier's posts), the same baskets stand on it.
    set(
        &mut world,
        path,
        "Barrier",
        item("TerrainPathBarrier", "Guardrail"),
    );
    let before = points(named(&structure(&world, path), "Gabions"))
        .filter(|p| p.x.abs() < 3.0)
        .fold(f64::MIN, |a, p| a.max(p.z));
    apply_with_shelf(&mut world, path);
    let after = points(named(&structure(&world, path), "Gabions"))
        .filter(|p| p.x.abs() < 3.0)
        .fold(f64::MIN, |a, p| a.max(p.z));
    assert!((after - before).abs() < 2.0, "{after} {before}");
    // Riprap too lies from the shelf's end down to the foot.
    set(
        &mut world,
        path,
        "EmbankmentSides",
        item("TerrainPathEmbankment", "Riprap"),
    );
    let riprap = points(named(&structure(&world, path), "Riprap"))
        .filter(|p| p.x.abs() < 3.0)
        .fold(f64::MIN, |a, p| a.max(p.z));
    assert!(riprap > foot - 1.0, "{riprap} {foot}");
}

#[test]
fn a_road_on_the_ground_lays_no_structure() {
    let mut world = World::new();
    terrain(&mut world, valley);
    let path = road(
        &mut world,
        &[(-120.0, 30.0, "Ground"), (120.0, 30.0, "Ground")],
    );
    set(&mut world, path, "FollowGround", Value::Bool(true));
    assert!(structure(&world, path).is_empty());
    assert!(!structures::reads_ground(&world, path));
    update(&mut world);
    // (Its 240 units are cut into stretches, all of them surface.)
    let mut names = made(&world, path);
    names.dedup();
    assert_eq!(names, ["Surface"]);
}

#[test]
fn retaining_walls_and_streetlights_leave_a_tunnel_to_its_own_lamps() {
    let mut world = World::new();
    terrain(&mut world, hill);
    let path = tunnel(&mut world);
    set(&mut world, path, "RetainingWalls", Value::Bool(true));
    set(
        &mut world,
        path,
        "StreetLights",
        item("TerrainPathLights", "Arm"),
    );
    set(&mut world, path, "StreetLightSpacing", Value::Number(20.0));
    update(&mut world);
    let children: Vec<_> = world
        .get(path)
        .unwrap()
        .children()
        .iter()
        .map(|&id| world.get(id).unwrap())
        .collect();
    // The cutting leading in has its walls; the bore has none.
    let (line, held) = road_line_held(&world, path, SPACING).unwrap();
    let line: Vec<DVec3> = line.into_iter().map(|p| p.as_dvec3()).collect();
    let bore = structures::stretches(&line, &held, &ground_of(&world))
        .into_iter()
        .find(|s| s.part == Part::Bore)
        .unwrap();
    let (a, b) = (line[bore.from].x, line[bore.to].x);
    let inside = |x: f64| x > a + 3.0 && x < b - 3.0;
    for light in children.iter().filter(|i| i.name() == "StreetLight") {
        let at = light
            .property("Position")
            .and_then(Value::as_vector3)
            .unwrap();
        assert!(!inside(f64::from(at.x)), "{at:?}");
    }
    assert!(children.iter().any(|i| i.name() == "StreetLight"));
    assert!(children.iter().any(|i| i.name() == "TunnelLight"));
    assert!(children.iter().any(|i| i.name() == "RetainingWalls"));
    let instance = world.get(path).unwrap();
    let mut props = PropSettings::of(instance).unwrap();
    (props.wall_gaps, props.light_gaps) = structures::prop_gaps(&line, &held, &ground_of(&world));
    let settings = PathSettings::of(instance).unwrap();
    let pieces = road_props::pieces(
        &settings,
        &props,
        &line,
        false,
        &Default::default(),
        ground_of(&world),
    )
    .unwrap();
    let walls = named(&pieces, "RetainingWalls");
    assert!(points(walls).all(|p| !inside(p.x)));
}

#[test]
fn a_deck_makes_room_for_a_barrier_and_lowers_its_edge_for_it() {
    let mut world = World::new();
    terrain(&mut world, valley);
    let path = bridge(&mut world);
    let plain = named(&structure(&world, path), "BridgeParapets")
        .body
        .positions
        .iter()
        .map(|p| f64::from(p[1]))
        .fold(f64::MIN, f64::max);
    set(
        &mut world,
        path,
        "Barrier",
        item("TerrainPathBarrier", "Guardrail"),
    );
    let pieces = structure(&world, path);
    let deck = named(&pieces, "BridgeDeck");
    let wide = points(deck).map(|p| p.z.abs()).fold(0.0, f64::max);
    // Past the guardrail, standing 2 past the road's edge.
    assert!(wide > 10.0 + 2.0 + 1.0, "{wide}");
    let edge = named(&pieces, "BridgeParapets")
        .body
        .positions
        .iter()
        .map(|p| f64::from(p[1]))
        .fold(f64::MIN, f64::max);
    assert!(edge < plain - 1.5, "{edge} {plain}");
    update(&mut world);
    let children = made(&world, path);
    assert!(children.iter().any(|n| n == "Guardrails"), "{children:?}");
}
