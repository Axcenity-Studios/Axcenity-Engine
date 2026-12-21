//! What lies under a WaterVolume's water (`docs/architecture/water.md`):
//! a small map of how deep the water is, baked from the solid ground
//! under it, so its waves calm and break where it's shallow in the same
//! place for the drawn surface (its corners and its pixels) and for what
//! floats on it.
//!
//! The ground is every Terrain's heights and every anchored Part that
//! collides (Block, Ball, Cylinder, Capsule, Wedge, CornerWedge, turned or
//! not) whose top reaches up to within [`GROUND_REACH`] of the surface. A
//! MeshPart's or union's shape isn't known here, so a mesh shore needs a
//! Terrain or plain collision parts under it (as Lumen Pier's beach has)
//! to calm the waves; where the map finds nothing the renderer falls back
//! on what's on the screen, as it did before.
//!
//! Each map covers only the part of its water that has ground within
//! reach (and a margin), at most [`MOST_TEXELS`] texels along its longer
//! side and no finer than [`FINEST_TEXEL`] units, so a sea the size of a
//! county with a beach on one side spends its texels on the beach.
//!
//! [`GroundCache`] keeps each WaterVolume's map and bakes it again only
//! when the water, a Terrain, or a Part that is (or becomes) part of its
//! ground changes, which it tells from the world's lists of what changed
//! ([`World::revised_since`], [`World::workspace_moves_since`]).

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use super::{Footprint, TurnedBox};
use crate::{ClassName, InstanceId, PartType, TerrainData, Value, Vector3, World};

/// Depths are kept as `1 - e^(-depth / GROUND_SCALE)` in a byte, so the
/// shallows, where the waves change most, get most of the steps: 0.016
/// units a step at the shore, 0.3 at 12 units deep. `water.wgsl` decodes
/// the same way (`water_ground_depth`).
pub const GROUND_SCALE: f32 = 4.0;

/// A texel that found no ground under it: the renderer looks at the
/// screen there instead, and physics counts it as deep.
pub const GROUND_UNKNOWN: u8 = 255;

/// The most a known depth is kept as (about 22 units: deeper is all the
/// same to the waves).
const DEEPEST_KEPT: u8 = 254;

/// Filtered values above this (halfway between the deepest kept and
/// unknown) are unknown.
pub const UNKNOWN_FROM: f32 = 254.5 / 255.0;

/// Ground lower than this many units under the surface is left out: the
/// waves are whole well before (`WaveLook::shore`).
pub const GROUND_REACH: f32 = 40.0;

/// The most texels along a map's longer side.
pub const MOST_TEXELS: u32 = 1024;

/// The finest a map's texel gets, in units.
pub const FINEST_TEXEL: f32 = 0.5;

/// Texels of margin kept around the ground found, so the map's edges are
/// where nothing is.
const MARGIN_TEXELS: f32 = 2.0;

/// What a WaterVolume's water has under it.
#[derive(Clone, PartialEq)]
pub struct GroundMap {
    /// The world X and Z of its first texel's corner.
    pub min: [f32; 2],
    /// Its width and depth in units (X, Z).
    pub size: [f32; 2],
    /// Its texels across X and along Z.
    pub width: u32,
    pub height: u32,
    /// World Y of the surface the depths are measured down from.
    pub surface: f32,
    /// One byte a texel, rows along X, the first row at `min`'s Z: the
    /// depth there (see [`GROUND_SCALE`]), [`GROUND_UNKNOWN`] where
    /// nothing was found.
    pub texels: Vec<u8>,
    /// Different for every other map.
    pub key: u64,
}

// The texels could be a million: only their count is shown.
impl std::fmt::Debug for GroundMap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "GroundMap({}x{} over {:?}+{:?}, surface {})",
            self.width, self.height, self.min, self.size, self.surface
        )
    }
}

impl GroundMap {
    /// How deep the water is over world (`x`, `z`), in units, as the GPU
    /// reads the map: the four nearest texels blended, then decoded.
    /// `None` where the map found nothing, or off the map.
    pub fn depth_at(&self, x: f32, z: f32) -> Option<f32> {
        let u = (x - self.min[0]) / self.size[0];
        let v = (z - self.min[1]) / self.size[1];
        if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
            return None;
        }
        // Texel centres are at whole numbers; beyond the outer ones the
        // edge texel holds (as the shader clamps).
        let fx = (u * self.width as f32 - 0.5).clamp(0.0, (self.width - 1) as f32);
        let fz = (v * self.height as f32 - 0.5).clamp(0.0, (self.height - 1) as f32);
        let (x0, z0) = (fx.floor() as usize, fz.floor() as usize);
        let (x1, z1) = (
            (x0 + 1).min(self.width as usize - 1),
            (z0 + 1).min(self.height as usize - 1),
        );
        let (tx, tz) = (fx - x0 as f32, fz - z0 as f32);
        let at = |x: usize, z: usize| f32::from(self.texels[z * self.width as usize + x]) / 255.0;
        let near = at(x0, z0) + (at(x1, z0) - at(x0, z0)) * tx;
        let far = at(x0, z1) + (at(x1, z1) - at(x0, z1)) * tx;
        decode(near + (far - near) * tz)
    }
}

/// A depth in units as a texel.
pub fn encode(depth: f32) -> u8 {
    let kept = 1.0 - (-depth.max(0.0) / GROUND_SCALE).exp();
    ((kept * 255.0).round() as u8).min(DEEPEST_KEPT)
}

/// A (filtered) texel as a depth in units, `None` for unknown.
pub fn decode(value: f32) -> Option<f32> {
    (value <= UNKNOWN_FROM).then(|| -GROUND_SCALE * (1.0 - value.clamp(0.0, UNKNOWN_FROM)).ln())
}

/// One solid the ground is made of.
#[derive(Clone, Copy, Debug)]
enum Solid {
    /// A box, cut by up to two planes through its middle (in its own
    /// space, `n · p <= 0` is inside): a Block, Wedge or CornerWedge.
    Cut {
        shape: TurnedBox,
        planes: [[f32; 3]; 2],
        cuts: usize,
    },
    /// A cylinder along its own X (a Cylinder or Capsule).
    Rod {
        shape: TurnedBox,
        radius: f32,
    },
    Ball {
        center: Vector3,
        radius: f32,
    },
}

impl Solid {
    /// The part, if it's ground: anchored, colliding, a shape known here.
    fn of(world: &World, id: InstanceId) -> Option<(Solid, Vector3, Vector3)> {
        let part = world.get(id)?;
        if !is_ground_class(part.class())
            || part.property("Anchored") != Some(&Value::Bool(true))
            || part.property("CanCollide") == Some(&Value::Bool(false))
            || crate::csg::out_of_world(world, id)
        {
            return None;
        }
        let vector = |name: &str| part.property(name).and_then(Value::as_vector3);
        let (center, size) = (vector("Position")?, vector("Size")?);
        let half = Vector3::new(size.x.abs() * 0.5, size.y.abs() * 0.5, size.z.abs() * 0.5);
        let shape = TurnedBox::new(
            center,
            vector("Orientation").unwrap_or(Vector3::new(0.0, 0.0, 0.0)),
            half,
        );
        if !shape.is_usable() {
            return None;
        }
        let kind = part
            .property("Shape")
            .and_then(Value::as_part_type)
            .unwrap_or(PartType::Block);
        let slope = [0.0, 1.0 / half.y, -1.0 / half.z];
        let solid = match kind {
            PartType::Block => Solid::Cut {
                shape,
                planes: [[0.0; 3]; 2],
                cuts: 0,
            },
            PartType::Wedge => Solid::Cut {
                shape,
                planes: [slope, [0.0; 3]],
                cuts: 1,
            },
            PartType::CornerWedge => Solid::Cut {
                shape,
                planes: [slope, [-1.0 / half.x, 1.0 / half.y, 0.0]],
                cuts: 2,
            },
            PartType::Cylinder | PartType::Capsule => Solid::Rod {
                shape,
                radius: half.y.min(half.z),
            },
            PartType::Ball => Solid::Ball {
                center,
                radius: half.x.min(half.y).min(half.z),
            },
        };
        let (min, max) = shape.bounds();
        Some((solid, min, max))
    }

    /// Where a line straight up through world (`x`, `z`) is inside it:
    /// the lowest and highest world Y.
    fn column(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        match *self {
            Solid::Ball { center, radius } => {
                let flat = (x - center.x).powi(2) + (z - center.z).powi(2);
                let rise = (radius * radius - flat).sqrt();
                (flat <= radius * radius).then_some((center.y - rise, center.y + rise))
            }
            Solid::Cut {
                shape,
                planes,
                cuts,
            } => {
                let (start, up) = line(shape, x, z);
                let (mut low, mut high) = slabs(shape, start, up)?;
                for plane in &planes[..cuts] {
                    let at = dot(*plane, start);
                    let along = dot(*plane, up);
                    if along > 1e-6 {
                        high = high.min(-at / along);
                    } else if along < -1e-6 {
                        low = low.max(-at / along);
                    } else if at > 0.0 {
                        return None;
                    }
                }
                (low <= high).then_some((low, high))
            }
            Solid::Rod { shape, radius } => {
                let (start, up) = line(shape, x, z);
                // Along its length, as a box's.
                let half = shape.half.x;
                let (mut low, mut high) = span(start[0], up[0], half)?;
                // Inside its round sides: a t² + b t + c <= 0.
                let a = up[1] * up[1] + up[2] * up[2];
                let b = 2.0 * (start[1] * up[1] + start[2] * up[2]);
                let c = start[1] * start[1] + start[2] * start[2] - radius * radius;
                if a < 1e-9 {
                    if c > 0.0 {
                        return None;
                    }
                } else {
                    let room = b * b - 4.0 * a * c;
                    if room < 0.0 {
                        return None;
                    }
                    let root = room.sqrt();
                    low = low.max((-b - root) / (2.0 * a));
                    high = high.min((-b + root) / (2.0 * a));
                }
                (low <= high).then_some((low, high))
            }
        }
    }
}

fn is_ground_class(class: ClassName) -> bool {
    matches!(
        class,
        ClassName::Part | ClassName::Seat | ClassName::VehicleSeat | ClassName::SpawnLocation
    )
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The line straight up through world (`x`, `z`) in `shape`'s own space:
/// where it is at world Y 0, and how it moves a unit up, so a point on it
/// at world Y `t` is `start + up * t`.
fn line(shape: TurnedBox, x: f32, z: f32) -> ([f32; 3], [f32; 3]) {
    let start = shape.to_local(Vector3::new(
        x - shape.center.x,
        -shape.center.y,
        z - shape.center.z,
    ));
    let up = shape.to_local(Vector3::new(0.0, 1.0, 0.0));
    ([start.x, start.y, start.z], [up.x, up.y, up.z])
}

/// Where `start + up * t` is between `-half` and `half`.
fn span(start: f32, up: f32, half: f32) -> Option<(f32, f32)> {
    if up.abs() < 1e-6 {
        return (start.abs() <= half).then_some((f32::NEG_INFINITY, f32::INFINITY));
    }
    let (a, b) = ((-half - start) / up, (half - start) / up);
    Some((a.min(b), a.max(b)))
}

/// Where the line is inside the box on all three axes.
fn slabs(shape: TurnedBox, start: [f32; 3], up: [f32; 3]) -> Option<(f32, f32)> {
    let half = [shape.half.x, shape.half.y, shape.half.z];
    let (mut low, mut high) = (f32::NEG_INFINITY, f32::INFINITY);
    for i in 0..3 {
        let (a, b) = span(start[i], up[i], half[i])?;
        low = low.max(a);
        high = high.min(b);
    }
    (low <= high).then_some((low, high))
}

/// A Terrain the ground is made of.
struct GroundTerrain {
    data: Arc<TerrainData>,
    placement: Footprint,
}

impl GroundTerrain {
    /// The ground's height over world (`x`, `z`), if the terrain is there
    /// (and has no hole there).
    fn height(&self, x: f32, z: f32) -> Option<f32> {
        let (gx, gz) = self.placement.to_grid(&self.data, x, z)?;
        (!self.data.hole_at(gx, gz)).then(|| self.placement.world_y(self.data.height_at(gx, gz)))
    }
}

/// A WaterVolume's water as a map's bake needs it: its top, if level, and
/// its box's world X and Z.
fn water_of(world: &World, volume: InstanceId) -> Option<(f32, [f32; 2], [f32; 2])> {
    let instance = world.get(volume)?;
    if instance.class() != ClassName::WaterVolume
        || instance.property("Enabled") == Some(&Value::Bool(false))
        || crate::csg::out_of_world(world, volume)
    {
        return None;
    }
    let vector = |name: &str| instance.property(name).and_then(Value::as_vector3);
    let (center, size) = (vector("Position")?, vector("Size")?);
    let half = Vector3::new(size.x.abs() * 0.5, size.y.abs() * 0.5, size.z.abs() * 0.5);
    let shape = TurnedBox::new(
        center,
        vector("Orientation").unwrap_or(Vector3::new(0.0, 0.0, 0.0)),
        half,
    );
    // A tipped box's top isn't level: no map.
    if !shape.is_usable() || shape.to_world(Vector3::new(0.0, 1.0, 0.0)).y < 0.9999 {
        return None;
    }
    let (min, max) = shape.bounds();
    Some((center.y + half.y, [min.x, min.z], [max.x, max.z]))
}

/// The box of world space whose solids can be ground for water at
/// `surface` over the X/Z box `min`..`max`.
fn reach_box(surface: f32, min: [f32; 2], max: [f32; 2]) -> (Vector3, Vector3) {
    (
        Vector3::new(min[0], surface - GROUND_REACH, min[1]),
        Vector3::new(max[0], surface, max[1]),
    )
}

fn overlaps(a: (Vector3, Vector3), b: (Vector3, Vector3)) -> bool {
    a.0.x <= b.1.x
        && a.1.x >= b.0.x
        && a.0.y <= b.1.y
        && a.1.y >= b.0.y
        && a.0.z <= b.1.z
        && a.1.z >= b.0.z
}

/// Every Terrain in the Workspace with its data's revision.
fn terrains(world: &World) -> Vec<(InstanceId, u64)> {
    world
        .all_below(world.workspace(), |class| class == ClassName::Terrain)
        .into_iter()
        .filter(|&id| !crate::csg::out_of_world(world, id))
        .filter_map(|id| Some((id, world.terrain(id)?.revision())))
        .collect()
}

/// A bake: the map (if any ground was found) and the parts it read.
struct Baked {
    map: Option<Arc<GroundMap>>,
    parts: HashSet<InstanceId>,
}

/// Bakes `volume`'s map from the anchored parts among `parts` and the
/// Terrains `terrains`.
fn bake(
    world: &World,
    volume: InstanceId,
    parts: &[InstanceId],
    terrains: &[(InstanceId, u64)],
) -> Baked {
    let mut read = HashSet::new();
    let Some((surface, water_min, water_max)) = water_of(world, volume) else {
        return Baked {
            map: None,
            parts: read,
        };
    };
    let reach = reach_box(surface, water_min, water_max);
    let mut solids = Vec::new();
    // The X/Z box the ground found covers, within the water.
    let mut found: Option<([f32; 2], [f32; 2])> = None;
    let grow = |found: &mut Option<([f32; 2], [f32; 2])>, min: [f32; 2], max: [f32; 2]| {
        let min = [min[0].max(water_min[0]), min[1].max(water_min[1])];
        let max = [max[0].min(water_max[0]), max[1].min(water_max[1])];
        if min[0] > max[0] || min[1] > max[1] {
            return;
        }
        *found = Some(match *found {
            None => (min, max),
            Some((a, b)) => (
                [a[0].min(min[0]), a[1].min(min[1])],
                [b[0].max(max[0]), b[1].max(max[1])],
            ),
        });
    };
    for &id in parts {
        let Some((solid, min, max)) = Solid::of(world, id) else {
            continue;
        };
        if !overlaps((min, max), reach) {
            continue;
        }
        read.insert(id);
        grow(&mut found, [min.x, min.z], [max.x, max.z]);
        solids.push((solid, [min.x, min.z], [max.x, max.z]));
    }
    let mut grounds = Vec::new();
    for &(id, _) in terrains {
        let (Some(data), Some(placement)) = (
            world.terrain(id).cloned(),
            world.get(id).and_then(Footprint::of),
        ) else {
            continue;
        };
        // Its samples within reach of the surface, inside the water.
        let (size_x, size_z) = data.size();
        let cell = [
            placement.size.x / (size_x - 1) as f32,
            placement.size.z / (size_z - 1) as f32,
        ];
        let (x0, _) = placement.span_x();
        let (z0, _) = placement.span_z();
        let mut near: Option<([f32; 2], [f32; 2])> = None;
        for gz in 0..size_z {
            let z = z0 + gz as f32 * cell[1];
            if z < water_min[1] - cell[1] || z > water_max[1] + cell[1] {
                continue;
            }
            for gx in 0..size_x {
                let x = x0 + gx as f32 * cell[0];
                if x < water_min[0] - cell[0] || x > water_max[0] + cell[0] {
                    continue;
                }
                let height = placement.world_y(data.height(gx as isize, gz as isize));
                if height >= surface - GROUND_REACH {
                    grow(
                        &mut near,
                        [x - cell[0], z - cell[1]],
                        [x + cell[0], z + cell[1]],
                    );
                }
            }
        }
        if let Some((min, max)) = near {
            grow(&mut found, min, max);
            grounds.push(GroundTerrain { data, placement });
        }
    }
    let Some((min, max)) = found else {
        return Baked {
            map: None,
            parts: read,
        };
    };
    // Texels: as fine as the longer side allows, with a margin.
    let longest = (max[0] - min[0]).max(max[1] - min[1]);
    let texel = (longest / (MOST_TEXELS as f32 - 2.0 * MARGIN_TEXELS)).max(FINEST_TEXEL);
    let margin = texel * MARGIN_TEXELS;
    let min = [min[0] - margin, min[1] - margin];
    let width = (((max[0] - min[0] + margin) / texel).ceil() as u32).clamp(1, MOST_TEXELS);
    let height = (((max[1] - min[1] + margin) / texel).ceil() as u32).clamp(1, MOST_TEXELS);
    let size = [width as f32 * texel, height as f32 * texel];

    // Solids sorted into buckets of texels, so each texel looks at those
    // near it only.
    const BUCKET: u32 = 16;
    let (buckets_x, buckets_z) = (width.div_ceil(BUCKET), height.div_ceil(BUCKET));
    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); (buckets_x * buckets_z) as usize];
    let bucket_of = |value: f32, start: f32, count: u32| {
        (((value - start) / (texel * BUCKET as f32)).floor().max(0.0) as u32).min(count - 1)
    };
    for (index, (_, lo, hi)) in solids.iter().enumerate() {
        for bz in bucket_of(lo[1], min[1], buckets_z)..=bucket_of(hi[1], min[1], buckets_z) {
            for bx in bucket_of(lo[0], min[0], buckets_x)..=bucket_of(hi[0], min[0], buckets_x) {
                buckets[(bz * buckets_x + bx) as usize].push(index);
            }
        }
    }

    let mut texels = vec![GROUND_UNKNOWN; (width * height) as usize];
    for tz in 0..height {
        let z = min[1] + (tz as f32 + 0.5) * texel;
        for tx in 0..width {
            let x = min[0] + (tx as f32 + 0.5) * texel;
            // The highest solid top at or under the surface; a solid that
            // starts above the surface (a pier's deck) isn't ground.
            let mut top: Option<f32> = None;
            let mut raise = |height: f32| {
                let height = height.min(surface);
                top = Some(top.map_or(height, |top| top.max(height)));
            };
            for ground in &grounds {
                if let Some(height) = ground.height(x, z) {
                    raise(height);
                }
            }
            let bucket = &buckets[((tz / BUCKET) * buckets_x + tx / BUCKET) as usize];
            for &index in bucket {
                let (solid, lo, hi) = &solids[index];
                if x < lo[0] || x > hi[0] || z < lo[1] || z > hi[1] {
                    continue;
                }
                if let Some((low, high)) = solid.column(x, z)
                    && low <= surface
                {
                    raise(high);
                }
            }
            if let Some(top) = top {
                texels[(tz * width + tx) as usize] = encode(surface - top);
            }
        }
    }
    let mut hasher = DefaultHasher::new();
    (
        min[0].to_bits(),
        min[1].to_bits(),
        texel.to_bits(),
        surface.to_bits(),
    )
        .hash(&mut hasher);
    (width, height, &texels).hash(&mut hasher);
    Baked {
        map: Some(Arc::new(GroundMap {
            min,
            size,
            width,
            height,
            surface,
            texels,
            key: hasher.finish() ^ 0x4752_4f55_4e44_4d50,
        })),
        parts: read,
    }
}

/// Every part that could be ground anywhere: anchored or not (one can be
/// anchored later), the shapes known here.
fn all_parts(world: &World) -> Vec<InstanceId> {
    world.all_below(world.workspace(), is_ground_class)
}

/// One WaterVolume's map and what it was baked from.
#[derive(Debug)]
struct Built {
    map: Option<Arc<GroundMap>>,
    /// The parts it read.
    parts: HashSet<InstanceId>,
    /// What can be ground for it (see [`reach_box`]).
    reach: Option<(Vector3, Vector3)>,
}

/// Each WaterVolume's [`GroundMap`], baked again only when what it was
/// baked from may have changed.
#[derive(Debug, Default)]
pub struct GroundCache {
    /// The world's identity and the Workspace's structure version and
    /// revision version the maps are up to date with.
    read: Option<(u64, u64, u64)>,
    built: HashMap<InstanceId, Built>,
    /// The Terrains, with their data's revisions.
    terrains: Vec<(InstanceId, u64)>,
}

impl GroundCache {
    /// Brings the maps up to date with `world`. `true` when one changed
    /// (or a WaterVolume came or went).
    pub fn update(&mut self, world: &World) -> bool {
        let key = (
            world.identity(),
            world.structure_version_of(world.workspace()),
            world.revision_version(),
        );
        let Some(read) = self.read else {
            return self.rebuild(world, key);
        };
        if read == key {
            return false;
        }
        if read.0 != key.0 {
            return self.rebuild(world, key);
        }
        // What may have changed: the tops of what moved in or out of the
        // Workspace (and what's in them), and what was revised.
        let Some(moved) = world.workspace_moves_since(read.1) else {
            return self.rebuild(world, key);
        };
        let Some(revised) = world.revised_since(read.2) else {
            return self.rebuild(world, key);
        };
        let mut looked: Vec<InstanceId> = revised.collect();
        let structure_changed = !moved.is_empty();
        for top in moved {
            looked.push(top);
            if world.contains(top) {
                looked.extend(world.descendants_iter(top));
            }
        }
        // The Terrains are looked for again only when something came or
        // went; otherwise their data's revisions are compared.
        let terrains = if structure_changed {
            terrains(world)
        } else {
            self.terrains
                .iter()
                .map(|&(id, _)| (id, world.terrain(id).map_or(0, |data| data.revision())))
                .collect()
        };
        let mut dirty: HashSet<InstanceId> = HashSet::new();
        let mut everything = terrains != self.terrains;
        for id in looked {
            if everything {
                break;
            }
            let class = world.get(id).map(|instance| instance.class());
            match class {
                Some(ClassName::WaterVolume) => {
                    dirty.insert(id);
                    continue;
                }
                Some(ClassName::Terrain) => {
                    everything = true;
                    continue;
                }
                None if self.built.contains_key(&id) => {
                    dirty.insert(id);
                    continue;
                }
                _ => {}
            }
            let solid = Solid::of(world, id).map(|(_, min, max)| (min, max));
            for (&volume, built) in &self.built {
                let was = built.parts.contains(&id);
                let is = match (solid, built.reach) {
                    (Some(bounds), Some(reach)) => overlaps(bounds, reach),
                    _ => false,
                };
                if was || is {
                    dirty.insert(volume);
                }
            }
        }
        if everything {
            return self.rebuild(world, key);
        }
        self.read = Some(key);
        if dirty.is_empty() {
            return false;
        }
        let parts = all_parts(world);
        for volume in dirty {
            match water_of(world, volume) {
                None if world
                    .get(volume)
                    .is_none_or(|v| v.class() != ClassName::WaterVolume) =>
                {
                    self.built.remove(&volume);
                }
                _ => {
                    let built = self.bake_one(world, volume, &parts);
                    self.built.insert(volume, built);
                }
            }
        }
        true
    }

    fn rebuild(&mut self, world: &World, key: (u64, u64, u64)) -> bool {
        self.read = Some(key);
        self.terrains = terrains(world);
        let parts = all_parts(world);
        let volumes = world.all_below(world.workspace(), |class| class == ClassName::WaterVolume);
        let before: Vec<(InstanceId, Option<u64>)> = self
            .built
            .iter()
            .map(|(&id, built)| (id, built.map.as_ref().map(|map| map.key)))
            .collect();
        self.built = volumes
            .into_iter()
            .map(|volume| (volume, self.bake_one(world, volume, &parts)))
            .collect();
        before.len() != self.built.len()
            || before.iter().any(|(id, key)| {
                self.built
                    .get(id)
                    .map(|built| built.map.as_ref().map(|map| map.key))
                    != Some(*key)
            })
    }

    fn bake_one(&self, world: &World, volume: InstanceId, parts: &[InstanceId]) -> Built {
        let baked = bake(world, volume, parts, &self.terrains);
        Built {
            map: baked.map,
            parts: baked.parts,
            reach: water_of(world, volume).map(|(surface, min, max)| reach_box(surface, min, max)),
        }
    }

    /// `volume`'s map, if its water has ground under it.
    pub fn map(&self, volume: InstanceId) -> Option<&Arc<GroundMap>> {
        self.built.get(&volume)?.map.as_ref()
    }

    /// Every WaterVolume with a map, and its map.
    pub fn maps(&self) -> impl Iterator<Item = (InstanceId, &Arc<GroundMap>)> {
        self.built
            .iter()
            .filter_map(|(&id, built)| Some((id, built.map.as_ref()?)))
    }
}

#[cfg(test)]
#[path = "ground_tests.rs"]
mod tests;
