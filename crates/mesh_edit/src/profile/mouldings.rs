//! The built-in moulding profiles (the architecture plan's profile
//! library): handrails, baseboard, crown, cornice, fascia, gutter, string
//! course and plinth, each a [`Shape::Path`] of sharp corners and Bezier
//! curves, so a sketch can hold it and it stays editable point by point.
//!
//! They're drawn as a sweep carries them (`super::sweep`): X out from the
//! host (the wall, eaves or post the path runs along; the host is at
//! X < 0), Y up from the path. A baseboard's path runs along the foot of
//! a wall, a crown's and a cornice's along the top, a fascia's and a
//! gutter's along the eaves. Handrails are centred on their path. Sizes
//! are in units, matched to the floor plan tools (10-unit walls, the
//! 0.6 × 0.15 baseboard and 0.4 × 0.25 crown trims).

use glam::DVec2;

use super::{PathPoint, Shape};
use axcenity_core::spline::TangentMode;

/// A quarter circle's Bezier handle, as a share of its radius.
const KAPPA: f64 = 0.552_284_75;

/// One of the built-in profiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Moulding {
    /// A round rail, 0.3 across.
    HandrailRound,
    /// A rail with a flat underside and an ogee curve up to a round top,
    /// 0.35 across.
    HandrailOgee,
    /// 0.6 tall, 0.15 out from the wall, its top edge rounded over.
    Baseboard,
    /// A cove 0.4 down the wall and 0.35 out along the ceiling, hung
    /// from its path.
    Crown,
    /// An outside cornice under the eaves: a fillet, a cyma curve and a
    /// corona, 0.9 deep and 0.9 out.
    Cornice,
    /// A board 0.8 deep and 0.15 thick down from the eaves, with a drip
    /// edge.
    Fascia,
    /// A half-round gutter 0.6 across, its back against the fascia.
    Gutter,
    /// A band 0.6 tall standing 0.3 out of a facade between storeys,
    /// its top and bottom bevelled.
    StringCourse,
    /// A base 1.5 tall and 0.4 out at the foot of an outside wall, its
    /// top sloping back to shed water.
    Plinth,
}

impl Moulding {
    pub const ALL: [Moulding; 9] = [
        Moulding::HandrailRound,
        Moulding::HandrailOgee,
        Moulding::Baseboard,
        Moulding::Crown,
        Moulding::Cornice,
        Moulding::Fascia,
        Moulding::Gutter,
        Moulding::StringCourse,
        Moulding::Plinth,
    ];

    /// The name scripts and files use.
    pub fn name(self) -> &'static str {
        match self {
            Moulding::HandrailRound => "HandrailRound",
            Moulding::HandrailOgee => "HandrailOgee",
            Moulding::Baseboard => "Baseboard",
            Moulding::Crown => "Crown",
            Moulding::Cornice => "Cornice",
            Moulding::Fascia => "Fascia",
            Moulding::Gutter => "Gutter",
            Moulding::StringCourse => "StringCourse",
            Moulding::Plinth => "Plinth",
        }
    }

    /// The name shown in menus.
    pub fn label(self) -> &'static str {
        match self {
            Moulding::HandrailRound => "Round handrail",
            Moulding::HandrailOgee => "Ogee handrail",
            Moulding::Baseboard => "Baseboard",
            Moulding::Crown => "Crown",
            Moulding::Cornice => "Cornice",
            Moulding::Fascia => "Fascia",
            Moulding::Gutter => "Gutter",
            Moulding::StringCourse => "String course",
            Moulding::Plinth => "Plinth",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.name() == name)
    }

    /// Its profile, as a path to put in a sketch.
    pub fn shape(self) -> Shape {
        Shape::Path(self.points())
    }

    /// Its profile's points, in order.
    pub fn points(self) -> Vec<PathPoint> {
        match self {
            Moulding::HandrailRound => circle(DVec2::ZERO, 0.15),
            Moulding::HandrailOgee => vec![
                corner(-0.1, -0.12),
                corner(0.1, -0.12),
                curve(0.1, -0.06, (0.0, 0.0), (0.0, 0.04)),
                curve(0.175, 0.03, (0.0, -0.05), (0.0, 0.06)),
                curve(0.0, 0.13, (0.1, 0.0), (-0.1, 0.0)),
                curve(-0.175, 0.03, (0.0, 0.06), (0.0, -0.05)),
                curve(-0.1, -0.06, (0.0, 0.04), (0.0, 0.0)),
            ],
            Moulding::Baseboard => vec![
                corner(0.0, 0.0),
                corner(0.15, 0.0),
                curve(0.15, 0.48, (0.0, 0.0), (0.0, 0.066)),
                curve(0.03, 0.6, (0.066, 0.0), (0.0, 0.0)),
                corner(0.0, 0.6),
            ],
            Moulding::Crown => vec![
                corner(0.0, 0.0),
                corner(0.0, -0.4),
                corner(0.05, -0.4),
                curve(0.05, -0.33, (0.0, 0.0), (0.0, 0.17)),
                curve(0.3, -0.05, (-0.15, 0.0), (0.0, 0.0)),
                corner(0.35, -0.05),
                corner(0.35, 0.0),
            ],
            Moulding::Cornice => vec![
                corner(0.0, 0.0),
                corner(0.0, -0.9),
                corner(0.15, -0.9),
                corner(0.15, -0.78),
                corner(0.25, -0.78),
                curve(0.25, -0.7, (0.0, 0.0), (0.18, 0.0)),
                curve(0.6, -0.3, (0.0, -0.2), (0.0, 0.0)),
                corner(0.6, -0.2),
                corner(0.9, -0.2),
                corner(0.9, 0.0),
            ],
            Moulding::Fascia => vec![
                corner(0.0, 0.0),
                corner(0.0, -0.8),
                corner(0.2, -0.8),
                corner(0.2, -0.72),
                corner(0.15, -0.72),
                corner(0.15, 0.0),
            ],
            Moulding::Gutter => {
                let (outer, inner) = (0.3, 0.26);
                let (ko, ki) = (outer * KAPPA, inner * KAPPA);
                vec![
                    curve(0.0, 0.0, (0.0, 0.0), (0.0, -ko)),
                    curve(0.3, -outer, (-ko, 0.0), (ko, 0.0)),
                    curve(0.6, 0.0, (0.0, -ko), (0.0, 0.0)),
                    curve(0.56, 0.0, (0.0, 0.0), (0.0, -ki)),
                    curve(0.3, -inner, (ki, 0.0), (-ki, 0.0)),
                    curve(0.04, 0.0, (0.0, -ki), (0.0, 0.0)),
                ]
            }
            Moulding::StringCourse => vec![
                corner(0.0, -0.3),
                corner(0.2, -0.3),
                corner(0.3, -0.2),
                corner(0.3, 0.15),
                corner(0.15, 0.3),
                corner(0.0, 0.3),
            ],
            Moulding::Plinth => vec![
                corner(0.0, 0.0),
                corner(0.4, 0.0),
                corner(0.4, 1.3),
                corner(0.0, 1.5),
            ],
        }
    }
}

fn corner(x: f64, y: f64) -> PathPoint {
    PathPoint::corner(DVec2::new(x, y))
}

/// A Free point at (`x`, `y`) with its handles (from the point).
fn curve(x: f64, y: f64, in_tangent: (f64, f64), out_tangent: (f64, f64)) -> PathPoint {
    PathPoint {
        position: DVec2::new(x, y),
        mode: TangentMode::Free,
        in_tangent: DVec2::new(in_tangent.0, in_tangent.1),
        out_tangent: DVec2::new(out_tangent.0, out_tangent.1),
        radius: 0.0,
    }
}

/// A circle of four Free points, anticlockwise from its right.
fn circle(center: DVec2, radius: f64) -> Vec<PathPoint> {
    let k = radius * KAPPA;
    [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)]
        .into_iter()
        .map(|(x, y)| {
            let at = center + DVec2::new(x, y) * radius;
            // Anticlockwise: the curve leaves along the left of the radius.
            let leaving = DVec2::new(-y, x) * k;
            PathPoint {
                position: at,
                mode: TangentMode::Free,
                in_tangent: -leaving,
                out_tangent: leaving,
                radius: 0.0,
            }
        })
        .collect()
}
