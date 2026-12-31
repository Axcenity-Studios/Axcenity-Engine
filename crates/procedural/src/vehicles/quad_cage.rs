//! A control cage of quads joined any way, not only as one grid:
//! subdivided as a Catmull-Clark surface with creased edges.
//!
//! [`super::cage`] subdivides one grid a direction at a time, which is
//! quick and exact, but a grid wrapped round a whole half body has to
//! turn its rows a quarter turn somewhere on the middle plane, and its
//! cells fold to a point there. A body whose back is its own patch, its
//! rows running across the back and the side's rows joined to them
//! round the corner, has three patches meeting at each of the back's
//! corners instead: a corner of three faces, as a box's is, which
//! Catmull-Clark rounds smoothly. This subdivides such a cage.
//!
//! The cage is the right half; the left is its mirror. Points flagged as
//! on the middle plane (X = 0) are shared by both halves, and the whole
//! body is subdivided at once, so it stays smooth across the plane.
//!
//! A patch, a rectangle of the cage's points, comes back as a dense grid,
//! so the rest of a body (regions, gaps, trims) can keep working on
//! grids.

use std::collections::HashMap;

use glam::DVec3;

/// A quad cage over the right half.
#[derive(Clone, Debug, Default)]
pub struct QuadCage {
    pub points: Vec<DVec3>,
    /// Whether each point lies on the middle plane.
    pub on_middle: Vec<bool>,
    /// Quads, anticlockwise seen from outside.
    pub faces: Vec<[usize; 4]>,
    /// Each creased edge's sharpness, by its two points (either order):
    /// how many steps it stays sharp for, as in [`super::cage`].
    pub creases: HashMap<(usize, usize), f64>,
}

/// A rectangle of points, `width` by `height`, row by row
/// (`index[j * width + i]`), its quads among the cage's.
#[derive(Clone, Debug)]
pub struct Patch {
    pub width: usize,
    pub height: usize,
    pub index: Vec<usize>,
}

impl Patch {
    pub fn at(&self, i: usize, j: usize) -> usize {
        self.index[j * self.width + i]
    }
}

/// An edge's key: its points in order.
fn key(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

impl QuadCage {
    pub fn add_point(&mut self, p: DVec3, on_middle: bool) -> usize {
        let p = if on_middle {
            DVec3::new(0.0, p.y, p.z)
        } else {
            p
        };
        self.points.push(p);
        self.on_middle.push(on_middle);
        self.points.len() - 1
    }

    pub fn crease(&mut self, a: usize, b: usize, sharpness: f64) {
        if sharpness > 0.0 {
            self.creases.insert(key(a, b), sharpness);
        }
    }

    pub fn sharpness(&self, a: usize, b: usize) -> f64 {
        self.creases.get(&key(a, b)).copied().unwrap_or(0.0)
    }

    /// Both halves: the right's points, then the mirror of each one off
    /// the middle plane; the right's faces, then the left's (wound the
    /// other way). Returns the whole and where each right point's mirror
    /// is.
    fn whole(&self) -> (Mesh, Vec<usize>) {
        let n = self.points.len();
        let mut points = self.points.clone();
        let mirror: Vec<usize> = (0..n)
            .map(|i| {
                if self.on_middle[i] {
                    i
                } else {
                    let p = self.points[i];
                    points.push(DVec3::new(-p.x, p.y, p.z));
                    points.len() - 1
                }
            })
            .collect();
        let mut faces = self.faces.clone();
        for f in &self.faces {
            faces.push([mirror[f[3]], mirror[f[2]], mirror[f[1]], mirror[f[0]]]);
        }
        let mut creases = HashMap::new();
        for (&(a, b), &s) in &self.creases {
            creases.insert(key(a, b), s);
            creases.insert(key(mirror[a], mirror[b]), s);
        }
        (
            Mesh {
                points,
                faces,
                creases,
            },
            mirror,
        )
    }

    /// The cage subdivided `levels` times, each patch as its dense grid
    /// of points (`2^levels` points a cage cell). The patches must be
    /// made of the cage's own quads.
    pub fn subdivide(&self, patches: &[Patch], levels: u32) -> Vec<Patch> {
        self.subdivide_points(patches, levels).1
    }

    /// The dense points and each patch's grid of them.
    pub fn subdivide_points(&self, patches: &[Patch], levels: u32) -> (Vec<DVec3>, Vec<Patch>) {
        let (points, _, patches) = self.subdivide_mesh(patches, levels);
        (points, patches)
    }

    /// The dense points, both halves' quads and each patch's grid.
    pub fn subdivide_mesh(
        &self,
        patches: &[Patch],
        levels: u32,
    ) -> (Vec<DVec3>, Vec<[usize; 4]>, Vec<Patch>) {
        let (mut mesh, _) = self.whole();
        let mut patches = patches.to_vec();
        for _ in 0..levels {
            let (next, map) = mesh.refine();
            patches = patches.iter().map(|p| map.patch(p)).collect();
            mesh = next;
        }
        (mesh.points, mesh.faces, patches)
    }

    /// The subdivided surface's normal at each dense point (its quads'
    /// area-weighted): for quads wound anticlockwise seen from outside,
    /// out of the body.
    pub fn normals(points: &[DVec3], faces: &[[usize; 4]]) -> Vec<DVec3> {
        let mut out = vec![DVec3::ZERO; points.len()];
        for f in faces {
            let n = (points[f[2]] - points[f[0]]).cross(points[f[3]] - points[f[1]]);
            for &k in f {
                out[k] += n;
            }
        }
        out.into_iter().map(|n| n.normalize_or_zero()).collect()
    }

    /// Each patch subdivided, as a dense grid of points.
    pub fn grids(&self, patches: &[Patch], levels: u32) -> Vec<(usize, usize, Vec<DVec3>)> {
        let (points, dense) = self.subdivide_points(patches, levels);
        dense
            .iter()
            .map(|p| {
                (
                    p.width,
                    p.height,
                    p.index.iter().map(|&k| points[k]).collect(),
                )
            })
            .collect()
    }
}

/// A closed quad mesh being subdivided.
struct Mesh {
    points: Vec<DVec3>,
    faces: Vec<[usize; 4]>,
    creases: HashMap<(usize, usize), f64>,
}

/// Where each point, edge and face of a mesh went in its refinement.
struct Refined {
    vertex: Vec<usize>,
    edge: HashMap<(usize, usize), usize>,
    face: HashMap<[usize; 4], usize>,
}

impl Refined {
    /// A face's new point, by its corners in any order.
    fn face_at(&self, corners: [usize; 4]) -> usize {
        let mut sorted = corners;
        sorted.sort_unstable();
        self.face[&sorted]
    }

    /// A patch's grid one step finer.
    fn patch(&self, p: &Patch) -> Patch {
        let (w, h) = (2 * p.width - 1, 2 * p.height - 1);
        let mut index = vec![0; w * h];
        for j in 0..h {
            for i in 0..w {
                let (ci, cj) = (i / 2, j / 2);
                index[j * w + i] = match (i % 2, j % 2) {
                    (0, 0) => self.vertex[p.at(ci, cj)],
                    (1, 0) => self.edge[&key(p.at(ci, cj), p.at(ci + 1, cj))],
                    (0, 1) => self.edge[&key(p.at(ci, cj), p.at(ci, cj + 1))],
                    _ => self.face_at([
                        p.at(ci, cj),
                        p.at(ci + 1, cj),
                        p.at(ci + 1, cj + 1),
                        p.at(ci, cj + 1),
                    ]),
                };
            }
        }
        Patch {
            width: w,
            height: h,
            index,
        }
    }
}

impl Mesh {
    /// One Catmull-Clark step: a point in each face, on each edge and
    /// for each old point, each quad split in four. A creased edge's new
    /// point is its middle and a point on two creased edges moves only
    /// along them; past a sharpness of 1 that's all, under it a blend
    /// with the smooth rule, and each new half edge is a step less sharp.
    fn refine(&self) -> (Mesh, Refined) {
        let n = self.points.len();
        let mut edge_faces: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
        let mut point_faces: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut point_edges: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (f, face) in self.faces.iter().enumerate() {
            for k in 0..4 {
                let (a, b) = (face[k], face[(k + 1) % 4]);
                let e = edge_faces.entry(key(a, b)).or_default();
                if e.is_empty() {
                    point_edges[a].push(b);
                    point_edges[b].push(a);
                }
                e.push(f);
                point_faces[a].push(f);
            }
        }
        let face_points: Vec<DVec3> = self
            .faces
            .iter()
            .map(|f| f.iter().map(|&k| self.points[k]).sum::<DVec3>() / 4.0)
            .collect();
        let sharp = |a: usize, b: usize| -> f64 {
            // An edge with one face is the cage's open edge: kept sharp.
            if edge_faces[&key(a, b)].len() < 2 {
                return 10.0;
            }
            self.creases.get(&key(a, b)).copied().unwrap_or(0.0)
        };

        let mut points = Vec::with_capacity(n + edge_faces.len() + self.faces.len());
        // Old points moved.
        let mut vertex = vec![0; n];
        for v in 0..n {
            let p = self.points[v];
            let around = &point_edges[v];
            let valence = around.len() as f64;
            let smooth = if around.is_empty() {
                p
            } else {
                let f = point_faces[v]
                    .iter()
                    .map(|&f| face_points[f])
                    .sum::<DVec3>()
                    / point_faces[v].len() as f64;
                let r = around
                    .iter()
                    .map(|&o| (p + self.points[o]) / 2.0)
                    .sum::<DVec3>()
                    / valence;
                (f + r * 2.0 + p * (valence - 3.0)) / valence
            };
            let creased: Vec<(usize, f64)> = around
                .iter()
                .map(|&o| (o, sharp(v, o)))
                .filter(|&(_, s)| s > 0.0)
                .collect();
            let s = if creased.is_empty() {
                0.0
            } else {
                creased.iter().map(|c| c.1).sum::<f64>() / creased.len() as f64
            };
            let target = match creased.len() {
                0 | 1 => smooth,
                2 => (self.points[creased[0].0] + p * 6.0 + self.points[creased[1].0]) / 8.0,
                _ => p,
            };
            let moved = if creased.len() < 2 {
                smooth
            } else {
                smooth.lerp(target, s.min(1.0))
            };
            vertex[v] = points.len();
            points.push(moved);
        }
        // Edge points.
        let mut edges: Vec<(usize, usize)> = edge_faces.keys().copied().collect();
        edges.sort_unstable();
        let mut edge = HashMap::with_capacity(edges.len());
        for &(a, b) in &edges {
            let mid = (self.points[a] + self.points[b]) / 2.0;
            let s = sharp(a, b);
            let fs = &edge_faces[&(a, b)];
            let smooth = if fs.len() == 2 {
                (self.points[a] + self.points[b] + face_points[fs[0]] + face_points[fs[1]]) / 4.0
            } else {
                mid
            };
            edge.insert((a, b), points.len());
            points.push(smooth.lerp(mid, s.min(1.0)));
        }
        // Face points.
        let mut face = HashMap::with_capacity(self.faces.len());
        let first_face = points.len();
        points.extend(face_points.iter().copied());
        let mut faces = Vec::with_capacity(self.faces.len() * 4);
        for (f, corners) in self.faces.iter().enumerate() {
            let mut sorted = *corners;
            sorted.sort_unstable();
            face.insert(sorted, first_face + f);
            for k in 0..4 {
                let (prev, here, next) = (corners[(k + 3) % 4], corners[k], corners[(k + 1) % 4]);
                faces.push([
                    vertex[here],
                    edge[&key(here, next)],
                    first_face + f,
                    edge[&key(prev, here)],
                ]);
            }
        }
        // The creases a step softer on each half edge.
        let mut creases = HashMap::new();
        for (&(a, b), &s) in &self.creases {
            let s = (s - 1.0).max(0.0);
            if s > 0.0 {
                let e = edge[&(a, b)];
                creases.insert(key(vertex[a], e), s);
                creases.insert(key(e, vertex[b]), s);
            }
        }
        (
            Mesh {
                points,
                faces,
                creases,
            },
            Refined { vertex, edge, face },
        )
    }
}

/// A grid of `width` by `height` new points added to `cage`, with given
/// points already in it where `fixed` says (by grid place), its quads
/// added: a patch.
pub fn grid_patch(
    cage: &mut QuadCage,
    width: usize,
    height: usize,
    point: impl Fn(usize, usize) -> (DVec3, bool),
    fixed: impl Fn(usize, usize) -> Option<usize>,
) -> Patch {
    let mut index = Vec::with_capacity(width * height);
    for j in 0..height {
        for i in 0..width {
            index.push(match fixed(i, j) {
                Some(k) => k,
                None => {
                    let (p, middle) = point(i, j);
                    cage.add_point(p, middle)
                }
            });
        }
    }
    let patch = Patch {
        width,
        height,
        index,
    };
    for j in 0..height - 1 {
        for i in 0..width - 1 {
            cage.faces.push([
                patch.at(i, j),
                patch.at(i + 1, j),
                patch.at(i + 1, j + 1),
                patch.at(i, j + 1),
            ]);
        }
    }
    patch
}

#[cfg(test)]
mod tests {
    use super::super::cage::Cage;
    use super::*;

    /// A grid cage (stations by rows, both ends of each on the middle
    /// plane) as a quad cage, its row and station creases on its edges.
    fn from_grid(grid: &Cage) -> (QuadCage, Patch) {
        let mut cage = QuadCage::default();
        let (s, r) = (grid.stations, grid.rows);
        // Stations across, rows up: i a station, j a row.
        let patch = grid_patch(
            &mut cage,
            s,
            r,
            |i, j| {
                let middle = i == 0 || i == s - 1 || j == 0 || j == r - 1;
                (grid.at(i, j), middle)
            },
            |_, _| None,
        );
        for i in 0..s {
            for j in 0..r {
                if i + 1 < s {
                    cage.crease(patch.at(i, j), patch.at(i + 1, j), grid.row_creases[j]);
                }
                if j + 1 < r {
                    cage.crease(patch.at(i, j), patch.at(i, j + 1), grid.station_creases[i]);
                }
            }
        }
        (cage, patch)
    }

    fn tent(stations: usize, rows: usize, row_crease: f64, station_crease: f64) -> Cage {
        let mut points = Vec::new();
        for i in 0..stations {
            for j in 0..rows {
                let t =
                    |k: usize, n: usize| (k as f64 / (n - 1) as f64 * std::f64::consts::PI).sin();
                let x = t(i, stations) * t(j, rows) * 0.9;
                let y = j as f64 * 0.3 + if j == rows / 2 { 0.2 } else { 0.0 };
                let z = i as f64 * 0.4 + (j as f64 * 0.7).sin() * 0.05;
                points.push(DVec3::new(x, y, z));
            }
        }
        Cage {
            stations,
            rows,
            points,
            row_creases: (0..rows)
                .map(|j| if j == rows / 2 { row_crease } else { 0.0 })
                .collect(),
            station_creases: (0..stations)
                .map(|i| if i == 3 { station_crease } else { 0.0 })
                .collect(),
            station_crease_rows: Vec::new(),
            row_crease_scale: Vec::new(),
            row_crease_add: Vec::new(),
        }
    }

    #[test]
    fn on_one_grid_it_is_the_grid_cages_surface() {
        // Away from the grid's corners (where both ends meet on the
        // middle plane and the one-grid cage folds) the two agree, with a
        // row creased or a station. (Where a row's and a station's
        // creases cross, softer than a step, the grid's way of doing one
        // direction then the other isn't quite Catmull-Clark's.)
        for (row, station) in [(0.0, 0.0), (2.5, 0.0), (0.0, 1.5), (3.0, 3.0)] {
            let grid = tent(8, 7, row, station);
            let levels = 3;
            let dense = grid.subdivide(levels);
            let (cage, patch) = from_grid(&grid);
            let (w, h, points) = cage.grids(&[patch], levels).remove(0);
            assert_eq!((w, h), (dense.stations, dense.rows));
            let step = 1 << levels;
            let mut worst: f64 = 0.0;
            for i in step..w - step {
                for j in step..h - step {
                    worst = worst.max((points[j * w + i] - dense.at(i, j)).length());
                }
            }
            assert!(worst < 1e-9, "{row} {station}: {worst}");
        }
    }

    #[test]
    fn three_patches_meet_at_a_smooth_corner() {
        // A cube's corner: three faces of a box, each its own patch,
        // meeting at a point of three. Subdivided, the corner rounds:
        // its point pulls in toward the box's middle, and the surface
        // round it has no fold (every quad's normal points out).
        let mut cage = QuadCage::default();
        let mut id = HashMap::new();
        let mut point = |cage: &mut QuadCage, p: DVec3| -> usize {
            let k = (p * 100.0).round().as_ivec3();
            *id.entry((k.x, k.y, k.z))
                .or_insert_with(|| cage.add_point(p, false))
        };
        let mut patches = Vec::new();
        // The six faces of a cube from -1 to 1, as 3x3 point grids.
        let axes = [
            (DVec3::X, DVec3::Y, DVec3::Z),
            (DVec3::Y, DVec3::Z, DVec3::X),
            (DVec3::Z, DVec3::X, DVec3::Y),
        ];
        for (n, u, v) in axes {
            for side in [1.0, -1.0] {
                let (u, v) = if side > 0.0 { (u, v) } else { (v, u) };
                let mut index = Vec::new();
                for j in 0..3 {
                    for i in 0..3 {
                        let p = n * side + u * (i as f64 - 1.0) + v * (j as f64 - 1.0);
                        index.push(point(&mut cage, p));
                    }
                }
                let patch = Patch {
                    width: 3,
                    height: 3,
                    index,
                };
                for j in 0..2 {
                    for i in 0..2 {
                        cage.faces.push([
                            patch.at(i, j),
                            patch.at(i + 1, j),
                            patch.at(i + 1, j + 1),
                            patch.at(i, j + 1),
                        ]);
                    }
                }
                patches.push(patch);
            }
        }
        let (points, dense) = cage.subdivide_points(&patches, 4);
        let corner = points[dense[0].at(dense[0].width - 1, dense[0].height - 1)];
        assert!(corner.length() < 3f64.sqrt() * 0.95, "{corner}");
        for p in &dense {
            for j in 0..p.height - 1 {
                for i in 0..p.width - 1 {
                    let a = points[p.at(i, j)];
                    let b = points[p.at(i + 1, j)];
                    let c = points[p.at(i, j + 1)];
                    let normal = (b - a).cross(c - a);
                    assert!(normal.dot(a) > 0.0, "a fold at {a}");
                }
            }
        }
    }
}
