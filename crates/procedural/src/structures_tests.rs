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
        // Cast concrete and weathering steel are drawn photographed; the
        // rest keeps its plain material.
        for piece in pieces
            .iter()
            .filter(|p| !p.name.starts_with("AbutmentPanels"))
        {
            let look = if piece.name == "SteelGirders" {
                structures::WEATHERING_STEEL_MATERIAL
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
