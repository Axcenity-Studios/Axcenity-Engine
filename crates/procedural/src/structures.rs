//! What holds a road up where it leaves the ground: a bridge's deck,
//! girders, piers and abutments (`bridges`), a tunnel's lining, portals
//! and lights (`tunnels`), and an embankment's stone sides (`causeway`).
//!
//! A road's points say what holds each stretch up
//! ([`Held`](crate::elevation::Held)); here those stretches are split
//! into the parts that need a structure, the way Apply splits them
//! ([`elevation::shape`](crate::elevation)):
//!
//! - a **span**, where a bridge stands more than
//!   [`BRIDGE_CLEAR`](crate::elevation::BRIDGE_CLEAR) over the ground
//!   along a run that reaches [`BRIDGE_RISE`](crate::elevation::BRIDGE_RISE)
//!   somewhere and is [`SHORTEST_SPAN`](crate::elevation::SHORTEST_SPAN)
//!   long, which Apply leaves alone: the deck and what holds it up, with an
//!   abutment at each end where the ramp's fill stops (a boardwalk's
//!   span is far lower and shorter,
//!   [`Clearance::BOARDWALK`](crate::elevation::Clearance), and stands on
//!   timber piles);
//! - a **bore**, where a tunnel is more than
//!   [`TUNNEL_COVER`](crate::elevation::TUNNEL_COVER) under it: the
//!   lining, with a portal at each end where the cutting leading in stops;
//! - a **fill**, where the road stands on raised earth (an embankment, or
//!   a ramp up to a bridge): its sides, stone (riprap) if the path says.
//!
//! Each part is read from the ground under the road's line, before or
//! after Apply alike: Apply leaves the ground under a span and over a
//! bore as it was, and fills a ramp up to the road. Everything is a piece
//! of the road (`roads::Piece`), so it's a MeshPart of the TerrainPath's
//! like its surface, and made again when the road or the ground changes.

mod bridges;
mod causeway;
mod culverts;
mod gabions;
pub(crate) mod shapes;
mod tunnels;

pub use causeway::{RIPRAP_BEDDING_MATERIAL, RIPRAP_STONE_MATERIAL, RIPRAP_STONE_TONES};
pub use gabions::GABION_STONE_MATERIAL;

use axcenity_core::spline::Elevation;
use axcenity_core::{ClassName, Instance, InstanceId, TerrainData, Value, World};
use axcenity_terrain::Placement;
use glam::{DVec2, DVec3, Vec3};

use crate::elevation::{Clearance, Held, TUNNEL_COVER};
use crate::paths::{PathSettings, SURFACE_RISE};
use crate::road_props::PropSettings;
use crate::roads::{Copied, Piece};
use shapes::Frame;

pub use bridges::{
    BRIDGE_CONCRETE_MATERIAL, BRIDGE_PANEL_DARK_MATERIAL, BRIDGE_PANEL_GREY_MATERIAL,
    WEATHERING_STEEL_MATERIAL,
};
pub use bridges::{BRIDGE_RING_STONE_MATERIAL, BRIDGE_STONE_MATERIAL};
/// Units one copy of a structure's texture coordinates covers (a
/// photographed look's `tiling` fits its photo to it).
pub const TEXTURE_UNITS: f64 = shapes::TILE;

/// The fewest points a part runs through to get a structure.
const SHORTEST_PART: usize = 3;
/// Units the ground under a road off the ground may stand above it and
/// still be the fill Apply laid (more, it's a cutting).
const FILL_ABOVE: f64 = 0.5;
/// Units past each end of a part the props it stops stay away.
const PART_MARGIN: f64 = 2.0;

/// What a road's bridges are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BridgeKind {
    /// A concrete deck on prestressed concrete bulb-tee girders, on bents
    /// of round columns about 16 m apart: creeks, ravines, overpasses.
    #[default]
    Girder,
    /// Stone arches with stone walls over them: an old country bridge or
    /// a culvert over a stream.
    Arch,
    /// A steel truss each side of the deck, over spans up to about 55 m.
    Truss,
    /// Two towers carrying cables the deck hangs from: a landmark over a
    /// wide river or a canyon.
    Suspension,
    /// A concrete box deck on tall single columns, spans up to about 38 m:
    /// a long road high over a valley or other roads.
    Viaduct,
    /// A concrete deck on steel plate girders (stiffened, spliced, braced
    /// by cross frames), on hammerhead piers about 25 m apart: highway
    /// overpasses and interchanges.
    SteelGirder,
    /// A timber trestle: bents of two round timber piles about 2.4 m
    /// apart, a cap beam across each, a rim board along each side and
    /// cross bracing on tall bents, as a boardwalk over a marsh or a
    /// footbridge over a stream stands on. A boardwalk's (a `Planks`
    /// path's) `Girder` bridges are built as this too, and so are its
    /// spans too low for any other.
    Pilings,
}

impl BridgeKind {
    pub const ALL: [BridgeKind; 7] = [
        BridgeKind::Girder,
        BridgeKind::SteelGirder,
        BridgeKind::Arch,
        BridgeKind::Truss,
        BridgeKind::Suspension,
        BridgeKind::Viaduct,
        BridgeKind::Pilings,
    ];

    /// Its `Enum.TerrainPathBridge` item's name.
    pub fn name(self) -> &'static str {
        match self {
            BridgeKind::Girder => "Girder",
            BridgeKind::Arch => "Arch",
            BridgeKind::Truss => "Truss",
            BridgeKind::Suspension => "Suspension",
            BridgeKind::Viaduct => "Viaduct",
            BridgeKind::SteelGirder => "SteelGirder",
            BridgeKind::Pilings => "Pilings",
        }
    }
}

/// What a road's tunnels are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TunnelKind {
    /// A round-topped bore through a hill, lined in concrete, with a
    /// portal and stone wing walls at each end.
    #[default]
    Mountain,
    /// A square concrete box, as built in a trench and covered over: an
    /// underpass under a road, a railway or a city block.
    Box,
}

impl TunnelKind {
    pub const ALL: [TunnelKind; 2] = [TunnelKind::Mountain, TunnelKind::Box];

    /// Its `Enum.TerrainPathTunnel` item's name.
    pub fn name(self) -> &'static str {
        match self {
            TunnelKind::Mountain => "Mountain",
            TunnelKind::Box => "Box",
        }
    }
}

/// What a road's raised earth sides are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EmbankmentSides {
    /// The ground's own, as Apply shapes and paints it.
    #[default]
    Earth,
    /// Rough stone laid on them (riprap), as a causeway over wetland or
    /// water has.
    Riprap,
    /// Stepped in welded-wire baskets of stone, as a road over a stream
    /// or soft ground has where its sides must stand steeper.
    Gabions,
}

impl EmbankmentSides {
    pub const ALL: [EmbankmentSides; 3] = [
        EmbankmentSides::Earth,
        EmbankmentSides::Riprap,
        EmbankmentSides::Gabions,
    ];

    /// Its `Enum.TerrainPathEmbankment` item's name.
    pub fn name(self) -> &'static str {
        match self {
            EmbankmentSides::Earth => "Earth",
            EmbankmentSides::Riprap => "Riprap",
            EmbankmentSides::Gabions => "Gabions",
        }
    }
}

/// A TerrainPath's structure settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StructureSettings {
    pub bridge: BridgeKind,
    pub tunnel: TunnelKind,
    /// A row of lamps along each side of a tunnel, and lights.
    pub tunnel_lights: bool,
    pub embankment: EmbankmentSides,
    /// How much of a riprap slope its loose stones cover, 0.2 to 1 (1:
    /// packed); the bigger stones along its foot are always laid.
    pub riprap_density: f64,
    /// Whether it lays box culverts through its fill (`Culverts`).
    pub culverts: bool,
}

impl Default for StructureSettings {
    fn default() -> Self {
        Self {
            bridge: BridgeKind::default(),
            tunnel: TunnelKind::default(),
            tunnel_lights: false,
            embankment: EmbankmentSides::default(),
            riprap_density: 1.0,
            culverts: false,
        }
    }
}

/// The least `RiprapDensity` lays: a few stones over the bedding.
pub const LEAST_RIPRAP_DENSITY: f64 = 0.2;

impl StructureSettings {
    /// `instance`'s structure settings, or `None` when it isn't a
    /// TerrainPath.
    pub fn of(instance: &Instance) -> Option<StructureSettings> {
        if instance.class() != ClassName::TerrainPath {
            return None;
        }
        let item = |name| match instance.property(name) {
            Some(Value::EnumItem(item)) => item.item.as_str(),
            _ => "",
        };
        Some(StructureSettings {
            bridge: match item("Bridge") {
                "Arch" => BridgeKind::Arch,
                "Truss" => BridgeKind::Truss,
                "Suspension" => BridgeKind::Suspension,
                "Viaduct" => BridgeKind::Viaduct,
                "SteelGirder" => BridgeKind::SteelGirder,
                "Pilings" => BridgeKind::Pilings,
                _ => BridgeKind::Girder,
            },
            tunnel: match item("Tunnel") {
                "Box" => TunnelKind::Box,
                _ => TunnelKind::Mountain,
            },
            tunnel_lights: instance.property("TunnelLights") != Some(&Value::Bool(false)),
            embankment: match item("EmbankmentSides") {
                "Riprap" => EmbankmentSides::Riprap,
                "Gabions" => EmbankmentSides::Gabions,
                _ => EmbankmentSides::Earth,
            },
            riprap_density: match instance.property("RiprapDensity") {
                Some(Value::Number(n)) if n.is_finite() => n.clamp(LEAST_RIPRAP_DENSITY, 1.0),
                _ => 1.0,
            },
            culverts: item("Culverts") == "Box",
        })
    }
}

/// What a stretch of a road needs built under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// A bridge's span over the ground.
    Span,
    /// A tunnel's bore under it.
    Bore,
    /// Raised earth.
    Fill,
}

/// A run of a road's line's points (`from` to `to`, both in) that's one
/// part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stretch {
    pub part: Part,
    pub from: usize,
    pub to: usize,
}

/// What each of `line`'s points needs under it, given what holds it up
/// (`held`, one for each point; empty for all on the ground) and the
/// ground's height at world (X, Z) (`None` off any terrain).
fn part_of(held: Held, p: DVec3, ground: Option<f64>, clearance: Clearance) -> Option<Part> {
    if held.on_ground() || held.on_part {
        // On the ground, or lying on a block's top.
        return None;
    }
    match (held.elevation, ground) {
        (Elevation::Bridge, None) => Some(Part::Span),
        (Elevation::Tunnel, None) => Some(Part::Bore),
        (Elevation::Bridge, Some(g)) if p.y - g > f64::from(clearance.clear) => Some(Part::Span),
        (Elevation::Tunnel, Some(g)) if g - p.y > f64::from(TUNNEL_COVER) => Some(Part::Bore),
        // Raised earth, or ground Apply has already filled up to the road
        // (not a cutting, where the ground stands over the road).
        (_, Some(g)) if g < p.y + FILL_ABOVE => Some(Part::Fill),
        _ => None,
    }
}

/// The parts along `line`, each as long as its run of points.
pub(crate) fn stretches(
    line: &[DVec3],
    held: &[Held],
    ground: &impl Fn(DVec2) -> Option<f64>,
    clearance: Clearance,
) -> Vec<Stretch> {
    if held.iter().all(Held::on_ground) {
        return Vec::new();
    }
    let under: Vec<Option<f64>> = line.iter().map(|p| ground(DVec2::new(p.x, p.z))).collect();
    let mut parts: Vec<Option<Part>> = line
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let held = held.get(i).copied().unwrap_or_default();
            part_of(held, p, under[i], clearance)
        })
        .collect();
    // Only a run high and long enough is a span, as Apply leaves it
    // (`elevation::spans`); the rest stands on the fill Apply lays.
    let bridged: Vec<bool> = parts.iter().map(|&p| p == Some(Part::Span)).collect();
    let kept = crate::elevation::spans(
        &line.iter().map(|p| p.as_vec3()).collect::<Vec<_>>(),
        &under
            .iter()
            .map(|g| g.map(|g| g as f32))
            .collect::<Vec<_>>(),
        &bridged,
        clearance,
    );
    for (i, part) in parts.iter_mut().enumerate() {
        if bridged[i] && !kept[i] {
            *part = Some(Part::Fill);
        }
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < parts.len() {
        let Some(part) = parts[i] else {
            i += 1;
            continue;
        };
        let from = i;
        while i + 1 < parts.len() && parts[i + 1] == Some(part) {
            i += 1;
        }
        if i + 1 - from >= SHORTEST_PART {
            out.push(Stretch { part, from, to: i });
        }
        i += 1;
    }
    out
}

/// Whether a road held up by `held` may need a structure.
pub(crate) fn any(settings: &StructureSettings, held: &[Held]) -> bool {
    held.iter().any(|h| {
        !h.on_ground()
            && (h.elevation != Elevation::Embankment
                || settings.embankment != EmbankmentSides::Earth
                || settings.culverts)
    })
}

/// Whether the TerrainPath `path` has a point off the ground, so its
/// structures read the ground and it's made again when the ground
/// changes.
pub(crate) fn reads_ground(world: &World, path: InstanceId) -> bool {
    crate::paths::spline_of(world, path).is_some_and(|spline| {
        Elevation::of_points(world, spline)
            .iter()
            .any(|&e| e != Elevation::Ground)
    })
}

/// Units above a road's line its structures' top (a deck's, a tunnel's
/// floor) stands: just under a surface it lays, or the walking surface
/// itself on a path that lays none.
pub(crate) fn top_of(path: &PathSettings) -> f64 {
    if path.builds() {
        0.0
    } else {
        f64::from(SURFACE_RISE)
    }
}

/// Stretches along a road's line, as units along it from its start.
pub(crate) type Gaps = Vec<(f64, f64)>;

/// The stretches along `line` (as units along it, seen from above) where
/// a road's retaining walls and its streetlights stand no more: walls
/// over bridges and in tunnels, streetlights in tunnels, which have their
/// own lamps.
pub(crate) fn prop_gaps(
    line: &[DVec3],
    held: &[Held],
    ground: &impl Fn(DVec2) -> Option<f64>,
    clearance: Clearance,
) -> (Gaps, Gaps) {
    let frames = shapes::frames(line);
    let (mut walls, mut lights) = (Vec::new(), Vec::new());
    for stretch in stretches(line, held, ground, clearance) {
        let gap = (
            frames[stretch.from].along - PART_MARGIN,
            frames[stretch.to].along + PART_MARGIN,
        );
        match stretch.part {
            Part::Span => walls.push(gap),
            Part::Bore => {
                walls.push(gap);
                lights.push(gap);
            }
            Part::Fill => {}
        }
    }
    (walls, lights)
}

/// The pieces of the structures holding up `path`'s road along `line`
/// (world points, as the road's own pieces are; `held` says what holds
/// each up), reading the ground through `ground` (its cells' highest
/// corners through `tops`, and the holed cell round a point through
/// `hole_cell`); `props` are its roadside settings, which a deck makes
/// room for, and `below` the other roads under it, which its bridges'
/// piers keep off ([`roads_below`]). Pieces with their own far copies
/// (riprap's stones) go into `copied`. An error says why one can't be
/// made.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pieces(
    path: &PathSettings,
    settings: &StructureSettings,
    props: Option<&PropSettings>,
    line: &[DVec3],
    held: &[Held],
    ground: &impl Fn(DVec2) -> Option<f64>,
    tops: &impl Fn(DVec2) -> Option<f64>,
    hole_cell: &impl Fn(DVec2) -> Option<[DVec2; 4]>,
    below: &[RoadBelow],
    copied: &mut Vec<Copied>,
) -> Result<Vec<Piece>, String> {
    let mut out = Vec::new();
    if line.len() < 2 {
        return Ok(out);
    }
    let frames = shapes::frames(line);
    // Where each side's slope starts: past the level shelf Apply keeps
    // for what stands beside the road.
    let span = f64::from(path.span());
    let shelf = props.map_or([span; 2], |props| crate::road_props::shelf_of(path, props));
    for stretch in stretches(line, held, ground, Clearance::of(path)) {
        let run = &frames[stretch.from..=stretch.to];
        match stretch.part {
            Part::Span => {
                bridges::bridge(
                    path,
                    settings.bridge,
                    props,
                    run,
                    &frames,
                    ground,
                    below,
                    &mut out,
                );
            }
            Part::Bore => tunnels::tunnel(path, settings, run, ground, &mut out),
            Part::Fill if settings.embankment == EmbankmentSides::Riprap => {
                causeway::riprap(
                    path,
                    shelf,
                    run,
                    ground,
                    settings.riprap_density,
                    &mut out,
                    copied,
                );
            }
            Part::Fill if settings.embankment == EmbankmentSides::Gabions => {
                gabions::gabions(path, shelf, run, ground, &mut out, copied);
            }
            Part::Fill => {}
        }
    }
    culverts::lay(
        &culverts::culverts(path, shelf, line, held, ground, tops),
        ground,
        hole_cell,
        &mut out,
    );
    Ok(out)
}

/// The box culverts Apply opens along `line` (held up by `held`) of
/// `path`, read from `data`'s ground (placed by `placement`) before it
/// changes it: see [`lower_culverts`] and [`hole_culverts`].
pub(crate) fn culverts_of(
    data: &TerrainData,
    placement: &Placement,
    path: &PathSettings,
    line: &[Vec3],
    held: &[Held],
) -> Vec<culverts::Culvert> {
    if !path.culverts {
        return Vec::new();
    }
    let line: Vec<DVec3> = line.iter().map(|p| p.as_dvec3()).collect();
    let ground = |at: DVec2| {
        crate::paths::solid_ground_y(placement, data, at.x as f32, at.y as f32).map(f64::from)
    };
    let half = path.span();
    let shelf = path.shelf.map(|s| f64::from(s.max(half)));
    let tops = |at: DVec2| {
        crate::paths::cell_top_y(placement, data, at.x as f32, at.y as f32).map(f64::from)
    };
    culverts::culverts(path, shelf, &line, held, &ground, &tops)
}

/// The most the ground at world (`x`, `z`) may stand beside one of
/// `culverts`' wing walls, if it's beside one.
pub(crate) fn cap_culverts(culverts: &[culverts::Culvert], x: f32, z: f32) -> Option<f32> {
    culverts::capped_at(culverts, x, z)
}

/// The terrain layer, by name, Apply paints round a box culvert's walls
/// where the terrain has one (else the road's shoulder or own layer): the
/// culvert's soil is drawn in its maps.
pub const CULVERT_SOIL_LAYER: &str = "Dirt";

/// The material file of a box culvert's soil (`CulvertBackfill`), which
/// the editor writes from the terrain's layer Apply paints round it
/// ([`CULVERT_SOIL_LAYER`]), so the soil looks like the ground it meets.
/// Its texture coordinates are world X and Z in units.
pub const CULVERT_SOIL_MATERIAL: &str = "assets/materials/roadside/Culvert soil.material.json";

/// Whether Apply paints the ground at world (`x`, `z`) in the culverts'
/// soil layer: see `culverts::soil_at`.
pub(crate) fn culvert_soil_at(culverts: &[culverts::Culvert], x: f32, z: f32) -> bool {
    culverts::soil_at(culverts, x, z)
}

/// The height Apply lowers the ground at world (`x`, `z`) to near one of
/// `culverts`: see `culverts::lowered_at`.
pub(crate) fn lower_culverts(
    culverts: &[culverts::Culvert],
    x: f32,
    z: f32,
    step: f64,
) -> Option<f32> {
    culverts::lowered_at(culverts, x, z, step)
}

/// Holes `data`'s cells across `culverts`' mouths, as Apply does, so the
/// fill over each box doesn't close it. Returns how many cells it holed.
pub(crate) fn hole_culverts(
    data: &mut TerrainData,
    placement: &Placement,
    culverts: &[culverts::Culvert],
) -> usize {
    culverts::hole_mouths(data, placement, culverts)
}

/// Holes `data`'s cells (placed by `placement`) in the mouth of each of
/// `path`'s tunnels along `line` (held up by `held`), as Apply does: see
/// `tunnels::hole_mouths`. The ground is read as it is under any holes,
/// so the bores are the ones the road's pieces find. Returns how many
/// cells it holed.
pub(crate) fn hole_portals(
    data: &mut TerrainData,
    placement: &Placement,
    path: &PathSettings,
    line: &[Vec3],
    held: &[Held],
) -> usize {
    if line.len() < 2
        || !held
            .iter()
            .any(|h| !h.on_ground() && h.elevation == Elevation::Tunnel)
    {
        return 0;
    }
    let line: Vec<DVec3> = line.iter().map(|p| p.as_dvec3()).collect();
    let bores: Vec<Stretch> = {
        let ground = |at: DVec2| {
            crate::paths::solid_ground_y(placement, data, at.x as f32, at.y as f32).map(f64::from)
        };
        stretches(&line, held, &ground, Clearance::of(path))
            .into_iter()
            .filter(|s| s.part == Part::Bore)
            .collect()
    };
    let frames = shapes::frames(&line);
    bores
        .iter()
        .map(|s| tunnels::hole_mouths(data, placement, path, &frames[s.from..=s.to]))
        .sum()
}

/// The lights of `path`'s tunnels, as PointLights named TunnelLight in
/// the TerrainPath `id`. Returns them.
pub(crate) fn add_lights(
    world: &mut World,
    id: InstanceId,
    path: &PathSettings,
    settings: &StructureSettings,
    line: &[DVec3],
    held: &[Held],
    ground: &impl Fn(DVec2) -> Option<f64>,
) -> Vec<InstanceId> {
    if !settings.tunnel_lights || line.len() < 2 {
        return Vec::new();
    }
    let frames = shapes::frames(line);
    let mut lights = Vec::new();
    for stretch in stretches(line, held, ground, Clearance::of(path)) {
        if stretch.part == Part::Bore {
            lights.extend(tunnels::lights(
                path,
                settings.tunnel,
                &frames[stretch.from..=stretch.to],
            ));
        }
    }
    lights.truncate(tunnels::MOST_LIGHTS);
    lights
        .into_iter()
        .filter_map(|at| {
            let position = axcenity_core::Vector3::new(at.x as f32, at.y as f32, at.z as f32);
            crate::add_instance(
                world,
                id,
                ClassName::PointLight,
                "TunnelLight",
                vec![
                    ("Position", Value::Vector3(position)),
                    ("Range", Value::Number(tunnels::LIGHT_RANGE)),
                    ("Brightness", Value::Number(tunnels::LIGHT_BRIGHTNESS)),
                    ("Lumens", Value::Number(tunnels::LIGHT_LUMENS)),
                    ("Color", Value::Color3(tunnels::LIGHT_COLOR)),
                ],
            )
        })
        .collect()
}

/// A structure's piece called `name`, `body` in `material` and `color`.
fn piece(
    name: &'static str,
    body: axcenity_mesh_edit::profile::Body,
    material: axcenity_core::Material,
    color: axcenity_core::Color3,
) -> Piece {
    Piece {
        name,
        body,
        material,
        color,
        variant: String::new(),
        collides: true,
        shadow: true,
        retroreflection: 0.0,
    }
}

/// Adds `piece` to the one of its name in `out`, or adds it.
fn put(out: &mut Vec<Piece>, piece: Piece) {
    if piece.body.indices.is_empty() {
        return;
    }
    if let Some(have) = out.iter_mut().find(|p| p.name == piece.name) {
        shapes::add(&mut have.body, piece.body);
    } else {
        out.push(piece);
    }
}

/// A stretch of another road under a road's bridges, seen from above: its
/// line (X, Z), lower than the bridge, and how far from it a pier keeps
/// (out past its level shelf, where its shoulder is, by [`PIER_CLEAR`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RoadBelow {
    pub(crate) line: Vec<DVec2>,
    pub(crate) keep: f64,
}

/// How far past a road's level shelf a pier over it keeps: a metre.
const PIER_CLEAR: f64 = 1.0 / axcenity_core::units::METRES_PER_UNIT;

/// How far from a road's line (seen from above) another road counts as
/// under its bridges: past the widest deck and its piers' footings.
const BELOW_WITHIN: f64 = 80.0;

impl RoadBelow {
    /// Whether a pier's footing at world (X, Z) `p` would stand on it.
    pub(crate) fn reaches(&self, p: DVec2) -> bool {
        self.line.windows(2).any(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let ab = b - a;
            let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
            (a + ab * t).distance(p) < self.keep
        })
    }
}

/// The stretches of the other roads in `world` that pass under `line`
/// (the road `id`'s, world points), more than
/// [`MEET_HEIGHT`](crate::elevation::MEET_HEIGHT) lower than it (so not
/// meeting it), for its bridges' piers to keep off.
pub(crate) fn roads_below(world: &World, id: InstanceId, line: &[DVec3]) -> Vec<RoadBelow> {
    let plan: Vec<DVec2> = line.iter().map(|p| DVec2::new(p.x, p.z)).collect();
    let Some((low, high)) = bounds(&plan) else {
        return Vec::new();
    };
    let (low, high) = (low - BELOW_WITHIN, high + BELOW_WITHIN);
    let mut below = Vec::new();
    for other in world.all_below(world.workspace(), |class| class == ClassName::TerrainPath) {
        let Some(settings) = world.get(other).and_then(PathSettings::of) else {
            continue;
        };
        if other == id || settings.surface == crate::paths::Surface::None || settings.width <= 0.0 {
            continue;
        }
        // (Roads nowhere near, seen roughly from above, aren't read.)
        let rough = crate::paths::spline_of(world, other)
            .and_then(|spline| axcenity_core::spline::SplineCurve::of(world, spline))
            .map(|curve| crate::paths::curve_points(&curve, 20.0))
            .unwrap_or_default();
        let rough: Vec<DVec2> = rough
            .iter()
            .map(|p| DVec2::new(f64::from(p.x), f64::from(p.z)))
            .collect();
        if bounds(&rough).is_none_or(|(a, b)| a.cmpgt(high).any() || b.cmplt(low).any()) {
            continue;
        }
        let Some(theirs) = crate::paths::road_line(world, other, crate::roads::SPACING) else {
            continue;
        };
        let keep = f64::from(settings.level_span()) + PIER_CLEAR;
        let mut stretch: Vec<DVec2> = Vec::new();
        for q in theirs {
            let at = DVec2::new(f64::from(q.x), f64::from(q.z));
            let nearest = line.iter().zip(&plan).min_by(|a, b| {
                a.1.distance_squared(at)
                    .total_cmp(&b.1.distance_squared(at))
            });
            let under = nearest.is_some_and(|(p, flat)| {
                flat.distance(at) < BELOW_WITHIN
                    && f64::from(q.y) < p.y - f64::from(crate::elevation::MEET_HEIGHT)
            });
            if under {
                stretch.push(at);
            } else if !stretch.is_empty() {
                below.push(RoadBelow {
                    line: one_or_more(std::mem::take(&mut stretch)),
                    keep,
                });
            }
        }
        if !stretch.is_empty() {
            below.push(RoadBelow {
                line: one_or_more(stretch),
                keep,
            });
        }
    }
    below
}

/// The corners of the box round `points`, seen from above.
fn bounds(points: &[DVec2]) -> Option<(DVec2, DVec2)> {
    let first = *points.first()?;
    Some(
        points
            .iter()
            .fold((first, first), |(low, high), &p| (low.min(p), high.max(p))),
    )
}

/// A line of at least two points (a lone point twice).
fn one_or_more(mut line: Vec<DVec2>) -> Vec<DVec2> {
    if line.len() == 1 {
        line.push(line[0]);
    }
    line
}

/// What the structure holding up `line` (a road in `world`) stands on at
/// world (X, Z): the terrain, or the top of a block over it that's no
/// higher than the road ([`Tops`](crate::part_tops::Tops)), so a road
/// lying on a block isn't over a dip and a pier off one stands on the
/// block below, not the terrain under it (or in the air, with none).
pub(crate) fn ground_reader(
    world: &World,
    line: &[DVec3],
) -> impl Fn(DVec2) -> Option<f64> + use<> {
    let terrain = crate::road_props::ground_reader(world);
    let tops = crate::part_tops::Tops::of(world);
    let up_to =
        line.iter().map(|p| p.y).fold(f64::MIN, f64::max) as f32 + crate::part_tops::TOP_REACH;
    move |at: DVec2| {
        let block = tops
            .at(glam::Vec2::new(at.x as f32, at.y as f32), up_to)
            .map(f64::from);
        match (terrain(at), block) {
            (Some(ground), Some(block)) => Some(ground.max(block)),
            (ground, block) => ground.or(block),
        }
    }
}

/// The ground's height `x` units right of `frame`'s point, `ahead` units
/// along its way.
fn ground_beside(
    ground: &impl Fn(DVec2) -> Option<f64>,
    frame: &Frame,
    x: f64,
    ahead: f64,
) -> Option<f64> {
    let p = frame.at + frame.right * x + frame.way * ahead;
    ground(DVec2::new(p.x, p.z))
}
