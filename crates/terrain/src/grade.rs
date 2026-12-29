//! Grading: ground shaped to a design, the way earthworks are, with sides
//! that slope back to the land.
//!
//! A [`Grade`] is a footprint whose ground should be at a set height (a
//! level pad for a building, a yard or a quay) or rise steadily along a
//! line (a ramp, a rail bed, a bench cut along a hill). Inside the
//! footprint the ground is cut or filled to the design. Outside it, the
//! ground may differ from the design by one unit of height for every
//! [`Sides::side_slope`] units across (2 by default, the 1 in 2 sides
//! roads' embankments have, `procedural::elevation::SKIRT_RUN`), so a pad
//! on a hillside gets a cut slope behind it and a fill slope in front,
//! each ending where it meets the land, never a cliff. Ground that
//! already lies within those slopes is left alone.
//!
//! [`plan`] works out the new heights without changing anything, with how
//! much earth comes out and goes in, for a preview; [`apply`] writes them.
//! Both give the same answer for the same ground, so a preview shows
//! exactly what the click will make.

use axcenity_core::{SampleRect, TerrainData};
use glam::{Vec2, Vec3};

use crate::Placement;

/// Units across for each unit of height a graded side slopes, by default:
/// 1 in 2, as roads' embankments slope.
pub const SIDE_SLOPE: f32 = 2.0;
/// The gentlest side a grade may have (1 in 10).
pub const GENTLEST_SIDE: f32 = 10.0;
/// The steepest side a grade may have (1 in 0.5, about 63 degrees).
pub const STEEPEST_SIDE: f32 = 0.5;
/// The most units past its footprint a grade's sides reach.
pub const LONGEST_SIDE: f32 = 160.0;
/// Units of height by which the top and toe of a side are rounded off at
/// most, by default, so a slope meets the land and the design softly.
pub const ROUNDING: f32 = 0.6;

/// Where a grade's ground is set, seen from above.
#[derive(Clone, Debug, PartialEq)]
pub enum Footprint {
    /// A strip `width` units wide along `line` (world X, Y, Z: its points'
    /// Y is the design height there, in between it runs straight), with
    /// rounded ends. Two points make a ramp.
    Strip { line: Vec<Vec3>, width: f32 },
    /// A level area inside `outline` (world X, Z, a closed polygon in
    /// either winding) at world height `height`.
    Pad { outline: Vec<Vec2>, height: f32 },
    /// Level areas, each a box from `min` to `max` (world X, Z), at world
    /// height `height` (the ground under a selection of parts).
    Boxes {
        boxes: Vec<(Vec2, Vec2)>,
        height: f32,
    },
}

impl Footprint {
    /// A straight ramp `width` wide from `from` to `to`.
    pub fn ramp(from: Vec3, to: Vec3, width: f32) -> Footprint {
        Footprint::Strip {
            line: vec![from, to],
            width,
        }
    }

    /// A level, axis-aligned box from corner `a` to corner `b` (world
    /// X, Z) at world height `height`.
    pub fn rectangle(a: Vec2, b: Vec2, height: f32) -> Footprint {
        Footprint::Boxes {
            boxes: vec![(a.min(b), a.max(b))],
            height,
        }
    }

    /// The smallest box (world X, Z) holding the footprint, or `None` for
    /// an empty one.
    pub fn bounds(&self) -> Option<(Vec2, Vec2)> {
        let points: Vec<Vec2> = match self {
            Footprint::Strip { line, width } => {
                let half = Vec2::splat(width.max(0.0) / 2.0);
                line.iter()
                    .flat_map(|p| [Vec2::new(p.x, p.z) - half, Vec2::new(p.x, p.z) + half])
                    .collect()
            }
            Footprint::Pad { outline, .. } => outline.clone(),
            Footprint::Boxes { boxes, .. } => boxes.iter().flat_map(|&(a, b)| [a, b]).collect(),
        };
        let first = *points.first()?;
        Some(
            points
                .iter()
                .fold((first, first), |(min, max), &p| (min.min(p), max.max(p))),
        )
    }

    /// How far `at` (world X, Z) is outside the footprint (0 inside), and
    /// the design height (world Y) at the footprint's nearest point.
    pub fn design(&self, at: Vec2) -> Option<(f32, f32)> {
        match self {
            Footprint::Strip { line, width } => {
                let half = width.max(0.0) / 2.0;
                let (away, y) = nearest_on_line(line, at)?;
                Some(((away - half).max(0.0), y))
            }
            Footprint::Pad { outline, height } => {
                if outline.len() < 3 {
                    return None;
                }
                let away = if inside_polygon(outline, at) {
                    0.0
                } else {
                    distance_to_outline(outline, at)
                };
                Some((away, *height))
            }
            Footprint::Boxes { boxes, height } => {
                let away = boxes
                    .iter()
                    .map(|&(min, max)| {
                        let past = (min - at).max(at - max).max(Vec2::ZERO);
                        past.length()
                    })
                    .fold(f32::INFINITY, f32::min);
                away.is_finite().then_some((away, *height))
            }
        }
    }
}

/// Which way a grade may move the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Earthwork {
    /// Cuts what's above the design and fills what's below it.
    #[default]
    CutAndFill,
    /// Only cuts the ground down (a bench into a hill; fill stays as it is).
    CutOnly,
    /// Only builds the ground up (an embankment; nothing is dug away).
    FillOnly,
}

impl Earthwork {
    pub const ALL: [Earthwork; 3] = [
        Earthwork::CutAndFill,
        Earthwork::CutOnly,
        Earthwork::FillOnly,
    ];
}

/// How a grade's sides slope back to the land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sides {
    /// Units across for each unit of height the sides slope
    /// ([`SIDE_SLOPE`] by default), kept between [`STEEPEST_SIDE`] and
    /// [`GENTLEST_SIDE`].
    pub side_slope: f32,
    pub earthwork: Earthwork,
    /// Units of height by which the top and toe of the sides are rounded
    /// ([`ROUNDING`] by default; 0 leaves sharp edges).
    pub rounding: f32,
}

impl Default for Sides {
    fn default() -> Self {
        Sides {
            side_slope: SIDE_SLOPE,
            earthwork: Earthwork::CutAndFill,
            rounding: ROUNDING,
        }
    }
}

impl Sides {
    /// The run actually used: [`Sides::side_slope`] kept in range.
    pub fn run(&self) -> f32 {
        if self.side_slope.is_finite() {
            self.side_slope.clamp(STEEPEST_SIDE, GENTLEST_SIDE)
        } else {
            SIDE_SLOPE
        }
    }

    /// The world height the ground at `ground` (world Y), `away` units
    /// outside the footprint where the design is `design`, is graded to.
    pub fn graded(&self, ground: f32, away: f32, design: f32) -> f32 {
        let away = away.max(0.0);
        let rise = away / self.run();
        // Rounded only as far as the side has risen, so the footprint
        // itself is exactly at the design.
        let round = self.rounding.max(0.0).min(rise);
        let low = design - rise;
        let high = design + rise;
        let mut y = ground;
        if self.earthwork != Earthwork::FillOnly {
            y = smooth_min(y, high, round);
        }
        if self.earthwork != Earthwork::CutOnly {
            y = smooth_max(y, low, round);
        }
        y
    }

    /// Units past its footprint a side may reach on `placement`'s terrain:
    /// its whole height range, sloped, at most [`LONGEST_SIDE`].
    pub fn reach(&self, placement: &Placement) -> f32 {
        ((placement.size.y.abs() + self.rounding.max(0.0)) * self.run() + 1.0).min(LONGEST_SIDE)
    }
}

/// Ground shaped to a footprint, with sloped sides.
#[derive(Clone, Debug, PartialEq)]
pub struct Grade {
    pub footprint: Footprint,
    pub sides: Sides,
}

impl Grade {
    /// `footprint` graded with the default sides.
    pub fn new(footprint: Footprint) -> Grade {
        Grade {
            footprint,
            sides: Sides::default(),
        }
    }
}

/// What a grade does to the ground: the new heights and how much earth
/// it moves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GradePlan {
    /// The samples that change: index (row by row, X fastest) and new
    /// height (0 to 1, the terrain's own).
    pub changes: Vec<(usize, f32)>,
    /// The samples those lie in.
    pub rect: SampleRect,
    /// Cubic units dug away.
    pub cut: f32,
    /// Cubic units built up.
    pub fill: f32,
    /// The most units the ground goes down anywhere.
    pub deepest_cut: f32,
    /// The most units the ground goes up anywhere.
    pub highest_fill: f32,
    /// How many of its samples' design is outside the terrain's height
    /// range (so they stop at its top or bottom).
    pub out_of_range: usize,
}

impl GradePlan {
    /// Whether it changes anything.
    pub fn any(&self) -> bool {
        !self.changes.is_empty()
    }
}

/// Height change, in units, under which a sample counts as unchanged.
pub(crate) const UNCHANGED: f32 = 1e-3;

/// What `grade` would do to `data` (placed by `placement`), without
/// changing it.
pub fn plan(data: &TerrainData, placement: &Placement, grade: &Grade) -> GradePlan {
    let Some(bounds) = grade.footprint.bounds() else {
        return GradePlan::default();
    };
    plan_by(data, placement, &grade.sides, bounds, |at| {
        grade.footprint.design(at)
    })
}

/// [`plan`] for a footprint of your own: `design` gives, for a point
/// (world X, Z), how far it is outside the footprint (0 inside) and the
/// design height (world Y) at its nearest point, or `None` to leave it;
/// `bounds` (world X, Z, min and max) holds the footprint. Used by Blend
/// into Terrain for turned part boxes.
pub fn plan_by(
    data: &TerrainData,
    placement: &Placement,
    sides: &Sides,
    bounds: (Vec2, Vec2),
    design: impl Fn(Vec2) -> Option<(f32, f32)>,
) -> GradePlan {
    plan_with(data, placement, sides.reach(placement), bounds, |at| {
        design(at).map(|(away, y)| (away, y, *sides))
    })
}

/// [`plan_by`] with sides that change from place to place (a river's
/// banks, steeper on the outside of a bend): `design` gives each point's
/// sides too, and `reach` is how far past `bounds` to look.
pub fn plan_with(
    data: &TerrainData,
    placement: &Placement,
    reach: f32,
    bounds: (Vec2, Vec2),
    design: impl Fn(Vec2) -> Option<(f32, f32, Sides)>,
) -> GradePlan {
    let mut out = GradePlan::default();
    let (min, max) = bounds;
    let (size_x, size_z) = data.size();
    if size_x == 0 || size_z == 0 {
        return out;
    }
    let low = placement
        .to_grid(data, min.x - reach, min.y - reach)
        .floor();
    let high = placement.to_grid(data, max.x + reach, max.y + reach).ceil();
    let clamp_x = |v: f32| (v.max(0.0) as usize).min(size_x);
    let clamp_z = |v: f32| (v.max(0.0) as usize).min(size_z);
    let (x0, z0) = (clamp_x(low.x), clamp_z(low.y));
    let (x1, z1) = (clamp_x(high.x + 1.0), clamp_z(high.y + 1.0));
    if x0 >= x1 || z0 >= z1 {
        return out;
    }
    let cell = placement.cell_size(data);
    let area = cell.x * cell.y;
    let tall = placement.size.y;
    let heights = data.heights();
    let (mut rx0, mut rz0, mut rx1, mut rz1) = (usize::MAX, usize::MAX, 0, 0);
    for z in z0..z1 {
        for x in x0..x1 {
            let at = placement.to_world_xz(data, Vec2::new(x as f32, z as f32));
            let Some((away, wanted_y, sides)) = design(at) else {
                continue;
            };
            let index = z * size_x + x;
            let ground = placement.world_y(heights[index]);
            let wanted = sides.graded(ground, away, wanted_y);
            if (wanted - ground).abs() < UNCHANGED {
                continue;
            }
            let height = placement.height_of(wanted);
            if !(0.0..=1.0).contains(&height) {
                out.out_of_range += 1;
            }
            let height = height.clamp(0.0, 1.0);
            let moved = (height - heights[index]) * tall;
            if moved.abs() < UNCHANGED {
                continue;
            }
            if moved > 0.0 {
                out.fill += moved * area;
                out.highest_fill = out.highest_fill.max(moved);
            } else {
                out.cut -= moved * area;
                out.deepest_cut = out.deepest_cut.max(-moved);
            }
            out.changes.push((index, height));
            (rx0, rz0) = (rx0.min(x), rz0.min(z));
            (rx1, rz1) = (rx1.max(x + 1), rz1.max(z + 1));
        }
    }
    if !out.changes.is_empty() {
        out.rect = SampleRect::new(rx0, rz0, rx1, rz1);
    }
    out
}

/// Grades `data` (placed by `placement`) as `grade` says, and returns
/// what it did ([`plan`]'s answer).
pub fn apply(data: &mut TerrainData, placement: &Placement, grade: &Grade) -> GradePlan {
    let planned = plan(data, placement, grade);
    write(data, &planned);
    planned
}

/// Writes `planned`'s new heights into `data`.
pub fn write(data: &mut TerrainData, planned: &GradePlan) {
    if planned.changes.is_empty() {
        return;
    }
    let heights = data.heights_mut_in(planned.rect);
    for &(index, height) in &planned.changes {
        heights[index] = height;
    }
    data.clamp_heights_in(planned.rect);
}

/// The smaller of `a` and `b`, with the corner between them rounded over
/// `k` (a quadratic smooth minimum: never more than `k / 4` below both).
fn smooth_min(a: f32, b: f32, k: f32) -> f32 {
    if k <= 1e-6 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k / 4.0
}

/// The larger of `a` and `b`, rounded over `k`.
fn smooth_max(a: f32, b: f32, k: f32) -> f32 {
    -smooth_min(-a, -b, k)
}

/// How far `at` is from `line` seen from above, and the line's height at
/// its nearest point.
pub(crate) fn nearest_on_line(line: &[Vec3], at: Vec2) -> Option<(f32, f32)> {
    match line {
        [] => None,
        [only] => Some((Vec2::new(only.x, only.z).distance(at), only.y)),
        _ => line
            .windows(2)
            .map(|pair| {
                let (a, b) = (pair[0], pair[1]);
                let (fa, fb) = (Vec2::new(a.x, a.z), Vec2::new(b.x, b.z));
                let along = fb - fa;
                let t = if along.length_squared() > 1e-12 {
                    ((at - fa).dot(along) / along.length_squared()).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                ((fa + along * t).distance(at), a.y + (b.y - a.y) * t)
            })
            .min_by(|x, y| x.0.total_cmp(&y.0)),
    }
}

/// Whether `at` is inside the closed polygon `outline` (even-odd rule).
fn inside_polygon(outline: &[Vec2], at: Vec2) -> bool {
    let mut inside = false;
    let mut j = outline.len() - 1;
    for i in 0..outline.len() {
        let (a, b) = (outline[i], outline[j]);
        if (a.y > at.y) != (b.y > at.y) && at.x < (b.x - a.x) * (at.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// How far `at` is from the closed polygon `outline`'s edges.
fn distance_to_outline(outline: &[Vec2], at: Vec2) -> f32 {
    (0..outline.len())
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
            let ab = b - a;
            let t = ((at - a).dot(ab) / ab.length_squared().max(1e-12)).clamp(0.0, 1.0);
            (a + ab * t).distance(at)
        })
        .fold(f32::INFINITY, f32::min)
}

#[cfg(test)]
#[path = "grade_tests.rs"]
mod tests;
