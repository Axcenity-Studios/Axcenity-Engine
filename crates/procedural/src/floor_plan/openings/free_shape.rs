//! Free-shaped openings (world building): a PlanOpening whose `Top` is
//! Free cuts the outline its `ShapePoints` draw instead of a box or an
//! arch. Each point is somewhere in the opening's box (0 to 1 across it
//! from its start, and up it from its sill), with how far the edge from
//! it to the next point bends out: its sagitta (how far its middle moves
//! off the straight line) over its length, outward positive. A bend of
//! 0.5 is about a half round.
//!
//! The edges are curves of the same kind as a sketch's Bezier paths:
//! each edge one cubic stretch of a [`profile::Shape::Path`], its handles
//! set so it follows the arc of a circle through its ends whose middle is
//! out by the bend. The points are kept in the box, and an
//! outline that crosses itself isn't one: the hole is a box then.
//!
//! A free-shaped window is one fixed light, as a circle is: only a
//! rectangular window opens. A door keeps its box.
//!
//! Written down (`ShapePoints`), the points are `x y bend` each, split
//! by commas: "0 0 0, 1 0 0, 1 0.7 0.3, 0 0.7 0".

use axcenity_core::spline::TangentMode;
use axcenity_mesh_edit::profile::{self, PathPoint, Shape};
use glam::{DVec2, Vec2};

use super::{Hole, OpeningTop};

/// The most points a free shape has.
pub const MOST_POINTS: usize = 24;
/// The fewest: a triangle.
pub const FEWEST_POINTS: usize = 3;
/// The most an edge bends: its middle out (or in) by its own length.
pub const MOST_BEND: f32 = 1.0;
/// A quarter circle's bend: the sagitta of a 90° arc over its chord.
const QUARTER_BEND: f32 = 0.2071;

/// One point of a free shape, in its opening's box (0 to 1 across and
/// up), and the bend of the edge from it to the next point.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShapePoint {
    pub at: Vec2,
    pub bend: f32,
}

impl ShapePoint {
    pub fn new(x: f32, y: f32, bend: f32) -> Self {
        Self {
            at: Vec2::new(x, y),
            bend,
        }
    }
}

/// A free shape: three to [`MOST_POINTS`] points round it. Kept in a
/// fixed array so a [`Hole`] stays a plain value that copies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeShape {
    points: [ShapePoint; MOST_POINTS],
    len: u8,
}

/// An opening's box: from and to along its wall, sill and top up it.
pub type Rect = (f32, f32, f32, f32);

impl FreeShape {
    /// The shape through `points`, each kept in the box and its bend in
    /// [-MOST_BEND, MOST_BEND]: none with too few or too many, or a
    /// number that isn't one.
    pub fn new(points: &[ShapePoint]) -> Option<Self> {
        if !(FEWEST_POINTS..=MOST_POINTS).contains(&points.len()) {
            return None;
        }
        let mut out = [ShapePoint::default(); MOST_POINTS];
        for (slot, point) in out.iter_mut().zip(points) {
            if !point.at.is_finite() || !point.bend.is_finite() {
                return None;
            }
            *slot = ShapePoint {
                at: point.at.clamp(Vec2::ZERO, Vec2::ONE),
                bend: point.bend.clamp(-MOST_BEND, MOST_BEND),
            };
        }
        Some(Self {
            points: out,
            len: points.len() as u8,
        })
    }

    /// Its points, in order round it.
    pub fn points(&self) -> &[ShapePoint] {
        &self.points[..self.len as usize]
    }

    /// The box itself, its corners anticlockwise from the bottom left.
    pub fn rectangle() -> Self {
        Self::new(&[
            ShapePoint::new(0.0, 0.0, 0.0),
            ShapePoint::new(1.0, 0.0, 0.0),
            ShapePoint::new(1.0, 1.0, 0.0),
            ShapePoint::new(0.0, 1.0, 0.0),
        ])
        .expect("four points")
    }

    /// The shape `ShapePoints` writes down, if it's one.
    pub fn of(text: &str) -> Option<Self> {
        let points: Option<Vec<ShapePoint>> = text
            .split(',')
            .map(str::trim)
            .filter(|point| !point.is_empty())
            .map(|point| {
                let numbers: Vec<f32> = point
                    .split_whitespace()
                    .map(str::parse)
                    .collect::<Result<_, _>>()
                    .ok()?;
                match numbers[..] {
                    [x, y] => Some(ShapePoint::new(x, y, 0.0)),
                    [x, y, bend] => Some(ShapePoint::new(x, y, bend)),
                    _ => None,
                }
            })
            .collect();
        Self::new(&points?)
    }

    /// It written down for `ShapePoints`, to four places.
    pub fn text(&self) -> String {
        let number = |v: f32| {
            let v = (v * 10_000.0).round() / 10_000.0;
            // No "-0".
            format!("{}", if v == 0.0 { 0.0 } else { v })
        };
        self.points()
            .iter()
            .map(|p| format!("{} {} {}", number(p.at.x), number(p.at.y), number(p.bend)))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The shape an opening with another top makes, to start a free one
    /// from: its corners, its arch as one bent edge (two for a pointed
    /// arch, meeting at the crown), a circle as four quarters.
    pub fn from_hole(hole: &Hole) -> Self {
        let (width, height) = (hole.to - hole.from, hole.top - hole.sill);
        if width <= 0.0 || height <= 0.0 || !hole.is_shaped() {
            return Self::rectangle();
        }
        let spring = ((hole.spring() - hole.sill) / height).clamp(0.0, 1.0);
        let p = ShapePoint::new;
        let points = match hole.shape {
            OpeningTop::Circle => vec![
                p(0.5, 0.0, QUARTER_BEND),
                p(1.0, 0.5, QUARTER_BEND),
                p(0.5, 1.0, QUARTER_BEND),
                p(0.0, 0.5, QUARTER_BEND),
            ],
            OpeningTop::Segmental | OpeningTop::Round if spring > 0.02 => vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, 0.0),
                p(1.0, spring, hole.rise / width),
                p(0.0, spring, 0.0),
            ],
            OpeningTop::Pointed if spring > 0.02 => {
                // Each half's chord, from a springing point to the crown,
                // bowed out as an equilateral arch's arcs are (radius the
                // width, chord the width: sagitta (1 - √3/2) of it).
                let chord = Vec2::new(width / 2.0, hole.rise).length();
                let bend = 0.134 * width / chord.max(1e-3);
                vec![
                    p(0.0, 0.0, 0.0),
                    p(1.0, 0.0, 0.0),
                    p(1.0, spring, bend),
                    p(0.5, 1.0, bend),
                    p(0.0, spring, 0.0),
                ]
            }
            // An arch with no straight sides: its top a curve over its
            // sill.
            _ => vec![
                p(0.0, 0.0, 0.0),
                p(1.0, 0.0, QUARTER_BEND),
                p(0.5, 1.0, QUARTER_BEND),
            ],
        };
        Self::new(&points).unwrap_or_else(Self::rectangle)
    }

    /// Point `k` in `rect`, along and up.
    pub fn place(&self, rect: Rect, k: usize) -> Vec2 {
        let (from, to, sill, top) = rect;
        let at = self.points()[k % self.len as usize].at;
        Vec2::new(from + (to - from) * at.x, sill + (top - sill) * at.y)
    }

    /// Where `place` puts back into the box: 0 to 1 across and up it.
    pub fn in_box(rect: Rect, at: Vec2) -> Vec2 {
        let (from, to, sill, top) = rect;
        let size = Vec2::new(to - from, top - sill).max(Vec2::splat(1e-6));
        ((at - Vec2::new(from, sill)) / size).clamp(Vec2::ZERO, Vec2::ONE)
    }

    /// Whether its points run anticlockwise.
    fn anticlockwise(&self, rect: Rect) -> bool {
        let n = self.len as usize;
        let area: f32 = (0..n)
            .map(|i| self.place(rect, i).perp_dot(self.place(rect, i + 1)))
            .sum();
        area >= 0.0
    }

    /// The way out of the shape square to edge `k` (from point `k` to the
    /// next), as long as the edge, and the edge's ends.
    fn edge(&self, rect: Rect, k: usize) -> (Vec2, Vec2, Vec2) {
        let (a, b) = (self.place(rect, k), self.place(rect, k + 1));
        let c = b - a;
        let out = if self.anticlockwise(rect) {
            Vec2::new(c.y, -c.x)
        } else {
            Vec2::new(-c.y, c.x)
        };
        (a, b, out)
    }

    /// The middle of edge `k`, on its curve: where its bend handle is.
    pub fn edge_middle(&self, rect: Rect, k: usize) -> Vec2 {
        let (a, b, out) = self.edge(rect, k);
        (a + b) / 2.0 + out * self.points()[k % self.len as usize].bend
    }

    /// Its outline in `rect`, along and up, anticlockwise, each curve
    /// cut into short straight steps and kept in the box. None when it
    /// crosses itself or has no area.
    pub fn outline(&self, rect: Rect) -> Option<Vec<Vec2>> {
        let n = self.len as usize;
        let mut path: Vec<PathPoint> = (0..n)
            .map(|k| PathPoint {
                mode: TangentMode::Free,
                ..PathPoint::corner(self.place(rect, k).as_dvec2())
            })
            .collect();
        for k in 0..n {
            let (a, b, out) = self.edge(rect, k);
            let length = a.distance(b);
            if length < 1e-6 {
                continue;
            }
            // The edge an arc of a circle: its handles turned out from
            // the chord by half the angle the arc turns through (a
            // quarter of it is atan(2 × bend)) and as long as a cubic's
            // that follows a circle, (1 + 4 bend²) / 3 of the chord.
            let bend = self.points()[k].bend;
            let (along, out) = ((b - a) / length, out / length);
            let (sin, cos) = (2.0 * (2.0 * bend).atan()).sin_cos();
            let reach = length * (1.0 + 4.0 * bend * bend) / 3.0;
            path[k].out_tangent = ((along * cos + out * sin) * reach).as_dvec2();
            path[(k + 1) % n].in_tangent = ((-along * cos + out * sin) * reach).as_dvec2();
        }
        let (from, to, sill, top) = rect;
        let (low, high) = (Vec2::new(from, sill), Vec2::new(to, top));
        let mut points: Vec<Vec2> = profile::outline(&Shape::Path(path))
            .into_iter()
            .map(|p: DVec2| p.as_vec2().clamp(low, high))
            .collect();
        points.dedup_by(|a, b| a.distance(*b) < 1e-4);
        while points.len() > 1 && points[0].distance(points[points.len() - 1]) < 1e-4 {
            points.pop();
        }
        (points.len() >= 3 && !crosses_itself(&points)).then_some(points)
    }

    /// With point `k` moved to `at` (in the box, 0 to 1): none if that
    /// makes it cross itself in `rect`.
    pub fn moved(&self, rect: Rect, k: usize, at: Vec2) -> Option<Self> {
        let mut points = self.points().to_vec();
        points.get_mut(k)?.at = at;
        Self::new(&points).filter(|shape| shape.outline(rect).is_some())
    }

    /// With edge `k` bent so its middle is at `to` (along and up in
    /// `rect`): its bend how far `to` is out from the straight edge, over
    /// its length. None if that makes it cross itself.
    pub fn bent(&self, rect: Rect, k: usize, to: Vec2) -> Option<Self> {
        let (a, b, out) = self.edge(rect, k);
        let length = out.length_squared();
        if length < 1e-8 {
            return None;
        }
        let bend = (to - (a + b) / 2.0).dot(out) / length;
        let mut points = self.points().to_vec();
        points.get_mut(k)?.bend = bend;
        Self::new(&points).filter(|shape| shape.outline(rect).is_some())
    }

    /// With a point added at the middle of edge `k`, the two halves bent
    /// as the edge was (as two halves of the arc through its ends and its
    /// middle): none when it has [`MOST_POINTS`] already.
    pub fn split(&self, rect: Rect, k: usize) -> Option<Self> {
        let n = self.len as usize;
        if n >= MOST_POINTS || k >= n {
            return None;
        }
        let middle = self.edge_middle(rect, k);
        let bend = self.points()[k].bend;
        // An arc of sagitta s over a chord c: each half's sagitta over
        // its own chord. The halves bow the same way.
        let half_bend = {
            let (a, b, _) = self.edge(rect, k);
            let c = a.distance(b);
            let s = bend.abs() * c;
            if s < 1e-6 || c < 1e-6 {
                0.0
            } else {
                let radius = (c * c / 4.0 + s * s) / (2.0 * s);
                let half = (c * c / 4.0 + s * s).sqrt();
                let half_s = radius - (radius * radius - half * half / 4.0).max(0.0).sqrt();
                (half_s / half).copysign(bend)
            }
        };
        let mut points = self.points().to_vec();
        points[k].bend = half_bend;
        points.insert(
            k + 1,
            ShapePoint {
                at: Self::in_box(rect, middle),
                bend: half_bend,
            },
        );
        Self::new(&points).filter(|shape| shape.outline(rect).is_some())
    }

    /// Without point `k`, the edges either side of it now one straight
    /// edge: none with only [`FEWEST_POINTS`] left, or if that crosses.
    pub fn removed(&self, rect: Rect, k: usize) -> Option<Self> {
        let n = self.len as usize;
        if n <= FEWEST_POINTS || k >= n {
            return None;
        }
        let mut points = self.points().to_vec();
        points.remove(k);
        let before = (k + points.len() - 1) % points.len();
        points[before].bend = 0.0;
        Self::new(&points).filter(|shape| shape.outline(rect).is_some())
    }

    /// With every edge straight.
    pub fn straightened(&self) -> Self {
        let mut out = *self;
        for point in out.points.iter_mut() {
            point.bend = 0.0;
        }
        out
    }
}

/// Whether the closed outline `points` crosses itself: two edges that
/// don't share a point meet or touch.
pub fn crosses_itself(points: &[Vec2]) -> bool {
    let n = points.len();
    let edge = |i: usize| (points[i], points[(i + 1) % n]);
    (0..n).any(|i| {
        (i + 2..n)
            .filter(|&j| !(i == 0 && j == n - 1))
            .any(|j| segments_meet(edge(i), edge(j)))
    })
}

fn segments_meet((a, b): (Vec2, Vec2), (c, d): (Vec2, Vec2)) -> bool {
    const NEAR: f32 = 1e-7;
    let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
    let (d1, d2) = (side(c, d, a), side(c, d, b));
    let (d3, d4) = (side(a, b, c), side(a, b, d));
    if d1.abs() <= NEAR && d2.abs() <= NEAR {
        // On one line: whether they overlap along it.
        let way = b - a;
        let span = |p: Vec2| (p - a).dot(way);
        let (low, high) = (span(c).min(span(d)), span(c).max(span(d)));
        return high >= 0.0 && low <= way.length_squared();
    }
    // Edges that don't share a point never touch in a simple outline:
    // touching (an end on the other, as where an outline crossing itself
    // is cut there) counts.
    d1 * d2 <= NEAR && d3 * d4 <= NEAR
}
