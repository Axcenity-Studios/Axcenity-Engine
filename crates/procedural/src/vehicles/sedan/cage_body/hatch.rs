//! A hatchback's back as its own patch of the cage.
//!
//! The sedan's grid wraps its stations round the tail to the middle, so
//! its rows have to turn a quarter turn on the middle plane over the
//! tail, and its cells fold to a point there: on a boot lid that point
//! hides, but up a hatch's glass it shows as a crease in the middle of the
//! roof's back edge, whatever the points round it are set to. Here the
//! side's grid ends at the back's outline instead (its last column runs
//! where the back turns into the corner, up the back glass's edge and
//! across the roof's back edge), and the back is a grid of its own: its rows level cuts across
//! the back, each the side's row of the same height carried on round the
//! corner (the sill's crease becomes the bumper's lower edge, the lower
//! fold the bumper's top, the shoulder the tailgate's fold, the glass's
//! foot the glass's foot), its columns up the back. Where the two meet
//! at the corners, three faces meet at a point, as a box's corner does
//! (under the floor, and on the roof's back edge), and the whole cage is
//! subdivided as one (see [`quad_cage`]).
//!
//! The back's curves are traced from photographs: its middle's profile
//! from the side photograph's outline (scaled by its wheel centres),
//! across it from the rear ones.

use glam::{DVec2, DVec3};

use super::super::super::quad_cage::{Patch, QuadCage, grid_patch};
use super::super::super::shell::{self, Grid, Region, curve, skin_with};
use super::super::super::wheel::beam;
use super::super::super::{Look, Mesh};
use super::{
    FRONT_END, ROW_CREASES, ROWS, Shape, Station, Surface, cut_arches, lips, panel, side_column,
    smoothstep, wells,
};

/// A body's two ends, each its own patch.
pub struct Ends {
    pub front: Front,
    pub back: Back,
}

/// The five-door hatchback's.
pub const ENDS: Ends = Ends {
    front: FRONT,
    back: BACK,
};

/// A nose as its own patch, the side's grid starting at its outline: its
/// rows level cuts across the face (the bumper's lower edge, the bumper's
/// top, the bonnet's front edge), each the side's row 3 higher at the
/// corner; the bonnet behind its front edge the side's rows over the top,
/// run on forward from the windscreen's foot as one even grid.
pub struct Front {
    /// The nose's outline, the side's first column: across the bumper's
    /// lower edge from the middle to its corner (rows 0 to 3), up the
    /// nose's corner to the bonnet's front corner (13), across the
    /// bonnet's front edge to the middle (16).
    pub outline: [DVec3; ROWS],
    /// The nose's middle, its rows 1 to 9 (Z, height).
    pub middle: [DVec2; FRONT_ROWS - 2],
    /// How far back each column across the face is in plan, as a share
    /// of the way from the middle back to the outline (the first, the
    /// middle's, 0): nearly flat across the middle, then sweeping back
    /// to the corner.
    pub plan: [f64; END_COLUMNS - 1],
    /// The sharpness across each of the nose's rows, 0 (the bumper's
    /// lower edge) to 10 (the bonnet's front edge).
    pub creases: [f64; FRONT_ROWS],
    /// The bonnet's middle, from its front edge back to the windscreen's
    /// foot (Z, height).
    pub bonnet: &'static [(f64, f64)],
    /// The sharpness up the nose's corner, from the bumper's lower edge
    /// to the headlamp's foot.
    pub corner_crease: f64,
    /// Where the windscreen meets the bonnet, and the sharpness across
    /// it there, held out to the pillars.
    pub cowl: f64,
    pub windscreen_crease: f64,
}

/// The hatchback's nose, traced from the photographs: from above
/// nearly flat across the middle two thirds, then a clear corner under
/// the headlamp a quarter of a metre ahead of the wheel; from the side a
/// face standing nearly upright up to the bonnet's front edge, and the
/// bonnet nearly level back to the windscreen's foot, where the glass
/// rises at about 30°.
pub const FRONT: Front = Front {
    outline: [
        DVec3::new(0.0, 0.22, -2.245),
        DVec3::new(0.33, 0.22, -2.235),
        DVec3::new(0.60, 0.222, -2.125),
        DVec3::new(0.75, 0.228, -1.965),
        DVec3::new(0.79, 0.30, -1.995),
        DVec3::new(0.81, 0.40, -2.01),
        DVec3::new(0.82, 0.50, -2.015),
        DVec3::new(0.825, 0.625, -2.01),
        DVec3::new(0.82, 0.72, -2.0),
        DVec3::new(0.81, 0.775, -1.985),
        DVec3::new(0.80, 0.81, -1.97),
        DVec3::new(0.785, 0.83, -1.952),
        DVec3::new(0.765, 0.845, -1.932),
        DVec3::new(0.74, 0.855, -1.91),
        DVec3::new(0.60, 0.858, -2.09),
        DVec3::new(0.33, 0.86, -2.235),
        DVec3::new(0.0, 0.86, -2.25),
    ],
    middle: [
        DVec2::new(-2.30, 0.29),
        DVec2::new(-2.31, 0.38),
        DVec2::new(-2.31, 0.47),
        DVec2::new(-2.30, 0.59),
        DVec2::new(-2.29, 0.645),
        DVec2::new(-2.28, 0.70),
        DVec2::new(-2.27, 0.745),
        DVec2::new(-2.26, 0.785),
        DVec2::new(-2.255, 0.83),
    ],
    plan: [0.0, 0.05, 0.5],
    creases: [3.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 0.0, 0.0, 3.0],
    corner_crease: 3.0,
    bonnet: &[
        (-2.25, 0.86),
        (-2.0, 0.89),
        (-1.8, 0.912),
        (-1.6, 0.935),
        (-1.4, 0.952),
        (-1.2, 0.975),
        (-1.05, 0.99),
    ],
    cowl: -1.05,
    windscreen_crease: 3.0,
};

/// The nose's rows: 0 the bumper's lower edge to 10 the bonnet's front
/// edge, each the side's row 3 higher at the corner.
const FRONT_ROWS: usize = 11;
/// Across the nose and the back: 0 the middle, 3 the outline.
const END_COLUMNS: usize = 4;

/// A hatchback's back.
pub struct Back {
    /// Where the side ends and the corner round to the back begins.
    pub side_end: f64,
    /// The back's outline, the side's last column: across the bumper's
    /// lower edge from the middle to its corner (rows 0 to 3), up the
    /// edge where the back turns into the corner to the glass's foot (to
    /// row 10), up the glass's edge to the roof's corner (13), and across
    /// the roof's back edge to the middle (16).
    pub outline: [DVec3; ROWS],
    /// How far ahead of the outline the side's column before it runs, up
    /// the pillar from the shoulder and over the roof.
    pub pillar_lead: f64,
    /// The back's middle, its rows 1 to 9 (Z, height): the bumper's face
    /// and top, the tailgate's foot behind it, the fold, the tailgate
    /// over it, the glass's foot, up the glass.
    pub middle: [DVec2; BACK_ROWS - 2],
    /// How far forward of the middle the back's columns between it and
    /// the outline are (the back's curve in plan); the last is unused.
    pub plan: [f64; END_COLUMNS - 1],
    /// The sharpness across each of the back's rows, 0 (the bumper's
    /// lower edge) to 10 (the roof's back edge).
    pub creases: [f64; BACK_ROWS],
    /// The sharpness up the outline from the fold (row 7) to the roof's
    /// corner: the tailgate's and the back glass's edge, so the glass's
    /// foot turns down at the corners into the fold, where the tail lamps
    /// sit, instead of ending on the pillar.
    pub edge_crease: f64,
    /// Over these Z the side's rows from the shoulder to the roof rail
    /// give way to one curve, so the last pillar flows into the shoulder
    /// with no ledge under it.
    pub pillar: (f64, f64),
    /// How far out the side glass's foot comes toward the line from the
    /// shoulder up the glass (1 flush with it).
    pub flush: f64,
}

/// The five-door hatchback's.
pub const BACK: Back = Back {
    side_end: 1.84,
    outline: [
        DVec3::new(0.0, 0.31, 2.035),
        DVec3::new(0.253, 0.31, 2.033),
        DVec3::new(0.507, 0.31, 2.024),
        DVec3::new(0.76, 0.31, 1.99),
        DVec3::new(0.79, 0.45, 2.035),
        DVec3::new(0.79, 0.60, 2.028),
        DVec3::new(0.765, 0.635, 1.975),
        DVec3::new(0.78, 0.90, 1.958),
        DVec3::new(0.779, 0.915, 1.954),
        DVec3::new(0.775, 0.93, 1.95),
        DVec3::new(0.765, 0.95, 1.946),
        DVec3::new(0.715, 1.12, 1.88),
        DVec3::new(0.645, 1.335, 1.778),
        DVec3::new(0.615, 1.375, 1.752),
        DVec3::new(0.41, 1.425, 1.738),
        DVec3::new(0.205, 1.432, 1.734),
        DVec3::new(0.0, 1.434, 1.732),
    ],
    pillar_lead: 0.12,
    middle: [
        DVec2::new(2.085, 0.45),
        DVec2::new(2.078, 0.60),
        DVec2::new(2.025, 0.635),
        DVec2::new(2.008, 0.90),
        DVec2::new(1.995, 0.945),
        DVec2::new(1.982, 0.985),
        DVec2::new(1.968, 1.02),
        DVec2::new(1.89, 1.165),
        DVec2::new(1.788, 1.335),
    ],
    plan: [0.004, 0.018, 0.0],
    creases: [3.0, 0.0, 3.5, 1.0, 5.0, 0.0, 0.0, 1.5, 0.0, 0.0, 3.0],
    edge_crease: 1.5,
    pillar: (1.45, 1.66),
    flush: 0.6,
};

/// The back's rows: 0 the bumper's lower edge to 10 the roof's back
/// edge, each the side's row 3 higher at the corner.
const BACK_ROWS: usize = 11;
/// The side's end columns' rows an end's outer column is: from row 3
/// (the bumper's lower corner) to row 13 (the bonnet's or roof's
/// corner).
const OUTER_FROM: usize = 3;
/// The side's stations from the nose's outline (0) to the windscreen's
/// foot: over them the side's rows across the top are the bonnet's.
const BONNET_STATIONS: usize = 7;

/// The side's stations, the nose's outline to the back's (each outline
/// stands at the side's end beside it).
fn stations(shape: &Shape, back: &Back) -> Vec<Station> {
    let cowl = FRONT.cowl;
    [
        FRONT_END, FRONT_END, -1.70, -1.55, -1.38, -1.21, cowl, -0.85, -0.65, -0.45, -0.24, 0.0,
        0.30, 0.60,
    ]
    .iter()
    .chain(shape.rear_stations)
    .chain([back.side_end, back.side_end].iter())
    .map(|&z| Station::Side(z))
    .collect()
}

/// How far ahead of the windscreen's foot the wing's rows between its
/// top and the bonnet's edge have opened out down the wing (1 fully).
fn wing_open(z: f64) -> f64 {
    1.0 - smoothstep(FRONT.cowl - 0.25, FRONT.cowl - 0.02, z)
}

/// The side's column at `z`, its last pillar flowing into the shoulder:
/// toward the back the rows between the shoulder's crease and the roof
/// rail's radius give way to one curve, rounding in from the crease and
/// up the pillar, each row at the height of the back's outline's same
/// row, so they run on level round the corner. Ahead of the windscreen
/// the side glass's rows (which close up on the bonnet's edge there) open
/// out down the top of the wing, so they meet the nose's rows round its
/// corner.
fn side(shape: &Shape, back: &Back, z: f64) -> [DVec3; ROWS] {
    let mut c = side_column(shape, z);
    // Toward the nose the wing's shoulder draws in and down, so it rounds
    // into the bumper's corner instead of standing out over it.
    let nose = 1.0 - smoothstep(FRONT_END, -1.3, z);
    c[6] += DVec3::new(-0.015, 0.0, 0.0) * nose;
    c[7] += DVec3::new(-0.04, -0.07, 0.0) * nose;
    c[8] += DVec3::new(-0.03, -0.035, 0.0) * nose;
    let open = wing_open(z);
    if open > 0.0 {
        let (low, high) = (c[9], c[13]);
        for (k, point) in c.iter_mut().enumerate().take(13).skip(10) {
            let t = (k - 9) as f64 / 4.0;
            *point = point.lerp(low.lerp(high, t), open);
        }
    }
    // The side glass's foot most of the way out to the line from the
    // shoulder up the glass, so the body under the windows rounds up to
    // the glass with only a slight step, not a shelf.
    let (low, high) = (c[8], c[11]);
    let t = ((c[10].y - low.y) / (high.y - low.y).max(1e-6)).clamp(0.0, 1.0);
    let line = low.x + (high.x - low.x) * t;
    c[10].x += (line - c[10].x).max(0.0) * back.flush * (1.0 - open);
    let w = smoothstep(back.pillar.0, back.pillar.1, z);
    if w > 0.0 {
        let (a, b) = (c[7], c[13]);
        let bend = a + DVec3::new(-0.05, 0.14, 0.0);
        let curve: Vec<DVec3> = (0..=64)
            .map(|n| {
                let t = n as f64 / 64.0;
                a * (1.0 - t) * (1.0 - t) + bend * 2.0 * t * (1.0 - t) + b * t * t
            })
            .collect();
        for (point, edge) in c[8..12].iter_mut().zip(&back.outline[8..12]) {
            let y = edge.y.clamp(a.y, b.y);
            let n = curve.partition_point(|p| p.y < y).clamp(1, 64);
            let (p, q) = (curve[n - 1], curve[n]);
            let x = p.x + (q.x - p.x) * ((y - p.y) / (q.y - p.y).max(1e-9));
            *point = point.lerp(DVec3::new(x, y, z), w);
        }
    }
    c
}

/// The side's column at its end: up to the shoulder the side's own
/// there, then up the last pillar and over the roof a little ahead of the
/// back's outline, so the pillar's side follows the glass's slope.
fn side_end(shape: &Shape, back: &Back) -> [DVec3; ROWS] {
    let mut c = side(shape, back, back.side_end);
    for (k, point) in c.iter_mut().enumerate().skip(8) {
        let z = (back.outline[k].z - back.pillar_lead).min(back.side_end);
        *point = side(shape, back, z)[k];
    }
    c
}

/// The bonnet's middle's height at `z`.
fn bonnet_middle(front: &Front, z: f64) -> f64 {
    curve(front.bonnet, z)
}

/// Lays the side's rows over the top (14 to 16) of the bonnet's station
/// `i` (1 to the windscreen's foot) on the bonnet: each row runs on from
/// the windscreen's foot to the bonnet's front edge where the nose's
/// outline crosses it, its stations spread evenly along it (but toward
/// the bonnet's side edge as that row's are), and at each the bonnet's
/// crown across, falling as the square of the way out to its edge, as
/// the side's rows over the top do.
fn lay_bonnet(shape: &Shape, front: &Front, column: &mut [DVec3; ROWS], i: usize) {
    let last = BONNET_STATIONS - 1;
    let edge = column[13];
    let corner = front.outline[13].z;
    let cowl = front.cowl;
    let along_edge = ((edge.z - corner) / (cowl - corner)).clamp(0.0, 1.0);
    let even = i as f64 / last as f64;
    for (k, point) in column.iter_mut().enumerate().skip(14) {
        let side_x = point.x;
        let w = side_x / edge.x;
        let g = even + (along_edge - even) * w;
        let from = front.outline[k];
        let z = from.z + (cowl - from.z) * g;
        // Out as far as the front edge's row there, drawing in to the
        // side's crown by the windscreen.
        let x = from.x + (side_x - from.x) * g;
        let w = x / edge.x;
        let middle = bonnet_middle(front, z);
        let rim = shape.belt(z.max(FRONT_END)) + 0.015;
        let y = middle - (middle - rim) * w * w;
        *point = DVec3::new(x, y, z);
    }
}

/// The nose's patch's point at row `v` (1 to 9) and column `u` (0 to 2):
/// out as far, as a fraction of the outline's, as the column's ends are
/// along the bumper's lower edge and the bonnet's front edge, back in
/// plan by the column's share, and up toward the outline's height.
fn front_point(front: &Front, u: usize, v: usize) -> DVec3 {
    let m = front.middle[v - 1];
    let edge = front.outline[OUTER_FROM + v];
    let t = v as f64 / (FRONT_ROWS - 1) as f64;
    let low = front.outline[u].x / front.outline[OUTER_FROM].x;
    let high = front.outline[ROWS - 1 - u].x / front.outline[ROWS - 1 - OUTER_FROM].x;
    let out = low + (high - low) * t;
    DVec3::new(
        edge.x * out,
        m.y + (edge.y - m.y) * out * out,
        m.x + (edge.z - m.x) * front.plan[u],
    )
}

/// The back's patch's point at row `v` (1 to 9) and column `u` (1 to 2).
fn back_point(back: &Back, outer: &[DVec3; ROWS], u: usize, v: usize) -> DVec3 {
    let m = back.middle[v - 1];
    // Out as far, as a fraction of the outline's, as the column's ends
    // are along the bumper's edge and the roof's.
    let t = v as f64 / (BACK_ROWS - 1) as f64;
    let low = back.outline[u].x / back.outline[OUTER_FROM].x;
    let high = back.outline[ROWS - 1 - u].x / back.outline[ROWS - 1 - OUTER_FROM].x;
    let edge = outer[OUTER_FROM + v];
    let x = edge.x * (low + (high - low) * t);
    DVec3::new(x, m.y, m.x - back.plan[u - 1])
}

/// The cage: the side's grid (`stations` by rows), the nose's grid and
/// the back's grid.
fn cage(shape: &Shape, ends: &Ends) -> (QuadCage, [Patch; 3]) {
    let (front, back) = (&ends.front, &ends.back);
    let control = stations(shape, back);
    let last = control.len() - 1;
    let columns: Vec<[DVec3; ROWS]> = control
        .iter()
        .enumerate()
        .map(|(i, st)| {
            let Station::Side(z) = *st else {
                unreachable!("the hatchback's stations are all the side's")
            };
            match i {
                0 => front.outline,
                _ if i == last => back.outline,
                _ if i + 1 == last => side_end(shape, back),
                _ if i < BONNET_STATIONS => {
                    let mut c = side(shape, back, z);
                    lay_bonnet(shape, front, &mut c, i);
                    c
                }
                _ => side(shape, back, z),
            }
        })
        .collect();
    let mut cage = QuadCage::default();
    // Rows across, stations up: a patch's rows are its grid's stations,
    // so the dense grid comes out station by station, as a Surface is,
    // and its quads are wound out of the body.
    let main = grid_patch(
        &mut cage,
        ROWS,
        control.len(),
        |j, i| (columns[i][j], j == 0 || j == ROWS - 1),
        |_, _| None,
    );
    let first = |j: usize| main.at(j, 0);
    let outer = |j: usize| main.at(j, last);
    // The nose's rows up its stations, its columns across (the other
    // way from the back's, so its quads face forward, out of the body).
    let front_patch = grid_patch(
        &mut cage,
        FRONT_ROWS,
        END_COLUMNS,
        |v, u| {
            if u == 0 {
                let m = front.middle[v - 1];
                return (DVec3::new(0.0, m.y, m.x), true);
            }
            (front_point(front, u, v), false)
        },
        |v, u| {
            if v == 0 {
                Some(first(u))
            } else if v == FRONT_ROWS - 1 {
                Some(first(ROWS - 1 - u))
            } else if u == END_COLUMNS - 1 {
                Some(first(OUTER_FROM + v))
            } else {
                None
            }
        },
    );
    let back_patch = grid_patch(
        &mut cage,
        END_COLUMNS,
        BACK_ROWS,
        |u, v| {
            if u == 0 {
                let m = back.middle[v - 1];
                return (DVec3::new(0.0, m.y, m.x), true);
            }
            (back_point(back, &columns[last], u, v), false)
        },
        |u, v| {
            if v == 0 {
                Some(outer(u))
            } else if v == BACK_ROWS - 1 {
                Some(outer(ROWS - 1 - u))
            } else if u == END_COLUMNS - 1 {
                Some(outer(OUTER_FROM + v))
            } else {
                None
            }
        },
    );
    // The side's creases: each row's along it (but the belt's and the
    // glass foot's behind the side glass, where the pillar flows into the
    // shoulder, and ahead of the windscreen, where they open out down the
    // wing; the shoulder's softening toward the nose, where it climbs to
    // the bumper's top, and the lower fold's gone ahead of the front
    // wheel), the windscreen's foot across the top, and each end's
    // outline's.
    let z_of = |i: usize| match control[i] {
        Station::Side(z) => z,
        _ => f64::MIN,
    };
    let row_crease = |i: usize, j: usize| -> f64 {
        let z = z_of(i);
        let pillar = smoothstep(back.pillar.0, back.pillar.1, z);
        let ahead = if i == 0 { 1.0 } else { wing_open(z) };
        match j {
            // The belt's and the glass foot's run on round the pillar to
            // the back's corner, where they meet its edge over the tail
            // lamp (ending on the pillar they left a ring there).
            9 => 1.0 - ahead,
            10 => (1.5 - 0.5 * pillar) * (1.0 - ahead),
            // The shoulder softer over the pillar's foot, where it rounds
            // up into the pillar, and toward the nose.
            7 => {
                let nose = if i == 0 {
                    1.0
                } else {
                    1.0 - smoothstep(FRONT_END, -1.5, z)
                };
                ROW_CREASES[j] - 2.0 * pillar - (ROW_CREASES[j] - front.creases[4]) * nose
            }
            5 if i == 0 => 0.0,
            5 => ROW_CREASES[j] * smoothstep(FRONT_END, -1.72, z),
            _ => ROW_CREASES[j],
        }
    };
    for i in 0..control.len() {
        for j in 0..ROWS {
            if i + 1 < control.len() {
                let s = (row_crease(i, j) + row_crease(i + 1, j)) / 2.0;
                cage.crease(main.at(j, i), main.at(j, i + 1), s);
            }
            if j + 1 < ROWS {
                let s = if i == 0 {
                    match j {
                        0..=2 => front.creases[0],
                        3 | 9 => front.corner_crease / 2.0,
                        4..=8 => front.corner_crease,
                        13.. => front.creases[FRONT_ROWS - 1],
                        _ => 0.0,
                    }
                } else if i == BONNET_STATIONS - 1 {
                    if j >= 13 {
                        front.windscreen_crease
                    } else {
                        0.0
                    }
                } else if i == last {
                    match j {
                        0..=2 => back.creases[0],
                        7..=12 => back.edge_crease,
                        13.. => back.creases[BACK_ROWS - 1],
                        _ => 0.0,
                    }
                } else {
                    0.0
                };
                cage.crease(main.at(j, i), main.at(j + 1, i), s);
            }
        }
    }
    // Each end's rows' creases, each carried on round the corner by the
    // side's row it meets.
    for v in 1..FRONT_ROWS - 1 {
        for u in 0..END_COLUMNS - 1 {
            cage.crease(
                front_patch.at(v, u),
                front_patch.at(v, u + 1),
                front.creases[v],
            );
        }
    }
    for v in 1..BACK_ROWS - 1 {
        for u in 0..END_COLUMNS - 1 {
            cage.crease(
                back_patch.at(u, v),
                back_patch.at(u + 1, v),
                back.creases[v],
            );
        }
    }
    (cage, [main, front_patch, back_patch])
}

/// The hatchback's surfaces subdivided `levels` times: the side's (with
/// the arches cut up into it, and which of its points are open under
/// them), the nose's and the back's (each its rows as stations, its
/// columns as rows, so all three wind the same way). And each one's
/// normals, from the whole surface, so they shade as one where they meet.
pub struct Surfaces {
    pub side: Surface,
    pub open: Vec<bool>,
    pub front: Surface,
    pub back: Surface,
    pub side_normals: Vec<DVec3>,
    pub front_normals: Vec<DVec3>,
    pub back_normals: Vec<DVec3>,
}

pub fn surfaces(shape: &Shape, ends: &Ends, levels: u32) -> ((Surface, Vec<bool>), Surfaces) {
    let back = &ends.back;
    let (cage, patches) = cage(shape, ends);
    let (points, faces, dense) = cage.subdivide_mesh(&patches, levels);
    let normals = QuadCage::normals(&points, &faces);
    let grid = |p: &Patch| -> (Surface, Vec<DVec3>) {
        let at: Vec<DVec3> = p.index.iter().map(|&k| points[k]).collect();
        (
            Surface::from_points(p.height, p.width, at, levels),
            p.index.iter().map(|&k| normals[k]).collect(),
        )
    };
    let (mut side, whole_side_normals) = grid(&dense[0]);
    let (front, front_normals) = grid(&dense[1]);
    let (back_surface, back_normals) = grid(&dense[2]);
    let control = stations(shape, back);
    // The arches' cut fades out toward each end of the side, which the
    // nose and the back share.
    let open = cut_arches(&mut side, &control, levels, |z| {
        smoothstep(FRONT_END - 0.05, FRONT_END, z)
            * (1.0 - smoothstep(back.side_end, back.side_end + 0.10, z))
    });
    // The side's own normals, as the cut left it, but on its first and
    // last columns, which are the nose's and the back's edges too.
    let mut side_normals = shell::normals(&Grid {
        stations: side.stations,
        rows: side.rows,
        points: side.points.clone(),
    });
    let rows = side.rows;
    let end = side.stations - 1;
    side_normals[..rows].copy_from_slice(&whole_side_normals[..rows]);
    side_normals[end * rows..].copy_from_slice(&whole_side_normals[end * rows..]);
    let out = Surfaces {
        side: side.clone(),
        open: open.clone(),
        front,
        back: back_surface,
        side_normals,
        front_normals,
        back_normals,
    };
    ((side, open), out)
}

/// The bare hatchback in plain paint, both halves, with liners in the
/// arches.
pub fn bare_body(shape: &Shape, ends: &Ends) -> Mesh {
    let (_, s) = surfaces(shape, ends, BARE_LEVELS);
    let rows = s.side.rows;
    let open = &s.open;
    let paint = Region::plain(Look::Paint, 1);
    let lens = Region {
        cavity: 0.05,
        flange_look: Look::TailHousing,
        gap: 0.002,
        ..Region::glass(Look::TailLens, panel::TAIL_LAMP, 0.001)
    };
    let housing = Region::sunk(Look::TailHousing, 32, 0.05);
    let (side, back) = (grid_of(&s.side), grid_of(&s.back));
    let on_side = |i: usize, j: usize| side_lamp(ends, &s.side, i, j);
    let on_back = back_lamp;
    let mut mesh = skin_with(&side, &s.side_normals, |i, j| {
        let shut = open[i * rows + j] && open[(i + 1) * rows + j];
        (!shut).then_some(if on_side(i, j) { lens } else { paint })
    });
    mesh.extend(skin_with(&side, &s.side_normals, |i, j| {
        on_side(i, j).then_some(housing)
    }));
    mesh.extend(skin_with(&grid_of(&s.front), &s.front_normals, |_, _| {
        Some(paint)
    }));
    mesh.extend(skin_with(&back, &s.back_normals, |i, j| {
        Some(if on_back(i, j) { lens } else { paint })
    }));
    mesh.extend(skin_with(&back, &s.back_normals, |i, j| {
        on_back(i, j).then_some(housing)
    }));
    mesh.add(Look::TailGlow, tail_lamp_strip(ends, &s));
    mesh.extend(lips(&s.side, &s.open));
    mesh.extend(wells(shape));
    mesh.mirrored_too()
}

/// The tail lamp's band across the back, in its rows (the fold's top to
/// just under the glass's foot) and out from its column to the corner;
/// round the corner it runs on between the side's same rows (3 higher),
/// its foot rising along the quarter to a point.
const LAMP_ROWS: (f64, f64) = (4.25, 6.875);
const LAMP_INNER: f64 = 1.8125;
/// The lamp's top at its inner end (back rows).
const LAMP_INNER_TOP: f64 = 6.25;
/// Where the lamp's point on the quarter is, and how far its foot rises
/// there (side rows).
const LAMP_TIP: f64 = 1.58;
const LAMP_TIP_FOOT: f64 = 9.5;

/// How many times the bare body's cage is subdivided.
const BARE_LEVELS: u32 = 4;
/// Dense points per control step on the bare body.
const BARE_STEP: f64 = (1u32 << BARE_LEVELS) as f64;

/// A cell's middle in control units (its station, its row) on the bare
/// body's dense grid.
fn cell_at(i: usize, j: usize) -> (f64, f64) {
    let scale = BARE_STEP;
    ((i as f64 + 0.5) / scale, (j as f64 + 0.5) / scale)
}

/// Whether the back's cell (`i` up its rows, `j` across from the middle)
/// is the tail lamp's.
fn back_lamp(i: usize, j: usize) -> bool {
    let (v, u) = cell_at(i, j);
    // Its top a little under the glass's foot toward its inner end, where
    // the rows open out, so it is a band of nearly even height.
    let t = ((u - LAMP_INNER) / (3.0 - LAMP_INNER)).clamp(0.0, 1.0);
    let top = LAMP_INNER_TOP + (LAMP_ROWS.1 - LAMP_INNER_TOP) * t * t;
    (LAMP_ROWS.0..top).contains(&v) && u >= LAMP_INNER
}

/// The lamp's foot on the side at `z`, in the side's rows: level with the
/// back's round the corner, rising to the lamp's point along the quarter.
fn side_lamp_foot(ends: &Ends, z: f64) -> f64 {
    let level = LAMP_ROWS.0 + 3.0;
    let rise = 1.0 - smoothstep(LAMP_TIP, ends.back.side_end - 0.02, z);
    level + (LAMP_TIP_FOOT - level) * rise
}

/// Whether the side's cell (`i` along its stations, `j` up its rows) is
/// the tail lamp's.
fn side_lamp(ends: &Ends, side: &Surface, i: usize, j: usize) -> bool {
    let (_, v) = cell_at(i, j);
    let z = side.at(i, j).z.max(side.at(i + 1, j).z);
    z > LAMP_TIP && v >= side_lamp_foot(ends, z) && v < LAMP_ROWS.1 + 3.0
}

/// The tail lamp's one light strip, just behind its lens along its foot:
/// from the lamp's inner end across the back, round the corner and up
/// along the quarter into its point.
fn tail_lamp_strip(ends: &Ends, s: &Surfaces) -> axcenity_mesh_edit::profile::Body {
    let row = LAMP_ROWS.0 + 0.55;
    let sunk = |p: DVec3, n: DVec3| p - n * 0.012;
    let back = &s.back;
    let scale = BARE_STEP;
    let dense_back = |v: f64, u: f64| -> (DVec3, DVec3) {
        let (i, j) = ((v * scale).round() as usize, (u * scale).round() as usize);
        (back.at(i, j), s.back_normals[i * back.rows + j])
    };
    let mut strip: Vec<DVec3> = (0..=12)
        .map(|k| {
            let u = LAMP_INNER + 0.1 + (3.0 - LAMP_INNER - 0.1) * k as f64 / 12.0;
            let (p, n) = dense_back(row, u);
            sunk(p, n)
        })
        .collect();
    // Round the corner, station by station forward along the side to
    // short of the point, the strip's row rising with the lamp's foot.
    let side = &s.side;
    let rows = side.rows;
    for i in (0..side.stations - 1).rev() {
        let z = side.at(i, 7 << BARE_LEVELS).z;
        if z < LAMP_TIP + 0.05 {
            break;
        }
        let v = side_lamp_foot(ends, z) + 0.55;
        let j = ((v * BARE_STEP).round() as usize).min(rows - 1);
        let p = sunk(side.at(i, j), s.side_normals[i * rows + j]);
        if strip.last().is_none_or(|q| q.distance(p) > 0.01) {
            strip.push(p);
        }
    }
    beam(&strip, &|_| 0.008, 0.006, DVec3::Y)
}

fn grid_of(surface: &Surface) -> Grid {
    Grid {
        stations: surface.stations,
        rows: surface.rows,
        points: surface.points.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::HATCHBACK;
    use super::*;

    #[test]
    fn the_back_is_smooth_but_for_its_creases_and_level_across() {
        let levels = 3;
        let (_, s) = surfaces(&HATCHBACK, &ENDS, levels);
        let step = 1usize << levels;
        let (rows, columns) = (s.back.stations, s.back.rows);
        let normal = |v: usize, u: usize| s.back_normals[v * columns + u];
        // Across the back (along each row) the surface turns gently
        // everywhere: no fold down its middle or toward its corners.
        for v in 0..rows {
            // (At the corner a creased row meets the outline's crease, and
            // from the fold up the outline is the tailgate's and the
            // glass's edge, creased.)
            let creased = v % step == 0 && BACK.creases[v / step] > 0.0 || v >= 4 * step;
            for u in 0..columns - 1 {
                if creased && u + 2 >= columns {
                    continue;
                }
                let turn = normal(v, u).angle_between(normal(v, u + 1)).to_degrees();
                assert!(
                    turn < 12.0,
                    "a fold across row {v} at column {u}: {turn:.1}°"
                );
            }
        }
        // Up the back it turns sharply only at and beside its creased rows
        // (a soft crease spreads its turn over the dense rows next to it).
        for v in 0..rows - 1 {
            let near_crease = BACK.creases.iter().enumerate().any(|(k, &c)| {
                c > 0.0 && (v as f64 + 0.5 - (k * step) as f64).abs() <= (step / 2) as f64
            });
            if near_crease {
                continue;
            }
            for u in 0..columns {
                let turn = normal(v, u).angle_between(normal(v + 1, u)).to_degrees();
                assert!(turn < 12.0, "a fold up column {u} at row {v}: {turn:.1}°");
            }
        }
        // Each crease runs level across the back, so it reads as one line
        // from behind rather than arching up in the middle.
        for (k, &c) in BACK.creases.iter().enumerate() {
            if c < 2.0 {
                continue;
            }
            let heights: Vec<f64> = (0..columns).map(|u| s.back.at(k * step, u).y).collect();
            let (low, high) = heights
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), &y| (a.min(y), b.max(y)));
            assert!(
                high - low < 0.08,
                "row {k} rises {:.3} m across",
                high - low
            );
        }
    }

    #[test]
    fn the_roofs_back_edge_falls_away_from_its_middle_without_a_pinch() {
        // Along the roof's back edge, from the middle out, the edge only
        // falls (a pinch was a dip at the middle).
        let levels = 3;
        let (_, s) = surfaces(&HATCHBACK, &ENDS, levels);
        let top = s.back.stations - 1;
        let edge: Vec<f64> = (0..s.back.rows).map(|u| s.back.at(top, u).y).collect();
        for w in edge.windows(2) {
            assert!(w[1] <= w[0] + 1e-6, "{edge:?}");
        }
    }

    #[test]
    fn the_nose_is_smooth_but_for_its_creases_and_level_across() {
        let levels = 3;
        let (_, s) = surfaces(&HATCHBACK, &ENDS, levels);
        let step = 1usize << levels;
        // The nose's surface: its columns (across) as stations, its rows
        // (up) as rows.
        let (columns, rows) = (s.front.stations, s.front.rows);
        let normal = |u: usize, v: usize| s.front_normals[u * rows + v];
        // The last pair of columns meets the corner's crease, folded on
        // purpose.
        let across = if FRONT.corner_crease >= 2.0 {
            columns - 2
        } else {
            columns - 1
        };
        for v in 0..rows {
            for u in 0..across {
                let turn = normal(u, v).angle_between(normal(u + 1, v)).to_degrees();
                assert!(
                    turn < 12.0,
                    "a fold across row {v} at column {u}: {turn:.1}°"
                );
            }
        }
        for v in 0..rows - 1 {
            let near_crease = FRONT.creases.iter().enumerate().any(|(k, &c)| {
                c > 0.0 && (v as f64 + 0.5 - (k * step) as f64).abs() <= (step / 2) as f64
            });
            if near_crease {
                continue;
            }
            for u in 0..=across {
                let turn = normal(u, v).angle_between(normal(u, v + 1)).to_degrees();
                assert!(turn < 12.0, "a fold up column {u} at row {v}: {turn:.1}°");
            }
        }
        // The bumper's lower edge, its top and the bonnet's front edge
        // each run level across the face.
        for (k, &c) in FRONT.creases.iter().enumerate() {
            if c < 2.0 {
                continue;
            }
            let heights: Vec<f64> = (0..columns).map(|u| s.front.at(u, k * step).y).collect();
            let (low, high) = heights
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), &y| (a.min(y), b.max(y)));
            assert!(
                high - low < 0.04,
                "row {k} rises {:.3} m across",
                high - low
            );
        }
    }

    #[test]
    fn the_bonnet_is_one_crown_rising_to_the_windscreen() {
        // Across the bonnet, from its side edge in to the middle, each
        // station only rises (no dent between two humps), and along the
        // middle the bonnet only rises from its front edge back to the
        // windscreen's foot (no sag at the foot).
        let levels = 3;
        let (_, s) = surfaces(&HATCHBACK, &ENDS, levels);
        let edge = 13 << levels;
        let top = s.side.rows - 1;
        let foot = (BONNET_STATIONS - 1) << levels;
        for i in 0..=foot {
            let across: Vec<f64> = (edge..=top).map(|j| s.side.at(i, j).y).collect();
            for w in across.windows(2) {
                assert!(w[1] >= w[0] - 1e-4, "station {i} dips across: {across:?}");
            }
        }
        let middle: Vec<f64> = (0..=foot).map(|i| s.side.at(i, top).y).collect();
        for w in middle.windows(2) {
            assert!(w[1] >= w[0] - 1e-4, "the middle sags: {middle:?}");
        }
    }

    #[test]
    fn from_behind_the_roof_is_most_of_the_bodys_width() {
        // Over the rear doors the roof rail (the side glass's top) is
        // about four fifths of the body's widest, so from behind the
        // cabin stands nearly upright instead of a trapezoid.
        let c = side(&HATCHBACK, &BACK, 0.6);
        let widest = c.iter().map(|p| p.x).fold(0.0, f64::max);
        let rail = c[12].x;
        assert!(
            rail / widest > 0.74,
            "the rail is {:.2} of the body's width",
            rail / widest
        );
    }
}
