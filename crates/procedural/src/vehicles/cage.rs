//! A control cage for a vehicle's body: a coarse grid of control points
//! over the right half, smoothed by subdivision into the surface, with
//! creased lines kept sharp.
//!
//! The cage is a grid of stations (nose to tail) by rows (from the middle
//! underneath, up the side, to the middle on top), as the body's shell is.
//! It is subdivided as a Catmull-Clark surface: on a grid of quads that is
//! a uniform cubic B-spline, so it can be done a direction at a time. A
//! B-spline lies inside its control points' hull, so the surface never
//! bulges past the cage the way an interpolating curve can. Its ends lie
//! on the middle plane (X = 0), where the left half mirrors it, so they're
//! subdivided against a mirrored copy and stay on that plane, smooth across
//! it.
//!
//! A crease is a whole control row or station kept sharp across: a
//! shoulder line or a sill's edge along the car, a corner up the tail.
//! Sharpness is how many subdivision steps it stays sharp for; past them it
//! smooths out, so 1.5 is a tight radius and 4 a hard edge.

use glam::DVec3;

/// A cage: `stations` by `rows` control points, station by station.
#[derive(Clone, Debug)]
pub struct Cage {
    pub stations: usize,
    pub rows: usize,
    pub points: Vec<DVec3>,
    /// Each control row's sharpness across it (0 smooth).
    pub row_creases: Vec<f64>,
    /// Each control station's sharpness across it.
    pub station_creases: Vec<f64>,
    /// For a station creased only part of the way round, the rows it's
    /// creased between (fading over a quarter of a row at each end); a
    /// station not listed is creased all the way.
    pub station_crease_rows: Vec<(usize, f64, f64)>,
    /// A row's crease scaled at one control station, (row, station,
    /// factor): a crease that softens part of the way round (0 smooth
    /// there); the dense stations between blend from one to the next.
    pub row_crease_scale: Vec<(usize, usize, f64)>,
    /// A crease added to a row at one control station, (row, station,
    /// sharpness), after any scale: a crease only part of the way round.
    pub row_crease_add: Vec<(usize, usize, f64)>,
}

/// The subdivided surface: a dense grid of points with the control
/// grid's parameters, a station or row of the cage `2^levels` apart.
#[derive(Clone, Debug)]
pub struct Surface {
    pub stations: usize,
    pub rows: usize,
    pub points: Vec<DVec3>,
    levels: u32,
}

impl Cage {
    pub fn at(&self, i: usize, j: usize) -> DVec3 {
        self.points[i * self.rows + j]
    }

    /// The cage subdivided `levels` times.
    pub fn subdivide(&self, levels: u32) -> Surface {
        // Down each station first (across the rows' creases), then along
        // each new row (across the stations').
        let mut columns: Vec<Vec<DVec3>> = (0..self.stations)
            .map(|i| (0..self.rows).map(|j| self.at(i, j)).collect())
            .collect();
        for (i, column) in columns.iter_mut().enumerate() {
            let mut creases = self.row_creases.clone();
            for &(j, at, factor) in &self.row_crease_scale {
                if at == i {
                    creases[j] *= factor;
                }
            }
            for &(j, at, sharpness) in &self.row_crease_add {
                if at == i {
                    creases[j] += sharpness;
                }
            }
            *column = refine(column, &creases, levels);
        }
        let rows = columns[0].len();
        let scale = f64::from(1u32 << levels);
        let mut dense: Vec<Vec<DVec3>> = (0..rows)
            .map(|j| {
                let row: Vec<DVec3> = columns.iter().map(|c| c[j]).collect();
                let v = j as f64 / scale;
                let mut creases = self.station_creases.clone();
                for &(i, from, to) in &self.station_crease_rows {
                    let fade = ((v - from) / 0.25).min((to - v) / 0.25).clamp(0.0, 1.0);
                    creases[i] *= fade;
                }
                refine(&row, &creases, levels)
            })
            .collect();
        let stations = dense[0].len();
        let mut points = Vec::with_capacity(stations * rows);
        for i in 0..stations {
            for row in &mut dense {
                points.push(row[i]);
            }
        }
        Surface {
            stations,
            rows,
            points,
            levels,
        }
    }
}

impl Surface {
    /// A dense grid `levels` steps finer than its cage, station by
    /// station.
    pub fn from_points(stations: usize, rows: usize, points: Vec<DVec3>, levels: u32) -> Surface {
        assert_eq!(points.len(), stations * rows);
        Surface {
            stations,
            rows,
            points,
            levels,
        }
    }

    pub fn at(&self, i: usize, j: usize) -> DVec3 {
        self.points[i * self.rows + j]
    }

    /// The point at control parameters `u` (stations) and `v` (rows),
    /// between the dense points.
    pub fn sample(&self, u: f64, v: f64) -> DVec3 {
        let scale = f64::from(1u32 << self.levels);
        let (u, v) = (
            (u * scale).clamp(0.0, (self.stations - 1) as f64),
            (v * scale).clamp(0.0, (self.rows - 1) as f64),
        );
        let (i, j) = (
            (u.floor() as usize).min(self.stations - 2),
            (v.floor() as usize).min(self.rows - 2),
        );
        let (s, t) = (u - i as f64, v - j as f64);
        let a = self.at(i, j).lerp(self.at(i, j + 1), t);
        let b = self.at(i + 1, j).lerp(self.at(i + 1, j + 1), t);
        a.lerp(b, s)
    }
}

/// The middle plane's mirror image of `p`.
fn mirrored(p: DVec3) -> DVec3 {
    DVec3::new(-p.x, p.y, p.z)
}

/// A line of control points subdivided `levels` times as a cubic
/// B-spline, its ends on the middle plane, `creases` the sharpness at each
/// point.
fn refine(points: &[DVec3], creases: &[f64], levels: u32) -> Vec<DVec3> {
    let mut line = points.to_vec();
    let mut sharp = creases.to_vec();
    for _ in 0..levels {
        let n = line.len();
        let before = |k: usize| {
            if k == 0 {
                mirrored(line[1])
            } else {
                line[k - 1]
            }
        };
        let after = |k: usize| {
            if k + 1 == n {
                mirrored(line[n - 2])
            } else {
                line[k + 1]
            }
        };
        let mut next = Vec::with_capacity(2 * n - 1);
        let mut next_sharp = Vec::with_capacity(2 * n - 1);
        for k in 0..n {
            let smooth = (before(k) + line[k] * 6.0 + after(k)) / 8.0;
            let s = sharp[k].clamp(0.0, 1.0);
            next.push(smooth.lerp(line[k], s));
            next_sharp.push((sharp[k] - 1.0).max(0.0));
            if k + 1 < n {
                next.push((line[k] + line[k + 1]) / 2.0);
                next_sharp.push(0.0);
            }
        }
        line = next;
        sharp = next_sharp;
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sharp_row_stays_on_its_control_points_and_a_smooth_one_pulls_in() {
        // A tent: a ridge up the middle row.
        let mut points = Vec::new();
        for i in 0..4 {
            for j in 0..5 {
                let y = if j == 2 { 1.0 } else { 0.0 };
                points.push(DVec3::new(0.3 + j as f64, y, i as f64));
            }
        }
        let mut cage = Cage {
            stations: 4,
            rows: 5,
            points,
            row_creases: vec![0.0; 5],
            station_creases: vec![0.0; 4],
            station_crease_rows: Vec::new(),
            row_crease_scale: Vec::new(),
            row_crease_add: Vec::new(),
        };
        let smooth = cage.subdivide(4).sample(1.5, 2.0).y;
        cage.row_creases[2] = 10.0;
        let sharp = cage.subdivide(4).sample(1.5, 2.0).y;
        assert!((sharp - 1.0).abs() < 1e-9, "{sharp}");
        assert!(smooth < 0.8, "{smooth}");
    }

    #[test]
    fn its_ends_stay_on_the_middle_plane() {
        let mut points = Vec::new();
        for i in 0..3 {
            for j in 0..4 {
                let x = if j == 0 || j == 3 { 0.0 } else { 1.0 };
                points.push(DVec3::new(x, j as f64, i as f64));
            }
        }
        let cage = Cage {
            stations: 3,
            rows: 4,
            points,
            row_creases: vec![0.0; 4],
            station_creases: vec![0.0; 3],
            station_crease_rows: Vec::new(),
            row_crease_scale: Vec::new(),
            row_crease_add: Vec::new(),
        };
        let surface = cage.subdivide(3);
        for i in 0..surface.stations {
            assert!(surface.at(i, 0).x.abs() < 1e-12);
            assert!(surface.at(i, surface.rows - 1).x.abs() < 1e-12);
        }
    }
}
