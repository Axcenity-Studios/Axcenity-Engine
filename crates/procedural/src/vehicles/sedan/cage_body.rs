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
use super::super::shell::{self, Grid, Region, skin};
use super::super::{Look, Mesh};
use super::{
    ARCH, ARCH_MIDDLE, FLOOR, FRONT_AXLE, HALF_WIDTH, NOSE, REAR_AXLE, SILL, TAIL, belt,
    glass_foot, glass_top, side_half_width, smoothstep, top,
};

pub const ROWS: usize = 17;
/// The sharpness across each row.
const ROW_CREASES: [f64; ROWS] = [
    0.0, 0.0, 0.0, 3.0, 0.0, 1.2, 0.0, 3.0, 0.0, 2.5, 3.0, 0.0, 0.0, 2.5, 0.0, 0.0, 0.0,
];
/// Where the side starts behind the nose and ends before the tail.
const FRONT_END: f64 = -1.81;
const REAR_END: f64 = 1.92;
/// How square the plan's corners are (2 a quarter circle).
const FRONT_SQUARENESS: f64 = 2.7;
const REAR_SQUARENESS: f64 = 3.2;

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

/// The side's column of control points at `z`.
fn side_column(z: f64) -> [DVec3; ROWS] {
    let w = side_half_width(z);
    let b = belt(z);
    let crease = b - 0.118;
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
        side(-0.010, b - 0.05),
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

const FRONT_FACE: [DVec2; 8] = [
    DVec2::new(-0.09, 0.20),
    DVec2::new(-0.012, 0.27),
    DVec2::new(0.0, 0.42),
    DVec2::new(0.0, 0.53),
    DVec2::new(-0.05, 0.63),
    DVec2::new(-0.11, 0.70),
    DVec2::new(-0.17, 0.745),
    DVec2::new(-0.25, 0.775),
];

const REAR_FACE: [DVec2; 8] = [
    DVec2::new(-0.08, 0.22),
    DVec2::new(-0.01, 0.29),
    DVec2::new(0.012, 0.46),
    DVec2::new(0.010, 0.565),
    DVec2::new(-0.025, 0.84),
    DVec2::new(-0.055, 0.93),
    DVec2::new(-0.085, 0.99),
    DVec2::new(-0.125, 1.035),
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

/// The subdivided surface with the wheel arches cut up into it.
pub fn surface(levels: u32) -> (Surface, Vec<bool>) {
    let mut surface = cage().subdivide(levels);
    let shoulder = 7 << levels;
    let sill = 3 << levels;
    let mut open = vec![false; surface.stations * surface.rows];
    for i in 0..surface.stations {
        let z = surface.at(i, shoulder).z;
        let Some(top) = arch_top(z) else { continue };
        let lift_to = surface.at(i, shoulder).y - 0.03;
        let lip = top + 0.026;
        for j in 0..shoulder {
            let p = &mut surface.points[i * surface.rows + j];
            if j < sill {
                open[i * surface.rows + j] = true;
            }
            if p.y < lift_to {
                let t = ((p.y - SILL) / (lift_to - SILL)).clamp(0.0, 1.0);
                p.y = lip + t * (lift_to - lip);
            }
        }
    }
    (surface, open)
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
            body.indices.extend([a, b, c, a, c, d]);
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
