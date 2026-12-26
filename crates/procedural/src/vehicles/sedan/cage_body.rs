//! The sedan's body as a control cage (see `vehicles::cage`): 25 stations
//! nose to tail by 17 rows from the middle underneath to the middle of the
//! roof, with its feature lines creased.
//!
//! Rows, at the side (and what the same row is round the nose and tail):
//! 0-2 under the floor; 3 the sill's lower edge (the bumpers' lower
//! edge); 4 the rocker; 5 the lower character line (the bumpers' most
//! forward line); 6 the hollow above it; 7 the shoulder crease (the top of
//! the lamps); 8 the upper door; 9 the belt's edge; 10 the glass's foot
//! (the bonnet's and boot lid's leading edge); 11-13 up the side glass to
//! the roof rail; 14-16 over the roof to its middle.

use glam::{DVec2, DVec3};

use super::super::cage::{Cage, Surface};
use super::super::shell::{self, Grid, Region, curve, skin};
use super::super::{Look, Mesh};
use super::{
    ARCH, ARCH_MIDDLE, FLOOR, FRONT_AXLE, HALF_WIDTH, NOSE, REAR_AXLE, SILL, TAIL, side_half_width,
    smoothstep,
};

/// Where the windscreen meets the bonnet.
const COWL: f64 = -1.13;

/// The beltline along the car (over the front wheels, the wing's top).
fn belt(z: f64) -> f64 {
    curve(
        &[
            (-1.84, 0.785),
            (-1.60, 0.83),
            (-1.41, 0.868),
            (-1.0, 0.908),
            (-0.84, 0.915),
            (0.0, 0.925),
            (1.0, 0.945),
            (1.6, 0.96),
            (2.01, 0.965),
        ],
        z,
    )
}

/// The height of the middle of the top (bonnet, windscreen, roof, rear
/// glass, boot lid) along the car.
fn top(z: f64) -> f64 {
    curve(
        &[
            (-1.84, 0.80),
            (-1.60, 0.865),
            (-1.40, 0.915),
            (-1.22, 0.965),
            (COWL, 0.99),
            (-0.92, 1.125),
            (-0.66, 1.26),
            (-0.44, 1.35),
            (-0.26, 1.395),
            (-0.05, 1.43),
            (0.20, 1.445),
            (0.55, 1.442),
            (0.95, 1.415),
            (1.15, 1.345),
            (1.40, 1.235),
            (1.60, 1.135),
            (1.80, 1.035),
            (1.95, 1.04),
            (2.01, 1.04),
        ],
        z,
    )
}

/// The top of the side glass at the side (the A-pillar, the roof rail,
/// the C-pillar), never below the beltline.
fn glass_top(z: f64) -> f64 {
    if !(-1.01..=1.68).contains(&z) {
        return belt(z);
    }
    let y = curve(
        &[
            (-1.01, 0.93),
            (-0.76, 1.085),
            (-0.52, 1.215),
            (-0.30, 1.315),
            (-0.08, 1.365),
            (0.20, 1.385),
            (0.60, 1.382),
            (0.95, 1.35),
            (1.15, 1.28),
            (1.35, 1.18),
            (1.50, 1.095),
            (1.62, 1.02),
            (1.68, 0.99),
        ],
        z,
    );
    y.max(belt(z))
}

/// How far out the greenhouse's foot is.
fn glass_foot(z: f64) -> f64 {
    curve(
        &[
            (COWL, 0.73),
            (-0.95, 0.79),
            (-0.30, 0.802),
            (0.60, 0.80),
            (1.30, 0.785),
            (1.68, 0.74),
        ],
        z,
    )
}

pub const ROWS: usize = 17;
/// The sharpness across each row.
const ROW_CREASES: [f64; ROWS] = [
    0.0, 0.0, 0.0, 3.0, 0.0, 2.0, 0.0, 3.0, 0.0, 2.5, 3.0, 0.0, 0.0, 2.5, 0.0, 0.0, 0.0,
];
/// Where the side starts behind the nose and ends before the tail.
const FRONT_END: f64 = -1.81;
const REAR_END: f64 = 1.92;
/// How square the plan's corners are (2 a quarter circle).
const FRONT_SQUARENESS: f64 = 2.4;
const REAR_SQUARENESS: f64 = 3.8;

#[derive(Clone, Copy, Debug)]
enum Station {
    Front(f64),
    Side(f64),
    Rear(f64),
}

/// Stations round each corner of the plan, closer toward the side.
const CORNER: [f64; 6] = [0.0, 0.3, 0.55, 0.75, 0.9, 0.97];

fn stations() -> Vec<Station> {
    let mut out: Vec<Station> = CORNER.map(Station::Front).to_vec();
    out.extend(
        [
            FRONT_END, -1.60, -1.41, -1.20, -0.98, -0.75, -0.50, -0.24, 0.0, 0.30, 0.60, 0.95,
            1.15, 1.41, 1.60, 1.78, REAR_END,
        ]
        .map(Station::Side),
    );
    out.extend(CORNER.iter().rev().map(|&a| Station::Rear(a)));
    out
}

/// A plan corner's point at fraction `a` (0 the middle, 1 the side) and
/// the way out there.
fn corner(a: f64, end: f64, tip: f64, squareness: f64) -> (DVec3, DVec3) {
    let at = |a: f64| {
        let theta = a.clamp(0.0, 1.0) * std::f64::consts::FRAC_PI_2;
        let e = 2.0 / squareness;
        let w = side_half_width(end);
        let (s, c) = (theta.sin().max(0.0), theta.cos().max(0.0));
        DVec3::new(w * s.powf(e), 0.0, end + (tip - end) * c.powf(e))
    };
    let p = at(a);
    let t = at(a + 1e-4) - at(a - 1e-4);
    let mut out = DVec3::new(t.z, 0.0, -t.x).normalize_or_zero();
    if a <= 0.0 {
        out = DVec3::new(0.0, 0.0, (tip - end).signum());
    }
    if tip > end {
        out = -out;
        if a <= 0.0 {
            out = DVec3::Z;
        }
    }
    (p, out)
}

/// How far the arches' lip stands out from the panel round it, and how
/// far up from the lip that flare runs.
const FLARE: f64 = 0.007;
const FLARE_RISE: f64 = 0.05;
/// How far the lip's edge stands off the arch's circle.
const LIP_GAP: f64 = 0.024;
/// How deep the lip turns in behind its edge.
const LIP_DEPTH: f64 = 0.035;

/// The shoulder's crease along the side: under the belt, and lifted
/// clear over each arch so the panel runs flat up to the lip.
fn shoulder(z: f64) -> f64 {
    let plain = belt(z) - 0.118;
    let over = ARCH_MIDDLE + ARCH + LIP_GAP + 0.055;
    [FRONT_AXLE, REAR_AXLE].iter().fold(plain, |y, axle| {
        let near = 1.0 - smoothstep(ARCH, ARCH + 0.35, (z - axle).abs());
        y.max(plain + (over - plain).max(0.0) * near)
    })
}

/// The side's column of control points at `z`.
fn side_column(z: f64) -> [DVec3; ROWS] {
    let w = side_half_width(z);
    let b = belt(z);
    let crease = shoulder(z);
    let foot = glass_foot(z);
    let gtop = glass_top(z);
    let rise = gtop - b;
    let open = (rise / 0.06).clamp(0.0, 1.0);
    let rail = foot - 0.16 * (rise / 0.42).clamp(0.0, 1.2);
    let side = |d: f64, y: f64| DVec3::new(w + d, y, z);
    let abs = |x: f64, y: f64| DVec3::new(x, y, z);
    let rim = abs(foot, b + 0.015);
    let glass = |x: f64, y: f64| rim + (abs(x, y) - rim) * open;
    let hub = abs(0.0, top(z));
    let roof_edge = glass(rail - 0.045, gtop + 0.002);
    let crown = |t: f64| {
        let flat = roof_edge + (hub - roof_edge) * t;
        DVec3::new(
            flat.x,
            roof_edge.y + (hub.y - roof_edge.y) * (1.0 - (1.0 - t).powi(2)),
            z,
        )
    };
    [
        abs(0.0, FLOOR),
        abs(w * 0.5, FLOOR),
        side(-0.08, FLOOR + 0.005),
        side(-0.045, SILL),
        side(-0.034, 0.30),
        side(-0.006, 0.41),
        side(-0.017, 0.56),
        side(0.009, crease),
        side(-0.010, crease + (b - crease) * 0.6),
        side(-0.048, b),
        rim,
        glass(
            foot + (rail - foot) * 0.5,
            b + 0.015 + (gtop - 0.045 - b - 0.015) * 0.5,
        ),
        glass(rail - 0.008, gtop - 0.02),
        roof_edge,
        crown(0.45),
        crown(0.78),
        hub,
    ]
}

/// A face's column round the nose or tail: its profile `face` (rows 3 to
/// 10, each out from the plan point and up), under to the middle below
/// and back over the bonnet or boot lid to the middle above.
fn face_column(at: DVec3, out: DVec3, face: &[DVec2; 8], hub_z: f64) -> [DVec3; ROWS] {
    let p = |d: DVec2| at + out * d.x + DVec3::Y * d.y;
    let below = DVec3::new(0.0, FLOOR, hub_z);
    let edge = p(DVec2::new(-0.16, FLOOR));
    let rim = p(face[7]);
    let hub = DVec3::new(0.0, top(hub_z), hub_z);
    let crown = |t: f64| {
        let flat = rim + (hub - rim) * t;
        DVec3::new(
            flat.x,
            rim.y + (hub.y - rim.y) * (1.0 - (1.0 - t).powi(2)),
            flat.z,
        )
    };
    let mut column = [DVec3::ZERO; ROWS];
    column[0] = below;
    column[1] = below + (edge - below) * 0.5;
    column[2] = edge;
    for (k, d) in face.iter().enumerate() {
        column[3 + k] = p(*d);
    }
    column[11] = crown(0.02);
    column[12] = crown(0.05);
    column[13] = crown(0.1);
    column[14] = crown(0.45);
    column[15] = crown(0.78);
    column[16] = hub;
    column
}

/// Round the nose, rows 3 to 10: the lower lip tucked back, the bumper's
/// face and its shelf, the grille's face leaning back, the bonnet's lip.
const FRONT_FACE: [DVec2; 8] = [
    DVec2::new(-0.13, 0.20),
    DVec2::new(-0.01, 0.28),
    DVec2::new(0.0, 0.42),
    DVec2::new(-0.065, 0.465),
    DVec2::new(-0.075, 0.52),
    DVec2::new(-0.13, 0.65),
    DVec2::new(-0.175, 0.74),
    DVec2::new(-0.245, 0.79),
];

/// Round the tail, rows 3 to 10: the lower lip, the bumper's face and
/// shelf, the tail panel leaning in, the boot lid's back and top edges.
const REAR_FACE: [DVec2; 8] = [
    DVec2::new(-0.11, 0.21),
    DVec2::new(-0.005, 0.30),
    DVec2::new(0.012, 0.56),
    DVec2::new(-0.05, 0.60),
    DVec2::new(-0.065, 0.645),
    DVec2::new(-0.13, 0.85),
    DVec2::new(-0.17, 0.965),
    DVec2::new(-0.235, 1.035),
];

fn column(st: Station) -> [DVec3; ROWS] {
    let blend = |face: [DVec3; ROWS], side: [DVec3; ROWS], a: f64| {
        let w = smoothstep(0.7, 1.0, a);
        let mut out = face;
        for k in 0..ROWS {
            out[k] = face[k].lerp(side[k], w);
        }
        out
    };
    match st {
        Station::Side(z) => side_column(z),
        Station::Front(a) => {
            let (at, out) = corner(a, FRONT_END, NOSE, FRONT_SQUARENESS);
            let face = face_column(at, out, &FRONT_FACE, FRONT_END);
            blend(face, side_column(FRONT_END), a)
        }
        Station::Rear(a) => {
            let (at, out) = corner(a, REAR_END, TAIL, REAR_SQUARENESS);
            let face = face_column(at, out, &REAR_FACE, REAR_END);
            blend(face, side_column(REAR_END), a)
        }
    }
}

/// The sedan's cage.
pub fn cage() -> Cage {
    let stations = stations();
    let mut points = Vec::with_capacity(stations.len() * ROWS);
    for st in &stations {
        points.extend(column(*st));
    }
    let mut station_creases = vec![0.0; stations.len()];
    // The tail's corners stand square.
    station_creases[stations.len() - 5] = 1.5;
    Cage {
        stations: stations.len(),
        rows: ROWS,
        points,
        row_creases: ROW_CREASES.to_vec(),
        station_creases,
    }
}

/// The wheel arch's top at `z`, if there's one.
fn arch_top(z: f64) -> Option<f64> {
    [FRONT_AXLE, REAR_AXLE].iter().find_map(|axle| {
        let dz = z - axle;
        (dz.abs() < ARCH).then(|| ARCH_MIDDLE + (ARCH * ARCH - dz * dz).sqrt())
    })
}

/// The subdivided surface with the wheel arches cut up into it: round
/// each arch the panel's points below the shoulder close up to the lip,
/// keeping the side's own profile at their new height, with a slight
/// flare just above the lip. Cells under the lip are open.
pub fn surface(levels: u32) -> (Surface, Vec<bool>) {
    let mut surface = cage().subdivide(levels);
    let shoulder = 7 << levels;
    let sill = 3 << levels;
    let rows = surface.rows;
    let mut open = vec![false; surface.stations * rows];
    for i in 0..surface.stations {
        let z = surface.at(i, shoulder).z;
        let Some(top) = arch_top(z) else { continue };
        let column: Vec<DVec3> = (sill..=shoulder).map(|j| surface.at(i, j)).collect();
        let lift_to = surface.at(i, shoulder).y - 0.03;
        let lip = top + LIP_GAP;
        for j in 0..shoulder {
            if j < sill {
                open[i * rows + j] = true;
            }
            let p = surface.points[i * rows + j];
            if p.y < lift_to {
                let t = ((p.y - SILL) / (lift_to - SILL)).clamp(0.0, 1.0);
                let y = lip + t * (lift_to - lip);
                let flare = FLARE * (1.0 - (y - lip) / FLARE_RISE).max(0.0).powi(2);
                surface.points[i * rows + j] = DVec3::new(x_at(&column, y) + flare, y, p.z);
            }
        }
    }
    (surface, open)
}

/// The X of a column (rising in Y) at height `y`.
fn x_at(column: &[DVec3], y: f64) -> f64 {
    for w in column.windows(2) {
        if (w[0].y..=w[1].y).contains(&y) {
            let t = (y - w[0].y) / (w[1].y - w[0].y).max(1e-9);
            return w[0].x + (w[1].x - w[0].x) * t;
        }
    }
    if y < column[0].y {
        column[0].x
    } else {
        column[column.len() - 1].x
    }
}

/// The lips' return: from each arch's edge a strip turning in, so the
/// opening shows a thickness instead of a paper edge.
fn lips(surface: &Surface, open: &[bool]) -> Mesh {
    let mut body = axcenity_mesh_edit::profile::Body::default();
    let rows = surface.rows;
    let mut last: Option<u32> = None;
    for i in 0..surface.stations {
        let Some(j) = (0..rows).find(|&j| !open[i * rows + j]) else {
            last = None;
            continue;
        };
        if j == 0 {
            last = None;
            continue;
        }
        let edge = surface.at(i, j);
        let axle = if edge.z < 0.0 { FRONT_AXLE } else { REAR_AXLE };
        let down = DVec3::new(0.0, ARCH_MIDDLE - edge.y, axle - edge.z).normalize();
        let base = body.positions.len() as u32;
        shell::push(&mut body, edge, down, [edge.z, 0.0]);
        let inner = edge - DVec3::X * LIP_DEPTH;
        shell::push(&mut body, inner, down, [edge.z, LIP_DEPTH]);
        if let Some(prev) = last {
            // Facing down, toward the wheel.
            body.indices
                .extend([prev, base + 1, prev + 1, prev, base, base + 1]);
        }
        last = Some(base);
    }
    let mut mesh = Mesh::default();
    mesh.add(Look::Paint, body);
    mesh
}

/// The bare body in plain paint, both halves, with liners in the arches:
/// the shape alone.
pub fn bare_body() -> Mesh {
    let (surface, open) = surface(4);
    let grid = Grid {
        stations: surface.stations,
        rows: surface.rows,
        points: surface.points.clone(),
    };
    let rows = surface.rows;
    let mut mesh = skin(&grid, |i, j| {
        let shut = open[i * rows + j] && open[(i + 1) * rows + j];
        (!shut).then_some(Region::plain(Look::Paint, 1))
    });
    mesh.extend(lips(&surface, &open));
    mesh.extend(wells());
    mesh.mirrored_too()
}

/// Dark liners up inside the arches.
fn wells() -> Mesh {
    let mut body = axcenity_mesh_edit::profile::Body::default();
    let (outer, inner) = (HALF_WIDTH, HALF_WIDTH - 0.30);
    for axle in [FRONT_AXLE, REAR_AXLE] {
        let n = 24;
        let arc: Vec<DVec2> = (0..=n)
            .map(|k| {
                let t = std::f64::consts::PI * k as f64 / n as f64;
                DVec2::new(axle - ARCH * t.cos(), ARCH_MIDDLE + ARCH * t.sin())
            })
            .collect();
        let base = body.positions.len() as u32;
        for p in &arc {
            let down = DVec3::new(0.0, ARCH_MIDDLE - p.y, axle - p.x).normalize();
            for x in [outer, inner] {
                shell::push(&mut body, DVec3::new(x, p.y, p.x), down, [x, p.x]);
            }
        }
        for k in 0..n as u32 {
            let (a, b, c, d) = (
                base + 2 * k,
                base + 2 * k + 1,
                base + 2 * k + 3,
                base + 2 * k + 2,
            );
            // Facing down, toward the wheel.
            body.indices.extend([a, c, b, a, d, c]);
        }
        let base = body.positions.len() as u32;
        for p in &arc {
            shell::push(&mut body, DVec3::new(inner, p.y, p.x), DVec3::X, [p.x, p.y]);
            shell::push(
                &mut body,
                DVec3::new(inner, FLOOR, p.x),
                DVec3::X,
                [p.x, FLOOR],
            );
        }
        for k in 0..n as u32 {
            let (a, b, c, d) = (
                base + 2 * k,
                base + 2 * k + 1,
                base + 2 * k + 3,
                base + 2 * k + 2,
            );
            body.indices.extend([a, c, b, a, d, c]);
        }
    }
    let mut mesh = Mesh::default();
    mesh.add(Look::Underbody, body);
    mesh
}
