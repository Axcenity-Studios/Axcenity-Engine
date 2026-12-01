//! Making an imported model ready to combine: corners a hair apart made
//! one, triangles with no area taken out, and closed shells that face in
//! turned the right way out.

use std::collections::HashMap;

use glam::Vec3;

use crate::{Mesh, position_key};

/// Corners closer than this, times the model's size, are one corner (as
/// Group as Mesh welds).
const WELD: f32 = 1e-6;

impl Mesh {
    /// Gets the mesh ready to combine (see the module doc). A closed shell
    /// that faces inward is turned out unless it sits inside another shell,
    /// where facing in is how a hollow is made.
    pub fn tidy_for_combining(&mut self) {
        self.weld();
        self.triangles.retain(|triangle| {
            let [a, b, c] = triangle.corners.map(|k| self.positions[k as usize]);
            (b - a).cross(c - a).length_squared() > 0.0
        });
        self.turn_out_inside_out_shells();
    }

    /// Moves every corner onto the first corner within the weld distance of
    /// it, so seams split by rounding match by position again.
    fn weld(&mut self) {
        let (min, max) = self.bounds();
        let reach = (max - min).max_element() * WELD;
        if reach <= 0.0 || !reach.is_finite() {
            return;
        }
        let cell = |p: Vec3| (p / (reach * 4.0)).floor().as_ivec3().to_array();
        let mut kept: Vec<Vec3> = Vec::new();
        let mut grid: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        for k in 0..self.positions.len() {
            let p = self.positions[k];
            let [x, y, z] = cell(p);
            let mut found = None;
            'look: for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(ids) = grid.get(&[x + dx, y + dy, z + dz]) {
                            for &id in ids {
                                if kept[id as usize].distance(p) <= reach {
                                    found = Some(kept[id as usize]);
                                    break 'look;
                                }
                            }
                        }
                    }
                }
            }
            match found {
                Some(q) => self.positions[k] = q,
                None => {
                    grid.entry([x, y, z]).or_default().push(kept.len() as u32);
                    kept.push(p);
                }
            }
        }
    }

    fn turn_out_inside_out_shells(&mut self) {
        let shells = self.shells();
        // Per shell: its box, its volume and whether every edge has its
        // partner running the other way.
        let key = |mesh: &Mesh, corner: u32| position_key(mesh.positions[corner as usize]);
        let mut edges: HashMap<([u32; 3], [u32; 3]), i32> = HashMap::new();
        for triangle in &self.triangles {
            let [a, b, c] = triangle.corners.map(|k| key(self, k));
            for (from, to) in [(a, b), (b, c), (c, a)] {
                *edges.entry((from, to)).or_default() += 1;
            }
        }
        struct Shell {
            min: Vec3,
            max: Vec3,
            volume: f64,
            closed: bool,
        }
        let mut info: HashMap<u32, Shell> = HashMap::new();
        for (triangle, &shell) in self.triangles.iter().zip(&shells) {
            let entry = info.entry(shell).or_insert(Shell {
                min: Vec3::INFINITY,
                max: Vec3::NEG_INFINITY,
                volume: 0.0,
                closed: true,
            });
            let [a, b, c] = triangle.corners.map(|k| self.positions[k as usize]);
            entry.min = entry.min.min(a).min(b).min(c);
            entry.max = entry.max.max(a).max(b).max(c);
            entry.volume += a.as_dvec3().dot(b.as_dvec3().cross(c.as_dvec3()));
            let [ka, kb, kc] = triangle.corners.map(|k| key(self, k));
            for (from, to) in [(ka, kb), (kb, kc), (kc, ka)] {
                if edges.get(&(from, to)) != Some(&1) || edges.get(&(to, from)) != Some(&1) {
                    entry.closed = false;
                }
            }
        }
        let mut turn: Vec<u32> = info
            .iter()
            .filter(|(id, shell)| {
                shell.closed
                    && shell.volume < 0.0
                    && !info.iter().any(|(other, around)| {
                        other != *id
                            && around.min.cmple(shell.min).all()
                            && around.max.cmpge(shell.max).all()
                    })
            })
            .map(|(id, _)| *id)
            .collect();
        if turn.is_empty() {
            return;
        }
        turn.sort_unstable();
        let turned = |shell: &u32| turn.binary_search(shell).is_ok();
        let mut face_sum: HashMap<u32, Vec3> = HashMap::new();
        for (triangle, shell) in self.triangles.iter_mut().zip(&shells) {
            if !turned(shell) {
                continue;
            }
            triangle.corners.swap(1, 2);
            let [a, b, c] = triangle.corners.map(|k| self.positions[k as usize]);
            let normal = (b - a).cross(c - a);
            for corner in triangle.corners {
                *face_sum.entry(corner).or_default() += normal;
            }
        }
        // Normals that pointed in with the triangles point out with them.
        for (vertex, face) in face_sum {
            let normal = &mut self.normals[vertex as usize];
            if normal.dot(face) < 0.0 {
                *normal = -*normal;
            }
        }
    }
}
