//! Water surfaces (graphics Phase 29): how a water material looks and
//! moves ([`Water`], a [`crate::Material`]'s `water`), and the grid its
//! waves are drawn on ([`water_surface`]). Drawing: `renderer/water.rs`
//! and `water.wgsl`; `docs/rendering/water.md`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use crate::{MeshSource, TextureSource};

/// How a water surface looks and moves. Colors are sRGB, 0 to 1. Shallow
/// water shows what's under it, tinted by the material's `base_color`;
/// the deeper it is, the more of `deep_color` takes its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    /// The color the water itself scatters, which deep water shows.
    pub deep_color: [f32; 3],
    /// How many units of water light crosses before only about a third of
    /// what's under it still shows (e⁻¹). Bigger is clearer.
    pub clarity: f32,
    /// How high the biggest wave rises above the surface at rest, in units,
    /// at no variation; with variation the waves share it more evenly
    /// (`water.wgsl`, `water_waves`).
    pub wave_height: f32,
    /// How long the biggest wave is from crest to crest, in units. Smaller
    /// waves of shorter lengths ride on it.
    pub wave_length: f32,
    /// How fast the waves roll, as a share of how fast real waves of their
    /// length would (1). 0 stills them.
    pub wave_speed: f32,
    /// Which way the waves roll, in degrees: 0 toward +X, 90 toward +Z.
    pub wave_direction: f32,
    /// How much the waves differ from place to place, 0 to 1: at 0 every
    /// crest is alike and straight; above it the waves gather into
    /// drifting patches of higher and calmer water and their crests bend.
    pub wave_variation: f32,
    /// How far from where the water meets something the foam reaches, in
    /// units of depth. 0 is none.
    pub foam: f32,
    /// How far the waves bend what's seen under them, in units.
    pub refraction: f32,
    /// How fast the water flows along X and Z, in units a second (a
    /// WaterVolume's `WaterCurrent`): the ripples, foam and the wind's
    /// patches drift with it, as a river's do.
    pub current: [f32; 2],
    /// How high the long swell under the waves rises, in units (a
    /// WaterVolume's `SwellHeight`): three long waves from nearly one way
    /// that beat into sets (`water.wgsl`, `water_swell`). 0 is none.
    pub swell_height: f32,
    /// How long the swell's biggest wave is, crest to crest, in units.
    pub swell_length: f32,
    /// Which way the swell rolls, in degrees: 0 toward +X, 90 toward +Z.
    pub swell_direction: f32,
    /// 0 to 1: how much silt, clay or algae the water holds. It scatters
    /// light, so the water clouds sooner (at 1 about a third of what's
    /// under it shows through a quarter of a unit) and takes
    /// `turbidity_color` lit by the sky in place of `deep_color`. 0 is
    /// none, as before it was added.
    pub turbidity: f32,
    /// The sRGB colour of what's held in it.
    pub turbidity_color: [f32; 3],
    /// 0 to 1: how much what's seen through the water takes its colour as
    /// it gets deeper. The water soaks up each of red, green and blue at
    /// its own rate, the ones `deep_color` has least of fastest, so peat
    /// water turns what's under it amber and then black, and the sea turns
    /// it cyan. 0 soaks all three up alike, as before.
    pub depth_tint: f32,
    /// 0 to 1: how often small rings spread on the surface here and there
    /// (insects landing, bubbles rising, drips from plants), most seen on
    /// calm water. 0 is none.
    pub disturbance: f32,
}

/// How deep the water is under a water surface, from a map of the ground
/// under it baked by its owner (`core::water::ground`): one texel a
/// square, its red the depth as `1 - e^(-depth / 4)` (0 dry, 255 nothing
/// found). The waves calm by it in the same place whatever the camera
/// sees, and as what floats on the water feels them.
#[derive(Clone, Debug)]
pub struct WaterGround {
    /// Plain values (not sRGB), its rows from the map's lowest world Z.
    pub texture: Arc<dyn TextureSource>,
    /// The world X and Z of the map's first corner, and its size in
    /// units.
    pub min: [f32; 2],
    pub size: [f32; 2],
}

impl Default for Water {
    fn default() -> Self {
        Self {
            deep_color: [0.02, 0.16, 0.22],
            clarity: 4.0,
            wave_height: 0.25,
            wave_length: 12.0,
            wave_speed: 1.0,
            wave_direction: 0.0,
            wave_variation: DEFAULT_WAVE_VARIATION,
            foam: 0.5,
            refraction: 0.3,
            current: [0.0, 0.0],
            swell_height: 0.0,
            swell_length: 160.0,
            swell_direction: 0.0,
            turbidity: 0.0,
            turbidity_color: [0.42, 0.36, 0.26],
            depth_tint: 0.0,
            disturbance: 0.0,
        }
    }
}

/// The waves' variation when nothing sets it ([`Water::wave_variation`]).
pub const DEFAULT_WAVE_VARIATION: f32 = 0.6;

/// How many cells across the water grid is, each way.
pub const WATER_GRID: u32 = 64;

/// The mesh a water surface is drawn with: the top face of the 1×1×1 cube
/// (at y = 0.5, facing up), cut into [`WATER_GRID`]² squares so the vertex
/// shader can raise it into waves. A part's transform sizes it like any
/// built-in shape, so the water is the top of the part's box.
pub fn water_surface() -> Arc<dyn MeshSource> {
    static GRID: OnceLock<Arc<WaterGrid>> = OnceLock::new();
    GRID.get_or_init(|| Arc::new(WaterGrid::new())).clone()
}

/// A tile of big water (`scene`'s `water_lod`): the top of the unit box
/// cut into `across` × `along` square cells, drawn stretched over a part
/// of the water `across` cells of that tile's own spacing wide. Its UVs are
/// each corner's whole cell numbers and its tangents' w is 2 + `across`,
/// so the vertex shader knows a tile, its spacing and which corners to
/// slide onto the next coarser tile's as it nears the end of its reach
/// (`water.wgsl`, `vs_water`). One mesh per size, kept.
pub fn water_tile(across: u32, along: u32) -> Arc<dyn MeshSource> {
    static TILES: OnceLock<Mutex<Tiles>> = OnceLock::new();
    let (across, along) = (across.max(1), along.max(1));
    let mut tiles = TILES
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    tiles
        .entry((across, along))
        .or_insert_with(|| Arc::new(WaterGrid::tile(across, along)))
        .clone()
}

/// Each size of water tile made so far, by its cells across and along.
type Tiles = HashMap<(u32, u32), Arc<WaterGrid>>;

struct WaterGrid {
    key: u64,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    tangents: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl WaterGrid {
    fn new() -> Self {
        let cells = WATER_GRID;
        let corners = cells + 1;
        let mut grid = WaterGrid {
            // "WATERGRD", and the grid's size, so a different grid is a new mesh.
            key: 0x5741_5445_5247_5244 ^ u64::from(WATER_GRID),
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            tangents: Vec::new(),
            indices: Vec::new(),
        };
        for j in 0..corners {
            for i in 0..corners {
                let (u, v) = (i as f32 / cells as f32, j as f32 / cells as f32);
                grid.positions.push([u - 0.5, 0.5, v - 0.5]);
                grid.normals.push([0.0, 1.0, 0.0]);
                grid.uvs.push([u, v]);
                // U runs along +X and V along +Z, which is cross(up, +X) * -1.
                grid.tangents.push([1.0, 0.0, 0.0, -1.0]);
            }
        }
        for j in 0..cells {
            for i in 0..cells {
                let at = |i: u32, j: u32| j * corners + i;
                let (a, b, c, d) = (at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j + 1));
                // Counter-clockwise seen from above.
                grid.indices.extend([a, b, c, c, b, d]);
            }
        }
        grid
    }

    /// A tile `across` × `along` cells ([`water_tile`]).
    fn tile(across: u32, along: u32) -> Self {
        let mut grid = WaterGrid {
            // "WATRTILE", and its size.
            key: 0x5741_5452_5449_4c45 ^ (u64::from(across) << 32 | u64::from(along)),
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            tangents: Vec::new(),
            indices: Vec::new(),
        };
        let row = across + 1;
        for j in 0..=along {
            for i in 0..=across {
                let (u, v) = (i as f32 / across as f32, j as f32 / along as f32);
                grid.positions.push([u - 0.5, 0.5, v - 0.5]);
                grid.normals.push([0.0, 1.0, 0.0]);
                grid.uvs.push([i as f32, j as f32]);
                grid.tangents.push([1.0, 0.0, 0.0, 2.0 + across as f32]);
            }
        }
        for j in 0..along {
            for i in 0..across {
                let at = |i: u32, j: u32| j * row + i;
                let (a, b, c, d) = (at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j + 1));
                grid.indices.extend([a, b, c, c, b, d]);
            }
        }
        grid
    }
}

impl MeshSource for WaterGrid {
    fn key(&self) -> u64 {
        self.key
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &self.uvs
    }
    fn tangents(&self) -> &[[f32; 4]] {
        &self.tangents
    }
    fn indices(&self) -> &[u32] {
        &self.indices
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_water_grid_is_the_top_of_the_unit_box_facing_up() {
        let grid = water_surface();
        let corners = (WATER_GRID + 1) as usize;
        assert_eq!(grid.positions().len(), corners * corners);
        assert_eq!(grid.indices().len(), (WATER_GRID * WATER_GRID * 6) as usize);
        assert!(grid.positions().iter().all(|p| p[1] == 0.5));
        let (min, max) = grid
            .positions()
            .iter()
            .fold((1.0f32, -1.0f32), |(lo, hi), p| {
                (lo.min(p[0]).min(p[2]), hi.max(p[0]).max(p[2]))
            });
        assert_eq!((min, max), (-0.5, 0.5));
        // Every triangle faces up (counter-clockwise from above).
        let p = |index: u32| glam::Vec3::from(grid.positions()[index as usize]);
        for triangle in grid.indices().chunks(3) {
            let normal = (p(triangle[1]) - p(triangle[0])).cross(p(triangle[2]) - p(triangle[0]));
            assert!(normal.y > 0.0, "{triangle:?}");
        }
        assert_eq!(grid.key(), water_surface().key(), "one grid, one key");
    }

    #[test]
    fn a_water_tile_counts_its_cells_and_tells_the_shader_its_size() {
        let tile = water_tile(32, 12);
        assert_eq!(tile.positions().len(), 33 * 13);
        assert_eq!(tile.indices().len(), 32 * 12 * 6);
        assert!(tile.tangents().iter().all(|t| t[3] == 34.0));
        assert_eq!(tile.uvs()[33 * 13 - 1], [32.0, 12.0]);
        assert_eq!(tile.positions()[33 * 13 - 1], [0.5, 0.5, 0.5]);
        assert!(Arc::ptr_eq(&tile, &water_tile(32, 12)), "one mesh a size");
        assert_ne!(tile.key(), water_tile(12, 32).key());
        assert_ne!(tile.key(), water_surface().key());
    }
}
