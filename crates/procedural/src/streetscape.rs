//! The walking side of a street (`docs/architecture/splines.md`, Terrain
//! paths): what a TerrainPath lays behind its curbs, beside the road
//! itself ([`roads`](crate::roads)): sidewalk slabs, planting strips,
//! tree grates and curb ramps with tactile pads, laid by `roads.rs` and
//! `junctions.rs`' corners.
//!
//! - **Sidewalk slabs**: the sidewalk is poured concrete scored across
//!   every 1.5 m ([`JOINT_SPACING`]), each slab its own piece with a
//!   narrow joint between it and the next and a tooled edge along its
//!   top, so it reads as slabs rather than one long ribbon ([`slabs`]).
//! - **Planting strip** (`Verge`): a strip between the curb and the
//!   sidewalk, of grass (the ground itself, which Apply lifts to the
//!   curb's top), bark mulch or brick pavers, holding street trees and
//!   benches ([`strip_furniture`](crate::strip_furniture)); in a paver
//!   strip each tree stands in a cast iron grate ([`tree_grates`]).
//! - **Curb ramps** (`CurbRamps`): where two curbed roads meet, the curb
//!   drops flush with the gutter at each end of each crosswalk (round a
//!   corner's arc, or on a road's straight curb past it) and the sidewalk
//!   slopes down to it at about 1:12 along the crosswalk, its sides
//!   flared, with a yellow truncated dome pad at the bottom facing the
//!   crossing; a corner with no crosswalk by it gets one at the middle
//!   of its arc ([`corner_ramp`]).
//!
//! Sizes are real ones: a unit is 0.35 m.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::{self, Body, Sweep};
use glam::{DVec2, DVec3};

use crate::paths::CURB_WIDTH;
use crate::roads::{Piece, cut, flat, kept};

/// Units between a sidewalk's contraction joints (1.5 m, 5 ft).
pub const JOINT_SPACING: f64 = 1.5 / 0.35;
/// Units across a joint (about 14 mm, a tooled or sawn joint).
const JOINT: f64 = 0.04;
/// Units deep a joint is cut into the concrete under it (about 18 mm).
const JOINT_DEPTH: f64 = 0.05;
/// Units short of an open run's ends the concrete under its joints stops.
const BASE_SHORT: f64 = 0.005;
/// The radius of the rounding a concrete edging tool leaves along each
/// sidewalk slab's top edges (12 mm), so a joint reads as a soft groove.
const SLAB_EDGE: f64 = 0.012 / 0.35;
/// How many flat bands that rounding is made of.
const SLAB_EDGE_STEPS: usize = 3;
/// The pieces a sidewalk's slabs are shared among, each a slightly
/// different shade of concrete (as no two pours are quite the same), and
/// how bright each is against the sidewalk's colour.
pub(crate) const SLAB_TONES: [(&str, f32); 3] = [
    ("Sidewalks", 1.0),
    ("SidewalksPale", 1.04),
    ("SidewalksDeep", 0.955),
];

/// Units across a curb ramp's level bottom (1.2 m), and along the curb
/// over which each flared side climbs back to the curb's height (1:10 for
/// a 150 mm curb, 1.5 m).
pub const RAMP_WIDTH: f64 = 1.2 / 0.35;
pub const RAMP_FLARE: f64 = 1.5 / 0.35;
/// A ramp's run for each unit it falls (1:12).
const RAMP_SLOPE: f64 = 12.0;
/// The most of the sidewalk a ramp's run may take, so a landing is left
/// behind it.
pub(crate) const RAMP_MOST: f64 = 0.85;
/// Units a dropped curb stands above the gutter at its foot (about 7 mm):
/// flush to a wheel.
const LIP: f64 = 0.02;
/// Units between the stations a ramp is built through, along the curb.
const RAMP_STEP: f64 = 0.4;

/// A tactile pad: how far it reaches up the ramp from just behind the curb
/// (600 mm), its plate's rise above the ramp, and its truncated domes (23
/// mm across at the foot, 11 mm at the top, 5 mm tall, 60 mm apart).
const PAD_DEPTH: f64 = 0.6 / 0.35;
const PAD_BEHIND: f64 = 0.15 / 0.35;
pub(crate) const PAD_RISE: f64 = 0.012;
const DOME_FOOT: f64 = 0.0115 / 0.35;
const DOME_TOP: f64 = 0.0055 / 0.35;
const DOME_HEIGHT: f64 = 0.005 / 0.35;
pub(crate) const DOME_PITCH: f64 = 0.06 / 0.35;

/// A tree grate (1.2 m square, cast iron): its frame's width and depth,
/// the round opening for the trunk, and its rings of slots.
const GRATE: f64 = 1.2 / 0.35;
const GRATE_FRAME: f64 = 0.12;
const GRATE_DEPTH: f64 = 0.1;
/// The trunk's opening: 350 mm across, a hand's width round a street
/// tree's foot.
const GRATE_OPENING: f64 = 0.5;
const GRATE_BAR: f64 = 0.07;
const GRATE_SLOT: f64 = 0.08;
/// The gap between a grate's two halves.
const GRATE_SPLIT: f64 = 0.03;
/// Units across half of a grate's rib: the solid bar running out from
/// the opening to the frame, flush with the rings, which stop either side.
const GRATE_RIB: f64 = 0.05;
/// The width of the steel angle frame a grate sits in (50 mm), flush with
/// the pavers round it.
const GRATE_ANGLE: f64 = 0.05 / 0.35;
/// Units the paver strip leaves open each way along it for a grate.
pub(crate) const GRATE_HOLE: f64 = GRATE / 2.0 + GRATE_ANGLE;
/// Units a grate sits down in its frame (14 mm), the steel angle's lip
/// standing level with the pavers round it.
const GRATE_RECESS: f64 = 0.04;
/// Units the mulch in a tree pit lies below the pavers' top (75 mm), so
/// the slots look down into the pit, well above the ground Apply lays
/// under a paved strip (below the gutter pan). A tree stands on it.
pub(crate) const PIT_DEPTH: f64 = 0.215;

/// The broom-finished concrete material file a sidewalk's slabs and
/// ramps are drawn with (the editor writes it into a project when a road
/// first uses it; without it they're the built-in Concrete).
pub const SIDEWALK_MATERIAL: &str = "assets/materials/SidewalkConcrete.material.json";
/// The curb's formed, floated concrete (`assets/roads/textures/curb.py`):
/// smoother and denser than the sidewalk's broomed slabs, its float's
/// strokes along the curb. Written into a project as the sidewalk's is.
pub const CURB_MATERIAL: &str = "assets/materials/CurbConcrete.material.json";
/// The brick pavers' material file, for a planting strip of Pavers (the
/// same way; without it they're the built-in Brick).
pub const PAVER_MATERIAL: &str = "assets/materials/BrickPavers.material.json";

/// Colours (sRGB).
pub(crate) const PAVERS: Color3 = Color3::new(0.52, 0.26, 0.19);
pub(crate) const MULCH: Color3 = Color3::new(0.27, 0.18, 0.12);
/// Bare garden soil, where a grass strip meets a curb or a sidewalk.
pub(crate) const SOIL: Color3 = Color3::new(0.34, 0.27, 0.2);
/// Units of that soil along each edge of a grass strip (50 mm on
/// average: it wanders from half that to half as much again).
pub(crate) const SOIL_EDGE: f64 = 0.05 / 0.35;
/// Units between the cross sections of a soil edge, so its wandering
/// shows.
const SOIL_STEP: f64 = 0.35;
const CAST_IRON: Color3 = Color3::new(0.14, 0.14, 0.13);
const STEEL: Color3 = Color3::new(0.32, 0.32, 0.31);
pub(crate) const TACTILE_YELLOW: Color3 = Color3::new(0.95, 0.73, 0.03);

/// What a TerrainPath's planting strip is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VergeSurface {
    /// The ground itself (Apply lifts it to the curb's top), with its own
    /// paint and grass.
    #[default]
    Grass,
    /// Dark bark mulch, a little below the curb's top.
    Mulch,
    /// Brick pavers, level with the curb's top.
    Pavers,
}

impl VergeSurface {
    pub const NAMES: [&'static str; 3] = ["Grass", "Mulch", "Pavers"];

    pub fn from_name(name: &str) -> VergeSurface {
        match name {
            "Mulch" => VergeSurface::Mulch,
            "Pavers" => VergeSurface::Pavers,
            _ => VergeSurface::Grass,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            VergeSurface::Grass => "Grass",
            VergeSurface::Mulch => "Mulch",
            VergeSurface::Pavers => "Pavers",
        }
    }
}

/// Units below the curb's top a planting strip of `surface` lies.
pub(crate) fn verge_sink(surface: VergeSurface) -> f64 {
    match surface {
        VergeSurface::Grass => 0.04,
        VergeSurface::Mulch => f64::from(crate::paths::MULCH_SINK),
        VergeSurface::Pavers => 0.0,
    }
}

/// The look of a planting strip of `surface` (none for grass: it's the
/// ground).
pub(crate) fn verge_look(surface: VergeSurface) -> Option<(Material, Color3)> {
    match surface {
        VergeSurface::Grass => None,
        // Wood chips sound and feel like wood.
        VergeSurface::Mulch => Some((Material::Wood, MULCH)),
        VergeSurface::Pavers => Some((Material::Brick, PAVERS)),
    }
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

/// Adds `body` to the piece called `name` in `pieces`, or makes it.
fn put(
    pieces: &mut Vec<Piece>,
    name: &'static str,
    body: Body,
    material: Material,
    color: Color3,
    collides: bool,
) {
    if body.indices.is_empty() {
        return;
    }
    if let Some(have) = pieces.iter_mut().find(|p| p.name == name) {
        add(&mut have.body, body);
    } else {
        pieces.push(Piece {
            name,
            body,
            material,
            color,
            variant: String::new(),
            collides,
            shadow: true,
            retroreflection: 0.0,
        });
    }
}

/// The sidewalk strip `outline` (a rectangle across the road: its left
/// and right, bottom and top) swept along `run` as poured slabs, one every
/// [`JOINT_SPACING`] or a little less so the run ends on a whole slab,
/// with a joint between each two and rounded, tooled edges along each
/// slab's top. `ring` is a run round a closed road (its last point meets
/// its first).
///
/// `ends`, if given, are the planes (each as the way it faces) the run's
/// first slab starts on and its last ends on, where it meets something
/// cut on a slant, such as a curb ramp.
///
/// Returns the slabs of each of [`SLAB_TONES`]: each slab's tone, and
/// where its texture starts, come from a hash of where it is, so
/// neighbours differ as poured slabs do but a road always looks the same.
pub(crate) fn slabs(
    outline: &[DVec2],
    run: &[DVec3],
    ring: bool,
    how: &Sweep,
    ends: Option<[DVec3; 2]>,
) -> Result<[Body; 3], String> {
    let (mut left, mut right) = (f64::MAX, f64::MIN);
    let (mut bottom, mut top) = (f64::MAX, f64::MIN);
    for p in outline {
        (left, right) = (left.min(p.x), right.max(p.x));
        (bottom, top) = (bottom.min(p.y), top.max(p.y));
    }
    let edge = SLAB_EDGE
        .min((right - left) / 4.0)
        .min((top - bottom) / 2.0);
    // Anticlockwise: along the bottom, up the right side and round its top
    // edge, across the top and round the left's.
    let mut slab = vec![DVec2::new(left, bottom), DVec2::new(right, bottom)];
    let quarter = std::f64::consts::FRAC_PI_2;
    for k in 0..=SLAB_EDGE_STEPS {
        let a = quarter * k as f64 / SLAB_EDGE_STEPS as f64;
        slab.push(DVec2::new(right - edge, top - edge) + DVec2::new(a.cos(), a.sin()) * edge);
    }
    for k in 0..=SLAB_EDGE_STEPS {
        let a = quarter * (1.0 + k as f64 / SLAB_EDGE_STEPS as f64);
        slab.push(DVec2::new(left + edge, top - edge) + DVec2::new(a.cos(), a.sin()) * edge);
    }
    let mut open = run.to_vec();
    if ring && let Some(&first) = run.first() {
        open.push(first);
    }
    let length: f64 = open.windows(2).map(|p| flat(p[0], p[1])).sum();
    let how = Sweep {
        closed: false,
        ..*how
    };
    let mut tones: [Body; 3] = Default::default();
    if length <= JOINT * 2.0 {
        return Ok(tones);
    }
    let count = (length / JOINT_SPACING).round().max(1.0);
    let pitch = length / count;
    for k in 0..count as usize {
        let from = k as f64 * pitch;
        // The last slab of an open run ends with the run.
        let last = k + 1 == count as usize;
        let to = if last && !ring {
            length
        } else {
            from + pitch - JOINT
        };
        let part = cut(&open, from, to);
        if part.len() < 2 {
            continue;
        }
        let first = k == 0;
        let how = match ends {
            Some([start, end]) if (first || last) && !ring => {
                let way = |a: DVec3, b: DVec3| b - a;
                let m = part.len();
                Sweep {
                    ends: Some([
                        if first { start } else { way(part[0], part[1]) },
                        if last {
                            end
                        } else {
                            way(part[m - 2], part[m - 1])
                        },
                    ]),
                    ..how
                }
            }
            _ => how,
        };
        let mut body = profile::sweep(&slab, &part, &how)?;
        let hash = place_hash(at_along(&open, from + (to - from) / 2.0).0);
        // Most slabs are the sidewalk's own shade, a few each of the
        // others, falling irregularly: the hash's bits are stirred first,
        // as evenly spaced slabs' hashes differ by a pattern.
        let stirred = crate::roads::plank_noise(hash);
        let tone = if stirred < 0.14 {
            1
        } else if stirred < 0.28 {
            2
        } else {
            0
        };
        let shift = [
            ((hash >> 8) % 1000) as f32 / 1000.0,
            ((hash >> 24) % 1000) as f32 / 1000.0,
        ];
        for uv in &mut body.uvs {
            uv[0] += shift[0];
            uv[1] += shift[1];
        }
        add(&mut tones[tone], body);
    }
    // Under the slabs, the concrete their joints are cut into: a joint is
    // a groove (`JOINT_DEPTH` deep), not a gap through to whatever lies
    // below, which drew every joint as a dark crack, and the corners where
    // two slabs' rounded edges meet as rows of dark dots (2026-12-29).
    let floor = top - JOINT_DEPTH.min((top - bottom) / 2.0);
    let base = [
        DVec2::new(left, bottom),
        DVec2::new(right, bottom),
        DVec2::new(right, floor),
        DVec2::new(left, floor),
    ];
    // An open run's floor stops a hair short of its ends, so its end
    // faces don't fight the slabs' for the same place.
    let (run, how) = if ring {
        (
            run.to_vec(),
            Sweep {
                closed: true,
                ..how
            },
        )
    } else {
        (
            cut(&open, BASE_SHORT, length - BASE_SHORT),
            Sweep {
                ends: ends.or(how.ends),
                ..how
            },
        )
    };
    if run.len() >= 2 {
        add(&mut tones[2], profile::sweep(&base, &run, &how)?);
    }
    Ok(tones)
}

/// The bare soil along both edges of a grass strip from `inner` to
/// `outer` units out from `run` (to its left if `left`), the ground there
/// `ground` units above the run: against the curb or the sidewalk it lies
/// a little above the ground, just under the concrete's top, and slopes
/// under the ground towards the grass, so the grass meets it along an
/// uneven line. Each edge's width wanders along it.
pub(crate) fn soil_edges(
    run: &[DVec3],
    (inner, outer): (f64, f64),
    ground: f64,
    left: bool,
) -> Body {
    let mut body = Body::default();
    let length: f64 = run.windows(2).map(|w| flat(w[0], w[1])).sum();
    if length < SOIL_STEP || outer - inner < 4.0 * SOIL_EDGE * 0.5 {
        return body;
    }
    let side = if left { -1.0 } else { 1.0 };
    let widest = ((outer - inner) / 4.0).min(SOIL_EDGE * 1.5);
    let steps = (length / SOIL_STEP).ceil() as usize;
    let stations: Vec<(DVec3, DVec3)> = (0..=steps)
        .map(|i| {
            let (at, way) = at_along(run, length * i as f64 / steps as f64);
            (at, right_of(way) * side)
        })
        .collect();
    let seed = place_hash(run[0]);
    for (edge, (wall, into)) in [(inner, 1.0), (outer, -1.0)].into_iter().enumerate() {
        let seed = seed.wrapping_add(edge as u64 * 0x9e37_79b9);
        // Each cross section: the soil's top against the concrete, its
        // middle and its edge just under the ground, the grass's side.
        let rows: Vec<[DVec3; 3]> = stations
            .iter()
            .enumerate()
            .map(|(i, &(at, right))| {
                let d = length * i as f64 / steps as f64;
                let width = (SOIL_EDGE * (0.5 + wobble(d, seed))).min(widest);
                // Against the concrete, 2 to 4 mm under its top (0.04 over
                // the ground), so no side of it shows.
                let rise = 0.028 + 0.006 * wobble(d * 1.7, seed ^ 0x51);
                let point = |x: f64, y: f64| at + right * x + DVec3::Y * y;
                [
                    point(wall, ground + rise),
                    point(wall + into * width * 0.45, ground + rise * 0.6),
                    point(wall + into * width, ground - 0.015),
                ]
            })
            .collect();
        add(&mut body, ribbon(&rows, length / steps as f64));
    }
    body
}

/// A surface through `rows` of three points each, facing up, shaded
/// smoothly: `step` units between rows, for its texture.
fn ribbon(rows: &[[DVec3; 3]], step: f64) -> Body {
    let mut body = Body::default();
    let mut normals = vec![[DVec3::ZERO; 3]; rows.len()];
    let mut quads = Vec::new();
    for i in 0..rows.len().saturating_sub(1) {
        for j in 0..2 {
            let q = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)];
            let at = |(a, b): (usize, usize)| rows[a][b];
            let mut face = (at(q[2]) - at(q[0])).cross(at(q[1]) - at(q[3]));
            if face.y < 0.0 {
                face = -face;
            }
            for &(a, b) in &q {
                normals[a][b] += face;
            }
            quads.push(q);
        }
    }
    for q in quads {
        let base = body.positions.len() as u32;
        let at = |(a, b): (usize, usize)| rows[a][b];
        for &(a, b) in &q {
            let p = at((a, b));
            let n = normals[a][b].try_normalize().unwrap_or(DVec3::Y);
            body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
            body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
            body.uvs
                .push([(a as f64 * step / 8.0) as f32, b as f32 * 0.02]);
        }
        // Facing up, whichever way the rows run.
        let up = (at(q[1]) - at(q[0])).cross(at(q[2]) - at(q[0])).y > 0.0;
        if up {
            body.indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        } else {
            body.indices
                .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
        }
    }
    body
}

/// A smooth wandering from 0 to 1 along `d` units, different for each
/// `seed`: two rows of random heights, one every 0.9 units and one every
/// 0.45, eased between.
fn wobble(d: f64, seed: u64) -> f64 {
    let row = |d: f64, cell: f64, salt: u64| {
        let at = d / cell;
        let k = at.floor();
        let height = |k: f64| {
            let bytes = [
                (k as i64).to_le_bytes(),
                seed.wrapping_add(salt).to_le_bytes(),
            ]
            .concat();
            (crate::terrain_scatter::fnv(&bytes) % 1000) as f64 / 999.0
        };
        let t = at - k;
        let t = t * t * (3.0 - 2.0 * t);
        height(k) * (1.0 - t) + height(k + 1.0) * t
    };
    row(d, 0.9, 0) * 0.7 + row(d, 0.45, 7) * 0.3
}

/// Where on a paver strip's texture the point `p` is, `along` units along
/// `line` (the road's line; on the left if `left`): units along the line
/// and out from it, 8 a copy, so every piece of a strip, and the pavers
/// round its tree grates, lie in the same courses.
pub(crate) fn paver_uv(line: &[DVec3], along: f64, p: DVec3, left: bool) -> [f32; 2] {
    let (at, way) = at_along(line, along);
    let side = if left { -1.0 } else { 1.0 };
    let out = (p - at).dot(right_of(way)) * side;
    [(along / 8.0) as f32, (out / 8.0) as f32]
}

/// Lays `part`, a stretch of a paver strip swept along `run` (the part
/// of `line` from `from` units along it), in the strip's courses
/// ([`paver_uv`]): each corner where it is along the run, seen from above.
pub(crate) fn lay_pavers(part: &mut Body, line: &[DVec3], run: &[DVec3], from: f64, left: bool) {
    for (uv, p) in part.uvs.iter_mut().zip(&part.positions) {
        let p = DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
        *uv = paver_uv(line, from + along_nearest(run, p), p, left);
    }
}

/// How far along `run` (seen from above) the point nearest `p` is.
pub(crate) fn along_nearest(run: &[DVec3], p: DVec3) -> f64 {
    let flat2 = |v: DVec3| DVec2::new(v.x, v.z);
    let q = flat2(p);
    let (mut best, mut best_along, mut walked) = (f64::MAX, 0.0, 0.0);
    for pair in run.windows(2) {
        let (a, b) = (flat2(pair[0]), flat2(pair[1]));
        let length = a.distance(b);
        let t = if length > 0.0 {
            ((q - a).dot(b - a) / (length * length)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let d = q.distance(a + (b - a) * t);
        if d < best {
            (best, best_along) = (d, walked + length * t);
        }
        walked += length;
    }
    best_along
}

/// A hash of where `at` is seen from above, to a tenth of a unit.
pub(crate) fn place_hash(at: DVec3) -> u64 {
    let key = [(at.x * 10.0).round() as i64, (at.z * 10.0).round() as i64];
    let bytes: Vec<u8> = key.iter().flat_map(|v| v.to_le_bytes()).collect();
    crate::terrain_scatter::fnv(&bytes)
}

/// Where `points` (a flat line seen from above) is `along` units along
/// it, and its way there: turning smoothly from one stretch's way to the
/// next's across each stretch, as the line's curve does, so what's built
/// out from it a long way never folds back at a corner of the line.
pub(crate) fn at_along(points: &[DVec3], along: f64) -> (DVec3, DVec3) {
    let flat_way = |a: DVec3, b: DVec3| DVec3::new(b.x - a.x, 0.0, b.z - a.z).normalize_or_zero();
    let n = points.len();
    if n < 2 {
        return (points.first().copied().unwrap_or_default(), DVec3::X);
    }
    // The way at each point: between the stretches either side.
    let at_point = |i: usize| {
        let before = (i > 0).then(|| flat_way(points[i - 1], points[i]));
        let after = (i + 1 < n).then(|| flat_way(points[i], points[i + 1]));
        match (before, after) {
            (Some(a), Some(b)) => (a + b).normalize_or_zero(),
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => DVec3::X,
        }
    };
    let mut walked = 0.0;
    for i in 0..n - 1 {
        let length = flat(points[i], points[i + 1]);
        if length > 0.0 && walked + length >= along {
            let t = ((along - walked) / length).clamp(0.0, 1.0);
            let way = at_point(i).lerp(at_point(i + 1), t).normalize_or_zero();
            return (points[i].lerp(points[i + 1], t), way);
        }
        walked += length;
    }
    (points[n - 1], at_point(n - 1))
}

/// The right of a way along the ground (a sweep profile's X).
pub(crate) fn right_of(way: DVec3) -> DVec3 {
    DVec3::new(-way.z, 0.0, way.x)
}

/// A solid through `stations` (each a point on the ground and its right,
/// a profile's X), with `outlines[i]` (closed, anticlockwise, all with as
/// many points) standing at each: sides between them, open ends (it meets
/// swept pieces there), and one convex piece to collide as between each
/// two stations. Each side is shaded smoothly from station to station but
/// at the stations `creases` names, and every corner of the outlines is
/// a sharp edge. Each outline point `p` at station `i` is where
/// `place(i, p)` says: out along the station's right, or for a pad facing
/// its crosswalk, leaning along the curb ([`tactile_pad`]).
fn loft(
    stations: &[(DVec3, DVec3)],
    outlines: &[Vec<DVec2>],
    creases: &[bool],
    tile: f64,
    place: impl Fn(usize, DVec2) -> DVec3,
) -> Body {
    let mut body = Body::default();
    let spans = stations.len().saturating_sub(1);
    let n = outlines.first().map_or(0, Vec::len);
    // Each side's face between each two stations.
    let faces: Vec<Vec<DVec3>> = (0..spans)
        .map(|i| {
            (0..n)
                .map(|j| {
                    let k = (j + 1) % n;
                    let q = [
                        place(i, outlines[i][j]),
                        place(i, outlines[i][k]),
                        place(i + 1, outlines[i + 1][k]),
                        place(i + 1, outlines[i + 1][j]),
                    ];
                    // Both diagonals' cross product: the quad's mean face,
                    // and never nothing while either triangle has area.
                    (q[2] - q[0])
                        .cross(q[1] - q[3])
                        .try_normalize()
                        .unwrap_or(DVec3::Y)
                })
                .collect()
        })
        .collect();
    // A side's shading at station `i` for the span `span` (i or i - 1).
    let shade = |i: usize, span: usize, j: usize| {
        let smooth = i > 0 && i < spans && !creases.get(i).copied().unwrap_or(false);
        if smooth {
            (faces[i - 1][j] + faces[i][j])
                .try_normalize()
                .unwrap_or(faces[span][j])
        } else {
            faces[span][j]
        }
    };
    let mut along = 0.0;
    for i in 0..spans {
        let (a, b) = (stations[i], stations[i + 1]);
        let step = flat(a.0, b.0);
        let (pa, pb) = (&outlines[i], &outlines[i + 1]);
        let mut round = 0.0;
        for j in 0..n {
            let k = (j + 1) % n;
            let quad = [
                place(i, pa[j]),
                place(i, pa[k]),
                place(i + 1, pb[k]),
                place(i + 1, pb[j]),
            ];
            let normals = [
                shade(i, i, j),
                shade(i, i, j),
                shade(i + 1, i, j),
                shade(i + 1, i, j),
            ];
            let edge = pa[j].distance(pa[k]);
            let uv = [
                [along, round],
                [along, round + edge],
                [along + step, round + edge],
                [along + step, round],
            ];
            let base = body.positions.len() as u32;
            for ((q, normal), uv) in quad.iter().zip(normals).zip(uv) {
                body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
                body.normals
                    .push([normal.x as f32, normal.y as f32, normal.z as f32]);
                body.uvs
                    .push([(uv[0] / tile) as f32, (uv[1] / tile) as f32]);
            }
            // Facing out of an anticlockwise profile carried forward.
            body.indices
                .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
            round += edge;
        }
        body.pieces.push(
            pa.iter()
                .map(|&p| place(i, p))
                .chain(pb.iter().map(|&p| place(i + 1, p)))
                .map(|q| [q.x as f32, q.y as f32, q.z as f32])
                .collect(),
        );
        along += step;
    }
    body
}

/// One crossing a curb ramp leads down to: how far along its curb the
/// middle of the crosswalk meets it, and how its pad leans along the curb
/// to face it (the tangent of the crosswalk's angle off square to the
/// curb, along the curb's way positive; 0 straight across).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Crossing {
    pub along: f64,
    pub lean: f64,
}

/// The most a pad leans along its curb to face its crosswalk (45
/// degrees), and the room kept between two pads' sides.
pub(crate) const MOST_LEAN: f64 = 1.0;
const PAD_GAP: f64 = 0.3;

/// A curb ramp along a stretch of curb: the stretch it takes (`from`,
/// `to`), the level foot where the curb is fully dropped (`level`: at
/// least [`RAMP_WIDTH`] about each crossing, wide enough for its pad as it
/// leans, and between them where two crosswalks meet at a corner), the
/// flares each side, and its crossings in order along the curb (a pad at
/// each, facing it).
///
/// Each corner had one ramp at the middle of its arc, its pad at an angle
/// to both crossings; now each crosswalk has a ramp at each end with its
/// pad facing it (2026-12-29).
#[derive(Clone, Debug)]
pub(crate) struct Ramp {
    pub from: f64,
    pub to: f64,
    level: (f64, f64),
    flare: f64,
    crossings: Vec<Crossing>,
}

/// Units from a ramp's middle to each end of the curb it takes.
pub(crate) fn ramp_half() -> f64 {
    RAMP_WIDTH / 2.0 + RAMP_FLARE
}

/// A pad's width along the curb at its front.
const PAD_WIDE: f64 = RAMP_WIDTH - 0.2;

/// Where the pad facing `crossing` lies near its curb: along the curb and
/// out from its face, the middle of its front (on the crosswalk's middle
/// line, its nearer front corner [`PAD_BEHIND`] behind the curb), and the
/// sine and cosine of its turn off square to the curb, so it's a true
/// rectangle square to its crosswalk.
fn pad_frame(crossing: &Crossing) -> (f64, f64, f64, f64) {
    let lean = crossing.lean.clamp(-MOST_LEAN, MOST_LEAN);
    let (sin, cos) = lean.atan().sin_cos();
    let out = f64::from(CURB_WIDTH) + PAD_BEHIND + PAD_WIDE / 2.0 * sin.abs();
    (crossing.along + lean * out, out, sin, cos)
}

/// Where the pad facing `crossing` on `round` (the curb's face, flat, the
/// block on its right) lies seen from above: the middle of its front, the
/// way across it and the way back from it.
fn pad_place(round: &[DVec3], crossing: &Crossing) -> (DVec2, DVec2, DVec2) {
    let (middle, out, sin, cos) = pad_frame(crossing);
    let (p, way) = at_along(round, middle);
    let (way, right) = (DVec2::new(way.x, way.z), DVec2::new(-way.z, way.x));
    (
        DVec2::new(p.x, p.z) + right * out,
        way * cos - right * sin,
        way * sin + right * cos,
    )
}

/// The corners of the pad facing `crossing` on `round` seen from above,
/// at its full depth, in order round it.
fn pad_corners(round: &[DVec3], crossing: &Crossing) -> [DVec2; 4] {
    let (front, across, back) = pad_place(round, crossing);
    let half = PAD_WIDE / 2.0;
    [
        front - across * half,
        front + across * half,
        front + across * half + back * PAD_DEPTH,
        front - across * half + back * PAD_DEPTH,
    ]
}

/// How far a pad at `crossing` on `round` reaches each way along it, as it
/// turns to face its crosswalk.
fn pad_reach(round: &[DVec3], crossing: &Crossing) -> (f64, f64) {
    pad_corners(round, crossing)
        .iter()
        .map(|&corner| on_curb(round, corner).0)
        .fold((f64::MAX, f64::MIN), |(lo, hi), along| {
            (lo.min(along), hi.max(along))
        })
}

/// Whether two pads seen from above (`a`, `b`, each convex) stand at
/// least `gap` apart: some side of one has the other wholly that far
/// beyond it.
fn apart(a: &[DVec2; 4], b: &[DVec2; 4], gap: f64) -> bool {
    let beyond = |from: &[DVec2; 4], to: &[DVec2; 4]| {
        (0..4).any(|i| {
            let edge = from[(i + 1) % 4] - from[i];
            let out = DVec2::new(edge.y, -edge.x).normalize_or_zero();
            let inside = from.iter().map(|p| p.dot(out)).fold(f64::MIN, f64::max);
            to.iter().map(|p| p.dot(out)).fold(f64::MAX, f64::min) >= inside + gap || {
                let inside = from.iter().map(|p| p.dot(out)).fold(f64::MAX, f64::min);
                to.iter().map(|p| p.dot(out)).fold(f64::MIN, f64::max) <= inside - gap
            }
        })
    };
    beyond(a, b) || beyond(b, a)
}

/// A ramp on a curb `length` long down to `crossings` (the first the one
/// it's for, if they don't all fit), or at the curb's middle, straight
/// across it, with none: two crossings' pads moved apart where they'd
/// meet, the whole moved along to leave `margin` units of curb each side
/// and its flares shortened (to half at least) where it needs the room.
/// `None` where the curb is too short.
pub(crate) fn ramp_on(round: &[DVec3], crossings: &[Crossing], margin: f64) -> Option<Ramp> {
    ramp_flared(round, crossings, margin, RAMP_FLARE)
}

/// The curb ramps along `round` (as [`ramp_on`]) for `crossings`: one at
/// each, facing its crosswalk, where they fit apart with curb between
/// (their flares down to half their length), else one for all of them.
pub(crate) fn ramps_on(round: &[DVec3], crossings: &[Crossing], margin: f64) -> Vec<Ramp> {
    if crossings.len() > 1 {
        let mut sorted = crossings.to_vec();
        sorted.sort_by(|a, b| a.along.total_cmp(&b.along));
        for most in [RAMP_FLARE, RAMP_FLARE * 0.75, RAMP_FLARE / 2.0] {
            let each: Option<Vec<Ramp>> = sorted
                .iter()
                .map(|crossing| {
                    ramp_flared(round, std::slice::from_ref(crossing), margin, most)
                        .filter(|ramp| ramp.flare >= most - 1e-9)
                })
                .collect();
            if let Some(each) = each
                && each.windows(2).all(|w| w[0].to + RAMPS_APART <= w[1].from)
            {
                return each;
            }
        }
    }
    ramp_on(round, crossings, margin).into_iter().collect()
}

/// Units of full curb at least between two ramps on one corner.
const RAMPS_APART: f64 = 1.0;

/// [`ramp_on`] with flares `most` long at most.
fn ramp_flared(round: &[DVec3], crossings: &[Crossing], margin: f64, most: f64) -> Option<Ramp> {
    let length: f64 = round.windows(2).map(|p| flat(p[0], p[1])).sum();
    let mut crossings: Vec<Crossing> = if crossings.is_empty() {
        vec![Crossing {
            along: length / 2.0,
            lean: 0.0,
        }]
    } else {
        crossings.to_vec()
    };
    let first = crossings[0];
    crossings.sort_by(|a, b| a.along.total_cmp(&b.along));
    // Two pads that would meet, or come nearer than `PAD_GAP` anywhere,
    // are moved apart along the curb (seen from above: round a corner's
    // arc their backs come closer than their fronts).
    for i in 1..crossings.len() {
        for _ in 0..200 {
            let (a, b) = (
                pad_corners(round, &crossings[i - 1]),
                pad_corners(round, &crossings[i]),
            );
            if apart(&a, &b, PAD_GAP) {
                break;
            }
            crossings[i - 1].along -= 0.05;
            crossings[i].along += 0.05;
        }
    }
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for crossing in &crossings {
        let (left, right) = pad_reach(round, crossing);
        lo = lo.min(left - 0.1).min(crossing.along - RAMP_WIDTH / 2.0);
        hi = hi.max(right + 0.1).max(crossing.along + RAMP_WIDTH / 2.0);
    }
    let room = length - 2.0 * margin - (hi - lo) + 1e-9;
    let flare = if room >= 2.0 * most {
        most
    } else if room >= most {
        room / 2.0
    } else if crossings.len() > 1 {
        return ramp_flared(round, &[first], margin, most);
    } else {
        return None;
    };
    // Moved along as a whole to leave a little curb each side.
    let shift = (margin + flare - lo).max(0.0) + (length - margin - flare - hi).min(0.0);
    for crossing in &mut crossings {
        crossing.along += shift;
    }
    Some(Ramp {
        from: lo + shift - flare,
        to: hi + shift + flare,
        level: (lo + shift, hi + shift),
        flare,
        crossings,
    })
}

/// A ramp straight across the whole of a stretch of curb `length` long,
/// its foot at the middle and its flares to each end (a road's straight
/// curb cut for it: the face along a bend is a little longer or shorter
/// than the road's line there), or `None` where the flares would be under
/// half their length.
pub(crate) fn ramp_filling(length: f64) -> Option<Ramp> {
    let flare = (length - RAMP_WIDTH) / 2.0;
    if flare < RAMP_FLARE / 2.0 {
        return None;
    }
    Some(Ramp {
        from: 0.0,
        to: length,
        level: (flare, length - flare),
        flare,
        crossings: vec![Crossing {
            along: length / 2.0,
            lean: 0.0,
        }],
    })
}

impl Ramp {
    /// How far its curb is dropped `along` its curb, 0 to 1: fully over
    /// its level foot, rising straight back up over each flare (a flared
    /// side is a plane, creased where it meets the foot, as poured).
    fn drop_at(&self, along: f64) -> f64 {
        let off = (self.level.0 - along).max(along - self.level.1).max(0.0);
        (1.0 - off / self.flare).clamp(0.0, 1.0)
    }
}

/// Where the point `x` into the block from the curb's face and `y` up from
/// the road's line is, `along` units along `round` (the curb's face, the
/// block on its right): out square to the curb.
fn ramp_at(round: &[DVec3], along: f64, x: f64, y: f64) -> DVec3 {
    let (at, way) = at_along(round, along);
    at + right_of(way) * x + DVec3::Y * y
}

/// A curb ramp (`ramp`) along `round` (the curb at the gutter's face,
/// flat, the block on its right: a corner's arc or a stretch of a road's
/// straight curb): the curb (`curb`, its profile: X from the curb's face
/// into the block, Y up from the road's line) dropped to a lip above the
/// gutter at `gutter_face` (the gutter's height at the curb's face) and
/// the sidewalk behind it, `walk` units deep with its top at `curb_top`,
/// sloping down to the dropped curb at 1:12 square to it, its sides
/// flared, and a tactile pad at each crossing facing its crosswalk. Adds
/// the curb, the sidewalk and the pads to `pieces`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn corner_ramp(
    round: &[DVec3],
    ramp: &Ramp,
    curb: &[DVec2],
    gutter_face: f64,
    curb_top: f64,
    walk: f64,
    bottom: f64,
    pieces: &mut Vec<Piece>,
    looks: impl Fn(&'static str) -> Piece,
) {
    let lip = gutter_face + LIP;
    let rise = curb_top - lip;
    if rise <= 0.0 || walk <= 0.0 {
        return;
    }
    let run = (rise * RAMP_SLOPE).min(walk * RAMP_MOST);
    let back = f64::from(CURB_WIDTH) + walk;
    let (from, to) = (ramp.from, ramp.to);
    // Stations every RAMP_STEP or less over each flare and the foot,
    // with a crease where the foot meets each flare.
    let marks = [
        from,
        ramp.level.0.clamp(from, to),
        ramp.level.1.clamp(from, to),
        to,
    ];
    let mut alongs = vec![from];
    let mut creases = vec![false];
    for w in marks.windows(2) {
        let count = ((w[1] - w[0]) / RAMP_STEP).ceil().max(1.0) as usize;
        for k in 1..=count {
            alongs.push(w[0] + (w[1] - w[0]) * k as f64 / count as f64);
            creases.push(k == count);
        }
    }
    let mut stations = Vec::with_capacity(alongs.len());
    let mut curbs = Vec::with_capacity(alongs.len());
    let mut walks = Vec::with_capacity(alongs.len());
    for &along in &alongs {
        let (at, way) = at_along(round, along);
        stations.push((at, right_of(way)));
        let drop = ramp.drop_at(along);
        // Every point of the curb itself (its face and behind it, not
        // the gutter pan in front) above the lip comes down towards it.
        let lower = |y: f64| {
            if y > lip {
                lip + (y - lip) * (1.0 - drop)
            } else {
                y
            }
        };
        curbs.push(
            curb.iter()
                .map(|p| {
                    if p.x >= -1e-6 {
                        DVec2::new(p.x, lower(p.y))
                    } else {
                        *p
                    }
                })
                .collect::<Vec<_>>(),
        );
        let foot = lower(curb_top);
        let cw = f64::from(CURB_WIDTH);
        walks.push(vec![
            DVec2::new(cw, bottom),
            DVec2::new(back, bottom),
            DVec2::new(back, curb_top),
            DVec2::new(cw + run, curb_top),
            DVec2::new(cw, foot),
        ]);
    }
    let tile = 8.0;
    let place = |i: usize, p: DVec2| ramp_at(round, alongs[i], p.x, p.y);
    let curb_body = loft(&stations, &curbs, &creases, tile, place);
    let mut walk_body = loft(&stations, &walks, &creases, tile, place);
    // The broom's strokes run across the way down a ramp, along the arc,
    // as they're drawn for grip (on a sidewalk, across the walk).
    for uv in &mut walk_body.uvs {
        uv.swap(0, 1);
    }
    for (name, body) in [("Curbs", curb_body), ("Sidewalks", walk_body)] {
        if let Some(have) = pieces.iter_mut().find(|p| p.name == name) {
            add(&mut have.body, body);
        } else {
            let mut piece = looks(name);
            piece.body = body;
            pieces.push(piece);
        }
    }
    let mut pads = Body::default();
    for crossing in &ramp.crossings {
        add(&mut pads, tactile_pad(round, crossing, lip, curb_top, run));
    }
    put(
        pieces,
        "TactilePads",
        pads,
        Material::Plastic,
        TACTILE_YELLOW,
        false,
    );
}

/// The yellow truncated dome pad at the foot of a ramp by `crossing`, on
/// its sloped surface (from `lip` behind the curb up to `curb_top` over
/// `run`): a rectangle as wide as the ramp's foot and 600 mm deep, square
/// to its crosswalk and centred on it, so it faces the crossing. It was
/// sheared along the curb to lean that way, which drew a diamond
/// (2026-12-29).
fn tactile_pad(round: &[DVec3], crossing: &Crossing, lip: f64, curb_top: f64, run: f64) -> Body {
    let cw = f64::from(CURB_WIDTH);
    let surface = |x: f64| lip + (curb_top - lip) * ((x - cw) / run).clamp(0.0, 1.0);
    let (_, out, sin, cos) = pad_frame(crossing);
    let half = PAD_WIDE / 2.0;
    let depth = PAD_DEPTH.min((cw + run - 0.1 - out - half * sin.abs()) / cos);
    if depth <= 0.1 {
        return Body::default();
    }
    // Across the pad (its front's way) and back from it, square to it.
    let (front, across, back) = pad_place(round, crossing);
    // A point of it, `a` across from its front's middle and `b` back,
    // `y` over the ramp's surface there.
    let at = |a: f64, b: f64, y: f64| {
        let (along, x) = on_curb(round, front + across * a + back * b);
        ramp_at(round, along, x, surface(x) + y)
    };
    let count = (2.0 * half / RAMP_STEP).ceil().max(1.0) as usize;
    let alongs: Vec<f64> = (0..=count)
        .map(|k| -half + 2.0 * half * k as f64 / count as f64)
        .collect();
    let stations: Vec<_> = alongs
        .iter()
        .map(|&a| (at(a, 0.0, 0.0), DVec3::new(back.x, 0.0, back.y)))
        .collect();
    let mid = depth / 2.0;
    let outline = vec![
        DVec2::new(0.0, -0.02),
        DVec2::new(mid, -0.02),
        DVec2::new(depth, -0.02),
        DVec2::new(depth, PAD_RISE),
        DVec2::new(mid, PAD_RISE),
        DVec2::new(0.0, PAD_RISE),
    ];
    let outlines = vec![outline; alongs.len()];
    let mut body = loft(&stations, &outlines, &[], 2.0, |i, q| {
        at(alongs[i], q.x, q.y)
    });
    body.pieces.clear();
    // The domes, in rows across the pad and back.
    let rows_across = ((2.0 * half - DOME_PITCH) / DOME_PITCH).floor().max(0.0) as usize + 1;
    let rows_back = ((depth - DOME_PITCH) / DOME_PITCH).floor().max(0.0) as usize + 1;
    let start_a = -((rows_across - 1) as f64) * DOME_PITCH / 2.0;
    let start_b = (depth - (rows_back - 1) as f64 * DOME_PITCH) / 2.0;
    for i in 0..rows_across {
        for j in 0..rows_back {
            let (a, b) = (
                start_a + i as f64 * DOME_PITCH,
                start_b + j as f64 * DOME_PITCH,
            );
            add(&mut body, dome(at(a, b, PAD_RISE - 0.004)));
        }
    }
    body
}

/// Where world `at` (X, Z) is from `round` (flat, the block on its
/// right): units along it and out from it to its right, by its nearest
/// stretch.
fn on_curb(round: &[DVec3], at: DVec2) -> (f64, f64) {
    let (mut best, mut found, mut walked) = (f64::MAX, (0.0, 0.0), 0.0);
    for w in round.windows(2) {
        let (a, b) = (DVec2::new(w[0].x, w[0].z), DVec2::new(w[1].x, w[1].z));
        let length = a.distance(b);
        if length <= 0.0 {
            continue;
        }
        let way = (b - a) / length;
        let t = (at - a).dot(way).clamp(0.0, length);
        let away = at.distance(a + way * t);
        if away < best {
            best = away;
            found = (walked + t, (at - a).dot(DVec2::new(-way.y, way.x)));
        }
        walked += length;
    }
    found
}

/// One truncated dome standing on `foot`: a six-sided frustum.
pub(crate) fn dome(foot: DVec3) -> Body {
    let mut body = Body::default();
    let sides = 6;
    let ring = |r: f64, y: f64| -> Vec<DVec3> {
        (0..sides)
            .map(|k| {
                let a = std::f64::consts::TAU * k as f64 / sides as f64;
                foot + DVec3::new(r * a.cos(), y, r * a.sin())
            })
            .collect()
    };
    let (low, high) = (ring(DOME_FOOT, 0.0), ring(DOME_TOP, DOME_HEIGHT + 0.004));
    let push = |body: &mut Body, q: DVec3, n: DVec3| {
        body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
        body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
        body.uvs.push([0.0, 0.0]);
    };
    for k in 0..sides {
        let j = (k + 1) % sides;
        let (a, b, c, d) = (low[k], low[j], high[j], high[k]);
        let mid = (a + b) / 2.0 - foot;
        let n = DVec3::new(mid.x, (DOME_FOOT - DOME_TOP) * 0.6, mid.z).normalize_or_zero();
        let base = body.positions.len() as u32;
        for q in [a, b, c, d] {
            push(&mut body, q, n);
        }
        // Anticlockwise from outside (the ring runs anticlockwise seen
        // from below, so clockwise from above).
        body.indices
            .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
    }
    let base = body.positions.len() as u32;
    for &q in &high {
        push(&mut body, q, DVec3::Y);
    }
    for k in 1..sides as u32 - 1 {
        body.indices.extend([base, base + k + 1, base + k]);
    }
    body
}

/// The shape of a paver strip's tree grates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GrateShape {
    /// A square grate, rings of square bars round the trunk.
    #[default]
    Square,
    /// A round grate, rings of round bars, in a round frame.
    Round,
}

impl GrateShape {
    pub const NAMES: [&'static str; 2] = ["Square", "Round"];

    pub fn from_name(name: &str) -> GrateShape {
        match name {
            "Round" => GrateShape::Round,
            _ => GrateShape::Square,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            GrateShape::Square => "Square",
            GrateShape::Round => "Round",
        }
    }
}

/// Where a tree grate is: its top's middle, and its right and way (the
/// strip's), so a point (X across, Z along) in its plane is placed.
#[derive(Clone, Copy)]
pub(crate) struct Seat {
    pub(crate) top: DVec3,
    pub(crate) right: DVec3,
    pub(crate) way: DVec3,
}

impl Seat {
    /// The point `x` across and `z` along, `y` above the grate's top.
    pub(crate) fn at(&self, x: f64, y: f64, z: f64) -> DVec3 {
        self.top + self.right * x + DVec3::Y * y + self.way * z
    }

    /// A bar from (x0, z0) to (x1, z1), `depth` deep from `from` below
    /// the top.
    pub(crate) fn bar(
        &self,
        (x0, x1): (f64, f64),
        (z0, z1): (f64, f64),
        from: f64,
        depth: f64,
    ) -> Body {
        let (cx, cz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
        let (hx, hz) = ((x1 - x0).abs() / 2.0, (z1 - z0).abs() / 2.0);
        if hx < 1e-3 || hz < 1e-3 || depth < 1e-3 {
            return Body::default();
        }
        crate::road_props::cuboid(
            self.at(cx, -from - depth / 2.0, cz),
            [self.right, DVec3::Y, -self.way],
            [hx, depth / 2.0, hz],
        )
    }
}

/// Pushes a triangle of `points`, facing the way `facing` says (flipping
/// it if its corners go round the other way), with one normal.
fn face(body: &mut Body, points: [DVec3; 3], facing: DVec3, smooth: Option<[DVec3; 3]>) {
    let mut normal = (points[1] - points[0]).cross(points[2] - points[0]);
    let mut points = points;
    let mut smooth = smooth;
    if normal.dot(facing) < 0.0 {
        points.swap(1, 2);
        smooth = smooth.map(|mut n| {
            n.swap(1, 2);
            n
        });
        normal = -normal;
    }
    let normal = normal.try_normalize().unwrap_or(facing);
    let base = body.positions.len() as u32;
    for (k, p) in points.iter().enumerate() {
        let n = smooth.map_or(normal, |s| s[k]);
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
        body.uvs.push([(p.x / 4.0) as f32, (p.z / 4.0) as f32]);
    }
    body.indices.extend([base, base + 1, base + 2]);
}

/// A solid fanned from `apex` (X across, Z along in `seat`'s plane) to
/// the line `rim` (points round from one side to the other), from `top`
/// down to `bottom` (below the grate's top): its top, the wall along the
/// rim facing away from the apex, smoothly shaded where `smooth`, and the
/// two straight walls from the apex. One convex piece per fan triangle.
pub(crate) fn fan(
    seat: &Seat,
    apex: DVec2,
    rim: &[DVec2],
    (top, bottom): (f64, f64),
    smooth: bool,
) -> Body {
    let mut body = Body::default();
    let up = |p: DVec2| seat.at(p.x, -top, p.y);
    let down = |p: DVec2| seat.at(p.x, -bottom, p.y);
    let away = |p: DVec2| {
        let d = p - apex;
        (seat.right * d.x + seat.way * d.y).normalize_or_zero()
    };
    for w in rim.windows(2) {
        let (a, b) = (w[0], w[1]);
        face(&mut body, [up(apex), up(a), up(b)], DVec3::Y, None);
        let out = away((a + b) / 2.0);
        let normals = smooth.then(|| {
            let (na, nb) = (away(a), away(b));
            ([na, nb, nb], [na, nb, na])
        });
        face(
            &mut body,
            [up(a), up(b), down(b)],
            out,
            normals.map(|n| n.0),
        );
        face(
            &mut body,
            [up(a), down(b), down(a)],
            out,
            normals.map(|n| n.1),
        );
        body.pieces.push(
            [up(apex), up(a), up(b), down(apex), down(a), down(b)]
                .iter()
                .map(|q| [q.x as f32, q.y as f32, q.z as f32])
                .collect(),
        );
    }
    // The straight walls from the apex to the rim's ends.
    for (end, other) in [(rim[0], rim[1]), (rim[rim.len() - 1], rim[rim.len() - 2])] {
        let along = end - apex;
        let side = DVec2::new(-along.y, along.x);
        let side = if side.dot(other - apex) > 0.0 {
            -side
        } else {
            side
        };
        let out = (seat.right * side.x + seat.way * side.y).normalize_or_zero();
        face(&mut body, [up(apex), up(end), down(end)], out, None);
        face(&mut body, [up(apex), down(end), down(apex)], out, None);
    }
    body
}

/// Points round a circle of `radius` in a grate's plane, from `from` to
/// `to` radians (0 along X, a quarter turn along Z), `steps` stretches.
pub(crate) fn arc(radius: f64, from: f64, to: f64, steps: usize) -> Vec<DVec2> {
    (0..=steps)
        .map(|k| {
            let a = from + (to - from) * k as f64 / steps as f64;
            DVec2::new(a.cos(), a.sin()) * radius
        })
        .collect()
}

/// A band of a ring from `inner` to `outer` radius between `from` and
/// `to` radians, `from_top` to `to_top` below the grate's top: its top,
/// its round walls (smooth) and its two ends.
pub(crate) fn ring_band(
    seat: &Seat,
    (inner, outer): (f64, f64),
    (from, to): (f64, f64),
    depth: (f64, f64),
) -> Body {
    // At most 0.25 units round its outside and 7.5 degrees a step, so a
    // small ring (a grate's collar round a trunk) is round too.
    let turn = (to - from).abs();
    let steps = (turn * outer / 0.25)
        .max(turn / 7.5f64.to_radians())
        .ceil()
        .max(2.0) as usize;
    let (a, b) = (arc(inner, from, to, steps), arc(outer, from, to, steps));
    let mut body = Body::default();
    let (top, bottom) = depth;
    let up = |p: DVec2| seat.at(p.x, -top, p.y);
    let down = |p: DVec2| seat.at(p.x, -bottom, p.y);
    let out = |p: DVec2| (seat.right * p.x + seat.way * p.y).normalize_or_zero();
    for k in 0..steps {
        let (i0, i1, o0, o1) = (a[k], a[k + 1], b[k], b[k + 1]);
        face(&mut body, [up(i0), up(o0), up(o1)], DVec3::Y, None);
        face(&mut body, [up(i0), up(o1), up(i1)], DVec3::Y, None);
        let n = Some([out(o0), out(o1), out(o1)]);
        face(&mut body, [up(o0), up(o1), down(o1)], out(o0 + o1), n);
        let n = Some([out(o0), out(o1), out(o0)]);
        face(&mut body, [up(o0), down(o1), down(o0)], out(o0 + o1), n);
        let n = Some([-out(i0), -out(i1), -out(i1)]);
        face(&mut body, [up(i0), up(i1), down(i1)], -out(i0 + i1), n);
        let n = Some([-out(i0), -out(i1), -out(i0)]);
        face(&mut body, [up(i0), down(i1), down(i0)], -out(i0 + i1), n);
    }
    for (inner, outer, sign) in [(a[0], b[0], -1.0), (a[steps], b[steps], 1.0)] {
        let tangent =
            DVec2::new(-outer.y, outer.x).normalize_or_zero() * sign * (to - from).signum();
        let facing = seat.right * tangent.x + seat.way * tangent.y;
        face(&mut body, [up(inner), up(outer), down(outer)], facing, None);
        face(
            &mut body,
            [up(inner), down(outer), down(inner)],
            facing,
            None,
        );
    }
    body
}

/// Cast iron tree grates in a paver strip along `open` (the line on its
/// `left` or right), one under each street tree, at `alongs` (planned by
/// [`strip_furniture::plan`](crate::strip_furniture::plan)), from `inner`
/// to `outer` units out at `top`, each of `shape`, seated in a steel angle
/// frame flush with the pavers and over a pit of mulch, pavers laid round
/// it to the strip's edges. Returns the stretches the strip must leave
/// open for them.
#[allow(clippy::too_many_arguments)]
pub(crate) fn tree_grates(
    open: &[DVec3],
    alongs: &[f64],
    (inner, outer): (f64, f64),
    top: f64,
    bottom: f64,
    left: bool,
    shape: GrateShape,
    pieces: &mut Vec<Piece>,
) -> Vec<(f64, f64)> {
    let mut holes = Vec::new();
    let width = outer - inner;
    let size = GRATE.min(width - 2.0 * GRATE_ANGLE - 0.1);
    if size < 1.5 {
        return holes;
    }
    let middle = (inner + outer) / 2.0 * if left { -1.0 } else { 1.0 };
    let half = size / 2.0;
    // The hole in the strip: the grate and its frame.
    let hole = half + GRATE_ANGLE;
    let (pavers, paver_color) =
        verge_look(VergeSurface::Pavers).unwrap_or((Material::Brick, PAVERS));
    let depth = top - bottom;
    for &along in alongs {
        let (at, way) = at_along(open, along);
        let right = right_of(way);
        let center = DVec3::new(at.x, at.y + top, at.z) + right * middle;
        let seat = Seat {
            top: center,
            right,
            way,
        };
        let (grate, frame, pit, fill) = match shape {
            GrateShape::Square => square_grate(&seat, half, hole, depth),
            GrateShape::Round => round_grate(&seat, half, hole, depth),
        };
        put(
            pieces,
            "TreeGrates",
            grate,
            Material::Metal,
            CAST_IRON,
            true,
        );
        put(
            pieces,
            "TreeGrateFrames",
            frame,
            Material::Metal,
            STEEL,
            true,
        );
        put(pieces, "TreePits", pit, Material::Wood, MULCH, true);
        // Pavers between the frame and the strip's edges.
        let mut fill = fill;
        for (from, to) in [(-width / 2.0, -hole), (hole, width / 2.0)] {
            add(&mut fill, seat.bar((from, to), (-hole, hole), 0.0, depth));
        }
        // Laid as the strip's are ([`paver_uv`]), so their courses run
        // straight on through and the frame cuts them.
        fill.uvs = fill
            .positions
            .iter()
            .map(|p| {
                let p = DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
                paver_uv(open, along + (p - seat.top).dot(way), p, left)
            })
            .collect();
        put(pieces, "Verge", fill, pavers, paver_color, true);
        if let Some(strip) = pieces.iter_mut().find(|p| p.name == "Verge") {
            strip.variant = PAVER_MATERIAL.to_owned();
        }
        holes.push((along - hole, along + hole));
    }
    holes
}

/// A square grate `half` units each way at `seat`: its frame, its two
/// halves' split edges, square rings of bars round a round opening, and
/// ribs; the steel angle round it out to `hole`; the mulch pit under it;
/// no pavers to fill (the square hole is filled by the strip's edges).
/// One piece to collide as: the grate's slab.
fn square_grate(seat: &Seat, half: f64, hole: f64, depth: f64) -> (Body, Body, Body, Body) {
    let mut grate = Body::default();
    let mut bar =
        |x: (f64, f64), z: (f64, f64), d: f64| add(&mut grate, seat.bar(x, z, GRATE_RECESS, d));
    let f = GRATE_FRAME;
    let collar = (GRATE_OPENING, GRATE_OPENING + GRATE_BAR);
    let ring = (collar.1 + GRATE_SLOT, collar.1 + GRATE_SLOT + GRATE_BAR);
    let sunk = |d: f64| (GRATE_RECESS, GRATE_RECESS + d);
    bar((-half, half), (half - f, half), GRATE_DEPTH);
    bar((-half, half), (-half, -half + f), GRATE_DEPTH);
    bar((-half, -half + f), (-half + f, half - f), GRATE_DEPTH);
    bar((half - f, half), (-half + f, half - f), GRATE_DEPTH);
    // Each half's straight edge along the split.
    let s = GRATE_SPLIT / 2.0;
    for sign in [-1.0, 1.0] {
        let z = (sign * s, sign * (s + f * 0.6));
        let z = (z.0.min(z.1), z.0.max(z.1));
        bar((-half + f, -collar.1 - 1e-3), z, GRATE_DEPTH);
        bar((collar.1 + 1e-3, half - f), z, GRATE_DEPTH);
    }
    let thin = GRATE_DEPTH * 0.8;
    // Round the trunk: a round collar at the opening and a ring outside
    // it (a grate's knock-out ring, taken out as the tree grows), each in
    // two halves stopping at the split.
    let mut round = Body::default();
    // The collar comes up to the split; the knock-out ring stops at the
    // halves' straight edges and either side of each rib across it.
    let ribs = [
        std::f64::consts::FRAC_PI_2,
        3.0 * std::f64::consts::FRAC_PI_2,
    ];
    for ((r0, r1), edge, d, cuts) in [
        (collar, s, GRATE_DEPTH, &[][..]),
        (ring, s + f * 0.6, thin, &ribs[..]),
    ] {
        let around = (GRATE_RIB / r0).clamp(0.0, 0.5).asin();
        for (from, to) in split_halves(r0, edge) {
            let mut start = from;
            for &a in cuts.iter().filter(|&&a| a > from && a < to) {
                add(
                    &mut round,
                    ring_band(seat, (r0, r1), (start, a - around), sunk(d)),
                );
                start = a + around;
            }
            add(&mut round, ring_band(seat, (r0, r1), (start, to), sunk(d)));
        }
    }
    // Square rings of bars round those, split across the middle. Each
    // ring stops either side of the ribs across it.
    let mut r = ring.1 + GRATE_SLOT + GRATE_BAR;
    let rib = GRATE_RIB;
    while r + GRATE_BAR <= half - f + 1e-6 {
        let (a, b) = (r - GRATE_BAR, r);
        for x in [(-b, -rib), (rib, b)] {
            bar(x, (a, b), thin);
            bar(x, (-b, -a), thin);
        }
        // Each ring's sides stop at its half's split edge.
        for sign in [-1.0, 1.0] {
            let z = (sign * (s + f * 0.6), sign * a);
            let z = (z.0.min(z.1), z.0.max(z.1));
            bar((-b, -a), z, thin);
            bar((a, b), z, thin);
        }
        r += GRATE_BAR + GRATE_SLOT;
    }
    // Ribs from the collar out to the frame, one solid bar each.
    for sign in [-1.0f64, 1.0] {
        let z = (sign * (collar.1 + 1e-3), sign * (half - f));
        bar((-rib, rib), (z.0.min(z.1), z.0.max(z.1)), thin);
    }
    add(&mut grate, round);
    grate.pieces = vec![slab_hull(seat, half)];
    // The angle: a flat steel band round the grate, down into the ground.
    let mut frame = Body::default();
    for (x, z) in [
        ((-hole, hole), (half, hole)),
        ((-hole, hole), (-hole, -half)),
        ((-hole, -half), (-half, half)),
        ((half, hole), (-half, half)),
    ] {
        add(&mut frame, seat.bar(x, z, 0.0, depth));
    }
    let pit = seat.bar((-half, half), (-half, half), PIT_DEPTH, depth - PIT_DEPTH);
    (grate, frame, pit, Body::default())
}

/// A round grate `half` units across its radius at `seat`: a rim, rings
/// of bars round the trunk's opening and ribs, in two halves; a round
/// steel angle round it; the mulch pit under it; and pavers filling the
/// square hole's corners out to `hole`.
fn round_grate(seat: &Seat, half: f64, hole: f64, depth: f64) -> (Body, Body, Body, Body) {
    use std::f64::consts::{PI, TAU};
    let mut grate = Body::default();
    let s = GRATE_SPLIT / 2.0;
    let f = GRATE_FRAME;
    // Each half: from just past the split on one side round to the other.
    // Each half: from `edge` past the split on one side round to the other.
    let halves = split_halves;
    // The four ribs' ways, on the diagonals.
    let ribs: Vec<f64> = (0..4).map(|k| PI / 4.0 + k as f64 * PI / 2.0).collect();
    let sunk = |d: f64| (GRATE_RECESS, GRATE_RECESS + d);
    let mut band = |(r0, r1): (f64, f64), edge: f64, d: f64, cut: bool| {
        // A ring between the rim and the opening stops either side of
        // each rib across it.
        let around = (GRATE_RIB / r0).clamp(0.0, 0.5).asin();
        for (from, to) in halves(r0, edge) {
            let mut start = from;
            let cuts = ribs.iter().filter(|&&a| cut && a > from && a < to);
            for &a in cuts {
                add(
                    &mut grate,
                    ring_band(seat, (r0, r1), (start, a - around), sunk(d)),
                );
                start = a + around;
            }
            add(&mut grate, ring_band(seat, (r0, r1), (start, to), sunk(d)));
        }
    };
    band((half - f, half), s, GRATE_DEPTH, false);
    band(
        (GRATE_OPENING - GRATE_BAR, GRATE_OPENING),
        s,
        GRATE_DEPTH,
        false,
    );
    // The rings between stop at their half's split edge.
    let mut r = GRATE_OPENING + GRATE_SLOT;
    while r + GRATE_BAR <= half - f - GRATE_SLOT + 1e-6 {
        band((r, r + GRATE_BAR), s + f * 0.6, GRATE_DEPTH * 0.8, true);
        r += GRATE_BAR + GRATE_SLOT;
    }
    // Each half's straight edges along the split, and ribs. The edges
    // stop at the rim's inner edge, whose straight steps (at most 0.25
    // units long round its outside) cut inside its circle.
    let reach = (half - f) * (0.125 / half).cos() - 1e-4;
    for sign in [-1.0, 1.0] {
        let z = (sign * s, sign * (s + f * 0.6));
        let z = (z.0.min(z.1), z.0.max(z.1));
        add(
            &mut grate,
            seat.bar((-reach, -GRATE_OPENING), z, GRATE_RECESS, GRATE_DEPTH),
        );
        add(
            &mut grate,
            seat.bar((GRATE_OPENING, reach), z, GRATE_RECESS, GRATE_DEPTH),
        );
    }
    for &a in &ribs {
        let (c, sn) = (a.cos(), a.sin());
        // A rib along its own way: a thin cuboid turned to it, its outer
        // corners inside the rim's inner edge.
        let end = (reach * reach - GRATE_RIB * GRATE_RIB).sqrt();
        let mid = (GRATE_OPENING + end) / 2.0;
        let along = seat.right * c + seat.way * sn;
        add(
            &mut grate,
            crate::road_props::cuboid(
                seat.at(c * mid, -GRATE_RECESS - GRATE_DEPTH * 0.4, sn * mid),
                [along, DVec3::Y, along.cross(DVec3::Y).normalize_or_zero()],
                [(end - GRATE_OPENING) / 2.0, GRATE_DEPTH * 0.4, GRATE_RIB],
            ),
        );
    }
    grate.pieces = vec![disc_hull(seat, half)];
    // The round angle, down into the ground.
    let ring_edge = half + GRATE_ANGLE.min(hole - half);
    let mut frame = Body::default();
    for span in [(0.0, PI), (PI, TAU)] {
        add(
            &mut frame,
            ring_band(seat, (half, ring_edge), span, (0.0, depth)),
        );
    }
    let rim = arc(half, 0.0, TAU, 32);
    let pit = fan(seat, DVec2::ZERO, &rim, (PIT_DEPTH, depth), true);
    // Pavers in the square hole's corners, round the frame: each fanned
    // from the corner to the frame's quarter circle.
    let mut fill = Body::default();
    for k in 0..4 {
        let a = k as f64 * PI / 2.0;
        let corner = DVec2::new(a.cos() - a.sin(), a.sin() + a.cos()) * hole;
        let mut rim = vec![DVec2::new(a.cos(), a.sin()) * hole];
        rim.extend(arc(ring_edge, a, a + PI / 2.0, 8));
        rim.push(DVec2::new(-a.sin(), a.cos()) * hole);
        add(&mut fill, fan(seat, corner, &rim, (0.0, depth), true));
    }
    (grate, frame, pit, fill)
}

/// The two halves of a ring `r` round a grate's middle, either side of
/// its split: from `edge` past the split on one side round to the other.
fn split_halves(r: f64, edge: f64) -> [(f64, f64); 2] {
    use std::f64::consts::{PI, TAU};
    let gap = (edge / r).clamp(0.0, 0.5).asin();
    [(gap, PI - gap), (PI + gap, TAU - gap)]
}

/// A grate's slab, `half` units each way, as one piece to collide as.
fn slab_hull(seat: &Seat, half: f64) -> Vec<[f32; 3]> {
    let mut hull = Vec::with_capacity(8);
    for sx in [-1.0, 1.0] {
        for sz in [-1.0, 1.0] {
            for y in [-GRATE_RECESS, -GRATE_RECESS - GRATE_DEPTH] {
                let p = seat.at(sx * half, y, sz * half);
                hull.push([p.x as f32, p.y as f32, p.z as f32]);
            }
        }
    }
    hull
}

/// A round grate's disc, `half` units across its radius, as one piece to
/// collide as.
fn disc_hull(seat: &Seat, half: f64) -> Vec<[f32; 3]> {
    arc(half, 0.0, std::f64::consts::TAU, 16)
        .into_iter()
        .flat_map(|p| {
            [
                seat.at(p.x, -GRATE_RECESS, p.y),
                seat.at(p.x, -GRATE_RECESS - GRATE_DEPTH, p.y),
            ]
        })
        .map(|q| [q.x as f32, q.y as f32, q.z as f32])
        .collect()
}

/// The parts of `runs` that `holes` don't take.
pub(crate) fn less(runs: &[(f64, f64)], holes: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for &(a, b) in runs {
        let inside: Vec<(f64, f64)> = holes
            .iter()
            .filter(|(h0, h1)| *h1 > a && *h0 < b)
            .map(|&(h0, h1)| (h0 - a, h1 - a))
            .collect();
        for (x, y) in kept(b - a, &[&inside]) {
            out.push((a + x, a + y));
        }
    }
    out
}

#[cfg(test)]
mod pad_tests {
    use super::*;

    #[test]
    fn two_pads_round_a_corner_are_rectangles_square_to_their_crosswalks_with_a_gap() {
        // A corner's curb: a quarter circle of 12 units, the block inside it.
        let round: Vec<DVec3> = (0..=48)
            .map(|k| {
                let t = std::f64::consts::FRAC_PI_2 * f64::from(k) / 48.0;
                DVec3::new(12.0 * t.cos(), 0.0, 12.0 * t.sin())
            })
            .collect();
        // Leaning towards each other, as two crosswalks' ends round a
        // corner do, and square to it.
        for lean in [0.8, 0.0] {
            let crossings = [
                Crossing { along: 7.0, lean },
                Crossing {
                    along: 11.0,
                    lean: -lean,
                },
            ];
            let ramp = ramp_on(&round, &crossings, 1.0).expect("a ramp");
            assert_eq!(ramp.crossings.len(), 2, "{lean}");
            let pads: Vec<_> = ramp
                .crossings
                .iter()
                .map(|c| pad_corners(&round, c))
                .collect();
            assert!(
                apart(&pads[0], &pads[1], PAD_GAP - 1e-6),
                "{lean}: {pads:?}"
            );
            for (pad, crossing) in pads.iter().zip(&ramp.crossings) {
                for i in 0..4 {
                    let (a, b) = (pad[(i + 1) % 4] - pad[i], pad[(i + 3) % 4] - pad[i]);
                    assert!(a.normalize().dot(b.normalize()).abs() < 1e-9, "{pad:?}");
                }
                // Its sides run the way its crosswalk does, `lean` off
                // square to the curb at its middle.
                let (_, way) = at_along(&round, crossing.along);
                let (way, right) = (DVec2::new(way.x, way.z), DVec2::new(-way.z, way.x));
                let side = (pad[3] - pad[0]).normalize();
                let into = (right + way * crossing.lean).normalize();
                assert!(side.dot(into) > 0.98, "{lean}: {side} {into}");
            }
        }
    }
}
