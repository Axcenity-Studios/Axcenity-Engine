//! What a PlanRoof makes (world building stage 4): a roof over the
//! outside of the plan's walls, whatever their shape.
//!
//! A roof stands on the walls' tops. Its slopes rise `Pitch` degrees from
//! the walls' outer faces, so they pass over the walls' top outer edges,
//! and run on past them by `Overhang` as eaves.
//!
//! - **Flat**: one slab over the walls and the overhang.
//! - **Shed**: one slope, rising from the longest wall across the plan,
//!   with the walls filled up under it.
//! - **Hip**: every wall's slope rises inwards until it meets the others:
//!   the straight skeleton of the outline, worked out by shrinking it
//!   ([`slopes`]): every edge moves in at the same speed, a vertex runs
//!   along the bisector of its two edges, and the outline is split where a
//!   reflex corner reaches another edge, until nothing is left. Each edge
//!   sweeps a face of the roof.
//! - **Gable**: the same with the outline's short ends standing still
//!   (an edge shorter than both its neighbours, with both its corners
//!   convex), so the slopes meet in a ridge over them and the ends are
//!   filled with wall up to the ridge.
//!
//! The roof's faces are cut into triangles, each a wedge pair `Thickness`
//! thick; the filled gable ends are as thick as the walls.

use super::roof_shapes::{self, Profile, is_upright};
use super::*;

/// The most steps [`slopes`] takes: each one at least removes a corner or
/// splits the outline.
const MOST_STEPS: usize = 400;

/// The shape of a PlanRoof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoofShape {
    Flat,
    Shed,
    Gable,
    Hip,
    Gambrel,
    Mansard,
    Saltbox,
    DutchGable,
    ClippedGable,
    Pyramid,
}

impl RoofShape {
    pub const ALL: [RoofShape; 10] = [
        RoofShape::Flat,
        RoofShape::Shed,
        RoofShape::Gable,
        RoofShape::Hip,
        RoofShape::Gambrel,
        RoofShape::Mansard,
        RoofShape::Saltbox,
        RoofShape::DutchGable,
        RoofShape::ClippedGable,
        RoofShape::Pyramid,
    ];

    /// Its name, as `PlanRoofShape` has it.
    pub fn name(self) -> &'static str {
        match self {
            RoofShape::Flat => "Flat",
            RoofShape::Shed => "Shed",
            RoofShape::Gable => "Gable",
            RoofShape::Hip => "Hip",
            RoofShape::Gambrel => "Gambrel",
            RoofShape::Mansard => "Mansard",
            RoofShape::Saltbox => "Saltbox",
            RoofShape::DutchGable => "DutchGable",
            RoofShape::ClippedGable => "ClippedGable",
            RoofShape::Pyramid => "Pyramid",
        }
    }

    /// Its name as a person reads it.
    pub fn label(self) -> &'static str {
        match self {
            RoofShape::DutchGable => "Dutch Gable",
            RoofShape::ClippedGable => "Clipped Gable",
            other => other.name(),
        }
    }

    pub(super) fn of(value: Option<&Value>) -> RoofShape {
        match value {
            Some(Value::EnumItem(item)) => RoofShape::ALL
                .into_iter()
                .find(|shape| shape.name() == item.item)
                .unwrap_or(RoofShape::Gable),
            _ => RoofShape::Gable,
        }
    }
}

/// What's under a roof's eaves (`PlanRoofEaves`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnderEaves {
    /// A level soffit board from the fascia back to the wall.
    Boxed,
    /// The rafters' tails showing under the slope, 2 units apart.
    Open,
    /// Only the slope's underside.
    Plain,
}

impl UnderEaves {
    pub const ALL: [UnderEaves; 3] = [UnderEaves::Boxed, UnderEaves::Open, UnderEaves::Plain];

    /// Its name, as `PlanRoofEaves` has it.
    pub fn name(self) -> &'static str {
        match self {
            UnderEaves::Boxed => "Boxed",
            UnderEaves::Open => "Open",
            UnderEaves::Plain => "Plain",
        }
    }

    pub(super) fn of(value: Option<&Value>) -> UnderEaves {
        match value {
            Some(Value::EnumItem(item)) => UnderEaves::ALL
                .into_iter()
                .find(|under| under.name() == item.item)
                .unwrap_or(UnderEaves::Boxed),
            _ => UnderEaves::Boxed,
        }
    }
}

/// One PlanRoof, on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Roof {
    pub id: InstanceId,
    pub shape: RoofShape,
    /// Radians. A gambrel's or mansard's upper slopes.
    pub pitch: f32,
    /// How high its peak stands over its eaves' foot (the walls' tops);
    /// 0 lets `pitch` set it.
    pub height: f32,
    /// Degrees a gambrel's or mansard's lower slopes rise; 0 for the
    /// shape's own.
    pub lower_pitch: f32,
    /// How high over the walls' tops a gambrel's or mansard's slopes
    /// bend, a Dutch gable's small gables start or a clipped gable's
    /// hips start; 0 for the shape's own share of its height.
    pub break_height: f32,
    /// How high a flat roof's parapet stands over its deck (0: none, a
    /// slab out over the walls).
    pub parapet: f32,
    pub overhang: f32,
    pub thickness: f32,
    pub material: Material,
    /// A material file it's drawn with instead, if any.
    pub variant: Option<String>,
    pub color: Color3,
    /// The height it stands on, above the plan's ground; 0 is the top of
    /// the lowest wall round what it covers.
    pub base: f32,
    /// A fascia board along its eaves (and round a flat roof's edge).
    pub fascia: bool,
    /// Gutters along its eaves, with downspouts down the walls.
    pub gutters: bool,
    /// A concrete splash block on the ground under each downspout.
    pub splash_blocks: bool,
    /// What's under its eaves.
    pub under_eaves: UnderEaves,
    /// Caps along its ridges and hips.
    pub ridge_caps: bool,
    /// Metal flashing down its valleys.
    pub flashing: bool,
    /// Brackets (corbels) under its eaves, if it has a model for them.
    pub brackets: Option<super::Brackets>,
    /// An ornament at each gable's peak, if it has a model for one.
    pub gable_accent: Option<super::GableAccent>,
    // Roofing materials:
    /// What covers it: shingles, tiles, slate, metal... (`roofing.rs`).
    pub covering: super::roofing::Covering,
    // Belly band:
    /// A trim band across each gable's foot, over the joint between the
    /// gable's finish and the wall's (`gables::belly_bands`).
    pub belly_band: bool,
    /// The materials and colours chosen for its trim and flashing
    /// (`roof_trim.rs`).
    pub trim: super::roof_trim::RoofTrim,
    // Gutter layout:
    /// How its gutters and downspouts are laid out (`roof_edges.rs`).
    pub gutter_layout: super::roof_edges::GutterLayout,
    // Drawn roofs:
    /// The outline it covers, drawn by hand (`Outline`; anticlockwise, as
    /// the plan's outlines are); empty for the walls' or its rooms'.
    pub outline: Vec<Vec2>,
    // Downspout heads and straps:
    /// What its downspouts have at the top of their run down the wall and
    /// what holds them to it (`hoppers.rs`).
    pub downspouts: super::hoppers::Fittings,
    // Roof handles:
    /// The edges chosen as gable ends, by a point on each (`GableEnds`);
    /// none for the short ends, worked out ([`gable_ends`]).
    pub gable_points: Option<Vec<Vec2>>,
    // Roof joins:
    /// Where its outline runs along a wall rising above it, another
    /// roof's beyond (a porch roof against the house): its slope rises to
    /// the wall there, flashed to it (`roof_joins.rs`, which sets it).
    pub against: Vec<[Vec2; 2]>,
}

/// The height `roof` stands on: its own `base`, or the top of the lowest
/// wall under the edges of `outlines` (the plan's wall height if none is
/// found there).
pub fn roof_base(plan: &Plan, outlines: &[Vec<Vec2>], roof: &Roof) -> f32 {
    if roof.base > 0.0 {
        return roof.base;
    }
    let under = |a: Vec2, b: Vec2| {
        let middle = (a + b) / 2.0;
        plan.walls
            .iter()
            .filter(|wall| {
                let d = wall.direction();
                let along = (middle - wall.start).dot(d);
                along > -JOIN
                    && along < wall.length() + JOIN
                    && (middle - wall.start).perp_dot(d).abs() < JOIN
            })
            .map(|wall| wall.height)
            .fold(None, |low: Option<f32>, h| {
                Some(low.map_or(h, |l| l.min(h)))
            })
    };
    outlines
        .iter()
        .flat_map(|outline| {
            let n = outline.len();
            (0..n).filter_map(move |i| under(outline[i], outline[(i + 1) % n]))
        })
        .fold(None, |low: Option<f32>, h| {
            Some(low.map_or(h, |l| l.min(h)))
        })
        .unwrap_or(plan.settings.wall_height)
}

/// `outline` without corners where it runs straight on (a T-join on an
/// outside wall).
pub(super) fn straightened(outline: &[Vec2]) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = outline.to_vec();
    loop {
        let n = out.len();
        if n <= 3 {
            return out;
        }
        let straight = (0..n).find(|&i| {
            let (prev, here, next) = (out[(i + n - 1) % n], out[i], out[(i + 1) % n]);
            let (a, b) = (
                (here - prev).normalize_or_zero(),
                (next - here).normalize_or_zero(),
            );
            a.perp_dot(b).abs() < 1e-4 && a.dot(b) > 0.0
        });
        match straight {
            Some(i) => {
                out.remove(i);
            }
            None => return out,
        }
    }
}

/// Which edges of `outline` (anticlockwise; edge `i` from corner `i` to
/// the next) are a gable roof's ends: an edge between two outside
/// corners no longer than the wing it ends runs deep. A side beside it
/// running on to an outside corner is that deep; one that stops at an
/// inside corner (an L's main wing's side, running only to the inside
/// corner) is as deep as the outline is behind the end (measured by that
/// side alone, the main wing's end was a hip when its side was shorter
/// than the wing is wide).
pub fn gable_ends(outline: &[Vec2]) -> Vec<bool> {
    let n = outline.len();
    let edge = |i: usize| outline[(i + 1) % n] - outline[i % n];
    let convex = |i: usize| edge((i + n - 1) % n).perp_dot(edge(i)) > 0.0;
    // How far the outline reaches in behind edge `i`.
    let behind = |i: usize| {
        let inward = edge(i).normalize_or_zero().perp();
        outline
            .iter()
            .map(|p| (*p - outline[i]).dot(inward))
            .fold(0.0f32, f32::max)
    };
    let mut ends: Vec<bool> = (0..n)
        .map(|i| {
            let (before, after) = ((i + n - 1) % n, (i + 1) % n);
            let deep = |side: usize, far_corner: usize| {
                if convex(far_corner) {
                    edge(side).length()
                } else {
                    edge(side).length().max(behind(i))
                }
            };
            let length = edge(i).length();
            convex(i)
                && convex(after)
                && length <= deep(before, before) + 1e-3
                && length <= deep(after, (after + 1) % n) + 1e-3
        })
        .collect();
    // Two ends side by side (a square): keep the first of them.
    for i in 0..n {
        if ends[i] && ends[(i + 1) % n] && (i + 1) % n != 0 {
            ends[(i + 1) % n] = false;
        }
    }
    if n > 1 && ends[0] && ends[n - 1] {
        ends[0] = false;
    }
    ends
}

/// A corner of the shrinking outline: where it is, and the edge of the
/// first outline the edge from it lies on.
#[derive(Clone, Copy, Debug)]
struct Corner {
    at: Vec2,
    edge: usize,
}

/// A triangle of the roof, its corners on the plan with how far in they
/// are (in units of slope), and the edge of the outline whose slope it's
/// on.
pub type Slope = ([(Vec2, f32); 3], usize);

/// The faces each edge of `outline` (anticlockwise) sweeps as it moves in
/// at its speed (`speeds`, 1 for a slope, 0 for an edge that stands
/// still), until the outline is gone: as triangles.
pub fn slopes(outline: &[Vec2], speeds: &[f32]) -> Vec<Slope> {
    slopes_staged(outline, &[(0.0, speeds.to_vec())])
}

/// [`slopes`] with the edges' speeds changing on the way in: `stages`
/// are each the time it starts at (the first at 0) and the speeds from
/// then on. The skeleton stops at each stage's start, so no face's
/// triangle reaches across one (a profile's bend, `roof_shapes.rs`).
pub fn slopes_staged(outline: &[Vec2], stages: &[(f32, Vec<f32>)]) -> Vec<Slope> {
    let n = outline.len();
    if n < 3 || stages.is_empty() || stages.iter().any(|(_, s)| s.len() != n) {
        return Vec::new();
    }
    let direction: Vec<Vec2> = (0..n)
        .map(|i| (outline[(i + 1) % n] - outline[i]).normalize_or_zero())
        .collect();
    let normal: Vec<Vec2> = direction.iter().map(|d| d.perp()).collect();
    let (low, high) = outline.iter().fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(low, high), p| (low.min(*p), high.max(*p)),
    );
    let eps = (high - low).max_element().max(1.0) * 1e-4;
    let mut fronts: Vec<Vec<Corner>> = vec![
        (0..n)
            .map(|i| Corner {
                at: outline[i],
                edge: i,
            })
            .collect(),
    ];
    let mut out = Vec::new();
    let mut time = 0.0;
    for _ in 0..MOST_STEPS {
        fronts.retain(|front| front.len() >= 3);
        if fronts.is_empty() {
            break;
        }
        let stage = stages
            .iter()
            .rposition(|(from, _)| *from <= time + 1e-5)
            .unwrap_or(0);
        let speeds = &stages[stage].1;
        let next_stage = stages.get(stage + 1).map(|(from, _)| *from);
        // How fast each corner moves: in at its two edges' speeds.
        let velocities: Vec<Vec<Vec2>> = fronts
            .iter()
            .map(|front| {
                let m = front.len();
                (0..m)
                    .map(|k| {
                        let (a, b) = (front[(k + m - 1) % m].edge, front[k].edge);
                        velocity((normal[a], speeds[a]), (normal[b], speeds[b]))
                    })
                    .collect()
            })
            .collect();
        // The next event: an edge shrinking away, or a reflex corner
        // reaching another edge.
        let mut step = f32::INFINITY;
        for (front, velocity) in fronts.iter().zip(&velocities) {
            let m = front.len();
            for k in 0..m {
                let next = (k + 1) % m;
                let d = direction[front[k].edge];
                let length = (front[next].at - front[k].at).dot(d);
                let closing = (velocity[next] - velocity[k]).dot(d);
                if closing < -1e-6 && length > 0.0 {
                    step = step.min(length / -closing);
                }
                if !reflex(front, k) {
                    continue;
                }
                for j in 0..m {
                    if j == k || (j + 1) % m == k {
                        continue;
                    }
                    let e = front[j].edge;
                    let gap = (front[k].at - front[j].at).dot(normal[e]);
                    let closing = speeds[e] - velocity[k].dot(normal[e]);
                    if gap <= eps || closing <= 1e-6 {
                        continue;
                    }
                    let when = gap / closing;
                    let hit = front[k].at + velocity[k] * when;
                    let (a, b) = (
                        front[j].at + velocity[j] * when,
                        front[(j + 1) % m].at + velocity[(j + 1) % m] * when,
                    );
                    let along = direction[e];
                    let span = (b - a).dot(along);
                    let s = (hit - a).dot(along);
                    if span > eps && s >= -eps && s <= span + eps {
                        step = step.min(when);
                    }
                }
            }
        }
        if let Some(from) = next_stage {
            step = step.min(from - time);
        }
        if !step.is_finite() {
            break;
        }
        let step = step.max(0.0);
        // Each edge sweeps a band from where it is to where it gets to.
        let mut moved = Vec::new();
        for (front, velocity) in fronts.iter().zip(&velocities) {
            let m = front.len();
            let after: Vec<Corner> = front
                .iter()
                .zip(velocity)
                .map(|(corner, v)| Corner {
                    at: corner.at + *v * step,
                    edge: corner.edge,
                })
                .collect();
            for k in 0..m {
                let next = (k + 1) % m;
                let edge = front[k].edge;
                let (a, b) = ((front[k].at, time), (front[next].at, time));
                let (c, d) = ((after[next].at, time + step), (after[k].at, time + step));
                for triangle in [[a, b, c], [a, c, d]] {
                    if (triangle[1].0 - triangle[0].0)
                        .perp_dot(triangle[2].0 - triangle[0].0)
                        .abs()
                        > eps * eps
                        || speeds[edge] == 0.0
                    {
                        out.push((triangle, edge));
                    }
                }
            }
            moved.push(after);
        }
        time += step;
        fronts = moved
            .into_iter()
            .flat_map(|front| tidy(front, &direction, &normal, eps))
            .collect();
    }
    out
}

/// Whether the corner `k` of `front` turns right (reflex, going
/// anticlockwise).
fn reflex(front: &[Corner], k: usize) -> bool {
    let m = front.len();
    let (prev, here, next) = (
        front[(k + m - 1) % m].at,
        front[k].at,
        front[(k + 1) % m].at,
    );
    (here - prev).perp_dot(next - here) < -1e-9
}

/// How fast a corner between an edge `a` and the next, `b` (each its
/// inward normal and speed) moves so it stays on both.
pub(super) fn velocity((na, wa): (Vec2, f32), (nb, wb): (Vec2, f32)) -> Vec2 {
    let det = na.perp_dot(nb);
    if det.abs() < 1e-6 {
        // Running straight on: in with the edge.
        return if na.dot(nb) > 0.0 {
            na * wa.max(wb)
        } else {
            Vec2::ZERO
        };
    }
    Vec2::new((wa * nb.y - wb * na.y) / det, (na.x * wb - nb.x * wa) / det)
}

/// `front` after a step: split where a reflex corner reached another edge,
/// corners that met made one, and what's left with no area dropped.
fn tidy(front: Vec<Corner>, direction: &[Vec2], normal: &[Vec2], eps: f32) -> Vec<Vec<Corner>> {
    let mut front = front;
    // Corners that met.
    loop {
        let m = front.len();
        if m < 3 {
            return Vec::new();
        }
        let Some(k) = (0..m).find(|&k| front[k].at.distance(front[(k + 1) % m].at) <= eps * 4.0)
        else {
            break;
        };
        let next = (k + 1) % m;
        // The edge from `k` shrank away; `k` takes the next one's.
        front[k].edge = front[next].edge;
        front[k].at = (front[k].at + front[next].at) / 2.0;
        front.remove(next);
    }
    // Spikes: an edge doubling back on the one before.
    loop {
        let m = front.len();
        if m < 3 {
            return Vec::new();
        }
        let spike = (0..m).find(|&k| {
            let (prev, here, next) = (
                front[(k + m - 1) % m].at,
                front[k].at,
                front[(k + 1) % m].at,
            );
            let (a, b) = (here - prev, next - here);
            a.perp_dot(b).abs() <= eps * (a.length() + b.length()) && a.dot(b) < 0.0
        });
        let Some(k) = spike else {
            break;
        };
        front.remove(k);
    }
    // A reflex corner on another edge: split there.
    let m = front.len();
    for k in 0..m {
        if !reflex(&front, k) {
            continue;
        }
        for j in 0..m {
            if j == k || (j + 1) % m == k {
                continue;
            }
            let e = front[j].edge;
            let (a, b) = (front[j].at, front[(j + 1) % m].at);
            let gap = (front[k].at - a).dot(normal[e]);
            let s = (front[k].at - a).dot(direction[e]);
            if gap.abs() > eps * 4.0 || s < -eps || s > (b - a).dot(direction[e]) + eps {
                continue;
            }
            // `k` to `j`, then back along `j`'s edge to `k`; and a copy of
            // `k` on `j`'s edge, on to `k`'s neighbour before it.
            let mut first = Vec::new();
            let mut i = k;
            loop {
                first.push(front[i]);
                if i == j {
                    break;
                }
                i = (i + 1) % m;
            }
            let mut second = vec![Corner {
                at: front[k].at,
                edge: e,
            }];
            let mut i = (j + 1) % m;
            while i != k {
                second.push(front[i]);
                i = (i + 1) % m;
            }
            return [first, second]
                .into_iter()
                .flat_map(|part| tidy(part, direction, normal, eps))
                .collect();
        }
    }
    let points: Vec<Vec2> = front.iter().map(|c| c.at).collect();
    if area(&points).abs() / 2.0 <= eps {
        return Vec::new();
    }
    vec![front]
}

/// `outline` (anticlockwise) with each edge moved out by its amount in
/// `amounts`, its corners where the moved edges meet.
fn grown(outline: &[Vec2], amounts: &[f32]) -> Vec<Vec2> {
    let n = outline.len();
    let normal = |i: usize| {
        (outline[(i + 1) % n] - outline[i])
            .normalize_or_zero()
            .perp()
    };
    (0..n)
        .map(|k| {
            let before = (k + n - 1) % n;
            outline[k] - velocity((normal(before), amounts[before]), (normal(k), amounts[k]))
        })
        .collect()
}

/// A pitched roof's slopes over one outline: the outline moved out to
/// where they start (`outer`), which of its edges are gable ends at the
/// foot, the faces each edge sweeps, how high the roof is how far in
/// (`profile`) and how fast each edge moves in at the foot (`speeds`, 1
/// for most; a saltbox's back and a pyramid's sides differ).
pub(super) struct Pitched {
    pub outer: Vec<Vec2>,
    pub ends: Vec<bool>,
    pub faces: Vec<Slope>,
    pub profile: Profile,
    pub speeds: Vec<f32>,
    /// When each edge's speed changes on the way in (the first at 0,
    /// `speeds`), as `slopes_staged` took them.
    pub stages: Vec<(f32, Vec<f32>)>,
}

/// `roof`'s slopes over `outline` (straightened, anticlockwise), its
/// walls `half` thick each side: from the walls' outer faces, run on past
/// the gable ends by the overhang (the rakes).
pub(super) fn pitched(outline: &[Vec2], roof: &Roof, half: f32) -> Pitched {
    let gables = roof_shapes::gable_edges(roof, outline);
    // Roof joins: an edge against a wall it rises to is an end on every
    // shape, stopping at the wall's face.
    let against = super::roof_joins::against_edges(roof, outline);
    let ends = if roof_shapes::has_gable_feet(roof.shape) {
        gables.clone()
    } else {
        against.clone()
    };
    let rake = roof.overhang.max(0.0);
    let amounts: Vec<f32> = ends
        .iter()
        .zip(&against)
        .map(|(&end, &wall)| match (wall, end) {
            (true, _) => -half,
            (_, true) => half + rake,
            _ => half,
        })
        .collect();
    let outer = grown(outline, &amounts);
    let recipe = roof_shapes::recipe(&outer, roof, &gables, ends);
    let faces = slopes_staged(&outer, &recipe.stages);
    Pitched {
        outer,
        ends: recipe.ends,
        faces,
        profile: recipe.profile,
        speeds: recipe.stages[0].1.clone(),
        stages: recipe.stages,
    }
}

/// Units a parapet's coping reaches past the wall's faces each side, and
/// how thick it is.
const COPING: (f32, f32) = (0.1, 0.12);

/// A flat roof inside a parapet (`roof.parapet` > 0): the deck on the
/// walls, the walls carried on up round it by the parapet in their outside
/// look (`gables::gable_look`) under a metal coping, and a scupper through
/// the parapet near the end of the longest wall, draining into a
/// downspout (`roof_edges::downspout`) if the roof has gutters.
fn parapet_blocks(
    out: &mut Vec<Block>,
    plan: &Plan,
    roof: &Roof,
    outline: &[Vec2],
    top: f32,
    look: &Look,
) {
    let s = &plan.settings;
    let half = s.wall_thickness / 2.0;
    let thickness = roof.thickness.max(0.05);
    let n = outline.len();
    // The deck over the walls' middles: its edge is inside the parapet.
    out.extend(slab_blocks(
        "Roof",
        outline,
        top,
        thickness,
        is_rectangle(outline),
        look,
    ));
    let deck = top + thickness;
    let crown = deck + roof.parapet;
    let (outside, inside) = (grown(outline, &vec![half; n]), shrink(outline, half));
    let cope = COPING.0;
    let (cope_out, cope_in) = (
        grown(outline, &vec![half + cope; n]),
        shrink(outline, half + cope),
    );
    let metal = super::roof_trim::dressed(
        roof,
        super::roof_trim::TrimPart::Flashing,
        part(Material::Metal, s.trim_color, 0.0),
    );
    // A scupper through the parapet a little before the longest wall's
    // end, if that wall is long enough for one.
    let long = (0..n)
        .max_by(|&a, &b| {
            let length = |i: usize| outline[(i + 1) % n].distance(outline[i]);
            length(a).total_cmp(&length(b))
        })
        .unwrap_or(0);
    let (a, b) = (outline[long], outline[(long + 1) % n]);
    let along = (b - a).normalize_or_zero();
    let scupper = (a.distance(b) >= 3.0 * (half + 1.0)).then(|| b - along * (half + 1.0));
    // Each side a plain box from `outer` in to `inner`, so its bricks run
    // level (a mitred piece is wedge pairs, its bricks on end). At a square
    // corner one side runs on to the outside corner and the next butts
    // against it, so no faces lie in one plane; at any other corner both
    // run on to the far point of their mitre, each one's end hidden inside
    // the other.
    let square = |k: usize| {
        let d = |k: usize| (outline[k % n] - outline[(k + n - 1) % n]).normalize_or_zero();
        d(k).dot(d(k + 1)).abs() < 0.01
    };
    let side_box = |i: usize, outer: &[Vec2], inner: &[Vec2]| {
        let j = (i + 1) % n;
        let along = (outline[j] - outline[i]).normalize_or_zero();
        let inward = inner[i] - outer[i];
        let inward = inward - along * inward.dot(along);
        let at = |p: Vec2| (p - outer[i]).dot(along);
        let start = at(outer[i]).min(at(inner[i]));
        let (a, b) = (at(outer[j]), at(inner[j]));
        let end = if square(j) { a.min(b) } else { a.max(b) };
        let (p0, p1) = (outer[i] + along * start, outer[i] + along * end);
        [p0, p1, p1 + inward, p0 + inward]
    };
    // The scupper's channel through a side: open either side of it, under
    // it and over it.
    let gap = SCUPPER.0 / 2.0 + SCUPPER_SHEET;
    let hole = (deck - 0.005, deck + SCUPPER.1);
    let pieces = |side: [Vec2; 4], cut_here: bool| -> Vec<([Vec2; 4], f32, f32)> {
        let Some(at) = scupper.filter(|_| cut_here) else {
            return vec![(side, top, crown - top)];
        };
        let cut = |line: Vec2, to: Vec2| line + along * (to - line).dot(along);
        let [s0, s1, s2, s3] = side;
        let (o0, o1) = (cut(s0, at - along * gap), cut(s0, at + along * gap));
        let (i0, i1) = (cut(s3, at - along * gap), cut(s3, at + along * gap));
        let middle = [o0, o1, i1, i0];
        vec![
            ([s0, o0, i0, s3], top, crown - top),
            ([o1, s1, s2, i1], top, crown - top),
            (middle, top, hole.0 - top),
            (middle, hole.1, crown - hole.1),
        ]
    };
    for i in 0..n {
        let j = (i + 1) % n;
        let wall = super::gables::gable_look(plan, (outline[i], outline[j]));
        let through = (i == long).then_some(()).and(scupper).map(|at| {
            let x = (at - outline[i]).dot(along);
            ((x - gap, x + gap), hole)
        });
        // Over a finished wall: its inner half as a box, its outer half the
        // wall's skin and relief carried on up; else one box.
        let (side, face) =
            match parapet_face(plan, outline, (i, j), (top, crown), &outside, through) {
                Some(face) => (side_box(i, outline, &inside), face),
                None => (side_box(i, &outside, &inside), Vec::new()),
            };
        for (piece, from, tall) in pieces(side, i == long) {
            out.extend(slab_blocks(
                "Parapet",
                &piece,
                from,
                tall,
                is_rectangle(&piece),
                &wall,
            ));
        }
        out.extend(face);
        let cap = [cope_out[i], cope_out[j], cope_in[j], cope_in[i]];
        out.extend(slab_blocks(
            "Coping",
            &cap,
            crown,
            COPING.1,
            is_rectangle(&cap),
            &metal,
        ));
    }
    let Some(at) = scupper else {
        return;
    };
    // Its channel: a floor and two sides, open on top, through the
    // parapet and its lip out past the wall's face.
    let out_dir = -along.perp();
    let x = Vec3::new(along.x, 0.0, along.y);
    let z = x.cross(Vec3::Y);
    let rotation = Quat::from_mat3(&glam::Mat3::from_cols(x, Vec3::Y, z));
    let (wide, high) = SCUPPER;
    let sheet = SCUPPER_SHEET;
    let depth = s.wall_thickness + SCUPPER_LIP;
    let centre = at + out_dir * (SCUPPER_LIP / 2.0);
    let floor = lift(centre, deck + sheet / 2.0);
    out.push(Block {
        name: "Scupper",
        center: floor,
        rotation,
        size: Vec3::new(wide + 2.0 * sheet, sheet, depth),
        look: metal.clone(),
    });
    for side in [-1.0, 1.0] {
        let middle = centre + along * (side * (wide + sheet) / 2.0);
        out.push(Block {
            name: "Scupper",
            center: lift(middle, deck + high / 2.0),
            rotation,
            size: Vec3::new(sheet, high, depth),
            look: metal.clone(),
        });
    }
    if roof.gutters {
        // Down the wall from a head just under its lip, which always has
        // one to spill into.
        let face = at + out_dir * half;
        let head = lift(face + out_dir * super::roof_edges::OFF_WALL, deck - 0.05);
        super::roof_edges::downspout_with(
            out,
            plan,
            &super::roof_trim::gutter_look(plan, roof),
            &[head],
            out_dir,
            None,
            roof.splash_blocks,
            &roof.downspouts.with_a_head(),
        );
    }
}

/// A parapet's scupper channel: how wide and high it's open, how thick
/// its sheet is, and how far its lip reaches past the wall's face.
const SCUPPER: (f32, f32) = (0.6, 0.3);
const SCUPPER_SHEET: f32 = 0.03;
const SCUPPER_LIP: f32 = 0.15;

/// How far a wall piece `half` thick, centred on `outline`'s edges, runs
/// past `corner` along each edge so its outside face reaches the walls'
/// outside corner there: `half` at a square corner, more at a sharper
/// one (up to three times `half`), none where the outline turns in.
fn corner_reach(outline: &[Vec2], corner: usize, half: f32) -> f32 {
    let n = outline.len();
    let before = (outline[corner] - outline[(corner + n - 1) % n]).normalize_or_zero();
    let after = (outline[(corner + 1) % n] - outline[corner]).normalize_or_zero();
    // Anticlockwise outlines turn left (perp_dot > 0) at their outside corners.
    let area: f32 = (0..n)
        .map(|i| outline[i].perp_dot(outline[(i + 1) % n]))
        .sum();
    let turn = before.perp_dot(after) * area.signum();
    if turn <= 0.0 {
        return 0.0;
    }
    let angle = turn.atan2(before.dot(after));
    (half * (angle / 2.0).tan()).min(3.0 * half)
}

/// How far a shed's `HighSideCap` turns down the high side's face.
const HIGH_CAP_DROP: f32 = 0.25;

/// A shed roof with no overhang's high side: a metal cap (`HighSideCap`,
/// in the flashing's look) over the slab's edge along each level edge
/// higher than the eave, lying on the roof's top a little way in and
/// turned down over its face, so a standing seam's raised seams end under
/// it instead of as a row of stubs against the sky.
fn high_side_cap(
    out: &mut Vec<Block>,
    roof: &Roof,
    (over, low): (&[Vec2], usize),
    on_top: &impl Fn(Vec2) -> f32,
) {
    let n = over.len();
    let eave = on_top(over[low]);
    let lift = |p: Vec2| Vec3::new(p.x, on_top(p), p.y);
    // Units: how far in over the roof it lies, how far down the face it
    // turns, and how thick it is.
    let (reach, drop, thick) = (0.3_f64, f64::from(HIGH_CAP_DROP), 0.025_f64);
    let raised = f64::from(roof.covering.seam_height()) + thick;
    let metal = super::roof_trim::flashing_look(roof);
    for k in (0..n).filter(|&k| k != low) {
        let (a, b) = (over[k], over[(k + 1) % n]);
        let (ya, yb) = (on_top(a), on_top(b));
        if (ya - yb).abs() > 1e-3 || ya < eave + 0.1 || a.distance(b) < 0.1 {
            continue;
        }
        // How fast the roof falls going in from this edge.
        let along = (b - a).normalize_or_zero();
        let inward = along.perp();
        let middle = (a + b) / 2.0;
        let fall = f64::from(on_top(middle) - on_top(middle + inward));
        // Drawn out to the path's right (out of the building) and up, in
        // from the edge as -X: seated 0.01 into the roof under its flange.
        let profile = [
            (-reach, -reach * fall - 0.01),
            (0.005, -0.01),
            (0.005, -drop),
            (0.005 + thick, -drop),
            (0.005 + thick, raised),
            (-reach, -reach * fall + raised),
        ]
        .map(|(x, y)| glam::DVec2::new(x, y));
        let path = [lift(a), lift(b)];
        let how = axcenity_mesh_edit::profile::Sweep {
            flip: true,
            ..super::sweeps::open()
        };
        out.extend(super::sweeps::swept(
            "HighSideCap",
            &profile,
            &path,
            &how,
            &metal,
        ));
    }
}

/// A shed roof's edges: its low eave like a gable roof's (fascia, gutter,
/// downspouts, soffit, `roof_edges::Eaves`), and a fascia board up each
/// rake and along the high side, its feet cut upright against the back
/// of the eave's fascia. `outline` is the walls' middles, `over` the
/// slab's edge (the outline out past the walls by the overhang), `low`
/// the eave's edge, `base` the walls' tops; `on_top` is how high the
/// roof's top is over a point.
fn shed_edges(
    out: &mut Vec<Block>,
    plan: &Plan,
    roof: &Roof,
    (outline, over, low, base): (&[Vec2], &[Vec2], usize, f32),
    on_top: impl Fn(Vec2) -> f32,
) {
    let n = outline.len();
    let half = plan.settings.wall_thickness / 2.0;
    let o = roof.overhang.max(0.0);
    if over.len() != n {
        return;
    }
    if o <= 0.01 {
        if roof.fascia {
            high_side_cap(out, roof, (over, low), &on_top);
        }
        return;
    }
    // Every edge but the low one ends at a rake, out past its wall by the
    // overhang (but at the face of a wall it's against, roof joins).
    let ends: Vec<bool> = (0..n).map(|i| i != low).collect();
    let against = super::roof_joins::against_edges(roof, outline);
    let amounts: Vec<f32> = ends
        .iter()
        .zip(&against)
        .map(|(&end, &wall)| match (wall, end) {
            (true, _) => -half,
            (_, true) => half + o,
            _ => half,
        })
        .collect();
    let outer = grown(outline, &amounts);
    let (a, b) = (outer[low], outer[(low + 1) % n]);
    let inward = (b - a).normalize_or_zero().perp();
    let edge_top = on_top(a - inward * o);
    let rise = (on_top(a + inward) - on_top(a)).max(0.0);
    let eaves = super::roof_edges::Eaves {
        outer: &outer,
        ends: &ends,
        overhang: o,
        top: edge_top,
        base,
        pitch: rise.atan(),
        porch: false,
        beside: &[],
        keep_out: &super::roof_keep_out::keep_outs(plan),
    };
    eaves.blocks(out, plan, roof);
    if !roof.fascia {
        return;
    }
    // Up the rake from the eave's end, along the high side and down the
    // other rake: the slab's edge, the far way round from the eave.
    // (Broken where it's against a wall: flashed there, roof joins.)
    let mut paths: Vec<Vec<Vec3>> = vec![Vec::new()];
    for k in 1..=n {
        let p = over[(low + k) % n];
        paths
            .last_mut()
            .into_iter()
            .for_each(|path| path.push(lift(p, on_top(p))));
        if k < n && against[(low + k) % n] {
            paths.push(Vec::new());
        }
    }
    // Each foot cut level at the fascia's foot too, not hanging below it.
    if let Some(path) = paths.first_mut().filter(|path| path.len() >= 2) {
        path.insert(0, super::roof_creases::level_foot(path[0], path[1]));
    }
    if let Some(path) = paths.last_mut().filter(|path| path.len() >= 2) {
        let last = path.len() - 1;
        path.push(super::roof_creases::level_foot(path[last], path[last - 1]));
    }
    let cut = Vec3::new(inward.x, 0.0, inward.y).as_dvec3();
    let how = axcenity_mesh_edit::profile::Sweep {
        flip: true,
        ends: Some([cut, cut]),
        ..super::sweeps::open()
    };
    let trim = super::roof_trim::rake_look(plan, roof);
    let fascia = super::sweeps::profile_of(axcenity_mesh_edit::profile::Moulding::Fascia);
    for path in paths.iter().filter(|path| path.len() >= 2) {
        out.extend(super::sweeps::swept("Rake", &fascia, path, &how, &trim));
    }
}

/// A gable end's `triangles` (on the walls' middle line over the
/// outline edge `ends`, `inward` pointing into the building), a wall
/// thick: its outer half in the wall's outside finish
/// (`gables::gable_look`), its inner half (`GableInside`, over `inner`
/// where that half reaches less far) as the wall looks from the room
/// under it (`gables::gable_inside_look`), so a room open to its roof
/// doesn't show the brick or siding.
fn gable_triangles(
    out: &mut Vec<Block>,
    plan: &Plan,
    ends: (Vec2, Vec2),
    inward: Vec2,
    (triangles, inner): (&[[Vec3; 3]], &[[Vec3; 3]]),
) {
    let thick = plan.settings.wall_thickness;
    let shift = Vec3::new(inward.x, 0.0, inward.y) * (thick / 4.0);
    let inside = super::gables::gable_inside_look(plan, ends, inward);
    // A sliver with no area (a shed's wall where the roof meets its top)
    // makes nothing.
    let triangles: Vec<[Vec3; 3]> = triangles
        .iter()
        .copied()
        .filter(|[a, b, c]| (*b - *a).cross(*c - *a).length() > 1e-5)
        .collect();
    let triangles = &triangles[..];
    // Over a finished wall the gable is finished as it is: its skin as
    // far out of the wall's face, its texture lined up with the wall's,
    // and its bricks or siding courses carried on up to the roof.
    match super::gables::gable_finish(plan, ends) {
        Some((look, relief, proud)) if !triangles.is_empty() => {
            let out_of = Vec3::new(-inward.x, 0.0, -inward.y);
            let across = Vec3::new(-inward.y, 0.0, inward.x);
            let middle = triangles[0][0].dot(out_of);
            let flat = |p: Vec3| Vec2::new(p.dot(across), p.y);
            let planes = (middle, middle + thick / 2.0 + proud);
            for outline in gable_outlines(triangles, flat) {
                out.extend(super::wall_sides::face_finish(
                    "Gable",
                    (across, out_of),
                    &outline,
                    planes,
                    relief,
                    &look,
                ));
            }
        }
        _ => {
            let outside = super::gables::gable_look(plan, ends);
            for corners in triangles {
                triangle(
                    out,
                    "Gable",
                    corners.map(|p| p - shift),
                    thick / 2.0,
                    &outside,
                );
            }
        }
    }
    for corners in inner {
        if (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .length()
            <= 1e-5
        {
            continue;
        }
        triangle(
            out,
            "GableInside",
            corners.map(|p| p + shift),
            thick / 2.0,
            &inside,
        );
    }
}

/// The outer half of a parapet's side over the outline edge `i`-`j`
/// (along the walls' middles), from the walls' `top` to its `crown`, as
/// the wall under it is finished: its skin as far out of the wall's face
/// as the wall's, with the finish's bricks or courses carried on up from
/// the wall's (a flat face there left the wall's skin and relief standing
/// out under it as a lit ledge). None over a bare wall. Like the walls'
/// skins at an outside corner, each runs on past its start corner over the
/// last side's half and skin, and stops at the middle of its end corner
/// against the next one's. Open round `hole` (a scupper's channel: from
/// and to along the edge from `i`, and up).
fn parapet_face(
    plan: &Plan,
    outline: &[Vec2],
    (i, j): (usize, usize),
    (top, crown): (f32, f32),
    outside: &[Vec2],
    hole: Option<((f32, f32), (f32, f32))>,
) -> Option<Vec<Block>> {
    let (look, relief, proud) = super::gables::gable_finish(plan, (outline[i], outline[j]))?;
    let along = (outline[j] - outline[i]).normalize_or_zero();
    // Out of the building: the outside corners lie that way.
    let out_of = (outside[i] - outline[i]).dot(-along.perp()).signum() * -along.perp();
    let (across, out_of) = (
        Vec3::new(along.x, 0.0, along.y),
        Vec3::new(out_of.x, 0.0, out_of.y),
    );
    let at = |p: Vec2| Vec3::new(p.x, 0.0, p.y);
    let middle = at(outline[i]).dot(out_of);
    let face = at(outside[i]).dot(out_of);
    // On past an outside corner (where the outer corner is behind the
    // middle one), not into the wall at an inside one.
    let start = at(outside[i]).dot(across);
    let from = if start < at(outline[i]).dot(across) {
        start - proud
    } else {
        start
    };
    // Up to the middle corner at an outside corner, where the next side's
    // runs on over it, its whole half (else their halves overlap there).
    let end = at(outside[j]).dot(across);
    let to = end.min(at(outline[j]).dot(across));
    let rect = |(x0, x1): (f32, f32), (y0, y1): (f32, f32)| {
        (x1 - x0 > 1e-3 && y1 - y0 > 1e-3).then(|| {
            [
                Vec2::new(x0, y0),
                Vec2::new(x1, y0),
                Vec2::new(x1, y1),
                Vec2::new(x0, y1),
            ]
        })
    };
    // Round a scupper's channel (`hole`: from and to along `across`, and
    // up) the face is open: either side of it, under it and over it.
    let pieces: Vec<[Vec2; 4]> = match hole {
        Some(((a, b), (low, high))) => {
            let (a, b) = (
                a + at(outline[i]).dot(across),
                b + at(outline[i]).dot(across),
            );
            [
                rect((from, a.max(from)), (top, crown)),
                rect((b.min(to), to), (top, crown)),
                rect((a.max(from), b.min(to)), (top, low)),
                rect((a.max(from), b.min(to)), (high, crown)),
            ]
            .into_iter()
            .flatten()
            .collect()
        }
        None => rect((from, to), (top, crown)).into_iter().collect(),
    };
    let mut blocks: Vec<Block> = pieces
        .iter()
        .flat_map(|corners| {
            super::wall_sides::face_finish(
                "Parapet",
                (across, out_of),
                corners,
                (middle, face + proud),
                relief,
                &look,
            )
        })
        .collect();
    // The wall's corner boards carried on up each outside corner to the
    // coping, so its courses end under them up here too.
    if relief.is_some_and(|r| r.wants_corner_boards()) {
        let short = super::cladding::SHORT;
        blocks.extend(corner_boards_over(
            plan,
            (along, out_of),
            (face, proud),
            [
                (from < start).then_some((start, top - short, crown - short)),
                (end > to).then_some((end, top - short, crown - short)),
            ],
        ));
    }
    Some(blocks)
}

/// The walls' corner boards (`cladding::corner_boards`) carried on up
/// over their tops, on a face along `along` (on the plan) out of the
/// building `out_of`, its outer face `face` along `out_of` with a skin
/// `proud` out of it: at its start and end corners (where along `along`,
/// and from how high to how high). As the walls' own, the
/// one reaching over the corner is the face starting there when walked
/// with the outside on its left (the walls' way round), which this face
/// may be walked against.
fn corner_boards_over(
    plan: &Plan,
    (along, out_of): (Vec2, Vec3),
    (face, proud): (f32, f32),
    ends: [Option<(f32, f32, f32)>; 2],
) -> Vec<Block> {
    let (out, wide) = super::cladding::CORNER_BOARD;
    let reach = proud + out;
    let across = Vec3::new(along.x, 0.0, along.y);
    let walls_way = along.perp().dot(Vec2::new(out_of.x, out_of.z)) > 0.0;
    let mut boards = Vec::new();
    for (k, end) in ends.iter().enumerate() {
        let Some((at, bottom, high)) = *end else {
            continue;
        };
        if high - bottom < 0.05 {
            continue;
        }
        let (a, b) = match (walls_way, k) {
            (true, 0) => (at - reach, at - reach + wide),
            (true, _) => (at - wide, at + proud),
            (false, 0) => (at - proud, at + wide),
            (false, _) => (at + reach - wide, at + reach),
        };
        let middle = across * ((a + b) / 2.0) + out_of * (face + proud + out / 2.0);
        boards.push(Block {
            name: "CornerBoard",
            center: Vec3::new(middle.x, (bottom + high) / 2.0, middle.z),
            rotation: crate::floor_plan::turn(along),
            size: Vec3::new(b - a, high - bottom, out),
            look: part(Material::Wood, plan.settings.trim_color, 0.0),
        });
    }
    boards
}

/// The convex outlines (`flat`: across and up on the gable's face) that
/// a gable's `triangles` make: one round them all where they make one
/// convex shape (a gable, a gambrel's five sided end), else each.
fn gable_outlines(triangles: &[[Vec3; 3]], flat: impl Fn(Vec3) -> Vec2) -> Vec<Vec<Vec2>> {
    let each: Vec<[Vec2; 3]> = triangles.iter().map(|t| t.map(&flat)).collect();
    let area = |p: &[Vec2]| {
        (0..p.len())
            .map(|i| p[i].perp_dot(p[(i + 1) % p.len()]))
            .sum::<f32>()
            .abs()
            / 2.0
    };
    let points: Vec<Vec2> = each.iter().flatten().copied().collect();
    let hull = convex_hull(&points);
    let total: f32 = each.iter().map(|t| area(t)).sum();
    if hull.len() >= 3 && (area(&hull) - total).abs() <= total * 0.002 + 1e-4 {
        return vec![hull];
    }
    each.into_iter()
        .filter(|t| area(t) > 1e-5)
        .map(|t| t.to_vec())
        .collect()
}

/// The convex hull of `points`, anticlockwise (Andrew's monotone chain),
/// with no corner on a straight side.
fn convex_hull(points: &[Vec2]) -> Vec<Vec2> {
    let mut points = points.to_vec();
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup_by(|a, b| a.distance(*b) < 1e-4);
    if points.len() < 3 {
        return points;
    }
    let turn = |o: Vec2, a: Vec2, b: Vec2| (a - o).perp_dot(b - o);
    let mut hull: Vec<Vec2> = Vec::new();
    for pass in 0..2 {
        let start = hull.len();
        let ordered: Vec<Vec2> = if pass == 0 {
            points.clone()
        } else {
            points.iter().rev().copied().collect()
        };
        for p in ordered {
            while hull.len() >= start + 2
                && turn(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 1e-5
            {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    hull
}

/// A triangle of roof `thick` thick, as wedges named `name`, in `out`.
fn triangle(out: &mut Vec<Block>, name: &'static str, corners: [Vec3; 3], thick: f32, look: &Look) {
    let [a, b, c] = corners;
    for (center, rotation, size) in triangle_wedges(a, b, c, thick) {
        out.push(Block {
            name,
            center,
            rotation,
            size,
            look: as_wedge(look),
        });
    }
}

fn lift(p: Vec2, up: f32) -> Vec3 {
    Vec3::new(p.x, up, p.y)
}

/// What `roof` makes over `plan`'s walls (`outlines`, their middle
/// lines), on the plan.
pub fn roof_blocks(plan: &Plan, outlines: &[Vec<Vec2>], roof: &Roof) -> Vec<Block> {
    // Roof joins: carried on into a roof it runs into, stopped at a wall
    // it rises against (`roof_joins.rs`).
    let joined = super::roof_joins::joined(plan, outlines, roof);
    let (outlines, roof) = (joined.outlines.as_slice(), &joined.roof);
    let s = &plan.settings;
    // Roofing materials: its covering's look, or its own Material.
    let look = super::roofing::look(roof);
    let half = s.wall_thickness / 2.0;
    let top = roof_base(plan, outlines, roof);
    let thickness = roof.thickness.max(0.05);
    let mut out = Vec::new();
    for outline in outlines {
        let outline = straightened(outline);
        if outline.len() < 3 {
            continue;
        }
        let n = outline.len();
        match roof.shape {
            RoofShape::Flat if roof.parapet > 0.01 => {
                parapet_blocks(&mut out, plan, roof, &outline, top, &look);
            }
            RoofShape::Flat => {
                let over = shrink(&outline, -(half + roof.overhang));
                out.extend(slab_blocks(
                    "Roof",
                    &over,
                    top,
                    thickness,
                    is_rectangle(&over),
                    &look,
                ));
                // A fascia round its edge, over the slab's side.
                if roof.fascia {
                    super::roof_edges::flat_fascia(&mut out, plan, roof, &over, top + thickness);
                }
            }
            RoofShape::Shed => {
                // Rising from the longest wall across the plan, or to a
                // wall it's against (roof joins).
                let low = super::roof_joins::shed_low(roof, &outline);
                let against = super::roof_joins::against_edges(roof, &outline);
                let d = (outline[(low + 1) % n] - outline[low]).normalize_or_zero();
                let inwards = |p: Vec2| (p - outline[low]).dot(d.perp()) + half;
                // A height given sets the rise over its far side.
                let across = outline
                    .iter()
                    .map(|&p| inwards(p) + half)
                    .fold(0.0, f32::max);
                let rise = if roof.height > 0.0 && across > 0.01 {
                    roof.height / across
                } else {
                    roof.pitch.tan()
                };
                let lift_off = thickness / 2.0 * (1.0 + rise * rise).sqrt();
                let height = |inwards: f32| top + inwards * rise + lift_off;
                let over = super::roof_joins::over_eaves(&outline, &against, half, roof.overhang);
                for [a, b, c] in triangulate(&over) {
                    let at = |p: Vec2| lift(p, height(inwards(p)));
                    triangle(&mut out, "Roof", [at(a), at(b), at(c)], thickness, &look);
                }
                // The walls filled up to the roof's underside, so no two
                // fill one part of a corner (their faces there in one plane
                // flicker) and each face shows its own look. At an outside
                // corner, the outer half of the wall starting there runs
                // out to the corner and the one ending there stops at its
                // middle; the inner half starting there starts at the last
                // one's inside face and the one ending there runs to the
                // next one's middle (to the outside corner, it showed its
                // inside look on the outside there).
                let area: f32 = (0..n)
                    .map(|i| outline[i].perp_dot(outline[(i + 1) % n]))
                    .sum();
                // Its belly bands (made below), which its corner boards
                // stand over.
                let bands = super::gables::belly_bands(plan, &outline, roof, top);
                for i in (0..n).filter(|&i| !against[i]) {
                    let (middle_a, middle_b) = (outline[i], outline[(i + 1) % n]);
                    let along = (middle_b - middle_a).normalize_or_zero();
                    // With no overhang, a hair out past the roof's and its
                    // lining's ends over it (at its outside corner too), so
                    // their faces aren't in one plane.
                    let hair = if roof.overhang <= 0.01 { 0.006 } else { 0.0 };
                    let start = corner_reach(&outline, i, half);
                    let outward = -along.perp() * area.signum();
                    let a = middle_a - along * if start > 0.0 { start + hair } else { 0.0 };
                    let a_inner = middle_a + along * start;
                    let up = |p: Vec2| height(inwards(p)) - lift_off;
                    // (Never under the walls' top, where a hair out past a
                    // low corner the roof's underside is lower.)
                    let quad = |a: Vec2, b: Vec2| {
                        let (a, b) = (a + outward * hair, b + outward * hair);
                        let (ta, tb) = (up(a).max(top), up(b).max(top));
                        [lift(a, top), lift(b, top), lift(b, tb), lift(a, ta)]
                    };
                    let corners = quad(a, middle_b);
                    let inner = quad(a_inner, middle_b);
                    if corners[2].y.max(corners[3].y) - top < 0.01 {
                        continue;
                    }
                    let wall = super::gables::gable_look(plan, (middle_a, middle_b));
                    // Where the roof climbs on out over the wall (the high
                    // side), a wedge on the outer half of its top meets
                    // the roof's underside at its outside face.
                    let climb = half * rise * outward.dot(d.perp());
                    if climb > 0.005 {
                        let t = (corners[2] - corners[3]).normalize_or_zero();
                        let z = Vec3::new(outward.x, 0.0, outward.y);
                        let mut y = t.cross(z);
                        if y.y < 0.0 {
                            y = -y;
                        }
                        let tall = climb * (1.0 - t.y * t.y).sqrt();
                        out.push(Block {
                            name: "Gable",
                            center: (corners[2] + corners[3]) / 2.0
                                + z * (half / 2.0)
                                + y * (tall / 2.0),
                            rotation: glam::Quat::from_mat3(&glam::Mat3::from_cols(
                                y.cross(z),
                                y,
                                z,
                            )),
                            size: Vec3::new(corners[2].distance(corners[3]), tall, half),
                            look: as_wedge(&wall),
                        });
                    }
                    let ends = (middle_a, middle_b);
                    // The walls' corner boards on up each outside corner
                    // of the fill to the roof (to the high side's cap,
                    // with no overhang, which they meet under its lip).
                    if let Some((_, Some(relief), proud)) = super::gables::gable_finish(plan, ends)
                        && relief.wants_corner_boards()
                    {
                        let end = corner_reach(&outline, (i + 1) % n, half);
                        let short = super::cladding::SHORT;
                        let board_top = |p: Vec2| {
                            let under = up(p);
                            let high = if roof.overhang <= 0.01 && roof.fascia {
                                under.max(under + 2.0 * lift_off - HIGH_CAP_DROP - 0.005)
                            } else {
                                under
                            };
                            (under - top > 0.05).then_some(high - short)
                        };
                        let out3 = Vec3::new(outward.x, 0.0, outward.y);
                        let face = (middle_a + outward * half).dot(outward);
                        let corner_a = middle_a - along * start + outward * half;
                        let corner_b = middle_b + along * end + outward * half;
                        let at = |p: Vec2| p.dot(along);
                        let first = if start > 0.0 {
                            board_top(corner_a)
                        } else {
                            None
                        };
                        let last = if end > 0.0 { board_top(corner_b) } else { None };
                        // From the walls' boards' tops, or over a belly
                        // band round the corner from its top.
                        let bottom = |p: Vec2| {
                            bands
                                .iter()
                                .filter_map(bounds_of)
                                .filter(|(lo, hi)| {
                                    lo.x - 0.25 < p.x
                                        && p.x < hi.x + 0.25
                                        && lo.z - 0.25 < p.y
                                        && p.y < hi.z + 0.25
                                })
                                .map(|(_, hi)| hi.y + 0.005)
                                .fold(top - short, f32::max)
                        };
                        out.extend(corner_boards_over(
                            plan,
                            (along, out3),
                            (face, proud),
                            [
                                first.map(|h| (at(corner_a), bottom(corner_a), h)),
                                last.map(|h| (at(corner_b), bottom(corner_b), h)),
                            ],
                        ));
                    }
                    let halves =
                        |q: [Vec3; 4]| [[0, 1, 2], [0, 2, 3]].map(|three| three.map(|k| q[k]));
                    let (triangles, inner) = (halves(corners), halves(inner));
                    gable_triangles(&mut out, plan, ends, -outward, (&triangles, &inner));
                }
                shed_edges(&mut out, plan, roof, (&outline, &over, low, top), |p| {
                    height(inwards(p)) + lift_off
                });
            }
            _ => pitched_blocks(&mut out, plan, &outline, roof, top, &look),
        }
        out.extend(super::gables::belly_bands(plan, &outline, roof, top));
    }
    // Roofing materials: the slabs' textures laid along their slopes (a
    // plain roof's too, so its pieces meet without seams), and a covering's
    // seams, eaves and caps.
    let faces = super::roof_faces(plan, outlines, roof);
    super::roofing::lay_all(&mut out, &faces, thickness);
    if roof.covering != super::roofing::Covering::Plain {
        let lines = super::roof_lines(plan, outlines, roof);
        out.extend(super::roofing::blocks(plan, roof, &faces, &lines));
    }
    // Painted boards under it, so its covering never shows from below.
    super::roof_edges::line_undersides(&mut out, &super::roof_trim::soffit_look(plan, roof));
    // Roof joins: nothing inside another roof, flashing up a wall.
    super::roof_joins::wall_flashing(&mut out, plan, outlines, roof);
    super::roof_joins::trim(&mut out, plan, roof.id);
    out.truncate(MAX_BLOCKS);
    out
}

/// A pitched roof (gable, hip and the shapes built like them,
/// `roof_shapes.rs`) over `outline`, its slopes' underside starting at
/// `top` over the walls' outer faces; its covering `look`, its gable ends
/// in the finish of the wall under each (`gables.rs`).
fn pitched_blocks(
    out: &mut Vec<Block>,
    plan: &Plan,
    outline: &[Vec2],
    roof: &Roof,
    top: f32,
    look: &Look,
) {
    // The slabs' tops, gathered so they're mitred where slopes meet
    // (`roof_slabs.rs`).
    let mut tops = Vec::new();
    let thicker = pitched_parts(out, &mut tops, plan, outline, roof, top, look);
    // Roof joins: what's inside another roof cut away, valleys flashed.
    super::roof_joins::clip_tops(&mut tops, out, plan, roof);
    let thickness = super::roof_slabs::Thickness {
        all: roof.thickness.max(0.05),
        thicker: &thicker,
    };
    super::roof_slabs::slabs(out, &tops, thickness, look, roof.overhang <= 0.01);
}

/// Everything [`pitched_blocks`] makes but its slabs, whose tops go in
/// `tops`; and the slopes that need their slabs thicker, each its upward
/// normal, offset and thickness: a slope rising from its eave less
/// steeply than the roof's foot (a saltbox's back, a pyramid's farther
/// sides), so its underside still comes down onto the walls' top outer
/// edge as the steepest's does, instead of standing over it with a slot
/// of daylight between.
fn pitched_parts(
    out: &mut Vec<Block>,
    tops: &mut Vec<[Vec3; 3]>,
    plan: &Plan,
    outline: &[Vec2],
    roof: &Roof,
    top: f32,
    look: &Look,
) -> Vec<(Vec3, f32, f32)> {
    let s = &plan.settings;
    let n = outline.len();
    let half = s.wall_thickness / 2.0;
    let thickness = roof.thickness.max(0.05);
    let rake = roof.overhang.max(0.0);
    let pitch = pitched(outline, roof, half);
    let profile = &pitch.profile;
    let foot_rise = profile.rise_at(0.0);
    // A slope's underside passes over the walls' top outer edges, so its
    // top is its thickness (upright, at the foot's pitch) over them.
    let upright = |rise: f32| thickness * (1.0 + rise * rise).sqrt();
    // How high the roof's top is `t` in from the walls' outer faces.
    let surface = |t: f32| top + profile.height(t) + upright(foot_rise);
    // A slab whose top is the triangle `corners` (on the roof's top),
    // `thickness` deep square to it, so slabs of any pitch meet edge to
    // edge on top (a gambrel's or mansard's bands at their break, two
    // slopes along a hip or ridge), mitred where they meet
    // (`roof_slabs.rs`).
    // Cut round any chimney's stack coming up through it
    // (`roof_keep_out.rs`).
    let keep_out = super::roof_keep_out::keep_outs(plan);
    let mut slab = |_: &mut Vec<Block>, corners: [Vec3; 3]| {
        super::roof_keep_out::cut_round(tops, corners, &keep_out)
    };
    // The skylights' holes in each slope.
    let holes: Vec<(usize, [Vec2; 4])> = plan
        .skylights
        .iter()
        .filter_map(|skylight| skylight.place(&pitch, roof))
        .map(|placed| (placed.edge, placed.hole))
        .collect();
    let Pitched {
        outer,
        ends,
        faces,
        speeds,
        ..
    } = &pitch;
    let against = super::roof_joins::against_edges(roof, outline);
    for &(corners, edge) in faces {
        if is_upright(&corners) && against[edge] {
            // Against a wall: the wall's there.
            continue;
        }
        if is_upright(&corners) {
            // A gable end: wall from the slopes under it up to the roof's
            // underside, over the wall's middle line (or, on top of a
            // Dutch gable's hips, standing on them).
            // (A Dutch gable's a hair out past its slopes' ends, so its
            // face and theirs, and their lining's, aren't in one plane.)
            // With no overhang, a hair out past the slabs' and linings'
            // ends over it too.
            let back = if ends[edge] {
                half + rake - if rake <= 0.01 { 0.006 } else { 0.0 }
            } else {
                half - 0.006
            };
            let pull = (outer[(edge + 1) % n] - outer[edge])
                .normalize_or_zero()
                .perp()
                * back;
            // Up to the underside of the band over each corner.
            let at = |(p, t): (Vec2, f32)| lift(p + pull, surface(t) - upright(profile.rise_at(t)));
            let inward = pull.normalize_or_zero();
            let ends = (outline[edge], outline[(edge + 1) % n]);
            let triangles = [corners.map(at)];
            gable_triangles(out, plan, ends, inward, (&triangles, &triangles));
            continue;
        }
        let at = |(p, t): (Vec2, f32)| lift(p, surface(t));
        let cut: Vec<&[Vec2; 4]> = holes
            .iter()
            .filter(|(e, _)| *e == edge)
            .map(|(_, hole)| hole)
            .collect();
        if cut.is_empty() {
            slab(out, corners.map(at));
            continue;
        }
        // Cut round the holes on the plan: a point's height is how far
        // in it is from the slope's eave line (skylights sit only on
        // straight gable and hip roofs).
        let (a, b) = (outer[edge], outer[(edge + 1) % n]);
        let inward = (b - a).normalize_or_zero().perp();
        let up = |p: Vec2| lift(p, surface((p - a).dot(inward) / speeds[edge].max(1e-3)));
        let mut piece: Vec<Vec2> = corners.iter().map(|&(p, _)| p).collect();
        if area(&piece) < 0.0 {
            piece.reverse();
        }
        let mut pieces = vec![piece];
        for hole in cut {
            pieces = pieces
                .into_iter()
                .flat_map(|piece| super::stairs::subtract(piece, hole))
                .collect();
        }
        for piece in pieces {
            for i in 1..piece.len() - 1 {
                let (p, q, r) = (piece[0], piece[i], piece[i + 1]);
                if (q - p).perp_dot(r - p).abs() < 1e-4 {
                    continue;
                }
                slab(out, [up(p), up(q), up(r)]);
            }
        }
    }
    // Caps on its ridges and hips, flashing down its valleys and boards
    // up its rakes.
    let creases = super::roof_creases::Creases {
        outer,
        ends,
        faces,
        profile,
        top: surface(0.0),
        overhang: rake,
        speeds,
    };
    creases.blocks(out, plan, roof, look);
    let thicker =
        |tops: &[[Vec3; 3]]| thicker_slopes(tops, outer, ends, surface(0.0), upright(foot_rise));
    // Eaves: each slope run on down past the walls by the overhang (in
    // time, so eaves of different pitches end level), mitred at the
    // corners between two slopes.
    if roof.overhang <= 0.01 {
        return thicker(tops);
    }
    let o = roof.overhang;
    let (low, edge_height) = (surface(-o), surface(0.0));
    // The eave frame the slabs past the walls and every trim along the
    // eaves are laid from (`roof_edges::EaveFrame`).
    let frame = super::roof_edges::EaveFrame {
        outer,
        ends,
        speeds,
        overhang: o,
        top: low,
        base: top,
        foot_rise,
        keep_out: &keep_out,
    };
    for i in (0..n).filter(|&i| !ends[i]) {
        let (a, b) = (outer[i], outer[(i + 1) % n]);
        let normal = (b - a).normalize_or_zero().perp();
        let reach = frame.reach(i);
        let out_from = |p: Vec2| p - normal * reach;
        let quad = [
            lift(a, edge_height),
            lift(b, edge_height),
            lift(out_from(b), low),
            lift(out_from(a), low),
        ];
        slab(out, [quad[0], quad[1], quad[2]]);
        slab(out, [quad[0], quad[2], quad[3]]);
        // The corner after this edge, if the next slopes too.
        let next = (i + 1) % n;
        if ends[next] {
            continue;
        }
        let c = outer[(next + 1) % n];
        let next_normal = (c - b).normalize_or_zero().perp();
        if normal.perp_dot(next_normal) <= 1e-4 {
            continue;
        }
        let miter = b - velocity((normal, speeds[i]), (next_normal, speeds[next])) * o;
        let next_reach = frame.reach(next);
        slab(
            out,
            [
                lift(b, edge_height),
                lift(out_from(b), low),
                lift(miter, low),
            ],
        );
        slab(
            out,
            [
                lift(b, edge_height),
                lift(miter, low),
                lift(b - next_normal * next_reach, low),
            ],
        );
    }
    // The fascia, gutters and what's under the eaves.
    frame.blocks(out, plan, roof);
    thicker(tops)
}

/// Of the slopes `tops`, those that rise from an eave (the edge of
/// `outer` along which their plane is at the roof's top there, `eave`)
/// less steeply than the slab `upright` deep (upright) needs: each one's
/// upward normal, offset and the thickness square to it that's that deep
/// upright.
fn thicker_slopes(
    tops: &[[Vec3; 3]],
    outer: &[Vec2],
    ends: &[bool],
    eave: f32,
    upright: f32,
) -> Vec<(Vec3, f32, f32)> {
    let n = outer.len();
    let mut thicker: Vec<(Vec3, f32, f32)> = Vec::new();
    for &[a, b, c] in tops {
        let mut normal = (b - a).cross(c - a).normalize_or_zero();
        if normal.y < 0.0 {
            normal = -normal;
        }
        if normal.y < 1e-3 {
            continue;
        }
        let offset = normal.dot(a);
        let height = |p: Vec2| (offset - normal.x * p.x - normal.z * p.y) / normal.y;
        let on_eave = (0..n).filter(|&i| !ends[i]).any(|i| {
            (height(outer[i]) - eave).abs() < 1e-3
                && (height(outer[(i + 1) % n]) - eave).abs() < 1e-3
        });
        // Upright, a slab `t` thick square to it is `t / normal.y` deep.
        let thickness = upright * normal.y;
        let known = thicker
            .iter()
            .any(|&(m, d, _)| m.dot(normal) > 0.9999 && (d - offset).abs() < 0.01);
        if on_eave && !known {
            thicker.push((normal, offset, thickness));
        }
    }
    thicker
}

/// The corners of `block`'s box (its centre, turn and size), lowest and
/// highest.
fn bounds_of(block: &Block) -> Option<(Vec3, Vec3)> {
    let half = block.size / 2.0;
    (0..8)
        .map(|k| {
            let sign = Vec3::new(
                if k & 1 == 0 { -1.0 } else { 1.0 },
                if k & 2 == 0 { -1.0 } else { 1.0 },
                if k & 4 == 0 { -1.0 } else { 1.0 },
            );
            block.center + block.rotation * (half * sign)
        })
        .fold(None, |acc: Option<(Vec3, Vec3)>, p| {
            Some(acc.map_or((p, p), |(lo, hi)| (lo.min(p), hi.max(p))))
        })
}
