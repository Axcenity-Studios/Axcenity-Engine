//! The way onto a main-line platform from the street: a gap in its back
//! fence near the line's start (where the "Way out" sign points) and a
//! flight of concrete steps from it straight down to the ground, away from
//! the track, with a white nosing on each step and a handrail each side.
//! The ramps at the platform's ends run beside the track; these are the
//! way in for someone who walks up from behind the station.

use axcenity_core::Material;
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::{BURY, COPE, DEPTH, EDGE_WHITE, FENCE_WHITE, Piece, Side, put, u};
use crate::street_kit::shapes;

/// Metres wide the gap and its steps are.
pub(super) const WIDE: f64 = 2.0;
/// Metres along from the start of the platform's level top to the gap's
/// middle.
const AT: f64 = 3.0;
/// The highest a step may rise and how deep each tread is, metres.
const RISER: f64 = 0.17;
const TREAD: f64 = 0.3;
/// Its nosing's depth, and the handrails' height over the nosings.
const NOSING: f64 = 0.05;
const HANDRAIL: f64 = 0.9;

/// Where along the line the gap in `p`'s fence runs (from and to,
/// units), if its level top is long enough for one.
pub(super) fn gap(p: &Side) -> Option<(f64, f64)> {
    let (from, to) = p.flat();
    let middle = from + u(AT);
    let half = u(WIDE / 2.0);
    (middle + half <= (from + to) / 2.0).then_some((middle - half, middle + half))
}

/// One flight of steps from a platform down to the street (units, in the
/// world): its top, in the gap at the platform's back; its foot, on the
/// ground; and which way they go down, level.
#[derive(Clone, Copy, Debug)]
pub struct WayIn {
    pub platform: usize,
    pub top: DVec3,
    pub foot: DVec3,
    pub down: DVec3,
}

/// How many steps down from a platform `rise` units high, and how high
/// each rises (units).
fn risers(rise: f64) -> (usize, f64) {
    let count = (rise / u(RISER)).ceil().max(1.0) as usize;
    (count, rise / count as f64)
}

/// The flight from `p`'s gap `(a, b)`.
pub(super) fn way_in(p: &Side, platform: usize, (a, b): (f64, f64)) -> Option<WayIn> {
    let middle = (a + b) / 2.0;
    let (at, _, right) = p.frame(middle)?;
    let (_, out) = p.axes(middle)?;
    let rise = p.top(middle);
    let (count, _) = risers(rise);
    let back = at + right * p.x(DEPTH);
    Some(WayIn {
        platform,
        top: back + DVec3::Y * rise,
        foot: back + out * u(TREAD * count as f64),
        down: out,
    })
}

/// Lays the steps and their handrails from `p`'s gap `(a, b)`.
pub(super) fn lay(p: &Side, gap: (f64, f64), pieces: &mut Vec<Piece>) {
    let Some(way) = way_in(p, 0, gap) else {
        return;
    };
    let (Some((along, _)), rise) = (p.axes((gap.0 + gap.1) / 2.0), p.top((gap.0 + gap.1) / 2.0))
    else {
        return;
    };
    let (count, riser) = risers(rise);
    let across = along.cross(DVec3::Y).normalize();
    let (mut steps, mut nosings, mut rails) = (Body::default(), Body::default(), Body::default());
    let ground = way.top.y - rise;
    // Each step down from the platform's top, the ground the last.
    for k in 0..count - 1 {
        let top = ground + rise - riser * (k + 1) as f64;
        let near = way.top + way.down * u(TREAD * k as f64);
        let middle = near + way.down * u(TREAD / 2.0);
        let low = ground - BURY;
        shapes::add(
            &mut steps,
            shapes::bevel_box(
                DVec3::new(middle.x, (top + low) / 2.0, middle.z),
                [along, DVec3::Y, across],
                [u(WIDE / 2.0), (top - low) / 2.0, u(TREAD / 2.0)],
                0.0,
                true,
            ),
        );
        let edge = DVec3::new(near.x, top, near.z) + way.down * u(NOSING / 2.0);
        shapes::add(
            &mut nosings,
            shapes::bevel_box(
                edge + DVec3::Y * u(0.003),
                [along, DVec3::Y, across],
                [u(WIDE / 2.0 - 0.02), u(0.004), u(NOSING / 2.0)],
                0.0,
                false,
            ),
        );
    }
    // A handrail each side, from over the top step to over the foot, on
    // three posts.
    let run = u(TREAD * (count - 1) as f64);
    for side in [-1.0, 1.0] {
        let edge = along * side * u(WIDE / 2.0 - 0.06);
        let over = |x: f64| {
            let share = (x / run.max(1e-6)).clamp(0.0, 1.0);
            way.top + edge + way.down * x + DVec3::Y * (u(HANDRAIL) - rise * share)
        };
        let top = over(0.0);
        let foot = way.top + edge + way.down * (run + u(TREAD)) - DVec3::Y * rise;
        let points = [top, over(run), foot + DVec3::Y * u(HANDRAIL)];
        shapes::add(&mut rails, shapes::tube(&points, u(0.024), 6));
        for post in points {
            let floor = post - DVec3::Y * u(HANDRAIL);
            shapes::add(
                &mut rails,
                shapes::bar(floor, post, u(0.05), u(0.05), DVec3::X, 0.0),
            );
        }
    }
    put(pieces, "PlatformSteps", steps, (Material::Concrete, COPE));
    put(
        pieces,
        "PlatformStepNosings",
        nosings,
        (Material::SmoothPlastic, EDGE_WHITE),
    );
    put(
        pieces,
        "PlatformFence",
        rails,
        (Material::SmoothPlastic, FENCE_WHITE),
    );
}
