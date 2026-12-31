//! The hatchback's finished body: each of its three patches (the side,
//! the nose and the back) cut into panels, lamps, grille, intake and glass
//! by its rows and columns (an edge on a row or a column runs clean; one
//! across them steps), and its fittings laid on those patches.
//!
//! Where two patches meet there is no gap between their cells, so a shut
//! line that runs along a patch's edge (the bonnet's front edge, the
//! tailgate's sides and top) is drawn a cell in from it, on the patch.

use glam::{DVec2, DVec3};

use super::super::super::super::shell::{self, Region, skin_with};
use super::super::super::super::trim::{self, blob, mirrors};
use super::super::super::super::wheel::beam;
use super::super::super::super::{Look, Mesh};
use super::super::{
    B_PILLAR, DOOR_BACK, DOOR_FRAME, DOOR_FRONT, FRONT_END, MIRROR_SAIL, REAR_AXLE, Shape,
    arch_top, lips, panel, smoothstep, wells,
};
use super::{END_COLUMNS, Ends, Surfaces, grid_of, surfaces};

/// How many times the finished body's cage is subdivided, and the dense
/// points per control step that makes.
const LEVELS: u32 = 3;
const STEP: f64 = (1u32 << LEVELS) as f64;

/// The last column across the nose and the back (the outline).
const OUTER: f64 = (END_COLUMNS - 1) as f64;

/// Where the windscreen meets the roof, and where the side glass ends
/// ahead of the last pillar: from there back the side is solid paint up
/// to the roof, a broad pillar between the last window and the tailgate.
const ROOF_FRONT: f64 = -0.15;
const GLASS_END: f64 = 1.30;
/// The quarter window behind the rear door: its back edge leaning
/// forward with the tailgate, from this Z at its foot to that at its top
/// (the side's stations are moved along each row to follow it, so the
/// edge runs clean), and its foot rising from the door's back by this
/// many rows (the rows moved up the side to follow it). An upright
/// quarter window as tall as the door's read as an estate car's.
const QUARTER_END: (f64, f64) = (1.36, 1.16);
const QUARTER_RISE: f64 = 0.5;
/// The side glass's foot and top (rows).
const SIDE_GLASS: (f64, f64) = (10.25, 12.6);

/// The headlamp on the nose: from this column out round the corner, its
/// foot rising from this row at its inner end to that one at the corner,
/// up to the bonnet's shut line; round the corner it runs on along the
/// top of the wing (the side's rows, 3 higher) to its tip, swept well
/// back along it so the nose's corner reads round, not square.
const HEADLAMP_INNER: f64 = 1.4;
const HEADLAMP_FOOT: (f64, f64) = (5.5, 6.5);
const HEADLAMP_TIP: f64 = -1.62;
/// The bonnet's shut line on the nose, a cell under its front edge.
const BONNET_LINE: f64 = 9.875;
/// The grille: one large opening between the headlamps down over the
/// bumper, narrowing toward its foot (its side runs along this column,
/// which the grid's columns are moved along each row to follow, from
/// `GRILLE_FOOT_HALF` at its foot to `GRILLE_HALF` at its top; see
/// [`bend`]), between these rows, in a thin bright frame this many
/// columns and rows wide. Two wide openings stacked read as a box.
const GRILLE_HALF: f64 = 1.25;
const GRILLE_FOOT_HALF: f64 = 0.8;
const GRILLE_ROWS: (f64, f64) = (2.25, 8.5);
const GRILLE_FRAME: (f64, f64) = (0.125, 0.125);
/// How wide the frame is on the surface (columns): narrower than its
/// one cell of the grid, which [`bend`] draws in to this.
const GRILLE_FRAME_WIDTH: f64 = 0.055;
/// How far out the nose's columns are moved to follow the grille's side
/// and the fog lamps' pockets' (its frame moves with it, so it stays
/// thin; the columns between spread over the bumper).
const FOG_BEND_END: f64 = 2.875;
/// The thin intake under it, and the dark splitter along the bumper's
/// lower edge.
const INTAKE_HALF: f64 = 1.75;
const INTAKE_ROWS: (f64, f64) = (0.875, 1.5);
const SPLITTER: f64 = 0.75;
/// The fog lamps' pockets at the bumper's outer corners (columns, rows),
/// in a scoop of the bumper round them, a crease running from each up and
/// out toward the wheel (from and to, column and row).
const FOG: ((f64, f64), (f64, f64)) = ((2.0, 2.6), (0.875, 3.625));
const FOG_SCOOP: f64 = 0.012;
const CREASE: ((f64, f64), (f64, f64)) = ((2.05, 3.875), (2.95, 5.0));
const CREASE_HEIGHT: f64 = 0.004;
const CREASE_WIDTH: f64 = 0.008;
/// The front plate's row: on the grille's lower part.
const PLATE_ROW: f64 = 3.9;
/// The plates' made-up number (in the letters `trim::strokes` draws).
const PLATE: &str = "RVK 3807";
/// The grille's bright frame, its own panel.
const GRILLE_SURROUND: u16 = 29;
/// Where the front bumper meets the wing: down from the headlamp's tip
/// into the arch's upper front, so the bumper wraps into the arch (a
/// joint further forward left a sliver of wing between it and the arch's
/// front, which read as a ridge).
const FRONT_BUMPER_END: f64 = -1.74;

/// The tail lamp on the back: from this column out to the corner, its foot
/// just over the tailgate's fold (row 4, the crease under the lamps) and
/// nearly level, its top rising from its inner end toward the corner, so
/// it tapers toward the middle (rows, inner end and outer); round the
/// corner it runs on between the side's same rows (3 higher), its foot
/// rising along the quarter to a point. Its inner end slants: its top
/// reaches this many columns further in than its foot.
const LAMP_INNER: f64 = 1.6;
const LAMP_FOOT: (f64, f64) = (4.375, 4.125);
const LAMP_TOP: (f64, f64) = (5.25, 6.875);
const LAMP_SLANT: f64 = 0.35;
/// The lamp's clear part (the reversing lamp): the lower share of its
/// height, between these columns.
const CLEAR_LAMP: (f64, (f64, f64)) = (0.45, (1.85, TAILGATE_HALF));
/// The lamp's light strip, this share of its height up (over the clear
/// part).
const STRIP_AT: f64 = 0.7;
const LAMP_TIP: f64 = 1.58;
const LAMP_TIP_FOOT: f64 = 9.5;
/// The tailgate's side edge below the glass, through the lamps (the
/// inner part of each lamp opens with it), and its foot on the bumper.
const TAILGATE_HALF: f64 = 2.3;
const TAILGATE_FOOT: f64 = 2.875;
/// The tailgate's shut lines a cell in from the back's outline and its
/// top edge (the roof's back edge).
const TAILGATE_SIDE: f64 = OUTER - 0.125;
const TAILGATE_TOP: f64 = 9.875;
/// The back glass's foot (the tailgate's fold under it).
const BACK_GLASS_FOOT: f64 = 7.0;
/// The rear bumper's black lower band (the back's rows): right across
/// the back and round its corners, then along the side narrowing and
/// sweeping up the rear arch's back edge to a point (see
/// [`side_diffuser_top`]).
const REAR_DIFFUSER: f64 = 0.625;
/// The rear plate's recess on the bumper: rows and half width (columns),
/// a margin all round the plate (half size, metres), and the panel round
/// it dished in toward it (metres at the recess's edge).
const REAR_PLATE: (f64, f64) = (0.875, 1.75);
const REAR_PLATE_HALF: f64 = 1.1;
const REAR_PLATE_SIZE: DVec2 = DVec2::new(0.165, 0.062);
const REAR_PLATE_DISH: f64 = 0.01;

/// A dense cell's middle in control units (its station or column, its
/// row).
fn cell(i: usize, j: usize) -> (f64, f64) {
    ((i as f64 + 0.5) / STEP, (j as f64 + 0.5) / STEP)
}

/// The tail lamp's foot and top across the back at column `u`.
fn lamp_rows(u: f64) -> (f64, f64) {
    let t = ((u - LAMP_INNER) / (OUTER - LAMP_INNER)).clamp(0.0, 1.0);
    let foot = LAMP_FOOT.0 + (LAMP_FOOT.1 - LAMP_FOOT.0) * t;
    let top = LAMP_TOP.0 + (LAMP_TOP.1 - LAMP_TOP.0) * (1.0 - (1.0 - t).powf(1.6));
    (foot, top)
}

/// The top of the rear bumper's black band along the side at `z` (the
/// side's rows): level with the back's round the corner, then up the
/// rear arch's back edge, narrowing to nothing at its point.
fn side_diffuser_top(ends: &Ends, z: f64) -> f64 {
    let corner = REAR_DIFFUSER + 3.0;
    let end = ends.back.side_end;
    let knots = [(DIFFUSER_POINT, 2.0), (end - 0.03, 3.3), (end, corner)];
    if z >= end {
        return corner;
    }
    knots.windows(2).find(|w| z < w[1].0).map_or(2.0, |w| {
        let t = ((z - w[0].0) / (w[1].0 - w[0].0)).clamp(0.0, 1.0);
        w[0].1 + (w[1].1 - w[0].1) * smoothstep(0.0, 1.0, t)
    })
}

/// Where the band's point ends, about a third of the way up the rear
/// arch's back edge (Z), and the
/// side's row its top is drawn on (the side's rows are bent so that it
/// follows [`side_diffuser_top`]).
const DIFFUSER_POINT: f64 = 1.77;
const DIFFUSER_ROW: f64 = REAR_DIFFUSER + 3.0;

/// The panel round the rear plate's recess dished in toward it (metres
/// along the back's normals, in at a negative) at row `v`, column `u`.
fn plate_dish(v: f64, u: f64) -> f64 {
    let (a, b) = REAR_PLATE;
    let across = 1.0 - smoothstep(REAR_PLATE_HALF, REAR_PLATE_HALF + 0.5, u.abs());
    let up = smoothstep(a - 0.3, a, v) * (1.0 - smoothstep(b, b + 0.1, v));
    -REAR_PLATE_DISH * across * up
}

/// Dishes the panel round the rear plate (see [`plate_dish`]) and lights
/// it again where it moved; on the middle line its normals stay in the
/// middle's plane, as the other half's mirror.
fn sculpt_back(s: &mut Surfaces) {
    let (stations, rows) = (s.back.stations, s.back.rows);
    let moves: Vec<f64> = (0..stations * rows)
        .map(|k| plate_dish((k / rows) as f64 / STEP, (k % rows) as f64 / STEP))
        .collect();
    for (k, d) in moves.iter().enumerate() {
        let n = s.back_normals[k];
        s.back.points[k] += n * *d;
    }
    let fresh = shell::normals(&grid_of(&s.back));
    for i in 1..stations - 1 {
        for j in 0..rows - 1 {
            let near = (i - 1..=i + 1)
                .any(|a| (j.saturating_sub(1)..=j + 1).any(|b| moves[a * rows + b].abs() > 1e-6));
            if near {
                let mut n = fresh[i * rows + j];
                if j == 0 {
                    n.x = 0.0;
                }
                s.back_normals[i * rows + j] = n.normalize();
            }
        }
    }
}

/// The tail lamp's foot along the side at `z` (the side's rows).
fn side_lamp_foot(ends: &Ends, z: f64) -> f64 {
    let level = LAMP_FOOT.1 + 3.0;
    let rise = 1.0 - smoothstep(LAMP_TIP, ends.back.side_end - 0.02, z);
    level + (LAMP_TIP_FOOT - level) * rise
}

/// Where the lamps' feet run on the dense grids, whatever row they're
/// drawn at: the grids' rows are bent along each column so that this row
/// follows the lamp's foot (see [`bend`]), and its edge runs clean along
/// it instead of stepping across rows.
const HEADLAMP_ROW: f64 = HEADLAMP_FOOT.1;
const WING_HEADLAMP_ROW: f64 = HEADLAMP_FOOT.1 + 3.0;
/// The lamp's foot is drawn a little over the fold (the back's row 4,
/// the side's 7) and the rows are bent only from the fold up, so the fold
/// stays on a row of its own and runs crisp under the lamp.
const LAMP_ROW: f64 = 4.25;
const SIDE_LAMP_ROW: f64 = 7.5;
const FOLD_ROW: f64 = 4.0;
/// The back's lamp's top is drawn on this row, low enough that the panel
/// between it and the glass keeps rows of its own at the lamp's inner end.
const LAMP_TOP_ROW: f64 = 6.0;
const SIDE_LAMP_TOP: f64 = LAMP_TOP.1 + 3.0;

/// The headlamp's foot across the nose at column `u`.
fn headlamp_foot(u: f64) -> f64 {
    let t = ((u - HEADLAMP_INNER) / (OUTER - HEADLAMP_INNER)).clamp(0.0, 1.0);
    HEADLAMP_FOOT.0 + (HEADLAMP_FOOT.1 - HEADLAMP_FOOT.0) * t
}

/// The headlamp's foot along the top of the wing at `z` (the side's rows):
/// level with the nose's round the corner, rising to its tip.
fn wing_headlamp_foot(z: f64) -> f64 {
    let level = HEADLAMP_FOOT.1 + 3.0;
    level + (12.6 - level) * smoothstep(-1.95, HEADLAMP_TIP, z)
}

/// Bends one dense line of a grid along itself (its points at `at(k)`,
/// `count` of them, and their normals): each row between `lo` and `hi`
/// (control rows) takes the surface's point from where the map through
/// `knots` (each a row and the row it is to show) sends it, so the shape
/// stays as it was and only its rows move along it.
fn bend(
    points: &mut [DVec3],
    normals: &mut [DVec3],
    at: impl Fn(usize) -> usize,
    count: usize,
    lo: f64,
    knots: &[(f64, f64)],
    hi: f64,
) {
    let line: Vec<(DVec3, DVec3)> = (0..count)
        .map(|k| (points[at(k)], normals[at(k)]))
        .collect();
    let mut map = vec![(lo, lo)];
    map.extend_from_slice(knots);
    map.push((hi, hi));
    for k in 0..count {
        let r = k as f64 / STEP;
        if r <= lo || r >= hi {
            continue;
        }
        let n = map
            .partition_point(|&(from, _)| from <= r)
            .clamp(1, map.len() - 1);
        let ((a, ta), (b, tb)) = (map[n - 1], map[n]);
        let to = (ta + (tb - ta) * (r - a) / (b - a).max(1e-9)) * STEP;
        let m = (to.floor() as usize).min(count - 2);
        let t = to - m as f64;
        points[at(k)] = line[m].0.lerp(line[m + 1].0, t);
        normals[at(k)] = line[m].1.lerp(line[m + 1].1, t).normalize_or_zero();
    }
}

/// Where the side glass ends at row `v`: at the quarter window's leaning
/// back edge across the glass, at [`GLASS_END`] above and below it.
fn glass_end(v: f64) -> f64 {
    let (foot, top) = SIDE_GLASS;
    let t = ((v - foot) / (top - foot)).clamp(0.0, 1.0);
    let edge = QUARTER_END.0 + (QUARTER_END.1 - QUARTER_END.0) * t;
    let on = smoothstep(foot - 0.75, foot, v) * (1.0 - smoothstep(top, top + 0.6, v));
    GLASS_END + (edge - GLASS_END) * on
}

/// The row the quarter window's foot shows at `z`: rising from the rear
/// door's back, and back down behind the window.
fn quarter_foot(z: f64) -> f64 {
    let t = ((z - DOOR_FRAME.1) / (QUARTER_END.0 - DOOR_FRAME.1)).clamp(0.0, 1.0);
    let back = 1.0 - smoothstep(QUARTER_END.0 + 0.02, QUARTER_END.0 + 0.14, z);
    SIDE_GLASS.0 + QUARTER_RISE * t * back
}

/// The grille's half width (a column) at row `v`: narrowing from its top
/// to its foot, and back to its top's just outside it, so the grid's
/// columns there are as they were.
fn grille_half(v: f64) -> f64 {
    let (foot, top) = GRILLE_ROWS;
    let t = ((v - foot) / (top - foot)).clamp(0.0, 1.0);
    let inside = GRILLE_FOOT_HALF + (GRILLE_HALF - GRILLE_FOOT_HALF) * t;
    let out = smoothstep(foot - 0.75, foot, v) * (1.0 - smoothstep(top, top + 0.75, v));
    GRILLE_HALF + (inside - GRILLE_HALF) * out
}

/// A fog lamp pocket's sides (columns) at row `v`: drawn in toward its
/// top and round at its foot and top, so it reads as a rounded, tapering
/// pocket instead of an upright box; its own columns away from it.
fn fog_side(v: f64) -> (f64, f64) {
    let ((u0, u1), (v0, v1)) = FOG;
    let t = ((v - v0) / (v1 - v0)).clamp(0.0, 1.0);
    // Round at both ends (a quarter circle's worth in each), the inner
    // side drawn well in toward the top, the outer a little.
    let round = |t: f64| 1.0 - (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0).sqrt();
    let width = u1 - u0;
    let inner = u0 + width * (FOG_TAPER * t + 0.35 * round(t));
    let outer = u1 - width * (0.08 * t + 0.25 * round(t));
    let on = smoothstep(v0 - 0.5, v0, v) * (1.0 - smoothstep(v1, v1 + 0.5, v));
    (u0 + (inner - u0) * on, u1 + (outer - u1) * on)
}

/// How far in a fog pocket's inner side draws toward its top (a share of
/// its width).
const FOG_TAPER: f64 = 0.3;

/// The bumper's sculpting, out along the nose's own normals (metres, in
/// at a negative): the scoop round each fog lamp's pocket and the crease
/// running from it, at column `u`, row `v`.
fn bumper_relief(s: &Surfaces, u: f64, v: f64) -> f64 {
    let ((u0, u1), (v0, v1)) = FOG;
    let soft =
        |x: f64, a: f64, b: f64, w: f64| smoothstep(a - w, a, x) * (1.0 - smoothstep(b, b + w, x));
    let scoop = -FOG_SCOOP * soft(u, u0, u1, 0.25) * soft(v, v0, v1, 0.6);
    // The crease: a thin ridge along a line from the pocket's top up and
    // out, by the height of the surface (metres) off it, fading at its
    // ends.
    let ((ua, va), (ub, vb)) = CREASE;
    let along = ((u - ua) / (ub - ua)).clamp(0.0, 1.0);
    let row = va + (vb - va) * along;
    let height = |v: f64| front_at(s, (u / OUTER).min(1.0), v).0.y;
    let off = height(v) - height(row);
    let fade = smoothstep(ua - 0.05, ua + 0.25, u) * (1.0 - smoothstep(ub - 0.35, ub, u));
    let crease = CREASE_HEIGHT * fade * (-(off / CREASE_WIDTH).powi(2)).exp();
    scoop + crease
}

/// Sculpts the bumper (see [`bumper_relief`]) and lights it again: new
/// normals where it moved, the nose's own elsewhere (its edges' are the
/// side's too).
fn sculpt_bumper(s: &mut Surfaces) {
    let (columns, rows) = (s.front.stations, s.front.rows);
    let moves: Vec<f64> = (0..columns * rows)
        .map(|k| bumper_relief(s, (k / rows) as f64 / STEP, (k % rows) as f64 / STEP))
        .collect();
    for (k, d) in moves.iter().enumerate() {
        let n = s.front_normals[k];
        s.front.points[k] += n * *d;
    }
    let fresh = shell::normals(&grid_of(&s.front));
    for i in 1..columns - 1 {
        for j in 1..rows - 1 {
            let near =
                (i - 1..=i + 1).any(|a| (j - 1..=j + 1).any(|b| moves[a * rows + b].abs() > 1e-5));
            if near {
                s.front_normals[i * rows + j] = fresh[i * rows + j];
            }
        }
    }
}

/// Bends the grids' rows so that the lamps' feet and the tail lamp's top
/// run along rows (see [`HEADLAMP_ROW`]), and the nose's columns so that
/// the grille's narrowing sides run along a column.
fn bend_for_lamps(ends: &Ends, s: &mut Surfaces) {
    let (columns, rows) = (s.front.stations, s.front.rows);
    for j in 0..rows {
        let v = j as f64 / STEP;
        bend(
            &mut s.front.points,
            &mut s.front_normals,
            |k| k * rows + j,
            columns,
            0.25,
            &[
                (GRILLE_HALF, grille_half(v)),
                (
                    GRILLE_HALF + GRILLE_FRAME.0,
                    grille_half(v) + GRILLE_FRAME_WIDTH,
                ),
                (FOG.0.0, fog_side(v).0),
                (FOG.0.1, fog_side(v).1),
            ],
            FOG_BEND_END,
        );
    }
    // The nose: the headlamp's foot rising toward the corner.
    let rows = s.front.rows;
    for i in 0..s.front.stations {
        let u = (i as f64 / STEP).max(HEADLAMP_INNER);
        bend(
            &mut s.front.points,
            &mut s.front_normals,
            |k| i * rows + k,
            rows,
            5.0,
            &[(HEADLAMP_ROW, headlamp_foot(u))],
            BONNET_LINE,
        );
    }
    // The back: the tail lamp tapering toward its inner end.
    let (stations, rows) = (s.back.stations, s.back.rows);
    for j in 0..rows {
        let u = (j as f64 / STEP).max(LAMP_INNER);
        let (foot, top) = lamp_rows(u);
        bend(
            &mut s.back.points,
            &mut s.back_normals,
            |k| k * rows + j,
            stations,
            FOLD_ROW,
            &[(LAMP_ROW, foot), (LAMP_TOP_ROW, top)],
            BACK_GLASS_FOOT,
        );
    }
    // Its inner end slanting: each row's columns moved along it so that
    // the lamp's inner column meets the end there.
    for i in 0..stations {
        let v = i as f64 / STEP;
        let up = ((v - LAMP_ROW) / (LAMP_TOP_ROW - LAMP_ROW)).clamp(0.0, 1.0);
        bend(
            &mut s.back.points,
            &mut s.back_normals,
            |k| i * rows + k,
            rows,
            LAMP_INNER - 0.4,
            &[(LAMP_INNER, LAMP_INNER + LAMP_SLANT * (1.0 - up))],
            TAILGATE_HALF - 0.1,
        );
    }
    // The side: the tail lamp's foot rising to its point along the
    // quarter, and the headlamp's along the top of the wing.
    let rows = s.side.rows;
    let mid = 7 << LEVELS;
    for i in 0..s.side.stations {
        let z = s.side.at(i, mid).z;
        // Behind the rear wheel, the bumper's black band's top up the
        // arch's back edge.
        if z > DIFFUSER_POINT - 0.02 {
            bend(
                &mut s.side.points,
                &mut s.side_normals,
                |k| i * rows + k,
                rows,
                2.0,
                &[(DIFFUSER_ROW, side_diffuser_top(ends, z))],
                FOLD_ROW + 2.0,
            );
        }
        let knots = if z > LAMP_TIP - 0.05 {
            (
                FOLD_ROW + 3.0,
                (SIDE_LAMP_ROW, side_lamp_foot(ends, z)),
                SIDE_LAMP_TOP,
            )
        } else if z < HEADLAMP_TIP + 0.05 {
            (9.0, (WING_HEADLAMP_ROW, wing_headlamp_foot(z)), 12.95)
        } else if z > DOOR_FRAME.1 - 0.05 && z < QUARTER_END.0 + 0.15 {
            (9.6, (SIDE_GLASS.0, quarter_foot(z)), SIDE_GLASS.1)
        } else {
            continue;
        };
        let (lo, knot, hi) = knots;
        bend(
            &mut s.side.points,
            &mut s.side_normals,
            |k| i * rows + k,
            rows,
            lo,
            &[knot],
            hi,
        );
    }
    // The quarter window's back edge: each row's stations along it, so
    // that the one at the glass's end shows where the edge crosses that
    // row.
    let (stations, rows) = (s.side.stations, s.side.rows);
    let index_at = |z: f64, j: usize, points: &[DVec3]| -> Option<f64> {
        (0..stations - 1).find_map(|k| {
            let (a, b) = (points[k * rows + j].z, points[(k + 1) * rows + j].z);
            ((a..b).contains(&z)).then(|| (k as f64 + (z - a) / (b - a)) / STEP)
        })
    };
    for j in 0..rows {
        let v = j as f64 / STEP;
        let end = glass_end(v);
        if (end - GLASS_END).abs() < 1e-6 {
            continue;
        }
        let (Some(from), Some(to)) = (
            index_at(GLASS_END, j, &s.side.points),
            index_at(end, j, &s.side.points),
        ) else {
            continue;
        };
        bend(
            &mut s.side.points,
            &mut s.side_normals,
            |k| k * rows + j,
            stations,
            from - 1.0,
            &[(from, to)],
            from + 1.0,
        );
    }
}

/// A painted panel.
fn paint(panel: u16) -> Region {
    Region::panel(panel)
}

/// Black trim with a slim gap round it.
fn black(panel: u16) -> Region {
    Region {
        gap: 0.002,
        flange: 0.01,
        ..Region::plain(Look::GlossBlack, panel)
    }
}

fn headlamp() -> Region {
    Region {
        cavity: 0.08,
        flange_look: Look::GlossBlack,
        gap: 0.002,
        ..Region::glass(Look::HeadLens, panel::HEADLAMP, 0.002)
    }
}

/// The tail lamp's clear part, the reversing lamp, in the lid's lamp.
fn reversing_lamp() -> Region {
    Region {
        cavity: 0.05,
        flange_look: Look::TailHousing,
        gap: 0.002,
        ..Region::glass(Look::HeadLens, panel::TAIL_LAMP_LID, 0.001)
    }
}

fn tail_lamp(panel: u16) -> Region {
    Region {
        cavity: 0.05,
        flange_look: Look::TailHousing,
        gap: 0.002,
        ..Region::glass(Look::TailLens, panel, 0.001)
    }
}

/// Whether the rear bumper's black band is open at the side's station
/// `i`: not where the rear arch's cut squeezes all its rows into one
/// point (the band's tip). Cells there fan out from that point, and a
/// band started in them met the paint at a point of many corners, which
/// left a ragged piece at its tip.
fn band_open(s: &Surfaces, i: usize) -> bool {
    let (foot, top) = ((2.0 * STEP) as usize, (DIFFUSER_ROW * STEP) as usize);
    s.side.at(i, foot).distance(s.side.at(i, top)) > 0.001
}

/// The side's cell at station `i`, row `j`.
fn side_region(shape: &Shape, ends: &Ends, s: &Surfaces, i: usize, j: usize) -> Option<Region> {
    use panel::*;
    let rows = s.side.rows;
    if s.open[i * rows + j] && s.open[(i + 1) * rows + j] {
        return None;
    }
    let (_, v) = cell(i, j);
    let (a, b) = (s.side.at(i, j), s.side.at(i + 1, j));
    let z = (a.z + b.z) / 2.0;
    let cowl = ends.front.cowl;
    let arched = arch_top(shape.arch, z).is_some();
    let body = if z < DOOR_FRONT {
        FENDER
    } else if z < (B_PILLAR.0 + B_PILLAR.1) / 2.0 {
        FRONT_DOOR
    } else if z < DOOR_BACK {
        REAR_DOOR
    } else {
        QUARTER
    };
    let rise = shape.glass_top(z) - shape.belt(z);
    let glass_z = z > MIRROR_SAIL && z < glass_end(v) && rise > 0.05;
    let quarter = z > DOOR_FRAME.1;
    let pillar = (B_PILLAR.0..B_PILLAR.1).contains(&z) || (DOOR_FRAME.0..DOOR_FRAME.1).contains(&z);
    // The windows' black frames: round each one's ends and along its top.
    let framed = [
        MIRROR_SAIL,
        B_PILLAR.0,
        B_PILLAR.1,
        DOOR_FRAME.0,
        DOOR_FRAME.1,
        glass_end(v),
    ]
    .iter()
    .any(|e| (z - e).abs() < 0.02)
        || rise < 0.09;
    let lamp = z > LAMP_TIP && (SIDE_LAMP_ROW..SIDE_LAMP_TOP).contains(&v);
    Some(match v {
        // The rear bumper's black lower band, from the back round the
        // corner and up the rear arch's back edge.
        v if (2.0..DIFFUSER_ROW).contains(&v) && z > DIFFUSER_POINT - 0.02 && band_open(s, i) => {
            Region {
                gap: 0.002,
                ..Region::plain(Look::BlackPlastic, DIFFUSER)
            }
        }
        _ if v < 2.5 => Region::plain(Look::Underbody, UNDER),
        _ if lamp => tail_lamp(TAIL_LAMP),
        v if z < HEADLAMP_TIP && (WING_HEADLAMP_ROW..13.0).contains(&v) => headlamp(),
        v if z < FRONT_BUMPER_END && v < 10.0 => paint(FRONT_BUMPER),
        // Behind the rear wheel the bumper wraps round to the arch.
        v if v < 6.5 && z > REAR_AXLE && !arched => paint(REAR_BUMPER),
        // Round the arches the wing's panel reaches up to the crease,
        // but not into a door.
        v if v < 7.0 && arched && !(DOOR_FRONT..DOOR_BACK).contains(&z) => {
            paint(if z < 0.0 { FENDER } else { QUARTER })
        }
        v if v < 3.6 && z < REAR_AXLE => paint(ROCKER),
        v if v < 10.0 => paint(body),
        // Ahead of the windscreen: the wing's top, the bonnet over it.
        v if z < cowl && v < 13.0 => paint(FENDER),
        _ if z < cowl => paint(HOOD),
        _ if z < cowl + 0.04 && v >= 13.0 => black(TRIM),
        v if v < 13.0 && z < MIRROR_SAIL => {
            if rise > 0.03 {
                black(TRIM)
            } else {
                paint(FENDER)
            }
        }
        // Under the quarter window's rising foot the pillar's paint.
        v if v < SIDE_GLASS.0 - 0.125 && glass_z && quarter => paint(QUARTER),
        // The side glass, black round its edges and between the doors.
        v if v < 13.0
            && glass_z
            && (pillar || framed || !(SIDE_GLASS.0..=SIDE_GLASS.1).contains(&v)) =>
        {
            black(TRIM)
        }
        v if v < 13.0 && glass_z => Region::glass(
            if z < B_PILLAR.0 {
                Look::SideGlass
            } else {
                Look::TintedGlass
            },
            if z < B_PILLAR.0 {
                GLASS_SIDE_FRONT
            } else if z < DOOR_FRAME.0 {
                GLASS_SIDE_REAR
            } else {
                GLASS_QUARTER
            },
            0.006,
        ),
        v if v < 13.0 => paint(QUARTER),
        // The windscreen, a black band printed round its edge.
        _ if z < ROOF_FRONT => {
            if v < 13.3 || !(cowl + 0.075..=ROOF_FRONT - 0.035).contains(&z) {
                Region::glass(Look::GlossBlack, GLASS_FRONT, 0.004)
            } else {
                Region::glass(Look::Glass, GLASS_FRONT, 0.004)
            }
        }
        // The roof, one with the quarters and the pillars.
        _ => paint(QUARTER),
    })
}

/// The nose's cell at column `i`, row `j`.
fn front_region(i: usize, j: usize) -> Option<Region> {
    use panel::*;
    let (u, v) = cell(i, j);
    let grille = Region::recessed(Look::GlossBlack, GRILLE, 0.07, Look::BlackPlastic);
    let intake = Region::recessed(Look::BlackPlastic, INTAKE, 0.04, Look::BlackPlastic);
    let (foot, top) = GRILLE_ROWS;
    let (frame_u, frame_v) = GRILLE_FRAME;
    let ((fog_u0, fog_u1), (fog_v0, fog_v1)) = FOG;
    Some(match v {
        v if v < SPLITTER => Region {
            gap: 0.002,
            ..Region::plain(Look::BlackPlastic, DIFFUSER)
        },
        v if v >= BONNET_LINE => paint(HOOD),
        v if u >= HEADLAMP_INNER && v >= HEADLAMP_ROW => headlamp(),
        v if u < GRILLE_HALF && (foot..top).contains(&v) => grille,
        v if u < GRILLE_HALF + frame_u && (foot - frame_v..top + frame_v).contains(&v) => Region {
            gap: 0.002,
            ..Region::plain(Look::Chrome, GRILLE_SURROUND)
        },
        v if u < INTAKE_HALF && (INTAKE_ROWS.0..INTAKE_ROWS.1).contains(&v) => intake,
        v if (fog_u0..fog_u1).contains(&u) && (fog_v0..fog_v1).contains(&v) => {
            Region::recessed(Look::BlackPlastic, FOG_POCKET, 0.035, Look::BlackPlastic)
        }
        _ => paint(FRONT_BUMPER),
    })
}

/// The back's cell at row `i`, column `j`.
fn back_region(i: usize, j: usize) -> Option<Region> {
    use panel::*;
    let (v, u) = cell(i, j);
    let tailgate = |v: f64| {
        if u >= TAILGATE_SIDE || (v < BACK_GLASS_FOOT && u >= TAILGATE_HALF) {
            QUARTER
        } else {
            TRUNK
        }
    };
    Some(match v {
        v if v < REAR_DIFFUSER => Region {
            gap: 0.002,
            ..Region::plain(Look::BlackPlastic, DIFFUSER)
        },
        v if (REAR_PLATE.0..REAR_PLATE.1).contains(&v) && u < REAR_PLATE_HALF => {
            Region::recessed(Look::Paint, PLATE, 0.018, Look::Paint)
        }
        v if v < TAILGATE_FOOT => paint(REAR_BUMPER),
        v if v >= TAILGATE_TOP => paint(QUARTER),
        v if u >= LAMP_INNER && (LAMP_ROW..LAMP_TOP_ROW).contains(&v) => {
            let (share, (from, to)) = CLEAR_LAMP;
            if (from..to).contains(&u) && v < LAMP_ROW + share * (LAMP_TOP_ROW - LAMP_ROW) {
                return Some(reversing_lamp());
            }
            tail_lamp(if u < TAILGATE_HALF {
                TAIL_LAMP_LID
            } else {
                TAIL_LAMP
            })
        }
        // The back glass in the tailgate, a black band printed round it.
        v if v >= BACK_GLASS_FOOT && u < TAILGATE_SIDE => {
            if !(BACK_GLASS_FOOT + 0.375..=TAILGATE_TOP - 0.5).contains(&v)
                || u > TAILGATE_SIDE - 0.375
            {
                Region::glass(Look::GlossBlack, GLASS_REAR, 0.004)
            } else {
                Region::glass(Look::TintedGlass, GLASS_REAR, 0.004)
            }
        }
        v => paint(tailgate(v)),
    })
}

/// The lamps' insides: each lamp's cells again, sunk to the back of its
/// housing.
fn lamp_back(r: Option<Region>) -> Option<Region> {
    let r = r?;
    match r.look {
        // Dark inside, round the projector's bright bowl: a pale housing
        // read as a white lamp.
        Look::HeadLens if r.panel == panel::HEADLAMP => {
            Some(Region::sunk(Look::BrushedSteel, 30, 0.07))
        }
        // The reversing lamp's: a bright reflector behind its clear lens.
        Look::HeadLens => Some(Region::sunk(Look::LampChrome, 33, 0.05)),
        Look::TailLens => Some(Region::sunk(Look::TailHousing, 32, 0.05)),
        _ => None,
    }
}

/// A point on the side at `z`, `v` rows up, and the way out there.
fn side_at(s: &Surfaces, z: f64, v: f64) -> (DVec3, DVec3) {
    let side = &s.side;
    let rows = side.rows;
    let j = ((v * STEP) as usize).min(rows - 2);
    let t = v * STEP - j as f64;
    let mid = 7 << LEVELS;
    let i = (0..side.stations - 1)
        .find(|&i| side.at(i + 1, mid).z > z)
        .unwrap_or(side.stations - 2);
    let (z0, z1) = (side.at(i, mid).z, side.at(i + 1, mid).z);
    let s_ = ((z - z0) / (z1 - z0).max(1e-9)).clamp(0.0, 1.0);
    let at = |i: usize| side.at(i, j).lerp(side.at(i, j + 1), t);
    let n = |i: usize| {
        s.side_normals[i * rows + j]
            .lerp(s.side_normals[i * rows + j + 1], t)
            .normalize()
    };
    (
        at(i).lerp(at(i + 1), s_),
        n(i).lerp(n(i + 1), s_).normalize(),
    )
}

/// A point across the nose (`a` 0 the middle to 1 the outline), `v` rows
/// up, and the way out there.
fn front_at(s: &Surfaces, a: f64, v: f64) -> (DVec3, DVec3) {
    let f = &s.front;
    let (i, j) = (
        ((a * OUTER * STEP).round() as usize).min(f.stations - 1),
        ((v * STEP).round() as usize).min(f.rows - 1),
    );
    (f.at(i, j), s.front_normals[i * f.rows + j])
}

/// A point across the back (`a` 0 the middle to 1 the outline), `v` rows
/// up, and the way out there.
fn back_at(s: &Surfaces, a: f64, v: f64) -> (DVec3, DVec3) {
    let b = &s.back;
    let (i, j) = (
        ((v * STEP).round() as usize).min(b.stations - 1),
        ((a * OUTER * STEP).round() as usize).min(b.rows - 1),
    );
    (b.at(i, j), s.back_normals[i * b.rows + j])
}

/// The lip over the back glass: the roof carried on back past its edge a
/// few centimetres, thin, its ends drawn in round the roof's corners.
fn roof_lip(s: &Surfaces) -> axcenity_mesh_edit::profile::Body {
    let count = 24;
    let points: Vec<(DVec3, DVec3)> = (0..=count)
        .map(|k| {
            let a = k as f64 / count as f64 * 2.0 - 1.0;
            let (p, n) = back_at(s, a.abs() * ROOF_LIP_REACH, TAILGATE_TOP + 0.06);
            let mirror = |v: DVec3| DVec3::new(v.x * a.signum(), v.y, v.z);
            (mirror(p), mirror(n))
        })
        .collect();
    // Out over the glass along the roof's own way back (its normal tipped
    // level), and its face's middle a little under the roof's line.
    let up = DVec3::Y;
    let line: Vec<DVec3> = points
        .iter()
        .map(|&(p, n)| {
            let back = DVec3::new(0.0, 0.0, n.z.max(0.2)).normalize();
            p + back * (ROOF_LIP.0 / 2.0) - up * (ROOF_LIP.1 / 2.0)
        })
        .collect();
    let width = |t: f64| {
        let ends = (2.0 * t - 1.0).abs();
        ROOF_LIP.0 * (1.0 - 0.7 * smoothstep(0.75, 1.0, ends))
    };
    beam(&line, &width, ROOF_LIP.1, up)
}

/// How far back the lip reaches over the glass and how thick it is
/// (metres), and how far out across the back it runs (a share of the
/// back's half width).
const ROOF_LIP: (f64, f64) = (0.06, 0.018);
const ROOF_LIP_REACH: f64 = 0.8;

/// The tail lamp's one light strip, just behind its lens: from its inner
/// end across the back, curving down to the corner and round it, then up
/// along the quarter into its point.
fn tail_lamp_strip(ends: &Ends, s: &Surfaces) -> axcenity_mesh_edit::profile::Body {
    let sunk = |(p, n): (DVec3, DVec3)| p - n * 0.012;
    let mut strip: Vec<DVec3> = (0..=16)
        .map(|k| {
            let u = LAMP_INNER + 0.15 + (OUTER - LAMP_INNER - 0.15) * k as f64 / 16.0;
            sunk(back_at(
                s,
                u / OUTER,
                LAMP_ROW + STRIP_AT * (LAMP_TOP_ROW - LAMP_ROW),
            ))
        })
        .collect();
    let end = ends.back.side_end;
    for k in 1..=12 {
        let z = end - (end - LAMP_TIP - 0.05) * k as f64 / 12.0;
        let v = SIDE_LAMP_ROW + STRIP_AT * (SIDE_LAMP_TOP - SIDE_LAMP_ROW);
        let p = sunk(side_at(s, z, v));
        if strip.last().is_none_or(|q| q.distance(p) > 0.01) {
            strip.push(p);
        }
    }
    beam(&strip, &|_| 0.009, 0.006, DVec3::Y)
}

/// The fittings on one side: door handles, the headlamp's projector and
/// running lamp, the grille's slats, the tail lamp's strip, the mirror.
fn fittings(ends: &Ends, s: &Surfaces) -> Mesh {
    let mut mesh = Mesh::default();
    // Door handles under the shoulder line: a grip standing off the door
    // over a dark cup pressed in for the fingers.
    for z in [-0.30, 0.62] {
        let (p, n) = side_at(s, z, 6.95);
        let along = n.cross(DVec3::Y).normalize();
        let up = along.cross(n).normalize();
        mesh.add(
            Look::Seam,
            blob(p - n * 0.003, [n, up, along], [0.005, 0.026, 0.07], 2.6, 24),
        );
        let grip: Vec<DVec3> = (0..=12)
            .map(|k| {
                let t = k as f64 / 12.0 * 2.0 - 1.0;
                let off = 0.018 * (1.0 - t.powi(6)) + 0.001;
                p + along * (t * 0.085) + n * off + up * 0.006
            })
            .collect();
        mesh.add(Look::Chrome, beam(&grip, &|_| 0.016, 0.011, n));
    }
    // The headlamp: one projector deep in its housing, and a light guide
    // along its foot.
    let (p, n) = projector(s);
    mesh.extend(trim::projector(p - n * 0.05, n, 0.8, 0.034));
    let guide: Vec<DVec3> = (0..=14)
        .map(|k| {
            let u = HEADLAMP_INNER + 0.15 + (OUTER - HEADLAMP_INNER - 0.25) * k as f64 / 14.0;
            let (p, n) = front_at(s, u / OUTER, HEADLAMP_ROW + 0.45);
            p - n * 0.03
        })
        .collect();
    mesh.add(Look::RunningLamp, beam(&guide, &|_| 0.012, 0.012, DVec3::Z));
    // A mesh across the grille, well back in it (bars across and up,
    // the upright ones following its narrowing sides), and slats across
    // the intake.
    let slats = |rows: (f64, f64), half: f64, depth: f64, count: usize, mesh: &mut Mesh| {
        for k in 0..count {
            let v = rows.0 + (rows.1 - rows.0) * (k as f64 + 0.5) / count as f64;
            let points: Vec<DVec3> = (0..=12)
                .map(|m| {
                    let a = (half - 0.05) / OUTER * m as f64 / 12.0;
                    let (p, n) = front_at(s, a, v);
                    p - n * depth
                })
                .collect();
            mesh.add(
                Look::BlackPlastic,
                beam(&points, &|_| 0.004, 0.02, DVec3::Z),
            );
        }
    };
    slats(GRILLE_ROWS, GRILLE_HALF, 0.055, 9, &mut mesh);
    for k in 0..8 {
        let a = (GRILLE_HALF - 0.05) / OUTER * (k as f64 + 0.5) / 8.0;
        let points: Vec<DVec3> = (0..=16)
            .map(|m| {
                let span = GRILLE_ROWS.1 - GRILLE_ROWS.0 - 0.2;
                let v = GRILLE_ROWS.0 + 0.1 + span * m as f64 / 16.0;
                let (p, n) = front_at(s, a, v);
                p - n * 0.06
            })
            .collect();
        mesh.add(
            Look::BlackPlastic,
            beam(&points, &|_| 0.004, 0.02, DVec3::Z),
        );
    }
    slats(INTAKE_ROWS, INTAKE_HALF, 0.03, 2, &mut mesh);
    // The fog lamps, deep in their pockets.
    let ((fu0, fu1), (fv0, fv1)) = FOG;
    let (p, n) = front_at(s, (fu0 + fu1) / 2.0 / OUTER, (fv0 + fv1) / 2.0);
    mesh.extend(trim::projector(p - n * 0.03, n, 0.7, 0.03));
    // Bars across the pocket below and above its lamp, and a light strip
    // up its outer side.
    for k in [0.12, 0.24, 0.76, 0.88] {
        let v = fv0 + (fv1 - fv0) * k;
        let points: Vec<DVec3> = (0..=6)
            .map(|m| {
                let u = fu0 + 0.06 + (fu1 - fu0 - 0.12) * m as f64 / 6.0;
                let (p, n) = front_at(s, u / OUTER, v);
                p - n * 0.025
            })
            .collect();
        mesh.add(
            Look::BlackPlastic,
            beam(&points, &|_| 0.004, 0.012, DVec3::Z),
        );
    }
    let strip: Vec<DVec3> = (0..=8)
        .map(|m| {
            let v = fv0 + 0.3 + (fv1 - fv0 - 0.6) * m as f64 / 8.0;
            let (p, n) = front_at(s, (fu1 - 0.07) / OUTER, v);
            p - n * 0.02
        })
        .collect();
    mesh.add(Look::RunningLamp, beam(&strip, &|_| 0.007, 0.007, DVec3::Z));
    mesh.add(Look::TailGlow, tail_lamp_strip(ends, s));
    // A bright bar along the top of the reversing lamp's clear part, a
    // little way back inside the lamp.
    let (share, (from, to)) = CLEAR_LAMP;
    let v = LAMP_ROW + share * (LAMP_TOP_ROW - LAMP_ROW);
    let bar: Vec<DVec3> = (0..=8)
        .map(|k| {
            let u = from + 0.03 + (to - from - 0.06) * k as f64 / 8.0;
            let (p, n) = back_at(s, u / OUTER, v);
            p - n * 0.02
        })
        .collect();
    mesh.add(Look::LampChrome, beam(&bar, &|_| 0.005, 0.012, DVec3::Y));
    mesh.add(Look::Paint, roof_lip(s));
    mesh.extend(mirrors::housing_on(side_at(s, -0.9, 10.45)));
    mesh
}

/// The hatchback's body shell, both halves, with its fittings.
/// Where the headlamp's projector sits on the nose, and the way it faces.
fn projector(s: &Surfaces) -> (DVec3, DVec3) {
    front_at(s, 0.72, 8.6)
}

/// The middle of the projector's lens (metres, on the right), where its
/// beam starts.
pub fn headlamp_at(shape: &Shape, ends: &Ends) -> DVec3 {
    let (_, mut s) = surfaces(shape, ends, LEVELS);
    bend_for_lamps(ends, &mut s);
    let (p, n) = projector(&s);
    p - n * 0.05
}

pub fn body(shape: &Shape, ends: &Ends) -> Mesh {
    let (_, mut s) = surfaces(shape, ends, LEVELS);
    bend_for_lamps(ends, &mut s);
    sculpt_bumper(&mut s);
    sculpt_back(&mut s);
    let (side, front, back) = (grid_of(&s.side), grid_of(&s.front), grid_of(&s.back));
    let on_side = |i: usize, j: usize| side_region(shape, ends, &s, i, j);
    let mut mesh = skin_with(&side, &s.side_normals, on_side);
    mesh.extend(skin_with(&side, &s.side_normals, |i, j| {
        lamp_back(on_side(i, j))
    }));
    mesh.extend(skin_with(&front, &s.front_normals, front_region));
    mesh.extend(skin_with(&front, &s.front_normals, |i, j| {
        lamp_back(front_region(i, j))
    }));
    mesh.extend(skin_with(&back, &s.back_normals, back_region));
    mesh.extend(skin_with(&back, &s.back_normals, |i, j| {
        lamp_back(back_region(i, j))
    }));
    // The cabin's lining inside the side, behind its glass and up under
    // the roof, so the inside of the shell doesn't show through.
    mesh.extend(shell::lining(&side, 0.03, |i, j| {
        let (_, v) = cell(i, j);
        let z = s.side.at(i, j).z;
        if !(ends.front.cowl + 0.04..=GLASS_END + 0.4).contains(&z) || v < 8.6 {
            return None;
        }
        Some(if v < 10.5 {
            Look::DashSoft
        } else {
            Look::Headliner
        })
    }));
    mesh.extend(fittings(ends, &s));
    mesh.extend(lips(&s.side, &s.open, shape.arch));
    mesh.extend(wells(shape));
    let mut mesh = mesh.mirrored_too();
    mesh.extend(mirrors::glass());
    // Number plates with a made-up number (blank, they glared white): the
    // front one between the grille and the intake, the back one in its
    // recess on the bumper.
    let front = |a: f64, v: f64| front_at(&s, a.min(1.0), v);
    let rear = |a: f64, v: f64| back_at(&s, a.min(1.0), v);
    mesh.extend(trim::plate(
        &front,
        PLATE_ROW,
        0.02,
        DVec2::new(0.224, 0.05),
        PLATE,
    ));
    mesh.extend(trim::plate(
        &rear,
        (REAR_PLATE.0 + REAR_PLATE.1) / 2.0,
        0.018,
        REAR_PLATE_SIZE,
        PLATE,
    ));
    let _ = FRONT_END;
    // What it collides as: the lower body and the greenhouse, from the
    // surface's own extent.
    let points = || {
        s.side
            .points
            .iter()
            .chain(&s.front.points)
            .chain(&s.back.points)
    };
    let half = points().map(|p| p.x).fold(0.0, f64::max);
    let nose = points().map(|p| p.z).fold(f64::MAX, f64::min);
    let tail = points().map(|p| p.z).fold(f64::MIN, f64::max);
    let corners = |rows: &[(f64, f64, f64)]| -> Vec<[f32; 3]> {
        [-1.0, 1.0]
            .iter()
            .flat_map(|&side| {
                rows.iter()
                    .map(move |&(x, y, z)| [(side * x) as f32, y as f32, z as f32])
            })
            .collect()
    };
    let lower = corners(&[
        (half, 0.20, nose + 0.08),
        (half, 0.20, tail - 0.08),
        (half, 0.84, nose + 0.25),
        (half, 0.98, tail - 0.12),
    ]);
    let upper = corners(&[
        (half - 0.10, 0.98, ends.front.cowl),
        (half - 0.14, 0.98, tail - 0.25),
        (half - 0.27, 1.42, ROOF_FRONT),
        (half - 0.29, 1.38, tail - 0.45),
    ]);
    if let Some((_, paint)) = mesh.bodies.iter_mut().find(|(l, _)| *l == Look::Paint) {
        paint.pieces = vec![lower, upper];
    }
    mesh
}
