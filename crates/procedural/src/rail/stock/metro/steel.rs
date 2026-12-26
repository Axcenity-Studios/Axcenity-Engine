//! A metro saloon's stainless steel: the poles, rails and seat frames as
//! bars bent round smooth corners, and the fittings where a bar meets
//! something (a flange on the floor or ceiling, a tee where it meets
//! another bar, a socket where it goes into a seat). Every bar and joint
//! is kept as well as drawn, so the layout can be checked: no bar through
//! a seat, a light or the ceiling, and a fitting at every bar's end.

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use crate::street_kit::{m, shapes};

/// A grab pole's radius (32 mm across, as measured on the photographs);
/// the thinner tube of the screen frames and handles.
pub(super) const POLE: f64 = 0.016;
pub(super) const TUBE: f64 = 0.012;
/// The slim tube trimming a seat's edge.
pub(super) const TRIM: f64 = 0.009;

/// One bar: its centre line (bends already rounded), metres, and its
/// radius.
#[derive(Clone)]
pub(super) struct Bar {
    pub points: Vec<DVec3>,
    pub radius: f64,
}

/// What a fitting joins a bar to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Joint {
    /// The floor, the ceiling or a wall: a flange screwed to it.
    Flange,
    /// Another bar, which runs on through it.
    Tee,
    /// A seat, the bar's end going into its frame.
    Socket,
}

#[derive(Default)]
pub(super) struct Steel {
    pub bars: Vec<Bar>,
    /// The handles along the seats' tops: kept apart, so they can be left
    /// off.
    pub handles: Vec<Bar>,
    pub joints: Vec<(DVec3, Joint)>,
    pub fittings: Body,
}

/// `points` with each inner corner rounded over `bend` metres (less where
/// the stretches either side are short).
pub(super) fn rounded_path(points: &[DVec3], bend: f64) -> Vec<DVec3> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let mut out = vec![points[0]];
    for i in 1..n - 1 {
        let (a, b, c) = (points[i - 1], points[i], points[i + 1]);
        let (into, outof) = ((b - a).normalize(), (c - b).normalize());
        let turn = into.angle_between(outof);
        if turn < 1e-3 {
            out.push(b);
            continue;
        }
        let cut = (bend * (turn / 2.0).tan())
            .min(b.distance(a) * 0.45)
            .min(c.distance(b) * 0.45);
        let (p, q) = (b - into * cut, b + outof * cut);
        // A quadratic curve from p to q pulled toward the corner: round
        // enough for a bent tube.
        for k in 0..=6 {
            let t = k as f64 / 6.0;
            out.push(p * (1.0 - t) * (1.0 - t) + b * 2.0 * t * (1.0 - t) + q * t * t);
        }
    }
    out.push(points[n - 1]);
    out
}

impl Steel {
    /// A bar through `points`, its corners bent round.
    pub(super) fn bar(&mut self, points: &[DVec3], radius: f64) {
        self.bars.push(Bar {
            points: rounded_path(points, 0.09),
            radius,
        });
    }

    /// A bar through `points` bent round its corners over `bend`, wider
    /// than a pole's usual bends.
    pub(super) fn bent(&mut self, points: &[DVec3], radius: f64, bend: f64) {
        self.bars.push(Bar {
            points: rounded_path(points, bend),
            radius,
        });
    }

    /// A seat's top handle through `points`, bent round over `bend`.
    pub(super) fn handle(&mut self, points: &[DVec3], bend: f64) {
        self.handles.push(Bar {
            points: rounded_path(points, bend),
            radius: TUBE,
        });
    }

    /// A flange at `at` on a surface facing `normal`, for a bar of
    /// `radius` standing off it.
    pub(super) fn flange(&mut self, at: DVec3, normal: DVec3, radius: f64) {
        let r = |k: f64| m(radius * k);
        shapes::add(
            &mut self.fittings,
            shapes::lathe(
                at / 0.35,
                normal,
                &[
                    (0.0, r(2.4)),
                    (m(0.004), r(2.4)),
                    (m(0.008), r(2.1)),
                    (m(0.01), r(1.45)),
                    (m(0.035), r(1.3)),
                    (m(0.04), r(1.0)),
                ],
                16,
                false,
            ),
        );
        self.joints.push((at, Joint::Flange));
    }

    /// A tee where a bar of `radius` meets another running `along`
    /// through `at`: a sleeve round that bar with a boss where this one
    /// comes in.
    pub(super) fn tee(&mut self, at: DVec3, along: DVec3, radius: f64) {
        let half = 0.045;
        shapes::add(
            &mut self.fittings,
            shapes::lathe(
                (at - along * half) / 0.35,
                along,
                &[
                    (0.0, m(radius * 1.05)),
                    (m(0.006), m(radius * 1.45)),
                    (m(2.0 * half - 0.006), m(radius * 1.45)),
                    (m(2.0 * half), m(radius * 1.05)),
                ],
                14,
                false,
            ),
        );
        self.ball(at, radius * 1.6);
        self.joints.push((at, Joint::Tee));
    }

    /// A socket where a bar of `radius` running `along` ends at `at`,
    /// going into a seat.
    pub(super) fn socket(&mut self, at: DVec3, along: DVec3, radius: f64) {
        shapes::add(
            &mut self.fittings,
            shapes::lathe(
                (at - along * 0.04) / 0.35,
                along,
                &[
                    (0.0, m(radius * 1.05)),
                    (m(0.008), m(radius * 1.5)),
                    (m(0.04), m(radius * 1.6)),
                    (m(0.048), m(radius * 1.2)),
                ],
                12,
                false,
            ),
        );
        self.joints.push((at, Joint::Socket));
    }

    /// A ball of `radius` at `at`, as where bars cross.
    fn ball(&mut self, at: DVec3, radius: f64) {
        let rings: Vec<(f64, f64)> = (0..=8)
            .map(|k| {
                let a = std::f64::consts::PI * k as f64 / 8.0;
                (m(radius * (1.0 - a.cos())), m(radius * a.sin()))
            })
            .collect();
        shapes::add(
            &mut self.fittings,
            shapes::lathe((at - DVec3::Y * radius) / 0.35, DVec3::Y, &rings, 12, false),
        );
    }

    /// The bars and the handles drawn as tubes.
    pub(super) fn draw(&self) -> (Body, Body) {
        let tubes = |bars: &[Bar]| {
            let mut body = Body::default();
            for bar in bars {
                let points: Vec<DVec3> = bar.points.iter().map(|p| *p / 0.35).collect();
                shapes::add(&mut body, shapes::tube(&points, m(bar.radius), 12));
            }
            body
        };
        (tubes(&self.bars), tubes(&self.handles))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bent_bar_keeps_its_ends_and_rounds_its_corner() {
        let path = rounded_path(
            &[
                DVec3::ZERO,
                DVec3::new(0.0, 1.0, 0.0),
                DVec3::new(1.0, 1.0, 0.0),
            ],
            0.1,
        );
        assert_eq!(path[0], DVec3::ZERO);
        assert_eq!(*path.last().unwrap(), DVec3::new(1.0, 1.0, 0.0));
        // The corner itself is cut: nothing reaches it.
        assert!(
            path.iter()
                .all(|p| p.distance(DVec3::new(0.0, 1.0, 0.0)) > 0.02)
        );
    }
}
