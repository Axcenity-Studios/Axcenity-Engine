//! Rivers: a channel carved along a line, with painted water that falls
//! steadily downstream.
//!
//! A [`River`] is a few points seen from above (world X, Z), a width and a
//! depth. It runs along a smooth curve through the points (a centripetal
//! Catmull-Rom curve, which never loops or overshoots between them), and
//! its width wanders a little along it ([`River::wander`]).
//!
//! The water's surface follows the ground along the curve, a little below
//! its banks ([`BANK`]), but never rises downstream: where the ground
//! climbs, the channel cuts through it, so the water always runs one way.
//! The surface is eased along the curve so it slopes rather than stepping
//! from pool to pool.
//!
//! Across, the bed is deepest towards the outside of a bend, where the
//! bank is steep, and shelves gently on the inside, as a river's point
//! bars do; on a straight it's a smooth hollow. Outside the channel the
//! banks slope back to the land as a grade's sides do ([`grade::Sides`],
//! 1 in 3 by default, steeper outside a bend and gentler inside), cutting
//! into high ground and building up a low bank where the land beside it is
//! lower than the water, with their tops and toes rounded over
//! [`BANK_ROUNDING`] so they blend in over several cells.
//!
//! At its source the river fades in, from [`SOURCE_NARROW`] of its width
//! and shallow, over [`SOURCE_WIDTHS`] of its widths, its first
//! [`SOURCE_DRY`] widths a damp groove with no water, as a spring starts
//! (on a short river at most [`SHORT_FADE`] and [`SHORT_DRY`] of its
//! length, so it still has a bed). Out of a lake it starts at full width
//! and the lake's level, [`HEAD_SPREAD`] as wide at the shore. Where its
//! lower end reaches water already there (painted water, or the terrain's
//! flood), its surface comes down to that water's level over the last
//! [`MOUTH_WIDTHS`] widths, spreading out into it, and where the flood
//! stands as high its cells are painted at the flood's own level, so the
//! two meet as one surface; ending on dry land it narrows and shallows
//! over its last [`END_WIDTHS`] widths, running out.
//!
//! [`River::edge`] paints a layer (sand, gravel, mud) along the water's
//! edge, a band from a little under the water to a little above it, wider
//! on the inside of bends, broken up with noise.
//!
//! Painted water holds one level a cell, and the water's mesh averages the
//! levels where cells meet, so a level that falls a little from cell to
//! cell draws as one sloping surface.
//!
//! [`plan`] works out the new heights, water and paint without changing
//! anything, with the earth dug and the fall; [`write`] puts them in.
//! Tests: `river_tests.rs`.

use std::collections::HashMap;

use axcenity_core::{MAX_TERRAIN_LAYERS, NO_WATER, PaintWeights, SampleRect, TerrainData};
use glam::{Vec2, Vec3};

use crate::Placement;
use crate::brush::{self, Operation, PaintMode};
use crate::grade::{self, Earthwork, GradePlan, Sides};

/// The channel's width at the top of its banks, by default, in units: a
/// stream about 3 m across (2026-12-30 beginner's walk: at 14, a river
/// drawn out of a small lake read as the lake growing an arm).
pub const RIVER_WIDTH: f32 = 8.0;
/// How far the bed's deepest point lies below the water, by default.
pub const RIVER_DEPTH: f32 = 2.5;
/// How far the water lies below the top of its banks.
pub const BANK: f32 = 0.5;
/// Units across for each unit up the banks slope, by default: gentler than
/// a pad's sides, as a river's banks are.
pub const BANK_SLOPE: f32 = 3.0;
/// Units of height over which the banks' tops and toes are rounded.
pub const BANK_ROUNDING: f32 = 1.5;
/// How much the width wanders along the river, as a share of it.
pub const WANDER: f32 = 0.12;
/// Over how many of its widths the river fades in at its source.
pub const SOURCE_WIDTHS: f32 = 2.5;
/// How narrow it is at its source, for its width: a third, with its end
/// rounded, so it starts as a spring's pool rather than a sharp point
/// (2026-12-29 review of the Terrain Studio's Water step; 0.15 over 4
/// widths read as a spike from above).
pub const SOURCE_NARROW: f32 = 0.25;
/// How many of its widths at its source are a damp groove before water
/// shows.
pub const SOURCE_DRY: f32 = 0.5;
/// On a short river the spring's fade takes at most this share of its
/// length, and its dry groove [`SHORT_DRY`]: one 12 long was all spring,
/// a damp groove with no bed (2026-12-30 beginner's walk).
pub const SHORT_FADE: f32 = 0.3;
pub const SHORT_DRY: f32 = 0.1;
/// Out of a lake it starts [`HEAD_SPREAD`] as wide, narrowing to its own
/// width over [`HEAD_WIDTHS`] of its widths: a mouth in the lake's shore.
/// (It spread to [`MOUTH_SPREAD`] over [`MOUTH_WIDTHS`] as at its lower
/// end, and read as the lake's arm.)
pub const HEAD_SPREAD: f32 = 1.25;
pub const HEAD_WIDTHS: f32 = 1.0;
/// Ending on dry land it narrows to [`END_NARROW`] of its width and
/// shallows to [`END_SHALLOW`] of its depth over its last [`END_WIDTHS`]
/// widths, a stream running out, not a round pool at full width.
pub const END_WIDTHS: f32 = 1.5;
pub const END_NARROW: f32 = 0.4;
pub const END_SHALLOW: f32 = 0.3;
/// How near water an end joins it, at least, in units (half the width as
/// it was at 14, so an end clicked by a lake's shore still joins it on a
/// narrower river).
pub const JOIN_REACH: f32 = 7.0;
/// Over how many of its widths it spreads out where it reaches water.
pub const MOUTH_WIDTHS: f32 = 3.0;
/// How much wider it is where it meets that water.
pub const MOUTH_SPREAD: f32 = 1.8;
/// The edge layer's band: from this far under the water...
pub const EDGE_BELOW: f32 = 0.8;
/// ...to this far above it (half as far again on the inside of a bend).
pub const EDGE_ABOVE: f32 = 1.2;
/// The narrowest and shallowest river, in units.
pub const NARROWEST: f32 = 2.0;
pub const SHALLOWEST: f32 = 0.25;

/// A river to carve.
#[derive(Clone, Debug, PartialEq)]
pub struct River {
    /// The points it runs through, seen from above (world X, Z). It runs
    /// downhill: from whichever end is higher.
    pub line: Vec<Vec2>,
    /// Units across at the top of its banks.
    pub width: f32,
    /// Units from the water down to the deepest point of its bed.
    pub depth: f32,
    /// How the banks slope back to the land.
    pub sides: Sides,
    /// How much its width wanders, a share of it (0 keeps it even).
    pub wander: f32,
    /// The terrain's flood level (world Y) when its Water is on, so a
    /// river reaching it spreads into it.
    pub flood: Option<f32>,
    /// The paint layer laid along the water's edge, if any.
    pub edge: Option<usize>,
    /// A layer of stones or gravel scattered in small spots along the
    /// water's edge, if any.
    pub stones: Option<usize>,
}

impl River {
    /// A river through `line`, at the default width and depth.
    pub fn new(line: Vec<Vec2>) -> River {
        River {
            line,
            width: RIVER_WIDTH,
            depth: RIVER_DEPTH,
            sides: Sides {
                side_slope: BANK_SLOPE,
                earthwork: Earthwork::CutAndFill,
                rounding: BANK_ROUNDING,
            },
            wander: WANDER,
            flood: None,
            edge: None,
            stones: None,
        }
    }

    /// Its length along the curve through its points, in units.
    pub fn length(&self) -> f32 {
        curve(&self.line, 1.0)
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .sum()
    }
}

/// What carving a river would do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RiverPlan {
    /// The bed and banks.
    pub ground: GradePlan,
    /// New water levels: (sample index, level in the heights' 0 to 1).
    pub water: Vec<(usize, f32)>,
    /// The cells `water` changes.
    pub water_rect: SampleRect,
    /// New paint along its edge: (sample index, weights).
    pub paint: Vec<(usize, PaintWeights)>,
    /// The samples `paint` changes.
    pub paint_rect: SampleRect,
    /// The water's surface along its middle, from its upper end down (world
    /// X, Y, Z), one point every half a cell or so.
    pub surface: Vec<Vec3>,
    /// Half its width at the top of its banks at each point of `surface`.
    pub halves: Vec<f32>,
    /// How far the water falls from end to end, in units.
    pub fall: f32,
    /// True when it runs from the line's last point to its first.
    pub reversed: bool,
    /// The level (world Y) of the water it runs into, if it reaches some.
    pub mouth: Option<f32>,
    /// The level (world Y) of the water it runs out of, if its upper end
    /// lies in or beside some (a lake, or another river): it starts there
    /// at full width and at that water's level, with no spring.
    pub head: Option<f32>,
}

impl RiverPlan {
    /// Whether it changes anything.
    pub fn any(&self) -> bool {
        self.ground.any() || !self.water.is_empty() || !self.paint.is_empty()
    }

    /// The samples it changes: ground, water and paint.
    pub fn rect(&self) -> SampleRect {
        self.ground
            .rect
            .union(self.water_rect)
            .union(self.paint_rect)
    }
}

/// One point along the river's middle and what the river is like there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Station {
    at: Vec2,
    /// Its direction downstream, one unit long.
    along: Vec2,
    /// The water's surface, world Y.
    water: f32,
    /// Half the width at the top of its banks.
    half: f32,
    depth: f32,
    /// How hard it bends: -1 to 1, positive turning left (towards
    /// `along.perp()`).
    bend: f32,
    /// Units downstream from its source.
    from_source: f32,
    /// Its spring's damp groove: no water stands here.
    dry: bool,
}

impl Station {
    fn lerp(&self, other: &Station, t: f32) -> Station {
        Station {
            at: self.at.lerp(other.at, t),
            along: self.along.lerp(other.along, t).normalize_or(self.along),
            water: self.water + (other.water - self.water) * t,
            half: self.half + (other.half - self.half) * t,
            depth: self.depth + (other.depth - self.depth) * t,
            bend: self.bend + (other.bend - self.bend) * t,
            from_source: self.from_source + (other.from_source - self.from_source) * t,
            dry: if t < 0.5 { self.dry } else { other.dry },
        }
    }
}

/// What the river does `offset` units to the left of its middle at a
/// station (negative to the right).
struct Across {
    /// How far past the top of the bank (0 inside the channel).
    away: f32,
    /// The design height there (world Y).
    y: f32,
    /// How its bank slopes back to the land on this side.
    sides: Sides,
    /// On the inside of a bend (or a straight), where it shelves gently.
    inside: bool,
}

fn across(offset: f32, past: f32, station: &Station, base: &Sides, berm: f32) -> Across {
    let bend = station.bend;
    // The deepest point leans to the outside of a bend.
    let deepest = -bend * 0.35 * station.half;
    let side_half = if offset >= deepest {
        station.half - deepest
    } else {
        station.half + deepest
    }
    .max(0.5);
    // Past an end it closes round, as a hollow does.
    let from = (offset - deepest).hypot(past);
    let outside = (offset - deepest) * bend < 0.0;
    let strength = bend.abs();
    // Steep walls outside a bend, a gentle shelf inside it.
    let power = if outside {
        2.0 + 2.5 * strength
    } else {
        2.0 - 0.9 * strength
    };
    let run = if outside {
        base.run() * (1.0 - 0.45 * strength)
    } else {
        base.run() * (1.0 + 0.6 * strength)
    };
    let top = station.water + BANK;
    let u = (from / side_half).min(1.0);
    Across {
        away: (from - side_half - berm).max(0.0),
        y: top - (station.depth + BANK) * (1.0 - u.powf(power)),
        sides: Sides {
            side_slope: run,
            ..*base
        },
        inside: !outside,
    }
}

/// Where the river's middle is nearest `at`: how far `at` is to its left
/// (negative to the right), how far past either end, and that point's
/// station.
fn nearest(stations: &[Station], at: Vec2) -> Option<(f32, f32, Station)> {
    let mut best: Option<(f32, f32, Station)> = None;
    for pair in stations.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        let span = b.at - a.at;
        let t = if span.length_squared() > 1e-12 {
            ((at - a.at).dot(span) / span.length_squared()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let point = a.at + span * t;
        let distance = point.distance_squared(at);
        if best.is_none_or(|(d, _, _)| distance < d) {
            let station = a.lerp(b, t);
            best = Some((distance, (at - point).dot(station.along.perp()), station));
        }
    }
    let (first, last) = (stations.first()?, stations.last()?);
    best.map(|(_, offset, station)| {
        let past = (-(at - first.at).dot(first.along))
            .max((at - last.at).dot(last.along))
            .max(0.0);
        let past = if station.at == first.at || station.at == last.at {
            past
        } else {
            0.0
        };
        (offset, past, station)
    })
}

pub(crate) fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Repeatable noise from -1 to 1 along a line: a few sines whose phases
/// come from `seed`.
pub(crate) fn wobble(along: f32, scale: f32, seed: f32) -> f32 {
    let x = along / scale.max(1.0);
    (0.55 * (x + seed).sin()
        + 0.3 * (x * 2.3 + seed * 1.7).sin()
        + 0.15 * (x * 5.1 + seed * 2.9).sin())
    .clamp(-1.0, 1.0)
}

/// Value noise from 0 to 1 at a world point, `size` units across, the
/// same every run.
pub(crate) fn speckle(at: Vec2, size: f32) -> f32 {
    let scaled = at / size;
    let cell = scaled.floor();
    let f = scaled - cell;
    let hash = |c: Vec2| {
        let h = (c.x * 127.1 + c.y * 311.7).sin() * 43_758.547;
        h - h.floor()
    };
    let (a, b) = (hash(cell), hash(cell + Vec2::X));
    let (c, d) = (hash(cell + Vec2::Y), hash(cell + Vec2::ONE));
    let (u, v) = (smoothstep(f.x), smoothstep(f.y));
    (a + (b - a) * u) * (1.0 - v) + (c + (d - c) * u) * v
}

/// A centripetal Catmull-Rom curve through `points`, a point every `step`
/// units or so (every given point is on it).
pub fn curve(points: &[Vec2], step: f32) -> Vec<Vec2> {
    let mut line: Vec<Vec2> = points.to_vec();
    line.dedup_by(|a, b| a.distance(*b) < 1e-3);
    let n = line.len();
    if n < 2 {
        return line;
    }
    // Past the ends, the line goes on straight.
    let get = |i: isize| -> Vec2 {
        if i < 0 {
            line[0] * 2.0 - line[1]
        } else if i as usize >= n {
            line[n - 1] * 2.0 - line[n - 2]
        } else {
            line[i as usize]
        }
    };
    let knot = |a: Vec2, b: Vec2| a.distance(b).max(1e-4).sqrt();
    let mut out = Vec::new();
    for i in 0..n - 1 {
        let i = i as isize;
        let (p0, p1, p2, p3) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        let t1 = knot(p0, p1);
        let t2 = t1 + knot(p1, p2);
        let t3 = t2 + knot(p2, p3);
        let steps = (p1.distance(p2) / step.max(0.05)).ceil().max(1.0) as usize;
        for s in 0..steps {
            let t = t1 + (t2 - t1) * s as f32 / steps as f32;
            let a1 = p0 * ((t1 - t) / t1) + p1 * (t / t1);
            let a2 = p1 * ((t2 - t) / (t2 - t1)) + p2 * ((t - t1) / (t2 - t1));
            let a3 = p2 * ((t3 - t) / (t3 - t2)) + p3 * ((t - t2) / (t3 - t2));
            let b1 = a1 * ((t2 - t) / t2) + a2 * (t / t2);
            let b2 = a2 * ((t3 - t) / (t3 - t1)) + a3 * ((t - t1) / (t3 - t1));
            out.push(b1 * ((t2 - t) / (t2 - t1)) + b2 * ((t - t1) / (t2 - t1)));
        }
    }
    out.push(line[n - 1]);
    out
}

/// The smallest rectangle round some samples.
#[derive(Default)]
pub(crate) struct Bounds(Option<(usize, usize, usize, usize)>);

impl Bounds {
    pub(crate) fn add(&mut self, x: usize, z: usize) {
        self.0 = Some(match self.0 {
            None => (x, z, x + 1, z + 1),
            Some((x0, z0, x1, z1)) => (x0.min(x), z0.min(z), x1.max(x + 1), z1.max(z + 1)),
        });
    }

    pub(crate) fn rect(&self) -> SampleRect {
        self.0
            .map(|(x0, z0, x1, z1)| SampleRect::new(x0, z0, x1, z1))
            .unwrap_or_default()
    }
}

/// What carving `river` into `data` (placed by `placement`) would do,
/// without changing anything. Empty for a line under two points long, or
/// off the terrain.
pub fn plan(data: &TerrainData, placement: &Placement, river: &River) -> RiverPlan {
    let mut out = RiverPlan::default();
    let Some((stations, reversed, mouth, head)) = stations(data, placement, river) else {
        return out;
    };
    out.reversed = reversed;
    out.mouth = mouth;
    out.head = head;
    let base = river.sides;
    // A flat top a cell or so wide along each bank, so blending it in
    // (`soften`) rounds it without sinking it under the water.
    let berm = placement.cell_size(data).max_element() * 1.5;
    let widest = stations.iter().map(|s| s.half).fold(0.0, f32::max);
    let (min, max) = stations.iter().fold(
        (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
        |(min, max), s| (min.min(s.at), max.max(s.at)),
    );
    let (min, max) = (min - widest * 1.4, max + widest * 1.4);
    // Where its middle is in the water it joins, that's the lake's (or
    // the other river's) own bed: it digs nothing there, so it doesn't
    // trench the lake's floor or cut back the shore round it.
    let joins = [mouth, head];
    let in_joined = |p: Vec2| {
        water_over(data, placement, river.flood, p).is_some_and(|water| {
            joins
                .into_iter()
                .flatten()
                .any(|level| water >= level - 0.05)
        })
    };
    out.ground = grade::plan_with(data, placement, base.reach(placement), (min, max), |at| {
        let (offset, past, station) = nearest(&stations, at)?;
        if in_joined(station.at) {
            return None;
        }
        let here = across(offset, past, &station, &base, berm);
        // Where it reaches the lake or sea (or leaves one), it only digs:
        // no banks built up out of the water.
        let ground = placement.ground_y(data, at.x, at.y)?;
        let joined = joins
            .into_iter()
            .flatten()
            .any(|level| ground < level + BANK);
        match joined {
            true => Some((
                here.away,
                here.y.min(ground),
                Sides {
                    earthwork: Earthwork::CutOnly,
                    ..here.sides
                },
            )),
            false => Some((here.away, here.y, here.sides)),
        }
    });
    soften(data, placement, &mut out.ground, 2);
    // The new heights, to find where the water and the edge go.
    let changed: HashMap<usize, f32> = out.ground.changes.iter().copied().collect();
    let after = |index: usize| {
        placement.world_y(
            changed
                .get(&index)
                .copied()
                .unwrap_or_else(|| data.heights()[index]),
        )
    };
    let (size_x, size_z) = data.size();
    let low = placement.to_grid(data, min.x, min.y).floor();
    let high = placement.to_grid(data, max.x, max.y).ceil();
    let clamp = |v: f32, cap: usize| (v.max(0.0) as usize).min(cap);
    let (x0, z0) = (clamp(low.x, size_x), clamp(low.y, size_z));
    let (x1, z1) = (clamp(high.x + 1.0, size_x), clamp(high.y + 1.0, size_z));
    // Water spreads out from the channel's middle to every cell next to
    // one with water whose lowest corner is under it, so the water's edge
    // is always where it meets the ground (a cell left out beside one
    // with water would show its mesh's edge as a step). It goes no
    // farther than the banks' flat tops, never over water already as
    // high, nor under the flood.
    let cells_x = size_x.saturating_sub(1);
    let cell_size = placement.cell_size(data).max_element();
    let (cx1, cz1) = (x1.min(cells_x), z1.min(size_z.saturating_sub(1)));
    let lowest_corner = |x: usize, z: usize| {
        [0, 1, size_x, size_x + 1]
            .iter()
            .map(|&corner| after(z * size_x + x + corner))
            .fold(f32::INFINITY, f32::min)
    };
    // Each cell's level (world Y) if water can stand in it.
    let level_of = |x: usize, z: usize, middle_only: bool| -> Option<f32> {
        let middle = placement.to_world_xz(data, Vec2::new(x as f32 + 0.5, z as f32 + 0.5));
        let (offset, past, station) = nearest(&stations, middle)?;
        // Past the flat tops too, as far as blending them in can have
        // lowered them.
        let reach = if middle_only {
            0.0
        } else {
            berm + 2.0 * cell_size
        };
        if across(offset, past, &station, &base, 0.0).away > reach {
            return None;
        }
        // A spring: the first stretch is a damp groove with no water.
        if lowest_corner(x, z) >= station.water || station.dry {
            return None;
        }
        // Where the flood stands as high, painted at the flood's level:
        // not drawn there, but the river's own water beside it meets it
        // as one surface, not a step with foam along it.
        let level = match river.flood {
            Some(flood) if flood >= station.water => flood,
            _ => station.water,
        };
        let there = data
            .water()
            .get(z * size_x + x)
            .copied()
            .unwrap_or(NO_WATER);
        (there == NO_WATER || placement.world_y(there) < level - 1e-4).then_some(level)
    };
    let (w, d) = (cx1.saturating_sub(x0), cz1.saturating_sub(z0));
    let mut seen = vec![false; w * d];
    let mut queue = std::collections::VecDeque::new();
    for z in z0..cz1 {
        for x in x0..cx1 {
            if let Some(level) = level_of(x, z, true) {
                seen[(z - z0) * w + x - x0] = true;
                queue.push_back((x, z, level));
            }
        }
    }
    let mut bounds = Bounds::default();
    while let Some((x, z, level)) = queue.pop_front() {
        out.water
            .push((z * size_x + x, placement.height_of(level).clamp(0.0, 1.0)));
        bounds.add(x, z);
        let near = [
            (x.wrapping_sub(1), z),
            (x + 1, z),
            (x, z.wrapping_sub(1)),
            (x, z + 1),
        ];
        for (nx, nz) in near {
            if nx < x0 || nx >= cx1 || nz < z0 || nz >= cz1 || seen[(nz - z0) * w + nx - x0] {
                continue;
            }
            seen[(nz - z0) * w + nx - x0] = true;
            if let Some(level) = level_of(nx, nz, false) {
                queue.push_back((nx, nz, level));
            }
        }
    }
    out.water.sort_by_key(|&(index, _)| index);
    out.water_rect = bounds.rect();
    // The edge layer: a band round the waterline, wider on the inside of
    // bends, broken up; and stones in spots along it.
    let paint_of = |layer: Option<usize>| {
        layer
            .filter(|&layer| layer < MAX_TERRAIN_LAYERS)
            .map(|layer| Operation::Paint {
                layer,
                mode: PaintMode::Blend,
                locked: [false; MAX_TERRAIN_LAYERS],
            })
    };
    let (edge, stones) = (paint_of(river.edge), paint_of(river.stones));
    if edge.is_some() || stones.is_some() {
        let mut bounds = Bounds::default();
        for z in z0..z1 {
            for x in x0..x1 {
                let at = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
                let Some((offset, past, station)) = nearest(&stations, at) else {
                    continue;
                };
                let here = across(offset, past, &station, &base, berm);
                // Along the water, not over every low field beside it.
                // Widest on the inside of a bend, where a river drops its
                // sand and gravel.
                let spread = berm
                    + station.half
                        * if here.inside {
                            0.3 + 0.6 * station.bend.abs()
                        } else {
                            0.2
                        };
                if here.away > spread * 1.5 {
                    continue;
                }
                let index = z * size_x + x;
                let above = after(index) - station.water;
                // Its top wanders up and down the bank, and it meets the
                // grass over a short way, not one soft line along a
                // contour; tufts of it lie a little higher up.
                let top = EDGE_ABOVE
                    * if here.inside { 1.5 } else { 0.7 }
                    * (0.45 + 1.1 * speckle(at + Vec2::splat(31.0), 6.0));
                let under = smoothstep((above + EDGE_BELOW) / 0.4);
                let tufts = smoothstep((speckle(at + Vec2::splat(13.0), 2.5) - 0.7) / 0.1)
                    * smoothstep((top * 2.2 - above) / 0.3);
                let band = under * smoothstep((top - above) / 0.25).max(tufts);
                let near = 1.0
                    - smoothstep(
                        here.away / (spread * (0.5 + speckle(at + Vec2::splat(19.0), 7.0))),
                    );
                // In patches: stretches of grass or bare soil meet the
                // water between them, more of them on the outside of a
                // bend, few on its inside where the bars are.
                let patches = speckle(at, 11.0) * 0.7 + speckle(at + Vec2::splat(57.0), 4.0) * 0.3;
                let bar = if here.inside {
                    station.bend.abs() * 1.6
                } else {
                    0.0
                };
                let patch = smoothstep((patches - 0.42) / 0.16).max(bar.min(1.0));
                let amount = band * near * patch * (0.6 + 0.4 * speckle(at, 3.0));
                // Stones in spots a unit or two across, from under the
                // water to the band's top, on bars and between them alike.
                let spots = smoothstep((speckle(at + Vec2::splat(71.0), 1.6) - 0.76) / 0.06);
                let stony = spots * under * smoothstep((top * 1.3 - above) / 0.3) * near;
                let Some(&before) = data.paint().get(index) else {
                    continue;
                };
                let mut painted = before;
                if let Some(edge) = &edge
                    && amount >= 0.02
                {
                    painted = brush::paint_sample(painted, edge, amount);
                }
                if let Some(stones) = &stones
                    && stony >= 0.02
                {
                    painted = brush::paint_sample(painted, stones, stony * 0.9);
                }
                if painted != before {
                    out.paint.push((index, painted));
                    bounds.add(x, z);
                }
            }
        }
        out.paint_rect = bounds.rect();
    }
    out.fall = stations.first().map_or(0.0, |s| s.water) - stations.last().map_or(0.0, |s| s.water);
    out.surface = stations
        .iter()
        .map(|s| Vec3::new(s.at.x, s.water, s.at.y))
        .collect();
    out.halves = stations.iter().map(|s| s.half).collect();
    out
}

/// Blends `planned`'s new ground into itself and the land round it,
/// `passes` passes (a river's 2) of a 3 by 3 blur over the samples it
/// changes and two round them, so the banks' tops and toes have no crease a sample wide that
/// shows the grid (a bank running across the grid would draw as a
/// sawtooth otherwise). Its earth is counted again after.
pub(crate) fn soften(
    data: &TerrainData,
    placement: &Placement,
    planned: &mut GradePlan,
    passes: usize,
) {
    if planned.changes.is_empty() {
        return;
    }
    let (size_x, size_z) = data.size();
    let rect = planned.rect.grown(3, size_x, size_z);
    let (w, d) = (rect.width(), rect.depth());
    let heights = data.heights();
    let mut now = vec![0.0f32; w * d];
    let mut touched = vec![false; w * d];
    for z in 0..d {
        for x in 0..w {
            now[z * w + x] = heights[(rect.z0 + z) * size_x + rect.x0 + x];
        }
    }
    for &(index, height) in &planned.changes {
        let (x, z) = (index % size_x - rect.x0, index / size_x - rect.z0);
        now[z * w + x] = height;
        for dz in z.saturating_sub(2)..(z + 3).min(d) {
            for dx in x.saturating_sub(2)..(x + 3).min(w) {
                touched[dz * w + dx] = true;
            }
        }
    }
    for _ in 0..passes {
        let was = now.clone();
        for z in 0..d {
            for x in 0..w {
                if !touched[z * w + x] {
                    continue;
                }
                let mut sum = 0.0;
                let mut weight = 0.0;
                for (dz, wz) in [(-1i32, 1.0f32), (0, 2.0), (1, 1.0)] {
                    for (dx, wx) in [(-1i32, 1.0f32), (0, 2.0), (1, 1.0)] {
                        let (sx, sz) = (x as i32 + dx, z as i32 + dz);
                        if sx < 0 || sz < 0 || sx >= w as i32 || sz >= d as i32 {
                            continue;
                        }
                        sum += was[sz as usize * w + sx as usize] * wx * wz;
                        weight += wx * wz;
                    }
                }
                now[z * w + x] = sum / weight;
            }
        }
    }
    let cell = placement.cell_size(data);
    let area = cell.x * cell.y;
    let tall = placement.size.y;
    let (mut cut, mut fill, mut deepest, mut highest) = (0.0, 0.0, 0.0f32, 0.0f32);
    let mut bounds = Bounds::default();
    planned.changes.clear();
    for z in 0..d {
        for x in 0..w {
            let index = (rect.z0 + z) * size_x + rect.x0 + x;
            let moved = (now[z * w + x] - heights[index]) * tall;
            if moved.abs() < grade::UNCHANGED {
                continue;
            }
            if moved > 0.0 {
                fill += moved * area;
                highest = highest.max(moved);
            } else {
                cut -= moved * area;
                deepest = deepest.max(-moved);
            }
            planned.changes.push((index, now[z * w + x]));
            bounds.add(rect.x0 + x, rect.z0 + z);
        }
    }
    planned.cut = cut;
    planned.fill = fill;
    planned.deepest_cut = deepest;
    planned.highest_fill = highest;
    planned.rect = bounds.rect();
}

/// Carves `river` into `data` and returns what it did ([`plan`]'s answer).
pub fn apply(data: &mut TerrainData, placement: &Placement, river: &River) -> RiverPlan {
    let planned = plan(data, placement, river);
    write(data, &planned);
    planned
}

/// Writes `planned`'s bed, banks, water and edge into `data`.
pub fn write(data: &mut TerrainData, planned: &RiverPlan) {
    grade::write(data, &planned.ground);
    if !planned.water.is_empty() {
        let water = data.water_mut_in(planned.water_rect);
        for &(index, level) in &planned.water {
            water[index] = level;
        }
    }
    if !planned.paint.is_empty() {
        let paint = data.paint_mut_in(planned.paint_rect);
        for &(index, weights) in &planned.paint {
            paint[index] = weights;
        }
    }
}

/// The level (world Y) of the water over world `at`, painted or the
/// flood, if the ground there is under it.
fn water_over(
    data: &TerrainData,
    placement: &Placement,
    flood: Option<f32>,
    at: Vec2,
) -> Option<f32> {
    let ground = placement.ground_y(data, at.x, at.y)?;
    let grid = placement.to_grid(data, at.x, at.y);
    let painted = data
        .water_at(grid.x as usize, grid.y as usize)
        .map(|level| placement.world_y(level))
        .filter(|&level| level > ground);
    let flood = flood.filter(|&flood| flood > ground);
    match (painted, flood) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

/// The water's level (world Y) over or beside `at`: over it, else the
/// lowest within half `reach` of it, else within `reach`. So an end drawn
/// to a lake's shore (or onto another river) joins it, not only one
/// clicked inside it, and joins a sloping river where it's nearest.
fn water_near(
    data: &TerrainData,
    placement: &Placement,
    flood: Option<f32>,
    at: Vec2,
    reach: f32,
) -> Option<f32> {
    water_over(data, placement, flood, at).or_else(|| {
        [0.5, 1.0].into_iter().find_map(|ring| {
            (0..8)
                .filter_map(|i| {
                    let angle = i as f32 * std::f32::consts::FRAC_PI_4;
                    let p = at + Vec2::new(angle.cos(), angle.sin()) * reach * ring;
                    water_over(data, placement, flood, p)
                })
                .reduce(f32::min)
        })
    })
}

/// The river's middle from its higher end, a station every half a cell or
/// so; whether that's the line's last point; and the levels of the water it
/// runs into and out of (see [`RiverPlan::head`]). `None` for a line too
/// short or with no ground under it.
#[allow(clippy::type_complexity)]
fn stations(
    data: &TerrainData,
    placement: &Placement,
    river: &River,
) -> Option<(Vec<Station>, bool, Option<f32>, Option<f32>)> {
    let step = (placement.cell_size(data).min_element() / 2.0).max(0.1);
    let mut line = curve(&river.line, step);
    let along: Vec<f32> = std::iter::once(0.0)
        .chain(line.windows(2).scan(0.0, |total, pair| {
            *total += pair[0].distance(pair[1]);
            Some(*total)
        }))
        .collect();
    let length = along.last().copied().unwrap_or(0.0);
    if line.len() < 2 || length < NARROWEST {
        return None;
    }
    let ground = |p: Vec2| placement.ground_y(data, p.x, p.y);
    let reach = (river.width.max(NARROWEST) * 0.5).max(JOIN_REACH);
    let near = |p: Vec2| water_near(data, placement, river.flood, p, reach);
    // Which end is higher: an end in water is as high as the water.
    let height = |p: Vec2| match (near(p), ground(p)) {
        (Some(water), ground) => Some(ground.map_or(water, |g| g.max(water))),
        (None, ground) => ground,
    };
    let reversed = match (height(line[0]), height(line[line.len() - 1])) {
        (Some(first), Some(last)) => last > first,
        _ => false,
    };
    let along: Vec<f32> = if reversed {
        line.reverse();
        along.iter().rev().map(|s| length - s).collect()
    } else {
        along
    };
    let head = near(line[0]);
    let mut grounds: Vec<Option<f32>> = line.iter().map(|&p| ground(p)).collect();
    // Leaving a lake, its first stretch is in the lake: there its water is
    // the lake's, not the lake's bed's.
    if let Some(level) = head {
        for (y, &p) in grounds.iter_mut().zip(&line) {
            if !water_over(data, placement, river.flood, p).is_some_and(|w| w >= level - 0.05) {
                break;
            }
            *y = Some(level + BANK);
        }
    }
    // Off the terrain the water keeps the last level it had.
    let start = grounds.iter().find_map(|&y| y)?;
    // From a lake it starts at the lake's level, cutting down to it
    // through any higher ground at the shore.
    let mut lowest = head.map_or(start, |level| level + BANK);
    let banks: Vec<f32> = grounds
        .iter()
        .map(|&y| {
            lowest = lowest.min(y.unwrap_or(lowest));
            lowest
        })
        .collect();
    let width = river.width.max(NARROWEST);
    let depth = river.depth.max(SHALLOWEST);
    // A short river's spring, dry groove and running out take shares of
    // its length rather than of its width.
    let fade = (SOURCE_WIDTHS * width).min(length * SHORT_FADE).max(1e-3);
    let dry = (SOURCE_DRY * width).min(length * SHORT_DRY);
    let end = (END_WIDTHS * width).min(length * SHORT_FADE).max(1e-3);
    let n = banks.len();
    let mouth = near(line[n - 1]);
    // Eased over about the river's width, which keeps it falling (an
    // average of a falling line falls), never above its banks, and never
    // below the water it runs into.
    let ease = ((width / step) as usize).max(1);
    let mut sums = vec![0.0f64; n + 1];
    for (i, &y) in banks.iter().enumerate() {
        sums[i + 1] = sums[i] + f64::from(y);
    }
    let seed = river
        .line
        .iter()
        .fold(0.0f32, |seed, p| seed + p.x * 0.013 + p.y * 0.029)
        .rem_euclid(std::f32::consts::TAU);
    let mut stations: Vec<Station> = (0..n)
        .map(|i| {
            let (from, to) = (i.saturating_sub(ease), (i + ease + 1).min(n));
            // Past the ends the line goes on level, so the ends ease too.
            let before = ease.saturating_sub(i) as f64 * f64::from(banks[0]);
            let after = (i + ease + 1).saturating_sub(n) as f64 * f64::from(banks[n - 1]);
            let eased = ((sums[to] - sums[from] + before + after) / (2 * ease + 1) as f64) as f32;
            let s = along[i];
            // Narrow and shallow at a spring, spreading at a mouth; out
            // of a lake, at full width from the start with a short mouth
            // in its shore (coordinator 2026-12-29: a river drawn into a
            // painted lake narrowed to a thread at the shore, its source).
            let from = if head.is_some() {
                s + 2.0 * (fade + dry)
            } else {
                s
            };
            let source = smoothstep(from / fade);
            // The width eases out (quickly at first, then levelling), so
            // the start is rounded; the depth eases in and out.
            let opens = 1.0 - (1.0 - (from / fade).clamp(0.0, 1.0)).powi(2);
            let spread = mouth.map_or(0.0, |_| {
                smoothstep(1.0 - (length - s) / (MOUTH_WIDTHS * width))
            });
            let outflow = head.map_or(0.0, |_| smoothstep(1.0 - s / (MOUTH_WIDTHS * width)));
            let outlet = head.map_or(0.0, |_| smoothstep(1.0 - s / (HEAD_WIDTHS * width)));
            // Ending on dry land, it runs out.
            let runs_out = match mouth {
                Some(_) => 0.0,
                None => smoothstep(1.0 - (length - s) / end),
            };
            let mut water = eased.min(banks[i]) - BANK;
            if let Some(mouth) = mouth {
                // Down to the lake's own level by the time it gets there,
                // so the two waters meet as one surface.
                water = (water + (mouth - water) * spread).max(mouth);
            }
            if let Some(head) = head {
                // Level with the lake it leaves, then easing down.
                water = (water + (head - water) * outflow).min(head);
            }
            let wander = 1.0 + river.wander.clamp(0.0, 0.5) * wobble(s, width * 2.5, seed);
            let half = width / 2.0
                * wander
                * (SOURCE_NARROW + (1.0 - SOURCE_NARROW) * opens)
                * (1.0 + (MOUTH_SPREAD - 1.0) * spread)
                * (1.0 + (HEAD_SPREAD - 1.0) * outlet)
                * (1.0 - (1.0 - END_NARROW) * runs_out);
            Station {
                at: line[i],
                along: (line[(i + 1).min(n - 1)] - line[i.saturating_sub(1)]).normalize_or(Vec2::X),
                water,
                half: half.max(NARROWEST / 2.0),
                // Its dry groove has no depth below the water, and the
                // bed only sinks below it once the groove ends, so the
                // water's first edge is where it meets the bed, never a
                // step down onto a drier, deeper groove.
                depth: depth
                    * (0.2 + 0.8 * source)
                    * smoothstep((from - dry) / dry.max(1e-3))
                    * (1.0 - (1.0 - END_SHALLOW) * runs_out),
                bend: 0.0,
                from_source: from,
                dry: from < dry,
            }
        })
        .collect();
    // How hard it bends: how far its direction turns over about its width,
    // for its width (a bend as tight as the river is wide is 1).
    let span = ease.max(2);
    let bends: Vec<f32> = (0..n)
        .map(|i| {
            let (a, b) = (i.saturating_sub(span), (i + span).min(n - 1));
            let (from, to) = (stations[a].along, stations[b].along);
            let turn = from.perp_dot(to).atan2(from.dot(to));
            (turn / (along[b] - along[a]).max(1e-3) * width).clamp(-1.0, 1.0)
        })
        .collect();
    for (station, bend) in stations.iter_mut().zip(bends) {
        station.bend = bend;
    }
    Some((stations, reversed, mouth, head))
}

#[cfg(test)]
#[path = "river_tests.rs"]
mod tests;
