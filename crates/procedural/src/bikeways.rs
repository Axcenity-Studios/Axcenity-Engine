//! Bike lanes painted on a street (`BikeLanes`, `BikeLaneGreen`): a 1.5 m
//! lane along each edge of the road, between the travel lanes and the
//! gutter (or the edge line), set off from them by a solid white line
//! (the road's own), or with **Buffered** by a 600 mm buffer between two
//! lines, cross
//! hatched every 3 m; optionally painted green; with a bicycle symbol and
//! an arrow on the pavement just past each junction and every 50 m. Laid
//! by `roads.rs` with the other paint, they stop where it does (stop
//! lines, mouths). The travel lanes share out what's left
//! (`roads::painted_lines`), each at least 3 m: a road too narrow for
//! that has no bike lanes ([`width_for`] says how wide it must be).

use glam::{DVec2, DVec3};

use axcenity_core::Color3;
use axcenity_mesh_edit::profile::Body;

use crate::paths::{GUTTER, PathSettings, Surface};
use crate::roads::{EDGE_LINE_IN, LINE_WIDTH, MEDIAN_LINE, flat};
use crate::streetscape::{Seat, add, arc, at_along, fan, right_of};

/// Units across a bike lane (1.5 m), its buffer (600 mm) and the least
/// a travel lane beside it keeps (3 m).
pub const BIKE_LANE: f64 = 1.5 / 0.35;
pub const BUFFER: f64 = 0.6 / 0.35;
pub const LEAST_TRAVEL_LANE: f64 = 3.0 / 0.35;
/// The buffer's hatching: a 100 mm bar at 45 degrees every 3 m.
const HATCH: f64 = 0.1 / 0.35;
const HATCH_SPACING: f64 = 3.0 / 0.35;
/// Symbols: the first this far past a stretch's start (where a road
/// meets it, from the rider's side), then one every 50 m.
const SYMBOL_IN: f64 = 4.0 / 0.35;
const SYMBOL_SPACING: f64 = 50.0 / 0.35;
/// How much longer the symbols are drawn along the lane than across, so
/// they read from a bike's saddle, as they're painted.
const STRETCH: f64 = 1.6;

/// How much higher each of a symbol's strokes is than the one before.
const STROKE_STEP: f64 = 0.0006;

/// Green bike lane paint (sRGB).
pub(crate) const BIKE_GREEN: Color3 = Color3::new(0.2, 0.52, 0.28);

/// Which bike lanes a TerrainPath paints (`Enum.TerrainPathBikeLane`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BikeLane {
    #[default]
    None,
    Painted,
    Buffered,
}

impl BikeLane {
    pub const NAMES: [&'static str; 3] = ["None", "Painted", "Buffered"];

    pub fn from_name(name: &str) -> BikeLane {
        match name {
            "Painted" => BikeLane::Painted,
            "Buffered" => BikeLane::Buffered,
            _ => BikeLane::None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            BikeLane::None => "None",
            BikeLane::Painted => "Painted",
            BikeLane::Buffered => "Buffered",
        }
    }

    /// Units a side of the road gives up to it: the lane, and the buffer.
    pub fn room(self) -> f64 {
        match self {
            BikeLane::None => 0.0,
            BikeLane::Painted => BIKE_LANE,
            BikeLane::Buffered => BIKE_LANE + BUFFER,
        }
    }
}

/// Where a side's bike lane lies, in units out from the road's line: its
/// outer edge (the gutter's lip, or inside the edge line), its inner edge
/// (its line's middle) and the travel lanes' edge (the buffer's inner
/// line's middle; the inner edge without a buffer).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layout {
    pub outer: f64,
    pub inner: f64,
    pub travel: f64,
}

/// Where the bike lanes on `path` lie, each side alike, given the usable
/// half (to the gutter's lip) and where its lanes start from the middle
/// (`inner`, past a median), and its edge line's middle if it has one;
/// `None` without bike lanes or room for them.
pub(crate) fn layout(
    path: &PathSettings,
    usable: f64,
    inner: f64,
    edge: Option<f64>,
) -> Option<Layout> {
    if path.bike_lanes == BikeLane::None
        || !matches!(path.surface, Surface::Asphalt | Surface::Concrete)
    {
        return None;
    }
    let outer = edge.map_or(usable, |at| at - LINE_WIDTH / 2.0);
    let inner_edge = outer - BIKE_LANE;
    let travel = outer - path.bike_lanes.room();
    let lanes = f64::from(path.lanes_each_way.max(1));
    ((travel - inner) / lanes >= LEAST_TRAVEL_LANE).then_some(Layout {
        outer,
        inner: inner_edge,
        travel,
    })
}

/// The narrowest `Width` a road of `lanes` each way (with curbs, edge
/// lines and a median as given) can have `bike` lanes in.
pub fn width_for(lanes: u32, curbs: bool, edge_lines: bool, median: bool, bike: BikeLane) -> f32 {
    if bike == BikeLane::None {
        return 0.0;
    }
    let mut half = f64::from(lanes.max(1)) * LEAST_TRAVEL_LANE + bike.room();
    if median {
        half += MEDIAN_LINE;
    }
    if edge_lines {
        half += EDGE_LINE_IN + LINE_WIDTH / 2.0;
    }
    if curbs {
        half += f64::from(GUTTER);
    }
    (2.0 * half).ceil() as f32
}

/// The green on one side, units out from the line on that side: from its
/// line's outer edge to its own outer edge.
pub(crate) fn green(path: &PathSettings, lay: Layout) -> Option<(f64, f64)> {
    path.bike_lane_green
        .then_some((lay.inner + LINE_WIDTH / 2.0, lay.outer))
}

/// The buffer's hatching and the lane's symbols on one side (`left` or
/// not) of `run`, a stretch of the road's line between junctions, its
/// paint's top `top` above the line: each a flat solid `depth` deep.
pub(crate) fn marks(
    path: &PathSettings,
    lay: Layout,
    run: &[DVec3],
    left: bool,
    top: f64,
    depth: f64,
) -> Body {
    let mut body = Body::default();
    let length: f64 = run.windows(2).map(|w| flat(w[0], w[1])).sum();
    let side = if left { -1.0 } else { 1.0 };
    // A frame `across` units out from the line on the lane's side, at
    // `along`: X out from the line (the rider's right), Z the way its
    // traffic goes (the line's way on the right, against it on the left).
    let seat_at = |along: f64, across: f64| {
        let (at, way) = at_along(run, along);
        let out = right_of(way) * side;
        Seat {
            top: at + out * across + DVec3::Y * top,
            right: out,
            way: way * side,
        }
    };
    if path.bike_lanes == BikeLane::Buffered {
        let (x0, x1) = (lay.travel + LINE_WIDTH / 2.0, lay.inner - LINE_WIDTH / 2.0);
        let slant = x1 - x0;
        let mut d = HATCH_SPACING / 2.0;
        while d + slant + HATCH < length - 1.0 {
            // Seated on the line, so X is units out from it.
            let seat = seat_at(d, 0.0);
            let bar = [
                DVec2::new(x0, 0.0),
                DVec2::new(x0, HATCH),
                DVec2::new(x1, HATCH + slant),
                DVec2::new(x1, slant),
            ];
            add(
                &mut body,
                fan(&seat, bar[0], &bar[1..], (0.0, depth), false),
            );
            d += HATCH_SPACING;
        }
    }
    // The symbols, from where the riders come in.
    let middle = (lay.inner + lay.outer) / 2.0;
    let long = symbol_length();
    if length >= 2.0 * SYMBOL_IN + long {
        let mut k = 0.0;
        loop {
            let from = SYMBOL_IN + k * SYMBOL_SPACING;
            if from + long > length - SYMBOL_IN {
                break;
            }
            let along = if left { length - from } else { from };
            let seat = seat_at(along, middle);
            add(&mut body, symbol(&seat, depth));
            k += 1.0;
        }
    }
    body
}

/// Units the symbol and its arrow take along the lane.
fn symbol_length() -> f64 {
    2.9 / 0.35 * STRETCH
}

/// A bicycle and rider seen from the side, and an arrow ahead of it, on
/// the pavement at `seat` (X across the lane, Z the way its traffic goes,
/// the symbol's foot at Z 0): each stroke a flat solid `depth` deep.
fn symbol(seat: &Seat, depth: f64) -> Body {
    let mut body = Body::default();
    // Each stroke stands a hair above the last, so where two cross, one
    // is on top rather than both fighting to be seen.
    let level = std::cell::Cell::new(0.0);
    let next = || {
        level.set(level.get() + STROKE_STEP);
        (-level.get(), depth)
    };
    // Metres on the stencil (X the way the bicycle faces, Y up the
    // symbol, the way the riders go) to the seat's plane: the bicycle faces
    // left as riders come up to it, as stencilled.
    let at = |x: f64, y: f64| DVec2::new(-x / 0.35, y / 0.35 * STRETCH);
    let mut stroke = |a: (f64, f64), b: (f64, f64), width: f64| {
        let (a, b) = (at(a.0, a.1), at(b.0, b.1));
        let along = (b - a).normalize_or_zero();
        let across = DVec2::new(-along.y, along.x) * (width / 0.35 / 2.0);
        // Its ends run a little past the points, so strokes meet.
        let (a, b) = (a - along * across.length(), b + along * across.length());
        let quad = [a - across, b - across, b + across, a + across];
        add(&mut body, fan(seat, quad[0], &quad[1..], next(), false));
    };
    // The frame and the rider.
    let (rear, front, crank) = ((-0.38, 0.28), (0.38, 0.28), (0.0, 0.28));
    let (saddle, head_tube) = ((-0.12, 0.62), (0.25, 0.62));
    for (a, b) in [
        (rear, crank),
        (crank, saddle),
        (saddle, rear),
        (saddle, head_tube),
        (head_tube, crank),
        (head_tube, front),
    ] {
        stroke(a, b, 0.045);
    }
    let shoulder = (0.12, 0.98);
    stroke((-0.12, 0.66), shoulder, 0.08);
    stroke(shoulder, (0.27, 0.7), 0.05);
    stroke((-0.1, 0.62), (0.13, 0.5), 0.065);
    stroke((0.13, 0.5), (0.02, 0.3), 0.05);
    // The arrow's shaft.
    stroke((0.0, 1.55), (0.0, 2.35), 0.1);
    // The wheels: rings round each hub.
    for hub in [rear, front] {
        let (r0, r1) = (0.215, 0.265);
        let ring = |r: f64| -> Vec<DVec2> {
            arc(r, 0.0, std::f64::consts::TAU, 28)
                .into_iter()
                .map(|p| at(hub.0 + p.x, hub.1 + p.y))
                .collect()
        };
        let (inside, outside) = (ring(r0), ring(r1));
        for k in 0..inside.len() - 1 {
            let rim = [inside[k + 1], outside[k + 1], outside[k]];
            add(&mut body, fan(seat, inside[k], &rim, next(), false));
        }
    }
    // The head and the arrow's head.
    let head: Vec<DVec2> = arc(0.095, 0.0, std::f64::consts::TAU, 16)
        .into_iter()
        .map(|p| at(0.22 + p.x, 1.13 + p.y))
        .collect();
    add(&mut body, fan(seat, at(0.22, 1.13), &head, next(), true));
    let tip = [at(0.24, 2.35), at(0.0, 2.9), at(-0.24, 2.35)];
    add(&mut body, fan(seat, tip[0], &tip[1..], next(), false));
    body.pieces.clear();
    body
}
