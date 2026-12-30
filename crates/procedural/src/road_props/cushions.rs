//! Crash cushions where a concrete barrier's run begins in front of
//! oncoming traffic: an array of sand-filled plastic barrels (yellow, with
//! black lids, 914 mm across), or a steel crash cushion of telescoping
//! thrie-beam side panels over diaphragms on a ground track, its nose a
//! yellow and black striped face. Sizes in millimetres; a unit is 0.35 m.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::{self, Body, Sweep};
use glam::{DVec2, DVec3};

use super::delineators::lathe;
use super::guardrails::{Rail, rail_profile};
use super::steel::{self, GALVANIZED_MATERIAL, MM, WEATHERED_MATERIAL};
use super::{add, piece, point_at, put, reflective, right_of};
use crate::roads::Piece;

/// What shields a concrete barrier's end from oncoming traffic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cushions {
    #[default]
    None,
    /// An array of sand-filled barrels.
    SandBarrels,
    /// A steel crash cushion of telescoping side panels.
    CrashCushion,
}

/// A sand barrel's outline (radius, height): a narrower foot stepping
/// out a third of the way up, a rib near its top, under a dark lid that
/// overhangs it, domed, with ribs from its middle out.
const BARREL: &[(f64, f64)] = &[
    (0.0, 0.0),
    (385.0, 0.0),
    (400.0, 20.0),
    (405.0, 360.0),
    (420.0, 380.0),
    (448.0, 420.0),
    (452.0, 440.0),
    (452.0, 780.0),
    (462.0, 795.0),
    (462.0, 830.0),
    (452.0, 845.0),
    (452.0, 900.0),
    (440.0, 910.0),
];
const LID: &[(f64, f64)] = &[
    (432.0, 905.0),
    (470.0, 915.0),
    (470.0, 950.0),
    (455.0, 960.0),
    (400.0, 975.0),
    (120.0, 1000.0),
    (0.0, 1005.0),
];
const LID_RIBS: usize = 8;
/// Sides round a barrel, so its outline stays round up close (simpler
/// copies stand in further off).
const BARREL_SIDES: usize = 32;
/// Barrels' spacing, centre to centre, and the gap left before the
/// barrier's end.
const BARREL_PITCH: f64 = 965.0;
const BARREL_GAP: f64 = 150.0;
/// Barrels in each row, from the barrier's end towards the traffic: for a
/// road's edge (the narrow rows ahead) and for a median.
const EDGE_ROWS: [usize; 4] = [3, 3, 2, 1];
const MEDIAN_ROWS: [usize; 3] = [2, 2, 1];

/// A steel cushion's bays (each 915 mm), its width across its panels'
/// crests, the panels' foot and how far each lap reaches.
const BAYS: usize = 6;
const BAY: f64 = 915.0;
const CUSHION_HALF: f64 = 380.0;
const PANEL_FOOT: f64 = 330.0;
const PANEL_LAP: f64 = 70.0;
/// Each panel nearer the barrier stands this much further out, so they
/// telescope.
const PANEL_STEP: f64 = 7.0;
const TRACK: [f64; 2] = [100.0, 60.0];
const TRACK_OUT: f64 = 280.0;
const DIAPHRAGM: [f64; 2] = [295.0, 6.0];
/// How far the nose's cover stands past the panels, its facets round the
/// half turn and its stripes' width (mm, along the round plus up).
const NOSE_OVER: f64 = 40.0;
const NOSE_FACETS: usize = 16;
const NOSE_BAND: f64 = 230.0;
/// The nose plate's thickness.
const NOSE_PLATE: f64 = 12.0;

const BARREL_YELLOW: Color3 = Color3::new(0.96, 0.74, 0.06);
const LID_BLACK: Color3 = Color3::new(0.09, 0.09, 0.1);
const NOSE_YELLOW: Color3 = Color3::new(0.97, 0.78, 0.05);
const NOSE_BLACK: Color3 = Color3::new(0.04, 0.04, 0.04);
const STEEL_TINT: Color3 = Color3::new(0.82, 0.83, 0.84);

/// Where a cushion stands: before a barrier's end at `end` along `open`
/// (units), reaching `toward` (-1: back along the line, +1 on along it),
/// the barrier's middle `middle` units out on `sign`'s right, its road
/// side `toe` units out; the ground `foot` units over the line at an
/// offset. A median's is centred on the barrier.
pub(super) struct Spot<'a> {
    pub open: &'a [DVec3],
    pub length: f64,
    pub end: f64,
    pub toward: f64,
    pub middle: f64,
    pub toe: f64,
    pub sign: f64,
    pub foot: &'a dyn Fn(f64) -> f64,
    pub median: bool,
}

impl Spot<'_> {
    /// The point `ahead` units from the barrier's end towards the traffic
    /// and `out` units out from the line, on the ground. Past the line's
    /// ends it carries on straight.
    fn at(&self, ahead: f64, out: f64) -> DVec3 {
        let along = self.end + self.toward * ahead;
        let clamped = along.clamp(0.0, self.length);
        let (p, way) = point_at(self.open, clamped);
        let right = right_of(way) * self.sign;
        p + way * (along - clamped) + right * out + DVec3::Y * (self.foot)(out)
    }

    /// The way towards the traffic, and out from the line, flat, there.
    fn frame(&self, ahead: f64) -> (DVec3, DVec3) {
        let along = (self.end + self.toward * ahead).clamp(0.0, self.length);
        let (_, way) = point_at(self.open, along);
        (way * self.toward, right_of(way) * self.sign)
    }
}

/// Lays `kind` at `spot` into `out`: SandBarrels and SandBarrelLids, or
/// CrashCushionPanels, CrashCushionFrames, CrashCushionNoses and
/// CrashCushionStripes.
pub(super) fn lay(kind: Cushions, spot: &Spot, out: &mut Vec<Piece>) -> Result<(), String> {
    match kind {
        Cushions::None => {}
        Cushions::SandBarrels => barrels(spot, out),
        Cushions::CrashCushion => crash_cushion(spot, out)?,
    }
    Ok(())
}

fn barrels(spot: &Spot, out: &mut Vec<Piece>) {
    let mut drums = Body::default();
    let mut lids = Body::default();
    let rows: &[usize] = if spot.median {
        &MEDIAN_ROWS
    } else {
        &EDGE_ROWS
    };
    let pitch = BARREL_PITCH * MM;
    for (row, &count) in rows.iter().enumerate() {
        let ahead = (BARREL_GAP + BARREL[3].0) * MM + pitch * row as f64;
        for k in 0..count {
            // A median's rows centred on it; an edge's from its road side
            // out.
            let out_x = if spot.median {
                spot.middle + (k as f64 - (count - 1) as f64 / 2.0) * pitch
            } else {
                spot.toe + BARREL[3].0 * MM + k as f64 * pitch
            };
            let foot = spot.at(ahead, out_x);
            let mut drum = lathe(foot, BARREL, BARREL_SIDES);
            // To collide: an upright octagonal prism round it.
            let ring = |y: f64| {
                (0..8).map(move |i| {
                    let a = std::f64::consts::TAU * i as f64 / 8.0;
                    foot + DVec3::new(a.cos(), 0.0, a.sin()) * (460.0 * MM) + DVec3::Y * (y * MM)
                })
            };
            drum.pieces.push(
                ring(0.0)
                    .chain(ring(1005.0))
                    .map(|p| [p.x as f32, p.y as f32, p.z as f32])
                    .collect(),
            );
            add(&mut drums, drum);
            add(&mut lids, lathe(foot, LID, BARREL_SIDES));
            for k in 0..LID_RIBS {
                let turn = std::f64::consts::TAU * (k as f64 + 0.5) / LID_RIBS as f64;
                let round = DVec3::new(turn.cos(), 0.0, turn.sin());
                let on_lid = |r: f64| {
                    // The lid's slope between its middle and its rim.
                    let y = 1000.0 - 25.0 * (r - 120.0) / 280.0;
                    foot + (round * r + DVec3::Y * (y + 6.0)) * MM
                };
                add(
                    &mut lids,
                    steel::bar(
                        on_lid(130.0),
                        on_lid(395.0),
                        round.cross(DVec3::Y),
                        [12.0 * MM, 8.0 * MM],
                        [12.0 * MM, 8.0 * MM],
                        0.0,
                        0.0,
                    ),
                );
            }
        }
    }
    put(
        out,
        piece("SandBarrels", drums, Material::Plastic, BARREL_YELLOW, true),
    );
    put(
        out,
        piece("SandBarrelLids", lids, Material::Plastic, LID_BLACK, false),
    );
}

fn crash_cushion(spot: &Spot, out: &mut Vec<Piece>) -> Result<(), String> {
    let mut panels = Body::default();
    let mut frames = Body::default();
    let bay = BAY * MM;
    let reach = bay * BAYS as f64;
    let middle = spot.middle;
    let axis = |ahead: f64, up: f64| spot.at(ahead, middle) + DVec3::Y * (up * MM);
    // Two ground rails the bays slide back along, under the panels.
    for out in [-1.0, 1.0] {
        let rail = |ahead: f64| {
            spot.at(ahead, middle + out * TRACK_OUT * MM) + DVec3::Y * (TRACK[1] / 2.0 * MM)
        };
        let half = [TRACK[0] / 2.0 * MM, TRACK[1] / 2.0 * MM];
        let (_, across) = spot.frame(0.0);
        add(
            &mut frames,
            steel::bar(rail(0.0), rail(reach), across, half, half, 4.0 * MM, 0.0),
        );
    }
    let top = PANEL_FOOT + Rail::ThrieBeam.height() / MM;
    for k in 0..=BAYS {
        // A diaphragm across under each lap.
        let ahead = bay * k as f64;
        let (_, across) = spot.frame(ahead);
        add(
            &mut frames,
            steel::bar(
                axis(ahead, TRACK[1]),
                axis(ahead, top - 20.0),
                across,
                [DIAPHRAGM[0] * MM, DIAPHRAGM[1] * MM],
                [DIAPHRAGM[0] * MM, DIAPHRAGM[1] * MM],
                2.0 * MM,
                0.0,
            ),
        );
    }
    for k in 0..BAYS {
        let from = (bay * k as f64 - PANEL_LAP * MM).max(0.0);
        let to = bay * (k + 1) as f64 + PANEL_LAP * MM;
        let line = [axis(from, 0.0), axis(to, 0.0)];
        // The panels nearer the barrier stand further out.
        let half = (CUSHION_HALF + PANEL_STEP * (BAYS - 1 - k) as f64) * MM;
        // A panel each side, its crests outward: unflipped on the line's
        // left, mirrored to its right.
        for flip in [false, true] {
            let outline = rail_profile(Rail::ThrieBeam, -half, PANEL_FOOT * MM);
            let how = Sweep {
                closed: false,
                flip,
                tile: 8.0,
                ..Sweep::default()
            };
            add(&mut panels, profile::sweep(&outline, &line, &how)?);
        }
    }
    // The nose: a yellow cover rounded in plan round the last bay's end,
    // striped yellow and black on the slant towards the traffic.
    let (toward, across) = spot.frame(reach);
    let base = spot.at(reach, middle);
    let (low, high) = (PANEL_FOOT - NOSE_OVER, top + NOSE_OVER);
    let radius = CUSHION_HALF + NOSE_OVER;
    let [yellow, black] = nose(base, toward, across, radius, [low, high]);
    let mut panels = piece(
        "CrashCushionPanels",
        panels,
        Material::Metal,
        STEEL_TINT,
        true,
    );
    panels.variant = GALVANIZED_MATERIAL.to_owned();
    put(out, panels);
    let mut frames = piece(
        "CrashCushionFrames",
        frames,
        Material::Metal,
        STEEL_TINT,
        false,
    );
    frames.variant = WEATHERED_MATERIAL.to_owned();
    put(out, frames);
    put(
        out,
        reflective(piece(
            "CrashCushionNoses",
            yellow,
            Material::Plastic,
            NOSE_YELLOW,
            true,
        )),
    );
    put(
        out,
        piece(
            "CrashCushionStripes",
            black,
            Material::Plastic,
            NOSE_BLACK,
            false,
        ),
    );
    Ok(())
}

/// A half-round nose cover of `radius` (mm) round `base`, reaching
/// `toward`, from `low` to `high` mm up: a bent plate open on top, its
/// outside in diagonal bands of yellow and black, its inside yellow.
/// Gives the yellow and the black.
fn nose(
    base: DVec3,
    toward: DVec3,
    across: DVec3,
    radius: f64,
    [low, high]: [f64; 2],
) -> [Body; 2] {
    let round = |turn: f64| across * turn.cos() + toward * turn.sin();
    let at = |turn: f64, up: f64| base + (round(turn) * radius + DVec3::Y * up) * MM;
    let mut colours = [Body::default(), Body::default()];
    let step = std::f64::consts::PI / NOSE_FACETS as f64;
    for k in 0..NOSE_FACETS {
        let (t0, t1) = (step * k as f64, step * (k + 1) as f64);
        let (s0, s1) = (t0 * radius, t1 * radius);
        let square = [
            DVec2::new(s0, low),
            DVec2::new(s1, low),
            DVec2::new(s1, high),
            DVec2::new(s0, high),
        ];
        let first = ((s0 + low) / NOSE_BAND).floor() as i64;
        let last = ((s1 + high) / NOSE_BAND).floor() as i64;
        for band in first..=last {
            let (from, to) = (band as f64 * NOSE_BAND, (band + 1) as f64 * NOSE_BAND);
            let piece = steel::clip(&steel::clip(&square, 1.0, from), -1.0, -to);
            if piece.len() < 3 {
                continue;
            }
            // Flat across the facet, its normals turning with the round.
            let body = &mut colours[band.rem_euclid(2) as usize];
            let first_corner = body.positions.len() as u32;
            for q in &piece {
                let f = (q.x - s0) / (s1 - s0);
                let p = at(t0, q.y).lerp(at(t1, q.y), f);
                let n = round(t0 + (t1 - t0) * f);
                body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
                body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
                body.uvs.push([0.0, 0.0]);
            }
            // The fan anticlockwise from outside.
            let (a, b, c) = (
                DVec3::from(body.positions[first_corner as usize].map(f64::from)),
                DVec3::from(body.positions[first_corner as usize + 1].map(f64::from)),
                DVec3::from(body.positions[first_corner as usize + 2].map(f64::from)),
            );
            let flipped = (b - a).cross(c - a).dot(round((t0 + t1) / 2.0)) < 0.0;
            for j in 1..piece.len() as u32 - 1 {
                let (u, v) = (first_corner + j, first_corner + j + 1);
                if flipped {
                    body.indices.extend([first_corner, v, u]);
                } else {
                    body.indices.extend([first_corner, u, v]);
                }
            }
        }
    }
    let [mut yellow, black] = colours;
    // A bent plate open on top: its inside yellow, its thickness showing
    // round its top and bottom edges and at its two ends.
    let inner = radius - NOSE_PLATE;
    let inside = |turn: f64, up: f64| base + (round(turn) * inner + DVec3::Y * up) * MM;
    for k in 0..NOSE_FACETS {
        let (t0, t1) = (step * k as f64, step * (k + 1) as f64);
        let (n0, n1) = (-round(t0), -round(t1));
        quad(
            &mut yellow,
            [
                inside(t0, low),
                inside(t1, low),
                inside(t1, high),
                inside(t0, high),
            ],
            [n0, n1, n1, n0],
        );
        for (up, n) in [(high, DVec3::Y), (low, -DVec3::Y)] {
            quad(
                &mut yellow,
                [at(t0, up), at(t1, up), inside(t1, up), inside(t0, up)],
                [n; 4],
            );
        }
    }
    for turn in [0.0, std::f64::consts::PI] {
        quad(
            &mut yellow,
            [
                at(turn, low),
                inside(turn, low),
                inside(turn, high),
                at(turn, high),
            ],
            [-toward; 4],
        );
    }
    let arc =
        |up: f64| -> Vec<DVec3> { (0..=NOSE_FACETS).map(|k| at(step * k as f64, up)).collect() };
    yellow.pieces.push(
        arc(high)
            .iter()
            .chain(&arc(low))
            .map(|p| [p.x as f32, p.y as f32, p.z as f32])
            .collect(),
    );
    [yellow, black]
}

/// A flat quad `points` with a normal at each corner, wound anticlockwise
/// seen from the side its normals face.
fn quad(body: &mut Body, points: [DVec3; 4], normals: [DVec3; 4]) {
    let first = body.positions.len() as u32;
    for (p, n) in points.iter().zip(&normals) {
        body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
        body.normals.push([n.x as f32, n.y as f32, n.z as f32]);
        body.uvs.push([0.0, 0.0]);
    }
    let facing = normals.iter().copied().sum::<DVec3>();
    let wound = (points[1] - points[0]).cross(points[2] - points[0]);
    if wound.dot(facing) >= 0.0 {
        body.indices
            .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    } else {
        body.indices
            .extend([first, first + 2, first + 1, first, first + 3, first + 2]);
    }
}
