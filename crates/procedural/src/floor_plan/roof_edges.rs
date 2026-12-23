//! A roof's edges (world building, the sweep's trims): a fascia board
//! along its eaves over the slope's cut edge, a half-round gutter hung
//! on the fascia, and downspouts from the gutters down the walls to the
//! ground. Each is a profile swept along the eaves (`sweeps.rs`), mitred
//! round the corners: one piece round a hip roof, one along each run of
//! eaves between a gable roof's ends. A flat roof gets a fascia round its
//! edge.

use axcenity_mesh_edit::profile::{Moulding, Sweep};

use super::roofs::{Roof, velocity};
use super::*;

/// Units: how thick the fascia board is, where a gutter hangs on it.
const FASCIA: f32 = 0.15;
/// Units: how far below the fascia's top a gutter's rim is.
const GUTTER_DROP: f32 = 0.1;
/// Units across and down: a gutter (`Moulding::Gutter`).
const GUTTER: (f32, f32) = (0.6, 0.3);
/// Units a downspout stands off the wall's face.
const OFF_WALL: f32 = 0.2;
/// Units past the corner of the walls that a downspout comes down.
const SPOUT_IN: f32 = 0.5;

/// A gable or hip roof's eaves: the corners of its slopes' foot at the
/// walls' outer faces (`outer`), which edges are gable `ends` (no
/// eaves), how far the eaves reach past the walls, and the height of the
/// roof's top at the eaves' edge.
pub(super) struct Eaves<'a> {
    pub outer: &'a [Vec2],
    pub ends: &'a [bool],
    pub overhang: f32,
    pub top: f32,
}

impl Eaves<'_> {
    /// The eaves' edge as runs of corners on the plan: one closed loop
    /// round a hip roof, else one run along each stretch of eaves between
    /// gable ends, each with whether it's closed, and for each of its
    /// corners the outward direction of the wall face under it.
    fn runs(&self) -> Vec<(Vec<Vec2>, bool)> {
        let (outer, ends, o) = (self.outer, self.ends, self.overhang);
        let n = outer.len();
        if n < 3 || ends.len() != n {
            return Vec::new();
        }
        // Inward normal of edge `i`.
        let normal = |i: usize| (outer[(i + 1) % n] - outer[i]).normalize_or_zero().perp();
        // Where the eaves of edges `i` and `i + 1` meet, out past corner
        // `i + 1`.
        let corner = |i: usize| {
            let next = (i + 1) % n;
            outer[next] - velocity((normal(i), 1.0), (normal(next), 1.0)) * o
        };
        let Some(first_end) = (0..n).find(|&i| ends[i]) else {
            // Round a hip roof: each corner where two eaves meet.
            let loop_: Vec<Vec2> = (0..n).map(|i| corner((i + n - 1) % n)).collect();
            return vec![(loop_, true)];
        };
        let mut runs = Vec::new();
        let mut run: Vec<Vec2> = Vec::new();
        for k in 1..=n {
            let i = (first_end + k) % n;
            if ends[i] {
                if run.len() >= 2 {
                    runs.push((std::mem::take(&mut run), false));
                }
                run.clear();
                continue;
            }
            if run.is_empty() {
                run.push(outer[i] - normal(i) * o);
            }
            let next = (i + 1) % n;
            run.push(if ends[next] {
                outer[next] - normal(i) * o
            } else {
                corner(i)
            });
        }
        runs
    }

    /// The fascia, gutters and downspouts `roof` asks for, in `out`.
    pub fn blocks(&self, out: &mut Vec<Block>, plan: &Plan, roof: &Roof) {
        if self.overhang <= 0.01 || !(roof.fascia || roof.gutters) {
            return;
        }
        let trim = part(Material::SmoothPlastic, plan.settings.trim_color, 0.0);
        let metal = part(Material::Metal, plan.settings.trim_color, 0.0);
        let fascia = sweeps::profile_of(Moulding::Fascia);
        let gutter = sweeps::profile_of(Moulding::Gutter);
        let spout = sweeps::profile_of(Moulding::HandrailRound);
        let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        for (points, closed) in self.runs() {
            // Round the outline as it goes (anticlockwise on the plan),
            // outward is the path's left: the profiles, drawn at its
            // right, are mirrored.
            let how = Sweep {
                closed,
                flip: true,
                ..sweeps::open()
            };
            if roof.fascia {
                let path: Vec<Vec3> = points.iter().map(|&p| lift(p, self.top)).collect();
                out.extend(sweeps::swept("Fascia", &fascia, &path, &how, &trim));
            }
            if !roof.gutters {
                continue;
            }
            // On the fascia's face, its rim a little under the fascia's
            // top.
            let on_fascia = offset(&points, closed, FASCIA);
            let rim = self.top - GUTTER_DROP;
            let path: Vec<Vec3> = on_fascia.iter().map(|&p| lift(p, rim)).collect();
            out.extend(sweeps::swept("Gutter", &gutter, &path, &how, &metal));
            // Past the walls' corner: the eaves reach on past it by the
            // overhang, the gutter by the fascia too.
            let inside = self.overhang + FASCIA + SPOUT_IN;
            for (at, out_dir) in spout_spots(&on_fascia, closed, inside) {
                // Under the gutter's middle, out of its bottom, bent back
                // to the wall, down it and kicked out at the foot.
                let middle = at + out_dir * (GUTTER.0 / 2.0);
                let wall = at - out_dir * (FASCIA + self.overhang - OFF_WALL);
                let bottom = rim - GUTTER.1;
                let back = middle.distance(wall);
                let foot = plan.ground + 0.3;
                if bottom - 0.3 - back < foot + 1.0 {
                    continue;
                }
                let path = [
                    lift(middle, bottom + 0.05),
                    lift(middle, bottom - 0.3),
                    lift(wall, bottom - 0.3 - back),
                    lift(wall, foot + 0.4),
                    lift(wall + out_dir * 0.5, foot),
                ];
                out.extend(sweeps::swept(
                    "Downspout",
                    &spout,
                    &path,
                    &sweeps::open(),
                    &metal,
                ));
            }
        }
    }
}

/// A flat roof's fascia: round its edge `over` (anticlockwise), its top
/// at `top`.
pub(super) fn flat_fascia(out: &mut Vec<Block>, plan: &Plan, over: &[Vec2], top: f32) {
    let trim = part(Material::SmoothPlastic, plan.settings.trim_color, 0.0);
    let path: Vec<Vec3> = over.iter().map(|p| Vec3::new(p.x, top, p.y)).collect();
    let how = Sweep {
        closed: true,
        flip: true,
        ..sweeps::open()
    };
    let fascia = sweeps::profile_of(Moulding::Fascia);
    out.extend(sweeps::swept("Fascia", &fascia, &path, &how, &trim));
}

/// `points` (anticlockwise, round to the start if `closed`) moved `by`
/// outward, to their right on the plan, corners where the moved
/// stretches meet.
fn offset(points: &[Vec2], closed: bool, by: f32) -> Vec<Vec2> {
    let n = points.len();
    let stretches = if closed { n } else { n - 1 };
    let normal = |i: usize| (points[(i + 1) % n] - points[i]).normalize_or_zero().perp();
    (0..n)
        .map(|k| {
            let before = if k == 0 && !closed {
                None
            } else {
                Some((k + n - 1) % n)
            };
            let after = (k < stretches).then_some(k);
            match (before, after) {
                (Some(a), Some(b)) => points[k] - velocity((normal(a), 1.0), (normal(b), 1.0)) * by,
                (Some(a), None) => points[k] - normal(a) * by,
                (None, Some(b)) => points[k] - normal(b) * by,
                (None, None) => points[k],
            }
        })
        .collect()
}

/// Where a run of gutter (on the fascia's face, `points`) has its
/// downspouts, with the outward way there: `inside` in from each end of
/// an open run, and past each outside corner of a closed one.
fn spout_spots(points: &[Vec2], closed: bool, inside: f32) -> Vec<(Vec2, Vec2)> {
    let n = points.len();
    let outward = |a: Vec2, b: Vec2| -(b - a).normalize_or_zero().perp();
    if !closed {
        if n < 2 {
            return Vec::new();
        }
        let (a, b) = (points[0], points[1]);
        let (y, z) = (points[n - 2], points[n - 1]);
        let first = a + (b - a).normalize_or_zero() * inside.min(a.distance(b) / 2.0);
        let last = z + (y - z).normalize_or_zero() * inside.min(y.distance(z) / 2.0);
        return vec![(first, outward(a, b)), (last, outward(y, z))];
    }
    (0..n)
        .filter_map(|k| {
            let (prev, here, next) = (points[(k + n - 1) % n], points[k], points[(k + 1) % n]);
            // Turning left going round anticlockwise: an outside corner.
            if (here - prev).perp_dot(next - here) <= 1e-4 {
                return None;
            }
            let along = (next - here).normalize_or_zero();
            let at = here + along * inside.min(here.distance(next) / 2.0);
            Some((at, outward(here, next)))
        })
        .collect()
}
