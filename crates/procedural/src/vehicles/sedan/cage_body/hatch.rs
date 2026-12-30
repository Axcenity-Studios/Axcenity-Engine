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
use super::super::super::shell::{self, Grid, Region, skin_with};
use super::super::super::{Look, Mesh};
use super::{
    BUMPER_CREASE_STATION, NOSE_STATIONS, ROW_CREASES, ROWS, Shape, Station, Surface, column,
    cut_arches, lips, side_column, smooth_bonnet, smoothstep, wells,
};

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
    pub plan: [f64; BACK_COLUMNS - 1],
    /// The sharpness across each of the back's rows, 0 (the bumper's
    /// lower edge) to 10 (the roof's back edge).
    pub creases: [f64; BACK_ROWS],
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
        DVec3::new(0.772, 0.945, 1.948),
        DVec3::new(0.745, 0.985, 1.94),
        DVec3::new(0.69, 1.02, 1.932),
        DVec3::new(0.625, 1.16, 1.866),
        DVec3::new(0.548, 1.335, 1.778),
        DVec3::new(0.52, 1.375, 1.752),
        DVec3::new(0.347, 1.425, 1.738),
        DVec3::new(0.173, 1.432, 1.734),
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
    pillar: (1.45, 1.66),
    flush: 0.6,
};

/// The back's rows: 0 the bumper's lower edge to 10 the roof's back
/// edge, each the side's row 3 higher at the corner.
const BACK_ROWS: usize = 11;
/// Across the back: 0 the middle, 3 the outline (the side's last
/// column).
const BACK_COLUMNS: usize = 4;
/// The side's last column's rows the back's outer column is: from row 3
/// (the bumper's lower corner) to row 13 (the roof's corner).
const OUTER_FROM: usize = 3;

/// The side's stations, nose to the side's end (the last is the
/// outline).
fn stations(shape: &Shape, back: &Back) -> Vec<Station> {
    let mut out: Vec<Station> = NOSE_STATIONS.map(|s| Station::Front(s.0)).to_vec();
    out.extend(
        [
            super::FRONT_END,
            -1.70,
            -1.58,
            -1.41,
            -1.20,
            -0.98,
            -0.75,
            -0.50,
            -0.24,
            0.0,
            0.30,
            0.60,
        ]
        .iter()
        .chain(shape.rear_stations)
        .chain([back.side_end, back.side_end].iter())
        .map(|&z| Station::Side(z)),
    );
    out
}

/// The side's column at `z`, its last pillar flowing into the shoulder:
/// toward the back the rows between the shoulder's crease and the roof
/// rail's radius give way to one curve, rounding in from the crease and
/// up the pillar, each row at the height of the back's outline's same
/// row, so they run on level round the corner.
fn side(shape: &Shape, back: &Back, z: f64) -> [DVec3; ROWS] {
    let mut c = side_column(shape, z);
    // The side glass's foot most of the way out to the line from the
    // shoulder up the glass, so the body under the windows rounds up to
    // the glass with only a slight step, not a shelf.
    let (low, high) = (c[8], c[11]);
    let t = ((c[10].y - low.y) / (high.y - low.y).max(1e-6)).clamp(0.0, 1.0);
    let line = low.x + (high.x - low.x) * t;
    c[10].x += (line - c[10].x).max(0.0) * back.flush;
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

/// The side's last column: the back's outline.
fn outline(back: &Back) -> [DVec3; ROWS] {
    back.outline
}

/// The cage: the side's grid (`stations` by rows) and the back's grid.
fn cage(shape: &Shape, back: &Back) -> (QuadCage, Patch, Patch) {
    let control = stations(shape, back);
    let last = control.len() - 1;
    let columns: Vec<[DVec3; ROWS]> = control
        .iter()
        .enumerate()
        .map(|(i, st)| match st {
            _ if i == last => outline(back),
            _ if i + 1 == last => side_end(shape, back),
            Station::Side(z) => side(shape, back, *z),
            _ => column(shape, *st),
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
        |j, i| (columns[i][j], i == 0 || j == 0 || j == ROWS - 1),
        |_, _| None,
    );
    let outer = |j: usize| main.at(j, last);
    let back_patch = grid_patch(
        &mut cage,
        BACK_COLUMNS,
        BACK_ROWS,
        |u, v| {
            let m = back.middle[v - 1];
            if u == 0 {
                return (DVec3::new(0.0, m.y, m.x), true);
            }
            // Out as far, as a fraction of the outline's, as the
            // column's ends are along the bumper's edge and the roof's.
            let t = v as f64 / (BACK_ROWS - 1) as f64;
            let low = back.outline[u].x / back.outline[OUTER_FROM].x;
            let high = back.outline[ROWS - 1 - u].x / back.outline[ROWS - 1 - OUTER_FROM].x;
            let edge = columns[last][OUTER_FROM + v];
            let x = edge.x * (low + (high - low) * t);
            (DVec3::new(x, m.y, m.x - back.plan[u - 1]), false)
        },
        |u, v| {
            if v == 0 {
                Some(outer(u))
            } else if v == BACK_ROWS - 1 {
                Some(outer(ROWS - 1 - u))
            } else if u == BACK_COLUMNS - 1 {
                Some(outer(OUTER_FROM + v))
            } else {
                None
            }
        },
    );
    // The side's creases: each row's along it (but the belt's and the
    // glass foot's behind the side glass, where the pillar flows into the
    // shoulder), the bumper's station's part of the way round, and the
    // roof's back edge on the last column.
    let z_of = |i: usize| match control[i] {
        Station::Side(z) => z,
        _ => f64::MIN,
    };
    let row_crease = |i: usize, j: usize| -> f64 {
        // Softer than the sedan's along the belt, and gone behind the
        // side glass.
        let c = match j {
            9 => 1.0,
            10 => 1.5,
            // The shoulder softer over the pillar's foot, where it rounds
            // up into the pillar.
            7 => ROW_CREASES[j] - 2.0 * smoothstep(back.pillar.0, back.pillar.1, z_of(i)),
            _ => ROW_CREASES[j],
        };
        match j {
            9 | 10 if i == last => 0.0,
            9 | 10 => c * (1.0 - smoothstep(back.pillar.0, back.pillar.1, z_of(i))),
            _ => c,
        }
    };
    for i in 0..control.len() {
        for j in 0..ROWS {
            if i + 1 < control.len() {
                let s = (row_crease(i, j) + row_crease(i + 1, j)) / 2.0;
                cage.crease(main.at(j, i), main.at(j, i + 1), s);
            }
            if j + 1 < ROWS {
                let s = if i == BUMPER_CREASE_STATION {
                    let fade = |v: f64| ((v - 4.5) / 0.25).min((8.4 - v) / 0.25).clamp(0.0, 1.0);
                    3.0 * (fade(j as f64 + 0.25) + fade(j as f64 + 0.75)) / 2.0
                } else if i == last {
                    match j {
                        0..=2 => back.creases[0],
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
    // The back's rows' creases, each carried on round the corner by the
    // side's row it meets.
    for v in 1..BACK_ROWS - 1 {
        for u in 0..BACK_COLUMNS - 1 {
            cage.crease(
                back_patch.at(u, v),
                back_patch.at(u + 1, v),
                back.creases[v],
            );
        }
    }
    (cage, main, back_patch)
}

/// The hatchback's surfaces subdivided `levels` times: the side's (with
/// the arches cut up into it, and which of its points are open under
/// them), and the back's (its rows as stations, its columns as rows, so
/// both wind the same way). And each one's normals, from the whole
/// surface, so the two shade as one where they meet.
pub struct Surfaces {
    pub side: Surface,
    pub open: Vec<bool>,
    pub back: Surface,
    pub side_normals: Vec<DVec3>,
    pub back_normals: Vec<DVec3>,
}

pub fn surfaces(shape: &Shape, back: &Back, levels: u32) -> ((Surface, Vec<bool>), Surfaces) {
    let (cage, main, back_patch) = cage(shape, back);
    let (points, faces, dense) = cage.subdivide_mesh(&[main, back_patch], levels);
    let normals = QuadCage::normals(&points, &faces);
    let grid = |p: &Patch| -> (Vec<DVec3>, Vec<DVec3>) {
        (
            p.index.iter().map(|&k| points[k]).collect(),
            p.index.iter().map(|&k| normals[k]).collect(),
        )
    };
    let (side_points, whole_side_normals) = grid(&dense[0]);
    let (back_points, back_normals) = grid(&dense[1]);
    let mut side = Surface::from_points(dense[0].height, dense[0].width, side_points, levels);
    let control = stations(shape, back);
    // The arches' cut fades out before the side's end, which the back
    // shares.
    let open = cut_arches(&mut side, &control, levels, |z| {
        1.0 - smoothstep(back.side_end, back.side_end + 0.10, z)
    });
    smooth_bonnet(shape, &mut side, levels);
    // The side's own normals, as the cut and the bonnet left it, but on
    // its last column, which is the back's edge too.
    let mut side_normals = shell::normals(&Grid {
        stations: side.stations,
        rows: side.rows,
        points: side.points.clone(),
    });
    let rows = side.rows;
    let end = side.stations - 1;
    side_normals[end * rows..].copy_from_slice(&whole_side_normals[end * rows..]);
    let back_surface = Surface::from_points(dense[1].height, dense[1].width, back_points, levels);
    let out = Surfaces {
        side: side.clone(),
        open: open.clone(),
        back: back_surface,
        side_normals,
        back_normals,
    };
    ((side, open), out)
}

/// The bare hatchback in plain paint, both halves, with liners in the
/// arches.
pub fn bare_body(shape: &Shape, back: &Back) -> Mesh {
    let (_, s) = surfaces(shape, back, 4);
    let rows = s.side.rows;
    let side = Grid {
        stations: s.side.stations,
        rows,
        points: s.side.points.clone(),
    };
    let open = &s.open;
    let mut mesh = skin_with(&side, &s.side_normals, |i, j| {
        let shut = open[i * rows + j] && open[(i + 1) * rows + j];
        (!shut).then_some(Region::plain(Look::Paint, 1))
    });
    let back_grid = Grid {
        stations: s.back.stations,
        rows: s.back.rows,
        points: s.back.points.clone(),
    };
    mesh.extend(skin_with(&back_grid, &s.back_normals, |_, _| {
        Some(Region::plain(Look::Paint, 1))
    }));
    mesh.extend(lips(&s.side, &s.open));
    mesh.extend(wells(shape));
    mesh.mirrored_too()
}

#[cfg(test)]
mod tests {
    use super::super::HATCHBACK;
    use super::*;

    #[test]
    fn the_back_is_smooth_but_for_its_creases_and_level_across() {
        let levels = 3;
        let (_, s) = surfaces(&HATCHBACK, &BACK, levels);
        let step = 1usize << levels;
        let (rows, columns) = (s.back.stations, s.back.rows);
        let normal = |v: usize, u: usize| s.back_normals[v * columns + u];
        // Across the back (along each row) the surface turns gently
        // everywhere: no fold down its middle or toward its corners.
        for v in 0..rows {
            for u in 0..columns - 1 {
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
        let (_, s) = surfaces(&HATCHBACK, &BACK, levels);
        let top = s.back.stations - 1;
        let edge: Vec<f64> = (0..s.back.rows).map(|u| s.back.at(top, u).y).collect();
        for w in edge.windows(2) {
            assert!(w[1] <= w[0] + 1e-6, "{edge:?}");
        }
    }
}
