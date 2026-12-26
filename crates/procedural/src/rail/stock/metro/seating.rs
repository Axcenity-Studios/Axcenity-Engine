//! A metro saloon's seats, built from photographs of a big American
//! metro's newest cars: low, wide double seats, each a padded cushion and
//! back in a thin moulded shell of the same cloth, on a dark pan held off
//! the wall by brackets, so the floor under them stays open. A thin
//! stainless frame runs under each pair's aisle edge and front; at the
//! back's aisle corner a grab pole rises from that frame to the rail
//! overhead, and a handle along the back's top runs from a socket by the
//! wall into it. Benches along the walls of the end bays have their backs
//! against the wall.

use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::FLOOR;
use super::inside::{AISLE_EDGE, RAIL_AT, WALL, wall_at};
use super::steel::{POLE, Steel, TUBE};
use crate::street_kit::shapes;

/// Seat rows' pitch; the cushion's top over the floor, its depth and
/// thickness; the back's length up its lean, its lean, and how thick its
/// shell and padding are.
pub(super) const PITCH: f64 = 0.76;
const CUSHION: f64 = 0.45;
const DEEP: f64 = 0.46;
const THICK: f64 = 0.09;
const BACK: f64 = 0.6;
const RECLINE: f64 = 10.0;
const SHELL: f64 = 0.03;
const PAD: f64 = 0.05;
/// Where the poles stand across the car: just out in the aisle from the
/// seats' edges, under the rails overhead.
pub(super) const POLE_LINE: f64 = AISLE_EDGE - POLE - 0.012;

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

/// What the seats are drawn with: the padding (in moquette), the shells,
/// the pans and brackets under them, and the steel; and the padded
/// pieces kept as boxes.
#[derive(Default)]
pub(super) struct Seating {
    pub padded: Body,
    pub shells: Body,
    pub frames: Body,
    pub steel: Steel,
    pub solids: Vec<Solid>,
}

/// A soft slab at `centre`, `half` its size along each of `axes`: its
/// outline across the first axis a rectangle with corners rounded over
/// `corner`, its rim rounded over `edge` (half its thickness makes a
/// cushion), added to `body` in units, its texture laid across its face.
fn pillow(
    body: &mut Body,
    centre: DVec3,
    axes: [DVec3; 3],
    half: [f64; 3],
    corner: f64,
    edge: f64,
) {
    let [n, u, w] = axes;
    let [t, h, b] = half;
    let e = edge.min(t);
    let corner = corner.min(h).min(b);
    // The outline, inset `inset`: its points (along u and w) and normals.
    let outline = |inset: f64| -> Vec<(DVec2, DVec2)> {
        let r = (corner - inset).max(0.0);
        let (hh, bb) = (h - inset, b - inset);
        let mut points = Vec::new();
        for (cx, cy, from) in [
            (hh - r, bb - r, 0.0),
            (-(hh - r), bb - r, 90.0),
            (-(hh - r), -(bb - r), 180.0),
            (hh - r, -(bb - r), 270.0),
        ] {
            for k in 0..=5 {
                let a = (from + 90.0 * k as f64 / 5.0_f64).to_radians();
                let dir = DVec2::new(a.cos(), a.sin());
                points.push((DVec2::new(cx, cy) + dir * r, dir));
            }
        }
        points
    };
    // Round the rim from the front face to the back one.
    let mut rings: Vec<(f64, f64, f64)> = Vec::new();
    for k in 0..=4 {
        let phi = std::f64::consts::FRAC_PI_2 * (1.0 - k as f64 / 4.0);
        rings.push((e - e * phi.cos(), (t - e) + e * phi.sin(), phi.sin()));
    }
    for k in 0..=4 {
        let phi = std::f64::consts::FRAC_PI_2 * k as f64 / 4.0;
        rings.push((e - e * phi.cos(), -(t - e) - e * phi.sin(), -phi.sin()));
    }
    let place = |p: DVec2, depth: f64| centre + n * depth + u * p.x + w * p.y;
    let push = |body: &mut Body, at: DVec3, normal: DVec3| {
        let q = at / 0.35;
        body.positions.push([q.x as f32, q.y as f32, q.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        let uv = [(at - centre).dot(w) / 0.25, (at - centre).dot(u) / 0.25];
        body.uvs.push([uv[0] as f32, uv[1] as f32]);
        (body.positions.len() - 1) as u32
    };
    let wind = |body: &mut Body, t: [u32; 3], out: DVec3| {
        let p = |k: u32| DVec3::from(body.positions[k as usize].map(f64::from));
        if (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).dot(out) >= 0.0 {
            body.indices.extend(t);
        } else {
            body.indices.extend([t[0], t[2], t[1]]);
        }
    };
    let mut ids: Vec<Vec<u32>> = Vec::new();
    for &(inset, depth, along) in &rings {
        let across = (1.0 - along * along).max(0.0).sqrt();
        let ring = outline(inset)
            .into_iter()
            .map(|(p, d)| {
                let normal = (u * d.x + w * d.y) * across + n * along;
                push(body, place(p, depth), normal.normalize_or(n))
            })
            .collect();
        ids.push(ring);
    }
    for r in 0..ids.len() - 1 {
        let m = ids[r].len();
        for i in 0..m {
            let j = (i + 1) % m;
            let (a, b, c, d) = (ids[r][i], ids[r][j], ids[r + 1][j], ids[r + 1][i]);
            let out = DVec3::from(body.normals[a as usize].map(f64::from))
                + DVec3::from(body.normals[c as usize].map(f64::from));
            wind(body, [a, b, c], out);
            wind(body, [a, c, d], out);
        }
    }
    // The two faces, a fan each.
    for (ring, sign) in [(0, 1.0), (ids.len() - 1, -1.0)] {
        let c = push(body, centre + n * sign * t, n * sign);
        let m = ids[ring].len();
        for i in 0..m {
            let (a, b) = (ids[ring][i], ids[ring][(i + 1) % m]);
            wind(body, [c, a, b], n * sign);
        }
    }
}

impl Seating {
    /// A padded piece: `corner` its outline's rounding, `edge` its rim's.
    fn pad(&mut self, centre: DVec3, axes: [DVec3; 3], half: [f64; 3], corner: f64, edge: f64) {
        pillow(&mut self.padded, centre, axes, half, corner, edge);
        self.solids.push(Solid { centre, axes, half });
    }

    fn shell(&mut self, centre: DVec3, axes: [DVec3; 3], half: [f64; 3], corner: f64) {
        pillow(&mut self.shells, centre, axes, half, corner, half[0] * 0.9);
        self.solids.push(Solid { centre, axes, half });
    }

    /// Rows of seat pairs across the car from `a` to `b` along it: the
    /// first half facing toward `a`, the rest toward `b`, their backs
    /// together in the middle.
    pub(super) fn rows(&mut self, (a, b): (f64, f64)) {
        let middle = (a + b) / 2.0;
        let lean = BACK * RECLINE.to_radians().sin();
        // The backs in the middle far enough apart that their tops (which
        // lean back toward each other) leave room for a pole each.
        let first = lean + SHELL + 2.0 * POLE + 0.06;
        let half = (b - a) / 2.0;
        let count = ((half - first - DEEP) / PITCH).floor() as usize + 1;
        for k in 0..count {
            for facing in [-1.0, 1.0] {
                let back = middle + facing * (first + k as f64 * PITCH);
                for s in [-1.0, 1.0] {
                    self.pair(back, facing, s);
                }
            }
        }
    }

    /// A pair of seats across the car on side `s`, the foot of its back
    /// at `back`, facing `facing` (+1 toward the car's front).
    pub(super) fn pair(&mut self, back: f64, facing: f64, s: f64) {
        let f = facing;
        let (sin, cos) = RECLINE.to_radians().sin_cos();
        // The back's own axes: toward whoever sits, up its lean, across.
        let forward = DVec3::new(f * cos, sin, 0.0);
        let up = DVec3::new(-f * sin, cos, 0.0);
        let leaning = [forward, up, DVec3::Z];
        let seat = FLOOR + CUSHION;
        // Across: from the aisle to the wall where it leans in highest,
        // by the back's top.
        let (z0, z1) = (s * AISLE_EDGE, s * (wall_at(seat + BACK) - 0.03));
        let zc = (z0 + z1) / 2.0;
        let span = (z1 - z0).abs() / 2.0;
        let width = span - 0.01;
        // Two cushions and two backs, padded, a little gap between the two
        // seats.
        let foot = DVec3::new(back, seat - THICK * 0.6, zc);
        for k in [-0.5, 0.5] {
            let z = zc + k * (width + 0.01);
            self.pad(
                DVec3::new(back + f * (DEEP / 2.0 + 0.01), seat - THICK / 2.0, z),
                [DVec3::Y, DVec3::X, DVec3::Z],
                [THICK / 2.0, DEEP / 2.0, width / 2.0],
                0.07,
                0.04,
            );
            self.pad(
                DVec3::new(foot.x, foot.y, z) + up * (BACK / 2.0 + 0.04) + forward * (PAD / 2.0),
                leaning,
                [PAD / 2.0, BACK / 2.0 - 0.02, width / 2.0],
                0.08,
                0.024,
            );
        }
        // The shell behind the backs, rolled over at its top.
        self.shell(
            foot + up * (BACK / 2.0 + 0.04) - forward * (SHELL / 2.0),
            leaning,
            [SHELL / 2.0, BACK / 2.0 + 0.01, span],
            0.1,
        );
        // The pan under the cushions, and the brackets that hold it off
        // the wall.
        let pan = seat - THICK - 0.012;
        let middle_x = back + f * (DEEP / 2.0 + 0.01);
        shapes::add(
            &mut self.frames,
            shapes::mbox(
                [middle_x - DEEP / 2.0, pan - 0.01, zc - span],
                [middle_x + DEEP / 2.0, pan + 0.012, zc + span],
                0.006,
                false,
            ),
        );
        let (wa, wb) = (s * (WALL - 0.002), s * (WALL - 0.32));
        for x in [middle_x - 0.12, middle_x + 0.12] {
            shapes::add(
                &mut self.frames,
                shapes::mbox(
                    [x - 0.025, pan - 0.14, wa.min(wb)],
                    [x + 0.025, pan - 0.01, wa.max(wb)],
                    0.006,
                    false,
                ),
            );
        }
        // The frame: a tube from the pole's foot along under the aisle
        // edge to the front, then under the cushions' front edge to a
        // flange on the wall.
        let top = foot + up * (BACK + 0.05) - forward * (SHELL / 2.0);
        let low = pan - 0.01 - TUBE - 0.003;
        let pole_x = top.x - f * (SHELL / 2.0 + 0.012);
        let zp = s * POLE_LINE;
        let front = back + f * (DEEP - 0.02);
        let wall = s * WALL;
        self.steel.bar(
            &[
                DVec3::new(pole_x, low, zp),
                DVec3::new(front, low, zp),
                DVec3::new(front, low, wall),
            ],
            TUBE,
        );
        self.steel
            .flange(DVec3::new(front, low, wall), DVec3::new(0.0, 0.0, -s), TUBE);
        // The pole from that foot (a socket where the frame comes in) up
        // to the rail overhead, held in a tee.
        let from = DVec3::new(pole_x, low, zp);
        self.steel.socket(from, DVec3::Y, POLE);
        let to = DVec3::new(pole_x, RAIL_AT, zp);
        self.steel.bar(&[from, to], POLE);
        self.steel.tee(to, DVec3::X, POLE);
        // The handle over the back's top, from a socket in the shell by
        // the wall into a tee on the pole.
        let lift = 0.06;
        let end = DVec3::new(top.x, top.y - 0.01, z1 - s * 0.07);
        let grip = DVec3::new(pole_x, top.y + lift, zp);
        self.steel.handle(&[
            end,
            DVec3::new(top.x, top.y + lift, z1 - s * 0.07),
            DVec3::new(top.x, top.y + lift, zp + s * 0.12),
            grip,
        ]);
        self.steel.socket(end, DVec3::Y, TUBE);
        self.steel.tee(grip, DVec3::Y, TUBE);
    }

    /// A bench along the wall on side `s` from `a` to `b`: seats facing
    /// across the car, their backs against the wall, one shell along it,
    /// its pan on brackets from the wall and a frame along its front.
    pub(super) fn bench(&mut self, (a, b): (f64, f64), s: f64) {
        let count = ((b - a) / 0.46).floor().max(1.0) as usize;
        let width = (b - a - 0.04) / count as f64;
        let seat = FLOOR + CUSHION;
        // The back leans as the wall does above the seat.
        let lean = (wall_at(seat) - wall_at(seat + BACK)) / BACK;
        let up = DVec3::new(0.0, 1.0, -s * lean).normalize();
        // Out from the back, toward whoever sits.
        let forward = DVec3::new(0.0, s * up.z, -s * up.y);
        let wall = s * (wall_at(seat) - SHELL - 0.012);
        let foot = DVec3::new((a + b) / 2.0, seat - THICK * 0.6, wall);
        for k in 0..count {
            let x = a + 0.02 + width * (k as f64 + 0.5);
            let w = width / 2.0 - 0.006;
            self.pad(
                DVec3::new(x, seat - THICK / 2.0, wall - s * (DEEP / 2.0 + 0.01)),
                [DVec3::Y, DVec3::Z, DVec3::X],
                [THICK / 2.0, DEEP / 2.0, w],
                0.07,
                0.04,
            );
            self.pad(
                DVec3::new(x, foot.y, foot.z) + up * (BACK / 2.0 + 0.04) + forward * (PAD / 2.0),
                [forward, up, DVec3::X],
                [PAD / 2.0, BACK / 2.0 - 0.02, w],
                0.08,
                0.024,
            );
        }
        let half = (b - a) / 2.0;
        self.shell(
            foot + up * (BACK / 2.0 + 0.04) - forward * (SHELL / 2.0),
            [forward, up, DVec3::X],
            [SHELL / 2.0, BACK / 2.0 + 0.01, half],
            0.1,
        );
        let pan = seat - THICK - 0.012;
        let zc = wall - s * (DEEP / 2.0 + 0.01);
        shapes::add(
            &mut self.frames,
            shapes::mbox(
                [a, pan - 0.01, zc - DEEP / 2.0],
                [b, pan + 0.012, zc + DEEP / 2.0],
                0.006,
                false,
            ),
        );
        let (wa, wb) = (s * (WALL - 0.002), s * (WALL - 0.32));
        let mut x = a + 0.15;
        while x < b - 0.1 {
            shapes::add(
                &mut self.frames,
                shapes::mbox(
                    [x - 0.025, pan - 0.14, wa.min(wb)],
                    [x + 0.025, pan - 0.01, wa.max(wb)],
                    0.006,
                    false,
                ),
            );
            x += 0.6;
        }
        // The frame along the front, under the cushions' edge, its ends
        // turned back to flanges on the wall.
        let low = pan - 0.01 - TUBE - 0.003;
        let front = wall - s * (DEEP - 0.02);
        let w = s * WALL;
        self.steel.bar(
            &[
                DVec3::new(a + 0.03, low, w),
                DVec3::new(a + 0.03, low, front),
                DVec3::new(b - 0.03, low, front),
                DVec3::new(b - 0.03, low, w),
            ],
            TUBE,
        );
        for x in [a + 0.03, b - 0.03] {
            self.steel
                .flange(DVec3::new(x, low, w), DVec3::new(0.0, 0.0, -s), TUBE);
        }
    }
}
