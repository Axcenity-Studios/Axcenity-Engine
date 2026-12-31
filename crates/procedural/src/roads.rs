//! What a TerrainPath lays on the ground: its road's surface (asphalt,
//! concrete, stone setts, or a boardwalk's boards), the paint on it (a centre line, lines between lanes, edge
//! lines), a concrete curb and gutter along each edge and a sidewalk
//! behind each curb. Each is a profile swept along the road's line
//! ([`road_line`]: its Spline's curve, or the ground beside it smoothed
//! with `FollowGround`) by `mesh_edit::profile::sweep`, so one piece runs
//! the road's whole length, mitred round every bend.
//!
//! The profile is drawn across the line, X to its right and Y up from it.
//! The surface's top stands [`SURFACE_RISE`] above the line, where Apply
//! lays the ground ([`PathSettings::ground_offset`]), and every piece
//! reaches [`BURY`] below it, so a road over ground Apply hasn't shaped yet
//! shows no gap under its edge. That top is the surface's edge: with
//! `Camber` (2% by default) the surface rises from each edge to its crown
//! on the line, or to a flat top each side of a median, and its paint,
//! manhole covers and median barrier rise with it ([`Crown`]); a side road
//! flattens over its last 10 units to the bigger road's edge, so the two
//! meet flush. Curbs, gutters, sidewalks and the ground Apply lays beside
//! the road don't move. A path with no surface, curbs or sidewalk
//! (a trail or a gravel path, painted on the ground) makes nothing here
//! but its wear.
//!
//! With `Wear` above 0 it also lays wear decals (ProjectedDecals named
//! Wear, from `wear_decals::wear_along`): cracks, patches, tyre marks and
//! stains on asphalt, gravel and leaves against its curbs, and a worn dirt
//! trail down an unpaved path that isn't gravel. Their seed comes from the
//! road's line, so every device lays the same ones.

use axcenity_assets::{Assets, Model, Primitive};
use axcenity_core::{ClassName, Color3, InstanceId, Material, Value, World};
use axcenity_mesh_edit::profile::{self, Body, Sweep};
use glam::{DVec2, DVec3, Vec2, Vec3};

use crate::bikeways;
use crate::junctions::{self, Cuts, Meeting, Paved, StopLine, corner_gutter, right};
use crate::lane_lines;
use crate::paths::{
    CURB_WIDTH, GUTTER, GUTTER_FALL, Line, PathSettings, Railing, SURFACE_RISE, Surface, road_line,
    road_line_held,
};
use crate::rail;
use crate::road_props;
use crate::sketch::material_look;
use crate::storm_drains;
use crate::streetscape::{self, VergeSurface};
use crate::strip_furniture::{self, TreeSpot};
use crate::structures::{self, StructureSettings};
use crate::wear_decals::{
    PlacedWear, Wear, WearDecal, bend_skids, crack_lines, fewer_skids, ghost_lines, gravel_fans,
    stop_drips, wear_along, wheel_paths,
};
use crate::{NEXT_MODEL, Outcome, add_instance, add_result, vector3};

/// Units every piece reaches below the road's line.
pub(crate) const BURY: f64 = 0.8;
/// A surface with neither curbs nor sidewalks (a concrete path, a country
/// road) has a `Bank` each side sloping down and out from its edge, this
/// many units across and down (about 6 by 8 cm), into the ground beside
/// it, as soil and old turf bank up against a real slab's edge. It was
/// 14 cm across until the grass grew right up to a slab (2026-12-29): then
/// it hid the lawn's blades, a dark strip of bare soil beside the path. Its
/// straight-down side showed as a dark navy band wherever the ground stood
/// a little lower: facing away from the sun it's lit by the sky alone, as
/// a bank as steep as 45° nearly was too. The banks are only seen, not
/// walked on, so grass grows up through them to the edge (it doesn't grow
/// under a colliding piece's box: sloping the surface itself left a bare
/// strip beside a lawn).
pub(crate) const EDGE_BANK: (f64, f64) = (0.16, 0.24);
/// A [`EDGE_BANK`]'s colour: soil gone grey-olive with moss and dead
/// blades, as a lawn's edge is against a path (not a clean dark soil).
const BANK_TURF: Color3 = Color3::new(0.4, 0.37, 0.26);
/// A level crossing's own bank's colour, off the terrain: mown turf.
const BANK_GRASS: Color3 = Color3::new(0.31, 0.37, 0.18);
/// Units between the points the road's line is swept through.
pub(crate) const SPACING: f32 = 1.0;
/// Units across a painted line (about 12 cm), and how far it stands
/// above the surface.
pub(crate) const LINE_WIDTH: f64 = 0.35;
pub(crate) const LINE_RISE: f64 = 0.02;
/// A dashed line's dash and the gap after it (3 m and 9 m).
const DASH: f64 = 8.6;
const DASH_GAP: f64 = 25.7;
/// Units in from the edge of the surface (or the gutter) an edge line runs.
pub(crate) const EDGE_LINE_IN: f64 = 0.5;
/// Units out from the middle a road with a median barrier paints its
/// centre line, each side: clear of the barrier's foot (60 cm across) by
/// about 50 cm.
pub(crate) const MEDIAN_LINE: f64 = 2.4;
/// Units the chamfer at the top of a curb's face cuts off (about 2 cm).
const CURB_CHAMFER: f64 = 0.06;
/// Units one copy of a texture covers.
pub(crate) const TILE: f64 = 8.0;
/// Units across a stop line (about 30 cm), and a zebra crossing's stripes
/// (about 50 cm) and the gaps between them.
const STOP_WIDTH: f64 = 0.9;
/// Units at most between the corners across a road's surface, for its
/// marks of where water gathers ([`lowness`]).
const MARK_STEP: f64 = 0.8;
/// Units from a lane's middle to each of its wheel paths (0.85 m).
const WHEEL_PATH: f64 = 0.85 / 0.35;
/// Units a solid line must run to be painted: shorter, it's a stub left
/// between two junctions.
const SHORTEST_LINE: f64 = 8.0;
/// Units a centre or lane line must run between two junctions' markings
/// to be painted (5 m, a car's length).
const SHORTEST_STUB: f64 = 5.0 / 0.35;
/// A crosswalk's continental bars, each 600 mm across with as much gap
/// between.
const STRIPE: f64 = 0.6 / 0.35;

/// A boardwalk's boards: how far along the road each is across (about
/// 14 cm; the gap between two is its `PlankGap`), how thick each is, how far its top stands
/// above the road's surface and how far below that the dark deck under
/// the gaps lies (it's what's walked on, so it's close).
const PLANK_ALONG: f64 = 0.4;
const PLANK_THICK: f64 = 0.12;
const PLANK_RISE: f64 = 0.12;
const PLANK_GAP_DEPTH: f64 = 0.03;
/// How much longer or shorter than the walk is wide one board may be,
/// and how far off the middle, so their ends don't line up.
const PLANK_RAGGED: f64 = 0.08;

/// Colours (sRGB) of what a road is made of.
const ASPHALT: Color3 = Color3::new(0.27, 0.27, 0.28);
const CONCRETE: Color3 = Color3::new(0.62, 0.62, 0.6);
/// Grey stone, as the setts are drawn without their photographs.
const SETTS: Color3 = Color3::new(0.45, 0.44, 0.42);
/// Weathered boards, and the dark between them.
const BOARDS: Color3 = Color3::new(0.62, 0.52, 0.4);
const UNDER_BOARDS: Color3 = Color3::new(0.16, 0.13, 0.1);
const CURB: Color3 = Color3::new(0.66, 0.65, 0.62);
const SIDEWALK: Color3 = Color3::new(0.68, 0.68, 0.67);
pub const WHITE_PAINT: Color3 = Color3::new(0.9, 0.9, 0.88);

/// One piece a road is made of, before it's a MeshPart.
pub(crate) struct Piece {
    pub(crate) name: &'static str,
    pub(crate) body: Body,
    pub(crate) material: Material,
    pub(crate) color: Color3,
    pub(crate) variant: String,
    pub(crate) collides: bool,
    pub(crate) shadow: bool,
    /// How brightly it shines back at headlights, 0 to 1 (its model
    /// material's [`retroreflection`](axcenity_assets::ModelMaterial::retroreflection)):
    /// reflectors, studs, chevrons and sign faces.
    pub(crate) retroreflection: f32,
}

/// A piece with its maker's own simpler copies of it to draw far away, in
/// the same place, each with fewer triangles than the one before (riprap,
/// from each stone's own simpler copy), so the road doesn't simplify the
/// whole mesh each time it's made. It's drawn whole, not cut into
/// stretches.
pub(crate) struct Copied {
    pub(crate) piece: Piece,
    pub(crate) lods: Vec<Body>,
}

/// The cross-sections of everything `path` lays on the ground, each as
/// (piece name, closed outline, whether it's mirrored to the line's left).
/// Exposed for tests.
pub(crate) fn outlines(path: &PathSettings) -> Vec<(&'static str, Vec<DVec2>, bool)> {
    let half = f64::from(path.width) / 2.0;
    let top = f64::from(SURFACE_RISE);
    let gutter = if path.curbs {
        f64::from(GUTTER).min(half)
    } else {
        0.0
    };
    let mut out = Vec::new();
    if path.surface == Surface::Track {
        // A railway's ballast bed; its ties and rails are laid on it
        // ([`rail::lay`]).
        out.push(("Surface", rail::bed(path), false));
        return out;
    }
    if path.surface != Surface::None && half - gutter > 0.0 {
        let edge = half - gutter;
        // Boards stand on it, so it shows only between them.
        let under = if path.surface == Surface::Planks {
            top + PLANK_RISE - PLANK_GAP_DEPTH
        } else {
            top
        };
        let mut surface = rectangle(-edge, edge, -BURY, under);
        if path.surface != Surface::Planks {
            // Corners across its top, so where water gathers can be
            // marked between the crown and the gutters ([`lowness`]), and
            // its crown and the creases beside a median are corners
            // ([`Crown`]).
            let across = surface_breaks(path)
                .into_iter()
                .rev()
                .map(|x| DVec2::new(x, under));
            surface.splice(3..3, across);
        }
        out.push(("Surface", surface, false));
        if banked(path) {
            let (wide, down) = EDGE_BANK;
            let bank = vec![
                DVec2::new(edge, -BURY),
                DVec2::new(edge + wide, -BURY),
                DVec2::new(edge + wide, under - down),
                DVec2::new(edge, under),
            ];
            for flip in [false, true] {
                out.push(("Bank", bank.clone(), flip));
            }
        }
    }
    let curb_top = top + f64::from(path.curb_height);
    if path.curbs {
        let curb = curb_profile(path, half, gutter);
        for flip in [false, true] {
            out.push(("Curbs", curb.clone(), flip));
        }
    }
    if path.sidewalk > 0.0 {
        let from = if path.curbs {
            half + f64::from(CURB_WIDTH)
        } else {
            half
        };
        let walk_top = if path.curbs { curb_top } else { top + 0.03 };
        let verge = f64::from(path.verge);
        if verge > 0.0 && streetscape::verge_look(path.verge_surface).is_some() {
            let verge_top = walk_top - streetscape::verge_sink(path.verge_surface);
            let strip = rectangle(from, from + verge, -BURY, verge_top);
            for flip in [false, true] {
                out.push(("Verge", strip.clone(), flip));
            }
        } else if verge > 0.0 {
            // A grass strip is the ground: a band of bare soil shows along
            // each of its edges, against the curb and the sidewalk
            // ([`streetscape::soil_edges`] lays both in this box, its top
            // the ground there).
            let ground = if path.curbs { curb_top - 0.04 } else { 0.0 };
            let strip = rectangle(from, from + verge, ground - 0.1, ground);
            for flip in [false, true] {
                out.push(("VergeSoil", strip.clone(), flip));
            }
        }
        let from = from + verge;
        let walk = rectangle(from, from + f64::from(path.sidewalk), -BURY, walk_top);
        for flip in [false, true] {
            out.push(("Sidewalks", walk.clone(), flip));
        }
    }
    out
}

/// The painted lines on `path`'s surface as its kind paints them (not
/// its `LineMarkings`): each line's middle (units right of the road's
/// line), whether it's dashed, its colour and whether it's an edge line.
/// A double line is two ([`lane_lines`] has each line as one).
pub(crate) fn painted_lines(path: &PathSettings) -> Vec<(f64, bool, Color3, bool)> {
    lane_lines::lines(path)
        .into_iter()
        .flat_map(|line| {
            line.strokes(line.look.style)
                .into_iter()
                .map(move |(at, dashed)| (at, dashed, line.look.color, line.edge))
        })
        .collect()
}

/// Units from the line to the middle of each lane going one way, from
/// the middle of the road out (the same both ways): the lanes between
/// the centre line (or the median's lines) and the edge line (or a bike
/// lane), as [`painted_lines`] divides them.
pub(crate) fn lane_centres(path: &PathSettings) -> Vec<f64> {
    let half = f64::from(path.width) / 2.0;
    let usable = half - if path.curbs { f64::from(GUTTER) } else { 0.0 };
    let inner = if path.median { MEDIAN_LINE } else { 0.0 };
    let edge = if path.edge_lines {
        usable - EDGE_LINE_IN
    } else {
        usable
    };
    // Inside any bike lane, as the lane lines are.
    let edge = bike_layout(path).map_or(edge, |b| b.travel);
    if edge <= inner {
        return Vec::new();
    }
    let lanes = path.lanes_each_way.max(1);
    (0..lanes)
        .map(|k| inner + (edge - inner) * (f64::from(k) + 0.5) / f64::from(lanes))
        .collect()
}

/// Where `path`'s bike lanes lie (alike each side), if it has them and
/// room for them ([`bikeways::layout`]).
pub(crate) fn bike_layout(path: &PathSettings) -> Option<bikeways::Layout> {
    let half = f64::from(path.width) / 2.0;
    let usable = half - if path.curbs { f64::from(GUTTER) } else { 0.0 };
    let inner = if path.median { MEDIAN_LINE } else { 0.0 };
    let edge =
        (path.edge_lines && usable - EDGE_LINE_IN > LINE_WIDTH).then_some(usable - EDGE_LINE_IN);
    bikeways::layout(path, usable, inner, edge)
}

/// An outline's inside and outside edge (units out from the line) and its
/// top.
fn verge_box(outline: &[DVec2]) -> (f64, f64, f64) {
    outline
        .iter()
        .fold((f64::MAX, f64::MIN, f64::MIN), |(inner, outer, top), p| {
            (inner.min(p.x), outer.max(p.x), top.max(p.y))
        })
}

/// The middle of each lane of a road with `path`'s settings, in units out
/// from its centre (left below 0), split as [`painted_lines`] splits them:
/// between the median line (or the centre) and the edge line (or the
/// gutter), `lanes_each_way` a side; and how wide each lane is. None for a
/// path with no surface.
pub(crate) fn lane_middles(path: &PathSettings) -> (Vec<f32>, f32) {
    if matches!(path.surface, Surface::None | Surface::Track) {
        return (Vec::new(), 0.0);
    }
    let half = f64::from(path.width) / 2.0;
    let usable = half - if path.curbs { f64::from(GUTTER) } else { 0.0 };
    let inner = if path.median { MEDIAN_LINE } else { 0.0 };
    let edge = if path.edge_lines {
        usable - EDGE_LINE_IN
    } else {
        usable
    };
    if edge <= inner {
        return (Vec::new(), 0.0);
    }
    let lanes = path.lanes_each_way.max(1);
    let wide = (edge - inner) / f64::from(lanes);
    let middles = (0..lanes)
        .flat_map(|k| {
            let at = inner + wide * (f64::from(k) + 0.5);
            [-at as f32, at as f32]
        })
        .collect();
    (middles, wide as f32)
}

/// Whether `path`'s surface slopes into the ground at its edges
/// ([`EDGE_BANK`]): paved, with no curbs or sidewalks beside it.
fn banked(path: &PathSettings) -> bool {
    !path.curbs
        && path.sidewalk <= 0.0
        && matches!(
            path.surface,
            Surface::Asphalt | Surface::Concrete | Surface::Cobblestone
        )
}

fn rectangle(left: f64, right: f64, bottom: f64, top: f64) -> Vec<DVec2> {
    vec![
        DVec2::new(left, bottom),
        DVec2::new(right, bottom),
        DVec2::new(right, top),
        DVec2::new(left, top),
    ]
}

/// Units between two points seen from above, as distances along a road are
/// measured (so they match its junctions').
pub(crate) fn flat(a: DVec3, b: DVec3) -> f64 {
    DVec2::new(a.x - b.x, a.z - b.z).length()
}

/// The stretch of `path` (open) from `from` to `to` units along it (seen
/// from above).
pub(crate) fn cut(path: &[DVec3], from: f64, to: f64) -> Vec<DVec3> {
    let mut out = Vec::new();
    let mut walked = 0.0;
    for pair in path.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = flat(a, b);
        let (start, end) = (walked, walked + length);
        walked = end;
        if end < from || length <= 0.0 {
            continue;
        }
        if start > to {
            break;
        }
        let at = |d: f64| a.lerp(b, ((d - start) / length).clamp(0.0, 1.0));
        if out.is_empty() {
            out.push(at(from.max(start)));
        }
        out.push(at(to.min(end)));
    }
    out
}

/// What's left of 0 to `length` with the stretches `out` taken away.
pub(crate) fn kept(length: f64, out: &[&[(f64, f64)]]) -> Vec<(f64, f64)> {
    let mut gone: Vec<(f64, f64)> = out
        .iter()
        .flat_map(|list| list.iter().copied())
        .map(|(a, b)| (a.min(b), a.max(b)))
        .collect();
    gone.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut runs = Vec::new();
    let mut at = 0.0;
    for (from, to) in gone {
        if from > at {
            runs.push((at, from.min(length)));
        }
        at = at.max(to);
        if at >= length {
            break;
        }
    }
    if at < length {
        runs.push((at, length));
    }
    runs.retain(|(a, b)| b - a > 0.05);
    runs
}

pub(crate) fn add(into: &mut Body, part: Body) {
    let base = into.positions.len() as u32;
    into.positions.extend(part.positions);
    into.normals.extend(part.normals);
    into.uvs.extend(part.uvs);
    into.indices
        .extend(part.indices.into_iter().map(|i| i + base));
    into.pieces.extend(part.pieces);
}

/// Adds `part` to the piece called `name`, making it (with `look`) if
/// there isn't one yet.
fn put(pieces: &mut Vec<Piece>, name: &'static str, part: Body, look: impl FnOnce() -> Piece) {
    if let Some(piece) = pieces.iter_mut().find(|p| p.name == name) {
        add(&mut piece.body, part);
    } else {
        let mut piece = look();
        piece.body = part;
        pieces.push(piece);
    }
}

/// Adds a sidewalk's slabs of each tone ([`streetscape::SLAB_TONES`]) to
/// that tone's piece, each the sidewalk's look a little paler or deeper.
fn put_slabs(pieces: &mut Vec<Piece>, path: &PathSettings, tones: [Body; 3]) {
    for ((name, bright), part) in streetscape::SLAB_TONES.into_iter().zip(tones) {
        if part.indices.is_empty() {
            continue;
        }
        put(pieces, name, part, || {
            let mut piece = solid_piece(path, "Sidewalks");
            piece.name = name;
            piece.color = Color3::new(
                piece.color.r * bright,
                piece.color.g * bright,
                piece.color.b * bright,
            );
            piece
        });
    }
}

fn paint_piece(name: &'static str, color: Color3) -> Piece {
    Piece {
        name,
        body: Body::default(),
        material: Material::Plastic,
        color,
        variant: String::new(),
        collides: false,
        shadow: false,
        retroreflection: 0.0,
    }
}

/// The worn road paint (`assets/roads/textures/road_paint.py`) road
/// markings are drawn in: the asphalt's stones show through the film and
/// wear its paint off their tops. The editor writes it into a project when
/// a road uses it; without it, they're the built-in Plastic.
pub const PAINT_MATERIAL: &str = "assets/materials/WornRoadPaint.material.json";
/// Units a layer of paint stands over what it's painted on (about a
/// millimetre): markings are flat, not raised.
pub(crate) const PAINT_RISE: f64 = 0.003;

/// Adds `part`, if it has any, to the worn paint piece `name` of `color`.
fn put_paint(pieces: &mut Vec<Piece>, name: &'static str, part: Body, color: Color3) {
    if !part.indices.is_empty() {
        put(pieces, name, part, || worn_paint(name, color));
    }
}

/// A bike lane's paint piece, drawn in worn road paint
/// ([`PAINT_MATERIAL`]; the built-in Plastic without its file).
fn worn_paint(name: &'static str, color: Color3) -> Piece {
    Piece {
        variant: PAINT_MATERIAL.to_owned(),
        ..paint_piece(name, color)
    }
}

/// The pieces a road lays at its level crossings ([`crate::rail_crossings`]):
/// the panels in each of their tones, the rubber under them, its
/// sidewalks' ramps down to them and their tactile strips, and its stop
/// lines (laid with its other white paint).
fn level_crossing_pieces(
    path: &PathSettings,
    laid: &crate::rail_crossings::LevelCrossings,
) -> Vec<(&'static str, Piece)> {
    use crate::rail_crossings::{PANEL_COLOR, PANEL_TONES, RUBBER_COLOR};
    let solid = |name: &'static str, body: &Body, material, color: Color3, collides| Piece {
        name,
        body: body.clone(),
        material,
        color,
        variant: String::new(),
        collides,
        shadow: true,
        retroreflection: 0.0,
    };
    let mut out = Vec::new();
    for ((name, bright), body) in PANEL_TONES.into_iter().zip(&laid.panels) {
        let color = Color3::new(
            PANEL_COLOR.r * bright,
            PANEL_COLOR.g * bright,
            PANEL_COLOR.b * bright,
        );
        out.push((name, solid(name, body, Material::Concrete, color, true)));
    }
    out.push((
        "CrossingRubber",
        solid("CrossingRubber", &laid.rubber, Material::Rubber, RUBBER_COLOR, false),
    ));
    let mut ramps = solid_piece(path, "Sidewalks");
    ramps.name = "CrossingRamps";
    ramps.body = laid.ramps.clone();
    out.push(("CrossingRamps", ramps));
    out.push((
        "CrossingTactile",
        solid(
            "CrossingTactile",
            &laid.tactile,
            Material::Plastic,
            streetscape::TACTILE_YELLOW,
            false,
        ),
    ));
    let mut lines = paint_piece("WhiteLines", WHITE_PAINT);
    lines.body = laid.stop_lines.clone();
    out.push(("WhiteLines", lines));
    out.push((
        "CrossingBank",
        solid("CrossingBank", &laid.bank, Material::Sand, BANK_GRASS, true),
    ));
    // Each signal, from the street kit's: what stands still (its gate's
    // arm and its lamps lit move: `crossing_gates`).
    for signal in &laid.signals {
        let place = crate::street_kit::shapes::Place::upright(signal.foot, signal.toward_road);
        let kit = crate::street_kit::railroad::crossing_signal_rig(signal.arm);
        for part in kit.parts {
            let body = place.body(&part.body);
            match out.iter_mut().find(|(name, _)| *name == part.name) {
                Some((_, piece)) => crate::street_kit::shapes::add(&mut piece.body, body),
                None => out.push((
                    part.name,
                    solid(part.name, &body, part.material, part.color, part.collides),
                )),
            }
        }
    }
    out.retain(|(_, piece)| !piece.body.indices.is_empty());
    out
}

/// The look of the solid piece called `name` on `path`.
fn solid_piece(path: &PathSettings, name: &'static str) -> Piece {
    let variant = path.surface_variant.clone();
    let (material, color, variant) = match (name, path.surface) {
        ("Surface" | "Corners" | "CrossingFill", Surface::Asphalt) => {
            (Material::Concrete, ASPHALT, variant)
        }
        // Stone, so it sounds like stone underfoot.
        ("Surface" | "Corners" | "CrossingFill", Surface::Cobblestone) => {
            (Material::Granite, SETTS, variant)
        }
        ("Surface" | "Corners" | "CrossingFill", Surface::Planks) => {
            (Material::Wood, UNDER_BOARDS, String::new())
        }
        ("Surface" | "Corners" | "CrossingFill", Surface::Track) => rail::bed_look(path),
        ("Surface" | "Corners" | "CrossingFill", _) => (Material::Concrete, CONCRETE, variant),
        ("Curbs", _) => (
            Material::Concrete,
            CURB,
            streetscape::CURB_MATERIAL.to_owned(),
        ),
        ("Verge", _) => {
            let (material, color) = streetscape::verge_look(path.verge_surface)
                .unwrap_or((Material::Concrete, SIDEWALK));
            let variant = if path.verge_surface == VergeSurface::Pavers {
                streetscape::PAVER_MATERIAL.to_owned()
            } else {
                String::new()
            };
            (material, color, variant)
        }
        ("VergeSoil", _) => (Material::Sand, streetscape::SOIL, String::new()),
        ("Bank", _) => (Material::Sand, BANK_TURF, String::new()),
        ("Sidewalks", _) => (
            Material::Concrete,
            SIDEWALK,
            streetscape::SIDEWALK_MATERIAL.to_owned(),
        ),
        _ => (Material::Concrete, SIDEWALK, String::new()),
    };
    Piece {
        name,
        body: Body::default(),
        material,
        color,
        variant,
        // Soil and banks are only seen: the ground under them is walked
        // on (and grass grows up through a bank).
        collides: !matches!(name, "VergeSoil" | "Bank"),
        shadow: !matches!(
            name,
            "Surface" | "Bank" | "Corners" | "CrossingFill" | "VergeSoil"
        ),
        retroreflection: 0.0,
    }
}

/// A boardwalk's boards along `open` (`length` units long), laid across
/// it, each a little longer or shorter and its grain shifted, where its
/// surface is (not where `surface_cut` takes it away). They're only seen:
/// the deck under them is what's walked on.
fn boards(
    path: &PathSettings,
    open: &[DVec3],
    length: f64,
    surface_cut: &[(f64, f64)],
    pieces: &mut Vec<Piece>,
) -> Result<(), String> {
    let half = f64::from(path.width) / 2.0;
    if half <= PLANK_RAGGED * 2.0 {
        return Ok(());
    }
    let top = f64::from(SURFACE_RISE) + PLANK_RISE;
    let how = Sweep {
        tile: TILE,
        ..Sweep::default()
    };
    let gap = f64::from(path.plank_gap);
    let pitch = PLANK_ALONG + gap;
    for (a, b) in kept(length, &[surface_cut]) {
        let count = ((b - a + gap) / pitch).floor() as usize;
        // Centred in the run, so its ends have the same margin.
        let start = a + (b - a - (count as f64 * pitch - gap)) / 2.0;
        for k in 0..count {
            let from = start + k as f64 * pitch;
            let run = cut(open, from, from + PLANK_ALONG);
            if run.len() < 2 {
                continue;
            }
            let at = (from * 7.31).to_bits();
            let shake = |salt: u64| plank_noise(at ^ salt) * 2.0 - 1.0;
            let reach = half - PLANK_RAGGED + shake(1) * PLANK_RAGGED * 0.5;
            let off = shake(2) * PLANK_RAGGED * 0.5;
            let outline = rectangle(-reach + off, reach + off, top - PLANK_THICK, top);
            let mut part = profile::sweep(&outline, &run, &how)?;
            let grain = [plank_noise(at ^ 3) as f32, plank_noise(at ^ 4) as f32 * 4.0];
            for uv in &mut part.uvs {
                uv[0] += grain[0];
                uv[1] += grain[1];
            }
            part.pieces.clear();
            put(pieces, "Boards", part, || Piece {
                name: "Boards",
                body: Body::default(),
                material: Material::Wood,
                color: BOARDS,
                variant: String::new(),
                collides: false,
                shadow: true,
                retroreflection: 0.0,
            });
        }
    }
    Ok(())
}

/// A boardwalk's railing timbers (units): its posts (140 mm square), how
/// high a railing's and a post edge's posts stand over the boards (1.07 m,
/// a guard's height; 600 mm), the flat cap rail on a railing's posts (a
/// 38 by 160 mm board, a little wider than them), the two rails between
/// (38 by 89 mm, a third and two thirds of the way up) and the edge board
/// on edge inside the posts (38 by 140 mm, a wheel stop).
const POST: f64 = 0.14 / 0.35;
const RAILING_HIGH: f64 = 1.07 / 0.35;
const EDGE_POST_HIGH: f64 = 0.6 / 0.35;
const CAP: (f64, f64) = (0.16 / 0.35, 0.038 / 0.35);
const RAIL: (f64, f64) = (0.038 / 0.35, 0.089 / 0.35);
const EDGE_BOARD: (f64, f64) = (0.038 / 0.35, 0.14 / 0.35);
/// Weathered timber, a little darker than the boards.
const RAILING_WOOD: Color3 = Color3::new(0.5, 0.42, 0.33);

/// A boardwalk's railing along each edge of `open` (`length` units long)
/// where its surface is (not where `surface_cut` takes it away): posts
/// every `RailingPostSpacing` or a little less (so each run starts and
/// ends on one), standing on the deck with their outer faces at its edge,
/// and the rails and edge board along each run between its end posts. It
/// all collides, so it keeps people on the boards.
fn railings(
    path: &PathSettings,
    open: &[DVec3],
    length: f64,
    surface_cut: &[(f64, f64)],
    pieces: &mut Vec<Piece>,
) -> Result<(), String> {
    let high = match path.railing {
        Railing::None => return Ok(()),
        Railing::Posts => EDGE_POST_HIGH,
        Railing::Railing => RAILING_HIGH,
    };
    let half = f64::from(path.width) / 2.0;
    if half <= POST * 2.0 + EDGE_BOARD.0 {
        return Ok(());
    }
    let deck = f64::from(SURFACE_RISE) + PLANK_RISE;
    // Down into the deck under the boards, so no gap shows.
    let foot = deck - PLANK_THICK;
    let how = Sweep {
        tile: TILE,
        ..Sweep::default()
    };
    let spacing = f64::from(path.railing_posts).max(POST * 2.0);
    let look = |name: &'static str| Piece {
        name,
        body: Body::default(),
        material: Material::Wood,
        color: RAILING_WOOD,
        variant: String::new(),
        collides: true,
        shadow: true,
        retroreflection: 0.0,
    };
    // A timber `across` wide, centred `middle` out, from `bottom` to `top`.
    let timber = |middle: f64, across: f64, bottom: f64, top: f64| {
        rectangle(middle - across / 2.0, middle + across / 2.0, bottom, top)
    };
    for (a, b) in kept(length, &[surface_cut]) {
        if b - a < POST * 2.0 {
            continue;
        }
        let gaps = ((b - a - POST) / spacing).ceil().max(1.0) as usize;
        let step = (b - a - POST) / gaps as f64;
        let between = cut(open, a + POST / 2.0, b - POST / 2.0);
        for side in [-1.0, 1.0] {
            let post_middle = side * (half - POST / 2.0);
            for k in 0..=gaps {
                let at = a + POST / 2.0 + k as f64 * step;
                let run = cut(open, at - POST / 2.0, at + POST / 2.0);
                if run.len() < 2 {
                    continue;
                }
                let outline = timber(post_middle, POST, foot, deck + high);
                let post = profile::sweep(&outline, &run, &how)?;
                put(pieces, "BoardwalkPosts", post, || look("BoardwalkPosts"));
            }
            if between.len() < 2 {
                continue;
            }
            let inside = side * (half - POST - EDGE_BOARD.0 / 2.0);
            let mut rails = vec![timber(inside, EDGE_BOARD.0, foot, deck + EDGE_BOARD.1)];
            if path.railing == Railing::Railing {
                rails.push(timber(post_middle, CAP.0, deck + high, deck + high + CAP.1));
                for third in [1.0, 2.0] {
                    let middle = deck + high * third / 3.0;
                    rails.push(timber(
                        post_middle,
                        RAIL.0,
                        middle - RAIL.1 / 2.0,
                        middle + RAIL.1 / 2.0,
                    ));
                }
            }
            for outline in rails {
                let rail = profile::sweep(&outline, &between, &how)?;
                put(pieces, "BoardwalkRails", rail, || look("BoardwalkRails"));
            }
        }
    }
    Ok(())
}

/// 0 to 1, the same for the same `seed`.
pub(crate) fn plank_noise(seed: u64) -> f64 {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 29;
    (x >> 11) as f64 / (1u64 << 53) as f64
}

/// The pieces `path` lays along `line` (world points), less what `cuts`
/// leaves out where it meets other roads, with the corners, stop lines and
/// crossings of the mouths it gives way at; or why it can't.
///
/// The street trees its planting strips hold go into `trees`, kept clear
/// of the street lights at `lights` (along the line, right side first).
/// Its curbs (right, then left) are left out over `drains`, where storm
/// drains take their place ([`storm_drains::spans`]), and its curbs and
/// sidewalks over `ramps` (from, to, middle), where curb ramps do
/// ([`straight_ramps`]).
#[allow(clippy::too_many_arguments)]
fn pieces(
    path: &PathSettings,
    line: &[DVec3],
    ring: bool,
    cuts: &Cuts,
    crossed: &crate::rail_crossings::Crossed,
    meetings: &[Meeting],
    lights: &[Vec<f64>; 2],
    drains: &[Vec<(f64, f64)>; 2],
    ramps: &[Vec<(f64, f64, f64)>; 2],
    trees: &mut Vec<TreeSpot>,
) -> Result<Vec<Piece>, String> {
    // Cut anywhere, a ring is laid as a line from its first point round
    // to it again.
    let closed = ring && cuts.is_empty() && crossed.is_empty();
    let how = |flip| Sweep {
        closed,
        flip,
        tile: TILE,
        ..Sweep::default()
    };
    let mut open = line.to_vec();
    if ring && let Some(&first) = line.first() {
        open.push(first);
    }
    let length: f64 = open.windows(2).map(|p| flat(p[0], p[1])).sum();
    let runs = |out: &[&[(f64, f64)]]| -> Vec<Vec<DVec3>> {
        if closed {
            return vec![line.to_vec()];
        }
        kept(length, out)
            .into_iter()
            .map(|(a, b)| cut(&open, a, b))
            .filter(|run| run.len() >= 2)
            .collect()
    };
    let mut pieces: Vec<Piece> = Vec::new();
    // A ramp down to each end of each crosswalk that ends on its own
    // straight curbs ([`straight_ramps`]), where its curb and sidewalk
    // make way for it.
    for (name, outline, flip) in outlines(path) {
        if name == "Surface" || name == "Bank" {
            let surface_runs = if closed {
                vec![line.to_vec()]
            } else {
                // A track's bed stops over a through track's.
                kept(length, &[&cuts.surface, &crossed.bed])
                    .into_iter()
                    .map(|(a, b)| cut(&open, a, b))
                    .filter(|run| run.len() >= 2)
                    .collect()
            };
            for run in surface_runs {
                let mut part = profile::sweep(&outline, &run, &how(flip))?;
                cut_away_under(&mut part, &cuts.under);
                if !part.indices.is_empty() {
                    put(&mut pieces, name, part, || solid_piece(path, name));
                }
            }
            continue;
        }
        let side = usize::from(flip);
        if name == "Verge" || name == "VergeSoil" {
            // Its trees and benches, and a grate under each tree in a
            // paver strip, which is left open there.
            let stretches = kept(length, &[&cuts.kerb[side]]);
            let pavers = name == "Verge" && path.verge_surface == VergeSurface::Pavers;
            let (inner, outer, top) = verge_box(&outline);
            let plan = strip_furniture::plan(
                length,
                &stretches,
                outer - inner,
                f64::from(path.tree_grates),
                pavers && path.strip_benches,
                &lights[side],
            );
            let middle = (inner + outer) / 2.0 * if flip { -1.0 } else { 1.0 };
            let holes = if pavers {
                streetscape::tree_grates(
                    &open,
                    &plan.trees,
                    (inner, outer),
                    top,
                    -BURY,
                    flip,
                    path.grate_shape,
                    &mut pieces,
                )
            } else {
                Vec::new()
            };
            // In a grate, a tree stands on the pit's mulch.
            let foot = if pavers {
                top - streetscape::PIT_DEPTH
            } else {
                top
            };
            trees.extend(strip_furniture::trees(
                &open,
                &plan.trees,
                middle,
                foot,
                &mut pieces,
            ));
            strip_furniture::benches(&open, &plan.benches, middle, top, &mut pieces);
            for (a, b) in streetscape::less(&stretches, &holes) {
                let run = cut(&open, a, b);
                if run.len() < 2 {
                    continue;
                }
                if name == "VergeSoil" {
                    let (inner, outer, ground) = verge_box(&outline);
                    let part = streetscape::soil_edges(&run, (inner, outer), ground, flip);
                    if !part.indices.is_empty() {
                        put(&mut pieces, name, part, || solid_piece(path, name));
                    }
                    continue;
                }
                let how = Sweep {
                    closed: false,
                    ..how(flip)
                };
                let mut part = profile::sweep(&outline, &run, &how)?;
                if path.verge_surface == VergeSurface::Pavers {
                    streetscape::lay_pavers(&mut part, &open, &run, a, flip);
                }
                put(&mut pieces, name, part, || solid_piece(path, name));
            }
            continue;
        }
        let curb = name == "Curbs" && !closed;
        let ramped: Vec<(f64, f64)> = ramps[side].iter().map(|&(a, b, _)| (a, b)).collect();
        let mut out: Vec<&[(f64, f64)]> = if curb {
            vec![&cuts.kerb[side], &drains[side]]
        } else {
            vec![&cuts.kerb[side]]
        };
        if name == "Curbs" || name == "Sidewalks" {
            out.push(&ramped);
        }
        for run in runs(&out) {
            if name == "Sidewalks" {
                let tones = streetscape::slabs(&outline, &run, closed, &how(flip), None)?;
                put_slabs(&mut pieces, path, tones);
            } else {
                let part = profile::sweep(&outline, &run, &how(flip))?;
                put(&mut pieces, name, part, || solid_piece(path, name));
            }
        }
    }
    for (side, ramps) in ramps.iter().enumerate() {
        for &(a, b, _) in ramps {
            straight_ramp(path, &open, side, (a, b), &mut pieces);
        }
    }
    if path.surface == Surface::Planks {
        boards(path, &open, length, &cuts.surface, &mut pieces)?;
        railings(path, &open, length, &cuts.surface, &mut pieces)?;
    }
    if path.surface == Surface::Track {
        rail::lay(
            path,
            &open,
            length,
            closed,
            &cuts.surface,
            crossed,
            &mut pieces,
        )?;
    }
    // Paint: one piece per colour (and wear), each line (or dash) its own
    // sweep, each line painted stretch by stretch as its kind and its
    // `LineMarkings` say (`lane_lines`).
    let top = f64::from(SURFACE_RISE);
    let along = lane_lines::Along::new(&open);
    let mut other_paint: Vec<(Color3, f32)> = Vec::new();
    for road_line in lane_lines::lines(path) {
        let side = usize::from(road_line.middle < 0.0);
        let mut out: Vec<&[(f64, f64)]> = vec![&cuts.paint];
        if road_line.edge {
            out.push(&cuts.edge[side]);
        }
        let mut keep = kept(length, &out);
        // A stub between two junctions' markings, shorter than a car, is
        // left out: it only cluttered the stretch between them.
        if !road_line.edge {
            keep.retain(|&(a, b)| {
                let between = (closed || a > 0.05) && (closed || b < length - 0.05);
                !between || b - a >= SHORTEST_STUB
            });
        }
        let painted = lane_lines::stretches(&road_line, &path.line_marks, &path.points);
        // Each stretch's lines, placed so one carrying on from the stretch
        // before keeps its place.
        let placed = lane_lines::placed_strokes(&road_line, &painted);
        // A line painted one way all along a ring is one closed sweep.
        let whole = painted.len() == 1;
        let beat = DASH + DASH_GAP;
        for ((from, to, look), strokes) in painted.into_iter().zip(placed) {
            let (from, to) = (along.at(from), along.at(to));
            let name = lane_lines::paint_name(path, look, &mut other_paint);
            let color = lane_lines::worn_color(look.color, look.wear);
            for (middle, dashed) in strokes {
                let outline = rectangle(
                    middle - LINE_WIDTH / 2.0,
                    middle + LINE_WIDTH / 2.0,
                    top - 0.05,
                    top + LINE_RISE,
                );
                let mut bits = Vec::new();
                if dashed {
                    // Whole dashes on the road's own beat: each one that
                    // starts in the stretch, so none is cut to a stub where
                    // the line changes (only where a junction cuts it).
                    let mut at = (from / beat).ceil() * beat;
                    while at < to {
                        let dash = (at, (at + DASH).min(length));
                        for &(a, b) in &keep {
                            let (a, b) = (dash.0.max(a), dash.1.min(b));
                            if b - a > 0.05 {
                                bits.push((a, b));
                            }
                        }
                        at += beat;
                    }
                } else {
                    for &(a, b) in &keep {
                        let (a, b) = (from.max(a), to.min(b));
                        // A solid line left only a stub between two
                        // junctions' stop lines isn't painted (unless it's
                        // a short stretch of its own).
                        let shortest = if whole {
                            SHORTEST_LINE
                        } else {
                            SHORTEST_LINE.min(to - from)
                        };
                        if b - a > 0.05 && (closed || b - a >= shortest) {
                            bits.push((a, b));
                        }
                    }
                }
                let ring = closed && whole && !dashed;
                for (a, b) in bits {
                    let run = if ring {
                        line.to_vec()
                    } else {
                        cut(&open, a, b)
                    };
                    if run.len() < 2 || run.windows(2).all(|p| p[0].distance(p[1]) < 1e-3) {
                        continue;
                    }
                    let how = Sweep {
                        closed: ring,
                        ..how(false)
                    };
                    let part = profile::sweep(&outline, &run, &how)?;
                    put(&mut pieces, name, part, || paint_piece(name, color));
                    if ring {
                        break;
                    }
                }
            }
        }
    }
    // Bike lanes: the green, and over it their lines, the buffer's
    // hatching and the symbols, all flat paint, stopping where the edge
    // line does and carried on through junctions.
    if let Some(lay) = bike_layout(path) {
        let green_top = top + PAINT_RISE;
        let marks_top = green_top + PAINT_RISE;
        for side in 0..2 {
            let left = side == 1;
            let way = if left { -1.0 } else { 1.0 };
            let stretches = if closed {
                vec![(0.0, length)]
            } else {
                kept(length, &[&cuts.paint, &cuts.edge[side]])
            };
            for (a, b) in stretches {
                let run = if closed {
                    line.to_vec()
                } else {
                    cut(&open, a, b)
                };
                if run.len() < 2 || (!closed && b - a < SHORTEST_LINE) {
                    continue;
                }
                if let Some((from, to)) = bikeways::green(path, lay) {
                    let (x0, x1) = (from * way, to * way);
                    let outline = rectangle(x0.min(x1), x0.max(x1), top - 0.05, green_top);
                    let how = Sweep {
                        closed,
                        ..how(false)
                    };
                    let part = profile::sweep(&outline, &run, &how)?;
                    put(&mut pieces, "BikeLanePaint", part, || {
                        worn_paint("BikeLanePaint", bikeways::BIKE_GREEN)
                    });
                }
                let meets = [!closed && a > 0.05, !closed && b < length - 0.05];
                let marks = bikeways::marks(path, lay, &run, meets, left, marks_top);
                put_paint(&mut pieces, "BikeLaneMarks", marks, WHITE_PAINT);
                for piece in bikeways::separators(path, lay, &run, meets, left, marks_top) {
                    match pieces.iter_mut().find(|p| p.name == piece.name) {
                        Some(have) => add(&mut have.body, piece.body),
                        None => pieces.push(piece),
                    }
                }
            }
            // Through each junction on this side.
            // Not over a level crossing's panels, where no paint goes.
            let mut zones: Vec<(f64, f64)> = cuts.edge[side]
                .iter()
                .chain(&cuts.crossings)
                .copied()
                .filter(|&(a, b)| {
                    cuts.tracks
                        .iter()
                        .all(|&(c, d)| b.max(a) <= c || a.min(b) >= d)
                })
                .collect();
            zones.sort_by(|p, q| p.0.total_cmp(&q.0));
            let mut merged: Vec<(f64, f64)> = Vec::new();
            for (from, to) in zones {
                let (from, to) = (from.min(to).max(0.0), from.max(to).min(length));
                match merged.last_mut() {
                    Some(last) if from <= last.1 => last.1 = last.1.max(to),
                    _ => merged.push((from, to)),
                }
            }
            for (from, to) in merged {
                if to - from < 1.0 {
                    continue;
                }
                let run = cut(&open, from, to);
                let (white, green) = bikeways::through(path, lay, &run, left, marks_top);
                put_paint(&mut pieces, "BikeLaneMarks", white, WHITE_PAINT);
                put_paint(&mut pieces, "BikeLanePaint", green, bikeways::BIKE_GREEN);
            }
        }
    }
    let _ = meetings;
    for laid in &cuts.laid.corners {
        corner_pieces(path, &open, laid, &cuts.laid.stops, &mut pieces)?;
    }
    for stop in &cuts.laid.stops {
        arm_stop_pieces(path, &open, stop, &mut pieces)?;
    }
    Ok(pieces)
}

/// The height of `line` (open) `along` units along it, seen from above.
pub(crate) fn height_along(line: &[DVec3], along: f64) -> f64 {
    let mut walked = 0.0;
    for pair in line.windows(2) {
        let length = flat(pair[0], pair[1]);
        if walked + length >= along && length > 0.0 {
            let t = ((along - walked) / length).clamp(0.0, 1.0);
            return pair[0].y + (pair[1].y - pair[0].y) * t;
        }
        walked += length;
    }
    line.last().map_or(0.0, |p| p.y)
}

/// A flat path between two points seen from above at `y`.
fn level(points: &[DVec2], y: f64) -> Vec<DVec3> {
    points.iter().map(|p| DVec3::new(p.x, y, p.y)).collect()
}

/// A curb and its gutter pan in cross-section, a closed outline with the
/// curb's face `face` units out from the line and the road on the inside:
/// the pan, `gutter` units across, from its lip flush with the surface
/// falling [`GUTTER_FALL`] to the face (so water runs to the curb), the
/// face with a small chamfer at its top, the top [`CURB_WIDTH`] across and
/// its back, down to the bottom. Roads' edges and their junction corners
/// are both swept from it.
pub(crate) fn curb_profile(path: &PathSettings, face: f64, gutter: f64) -> Vec<DVec2> {
    let top = f64::from(SURFACE_RISE);
    let curb_top = top + f64::from(path.curb_height);
    let (lip, back) = (face - gutter, face + f64::from(CURB_WIDTH));
    vec![
        DVec2::new(lip, -BURY),
        DVec2::new(back, -BURY),
        DVec2::new(back, curb_top),
        DVec2::new(face + CURB_CHAMFER, curb_top),
        DVec2::new(face, curb_top - CURB_CHAMFER),
        DVec2::new(face, top - f64::from(GUTTER_FALL)),
        DVec2::new(lip, top),
    ]
}

/// What `path` lays where it gives way to a bigger road at `meeting`: each
/// corner's surface (and, with curbs on both roads, its curb and sidewalk
/// round the arc), a stop line across the lanes coming in, and a zebra
/// crossing with `Crosswalks`.
fn corner_pieces(
    path: &PathSettings,
    line: &[DVec3],
    laid: &junctions::LaidCorner,
    stops: &[junctions::ArmStop],
    pieces: &mut Vec<Piece>,
) -> Result<(), String> {
    let major = &laid.other;
    let top = f64::from(SURFACE_RISE);
    // At the road's own height nearest each point, which the whole road
    // is then bent from to the bigger road's slope near it
    // ([`bend_to_bigger`]), so a corner meets both roads' edges.
    let own_line: Vec<Vec3> = line.iter().map(|p| p.as_vec3()).collect();
    let height = |at: DVec2| -> f64 {
        crate::elevation::nearest_on(&own_line, at.as_vec2()).map_or(0.0, |(_, y, ..)| f64::from(y))
    };
    let gutter = corner_gutter(path, major);
    let curbed = path.curbs && major.curbs;
    {
        let corner = laid.corner;
        // The surface between the two roads' surfaces and the arc.
        let inner = surface_corner(laid.out, laid.side, &corner, gutter);
        // The pan's inner edge as the curb lays it, or with none, the arc.
        let arc = if curbed && gutter > 0.0 {
            pan_edge(laid, gutter)
        } else {
            corner.arc(gutter, 1.0)
        };
        // From where the two surfaces' edges meet along the road's own
        // edge to the arc, round it, and back along the other road's, each
        // edge as the road lays it, bending with it (`LaidCorner::backs`).
        // They meet where they really cross, which a bend in either road
        // moves off where their straight edges would.
        let (first, last) = (arc[0], arc[arc.len() - 1]);
        let mut own = surface_edge(&laid.backs[0], corner.minor_tangent, first, gutter);
        let mut theirs = surface_edge(&laid.backs[1], corner.major_tangent, last, gutter);
        let inner = match edges_meet(&own, &theirs) {
            Some((at, i, j)) => {
                own.truncate(i);
                theirs.truncate(j);
                at
            }
            None => {
                own.truncate(1);
                theirs.truncate(1);
                inner
            }
        };
        let mut edge: Vec<DVec2> = own.into_iter().skip(1).rev().collect();
        let skirt = edge.len()..edge.len() + arc.len() - 1;
        edge.extend(&arc);
        edge.extend(theirs.into_iter().skip(1));
        let body = corner_fill(
            inner,
            &edge,
            skirt,
            |at| height(at) + top,
            |at| height(at) - BURY,
        );
        put(pieces, "Corners", body, || solid_piece(path, "Corners"));
        if curbed {
            // Round the arc with the block (the arc's middle) on the right,
            // and on straight past each end along its road's edge as far
            // as the corner lays the curb there (`LaidCorner::runs`: room
            // for the ramp at a crosswalk ending there).
            let mut round = corner.arc(0.0, 1.0);
            let mut runs = laid.runs;
            let mut straights = laid.straights.clone();
            let ahead = round[1] - round[0];
            if right(ahead).dot(corner.center - round[0]) < 0.0 {
                round.reverse();
                runs.reverse();
                straights.reverse();
            }
            let [mut before, after] = straights;
            before.reverse();
            let round: Vec<DVec3> = before
                .into_iter()
                .chain(round)
                .chain(after)
                .map(|p| DVec3::new(p.x, height(p), p.y))
                .collect();
            let curb_top = top + f64::from(path.curb_height);
            let curb = curb_profile(path, 0.0, gutter);
            let how = Sweep {
                tile: TILE,
                ..Sweep::default()
            };
            // The planting strip ends before the corner: concrete wraps it.
            let walk = f64::from(path.walk_width().max(major.walk_width()));
            let walked = walk > 0.0 && corner.radius > f64::from(CURB_WIDTH) + walk;
            let arc_length: f64 = round.windows(2).map(|p| flat(p[0], p[1])).sum();
            // A ramp down to each crosswalk by the corner whose end lands
            // on the arc (across the road's own arm, and across the other
            // road's beside its mouth), facing it, where there's room for
            // it and its flares.
            let own = stops
                .iter()
                .filter(|stop| stop.out.dot(laid.out) > 0.9)
                .min_by(|a, b| {
                    let off =
                        |stop: &&junctions::ArmStop| stop.point.distance(corner.minor_tangent);
                    off(a).total_cmp(&off(b))
                })
                .and_then(|stop| crosswalk_middle(path, line, stop))
                .map(|(at, out, _)| (at, out));
            let flat_round: Vec<DVec2> = round.iter().map(|p| DVec2::new(p.x, p.z)).collect();
            let crossings: Vec<streetscape::Crossing> = [own, laid.other_crosswalk]
                .into_iter()
                .flatten()
                .filter_map(|(at, out)| {
                    // Its pad leans along the arc as far as the crosswalk
                    // runs off square to it there.
                    let lean_at = |along: f64| {
                        let (_, way) = streetscape::at_along(&round, along);
                        let (way, square) =
                            (DVec2::new(way.x, way.z), right(DVec2::new(way.x, way.z)));
                        let across = right(out);
                        let into = across * across.dot(square).signum();
                        into.dot(way) / into.dot(square).max(1e-3)
                    };
                    // Where the curb is squarest to it inside the
                    // crosswalk (towards its own road's end of the arc),
                    // so the pad faces it rather than leaning to it from
                    // the arc's middle; nearest its middle on the straight
                    // past the arc, where any place is square to it.
                    let middle = meets(&flat_round, at, out)?;
                    let reach = junctions::CROSSWALK_REACH;
                    // (Along an arc slanting off the crosswalk, further
                    // than `reach` round it is still inside.)
                    let steps = (4.0 * reach / 0.1).ceil() as usize;
                    let along = (0..=steps)
                        .map(|i| middle - 2.0 * reach + 4.0 * reach * i as f64 / steps as f64)
                        .filter(|&along| (0.0..=arc_length).contains(&along))
                        .filter(|&along| {
                            let p = streetscape::at_along(&round, along).0;
                            (DVec2::new(p.x, p.z) - at).dot(out).abs() <= reach
                        })
                        .map(|along| {
                            (
                                along,
                                (lean_at(along).abs() * 50.0).round(),
                                (along - middle).abs(),
                            )
                        })
                        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)))
                        .map_or(middle, |(along, ..)| along);
                    Some(streetscape::Crossing {
                        along,
                        lean: lean_at(along).clamp(-streetscape::MOST_LEAN, streetscape::MOST_LEAN),
                    })
                })
                .collect();
            // A crosswalk by the corner that ends past its arc has its ramp
            // on that road's straight curb ([`straight_ramps`]); with none
            // by it, one at the arc's middle.
            let crosswalked = own.is_some() || laid.other_crosswalk.is_some();
            let ramps = if walked
                && path.curb_ramps
                && major.curb_ramps
                && (!crosswalked || !crossings.is_empty())
            {
                streetscape::ramps_on(&round, &crossings, 1.0)
            } else {
                Vec::new()
            };
            // The curb between and past them.
            let mut arcs = Vec::new();
            let mut was = 0.0;
            for ramp in &ramps {
                arcs.push((was, ramp.from));
                was = ramp.to;
            }
            arcs.push((was, arc_length));
            let from = f64::from(CURB_WIDTH);
            let outline = rectangle(from, from + walk, -BURY, curb_top);
            // Its ends are cut square to the straight curbs it meets (to
            // the circle where it ends with the arc), not to its first and
            // last short stretches, so a wide sidewalk meets the straight
            // one without a gap; and beside a ramp, on the ramp's own
            // slant.
            let circle_way =
                |p: DVec3| DVec3::new(corner.center.y - p.z, 0.0, p.x - corner.center.x);
            let (first, last) = (round[0], round[round.len() - 1]);
            let way_at = |along: f64| {
                if along <= 1e-9 && runs[0] <= 0.0 {
                    circle_way(first)
                } else if along >= arc_length - 1e-9 && runs[1] <= 0.0 {
                    circle_way(last)
                } else {
                    streetscape::at_along(&round, along).1
                }
            };
            for &(from, to) in &arcs {
                let arc = cut(&round, from, to);
                if arc.len() < 2 || to - from < 1e-6 {
                    continue;
                }
                let ends = Some([way_at(from), way_at(to)]);
                let how = Sweep { ends, ..how };
                let part = profile::sweep(&curb, &arc, &how)?;
                put(pieces, "Curbs", part, || solid_piece(path, "Curbs"));
                if walked {
                    let tones = streetscape::slabs(&outline, &arc, false, &how, ends)?;
                    put_slabs(pieces, path, tones);
                }
            }
            for ramp in &ramps {
                streetscape::corner_ramp(
                    &round,
                    ramp,
                    &curb,
                    top - f64::from(GUTTER_FALL),
                    curb_top,
                    walk,
                    -BURY,
                    pieces,
                    |name| solid_piece(path, name),
                );
            }
        }
    }
    Ok(())
}

/// What `path` paints where one of its arms comes into a crossing: its
/// stop line (or give-way line) and zebra crossing, out from the
/// crossing's outline.
fn arm_stop_pieces(
    path: &PathSettings,
    line: &[DVec3],
    stop: &junctions::ArmStop,
    pieces: &mut Vec<Piece>,
) -> Result<(), String> {
    if path.surface == Surface::None {
        return Ok(());
    }
    let path = &stop.settings(path);
    let sign = if stop.forward { 1.0 } else { -1.0 };
    let own = |reach: f64| height_along(line, stop.along + sign * reach);
    let paint = match stop.paint {
        junctions::StopKind::GiveWay => StopPaint::GiveWay,
        junctions::StopKind::Yield => StopPaint::Yield,
        // Where it has the way, nobody must stop: only its crosswalks
        // (unless an Intersection asks for its stop lines).
        junctions::StopKind::Stop if !stop.gives_way && stop.stop_line != Some(true) => {
            StopPaint::Crosswalk
        }
        junctions::StopKind::Stop => StopPaint::Stop,
        junctions::StopKind::None => {
            if !path.crosswalks {
                return Ok(());
            }
            StopPaint::Crosswalk
        }
    };
    give_way(path, &arm_frame(line, stop), 0.0, own, paint, pieces)
}

/// The stretches (from, to and the middle, along `open`) of `path`'s right
/// then left curb that a curb ramp takes: one at each end of each of its
/// crosswalks that lies on a straight curb it lays (one past a corner, or
/// across the road from a smaller road's mouth), with room for it and its
/// flares, clear of what `cuts` and `drains` leave out there. With a
/// planting strip between the curb and the sidewalk, none.
fn straight_ramps(
    path: &PathSettings,
    open: &[DVec3],
    length: f64,
    closed: bool,
    cuts: &Cuts,
    drains: &[Vec<(f64, f64)>; 2],
) -> [Vec<(f64, f64, f64)>; 2] {
    let mut ramps: [Vec<(f64, f64, f64)>; 2] = Default::default();
    if closed || !path.curbs || !path.curb_ramps || path.sidewalk <= 0.0 || path.verge > 0.0 {
        return ramps;
    }
    let half = streetscape::ramp_half();
    for stop in &cuts.laid.stops {
        let Some((at, _, wide)) = crosswalk_middle(path, open, stop) else {
            continue;
        };
        let Some(middle) = nearest_along(open, at) else {
            continue;
        };
        // Its level foot within the crosswalk, as near its middle as
        // leaves room for the flares on the curb there (a crosswalk just
        // past a corner has its middle closer to the corner's arc than a
        // flare is long).
        let reach = (wide - streetscape::RAMP_WIDTH / 2.0).max(0.0);
        for (side, ramps) in ramps.iter_mut().enumerate() {
            let placed = kept(length, &[&cuts.kerb[side], &drains[side]])
                .into_iter()
                .filter_map(|(from, to)| {
                    let (lo, hi) = (from + half + 1.0, to - half - 1.0);
                    let at = middle.clamp(lo.min(hi), hi);
                    // (One whose middle lies on a corner's arc gets its
                    // ramp there.)
                    let on = middle >= from && middle <= to;
                    (on && lo <= hi && (at - middle).abs() <= reach).then_some(at)
                })
                .min_by(|a, b| (a - middle).abs().total_cmp(&(b - middle).abs()));
            let Some(at) = placed else {
                continue;
            };
            let (a, b) = (at - half, at + half);
            if ramps.iter().all(|&(c, d, _)| b + 1.0 < c || a - 1.0 > d) {
                ramps.push((a, b, at));
            }
        }
    }
    ramps
}

/// How far along `line` (open, flat) the point of it nearest `at` is.
fn nearest_along(line: &[DVec3], at: DVec2) -> Option<f64> {
    let mut best: Option<(f64, f64)> = None;
    let mut walked = 0.0;
    for pair in line.windows(2) {
        let (a, b) = (
            DVec2::new(pair[0].x, pair[0].z),
            DVec2::new(pair[1].x, pair[1].z),
        );
        let length = a.distance(b);
        let t = if length > 0.0 {
            ((at - a).dot(b - a) / (length * length)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let off = at.distance(a.lerp(b, t));
        if best.is_none_or(|(_, o)| off < o) {
            best = Some((walked + length * t, off));
        }
        walked += length;
    }
    best.map(|(along, _)| along)
}

/// A curb ramp in `path`'s `side` curb (0 right, 1 left) between `from`
/// and `to` along `open`: the curb's face along there, the block on its
/// right, straight across it down to its crosswalk.
fn straight_ramp(
    path: &PathSettings,
    open: &[DVec3],
    side: usize,
    (from, to): (f64, f64),
    pieces: &mut Vec<Piece>,
) {
    let half = f64::from(path.width) / 2.0;
    let sign = if side == 0 { 1.0 } else { -1.0 };
    let run = cut(open, from, to);
    let mut walked = 0.0;
    let mut face = Vec::with_capacity(run.len());
    for (i, &p) in run.iter().enumerate() {
        if i > 0 {
            walked += flat(run[i - 1], p);
        }
        let way = streetscape::at_along(&run, walked).1;
        face.push(p + streetscape::right_of(way) * (half * sign));
    }
    if side == 1 {
        face.reverse();
    }
    let length: f64 = face.windows(2).map(|p| flat(p[0], p[1])).sum();
    if length <= 0.0 {
        return;
    }
    let top = f64::from(SURFACE_RISE);
    let curb = curb_profile(path, 0.0, f64::from(GUTTER).min(half));
    let Some(ramp) = streetscape::ramp_filling(length) else {
        return;
    };
    streetscape::corner_ramp(
        &face,
        &ramp,
        &curb,
        top - f64::from(GUTTER_FALL),
        top + f64::from(path.curb_height),
        f64::from(path.sidewalk),
        -BURY,
        pieces,
        |name| solid_piece(path, name),
    );
}

/// Where the middle of the crosswalk painted where the road of `stop`
/// (`path`, along `line`, open) comes into its crossing crosses the road's
/// line, the way out there and half its width along the road; `None`
/// without one.
fn crosswalk_middle(
    path: &PathSettings,
    line: &[DVec3],
    stop: &junctions::ArmStop,
) -> Option<(DVec2, DVec2, f64)> {
    if path.surface == Surface::None {
        return None;
    }
    let path = &stop.settings(path);
    if stop.paint == junctions::StopKind::None && !path.crosswalks {
        return None;
    }
    let usable = f64::from(path.width) / 2.0 - if path.curbs { f64::from(GUTTER) } else { 0.0 };
    let roundabout = stop.paint == junctions::StopKind::GiveWay;
    let (near, far) = junctions::crosswalk_reach(path, roundabout)?;
    let (at, out) = arm_frame(line, stop)((near + far) / 2.0);
    (usable > STRIPE).then_some((at, out, (far - near) / 2.0))
}

/// How far along `points` (flat) it first crosses the line through `at`
/// square to `out`, if it does.
fn meets(points: &[DVec2], at: DVec2, out: DVec2) -> Option<f64> {
    let mut walked = 0.0;
    for pair in points.windows(2) {
        let (a, b) = ((pair[0] - at).dot(out), (pair[1] - at).dot(out));
        let length = pair[0].distance(pair[1]);
        if (a <= 0.0) != (b <= 0.0) {
            return Some(walked + length * a / (a - b));
        }
        walked += length;
    }
    None
}

/// Where the road of `stop` (along `line`, open) is `reach` units out of
/// its crossing, and the way out there: its own line, so what's painted
/// across it (a stop line, a crosswalk's bars) lies square across it and
/// follows it round a bend. Past the line's end, straight on from it.
fn arm_frame<'a>(
    line: &'a [DVec3],
    stop: &'a junctions::ArmStop,
) -> impl Fn(f64) -> (DVec2, DVec2) + 'a {
    let sign = if stop.forward { 1.0 } else { -1.0 };
    move |reach: f64| {
        let along = stop.along + sign * reach;
        let length: f64 = line.windows(2).map(|pair| flat(pair[0], pair[1])).sum();
        match plan_along(line, along.clamp(0.0, length)) {
            Some((point, way)) if way != DVec2::ZERO => {
                let out = way * sign;
                // Past an end, on along its last way.
                let over = (along - along.clamp(0.0, length)).abs();
                (point + out * over, out)
            }
            _ => (stop.point + stop.out * reach, stop.out),
        }
    }
}

/// The crossing's core: its `outline` filled a little under the roads'
/// surfaces (laid by the biggest road there, `path`), so no gap between
/// its arms shows the ground. Its corners are a couple of units apart, each
/// under the lowest of the `roads`' surfaces there, and it leaves out what
/// lies wholly on one of their surfaces, which would only flicker with it.
fn core_pieces(
    path: &PathSettings,
    outline: &[DVec2],
    roads: &[CoreRoad],
    pieces: &mut Vec<Piece>,
) {
    let height = |at: DVec2| -> f64 {
        roads
            .iter()
            .filter_map(|road| road.height(at))
            .fold(f64::MAX, f64::min)
    };
    let indexes: Vec<LineIndex> = roads
        .iter()
        .map(|road| LineIndex::new(&road.wide))
        .collect();
    let flat: Vec<glam::Vec2> = outline.iter().map(|p| p.as_vec2()).collect();
    let mut work: Vec<[DVec2; 3]> = crate::building::triangulate(&flat)
        .into_iter()
        .map(|t| t.map(|p| p.as_dvec2()))
        .collect();
    let mut body = Body::default();
    let ground = |q: DVec3| [(q.x / TILE) as f32, (q.z / TILE) as f32];
    while let Some(t) = work.pop() {
        let k = (0..3)
            .max_by(|&a, &b| {
                t[a].distance(t[(a + 1) % 3])
                    .total_cmp(&t[b].distance(t[(b + 1) % 3]))
            })
            .unwrap_or(0);
        let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
        if a.distance(b) > CORE_STEP {
            let m = (a + b) / 2.0;
            work.push([a, m, c]);
            work.push([m, b, c]);
            continue;
        }
        if roads
            .iter()
            .zip(&indexes)
            .any(|(road, index)| t.iter().all(|&p| road.covers(index, p)))
        {
            continue;
        }
        let face = t.map(|p| {
            let y = height(p);
            let y = if y == f64::MAX { 0.0 } else { y };
            DVec3::new(p.x, y + f64::from(SURFACE_RISE) - CORE_SINK, p.y)
        });
        triangle(&mut body, face, up(face), ground);
    }
    if !body.indices.is_empty() {
        put(pieces, "CrossingFill", body, || {
            solid_piece(path, "CrossingFill")
        });
    }
}

/// A road through a crossing, as its core needs it.
struct CoreRoad {
    line: Vec<Vec3>,
    /// The same line, for a [`LineIndex`] to find how far along it a
    /// point is.
    wide: Vec<DVec3>,
    half: f64,
    /// How far out its surface reaches: its edge, or its gutter's lip.
    edge: f64,
    /// Its surface's stretches cut away at the crossing (`from`, `to`).
    cut: Vec<(f64, f64)>,
    bend: Option<Bend>,
}

impl CoreRoad {
    /// Units in from a road's surface edges and ends the core still lies.
    const INSIDE: f64 = 0.4;

    fn of(world: &World, id: InstanceId, cut: &[(f64, f64)]) -> Option<CoreRoad> {
        let line = road_line(world, id, SPACING)?;
        let settings = world.get(id).and_then(PathSettings::of)?;
        let half = f64::from(settings.width) / 2.0;
        // Its surface stops at the gutter's lip.
        let gutter = if settings.curbs {
            f64::from(GUTTER).min(half)
        } else {
            0.0
        };
        let wide: Vec<DVec3> = line.iter().map(|p| p.as_dvec3()).collect();
        let (_, meetings) = layout_of(world, id);
        let bend = (!meetings.is_empty()).then(|| Bend::new(world, id, &wide, &meetings));
        Some(CoreRoad {
            line,
            wide,
            half,
            edge: half - gutter,
            cut: cut.to_vec(),
            bend,
        })
    }

    /// Its surface's height at `at` (X, Z) under its crown: its line's,
    /// bent into the bigger roads it comes out of. The bend counts over its
    /// own surface and fades out past it (else it would lean on without
    /// end).
    fn height(&self, at: DVec2) -> Option<f64> {
        let at = at.as_vec2();
        let (gap, y, ..) = crate::elevation::nearest_on(&self.line, at)?;
        let past = ((f64::from(gap) - self.half - 0.5) / 3.0).clamp(0.0, 1.0);
        let left = 1.0 - past * past * (3.0 - 2.0 * past);
        let rise = match &self.bend {
            Some(bend) if left > 0.0 => f64::from(bend.rise(at)) * left,
            _ => 0.0,
        };
        Some(f64::from(y) + rise)
    }

    /// Whether its surface lies over `at` (X, Z), well in from its edges
    /// and ends and off the stretches cut away (`index`: its line's).
    fn covers(&self, index: &LineIndex, at: DVec2) -> bool {
        let along = index.along(at);
        let inside = Self::INSIDE;
        if along < inside || along > index.length() - inside {
            return false;
        }
        if self
            .cut
            .iter()
            .any(|&(from, to)| along > from - inside && along < to + inside)
        {
            return false;
        }
        let (point, _) = index.point(along);
        point.distance(at) < self.edge - inside
    }
}

/// Units apart a crossing core's corners are at most.
const CORE_STEP: f64 = 2.0;
/// Units a crossing's core lies under the roads' surfaces: under a
/// curb's gutter pan too, which falls [`GUTTER_FALL`] below the surface
/// at the curb's face. At 0.08 the core stood over the pan's foot along
/// the curb round a corner, a dark strip there (2026-12-30).
const CORE_SINK: f64 = GUTTER_FALL as f64 + 0.02;

/// The line a road has where it comes up to a junction.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StopPaint {
    /// A solid stop line, painted where the road has a centre line.
    Stop,
    /// Coming into a roundabout: two rows of dashes, painted on any road
    /// wide enough.
    GiveWay,
    /// At a junction controlled by YIELD signs: the same dashes, where
    /// the stop line would stand.
    Yield,
    /// No line: only the crosswalk, where the road has the way.
    Crosswalk,
}

/// Where `path` comes up to a junction at `point`, leaving it the way
/// `out`: a stop line (or a roundabout's give-way line, as `line` says)
/// across the lanes coming in (on the left of the way out, right-hand
/// traffic) and, with `Crosswalks`, a zebra crossing between it and the
/// junction, both `clear` units further out than usual. `height(reach)`
/// is the road's height `reach` units out.
fn give_way(
    path: &PathSettings,
    frame: &dyn Fn(f64) -> (DVec2, DVec2),
    clear: f64,
    height: impl Fn(f64) -> f64,
    line: StopPaint,
    pieces: &mut Vec<Piece>,
) -> Result<(), String> {
    let top = f64::from(SURFACE_RISE);
    let usable = f64::from(path.width) / 2.0 - if path.curbs { f64::from(GUTTER) } else { 0.0 };
    let paint = |from: f64, to: f64| rectangle(from, to, top - 0.05, top + LINE_RISE);
    let painted = path.stop_lines
        && match line {
            StopPaint::Stop => path.center_line != Line::None,
            StopPaint::GiveWay | StopPaint::Yield => true,
            StopPaint::Crosswalk => false,
        };
    let roundabout = line == StopPaint::GiveWay;
    if painted && let Some((reach, ends)) = stop_ends(path, frame, clear, roundabout) {
        let strokes = match line {
            StopPaint::Stop | StopPaint::Crosswalk => vec![(reach, ends, STOP_WIDTH)],
            StopPaint::GiveWay | StopPaint::Yield => give_way_dashes(ends, frame(reach).1, reach),
        };
        for (reach, ends, depth) in strokes {
            let part = profile::sweep(
                &paint(-depth / 2.0, depth / 2.0),
                &level(&ends, height(reach)),
                &Sweep::default(),
            )?;
            put(pieces, "WhiteLines", part, || {
                paint_piece("WhiteLines", WHITE_PAINT)
            });
        }
    }
    if let Some((near, far)) = junctions::crosswalk_reach(path, roundabout)
        && usable > STRIPE
    {
        let count = ((2.0 * usable + STRIPE) / (2.0 * STRIPE)).floor().max(1.0) as usize;
        let total = (2 * count - 1) as f64 * STRIPE;
        let (near, far) = (clear + near, clear + far);
        // Each bar along the road's own line, with a corner every
        // `BAR_STEP` or less, so it rides the surface's crown (which rises
        // from a bigger road's edge, and with only its ends the bar sank
        // into it between them) and follows a bend.
        let steps = ((far - near) / BAR_STEP).ceil().max(1.0) as usize;
        let reaches: Vec<f64> = (0..=steps)
            .map(|i| near + (far - near) * i as f64 / steps as f64)
            .collect();
        for k in 0..count {
            let middle = -total / 2.0 + STRIPE / 2.0 + 2.0 * STRIPE * k as f64;
            let along: Vec<DVec3> = reaches
                .iter()
                .map(|&reach| {
                    let (at, out) = frame(reach);
                    let p = at + right(out) * middle;
                    DVec3::new(p.x, height(reach), p.y)
                })
                .collect();
            let part = profile::sweep(
                &paint(-STRIPE / 2.0, STRIPE / 2.0),
                &along,
                &Sweep::default(),
            )?;
            put(pieces, "Crosswalks", part, || {
                paint_piece("Crosswalks", WHITE_PAINT)
            });
        }
    }
    Ok(())
}

/// Units at most between a crosswalk bar's corners along it (about 35 cm).
const BAR_STEP: f64 = 1.0;

/// A give-way line where a road comes into a roundabout: two rows of
/// dashes, each dash about 60 cm across the lanes and 20 cm deep, 30 cm
/// apart (`GIVE_WAY_GAP`, both between dashes and between rows).
const GIVE_WAY_DASH: f64 = 1.7;
const GIVE_WAY_DEPTH: f64 = 0.57;
const GIVE_WAY_GAP: f64 = 0.85;

/// A roundabout's give-way line across the lanes from `ends[0]` to
/// `ends[1]`, `reach` units out of the junction the way `out`: each dash's
/// reach, ends and depth, in two rows, the second further out. The dashes
/// are spread so the first and last sit at the line's ends.
fn give_way_dashes(ends: [DVec2; 2], out: DVec2, reach: f64) -> Vec<(f64, [DVec2; 2], f64)> {
    let length = ends[0].distance(ends[1]);
    let way = (ends[1] - ends[0]).normalize_or_zero();
    let pitch = GIVE_WAY_DASH + GIVE_WAY_GAP;
    let count = (((length + GIVE_WAY_GAP) / pitch).round() as usize).max(1);
    // The dash stretched or shrunk a little so whole dashes fill the line.
    let dash = ((length + GIVE_WAY_GAP) / count as f64 - GIVE_WAY_GAP).max(0.1);
    let mut strokes = Vec::with_capacity(2 * count);
    for row in 0..2 {
        let back = row as f64 * (GIVE_WAY_DEPTH + GIVE_WAY_GAP);
        for k in 0..count {
            let from = ends[0] + way * (k as f64 * (dash + GIVE_WAY_GAP)) + out * back;
            strokes.push((reach + back, [from, from + way * dash], GIVE_WAY_DEPTH));
        }
    }
    strokes
}

/// Where `path` (open `line`, cut by `cuts`) lays its stop lines, as
/// [`give_way`] lays them, for the wear under the cars that wait there:
/// each one's point on the road's line (not its paint's middle, as
/// [`stop_lines`] gives it) and the way out of the crossing, sloping with
/// the road. None without a centre line or room for one.
pub(crate) fn stop_points(path: &PathSettings, line: &[DVec3], cuts: &Cuts) -> Vec<(Vec3, Vec3)> {
    let usable = f64::from(path.width) / 2.0 - if path.curbs { f64::from(GUTTER) } else { 0.0 };
    if path.surface == Surface::None || path.center_line == Line::None || usable <= 1.0 {
        return Vec::new();
    }
    cuts.laid
        .stops
        .iter()
        // Where a line is painted (not where the road has the way and only
        // its crosswalks are: nobody waits there).
        .filter(|stop| match stop.paint {
            junctions::StopKind::GiveWay | junctions::StopKind::Yield => true,
            junctions::StopKind::Stop => stop.gives_way || stop.stop_line == Some(true),
            junctions::StopKind::None => false,
        })
        .map(|stop| {
            let reach = junctions::stop_distance(&stop.settings(path));
            let sign = if stop.forward { 1.0 } else { -1.0 };
            let height = |reach: f64| height_along(line, stop.along + sign * reach);
            let at = stop.point + stop.out * reach;
            let y = height(reach);
            let rise = height(reach + 1.0) - y;
            (
                Vec3::new(at.x as f32, y as f32, at.y as f32),
                Vec3::new(stop.out.x as f32, rise as f32, stop.out.y as f32).normalize_or(Vec3::Z),
            )
        })
        .collect()
}

/// Where `line` (open) is `along` units along it seen from above, and its
/// way there.
pub(crate) fn plan_along(line: &[DVec3], along: f64) -> Option<(DVec2, DVec2)> {
    let mut walked = 0.0;
    for pair in line.windows(2) {
        let length = flat(pair[0], pair[1]);
        if walked + length >= along && length > 0.0 {
            let t = ((along - walked) / length).clamp(0.0, 1.0);
            let (a, b) = (
                DVec2::new(pair[0].x, pair[0].z),
                DVec2::new(pair[1].x, pair[1].z),
            );
            return Some((a.lerp(b, t), (b - a) / length));
        }
        walked += length;
    }
    None
}

/// Where the two roads' surfaces' edges meet at `corner`: its point moved
/// `gutter` into each road (the gutters run round the arc).
fn surface_corner(out: DVec2, side: f64, corner: &junctions::Corner, gutter: f64) -> DVec2 {
    if gutter <= 0.0 {
        return corner.point;
    }
    let along_minor = (corner.minor_tangent - corner.point).normalize_or_zero();
    let along_major = (corner.major_tangent - corner.point).normalize_or_zero();
    // Out of each road at the corner: the minor road's side, and away
    // from the major road (the way the minor road goes out of it).
    let out_of_minor = right(out) * side;
    let mut out_of_major = right(along_major);
    if out_of_major.dot(along_minor) < 0.0 {
        out_of_major = -out_of_major;
    }
    // corner + u·along_minor + v·along_major, `gutter` in from both edges.
    let (a, b) = (along_minor, along_major);
    let m = [
        [a.dot(out_of_minor), b.dot(out_of_minor)],
        [a.dot(out_of_major), b.dot(out_of_major)],
    ];
    let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    if det.abs() < 1e-9 {
        return corner.point;
    }
    let u = (-gutter * m[1][1] + gutter * m[0][1]) / det;
    let v = (-gutter * m[0][0] + gutter * m[1][0]) / det;
    corner.point + a * u + b * v
}

/// Adds triangle `p` to `body` facing `normal`.
fn triangle(body: &mut Body, p: [DVec3; 3], normal: DVec3, uv: impl Fn(DVec3) -> [f32; 2]) {
    let facing = (p[1] - p[0]).cross(p[2] - p[0]).dot(normal) >= 0.0;
    let p = if facing { p } else { [p[0], p[2], p[1]] };
    let base = body.positions.len() as u32;
    for q in p {
        body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        body.uvs.push(uv(q));
    }
    body.indices.extend([base, base + 1, base + 2]);
}

/// Units deep each strip of a junction corner's surface is, out from where
/// the two roads' edges meet ([`corner_fill`]).
const CORNER_STRIP: f64 = 1.0;

/// The upward normal of a triangle's corners, whichever way round they are.
fn up(corners: [DVec3; 3]) -> DVec3 {
    let normal = (corners[1] - corners[0])
        .cross(corners[2] - corners[0])
        .normalize_or(DVec3::Y);
    if normal.y < 0.0 { -normal } else { normal }
}

/// A road's surface edge by a corner: `curb`, the points of its curb's
/// face from the arc's end (`tangent`, the surface's edge there at
/// `start`) back towards the other road, each moved `gutter` in (the way
/// `start` is from `tangent`), square to the edge there. Starts with
/// `start`.
fn surface_edge(curb: &[DVec2], tangent: DVec2, start: DVec2, gutter: f64) -> Vec<DVec2> {
    let inset = start - tangent;
    let mut was = tangent;
    let mut edge = vec![start];
    for &p in curb {
        let mut across = right(p - was).normalize_or_zero();
        if across.dot(inset) < 0.0 {
            across = -across;
        }
        was = p;
        edge.push(p + across * gutter);
    }
    edge
}

/// The inner edge of the gutter pan the curb round `laid`'s corner lays,
/// `gutter` out from its face, from the smaller road's end of the arc to
/// the bigger one's: the curb's line (the arc, with its runs on past each
/// end) moved out square to each stretch and mitred at each point, as it's
/// swept, and at an end of it, out along the arc's radius (the curb's end
/// there is cut square to the circle). Laid on the arc's own
/// `Corner::arc` at the pan's radius, its points fell between the curb's
/// and left slivers of seam between the corner's surface and the pan.
fn pan_edge(laid: &junctions::LaidCorner, gutter: f64) -> Vec<DVec2> {
    let corner = &laid.corner;
    let arc = corner.arc(0.0, 1.0);
    let before: Vec<DVec2> = laid.straights[0].iter().rev().copied().collect();
    let line: Vec<DVec2> = before
        .iter()
        .copied()
        .chain(arc.iter().copied())
        .chain(laid.straights[1].iter().copied())
        .collect();
    // Out of stretch `s`, away from the arc's middle.
    let out = |s: usize| {
        let (a, b) = (line[s], line[s + 1]);
        let n = right(b - a).normalize_or_zero();
        if n.dot((a + b) / 2.0 - corner.center) < 0.0 {
            -n
        } else {
            n
        }
    };
    let last = line.len() - 1;
    (before.len()..before.len() + arc.len())
        .map(|k| {
            let p = line[k];
            if k == 0 || k == last {
                let n = out(if k == 0 { 0 } else { last - 1 });
                let radial = (p - corner.center).normalize_or_zero();
                let lean = radial.dot(n);
                return if lean > 0.5 {
                    p + radial * gutter / lean
                } else {
                    p + n * gutter
                };
            }
            let (n0, n1) = (out(k - 1), out(k));
            let mitre = (n0 + n1).normalize_or_zero();
            let lean = mitre.dot(n0);
            if lean > 0.1 {
                p + mitre * gutter / lean
            } else {
                p + n0 * gutter
            }
        })
        .collect()
}

/// Where the edges `a` and `b` first cross (going out from their
/// starts), and how many of each one's points come before it.
fn edges_meet(a: &[DVec2], b: &[DVec2]) -> Option<(DVec2, usize, usize)> {
    for (i, p) in a.windows(2).enumerate() {
        for (j, q) in b.windows(2).enumerate() {
            let (r, s) = (p[1] - p[0], q[1] - q[0]);
            let det = r.perp_dot(s);
            if det.abs() < 1e-12 {
                continue;
            }
            let t = (q[0] - p[0]).perp_dot(s) / det;
            let u = (q[0] - p[0]).perp_dot(r) / det;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                return Some((p[0] + r * t, i + 1, j + 1));
            }
        }
    }
    None
}

/// A fan from `inner` (where the two roads' surfaces' edges meet) across
/// to `edge` (along one road's surface edge, round the arc and back along
/// the other's), its top at `top` (the height at a point, X and Z), with
/// a skirt down to `bottom` round the arc (`edge`'s stretches `skirt`);
/// each wedge collides as its own piece.
fn corner_fill(
    inner: DVec2,
    edge: &[DVec2],
    skirt: std::ops::Range<usize>,
    top: impl Fn(DVec2) -> f64,
    bottom: impl Fn(DVec2) -> f64,
) -> Body {
    let mut body = Body::default();
    let at = |p: DVec2, y: &dyn Fn(DVec2) -> f64| DVec3::new(p.x, y(p), p.y);
    let ground = |q: DVec3| [(q.x / TILE) as f32, (q.z / TILE) as f32];
    for (i, pair) in edge.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        // In strips about a unit deep out from `inner`, so its top follows
        // `top` where that bends (a long wedge laid flat between its
        // corners stood up to 0.15 under the ground Apply bent to the
        // roads' slope beside it).
        let reach = inner.distance(a).max(inner.distance(b));
        let strips = (reach / CORNER_STRIP).ceil().max(1.0) as usize;
        let along = |p: DVec2, k: usize| inner + (p - inner) * (k as f64 / strips as f64);
        for k in 1..=strips {
            let (a0, b0, a1, b1) = (along(a, k - 1), along(b, k - 1), along(a, k), along(b, k));
            let mut faces = vec![[at(a0, &top), at(a1, &top), at(b1, &top)]];
            if k > 1 {
                faces.push([at(a0, &top), at(b1, &top), at(b0, &top)]);
            }
            for face in faces {
                triangle(&mut body, face, up(face), ground);
            }
        }
        // The skirt under the arc's edge, facing away from `inner`.
        if skirt.contains(&i) {
            let mut out = right(b - a).normalize_or_zero();
            if out.dot((a + b) / 2.0 - inner) < 0.0 {
                out = -out;
            }
            let normal = DVec3::new(out.x, 0.0, out.y);
            let side = |q: DVec3| [(q.x + q.z) as f32 / TILE as f32, q.y as f32 / TILE as f32];
            triangle(
                &mut body,
                [at(a, &top), at(b, &top), at(b, &bottom)],
                normal,
                side,
            );
            triangle(
                &mut body,
                [at(a, &top), at(b, &bottom), at(a, &bottom)],
                normal,
                side,
            );
        }
        body.pieces.push(
            [inner, a, b]
                .into_iter()
                .flat_map(|p| {
                    let (t, d) = (at(p, &top), at(p, &bottom));
                    [
                        [t.x as f32, t.y as f32, t.z as f32],
                        [d.x as f32, d.y as f32, d.z as f32],
                    ]
                })
                .collect(),
        );
    }
    body
}

/// A TerrainPath's road: MeshParts named Surface, Curbs, Sidewalks,
/// CenterLine and WhiteLines (as it has them), anchored, along its line.
/// Where the road `id` meets other paved roads: what it leaves out, and
/// the mouths it gives way at ([`junctions::layout`]).
fn layout_of(world: &World, id: InstanceId) -> (Cuts, Vec<Meeting>) {
    let Some(me) = Paved::of(world, id, SPACING) else {
        return (Cuts::default(), Vec::new());
    };
    let all = Paved::all(world, SPACING);
    let mut lines = std::collections::HashMap::new();
    junctions::layout(&me, &all, |major, along| {
        let line = lines
            .entry(major.id)
            .or_insert_with(|| road_line(world, major.id, SPACING).unwrap_or_default());
        junctions::height_at(major, line, along)
    })
}

/// Where traffic on the road `id` stops at its junctions
/// ([`junctions::stop_lines`]): as its stop lines are painted, and where
/// they would be on a road without a centre line.
pub(crate) fn stop_lines(world: &World, id: InstanceId) -> Vec<StopLine> {
    let Some(path) = world.get(id).and_then(PathSettings::of) else {
        return Vec::new();
    };
    if matches!(path.surface, Surface::None | Surface::Track) {
        return Vec::new();
    }
    let Some((line, _)) = road_line_held(world, id, SPACING) else {
        return Vec::new();
    };
    let ring = crate::paths::spline_of(world, id)
        .and_then(|spline| world.get(spline))
        .is_some_and(|spline| spline.property("Closed") == Some(&Value::Bool(true)));
    // As `pieces` lays them: a ring as a line from its first point round
    // to it again.
    let mut open: Vec<DVec3> = line.into_iter().map(Vec3::as_dvec3).collect();
    if ring && let Some(&first) = open.first() {
        open.push(first);
    }
    if open.len() < 2 {
        return Vec::new();
    }
    let (cuts, _) = layout_of(world, id);
    let mut stops = Vec::new();
    for stop in &cuts.laid.stops {
        let path = stop.settings(&path);
        let sign = if stop.forward { 1.0 } else { -1.0 };
        let height = |reach: f64| height_along(&open, stop.along + sign * reach);
        let paint = match stop.paint {
            junctions::StopKind::GiveWay => Some(StopPaint::GiveWay),
            junctions::StopKind::Yield => Some(StopPaint::Yield),
            junctions::StopKind::Stop if stop.gives_way => Some(StopPaint::Stop),
            _ if path.crosswalks || stop.paint == junctions::StopKind::Stop => None,
            _ => continue,
        };
        stops.extend(stop_line(
            &path,
            &arm_frame(&open, stop),
            0.0,
            height,
            paint,
        ));
    }
    stops
}

/// The stop line `path` has where it comes up to a junction at `point`,
/// leaving it the way `out` ([`give_way`]), if its lanes are wide enough
/// for one: where it gives way, painted as `gives_way` says, or None
/// where it only stops for a crossing.
fn stop_line(
    path: &PathSettings,
    frame: &dyn Fn(f64) -> (DVec2, DVec2),
    clear: f64,
    height: impl Fn(f64) -> f64,
    gives_way: Option<StopPaint>,
) -> Option<StopLine> {
    let roundabout = gives_way == Some(StopPaint::GiveWay);
    let (reach, [a, b]) = stop_ends(path, frame, clear, roundabout)?;
    let out = frame(reach).1;
    let middle = (a + b) / 2.0;
    let y = height(reach) + f64::from(SURFACE_RISE) + LINE_RISE;
    Some(StopLine {
        middle: DVec3::new(middle.x, y, middle.y).as_vec3(),
        arriving: (-out).normalize_or_zero().as_vec2(),
        half_width: (a.distance(b) / 2.0) as f32,
        gives_way: gives_way.is_some(),
        roundabout,
    })
}

/// How far out from `point` the stop line of `path` (or its give-way
/// line, coming into a `roundabout`) stands coming up to a junction the
/// way `-out`, and its two ends: across the lanes coming in (on the left
/// of the way out, right-hand traffic). None where the lanes are too
/// narrow for one.
fn stop_ends(
    path: &PathSettings,
    frame: &dyn Fn(f64) -> (DVec2, DVec2),
    clear: f64,
    roundabout: bool,
) -> Option<(f64, [DVec2; 2])> {
    let usable = f64::from(path.width) / 2.0 - if path.curbs { f64::from(GUTTER) } else { 0.0 };
    if usable <= 1.0 {
        return None;
    }
    let reach = junctions::stop_reach(path, roundabout) + clear;
    // Square across the lane where it stands, not where the road left the
    // crossing (on a bend the two differ).
    let (at, out) = frame(reach);
    let across = right(out);
    Some((reach, [at - across * 0.2, at - across * (usable - 0.2)]))
}

pub(crate) fn make_road(world: &mut World, assets: &Assets, id: InstanceId) -> Outcome {
    let nothing = (Vec::new(), Vec::new(), None);
    let Some(instance) = world.get(id) else {
        return nothing;
    };
    let name = instance.name().to_owned();
    let Some(mut path) = PathSettings::of(instance) else {
        return nothing;
    };
    if !path.line_marks.is_empty() {
        path.points = lane_lines::point_fractions(world, id);
    }
    let mut props = road_props::PropSettings::of(instance).filter(|props| props.any());
    let structure = StructureSettings::of(instance).unwrap_or_default();
    let closed = crate::paths::spline_of(world, id)
        .and_then(|spline| world.get(spline))
        .is_some_and(|spline| spline.property("Closed") == Some(&Value::Bool(true)));
    let Some((line, held)) = road_line_held(world, id, SPACING) else {
        return nothing;
    };
    // Off the ground, what holds it up is laid even without a surface.
    let holds = structures::any(&structure, &held);
    // A painted path over a part, or off the terrain, lays its own ground.
    let strip = match crate::bare_paths::pieces(world, &path, &line) {
        Ok(strip) => strip,
        Err(why) => {
            return (
                Vec::new(),
                Vec::new(),
                Some(format!("The road of `{name}` can't be made: {why}.")),
            );
        }
    };
    let bare = !strip.is_empty();
    // Steps up a steep footpath.
    let steps = crate::hill_steps::pieces(
        &path,
        &line.iter().map(|p| p.as_dvec3()).collect::<Vec<_>>(),
    );
    let bare = bare || !steps.is_empty() || crate::path_edging::edged(&path);
    if !path.builds() && props.is_none() && path.wear <= 0.0 && !holds && !bare {
        return nothing;
    }
    if line.len() < 2 {
        return nothing;
    }
    // Saying so where its side runs out past the ground's edge.
    let edge_problem = crate::ground_edge::past_the_edge(world, &name, &path, &line, &held);
    let mut wear = wear_decals(&path, &line);
    let seed = wear_seed(&line).rotate_left(53);
    // An unpaved road carries its gravel onto the asphalt it runs onto.
    if path.surface == Surface::None && path.wear > 0.0 {
        let edges = onto_asphalt(world, &line);
        wear.extend(gravel_fans(
            &edges,
            path.width,
            path.wear,
            seed.rotate_left(7),
        ));
    }
    if !path.builds() && props.is_none() && !holds && !bare {
        // Only its wear (a worn trail).
        let results = wear
            .iter()
            .flat_map(|placed| add_wear(world, id, placed))
            .collect();
        return (results, Vec::new(), None);
    }
    let line: Vec<DVec3> = line.into_iter().map(Vec3::as_dvec3).collect();
    let under = holds.then(|| structures::ground_reader(world, &line));
    if let (Some(props), Some(ground)) = (&mut props, &under) {
        (props.wall_gaps, props.light_gaps) =
            structures::prop_gaps(&line, &held, ground, crate::elevation::Clearance::of(&path));
    }
    let (mut cuts, meetings) = layout_of(world, id);
    // Where it crosses tracks at the same level ([`crate::rail_crossings`]):
    // no surface, curbs, sidewalks or paint over the crossing's panels.
    let level_crossings = if path.surface == Surface::Track {
        Default::default()
    } else {
        let laid: Vec<Vec3> = line.iter().map(|p| p.as_vec3()).collect();
        let mut crossings = crate::rail_crossings::level_crossings(world, &path, &laid, |track| {
            road_line(world, track, SPACING)
        });
        if held.iter().any(|h| h.banked > 0.0) {
            // Off the terrain, or where Apply leaves the ground, its own
            // bank under it.
            let terrains = crate::paths::ground(world);
            crossings.bank = crate::rail_crossings::banks(&path, &laid, &held, &crossings, |i, at| {
                held[i].on_part || !path.flatten || crate::paths::ground_at(&terrains, at).is_none()
            });
        }
        crossings
    };
    cuts.surface.extend(&level_crossings.surface);
    for side in 0..2 {
        cuts.kerb[side].extend(&level_crossings.kerb[side]);
        cuts.edge[side].extend(&level_crossings.paint);
    }
    cuts.paint.extend(&level_crossings.paint);
    cuts.tracks.extend(&level_crossings.clear);
    let crossing_pieces = level_crossing_pieces(&path, &level_crossings);
    let mut copied = Vec::new();
    let open: Vec<DVec3> = line
        .iter()
        .chain(line.first().filter(|_| closed))
        .copied()
        .collect();
    wear.extend(stop_wear(&path, &open, &cuts, seed));
    wear.extend(turn_arrows(&path, &open, &cuts, seed.rotate_left(29)));
    let lights = props.as_ref().map_or_else(Default::default, |props| {
        light_alongs(
            &line,
            closed,
            &road_props::streetlights(&path, props, &line, closed, &cuts),
        )
    });
    let mut trees = Vec::new();
    // Storm drains, where the curbs make way for them. A ring cut by no
    // road is laid closed and has none.
    // Curb ramps at its crosswalks' ends on its straight curbs, and the
    // drains kept clear of them.
    let length: f64 = open.windows(2).map(|p| flat(p[0], p[1])).sum();
    let ramps = straight_ramps(
        &path,
        &open,
        length,
        closed && cuts.is_empty(),
        &cuts,
        &Default::default(),
    );
    let ramp_spans = ramps
        .clone()
        .map(|side| side.into_iter().map(|(a, b, _)| (a, b)).collect());
    let drains = storm_drains::places_clear_of(
        &path,
        &open,
        closed && cuts.is_empty(),
        &cuts,
        &held,
        &ramp_spans,
    );
    let drain_spans = storm_drains::spans(&drains);
    // Where tracks cross it at the same level ([`crate::rail_crossings`]).
    let crossed = if path.surface == Surface::Track {
        let laid: Vec<Vec3> = open.iter().map(|p| p.as_vec3()).collect();
        let mut crossed = crate::rail_crossings::crossed(world, id, &path, &laid, |other| {
            road_line(world, other, SPACING)
        });
        // Where its lines' trains cross over between its tracks.
        if let Some(on) = crate::transit::crossovers(world).get(&id) {
            let length: f64 = open.windows(2).map(|p| flat(p[0], p[1])).sum();
            crate::rail::crossovers::make_way(&mut crossed, &path, length, closed, on);
        }
        crossed
    } else {
        Default::default()
    };
    // A crossover on a banked curve is laid, and said.
    let off_level = crate::rail::crossovers::off_level(&path, &open, &crossed);
    let made = pieces(
        &path,
        &line,
        closed,
        &cuts,
        &crossed,
        &meetings,
        &lights,
        &drain_spans,
        &ramps,
        &mut trees,
    )
    .and_then(
        |mut pieces| {
            pieces.extend(strip);
            pieces.extend(steps);
            pieces.extend(crate::path_edging::pieces(&path, &open, &cuts)?);
            for (name, piece) in crossing_pieces {
                put(&mut pieces, name, piece.body.clone(), || piece);
            }
            if let Some(props) = &props {
                let ground = road_props::ground_reader(world);
                pieces.extend(road_props::pieces(
                    &path, props, &line, closed, &cuts, ground,
                )?);
                copied.extend(road_props::own_copies(&path, props, &line, closed, &cuts));
            }
            // As laid: a ring as a line from its first point round to it again.
            let mut round = line.clone();
            if closed && let Some(&first) = round.first() {
                round.push(first);
            }
            pieces.extend(crate::manholes::pieces(&path, &round, closed, &cuts, &held));
            pieces.extend(storm_drains::pieces(&path, &open, &drains));
            if path.surface != Surface::None {
                for core in &cuts.laid.cores {
                    let roads: Vec<CoreRoad> = core
                        .roads
                        .iter()
                        .filter_map(|(road, cut)| CoreRoad::of(world, *road, cut))
                        .collect();
                    core_pieces(&path, &core.outline, &roads, &mut pieces);
                }
            }
            if let Some(ground) = &under {
                pieces.extend(structures::pieces(
                    &path,
                    &structure,
                    props.as_ref(),
                    &line,
                    &held,
                    ground,
                    &road_props::cell_top_reader(world),
                    &road_props::hole_cell_reader(world),
                    &structures::roads_below(world, id, &line),
                    &mut copied,
                )?);
            }
            Ok(pieces)
        },
    );
    let pieces = match made {
        Ok(pieces) => pieces,
        Err(why) => {
            return (
                Vec::new(),
                Vec::new(),
                Some(format!("The road of `{name}` can't be made: {why}.")),
            );
        }
    };
    let (mut results, mut models) = (Vec::new(), Vec::new());
    // Water runs off boards and drains through ballast.
    let marks = !matches!(path.surface, Surface::Planks | Surface::Track);
    let marks = marks.then(|| LineIndex::new(&line));
    let bigger = (!meetings.is_empty()).then(|| Bend::new(world, id, &line, &meetings));
    let crown = Crown::of(&path, &line, &cuts.under, &level_crossings.level);
    let all = pieces
        .into_iter()
        .flat_map(|piece| chunks(piece, &line))
        .map(|piece| (piece, Vec::new()))
        .chain(copied.into_iter().map(|c| (c.piece, c.lods)));
    for (mut piece, lods) in all {
        let mut look = material_look(piece.material, piece.color);
        look.retroreflection = piece.retroreflection;
        // A street kit's wires stay smooth far away.
        look.wire_radius = crate::street_kit::wires::radius_of(piece.name);
        // A milepost's faces show their plates' picture.
        road_props::dress(piece.name, &mut look);
        // Rust is matte; a wheel-polished rail top isn't.
        rail::dress(piece.name, &path, &mut look);
        // A level crossing's crossbuck reads RAILROAD CROSSING.
        crate::street_kit::railroad::dress(piece.name, &mut look);
        let colors = match &marks {
            Some(index) if matches!(piece.name, "Surface" | "Curbs") => {
                look.lowness_data = true;
                lowness_marks(&path, index, &piece.body.positions)
            }
            _ => Vec::new(),
        };
        // After the marks, which read how high each corner is over the
        // surface's edge.
        if let Some(crown) = &crown {
            crown.lay(piece.name, &mut piece.body);
        }
        // (Not a piece with its own simpler copies, which wouldn't follow.)
        if let Some(bend) = bigger.as_ref().filter(|_| lods.is_empty()) {
            bend.lay(&mut piece.body);
        }
        let mut primitive = Primitive::new(
            piece.body.positions,
            piece.body.normals,
            piece.body.uvs,
            piece.body.indices,
            look.clone(),
        );
        primitive.colors = colors;
        let made = if lods.is_empty() {
            Model::from_primitives_with_copies(vec![primitive], piece.body.pieces)
        } else {
            with_own_copies(primitive, piece.body.pieces, lods, look)
        };
        let model = match made {
            Ok(model) => model,
            Err(err) => {
                return (
                    results,
                    models,
                    Some(format!("The road of `{name}` can't be made: {err:?}.")),
                );
            }
        };
        let model_id = format!(
            ":runtime/road{}.glb",
            NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        let (center, size) = (Vec3::from(model.center), drawn_size(Vec3::from(model.size)));
        assets.insert(&model_id, model);
        let mut properties = vec![
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(model_id.clone())),
            ("Position", Value::Vector3(vector3(center))),
            ("Size", Value::Vector3(vector3(size))),
            ("Material", Value::Material(piece.material)),
            ("Color", Value::Color3(piece.color)),
            ("CanCollide", Value::Bool(piece.collides)),
            ("CastShadow", Value::Bool(piece.shadow)),
        ];
        // Walked on, never seen.
        if piece.name == crate::hill_steps::RAMP_NAME {
            properties.push(("Transparency", Value::Number(1.0)));
        }
        if !piece.variant.is_empty() {
            properties.push(("MaterialVariant", Value::String(piece.variant)));
        }
        results.extend(add_result(world, id, piece.name, properties));
        models.push(model_id);
    }
    results.extend(crate::crossing_gates::stand(
        world,
        assets,
        id,
        &level_crossings.signals,
        &mut models,
    ));
    if let Some(props) = &props {
        results.extend(road_props::add_lights(
            world, id, &path, props, &line, closed, &cuts,
        ));
    }
    crate::road_poles::stand(world, id, &path, props.as_ref(), &line, closed, &cuts);
    crate::road_lights::stand(world, id, &path, props.as_ref(), &line, closed, &cuts);
    // Its fence out at its right of way: a floor plan fence's pieces.
    let mut fence_problem = None;
    if let Some(props) = props.as_ref().filter(|p| p.fence != road_props::RoadsideFence::None) {
        let ground = road_props::ground_reader(world);
        let blocks = road_props::fence_blocks(&path, props, &line, closed, &cuts, &ground);
        let (parts, made, why) = crate::add_built_blocks(world, assets, id, blocks, true);
        // A Board fence's paint peels to wood, as a floor plan's does.
        if road_props::fence_painted_wood(props) {
            crate::under_paint_wood(world, &parts);
        }
        results.extend(parts);
        models.extend(made);
        fence_problem = why.map(|why| format!("The fence of `{name}` can't be made: {why}"));
    }
    results.extend(
        trees
            .iter()
            .filter_map(|spot| add_street_tree(world, id, path.street_tree, spot)),
    );
    if let Some(ground) = &under {
        results.extend(structures::add_lights(
            world, id, &path, &structure, &line, &held, ground,
        ));
    }
    results.extend(rail::add_station_lights(world, id, &path, &line, closed));
    results.extend(crate::junction_control::add(world, id, &path));
    results.extend(wear.iter().flat_map(|placed| add_wear(world, id, placed)));
    let problem = (!cuts.laid.problems.is_empty())
        .then(|| {
            format!(
                "The road of `{name}` meets others it can't round: {}.",
                cuts.laid.problems.join("; ")
            )
        })
        .into_iter()
        .chain(fence_problem)
        .chain(edge_problem)
        .chain(off_level.map(|metres| {
            format!(
                "A crossover on `{name}` is on a banked curve, so its rails cross the other track's {:.0} cm off level: straighten the track there, or move the station it turns back at.",
                metres * 100.0
            )
        }))
        .reduce(|a, b| format!("{a} {b}"));
    (results, models, problem)
}

/// A model of `primitive` drawn as `lods` far away (its maker's own
/// simpler copies, in the same place as it): fitted as a loaded model's
/// `_LOD1` and `_LOD2` copies are, with no simplifying, its triangles in
/// the order the maker laid them.
fn with_own_copies(
    primitive: Primitive,
    pieces: Vec<Vec<[f32; 3]>>,
    lods: Vec<Body>,
    look: axcenity_assets::ModelMaterial,
) -> Result<Model, axcenity_assets::ModelError> {
    let mut model = Model::from_primitives_in_order(vec![primitive], pieces)?;
    let (center, size) = (Vec3::from(model.center), Vec3::from(model.size));
    // A flat model keeps its flat side as it is.
    let flat = size.cmple(Vec3::splat(1e-6));
    let scale = Vec3::select(flat, Vec3::ONE, size.recip());
    let normal_scale = Vec3::select(flat, Vec3::ONE, size);
    for lod in lods {
        let positions = lod
            .positions
            .iter()
            .map(|p| ((Vec3::from(*p) - center) * scale).to_array())
            .collect();
        let normals = lod
            .normals
            .iter()
            .map(|n| {
                (Vec3::from(*n) * normal_scale)
                    .normalize_or_zero()
                    .to_array()
            })
            .collect();
        let copy = Primitive::new(positions, normals, lod.uvs, lod.indices, look.clone());
        if let Some(full) = model.primitives.first_mut() {
            full.lods.push(copy);
        }
    }
    Ok(model)
}

/// A StreetTree MeshPart of `kind` at `spot` under `generator`: the
/// engine's own tree (the editor writes its recipe and model into the
/// project), not colliding, as its trunk's collider does that.
fn add_street_tree(
    world: &mut World,
    generator: InstanceId,
    kind: strip_furniture::StreetTree,
    spot: &TreeSpot,
) -> Option<InstanceId> {
    let (mesh, middle, size, turn) = strip_furniture::tree_part(kind, spot)?;
    let vector = |v: DVec3| Value::Vector3(vector3(v.as_vec3()));
    add_instance(
        world,
        generator,
        ClassName::MeshPart,
        "StreetTree",
        vec![
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(mesh)),
            ("Position", vector(middle)),
            ("Size", vector(size)),
            ("Orientation", vector(DVec3::new(0.0, turn, 0.0))),
            ("CanCollide", Value::Bool(false)),
            ("CastShadow", Value::Bool(true)),
        ],
    )
}

/// How far along `line` (a ring's from its first point round) each street
/// light's foot in `lights` stands, by side: right first, then left.
fn light_alongs(line: &[DVec3], ring: bool, lights: &[road_props::StreetLight]) -> [Vec<f64>; 2] {
    let mut open = line.to_vec();
    if ring && let Some(&first) = line.first() {
        open.push(first);
    }
    let mut sides: [Vec<f64>; 2] = Default::default();
    for light in lights {
        let along = streetscape::along_nearest(&open, light.foot);
        let (at, way) = streetscape::at_along(&open, along);
        let side = usize::from((light.foot - at).dot(streetscape::right_of(way)) < 0.0);
        sides[side].push(along);
    }
    sides
}

/// Units along the road its pieces are cut at, at the least (about 22 m):
/// a road shorter than two is left whole. A model's far copies switch in
/// by how big its bounding ball looks, and a piece a whole road long
/// always looks near.
pub(crate) const CHUNK: f64 = 64.0;

fn seen_from_above(p: DVec3) -> DVec2 {
    DVec2::new(p.x, p.z)
}

/// Where water gathers on the road `path` at each of `positions` (world
/// units), for rain's puddles: red how low it lies ([`lowness`]), green how
/// worn it is by wheels, blue and alpha 0.
/// What bends a road where it comes out of bigger roads to their slope
/// ([`PavedBeside::grade`](crate::paths::PavedBeside::grade)): them, its
/// own line, and its mouths.
struct Bend {
    beside: crate::paths::PavedBeside,
    line: Vec<Vec3>,
    /// `line` in blocks, for its nearest point.
    blocks: crate::plan_index::LineBlocks,
    /// Each mouth's middle and how far from it the bending reaches.
    mouths: Vec<(Vec2, f32)>,
}

impl Bend {
    /// For the road `id` along `line`, coming out of bigger roads at
    /// `meetings`.
    fn new(world: &World, id: InstanceId, line: &[DVec3], meetings: &[Meeting]) -> Bend {
        let beside = junctions::paved_beside(world, id);
        let line: Vec<Vec3> = line.iter().map(|p| p.as_vec3()).collect();
        let mouths = meetings
            .iter()
            .map(|meeting| {
                // Past the bigger road's reach along its edge, with room
                // for a long corner and this road's width.
                let reach = meeting.major.span() + junctions::BLEND;
                (meeting.mouth.point.as_vec2(), reach * 3.0)
            })
            .collect();
        Bend {
            beside,
            blocks: crate::plan_index::LineBlocks::new(&line),
            line,
            mouths,
        }
    }

    /// Units to raise the road at `at` (X, Z).
    fn rise(&self, at: Vec2) -> f32 {
        if !self
            .mouths
            .iter()
            .any(|&(mouth, reach)| mouth.distance(at) < reach)
        {
            return 0.0;
        }
        let Some((_, y, segment, t)) = crate::plan_index::nearest_on(&self.line, &self.blocks, at)
        else {
            return 0.0;
        };
        let (a, b) = (
            self.line[segment],
            self.line[(segment + 1).min(self.line.len() - 1)],
        );
        let on_line = Vec2::new(a.x + (b.x - a.x) * t, a.z + (b.z - a.z) * t);
        self.beside.grade(at, on_line, y)
    }

    /// Bends `body`: its corners and its collision pieces' rise, and its
    /// upward faces tip with the slope.
    fn lay(&self, body: &mut Body) {
        const STEP: f32 = 0.25;
        // A corner shared by several faces, and the spots beside each read
        // for its slope, are worked out once.
        let mut seen: std::collections::HashMap<[u32; 2], f32> = Default::default();
        let mut rise = |at: Vec2| {
            *seen
                .entry([at.x.to_bits(), at.y.to_bits()])
                .or_insert_with(|| self.rise(at))
        };
        for (position, normal) in body.positions.iter_mut().zip(&mut body.normals) {
            let at = Vec2::new(position[0], position[2]);
            let here = rise(at);
            if here == 0.0 && rise(at + Vec2::X * STEP) == 0.0 {
                continue;
            }
            position[1] += here;
            if normal[1] > 0.5 {
                let slope = Vec2::new(
                    rise(at + Vec2::X * STEP) - rise(at - Vec2::X * STEP),
                    rise(at + Vec2::Y * STEP) - rise(at - Vec2::Y * STEP),
                ) / (2.0 * STEP);
                let n = Vec3::from(*normal) - Vec3::new(slope.x, 0.0, slope.y) * normal[1];
                *normal = n.normalize_or(Vec3::Y).to_array();
            }
        }
        for piece in &mut body.pieces {
            for corner in piece.iter_mut() {
                corner[1] += rise(Vec2::new(corner[0], corner[2]));
            }
        }
    }
}

fn lowness_marks(path: &PathSettings, index: &LineIndex, positions: &[[f32; 3]]) -> Vec<[f32; 4]> {
    positions
        .iter()
        .map(|&[x, y, z]| {
            let at = DVec2::new(f64::from(x), f64::from(z));
            let along = index.along(at);
            let (point, way) = index.point(along);
            let away = (at - point).dot(right(way)).abs();
            let above = f64::from(y) - index.height(along) - f64::from(SURFACE_RISE);
            let (low, worn) = lowness(path, away, above);
            [low as f32, worn as f32, 0.0, 0.0]
        })
        .collect()
}

/// Where `path`'s surface has a corner across its top, from its left edge
/// to its right (units right of its line, the edges left out): about every
/// [`MARK_STEP`], its crown on the line (an even number of steps), and with
/// a median the creases where its flat top meets each side's fall.
pub(crate) fn surface_breaks(path: &PathSettings) -> Vec<f64> {
    let half = f64::from(path.width) / 2.0;
    let gutter = if path.curbs {
        f64::from(GUTTER).min(half)
    } else {
        0.0
    };
    let edge = half - gutter;
    if edge <= 0.0 {
        return Vec::new();
    }
    let steps = ((2.0 * edge / MARK_STEP / 2.0).ceil().max(1.0) as usize) * 2;
    let mut breaks: Vec<f64> = (1..steps)
        .map(|k| -edge + 2.0 * edge * k as f64 / steps as f64)
        .collect();
    let flat = Crown::flat_top(path);
    if flat > 0.0 && flat < edge {
        breaks.retain(|x| (x.abs() - flat).abs() > 0.1);
        breaks.extend([-flat, flat]);
        breaks.sort_by(f64::total_cmp);
    }
    breaks
}

/// A road surface's camber: it falls `Camber` percent from its crown down
/// to each edge, which stays where it was (so curbs, gutters, sidewalks and
/// the ground Apply lays beside it don't move), so only the surface and
/// what lies on it (paint, manhole covers, a median barrier) rise, by as
/// much as it does under each of their corners. With a median the middle
/// is flat out to just inside the lines beside it. Where the road comes
/// into a bigger one it flattens over [`Crown::FADE`] units to that road's
/// surface edge, which is flat, so the two meet flush.
struct Crown<'a> {
    index: LineIndex<'a>,
    /// Its surface's half width: the gutter's lip, or its edge.
    edge: f64,
    /// Units across the flat top each side of a median.
    flat: f64,
    /// Rise a unit in from the edge.
    slope: f64,
    under: &'a [Paved],
    /// Where along it it's flat across: over level crossings' panels.
    level: &'a [(f64, f64)],
}

impl<'a> Crown<'a> {
    /// Units over which the crown flattens to a bigger road's edge (3.5 m).
    const FADE: f64 = 10.0;

    /// The paint, which is cut where the surface bends so it bends too.
    const PAINT: [&'static str; 5] = [
        "CenterLine",
        "WhiteLines",
        "Crosswalks",
        "BikeLanePaint",
        "BikeLaneMarks",
    ];

    /// The rest that lies on the surface and rises with it: manhole
    /// covers, storm drain grates (where they reach into the lane), and a
    /// median barrier on the flat top (the same pieces at
    /// the road's edges stand past it, where nothing rises).
    const ON_SURFACE: [&'static str; 15] = [
        "Surface",
        "Manholes",
        "ManholeTops",
        "ManholeSeams",
        "StormDrains",
        "StormDrainTops",
        "StormDrainThroats",
        "StormDrainJoints",
        "StormDrainDirt",
        "MedianBarrier",
        "ConcreteBarrierHoles",
        "ConcreteBarrierJoints",
        "ConcreteBarrierPins",
        "BarrierReflectorClips",
        "BarrierReflectors",
    ];

    /// The crown of `path` laid along `line`, or `None` without one.
    fn of(
        path: &PathSettings,
        line: &'a [DVec3],
        under: &'a [Paved],
        level: &'a [(f64, f64)],
    ) -> Option<Self> {
        if matches!(
            path.surface,
            Surface::None | Surface::Planks | Surface::Track
        ) || path.camber <= 0.0
        {
            return None;
        }
        let half = f64::from(path.width) / 2.0;
        let gutter = if path.curbs {
            f64::from(GUTTER).min(half)
        } else {
            0.0
        };
        let edge = half - gutter;
        (edge > 0.0).then(|| Crown {
            index: LineIndex::new(line),
            edge,
            flat: Self::flat_top(path).min(edge),
            slope: f64::from(path.camber) / 100.0,
            under,
            level,
        })
    }

    /// Units across the flat top each side of `path`'s line: just inside
    /// the lines beside a median, else none.
    fn flat_top(path: &PathSettings) -> f64 {
        if path.median {
            MEDIAN_LINE - LINE_WIDTH / 2.0 - 0.1
        } else {
            0.0
        }
    }

    /// How much of the crown is left at `at`: 1, but less within
    /// [`Self::FADE`] of the surface edge of a bigger road it comes into,
    /// or of a level crossing's panels, and none over them.
    fn left(&self, at: DVec2) -> f64 {
        let along = self.index.along(at);
        let level = self
            .level
            .iter()
            .map(|&(from, to)| (from - along).max(along - to).max(0.0))
            .fold(f64::MAX, f64::min);
        let out = self
            .under
            .iter()
            .filter_map(|major| {
                let near = major.near(at)?;
                let half = f64::from(major.settings.width) / 2.0;
                let gutter = if major.settings.curbs {
                    f64::from(GUTTER).min(half)
                } else {
                    0.0
                };
                near.beside.then_some(near.offset.abs() - (half - gutter))
            })
            .fold(f64::MAX, f64::min)
            .min(level);
        if out == f64::MAX {
            1.0
        } else {
            let t = (out / Self::FADE).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        }
    }

    /// The rise at `at` (seen from above), and the way the surface falls
    /// there (down the slope, seen from above, as long as the slope).
    fn rise(&self, at: DVec2) -> (f64, DVec2) {
        let along = self.index.along(at);
        let (point, way) = self.index.point(along);
        let side = right(way);
        let away = (at - point).dot(side);
        let reach = away.abs().max(self.flat);
        if reach >= self.edge {
            return (0.0, DVec2::ZERO);
        }
        let left = self.left(at);
        let fall = if away.abs() > self.flat {
            side * away.signum() * self.slope * left
        } else {
            DVec2::ZERO
        };
        (self.slope * (self.edge - reach) * left, fall)
    }

    /// Where the surface bends across (units right of the line): its crown,
    /// or the edges of a median's flat top. Between them it's flat across.
    fn creases(&self) -> Vec<f64> {
        if self.flat > 0.0 {
            vec![-self.flat, self.flat]
        } else {
            vec![0.0]
        }
    }

    /// Raises `body` (a piece named `name`) by the crown under each of its
    /// corners and its convex pieces' corners, and tips the normals of its
    /// faces that look up with the slope. Paint is first cut where the
    /// surface bends ([`Self::creases`]), so it bends there too and stays
    /// on it.
    fn lay(&self, name: &str, body: &mut Body) {
        if Self::PAINT.contains(&name) || lane_lines::OTHER_PAINT.contains(&name) {
            for x in self.creases() {
                self.cut_across(body, x);
            }
        } else if !Self::ON_SURFACE.contains(&name) {
            return;
        }
        // A corner shared by several faces is worked out once.
        let mut seen: std::collections::HashMap<[u32; 2], (f64, DVec2)> = Default::default();
        let mut flat_rise = |p: &[f32; 3]| {
            *seen
                .entry([p[0].to_bits(), p[2].to_bits()])
                .or_insert_with(|| self.rise(DVec2::new(f64::from(p[0]), f64::from(p[2]))))
        };
        for (p, n) in body.positions.iter_mut().zip(body.normals.iter_mut()) {
            let (rise, fall) = flat_rise(p);
            p[1] += rise as f32;
            if n[1] > 0.5 && fall != DVec2::ZERO {
                // Up, less the way the slope falls: square to the slope.
                let tipped = DVec3::new(
                    f64::from(n[0]) + fall.x * f64::from(n[1]),
                    f64::from(n[1]),
                    f64::from(n[2]) + fall.y * f64::from(n[1]),
                )
                .normalize();
                *n = [tipped.x as f32, tipped.y as f32, tipped.z as f32];
            }
        }
        for corner in body.pieces.iter_mut().flatten() {
            corner[1] += flat_rise(corner).0 as f32;
        }
    }

    /// Cuts `body`'s triangles that cross the line `x` units right of the
    /// road's line in two there.
    fn cut_across(&self, body: &mut Body, x: f64) {
        let away = |p: [f32; 3]| {
            let at = DVec2::new(f64::from(p[0]), f64::from(p[2]));
            let along = self.index.along(at);
            let (point, way) = self.index.point(along);
            (at - point).dot(right(way)) - x
        };
        let indices = std::mem::take(&mut body.indices);
        let mut kept = Vec::with_capacity(indices.len());
        for triangle in indices.chunks(3) {
            let triangle = [triangle[0], triangle[1], triangle[2]];
            let d = triangle.map(|i| away(body.positions[i as usize]));
            match split_triangle(body, triangle, d) {
                Some([one, other]) => {
                    kept.extend(one.into_iter().flatten());
                    kept.extend(other.into_iter().flatten());
                }
                None => kept.extend(triangle),
            }
        }
        body.indices = kept;
    }
}

/// How low a corner of `path`'s surface or curbs lies, `away` units from
/// its line and `above` over its surface's top there, and how worn by
/// wheels: 0 on the crown, rising gently out to the lanes' edges (0.15)
/// and on down the gutter pan to 1 at a curb's foot, about 0.3 in the
/// wheel paths; 0 on a curb's top. Without curbs the edges are 0.5.
pub(crate) fn lowness(path: &PathSettings, away: f64, above: f64) -> (f64, f64) {
    if above > 0.02 {
        return (0.0, 0.0);
    }
    let half = f64::from(path.width) / 2.0;
    let gutter = if path.curbs {
        f64::from(GUTTER).min(half)
    } else {
        0.0
    };
    let edge = half - gutter;
    let rise = if path.curbs { 0.15 } else { 0.5 };
    if path.curbs && away >= edge {
        // Down the gutter pan, from the lanes' edge to the curb's foot.
        let t = ((away - edge) / gutter.max(1e-6)).clamp(0.0, 1.0);
        return (rise + (1.0 - rise) * t, 0.0);
    }
    let base = rise * (away / edge.max(1e-6)).clamp(0.0, 1.0).powi(2);
    let inner = if path.median { MEDIAN_LINE } else { 0.0 };
    let lanes = f64::from(path.lanes_each_way.max(1));
    let lane = (edge - inner) / lanes;
    let mut worn: f64 = 0.0;
    if lane > 0.0 {
        let reach = WHEEL_PATH.min(lane * 0.3);
        for k in 0..path.lanes_each_way.max(1) {
            let middle = inner + lane * (f64::from(k) + 0.5);
            for wheel in [middle - reach, middle + reach] {
                worn = worn.max((-((away - wheel) / 0.7).powi(2)).exp());
            }
        }
    }
    (base.max(0.3 * worn), worn)
}

/// A road's line seen from above, with how far along it each point is,
/// and its segments sorted into squares of ground so the one nearest a
/// point is found by looking only round it.
struct LineIndex<'a> {
    line: &'a [DVec3],
    lengths: Vec<f64>,
    squares: std::collections::HashMap<(i64, i64), Vec<usize>>,
}

impl<'a> LineIndex<'a> {
    /// Units across each square.
    const SQUARE: f64 = 16.0;

    fn new(line: &'a [DVec3]) -> Self {
        let mut lengths = vec![0.0];
        for pair in line.windows(2) {
            lengths.push(lengths.last().unwrap() + flat(pair[0], pair[1]));
        }
        let mut squares: std::collections::HashMap<(i64, i64), Vec<usize>> =
            std::collections::HashMap::new();
        for (i, pair) in line.windows(2).enumerate() {
            let (a, b) = (seen_from_above(pair[0]), seen_from_above(pair[1]));
            let (low, high) = (a.min(b), a.max(b));
            let (x0, z0) = Self::square(low);
            let (x1, z1) = Self::square(high);
            for x in x0..=x1 {
                for z in z0..=z1 {
                    squares.entry((x, z)).or_default().push(i);
                }
            }
        }
        LineIndex {
            line,
            lengths,
            squares,
        }
    }

    fn square(at: DVec2) -> (i64, i64) {
        (
            (at.x / Self::SQUARE).floor() as i64,
            (at.y / Self::SQUARE).floor() as i64,
        )
    }

    fn length(&self) -> f64 {
        *self.lengths.last().unwrap()
    }

    /// How far along the line the point on it nearest `at` is: the
    /// squares round `at` are searched ring by ring out to the first with
    /// a segment in, and one ring more (a nearer segment can be in it).
    fn along(&self, at: DVec2) -> f64 {
        let (cx, cz) = Self::square(at);
        let mut best = (f64::MAX, 0.0);
        let mut found_at = None;
        for ring in 0_i64.. {
            if found_at.is_some_and(|found: i64| ring > found + 1) || ring > 1 << 16 {
                break;
            }
            for x in cx - ring..=cx + ring {
                for z in cz - ring..=cz + ring {
                    if (x - cx).abs() != ring && (z - cz).abs() != ring {
                        continue;
                    }
                    let Some(segments) = self.squares.get(&(x, z)) else {
                        continue;
                    };
                    for &i in segments {
                        let (a, b) = (
                            seen_from_above(self.line[i]),
                            seen_from_above(self.line[i + 1]),
                        );
                        let ab = b - a;
                        let t = ((at - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
                        let off = (a + ab * t).distance_squared(at);
                        if off < best.0 {
                            best = (off, self.lengths[i] + ab.length() * t);
                        }
                    }
                    found_at.get_or_insert(ring);
                }
            }
        }
        best.1
    }

    /// The line's height `along` it.
    fn height(&self, along: f64) -> f64 {
        let lengths = &self.lengths;
        let i = lengths
            .partition_point(|&l| l < along)
            .clamp(1, lengths.len() - 1);
        let span = (lengths[i] - lengths[i - 1]).max(1e-12);
        let t = ((along - lengths[i - 1]) / span).clamp(0.0, 1.0);
        self.line[i - 1].y + (self.line[i].y - self.line[i - 1].y) * t
    }

    /// Where along the line `along` is, and which way it runs there, seen
    /// from above.
    fn point(&self, along: f64) -> (DVec2, DVec2) {
        let lengths = &self.lengths;
        let i = lengths
            .windows(2)
            .position(|pair| along <= pair[1])
            .unwrap_or(lengths.len() - 2);
        let (a, b) = (
            seen_from_above(self.line[i]),
            seen_from_above(self.line[i + 1]),
        );
        let span = (lengths[i + 1] - lengths[i]).max(1e-12);
        let t = ((along - lengths[i]) / span).clamp(0.0, 1.0);
        (a + (b - a) * t, (b - a).normalize_or_zero())
    }
}

/// A body's vertex `a` to `b` of the way to `b`, added to it: corners
/// made on the same edge from either side are the same point, so cut
/// triangles meet with no crack.
fn between(body: &mut Body, a: u32, b: u32, d: [f64; 2]) -> u32 {
    let ((a, da), (b, db)) = if a < b {
        ((a, d[0]), (b, d[1]))
    } else {
        ((b, d[1]), (a, d[0]))
    };
    let t = (da / (da - db)) as f32;
    let mix = |x: [f32; 3], y: [f32; 3]| [0, 1, 2].map(|k| x[k] + (y[k] - x[k]) * t);
    let (a, b) = (a as usize, b as usize);
    let position = mix(body.positions[a], body.positions[b]);
    let normal = mix(body.normals[a], body.normals[b]);
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    let normal = normal.map(|n| n / length.max(1e-12));
    let (ua, ub) = (body.uvs[a], body.uvs[b]);
    let uv = [ua[0] + (ub[0] - ua[0]) * t, ua[1] + (ub[1] - ua[1]) * t];
    body.positions.push(position);
    body.normals.push(normal);
    body.uvs.push(uv);
    body.positions.len() as u32 - 1
}

/// `triangle`'s part on each side of the upright plane through `at` facing
/// `ahead` (behind it, then ahead of it), each as triangles, cut where it
/// crosses; `None` if it doesn't cross.
fn cut_triangle(
    body: &mut Body,
    triangle: [u32; 3],
    at: DVec2,
    ahead: DVec2,
) -> Option<[Vec<[u32; 3]>; 2]> {
    let side = |body: &Body, i: u32| {
        let p = body.positions[i as usize];
        (DVec2::new(f64::from(p[0]), f64::from(p[2])) - at).dot(ahead)
    };
    let d = triangle.map(|i| side(body, i));
    split_triangle(body, triangle, d)
}

/// `body` with what lies inside any of `under` (the bigger roads a smaller
/// one runs into, seen from above) cut away along the edge of each one's
/// surface: the smaller road's surface then ends flush with the bigger
/// one's, where until 2026-12-24 it sank 0.03 under it from where its
/// middle crossed the edge, leaving a step of up to 3 cm on the side of
/// an angled mouth that sank before it got there. Where the bigger road
/// has curbs, its edge is its gutter's (the curb and gutter are cut away
/// at the mouth, so the smaller road's surface fills that).
fn cut_away_under(body: &mut Body, under: &[Paved]) {
    // One bigger road at a time: where several meet, the most any of them
    // has a corner inside isn't straight across a triangle, and a cut
    // placed by it left slivers of the smaller road over the others.
    for major in under {
        cut_away_inside(body, major);
    }
}

/// Units long a smaller road's surface is cut into near a bigger road
/// before it's cut away under it.
const CUT_PIECE: f64 = 1.0;

/// [`cut_away_under`] for one bigger road, `major`.
fn cut_away_inside(body: &mut Body, major: &Paved) {
    const ON: f64 = 1e-3;
    let half = f64::from(major.settings.width) / 2.0;
    let gutter = if major.settings.curbs {
        f64::from(crate::paths::GUTTER).min(half)
    } else {
        0.0
    };
    let flat = |p: [f32; 3]| DVec2::new(f64::from(p[0]), f64::from(p[2]));
    // The bigger road's nearest point to each corner, worked out once (a
    // corner is read for each triangle it's in, and again as they're cut).
    let seen: std::cell::RefCell<std::collections::HashMap<[u32; 2], Option<junctions::Near>>> =
        Default::default();
    let near = |p: [f32; 3]| {
        *seen
            .borrow_mut()
            .entry([p[0].to_bits(), p[2].to_bits()])
            .or_insert_with(|| major.near(flat(p)))
    };
    // How far past either of its ends (square across its line) a point
    // is, below 0 between them; a ring has none.
    let past_end = |at: DVec2| -> f64 {
        if major.closed || major.plan.len() < 2 {
            return f64::MIN;
        }
        let n = major.plan.len();
        let first = (major.plan[1] - major.plan[0]).normalize_or_zero();
        let last = (major.plan[n - 1] - major.plan[n - 2]).normalize_or_zero();
        (major.plan[0] - at)
            .dot(first)
            .max((at - major.plan[n - 1]).dot(last))
    };
    // How far a point is inside the bigger road's surface edge, measured
    // from the side `towards` (1 or -1) its triangle comes in on, and from
    // its square ends. (Measured from either side, the distance folds over
    // at the bigger road's middle, and a cut placed between two corners on
    // either side of it would land short of the edge.)
    let inside = |p: [f32; 3], towards: f64| -> f64 {
        let Some(near) = near(p) else {
            return f64::MIN;
        };
        (half - gutter - near.offset * towards).min(-past_end(flat(p)))
    };
    // Which side of the bigger road a point is on.
    let side = |p: [f32; 3]| -> f64 {
        near(p).map_or(1.0, |near| if near.offset < 0.0 { -1.0 } else { 1.0 })
    };
    // A long triangle of a straight stretch can run right across the
    // bigger road, in at one side and out at the other, or round its end,
    // where how far inside it a point is doesn't change straight across
    // it: first cut each across its middle, then near it into pieces at
    // most `CUT_PIECE` long, so each is measured nearly straight across.
    // Only triangles that come near it can be cut (a road's surface may
    // run on for hundreds of units past it).
    let (lo, hi) = major.plan.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(lo, hi), &q| (lo.min(q), hi.max(q)),
    );
    let (lo, hi) = (lo - DVec2::splat(half + 1.0), hi + DVec2::splat(half + 1.0));
    let near_it = |body: &Body, t: [u32; 3]| {
        let ps = t.map(|i| flat(body.positions[i as usize]));
        let (a, b) = ps.iter().fold(
            (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
            |(a, b), &q| (a.min(q), b.max(q)),
        );
        a.x <= hi.x && lo.x <= b.x && a.y <= hi.y && lo.y <= b.y
    };
    let indices = std::mem::take(&mut body.indices);
    let mut split = Vec::with_capacity(indices.len());
    for triangle in indices.chunks(3) {
        let triangle = [triangle[0], triangle[1], triangle[2]];
        if !near_it(body, triangle) {
            split.extend(triangle);
            continue;
        }
        let d = triangle.map(|i| {
            near(body.positions[i as usize])
                .filter(|near| near.beside)
                .map(|near| near.offset)
        });
        let [Some(a), Some(b), Some(c)] = d else {
            split.extend(triangle);
            continue;
        };
        match split_triangle(body, triangle, [a, b, c]) {
            Some([one, other]) => split.extend(one.into_iter().chain(other).flatten()),
            None => split.extend(triangle),
        }
    }
    body.indices = split;
    let mut work: Vec<[u32; 3]> = std::mem::take(&mut body.indices)
        .chunks(3)
        .map(|t| [t[0], t[1], t[2]])
        .collect();
    let mut pieces = Vec::with_capacity(work.len());
    while let Some(t) = work.pop() {
        if !near_it(body, t) {
            pieces.push(t);
            continue;
        }
        // Its longest side, halved if too long.
        let length = |k: usize| {
            flat(body.positions[t[k] as usize])
                .distance(flat(body.positions[t[(k + 1) % 3] as usize]))
        };
        let k = (0..3)
            .max_by(|&a, &b| length(a).total_cmp(&length(b)))
            .unwrap_or(0);
        if length(k) <= CUT_PIECE {
            pieces.push(t);
            continue;
        }
        let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
        let m = between(body, a, b, [-1.0, 1.0]);
        work.push([a, m, c]);
        work.push([m, b, c]);
    }
    body.indices = pieces.into_iter().flatten().collect();
    let indices = std::mem::take(&mut body.indices);
    let mut kept = Vec::with_capacity(indices.len());
    for triangle in indices.chunks(3) {
        let triangle = [triangle[0], triangle[1], triangle[2]];
        if !near_it(body, triangle) {
            kept.extend(triangle);
            continue;
        }
        // Its corner farthest out says which side it comes in on.
        let unsigned = triangle.map(|i| {
            let p = body.positions[i as usize];
            inside(p, side(p))
        });
        let outermost = (0..3).fold(0, |best, k| {
            if unsigned[k] < unsigned[best] {
                k
            } else {
                best
            }
        });
        let towards = side(body.positions[triangle[outermost] as usize]);
        let d = triangle.map(|i| inside(body.positions[i as usize], towards));
        if d.iter().all(|&d| d <= ON) {
            kept.extend(triangle);
        } else if d.iter().all(|&d| d >= -ON) {
            continue;
        } else if let Some([outside, _]) = split_triangle(body, triangle, d) {
            kept.extend(outside.into_iter().flatten());
        }
    }
    // Only the corners still used, in their order.
    let mut new_index = vec![u32::MAX; body.positions.len()];
    let mut used = 0;
    for &i in &kept {
        if new_index[i as usize] == u32::MAX {
            new_index[i as usize] = used;
            used += 1;
        }
    }
    let mut order: Vec<usize> = (0..body.positions.len())
        .filter(|&i| new_index[i] != u32::MAX)
        .collect();
    order.sort_by_key(|&i| new_index[i]);
    body.positions = order.iter().map(|&i| body.positions[i]).collect();
    body.normals = order.iter().map(|&i| body.normals[i]).collect();
    body.uvs = order.iter().map(|&i| body.uvs[i]).collect();
    body.indices = kept.into_iter().map(|i| new_index[i as usize]).collect();
}

/// `triangle`'s part where `d` (at its corners, varying straight across
/// it) is below 0, then where it's above, each as triangles, cut where it
/// crosses 0; `None` if it doesn't cross.
fn split_triangle(body: &mut Body, triangle: [u32; 3], d: [f64; 3]) -> Option<[Vec<[u32; 3]>; 2]> {
    const ON: f64 = 1e-3;
    if d.iter().all(|&d| d >= -ON) || d.iter().all(|&d| d <= ON) {
        return None;
    }
    // Each side's corners in order round the triangle, with the points
    // where its edges cross put in.
    let mut sides: [Vec<u32>; 2] = [Vec::new(), Vec::new()];
    let mut cache: Vec<((u32, u32), u32)> = Vec::new();
    for k in 0..3 {
        let (i, j) = (triangle[k], triangle[(k + 1) % 3]);
        let (di, dj) = (d[k], d[(k + 1) % 3]);
        if di <= ON {
            sides[0].push(i);
        }
        if di >= -ON {
            sides[1].push(i);
        }
        if (di < -ON && dj > ON) || (di > ON && dj < -ON) {
            let key = (i.min(j), i.max(j));
            let made = match cache.iter().find(|(k, _)| *k == key) {
                Some(&(_, made)) => made,
                None => {
                    let made = between(body, i, j, [di, dj]);
                    cache.push((key, made));
                    made
                }
            };
            sides[0].push(made);
            sides[1].push(made);
        }
    }
    let fan = |corners: &Vec<u32>| {
        (1..corners.len().saturating_sub(1))
            .map(|k| [corners[0], corners[k], corners[k + 1]])
            .collect::<Vec<_>>()
    };
    Some([fan(&sides[0]), fan(&sides[1])])
}

/// `corners` (a convex collision piece) on each side of the upright plane
/// through `at` facing `ahead`, with the points where it crosses, or
/// `None` if it doesn't cross. (The points where the segments between
/// its corners cross are inside it, so the two hulls are its halves.)
fn cut_corners(corners: &[[f32; 3]], at: DVec2, ahead: DVec2) -> Option<[Vec<[f32; 3]>; 2]> {
    // (Corners are f32, so a point made on the plane is off it by a hair.)
    const ON: f64 = 1e-3;
    let d: Vec<f64> = corners
        .iter()
        .map(|p| (DVec2::new(f64::from(p[0]), f64::from(p[2])) - at).dot(ahead))
        .collect();
    if d.iter().all(|&d| d >= -ON) || d.iter().all(|&d| d <= ON) {
        return None;
    }
    let mut sides: [Vec<[f32; 3]>; 2] = [Vec::new(), Vec::new()];
    for (p, &dp) in corners.iter().zip(&d) {
        if dp <= ON {
            sides[0].push(*p);
        }
        if dp >= -ON {
            sides[1].push(*p);
        }
    }
    // Where the plane cuts the piece is the outline round where it cuts
    // every two corners either side (those on its edges are on it, the
    // rest inside): only that outline's corners are kept, so a piece cut
    // again and again doesn't gather corners.
    let mut crossings = Vec::new();
    for (i, (p, &dp)) in corners.iter().zip(&d).enumerate() {
        for (q, &dq) in corners[i + 1..].iter().zip(&d[i + 1..]) {
            if (dp < -ON && dq > ON) || (dp > ON && dq < -ON) {
                let t = (dp / (dp - dq)) as f32;
                crossings.push([0, 1, 2].map(|k| p[k] + (q[k] - p[k]) * t));
            }
        }
    }
    let across = right(ahead);
    let on_plane = |p: &[f32; 3]| {
        DVec2::new(
            (DVec2::new(f64::from(p[0]), f64::from(p[2])) - at).dot(across),
            f64::from(p[1]),
        )
    };
    for crossing in outline_round(crossings, on_plane) {
        sides[0].push(crossing);
        sides[1].push(crossing);
    }
    Some(sides)
}

/// The corners of the outline round `points` (convex, seen as `flat`
/// shows them), by Andrew's monotone chain.
fn outline_round(mut points: Vec<[f32; 3]>, flat: impl Fn(&[f32; 3]) -> DVec2) -> Vec<[f32; 3]> {
    if points.len() < 3 {
        return points;
    }
    points.sort_by(|a, b| {
        let (a, b) = (flat(a), flat(b));
        a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y))
    });
    let turn =
        |o: &[f32; 3], a: &[f32; 3], b: &[f32; 3]| (flat(a) - flat(o)).perp_dot(flat(b) - flat(o));
    let mut hull: Vec<[f32; 3]> = Vec::with_capacity(points.len() + 1);
    for pass in 0..2 {
        let start = hull.len();
        let ordered: Box<dyn Iterator<Item = &[f32; 3]>> = if pass == 0 {
            Box::new(points.iter())
        } else {
            Box::new(points.iter().rev())
        };
        for p in ordered {
            while hull.len() >= start + 2
                && turn(&hull[hull.len() - 2], &hull[hull.len() - 1], p) <= 1e-9
            {
                hull.pop();
            }
            hull.push(*p);
        }
        hull.pop();
    }
    hull
}

/// `piece` cut into stretches (of the same name and look) along `line`,
/// each [`CHUNK`] to twice that long: its triangles and collision pieces
/// are cut across where one stretch ends and the next begins, then each
/// goes with the stretch its middle is beside. A road shorter than two
/// chunks keeps it whole.
pub(crate) fn chunks(piece: Piece, line: &[DVec3]) -> Vec<Piece> {
    if line.len() < 2 || piece.body.indices.is_empty() {
        return vec![piece];
    }
    let index = LineIndex::new(line);
    let length = index.length();
    let count = (length / CHUNK).floor() as usize;
    if count < 2 {
        return vec![piece];
    }
    let step = length / count as f64;
    let flat_of = |p: [f32; 3]| DVec2::new(f64::from(p[0]), f64::from(p[2]));
    let mut body = piece.body.clone();
    // How far along the line each vertex is, worked out once (and once
    // for corners several faces share).
    let mut seen: std::collections::HashMap<[u32; 2], f64> = Default::default();
    let mut along: Vec<f64> = body
        .positions
        .iter()
        .map(|&p| {
            *seen
                .entry([p[0].to_bits(), p[2].to_bits()])
                .or_insert_with(|| index.along(flat_of(p)))
        })
        .collect();
    // The first stretch end strictly between `low` and `high`, if any.
    let end_between = |low: f64, high: f64| {
        let k = (low / step).floor() as usize + 1;
        (k < count && (k as f64 * step) < high).then_some(k)
    };
    let mut triangles = Vec::with_capacity(body.indices.len() / 3);
    let mut work: Vec<[u32; 3]> = body
        .indices
        .chunks_exact(3)
        .map(|t| [t[0], t[1], t[2]])
        .collect();
    while let Some(triangle) = work.pop() {
        let alongs = triangle.map(|i| along[i as usize]);
        let (low, high) = (
            alongs.iter().copied().fold(f64::MAX, f64::min),
            alongs.iter().copied().fold(f64::MIN, f64::max),
        );
        let Some(k) = end_between(low, high) else {
            triangles.push(triangle);
            continue;
        };
        let end = k as f64 * step;
        let (at, ahead) = index.point(end);
        match cut_triangle(&mut body, triangle, at, ahead) {
            Some([behind, before]) => {
                // The points made on the cut are at the stretch's end.
                along.resize(body.positions.len(), end);
                work.extend(behind.into_iter().chain(before));
            }
            // Its corners straddle the end only by how a bend reads: kept.
            None => triangles.push(triangle),
        }
    }
    let mut solids = Vec::with_capacity(body.pieces.len());
    for corners in &body.pieces {
        // Cut at each end it reaches across in turn, keeping the part
        // behind and going on with the part ahead.
        let mut rest = corners.clone();
        let mut last = 0;
        loop {
            let alongs: Vec<f64> = rest.iter().map(|&p| index.along(flat_of(p))).collect();
            let (low, high) = (
                alongs.iter().copied().fold(f64::MAX, f64::min),
                alongs.iter().copied().fold(f64::MIN, f64::max),
            );
            // (The part ahead of an end starts on it, by a hair either
            // side, so the next end is looked for past it.)
            let past = (last as f64 + 0.5) * step;
            let Some(k) = end_between(low.max(past), high).filter(|&k| k > last) else {
                solids.push(rest);
                break;
            };
            last = k;
            let (at, ahead) = index.point(k as f64 * step);
            match cut_corners(&rest, at, ahead) {
                Some([behind, before]) => {
                    solids.push(behind);
                    rest = before;
                }
                None => {
                    solids.push(rest);
                    break;
                }
            }
        }
    }
    let stretch = |middle: DVec2| ((index.along(middle) / step) as usize).min(count - 1);
    let middle_of = |corners: &mut dyn Iterator<Item = [f32; 3]>| {
        let (mut sum, mut seen) = (DVec2::ZERO, 0.0_f64);
        for p in corners {
            sum += flat_of(p);
            seen += 1.0;
        }
        sum / seen.max(1.0)
    };
    // Each stretch's body, with the old vertex numbers it has taken.
    let mut stretches: Vec<(Body, std::collections::HashMap<u32, u32>)> = (0..count)
        .map(|_| (Body::default(), std::collections::HashMap::new()))
        .collect();
    for triangle in triangles {
        let mean = triangle.iter().map(|&i| along[i as usize]).sum::<f64>() / 3.0;
        let at = ((mean / step) as usize).min(count - 1);
        let (into, taken) = &mut stretches[at];
        for old in triangle {
            let new = *taken.entry(old).or_insert_with(|| {
                let i = old as usize;
                into.positions.push(body.positions[i]);
                into.normals.push(body.normals[i]);
                into.uvs.push(body.uvs[i]);
                into.positions.len() as u32 - 1
            });
            into.indices.push(new);
        }
    }
    for corners in solids {
        let mut at = stretch(middle_of(&mut corners.iter().copied()));
        // Beside no triangles of its own: with the nearest that has some.
        while stretches[at].0.indices.is_empty() && at > 0 {
            at -= 1;
        }
        stretches[at].0.pieces.push(corners);
    }
    stretches
        .into_iter()
        .filter(|(body, _)| !body.indices.is_empty())
        .map(|(body, _)| Piece {
            name: piece.name,
            body,
            material: piece.material,
            color: piece.color,
            variant: piece.variant.clone(),
            collides: piece.collides,
            shadow: piece.shadow,
            retroreflection: piece.retroreflection,
        })
        .collect()
}

/// The wear decals along a road with `path`'s settings through `line`:
/// none at `Wear` 0. Asphalt wears in its middle (clear of the gutters),
/// curbs gather gravel and leaves, and an unpaved path that isn't gravel
/// wears a dirt trail. The seed is the line's first point and length, so
/// the same road always wears the same way.
pub(crate) fn wear_decals(path: &PathSettings, line: &[Vec3]) -> Vec<PlacedWear> {
    if line.len() < 2 {
        return Vec::new();
    }
    let seed = wear_seed(line);
    // How worn the road's own paint is: its Wear, on asphalt.
    let mut road_paint = 0.0;
    let mut placed = Vec::new();
    if path.wear <= 0.0 {
        placed.extend(lane_lines::paint_wear_decals(
            path,
            line,
            0.0,
            seed.rotate_left(59),
        ));
        return placed;
    }
    let curbs = if path.curbs { GUTTER } else { 0.0 };
    match path.surface {
        Surface::Asphalt => {
            // Tyres leave their share of its wear.
            let tires = path.wear * path.tire_wear;
            placed.extend(fewer_skids(
                wear_along(
                    line,
                    path.width - 2.0 * curbs,
                    Wear::Asphalt,
                    path.wear,
                    seed,
                ),
                path.tire_wear,
                seed.rotate_left(13),
            ));
            // Each lane's wheel paths, worn darker and into ruts.
            let (lanes, lane_width) = lane_middles(path);
            placed.extend(wheel_paths(
                line,
                &lanes,
                lane_width,
                tires,
                seed.rotate_left(29),
            ));
            // The ghosts of old lines, where it was re-striped.
            let painted: Vec<f32> = painted_lines(path)
                .into_iter()
                .filter(|&(_, _, _, edge)| !edge)
                .map(|(middle, ..)| middle as f32)
                .collect();
            placed.extend(ghost_lines(
                line,
                &painted,
                path.width / 2.0 - curbs,
                path.wear,
                seed.rotate_left(47),
            ));
            // Skids where cars slid wide round its sharp bends.
            placed.extend(bend_skids(
                line,
                &lanes,
                lane_width,
                tires,
                seed.rotate_left(41),
            ));
            // Cracks along it: down the wheel paths, at the joint between
            // the lanes and in from its edges.
            let two_way = lanes.iter().any(|&m| m < 0.0) && lanes.iter().any(|&m| m > 0.0);
            placed.extend(crack_lines(
                line,
                (&lanes, lane_width),
                (path.width / 2.0 - curbs, two_way),
                (path.wear, tires),
                seed.rotate_left(53),
            ));
            // Its paint fades and chips with it (and with each line's own
            // Wear, below).
            road_paint = path.wear;
        }
        // Asphalt's cracks and patches would look wrong on concrete, stone
        // setts or boards.
        Surface::Concrete | Surface::Cobblestone | Surface::Planks | Surface::Track => {}
        // Gravel (a Gravel or Path Gravel layer) doesn't wear to a trodden
        // line.
        Surface::None if !path.layer.to_ascii_lowercase().contains("gravel") => {
            placed.extend(wear_along(line, path.width, Wear::Trail, path.wear, seed));
        }
        Surface::None => {}
    }
    if path.curbs {
        placed.extend(wear_along(
            line,
            path.width,
            Wear::Gutter,
            path.wear,
            seed.rotate_left(17),
        ));
    }
    placed.extend(lane_lines::paint_wear_decals(
        path,
        line,
        road_paint,
        seed.rotate_left(59),
    ));
    placed
}

/// The seed a road through `line` wears by: its first point and length,
/// so the same road always wears the same way.
fn wear_seed(line: &[Vec3]) -> u64 {
    let mut bytes = Vec::with_capacity(16);
    for v in [line[0].x, line[0].z] {
        bytes.extend(v.to_bits().to_le_bytes());
    }
    bytes.extend((line.len() as u64).to_le_bytes());
    crate::terrain_scatter::fnv(&bytes)
}

/// Where a line (an unpaved road's, `line`) runs onto an asphalt road on
/// the ground: each place it crosses such a road's edge (its curbs'
/// gutters included) and the way onto the asphalt there.
pub(crate) fn onto_asphalt(world: &World, line: &[Vec3]) -> Vec<(Vec3, Vec3)> {
    let roads: Vec<Paved> = Paved::all(world, SPACING)
        .into_iter()
        .filter(|road| road.settings.surface == Surface::Asphalt && !road.lifted)
        .collect();
    if roads.is_empty() || line.len() < 2 {
        return Vec::new();
    }
    let on_asphalt = |at: Vec3| {
        let at = DVec2::new(f64::from(at.x), f64::from(at.z));
        roads.iter().any(|road| {
            junctions::nearest(&road.plan, &road.along, at).is_some_and(|near| {
                near.beside && near.offset.abs() <= f64::from(road.settings.width) / 2.0
            })
        })
    };
    let mut edges = Vec::new();
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (on_a, on_b) = (on_asphalt(a), on_asphalt(b));
        if on_a == on_b {
            continue;
        }
        // Halved down to where it crosses the edge.
        let (mut off, mut on) = if on_b { (a, b) } else { (b, a) };
        for _ in 0..10 {
            let middle = (off + on) / 2.0;
            if on_asphalt(middle) {
                on = middle;
            } else {
                off = middle;
            }
        }
        let onto = (on - off).normalize_or(b - a);
        edges.push(((off + on) / 2.0, onto));
    }
    edges
}

/// The oil dripped where cars wait at `path`'s stop lines (worn asphalt
/// only), its line `line` open (a ring's first point again at its end).
fn stop_wear(path: &PathSettings, line: &[DVec3], cuts: &Cuts, seed: u64) -> Vec<PlacedWear> {
    if path.surface != Surface::Asphalt || path.wear <= 0.0 {
        return Vec::new();
    }
    let (lanes, _) = lane_middles(path);
    stop_drips(&stop_points(path, line, cuts), &lanes, path.wear, seed)
}

/// Units from a stop line (or the crossing, where a way in doesn't stop)
/// back to the near end of the turn arrows in its lanes: 6 m.
const ARROW_BACK: f64 = 6.0 / 0.35;

/// The arrow a lane coming into a crossing is painted with: lane `lane` of
/// `lanes` coming in, counted from the middle of the road out (the
/// driver's leftmost first), traffic able to go as `turns` says. The
/// leftmost lane turns left, the rightmost right, and the ones between go
/// straight on; with two lanes each outer one may also go straight on,
/// and a lone lane shows every way it can go (none where it can go all
/// three, which no single arrow says).
fn lane_arrow_kind(lane: usize, lanes: usize, turns: junctions::Turns) -> Option<WearDecal> {
    let junctions::Turns {
        left,
        through,
        right,
    } = turns;
    let with_through = |plain: WearDecal, both: WearDecal| if through { both } else { plain };
    if lanes <= 1 {
        return match (left, through, right) {
            (true, true, true) | (false, false, false) => None,
            (true, false, true) => Some(WearDecal::LeftRightArrow),
            (true, true, false) => Some(WearDecal::ThroughLeftArrow),
            (false, true, true) => Some(WearDecal::ThroughRightArrow),
            (true, false, false) => Some(WearDecal::LeftArrow),
            (false, false, true) => Some(WearDecal::RightArrow),
            (false, true, false) => Some(WearDecal::ThroughArrow),
        };
    }
    let first = lane == 0;
    let last = lane + 1 == lanes;
    if first && left {
        if lanes == 2 {
            Some(with_through(
                WearDecal::LeftArrow,
                WearDecal::ThroughLeftArrow,
            ))
        } else {
            Some(WearDecal::LeftArrow)
        }
    } else if last && right {
        if lanes == 2 {
            Some(with_through(
                WearDecal::RightArrow,
                WearDecal::ThroughRightArrow,
            ))
        } else {
            Some(WearDecal::RightArrow)
        }
    } else if through {
        Some(WearDecal::ThroughArrow)
    } else if left && !right {
        Some(WearDecal::LeftArrow)
    } else if right && !left {
        Some(WearDecal::RightArrow)
    } else {
        // A middle lane where the road can't go on: left or right, as
        // the nearer side does.
        Some(if lane < lanes / 2 {
            WearDecal::LeftArrow
        } else {
            WearDecal::RightArrow
        })
    }
}

/// The turn arrows in `path`'s lanes coming into its crossings (its line
/// `line`, open, laid out by `cuts`): an arrow in each lane saying where
/// it can go, its near end `ARROW_BACK` behind the stop line.
/// Painted where two or more lanes come in, or as an Intersection there
/// says (`ArmStop::arrows`); only on a paved road with room for them.
fn turn_arrows(path: &PathSettings, line: &[DVec3], cuts: &Cuts, seed: u64) -> Vec<PlacedWear> {
    if path.surface == Surface::None || line.len() < 2 {
        return Vec::new();
    }
    let (middles, wide) = lane_middles(path);
    let mut lanes: Vec<f32> = middles.into_iter().filter(|&m| m > 0.0).collect();
    lanes.sort_by(f32::total_cmp);
    if lanes.is_empty() || wide < 1.0 {
        return Vec::new();
    }
    let length: f64 = line.windows(2).map(|pair| flat(pair[0], pair[1])).sum();
    let mut placed = Vec::new();
    for (k, stop) in cuts.laid.stops.iter().enumerate() {
        let wanted = stop.arrows.unwrap_or(lanes.len() >= 2);
        if !wanted {
            continue;
        }
        let here = stop.settings(path);
        let stops = stop.paint != junctions::StopKind::None || stop.crosswalks;
        let reach = if stops {
            junctions::stop_distance(&here)
        } else {
            0.0
        };
        let sign = if stop.forward { 1.0 } else { -1.0 };
        for (lane, &middle) in lanes.iter().enumerate() {
            let Some(kind) = lane_arrow_kind(lane, lanes.len(), stop.turns) else {
                continue;
            };
            let long = f64::from(kind.size()[0]);
            let back = reach + ARROW_BACK + long / 2.0;
            let along = stop.along + sign * back;
            // Not off its end, nor where its arrow wouldn't fit.
            if along - long / 2.0 < 0.0 || along + long / 2.0 > length {
                continue;
            }
            let Some((point, way)) = plan_along(line, along) else {
                continue;
            };
            let out = way * sign;
            let y = height_along(line, along);
            let rise = height_along(line, along + sign) - y;
            let out3 = Vec3::new(out.x as f32, rise as f32, out.y as f32).normalize_or(Vec3::Z);
            let across = out3.cross(Vec3::Y).normalize_or(Vec3::X);
            let up = across.cross(out3).normalize_or(Vec3::Y);
            let at = Vec3::new(point.x as f32, y as f32, point.y as f32) - across * middle;
            let look = (seed ^ ((k * 16 + lane) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)) as u32;
            placed.push(crate::wear_decals::lane_arrow(
                kind, at, -out3, up, look, path.wear,
            ));
        }
    }
    placed
}

/// A wear decal and what comes with it: its look's own mesh standing up
/// off the road (a curb's silt bank, a patch's raised fill,
/// [`PlacedWear::road_parts`]) and the damp band up a curb's foot.
fn add_wear(world: &mut World, generator: InstanceId, placed: &PlacedWear) -> Vec<InstanceId> {
    let mut added: Vec<InstanceId> = add_instance(
        world,
        generator,
        ClassName::ProjectedDecal,
        "Wear",
        placed.properties(),
    )
    .into_iter()
    .collect();
    for (name, properties) in placed.road_parts() {
        added.extend(add_instance(
            world,
            generator,
            ClassName::MeshPart,
            name,
            properties,
        ));
    }
    if let Some(properties) = placed.curb_foot() {
        added.extend(add_instance(
            world,
            generator,
            ClassName::ProjectedDecal,
            "CurbFoot",
            properties,
        ));
    }
    added
}

/// A piece's Size, never quite flat: a piece that lies in one plane
/// (the faces of signs that all stand at the same place along a road,
/// say) keeps that axis at a hair, as the renderer skips a part
/// squashed flat.
pub(crate) fn drawn_size(size: Vec3) -> Vec3 {
    size.max(Vec3::splat(0.001))
}
