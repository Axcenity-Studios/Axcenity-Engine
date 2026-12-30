//! Bridges, tunnels and riprap a road's structures lay.

use std::sync::Arc;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, TerrainData, Value, Vector3, World};
use glam::{DVec2, DVec3};

use crate::Generators;
use crate::elevation::Clearance;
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
    terrain_xz(world, |x, _| height(x))
}

/// As [`terrain`], its height at world (X, Z).
fn terrain_xz(world: &mut World, height: impl Fn(f32, f32) -> f32) -> InstanceId {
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
            heights[z * 129 + x] = height(x as f32 * 2.0 - 128.0, z as f32 * 2.0 - 128.0) / 100.0;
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
        &structures::ground_reader(world, &line),
        &crate::road_props::cell_top_reader(world),
        &crate::road_props::hole_cell_reader(world),
        &structures::roads_below(world, path, &line),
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
        &structures::ground_reader(world, &line),
        &crate::road_props::cell_top_reader(world),
        &crate::road_props::hole_cell_reader(world),
        &structures::roads_below(world, path, &line),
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

/// Looking at `bodies` from far off toward `-toward`, at points 0.02
/// apart over `us` along `u` and `vs` along `v` (both square to
/// `toward`): how many first meet one of `front` (not `behind`), and how
/// many meet any.
fn first_seen(
    front: &[&axcenity_mesh_edit::profile::Body],
    behind: &[&axcenity_mesh_edit::profile::Body],
    [toward, u, v]: [DVec3; 3],
    us: (f64, f64),
    vs: (f64, f64),
) -> (usize, usize) {
    const STEP: f64 = 0.02;
    let (nu, nv) = (
        ((us.1 - us.0) / STEP) as usize,
        ((vs.1 - vs.0) / STEP) as usize,
    );
    // (nearest, whether in front)
    let mut seen = vec![(f64::MIN, None); nu * nv];
    for (is_front, body) in front
        .iter()
        .map(|b| (true, b))
        .chain(behind.iter().map(|b| (false, b)))
    {
        let at = |i: u32| {
            let p = DVec3::from(body.positions[i as usize].map(f64::from));
            DVec3::new(p.dot(u), p.dot(v), p.dot(toward))
        };
        for t in body.indices.chunks_exact(3) {
            let [p, q, r] = [at(t[0]), at(t[1]), at(t[2])];
            let (low, high) = (p.min(q).min(r), p.max(q).max(r));
            if high.x < us.0 || low.x > us.1 || high.y < vs.0 || low.y > vs.1 {
                continue;
            }
            let area = (q.x - p.x) * (r.y - p.y) - (r.x - p.x) * (q.y - p.y);
            if area.abs() < 1e-12 {
                continue;
            }
            let i0 = ((low.x - us.0) / STEP).ceil().max(0.0) as usize;
            let i1 = (((high.x - us.0) / STEP).floor() as usize).min(nu - 1);
            let j0 = ((low.y - vs.0) / STEP).ceil().max(0.0) as usize;
            let j1 = (((high.y - vs.0) / STEP).floor() as usize).min(nv - 1);
            for i in i0..=i1 {
                for j in j0..=j1 {
                    let (x, y) = (us.0 + i as f64 * STEP, vs.0 + j as f64 * STEP);
                    let w1 = ((x - p.x) * (r.y - p.y) - (r.x - p.x) * (y - p.y)) / area;
                    let w2 = ((q.x - p.x) * (y - p.y) - (x - p.x) * (q.y - p.y)) / area;
                    if w1 < 0.0 || w2 < 0.0 || w1 + w2 > 1.0 {
                        continue;
                    }
                    let depth = p.z + w1 * (q.z - p.z) + w2 * (r.z - p.z);
                    let cell = &mut seen[i * nv + j];
                    if depth > cell.0 {
                        *cell = (depth, Some(is_front));
                    }
                }
            }
        }
    }
    let met = seen.iter().filter_map(|(_, front)| *front);
    (met.clone().filter(|&front| front).count(), met.count())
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
    let parts = structures::stretches(&line, &held, &ground_of(&world), Clearance::ROAD);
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
        (
            "Girder",
            &["BridgeGirders", "BridgePiers", "BridgeBearings"][..],
        ),
        (
            "SteelGirder",
            &["SteelGirders", "BridgePiers", "BridgeBearings"],
        ),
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
        // Cast concrete, weathering steel and an arch's dressed stone are
        // drawn photographed; the rest keeps its plain material.
        for piece in pieces
            .iter()
            .filter(|p| !p.name.starts_with("AbutmentPanels"))
        {
            let look = if piece.name == "SteelGirders" {
                structures::WEATHERING_STEEL_MATERIAL
            } else if piece.name == "ArchRings" {
                structures::BRIDGE_RING_STONE_MATERIAL
            } else if matches!(piece.name, "BridgeArches" | "StoneParapets") {
                structures::BRIDGE_STONE_MATERIAL
            } else if piece.material == axcenity_core::Material::Concrete
                && piece.name.starts_with("Bridge")
            {
                structures::BRIDGE_CONCRETE_MATERIAL
            } else {
                ""
            };
            assert_eq!(piece.variant, look, "{kind} {}", piece.name);
        }
        assert_eq!(
            named(&pieces, "BridgeAbutments").variant,
            structures::BRIDGE_CONCRETE_MATERIAL
        );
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
            // The ring is cut into wedge stones (each its own convex
            // piece), five or more an opening each side, with mortar set
            // back behind their joints.
            let stones = rings.body.pieces.len();
            assert!(stones >= 20, "{stones} stones");
            let mortar = named(&pieces, "ArchMortar");
            assert_eq!(mortar.variant, "");
            assert!(mortar.body.pieces.len() * 10 > stones * 8);
            let walls = named(&pieces, "BridgeArches");
            let foot = points(walls).map(|p| p.y).fold(f64::MAX, f64::min);
            assert!(foot < 0.0, "{foot}");
            assert!(!names_of(&pieces).contains(&"BridgeDeck"));
            // Its stone is its true size everywhere, also up the steep
            // sides of each opening: no face's texture is squeezed into a
            // streak (a copy covers 6 units).
            let body = &walls.body;
            let squeezed = body
                .indices
                .chunks_exact(3)
                .filter(|t| {
                    let p = [t[0], t[1], t[2]]
                        .map(|i| DVec3::from(body.positions[i as usize].map(f64::from)));
                    let uv = [t[0], t[1], t[2]]
                        .map(|i| DVec2::from(body.uvs[i as usize].map(f64::from)) * 6.0);
                    let area = (p[1] - p[0]).cross(p[2] - p[0]).length() / 2.0;
                    let mapped = (uv[1] - uv[0]).perp_dot(uv[2] - uv[0]).abs() / 2.0;
                    area > 0.05 && mapped < 0.3 * area
                })
                .count();
            assert_eq!(squeezed, 0, "faces with a streaked texture");
        }
        if kind == "Girder" || kind == "SteelGirder" {
            // Girders as deep as real ones for their span (1.4 to 1.8 m
            // concrete, 1.2 to 3 m steel), the deck on them, on bearing
            // pads over the piers' caps; the piers stand on pedestals down
            // into the valley floor.
            let name = if kind == "Girder" {
                "BridgeGirders"
            } else {
                "SteelGirders"
            };
            let girders = named(&pieces, name);
            let (low, high) = points(girders)
                .filter(|p| p.x.abs() < 20.0)
                .fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
            let deep = (high - low) * 0.35;
            let (least, most) = if kind == "Girder" {
                (1.3, 1.9)
            } else {
                (1.1, 3.1)
            };
            assert!(deep > least && deep < most, "{kind} {deep} m");
            let pads = named(&pieces, "BridgeBearings");
            let pad_top = points(pads).map(|p| p.y).fold(f64::MIN, f64::max);
            assert!((pad_top - low).abs() < 0.05, "{pad_top} {low}");
            let piers = named(&pieces, "BridgePiers");
            let foot = points(piers).map(|p| p.y).fold(f64::MAX, f64::min);
            assert!(foot < 0.0, "{foot}");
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
        let lights: Vec<&axcenity_core::Instance> = world
            .get(path)
            .unwrap()
            .children()
            .iter()
            .map(|&id| world.get(id).unwrap())
            .filter(|i| i.name() == "TunnelLight")
            .collect();
        // Brighter than a street's lights, as a road tunnel is lit.
        for light in &lights {
            assert!(
                matches!(light.property("Brightness"), Some(Value::Number(b)) if *b >= 3.0),
                "{kind} {:?}",
                light.property("Brightness")
            );
        }
        let lights: Vec<Vector3> = lights
            .iter()
            .map(|i| i.property("Position").and_then(Value::as_vector3).unwrap())
            .collect();
        assert!(lights.len() >= 3, "{kind} {}", lights.len());
        for at in &lights {
            assert!(at.y > 10.0 && at.y < hill(at.x) - 3.0, "{kind} {at:?}");
        }
        // Evenly lit: one at every lamp, close enough that each reaches
        // well past the next, with no dark stretch between.
        let mut along: Vec<f32> = lights.iter().map(|at| at.x).collect();
        along.sort_by(f32::total_cmp);
        for pair in along.windows(2) {
            assert!(pair[1] - pair[0] < 10.0, "{kind} lights {pair:?} apart");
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
    let mut settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    // Its slopes start past its barriers, as the editor sets them, and
    // its culverts' soil is the third layer.
    settings.shelf = crate::road_props::shelf_sides(world.get(path).unwrap());
    settings.soil_layer = Some(SOIL_LAYER);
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

/// The layer [`apply`] paints round culverts.
const SOIL_LAYER: usize = 2;

/// Flat ground at 20 with a stream's bed 8 deeper across the road at X 0.
fn stream(x: f32) -> f32 {
    20.0 - 8.0 * (1.0 - x.abs() / 15.0).max(0.0)
}

/// A road on an embankment 10 up across the stream, laying box culverts.
fn culverted(world: &mut World) -> InstanceId {
    let path = road(
        world,
        &[(-100.0, 30.0, "Embankment"), (100.0, 30.0, "Embankment")],
    );
    set(world, path, "Culverts", item("TerrainPathCulvert", "Box"));
    path
}

#[test]
fn a_fill_over_a_stream_has_a_box_culvert_through_it_at_the_bed() {
    let mut world = World::new();
    terrain(&mut world, stream);
    let path = culverted(&mut world);
    let pieces = structure(&world, path);
    for name in [
        "CulvertBarrels",
        "CulvertHeadwalls",
        "CulvertWingWalls",
        "CulvertAprons",
    ] {
        assert!(named(&pieces, name).body.volume() > 0.0, "{name}");
    }
    // One culvert, at the stream, square across the road (along Z) and
    // out past the fill's foot each side.
    let barrel: Vec<DVec3> = points(named(&pieces, "CulvertBarrels")).collect();
    let xs = barrel
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
    assert!(
        barrel.iter().all(|p| p.x.abs() < 8.0),
        "only at the stream {xs:?}"
    );
    let reach = barrel.iter().map(|p| p.z.abs()).fold(0.0, f64::max);
    assert!(reach > 20.0, "{reach}");
    // Its floor on the bed, its top under the road's buried surface.
    let low = barrel.iter().map(|p| p.y).fold(f64::MAX, f64::min);
    let high = barrel.iter().map(|p| p.y).fold(f64::MIN, f64::max);
    // (the bed is the highest corner of the toe's cell, here up to a cell
    // up the stream's V from its bottom at 12)
    assert!(low > 12.0 - 1.0 && low < 12.0 + 1.5, "{low}");
    assert!(high < 30.0 - 0.8 - 1.0, "{high}");
    // Aprons sit on the bed, beyond the headwalls.
    let apron_top = points(named(&pieces, "CulvertAprons"))
        .map(|p| p.y)
        .fold(f64::MIN, f64::max);
    assert!(apron_top > 12.0 && apron_top < 12.0 + 1.5, "{apron_top}");
    // And the floor runs unbroken from apron to apron, under the
    // headwalls too, so no light shows through it into the box.
    let concrete: Vec<&Piece> = pieces
        .iter()
        .filter(|p| p.name.starts_with("Culvert"))
        .collect();
    for k in 0..=200 {
        // (out past the box's ends, through the headwalls onto the aprons)
        let z = (reach + 2.0) * (f64::from(k) / 100.0 - 1.0);
        let floor = top_under(&concrete, 0.0, z, low + 2.0);
        assert!(floor.is_some_and(|y| y > low - 0.5), "no floor at z {z}");
    }
    // None without Culverts, and the same road on raised earth only.
    set(
        &mut world,
        path,
        "Culverts",
        item("TerrainPathCulvert", "None"),
    );
    assert!(
        structure(&world, path)
            .iter()
            .all(|p| !p.name.starts_with("Culvert"))
    );
}

#[test]
fn apply_opens_a_culverts_mouths_and_finds_the_same_culvert_after() {
    let mut world = World::new();
    let land = terrain(&mut world, stream);
    let path = culverted(&mut world);
    let before = structure(&world, path);
    assert!(apply(&mut world, path) > 0);
    let after = structure(&world, path);
    let barrel =
        |pieces: &[Piece]| -> Vec<DVec3> { points(named(pieces, "CulvertBarrels")).collect() };
    let (b, a) = (barrel(&before), barrel(&after));
    assert_eq!(b.len(), a.len());
    assert!(b.iter().zip(&a).all(|(p, q)| p.distance(*q) < 0.3));
    // Holes only round the box's two mouths, none along the rest.
    let data = world.terrain(land).unwrap().clone();
    let holed: Vec<(f32, f32)> = (0..128)
        .flat_map(|z| (0..128).map(move |x| (x, z)))
        .filter(|&(x, z)| data.is_hole(x, z))
        .map(|(x, z)| (x as f32 * 2.0 - 128.0, z as f32 * 2.0 - 128.0))
        .collect();
    assert!(!holed.is_empty());
    // (the mouths, and along the wing walls flaring out to 20 across, and
    // a cell round them).
    assert!(
        holed
            .iter()
            .all(|&(x, z)| x.abs() < 26.0 && z.abs() > 6.0 && z.abs() < 56.0),
        "{holed:?}"
    );
    aprons_are_clear(&world, land, &after);
    // Applying again changes nothing more.
    assert_eq!(apply(&mut world, path), 0);
}

/// Checks that the ground on `pieces`' far apron is under its top, all
/// the way from the headwall out, not only where the stream's own bed
/// was low already.
fn aprons_are_clear(world: &World, land: InstanceId, pieces: &[Piece]) {
    let data = world.terrain(land).unwrap();
    let apron = named(pieces, "CulvertAprons");
    let top = points(apron).map(|p| p.y).fold(f64::MIN, f64::max);
    let placement = axcenity_terrain::Placement::of(world.get(land).unwrap()).unwrap();
    let far = points(apron)
        .map(|p| p.z)
        .fold(0.0_f64, |a, z| if z.abs() > a.abs() { z } else { a });
    let near = points(apron)
        .map(|p| p.z.abs())
        .fold(f64::MAX, f64::min)
        .copysign(far);
    for t in [0.1, 0.3, 0.6, 0.9] {
        let z = near + (far - near) * t;
        let on_apron = crate::paths::solid_ground_y(&placement, data, 0.0, z as f32).unwrap();
        assert!(f64::from(on_apron) < top, "{t}: {on_apron} {top}");
    }
}

#[test]
fn culverts_turned_on_after_a_first_apply_still_clear_their_aprons() {
    let mut world = World::new();
    let land = terrain(&mut world, stream);
    let path = culverted(&mut world);
    // Guardrails, so its slopes start further out, as on a real road.
    set(
        &mut world,
        path,
        "Barrier",
        item("TerrainPathBarrier", "Guardrail"),
    );
    set(
        &mut world,
        path,
        "Culverts",
        item("TerrainPathCulvert", "None"),
    );
    assert!(apply(&mut world, path) > 0);
    set(
        &mut world,
        path,
        "Culverts",
        item("TerrainPathCulvert", "Box"),
    );
    assert!(apply(&mut world, path) > 0);
    aprons_are_clear(&world, land, &structure(&world, path));
    assert_eq!(apply(&mut world, path), 0);
}

/// The highest of `pieces`' triangles straight over or under world
/// (`x`, `z`) lower than `under`, if any.
fn top_under(pieces: &[&Piece], x: f64, z: f64, under: f64) -> Option<f64> {
    let p = glam::DVec2::new(x, z);
    let mut best: Option<f64> = None;
    for piece in pieces {
        let at = |i: u32| {
            let v = piece.body.positions[i as usize];
            DVec3::new(f64::from(v[0]), f64::from(v[1]), f64::from(v[2]))
        };
        for t in piece.body.indices.chunks(3) {
            let (a, b, c) = (at(t[0]), at(t[1]), at(t[2]));
            let flat = |v: DVec3| glam::DVec2::new(v.x, v.z);
            let (fa, fb, fc) = (flat(a), flat(b), flat(c));
            let area = (fb - fa).perp_dot(fc - fa);
            if area.abs() < 1e-9 {
                continue;
            }
            let u = (fc - fb).perp_dot(p - fb) / area;
            let v = (fa - fc).perp_dot(p - fc) / area;
            let w = 1.0 - u - v;
            if u < -1e-6 || v < -1e-6 || w < -1e-6 {
                continue;
            }
            let y = a.y * u + b.y * v + c.y * w;
            if y < under {
                best = Some(best.map_or(y, |b: f64| b.max(y)));
            }
        }
    }
    best
}

/// The highest of `pieces`' triangles straight over or under world
/// (`x`, `z`), if any.
fn cover_at(pieces: &[&Piece], x: f64, z: f64) -> Option<f64> {
    top_under(pieces, x, z, f64::INFINITY)
}

#[test]
fn a_culverts_concrete_hides_the_ground_round_it() {
    // A narrow stream under a high fill, and a wide shallow one under a
    // low fill with guardrails (its slopes starting further out).
    let wide = |x: f32| {
        let t = ((x.abs() - 4.0) / 18.0).clamp(0.0, 1.0);
        20.0 - 9.0 * (1.0 - t * t * (3.0 - 2.0 * t))
    };
    hides_the_ground(|x, _| stream(x), 30.0, false);
    hides_the_ground(|x, z| wide(x) + 0.3 * (z / 23.0).sin(), 25.0, true);
}

/// The most degrees the renderer's light at a corner of cell (`cx`, `cz`)
/// (its slope across its neighbours, `Placement::normal`) bends from the
/// cell's own triangles there (split from (x, z+1) to (x+1, z)), on a
/// terrain of 2-unit cells 100 high.
fn light_bend(
    data: &TerrainData,
    placement: &axcenity_terrain::Placement,
    cx: usize,
    cz: usize,
) -> f64 {
    let at = |gx: usize, gz: usize| {
        DVec3::new(
            gx as f64 * 2.0,
            f64::from(data.height(gx as isize, gz as isize)) * 100.0,
            gz as f64 * 2.0,
        )
    };
    let up = |p: DVec3, q: DVec3, r: DVec3| {
        let n = (q - p).cross(r - p).normalize();
        if n.y < 0.0 { -n } else { n }
    };
    let (a, b, c, d) = (
        at(cx, cz),
        at(cx, cz + 1),
        at(cx + 1, cz),
        at(cx + 1, cz + 1),
    );
    let faces = [up(a, b, c), up(b, d, c)];
    [
        (cx, cz, 0..1),
        (cx, cz + 1, 0..2),
        (cx + 1, cz, 0..2),
        (cx + 1, cz + 1, 1..2),
    ]
    .into_iter()
    .map(|(gx, gz, on)| {
        let lit = placement.normal(data, gx, gz).as_dvec3();
        faces[on]
            .iter()
            .map(|f| f.dot(lit).clamp(-1.0, 1.0).acos().to_degrees())
            .fold(0.0, f64::max)
    })
    .fold(0.0, f64::max)
}

/// Units under the ground the cover over a holed cell may be.
const HOLE_STEP: f64 = 0.15;

fn hides_the_ground(ground: impl Fn(f32, f32) -> f32, high: f32, guardrails: bool) {
    let mut world = World::new();
    let land = terrain_xz(&mut world, ground);
    let untouched = TerrainData::clone(world.terrain(land).unwrap());
    let path = road(
        &mut world,
        &[(-100.0, high, "Embankment"), (100.0, high, "Embankment")],
    );
    if guardrails {
        // And a ragged edge, as the Road kind has.
        set(
            &mut world,
            path,
            "Barrier",
            item("TerrainPathBarrier", "Guardrail"),
        );
        set(&mut world, path, "EdgeNoise", Value::Number(0.5));
        set(&mut world, path, "Falloff", Value::Number(6.0));
        // Applied once before culverts are turned on, as when drawn.
        assert!(apply(&mut world, path) > 0);
    }
    set(
        &mut world,
        path,
        "Culverts",
        item("TerrainPathCulvert", "Box"),
    );
    assert!(apply(&mut world, path) > 0);
    let pieces = structure(&world, path);
    let culvert: Vec<&Piece> = pieces
        .iter()
        .filter(|p| p.name.starts_with("Culvert"))
        .collect();
    let aprons = [named(&pieces, "CulvertAprons")];
    let concrete: Vec<&Piece> = culvert
        .iter()
        .copied()
        .filter(|p| p.name != "CulvertBackfill")
        .collect();
    let soil = [named(&pieces, "CulvertBackfill")];
    let data = world.terrain(land).unwrap();
    let placement = axcenity_terrain::Placement::of(world.get(land).unwrap()).unwrap();
    // The culverts the road finds on the ground as Apply left it.
    let mut settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    settings.shelf = crate::road_props::shelf_sides(world.get(path).unwrap());
    let (line, held) = road_line_held(&world, path, 0.5).unwrap();
    let culverts = structures::culverts_of(data, &placement, &settings, &line, &held);
    // Cells 2 units, from -128; every holed one has concrete (or the
    // backfill behind it) over all of it, so no sky shows through.
    let mut gaps = Vec::new();
    let mut teeth = Vec::new();
    let mut poking = Vec::new();
    for cz in 0..127 {
        for cx in 0..127 {
            let (x0, z0) = (f64::from(cx) * 2.0 - 128.0, f64::from(cz) * 2.0 - 128.0);
            for k in 0..25 {
                let (i, j) = (
                    0.05 + 0.225 * f64::from(k % 5),
                    0.05 + 0.225 * f64::from(k / 5),
                );
                let (x, z) = (x0 + 2.0 * i, z0 + 2.0 * j);
                let ground = crate::paths::solid_ground_y(&placement, data, x as f32, z as f32);
                let ground = f64::from(ground.unwrap());
                if data.is_hole(cx as usize, cz as usize) {
                    // And, but on the open apron, at the ground (as near
                    // as the ground's own drawing differs from this
                    // reading), so the soil meets the walls with no step
                    // and looking slantwise into the hole finds nothing:
                    // no lower than the lowest of the cell's corners off
                    // the apron, which the cells round it are drawn to
                    // (a corner on the apron is lowered to the bed).
                    let open = cover_at(&aprons, x, z).is_some();
                    let rim = [(0.0, 0.0), (2.0, 0.0), (0.0, 2.0), (2.0, 2.0)]
                        .iter()
                        .map(|&(a, b)| (x0 + a, z0 + b))
                        .filter(|&(a, b)| cover_at(&aprons, a, b).is_none())
                        .map(|(a, b)| {
                            let y =
                                crate::paths::solid_ground_y(&placement, data, a as f32, b as f32);
                            f64::from(y.unwrap())
                        })
                        .fold(f64::INFINITY, f64::min);
                    let ground = if rim.is_finite() {
                        rim.max(ground)
                    } else {
                        ground
                    };
                    // (Where Apply grades the ground down round a wing
                    // wall, no higher than that.)
                    let graded = structures::cap_culverts(&culverts, x as f32, z as f32);
                    let ground = graded.map_or(ground, |cap| ground.min(f64::from(cap)));
                    // (Concrete on top, a wall's or the headwall's, is
                    // what shows there.)
                    let concrete = cover_at(&concrete, x, z);
                    let on_top = concrete.is_some() && concrete >= cover_at(&soil, x, z);
                    if cover_at(&culvert, x, z)
                        .is_none_or(|y| !open && !on_top && y < ground - HOLE_STEP)
                    {
                        gaps.push((x.round(), z.round()));
                    }
                } else if let Some(top) = cover_at(&aprons, x, z) {
                    // No ground pokes up through an apron.
                    if ground > top + 0.05 {
                        teeth.push((x, z, ground - top));
                    }
                } else if cover_at(&soil, x, z).is_some_and(|y| y > ground + 0.1) {
                    // Nor the backfill up through the ground (more than
                    // 35 mm: the ground drawn between its corners differs
                    // from this reading by about that).
                    poking.push((x, z));
                }
            }
        }
    }
    // Nothing stands in a barrel, so it's open from end to end: no ground
    // (unholed) and no backfill between its floor and its ceiling.
    let barrels = named(&pieces, "CulvertBarrels");
    let (low, high) = points(barrels).fold(
        (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
        |(l, h), p| (l.min(p), h.max(p)),
    );
    let mut blocked = Vec::new();
    for k in 0..=80 {
        let z = low.z - 2.0 + (high.z - low.z + 4.0) * f64::from(k) / 80.0;
        for x in [-0.6, -0.3, 0.0, 0.3, 0.6] {
            let x = (low.x + high.x) / 2.0 + x * (high.x - low.x) / 2.0;
            let (floor, ceiling) = (low.y + 1.0, high.y - 1.5);
            let g = placement.to_grid(data, x as f32, z as f32);
            let holed = data.is_hole(g.x as usize, g.y as usize);
            let ground = crate::paths::solid_ground_y(&placement, data, x as f32, z as f32)
                .map(f64::from)
                .unwrap();
            if !holed && ground > floor && ground < ceiling {
                blocked.push(("ground", x.round(), z.round(), ground.round()));
            }
            if let Some(y) = cover_at(&soil, x, z).filter(|&y| y > floor && y < ceiling) {
                blocked.push(("backfill", x.round(), z.round(), y.round()));
            }
        }
    }
    // Nor does any of the soil's faces hang across a mouth (the middle of
    // each of its triangles).
    let body = &soil[0].body;
    let middles = body.indices.chunks(3).map(|t| {
        t.iter()
            .map(|&i| {
                let q = body.positions[i as usize];
                DVec3::new(f64::from(q[0]), f64::from(q[1]), f64::from(q[2]))
            })
            .sum::<DVec3>()
            / 3.0
    });
    for p in middles {
        let inside = p.x > low.x + 0.5
            && p.x < high.x - 0.5
            && p.y > low.y + 1.0
            && p.y < high.y - 1.5
            && p.z > low.z - 2.0
            && p.z < high.z + 2.0;
        if inside {
            blocked.push(("soil", p.x.round(), p.z.round(), p.y.round()));
        }
    }
    assert!(blocked.is_empty(), "in the barrel: {blocked:?}");
    // Each wing wall's top slopes down in one straight line from the
    // headwall, never rising again, and the ground beside it is graded
    // down to it.
    assert!(!culverts.is_empty());
    for c in &culverts {
        for tops in c.wing_tops.iter().flatten() {
            let fall = tops[0] - tops[1];
            assert!(fall >= 0.0, "{tops:?}");
            for k in 1..tops.len() {
                assert!(
                    (tops[k - 1] - tops[k] - fall).abs() < 1e-6,
                    "not straight {tops:?}"
                );
            }
        }
    }
    let mut over = Vec::new();
    for gz in 0..129 {
        for gx in 0..129 {
            let (x, z) = (gx as f32 * 2.0 - 128.0, gz as f32 * 2.0 - 128.0);
            let Some(cap) = structures::cap_culverts(&culverts, x, z) else {
                continue;
            };
            let ground = crate::paths::solid_ground_y(&placement, data, x, z).unwrap();
            if ground > cap + 0.01 {
                over.push((x, z, ground - cap));
            }
        }
    }
    assert!(over.is_empty(), "ground over the wing walls {over:?}");
    // Round the aprons, no drawn cell is lit as if it leaned into the dig:
    // the renderer lights a corner by the slope across its neighbours, and
    // that stays near the cell's own slope (no sawtooth of dark and bright
    // cells along a wall).
    let (low, high) = points(aprons[0]).fold(
        (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
        |(l, h), p| (l.min(p), h.max(p)),
    );
    let mut bent = Vec::new();
    for cz in 0..127usize {
        for cx in 0..127usize {
            let (x, z) = (cx as f64 * 2.0 - 127.0, cz as f64 * 2.0 - 127.0);
            if data.is_hole(cx, cz)
                || x < low.x - 8.0
                || x > high.x + 8.0
                || z < low.z - 8.0
                || z > high.z + 8.0
            {
                continue;
            }
            // (much more than it bent before Apply: the stream's own bed
            // may bend it too)
            let (now, was) = (
                light_bend(data, &placement, cx, cz),
                light_bend(&untouched, &placement, cx, cz),
            );
            if now > 25.0 && now > was + 5.0 {
                bent.push((x, z, now.round()));
            }
        }
    }
    assert!(bent.is_empty(), "lit as if leaning into the dig: {bent:?}");
    // No soil pokes up through a wall's top.
    // (but inside the headwall, which stands higher)
    let walls = [named(&pieces, "CulvertWingWalls")];
    let headwalls = [named(&pieces, "CulvertHeadwalls")];
    let soil_over: Vec<_> = points(soil[0])
        .filter(|p| cover_at(&walls, p.x, p.z).is_some_and(|top| p.y > top - 0.01))
        .filter(|p| cover_at(&headwalls, p.x, p.z).is_none_or(|top| p.y > top - 0.01))
        .map(|p| (p.x.round(), p.z.round()))
        .collect();
    assert!(
        soil_over.is_empty(),
        "soil over the wing walls {soil_over:?}"
    );
    // The soil is one piece: where the soil over two cells meets, it's at
    // the same height (no card standing out over the next).
    let mut tops: Vec<DVec3> = Vec::new();
    let soil_at = |i: u32| {
        let v = soil[0].body.positions[i as usize];
        DVec3::new(f64::from(v[0]), f64::from(v[1]), f64::from(v[2]))
    };
    for t in soil[0].body.indices.chunks(3) {
        let (a, b, c) = (soil_at(t[0]), soil_at(t[1]), soil_at(t[2]));
        if (b - a).cross(c - a).normalize_or_zero().y.abs() > 0.1 {
            tops.extend([a, b, c]);
        }
    }
    tops.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut steps = Vec::new();
    for (i, a) in tops.iter().enumerate() {
        for b in tops[i + 1..].iter().take_while(|b| b.x - a.x < 1e-4) {
            if (a.z - b.z).abs() < 1e-4 && (a.y - b.y).abs() > 1e-3 {
                steps.push((
                    a.x.round(),
                    a.z.round(),
                    ((a.y - b.y) * 100.0).round() / 100.0,
                ));
            }
        }
    }
    assert!(steps.is_empty(), "the soil steps at {steps:?}");
    // Its texture lies as the ground's paint does, and the ground round
    // the walls is painted in its layer (though the ground there was
    // painted otherwise).
    assert_eq!(soil[0].variant, structures::CULVERT_SOIL_MATERIAL);
    for c in &culverts {
        for side in [0, 1] {
            let sign = if side == 0 { 1.0 } else { -1.0 };
            let face = c.middle + c.out * (sign * c.ends[side]);
            // Beside a wing wall's root, out from the headwall's end.
            let across = DVec3::new(-c.out.z, 0.0, c.out.x);
            for at in [
                face + across * (c.width / 2.0 + 4.0),
                face - across * (c.width / 2.0 + 4.0),
            ] {
                let g = placement.to_grid(data, at.x as f32, at.z as f32);
                let index = data.index(g.x.round() as usize, g.y.round() as usize);
                assert_eq!(
                    data.paint()[index][SOIL_LAYER],
                    255,
                    "not painted at {at:?}"
                );
            }
            // The fill meets the headwall's top behind it, rather than
            // lying over it.
            let top = c.bed[side] + c.rise + 0.25 / 0.35 + 0.3 / 0.35;
            let back = face - c.out * (sign * (0.3 / 0.35 + 0.5));
            let ground =
                crate::paths::solid_ground_y(&placement, data, back.x as f32, back.z as f32)
                    .map_or(f64::MIN, f64::from);
            let soil_y = cover_at(&soil, back.x, back.z).unwrap_or(f64::MIN);
            assert!(
                ground.max(soil_y) < top + 0.3,
                "{} over the headwall's top {top}",
                ground.max(soil_y)
            );
        }
    }
    // And Apply again changes nothing.
    assert_eq!(apply(&mut world, path), 0);
    // No soil pokes out of a wall's inner face over an apron.
    let soil_piece = soil[0];
    let at = |i: u32| {
        let v = soil_piece.body.positions[i as usize];
        DVec3::new(f64::from(v[0]), f64::from(v[1]), f64::from(v[2]))
    };
    let apron_top = points(aprons[0]).map(|p| p.y).fold(f64::MIN, f64::max);
    let mut out_of_walls = Vec::new();
    for t in soil_piece.body.indices.chunks(3) {
        let (a, b, c) = (at(t[0]), at(t[1]), at(t[2]));
        let middle = (a + b + c) / 3.0;
        let seen = (b - a).cross(c - a).y.abs() / 2.0;
        // (over the apron's top, not its cutoff wall buried past its
        // corners)
        if let Some(top) = cover_at(&aprons, middle.x, middle.z)
            && top > apron_top - 0.3
            && middle.y > top + 0.05
            && seen > 1e-4
        {
            out_of_walls.push((middle.x.round(), middle.z.round()));
        }
    }
    assert!(
        out_of_walls.is_empty(),
        "soil out of the walls at {out_of_walls:?}"
    );
    assert!(poking.is_empty(), "backfill over the ground {poking:?}");
    assert!(gaps.is_empty(), "uncovered holes {gaps:?}");
    let worst: Vec<_> = teeth
        .iter()
        .filter(|t| t.2 > 0.3)
        .map(|t| (t.0.round(), t.1.round(), (t.2 * 10.0).round() / 10.0))
        .collect();
    assert!(
        teeth.is_empty(),
        "ground over the apron {} {worst:?}",
        teeth.len()
    );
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
    // Every stone's faces face out on both sides of the road (one side's
    // are laid on mirrored axes), so none is drawn inside out.
    for side in [1.0, -1.0] {
        let (mut out, mut all) = (0, 0);
        for s in &sections {
            let body = &s.body;
            for t in body.indices.chunks_exact(3) {
                let p = [t[0], t[1], t[2]]
                    .map(|i| DVec3::from(body.positions[i as usize].map(f64::from)));
                if p[0].z * side <= 0.0 {
                    continue;
                }
                let n: DVec3 = t
                    .iter()
                    .map(|&i| DVec3::from(body.normals[i as usize].map(f64::from)))
                    .sum();
                all += 1;
                if (p[1] - p[0]).cross(p[2] - p[0]).dot(n) > 0.0 {
                    out += 1;
                }
            }
        }
        assert!(all > 0 && out * 10 > all * 9, "{out} of {all} face out");
    }
    let soil = named(&pieces, "RiprapSoil");
    let soil_out = points(soil)
        .filter(|p| p.x.abs() < 5.0)
        .map(|p| p.z.abs())
        .fold(0.0, f64::max);
    assert!(soil_out > 11.0 && soil_out < 13.5, "{soil_out}");
    // The stones in three tones, each in its own sections.
    for tone in structures::RIPRAP_STONE_TONES {
        assert!(
            sections.iter().any(|s| s.variant == tone),
            "no stones in {tone}"
        );
    }
    for (section, lods) in sections.iter().zip(&lods) {
        assert!(!section.collides);
        assert!(
            structures::RIPRAP_STONE_TONES.contains(&section.variant.as_str()),
            "{}",
            section.variant
        );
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
    // Packed tight: looking straight at the slope (it falls 1 in 2 out
    // from the road), between the soil and the foot, the stones hide
    // nearly all of the bedding under them.
    let bedding: Vec<&axcenity_mesh_edit::profile::Body> = pieces
        .iter()
        .filter(|p| p.name == "Riprap" || p.name == "RiprapSoil")
        .map(|p| &p.body)
        .collect();
    let stone_bodies: Vec<&axcenity_mesh_edit::profile::Body> =
        sections.iter().map(|s| &s.body).collect();
    let toward = DVec3::new(0.0, 2.0, 1.0).normalize();
    let down = DVec3::new(0.0, -1.0, 2.0).normalize();
    // (down the slope from 14 to 24 out: under the soil, over the foot)
    let road_edge = points(riprap)
        .filter(|p| p.x.abs() < 5.0 && p.z > 0.0)
        .map(|p| p.y + (p.z - 10.0) / 2.0)
        .fold(f64::MIN, f64::max);
    let at = |z: f64| DVec3::new(0.0, road_edge - (z - 10.0) / 2.0, z).dot(down);
    let (stone_first, rays) = first_seen(
        &stone_bodies,
        &bedding,
        [toward, DVec3::X, down],
        (-3.0, 3.0),
        (at(14.0), at(24.0)),
    );
    let hidden = stone_first as f64 / rays as f64;
    assert!(hidden > 0.93, "stones hide {hidden:.2} of the bedding");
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
            .all(|c| c.piece.variant == structures::GABION_STONE_MATERIAL)
    );
    // Every course has its stones, down to the slope's foot.
    let lowest = stones
        .iter()
        .flat_map(|c| points(&c.piece))
        .map(|p| p.y)
        .fold(f64::MAX, f64::min);
    let core_bottom = points(core).map(|p| p.y).fold(f64::MAX, f64::min);
    assert!(lowest < core_bottom + 1.0, "{lowest} {core_bottom}");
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
    // Packed tight: looking straight at the top basket's face, stones hide
    // nearly all of the dark core behind them.
    let near: Vec<&axcenity_mesh_edit::profile::Body> =
        stones.iter().map(|c| &c.piece.body).collect();
    let (stone_seen, rays) = first_seen(
        &near,
        &[&core.body],
        [DVec3::Z, DVec3::X, DVec3::Y],
        (-2.0, 2.0),
        (top - 1.0, top - 0.2),
    );
    let hidden = stone_seen as f64 / rays as f64;
    assert!(hidden > 0.95, "stones hide {hidden:.2} of the core");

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
    // The soil strip's top lies over the filled ground all across, so the
    // ground doesn't show through it in teeth.
    let ground = ground_of(&world);
    let pieces = structure(&world, path);
    let mut tops = 0;
    for p in points(named(&pieces, "GabionSoil")).filter(|p| p.x.abs() < 40.0) {
        let Some(y) = ground(DVec2::new(p.x, p.z)) else {
            continue;
        };
        // (its underside is half a unit down, under the ground)
        if p.y > y - 0.3 {
            tops += 1;
            assert!(p.y > y, "ground over the soil at {p}: {y}");
        }
    }
    assert!(tops > 100, "{tops}");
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

/// An anchored, colliding block of `size` centred at `at`.
fn block(world: &mut World, at: Vector3, size: Vector3) -> InstanceId {
    let workspace = world.workspace();
    let part = world.create(ClassName::Part).unwrap();
    world.set_parent(part, Some(workspace)).unwrap();
    set(world, part, "Position", Value::Vector3(at));
    set(world, part, "Size", Value::Vector3(size));
    set(world, part, "Anchored", Value::Bool(true));
    set(world, part, "CanCollide", Value::Bool(true));
    part
}

#[test]
fn an_automatic_road_off_a_blocks_top_grades_out_on_piers_standing_on_whats_under_it() {
    let mut world = World::new();
    terrain(&mut world, |_| 0.0);
    // A deck 12 high (x -120 to -40), and further on a low one 4 high
    // (x 0 to 80) under the road.
    block(
        &mut world,
        Vector3::new(-80.0, 6.0, 0.0),
        Vector3::new(80.0, 12.0, 60.0),
    );
    block(
        &mut world,
        Vector3::new(40.0, 2.0, 0.0),
        Vector3::new(80.0, 4.0, 60.0),
    );
    let path = road(
        &mut world,
        &[
            (-110.0, 12.0, "Automatic"),
            (-50.0, 12.0, "Automatic"),
            (90.0, 12.0, "Automatic"),
            (120.0, 0.0, "Automatic"),
        ],
    );
    set(&mut world, path, "FollowGround", Value::Bool(true));
    // Off the deck's edge it carries straight on at its height, not down
    // to the terrain first; on the deck it lies on it.
    let (line, held) = road_line_held(&world, path, SPACING).unwrap();
    for (p, held) in line.iter().zip(&held) {
        if p.x > -110.0 && p.x < 85.0 {
            // (the curve through its points a little over them before it
            // turns down to the last)
            assert!(p.y > 11.7 && p.y < 13.0, "{p}");
        }
        if p.x > -105.0 && p.x < -45.0 {
            assert!(held.on_part || held.on_ground(), "{p} {held:?}");
        }
    }
    let pieces = structure(&world, path);
    let deck = named(&pieces, "BridgeDeck");
    let start = points(deck).map(|p| p.x).fold(f64::MAX, f64::min);
    assert!(
        start > -46.0,
        "the deck starts at the block's edge: {start}"
    );
    // Its piers stand on the low block where it's under them, on the
    // terrain elsewhere: none in the air or through the block.
    let piers = named(&pieces, "BridgePiers");
    let on_block = points(piers)
        .filter(|p| p.x > 5.0 && p.x < 75.0)
        .map(|p| p.y)
        .fold(f64::MAX, f64::min);
    assert!(
        on_block < 4.0 && on_block > 4.0 - 2.0,
        "on the low block: {on_block}"
    );
    let on_terrain = points(piers)
        .filter(|p| p.x < -5.0 || p.x > 85.0)
        .map(|p| p.y)
        .fold(f64::MAX, f64::min);
    assert!(
        on_terrain == f64::MAX || on_terrain < 0.0,
        "on the terrain: {on_terrain}"
    );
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
    // (Its 240 units are cut into stretches, all of them surface and the
    // banks it slopes into the ground with.)
    let mut names = made(&world, path);
    names.sort();
    names.dedup();
    assert_eq!(names, ["Bank", "Surface"]);
}

#[test]
fn nothing_of_the_hill_stands_in_a_tunnels_portals_after_apply() {
    // A ridge whose foot Apply cuts to a cliff at the bore's start, at
    // offsets through a cell so the cliff falls anywhere in its cell.
    for offset in [0.0, 0.5, 1.0, 1.5] {
        let ridge = move |x: f32| {
            let s = |t: f32| t * t * (3.0 - 2.0 * t);
            let t = (((x - offset).abs() - 30.0) / 60.0).clamp(0.0, 1.0);
            20.0 + 45.0 * (1.0 - s(t))
        };
        let mut world = World::new();
        let land = terrain(&mut world, ridge);
        let path = road(
            &mut world,
            &[(-120.0, 20.0, "Tunnel"), (120.0, 20.0, "Tunnel")],
        );
        set(&mut world, path, "EdgeNoise", Value::Number(0.5));
        set(&mut world, path, "Falloff", Value::Number(6.0));
        assert!(apply(&mut world, path) > 0);
        let pieces = structure(&world, path);
        let portal: Vec<DVec3> = points(named(&pieces, "TunnelPortals")).collect();
        let (left, right) = portal
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
        let floor = portal.iter().map(|p| p.y).fold(f64::MAX, f64::min);
        let road_y = 20.0;
        assert!(floor < road_y + 1.0, "{floor}");
        let data = world.terrain(land).unwrap();
        let placement = axcenity_terrain::Placement::of(world.get(land).unwrap()).unwrap();
        // Along the road's middle, from a little before each portal's face
        // to 3 in: wherever the ground is drawn there, it's under the road
        // or over the opening, never across it.
        let mut across = Vec::new();
        for (face, inward) in [(left, 1.0), (right, -1.0)] {
            for k in 0..=40 {
                let x = face + inward * (f64::from(k) * 0.125 - 2.0);
                for z in [-6.0, 0.0, 6.0] {
                    let (cx, cz) = ((x + 128.0) / 2.0, (z + 128.0) / 2.0);
                    if data.is_hole(cx as usize, cz as usize) {
                        continue;
                    }
                    let y = crate::paths::solid_ground_y(&placement, data, x as f32, z as f32);
                    let y = f64::from(y.unwrap());
                    if y > road_y + 1.0 && y < road_y + 6.0 {
                        across.push((x, z, y));
                    }
                }
            }
        }
        assert!(
            across.is_empty(),
            "offset {offset}: ground in the opening {across:?}"
        );
    }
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
    let bore = structures::stretches(&line, &held, &ground_of(&world), Clearance::ROAD)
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
    (props.wall_gaps, props.light_gaps) =
        structures::prop_gaps(&line, &held, &ground_of(&world), Clearance::ROAD);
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

#[test]
fn girder_bridges_end_on_panel_walls_under_their_bearings() {
    // A gorge: steep sides from 30 high down to its floor.
    let gorge = |x: f32| 30.0 * ((x.abs() - 30.0) / 10.0).clamp(0.0, 1.0);
    for kind in ["Girder", "SteelGirder"] {
        let mut world = World::new();
        terrain(&mut world, gorge);
        let path = bridge(&mut world);
        set(&mut world, path, "Bridge", item("TerrainPathBridge", kind));
        let pieces = structure(&world, path);
        // In three batches a shade apart, the bridge's concrete and it
        // darker.
        let batches: Vec<&Piece> = pieces
            .iter()
            .filter(|p| p.name.starts_with("AbutmentPanels"))
            .collect();
        assert_eq!(batches.len(), 3, "{kind}");
        let mut looks: Vec<&str> = batches.iter().map(|p| p.variant.as_str()).collect();
        looks.sort_unstable();
        let mut want = [
            structures::BRIDGE_CONCRETE_MATERIAL,
            structures::BRIDGE_PANEL_DARK_MATERIAL,
            structures::BRIDGE_PANEL_GREY_MATERIAL,
        ];
        want.sort_unstable();
        assert_eq!(looks, want, "{kind}");
        let panel_points = || batches.iter().flat_map(|p| points(p));
        for batch in &batches {
            assert!(batch.body.volume() > 0.0, "{kind}");
        }
        // Under the coping, which is under the bearings' seats.
        let highest = panel_points().map(|p| p.y).fold(f64::MIN, f64::max);
        let pads = points(named(&pieces, "BridgeBearings"))
            .map(|p| p.y)
            .fold(f64::MAX, f64::min);
        assert!(highest < pads - 1.0, "{kind}: {highest} {pads}");
        // Some of them stand over the ground at both ends.
        for end in [-1.0, 1.0] {
            let shows = panel_points()
                .filter(|p| p.x * end > 0.0)
                .any(|p| p.y > f64::from(gorge(p.x as f32)) + 0.5);
            assert!(shows, "{kind} {end}");
        }
        // The abutment still reaches the deck behind the girders' ends.
        let abutment_top = points(named(&pieces, "BridgeAbutments"))
            .map(|p| p.y)
            .fold(f64::MIN, f64::max);
        let deck_top = points(named(&pieces, "BridgeDeck"))
            .map(|p| p.y)
            .fold(f64::MIN, f64::max);
        assert!((abutment_top - deck_top).abs() < 0.5, "{kind}");
    }
    // Other bridges keep their plain walls.
    let mut world = World::new();
    terrain(&mut world, valley);
    let path = bridge(&mut world);
    set(
        &mut world,
        path,
        "Bridge",
        item("TerrainPathBridge", "Viaduct"),
    );
    let pieces = structure(&world, path);
    assert!(pieces.iter().all(|p| p.name != "AbutmentPanels"));
}

#[test]
fn a_girder_deck_has_finger_joints_drains_and_approach_slabs() {
    let mut world = World::new();
    terrain(&mut world, valley);
    let path = bridge(&mut world);
    let pieces = structure(&world, path);
    for name in [
        "DeckJoints",
        "DeckJointSeals",
        "DeckDrains",
        "DeckDrainPockets",
        "ApproachSlabs",
        "ApproachJointSeals",
    ] {
        assert!(named(&pieces, name).body.volume() > 0.0, "{name}");
    }
    // A joint where the deck meets each approach slab and over each bent:
    // clusters of steel along the road.
    let mut xs: Vec<f64> = points(named(&pieces, "DeckJoints")).map(|p| p.x).collect();
    xs.sort_by(f64::total_cmp);
    let clusters = 1 + xs.windows(2).filter(|w| w[1] - w[0] > 3.0).count();
    let bents = points(named(&pieces, "BridgePiers"))
        .map(|p| (p.x / 5.0).round() as i64)
        .collect::<std::collections::BTreeSet<_>>();
    assert!(clusters >= 3, "{clusters}");
    assert!(bents.len() >= clusters - 2, "{clusters} {bents:?}");
    // The joints stand just over the road, never in it.
    let surface = 30.0 + f64::from(crate::paths::SURFACE_RISE);
    let joint_top = points(named(&pieces, "DeckJoints"))
        .filter(|p| p.x.abs() < 30.0)
        .map(|p| p.y)
        .fold(f64::MIN, f64::max);
    assert!(
        joint_top > surface && joint_top < surface + 0.05,
        "{joint_top}"
    );
    // Each approach slab lies past the deck's ends on the fill, level with
    // the road but for a few millimetres, and ends at a sealed joint.
    let slab = named(&pieces, "ApproachSlabs");
    let slab_top = points(slab).map(|p| p.y).fold(f64::MIN, f64::max);
    let seal_top = points(named(&pieces, "ApproachJointSeals"))
        .map(|p| p.y)
        .fold(f64::MIN, f64::max);
    assert!(
        slab_top - surface < 0.02 && slab_top > surface,
        "{slab_top}"
    );
    assert!((seal_top - slab_top).abs() < 1e-6, "{seal_top} {slab_top}");
    let deck_ends = points(named(&pieces, "BridgeDeck"))
        .map(|p| p.x.abs())
        .fold(0.0, f64::max);
    assert!(points(slab).all(|p| p.x.abs() > deck_ends - 0.01));
    assert!(points(slab).any(|p| p.x.abs() > deck_ends + 15.0));
    // The deck's soffit sits below the road's buried underside, so the
    // asphalt never shows through it.
    let soffit = points(named(&pieces, "BridgeDeck"))
        .filter(|p| p.x.abs() < 30.0)
        .map(|p| p.y)
        .fold(f64::MAX, f64::min);
    assert!(soffit < 30.0 - crate::roads::BURY - 0.03, "{soffit}");
    // Downspouts reach down under the deck.
    let lowest = points(named(&pieces, "DeckDrains"))
        .map(|p| p.y)
        .fold(f64::MAX, f64::min);
    assert!(lowest < 30.0 - 4.0, "{lowest}");
    // A viaduct has none of them.
    set(
        &mut world,
        path,
        "Bridge",
        item("TerrainPathBridge", "Viaduct"),
    );
    let pieces = structure(&world, path);
    assert!(
        pieces
            .iter()
            .all(|p| !p.name.starts_with("Deck") && !p.name.starts_with("Approach"))
    );
}

/// A road along Z at `x`, `y` high, of the [`road`] kind.
fn road_along_z(world: &mut World, x: f32, y: f32) -> InstanceId {
    let path = road(world, &[(0.0, y, "Ground"), (0.0, y, "Ground")]);
    let spline = world.get(path).unwrap().parent().unwrap();
    for (point, z) in world
        .get(spline)
        .unwrap()
        .children()
        .to_vec()
        .into_iter()
        .zip([-110.0, 110.0])
    {
        if world.get(point).unwrap().class() == ClassName::SplinePoint {
            set(
                world,
                point,
                "Position",
                Value::Vector3(Vector3::new(x, y, z)),
            );
        }
    }
    path
}

#[test]
fn a_bridges_piers_keep_off_a_road_under_it() {
    // The bridge over the valley alone: where its first pier stands.
    let mut world = World::new();
    terrain(&mut world, valley);
    let path = bridge(&mut world);
    // Where each pier stands along X (its feet, under the ground, more
    // than 10 from the next pier's).
    let feet = |pieces: &[Piece]| -> Vec<f64> {
        let mut xs: Vec<f64> = points(named(pieces, "BridgePiers"))
            .filter(|p| p.y < f64::from(valley(p.x as f32)) - 0.5)
            .map(|p| p.x)
            .collect();
        xs.sort_by(f64::total_cmp);
        let mut piers: Vec<Vec<f64>> = Vec::new();
        for x in xs {
            match piers.last_mut() {
                Some(pier) if x - pier[pier.len() - 1] < 10.0 => pier.push(x),
                _ => piers.push(vec![x]),
            }
        }
        piers
            .iter()
            .map(|pier| (pier[0] + pier[pier.len() - 1]) / 2.0)
            .collect()
    };
    let alone = feet(&structure(&world, path));
    let under = alone[0];
    assert!(alone.len() >= 2 && under < 0.0, "{alone:?}");
    // A lane along the valley's floor right there.
    let lower = road_along_z(&mut world, under as f32, 0.0);
    set(&mut world, lower, "Width", Value::Number(8.0));
    set(&mut world, lower, "Curbs", Value::Bool(false));
    let shelf = |world: &World| {
        f64::from(
            PathSettings::of(world.get(lower).unwrap())
                .unwrap()
                .level_span(),
        )
    };
    let below = {
        let (line, _) = road_line_held(&world, path, SPACING).unwrap();
        let line: Vec<DVec3> = line.into_iter().map(|p| p.as_dvec3()).collect();
        structures::roads_below(&world, path, &line)
    };
    assert_eq!(below.len(), 1, "{below:?}");
    assert!(
        below[0].keep > shelf(&world),
        "past its shelf: {}",
        below[0].keep
    );
    // Its pier moves off it, past its level shelf and a metre more: as
    // many piers as before.
    let pieces = structure(&world, path);
    let clear = points(named(&pieces, "BridgePiers"))
        .map(|p| (p.x - under).abs())
        .fold(f64::MAX, f64::min);
    assert!(
        clear >= below[0].keep - 0.01,
        "{clear} from the road under it"
    );
    let moved = feet(&pieces);
    assert_eq!(moved.len(), alone.len(), "{moved:?} {alone:?}");
    // A road too wide to step round within the span loses the pier
    // there: a longer span over it, the other pier left as it was.
    set(&mut world, lower, "Width", Value::Number(20.0));
    set(&mut world, lower, "Curbs", Value::Bool(true));
    let pieces = structure(&world, path);
    let piers = named(&pieces, "BridgePiers");
    assert!(
        points(piers).all(|p| (p.x - under).abs() >= shelf(&world)),
        "no pier on the wide road"
    );
    let left = feet(&pieces);
    assert!(
        left.len() < alone.len() && left.iter().all(|&x| x > 5.0),
        "{left:?}"
    );
}

#[test]
fn a_suspension_bridges_towers_keep_off_a_road_under_them() {
    let mut world = World::new();
    terrain(&mut world, valley);
    let path = bridge(&mut world);
    set(
        &mut world,
        path,
        "Bridge",
        item("TerrainPathBridge", "Suspension"),
    );
    // Where each tower stands along X (more than 10 from the other): its
    // legs down in the valley, not the anchorages up at the ends.
    let legs = |pieces: &[Piece]| -> Vec<DVec3> {
        points(named(pieces, "BridgeTowers"))
            .filter(|p| p.y < 20.0)
            .collect()
    };
    let towers = |pieces: &[Piece]| -> Vec<f64> {
        let mut xs: Vec<f64> = legs(pieces).iter().map(|p| p.x).collect();
        xs.sort_by(f64::total_cmp);
        let mut found: Vec<Vec<f64>> = Vec::new();
        for x in xs {
            match found.last_mut() {
                Some(tower) if x - tower[tower.len() - 1] < 10.0 => tower.push(x),
                _ => found.push(vec![x]),
            }
        }
        found
            .iter()
            .map(|t| (t[0] + t[t.len() - 1]) / 2.0)
            .collect()
    };
    let alone = towers(&structure(&world, path));
    assert_eq!(alone.len(), 2, "{alone:?}");
    // A lane along the valley's side under the first tower.
    let under = alone[0];
    let lower = road_along_z(&mut world, under as f32, valley(under as f32));
    set(&mut world, lower, "Width", Value::Number(8.0));
    set(&mut world, lower, "Curbs", Value::Bool(false));
    let (line, _) = road_line_held(&world, path, SPACING).unwrap();
    let line: Vec<DVec3> = line.into_iter().map(|p| p.as_dvec3()).collect();
    let keep = structures::roads_below(&world, path, &line)[0].keep;
    let pieces = structure(&world, path);
    let clear = legs(&pieces)
        .iter()
        .map(|p| (p.x - under).abs())
        .fold(f64::MAX, f64::min);
    assert!(clear >= keep - 0.01, "{clear} from the road under it");
    assert_eq!(towers(&pieces).len(), 2);
    // Too wide to step round: a girder bridge instead, its piers off it.
    set(&mut world, lower, "Width", Value::Number(40.0));
    let pieces = structure(&world, path);
    assert!(
        !names_of(&pieces).contains(&"BridgeTowers"),
        "{:?}",
        names_of(&pieces)
    );
    named(&pieces, "BridgeGirders");
}

#[test]
fn raised_earth_over_a_road_stops_short_of_it_and_a_span_carries_the_road_over() {
    let mut world = World::new();
    terrain(&mut world, |_| 0.0);
    let path = road(
        &mut world,
        &[
            (-150.0, 0.0, "Ground"),
            (-90.0, 22.0, "Embankment"),
            (90.0, 22.0, "Embankment"),
            (150.0, 0.0, "Ground"),
        ],
    );
    let lower = road_along_z(&mut world, 0.0, 0.0);
    let shelf = f64::from(
        PathSettings::of(world.get(lower).unwrap())
            .unwrap()
            .level_span(),
    );
    let (line, held) = road_line_held(&world, path, SPACING).unwrap();
    let held_at = |x: f32| {
        let i = (0..line.len())
            .min_by(|&a, &b| (line[a].x - x).abs().total_cmp(&(line[b].x - x).abs()))
            .unwrap();
        held[i].elevation
    };
    use axcenity_core::spline::Elevation;
    // Over the road and its shelf a bridge; well off it, raised earth.
    for x in [-10.0, 0.0, 10.0] {
        assert_eq!(held_at(x), Elevation::Bridge, "at {x}");
    }
    for x in [-70.0, 70.0] {
        assert_eq!(held_at(x), Elevation::Embankment, "at {x}");
    }
    // One span over it, its ends (and abutments) past the lower road's
    // shelf, the fill stopping there.
    let line: Vec<DVec3> = line.into_iter().map(|p| p.as_dvec3()).collect();
    let parts = structures::stretches(&line, &held, &ground_of(&world), Clearance::ROAD);
    let spans: Vec<_> = parts.iter().filter(|s| s.part == Part::Span).collect();
    assert_eq!(spans.len(), 1, "{parts:?}");
    let (a, b) = (line[spans[0].from].x, line[spans[0].to].x);
    assert!(a < -shelf && b > shelf, "{a} {b} past {shelf}");
    let pieces = structure(&world, path);
    for name in ["BridgeDeck", "BridgeAbutments"] {
        named(&pieces, name);
    }
    // Without the road under it, all raised earth as drawn.
    world.destroy(lower).unwrap();
    let (_, held) = road_line_held(&world, path, SPACING).unwrap();
    assert!(held.iter().all(|h| h.elevation != Elevation::Bridge));
}

/// A boardwalk 7 wide along X through `points` (X, height, Elevation).
fn boardwalk(world: &mut World, points: &[(f32, f32, &str)]) -> InstanceId {
    let path = road(world, points);
    set(world, path, "Width", Value::Number(7.0));
    set(world, path, "Surface", item("TerrainPathSurface", "Planks"));
    path
}

#[test]
fn a_boardwalk_raised_a_little_over_a_marsh_stands_on_timber_piles() {
    // Held 1.5 units (about half a metre) over flat ground: far too low
    // for a road's bridge (it would be filled up to), but a boardwalk
    // stands on piles over the ground left as it was.
    let mut world = World::new();
    terrain(&mut world, |_| 0.0);
    let path = boardwalk(
        &mut world,
        &[
            (-60.0, 0.0, "Ground"),
            (-30.0, 1.5, "Bridge"),
            (30.0, 1.5, "Bridge"),
            (60.0, 0.0, "Ground"),
        ],
    );
    let (line, held) = road_line_held(&world, path, SPACING).unwrap();
    let line: Vec<DVec3> = line.into_iter().map(|p| p.as_dvec3()).collect();
    let ground = ground_of(&world);
    let road = structures::stretches(&line, &held, &ground, Clearance::ROAD);
    assert!(road.iter().all(|s| s.part != Part::Span), "{road:?}");
    let walk = structures::stretches(&line, &held, &ground, Clearance::BOARDWALK);
    let spans: Vec<_> = walk.iter().filter(|s| s.part == Part::Span).collect();
    assert_eq!(spans.len(), 1, "{walk:?}");
    let (a, b) = (line[spans[0].from], line[spans[0].to]);
    assert!(a.x < -30.0 && b.x > 30.0, "{a} {b}");
    // Apply leaves the ground alone under it.
    let flat: Vec<glam::Vec3> = line.iter().map(|p| p.as_vec3()).collect();
    let under: Vec<Option<f32>> = flat.iter().map(|_| Some(0.0)).collect();
    let settings = PathSettings::of(world.get(path).unwrap()).unwrap();
    let shapes = crate::elevation::shapes(&flat, &held, &under, Clearance::of(&settings));
    let middle = line.len() / 2;
    assert_eq!(shapes[middle], crate::elevation::Shape::Left);

    let pieces = structure(&world, path);
    assert!(
        pieces.iter().all(|p| !p.name.starts_with("Bridge")),
        "no concrete deck, parapets or abutments: {:?}",
        names_of(&pieces)
    );
    for name in ["TrestlePiles", "TrestleCaps", "TrestleRims"] {
        assert_eq!(named(&pieces, name).material, axcenity_core::Material::Wood);
    }
    // Two piles to a bent, bents no more than 2.4 m apart along the
    // level 60 units of it (lower down the ramps, the cap beams lie on
    // the ground), each driven into the ground and standing up under the
    // deck.
    let piles = named(&pieces, "TrestlePiles");
    assert!(
        piles.body.pieces.len() >= 2 * (60.0_f64 / (2.4 / 0.35)).floor() as usize,
        "{} piles",
        piles.body.pieces.len()
    );
    let lowest = points(piles).map(|p| p.y).fold(f64::MAX, f64::min);
    let highest = points(piles).map(|p| p.y).fold(f64::MIN, f64::max);
    assert!(lowest < -1.0 && lowest > -2.0, "{lowest}");
    assert!(highest < 1.5 - crate::roads::BURY, "{highest}");
    // Low piles need no bracing.
    assert!(pieces.iter().all(|p| p.name != "TrestleBraces"));
}

#[test]
fn a_boardwalk_bridge_high_over_a_valley_is_a_braced_trestle() {
    let mut world = World::new();
    terrain(&mut world, valley);
    let path = boardwalk(
        &mut world,
        &[
            (-120.0, 30.0, "Ground"),
            (-70.0, 30.0, "Bridge"),
            (70.0, 30.0, "Bridge"),
            (120.0, 30.0, "Ground"),
        ],
    );
    set(&mut world, path, "FollowGround", Value::Bool(true));
    let pieces = structure(&world, path);
    assert!(pieces.iter().all(|p| !p.name.starts_with("Bridge")));
    named(&pieces, "TrestleBraces");
    // The piles reach down to the valley's floor.
    let lowest = points(named(&pieces, "TrestlePiles"))
        .map(|p| p.y)
        .fold(f64::MAX, f64::min);
    assert!(lowest < 0.0, "{lowest}");
    // A road's bridge kind is kept on any other path.
    set(
        &mut world,
        path,
        "Surface",
        item("TerrainPathSurface", "Asphalt"),
    );
    named(&structure(&world, path), "BridgeGirders");
}
