//! Live detail: while sculpting, the triangles under the brush are split
//! or merged so their edges come out about one detail size long, so the
//! surface has the detail the brush needs where it goes (and no more
//! elsewhere).
//!
//! A [`LiveMesh`] is a sculpt's triangles with each vertex's triangles
//! listed, so an edge's two triangles are found locally. [`LiveMesh::refine`]
//! splits each edge near the brush longer than 4/3 of the detail size at
//! its middle (its triangles each into two), longest first, then merges
//! the ends of each edge shorter than 3/5 of it, shortest first, where
//! that keeps the surface whole: the ends share no neighbour but the two
//! corners across the edge, neither is on an open border, and no triangle
//! round them turns over. The gap between the two lengths keeps a split
//! edge's halves from being merged again.
//!
//! The faces come out as triangles, smooth, without uvs (as Voxel Remesh
//! leaves them), each keeping its material slot and region. Masks and Vertex Paint
//! are carried along: a new vertex takes the middle of its edge's values.

use glam::Vec3;

use crate::half_edge::{EditMesh, Polygon};
use crate::vertex_paint::VertexValue;

/// Edges longer than this share of the detail size are split.
const SPLIT: f32 = 4.0 / 3.0;
/// Edges shorter than this share of it are merged.
const MERGE: f32 = 0.6;
/// Triangles at most, however small the detail.
pub const MAX_LIVE_TRIANGLES: usize = 2_000_000;
/// Passes of splitting and merging a refine makes at most.
const PASSES: usize = 4;

/// A sculpt's triangles being split and merged.
#[derive(Clone, Debug)]
pub struct LiveMesh {
    positions: Vec<Vec3>,
    mask: Vec<f32>,
    paint: Option<Vec<VertexValue>>,
    /// Each vertex's triangles (alive ones).
    around: Vec<Vec<u32>>,
    vertex_alive: Vec<bool>,
    triangles: Vec<[u32; 3]>,
    slots: Vec<u32>,
    regions: Vec<u32>,
    hidden: Vec<bool>,
    alive: Vec<bool>,
    live_count: usize,
}

/// A refined sculpt, ready to be the object's mesh.
#[derive(Clone, Debug)]
pub struct Refined {
    pub mesh: EditMesh,
    /// Per vertex of `mesh`.
    pub mask: Vec<f32>,
    pub paint: Option<Vec<VertexValue>>,
    /// Per face (each a triangle) of `mesh`.
    pub hidden: Vec<bool>,
    pub regions: Vec<u32>,
}

impl LiveMesh {
    /// `triangles` (with each one's material slot, region and whether it's
    /// hidden)
    /// over `positions`, with each vertex's mask and paint.
    pub fn new(
        positions: &[Vec3],
        triangles: &[[u32; 3]],
        slots: Vec<u32>,
        regions: Vec<u32>,
        hidden: Vec<bool>,
        mask: &[f32],
        paint: Option<&[VertexValue]>,
    ) -> LiveMesh {
        let mut around = vec![Vec::new(); positions.len()];
        for (t, corners) in triangles.iter().enumerate() {
            for &v in corners {
                around[v as usize].push(t as u32);
            }
        }
        LiveMesh {
            positions: positions.to_vec(),
            mask: if mask.len() == positions.len() {
                mask.to_vec()
            } else {
                vec![0.0; positions.len()]
            },
            paint: paint
                .filter(|paint| paint.len() == positions.len())
                .map(<[VertexValue]>::to_vec),
            around,
            vertex_alive: vec![true; positions.len()],
            slots,
            regions,
            alive: vec![true; triangles.len()],
            hidden,
            live_count: triangles.len(),
            triangles: triangles.to_vec(),
        }
    }

    /// How many triangles it has.
    pub fn triangle_count(&self) -> usize {
        self.live_count
    }

    /// Splits and merges the shown triangles with a corner within
    /// `radius` of `center` toward edges `detail` long. True if it
    /// changed anything.
    pub fn refine(&mut self, center: Vec3, radius: f32, detail: f32) -> bool {
        if !(detail > 0.0 && radius > 0.0 && detail.is_finite()) {
            return false;
        }
        let mut changed = false;
        for _ in 0..PASSES {
            let split = self.split_pass(center, radius, detail * SPLIT);
            let merged = self.merge_pass(center, radius, detail * MERGE);
            changed |= split || merged;
            if !split && !merged {
                break;
            }
        }
        changed
    }

    /// The edges of shown triangles near the brush, each once, with their
    /// lengths.
    fn edges_near(&self, center: Vec3, radius: f32) -> Vec<(f32, u32, u32)> {
        let reach = radius * radius;
        let mut edges = Vec::new();
        for (t, corners) in self.triangles.iter().enumerate() {
            if !self.alive[t] || self.hidden[t] {
                continue;
            }
            let near = corners
                .iter()
                .any(|&v| self.positions[v as usize].distance_squared(center) <= reach);
            if !near {
                continue;
            }
            for k in 0..3 {
                let (a, b) = (corners[k], corners[(k + 1) % 3]);
                let (a, b) = (a.min(b), a.max(b));
                let length = self.positions[a as usize].distance(self.positions[b as usize]);
                edges.push((length, a, b));
            }
        }
        edges.sort_by(|x, y| x.1.cmp(&y.1).then(x.2.cmp(&y.2)));
        edges.dedup_by(|x, y| x.1 == y.1 && x.2 == y.2);
        edges
    }

    /// The alive triangles with both `a` and `b`.
    fn sharing(&self, a: u32, b: u32) -> Vec<u32> {
        self.around[a as usize]
            .iter()
            .copied()
            .filter(|&t| self.triangles[t as usize].contains(&b))
            .collect()
    }

    fn split_pass(&mut self, center: Vec3, radius: f32, longest: f32) -> bool {
        let mut edges: Vec<(f32, u32, u32)> = self
            .edges_near(center, radius)
            .into_iter()
            .filter(|e| e.0 > longest)
            .collect();
        // Longest first; ties by vertex, so it's the same every time.
        edges.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
        let mut changed = false;
        for (_, a, b) in edges {
            if self.live_count + 2 > MAX_LIVE_TRIANGLES {
                break;
            }
            let length = self.positions[a as usize].distance(self.positions[b as usize]);
            if length <= longest {
                continue;
            }
            changed |= self.split(a, b);
        }
        changed
    }

    /// Splits edge `a`–`b` at its middle. False if it's no edge now, or
    /// one side is hidden.
    fn split(&mut self, a: u32, b: u32) -> bool {
        let sides = self.sharing(a, b);
        if sides.is_empty() || sides.len() > 2 || sides.iter().any(|&t| self.hidden[t as usize]) {
            return false;
        }
        let m = self.positions.len() as u32;
        let (pa, pb) = (self.positions[a as usize], self.positions[b as usize]);
        self.positions.push((pa + pb) * 0.5);
        self.mask
            .push((self.mask[a as usize] + self.mask[b as usize]) * 0.5);
        if let Some(paint) = &mut self.paint {
            let (x, y) = (paint[a as usize], paint[b as usize]);
            paint.push(std::array::from_fn(|k| (x[k] + y[k]) * 0.5));
        }
        self.around.push(Vec::new());
        self.vertex_alive.push(true);
        for t in sides {
            let corners = self.triangles[t as usize];
            // The corners from the edge's start: p → q is the edge.
            let k = (0..3)
                .find(|&k| {
                    let (p, q) = (corners[k], corners[(k + 1) % 3]);
                    (p == a && q == b) || (p == b && q == a)
                })
                .expect("the triangle has the edge");
            let (p, q, r) = (corners[k], corners[(k + 1) % 3], corners[(k + 2) % 3]);
            // t keeps p, m, r; a new one takes m, q, r.
            self.triangles[t as usize] = [p, m, r];
            self.around[q as usize].retain(|&u| u != t);
            self.around[m as usize].push(t);
            let new = self.triangles.len() as u32;
            self.triangles.push([m, q, r]);
            self.slots.push(self.slots[t as usize]);
            self.regions.push(self.regions[t as usize]);
            self.hidden.push(false);
            self.alive.push(true);
            for v in [m, q, r] {
                self.around[v as usize].push(new);
            }
            self.live_count += 1;
        }
        true
    }

    fn merge_pass(&mut self, center: Vec3, radius: f32, shortest: f32) -> bool {
        let mut edges: Vec<(f32, u32, u32)> = self
            .edges_near(center, radius)
            .into_iter()
            .filter(|e| e.0 < shortest)
            .collect();
        edges.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
        let mut changed = false;
        for (_, a, b) in edges {
            if !self.vertex_alive[a as usize] || !self.vertex_alive[b as usize] {
                continue;
            }
            let length = self.positions[a as usize].distance(self.positions[b as usize]);
            if length >= shortest {
                continue;
            }
            changed |= self.merge(a, b);
        }
        changed
    }

    /// The vertices joined to `v` by an edge.
    fn neighbours(&self, v: u32) -> Vec<u32> {
        let mut out: Vec<u32> = self.around[v as usize]
            .iter()
            .flat_map(|&t| self.triangles[t as usize])
            .filter(|&u| u != v)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// True if an edge at `v` has a triangle on one side only.
    fn on_border(&self, v: u32) -> bool {
        self.neighbours(v)
            .into_iter()
            .any(|u| self.sharing(v, u).len() != 2)
    }

    /// Merges `b` into `a` at their middle. False where that wouldn't
    /// keep the surface whole.
    fn merge(&mut self, a: u32, b: u32) -> bool {
        let sides = self.sharing(a, b);
        if sides.len() != 2 || sides.iter().any(|&t| self.hidden[t as usize]) {
            return false;
        }
        if self.around[a as usize]
            .iter()
            .chain(&self.around[b as usize])
            .any(|&t| self.hidden[t as usize])
        {
            return false;
        }
        if self.on_border(a) || self.on_border(b) {
            return false;
        }
        // The link condition: a and b share only the two corners across.
        let across: Vec<u32> = sides
            .iter()
            .map(|&t| {
                self.triangles[t as usize]
                    .into_iter()
                    .find(|&v| v != a && v != b)
                    .expect("a third corner")
            })
            .collect();
        let (na, nb) = (self.neighbours(a), self.neighbours(b));
        let shared: Vec<u32> = na.iter().copied().filter(|v| nb.contains(v)).collect();
        if shared.len() != 2 || !across.iter().all(|v| shared.contains(v)) {
            return false;
        }
        // Each corner across keeps at least three triangles.
        if across.iter().any(|&c| self.around[c as usize].len() <= 3) {
            return false;
        }
        let middle = (self.positions[a as usize] + self.positions[b as usize]) * 0.5;
        // No triangle that stays turns over.
        let turns_over = self.around[a as usize]
            .iter()
            .chain(&self.around[b as usize])
            .filter(|t| !sides.contains(t))
            .any(|&t| {
                let corners = self.triangles[t as usize];
                let before = self.normal_of(corners, None);
                let after = self.normal_of(corners, Some((a, b, middle)));
                before.dot(after) <= 0.1 * before.length() * after.length()
            });
        if turns_over {
            return false;
        }
        for &t in &sides {
            self.alive[t as usize] = false;
            for v in self.triangles[t as usize] {
                self.around[v as usize].retain(|&u| u != t);
            }
            self.live_count -= 1;
        }
        let moved = std::mem::take(&mut self.around[b as usize]);
        for &t in &moved {
            for corner in &mut self.triangles[t as usize] {
                if *corner == b {
                    *corner = a;
                }
            }
        }
        self.around[a as usize].extend(moved);
        self.vertex_alive[b as usize] = false;
        self.positions[a as usize] = middle;
        self.mask[a as usize] = (self.mask[a as usize] + self.mask[b as usize]) * 0.5;
        if let Some(paint) = &mut self.paint {
            let (x, y) = (paint[a as usize], paint[b as usize]);
            paint[a as usize] = std::array::from_fn(|k| (x[k] + y[k]) * 0.5);
        }
        true
    }

    /// The (unnormalised) normal of `corners`, with `a` and `b` both at
    /// the given point if `merged`.
    fn normal_of(&self, corners: [u32; 3], merged: Option<(u32, u32, Vec3)>) -> Vec3 {
        let [p, q, r] = corners.map(|v| match merged {
            Some((a, b, at)) if v == a || v == b => at,
            _ => self.positions[v as usize],
        });
        (q - p).cross(r - p)
    }

    /// The refined mesh, its vertices and triangles packed together.
    pub fn finish(self) -> Refined {
        let mut index = vec![u32::MAX; self.positions.len()];
        let mut positions = Vec::new();
        let mut mask = Vec::new();
        let mut paint = self.paint.as_ref().map(|_| Vec::new());
        let mut polygons = Vec::with_capacity(self.live_count);
        let mut hidden = Vec::with_capacity(self.live_count);
        let mut regions = Vec::with_capacity(self.live_count);
        for (t, corners) in self.triangles.iter().enumerate() {
            if !self.alive[t] {
                continue;
            }
            let corners = corners.map(|v| {
                if index[v as usize] == u32::MAX {
                    index[v as usize] = positions.len() as u32;
                    positions.push(self.positions[v as usize]);
                    mask.push(self.mask[v as usize]);
                    if let (Some(out), Some(values)) = (&mut paint, &self.paint) {
                        out.push(values[v as usize]);
                    }
                }
                index[v as usize]
            });
            polygons.push(Polygon {
                corners: corners.to_vec(),
                uvs: Vec::new(),
                uvs2: Vec::new(),
                normals: Vec::new(),
                material: self.slots[t],
                smooth: true,
            });
            hidden.push(self.hidden[t]);
            regions.push(self.regions[t]);
        }
        Refined {
            mesh: EditMesh::new(positions, &polygons),
            mask,
            paint,
            hidden,
            regions,
        }
    }
}
