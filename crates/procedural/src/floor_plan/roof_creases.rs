//! Where a hip or gable roof's slopes meet (world building, roof
//! details): a cap along each ridge and hip, metal flashing down each
//! valley, and a rake board up each gable's edge, each a profile swept
//! along the line (`sweeps.rs`).
//!
//! The lines come from the roof's faces ([`slopes`](super::slopes)): an
//! edge two faces share is a crease. It's a ridge or hip where the roof
//! is the lower of the two faces' planes beside it (it bends down both
//! ways), a valley where it's the higher, and a rake where a slope meets
//! a gable end.

use axcenity_mesh_edit::profile::{Moulding, Sweep};
use glam::{DVec2, DVec3};

use super::roof_shapes::{Profile, is_upright};
use super::roofs::Roof;
use super::*;

/// Corners closer than this are one.
const SAME: f32 = 1e-3;
/// Units a ridge cap reaches down each side, and how thick it is.
pub(super) const CAP: (f32, f32) = (0.4, 0.08);
/// Units a ridge or hip cap is sunk into the roof, so its wings' edges
/// are under the slopes' tops.
const CAP_SEAT: f32 = 0.01;
/// How many depths caps meeting at a ridge's end are sunk to, each this
/// much (upright) deeper than the last, so their tops are never in one
/// plane.
const CAP_STEPS: usize = 3;
const CAP_STEP: f32 = 0.015;
/// Units a valley's metal reaches under the covering each side, and how
/// thick it is.
const FLASHING: (f32, f32) = (0.45, 0.02);
/// An open valley: how far each side of the valley line its metal shows
/// before the covering laps over it, and how far over the roof's top it
/// stands on the line.
const VALLEY_SHOWS: (f32, f32) = (0.2, 0.012);
/// How far short of the ridge a valley's metal stops, so it ends under
/// the caps there (and not in one plane with them).
const VALLEY_TOP: f32 = 0.4;
/// Units the flashing along a break in a roof's pitch (a mansard's top
/// edge, a gambrel's knee) reaches along each slope, and how thick it is.
const CURB: (f32, f32) = (0.35, 0.03);

/// What a crease is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// A ridge or a hip: the roof bends down on both sides.
    Ridge,
    Valley,
    /// A slope's edge over a gable end (whose edge of the outline).
    Rake(usize),
}

/// One line where two faces meet: its ends on the plan with how far in
/// they are, what it is, and the sloping triangle (in `faces`) it's an
/// edge of, with the one on its other side (`other`; the same at a rake,
/// whose other side is a gable).
struct Crease {
    ends: [(Vec2, f32); 2],
    kind: Kind,
    face: usize,
    other: usize,
}

/// A pitched roof's faces over `outer` (its slopes' foot at the walls'
/// outer faces, gable ends grown out by the rake), which edges are gable
/// `ends` at the foot, how high it is how far in (`profile`), the height
/// of its top over `outer` (`top`) and how far its eaves reach (in time,
/// `overhang`, so out by that times each edge's `speeds`).
pub(super) struct Creases<'a> {
    pub outer: &'a [Vec2],
    pub ends: &'a [bool],
    pub faces: &'a [Slope],
    pub profile: &'a Profile,
    pub top: f32,
    pub overhang: f32,
    /// How fast each edge moves in at the foot: an eave reaches out
    /// `overhang` times its speed (`roof_edges::EaveFrame::reach`).
    pub speeds: &'a [f32],
}

impl Creases<'_> {
    /// Inward normal of edge `i` of the outline.
    fn normal(&self, i: usize) -> Vec2 {
        let n = self.outer.len();
        (self.outer[(i + 1) % n] - self.outer[i])
            .normalize_or_zero()
            .perp()
    }

    /// How far in (`t`) face `face`'s plane is over `p` on the plan,
    /// run on past the triangle if `p` is outside it.
    fn time_at(&self, face: usize, p: Vec2) -> f32 {
        let [(a, ta), (b, tb), (c, tc)] = self.faces[face].0;
        let det = (b - a).perp_dot(c - a);
        if det.abs() < 1e-9 {
            return ta.max(tb).max(tc);
        }
        let u = (p - a).perp_dot(c - a) / det;
        let v = (b - a).perp_dot(p - a) / det;
        ta + (tb - ta) * u + (tc - ta) * v
    }

    /// Where a valley whose foot is `foot` (on the roof's top, over the
    /// walls' outer faces at an inside corner of them) meets the eaves'
    /// edge: the corner where the two eaves round that inside corner
    /// meet, out past it, if the valley's foot is there and both slope.
    fn eave_valley(&self, foot: Vec3) -> Option<Vec3> {
        let n = self.outer.len();
        if self.overhang <= 0.01 || (foot.y - self.top).abs() > 0.01 {
            return None;
        }
        let at = Vec2::new(foot.x, foot.z);
        let k = (0..n).find(|&k| self.outer[k].distance(at) < SAME)?;
        let prev = (k + n - 1) % n;
        if self.ends[prev] || self.ends[k] {
            return None;
        }
        let (a, b) = (self.normal(prev), self.normal(k));
        // An inside corner turns right (the outline runs anticlockwise).
        if a.perp_dot(b) >= -1e-4 {
            return None;
        }
        let out =
            super::roofs::velocity((a, self.speeds[prev]), (b, self.speeds[k])) * self.overhang;
        let corner = at - out;
        Some(Vec3::new(
            corner.x,
            self.top + self.profile.height(-self.overhang),
            corner.y,
        ))
    }

    /// The point on the roof's top `p` (on the plan) `t` in.
    fn on_top(&self, (p, t): (Vec2, f32)) -> Vec3 {
        Vec3::new(p.x, self.top + self.profile.height(t), p.y)
    }

    /// Every edge two faces share, each once.
    fn creases(&self) -> Vec<Crease> {
        let same = |a: Vec2, b: Vec2| a.distance(b) < SAME;
        let sides =
            |corners: &[(Vec2, f32); 3]| [0, 1, 2].map(|k| (corners[k], corners[(k + 1) % 3]));
        let upright: Vec<bool> = self.faces.iter().map(|(c, _)| is_upright(c)).collect();
        let mut out = Vec::new();
        for (i, (corners, edge)) in self.faces.iter().enumerate() {
            for (a, b) in sides(corners) {
                if a.0.distance(b.0) < 0.01 && (a.1 - b.1).abs() < 0.01 {
                    continue;
                }
                let other = self.faces[i + 1..].iter().position(|(others, other)| {
                    other != edge
                        && sides(others).iter().any(|(c, d)| {
                            (same(a.0, c.0) && same(b.0, d.0) && (a.1 - c.1).abs() < SAME)
                                || (same(a.0, d.0) && same(b.0, c.0) && (a.1 - d.1).abs() < SAME)
                        })
                });
                let Some(other) = other.map(|k| k + i + 1) else {
                    continue;
                };
                let (kind, slope, beyond) = match (upright[i], upright[other]) {
                    (true, true) => continue,
                    (true, false) => (Kind::Rake(*edge), other, other),
                    (false, true) => (Kind::Rake(self.faces[other].1), i, i),
                    (false, false) => {
                        // A step off the crease into this face: the roof
                        // there is this face's plane, the lower of the two
                        // where it bends down, the higher in a valley.
                        let middle = (a.0 + b.0) / 2.0;
                        let centre = (corners[0].0 + corners[1].0 + corners[2].0) / 3.0;
                        let step = middle + (centre - middle).normalize_or_zero() * 0.05;
                        let (here, there) = (self.time_at(i, step), self.time_at(other, step));
                        if (here - there).abs() < 1e-5 {
                            continue;
                        }
                        if here < there {
                            (Kind::Ridge, i, other)
                        } else {
                            (Kind::Valley, i, other)
                        }
                    }
                };
                if a.0.distance(b.0) < 0.01 {
                    // Upright: where two gable walls meet.
                    continue;
                }
                out.push(Crease {
                    ends: [a, b],
                    kind,
                    face: slope,
                    other: beyond,
                });
            }
        }
        self.eave_hips(&mut out);
        out
    }

    /// Each hip run on down over the eaves to their outer corner, along
    /// the mitre where two eaves meet (as the slabs are mitred there,
    /// `roofs::pitched_parts`), so its cap reaches the eaves' edge.
    fn eave_hips(&self, out: &mut Vec<Crease>) {
        // A sloping triangle of edge `edge`'s slope with a corner at `p`
        // at the foot.
        let slope_at = |edge: usize, p: Vec2| {
            self.faces.iter().position(|(corners, e)| {
                *e == edge
                    && !is_upright(corners)
                    && corners
                        .iter()
                        .any(|c| c.0.distance(p) < SAME && c.1.abs() < SAME)
            })
        };
        let n = self.outer.len();
        for (k, mitre) in self.eave_corners() {
            let before = (k + n - 1) % n;
            let corner = self.outer[k];
            let (Some(face), Some(other)) = (slope_at(before, corner), slope_at(k, corner)) else {
                continue;
            };
            out.push(Crease {
                ends: [(mitre, -self.overhang), (corner, 0.0)],
                kind: Kind::Ridge,
                face,
                other,
            });
        }
    }

    /// The outside corners of the eaves (out where a hip comes down to
    /// them), each as the corner of the outline it's out from and where
    /// it is on the plan.
    fn eave_corners(&self) -> Vec<(usize, Vec2)> {
        let o = self.overhang;
        if o <= 0.01 {
            return Vec::new();
        }
        let n = self.outer.len();
        (0..n)
            .filter_map(|k| {
                let before = (k + n - 1) % n;
                if self.ends[before] || self.ends[k] {
                    return None;
                }
                let (one, two) = (self.normal(before), self.normal(k));
                // Outside corners only: an inside one's eaves cross under
                // a valley.
                if one.perp_dot(two) <= 1e-4 {
                    return None;
                }
                let speeds = (self.speeds[before], self.speeds[k]);
                let velocity = super::roofs::velocity((one, speeds.0), (two, speeds.1));
                Some((k, self.outer[k] - velocity * o))
            })
            .collect()
    }

    /// Where a hip comes down to an eaves' corner: the corner on the plan
    /// and its two eaves' edges, each as the way it faces (out or in).
    fn eave_feet(&self) -> Vec<(Vec2, [Vec2; 2])> {
        let n = self.outer.len();
        self.eave_corners()
            .into_iter()
            .map(|(k, at)| (at, [self.normal((k + n - 1) % n), self.normal(k)]))
            .collect()
    }

    /// How steeply the roof falls away from `crease` (on the roof's top
    /// from `a` to `b`, either way along it) on the way's right and on its
    /// left: the slope on each side (`face` and `other`), by which side of
    /// the line its middle is.
    fn falls_beside(&self, crease: &Crease, a: Vec3, b: Vec3) -> [f64; 2] {
        let right = (b - a).cross(Vec3::Y);
        let side = |face: usize| {
            let middle = self.faces[face].0.iter().map(|c| c.0).sum::<Vec2>() / 3.0;
            let off = middle - Vec2::new(a.x, a.z);
            off.x * right.x + off.y * right.z > 0.0
        };
        let (one, two) = (self.fall(crease.face, a, b), self.fall(crease.other, a, b));
        if crease.other == crease.face {
            return [one, one];
        }
        if side(crease.face) || !side(crease.other) {
            [one, two]
        } else {
            [two, one]
        }
    }

    /// How steeply the sloping triangle `face` (in `faces`) falls away
    /// from the line `a` to `b` (on the roof's top), seen along the line:
    /// rise over run across a profile swept along it.
    fn fall(&self, face: usize, a: Vec3, b: Vec3) -> f64 {
        let along = (b - a).normalize_or_zero().as_dvec3();
        let [p, q, r] = self.faces[face].0.map(|c| self.on_top(c).as_dvec3());
        let mut normal = (q - p).cross(r - p).normalize_or_zero();
        if normal.y < 0.0 {
            normal = -normal;
        }
        if normal.y < 1e-6 {
            return 6.0;
        }
        // The profile's X (level, square to the line) and Y.
        let x = along.cross(DVec3::Y).normalize_or_zero();
        let y = x.cross(along);
        let trace = along.cross(normal);
        let (across, up) = (trace.dot(x), trace.dot(y));
        if across.abs() < 1e-6 {
            return (normal.x.hypot(normal.z) / normal.y).min(6.0);
        }
        (up / across).abs().min(6.0)
    }

    /// The caps, flashing and rake boards `roof` asks for, in `out`;
    /// caps drawn as `look` (the roof's own).
    pub fn blocks(&self, out: &mut Vec<Block>, plan: &Plan, roof: &Roof, look: &Look) {
        if !(roof.ridge_caps || roof.flashing || roof.fascia || roof.gable_accent.is_some()) {
            return;
        }
        let creases = self.creases();
        // Joined into runs, each with how steeply the slopes fall away
        // from each of its stretches, on its right and on its left
        // (walking along the run): a saltbox's two sides fall unlike, and
        // a hip less steeply than the ridge it runs on from.
        let runs = |kind: Kind| -> Vec<(Vec<Vec3>, bool, Vec<[f64; 2]>)> {
            let chosen: Vec<&Crease> = creases.iter().filter(|c| c.kind == kind).collect();
            let lines: Vec<(Vec3, Vec3)> = chosen
                .iter()
                .map(|c| (self.on_top(c.ends[0]), self.on_top(c.ends[1])))
                .collect();
            sweeps::runs(&lines)
                .into_iter()
                .filter(|(points, _)| points.len() >= 2)
                .map(|(points, closed)| {
                    let stretches = if closed {
                        points.len()
                    } else {
                        points.len() - 1
                    };
                    let falls = (0..stretches)
                        .filter_map(|k| {
                            let (a, b) = (points[k], points[(k + 1) % points.len()]);
                            let (crease, _) = chosen.iter().zip(&lines).find(|(_, (p, q))| {
                                (p.distance(a) < 0.01 && q.distance(b) < 0.01)
                                    || (p.distance(b) < 0.01 && q.distance(a) < 0.01)
                            })?;
                            Some(self.falls_beside(crease, a, b))
                        })
                        .collect();
                    (points, closed, falls)
                })
                .collect()
        };
        // The steepest (or least steep) fall on each side along a run.
        let most = |falls: &[[f64; 2]], pick: fn(f64, f64) -> f64, none: f64| -> [f64; 2] {
            [0, 1].map(|side| falls.iter().map(|f| f[side]).reduce(pick).unwrap_or(none))
        };
        let level = self.profile.rise_at(0.0) as f64;
        let how = |closed: bool| Sweep {
            closed,
            ..sweeps::open()
        };
        // A cut plumb across a line going `d`: the way it faces, level.
        let plumb = |d: Vec3| {
            let level = Vec3::new(d.x, 0.0, d.z);
            if level.length() > 1e-3 { level } else { d }.as_dvec3()
        };
        // Roofing materials: a covering has ridge and hip caps of its own.
        if roof.ridge_caps && !roof.covering.caps_ridges() {
            let capped = super::roof_trim::dressed(
                roof,
                super::roof_trim::TrimPart::RidgeCaps,
                look.clone(),
            );
            // A run whose slopes change pitch along it (a mansard's hip
            // bending at its top edge) is capped in pieces, each with
            // wings as steep as its own slopes, butting plumb at the bend.
            let pieces: Vec<(Vec<Vec3>, bool, Vec<[f64; 2]>)> = runs(Kind::Ridge)
                .into_iter()
                .flat_map(|(points, closed, falls)| {
                    if closed || falls.len() != points.len() - 1 {
                        return vec![(points, closed, falls)];
                    }
                    let alike = |a: [f64; 2], b: [f64; 2]| {
                        (0..2).all(|s| {
                            (a[s] - b[s]).abs() <= 0.1 * a[s].abs().max(b[s].abs()).max(0.05)
                        })
                    };
                    let mut out: Vec<(Vec<Vec3>, bool, Vec<[f64; 2]>)> = Vec::new();
                    let mut start = 0;
                    for k in 1..=falls.len() {
                        if k == falls.len() || !alike(falls[k - 1], falls[k]) {
                            out.push((points[start..=k].to_vec(), false, falls[start..k].to_vec()));
                            start = k;
                        }
                    }
                    out
                })
                .collect();
            // Ridges first (the caps over the rest), and each cap sunk a
            // little deeper than any before it that it meets, so no two
            // caps meeting have their tops in one plane (which flickers).
            let has_level =
                |points: &[Vec3]| points.windows(2).any(|w| (w[0].y - w[1].y).abs() < 1e-3);
            let mut pieces = pieces;
            pieces.sort_by_key(|(points, _, _)| !has_level(points));
            let feet = self.eave_feet();
            let mut steps: Vec<usize> = Vec::new();
            for (k, (points, _, _)) in pieces.iter().enumerate() {
                let meets = |other: &[Vec3]| {
                    points
                        .iter()
                        .any(|p| other.iter().any(|q| p.distance(*q) < 0.05))
                };
                let taken: Vec<usize> = (0..k)
                    .filter(|&i| meets(&pieces[i].0))
                    .map(|i| steps[i])
                    .collect();
                steps.push((0..CAP_STEPS).find(|s| !taken.contains(s)).unwrap_or(0));
            }
            for (k, (points, closed, falls)) in pieces.into_iter().enumerate() {
                // A shallow upside-down V over the crease, each wing as
                // steep as the steepest slope under it along the run, so
                // it lies on both slopes or is seated a little into them
                // (where one falls less steeply), never open to the sky
                // under its edges; the whole cap sunk `CAP_SEAT` into the
                // roof besides, so its wings' undersides are under the
                // slopes' tops, not on them (no flicker, no daylight).
                // As thick upright on a hip as on a ridge (its section is
                // square to the hip, so tipped), so the depths it's sunk
                // to keep their tops apart.
                let run = points[1] - points[0];
                let upright = (run.x.hypot(run.z) / run.length().max(1e-6)) as f64;
                let (w, t) = (CAP.0 as f64, CAP.1 as f64 * upright);
                let [right, left] = most(&falls, f64::max, level);
                let cap = [
                    (0.0, 0.0),
                    (w, -w * right),
                    (w, -w * right + t),
                    (0.0, t),
                    (-w, -w * left + t),
                    (-w, -w * left),
                ]
                .map(|(x, y)| DVec2::new(x, y));
                let sunk = CAP_SEAT + CAP_STEP * steps[k] as f32;
                let path: Vec<Vec3> = points.iter().map(|p| *p - Vec3::Y * sunk).collect();
                // Its ends cut plumb, so a hip's foot ends over the eaves'
                // corner rather than lifting off the slopes there.
                let last = path.len() - 1;
                let foot = |p: Vec3| {
                    feet.iter()
                        .find(|(at, _)| at.distance(Vec2::new(p.x, p.z)) < 0.05)
                        .map(|(_, edges)| *edges)
                };
                let footed = [foot(path[0]), foot(path[last])];
                if closed || footed.iter().all(Option::is_none) {
                    let how = Sweep {
                        ends: (!closed).then(|| {
                            [plumb(path[1] - path[0]), plumb(path[last] - path[last - 1])]
                        }),
                        ..how(closed)
                    };
                    out.extend(sweeps::swept("RidgeCap", &cap, &path, &how, &capped));
                    continue;
                }
                // A hip's foot at the eaves' corner: each wing on its own,
                // trimmed along the eave beside it, as a hip shingle is cut
                // to the drip edge, so neither hangs out past the eaves
                // (a saltbox's skewed hip has its steep wing out over the
                // long eave).
                let ways = [path[1] - path[0], path[last] - path[last - 1]];
                for (wing, side) in [(&cap[..4], 1.0), (&cap[3..], -1.0)] {
                    let wing: Vec<DVec2> = if side > 0.0 {
                        wing.to_vec()
                    } else {
                        wing.iter().copied().chain([cap[0]]).collect()
                    };
                    let ends = [0, 1].map(|e| {
                        let way = ways[e];
                        let Some(edges) = footed[e] else {
                            return plumb(way);
                        };
                        // The wing's side, on the plan, and into the roof.
                        let beside = Vec2::new(-way.z, way.x) * side;
                        let inward = Vec2::new(way.x, way.z) * if e == 0 { 1.0 } else { -1.0 };
                        let out_of = |n: Vec2| if n.dot(inward) > 0.0 { -n } else { n };
                        let edge = edges
                            .map(out_of)
                            .into_iter()
                            .max_by(|a, b| a.dot(beside).total_cmp(&b.dot(beside)))
                            .unwrap_or(edges[0]);
                        DVec3::new(edge.x as f64, 0.0, edge.y as f64)
                    });
                    let how = Sweep {
                        ends: Some(ends),
                        ..how(false)
                    };
                    out.extend(sweeps::swept("RidgeCap", &wing, &path, &how, &capped));
                }
            }
        }
        if roof.flashing {
            let metal = flashing_look(roof);
            for (points, closed, falls) in runs(Kind::Valley) {
                // An open valley: a shallow V of metal under the
                // covering, its top a little over the roof's on the
                // valley line and its wings less steep than the slopes
                // (the least steep of each side along the run), so they
                // pass under the roof's top `VALLEY_SHOWS` out each side:
                // the covering of both slopes laps its edges, and only a
                // narrow strip of metal shows down the valley. (Over a
                // gambrel's or mansard's knee curb, 0.002 up, too.)
                let (w, t) = (FLASHING.0 as f64, FLASHING.1 as f64);
                let (shows, lift) = (VALLEY_SHOWS.0 as f64, VALLEY_SHOWS.1 as f64);
                let [right, left] = most(&falls, f64::min, level);
                let (right, left) = (right - lift / shows, left - lift / shows);
                // Each wing its own piece, a hair past the middle under
                // the other, so the crease between them stays sharp (one
                // profile turning there that gently is shaded round, as a
                // pipe).
                let wing = |fall: f64, side: f64| {
                    [
                        (-0.002, lift - t - 0.002 * fall),
                        (w, lift - t + w * fall),
                        (w, lift + w * fall),
                        (-0.002, lift - 0.002 * fall),
                    ]
                    .map(|(x, y)| DVec2::new(x * side, y))
                };
                let wings = [wing(right, 1.0), wing(left, -1.0)];
                let mut path: Vec<Vec3> = points.to_vec();
                // Its top end stopped a wing's reach short of where the
                // valley ends under a ridge, so its wings don't stand off
                // into the air past the ridge, where the slopes fall away.
                // Walked back along the run, past a short last stretch
                // (an L's valley ending at a clipped gable's hip) too, but
                // never more than half the run.
                if !closed && path.len() >= 2 {
                    if path[0].y < path[path.len() - 1].y {
                        path.reverse();
                    }
                    // Its foot on down over the eaves to their corner,
                    // where the two eaves meet out past an inside corner
                    // of the walls, so it runs the valley's whole length.
                    if let Some(corner) = self.eave_valley(path[path.len() - 1]) {
                        path.push(corner);
                    }
                    let level = |a: Vec3, b: Vec3| (b.x - a.x).hypot(b.z - a.z);
                    let whole: f32 = path.windows(2).map(|w| level(w[0], w[1])).sum();
                    let mut cut = VALLEY_TOP.min(whole / 2.0);
                    while cut > 1e-4 && path.len() >= 2 {
                        let stretch = level(path[0], path[1]);
                        if stretch > cut {
                            path[0] = path[0] + (path[1] - path[0]) * (cut / stretch);
                            break;
                        }
                        cut -= stretch;
                        path.remove(0);
                    }
                }
                for sheet in &wings {
                    out.extend(sweeps::swept(
                        "Flashing",
                        sheet,
                        &path,
                        &how(closed),
                        &metal,
                    ));
                }
            }
            // A curb along each break in its pitch, unless the covering
            // caps it as it does its ridges (`roofing::blocks`).
            if !(roof.ridge_caps && roof.covering.caps_ridges()) {
                self.break_flashing(out, &metal);
            }
        }
        if roof.fascia {
            self.rake_boards(out, plan, roof, &creases);
        }
        let peaks = self.gable_peaks(roof.fascia, roof.thickness);
        gable_accents::gable_accent_blocks(out, plan, roof, &peaks);
    }

    /// A metal flashing curb along each line where a slope's pitch
    /// changes (a mansard's top edge, a gambrel's knee): a wing lying on
    /// each band, seated on the roof's top, in `look`.
    fn break_flashing(&self, out: &mut Vec<Block>, look: &Look) {
        let breaks: Vec<f32> = self.profile.breaks().collect();
        let on_break = |t: f32| breaks.iter().any(|&b| (t - b).abs() < 1e-4);
        let middle = |c: &[(Vec2, f32); 3]| (c[0].1 + c[1].1 + c[2].1) / 3.0;
        let same = |a: Vec2, b: Vec2| a.distance(b) < 0.01;
        // Each stretch of a break, with the triangles under and over it.
        let mut stretches: Vec<(Vec3, Vec3, usize, usize)> = Vec::new();
        for (i, (corners, _)) in self.faces.iter().enumerate() {
            if is_upright(corners) {
                continue;
            }
            for k in 0..3 {
                let (a, b) = (corners[k], corners[(k + 1) % 3]);
                if !(on_break(a.1) && on_break(b.1)) || same(a.0, b.0) || middle(corners) > a.1 {
                    continue;
                }
                let over = self.faces.iter().position(|(others, _)| {
                    !is_upright(others)
                        && middle(others) > a.1
                        && (0..3).any(|m| {
                            let (c, d) = (others[m].0, others[(m + 1) % 3].0);
                            (same(a.0, c) && same(b.0, d)) || (same(a.0, d) && same(b.0, c))
                        })
                });
                if let Some(over) = over {
                    stretches.push((self.on_top(a), self.on_top(b), i, over));
                }
            }
        }
        let lines: Vec<(Vec3, Vec3)> = stretches.iter().map(|s| (s.0, s.1)).collect();
        for (points, closed) in sweeps::runs(&lines) {
            if points.len() < 2 {
                continue;
            }
            let (a, b) = (points[0], points[1]);
            let Some(&(_, _, under, over)) = stretches.iter().find(|s| {
                (s.0.distance(a) < 0.01 && s.1.distance(b) < 0.01)
                    || (s.0.distance(b) < 0.01 && s.1.distance(a) < 0.01)
            }) else {
                continue;
            };
            let (down, up) = (self.fall(under, a, b).atan(), self.fall(over, a, b).atan());
            // The profile's +X is the path's right: which way is the band
            // below?
            let right = (b - a).normalize_or_zero().cross(Vec3::Y);
            let centre = self.faces[under].0.iter().map(|c| c.0).sum::<Vec2>() / 3.0;
            let mid = (a + b) / 2.0;
            let below = Vec3::new(centre.x - mid.x, 0.0, centre.y - mid.z);
            let side = if right.dot(below) > 0.0 { 1.0 } else { -1.0 };
            let (w, t) = (CURB.0 as f64, CURB.1 as f64);
            let (xo, yo) = (side * w * down.cos(), -w * down.sin());
            let (xi, yi) = (-side * w * up.cos(), w * up.sin());
            let mut sheet: Vec<DVec2> = [
                (0.0, 0.0),
                (xo, yo),
                (xo, yo + t),
                (0.0, t),
                (xi, yi + t),
                (xi, yi),
            ]
            .map(|(x, y)| DVec2::new(x, y))
            .to_vec();
            let area: f64 = (0..sheet.len())
                .map(|k| sheet[k].perp_dot(sheet[(k + 1) % sheet.len()]))
                .sum();
            if area < 0.0 {
                sheet.reverse();
            }
            // A hair over the roof's top, its own top clear of the hip
            // caps' it meets at the corners (`CAP_STEP`).
            let path: Vec<Vec3> = points.iter().map(|p| *p + Vec3::Y * 0.002).collect();
            let how = Sweep {
                closed,
                ..sweeps::open()
            };
            out.extend(sweeps::swept("Flashing", &sheet, &path, &how, look));
        }
    }

    /// A board up each gable's edge and down the other side, in from the
    /// eaves' edge at each foot: the fascia's profile hung from the
    /// roof's top, out over the gable.
    fn rake_boards(&self, out: &mut Vec<Block>, plan: &Plan, roof: &Roof, creases: &[Crease]) {
        let n = self.outer.len();
        let trim = super::roof_trim::rake_look(plan, roof);
        let fascia = sweeps::profile_of(Moulding::Fascia);
        let raked = |edge: usize| creases.iter().any(|c| c.kind == Kind::Rake(edge));
        // A chimney's stack against a gable wall: the board stops at its
        // sides (`roof_keep_out.rs`).
        let keep_out = super::roof_keep_out::keep_outs(plan);
        for edge in (0..n).filter(|&i| raked(i)) {
            let start = self.outer[edge];
            let d = (self.outer[(edge + 1) % n] - start).normalize_or_zero();
            // Its corners along the edge, in order.
            let mut points: Vec<(Vec2, f32)> = creases
                .iter()
                .filter(|c| c.kind == Kind::Rake(edge))
                .flat_map(|c| c.ends)
                .collect();
            points.sort_by(|a, b| (a.0 - start).dot(d).total_cmp(&(b.0 - start).dot(d)));
            points.dedup_by(|a, b| a.0.distance(b.0) < 0.01);
            if points.len() < 2 {
                continue;
            }
            // On down the eaves' end to their edge (as far out as the eave
            // reaches, at its speed, so a saltbox's long back slope is
            // followed to its gutter), where an eave meets it
            // (a gable standing on the walls, not one on a Dutch gable's
            // hips), cut there upright to butt against the back of the
            // eave's fascia (which runs on past it, `roof_edges`).
            let o = self.overhang;
            let (mut start_cut, mut end_cut) = (None, None);
            if o > 0.01 && self.ends[edge] {
                let before = (edge + n - 1) % n;
                if !self.ends[before] {
                    let reach = o * self.speeds[before];
                    points.insert(0, (points[0].0 - self.normal(before) * reach, -o));
                    start_cut = Some(self.normal(before));
                }
                let after = (edge + 1) % n;
                if !self.ends[after] {
                    let last = points[points.len() - 1].0;
                    let reach = o * self.speeds[after];
                    points.push((last - self.normal(after) * reach, -o));
                    end_cut = Some(self.normal(after));
                }
            }
            let mut path: Vec<Vec3> = points.into_iter().map(|p| self.on_top(p)).collect();
            // Where it's cut against an eave's fascia, a hair of it runs on
            // level first, so its foot is cut level at the fascia's foot
            // as well as upright against its back, as a carpenter cuts it,
            // instead of hanging below the fascia in a point (as far as
            // its depth over the cosine of a steep foot, a gambrel's).
            if start_cut.is_some() {
                path.insert(0, level_foot(path[0], path[1]));
            }
            if end_cut.is_some() {
                let last = path.len() - 1;
                path.push(level_foot(path[last], path[last - 1]));
            }
            let last = path.len() - 1;
            let flat = |cut: Option<Vec2>, square: Vec3| {
                cut.map_or(square, |c| Vec3::new(c.x, 0.0, c.y)).as_dvec3()
            };
            // Where it would run through a stack, in pieces, each cut
            // plumb inside the stack's side (found along the board's
            // middle, out from the edge).
            let outward = -self.normal(edge) * RAKE_MIDDLE;
            let middle: Vec<Vec2> = path.iter().map(|p| Vec2::new(p.x, p.z) + outward).collect();
            let pieces = super::roof_keep_out::split(&middle, false, &keep_out);
            for (points, stops) in pieces {
                let piece: Vec<Vec3> = points.iter().map(|&p| lifted(&path, p - outward)).collect();
                let first = piece.first().is_some_and(|p| p.distance(path[0]) < 1e-4);
                let final_ = piece.last().is_some_and(|p| p.distance(path[last]) < 1e-4);
                let k = piece.len() - 1;
                let plumb = |way: Vec3| Vec3::new(way.x, 0.0, way.z).as_dvec3();
                let ends = [
                    if stops[0] {
                        plumb(piece[1] - piece[0])
                    } else if first {
                        flat(start_cut, piece[1] - piece[0])
                    } else {
                        (piece[1] - piece[0]).as_dvec3()
                    },
                    if stops[1] {
                        plumb(piece[k] - piece[k - 1])
                    } else if final_ {
                        flat(end_cut, piece[k] - piece[k - 1])
                    } else {
                        (piece[k] - piece[k - 1]).as_dvec3()
                    },
                ];
                // Along the edge as the outline goes, outward is the
                // path's left (as along the eaves).
                let how = Sweep {
                    flip: true,
                    ends: Some(ends),
                    ..sweeps::open()
                };
                out.extend(sweeps::swept("Rake", &fascia, &piece, &how, &trim));
            }
        }
    }
}

/// A point a hair on from `foot` (a sloping board's foot) away from
/// `from` (up the slope from it), level: a sweep's last stretch to it is
/// level, so the board's foot is cut level at its full depth under
/// `foot` where it bends from the slope (`roof_creases.rs` rake boards,
/// `roofs.rs` a shed's).
pub(super) fn level_foot(foot: Vec3, from: Vec3) -> Vec3 {
    let away = Vec3::new(foot.x - from.x, 0.0, foot.z - from.z).normalize_or_zero();
    foot + away * LEVEL_FOOT
}

/// How far a board's level foot runs on past its cut.
const LEVEL_FOOT: f32 = 0.002;

/// How far out from the gable's edge a rake board's middle is, where
/// it's found whether it runs into a chimney's stack.
const RAKE_MIDDLE: f32 = 0.08;

/// The point of the board's `path` over `p` on the plan (on one of its
/// stretches, or nearest one).
fn lifted(path: &[Vec3], p: Vec2) -> Vec3 {
    let flat = |v: Vec3| Vec2::new(v.x, v.z);
    path.windows(2)
        .map(|w| {
            let (a, b) = (flat(w[0]), flat(w[1]));
            let d = b - a;
            let t = if d.length_squared() < 1e-12 {
                0.0
            } else {
                ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0)
            };
            (a.lerp(b, t).distance(p), w[0].lerp(w[1], t))
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map_or(path[0], |(_, at)| at)
}

impl Creases<'_> {
    /// Every crease on the roof's top: its ends and what it is (for
    /// `roof_faces.rs`).
    pub(super) fn lines(&self) -> Vec<(Vec3, Vec3, Kind)> {
        self.creases()
            .into_iter()
            .map(|c| (self.on_top(c.ends[0]), self.on_top(c.ends[1]), c.kind))
            .collect()
    }

    /// The peak of each gable, for the ornaments there
    /// (`gable_accents.rs`): where its rake boards (or, with `fascia`
    /// off, the roof slab `thickness` thick) meet over the ridge, on the
    /// underside, in the gable's edge plane.
    pub(super) fn gable_peaks(&self, fascia: bool, thickness: f32) -> Vec<gable_accents::Peak> {
        let n = self.outer.len();
        let creases = self.creases();
        (0..n)
            .filter_map(|edge| {
                let start = self.outer[edge];
                let along = (self.outer[(edge + 1) % n] - start).normalize_or_zero();
                let points: Vec<(Vec2, f32)> = creases
                    .iter()
                    .filter(|c| c.kind == Kind::Rake(edge))
                    .flat_map(|c| c.ends)
                    .collect();
                let peak = points.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1))?;
                // The pitch of the rake up to the peak.
                let pitch = creases
                    .iter()
                    .filter(|c| c.kind == Kind::Rake(edge))
                    .find(|c| c.ends.iter().any(|e| e.0.distance(peak.0) < 0.01))
                    .map(|c| {
                        let (a, b) = (self.on_top(c.ends[0]), self.on_top(c.ends[1]));
                        let run = Vec2::new(b.x - a.x, b.z - a.z).length();
                        (b.y - a.y).abs().atan2(run.max(1e-6))
                    })
                    .unwrap_or_else(|| self.profile.rise_at(peak.1).atan());
                let reach = |p: &(Vec2, f32)| (p.0 - start).dot(along);
                let (low, high) = points.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
                    (lo.min(reach(p)), hi.max(reach(p)))
                });
                let width = high - low;
                if width < 0.5 || peak.1 < 0.05 {
                    return None;
                }
                let top = self.on_top(peak);
                let apex = Vec3::new(
                    top.x,
                    gable_accents::under_rake(top.y, pitch, fascia, thickness),
                    top.z,
                );
                Some(gable_accents::Peak {
                    apex,
                    along,
                    width,
                    pitch,
                })
            })
            .collect()
    }
}

/// How flashing looks (`roof_trim::flashing_look`).
pub(super) fn flashing_look(roof: &Roof) -> Look {
    super::roof_trim::flashing_look(roof)
}
