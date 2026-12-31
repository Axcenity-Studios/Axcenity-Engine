//! A saloon's seats, shaped as a regional train's are: each seat its own
//! padded cushion and reclined back with a shaped headrest and wings, a
//! pale shell over the back's lower part, a frame and legs under the
//! cushion, arm rests at the aisle and between the two seats of a pair,
//! and a grab handle on the back's aisle corner. Every padded part is a
//! rounded box (its edges and corners round, not chamfered), so seats
//! read as upholstered.
//!
//! A car draws one model of a seat many times (see `train.rs`), each seat
//! its own MeshPart, so the renderer draws them together and picks each
//! one's detail by how near it is: [`Detail::Fine`] within about 5 m,
//! then [`Detail::Coarse`] and [`Detail::Plain`]. Faces that lie inside
//! another part of the seat (a cushion's underside, a headrest's back in
//! the seat's back) aren't drawn at all.

use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use crate::street_kit::{m, shapes};

/// How far back a seat's back leans, degrees.
const RECLINE: f64 = 10.0;
/// A back's length up its lean, from the cushion's top, metres.
const BACK: f64 = 0.8;
/// The cushion's top over the floor, metres.
const CUSHION_TOP: f64 = 0.45;

/// How finely a seat is drawn: near (within about 5 m), further, and far.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Detail {
    Fine,
    Coarse,
    Plain,
}

impl Detail {
    /// Steps round an edge rounded over `radius` metres: none is square.
    /// Near, the big padded parts take two and the smaller ones one; a
    /// little further, only the big ones are round.
    fn round(self, radius: f64) -> usize {
        match self {
            Detail::Fine if radius >= 0.04 => 2,
            Detail::Fine if radius >= 0.012 => 1,
            Detail::Coarse if radius >= 0.04 => 1,
            _ => 0,
        }
    }

    /// Sides round a tube.
    fn sides(self) -> usize {
        match self {
            Detail::Fine => 8,
            Detail::Coarse => 6,
            Detail::Plain => 4,
        }
    }
}

/// Which seat of a pair: the one by the aisle (which has the arm rests,
/// the legs and the grab handle) or the one by the window (held to the
/// wall).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Which {
    Aisle,
    Window,
}

/// Where one seat of a car stands: its back's foot `back` metres along
/// the car, facing `facing` (+1 toward the car's front), on the car's
/// `side` (+1 its +Z), and which of its pair it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub back: f64,
    pub facing: f64,
    pub side: f64,
    pub which: Which,
}

/// A face of a rounded box: along which of its axes (0 to 2), and which
/// way (-1 or +1).
type Face = (usize, f64);

/// What a row of seats is drawn with: the padded parts (in moquette), the
/// shells on their backs, their frames and legs, their arm rests, and the
/// grab handles.
#[derive(Default)]
pub(super) struct Seats {
    pub padded: Body,
    pub shells: Body,
    pub frames: Body,
    pub arms: Body,
    pub handles: Body,
}

impl Seats {
    /// A pair of seats across the car from `z0` to `z1` (metres, `z0` the
    /// aisle side when `aisle` is `z0`), their backs' feet at `back` along
    /// the car, facing `facing` (+1 toward the car's front), on a floor
    /// `floor` up, the window side's frame reaching `wall` out; drawn in
    /// `detail`, and only the seat `only` names, if any.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pair(
        &mut self,
        back: f64,
        facing: f64,
        (z0, z1): (f64, f64),
        aisle: f64,
        floor: f64,
        wall: f64,
        detail: Detail,
        only: Option<Which>,
    ) {
        let wants = |which: Which| only.is_none_or(|only| only == which);
        let rounded = |body: &mut Body,
                       center: DVec3,
                       axes: [DVec3; 3],
                       half: [f64; 3],
                       radius: f64,
                       hidden: &[Face]| {
            rounded_box(
                body,
                center,
                axes,
                half,
                radius,
                detail.round(radius),
                hidden,
            );
        };
        let f = facing;
        let (s, c) = RECLINE.to_radians().sin_cos();
        // The back's own axes: forward (toward whoever sits), up its
        // lean, across.
        let forward = DVec3::new(f * c, s, 0.0);
        let up = DVec3::new(-f * s, c, 0.0);
        let across = DVec3::Z * f;
        let gap = 0.02;
        let width = (z1 - z0 - gap) / 2.0;
        let out = if aisle == z0 { 1.0 } else { -1.0 };
        for k in 0..2 {
            let zc = z0 + width / 2.0 + k as f64 * (width + gap);
            let which = if (zc - aisle).abs() < (z1 - z0) / 2.0 {
                Which::Aisle
            } else {
                Which::Window
            };
            if !wants(which) {
                continue;
            }
            // Its sides in Z that are never seen: the one against the
            // other seat of the pair, and the window seat's against the
            // wall. `sides(across)` gives them as faces of a box whose
            // third axis is `across` times +Z.
            let inner = ((z0 + z1) / 2.0 - zc).signum();
            let sides = |across: f64, mut faces: Vec<Face>| {
                faces.push((2, inner * across));
                if which == Which::Window {
                    faces.push((2, -inner * across));
                }
                faces
            };
            // The cushion, its front rolled.
            rounded(
                &mut self.padded,
                DVec3::new(back + f * 0.29, floor + CUSHION_TOP - 0.065, zc),
                [DVec3::X, DVec3::Y, DVec3::Z],
                [0.235, 0.065, width / 2.0],
                0.045,
                // Its underside, over the frame.
                &sides(1.0, vec![(1, -1.0)]),
            );
            // The back, from the cushion's rear edge up its lean.
            let foot = DVec3::new(back, floor + CUSHION_TOP, zc);
            let middle = foot + up * (BACK / 2.0);
            rounded(
                &mut self.padded,
                middle,
                [forward, up, across],
                [0.055, BACK / 2.0, width / 2.0 - 0.005],
                0.045,
                // Its foot, on the cushion's back edge.
                &sides(f, vec![(1, -1.0)]),
            );
            // Its headrest, a little proud, and a wing each side of it.
            let head = foot + up * (BACK - 0.13) + forward * 0.02;
            rounded(
                &mut self.padded,
                head,
                [forward, up, across],
                [0.06, 0.12, width / 2.0 - 0.04],
                0.05,
                // Its back, in the seat's back.
                &sides(f, vec![(0, -1.0)]),
            );
            for side in [-1.0, 1.0] {
                rounded(
                    &mut self.padded,
                    head + forward * 0.035 + DVec3::Z * (side * (width / 2.0 - 0.035)),
                    [forward, up, across],
                    [0.055, 0.11, 0.035],
                    0.03,
                    // Its back, in the seat's back, and its side in the
                    // headrest (across runs along +Z times `f`).
                    &[(0, -1.0), (2, -side * f)],
                );
            }
            // The shell over the back's lower part, the moquette showing
            // over its top as on a real seat.
            rounded(
                &mut self.shells,
                middle - forward * 0.058 - up * 0.08,
                [forward, up, across],
                [0.014, BACK / 2.0 - 0.1, width / 2.0 + 0.002],
                0.012,
                // Its front, against the back.
                &[(0, 1.0)],
            );
            // Its frame under the cushion.
            shapes::add(
                &mut self.frames,
                shapes::mbox(
                    [
                        (back + f * 0.08).min(back + f * 0.48),
                        floor + 0.27,
                        zc - width / 2.0 + 0.03,
                    ],
                    [
                        (back + f * 0.08).max(back + f * 0.48),
                        floor + CUSHION_TOP - 0.125,
                        zc + width / 2.0 - 0.03,
                    ],
                    0.01,
                    false,
                ),
            );
        }
        // A bracket to the wall on the window side.
        if wants(Which::Window) {
            let window = if aisle == z0 { z1 } else { z0 };
            let (wa, wb) = (window, window.signum() * wall);
            shapes::add(
                &mut self.frames,
                shapes::mbox(
                    [back + f * 0.2 - 0.04, floor + 0.27, wa.min(wb)],
                    [back + f * 0.2 + 0.04, floor + 0.33, wa.max(wb)],
                    0.005,
                    false,
                ),
            );
        }
        if !wants(Which::Aisle) {
            return;
        }
        // Legs at the aisle.
        let aisle_leg = aisle + out * 0.06;
        for x in [back + f * 0.12, back + f * 0.44] {
            tube(
                &mut self.frames,
                [x, floor, aisle_leg],
                [x, floor + 0.3, aisle_leg],
                0.02,
                detail.sides(),
            );
        }
        // Arm rests: at the aisle, and between the two seats.
        for z in [aisle + out * 0.03, (z0 + z1) / 2.0] {
            rounded(
                &mut self.arms,
                DVec3::new(back + f * 0.27, floor + 0.65, z),
                [DVec3::X, DVec3::Y, DVec3::Z],
                [0.19, 0.025, 0.025],
                0.02,
                &[],
            );
            rounded(
                &mut self.arms,
                DVec3::new(back + f * 0.1, floor + 0.55, z),
                [DVec3::X, DVec3::Y, DVec3::Z],
                [0.03, 0.08, 0.02],
                0.01,
                // Its top, in the rest.
                &[(1, 1.0)],
            );
        }
        // The grab handle over the back's aisle corner.
        let top = DVec3::new(back, floor + CUSHION_TOP, aisle) + up * BACK;
        let at = |down: f64, along: f64| {
            let p = top + DVec3::Y * down + DVec3::Z * (out * along) - forward * 0.03;
            DVec3::new(m(p.x), m(p.y), m(p.z))
        };
        shapes::add(
            &mut self.handles,
            shapes::tube(
                &[
                    at(-0.02, 0.04),
                    at(0.035, 0.055),
                    at(0.035, 0.15),
                    at(-0.02, 0.165),
                ],
                m(0.01),
                detail.sides(),
            ),
        );
    }
}

/// A tube from `a` to `b` (metres) of `radius`, `sides` round.
fn tube(body: &mut Body, a: [f64; 3], b: [f64; 3], radius: f64, sides: usize) {
    let p = |v: [f64; 3]| DVec3::new(m(v[0]), m(v[1]), m(v[2]));
    shapes::add(body, shapes::tube(&[p(a), p(b)], m(radius), sides));
}

/// A box at `center` (metres) with `axes` and `half` its size along each,
/// its edges and corners rounded over `radius`, added to `body` in units.
/// Its texture runs across each face, four units a repeat, as
/// [`shapes`]'s boxes do. `round` steps go round each edge (none: a plain
/// box), and the faces `hidden` names are left out (each with its half of
/// the edges round it): faces that lie inside another part, so never seen.
fn rounded_box(
    body: &mut Body,
    center: DVec3,
    axes: [DVec3; 3],
    half: [f64; 3],
    radius: f64,
    round: usize,
    hidden: &[Face],
) {
    let r = if round == 0 {
        0.0
    } else {
        radius.min(half.iter().copied().fold(f64::MAX, f64::min) * 0.95)
    };
    let inner = half.map(|h| h - r);
    // Along each axis: a few steps round each edge, then straight across.
    let steps = |h: f64, i: f64| -> Vec<f64> {
        if round == 0 {
            return vec![-h, h];
        }
        let mut v: Vec<f64> = (0..=round)
            .map(|k| -h + (h - i) * k as f64 / round as f64)
            .collect();
        v.push(i);
        v.extend((1..=round).map(|k| i + (h - i) * k as f64 / round as f64));
        v
    };
    for axis in 0..3 {
        for sign in [-1.0, 1.0] {
            if hidden.contains(&(axis, sign)) {
                continue;
            }
            let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
            let (us, vs) = (steps(half[i], inner[i]), steps(half[j], inner[j]));
            let start = body.positions.len() as u32;
            for &u in &us {
                for &v in &vs {
                    let mut q = [0.0; 3];
                    q[axis] = sign * half[axis];
                    q[i] = u;
                    q[j] = v;
                    let core = [0, 1, 2].map(|k| q[k].clamp(-inner[k], inner[k]));
                    let d = DVec3::from(q) - DVec3::from(core);
                    let n = d.normalize_or(DVec3::from({
                        let mut e = [0.0; 3];
                        e[axis] = sign;
                        e
                    }));
                    let local = DVec3::from(core) + n * r;
                    let world = center + axes[0] * local.x + axes[1] * local.y + axes[2] * local.z;
                    let normal = (axes[0] * n.x + axes[1] * n.y + axes[2] * n.z).normalize();
                    let p = world / 0.35;
                    body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
                    body.normals
                        .push([normal.x as f32, normal.y as f32, normal.z as f32]);
                    body.uvs.push([(m(u) / 4.0) as f32, (m(v) / 4.0) as f32]);
                }
            }
            let w = vs.len() as u32;
            for a in 0..us.len() as u32 - 1 {
                for b in 0..w - 1 {
                    let (p0, p1, p2, p3) = (
                        start + a * w + b,
                        start + (a + 1) * w + b,
                        start + (a + 1) * w + b + 1,
                        start + a * w + b + 1,
                    );
                    let at = |k: u32| DVec3::from(body.positions[k as usize].map(f64::from));
                    let n = DVec3::from(body.normals[p0 as usize].map(f64::from))
                        + DVec3::from(body.normals[p2 as usize].map(f64::from));
                    let face = (at(p1) - at(p0)).cross(at(p2) - at(p0));
                    if face.dot(n) >= 0.0 {
                        body.indices.extend([p0, p1, p2, p0, p2, p3]);
                    } else {
                        body.indices.extend([p0, p2, p1, p0, p3, p2]);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rounded_box_keeps_its_size_and_faces_out() {
        let mut body = Body::default();
        rounded_box(
            &mut body,
            DVec3::new(1.0, 2.0, 3.0),
            [DVec3::X, DVec3::Y, DVec3::Z],
            [0.2, 0.1, 0.3],
            0.05,
            3,
            &[],
        );
        let metres: Vec<DVec3> = body
            .positions
            .iter()
            .map(|p| DVec3::from(p.map(f64::from)) * 0.35)
            .collect();
        let (lo, hi) = metres.iter().fold(
            (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN)),
            |(l, h), p| (l.min(*p), h.max(*p)),
        );
        assert!((hi - lo - DVec3::new(0.4, 0.2, 0.6)).abs().max_element() < 1e-6);
        // Every normal points away from the middle.
        let middle = DVec3::new(1.0, 2.0, 3.0);
        for (p, n) in metres.iter().zip(&body.normals) {
            assert!((*p - middle).dot(DVec3::from(n.map(f64::from))) > 0.0);
        }
        // Its corners are round: no corner of the outer box is reached.
        assert!(metres.iter().all(|p| (*p - hi).length() > 0.01));
    }
}
