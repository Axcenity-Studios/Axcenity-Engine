//! A metro saloon's seats, built from photographs of a big American
//! metro's newest cars: each pair across the car is one moulded piece in
//! plain cloth, a thin cushion flowing round a soft crease into the back,
//! its front rolled down, each seat's back flat-topped with rounded
//! corners, sloping in at the moulding's outer ends, a narrow shallow seam
//! between the two. The pair sits on a
//! dark pan held to the wall by a plate and brackets, so the floor under
//! it stays open. A slim stainless trim runs up the back's aisle side and
//! round under the cushion's front to the wall; the grab pole at the
//! back's aisle corner bends at its foot into the frame under the pan,
//! and a handle along the backs' top bends down at the aisle end into
//! the trim. Benches along the walls of the end bays are the same
//! moulding along the wall.

use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::FLOOR;
use super::inside::{AISLE_EDGE, RAIL_AT, RAIL_LINE, WALL, wall_at};
use super::steel::{POLE, Steel, TRIM, TUBE};
use crate::street_kit::shapes;

/// Seat rows' pitch: from one row's back to the next's, the 32 inches
/// of a roomy metro row, which leaves a tall rider's knees (see
/// [`KNEE`]) a hand clear of the back in front.
pub(super) const PITCH: f64 = 0.81;
/// A tall rider sitting (a 95th percentile man): from the seat back to
/// the front of the knee, and the knee's height over the floor.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) const KNEE: (f64, f64) = (0.66, 0.6);
/// How much room a row's back needs behind its crease: the back's lean,
/// its pole and the pan's edge.
const BEHIND: f64 = 0.22;
/// The cushion's front top over the floor, its depth and thickness; how
/// far it falls toward the back (per metre), and how far its front rolls
/// down.
const CUSHION: f64 = 0.45;
const DEEP: f64 = 0.46;
const THICK: f64 = 0.07;
const TILT: f64 = 0.05;
const ROLL: f64 = 0.045;
/// The bend of the crease where cushion meets back.
const CREASE: f64 = 0.07;
/// The back's top over the cushion's front, its thickness and lean.
const BACK: f64 = 0.58;
const BACK_THICK: f64 = 0.05;
const RECLINE: f64 = 10.0;
/// At the moulding's ends each back slopes in over this much, down to
/// this height over the cushion. Between two seats the backs keep their
/// height, only their top corners rounded over `CORNER` (down by as
/// much), and a narrow shallow seam (`SEAM` deep, `SEAM_WIDE` either
/// side) runs down the moulding's face. Each back is dished across.
const TAPER: f64 = 0.07;
const RIM: f64 = 0.1;
const CORNER: f64 = 0.035;
const SEAM: f64 = 0.007;
const SEAM_WIDE: f64 = 0.011;
const DISH: f64 = 0.018;
/// The crease's height (its middle surface) over the cushion's front.
const CREASE_AT: f64 = -THICK / 2.0 - TILT * DEEP;
/// The pan's top under the cushion, and its thickness.
const PAN_TOP: f64 = CREASE_AT - THICK / 2.0 - 0.004;
const PAN: f64 = 0.012;
/// Where the poles stand across the car: just out in the aisle from the
/// seats' trimmed edges, under the rails overhead.
pub(super) const POLE_LINE: f64 = AISLE_EDGE - POLE - 0.025;
/// Steps round each rounded end of the moulding's section.
const CAP: usize = 5;

/// A padded piece, kept to check that no bar runs through it: an
/// oriented box (its middle, axes and half sizes), metres.
#[derive(Clone, Copy)]
#[cfg_attr(not(test), allow(dead_code))]
pub(super) struct Solid {
    pub centre: DVec3,
    pub axes: [DVec3; 3],
    pub half: [f64; 3],
}

impl Solid {
    /// How far `p` is outside the box (negative inside).
    #[cfg(test)]
    pub(super) fn distance(&self, p: DVec3) -> f64 {
        let d = p - self.centre;
        let mut outside = 0.0;
        let mut inside = f64::MIN;
        for (axis, half) in self.axes.iter().zip(self.half) {
            let q = d.dot(*axis).abs() - half;
            outside += q.max(0.0).powi(2);
            inside = inside.max(q);
        }
        if outside > 0.0 {
            outside.sqrt()
        } else {
            inside
        }
    }
}

/// What the seats are drawn with: the mouldings (in cloth), the pans,
/// plates and brackets under them, and the steel; the padded pieces kept
/// as boxes, and each pair's middle.
#[derive(Default)]
#[cfg_attr(not(test), allow(dead_code))]
pub(super) struct Seating {
    pub padded: Body,
    pub frames: Body,
    pub steel: Steel,
    pub solids: Vec<Solid>,
    pub pairs: Vec<DVec3>,
    /// Each place: the middle of its crease and which way it faces.
    pub places: Vec<(DVec3, DVec3)>,
}

/// A row of seats moulded as one: the crease (where cushion meets back,
/// at the cushion front's height) runs from `start` along `across` for
/// `length`, `forward` level toward whoever sits.
struct Row {
    start: DVec3,
    forward: DVec3,
    across: DVec3,
    length: f64,
    seats: usize,
}

/// The smaller of `a` and `b`, rounded where they meet over `k`.
fn soft_min(a: f64, b: f64, k: f64) -> f64 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k / 4.0
}

/// How far forward the back's middle surface is at `h` over the
/// cushion's front (it leans back, so less than nothing).
fn back_d(h: f64) -> f64 {
    -(h - CREASE_AT) * RECLINE.to_radians().tan()
}

impl Row {
    fn width(&self) -> f64 {
        self.length / self.seats as f64
    }

    /// A place on the row: `d` forward of the crease, `h` over the
    /// cushion's front, `u` along the row.
    fn at(&self, d: f64, h: f64, u: f64) -> DVec3 {
        self.start + self.forward * d + DVec3::Y * h + self.across * u
    }

    /// The back's top (its middle surface) over the cushion's front at
    /// `u` along the row: flat over each seat, sloping down at the
    /// moulding's ends, its corners only rounded between seats.
    fn back_top(&self, u: f64) -> f64 {
        let w = self.width();
        let k = ((u / w).floor().max(0.0) as usize).min(self.seats - 1);
        let (left, right) = (u - k as f64 * w, (k + 1) as f64 * w - u);
        let side = |e: f64, end: bool| {
            let e = e.max(0.0);
            if end {
                RIM + (BACK - RIM) * soft_min(e / TAPER, 1.0, 0.5)
            } else {
                // A quarter round over the corner.
                let t = (1.0 - e / CORNER).max(0.0);
                BACK - CORNER * (1.0 - (1.0 - t * t).sqrt())
            }
        };
        side(left, k == 0).min(side(right, k == self.seats - 1))
    }

    /// How deep the seam between two seats is at `u`.
    fn seam(&self, u: f64) -> f64 {
        let w = self.width();
        (1..self.seats)
            .map(|k| {
                let t = ((u - k as f64 * w) / SEAM_WIDE).abs();
                SEAM * (1.0 - t * t).max(0.0)
            })
            .fold(0.0, f64::max)
    }

    /// How far each seat's back is dished at `u`: most in its middle.
    fn dish(&self, u: f64) -> f64 {
        let x = (u / self.width()).fract() * 2.0 - 1.0;
        DISH * (1.0 - x * x)
    }

    /// Where along the row to cut it: close together where the backs
    /// slope, wider over each seat.
    fn cuts(&self) -> Vec<f64> {
        let w = self.width();
        let mut us = Vec::new();
        for k in 0..=self.seats {
            let edge = k as f64 * w;
            if k == 0 || k == self.seats {
                for j in -7..=7 {
                    us.push(edge + TAPER * 1.3 * j as f64 / 7.0);
                }
            } else {
                for d in [0.0, 0.004, 0.008, 0.012, 0.02, 0.03, 0.045] {
                    us.extend([edge - d, edge + d]);
                }
            }
        }
        let mut u = 0.0;
        while u < self.length {
            us.push(u);
            u += 0.06;
        }
        us.push(self.length);
        us.retain(|u| (0.0..=self.length).contains(u));
        us.sort_by(f64::total_cmp);
        us.dedup_by(|a, b| (*a - *b).abs() < 0.003);
        us
    }
}

/// The moulding's middle surface across the row at one place, from the
/// foot of its rolled front up to its back's top at `top`: points
/// (forward, up) and how thick it is at each.
fn profile(top: f64, dish: f64) -> Vec<(DVec2, f64)> {
    let mut points = Vec::new();
    let front = -THICK / 2.0;
    // The front rolled down a quarter turn.
    let roll = DVec2::new(DEEP, front - ROLL);
    for k in (0..=3).rev() {
        let a = std::f64::consts::FRAC_PI_2 * k as f64 / 3.0;
        points.push((roll + DVec2::new(a.sin(), a.cos()) * ROLL, THICK));
    }
    // The cushion, falling a little toward the back.
    for j in 1..=4 {
        let d = DEEP - (DEEP - CREASE) * j as f64 / 4.0;
        points.push((DVec2::new(d, front - TILT * (DEEP - d)), THICK));
    }
    // The crease, round into the back.
    let corner = DVec2::new(0.0, CREASE_AT);
    let up = DVec2::new(-RECLINE.to_radians().tan(), 1.0).normalize();
    let (p0, p2) = (points.last().unwrap().0, corner + up * CREASE);
    for j in 1..=5 {
        let t = j as f64 / 5.0;
        let p = p0 * (1.0 - t) * (1.0 - t) + corner * 2.0 * t * (1.0 - t) + p2 * t * t;
        points.push((p, THICK + (BACK_THICK - THICK) * t));
    }
    // The back, up to its top, dished away from whoever sits.
    let length = ((top - CREASE_AT) / up.y).max(CREASE + 0.03);
    for j in 1..=6 {
        let s = CREASE + (length - CREASE) * j as f64 / 6.0;
        let lift = ((s - CREASE) / 0.15).min(1.0);
        let p = corner + up * s - DVec2::X * dish * lift;
        points.push((p, BACK_THICK));
    }
    points
}

/// Where in a section's outline round `n` profile points the rear
/// surface's point behind profile point `i` is.
fn rear_index(n: usize, i: usize) -> usize {
    n + CAP - 1 + (n - 1 - i)
}

/// The section's outline round `profile`: the front surface up (pressed
/// in `seam` where two seats meet), round the back's top, the rear
/// surface down, round the front's foot; points and their normals
/// (forward, up).
fn ring(profile: &[(DVec2, f64)], seam: f64) -> Vec<(DVec2, DVec2)> {
    let n = profile.len();
    let tangent = |i: usize| {
        let (a, b) = (
            profile[i.saturating_sub(1)].0,
            profile[(i + 1).min(n - 1)].0,
        );
        (b - a).normalize()
    };
    let normal = |i: usize| {
        let t = tangent(i);
        DVec2::new(t.y, -t.x)
    };
    let mut out = Vec::with_capacity(2 * n + 2 * (CAP - 1));
    for (i, &(p, thick)) in profile.iter().enumerate() {
        out.push((p + normal(i) * (thick / 2.0 - seam), normal(i)));
    }
    let cap = |out: &mut Vec<(DVec2, DVec2)>, i: usize, sign: f64| {
        let (p, thick) = profile[i];
        let (nn, t) = (normal(i) * sign, tangent(i) * sign);
        for k in 1..CAP {
            let a = std::f64::consts::PI * k as f64 / CAP as f64;
            let dir = nn * a.cos() + t * a.sin();
            out.push((p + dir * thick / 2.0, dir));
        }
    };
    cap(&mut out, n - 1, 1.0);
    for i in (0..n).rev() {
        let (p, thick) = profile[i];
        out.push((p - normal(i) * thick / 2.0, -normal(i)));
    }
    cap(&mut out, 0, -1.0);
    out
}

/// Adds a corner to `body` at `at` (metres), returning its number.
fn push(body: &mut Body, at: DVec3, normal: DVec3, uv: DVec2) -> u32 {
    let q = at / 0.35;
    body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
    body.normals
        .push([normal.x as f32, normal.y as f32, normal.z as f32]);
    body.uvs.push([uv.x as f32, uv.y as f32]);
    (body.positions.len() - 1) as u32
}

/// Adds the triangle `t` to `body`, wound to face `out`.
fn wind(body: &mut Body, t: [u32; 3], out: DVec3) {
    let p = |k: u32| DVec3::from(body.positions[k as usize].map(f64::from));
    if (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).dot(out) >= 0.0 {
        body.indices.extend(t);
    } else {
        body.indices.extend([t[0], t[2], t[1]]);
    }
}

/// A flat-sided block whose end is the triangle `corners`, `depth` deep:
/// a bracket's web.
fn prism(body: &mut Body, corners: [DVec3; 3], depth: DVec3) {
    let middle = (corners[0] + corners[1] + corners[2]) / 3.0 + depth / 2.0;
    let face = |body: &mut Body, points: &[DVec3]| {
        let centre = points.iter().copied().sum::<DVec3>() / points.len() as f64;
        let mut normal = (points[1] - points[0])
            .cross(points[2] - points[0])
            .normalize();
        if normal.dot(centre - middle) < 0.0 {
            normal = -normal;
        }
        let ids: Vec<u32> = points
            .iter()
            .map(|&p| push(body, p, normal, DVec2::new(p.x + p.z, p.y) / 0.25))
            .collect();
        for k in 1..ids.len() - 1 {
            wind(body, [ids[0], ids[k], ids[k + 1]], normal);
        }
    };
    let far = corners.map(|c| c + depth);
    face(body, &corners);
    face(body, &far);
    for k in 0..3 {
        let j = (k + 1) % 3;
        face(body, &[corners[k], corners[j], far[j], far[k]]);
    }
}

impl Seating {
    /// The moulding of `row`, in cloth, and its padded pieces kept.
    fn moulded(&mut self, row: &Row) {
        let body = &mut self.padded;
        let cuts = row.cuts();
        // Each cut's outline, placed, with the outline's own normals and
        // how far round it each point is.
        let mut grid: Vec<Vec<(DVec3, DVec3, f64)>> = Vec::new();
        for &u in &cuts {
            let outline = ring(&profile(row.back_top(u), row.dish(u)), row.seam(u));
            let mut around = 0.0;
            let mut last = outline[0].0;
            grid.push(
                outline
                    .iter()
                    .map(|&(p, n)| {
                        around += p.distance(last);
                        last = p;
                        let normal = row.forward * n.x + DVec3::Y * n.y;
                        (row.at(p.x, p.y, u), normal, around)
                    })
                    .collect(),
            );
        }
        let (columns, m) = (grid.len(), grid[0].len());
        let mut ids = vec![vec![0u32; m]; columns];
        for c in 0..columns {
            for j in 0..m {
                // The surface's normal from its neighbours, which also
                // tips it with the backs' sloping sides.
                let (prev, next) = (grid[c][(j + m - 1) % m].0, grid[c][(j + 1) % m].0);
                let left = grid[c.saturating_sub(1)][j].0;
                let right = grid[(c + 1).min(columns - 1)][j].0;
                let (at, own, around) = grid[c][j];
                let mut normal = (right - left).cross(next - prev);
                if normal.dot(own) < 0.0 {
                    normal = -normal;
                }
                let normal = if normal.length() > 1e-9 {
                    normal.normalize()
                } else {
                    own
                };
                ids[c][j] = push(body, at, normal, DVec2::new(cuts[c], around) / 0.25);
            }
        }
        for c in 0..columns - 1 {
            for j in 0..m {
                let k = (j + 1) % m;
                let (a, b, cc, d) = (ids[c][j], ids[c][k], ids[c + 1][k], ids[c + 1][j]);
                let out = grid[c][j].1 + grid[c + 1][k].1;
                wind(body, [a, b, cc], out);
                wind(body, [a, cc, d], out);
            }
        }
        // The two ends, flat.
        let n = (m - 2 * (CAP - 1)) / 2;
        for (c, out) in [(0, -row.across), (columns - 1, row.across)] {
            let u = cuts[c];
            let column: Vec<u32> = grid[c]
                .iter()
                .map(|&(at, _, around)| push(body, at, out, DVec2::new(u, around) / 0.25))
                .collect();
            for i in 0..n - 1 {
                let (f0, f1) = (column[i], column[i + 1]);
                let (r0, r1) = (column[rear_index(n, i)], column[rear_index(n, i + 1)]);
                wind(body, [f0, f1, r1], out);
                wind(body, [f0, r1, r0], out);
            }
            // Each rounded end a fan from its front corner (the cap is
            // a half circle on that corner's diameter, so convex).
            for k in n..n + CAP - 1 {
                wind(body, [column[n - 1], column[k], column[k + 1]], out);
            }
            for k in rear_index(n, 0)..m - 1 {
                wind(body, [column[0], column[k], column[k + 1]], out);
            }
        }
        // Each seat's cushion and back, as boxes a little inside them.
        let lean = RECLINE.to_radians();
        let up = (DVec3::Y * lean.cos() - row.forward * lean.sin()).normalize();
        let out = (row.forward * lean.cos() + DVec3::Y * lean.sin()).normalize();
        let w = row.width();
        for k in 0..row.seats {
            let u = (k as f64 + 0.5) * w;
            self.places.push((row.at(0.0, 0.0, u), row.forward));
            let cushion = (CREASE_AT - THICK / 2.0) / 2.0;
            self.solids.push(Solid {
                centre: row.at((DEEP + CREASE) / 2.0, cushion, u),
                axes: [DVec3::Y, row.forward, row.across],
                half: [THICK / 2.0 - 0.005, (DEEP - CREASE) / 2.0, w / 2.0 - 0.01],
            });
            let h = (CREASE_AT + CREASE + BACK) / 2.0;
            self.solids.push(Solid {
                centre: row.at(back_d(h), h, u),
                axes: [out, up, row.across],
                half: [
                    BACK_THICK / 2.0 - 0.005,
                    (BACK - CREASE_AT - CREASE) / 2.0,
                    w / 2.0 - TAPER * 1.3,
                ],
            });
        }
    }

    /// Rows of seat pairs across the car on side `s`, from `a` to `b`
    /// along it, with a pitch's room in front of every row: either back
    /// to back in the middle, facing out to the ends, or all facing toward
    /// `a`, the last one's back at `b`, whichever seats more (back to back
    /// when it's even).
    pub(super) fn rows(&mut self, (a, b): (f64, f64), s: f64) {
        let middle = (a + b) / 2.0;
        // The backs in the middle far enough apart that their tops (which
        // lean back toward each other) leave room for a pole each.
        let first = -back_d(BACK) + BACK_THICK / 2.0 + 0.012 + 2.0 * POLE + 0.03;
        let half = (b - a) / 2.0;
        let fit = |room: f64| {
            if room < PITCH {
                0
            } else {
                ((room - PITCH) / PITCH + 1e-9).floor() as usize + 1
            }
        };
        let paired = fit(half - first);
        let one_way = fit(b - a - BEHIND);
        if 2 * paired >= one_way {
            for k in 0..paired {
                for facing in [-1.0, 1.0] {
                    self.pair(middle + facing * (first + k as f64 * PITCH), facing, s);
                }
            }
        } else {
            for k in 0..one_way {
                self.pair(b - BEHIND - k as f64 * PITCH, -1.0, s);
            }
        }
    }

    /// A pan between opposite corners `a` and `b` of its top.
    fn pan(&mut self, a: DVec3, b: DVec3) {
        shapes::add(
            &mut self.frames,
            shapes::mbox(
                [a.x.min(b.x), a.y - PAN, a.z.min(b.z)],
                [a.x.max(b.x), a.y, a.z.max(b.z)],
                0.004,
                false,
            ),
        );
    }

    /// A plate on the wall on side `s` from `x0` to `x1`, from `low` up
    /// to the pan's top at `high`, and a bracket from it under the pan at
    /// each of `xs`, reaching `reach` out from the wall.
    fn wall_mount(
        &mut self,
        s: f64,
        (x0, x1): (f64, f64),
        (low, high): (f64, f64),
        xs: &[f64],
        reach: f64,
    ) {
        let (wall, face) = (s * WALL, s * (WALL - 0.012));
        shapes::add(
            &mut self.frames,
            shapes::mbox(
                [x0, low, wall.min(face)],
                [x1, high, wall.max(face)],
                0.004,
                false,
            ),
        );
        let under = high - PAN;
        for &x in xs {
            prism(
                &mut self.frames,
                [
                    DVec3::new(x - 0.006, under, face),
                    DVec3::new(x - 0.006, under, face - s * reach),
                    DVec3::new(x - 0.006, low + 0.01, face),
                ],
                DVec3::X * 0.012,
            );
        }
    }

    /// A pair of seats across the car on side `s`, the crease of its back
    /// at `back`, facing `facing` (+1 toward the car's front).
    pub(super) fn pair(&mut self, back: f64, facing: f64, s: f64) {
        let f = facing;
        let seat = FLOOR + CUSHION;
        // Across from the aisle nearly to the wall, as far as the backs'
        // tops (in from the moulding's end) clear the wall leaning in
        // over them.
        let reach = (WALL - 0.02).min(wall_at(seat + BACK + 0.09) - 0.03 + TAPER);
        let length = reach - AISLE_EDGE;
        let row = Row {
            start: DVec3::new(back, seat, s * AISLE_EDGE),
            forward: DVec3::X * f,
            across: DVec3::Z * s,
            length,
            seats: 2,
        };
        self.moulded(&row);
        self.pairs.push(row.at(DEEP / 2.0, 0.0, length / 2.0));
        // Behind the back's top, a pole's room.
        let pole_d = back_d(BACK) - BACK_THICK / 2.0 - POLE - 0.012;
        // The pan, the plate on the wall and two brackets.
        let pan_y = seat + PAN_TOP;
        let wall_u = WALL - 0.012 - AISLE_EDGE;
        self.pan(
            row.at(pole_d - 0.03, PAN_TOP, 0.0),
            row.at(DEEP - 0.01, PAN_TOP, wall_u),
        );
        let (xa, xb) = (back + f * (pole_d - 0.03), back + f * (DEEP - 0.01));
        let frame_y = pan_y - PAN - POLE;
        self.wall_mount(
            s,
            (xa.min(xb), xa.max(xb)),
            (frame_y - 0.07, pan_y),
            &[back + f * 0.1, back + f * (DEEP - 0.12)],
            0.3,
        );
        // The trim: from the back's top corner by the aisle down its
        // sloping side and its edge, along the cushion's side, round its
        // rolled front and back under it to a flange on the wall.
        let off = TRIM + 0.004;
        let skin = BACK_THICK / 2.0;
        let e0 = DVec2::new(0.0, RIM + skin);
        let e1 = DVec2::new(TAPER, row.back_top(TAPER) + skin);
        let v = (e1 - e0).normalize();
        let outward = DVec2::new(-v.y, v.x);
        let (a, b) = (e1 + outward * off, e0 + outward * off);
        let on_back = |p: DVec2| row.at(back_d(p.y), p.y, p.x);
        let trim_y = pan_y - PAN - TRIM;
        let corner = on_back(a);
        let front = DEEP - 0.02;
        let trim = [
            corner,
            on_back(b),
            row.at(0.0, CREASE_AT, -off),
            row.at(DEEP, -THICK / 2.0, -off),
            row.at(DEEP + ROLL, -THICK / 2.0 - ROLL, -off),
            row.at(front, trim_y - seat, -off),
            DVec3::new(back + f * front, trim_y, s * WALL),
        ];
        self.steel.bent(&trim, TRIM, 0.04);
        self.steel
            .socket(corner, (corner - trim[1]).normalize(), TRIM);
        self.steel.flange(trim[6], DVec3::new(0.0, 0.0, -s), TRIM);
        // The pole: from a flange on the wall under the pan's back edge,
        // across under it, bent up at the aisle into a pole to the rail
        // overhead.
        let pole_x = back + f * pole_d;
        let zp = s * POLE_LINE;
        // At its top it bends in toward the aisle and over its own seat
        // into the rail, as the real ones do, a sleeve where it joins.
        let zr = s * RAIL_LINE;
        let pole = [
            DVec3::new(pole_x, frame_y, s * WALL),
            DVec3::new(pole_x, frame_y, zp),
            DVec3::new(pole_x, RAIL_AT - 0.24, zp),
            DVec3::new(pole_x + f * 0.14, RAIL_AT, zr),
            DVec3::new(pole_x + f * 0.34, RAIL_AT, zr),
        ];
        self.steel.bent(&pole, POLE, 0.1);
        self.steel.flange(pole[0], DVec3::new(0.0, 0.0, -s), POLE);
        self.steel.tee(pole[4], DVec3::X, POLE);
        // The handle along the aisle seat's back top: from a socket in the
        // back's top by the other seat, along over it, and bent down at the
        // aisle end into the trim's top.
        let lift = BACK + skin + TUBE + 0.02;
        // Over the aisle seat only, from a socket near its far edge.
        let near_wall = row.width() - 0.06;
        let wall_end = on_back(DVec2::new(near_wall, row.back_top(near_wall) + skin));
        self.steel.handle(
            &[
                wall_end,
                on_back(DVec2::new(near_wall, lift)),
                on_back(DVec2::new(a.x + 0.02, lift)),
                corner,
            ],
            0.06,
        );
        self.steel.socket(wall_end, DVec3::Y, TUBE);
    }

    /// A bench along the wall on side `s` from `a` to `b`: seats facing
    /// across the car, moulded as one along the wall, its back leaning
    /// with it, on a pan held to the wall and a frame along its front.
    pub(super) fn bench(&mut self, (a, b): (f64, f64), s: f64) {
        let count = ((b - a) / 0.46).floor().max(1.0) as usize;
        let seat = FLOOR + CUSHION;
        // Far enough off the wall that the back's rear clears it all the
        // way up, the wall leaning in above the waist.
        let lean = RECLINE.to_radians().tan();
        let off = (0..=20)
            .map(|k| {
                let h = CREASE_AT + (BACK + 0.03 - CREASE_AT) * k as f64 / 20.0;
                wall_at(seat) - wall_at(seat + h) + (h - CREASE_AT) * lean
            })
            .fold(0.0, f64::max)
            + BACK_THICK / 2.0
            + 0.03;
        let crease = s * (wall_at(seat) - off);
        let row = Row {
            start: DVec3::new(a, seat, crease),
            forward: DVec3::Z * -s,
            across: DVec3::X,
            length: b - a,
            seats: count,
        };
        self.moulded(&row);
        let pan_y = seat + PAN_TOP;
        self.pan(
            DVec3::new(a, pan_y, s * (WALL - 0.012)),
            row.at(DEEP - 0.01, PAN_TOP, b - a),
        );
        let frame_y = pan_y - PAN - TUBE;
        let xs: Vec<f64> = (0..)
            .map(|k| a + 0.15 + 0.6 * k as f64)
            .take_while(|x| *x < b - 0.1)
            .collect();
        self.wall_mount(s, (a, b), (frame_y - 0.07, pan_y), &xs, off + DEEP * 0.6);
        // The frame along the front, under the cushion's edge, its ends
        // turned back to flanges on the wall.
        let front = crease - s * (DEEP - 0.02);
        let w = s * WALL;
        self.steel.bar(
            &[
                DVec3::new(a + 0.03, frame_y, w),
                DVec3::new(a + 0.03, frame_y, front),
                DVec3::new(b - 0.03, frame_y, front),
                DVec3::new(b - 0.03, frame_y, w),
            ],
            TUBE,
        );
        for x in [a + 0.03, b - 0.03] {
            self.steel
                .flange(DVec3::new(x, frame_y, w), DVec3::new(0.0, 0.0, -s), TUBE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pairs_backs_taper_at_its_ends_and_part_at_a_narrow_seam() {
        let row = Row {
            start: DVec3::ZERO,
            forward: DVec3::X,
            across: DVec3::Z,
            length: 0.9,
            seats: 2,
        };
        let w = row.width();
        // Flat over each seat, low at the ends; between the seats only the
        // corners rounded, and a narrow shallow seam down the face.
        assert!((row.back_top(w / 2.0) - BACK).abs() < 1e-9);
        assert!((row.back_top(w - 0.05) - BACK).abs() < 1e-9);
        assert!((row.back_top(0.0) - RIM).abs() < 1e-9);
        let between = row.back_top(w);
        assert!(
            between > BACK - CORNER - 1e-9 && between < BACK,
            "{between}"
        );
        assert!(row.seam(w) > 0.005 && row.seam(w + 0.02) == 0.0);
        assert!(row.seam(w / 2.0) == 0.0);
        // Sloping, not stepped, at the ends: halfway up the slope halfway
        // along it.
        let half = row.back_top(TAPER / 2.0);
        assert!(half > RIM + 0.15 && half < BACK - 0.15, "{half}");
        // The section runs from the rolled front's foot to the back's
        // top, thin in the cushion, its front rounded down.
        let points = profile(BACK, 0.0);
        let (foot, top) = (points[0].0, points.last().unwrap().0);
        assert!(foot.y < -THICK / 2.0 - ROLL + 1e-9 && foot.x > DEEP);
        assert!((top.y - BACK).abs() < 1e-6);
        assert!(points.iter().all(|&(_, t)| t <= THICK));
    }

    #[test]
    fn a_moulded_pair_is_closed_and_faces_out() {
        let mut seating = Seating::default();
        seating.pair(0.0, 1.0, 1.0);
        let body = &seating.padded;
        assert!(!body.indices.is_empty());
        // Every edge is shared by an even number of triangles: no holes.
        let mut edges = std::collections::HashMap::new();
        let key = |k: u32| body.positions[k as usize].map(|v| (v * 1e4).round() as i64);
        for t in body.indices.chunks(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (ka, kb) = (key(a), key(b));
                if ka == kb {
                    continue;
                }
                let e = if ka < kb { (ka, kb) } else { (kb, ka) };
                *edges.entry(e).or_insert(0) += 1;
            }
        }
        let open = edges.values().filter(|&&c| c % 2 == 1).count();
        assert_eq!(open, 0, "{open} open edges");
        // Wound to face out: its volume is positive.
        let p = |k: u32| DVec3::from(body.positions[k as usize].map(f64::from));
        let volume: f64 = body
            .indices
            .chunks(3)
            .map(|t| p(t[0]).dot(p(t[1]).cross(p(t[2]))) / 6.0)
            .sum();
        assert!(volume > 0.0, "{volume}");
    }
}
