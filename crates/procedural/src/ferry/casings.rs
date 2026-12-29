//! The car ferry's casings: a tall white wall down each side of the car
//! deck, level over the middle and sloping down toward each end, where it
//! folds in to a faceted point that overhangs the ramp; under it the dark
//! hull side, deepest amidships; and down its slopes a few big openings,
//! largest near the middle, with a long plain stretch between the two
//! groups, as on the ferries in the photos.

use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::FERRY_LENGTH;
use super::hull::{fan, half_beam, sheer};
use crate::street_kit::{m, shapes};

/// How wide each casing is.
pub(super) const CASING: f64 = 2.6;
/// How high its level top stands over the car deck, and how far either
/// side of the middle it runs level.
pub(super) const CASING_TOP: f64 = 5.6;
pub(super) const CASING_LEVEL: f64 = 13.0;
/// Its point at each end: how far past the hull's end it reaches, how
/// high over the car deck it is, and over how much of the end the casing
/// folds in to it.
const OVERHANG: f64 = 1.4;
const TIP: f64 = 2.8;
const FOLD: f64 = 3.5;
/// The dark hull side under the casing: how high over the car deck its
/// top is amidships, falling in a shallow line toward the ends, and how
/// far out it runs before the casing's underside lifts toward its point.
const FOOT_PEAK: f64 = 1.7;
const FOOT_LOW: f64 = 0.45;
pub(super) const FOOT_END: f64 = 25.5;
/// The openings down each slope, from the middle out: their middles
/// along, their widths, and how far their sides lean toward the end over
/// their height.
const OPENINGS: [(f64, f64); 3] = [(14.8, 3.8), (19.9, 2.7), (23.9, 1.8)];
const SLANT: f64 = 0.35;
/// How far an opening's bottom stands over the car deck, and its top
/// under the casing's top.
const OPENING_FOOT: f64 = 1.9;
const OPENING_MARGIN: f64 = 0.7;

/// The out face of the casing on the +Z side `x` along (metres across).
pub(super) fn outer(x: f64) -> f64 {
    half_beam(x.abs().min(FERRY_LENGTH / 2.0)) - 0.05
}

/// Its face toward the car deck.
pub(super) fn inner(x: f64) -> f64 {
    outer(x) - CASING
}

/// Where the casing's point is, along.
fn tip_x() -> f64 {
    FERRY_LENGTH / 2.0 + OVERHANG
}

/// How high the casing's top is over the car deck `x` along.
pub(super) fn top(x: f64) -> f64 {
    let t = ((x.abs() - CASING_LEVEL) / (tip_x() - CASING_LEVEL)).clamp(0.0, 1.0);
    CASING_TOP + (TIP - CASING_TOP) * t
}

/// How high the dark hull side's top is over the car deck: a shallow
/// peak amidships, never under the sheer.
pub(super) fn foot(x: f64) -> f64 {
    let t = (x.abs() / FOOT_END).min(1.0);
    (FOOT_PEAK + (FOOT_LOW - FOOT_PEAK) * t).max(sheer(x) + 0.15)
}

/// How high the casing's underside is: on the hull side, then lifting
/// from `FOOT_END` to its point.
fn underside(x: f64) -> f64 {
    let t = ((x.abs() - FOOT_END) / (tip_x() - FOOT_END)).clamp(0.0, 1.0);
    foot(x.abs().min(FOOT_END)) + (TIP - foot(FOOT_END)) * t
}

/// The casing's two faces across `x` along on side `s`, folded in over
/// its ends until they meet at its point: (toward the car deck, out).
fn faces(x: f64, s: f64) -> (f64, f64) {
    let f = ((x.abs() - (FERRY_LENGTH / 2.0 - FOLD)) / (FOLD + OVERHANG)).clamp(0.0, 1.0);
    let (a, b) = (inner(x), outer(x));
    let mid = (a + b) / 2.0;
    (s * (a + (mid - a) * f), s * (b + (mid - b) * f))
}

/// A face through `corners` (units, a convex outline in order), facing
/// away from `centre`; nothing if it has no area.
pub(super) fn face_out(body: &mut Body, corners: &[DVec3], centre: DVec3) {
    let mut normal = DVec3::ZERO;
    for k in 0..corners.len() {
        let (a, b) = (corners[k], corners[(k + 1) % corners.len()]);
        normal += a.cross(b);
    }
    let mid = corners.iter().copied().sum::<DVec3>() / corners.len() as f64;
    let Some(normal) = normal.try_normalize() else {
        return;
    };
    fan(
        body,
        corners,
        if normal.dot(mid - centre) < 0.0 {
            -normal
        } else {
            normal
        },
    );
}

/// A closed band along the ship through `xs`, its section at each `x` the
/// box `section(x)` = (low, high, one side across, the other), metres,
/// each face flat (so a fold reads as a crease) and both ends closed.
pub(super) fn band(body: &mut Body, xs: &[f64], section: &dyn Fn(f64) -> [f64; 4]) {
    let ring = |x: f64| {
        let [lo, hi, z0, z1] = section(x);
        [(lo, z0), (hi, z0), (hi, z1), (lo, z1)].map(|(y, z)| DVec3::new(m(x), m(y), m(z)))
    };
    let middle = |r: &[DVec3; 4]| r.iter().copied().sum::<DVec3>() / 4.0;
    for w in xs.windows(2) {
        let (a, b) = (ring(w[0]), ring(w[1]));
        let centre = (middle(&a) + middle(&b)) / 2.0;
        for k in 0..4 {
            let j = (k + 1) % 4;
            face_out(body, &[a[k], a[j], b[j], b[k]], centre);
        }
    }
    for (x, out) in [(xs[0], -1.0), (xs[xs.len() - 1], 1.0)] {
        let r = ring(x);
        face_out(body, &r, middle(&r) - DVec3::X * out);
    }
}

/// The places along the casings their bands bend at: every metre, and
/// each place a line changes its slope.
fn casing_xs(from: f64, to: f64) -> Vec<f64> {
    let half = FERRY_LENGTH / 2.0;
    let keys = [CASING_LEVEL, FOOT_END, half - FOLD, half, tip_x()];
    let mut xs: Vec<f64> = (from.ceil() as i64..=to.floor() as i64)
        .map(|k| k as f64)
        .chain(keys.iter().flat_map(|&k| [k, -k]))
        .chain([from, to])
        .filter(|x| (from..=to).contains(x))
        .collect();
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    xs
}

/// What the casings are made of: the white casings, the dark hull sides
/// under them, the openings' dark glass and their frames and bars.
#[derive(Default)]
pub(super) struct Casings {
    pub white: Body,
    pub hull: Body,
    pub glass: Body,
    pub frames: Body,
}

/// The casings over a car deck `deck` over the keel.
pub(super) fn casings(deck: f64) -> Casings {
    let mut made = Casings::default();
    let tip = tip_x();
    for s in [-1.0, 1.0] {
        let section = |x: f64| {
            let (a, b) = faces(x, s);
            [deck + underside(x), deck + top(x), a, b]
        };
        band(&mut made.white, &casing_xs(-tip, tip), &section);
        // The hull side under it, from the car deck up to its foot.
        let sides = |x: f64| {
            let (a, b) = faces(x, s);
            [deck, deck + foot(x), a, b]
        };
        band(&mut made.hull, &casing_xs(-FOOT_END, FOOT_END), &sides);
        for out in [-1.0, 1.0] {
            for &(along, wide) in &OPENINGS {
                opening(&mut made, deck, s, out, along, wide);
            }
        }
    }
    made
}

/// One opening down a casing's slope on side `s`, at the end `out`: its
/// bottom level, its top under the casing's top, its sides leaning
/// toward the end; dark glass in a frame, a grid of bars across it.
fn opening(made: &mut Casings, deck: f64, s: f64, out: f64, along: f64, wide: f64) {
    let bottom = deck + OPENING_FOOT;
    let height = deck + top(along) - OPENING_MARGIN - bottom;
    if height < 0.6 {
        return;
    }
    let lean = SLANT * height;
    let below = |x: f64| deck + top(x) - OPENING_MARGIN;
    let (a, b) = (along - wide / 2.0, along + wide / 2.0);
    // In the side view, from the near bottom corner round.
    let outline = [
        DVec2::new(a, bottom),
        DVec2::new(b, bottom),
        DVec2::new(b + lean, below(b + lean)),
        DVec2::new(a + lean, below(a + lean)),
    ]
    .map(|p| DVec2::new(p.x * out, p.y));
    let z = |x: f64, off: f64| s * (outer(x) + off);
    let at = |p: DVec2, off: f64| DVec3::new(m(p.x), m(p.y), m(z(p.x, off)));
    let centre = DVec3::new(m(out * along), m(bottom), 0.0);
    let (lo, hi) = outline.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(l, h), p| (l.min(*p), h.max(*p)),
    );
    // The glass in narrow upright strips, each on the casing's face where
    // it is, as that face bends in toward the ends.
    let strips = ((hi.x - lo.x) / 0.3).ceil() as usize;
    let edge = |k: usize| lo.x + (hi.x - lo.x) * k as f64 / strips as f64;
    let clip = |x: f64| span(&outline, x.clamp(lo.x + 1e-6, hi.x - 1e-6), true);
    for k in 0..strips {
        let (x0, x1) = (edge(k), edge(k + 1));
        if let (Some((a0, b0)), Some((a1, b1))) = (clip(x0), clip(x1)) {
            let corners = [
                at(DVec2::new(x0, a0), 0.02),
                at(DVec2::new(x1, a1), 0.02),
                at(DVec2::new(x1, b1), 0.02),
                at(DVec2::new(x0, b0), 0.02),
            ];
            face_out(&mut made.glass, &corners, centre);
        }
    }
    let tube = |body: &mut Body, p: DVec2, q: DVec2, r: f64| {
        shapes::add(body, shapes::tube(&[at(p, 0.06), at(q, 0.06)], m(r), 6));
    };
    for k in 0..4 {
        tube(&mut made.frames, outline[k], outline[(k + 1) % 4], 0.09);
    }
    // The bars: upright ones and level ones, each as far as the opening
    // reaches there.
    let step = 0.45;
    let mut x = lo.x + step;
    while x < hi.x - 0.1 {
        if let Some((y0, y1)) = span(&outline, x, true) {
            tube(
                &mut made.frames,
                DVec2::new(x, y0),
                DVec2::new(x, y1),
                0.035,
            );
        }
        x += step;
    }
    let mut y = lo.y + step;
    while y < hi.y - 0.1 {
        if let Some((x0, x1)) = span(&outline, y, false) {
            tube(
                &mut made.frames,
                DVec2::new(x0, y),
                DVec2::new(x1, y),
                0.035,
            );
        }
        y += step;
    }
}

/// Where a line across a convex `outline` crosses it: an upright line at
/// `v` along (its lowest and highest), or a level one at `v` up.
fn span(outline: &[DVec2], v: f64, upright: bool) -> Option<(f64, f64)> {
    // Turned so the line is upright either way.
    let turn = |p: DVec2| if upright { p } else { DVec2::new(p.y, p.x) };
    let along = |p: DVec2| turn(p).x;
    let other = |p: DVec2| turn(p).y;
    let mut hits = Vec::new();
    for k in 0..outline.len() {
        let (p, q) = (outline[k], outline[(k + 1) % outline.len()]);
        let (a, b) = (along(p), along(q));
        if (a - v) * (b - v) <= 0.0 && (a - b).abs() > 1e-9 {
            let t = (v - a) / (b - a);
            hits.push(other(p) + (other(q) - other(p)) * t);
        }
    }
    let lo = hits.iter().copied().fold(f64::MAX, f64::min);
    let hi = hits.iter().copied().fold(f64::MIN, f64::max);
    (hi - lo > 0.01).then_some((lo, hi))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dark_side_is_deepest_amidships_and_the_casing_ends_in_a_point_past_the_hull() {
        assert!(foot(0.0) > foot(10.0) && foot(10.0) > foot(20.0));
        assert!(foot(0.0) > 1.5);
        let (a, b) = faces(tip_x(), 1.0);
        assert!((a - b).abs() < 1e-9, "the faces meet at the point");
        assert!((underside(tip_x()) - top(tip_x())).abs() < 1e-9);
        assert!(tip_x() > FERRY_LENGTH / 2.0);
    }

    #[test]
    fn the_openings_shrink_toward_the_ends_and_leave_the_middle_plain() {
        let heights: Vec<f64> = OPENINGS
            .iter()
            .map(|&(x, _)| top(x) - OPENING_MARGIN - OPENING_FOOT)
            .collect();
        assert!(heights.windows(2).all(|w| w[0] > w[1]), "{heights:?}");
        assert!(OPENINGS.windows(2).all(|w| w[0].1 > w[1].1));
        assert!(OPENINGS[0].0 - OPENINGS[0].1 / 2.0 > 12.0, "plain middle");
    }
}
