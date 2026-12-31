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
//! that has no bike lanes ([`width_for`] says how wide it must be). A
//! buffered lane's buffer can hold separators (`BikeLaneSeparator`:
//! flexible posts, armadillos or curb blocks; [`separators`]).

use glam::{DVec2, DVec3};

mod separators;
pub use separators::Separator;
pub(crate) use separators::separators;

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
/// The buffer's hatching: a 100 mm bar every 3 m, at 45 degrees to the
/// lane (the MUTCD allows 30 to 45).
const HATCH: f64 = 0.1 / 0.35;
const HATCH_SPACING: f64 = 3.0 / 0.35;
const HATCH_ANGLE: f64 = 45.0;
/// Symbols: the first this far past a stretch's start (where a road
/// meets it, from the rider's side), then one every 50 m.
const SYMBOL_IN: f64 = 4.0 / 0.35;
const SYMBOL_SPACING: f64 = 50.0 / 0.35;
/// How much longer the symbols are drawn along the lane than across, so
/// they read from a bike's saddle, as they're painted: the bicycle comes
/// out 2.4 m long (the MUTCD's example is 1.8 m, which looks squat from
/// so low an eye) and 1 m across.
const STRETCH: f64 = 1.85;

/// How much higher each of a symbol's strokes is than the one before.
const STROKE_STEP: f64 = 0.0004;
/// The worn road paint every marking is drawn in, for the editor to write.
pub use crate::roads::PAINT_MATERIAL;
/// Units each layer of paint stands over what it's painted on.
pub(crate) use crate::roads::PAINT_RISE;
/// Units a texture coordinate is, as the road's sweeps lay them.
const TILE: f32 = 8.0;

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

/// A frame on one side's lane of `run`, at `rider` units from where its
/// riders come in: X out from the road's line (the rider's right), Z the
/// way they go, its top `top` over the line.
pub(crate) struct Lane<'a> {
    run: &'a [DVec3],
    pub(crate) length: f64,
    left: bool,
    top: f64,
}

impl Lane<'_> {
    pub(crate) fn new(run: &[DVec3], left: bool, top: f64) -> Lane<'_> {
        let length = run.windows(2).map(|w| flat(w[0], w[1])).sum();
        Lane {
            run,
            length,
            left,
            top,
        }
    }

    fn seat(&self, rider: f64, across: f64) -> Seat {
        let along = if self.left {
            self.length - rider
        } else {
            rider
        };
        let (at, way) = at_along(self.run, along.clamp(0.0, self.length));
        let side = if self.left { -1.0 } else { 1.0 };
        let out = right_of(way) * side;
        Seat {
            top: at + out * across + DVec3::Y * self.top,
            right: out,
            way: way * side,
        }
    }

    /// A flat strip of paint from `x0` to `x1` out from the line, `r0` to
    /// `r1` from the riders' start, following the line.
    pub(crate) fn strip(&self, (r0, r1): (f64, f64), (x0, x1): (f64, f64), into: &mut Body) {
        let (r0, r1) = (r0.max(0.0), r1.min(self.length));
        if r1 - r0 < 0.02 {
            return;
        }
        let steps = ((r1 - r0) / 2.0).ceil().max(1.0) as usize;
        let edge = |k: usize| {
            let seat = self.seat(r0 + (r1 - r0) * k as f64 / steps as f64, 0.0);
            (seat.at(x0, 0.0, 0.0), seat.at(x1, 0.0, 0.0))
        };
        let mut last = edge(0);
        for k in 1..=steps {
            let next = edge(k);
            flat_quad(into, [last.0, last.1, next.1, next.0]);
            last = next;
        }
    }

    /// A dotted line from `x.0` to `x.1` out from the road's line, from
    /// `r0` to `r1` from the riders' start.
    fn dots(&self, (r0, r1): (f64, f64), x: (f64, f64), into: &mut Body) {
        let mut r = r0;
        while r < r1 {
            self.strip((r, (r + DOT).min(r1)), x, into);
            r += DOT + DOT_GAP;
        }
    }
}

/// A flat quad facing up, its corners round it either way.
fn flat_quad(body: &mut Body, corners: [DVec3; 4]) {
    let up = (corners[1] - corners[0]).cross(corners[2] - corners[0]).y > 0.0;
    let base = body.positions.len() as u32;
    for p in corners {
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals.push([0.0, 1.0, 0.0]);
        body.uvs.push([0.0, 0.0]);
    }
    if up {
        body.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    } else {
        body.indices
            .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
    }
}

/// Dotted lines (and dashes of green, as `green` asks): 600 mm of paint
/// then 1.8 m of none, as lane lines are dotted where cars cross them.
const DOT: f64 = 0.6 / 0.35;
const DOT_GAP: f64 = 1.8 / 0.35;
/// Before a junction the lane's lines are dotted this far back (or half
/// the stretch), and its buffer isn't hatched, so turning cars can merge
/// across.
const APPROACH: f64 = 15.0 / 0.35;
/// Green through a junction: 1.8 m blocks 1.8 m apart.
const GREEN_DASH: f64 = 1.8 / 0.35;

/// What one side's lane paints along `run` (`left` or not), a stretch of
/// the road's line between junctions, `meets` saying which of its ends
/// (its first point, its last) a junction cuts: its lines, solid but for
/// the approach to a junction, where they're dotted; the buffer's
/// hatching up to there; and the symbols from where the riders come in.
/// Flat paint `top` over the line.
pub(crate) fn marks(
    path: &PathSettings,
    lay: Layout,
    run: &[DVec3],
    meets: [bool; 2],
    left: bool,
    top: f64,
) -> Body {
    let mut body = Body::default();
    let lane = Lane::new(run, left, top);
    let length = lane.length;
    // Where the riders' stretch ends at a junction, its approach.
    let ends_at_junction = if left { meets[0] } else { meets[1] };
    let open = if ends_at_junction {
        (length - APPROACH).max(length / 2.0)
    } else {
        length
    };
    let half = LINE_WIDTH / 2.0;
    let mut lines = vec![lay.inner];
    if path.bike_lanes == BikeLane::Buffered {
        lines.push(lay.travel);
    }
    for &at in &lines {
        lane.strip((0.0, open), (at - half, at + half), &mut body);
        lane.dots((open, length), (at - half, at + half), &mut body);
    }
    if path.bike_lanes == BikeLane::Buffered {
        // Bars at HATCH_ANGLE to the lane, pointing the way traffic goes,
        // from one line's inside to the other's.
        let (x0, x1) = (lay.travel + half, lay.inner - half);
        let run_along = (x1 - x0) / HATCH_ANGLE.to_radians().tan();
        let bar = HATCH / HATCH_ANGLE.to_radians().sin();
        let mut d = HATCH_SPACING / 2.0;
        while d + run_along + bar < open - 1.0 {
            let seat = lane.seat(d, 0.0);
            let corners = [
                DVec2::new(x0, 0.0),
                DVec2::new(x0, bar),
                DVec2::new(x1, bar + run_along),
                DVec2::new(x1, run_along),
            ];
            let mut part = fan(&seat, corners[0], &corners[1..], (0.0, PAINT_RISE), false);
            part.pieces.clear();
            add(&mut body, part);
            d += HATCH_SPACING;
        }
    }
    let middle = (lay.inner + lay.outer) / 2.0;
    let long = symbol_length();
    if length >= 2.0 * SYMBOL_IN + long {
        let mut from = SYMBOL_IN;
        while from + long <= length - SYMBOL_IN {
            add(&mut body, symbol(&lane.seat(from, middle)));
            from += SYMBOL_SPACING;
        }
    }
    planar_uvs(&mut body);
    body
}

/// What a lane paints across a junction it runs through, `through` the
/// stretch of the road's line the junction takes: dotted lines along both
/// its edges, and with green lanes dashes of green between them (white,
/// green).
pub(crate) fn through(
    path: &PathSettings,
    lay: Layout,
    through: &[DVec3],
    left: bool,
    top: f64,
) -> (Body, Body) {
    let (mut white, mut green) = (Body::default(), Body::default());
    if !path.bike_lane_junctions {
        return (white, green);
    }
    let lane = Lane::new(through, left, top);
    let length = lane.length;
    let half = LINE_WIDTH / 2.0;
    for at in [lay.inner, lay.outer - half] {
        lane.dots((0.0, length), (at - half, at + half), &mut white);
    }
    if path.bike_lane_green {
        let mut r = GREEN_DASH * 0.5;
        while r < length {
            lane.strip(
                (r, (r + GREEN_DASH).min(length)),
                (lay.inner + half, lay.outer - LINE_WIDTH),
                &mut green,
            );
            r += 2.0 * GREEN_DASH;
        }
    }
    planar_uvs(&mut white);
    planar_uvs(&mut green);
    (white, green)
}

/// The paint's texture laid flat in the world, one copy over its
/// material's 1.2 m, as a sweep's is.
fn planar_uvs(body: &mut Body) {
    body.uvs = body
        .positions
        .iter()
        .map(|p| [p[0] / TILE, p[2] / TILE])
        .collect();
}

/// Units the symbol (the bicycle, the gap and the arrow) takes along the
/// lane.
fn symbol_length() -> f64 {
    (BIKE_LONG + ARROW_GAP + ARROW_LONG) / 0.35
}

/// Metres the bicycle takes along the lane (its wheels', stretched), the
/// gap after it and the arrow's length.
const BIKE_LONG: f64 = 1.29 * STRETCH;
const ARROW_GAP: f64 = 1.2;
const ARROW_LONG: f64 = 1.8;
/// How much smaller than life the bicycle is drawn across the lane, so it
/// stays inside the lines.
const BIKE_ACROSS: f64 = 0.85;

/// A bicycle and rider seen from the side, lying along the lane with its
/// front wheel the way the riders go, and an arrow ahead of it, on the
/// pavement at `seat` (X across the lane, Z the way its traffic goes, the
/// symbol starting at Z 0 in the lane's middle): flat paint, each stroke
/// a hair over the one before so crossing strokes don't fight.
fn symbol(seat: &Seat) -> Body {
    let mut body = Body::default();
    let level = std::cell::Cell::new(0.0);
    let next = || {
        level.set(level.get() + STROKE_STEP);
        (-level.get(), PAINT_RISE)
    };
    // Metres on the stencil (X the way the bicycle faces, Y up it, the
    // ground under its wheels at 0) to the seat's plane: X along the lane,
    // stretched as stencils are, from Z 0; Y across it, the bicycle's top
    // to the rider's left (towards the traffic), centred.
    let bike = |x: f64, y: f64| {
        DVec2::new(
            -(y - 0.62) * BIKE_ACROSS / 0.35,
            (x + 0.645) * STRETCH / 0.35,
        )
    };
    let mut stroke = |a: (f64, f64), b: (f64, f64), width: f64| {
        let (a, b) = (bike(a.0, a.1), bike(b.0, b.1));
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
    // The wheels: rings round each hub, one level a wheel.
    for hub in [rear, front] {
        let (r0, r1) = (0.215, 0.265);
        let ring = |r: f64| -> Vec<DVec2> {
            arc(r, 0.0, std::f64::consts::TAU, 28)
                .into_iter()
                .map(|p| bike(hub.0 + p.x, hub.1 + p.y))
                .collect()
        };
        let (inside, outside) = (ring(r0), ring(r1));
        let level = next();
        for k in 0..inside.len() - 1 {
            let rim = [inside[k + 1], outside[k + 1], outside[k]];
            add(&mut body, fan(seat, inside[k], &rim, level, false));
        }
    }
    let head: Vec<DVec2> = arc(0.095, 0.0, std::f64::consts::TAU, 16)
        .into_iter()
        .map(|p| bike(0.22 + p.x, 1.13 + p.y))
        .collect();
    add(&mut body, fan(seat, bike(0.22, 1.13), &head, next(), true));
    // The arrow, in metres along the lane from where it starts and across
    // from the lane's middle: a 150 mm shaft, a head 500 mm across.
    let start = BIKE_LONG + ARROW_GAP;
    let arrow = |along: f64, across: f64| DVec2::new(across / 0.35, (start + along) / 0.35);
    let shaft = [
        arrow(0.0, -0.075),
        arrow(1.05, -0.075),
        arrow(1.05, 0.075),
        arrow(0.0, 0.075),
    ];
    add(&mut body, fan(seat, shaft[0], &shaft[1..], next(), false));
    let tip = [arrow(1.0, 0.25), arrow(ARROW_LONG, 0.0), arrow(1.0, -0.25)];
    add(&mut body, fan(seat, tip[0], &tip[1..], next(), false));
    body.pieces.clear();
    body
}
