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
//! - **Beach**: one even slope from [`BEACH_DROP`] under the water up to
//!   [`BEACH_RISE`] over it, [`Coast::width`] units inland, sand painted
//!   over it in patches where the terrain has a sand layer.
//! - **Cliff**: a steep face ([`CLIFF_RUN`] across for each unit of
//!   height) from [`CLIFF_FOOT`] under the water up to [`Coast::height`]
//!   over it. Land lower than its top is built up to it and land already
//!   higher is left; the sea in front is dug to its foot; the face is
//!   painted with a rock layer if the terrain has one.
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
/// How high over the water a cliff's top is by default.
pub const CLIFF_HEIGHT: f32 = 12.0;
/// Units across for each unit of height a cliff's face slopes.
pub const CLIFF_RUN: f32 = 0.25;
/// How deep under the water a cliff's foot is.
pub const CLIFF_FOOT: f32 = 2.0;
/// How far inland from a cliff's edge its land is made up to its top.
pub const CLIFF_TOP: f32 = 4.0;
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
            Shore::Cliff => (CLIFF_TOP, self.face() + SEA_OUT),
            Shore::Quay => (QUAY_APRON, SEA_OUT),
        }
    }

    /// How far out a cliff's face runs from its edge.
    fn face(&self) -> f32 {
        (self.height.max(0.5) + CLIFF_FOOT) * CLIFF_RUN
    }

    /// The design at `inland` units from the line (negative in the water)
    /// and `past` units beyond either end: how far outside its band, its
    /// height (world Y) at the nearest point of the band, and its sides.
    fn design(&self, inland: f32, past: f32) -> (f32, f32, Sides) {
        let (inward, out) = self.band();
        let clamped = inland.clamp(-out, inward);
        let away = (inland - inward).max(-out - inland).max(past).max(0.0);
        let water = self.water;
        match self.shore {
            Shore::Beach => {
                let y = water + clamped * BEACH_RISE / inward;
                let sides = Sides {
                    side_slope: 4.0,
                    earthwork: Earthwork::CutAndFill,
                    rounding: 1.0,
                };
                (away, y, sides)
            }
            Shore::Cliff => {
                let top = water + self.height.max(0.5);
                let foot = water - CLIFF_FOOT;
                let face = self.face();
                if clamped >= 0.0 {
                    // Built up to its top, never cut down to it.
                    let sides = Sides {
                        side_slope: 1.5,
                        earthwork: Earthwork::FillOnly,
                        rounding: 0.6,
                    };
                    (away, top, sides)
                } else if clamped >= -face {
                    let y = foot + (top - foot) * (1.0 + clamped / face);
                    let sides = Sides {
                        side_slope: 0.5,
                        earthwork: Earthwork::CutAndFill,
                        rounding: 0.0,
                    };
                    (away, y, sides)
                } else {
                    let sides = Sides {
                        side_slope: 3.0,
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

/// Where along `curve` is nearest `at`: how far to its left (negative to
/// its right) and how far past either end.
fn nearest(curve: &[Vec2], at: Vec2) -> Option<(f32, f32)> {
    let mut best: Option<(f32, f32, usize)> = None;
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
        if best.is_none_or(|(d, _, _)| distance < d) {
            let left = (at - point).dot(span.normalize_or_zero().perp());
            best = Some((distance, left, i));
        }
    }
    let (_, left, segment) = best?;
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
    Some((left, past))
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
    // Where the land on the water's side already stands over its top.
    let (inward, outward) = coast.band();
    out.backwards = curve
        .windows(2)
        .filter(|pair| {
            let side = (pair[1] - pair[0]).normalize_or_zero().perp() * to_land;
            let top = coast.design(inward, 0.0).1;
            ground(pair[0] - side * outward.min(PROBE)).is_some_and(|y| y > top)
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
        .map(|inland| coast.design(inland, 0.0).2.reach(placement))
        .fold(0.0, f32::max);
    out.ground = grade::plan_with(data, placement, reach, (min, max), |at| {
        let (left, past) = nearest(&curve, at)?;
        Some(coast.design(left * to_land, past))
    });
    // Paint: sand over a beach in patches, rock over a cliff's face.
    let layer = coast
        .paint
        .filter(|&layer| layer < MAX_TERRAIN_LAYERS && coast.shore != Shore::Quay);
    if let Some(layer) = layer {
        let operation = Operation::Paint {
            layer,
            mode: PaintMode::Blend,
            locked: [false; MAX_TERRAIN_LAYERS],
        };
        let (size_x, size_z) = data.size();
        let low = placement.to_grid(data, min.x, min.y).floor();
        let high = placement.to_grid(data, max.x, max.y).ceil();
        let clamp = |v: f32, size: usize| (v.max(0.0) as usize).min(size);
        let (x0, z0) = (clamp(low.x, size_x), clamp(low.y, size_z));
        let (x1, z1) = (clamp(high.x + 1.0, size_x), clamp(high.y + 1.0, size_z));
        let mut bounds = Bounds::default();
        for z in z0..z1 {
            for x in x0..x1 {
                let at = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
                let Some((left, past)) = nearest(&curve, at) else {
                    continue;
                };
                let inland = left * to_land;
                let amount = match coast.shore {
                    Shore::Beach => {
                        // All the way down into the water, thinning out
                        // over its top third, and in patches up there.
                        let top = 1.0 - smoothstep((inland / inward - 0.65) / 0.35);
                        let patches =
                            speckle(at, 9.0) * 0.7 + speckle(at + Vec2::splat(31.0), 3.0) * 0.3;
                        let patchy = if inland > inward * 0.4 {
                            smoothstep((patches - 0.35) / 0.2)
                        } else {
                            1.0
                        };
                        let inside = (inland >= -outward) as u8 as f32;
                        top * patchy * inside
                    }
                    Shore::Cliff => {
                        let face = coast.face();
                        let on = inland < 0.5 && inland > -face - 0.5;
                        on as u8 as f32 * (0.75 + 0.25 * speckle(at, 2.0))
                    }
                    Shore::Quay => 0.0,
                } * (1.0 - smoothstep(past / 4.0));
                if amount < 0.02 {
                    continue;
                }
                let index = z * size_x + x;
                let Some(&before) = data.paint().get(index) else {
                    continue;
                };
                let painted = brush::paint_sample(before, &operation, amount);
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

/// Shapes `coast` into `data` and returns what it did.
pub fn apply(data: &mut TerrainData, placement: &Placement, coast: &Coast) -> CoastPlan {
    let planned = plan(data, placement, coast);
    write(data, &planned);
    planned
}

#[cfg(test)]
#[path = "coast_tests.rs"]
mod tests;
