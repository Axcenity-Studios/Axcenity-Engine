//! The walking side of a street (`docs/architecture/splines.md`, Terrain
//! paths): what a TerrainPath lays behind its curbs, beside the road
//! itself ([`roads`](crate::roads)).
//!
//! - **Sidewalk slabs**: the sidewalk is poured concrete scored across
//!   every 1.5 m ([`JOINT_SPACING`]), each slab its own piece with a
//!   narrow joint between it and the next and a tooled edge along its
//!   top, so it reads as slabs rather than one long ribbon ([`slabs`]).
//! - **Planting strip** (`Verge`): a strip between the curb and the
//!   sidewalk, of grass (the ground itself, which Apply lifts to the
//!   curb's top), bark mulch or brick pavers. A paver strip can hold cast
//!   iron tree grates ([`tree_grates`]) every `TreeGrateSpacing` units.
//! - **Curb ramps** (`CurbRamps`): where two curbed roads meet, each
//!   corner's curb drops flush with the gutter at the middle of its arc
//!   and the sidewalk slopes down to it at about 1:12, its sides flared,
//!   with a yellow truncated dome pad at the bottom ([`corner_ramp`]).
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
/// Units of the rounded (tooled) edge along a slab's top.
const SLAB_EDGE: f64 = 0.025;

/// Units across a curb ramp's level bottom (1.2 m), and along the curb
/// over which each flared side climbs back to the curb's height (1:10 for
/// a 150 mm curb, 1.5 m).
pub const RAMP_WIDTH: f64 = 1.2 / 0.35;
pub const RAMP_FLARE: f64 = 1.5 / 0.35;
/// A ramp's run for each unit it falls (1:12).
const RAMP_SLOPE: f64 = 12.0;
/// The most of the sidewalk a ramp's run may take, so a landing is left
/// behind it.
const RAMP_MOST: f64 = 0.85;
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
const PAD_RISE: f64 = 0.012;
const DOME_FOOT: f64 = 0.0115 / 0.35;
const DOME_TOP: f64 = 0.0055 / 0.35;
const DOME_HEIGHT: f64 = 0.005 / 0.35;
const DOME_PITCH: f64 = 0.06 / 0.35;

/// A tree grate (1.2 m square, cast iron): its frame's width and depth,
/// the round opening for the trunk, and its rings of slots.
const GRATE: f64 = 1.2 / 0.35;
const GRATE_FRAME: f64 = 0.12;
const GRATE_DEPTH: f64 = 0.1;
const GRATE_OPENING: f64 = 0.65;
const GRATE_BAR: f64 = 0.07;
const GRATE_SLOT: f64 = 0.08;
/// The gap between a grate's two halves.
const GRATE_SPLIT: f64 = 0.03;
/// Units the mulch in a tree pit lies below the grate's top: just above
/// the ground Apply lays behind a curb, so no grass shows through.
const PIT_DEPTH: f64 = 0.035;

/// Colours (sRGB).
pub(crate) const PAVERS: Color3 = Color3::new(0.52, 0.31, 0.24);
pub(crate) const MULCH: Color3 = Color3::new(0.27, 0.18, 0.12);
const CAST_IRON: Color3 = Color3::new(0.14, 0.14, 0.13);
const TACTILE_YELLOW: Color3 = Color3::new(0.93, 0.71, 0.08);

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
        VergeSurface::Mulch => 0.08,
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

fn add(into: &mut Body, part: Body) {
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
        });
    }
}

/// The sidewalk strip `outline` (a rectangle across the road: its left
/// and right, bottom and top) swept along `run` as poured slabs, one every
/// [`JOINT_SPACING`] or a little less so the run ends on a whole slab,
/// with a joint between each two and a tooled edge along each slab's top.
/// `ring` is a run round a closed road (its last point meets its first).
///
/// `ends`, if given, are the planes (each as the way it faces) the run's
/// first slab starts on and its last ends on, where it meets something
/// cut on a slant, such as a curb ramp.
pub(crate) fn slabs(
    outline: &[DVec2],
    run: &[DVec3],
    ring: bool,
    how: &Sweep,
    ends: Option<[DVec3; 2]>,
) -> Result<Body, String> {
    let (mut left, mut right) = (f64::MAX, f64::MIN);
    let (mut bottom, mut top) = (f64::MAX, f64::MIN);
    for p in outline {
        (left, right) = (left.min(p.x), right.max(p.x));
        (bottom, top) = (bottom.min(p.y), top.max(p.y));
    }
    let edge = SLAB_EDGE.min((right - left) / 4.0);
    let slab = vec![
        DVec2::new(left, bottom),
        DVec2::new(right, bottom),
        DVec2::new(right, top - edge),
        DVec2::new(right - edge, top),
        DVec2::new(left + edge, top),
        DVec2::new(left, top - edge),
    ];
    let mut open = run.to_vec();
    if ring && let Some(&first) = run.first() {
        open.push(first);
    }
    let length: f64 = open.windows(2).map(|p| flat(p[0], p[1])).sum();
    let how = Sweep {
        closed: false,
        ..*how
    };
    let mut body = Body::default();
    if length <= JOINT * 2.0 {
        return Ok(body);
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
        add(&mut body, profile::sweep(&slab, &part, &how)?);
    }
    Ok(body)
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
fn right_of(way: DVec3) -> DVec3 {
    DVec3::new(-way.z, 0.0, way.x)
}

/// A solid through `stations` (each a point on the ground and its right,
/// a profile's X), with `outlines[i]` (closed, anticlockwise, all with as
/// many points) standing at each: flat sides between them, open ends (it
/// meets swept pieces there), and one convex piece to collide as between
/// each two stations.
fn loft(stations: &[(DVec3, DVec3)], outlines: &[Vec<DVec2>], tile: f64) -> Body {
    let mut body = Body::default();
    let world = |(at, right): (DVec3, DVec3), p: DVec2| at + right * p.x + DVec3::Y * p.y;
    let mut along = 0.0;
    for i in 0..stations.len().saturating_sub(1) {
        let (a, b) = (stations[i], stations[i + 1]);
        let step = flat(a.0, b.0);
        let (pa, pb) = (&outlines[i], &outlines[i + 1]);
        let n = pa.len();
        let mut round = 0.0;
        for j in 0..n {
            let k = (j + 1) % n;
            let quad = [
                world(a, pa[j]),
                world(a, pa[k]),
                world(b, pb[k]),
                world(b, pb[j]),
            ];
            let edge = pa[j].distance(pa[k]);
            // The face of the first triangle (a j, b k, a k), or the
            // second's where that one has no area.
            let normal = (quad[2] - quad[0])
                .cross(quad[1] - quad[0])
                .try_normalize()
                .or_else(|| (quad[3] - quad[0]).cross(quad[2] - quad[0]).try_normalize())
                .unwrap_or(DVec3::Y);
            let uv = [
                [along, round],
                [along, round + edge],
                [along + step, round + edge],
                [along + step, round],
            ];
            let base = body.positions.len() as u32;
            for (q, uv) in quad.iter().zip(uv) {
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
                .map(|&p| world(a, p))
                .chain(pb.iter().map(|&p| world(b, p)))
                .map(|q| [q.x as f32, q.y as f32, q.z as f32])
                .collect(),
        );
        along += step;
    }
    body
}

/// How far a corner's curb is dropped `along` units round its arc
/// (`length` long), 0 to 1: fully at the ramp's middle [`RAMP_WIDTH`],
/// easing back up over a [`RAMP_FLARE`] each side.
fn drop_at(along: f64, length: f64) -> f64 {
    let middle = length / 2.0;
    let off = (along - middle).abs() - RAMP_WIDTH / 2.0;
    if off <= 0.0 {
        1.0
    } else {
        let t = (1.0 - off / RAMP_FLARE).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
}

/// Units of arc a corner needs for a curb ramp: the ramp, its flares and
/// a little curb left each side.
pub(crate) fn ramp_needs() -> f64 {
    RAMP_WIDTH + 2.0 * RAMP_FLARE + 2.0
}

/// The stretch of a corner's arc (`length` long) a ramp takes, or `None`
/// where the corner is too short for one.
pub(crate) fn ramp_stretch(length: f64) -> Option<(f64, f64)> {
    if length < ramp_needs() {
        return None;
    }
    let half = RAMP_WIDTH / 2.0 + RAMP_FLARE;
    Some((length / 2.0 - half, length / 2.0 + half))
}

/// A curb ramp at a corner: along `round` (the arc at the gutter's face,
/// flat, the corner's block on its right) between `from` and `to` units,
/// the corner's curb (`curb`, its profile: X from the curb's face into the
/// block, Y up from the road's line) dropped to a lip above the gutter at
/// `gutter_face` (the gutter's height at the curb's face) and the
/// sidewalk behind it, `walk` units deep with its top at `curb_top`,
/// sloping down to the dropped curb at 1:12, its sides flared. Returns
/// the curb, the sidewalk and the tactile pad, as pieces of `path`'s.
#[allow(clippy::too_many_arguments)]
pub(crate) fn corner_ramp(
    round: &[DVec3],
    (from, to): (f64, f64),
    curb: &[DVec2],
    gutter_face: f64,
    curb_top: f64,
    walk: f64,
    bottom: f64,
    pieces: &mut Vec<Piece>,
    looks: impl Fn(&'static str) -> Piece,
) {
    let length: f64 = round.windows(2).map(|p| flat(p[0], p[1])).sum();
    let lip = gutter_face + LIP;
    let rise = curb_top - lip;
    if rise <= 0.0 || walk <= 0.0 {
        return;
    }
    let run = (rise * RAMP_SLOPE).min(walk * RAMP_MOST);
    let back = f64::from(CURB_WIDTH) + walk;
    let count = ((to - from) / RAMP_STEP).ceil().max(1.0) as usize;
    let mut stations = Vec::with_capacity(count + 1);
    let mut curbs = Vec::with_capacity(count + 1);
    let mut walks = Vec::with_capacity(count + 1);
    for k in 0..=count {
        let along = from + (to - from) * k as f64 / count as f64;
        let (at, way) = at_along(round, along);
        stations.push((at, right_of(way)));
        let drop = drop_at(along, length);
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
    let curb_body = loft(&stations, &curbs, tile);
    let walk_body = loft(&stations, &walks, tile);
    for (name, body) in [("Curbs", curb_body), ("Sidewalks", walk_body)] {
        if let Some(have) = pieces.iter_mut().find(|p| p.name == name) {
            add(&mut have.body, body);
        } else {
            let mut piece = looks(name);
            piece.body = body;
            pieces.push(piece);
        }
    }
    let pad = tactile_pad(round, length, lip, curb_top, run);
    put(
        pieces,
        "TactilePads",
        pad,
        Material::Plastic,
        TACTILE_YELLOW,
        false,
    );
}

/// The yellow truncated dome pad at the foot of a corner's ramp, on its
/// sloped surface (from `lip` behind the curb up to `curb_top` over
/// `run`), across the ramp's level middle.
fn tactile_pad(round: &[DVec3], length: f64, lip: f64, curb_top: f64, run: f64) -> Body {
    let cw = f64::from(CURB_WIDTH);
    let (x0, x1) = (
        cw + PAD_BEHIND,
        (cw + PAD_BEHIND + PAD_DEPTH).min(cw + run - 0.1),
    );
    if x1 <= x0 {
        return Body::default();
    }
    let surface = |x: f64| lip + (curb_top - lip) * ((x - cw) / run).clamp(0.0, 1.0);
    let middle = length / 2.0;
    let (a, b) = (
        middle - RAMP_WIDTH / 2.0 + 0.1,
        middle + RAMP_WIDTH / 2.0 - 0.1,
    );
    let count = ((b - a) / RAMP_STEP).ceil().max(1.0) as usize;
    let mut stations = Vec::new();
    let mut outlines = Vec::new();
    for k in 0..=count {
        let along = a + (b - a) * k as f64 / count as f64;
        let (at, way) = at_along(round, along);
        stations.push((at, right_of(way)));
        outlines.push(vec![
            DVec2::new(x0, surface(x0) - 0.02),
            DVec2::new(x1, surface(x1) - 0.02),
            DVec2::new(x1, surface(x1) + PAD_RISE),
            DVec2::new(x0, surface(x0) + PAD_RISE),
        ]);
    }
    let mut body = loft(&stations, &outlines, 2.0);
    body.pieces.clear();
    // The domes, in rows across the ramp and up it.
    let across = ((b - a - DOME_PITCH) / DOME_PITCH).floor().max(0.0) as usize + 1;
    let up = ((x1 - x0 - DOME_PITCH) / DOME_PITCH).floor().max(0.0) as usize + 1;
    let start_a = a + (b - a - (across - 1) as f64 * DOME_PITCH) / 2.0;
    let start_x = x0 + (x1 - x0 - (up - 1) as f64 * DOME_PITCH) / 2.0;
    for i in 0..across {
        let (at, way) = at_along(round, start_a + i as f64 * DOME_PITCH);
        let right = right_of(way);
        for j in 0..up {
            let x = start_x + j as f64 * DOME_PITCH;
            let foot = at + right * x + DVec3::Y * (surface(x) + PAD_RISE - 0.004);
            add(&mut body, dome(foot));
        }
    }
    body
}

/// One truncated dome standing on `foot`: a six-sided frustum.
fn dome(foot: DVec3) -> Body {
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

/// Cast iron tree grates in `path`'s paver strip along `open` (`length`
/// units, the line on its `left` or right), one every `spacing` units
/// along each of `runs` (the stretches the strip is laid), from `inner`
/// to `outer` units out at `top`, each over a pit of mulch. Returns the
/// grates and pits, and the stretches the strip must leave open for them.
#[allow(clippy::too_many_arguments)]
pub(crate) fn tree_grates(
    open: &[DVec3],
    runs: &[(f64, f64)],
    spacing: f64,
    (inner, outer): (f64, f64),
    top: f64,
    bottom: f64,
    left: bool,
    pieces: &mut Vec<Piece>,
) -> Vec<(f64, f64)> {
    let mut holes = Vec::new();
    let size = GRATE.min(outer - inner - 0.1);
    if spacing <= size + 1.0 || size < 1.5 {
        return holes;
    }
    let middle = (inner + outer) / 2.0 * if left { -1.0 } else { 1.0 };
    let half = size / 2.0;
    for &(a, b) in runs {
        // Spots centred in the run, a whole spacing apart, each with room.
        let room = b - a - size - 2.0;
        if room < 0.0 {
            continue;
        }
        let count = (room / spacing).floor() as usize + 1;
        let start = a + (b - a - (count - 1) as f64 * spacing) / 2.0;
        for k in 0..count {
            let along = start + k as f64 * spacing;
            let (at, way) = at_along(open, along);
            let right = right_of(way);
            let center = DVec3::new(at.x, 0.0, at.z) + right * middle;
            let ground = |p: DVec3| DVec3::new(p.x, at.y, p.z);
            let center = ground(center);
            put(
                pieces,
                "TreeGrates",
                grate(center + DVec3::Y * top, right, way, half),
                Material::Metal,
                CAST_IRON,
                true,
            );
            let pit = crate::road_props::cuboid(
                center + DVec3::Y * ((top - PIT_DEPTH + bottom) / 2.0),
                [right, DVec3::Y, -way],
                [half, (top - PIT_DEPTH - bottom) / 2.0, half],
            );
            put(pieces, "TreePits", pit, Material::Wood, MULCH, true);
            holes.push((along - half, along + half));
        }
    }
    holes
}

/// One grate, its top at `top_center`, `half` units each way: a frame,
/// rings of bars round a round opening, ribs, in two halves.
fn grate(top_center: DVec3, right: DVec3, way: DVec3, half: f64) -> Body {
    let mut body = Body::default();
    let axes = [right, DVec3::Y, -way];
    let mid = top_center - DVec3::Y * (GRATE_DEPTH / 2.0);
    // A bar from (x0, z0) to (x1, z1) in the grate's plane (X right, Z
    // along).
    let mut bar = |x0: f64, x1: f64, z0: f64, z1: f64, depth: f64| {
        let (cx, cz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
        let (hx, hz) = ((x1 - x0).abs() / 2.0, (z1 - z0).abs() / 2.0);
        if hx < 1e-3 || hz < 1e-3 {
            return;
        }
        let at = mid + right * cx + way * cz + DVec3::Y * (GRATE_DEPTH - depth) / 2.0;
        add(
            &mut body,
            crate::road_props::cuboid(at, axes, [hx, depth / 2.0, hz]),
        );
    };
    let f = GRATE_FRAME;
    // The frame (the angle it sits in).
    bar(-half, half, half - f, half, GRATE_DEPTH);
    bar(-half, half, -half, -half + f, GRATE_DEPTH);
    bar(-half, -half + f, -half + f, half - f, GRATE_DEPTH);
    bar(half - f, half, -half + f, half - f, GRATE_DEPTH);
    // Each half's straight edge along the split.
    let s = GRATE_SPLIT / 2.0;
    for sign in [-1.0, 1.0] {
        let (z0, z1) = (sign * s, sign * (s + f * 0.6));
        let (x0, x1) = (-half + f, -GRATE_OPENING);
        bar(x0, x1, z0.min(z1), z0.max(z1), GRATE_DEPTH);
        bar(-x1, -x0, z0.min(z1), z0.max(z1), GRATE_DEPTH);
    }
    // Square rings of bars round the opening, split across the middle.
    let mut r = GRATE_OPENING + GRATE_BAR;
    let thin = GRATE_DEPTH * 0.8;
    while r + GRATE_BAR <= half - f + 1e-6 {
        let (a, b) = (r - GRATE_BAR, r);
        bar(-b, b, a, b, thin);
        bar(-b, b, -b, -a, thin);
        for sign in [-1.0, 1.0] {
            let (z0, z1) = (sign * s, sign * a);
            bar(-b, -a, z0.min(z1), z0.max(z1), thin);
            bar(a, b, z0.min(z1), z0.max(z1), thin);
        }
        r += GRATE_BAR + GRATE_SLOT;
    }
    // Ribs from the opening out to the frame, under the rings.
    let rib = 0.05;
    for sign in [-1.0f64, 1.0] {
        let (z0, z1) = (sign * GRATE_OPENING, sign * (half - f));
        bar(-rib, rib, z0.min(z1), z0.max(z1), GRATE_DEPTH * 0.6);
    }
    bar(GRATE_OPENING, half - f, -rib, rib, GRATE_DEPTH * 0.6);
    bar(-(half - f), -GRATE_OPENING, -rib, rib, GRATE_DEPTH * 0.6);
    // One piece to collide as: the grate's slab.
    body.pieces.clear();
    let mut hull = Vec::with_capacity(8);
    for sx in [-1.0, 1.0] {
        for sy in [-1.0, 1.0] {
            for sz in [-1.0, 1.0] {
                let p = mid
                    + right * (sx * half)
                    + DVec3::Y * (sy * GRATE_DEPTH / 2.0)
                    + way * (sz * half);
                hull.push([p.x as f32, p.y as f32, p.z as f32]);
            }
        }
    }
    body.pieces.push(hull);
    body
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
