//! Coasts: the ground along a sea's or a lake's waterline shaped as a
//! beach, a cliff or a quay.
//!
//! A [`Coast`] is a line along the waterline (world X, Z, the points a
//! person clicked, drawn as a smooth curve through them), the water's
//! level (world Y) and the kind of [`Shore`]. Which side of the line the
//! water is on is found from the ground: the side that lies lower along
//! it. Across the line every point gets a profile by how far inland it is
//! (negative out in the water):
//!
//! - **Beach**: an even slope from [`BEACH_DROP`] under the water up to
//!   [`BEACH_RISE`] over it most of the way inland, a flatter strip above
//!   the tide, then a low dune ([`DUNE_HIGH`]) along its top
//!   [`Coast::width`] units inland, rising and falling along it; sand
//!   painted over it where the terrain has a sand layer, thinning out
//!   gradually up the dune so the grass comes in a little at a time.
//! - **Cliff**: a steep face (about [`CLIFF_RUN`] across for each unit of
//!   height) over a slope of fallen rock ([`SCREE_RUN`], up the lowest
//!   [`SCREE_SHARE`] of it) from [`CLIFF_FOOT`] under the water up to
//!   about [`Coast::height`] over it. Along the line its top rises and
//!   falls by up to [`CLIFF_TOP_VARIES`] of its height, its edge wanders
//!   in and out by up to [`CLIFF_WANDER`] (headlands and bays), its face
//!   is pushed in and out by up to [`CLIFF_GULLIES`] more by noise across
//!   it as well as along (buttresses, gullies and cracks running down it,
//!   a broken top edge), it rises in beds of [`CLIFF_BED`] with ledges in
//!   some stretches, and it's steeper in places than others, so no
//!   stretch is a wall; blocks fallen from it lie off its foot out to
//!   [`BLOCK_REACH`], some standing out of the water. Over its last
//!   [`CLIFF_TAPER`] at either end it comes down to meet the land beside
//!   it. A heightfield has one height a point, so it can't overhang.
//!   Where the land behind is already higher than that, its top is the
//!   land's. Land lower than its top is built up to it and slopes gently
//!   back down behind; the sea in front is dug to its foot; the face and
//!   its scree are painted with a rock layer if the terrain has one.
//! - **Quay**: a level apron [`QUAY_ABOVE`] over the water,
//!   [`QUAY_APRON`] deep, standing straight up out of water
//!   [`QUAY_DEPTH`] deep, for a quay wall to stand against.
//!
//! Past its band and past the line's ends the ground slopes back to the
//! land with [`grade::Sides`], as a pad's does (`grade::plan_with`).
//! [`plan`] works it out without changing anything; [`write`] makes it so.
//!
//! Tests: `coast_tests.rs`.

use axcenity_core::{MAX_TERRAIN_LAYERS, PaintWeights, SampleRect, TerrainData};
use glam::Vec2;

use crate::Placement;
use crate::brush::{self, Operation, PaintMode};
use crate::grade::{self, Earthwork, GradePlan, Sides};
use crate::river::{self, Bounds, smoothstep, speckle};

/// How far inland a beach runs by default, in units.
pub const BEACH_WIDTH: f32 = 30.0;
/// How high over the water a beach's top is.
pub const BEACH_RISE: f32 = 2.5;
/// How deep under the water a beach's slope runs out to.
pub const BEACH_DROP: f32 = 2.0;
/// How far up a beach its even slope runs, as a share of its width; then
/// a flatter strip rising [`BERM_RISE`], then the dune's front from
/// [`DUNE_FROM`] to its crest at its width.
const SHORE_SHARE: f32 = 0.7;
const BERM_RISE: f32 = 0.25;
const DUNE_FROM: f32 = 0.85;
/// How high a beach's dune stands over its strip above the tide, for a
/// beach 40 wide (narrower, lower).
pub const DUNE_HIGH: f32 = 2.0;
/// How high over the water a cliff's top is by default.
pub const CLIFF_HEIGHT: f32 = 12.0;
/// Units across for each unit of height a cliff's face slopes.
pub const CLIFF_RUN: f32 = 0.25;
/// How deep under the water a cliff's foot is.
pub const CLIFF_FOOT: f32 = 2.0;
/// How far inland from a cliff's edge its land is made up to its top.
pub const CLIFF_TOP: f32 = 4.0;
/// How much a cliff's top rises and falls along it, as a share of its
/// height.
pub const CLIFF_TOP_VARIES: f32 = 0.22;
/// How far a cliff's face is pushed in and out from place to place, in
/// units, by noise across it as well as along: buttresses, gullies and
/// cracks that run down it, and a broken top edge.
pub const CLIFF_GULLIES: f32 = 3.0;
/// The most [`CLIFF_GULLIES`] is multiplied by, either way.
const PUSH_MOST: f32 = 3.2;
/// How tall a cliff's beds of rock are, in units: where a cliff is bedded
/// its face rises in steps, a steep riser and a ledge each.
pub const CLIFF_BED: f32 = 5.0;
/// How much of each bed's width across its riser takes; the rest is its
/// ledge.
const BED_RISER: f32 = 0.35;
/// How much gentler a bedded face is on average (units across for each up),
/// so its ledges are wide enough to see.
const BED_RUN: f32 = 0.35;
/// How far out from a cliff's scree fallen blocks lie, in units, and how
/// high over the water the biggest stand.
pub const BLOCK_REACH: f32 = 9.0;
pub const BLOCK_TOP: f32 = 3.2;
/// How far from its ends a cliff comes down to the land beside it.
pub const CLIFF_TAPER: f32 = 14.0;
/// How far a cliff's edge wanders in and out of its line, in units.
pub const CLIFF_WANDER: f32 = 3.0;
/// Units across for each unit of height a cliff's scree slopes.
pub const SCREE_RUN: f32 = 1.1;
/// How high over the water a strip of beach at a cliff's foot lies where
/// it meets the scree, how wide it is at most, and how gently (units
/// across a unit down) it runs out into the water.
pub const FOOT_BEACH_HIGH: f32 = 0.6;
pub const FOOT_BEACH_WIDE: f32 = 5.0;
const FOOT_BEACH_RUN: f32 = 10.0;
/// How much of a cliff's height its scree reaches up, on average.
pub const SCREE_SHARE: f32 = 0.2;
/// Units across for each unit of height the land behind a cliff's top
/// slopes back down to the old ground.
const CLIFF_BACK: f32 = 5.0;
/// How far inland from a cliff's line the land's own height is read.
const LAND_READ: f32 = CLIFF_TOP + CLIFF_WANDER + 3.0;
/// How high over the water a quay's apron is.
pub const QUAY_ABOVE: f32 = 4.0;
/// How far inland a quay's level apron runs.
pub const QUAY_APRON: f32 = 6.0;
/// How deep the water is at a quay's face.
pub const QUAY_DEPTH: f32 = 8.0;
/// How far out into the water a cliff's foot and a quay's depth run.
pub const SEA_OUT: f32 = 6.0;
/// How far either way the ground is read to tell the water's side.
const PROBE: f32 = 8.0;

/// The kind of shore a coast is shaped as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shore {
    #[default]
    Beach,
    Cliff,
    Quay,
}

impl Shore {
    pub const ALL: [Shore; 3] = [Shore::Beach, Shore::Cliff, Shore::Quay];
}

/// A coast to shape.
#[derive(Clone, Debug, PartialEq)]
pub struct Coast {
    /// Points along the waterline, world X and Z.
    pub line: Vec<Vec2>,
    pub shore: Shore,
    /// The water's level, world Y.
    pub water: f32,
    /// How far inland a beach runs.
    pub width: f32,
    /// How high over the water a cliff stands.
    pub height: f32,
    /// The layer painted over a beach (sand) or a cliff's face (rock).
    pub paint: Option<usize>,
    /// The layer painted over the strips of beach at a cliff's foot
    /// (gravel).
    pub foot_paint: Option<usize>,
}

impl Coast {
    /// A beach along `line` at `water`, with the default sizes.
    pub fn new(line: Vec<Vec2>, shore: Shore, water: f32) -> Coast {
        Coast {
            line,
            shore,
            water,
            width: BEACH_WIDTH,
            height: CLIFF_HEIGHT,
            paint: None,
            foot_paint: None,
        }
    }

    /// How far its band reaches inland and out into the water from the
    /// line, in units.
    pub fn band(&self) -> (f32, f32) {
        match self.shore {
            Shore::Beach => {
                let width = self.width.max(1.0);
                (width, width * BEACH_DROP / BEACH_RISE)
            }
            Shore::Cliff => {
                // Its tallest, gentlest face and scree, wandered out.
                let tall = self.height.max(0.5) * CLIFF_LAND_MOST + CLIFF_FOOT;
                let face = tall * CLIFF_RUN * 1.6 + tall * SCREE_SHARE * 1.3 * SCREE_RUN;
                let shift = CLIFF_WANDER + PUSH_MOST * CLIFF_GULLIES;
                (
                    CLIFF_TOP + shift,
                    face + tall * BED_RUN + shift + SEA_OUT.max(BLOCK_REACH),
                )
            }
            Shore::Quay => (QUAY_APRON, SEA_OUT),
        }
    }

    /// A cliff's shape `along` units from its line's start, with the land
    /// behind it at `land` (world Y) if read.
    ///
    /// Within [`CLIFF_TAPER`] of its ends (`ends` units away) it comes down
    /// toward the water, meeting the land beside it, so it doesn't end in a wall.
    fn cliff_at(&self, along: f32, ends: f32, land: Option<f32>) -> CliffAt {
        let height = self.height.max(0.5);
        let varies = 1.0
            + CLIFF_TOP_VARIES
                * (0.7 * river::wobble(along, 70.0, 1.3) + 0.3 * river::wobble(along, 19.0, 4.1));
        let mut top = self.water + height * varies;
        if let Some(land) = land {
            top = top.max(land.min(self.water + height * CLIFF_LAND_MOST));
        }
        // Down toward the water (land higher than that is left as it is).
        let low = self.water + 0.5;
        if top > low {
            top = low + (top - low) * smoothstep(ends / CLIFF_TAPER);
        }
        let foot = self.water - CLIFF_FOOT;
        let scree_share = SCREE_SHARE * (1.0 + 0.5 * river::wobble(along, 26.0, 9.1));
        let scree = self.water + (top - self.water) * scree_share;
        // Most of a cliff is bedded, in stretches.
        let bedded = smoothstep((river::wobble(along, 45.0, 3.3) + 0.5) / 0.6);
        let run = CLIFF_RUN * (1.0 + 0.6 * river::wobble(along, 33.0, 5.3)) + BED_RUN * bedded;
        // Small cliffs wander less.
        let wander = CLIFF_WANDER
            * (height / 12.0).min(1.0)
            * (0.7 * river::wobble(along, 18.0, 2.2) + 0.3 * river::wobble(along, 41.0, 7.7));
        CliffAt {
            top,
            scree,
            foot,
            face: (top - scree) * run,
            scree_run: (scree - foot) * SCREE_RUN,
            wander,
            bedded,
            // The beds dip gently along it.
            phase: (along * 0.012 + 0.3).rem_euclid(1.0),
            small: (height / 12.0).min(1.0),
            along,
        }
    }

    /// The design at `inland` units from the line (negative in the water)
    /// and `past` units beyond either end: how far outside its band, its
    /// height (world Y) at the nearest point of the band, and its sides.
    fn design(&self, inland: f32, past: f32, at: Vec2, cliff: &CliffAt) -> (f32, f32, Sides) {
        let (inward, out) = self.band();
        // A cliff's edge wanders, in and out of its buttresses and gullies:
        // measured from where its edge is here.
        let (inland, block) = match self.shore {
            Shore::Cliff => cliff.shape(inland, at),
            _ => (inland, 0.0),
        };
        let (inward, out) = match self.shore {
            Shore::Cliff => (
                CLIFF_TOP,
                cliff.face + cliff.scree_run + SEA_OUT.max(BLOCK_REACH),
            ),
            _ => (inward, out),
        };
        let clamped = inland.clamp(-out, inward);
        let away = (inland - inward).max(-out - inland).max(past).max(0.0);
        let water = self.water;
        match self.shore {
            Shore::Beach => {
                let t = clamped / inward;
                let y = if t < 0.0 {
                    water + clamped * BEACH_RISE / inward
                } else if t < SHORE_SHARE {
                    water + BEACH_RISE * t / SHORE_SHARE
                } else if t < DUNE_FROM {
                    water + BEACH_RISE + BERM_RISE * (t - SHORE_SHARE) / (DUNE_FROM - SHORE_SHARE)
                } else {
                    // The dune, higher in places than others.
                    let high =
                        DUNE_HIGH * (inward / 40.0).min(1.0) * (0.55 + 0.6 * speckle(at, 17.0));
                    water
                        + BEACH_RISE
                        + BERM_RISE
                        + high * smoothstep((t - DUNE_FROM) / (1.0 - DUNE_FROM))
                };
                let sides = Sides {
                    side_slope: 4.0,
                    earthwork: Earthwork::CutAndFill,
                    rounding: 1.0,
                };
                (away, y, sides)
            }
            Shore::Cliff => {
                let CliffAt {
                    top,
                    scree,
                    foot,
                    face,
                    scree_run,
                    ..
                } = *cliff;
                if clamped >= 0.0 {
                    // Built up to its top, never cut down to it, and
                    // sloping gently back down behind (past its ends as
                    // steeply as it always did, not out over the water).
                    let behind = past <= (inland - inward).max(0.0);
                    let sides = Sides {
                        side_slope: if behind { CLIFF_BACK } else { 1.5 },
                        earthwork: Earthwork::FillOnly,
                        rounding: 0.6,
                    };
                    (away, top, sides)
                } else if clamped >= -face {
                    let y = scree + (top - scree) * cliff.rise(1.0 + clamped / face);
                    let sides = Sides {
                        side_slope: 0.5,
                        earthwork: Earthwork::CutAndFill,
                        rounding: 0.0,
                    };
                    (away, y, sides)
                } else if clamped >= -face - scree_run {
                    // Fallen rock: steep under the face, spreading out.
                    let t = 1.0 + (clamped + face) / scree_run.max(1e-3);
                    let y = foot + (scree - foot) * t.powf(1.6) + BLOCK_TOP * 0.6 * block;
                    // In places a narrow strip of beach where it meets the
                    // water: from where the scree comes down to just over
                    // the water, running out gently, then down to the foot.
                    let beach = foot_beach(cliff.along);
                    let y = if beach > 0.0 && scree > water + FOOT_BEACH_HIGH {
                        let high = water + FOOT_BEACH_HIGH;
                        let t0 = ((high - foot) / (scree - foot)).powf(1.0 / 1.6);
                        let edge = -face - (1.0 - t0) * scree_run;
                        let wide = FOOT_BEACH_WIDE * beach;
                        let out = (edge - clamped).max(0.0);
                        let strip = if out < wide {
                            high - out / FOOT_BEACH_RUN
                        } else {
                            high - wide / FOOT_BEACH_RUN - (out - wide) * 1.5
                        };
                        y.max(strip)
                    } else {
                        y
                    };
                    let sides = Sides {
                        side_slope: 0.5,
                        earthwork: Earthwork::CutAndFill,
                        rounding: 0.0,
                    };
                    (away, y, sides)
                } else if block > 0.02 && away <= 0.0 {
                    // A block fallen from the face, some standing out of
                    // the water.
                    let high =
                        self.water + BLOCK_TOP * (0.4 + 0.6 * speckle(at + Vec2::splat(7.0), 5.0));
                    let sides = Sides {
                        side_slope: 0.5,
                        earthwork: Earthwork::CutAndFill,
                        rounding: 0.0,
                    };
                    (away, foot + (high - foot) * block, sides)
                } else {
                    // Its sea floor, dug with gentle sides out into the
                    // water but as steep as its face past its ends: a 1 in
                    // 3 side rising from the sea floor cut a ramp a hundred
                    // units long down through the top of a cliff beside it.
                    let sides = Sides {
                        side_slope: if past > 0.0 { 0.5 } else { 3.0 },
                        earthwork: Earthwork::CutOnly,
                        rounding: 1.0,
                    };
                    (away, foot, sides)
                }
            }
            Shore::Quay => {
                if clamped >= 0.0 {
                    let sides = Sides {
                        side_slope: 2.0,
                        earthwork: Earthwork::CutAndFill,
                        rounding: 0.6,
                    };
                    (away, water + QUAY_ABOVE, sides)
                } else {
                    // Dug to its depth, never built up to it.
                    let sides = Sides {
                        side_slope: 2.0,
                        earthwork: Earthwork::CutOnly,
                        rounding: 0.6,
                    };
                    (away, water - QUAY_DEPTH, sides)
                }
            }
        }
    }
}

/// How much higher than its height a cliff's top goes to meet higher land
/// behind it, as a share of its height.
const CLIFF_LAND_MOST: f32 = 1.6;

/// A cliff's shape at one place along it.
#[derive(Clone, Copy, Debug, Default)]
struct CliffAt {
    /// World Y of its top, the top of its scree and its foot.
    top: f32,
    scree: f32,
    foot: f32,
    /// How far across its face and its scree run.
    face: f32,
    scree_run: f32,
    /// How far inland of its line its edge is here.
    wander: f32,
    /// How much it rises in beds here (0 to 1), where its beds start, and
    /// how much of its full roughness a cliff its height takes.
    bedded: f32,
    phase: f32,
    small: f32,
    /// Units along its line.
    along: f32,
}

impl CliffAt {
    /// How far inland of its edge `inland` (from its line) is at `at`,
    /// with its buttresses and gullies, and how much of a fallen block
    /// lies there (0 to 1).
    fn shape(&self, inland: f32, at: Vec2) -> (f32, f32) {
        // Gullies and cracks run straight down the face: narrow, sharp
        // cuts where a sine along it crosses 0, of two spacings (about 15
        // and 25 units) and finer cracks between, each deep in some
        // stretches and shallow in others, so no two are alike;
        // buttresses stand out between them; and the rock is rough in and
        // out along it.
        let along = self.along;
        let ridge = |scale: f32, seed: f32, sharp: i32| {
            (1.0 - river::wobble(along, scale, seed).abs()).powi(sharp)
        };
        let deep =
            |seed: f32| 0.25 + 0.75 * smoothstep((river::wobble(along, 31.0, seed) + 0.3) / 0.9);
        let gullies = deep(4.4) * ridge(5.0, 6.1, 8)
            + 1.3 * deep(9.2) * ridge(8.3, 2.9, 10)
            + 0.35 * deep(1.3) * ridge(2.1, 1.7, 6);
        let buttress = river::wobble(along, 9.0, 8.7);
        // Along it only: noise across it would squeeze and stretch the
        // scree's slope.
        let rough = 2.0 * speckle(Vec2::new(along, 0.5), 3.0) - 1.0;
        let push = (0.6 * buttress - 1.2 * gullies + 0.35 * rough).clamp(-PUSH_MOST, PUSH_MOST);
        let inland = inland - self.wander - CLIFF_GULLIES * self.small * push;
        let blocks = 0.6 * speckle(at, 2.3) + 0.4 * speckle(at + Vec2::new(53.0, 11.0), 3.9);
        let out = -(inland + self.face + self.scree_run);
        let near = 1.0 - smoothstep(out / BLOCK_REACH);
        // Square-shouldered rather than domed.
        (inland, smoothstep((blocks - 0.5) / 0.08).sqrt() * near)
    }

    /// How far up its face (0 to 1) a point `up` of the way across it is,
    /// in beds where it's bedded.
    fn rise(&self, up: f32) -> f32 {
        let beds = ((self.top - self.scree) / CLIFF_BED).round().max(1.0);
        let steps = |t: f32| t.floor() + (t.fract() / BED_RISER).min(1.0);
        let (from, to) = (steps(self.phase), steps(beds + self.phase));
        let stepped = (steps(up * beds + self.phase) - from) / (to - from).max(1e-3);
        up + (stepped - up) * self.bedded
    }
}

/// How much of a strip of beach lies at a cliff's foot `along` units
/// along its line (0 to 1): in stretches, about a third of it.
pub fn foot_beach(along: f32) -> f32 {
    smoothstep((river::wobble(along, 37.0, 6.6) - 0.25) / 0.3)
}

/// How much of a slope of scree lies at a cliff's foot `along` units
/// along its line (0 to 1): in stretches, about a third of it, mostly
/// apart from its strips of beach.
pub fn foot_scree(along: f32) -> f32 {
    smoothstep((river::wobble(along, 37.0, 4.0) - 0.1) / 0.3)
}

/// What shaping a coast would do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CoastPlan {
    pub ground: GradePlan,
    /// New paint: (sample index, weights).
    pub paint: Vec<(usize, PaintWeights)>,
    /// The samples `paint` changes.
    pub paint_rect: SampleRect,
    /// The line as drawn, from its first point (world X, Z).
    pub curve: Vec<Vec2>,
    /// True when the water is on the line's left, walking from its first
    /// point.
    pub water_left: bool,
    /// How long it is along the waterline, in units.
    pub length: f32,
    /// How many of its points along the line have land as high as its top
    /// on the water's side: drawn the wrong way round, or not along the
    /// water.
    pub backwards: usize,
}

impl CoastPlan {
    /// Whether it changes anything.
    pub fn any(&self) -> bool {
        self.ground.any() || !self.paint.is_empty()
    }

    /// The samples it changes.
    pub fn rect(&self) -> SampleRect {
        self.ground.rect.union(self.paint_rect)
    }
}

/// Where along `curve` (whose points are `alongs` from its start) is
/// nearest `at`: how far to its left (negative to its right), how far past
/// either end and how far along.
fn nearest(curve: &[Vec2], alongs: &[f32], at: Vec2) -> Option<(f32, f32, f32)> {
    let mut best: Option<(f32, f32, usize, f32)> = None;
    for (i, pair) in curve.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let span = b - a;
        let t = if span.length_squared() > 1e-12 {
            ((at - a).dot(span) / span.length_squared()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let point = a + span * t;
        let distance = point.distance_squared(at);
        if best.is_none_or(|(d, _, _, _)| distance < d) {
            let left = (at - point).dot(span.normalize_or_zero().perp());
            best = Some((distance, left, i, alongs[i] + span.length() * t));
        }
    }
    let (_, left, segment, along) = best?;
    let n = curve.len();
    let first = (curve[1] - curve[0]).normalize_or_zero();
    let last = (curve[n - 1] - curve[n - 2]).normalize_or_zero();
    let past = if segment == 0 {
        (-(at - curve[0]).dot(first)).max(0.0)
    } else {
        0.0
    }
    .max(if segment == n - 2 {
        (at - curve[n - 1]).dot(last).max(0.0)
    } else {
        0.0
    });
    Some((left, past, along))
}

/// What shaping `coast` into `data` (placed by `placement`) would do,
/// without changing anything. Empty for a line under two points or under
/// a unit long.
pub fn plan(data: &TerrainData, placement: &Placement, coast: &Coast) -> CoastPlan {
    let mut out = CoastPlan::default();
    // A point every cell or two: the sides are smooth anyway, and every
    // sample looks along the whole curve.
    let step = placement.cell_size(data).max_element().max(1.0);
    let curve = river::curve(&coast.line, step);
    let length: f32 = curve.windows(2).map(|p| p[0].distance(p[1])).sum();
    if curve.len() < 2 || length < 1.0 {
        return out;
    }
    // The water's side: where the ground lies lower along the line.
    let ground = |p: Vec2| placement.ground_y(data, p.x, p.y);
    let mut lower_left = 0.0;
    for pair in curve.windows(2) {
        let side = (pair[1] - pair[0]).normalize_or_zero().perp();
        if let (Some(left), Some(right)) = (
            ground(pair[0] + side * PROBE),
            ground(pair[0] - side * PROBE),
        ) {
            lower_left += right - left;
        }
    }
    let water_left = lower_left > 0.0;
    let to_land = if water_left { -1.0 } else { 1.0 };
    out.water_left = water_left;
    out.length = length;
    let mut alongs = vec![0.0];
    for pair in curve.windows(2) {
        alongs.push(alongs.last().unwrap() + pair[0].distance(pair[1]));
    }
    // Toward the land from each point.
    let inward_at = |i: usize| {
        let (a, b) = (
            curve[i.min(curve.len() - 2)],
            curve[(i + 1).min(curve.len() - 1)],
        );
        (b - a).normalize_or_zero().perp() * to_land
    };
    // A cliff's land behind it, read once per point and evened out over a
    // few, so its top meets higher land without copying every bump.
    let read: Vec<Option<f32>> = (0..curve.len())
        .map(|i| ground(curve[i] + inward_at(i) * LAND_READ))
        .collect();
    let land: Vec<Option<f32>> = (0..curve.len())
        .map(|i| {
            let near: Vec<f32> = read[i.saturating_sub(3)..(i + 4).min(read.len())]
                .iter()
                .flatten()
                .copied()
                .collect();
            (!near.is_empty()).then(|| near.iter().sum::<f32>() / near.len() as f32)
        })
        .collect();
    let cliff_at = |along: f32| {
        if coast.shore != Shore::Cliff {
            return CliffAt::default();
        }
        let i = alongs
            .partition_point(|&a| a <= along)
            .clamp(1, alongs.len() - 1);
        let span = (alongs[i] - alongs[i - 1]).max(1e-6);
        let t = ((along - alongs[i - 1]) / span).clamp(0.0, 1.0);
        let here = match (land[i - 1], land[i]) {
            (Some(a), Some(b)) => Some(a + (b - a) * t),
            (a, b) => a.or(b),
        };
        coast.cliff_at(along, along.min(length - along), here)
    };
    // Where the land on the water's side already stands over its top.
    let (inward, outward) = coast.band();
    out.backwards = (0..curve.len() - 1)
        .filter(|&i| {
            let cliff = coast.cliff_at(alongs[i], f32::INFINITY, None);
            let top = coast.design(inward, 0.0, curve[i], &cliff).1;
            ground(curve[i] - inward_at(i) * outward.min(PROBE)).is_some_and(|y| y > top)
        })
        .count();
    let (mut min, mut max) = (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY));
    for &p in &curve {
        min = min.min(p);
        max = max.max(p);
    }
    let band = inward.max(outward);
    let (min, max) = (min - Vec2::splat(band), max + Vec2::splat(band));
    let reach = [inward + 1.0, -outward - 1.0, 0.0]
        .into_iter()
        .map(|inland| {
            let cliff = cliff_at(0.0);
            coast
                .design(inland, 0.0, Vec2::ZERO, &cliff)
                .2
                .reach(placement)
        })
        .fold(0.0, f32::max);
    out.ground = grade::plan_with(data, placement, reach, (min, max), |at| {
        let (left, past, along) = nearest(&curve, &alongs, at)?;
        Some(coast.design(left * to_land, past, at, &cliff_at(along)))
    });
    // A cliff's creases (its edge, its beds, its blocks) blended once into
    // themselves and the land round them: a crease a sample wide running
    // across the grid draws as a row of teeth (the coast sheet's cove,
    // 2026-12-25), as a river's banks did.
    if coast.shore == Shore::Cliff {
        river::soften(data, placement, &mut out.ground, 1);
    }
    // Paint: sand over a beach in patches, rock over a cliff's face, and
    // gravel over the strips of beach at its foot.
    let operation = |layer: Option<usize>| {
        layer
            .filter(|&layer| layer < MAX_TERRAIN_LAYERS && coast.shore != Shore::Quay)
            .map(|layer| Operation::Paint {
                layer,
                mode: PaintMode::Blend,
                locked: [false; MAX_TERRAIN_LAYERS],
            })
    };
    let main = operation(coast.paint);
    let foot = operation(coast.foot_paint).filter(|_| coast.shore == Shore::Cliff);
    if main.is_some() || foot.is_some() {
        // The ground as it will be, where it changes.
        let shaped: std::collections::HashMap<usize, f32> =
            out.ground.changes.iter().copied().collect();
        let (size_x, size_z) = data.size();
        // A beach's sand runs on out under the sea past its band, and
        // past its ends (`end_fade`, at most 2.2 times its length).
        let sea = match coast.shore {
            Shore::Beach => Vec2::splat(SEA_SAND_REACH.max(2.2 * (END_FADE + SEA_END_FADE))),
            _ => Vec2::ZERO,
        };
        let (min, max) = (min - sea, max + sea);
        let low = placement.to_grid(data, min.x, min.y).floor();
        let high = placement.to_grid(data, max.x, max.y).ceil();
        let clamp = |v: f32, size: usize| (v.max(0.0) as usize).min(size);
        let (x0, z0) = (clamp(low.x, size_x), clamp(low.y, size_z));
        let (x1, z1) = (clamp(high.x + 1.0, size_x), clamp(high.y + 1.0, size_z));
        let mut bounds = Bounds::default();
        for z in z0..z1 {
            for x in x0..x1 {
                let at = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
                let Some((left, past, along)) = nearest(&curve, &alongs, at) else {
                    continue;
                };
                let inland = left * to_land;
                let index = z * size_x + x;
                let height = shaped
                    .get(&index)
                    .or_else(|| data.heights().get(index))
                    .map_or(f32::MAX, |&h| placement.world_y(h));
                // A beach's sand on the sea bed fades out past its ends
                // as gradually as it does out to sea.
                let under = match coast.shore {
                    Shore::Beach => smoothstep((coast.water - height) / 2.0),
                    _ => 0.0,
                };
                let fade = end_fade(past, at, END_FADE + SEA_END_FADE * under);
                let gravel = if foot.is_some() {
                    let low = coast.water - 0.6;
                    let high = coast.water + FOOT_BEACH_HIGH + 0.3;
                    let on = (height > low && height < high && inland < 0.5) as u8 as f32;
                    on * foot_beach(along).min(1.0) * (0.8 + 0.2 * speckle(at, 1.7)) * fade
                } else {
                    0.0
                };
                let amount = match coast.shore {
                    Shore::Beach => {
                        // All the way down into the water, thinning out
                        // gradually up its dune and a little past it: where
                        // it thins is moved about by noise at a few sizes,
                        // so the grass comes in a tuft and a patch at a
                        // time, never along a line or in squares.
                        let noise = 0.5 * speckle(at, 7.0)
                            + 0.3 * speckle(at + Vec2::new(31.0, 11.0), 2.6)
                            + 0.2 * speckle(at + Vec2::new(5.0, 47.0), 1.3);
                        let up = inland / inward + 0.35 * (noise - 0.5);
                        let top = 1.0 - smoothstep((up - DUNE_FROM + 0.1) / 0.35);
                        top * sea_sand(coast.water - height, -inland - outward, at)
                    }
                    Shore::Cliff => {
                        let cliff = cliff_at(along);
                        let (inland, block) = cliff.shape(inland, at);
                        let face = cliff.face + cliff.scree_run;
                        let on = (inland < 0.5 && inland > -face - 0.5) || block > 0.02;
                        on as u8 as f32 * (0.75 + 0.25 * speckle(at, 2.0))
                    }
                    Shore::Quay => 0.0,
                } * fade;
                let Some(&before) = data.paint().get(index) else {
                    continue;
                };
                let mut painted = before;
                if let Some(operation) = main.as_ref().filter(|_| amount >= 0.02) {
                    painted = brush::paint_sample(painted, operation, amount);
                }
                if let Some(operation) = foot.as_ref().filter(|_| gravel >= 0.02) {
                    painted = brush::paint_sample(painted, operation, gravel);
                }
                if painted != before {
                    out.paint.push((index, painted));
                    bounds.add(x, z);
                }
            }
        }
        out.paint_rect = bounds.rect();
    }
    out.curve = curve;
    out
}

/// How much of a coast's paint reaches `past` units beyond either end of
/// its line, at `at`: all of it at the end, fading out over `length`
/// (`END_FADE` on land), where it fades moved back and forth by noise so a
/// beach or a cliff's rock doesn't end in a straight line across the
/// ground (2026-12-25, the cove: its beach met the grass and the cliffs in
/// hard straight edges).
fn end_fade(past: f32, at: Vec2, length: f32) -> f32 {
    let noise = 0.6 * speckle(at + Vec2::new(13.0, 29.0), 6.0)
        + 0.4 * speckle(at + Vec2::new(71.0, 3.0), 2.2);
    // Never short of its end.
    let ragged = past - length * 0.6 * (2.0 - 2.0 * noise);
    1.0 - smoothstep(ragged / length)
}

/// How far past a coast's ends its paint fades out, in units.
const END_FADE: f32 = 8.0;

/// How much of a beach's sand lies on its sea bed `deep` units under the
/// water and `beyond` units out past its band (negative inside it), at
/// `at`: all of it down to about a sixth of [`SEA_SAND_DEEP`], then
/// thinning out into the floor it lies on by 1.2 times it, in tongues and
/// patches moved about by noise at a few sizes, and all gone
/// [`SEA_SAND_REACH`] out. Until 2026-12-31 it stopped at the band's edge,
/// two units under, in a straight stepped line that the clear water showed
/// from every sea view (the coordinator's sea colour review).
fn sea_sand(deep: f32, beyond: f32, at: Vec2) -> f32 {
    let noise = 0.45 * speckle(at + Vec2::new(17.0, 53.0), 23.0)
        + 0.35 * speckle(at + Vec2::new(61.0, 7.0), 9.0)
        + 0.2 * speckle(at + Vec2::new(3.0, 89.0), 3.5);
    // Gone at from 0.6 to 1.8 times SEA_SAND_DEEP, thinning from a sixth
    // of where it's gone.
    let edge = SEA_SAND_DEEP * (0.5 + noise);
    let by_depth = 1.0 - smoothstep((deep.max(0.0) / edge - 0.2) / 1.0);
    // Out from a sixth to two thirds of the reach, thinning over a third.
    // (By the broad noises only: the fine one moved it a unit at a time.)
    let broad = (0.45 * speckle(at + Vec2::new(17.0, 53.0), 23.0)
        + 0.35 * speckle(at + Vec2::new(61.0, 7.0), 9.0))
        / 0.8;
    let from = SEA_SAND_REACH * (0.15 + 0.5 * broad);
    let by_reach = 1.0 - smoothstep((beyond - from) / (SEA_SAND_REACH * 0.35));
    by_depth * by_reach
}

/// How much further past a beach's ends than [`END_FADE`] its sand on the
/// sea bed fades out, in units.
const SEA_END_FADE: f32 = 24.0;

/// How deep, in units, a beach's sand thins out to nothing on the sea bed
/// (give or take half): about 2.8 m, so a swimmer's chest is over sand.
const SEA_SAND_DEEP: f32 = 8.0;

/// How far past a beach's band its sand can run out under the sea, in
/// units: on a flat sea bed it ends here, whatever the depth.
const SEA_SAND_REACH: f32 = 48.0;

/// Writes `planned`'s ground and paint into `data`.
pub fn write(data: &mut TerrainData, planned: &CoastPlan) {
    grade::write(data, &planned.ground);
    if !planned.paint.is_empty() {
        let paint = data.paint_mut_in(planned.paint_rect);
        for &(index, weights) in &planned.paint {
            paint[index] = weights;
        }
    }
}

/// Land an earlier cliff stands on, to be left as it is by a coast
/// shaped beside it: within `reach` of the line through `curve` (world X,
/// Z), but not past its ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub curve: Vec<Vec2>,
    pub reach: f32,
}

/// How far past a [`Kept`] stretch's reach a coast shaped beside it
/// eases from the ground as it was to its own, in units.
pub const KEPT_EASE: f32 = 6.0;

/// How far `at` is from the line through `curve`, or `None` when its
/// nearest point is one of the line's ends with `at` past it (beside
/// another line that only meets this one's end).
pub fn distance_beside(curve: &[Vec2], at: Vec2) -> Option<f32> {
    let n = curve.len();
    let mut best: Option<(f32, usize, f32)> = None;
    for (i, pair) in curve.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let span = b - a;
        let t = if span.length_squared() > 1e-12 {
            (at - a).dot(span) / span.length_squared()
        } else {
            0.0
        };
        let distance = (a + span * t.clamp(0.0, 1.0)).distance(at);
        if best.is_none_or(|(d, _, _)| distance < d) {
            best = Some((distance, i, t));
        }
    }
    let (distance, segment, t) = best?;
    let past = (segment == 0 && t < 0.0) || (segment + 2 == n && t > 1.0);
    (!past).then_some(distance)
}

/// Leaves the land of each of `kept` as it is in `planned`, easing back
/// to the plan over [`KEPT_EASE`] past its reach: a coast shaped beside
/// the end of an earlier cliff dug the land from under that cliff's
/// blocks, which stood over it like a wall.
pub fn keep(planned: &mut CoastPlan, data: &TerrainData, placement: &Placement, kept: &[Kept]) {
    if kept.is_empty() {
        return;
    }
    let heights = data.heights();
    let share = |index: usize| kept_share(data, placement, kept, index);
    planned.ground.changes.retain_mut(|(index, height)| {
        let old = heights[*index];
        let share = share(*index);
        *height += (old - *height) * share;
        share < 1.0
    });
    planned.paint.retain(|&(index, _)| share(index) < 0.5);
}

/// How much of the ground as it was stays at sample `index` beside
/// `kept`: 1 within a kept stretch, easing to 0 over [`KEPT_EASE`] past
/// its reach.
pub fn kept_share(data: &TerrainData, placement: &Placement, kept: &[Kept], index: usize) -> f32 {
    let (size_x, _) = data.size();
    let grid = Vec2::new((index % size_x) as f32, (index / size_x) as f32);
    let at = placement.to_world_xz(data, grid);
    kept.iter()
        .filter_map(|k| distance_beside(&k.curve, at).map(|d| (d - k.reach) / KEPT_EASE))
        .map(|past| 1.0 - smoothstep(past.clamp(0.0, 1.0)))
        .fold(0.0f32, f32::max)
}

/// Puts back the ground of `kept` as it was in `before` (a copy of
/// `data`'s heights) where something laid after the coast's own shaping,
/// such as a cliff's soil past its ends, changed it.
pub fn keep_heights(data: &mut TerrainData, placement: &Placement, kept: &[Kept], before: &[f32]) {
    if kept.is_empty() {
        return;
    }
    let changed: Vec<(usize, f32)> = data
        .heights()
        .iter()
        .zip(before)
        .enumerate()
        .filter(|(_, (now, was))| now != was)
        .filter_map(|(i, (&now, &was))| {
            let share = kept_share(data, placement, kept, i);
            (share > 0.0).then_some((i, now + (was - now) * share))
        })
        .collect();
    if changed.is_empty() {
        return;
    }
    let (size_x, _) = data.size();
    let (x0, z0, x1, z1) = changed
        .iter()
        .fold((usize::MAX, usize::MAX, 0, 0), |r, &(i, _)| {
            let (x, z) = (i % size_x, i / size_x);
            (r.0.min(x), r.1.min(z), r.2.max(x + 1), r.3.max(z + 1))
        });
    let heights = data.heights_mut_in(SampleRect::new(x0, z0, x1, z1));
    for (i, height) in changed {
        heights[i] = height;
    }
}

/// Shapes `coast` into `data` and returns what it did.
pub fn apply(data: &mut TerrainData, placement: &Placement, coast: &Coast) -> CoastPlan {
    let planned = plan(data, placement, coast);
    write(data, &planned);
    planned
}

#[cfg(test)]
#[path = "coast_tests.rs"]
mod tests;
