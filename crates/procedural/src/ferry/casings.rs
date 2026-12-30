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
pub(super) fn underside(x: f64) -> f64 {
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
    band_with(body, xs, section, &|_| true);
}

/// [`band`] with only the faces `keep` keeps along it, by their place in
/// its section: 0 the face on its first side across, 1 its top, 2 the
/// face on its other side, 3 its underside (both ends always closed).
fn band_with(
    body: &mut Body,
    xs: &[f64],
    section: &dyn Fn(f64) -> [f64; 4],
    keep: &dyn Fn(usize) -> bool,
) {
    let ring = |x: f64| {
        let [lo, hi, z0, z1] = section(x);
        [(lo, z0), (hi, z0), (hi, z1), (lo, z1)].map(|(y, z)| DVec3::new(m(x), m(y), m(z)))
    };
    let middle = |r: &[DVec3; 4]| r.iter().copied().sum::<DVec3>() / 4.0;
    for w in xs.windows(2) {
        let (a, b) = (ring(w[0]), ring(w[1]));
        let centre = (middle(&a) + middle(&b)) / 2.0;
        for k in (0..4).filter(|&k| keep(k)) {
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

/// The places along the casings their bands bend at, from one point to
/// the other.
pub(super) fn casing_xs_whole() -> Vec<f64> {
    casing_xs(-tip_x(), tip_x())
}

/// What the casings are made of: the white casings (with the openings'
/// deep sides), the dark hull sides under them, and the openings' frames
/// and bars.
#[derive(Default)]
pub(super) struct Casings {
    pub white: Body,
    pub hull: Body,
    pub frames: Body,
}

/// One opening through a casing on the end `out` (-1 or 1): its bottom
/// level `OPENING_FOOT` over the car deck, its top under the casing's
/// top, its sides leaning toward the end. In the side view, metres along
/// from the middle (unsigned) and up from the car deck.
#[derive(Clone, Copy, Debug)]
pub(super) struct Opening {
    pub out: f64,
    /// Where its bottom starts and ends along (toward the end).
    pub from: f64,
    pub to: f64,
    /// How far its sides lean toward the end over its height.
    pub lean: f64,
    /// Its bottom's height and its top's at either upper corner.
    pub bottom: f64,
    pub tops: [f64; 2],
}

impl Opening {
    /// The opening `along` the casing's slope `wide` across, on the end
    /// `out`; none if the casing is too low there for one.
    fn at(out: f64, along: f64, wide: f64) -> Option<Opening> {
        let bottom = OPENING_FOOT;
        let below = |x: f64| top(x) - OPENING_MARGIN;
        let height = below(along) - bottom;
        if height < 0.6 {
            return None;
        }
        let lean = SLANT * height;
        let (from, to) = (along - wide / 2.0, along + wide / 2.0);
        Some(Opening {
            out,
            from,
            to,
            lean,
            bottom,
            tops: [below(from + lean), below(to + lean)],
        })
    }

    /// Every opening down both casings' slopes (they're the same on both
    /// sides).
    pub(super) fn all() -> Vec<Opening> {
        [-1.0, 1.0]
            .into_iter()
            .flat_map(|out| {
                OPENINGS
                    .iter()
                    .filter_map(move |&(along, wide)| Opening::at(out, along, wide))
            })
            .collect()
    }

    /// Where it starts and ends along the ship (signed).
    fn reach(&self) -> (f64, f64) {
        let (a, b) = (self.out * self.from, self.out * (self.to + self.lean));
        (a.min(b), a.max(b))
    }

    /// Its outline, from the near bottom corner round (signed along, up).
    fn outline(&self) -> [DVec2; 4] {
        [
            (self.from, self.bottom),
            (self.to, self.bottom),
            (self.to + self.lean, self.tops[1]),
            (self.from + self.lean, self.tops[0]),
        ]
        .map(|(x, y)| DVec2::new(self.out * x, y))
    }

    /// How far it reaches up and down at `x` along the ship (signed): over
    /// its bottom and under its top, right of its near side and left of
    /// its far one. Where it doesn't reach the two are the same.
    pub(super) fn span(&self, x: f64) -> (f64, f64) {
        let u = (x * self.out).clamp(self.from, self.to + self.lean);
        let line = |p: (f64, f64), q: (f64, f64)| p.1 + (q.1 - p.1) * (u - p.0) / (q.0 - p.0);
        let near = line(
            (self.from, self.bottom),
            (self.from + self.lean, self.tops[0]),
        );
        let far = line((self.to, self.bottom), (self.to + self.lean, self.tops[1]));
        let ceiling = line(
            (self.from + self.lean, self.tops[0]),
            (self.to + self.lean, self.tops[1]),
        );
        let lo = self.bottom.max(far);
        let hi = ceiling.min(near).max(lo);
        (lo, hi)
    }
}

/// The casings over a car deck `deck` over the keel.
pub(super) fn casings(deck: f64) -> Casings {
    let mut made = Casings::default();
    let tip = tip_x();
    let openings = Opening::all();
    for s in [-1.0, 1.0] {
        let section = |x: f64| {
            let (a, b) = faces(x, s);
            [deck + underside(x), deck + top(x), a, b]
        };
        // Its top and underside whole, its two faces cut through where
        // the openings are.
        let xs = casing_xs(-tip, tip);
        band_with(&mut made.white, &xs, &section, &|k| k % 2 == 1);
        for toward in [0, 1] {
            holed_face(&mut made.white, deck, s, toward, &xs, &openings);
        }
        // The hull side under it, from the car deck up to its foot.
        let sides = |x: f64| {
            let (a, b) = faces(x, s);
            [deck, deck + foot(x), a, b]
        };
        band(&mut made.hull, &casing_xs(-FOOT_END, FOOT_END), &sides);
        for opening in &openings {
            sides_of(&mut made.white, deck, s, opening);
            grille(&mut made.frames, deck, s, opening);
        }
    }
    made
}

/// How far across the casing's face on side `s` is at `x` along: toward
/// the car deck (`toward` 0) or out (1), straight between the places the
/// casing's band bends at, `xs`, as its band is.
pub(super) fn face_z(xs: &[f64], s: f64, toward: usize, x: f64) -> f64 {
    let pick = |x: f64| {
        let (a, b) = faces(x, s);
        if toward == 0 { a } else { b }
    };
    let k = xs.partition_point(|&q| q <= x).clamp(1, xs.len() - 1);
    let (x0, x1) = (xs[k - 1], xs[k]);
    let t = if x1 > x0 { (x - x0) / (x1 - x0) } else { 0.0 };
    pick(x0) + (pick(x1) - pick(x0)) * t
}

/// One of the casing's two faces on side `s` (`toward` 0 the car deck's,
/// 1 the outer), through `xs`, cut through where `openings` are: in
/// upright strips, each split round the opening it crosses.
fn holed_face(body: &mut Body, deck: f64, s: f64, toward: usize, xs: &[f64], openings: &[Opening]) {
    let mut cuts: Vec<f64> = xs.to_vec();
    for opening in openings {
        for p in opening.outline() {
            cuts.push(p.x);
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let at = |x: f64, y: f64| DVec3::new(m(x), m(deck + y), m(face_z(xs, s, toward, x)));
    let side = DVec3::Z * s * if toward == 0 { -1.0 } else { 1.0 };
    let quad = |body: &mut Body, x: [f64; 2], lo: [f64; 2], hi: [f64; 2]| {
        let corners = [
            at(x[0], lo[0]),
            at(x[1], lo[1]),
            at(x[1], hi[1]),
            at(x[0], hi[0]),
        ];
        let mid = corners.iter().copied().sum::<DVec3>() / 4.0;
        face_out(body, &corners, mid - side);
    };
    for w in cuts.windows(2) {
        let (x0, x1) = (w[0], w[1]);
        let face = |x: f64| (underside(x), top(x));
        let (f0, f1) = (face(x0), face(x1));
        let middle = (x0 + x1) / 2.0;
        let hole = openings.iter().find(|o| {
            let (a, b) = o.reach();
            middle > a && middle < b
        });
        match hole {
            None => quad(body, [x0, x1], [f0.0, f1.0], [f0.1, f1.1]),
            Some(o) => {
                let (h0, h1) = (o.span(x0), o.span(x1));
                quad(body, [x0, x1], [f0.0, f1.0], [h0.0, h1.0]);
                quad(body, [x0, x1], [h0.1, h1.1], [f0.1, f1.1]);
            }
        }
    }
}

/// The deep sides of an opening through the casing on side `s`, from its
/// outer face to its face toward the car deck: the casing's thickness.
fn sides_of(body: &mut Body, deck: f64, s: f64, opening: &Opening) {
    let xs = casing_xs_whole();
    let outline = opening.outline();
    let middle = outline.iter().copied().sum::<DVec2>() / 4.0;
    for k in 0..4 {
        let (p, q) = (outline[k], outline[(k + 1) % 4]);
        // In short pieces, so each keeps to both faces as they bend.
        let pieces = ((q.x - p.x).abs() / 0.5).ceil().max(1.0) as usize;
        for j in 0..pieces {
            let (a, b) = (
                p.lerp(q, j as f64 / pieces as f64),
                p.lerp(q, (j + 1) as f64 / pieces as f64),
            );
            let at = |p: DVec2, toward: usize| {
                DVec3::new(m(p.x), m(deck + p.y), m(face_z(&xs, s, toward, p.x)))
            };
            let corners = [at(a, 1), at(b, 1), at(b, 0), at(a, 0)];
            let mid = corners.iter().copied().sum::<DVec3>() / 4.0;
            // Facing into the opening: away from a point past its side.
            let edge = (a + b) / 2.0;
            let past = edge + (edge - middle);
            let away = DVec3::new(m(past.x), m(deck + past.y), mid.z);
            face_out(body, &corners, away);
        }
    }
}

/// An opening's frame round its outer edge and its grille of bars, set
/// back into it, on side `s`.
fn grille(frames: &mut Body, deck: f64, s: f64, opening: &Opening) {
    let xs = casing_xs_whole();
    let outline = opening.outline();
    let at =
        |p: DVec2, off: f64| DVec3::new(m(p.x), m(deck + p.y), m(face_z(&xs, s, 1, p.x) + s * off));
    let tube = |body: &mut Body, p: DVec2, q: DVec2, off: f64, r: f64| {
        shapes::add(body, shapes::tube(&[at(p, off), at(q, off)], m(r), 6));
    };
    for k in 0..4 {
        tube(frames, outline[k], outline[(k + 1) % 4], 0.03, 0.09);
    }
    // The bars: upright ones and level ones, each as far as the opening
    // reaches there, a hand's width in from its face.
    let (lo, hi) = outline.iter().fold(
        (DVec2::splat(f64::MAX), DVec2::splat(f64::MIN)),
        |(l, h), p| (l.min(*p), h.max(*p)),
    );
    let step = 0.45;
    let mut x = lo.x + step;
    while x < hi.x - 0.1 {
        if let Some((y0, y1)) = span(&outline, x, true) {
            tube(frames, DVec2::new(x, y0), DVec2::new(x, y1), -0.15, 0.035);
        }
        x += step;
    }
    let mut y = lo.y + step;
    while y < hi.y - 0.1 {
        if let Some((x0, x1)) = span(&outline, y, false) {
            tube(frames, DVec2::new(x0, y), DVec2::new(x1, y), -0.15, 0.035);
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
