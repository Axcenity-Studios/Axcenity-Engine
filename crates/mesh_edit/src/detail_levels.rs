//! Detail levels: an object sculpted at several levels of subdivision,
//! stepping down to move big shapes and back up to its fine detail.
//!
//! [`DetailLevels`] keeps the coarsest mesh (level 0) and every level's
//! positions (and Vertex Paint). Each level is level 0 subdivided once
//! more (Catmull-Clark, the Subdivision modifier's), so its first vertices
//! are the level below's, in the same order. The object's own mesh is the
//! current level's; strokes change only it. When it steps to another
//! level, what was done since is carried to the rest: up as the change
//! subdivided (subdividing is a fixed blend, so a change subdivides as a
//! shape does, and each finer level keeps its own detail on top), and down
//! by moving each lower vertex as its own vertex moved here.
//!
//! The change is added as it is, not turned with the surface, so a big
//! bend at a low level shears finer detail rather than turning it.

use glam::Vec3;

use crate::half_edge::EditMesh;
use crate::modifiers::{catmull_clark, subdivide_values};
use crate::vertex_paint::{VertexPaint, VertexValue};

/// Levels an object can have, level 0 included.
pub const MAX_DETAIL_LEVELS: usize = 6;

/// The file's first bytes, then a version.
const MAGIC: &[u8; 4] = b"AXDL";
const VERSION: u32 = 1;

/// An object's detail levels.
#[derive(Clone, Debug)]
pub struct DetailLevels {
    /// Level 0's mesh (its positions are `positions[0]`).
    base: EditMesh,
    /// Each level's positions, coarsest first.
    positions: Vec<Vec<Vec3>>,
    /// Each level's Vertex Paint, if it has any.
    paint: Vec<Option<VertexPaint>>,
    /// The level the object's mesh is.
    current: usize,
}

/// A level to put in place of the object's mesh, and its paint.
#[derive(Clone, Debug)]
pub struct Level {
    pub mesh: EditMesh,
    pub paint: Option<VertexPaint>,
}

impl DetailLevels {
    /// `mesh` (with its `paint`) as level 0, and a level above it: the
    /// levels, and level 1 to sculpt on.
    pub fn start(
        mesh: &EditMesh,
        paint: Option<&VertexPaint>,
    ) -> Result<(DetailLevels, Level), String> {
        let paint = paint.filter(|paint| paint.fits(mesh)).cloned();
        let mut levels = DetailLevels {
            base: mesh.clone(),
            positions: vec![mesh.positions().to_vec()],
            paint: vec![paint.clone()],
            current: 0,
        };
        let finer = levels.add_level(mesh, paint.as_ref())?;
        Ok((levels, finer))
    }

    /// How many levels there are, level 0 included.
    pub fn count(&self) -> usize {
        self.positions.len()
    }

    /// The level the object's mesh is (0 the coarsest).
    pub fn current(&self) -> usize {
        self.current
    }

    /// True if `mesh` is still the current level (an operation that
    /// changed its vertices leaves the levels behind).
    pub fn fits(&self, mesh: &EditMesh) -> bool {
        self.positions[self.current].len() == mesh.vertex_count()
    }

    /// Each level's vertex count.
    pub fn vertex_counts(&self) -> Vec<usize> {
        self.positions.iter().map(Vec::len).collect()
    }

    /// A level above the highest, from the object's `mesh` (the highest
    /// level) and `paint` subdivided. Only from the highest level.
    pub fn add_level(
        &mut self,
        mesh: &EditMesh,
        paint: Option<&VertexPaint>,
    ) -> Result<Level, String> {
        if self.current + 1 != self.count() {
            return Err("Go to the highest level to add one".to_owned());
        }
        if self.count() >= MAX_DETAIL_LEVELS {
            return Err(format!("{} levels at most", MAX_DETAIL_LEVELS - 1));
        }
        if !self.fits(mesh) {
            return Err("The levels no longer fit the mesh".to_owned());
        }
        self.take_in(mesh, paint);
        let finer = catmull_clark(mesh, 1)?;
        let paint = self.paint[self.current].as_ref().map(|paint| {
            let [color, surface] = split(&paint.values);
            let color = subdivide_values(mesh, &color, 1).remove(0);
            let surface = subdivide_values(mesh, &surface, 1).remove(0);
            paint.with_values(join(&color, &surface))
        });
        if paint.as_ref().is_some_and(|paint| !paint.fits(&finer)) {
            return Err("The paint doesn't fit the subdivided mesh".to_owned());
        }
        self.positions.push(finer.positions().to_vec());
        self.paint.push(paint.clone());
        self.current += 1;
        Ok(Level { mesh: finer, paint })
    }

    /// Level `to` in place of the object's `mesh` (the current level, as
    /// sculpted and painted since), with what was done carried to every
    /// level first.
    pub fn step(
        &mut self,
        mesh: &EditMesh,
        paint: Option<&VertexPaint>,
        to: usize,
    ) -> Result<Level, String> {
        if !self.fits(mesh) {
            return Err("The levels no longer fit the mesh".to_owned());
        }
        let to = to.min(self.count() - 1);
        self.take_in(mesh, paint);
        let level = self.mesh_at(to)?;
        self.current = to;
        Ok(Level {
            mesh: level,
            paint: self.paint[to].clone(),
        })
    }

    /// Drops the levels above the current one.
    pub fn delete_higher(&mut self) {
        self.positions.truncate(self.current + 1);
        self.paint.truncate(self.current + 1);
    }

    /// What was done at the current level since (sculpted into `mesh`,
    /// painted into `paint`), carried to the others.
    fn take_in(&mut self, mesh: &EditMesh, paint: Option<&VertexPaint>) {
        let c = self.current;
        if !self.fits(mesh) {
            return;
        }
        let delta: Vec<Vec3> = mesh
            .positions()
            .iter()
            .zip(&self.positions[c])
            .map(|(now, was)| *now - *was)
            .collect();
        if delta.iter().any(|d| *d != Vec3::ZERO) {
            let up = subdivide_values(mesh, &delta, (self.count() - 1 - c) as u32);
            for (level, change) in self.positions[c + 1..].iter_mut().zip(up) {
                for (p, d) in level.iter_mut().zip(change) {
                    *p += d;
                }
            }
            for level in &mut self.positions[..c] {
                for (p, d) in level.iter_mut().zip(&delta) {
                    *p += *d;
                }
            }
            self.positions[c] = mesh.positions().to_vec();
        }
        let paint = paint.filter(|paint| paint.fits(mesh));
        let Some(paint) = paint else {
            // Cleared at this level: cleared at all.
            if self.paint[c].is_some() {
                self.paint.iter_mut().for_each(|level| *level = None);
            }
            return;
        };
        let was: Vec<VertexValue> = self.paint[c].as_ref().map_or_else(
            || vec![paint.base; paint.values.len()],
            |p| p.values.clone(),
        );
        let delta: Vec<VertexValue> = paint
            .values
            .iter()
            .zip(&was)
            .map(|(now, was)| std::array::from_fn(|k| now[k] - was[k]))
            .collect();
        let changed = self.paint[c].is_none()
            || delta.iter().any(|d| d.iter().any(|&x| x != 0.0))
            || self.paint.iter().any(|level| {
                level
                    .as_ref()
                    .is_none_or(|level| !same_settings(level, paint))
            });
        if !changed {
            return;
        }
        let [color, surface] = split(&delta);
        let higher = (self.count() - 1 - c) as u32;
        let up_color = subdivide_values(mesh, &color, higher);
        let up_surface = subdivide_values(mesh, &surface, higher);
        for (k, (color, surface)) in up_color.iter().zip(&up_surface).enumerate() {
            let level = c + 1 + k;
            self.paint[level] = Some(added(
                paint,
                self.paint[level].as_ref(),
                self.positions[level].len(),
                &join(color, surface),
            ));
        }
        for level in 0..c {
            let count = self.positions[level].len();
            self.paint[level] = Some(added(
                paint,
                self.paint[level].as_ref(),
                count,
                &delta[..count.min(delta.len())],
            ));
        }
        self.paint[c] = Some(paint.clone());
    }

    /// Level `level`'s mesh: level 0 subdivided that many times, at its
    /// positions.
    fn mesh_at(&self, level: usize) -> Result<EditMesh, String> {
        let mut mesh = catmull_clark(&self.base, level as u32)?;
        let positions = &self.positions[level];
        if mesh.vertex_count() != positions.len() {
            return Err("The levels no longer fit the mesh".to_owned());
        }
        let all: Vec<u32> = (0..positions.len() as u32).collect();
        mesh.set_positions(&all, positions);
        Ok(mesh)
    }

    /// Level 0's mesh, its topology, for the sidecar.
    pub fn base(&self) -> &EditMesh {
        &self.base
    }

    /// Every level's positions and paint as bytes (level 0's mesh goes in
    /// the sidecar): the magic, version, current level, level count, then
    /// for each level its vertex count, positions and its paint's bytes
    /// (or none).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        bytes.extend_from_slice(&(self.current as u32).to_le_bytes());
        bytes.extend_from_slice(&(self.count() as u32).to_le_bytes());
        for (positions, paint) in self.positions.iter().zip(&self.paint) {
            bytes.extend_from_slice(&(positions.len() as u32).to_le_bytes());
            for p in positions {
                for x in p.to_array() {
                    bytes.extend_from_slice(&x.to_le_bytes());
                }
            }
            let paint = paint
                .as_ref()
                .map(VertexPaint::to_bytes)
                .unwrap_or_default();
            bytes.extend_from_slice(&(paint.len() as u32).to_le_bytes());
            bytes.extend_from_slice(&paint);
        }
        bytes
    }

    /// The levels [`DetailLevels::to_bytes`] wrote, over level 0's mesh
    /// `base`, if they read and fit it.
    pub fn from_bytes(base: EditMesh, bytes: &[u8]) -> Option<DetailLevels> {
        let mut at = 0;
        let mut take = |n: usize| -> Option<&[u8]> {
            let part = bytes.get(at..at + n)?;
            at += n;
            Some(part)
        };
        if take(4)? != MAGIC {
            return None;
        }
        let word = |part: &[u8]| u32::from_le_bytes(part.try_into().expect("four bytes"));
        if word(take(4)?) > VERSION {
            return None;
        }
        let current = word(take(4)?) as usize;
        let count = word(take(4)?) as usize;
        if count == 0 || count > MAX_DETAIL_LEVELS || current >= count {
            return None;
        }
        let mut positions = Vec::with_capacity(count);
        let mut paint = Vec::with_capacity(count);
        for _ in 0..count {
            let n = word(take(4)?) as usize;
            let raw = take(n.checked_mul(12)?)?;
            positions.push(
                raw.chunks_exact(12)
                    .map(|p| {
                        let x =
                            |k: usize| f32::from_le_bytes(p[k * 4..k * 4 + 4].try_into().unwrap());
                        Vec3::new(x(0), x(1), x(2))
                    })
                    .collect::<Vec<Vec3>>(),
            );
            let length = word(take(4)?) as usize;
            let raw = take(length)?;
            paint.push(match length {
                0 => None,
                _ => Some(VertexPaint::from_bytes(raw)?),
            });
        }
        let levels = DetailLevels {
            base,
            positions,
            paint,
            current,
        };
        let fits = levels.positions[0].len() == levels.base.vertex_count()
            && levels
                .positions
                .iter()
                .zip(&levels.paint)
                .all(|(p, paint)| {
                    paint
                        .as_ref()
                        .is_none_or(|paint| paint.values.len() == p.len())
                });
        fits.then_some(levels)
    }
}

/// `paint` at a level of `count` vertices: its values there (or its base
/// everywhere) with `delta` added to the first ones, kept to 0 to 1.
fn added(
    paint: &VertexPaint,
    there: Option<&VertexPaint>,
    count: usize,
    delta: &[VertexValue],
) -> VertexPaint {
    let mut values = there
        .filter(|there| there.values.len() == count)
        .map_or_else(|| vec![paint.base; count], |there| there.values.clone());
    for (value, d) in values.iter_mut().zip(delta) {
        for k in 0..5 {
            value[k] = (value[k] + d[k]).clamp(0.0, 1.0);
        }
    }
    paint.with_values(values)
}

/// Paint values as two sets of three: color, and roughness and metalness.
fn split(values: &[VertexValue]) -> [Vec<Vec3>; 2] {
    [
        values.iter().map(|v| Vec3::new(v[0], v[1], v[2])).collect(),
        values.iter().map(|v| Vec3::new(v[3], v[4], 0.0)).collect(),
    ]
}

fn join(color: &[Vec3], surface: &[Vec3]) -> Vec<VertexValue> {
    color
        .iter()
        .zip(surface)
        .map(|(c, s)| [c.x, c.y, c.z, s.x, s.y])
        .collect()
}

/// True if `a` and `b` have the same base and painted channels.
fn same_settings(a: &VertexPaint, b: &VertexPaint) -> bool {
    a.with_values(Vec::new()) == b.with_values(Vec::new())
}
