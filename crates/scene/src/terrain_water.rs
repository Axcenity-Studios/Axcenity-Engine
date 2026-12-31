//! Terrain water (LE4, `docs/terrain.md`), drawn as the renderer's water
//! (`render::Water`, `docs/rendering/water.md`), two ways:
//!
//! - **Flooding**: a Terrain with `Water` on is flooded up to its
//!   `WaterLevel` (world Y) over every chunk whose lowest ground is below
//!   that level, so seas, lakes and rivers fill the hollows the ground
//!   leaves under it, with foam where they meet it. Each chunk's water is
//!   the top of a box as wide as the chunk, cut into the water grid.
//! - **Painted water** (the Water brush, `TerrainData::water`): each chunk
//!   with painted cells gets a mesh of just those cells, each at its own
//!   level and cut as finely as the water grid, leaving out cells whose
//!   ground is above their water and, with flooding on, cells flooded
//!   anyway. It's built again only when the chunk's water or heights, or
//!   the flood level, change.
//!
//! Both have the Terrain's look (`WaterColor`, the waves), and the waves
//! follow world positions, so chunks, and painted cells, meet seamlessly.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use axcenity_core::water::ground::{GROUND_SCALE, GROUND_UNKNOWN};
use axcenity_core::water::sizes::{self, BodyShape, Follows, SizedWaves, WaterShapes};
use axcenity_core::{Instance, InstanceId, TerrainData, Value};
use axcenity_render::glam::{Mat4, Quat, Vec3};
use axcenity_render::{DrawItem, Material, MeshSource, Shape, WATER_GRID, Water, WaterGround};
use axcenity_terrain::Placement;

use crate::water_ground::GroundTexture;

/// The water a Terrain draws: its look, and the level it floods to while
/// its `Water` is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TerrainWater {
    /// World Y of the flood's surface at rest, or `None` while `Water` is off.
    pub(crate) level: Option<f32>,
    pub(crate) water: Water,
    /// Which of its wave settings are still the defaults, and so fit each
    /// body of its water to its size (`core::water::sizes`).
    pub(crate) follows: Follows,
}

impl TerrainWater {
    pub(crate) fn of(terrain: &Instance) -> Self {
        let flooded = terrain.property("Water").and_then(Value::as_bool) == Some(true);
        Self {
            level: flooded.then(|| finite_number(terrain, "WaterLevel", 0.0)),
            water: water_look(terrain),
            follows: Follows::of(terrain),
        }
    }

    /// Its look on a body of water `shape`: a pond's waves are ripples, a
    /// river's flow down it (those settings left at their defaults).
    fn sized(&self, shape: Option<BodyShape>) -> Water {
        let Some(shape) = shape else {
            return self.water;
        };
        let water = self.water;
        let waves = shape.waves(
            self.follows,
            SizedWaves {
                height: water.wave_height,
                length: water.wave_length,
                direction: water.wave_direction.to_radians(),
                current: water.current,
            },
        );
        Water {
            wave_height: waves.height,
            foam: if self.follows.waves {
                shore_foam(waves.height, Water::default())
            } else {
                water.foam
            },
            wave_length: waves.length,
            wave_direction: waves.direction.to_degrees(),
            current: waves.current,
            ..water
        }
    }
}

/// How big `water`'s waves are against its shore, 0 (still water: a calm
/// pond) to 1 (a terrain's default waves and up): its shore foam over the
/// default's ([`shore_foam`]), for the sheen its swash leaves on the sand
/// (`render::ShoreField`).
pub(crate) fn shore_surf(water: &Water) -> f32 {
    (water.foam / Water::default().foam.max(f32::EPSILON)).clamp(0.0, 1.0)
}

impl TerrainWater {
    /// [`shore_surf`] of its water over each chunk, row by row: its flood's
    /// (`flood`) and its painted water's (`painted`), each fitted to the
    /// widest body of it there (from `shapes`, while its waves follow
    /// their sizes).
    pub(crate) fn chunk_surfs(
        &self,
        shapes: Option<&WaterShapes>,
        (chunks_x, chunks_z): (usize, usize),
    ) -> ChunkSurfs {
        let mut flood = Vec::with_capacity(chunks_x * chunks_z);
        let mut painted = Vec::with_capacity(chunks_x * chunks_z);
        for cz in 0..chunks_z {
            for cx in 0..chunks_x {
                let body = |of: fn(&WaterShapes, (usize, usize)) -> Option<BodyShape>| {
                    shapes.and_then(|shapes| of(shapes, (cx, cz)))
                };
                flood.push(shore_surf(&self.sized(body(WaterShapes::flood))));
                painted.push(shore_surf(&self.sized(body(WaterShapes::painted))));
            }
        }
        ChunkSurfs {
            chunks_x,
            flood,
            painted,
        }
    }
}

/// A terrain's [`shore_surf`] chunk by chunk ([`TerrainWater::chunk_surfs`]).
pub(crate) struct ChunkSurfs {
    chunks_x: usize,
    pub(crate) flood: Vec<f32>,
    pub(crate) painted: Vec<f32>,
}

impl ChunkSurfs {
    /// Where sample (`x`, `z`)'s chunk is in [`Self::flood`] and
    /// [`Self::painted`] (a sample on an edge, the chunk after it; the
    /// last row and column, the last chunk's).
    pub(crate) fn chunk_of(&self, x: usize, z: usize) -> usize {
        let cells = axcenity_core::CHUNK_CELLS;
        let chunks_z = self.flood.len() / self.chunks_x.max(1);
        let cx = (x / cells).min(self.chunks_x.saturating_sub(1));
        let cz = (z / cells).min(chunks_z.saturating_sub(1));
        cz * self.chunks_x + cx
    }
}

fn finite_number(instance: &Instance, name: &str, otherwise: f32) -> f32 {
    instance
        .property(name)
        .and_then(Value::as_number)
        .map(|value| value as f32)
        .filter(|value| value.is_finite())
        .unwrap_or(otherwise)
}

/// How a Terrain's or WaterVolume's water looks, from its own `WaterColor`
/// and wave properties.
pub(crate) fn water_look(instance: &Instance) -> Water {
    let number = |name: &str, otherwise: f32| finite_number(instance, name, otherwise);
    let defaults = Water::default();
    let deep_color = instance
        .property("WaterColor")
        .and_then(Value::as_color3)
        .map_or(defaults.deep_color, |color| [color.r, color.g, color.b]);
    let wave_height = number("WaveHeight", defaults.wave_height).max(0.0);
    Water {
        deep_color,
        clarity: number("WaterClarity", defaults.clarity).max(0.01),
        wave_height,
        // Shore foam is waves breaking: the default's band on water with
        // the default waves or higher, less on calmer water, none on still
        // water (a swamp's pools showed a white band all round their
        // gentle banks, 2026-12-24).
        foam: shore_foam(wave_height, defaults),
        wave_length: number("WaveLength", defaults.wave_length).max(0.5),
        wave_speed: number("WaveSpeed", defaults.wave_speed).max(0.0),
        wave_direction: number("WaveDirection", defaults.wave_direction),
        wave_variation: number("WaveVariation", defaults.wave_variation).clamp(0.0, 1.0),
        swell_height: number("SwellHeight", defaults.swell_height).max(0.0),
        swell_length: number("SwellLength", defaults.swell_length).max(1.0),
        swell_direction: number("SwellDirection", defaults.swell_direction),
        turbidity: number("WaterTurbidity", defaults.turbidity).clamp(0.0, 1.0),
        turbidity_color: instance
            .property("TurbidityColor")
            .and_then(Value::as_color3)
            .map_or(defaults.turbidity_color, |color| {
                [color.r, color.g, color.b]
            }),
        depth_tint: number("DepthTint", defaults.depth_tint).clamp(0.0, 1.0),
        disturbance: number("Disturbance", defaults.disturbance).clamp(0.0, 1.0),
        // Its flow carries its ripples.
        current: instance
            .property("WaterCurrent")
            .and_then(Value::as_vector3)
            .filter(|v| v.x.is_finite() && v.z.is_finite())
            .map_or(defaults.current, |v| [v.x, v.z]),
        ..defaults
    }
}

/// How far shore foam reaches on water whose waves are `wave_height`
/// units high: `defaults.foam` from the default waves up, thinning to
/// nothing on water a twentieth as rough.
fn shore_foam(wave_height: f32, defaults: Water) -> f32 {
    let rough = defaults.wave_height.max(f32::EPSILON);
    let still = rough / 20.0;
    defaults.foam * ((wave_height - still) / (rough - still)).clamp(0.0, 1.0)
}

/// A WaterVolume's water: the top of its box (whatever its Shape), with
/// its own look, tinted by its `Color` and faded by its `Transparency`,
/// as a part with a water material is drawn. `core::water` fills the same
/// box to the same top.
pub(crate) fn volume_item(volume: &Instance) -> Option<DrawItem> {
    let transform = volume_transform(volume)?;
    let color = volume
        .property("Color")
        .and_then(Value::as_color3)
        .map_or([1.0; 3], |color| [color.r, color.g, color.b]);
    let opacity = (1.0 - finite_number(volume, "Transparency", 0.0)).clamp(0.0, 1.0);
    if opacity <= 0.0 {
        return None;
    }
    Some(DrawItem {
        lod_bias: 1.0,
        shape: Shape::Mesh(axcenity_render::water_surface()),
        transform,
        material: Material {
            water: Some(water_look(volume)),
            base_color: color,
            opacity,
            ..Material::default()
        },
        uv_tile: 0.0,
        casts_shadow: false,
        id: 0,
        cull_distance: 0.0,
        skin: None,
        sway: None,
        decal_role: Default::default(),
        weather: Default::default(),
    })
}

/// Where a WaterVolume's water surface is drawn: its box (the water grid
/// lies on its top).
pub(crate) fn volume_transform(volume: &Instance) -> Option<Mat4> {
    let vector = |name| {
        let v = volume.property(name).and_then(Value::as_vector3)?;
        Some(Vec3::new(v.x, v.y, v.z))
    };
    Some(Mat4::from_scale_rotation_translation(
        vector("Size")?.abs(),
        crate::orientation::rotation_from_orientation(
            volume.property("Orientation").and_then(Value::as_vector3)?,
        ),
        vector("Position")?,
    ))
}

/// What a terrain's water keeps between frames: each chunk's lowest ground
/// (world Y), with the heights' version it was worked out from, and each
/// chunk's painted water mesh, with what it was built from.
#[derive(Default)]
pub(crate) struct WaterCache {
    lowest: HashMap<(usize, usize), (u64, f32)>,
    painted: HashMap<(usize, usize), BuiltWater>,
    /// The painted levels (world Y, sorted) a chunk's mesh reads, its own
    /// cells and the ring around them, with the key of what they were
    /// read from: how many of them a flood covers is all the flood's level
    /// changes of the mesh.
    levels: HashMap<(usize, usize), (u64, Vec<f32>)>,
    /// The hash of the ring of cells around each chunk ([`ring_hash`]),
    /// with the water versions of the chunks around it it was read at.
    rings: HashMap<(usize, usize), (Around, u64)>,
    /// Whether each chunk holds painted water, row by row, with the water
    /// version it was read at: scanning every cell for it each frame was
    /// most of a big terrain's draw.
    wet: Vec<(u64, bool)>,
    /// Each flooded chunk's ground map ([`flood_ground`]), with the
    /// heights' version and the flood's level it was made at.
    flood_grounds: HashMap<(usize, usize), ((u64, u32), WaterGround)>,
    /// The bodies of its water and how wide each is
    /// ([`sizes::shapes`]), with the terrain's revision and flood level
    /// they were found at.
    shapes: Option<(ShapesKey, Arc<WaterShapes>)>,
}

/// What a terrain's bodies of water were found from: its revision, its
/// flood's level and its height and size, as bits.
type ShapesKey = (u64, Option<u32>, [u32; 4]);

/// The water versions of a chunk and the eight around it, row by row.
type Around = [[u64; 3]; 3];

/// The cells just outside chunk (`cx`, `cz`)'s cells (its corners' levels
/// average them in), hashed by their levels.
fn ring_hash(data: &TerrainData, (cx, cz): (usize, usize)) -> u64 {
    let rect = data.chunk_rect(cx, cz);
    let x1 = (rect.x1 - 1).max(rect.x0 + 1);
    let z1 = (rect.z1 - 1).max(rect.z0 + 1);
    let level = |x: usize, z: usize| data.water_at(x, z).map(f32::to_bits);
    let mut hasher = DefaultHasher::new();
    // The two columns either side, corners included, then the rows.
    for z in rect.z0.saturating_sub(1)..=z1 {
        for x in [rect.x0.checked_sub(1), Some(x1)].into_iter().flatten() {
            level(x, z).hash(&mut hasher);
        }
    }
    for x in rect.x0..x1 {
        for z in [rect.z0.checked_sub(1), Some(z1)].into_iter().flatten() {
            level(x, z).hash(&mut hasher);
        }
    }
    hasher.finish()
}

/// A chunk's painted water mesh (`None` when nothing in it shows), with
/// the key of what it was built from.
type BuiltWater = (u64, Option<Arc<PaintedWater>>);

impl WaterCache {
    /// Reads again which chunks hold painted water where their water
    /// changed, and says whether any does.
    fn note_wet(&mut self, data: &TerrainData) -> bool {
        let (chunks_x, chunks_z) = data.chunk_counts();
        if self.wet.len() != chunks_x * chunks_z {
            // Versions start at 1, so every chunk is read.
            self.wet = vec![(0, false); chunks_x * chunks_z];
        }
        let mut any = false;
        for cz in 0..chunks_z {
            for cx in 0..chunks_x {
                let version = data.chunk_water_version(cx, cz);
                let (read, wet) = &mut self.wet[cz * chunks_x + cx];
                if *read != version {
                    *read = version;
                    *wet = data.chunk_has_water(cx, cz);
                }
                any |= *wet;
            }
        }
        any
    }

    /// Whether chunk (`cx`, `cz`) holds painted water, as last noted.
    fn is_wet(&self, chunks_x: usize, (cx, cz): (usize, usize)) -> bool {
        self.wet
            .get(cz * chunks_x + cx)
            .is_some_and(|&(_, wet)| wet)
    }

    fn lowest(
        &mut self,
        data: &TerrainData,
        placement: &Placement,
        (cx, cz): (usize, usize),
    ) -> f32 {
        let version = data.chunk_height_version(cx, cz);
        if let Some(&(built, lowest)) = self.lowest.get(&(cx, cz))
            && built == version
        {
            return lowest;
        }
        let rect = data.chunk_rect(cx, cz);
        let mut lowest = f32::INFINITY;
        for z in rect.z0..rect.z1 {
            for x in rect.x0..rect.x1 {
                lowest = lowest.min(data.height(x as isize, z as isize));
            }
        }
        let lowest = placement.world_y(lowest);
        self.lowest.insert((cx, cz), (version, lowest));
        lowest
    }

    /// The bodies of the terrain's water, found again only when its
    /// heights, water, flood or place changed.
    pub(crate) fn shapes(
        &mut self,
        data: &TerrainData,
        placement: &Placement,
        level: Option<f32>,
    ) -> Arc<WaterShapes> {
        let key = (
            data.revision(),
            level.map(f32::to_bits),
            [
                placement.position.y.to_bits(),
                placement.size.x.to_bits(),
                placement.size.y.to_bits(),
                placement.size.z.to_bits(),
            ],
        );
        if let Some((found, shapes)) = &self.shapes
            && *found == key
        {
            return shapes.clone();
        }
        let cell = placement.cell_size(data);
        let shapes = Arc::new(sizes::shapes(
            data,
            level,
            |height| placement.world_y(height),
            cell.x,
        ));
        self.shapes = Some((key, shapes.clone()));
        shapes
    }

    /// Chunk (`cx`, `cz`)'s ground map under the flood at `level`, made
    /// again only when its heights or the level change.
    fn flood_ground(
        &mut self,
        id: InstanceId,
        data: &TerrainData,
        placement: &Placement,
        level: f32,
        (cx, cz): (usize, usize),
    ) -> WaterGround {
        let read = (data.chunk_height_version(cx, cz), level.to_bits());
        if let Some((made, ground)) = self.flood_grounds.get(&(cx, cz))
            && *made == read
        {
            return ground.clone();
        }
        let ground = flood_ground(id, data, placement, level, (cx, cz), read);
        self.flood_grounds.insert((cx, cz), (read, ground.clone()));
        ground
    }

    /// Chunk (`cx`, `cz`)'s painted water mesh, built again only when what
    /// it's made from changed; `None` when nothing in it shows.
    fn painted(
        &mut self,
        id: InstanceId,
        data: &TerrainData,
        placement: &Placement,
        flood: Option<f32>,
        (cx, cz): (usize, usize),
    ) -> Option<Arc<PaintedWater>> {
        let (chunks_x, chunks_z) = data.chunk_counts();
        let neighbor_water = |dx: isize, dz: isize| -> u64 {
            let nx = cx as isize + dx;
            let nz = cz as isize + dz;
            if nx >= 0 && nz >= 0 && (nx as usize) < chunks_x && (nz as usize) < chunks_z {
                data.chunk_water_version(nx as usize, nz as usize)
            } else {
                0
            }
        };
        // The chunk's corners read the ring of cells around it too (in the
        // eight chunks around it): their levels, read again only when one
        // of those chunks changes, so a stroke next door rebuilds this
        // chunk only when it reaches the ring.
        let around = [-1, 0, 1].map(|dz| [-1, 0, 1].map(|dx| neighbor_water(dx, dz)));
        let ring = match self.rings.get(&(cx, cz)) {
            Some(&(read, ring)) if read == around => ring,
            _ => {
                let ring = ring_hash(data, (cx, cz));
                self.rings.insert((cx, cz), (around, ring));
                ring
            }
        };
        let mut hasher = DefaultHasher::new();
        (
            data.uid(),
            data.chunk_water_version(cx, cz),
            ring,
            placement.position.to_array().map(f32::to_bits),
            placement.size.to_array().map(f32::to_bits),
        )
            .hash(&mut hasher);
        let water = hasher.finish();
        // A flood leaves out the painted cells at or under its level, so
        // all its level says of the mesh is how many of them it covers: a
        // drag of `WaterLevel` rebuilds a chunk only when it crosses one.
        let flooded = flood.map_or(0, |flood| {
            let levels = self.painted_levels(data, placement, (cx, cz), water);
            levels.partition_point(|&level| level <= flood + FLOODED_OVER)
        });
        let mut hasher = DefaultHasher::new();
        (water, data.chunk_height_version(cx, cz), flooded).hash(&mut hasher);
        let built = hasher.finish();
        if let Some((key, mesh)) = self.painted.get(&(cx, cz))
            && *key == built
        {
            return mesh.clone();
        }
        let mesh = PaintedWater::build(id, data, placement, flood, (cx, cz), built).map(Arc::new);
        self.painted.insert((cx, cz), (built, mesh.clone()));
        mesh
    }

    /// The painted levels chunk (`cx`, `cz`)'s mesh reads (its cells and the
    /// ring of cells around them), world Y, sorted; read again only when
    /// `water` (the key of the water around it) changes.
    fn painted_levels(
        &mut self,
        data: &TerrainData,
        placement: &Placement,
        (cx, cz): (usize, usize),
        water: u64,
    ) -> &[f32] {
        let current = self
            .levels
            .get(&(cx, cz))
            .is_some_and(|(read, _)| *read == water);
        if !current {
            let rect = data.chunk_rect(cx, cz);
            let cells_x = (rect.x1 - 1).max(rect.x0 + 1) - rect.x0;
            let cells_z = (rect.z1 - 1).max(rect.z0 + 1) - rect.z0;
            let mut levels = Vec::new();
            for z in rect.z0.saturating_sub(1)..=rect.z0 + cells_z {
                for x in rect.x0.saturating_sub(1)..=rect.x0 + cells_x {
                    if let Some(level) = data.water_at(x, z) {
                        levels.push(placement.world_y(level));
                    }
                }
            }
            levels.sort_unstable_by(f32::total_cmp);
            self.levels.insert((cx, cz), (water, levels));
        }
        &self.levels[&(cx, cz)].1
    }
}

/// How far over a flood's level a painted cell may be and still count as
/// flooded (units): it isn't drawn.
const FLOODED_OVER: f32 = 0.01;

/// How much of the terrain's shore foam its painted water keeps. Painted
/// water is a river, a stream or a pond, calm by its banks: almost no
/// foam, a dark wet band and clear shallows (2026-12-25; a sea is the
/// flood or a WaterVolume, which keep theirs). A white rim all round a
/// river read as surf.
const PAINTED_FOAM: f32 = 0.12;

/// How far over a flood's level painted water may be and still meet it
/// as one surface where they touch (units): a river coming down to a lake.
/// Higher, it ends at its own edge, as a pond above the sea does.
const FLOOD_JOIN: f32 = 0.5;

/// Adds the terrain's water to `items`: the flood over each chunk whose
/// ground dips below its level, and the painted water that shows.
pub(crate) fn draw(
    id: InstanceId,
    water: &TerrainWater,
    data: &TerrainData,
    placement: &Placement,
    cache: &mut WaterCache,
    items: &mut Vec<DrawItem>,
) {
    let (chunks_x, chunks_z) = data.chunk_counts();
    let painted = cache.note_wet(data);
    if water.level.is_none() && !painted {
        return;
    }
    let shapes = water
        .follows
        .any()
        .then(|| cache.shapes(data, placement, water.level));
    for cz in 0..chunks_z {
        for cx in 0..chunks_x {
            let (first, width, depth) = chunk_footprint(data, placement, (cx, cz));
            let middle = |y: f32| Vec3::new(first.x + width * 0.5, y, first.z + depth * 0.5);
            let scale = Vec3::new(width, 1.0, depth);
            if let Some(level) = water.level
                && cache.lowest(data, placement, (cx, cz)) < level
            {
                let transform = Mat4::from_scale_rotation_translation(
                    scale,
                    Quat::IDENTITY,
                    middle(level - 0.5),
                );
                let look = water.sized(shapes.as_ref().and_then(|s| s.flood((cx, cz))));
                let mut item = water_item(
                    look,
                    Shape::Mesh(axcenity_render::water_surface()),
                    transform,
                );
                item.material.water_ground =
                    Some(cache.flood_ground(id, data, placement, level, (cx, cz)));
                items.push(item);
            }
            if painted
                && cache.is_wet(chunks_x, (cx, cz))
                && let Some(mesh) = cache.painted(id, data, placement, water.level, (cx, cz))
            {
                // The mesh is the chunk's footprint across (-0.5 to 0.5),
                // at world heights: the same scale as the flood's grid, so
                // the waves fade alike.
                let transform =
                    Mat4::from_scale_rotation_translation(scale, Quat::IDENTITY, middle(0.0));
                let ground = mesh.ground.clone();
                let look = water.sized(shapes.as_ref().and_then(|s| s.painted((cx, cz))));
                let mut item = water_item(look, Shape::Mesh(mesh), transform);
                item.material.water_ground = ground;
                if let Some(look) = &mut item.material.water {
                    look.foam *= PAINTED_FOAM;
                }
                items.push(item);
            }
        }
    }
}

/// How deep the flood at `level` is over chunk (`cx`, `cz`)'s sample
/// corners, as a ground map (one texel a corner, centred on it, as painted
/// water's): its waves calm by it at the shore. Without one the waves
/// read the depth from the screen, where a corner under a dry beach is
/// hidden by the sand and read as deep, so its crests rose through the
/// sand as white blobs apart from the water (2026-12-25, the coast sheet).
fn flood_ground(
    id: InstanceId,
    data: &TerrainData,
    placement: &Placement,
    level: f32,
    (cx, cz): (usize, usize),
    read: (u64, u32),
) -> WaterGround {
    let rect = data.chunk_rect(cx, cz);
    let cells_x = (rect.x1 - 1).max(rect.x0 + 1) - rect.x0;
    let cells_z = (rect.z1 - 1).max(rect.z0 + 1) - rect.z0;
    let mut depths = Vec::with_capacity((cells_x + 1) * (cells_z + 1));
    for gz in rect.z0..=rect.z0 + cells_z {
        for gx in rect.x0..=rect.x0 + cells_x {
            let ground = placement.world_y(data.height(gx as isize, gz as isize));
            let depth = (level - ground).max(0.0);
            let kept = (1.0 - (-depth / GROUND_SCALE).exp()) * 255.0;
            depths.push(kept.round().clamp(0.0, f32::from(GROUND_UNKNOWN - 1)) as u8);
        }
    }
    let mut hasher = DefaultHasher::new();
    ("terrain flood ground", id, cx, cz, read).hash(&mut hasher);
    let corners = ((cells_x + 1) as u32, (cells_z + 1) as u32);
    let cell = placement.cell_size(data);
    let first = placement.sample_point(data, rect.x0, rect.z0);
    WaterGround {
        texture: Arc::new(GroundTexture::new(hasher.finish(), corners, &depths)),
        min: [first.x - cell.x * 0.5, first.z - cell.y * 0.5],
        size: [corners.0 as f32 * cell.x, corners.1 as f32 * cell.y],
    }
}

/// Chunk (`cx`, `cz`)'s first sample (world) and its width and depth in
/// units: its rect ends one past its last sample, which it shares with the
/// next chunk.
fn chunk_footprint(
    data: &TerrainData,
    placement: &Placement,
    (cx, cz): (usize, usize),
) -> (Vec3, f32, f32) {
    let rect = data.chunk_rect(cx, cz);
    let cell = placement.cell_size(data);
    let x1 = (rect.x1 - 1).max(rect.x0 + 1);
    let z1 = (rect.z1 - 1).max(rect.z0 + 1);
    let first = placement.sample_point(data, rect.x0, rect.z0);
    (
        first,
        (x1 - rect.x0) as f32 * cell.x,
        (z1 - rect.z0) as f32 * cell.y,
    )
}

/// One chunk's water.
fn water_item(water: Water, shape: Shape, transform: Mat4) -> DrawItem {
    DrawItem {
        lod_bias: 1.0,
        shape,
        transform,
        material: Material {
            water: Some(water),
            // Untinted: the water shader takes its base colour as a tint on
            // what's seen through it, and the default part grey (0.64) drew
            // every terrain's lake bed and sea floor a third darker than
            // its water's clarity has it, so a beach's first metres were
            // grey (2026-12-31).
            base_color: [1.0; 3],
            ..Material::default()
        },
        uv_tile: 0.0,
        casts_shadow: false,
        id: 0,
        cull_distance: 0.0,
        skin: None,
        sway: None,
        decal_role: Default::default(),
        weather: Default::default(),
    }
}

/// A chunk's painted water: a square of the water grid's fineness for each
/// cell that shows, at its level. X and Z go from -0.5 to 0.5 across the
/// chunk; Y is the world's. Its key is the chunk's, the same however often
/// it's built again; its version is what it was built from, so the
/// renderer rewrites its copy in place rather than keeping each one.
pub(crate) struct PaintedWater {
    key: u64,
    version: u64,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    tangents: Vec<[f32; 4]>,
    indices: Vec<u32>,
    /// How deep the water is at each of the chunk's sample corners
    /// ([`GroundMap::texels`](axcenity_core::water::GroundMap::texels)'
    /// way: rows along X, 0 where the ground is at or over it), and how
    /// many corners across and along. Its waves calm by it at the bank,
    /// as a WaterVolume's do by its ground map: by what the screen shows,
    /// a corner the bank hid read as deep, so its waves lifted it up
    /// through the bank in white wedges (2026-12-25). One texel a sample
    /// corner, centred on it, so read between them it slopes as the mesh
    /// does.
    ground: Option<WaterGround>,
}

impl PaintedWater {
    fn build(
        id: InstanceId,
        data: &TerrainData,
        placement: &Placement,
        flood: Option<f32>,
        (cx, cz): (usize, usize),
        built: u64,
    ) -> Option<Self> {
        let rect = data.chunk_rect(cx, cz);
        let cells_x = (rect.x1 - 1).max(rect.x0 + 1) - rect.x0;
        let cells_z = (rect.z1 - 1).max(rect.z0 + 1) - rect.z0;
        // Squares a cell is cut into each way, so a chunk is as fine as the
        // water grid.
        let cuts = (WATER_GRID as usize / cells_x.max(cells_z)).max(1);
        let (total_x, total_z) = data.size();
        let max_cell_x = total_x.saturating_sub(1);
        let max_cell_z = total_z.saturating_sub(1);
        let ground = |x: usize, z: usize| placement.world_y(data.height(x as isize, z as isize));
        let cell_water = |cx: isize, cz: isize| -> Option<f32> {
            if cx < 0 || cz < 0 || (cx as usize) >= max_cell_x || (cz as usize) >= max_cell_z {
                return None;
            }
            let level = placement.world_y(data.water_at(cx as usize, cz as usize)?);
            if flood.is_some_and(|flood| level <= flood + FLOODED_OVER) {
                return None;
            }
            Some(level)
        };
        // Whether the flood stands over cell (`cx`, `cz`): it's drawn there.
        let flooded = |cx: isize, cz: isize| -> bool {
            let Some(flood) = flood else {
                return false;
            };
            if cx < 0 || cz < 0 || (cx as usize) >= max_cell_x || (cz as usize) >= max_cell_z {
                return false;
            }
            let (x, z) = (cx as usize, cz as usize);
            [(x, z), (x + 1, z), (x, z + 1), (x + 1, z + 1)]
                .iter()
                .any(|&(x, z)| ground(x, z) < flood)
        };
        // The levels round sample corner (gx, gz), summed, and how many: its
        // up to 4 painted cells', so differing stroke levels join smoothly.
        // Where painted water comes down to the flood (a river reaching a
        // lake), the flooded cells beside it count at the flood's level, so
        // the two meet as one surface rather than the painted edge fading
        // out over the flood in a seam.
        let corner_levels = |gx: usize, gz: usize| -> (f32, u32) {
            let around = [(-1isize, -1isize), (0, -1), (-1, 0), (0, 0)]
                .map(|(dx, dz)| (gx as isize + dx, gz as isize + dz));
            let painted = around.map(|(cx, cz)| cell_water(cx, cz));
            let joins = flood.is_some_and(|flood| {
                painted
                    .iter()
                    .flatten()
                    .any(|&level| level <= flood + FLOOD_JOIN)
            });
            around
                .iter()
                .zip(painted)
                .filter_map(|(&(cx, cz), level)| {
                    level.or_else(|| (joins && flooded(cx, cz)).then_some(flood?))
                })
                .fold((0.0, 0), |(sum, count), level| (sum + level, count + 1))
        };
        // At sample corner (gx, gz), the averaged level and an edge mask (0.0
        // at exposed unpainted borders, 1.0 inside or where terrain rises to
        // meet the water).
        let corner_info = |gx: usize, gz: usize, fallback_level: f32| -> (f32, f32) {
            let (sum, count) = corner_levels(gx, gz);
            let avg_level = if count > 0 {
                sum / count as f32
            } else {
                fallback_level
            };
            let edge_mask = if count == 4 {
                1.0
            } else {
                let g = ground(gx, gz);
                // If terrain already rises up to or above the water at this
                // corner, keep full mask so depth-based shoreline feathering
                // handles the transition cleanly. Otherwise feather exposed
                // unpainted brush borders softly to 0.
                if g >= avg_level - 0.05 { 1.0 } else { 0.0 }
            };
            (avg_level, edge_mask)
        };
        let mut mesh = PaintedWater {
            key: 0,
            // Never 0, a mesh source's version that never changes.
            version: built.max(1),
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            tangents: Vec::new(),
            indices: Vec::new(),
            ground: None,
        };
        let mut depths = Vec::with_capacity((cells_x + 1) * (cells_z + 1));
        // A shared corner is read from the same cells on both chunks, so
        // their maps agree along the line between them.
        for gz in rect.z0..=rect.z0 + cells_z {
            for gx in rect.x0..=rect.x0 + cells_x {
                let (sum, count) = corner_levels(gx, gz);
                let depth = if count == 0 {
                    0.0
                } else {
                    (sum / count as f32 - ground(gx, gz)).max(0.0)
                };
                let kept = (1.0 - (-depth / GROUND_SCALE).exp()) * 255.0;
                depths.push(kept.round().clamp(0.0, f32::from(GROUND_UNKNOWN - 1)) as u8);
            }
        }
        for z in rect.z0..rect.z0 + cells_z {
            for x in rect.x0..rect.x0 + cells_x {
                let Some(level) = data.water_at(x, z) else {
                    continue;
                };
                let level = placement.world_y(level);
                // Flooded anyway, or the ground is above it all round.
                if flood.is_some_and(|flood| level <= flood + FLOODED_OVER) {
                    continue;
                }
                let corners = [
                    ground(x, z),
                    ground(x + 1, z),
                    ground(x, z + 1),
                    ground(x + 1, z + 1),
                ];
                if corners.iter().all(|&y| y >= level) {
                    continue;
                }
                let (y00, m00) = corner_info(x, z, level);
                let (y10, m10) = corner_info(x + 1, z, level);
                let (y01, m01) = corner_info(x, z + 1, level);
                let (y11, m11) = corner_info(x + 1, z + 1, level);
                let first = mesh.positions.len() as u32;
                let side = cuts + 1;
                for j in 0..=cuts {
                    let tz = j as f32 / cuts as f32;
                    for i in 0..=cuts {
                        let tx = i as f32 / cuts as f32;
                        let u = ((x - rect.x0) as f32 + tx) / cells_x as f32;
                        let v = ((z - rect.z0) as f32 + tz) / cells_z as f32;
                        let y_top = y00 + (y10 - y00) * tx;
                        let y_bot = y01 + (y11 - y01) * tx;
                        let y = y_top + (y_bot - y_top) * tz;
                        let m_top = m00 + (m10 - m00) * tx;
                        let m_bot = m01 + (m11 - m01) * tx;
                        let edge_mask = (m_top + (m_bot - m_top) * tz).clamp(0.0, 1.0);
                        mesh.positions.push([u - 0.5, y, v - 0.5]);
                        mesh.normals.push([0.0, 1.0, 0.0]);
                        mesh.uvs.push([u, v]);
                        // Encode painted-water edge mask in tangent.w in [-2, -1]:
                        // `clamp(2.0 + tangent.w, 0.0, 1.0)` gives `edge_mask` in
                        // water.wgsl while keeping standard meshes (±1 or 0) at 1.0.
                        mesh.tangents.push([1.0, 0.0, 0.0, -(2.0 - edge_mask)]);
                    }
                }
                for j in 0..cuts {
                    for i in 0..cuts {
                        let at = |i: usize, j: usize| first + (j * side + i) as u32;
                        let (a, b, c, d) = (at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j + 1));
                        // Counter-clockwise seen from above.
                        mesh.indices.extend([a, b, c, c, b, d]);
                    }
                }
            }
        }
        if mesh.indices.is_empty() {
            return None;
        }
        let mut hasher = DefaultHasher::new();
        ("terrain painted water", id, cx, cz).hash(&mut hasher);
        mesh.key = hasher.finish();
        let mut hasher = DefaultHasher::new();
        ("terrain painted water ground", mesh.key, built).hash(&mut hasher);
        let corners = ((cells_x + 1) as u32, (cells_z + 1) as u32);
        let texture = GroundTexture::new(hasher.finish(), corners, &depths);
        let cell = placement.cell_size(data);
        let first = placement.sample_point(data, rect.x0, rect.z0);
        mesh.ground = Some(WaterGround {
            texture: Arc::new(texture),
            min: [first.x - cell.x * 0.5, first.z - cell.y * 0.5],
            size: [corners.0 as f32 * cell.x, corners.1 as f32 * cell.y],
        });
        Some(mesh)
    }
}

impl MeshSource for PaintedWater {
    fn key(&self) -> u64 {
        self.key
    }
    fn version(&self) -> u64 {
        self.version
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
mod wet_tests {
    use super::*;
    use axcenity_core::{NO_WATER, SampleRect};

    /// The kept flags follow painting and clearing water, chunk by chunk.
    #[test]
    fn wet_chunks_follow_painted_water() {
        let mut data = TerrainData::flat(65, 65, 0.5).unwrap();
        let (chunks_x, _) = data.chunk_counts();
        let mut cache = WaterCache::default();
        assert!(!cache.note_wet(&data));
        let (size_x, _) = data.size();
        let levels = data.water_mut_in(SampleRect::new(33, 33, 36, 35));
        for z in 33..35 {
            for x in 33..36 {
                levels[z * size_x + x] = 0.6;
            }
        }
        assert!(cache.note_wet(&data));
        for cz in 0..chunks_x {
            for cx in 0..chunks_x {
                assert_eq!(
                    cache.is_wet(chunks_x, (cx, cz)),
                    data.chunk_has_water(cx, cz),
                    "chunk {cx}, {cz}"
                );
            }
        }
        let levels = data.water_mut_in(SampleRect::new(33, 33, 36, 35));
        for z in 33..35 {
            for x in 33..36 {
                levels[z * size_x + x] = NO_WATER;
            }
        }
        assert!(!cache.note_wet(&data));
    }
}

#[cfg(test)]
mod volume_tests {
    use axcenity_assets::Assets;
    use axcenity_core::{ClassName, Color3, Value, Vector3, World};
    use axcenity_render::Camera;
    use axcenity_render::glam::Vec3;

    #[test]
    fn a_water_volume_draws_the_top_of_its_box_as_its_own_water() {
        let mut world = World::new();
        let pool = world.create(ClassName::WaterVolume).unwrap();
        world.set_parent(pool, Some(world.workspace())).unwrap();
        let mut set = |name: &str, value: Value| world.set_property(pool, name, value).unwrap();
        set("Shape", Value::PartType(axcenity_core::PartType::Ball));
        set("WaveHeight", Value::Number(0.5));
        set("WaterColor", Value::Color3(Color3::new(0.1, 0.2, 0.3)));
        set("Size", Value::Vector3(Vector3::new(10.0, 4.0, 6.0)));
        let assets = Assets::new(std::env::temp_dir().join("axcenity-water-volume-draw"));
        let camera = Camera {
            position: Vec3::new(0.0, 20.0, 20.0),
            look_at: Vec3::ZERO,
            fov_y_degrees: 50.0,
        };
        let list = crate::build_draw_list(&world, &assets, camera);
        assert_eq!(list.items.len(), 1, "one item, even for a Ball");
        let item = &list.items[0];
        let water = item.material.water.expect("drawn as water");
        assert_eq!(water.wave_height, 0.5);
        assert_eq!(water.deep_color, [0.1, 0.2, 0.3]);
        let axcenity_render::Shape::Mesh(mesh) = &item.shape else {
            panic!("water is drawn on the wave grid");
        };
        assert_eq!(mesh.key(), axcenity_render::water_surface().key());
        // Stretched to the box: the grid's top at the box's top.
        let scale = item.transform.to_scale_rotation_translation().0;
        assert!(
            (scale - Vec3::new(10.0, 4.0, 6.0)).length() < 1e-4,
            "{scale}"
        );
        // See-through all the way, it's not drawn.
        world
            .set_property(pool, "Transparency", Value::Number(1.0))
            .unwrap();
        assert!(
            crate::build_draw_list(&world, &assets, camera)
                .items
                .is_empty()
        );
    }
}

#[cfg(test)]
mod foam_tests {
    use super::*;
    use axcenity_core::{ClassName, Value, World};

    #[test]
    fn shore_foam_follows_the_waves_and_still_water_has_none() {
        let mut world = World::new();
        let terrain = world.create(ClassName::Terrain).unwrap();
        let foam_with = |world: &mut World, waves: f64| {
            world
                .set_property(terrain, "WaveHeight", Value::Number(waves))
                .unwrap();
            water_look(world.get(terrain).unwrap()).foam
        };
        let full = Water::default().foam;
        assert_eq!(foam_with(&mut world, 0.25), full, "the default waves");
        assert_eq!(foam_with(&mut world, 1.5), full, "a rough sea");
        let calm = foam_with(&mut world, 0.05);
        assert!(calm > 0.0 && calm < full * 0.25, "a calm lake: {calm}");
        assert_eq!(foam_with(&mut world, 0.01), 0.0, "a swamp's still pools");
    }
}
