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
use super::super::super::{Look, Mesh};
use super::super::FRONT_AXLE;
use super::{
    FRONT_END, ROW_CREASES, ROWS, Shape, Station, Surface, cut_arches, lips, side_column,
    smoothstep, wells,
};

mod detail;
pub use detail::{body, headlamp_at};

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
    /// The sharpness of the two soft lines along the bonnet (the side's
    /// row 14, a little in from its edge), from its front edge back to
    /// the windscreen's foot; 0 for none.
    pub bonnet_lines: f64,
    /// How much higher the wings' tops stand than the bonnet's sides
    /// beside them (metres), a shoulder each side seen from the driver's
    /// seat; 0 for level.
    pub wing_rise: f64,
}

/// The hatchback's nose, traced from the photographs: from above
/// nearly flat across the middle two thirds, then a clear corner under
/// the headlamp a quarter of a metre ahead of the wheel; from the side a
/// face standing nearly upright up to the bonnet's front edge, and the
/// bonnet nearly level back to the windscreen's foot, where the glass
/// rises at about 30°.
pub const FRONT: Front = Front {
    outline: [
        DVec3::new(0.0, 0.22, -2.395),
        DVec3::new(0.33, 0.22, -2.385),
        DVec3::new(0.60, 0.222, -2.275),
        DVec3::new(0.75, 0.228, -2.115),
        DVec3::new(0.79, 0.30, -2.145),
        DVec3::new(0.81, 0.40, -2.16),
        DVec3::new(0.82, 0.50, -2.165),
        DVec3::new(0.825, 0.625, -2.16),
        DVec3::new(0.82, 0.72, -2.15),
        DVec3::new(0.81, 0.775, -2.135),
        DVec3::new(0.80, 0.80, -2.12),
        DVec3::new(0.785, 0.808, -2.102),
        DVec3::new(0.765, 0.814, -2.08),
        DVec3::new(0.74, 0.818, -2.055),
        DVec3::new(0.60, 0.822, -2.20),
        DVec3::new(0.33, 0.825, -2.335),
        DVec3::new(0.0, 0.826, -2.35),
    ],
    middle: [
        DVec2::new(-2.45, 0.29),
        DVec2::new(-2.46, 0.38),
        DVec2::new(-2.46, 0.47),
        DVec2::new(-2.448, 0.59),
        DVec2::new(-2.432, 0.645),
        DVec2::new(-2.415, 0.685),
        DVec2::new(-2.398, 0.72),
        DVec2::new(-2.382, 0.752),
        DVec2::new(-2.365, 0.79),
    ],
    plan: [0.0, 0.07, 0.55],
    creases: [3.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 0.0, 0.0, 3.0],
    corner_crease: 0.5,
    bonnet: &[
        (-2.35, 0.826),
        (-2.1, 0.858),
        (-1.8, 0.898),
        (-1.6, 0.922),
        (-1.4, 0.947),
        (-1.2, 0.975),
        (-1.05, 0.99),
    ],
    cowl: -1.05,
    windscreen_crease: 3.0,
    bonnet_lines: 0.0,
    wing_rise: 0.0,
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
        DVec3::new(0.79, 0.50, 2.035),
        DVec3::new(0.79, 0.69, 2.028),
        DVec3::new(0.765, 0.725, 1.935),
        DVec3::new(0.78, 0.865, 1.945),
        DVec3::new(0.779, 0.94, 1.938),
        DVec3::new(0.775, 0.975, 1.93),
        DVec3::new(0.765, 1.01, 1.922),
        DVec3::new(0.715, 1.12, 1.862),
        DVec3::new(0.645, 1.315, 1.765),
        DVec3::new(0.615, 1.35, 1.74),
        DVec3::new(0.41, 1.40, 1.728),
        DVec3::new(0.205, 1.407, 1.724),
        DVec3::new(0.0, 1.409, 1.722),
    ],
    pillar_lead: 0.12,
    middle: [
        DVec2::new(2.085, 0.50),
        DVec2::new(2.078, 0.69),
        DVec2::new(2.0, 0.725),
        DVec2::new(2.03, 0.86),
        DVec2::new(1.997, 0.945),
        DVec2::new(1.972, 0.985),
        DVec2::new(1.945, 1.02),
        DVec2::new(1.87, 1.165),
        DVec2::new(1.775, 1.315),
    ],
    plan: [0.02, 0.07, 0.0],
    creases: [3.0, 0.0, 3.5, 2.0, 5.0, 0.0, 0.0, 1.5, 0.0, 0.0, 3.0],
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
const BONNET_STATIONS: usize = 8;

/// The side's stations, the nose's outline to the back's (each outline
/// stands at the side's end beside it).
///
/// Those ahead of the windscreen are the hatchback's, moved back with a
/// shorter nose's outline (by as much as its top corner is behind the
/// hatchback's, less toward the windscreen): a station left where the
/// hatchback's stood ahead of a shorter nose's corner and folded the
/// cage there, a bump on the nose's top corner.
fn stations(shape: &Shape, back: &Back) -> Vec<Station> {
    let cowl = cowl(shape);
    let corner = |front: &Front| front.outline[OUTER_FROM + 10].z;
    let behind = shape
        .ends
        .map_or(0.0, |ends| corner(&ends.front) - corner(&FRONT));
    let nose = |z: f64| z + behind * ((cowl - z) / (cowl - corner(&FRONT))).clamp(0.0, 1.0);
    [
        FRONT_END, -1.98, FRONT_END, -1.70, -1.55, -1.38, -1.21, cowl, -0.85, -0.65, -0.45, -0.24,
        0.0, 0.30, 0.60,
    ]
    .iter()
    .enumerate()
    .map(|(i, &z)| match i {
        // Halfway between the nose's top corner and the next station: as
        // near the corner as the hatchback's stood, the spacing round the
        // corner's point (where the nose's patch meets the side's grid)
        // jumped from a few centimetres to a few tens, which left a knot
        // in the surface there.
        1 => (corner(ends_front(shape)) + nose(FRONT_END)) / 2.0,
        _ if i < BONNET_STATIONS => nose(z),
        _ => z,
    })
    .chain(shape.rear_stations.iter().copied())
    .chain([back.side_end, back.side_end])
    .map(Station::Side)
    .collect()
}

/// How far ahead of the windscreen's foot the wing's rows between its
/// top and the bonnet's edge have opened out down the wing (1 fully).
fn wing_open(shape: &Shape, z: f64) -> f64 {
    let cowl = cowl(shape);
    1.0 - smoothstep(cowl - 0.25, cowl - 0.02, z)
}

/// The shape's nose.
fn ends_front(shape: &Shape) -> &'static Front {
    shape.ends.map_or(&FRONT, |ends| &ends.front)
}

/// Where the shape's windscreen meets its bonnet.
fn cowl(shape: &Shape) -> f64 {
    shape.ends.map_or(FRONT.cowl, |ends| ends.front.cowl)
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
    let open = wing_open(shape, z);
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
fn lay_bonnet(front: &Front, column: &mut [DVec3; ROWS], i: usize) {
    let last = BONNET_STATIONS - 1;
    let edge = column[13];
    let corner = front.outline[13].z;
    let cowl = front.cowl;
    let along_edge = ((edge.z - corner) / (cowl - corner)).clamp(0.0, 1.0);
    let even = i as f64 / last as f64;
    // The wing's top standing up a shoulder beside the bonnet's side,
    // growing from nothing at the bonnet's front edge to its full height
    // by a third of the way to the windscreen (over the wheel), and
    // going again by the windscreen's foot, where the wing meets it.
    let t = smoothstep(0.0, 0.3, along_edge) * (1.0 - smoothstep(0.85, 1.0, along_edge));
    let rise = front.wing_rise * t;
    let bonnet_side = edge - DVec3::new(BONNET_SIDE_IN * t, rise, 0.0);
    for (k, point) in column.iter_mut().enumerate().skip(14) {
        let side_x = point.x;
        let w = side_x / edge.x;
        let g = even + (along_edge - even) * w;
        let from = front.outline[k];
        let z = from.z + (cowl - from.z) * g;
        // Out as far as the front edge's row there, drawing in to the
        // side's crown by the windscreen.
        let x = from.x + (side_x - from.x) * g;
        let middle = bonnet_middle(front, z);
        // Down to the bonnet's side at its edge: the wing's top, or a
        // shoulder below it (a rim of its own, standing higher than the
        // wing near the corner, left a small dome on the bonnet just
        // behind its front corner).
        let rim = bonnet_side.y;
        let w = x / bonnet_side.x;
        let y = middle - (middle - rim) * w * w;
        *point = DVec3::new(x, y, z);
    }
    if rise > 0.0 {
        column[12] = edge + DVec3::X * WING_RIDGE_OUT * t;
        column[13] = bonnet_side;
    }
}

/// How far in from the wing's ridge the bonnet's side stands where the
/// wing stands up as a shoulder beside it, and how far out the ridge
/// stands from the wing's top as the side had it.
const BONNET_SIDE_IN: f64 = 0.07;
const WING_RIDGE_OUT: f64 = 0.01;

/// Holds the top of the wing (the side's rows 9 to 13) ahead of the
/// windscreen no higher over the nose's outline than the bonnet rises
/// behind its front edge, each row the more the nearer the bonnet's
/// corner (13): the side's own rows there stood well above the
/// outline's corner just behind it, so the corner rose steeply into the
/// wing and left a knot where the face's top met the wing.
fn level_wing_top(front: &Front, column: &mut [DVec3; ROWS]) {
    let edge = front.outline[ROWS - 1].z;
    let rise = |d: f64| bonnet_middle(front, edge + d.max(0.0)) - bonnet_middle(front, edge);
    for (k, (point, from)) in column
        .iter_mut()
        .zip(front.outline)
        .enumerate()
        .take(14)
        .skip(9)
    {
        let most = from.y + rise(point.z - from.z);
        let w = (k - 9) as f64 / 4.0;
        if point.y > most {
            point.y += (most - point.y) * w;
        }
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
                    level_wing_top(front, &mut c);
                    lay_bonnet(front, &mut c, i);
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
        let ahead = if i == 0 { 1.0 } else { wing_open(shape, z) };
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
                // The bonnet's two soft lines along row 14, from its
                // front edge to the windscreen's foot (a crease at each
                // end, so they end clean).
                let s = if j == 14 && i + 1 < BONNET_STATIONS {
                    front.bonnet_lines
                } else {
                    (row_crease(i, j) + row_crease(i + 1, j)) / 2.0
                };
                cage.crease(main.at(j, i), main.at(j, i + 1), s);
            }
            if j + 1 < ROWS {
                let s = if i == 0 {
                    match j {
                        0..=2 => front.creases[0],
                        // Up the corner to the bonnet's edge's crease, so it
                        // ends on another (fading out just under it, it left
                        // a knot in the face's top corner).
                        3 => front.corner_crease / 2.0,
                        4..=12 => front.corner_crease,
                        13.. => front.creases[FRONT_ROWS - 1],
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
    // The arch is cut whole, its round front corner too: faded out short
    // of the corner, its front edge stood upright ahead of the wheel, a
    // ridge between the bumper and the arch.
    let front_corner = FRONT_AXLE - shape.arch.reach();
    let open = cut_arches(&mut side, &control, levels, shape.arch, |z| {
        smoothstep(front_corner - 0.06, front_corner - 0.01, z)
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
    let (_, s) = surfaces(shape, ends, 4);
    let rows = s.side.rows;
    let open = &s.open;
    let paint = Region::plain(Look::Paint, 1);
    let mut mesh = skin_with(&grid_of(&s.side), &s.side_normals, |i, j| {
        let shut = open[i * rows + j] && open[(i + 1) * rows + j];
        (!shut).then_some(paint)
    });
    for (end, normals) in [(&s.front, &s.front_normals), (&s.back, &s.back_normals)] {
        mesh.extend(skin_with(&grid_of(end), normals, |_, _| Some(paint)));
    }
    mesh.extend(lips(&s.side, &s.open, shape.arch));
    mesh.extend(wells(shape));
    mesh.mirrored_too()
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
        // The last pair of columns meets the corner's crease, turned
        // tightly on purpose (softly creased, a round corner, not a fold).
        let across = if FRONT.corner_crease > 0.0 {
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
        // Along the middle the bonnet only rises from its front edge back
        // to the windscreen's foot (no sag at the foot). Across it, from
        // its side edge in to the middle, each station only rises above
        // the middle's height as far back (no dent between two humps):
        // near the nose the rows run forward as the front edge curves
        // round in plan, so their own heights fall with the bonnet.
        let levels = 3;
        let (_, s) = surfaces(&HATCHBACK, &ENDS, levels);
        let edge = 13 << levels;
        let top = s.side.rows - 1;
        let foot = (BONNET_STATIONS - 1) << levels;
        let middle: Vec<DVec3> = (0..=foot).map(|i| s.side.at(i, top)).collect();
        for w in middle.windows(2) {
            assert!(w[1].y >= w[0].y - 1e-4, "the middle sags: {middle:?}");
        }
        let middle_at = |z: f64| {
            let w = middle
                .windows(2)
                .find(|w| z <= w[1].z)
                .unwrap_or(&middle[middle.len() - 2..]);
            let t = ((z - w[0].z) / (w[1].z - w[0].z)).clamp(0.0, 1.0);
            w[0].y + (w[1].y - w[0].y) * t
        };
        for i in 0..=foot {
            let across: Vec<f64> = (edge..=top)
                .map(|j| s.side.at(i, j))
                .map(|p| p.y - middle_at(p.z))
                .collect();
            for w in across.windows(2) {
                assert!(w[1] >= w[0] - 1e-4, "station {i} dips across: {across:?}");
            }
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
