//! Overhead sign gantries over a road: a four-chord box truss on two end
//! frames spanning the whole road (a sign bridge), or on one frame
//! reaching over the right-hand lanes (a cantilever), each frame two
//! round columns braced together on a concrete pedestal. A catwalk with
//! its rail can run along the truss's front. Sizes are real ones, in
//! millimetres ([`MM`]) like the other roadside hardware.
//!
//! What hangs on a gantry (lane control signals, message boards) is laid
//! by the signs kit, from [`gantry_mounts`]: points on the front of the
//! truss's bottom chord over each lane's middle.

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::DVec3;

use super::delineators::lathe;
use super::steel::{self, GALVANIZED_MATERIAL, MM, WEATHERED_MATERIAL};
use super::{
    BURY, PRECAST_CONCRETE_MATERIAL, PropSettings, SHOULDER, add, barrier_anchor, barrier_depth,
    base, opened, piece, point_at, put, right_of, side_cuts,
};
use crate::junctions::Cuts;
use crate::paths::{PathSettings, SURFACE_RISE};
use crate::roads::{Piece, lane_centres};

/// What spans a TerrainPath overhead, every `GantrySpacing` along it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Gantries {
    #[default]
    None,
    /// A truss across the whole road on a frame each side.
    SignBridge,
    /// A truss on a frame on the right-hand side, reaching over that
    /// side's lanes to the middle of the road.
    Cantilever,
}

/// A place on a gantry's truss to hang a sign from: one over the middle
/// of each lane the gantry serves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GantryMount {
    /// The point on the front face of the truss's bottom chord (the face
    /// toward the lane's traffic), at the chord's middle height, over the
    /// lane's middle. World units.
    pub at: DVec3,
    /// The truss's direction, level, pointing to the road's right (seen
    /// going along its line).
    pub along: DVec3,
    /// Level, out of the front face toward the traffic the lane carries:
    /// the way a sign hung there faces.
    pub facing: DVec3,
    /// Units from the road's surface to the bottom chord's underside.
    pub clearance: f64,
    pub lane: GantryLane,
}

/// The lane under a [`GantryMount`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GantryLane {
    /// 0 for the traffic going along the road's line (on its right), 1
    /// for the traffic coming back (on its left).
    pub way: usize,
    /// The lane's number in its way, 0 next to the middle of the road
    /// (the fast lane), counting out to the shoulder.
    pub index: usize,
    /// Units from the road's line to the lane's middle, to the right
    /// positive.
    pub centre: f64,
}

/// The bottom chord's underside over the road's crown (6.4 m, so an
/// 18 in sign head hung under it stays over 17 ft).
const CLEARANCE: f64 = 6400.0;
/// The truss's outside depth (top to bottom) and width (front to back),
/// its chords' radius (114 mm tubes), its web's verticals and diagonals
/// (76 and 60 mm tubes), and the panel length its web divides it into.
const DEPTH: f64 = 1500.0;
const WIDTH: f64 = 1200.0;
const CHORD: f64 = 57.0;
const VERTICAL: f64 = 38.0;
const DIAGONAL: f64 = 30.0;
const PANEL: f64 = 1500.0;
/// An end frame's columns (219 mm tubes), how far they stand over the top
/// chord's middle, the bracing between them (89 mm tubes), and the clamps
/// where the chords meet them.
const COLUMN: f64 = 110.0;
const COLUMN_OVER: f64 = 250.0;
const BRACING: f64 = 44.0;
/// The end frames' bracing bays: about this tall.
const BAY: f64 = 950.0;
const CLAMP: [f64; 2] = [20.0, 280.0];
/// The pedestal each frame stands on: across the road, along it, and its
/// height over the ground. Each column's base plate: half its side, its
/// thickness, and the anchor bolts' distance from the column's middle.
const PEDESTAL: [f64; 3] = [1000.0, 2000.0, 750.0];
const PLATE: [f64; 3] = [280.0, 40.0, 200.0];
/// Units between a barrier's back and a pedestal behind it (about 0.9 m).
const BEHIND_BARRIER: f64 = 2.5;
/// Units right of the road's line a cantilever's truss reaches to.
const CANTILEVER_TIP: f64 = 1.0;
/// The catwalk: its floor's top under the bottom chord's underside (so
/// its rail's top just reaches a message board's foot), the floor's
/// width out from under the front chord and its thickness; the rail's
/// height, its middle rail's, the rails' and posts' radius, and the toe
/// board's height.
const WALK_UNDER: f64 = 1000.0;
const WALK: [f64; 2] = [1000.0, 30.0];
const RAIL: [f64; 4] = [1070.0, 530.0, 21.0, 100.0];
/// How far the catwalk's outer edge stands in front of the truss's front
/// face, mm: lane signals hang in front of it.
pub(super) const WALK_OUT: f64 = WALK[0] - 100.0;
/// At most this many gantries a road.
const MOST: usize = 32;
/// Units each side of a gantry clear of streetlights and edge posts.
pub(super) const CLEAR: f64 = 8.0;

const STEEL_TINT: Color3 = Color3::new(0.8, 0.81, 0.82);
const CONCRETE: Color3 = Color3::new(0.72, 0.71, 0.68);

/// Where a gantry stands: the crown of the road under it, the road's way
/// and right there (level), the frames' feet (units right of the line,
/// and their ground's height), and where its truss runs from and to
/// (units right of the line).
struct Gantry {
    crown: DVec3,
    way: DVec3,
    right: DVec3,
    legs: Vec<(f64, f64)>,
    from: f64,
    to: f64,
}

/// Units along the road's line (`length` long) its gantries stand at:
/// every `GantrySpacing`, the first half a spacing in, none at a junction
/// or on a bridge.
pub(super) fn spots(props: &PropSettings, length: f64, cuts: &Cuts) -> Vec<f64> {
    let mut out = Vec::new();
    if props.gantries == Gantries::None || length < 10.0 {
        return out;
    }
    let spacing = props.gantry_spacing;
    let mut gone = side_cuts(cuts, 0);
    gone.extend(side_cuts(cuts, 1));
    gone.extend_from_slice(&props.light_gaps);
    let mut at = (spacing / 2.0).min(length / 2.0);
    while at <= length - 5.0 && out.len() < MOST {
        if gone.iter().all(|&(a, b)| at < a - 3.0 || at > b + 3.0) {
            out.push(at);
        }
        at += spacing;
    }
    out
}

/// Units from the line to the middle of a frame's pedestal on `side`:
/// behind a barrier, or clear of the curb or shoulder.
pub(super) fn leg_anchor(path: &PathSettings, props: &PropSettings, side: usize) -> f64 {
    let half = f64::from(path.width) / 2.0;
    let span = f64::from(path.span());
    let clear = if props.barrier_on(side) {
        // Clear of the barrier's give when it's hit.
        barrier_anchor(path) + barrier_depth(props.barrier) + BEHIND_BARRIER
    } else if span > half + 1e-6 {
        span + 0.5
    } else {
        half + SHOULDER + 1.0
    };
    clear + PEDESTAL[0] / 2.0 * MM
}

/// Whether a gantry has a frame on `side`.
pub(super) fn has_leg(gantries: Gantries, side: usize) -> bool {
    match gantries {
        Gantries::None => false,
        Gantries::SignBridge => true,
        Gantries::Cantilever => side == 0,
    }
}

/// Units from the line to the outside of a frame's pedestal on `side`.
pub(super) fn reach(path: &PathSettings, props: &PropSettings, side: usize) -> f64 {
    leg_anchor(path, props, side) + PEDESTAL[0] / 2.0 * MM
}

fn gantries(
    path: &PathSettings,
    props: &PropSettings,
    line: &[DVec3],
    ring: bool,
    cuts: &Cuts,
) -> Vec<Gantry> {
    if line.len() < 2 {
        return Vec::new();
    }
    let (open, length) = opened(line, ring);
    spots(props, length, cuts)
        .into_iter()
        .map(|at| {
            let (p, way) = point_at(&open, at);
            let right = right_of(way);
            let mut legs = Vec::new();
            for side in 0..2 {
                if has_leg(props.gantries, side) {
                    let away = leg_anchor(path, props, side);
                    let sign = if side == 0 { 1.0 } else { -1.0 };
                    legs.push((away * sign, p.y + base(path, away)));
                }
            }
            let from = legs[0].0;
            let to = legs.get(1).map_or(CANTILEVER_TIP, |leg| leg.0);
            Gantry {
                crown: p + DVec3::Y * f64::from(SURFACE_RISE),
                way,
                right,
                legs,
                from,
                to,
            }
        })
        .collect()
}

impl Gantry {
    /// The point `x` units right of the line, `y` mm over the crown and
    /// `z` mm along the road.
    fn at(&self, x: f64, y: f64, z: f64) -> DVec3 {
        self.crown + self.right * x + DVec3::Y * (y * MM) + self.way * (z * MM)
    }
}

/// The places to hang signs on `path`'s gantries (laid along `line`, as
/// [`pieces`](super::pieces) lays them, less what `cuts` leaves out): one
/// over each lane a gantry serves, the right-hand way's on the truss's
/// front (facing traffic coming along the line), the left-hand way's on
/// its back. A cantilever serves only the right-hand way.
pub fn gantry_mounts(
    path: &PathSettings,
    props: &PropSettings,
    line: &[DVec3],
    ring: bool,
    cuts: &Cuts,
) -> Vec<GantryMount> {
    let centres = lane_centres(path);
    let mut out = Vec::new();
    let chord_y = CLEARANCE + CHORD;
    for gantry in gantries(path, props, line, ring, cuts) {
        for way in 0..2 {
            if way == 1 && props.gantries == Gantries::Cantilever {
                continue;
            }
            // Traffic on the right goes along the line, so its signs face
            // back down it.
            let (sign, facing) = if way == 0 {
                (1.0, -gantry.way)
            } else {
                (-1.0, gantry.way)
            };
            for (index, &centre) in centres.iter().enumerate() {
                let centre = centre * sign;
                let face_z = WIDTH / 2.0 * if way == 0 { -1.0 } else { 1.0 };
                out.push(GantryMount {
                    at: gantry.at(centre, chord_y, face_z),
                    along: gantry.right,
                    facing,
                    clearance: CLEARANCE * MM - f64::from(path.ground_offset(centre.abs() as f32)),
                    lane: GantryLane { way, index, centre },
                });
            }
        }
    }
    out
}

/// A round tube from `a` to `b`, `radius` mm, `sides` round, open at its
/// ends (they meet other steel): shaded smooth round it, its texture's U
/// round it and V along it.
fn tube(a: DVec3, b: DVec3, radius: f64, sides: usize) -> Body {
    let mut body = Body::default();
    let long = b - a;
    let length = long.length();
    if length < 1e-9 {
        return body;
    }
    let d = long / length;
    let u = d.any_orthonormal_vector();
    let w = d.cross(u);
    let r = radius * MM;
    for k in 0..=sides {
        let turn = std::f64::consts::TAU * k as f64 / sides as f64;
        // Round from `w` to `u` so the quads below face out.
        let out = w * turn.cos() + u * turn.sin();
        for (end, v) in [(a, 0.0), (b, length)] {
            let p = end + out * r;
            body.positions.push([p.x as f32, p.y as f32, p.z as f32]);
            body.normals
                .push([out.x as f32, out.y as f32, out.z as f32]);
            body.uvs.push([(turn * r / 8.0) as f32, (-v / 8.0) as f32]);
        }
    }
    for k in 0..sides as u32 {
        let (a0, b0, a1, b1) = (2 * k, 2 * k + 1, 2 * k + 2, 2 * k + 3);
        body.indices.extend([a0, b0, a1, a1, b0, b1]);
    }
    body
}

/// A convex hull, the box from `low` to `high` (x units right, y mm up,
/// z mm along) on `gantry`.
fn hull(gantry: &Gantry, x: [f64; 2], y: [f64; 2], z: [f64; 2]) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    for &xs in &x {
        for &ys in &y {
            for &zs in &z {
                let p = gantry.at(xs, ys, zs);
                out.push([p.x as f32, p.y as f32, p.z as f32]);
            }
        }
    }
    out
}

/// `path`'s gantries' pieces: GantryFrames (the trusses and their
/// columns, galvanized), GantryBases (the concrete pedestals),
/// GantryBolts (base plates, nuts and clamps, weathered) and, with
/// `GantryCatwalk`, GantryCatwalks.
pub(super) fn pieces(
    path: &PathSettings,
    props: &PropSettings,
    line: &[DVec3],
    ring: bool,
    cuts: &Cuts,
    out: &mut Vec<Piece>,
) {
    for gantry in gantries(path, props, line, ring, cuts) {
        gantry_pieces(&gantry, props.gantry_catwalk, out);
    }
}

fn gantry_pieces(g: &Gantry, catwalk: bool, out: &mut Vec<Piece>) {
    let mut frame = Body::default();
    let mut bolts = Body::default();
    let mut bases = Body::default();
    let (yb, yt) = (CLEARANCE + CHORD, CLEARANCE + DEPTH - CHORD);
    let (zf, zb) = (-(WIDTH / 2.0 - CHORD), WIDTH / 2.0 - CHORD);
    let (from, to) = (g.from, g.to);
    // The four chords.
    for y in [yb, yt] {
        for z in [zf, zb] {
            add(
                &mut frame,
                tube(g.at(from, y, z), g.at(to, y, z), CHORD, 12),
            );
        }
    }
    // The web: panels of verticals, diagonals and cross pieces on all
    // four faces, the diagonals turning at the middle.
    let panels = (((from - to).abs() / (PANEL * MM)).round() as usize).max(2);
    let x = |k: usize| from + (to - from) * k as f64 / panels as f64;
    let tip = g.legs.len() == 1;
    for k in 0..=panels {
        let inside = k > 0 && (k < panels || tip);
        for z in [zf, zb] {
            if inside {
                add(
                    &mut frame,
                    tube(g.at(x(k), yb, z), g.at(x(k), yt, z), VERTICAL, 8),
                );
            }
        }
        for y in [yb, yt] {
            add(
                &mut frame,
                tube(g.at(x(k), y, zf), g.at(x(k), y, zb), VERTICAL, 8),
            );
        }
        if k == panels {
            break;
        }
        let rising = k < panels / 2 || tip;
        let (y0, y1) = if rising { (yb, yt) } else { (yt, yb) };
        for z in [zf, zb] {
            add(
                &mut frame,
                tube(g.at(x(k), y0, z), g.at(x(k + 1), y1, z), DIAGONAL, 8),
            );
        }
        let (z0, z1) = if k % 2 == 0 { (zf, zb) } else { (zb, zf) };
        for y in [yb, yt] {
            add(
                &mut frame,
                tube(g.at(x(k), y, z0), g.at(x(k + 1), y, z1), DIAGONAL, 8),
            );
        }
    }
    if tip {
        // The cantilever's end closed with a diagonal across it.
        add(
            &mut frame,
            tube(g.at(to, yb, zf), g.at(to, yt, zb), DIAGONAL, 8),
        );
    }
    frame.pieces.clear();
    let ends = [from.min(to), from.max(to)];
    frame.pieces.push(hull(
        g,
        ends,
        [CLEARANCE, CLEARANCE + DEPTH],
        [-WIDTH / 2.0, WIDTH / 2.0],
    ));
    // The end frames, each two columns braced together on a pedestal.
    for &(x0, ground) in &g.legs {
        let foot = g.crown + g.right * x0;
        let foot = DVec3::new(foot.x, ground, foot.z);
        let pedestal_top = foot + DVec3::Y * (PEDESTAL[2] * MM);
        add(
            &mut bases,
            steel::bar(
                foot - DVec3::Y * BURY,
                pedestal_top,
                g.right,
                [PEDESTAL[0] / 2.0 * MM, PEDESTAL[1] / 2.0 * MM],
                [PEDESTAL[0] / 2.0 * MM, PEDESTAL[1] / 2.0 * MM],
                50.0 * MM,
                0.0,
            ),
        );
        let [plate, thick, bolt] = PLATE;
        let column_from = pedestal_top + DVec3::Y * (thick * MM);
        let top = g.at(x0, yt + COLUMN_OVER, 0.0).y;
        // Mm over the crown the columns start at.
        let low = (column_from.y - g.crown.y) / MM;
        for z in [zf, zb] {
            let on = |y: f64| g.at(x0, y, z);
            let at = DVec3::new(on(0.0).x, 0.0, on(0.0).z);
            let plate_at = DVec3::new(at.x, pedestal_top.y, at.z);
            add(
                &mut bolts,
                steel::bar(
                    plate_at,
                    plate_at + DVec3::Y * (thick * MM),
                    g.right,
                    [plate * MM; 2],
                    [plate * MM; 2],
                    4.0 * MM,
                    0.0,
                ),
            );
            for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let nut =
                    DVec3::new(at.x, column_from.y, at.z) + (g.right * a + g.way * b) * (bolt * MM);
                add(
                    &mut bolts,
                    lathe(nut, &[(34.0, 0.0), (34.0, 42.0), (0.0, 42.0)], 6),
                );
                add(
                    &mut bolts,
                    lathe(nut, &[(16.0, 42.0), (16.0, 85.0), (0.0, 85.0)], 8),
                );
            }
            let base_y = column_from.y;
            add(
                &mut frame,
                tube(
                    DVec3::new(at.x, base_y, at.z),
                    DVec3::new(at.x, top, at.z),
                    COLUMN,
                    16,
                ),
            );
            // Its cap, and clamps where the chords meet it.
            let cap = DVec3::new(at.x, top, at.z);
            add(
                &mut bolts,
                steel::bar(
                    cap,
                    cap + DVec3::Y * (20.0 * MM),
                    g.right,
                    [(COLUMN + 30.0) * MM; 2],
                    [(COLUMN + 30.0) * MM; 2],
                    4.0 * MM,
                    0.0,
                ),
            );
            for y in [yb, yt] {
                let mid = on(y);
                let band = DVec3::new(at.x, mid.y - CLAMP[1] / 2.0 * MM, at.z);
                add(
                    &mut bolts,
                    lathe(
                        band,
                        &[
                            (COLUMN + CLAMP[0], 0.0),
                            (COLUMN + CLAMP[0], CLAMP[1]),
                            (COLUMN, CLAMP[1]),
                        ],
                        16,
                    ),
                );
            }
        }
        // Bracing between the two columns: rungs and diagonals up to the
        // bottom chord (the truss's own web takes it from there).
        let rise = yb - (low + 500.0);
        let bays = ((rise / BAY).round() as usize).max(1);
        let level = |k: usize| low + 500.0 + rise * k as f64 / bays as f64;
        for k in 0..bays {
            add(
                &mut frame,
                tube(g.at(x0, level(k), zf), g.at(x0, level(k), zb), BRACING, 8),
            );
            let (z0, z1) = if k % 2 == 0 { (zf, zb) } else { (zb, zf) };
            add(
                &mut frame,
                tube(
                    g.at(x0, level(k), z0),
                    g.at(x0, level(k + 1), z1),
                    BRACING,
                    8,
                ),
            );
        }
        add(
            &mut frame,
            tube(g.at(x0, yb, zb), g.at(x0, yt, zf), BRACING, 8),
        );
        let side = COLUMN * MM;
        frame.pieces.push(hull(
            g,
            [x0 - side, x0 + side],
            [low, yt + COLUMN_OVER],
            [zf - COLUMN, zb + COLUMN],
        ));
    }
    let mut frame = piece("GantryFrames", frame, Material::Metal, STEEL_TINT, true);
    frame.variant = GALVANIZED_MATERIAL.to_owned();
    put(out, frame);
    let mut bases = piece("GantryBases", bases, Material::Concrete, CONCRETE, true);
    bases.variant = PRECAST_CONCRETE_MATERIAL.to_owned();
    put(out, bases);
    let mut bolts = piece("GantryBolts", bolts, Material::Metal, STEEL_TINT, false);
    bolts.variant = WEATHERED_MATERIAL.to_owned();
    put(out, bolts);
    if catwalk {
        let walk = catwalk_body(g, panels, &x);
        let mut walk = piece("GantryCatwalks", walk, Material::Metal, STEEL_TINT, true);
        walk.variant = GALVANIZED_MATERIAL.to_owned();
        put(out, walk);
    }
}

/// The catwalk along `g`'s front, under its bottom chord: a floor on
/// brackets hung from both bottom chords at each panel point, and a rail
/// with a toe board along its outer edge.
fn catwalk_body(g: &Gantry, panels: usize, x: &dyn Fn(usize) -> f64) -> Body {
    let mut body = Body::default();
    let (yb, zf, zb) = (
        CLEARANCE + CHORD,
        -(WIDTH / 2.0 - CHORD),
        WIDTH / 2.0 - CHORD,
    );
    let [width, thick] = WALK;
    let [rail_top, rail_mid, rail, toe] = RAIL;
    let floor = CLEARANCE - WALK_UNDER;
    let (inner, outer) = (zf + 100.0, -(WIDTH / 2.0) - width + 100.0);
    // Clear of the columns at a frame's end.
    let clear = (COLUMN + 60.0) * MM;
    let toward = (g.to - g.from).signum();
    let start = g.from + toward * clear;
    let end = if g.legs.len() == 2 {
        g.to - toward * clear
    } else {
        g.to
    };
    let slab = |x0: f64, x1: f64, y: [f64; 2], z: [f64; 2]| {
        let (ym, zm) = ((y[0] + y[1]) / 2.0, (z[0] + z[1]) / 2.0);
        steel::bar(
            g.at(x0, ym, zm),
            g.at(x1, ym, zm),
            DVec3::Y,
            [(y[1] - y[0]) / 2.0 * MM, (z[1] - z[0]).abs() / 2.0 * MM],
            [(y[1] - y[0]) / 2.0 * MM, (z[1] - z[0]).abs() / 2.0 * MM],
            3.0 * MM,
            0.0,
        )
    };
    add(
        &mut body,
        slab(start, end, [floor - thick, floor], [outer, inner]),
    );
    // The toe board.
    add(
        &mut body,
        slab(start, end, [floor, floor + toe], [outer, outer + 6.0]),
    );
    // Posts at the ends and each panel point between.
    let mut posts = vec![start, end];
    posts.extend(
        (1..panels)
            .map(x)
            .filter(|p| (p - start) * toward > 0.0 && (end - p) * toward > 0.0),
    );
    let post_z = outer + rail + 6.0;
    for &p in &posts {
        add(
            &mut body,
            tube(
                g.at(p, floor, post_z),
                g.at(p, floor + rail_top, post_z),
                rail,
                8,
            ),
        );
        // The bracket under the floor, and its hangers up to the chords.
        let under = floor - thick - 30.0;
        add(
            &mut body,
            slab(
                p - 25.0 * MM,
                p + 25.0 * MM,
                [under - 30.0, under + 30.0],
                [outer, zb],
            ),
        );
        for z in [zf, zb] {
            add(
                &mut body,
                tube(g.at(p, under, z), g.at(p, yb - CHORD, z), 20.0, 8),
            );
        }
    }
    for y in [rail_mid, rail_top] {
        add(
            &mut body,
            tube(
                g.at(start, floor + y, post_z),
                g.at(end, floor + y, post_z),
                rail,
                8,
            ),
        );
    }
    body
}
