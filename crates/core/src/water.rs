//! Where the water is, for everything that isn't drawing (advanced physics
//! AP1a, `docs/architecture/water.md`): buoyancy and swimming (later
//! phases), scripts (`workspace:GetWaterAt`) and the server, which has no
//! GPU. The renderer draws the same water from the same properties.
//!
//! Three kinds of water, each with its own physical values
//! ([`WaterPhysics`]):
//!
//! - a Terrain's **flood**: with `Water` on, every point over the terrain's
//!   footprint whose ground is below `WaterLevel` is under water up to it;
//! - a Terrain's **painted water** (`TerrainData::water`): each painted cell
//!   whose ground is below its level, up to that level;
//! - a **WaterVolume**: a box (whatever its Shape), turned or not, full of
//!   water up to its top.
//!
//! [`WaterBodies::of`] reads the world's water once (a short list, each
//! with its bounds), and [`WaterBodies::at`] answers for one point without
//! touching the world again, so a caller asking for many points (a body's
//! buoyancy samples) reads the world once. Where waters overlap, the higher
//! `Priority` wins (a Terrain's water is 0), then the higher surface.
//!
//! Surfaces are at rest: waves move what's drawn, not what floats, unless a
//! body of water's `WavePhysics` is on (AP1c): then its surface is the
//! drawn waves' ([`waves`]) at [`WaterBodies::time`], on the game's clock
//! ([`World::game_clock`]), which every device and the server share.

use std::sync::Arc;

use crate::{ClassName, Instance, InstanceId, TerrainData, Value, Vector3, World};

pub mod ground;
pub mod presets;
pub mod sizes;
pub mod waves;

pub use ground::{GroundCache, GroundMap};
pub use waves::WaveLook;

/// Water's density when nothing says otherwise: fresh water's, the unit
/// part densities are measured in (Plastic is 1.0 too, so it hovers).
pub const DEFAULT_FLUID_DENSITY: f32 = 1.0;

/// What a body of water does to what's in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterPhysics {
    /// `FluidDensity`, in the same units as parts' `Density` (0.01 to 100).
    pub density: f32,
    /// `FluidDrag`: how hard the water drags, 1 for water's own (physics'
    /// `WATER_DRAG`); `FluidAngularDrag`: spin lost a second on top of
    /// that (both 0 or more).
    pub drag: f32,
    pub angular_drag: f32,
    /// `WaterCurrent`: how the water flows, units a second.
    pub current: Vector3,
    /// `Buoyancy`: whether it holds things up.
    pub buoyancy: bool,
    /// `Swimmable`: whether characters swim in it.
    pub swimmable: bool,
    /// `WavePhysics`: whether what floats rides its waves (off: the surface
    /// at rest).
    pub waves: bool,
}

impl Default for WaterPhysics {
    fn default() -> Self {
        WaterPhysics {
            density: DEFAULT_FLUID_DENSITY,
            drag: 1.0,
            angular_drag: 1.0,
            current: Vector3::new(0.0, 0.0, 0.0),
            buoyancy: true,
            swimmable: true,
            waves: false,
        }
    }
}

impl WaterPhysics {
    /// A Terrain's or WaterVolume's water properties, kept to sane values
    /// (a NaN is the default).
    pub fn of(instance: &Instance) -> Self {
        let defaults = WaterPhysics::default();
        let number = |name: &str, otherwise: f32| {
            instance
                .property(name)
                .and_then(Value::as_number)
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
                .unwrap_or(otherwise)
        };
        let flag = |name: &str, otherwise: bool| {
            instance
                .property(name)
                .and_then(Value::as_bool)
                .unwrap_or(otherwise)
        };
        let current = instance
            .property("WaterCurrent")
            .and_then(Value::as_vector3)
            .filter(|v| v.x.is_finite() && v.y.is_finite() && v.z.is_finite())
            .unwrap_or(defaults.current);
        WaterPhysics {
            density: number("FluidDensity", defaults.density).clamp(0.01, 100.0),
            drag: number("FluidDrag", defaults.drag).max(0.0),
            angular_drag: number("FluidAngularDrag", defaults.angular_drag).max(0.0),
            current,
            buoyancy: flag("Buoyancy", defaults.buoyancy),
            swimmable: flag("Swimmable", defaults.swimmable),
            waves: flag("WavePhysics", defaults.waves),
        }
    }
}

/// The water at a point that's under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterSample {
    /// The Terrain or WaterVolume it belongs to.
    pub source: InstanceId,
    /// World Y of the surface straight above the point: at rest, or on
    /// the waves when the water's `WavePhysics` is on.
    pub surface: f32,
    /// How far under the surface the point is, in units (0 or more).
    pub depth: f32,
    pub physics: WaterPhysics,
}

/// The shape a body of water fills.
#[derive(Clone, Debug)]
enum Form {
    /// A turned box, full to its top.
    Volume(TurnedBox),
    /// A Terrain's flood (to `flood`, if on) and painted water.
    Terrain {
        data: Arc<TerrainData>,
        placement: Footprint,
        flood: Option<f32>,
        /// Its bodies of water's sizes, when it has waves and some of their
        /// settings follow them (`sizes`), as the renderer fits them.
        shapes: Option<(sizes::Follows, Arc<sizes::WaterShapes>)>,
    },
}

/// One body of water in the world.
#[derive(Clone, Debug)]
pub struct WaterBody {
    pub source: InstanceId,
    pub priority: f64,
    pub physics: WaterPhysics,
    /// The world box it lies in (lowest and highest corners): a point
    /// outside isn't in it.
    pub min: Vector3,
    pub max: Vector3,
    /// Its waves, when they move what floats (`WavePhysics` on and some
    /// `WaveHeight`).
    pub waves: Option<WaveLook>,
    /// A WaterVolume's ground under it ([`ground`]), where its waves calm
    /// at the shore, as the renderer draws them. Only a [`WaterCache`]
    /// bakes it: without, a volume's water is deep everywhere.
    pub ground: Option<Arc<GroundMap>>,
    form: Form,
}

impl WaterBody {
    /// World Y of its surface straight above `point` at `time` seconds on
    /// the game's clock, if `point` is in it: at rest, or with its waves.
    fn surface_over(&self, point: Vector3, time: f32) -> Option<f32> {
        if !inside_bounds(self.min, self.max, point) {
            return None;
        }
        let Some(look) = self.waves else {
            return self.rest_over(point);
        };
        // The surface at rest over a point as far below as a crest can
        // reach, so a point above the rest but under a crest is found (or
        // over the point itself, near a volume's floor).
        let lowered = Vector3::new(
            point.x,
            (point.y - look.reach()).max(self.min.y + 1e-3),
            point.z,
        );
        let rest = self.rest_over(lowered).or_else(|| self.rest_over(point))?;
        let look = self.sized(look, point, rest);
        let (cell, depth) = self.drawn_at(point.x, point.z, rest);
        let surface = rest + look.height_over_depth(point.x, point.z, time, cell, depth);
        (point.y <= surface).then_some(surface)
    }

    /// `look` fitted to the size of the body of a terrain's water resting
    /// at `rest` over `point` (`sizes`), as the renderer draws it.
    fn sized(&self, look: WaveLook, point: Vector3, rest: f32) -> WaveLook {
        let Form::Terrain {
            data,
            placement,
            shapes: Some((follows, shapes)),
            ..
        } = &self.form
        else {
            return look;
        };
        let Some((gx, gz)) = placement.to_grid(data, point.x, point.z) else {
            return look;
        };
        let (size_x, size_z) = data.size();
        let (chunks_x, chunks_z) = data.chunk_counts();
        let chunk = (
            (gx as usize / crate::terrain::CHUNK_CELLS).min(chunks_x.saturating_sub(1)),
            (gz as usize / crate::terrain::CHUNK_CELLS).min(chunks_z.saturating_sub(1)),
        );
        // Painted water where the surface is its cell's level, else the
        // flood.
        let cell = (
            (gx.floor() as usize).min(size_x.saturating_sub(2)),
            (gz.floor() as usize).min(size_z.saturating_sub(2)),
        );
        let painted = data
            .water_at(cell.0, cell.1)
            .is_some_and(|level| (placement.world_y(level) - rest).abs() < 1e-4);
        let shape = if painted {
            shapes.painted(chunk)
        } else {
            shapes.flood(chunk)
        };
        let Some(shape) = shape else {
            return look;
        };
        let waves = shape.waves(
            *follows,
            sizes::SizedWaves {
                height: look.height,
                length: look.length,
                direction: look.direction,
                current: [0.0, 0.0],
            },
        );
        WaveLook {
            height: waves.height,
            length: waves.length,
            direction: waves.direction,
            ..look
        }
    }

    /// The drawn water grid's spacing over world (`x`, `z`), and how deep
    /// the water resting at `rest` is there (for the shore's calm).
    fn drawn_at(&self, x: f32, z: f32, rest: f32) -> (f32, f32) {
        match &self.form {
            // What's under a volume's water is its ground map's (deep
            // where it found nothing). A big volume is drawn in tiles
            // finest near the camera, and floats ride the waves those show.
            Form::Volume(volume) => (
                self.waves.map_or(volume.cell(), |look| {
                    waves::drawn_cell(volume.cell(), look.length)
                }),
                self.ground
                    .as_ref()
                    .and_then(|ground| ground.depth_at(x, z))
                    .unwrap_or(f32::INFINITY),
            ),
            Form::Terrain {
                data, placement, ..
            } => placement.drawn_at(data, x, z, rest),
        }
    }

    /// World Y of its surface at rest above `point`, if `point` is in it.
    fn rest_over(&self, point: Vector3) -> Option<f32> {
        match &self.form {
            Form::Volume(volume) => volume.surface_over(point),
            Form::Terrain {
                data,
                placement,
                flood,
                ..
            } => placement.surface_over(data, *flood, point),
        }
    }
}

fn inside_bounds(min: Vector3, max: Vector3, point: Vector3) -> bool {
    point.x >= min.x
        && point.x <= max.x
        && point.y >= min.y
        && point.y <= max.y
        && point.z >= min.z
        && point.z <= max.z
}

/// The world's water, read once.
#[derive(Clone, Debug, Default)]
pub struct WaterBodies {
    /// Lowest `Priority` first, equal ones in Explorer order (Terrains
    /// before WaterVolumes).
    pub bodies: Vec<WaterBody>,
    /// Seconds on the game's clock the waves are at ([`World::game_clock`]).
    pub time: f32,
}

impl WaterBodies {
    /// Every Terrain with water (flooded or painted) and every enabled
    /// WaterVolume in the Workspace (not those kept inside a union).
    pub fn of(world: &World) -> Self {
        let mut bodies = Vec::new();
        let found = world.all_below(world.workspace(), |class| {
            matches!(class, ClassName::Terrain | ClassName::WaterVolume)
        });
        for id in found {
            if crate::csg::out_of_world(world, id) {
                continue;
            }
            let Some(instance) = world.get(id) else {
                continue;
            };
            let body = match instance.class() {
                ClassName::Terrain => terrain_body(world, id, instance),
                _ => volume_body(id, instance),
            };
            bodies.extend(body);
        }
        // A stable sort, so equal priorities keep Explorer order.
        bodies.sort_by(|a, b| a.priority.total_cmp(&b.priority));
        WaterBodies {
            bodies,
            time: world.game_clock() as f32,
        }
    }

    /// Whether the world has any water.
    pub fn is_empty(&self) -> bool {
        self.bodies.is_empty()
    }

    /// The water `point` is under, if any: of overlapping waters, the one
    /// with the higher `Priority`, then the higher surface. Water with
    /// `WavePhysics` on has its waves at [`time`](Self::time).
    pub fn at(&self, point: Vector3) -> Option<WaterSample> {
        let mut best: Option<(f64, &WaterBody, f32)> = None;
        for body in &self.bodies {
            let Some(surface) = body.surface_over(point, self.time) else {
                continue;
            };
            let better = match best {
                None => true,
                Some((priority, _, best_surface)) => {
                    body.priority > priority
                        || (body.priority == priority && surface > best_surface)
                }
            };
            if better {
                best = Some((body.priority, body, surface));
            }
        }
        best.map(|(_, body, surface)| WaterSample {
            source: body.source,
            surface,
            depth: (surface - point.y).max(0.0),
            physics: body.physics,
        })
    }
}

/// The world's water, read again only when it may have changed: a
/// Terrain or WaterVolume came or went, or one of them (or a Terrain's
/// data) changed. Physics keeps one, so a world with no water edits pays
/// one look at a short list a frame, not a walk of the Workspace.
#[derive(Debug, Default)]
pub struct WaterCache {
    bodies: WaterBodies,
    /// What `bodies` was read from: the World's identity and Workspace
    /// structure version, and each Terrain's and WaterVolume's revision
    /// (and its terrain data's), with or without water.
    read_from: Option<(u64, u64)>,
    tracked: Vec<(InstanceId, u64, u64)>,
    /// The WaterVolumes' ground maps, attached to `bodies`.
    ground: GroundCache,
}

impl WaterCache {
    /// The world's water now. `true` with it when it was read again
    /// because a Terrain or WaterVolume changed, came or went (or the world
    /// is another), so the water may have changed since the last call.
    /// Other changes to the Workspace only cost a look through it.
    pub fn update(&mut self, world: &World) -> (&WaterBodies, bool) {
        let read = self.read_bodies(world);
        let ground = self.ground.update(world);
        if read || ground {
            for body in &mut self.bodies.bodies {
                if matches!(body.form, Form::Volume(_)) {
                    body.ground = self.ground.map(body.source).cloned();
                }
            }
        }
        (&self.bodies, read || ground)
    }

    /// Reads the water again if it may have changed; `true` if it did.
    fn read_bodies(&mut self, world: &World) -> bool {
        let key = (
            world.identity(),
            world.structure_version_of(world.workspace()),
        );
        let same = self.read_from == Some(key)
            && self
                .tracked
                .iter()
                .all(|&(id, revision, data)| tracked_state(world, id) == Some((revision, data)));
        self.bodies.time = world.game_clock() as f32;
        if same {
            return false;
        }
        let identity_changed = self.read_from.map(|(identity, _)| identity) != Some(key.0);
        self.read_from = Some(key);
        let tracked: Vec<(InstanceId, u64, u64)> = world
            .all_below(world.workspace(), |class| {
                matches!(class, ClassName::Terrain | ClassName::WaterVolume)
            })
            .into_iter()
            .filter_map(|id| tracked_state(world, id).map(|(r, d)| (id, r, d)))
            .collect();
        // Something else was added or removed: the water is as it was.
        if tracked == self.tracked && !identity_changed {
            return false;
        }
        self.tracked = tracked;
        self.bodies = WaterBodies::of(world);
        true
    }

    /// Moves the waves to `seconds` on the game's clock, for a step
    /// within a frame.
    pub fn set_time(&mut self, seconds: f64) {
        self.bodies.time = seconds as f32;
    }

    /// The water as last read.
    pub fn bodies(&self) -> &WaterBodies {
        &self.bodies
    }
}

/// An Instance's revision, and its terrain data's (0 for none).
fn tracked_state(world: &World, id: InstanceId) -> Option<(u64, u64)> {
    let instance = world.get(id)?;
    let data = world.terrain(id).map_or(0, |data| data.revision());
    Some((instance.revision(), data))
}

/// The water at `point` (see [`WaterBodies::at`]). Reads the world's water
/// each call: to ask about many points, read [`WaterBodies::of`] once.
pub fn water_at(world: &World, point: Vector3) -> Option<WaterSample> {
    WaterBodies::of(world).at(point)
}

/// The waves of water whose `WavePhysics` is on, if it has any.
fn waves_of(instance: &Instance, physics: &WaterPhysics) -> Option<WaveLook> {
    physics
        .waves
        .then(|| WaveLook::of(instance))
        .filter(|look| look.height > 1e-6 || look.swell_height > 1e-6)
}

fn priority_of(instance: &Instance) -> f64 {
    instance
        .property("Priority")
        .and_then(Value::as_number)
        .filter(|n| !n.is_nan())
        .unwrap_or(0.0)
}

/// An enabled WaterVolume's turned box, if its size and place are usable.
fn volume_box(volume: &Instance) -> Option<TurnedBox> {
    if volume.property("Enabled") == Some(&Value::Bool(false)) {
        return None;
    }
    let vector = |name: &str| volume.property(name).and_then(Value::as_vector3);
    let (center, size) = (vector("Position")?, vector("Size")?);
    let half = Vector3::new(size.x.abs() * 0.5, size.y.abs() * 0.5, size.z.abs() * 0.5);
    let turned = TurnedBox::new(
        center,
        vector("Orientation").unwrap_or(Vector3::new(0.0, 0.0, 0.0)),
        half,
    );
    turned.is_usable().then_some(turned)
}

fn volume_body(id: InstanceId, volume: &Instance) -> Option<WaterBody> {
    let turned = volume_box(volume)?;
    let (min, mut max) = turned.bounds();
    let physics = WaterPhysics::of(volume);
    let waves = waves_of(volume, &physics);
    max.y += waves.map_or(0.0, |look| look.reach());
    Some(WaterBody {
        source: id,
        priority: priority_of(volume),
        physics,
        min,
        max,
        waves,
        ground: None,
        form: Form::Volume(turned),
    })
}

fn terrain_body(world: &World, id: InstanceId, terrain: &Instance) -> Option<WaterBody> {
    let data = world.terrain(id)?.clone();
    let placement = Footprint::of(terrain)?;
    let flood = (terrain.property("Water").and_then(Value::as_bool) == Some(true)).then(|| {
        terrain
            .property("WaterLevel")
            .and_then(Value::as_number)
            .map(|n| n as f32)
            .filter(|n| n.is_finite())
            .unwrap_or(0.0)
    });
    let painted_top = data
        .water()
        .iter()
        .copied()
        .filter(|&level| level != crate::NO_WATER)
        .fold(None, |top: Option<f32>, level| {
            Some(top.map_or(level, |top| top.max(level)))
        })
        .map(|level| placement.world_y(level));
    let top = match (flood, painted_top) {
        (None, None) => return None,
        (Some(a), Some(b)) => a.max(b),
        (Some(a), None) | (None, Some(a)) => a,
    };
    let (min_x, max_x) = placement.span_x();
    let (min_z, max_z) = placement.span_z();
    let physics = WaterPhysics::of(terrain);
    let waves = waves_of(terrain, &physics);
    // Floats ride the waves as they're drawn: fitted to each body's size.
    let follows = sizes::Follows::of(terrain);
    let shapes = (waves.is_some() && follows.any()).then(|| {
        let (size_x, _) = data.size();
        let cell = placement.size.x / (size_x - 1) as f32;
        let found = sizes::shapes(&data, flood, |h| placement.world_y(h), cell);
        (follows, Arc::new(found))
    });
    Some(WaterBody {
        source: id,
        priority: 0.0,
        physics,
        // Under the ground counts too (a hole's water has no floor).
        min: Vector3::new(min_x, f32::NEG_INFINITY, min_z),
        max: Vector3::new(max_x, top + waves.map_or(0.0, |look| look.reach()), max_z),
        waves,
        ground: None,
        form: Form::Terrain {
            data,
            placement,
            flood,
            shapes,
        },
    })
}

/// A Terrain's footprint in the world: `Position` is the middle of its
/// footprint at the bottom of its height range, `Size` the footprint and
/// that range (`terrain::Placement`, which `core` can't use).
#[derive(Clone, Copy, Debug)]
struct Footprint {
    position: Vector3,
    size: Vector3,
}

impl Footprint {
    fn of(terrain: &Instance) -> Option<Footprint> {
        let vector = |name| terrain.property(name).and_then(Value::as_vector3);
        let (position, size) = (vector("Position")?, vector("Size")?);
        let finite = |v: Vector3| v.x.is_finite() && v.y.is_finite() && v.z.is_finite();
        let usable =
            finite(position) && finite(size) && size.x > 0.0 && size.y > 0.0 && size.z > 0.0;
        usable.then_some(Footprint { position, size })
    }

    fn span_x(&self) -> (f32, f32) {
        let half = self.size.x * 0.5;
        (self.position.x - half, self.position.x + half)
    }

    fn span_z(&self) -> (f32, f32) {
        let half = self.size.z * 0.5;
        (self.position.z - half, self.position.z + half)
    }

    /// A height from 0 to 1 as the world's Y.
    fn world_y(&self, height: f32) -> f32 {
        self.position.y + height * self.size.y
    }

    /// World X and Z as sample coordinates, if over the terrain.
    fn to_grid(self, data: &TerrainData, x: f32, z: f32) -> Option<(f32, f32)> {
        let (size_x, size_z) = data.size();
        let cell_x = self.size.x / (size_x - 1) as f32;
        let cell_z = self.size.z / (size_z - 1) as f32;
        let gx = (x - self.position.x + self.size.x * 0.5) / cell_x;
        let gz = (z - self.position.z + self.size.z * 0.5) / cell_z;
        let inside =
            gx >= 0.0 && gz >= 0.0 && gx <= (size_x - 1) as f32 && gz <= (size_z - 1) as f32;
        inside.then_some((gx, gz))
    }

    /// The water's surface (world Y) over `point`, if `point` is under the
    /// flood or a painted cell's water: the higher of the two where both
    /// are. Ground above the water there keeps it dry, as it's drawn.
    fn surface_over(&self, data: &TerrainData, flood: Option<f32>, point: Vector3) -> Option<f32> {
        let (gx, gz) = self.to_grid(data, point.x, point.z)?;
        // A hole has no ground: water there goes down for ever.
        let ground = (!data.hole_at(gx, gz)).then(|| self.world_y(data.height_at(gx, gz)));
        let below = |level: f32| ground.is_none_or(|ground| ground < level);
        let flooded = flood.filter(|&level| below(level));
        let (size_x, size_z) = data.size();
        let cell = (
            (gx.floor() as usize).min(size_x.saturating_sub(2)),
            (gz.floor() as usize).min(size_z.saturating_sub(2)),
        );
        let painted = data
            .water_at(cell.0, cell.1)
            .map(|level| self.world_y(level))
            .filter(|&level| below(level));
        let surface = match (flooded, painted) {
            (Some(a), Some(b)) => a.max(b),
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => return None,
        };
        (point.y <= surface).then_some(surface)
    }

    /// The drawn water's grid spacing over world (`x`, `z`), as `scene`
    /// draws it a chunk at a time (`terrain_water::chunk_footprint`), and
    /// how deep water resting at `rest` is there (a hole's is deep).
    fn drawn_at(&self, data: &TerrainData, x: f32, z: f32, rest: f32) -> (f32, f32) {
        let Some((gx, gz)) = self.to_grid(data, x, z) else {
            return (0.0, f32::INFINITY);
        };
        let (size_x, size_z) = data.size();
        let (chunks_x, chunks_z) = data.chunk_counts();
        let cx = (gx as usize / crate::terrain::CHUNK_CELLS).min(chunks_x.saturating_sub(1));
        let cz = (gz as usize / crate::terrain::CHUNK_CELLS).min(chunks_z.saturating_sub(1));
        let rect = data.chunk_rect(cx, cz);
        let x1 = (rect.x1 - 1).max(rect.x0 + 1);
        let z1 = (rect.z1 - 1).max(rect.z0 + 1);
        let width = (x1 - rect.x0) as f32 * self.size.x / (size_x - 1) as f32;
        let depth = (z1 - rect.z0) as f32 * self.size.z / (size_z - 1) as f32;
        let cell = width.max(depth) / waves::WATER_GRID;
        let water = if data.hole_at(gx, gz) {
            f32::INFINITY
        } else {
            rest - self.world_y(data.height_at(gx, gz))
        };
        (cell, water)
    }
}

/// A WaterVolume's water at rest, for what lies against it from outside
/// the water's own code: a terrain's wet shore (`terrain::shore`).
#[derive(Clone, Copy, Debug)]
pub struct StillVolume {
    turned: TurnedBox,
}

impl StillVolume {
    /// An enabled WaterVolume's box, `None` for one turned off or with no
    /// usable size or place.
    pub fn of(volume: &Instance) -> Option<Self> {
        volume_box(volume).map(|turned| StillVolume { turned })
    }

    /// The lowest and highest corners of the world box it lies in.
    pub fn bounds(&self) -> (Vector3, Vector3) {
        self.turned.bounds()
    }

    /// World Y of its water's surface at rest straight above `point`, if
    /// `point` is in its box.
    pub fn surface_over(&self, point: Vector3) -> Option<f32> {
        self.turned.surface_over(point)
    }
}

/// A box turned by `Orientation` (degrees, about Y, then X, then Z, as
/// parts are), full of water to its top.
#[derive(Clone, Copy, Debug)]
struct TurnedBox {
    center: Vector3,
    /// The turn's sines and cosines, Y, X and Z.
    turn: [(f32, f32); 3],
    half: Vector3,
}

impl TurnedBox {
    fn new(center: Vector3, orientation: Vector3, half: Vector3) -> Self {
        let turn = [orientation.y, orientation.x, orientation.z].map(|d| d.to_radians().sin_cos());
        TurnedBox { center, turn, half }
    }

    fn is_usable(&self) -> bool {
        let finite = |v: Vector3| v.x.is_finite() && v.y.is_finite() && v.z.is_finite();
        finite(self.center)
            && finite(self.half)
            && self
                .turn
                .iter()
                .all(|(s, c)| s.is_finite() && c.is_finite())
            && self.half.x > 0.0
            && self.half.y > 0.0
            && self.half.z > 0.0
    }

    /// A direction in the box's own space (the turn undone: Z, X, then Y
    /// the other way round, as `Ry * Rx * Rz` is undone).
    fn to_local(self, v: Vector3) -> Vector3 {
        let [(sy, cy), (sx, cx), (sz, cz)] = self.turn;
        // Undo Y: turn by -ay.
        let (x, z) = (cy * v.x - sy * v.z, sy * v.x + cy * v.z);
        // Undo X: turn by -ax.
        let (y, z) = (cx * v.y + sx * z, -sx * v.y + cx * z);
        // Undo Z: turn by -az.
        let (x, y) = (cz * x + sz * y, -sz * x + cz * y);
        Vector3::new(x, y, z)
    }

    /// A direction in the box's space as the world's.
    fn to_world(self, v: Vector3) -> Vector3 {
        let [(sy, cy), (sx, cx), (sz, cz)] = self.turn;
        let (x, y) = (cz * v.x - sz * v.y, sz * v.x + cz * v.y);
        let (y, z) = (cx * y - sx * v.z, sx * y + cx * v.z);
        let (x, z) = (cy * x + sy * z, -sy * x + cy * z);
        Vector3::new(x, y, z)
    }

    fn bounds(&self) -> (Vector3, Vector3) {
        let axes = [
            self.to_world(Vector3::new(self.half.x, 0.0, 0.0)),
            self.to_world(Vector3::new(0.0, self.half.y, 0.0)),
            self.to_world(Vector3::new(0.0, 0.0, self.half.z)),
        ];
        let reach = |pick: fn(Vector3) -> f32| axes.iter().map(|&a| pick(a).abs()).sum::<f32>();
        let (rx, ry, rz) = (reach(|v| v.x), reach(|v| v.y), reach(|v| v.z));
        let c = self.center;
        (
            Vector3::new(c.x - rx, c.y - ry, c.z - rz),
            Vector3::new(c.x + rx, c.y + ry, c.z + rz),
        )
    }

    /// The drawn water grid's spacing: the box's top is drawn on it
    /// stretched to its width and depth (`scene`'s `volume_item`).
    fn cell(&self) -> f32 {
        2.0 * self.half.x.max(self.half.z) / waves::WATER_GRID
    }

    /// If `point` is in the box, the world Y where a line straight up from
    /// it leaves the box: the surface above it.
    fn surface_over(&self, point: Vector3) -> Option<f32> {
        let offset = Vector3::new(
            point.x - self.center.x,
            point.y - self.center.y,
            point.z - self.center.z,
        );
        let local = self.to_local(offset);
        let half = [self.half.x, self.half.y, self.half.z];
        let at = [local.x, local.y, local.z];
        // At the faces counts as in.
        const SLACK: f32 = 1e-4;
        if (0..3).any(|i| at[i].abs() > half[i] + SLACK) {
            return None;
        }
        let up = self.to_local(Vector3::new(0.0, 1.0, 0.0));
        let up = [up.x, up.y, up.z];
        // How far up until the line crosses the first face it heads for.
        let mut rise = f32::INFINITY;
        for i in 0..3 {
            if up[i] > 1e-6 {
                rise = rise.min((half[i] - at[i]) / up[i]);
            } else if up[i] < -1e-6 {
                rise = rise.min((-half[i] - at[i]) / up[i]);
            }
        }
        rise.is_finite().then(|| point.y + rise.max(0.0))
    }
}

#[cfg(test)]
#[path = "water_tests.rs"]
mod tests;
