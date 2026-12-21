//! Big water drawn finer near the camera (2026-12-20, Paul: "distance-based
//! water detail and seamless LOD transitions"). A water surface is the top
//! of its box on one grid of [`WATER_GRID`]² cells stretched across it
//! (`render::water_surface`), so on Lumen Pier's sea, 6,857 units wide, a
//! cell was 107 units and none of its waves (20 long) moved the surface.
//!
//! Here such a surface is cut into tiles of `render::water_tile` around the
//! camera, as a quadtree: a tile of [`TILE_CELLS`]² cells of spacing `c`
//! reaches [`TILE_REACH`] of its cells from the camera, beyond which its
//! quarter is drawn by the next level, twice as coarse. The finest spacing
//! is `core::water::waves::tile_cell` of the waves' length, so the
//! shortest moving wave keeps four cells (and `core::water`, which
//! floats ride, uses the same spacing). The vertex shader slides each
//! tile's corners onto the next level's grid over the end of its reach
//! (`water.wgsl` `vs_water`, `WATER_TILE_REACH`), as continuous LOD does
//! for terrain, so where two levels meet they draw the same surface.
//!
//! Distances are in three dimensions, so seen from high up the water near
//! the camera is coarser too. Tiles at the surface's far edges are cut to a
//! whole number of cells (at most one cell past the edge).

use axcenity_core::water::waves::{TILE_CELLS, tile_cell};
use axcenity_render::glam::{Mat4, Vec2, Vec3};
use axcenity_render::{DrawItem, Shape, WATER_GRID, water_surface, water_tile};

/// How far a tile reaches from the camera, in its own cells
/// (`water.wgsl`'s `WATER_TILE_REACH`). With the vertex shader's slide
/// starting at 0.85 of it, a tile next to a coarser one is wholly slid
/// where they meet, and the coarser one hasn't started sliding yet.
pub(crate) const TILE_REACH: f32 = 96.0;

/// Levels of tiles at most, each twice as coarse as the last: past 2¹⁶
/// tiles the rest of a vast surface is the top level's.
const MOST_LEVELS: u32 = 16;

/// Cuts every big water surface in `items` into tiles around `eye`.
pub(crate) fn tile_water(eye: Vec3, items: &mut Vec<DrawItem>) {
    let grid = water_surface();
    let mut tiled = Vec::new();
    items.retain(|item| {
        let Shape::Mesh(mesh) = &item.shape else {
            return true;
        };
        let Some(water) = item.material.water else {
            return true;
        };
        if !std::sync::Arc::ptr_eq(mesh, &grid) {
            return true;
        }
        match tiles_of(item, water.wave_length, eye) {
            Some(tiles) => {
                tiled.extend(tiles);
                false
            }
            None => true,
        }
    });
    items.extend(tiled);
}

/// `item`'s tiles, or `None` when its stretched grid is fine enough.
fn tiles_of(item: &DrawItem, length: f32, eye: Vec3) -> Option<Vec<DrawItem>> {
    let x_axis = item.transform.x_axis.truncate();
    let z_axis = item.transform.z_axis.truncate();
    let size = Vec2::new(x_axis.length(), z_axis.length());
    let finest = tile_cell(length);
    // The same test as `core::water::waves::drawn_cell`.
    if size.max_element() / WATER_GRID as f32 <= 2.0 * finest || !size.min_element().is_finite() {
        return None;
    }
    // The camera in the surface's own frame: along its x and z (units from
    // its middle), and its height over it.
    let top = item.transform.transform_point3(Vec3::new(0.0, 0.5, 0.0));
    let (x_dir, z_dir) = (x_axis / size.x, z_axis / size.y);
    let up = x_dir.cross(z_dir).normalize_or_zero() * -1.0;
    let to_eye = eye - top;
    let eye_at = Vec2::new(to_eye.dot(x_dir), to_eye.dot(z_dir));
    let eye_up = to_eye.dot(up);

    let surface = Surface {
        item,
        size,
        eye: eye_at,
        height: eye_up,
        finest,
    };
    let mut levels = 0;
    while levels < MOST_LEVELS && surface.span(levels) < size.max_element() {
        levels += 1;
    }
    let mut tiles = Vec::new();
    let corner = -size / 2.0;
    if !surface.choose(corner, levels, &mut tiles) {
        surface.draw(corner, levels, TILE_CELLS, &mut tiles);
    }
    Some(tiles)
}

struct Surface<'a> {
    item: &'a DrawItem,
    /// Its width along its x and z, in units.
    size: Vec2,
    /// The camera over it (from its middle) and how high above it.
    eye: Vec2,
    height: f32,
    /// The finest tiles' spacing.
    finest: f32,
}

impl Surface<'_> {
    /// Spacing at `level` (0 the finest).
    fn cell(&self, level: u32) -> f32 {
        self.finest * (1u32 << level) as f32
    }

    /// How wide a tile at `level` is.
    fn span(&self, level: u32) -> f32 {
        self.cell(level) * TILE_CELLS as f32
    }

    /// How far the square from `low` to `low + span` is from the camera, at
    /// its nearest.
    fn distance(&self, low: Vec2, span: f32) -> f32 {
        let nearest = self.eye.clamp(low, low + Vec2::splat(span));
        let along = self.eye - nearest;
        (along.length_squared() + self.height * self.height).sqrt()
    }

    /// Whether the square from `low` to `low + span` lies on the surface.
    fn on_surface(&self, low: Vec2, span: f32) -> bool {
        let half = self.size / 2.0;
        low.x < half.x && low.y < half.y && low.x + span > -half.x && low.y + span > -half.y
    }

    /// Adds the tiles for the square of `level` at `low` (a node of the
    /// quadtree): `false` (and none) if the camera is beyond this level's
    /// reach of it, so the level above draws it.
    fn choose(&self, low: Vec2, level: u32, tiles: &mut Vec<DrawItem>) -> bool {
        let span = self.span(level);
        if !self.on_surface(low, span) {
            return true;
        }
        if self.distance(low, span) > TILE_REACH * self.cell(level) {
            return false;
        }
        if level == 0 || self.distance(low, span) > TILE_REACH * self.cell(level - 1) {
            self.draw(low, level, TILE_CELLS, tiles);
            return true;
        }
        let half = span / 2.0;
        for (i, j) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let quarter = low + Vec2::new(i, j) * half;
            if !self.choose(quarter, level - 1, tiles) {
                self.draw(quarter, level, TILE_CELLS / 2, tiles);
            }
        }
        true
    }

    /// Adds a tile `cells` of `level`'s spacing across from `low`, cut at
    /// the surface's far edges to whole cells.
    fn draw(&self, low: Vec2, level: u32, cells: u32, tiles: &mut Vec<DrawItem>) {
        let cell = self.cell(level);
        let high = self.size / 2.0;
        let fit = |low: f32, high: f32| {
            let room = ((high - low) / cell).ceil().max(1.0) as u32;
            room.min(cells)
        };
        let across = fit(low.x, high.x);
        let along = fit(low.y, high.y);
        let width = Vec2::new(across as f32, along as f32) * cell;
        let middle = low + width / 2.0;
        // The tile within the unit box the item's transform stretches.
        let inside = Mat4::from_scale_rotation_translation(
            Vec3::new(width.x / self.size.x, 1.0, width.y / self.size.y),
            Default::default(),
            Vec3::new(middle.x / self.size.x, 0.0, middle.y / self.size.y),
        );
        tiles.push(DrawItem {
            shape: Shape::Mesh(water_tile(across, along)),
            transform: self.item.transform * inside,
            ..self.item.clone()
        });
    }
}

#[cfg(test)]
#[path = "water_lod_tests.rs"]
mod tests;
