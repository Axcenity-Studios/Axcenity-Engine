//! Axcenity physics: simulates the Parts in the Workspace with `rapier3d`.
//!
//! Anchored parts are fixed colliders, and unanchored parts are dynamic
//! bodies. [`Physics::step`] runs at a fixed 60 steps a second whatever the
//! frame rate, and writes each moved part's `Position` and `Orientation` back
//! into the [`World`].
//!
//! MeshParts collide as the convex hull of their model, which comes from
//! the [`Assets`] given to [`Physics::with_assets`]. Terrains collide as
//! their heightfield, rebuilt only when the terrain changes. Painted
//! foliage marked to collide is extra solid colliders on that terrain.
//!
//! Physics never gets told about changes. Instead, before stepping it checks
//! every Part's revision against the one physics last saw or wrote. Only a
//! part something else changed is read and compared, so a script that moves,
//! anchors, resizes or deletes a part is noticed on the next frame, and
//! bodies physics moves itself aren't read again.
//!
//! After each step it also notes which parts started touching, for the
//! `Touched` event, and which stopped, for `TouchEnded`. The host collects
//! them with [`Physics::take_touches`] and [`Physics::take_touch_ends`].
//! Parts with `CanTouch` off touch nothing.
//!
//! Each part is in a collision group (its `CollisionGroup`, see
//! [`axcenity_core::CollisionGroups`]); parts in two groups set not to
//! collide pass through each other and never touch.
//!
//! The Workspace's `GlobalWind` pushes unanchored parts that have
//! `WindAffected` on: before each step, each gets a drag force toward the
//! wind's speed, larger for parts with bigger faces (see [`WIND_DRAG`]).
//!
//! Each part weighs, grips and bounces by its `CustomPhysicalProperties`,
//! or its Material's (see [`axcenity_core::Material::physical`]). The
//! Workspace's `Gravity` pulls everything down. Physics writes each moving
//! part's `AssemblyLinearVelocity` and `AssemblyAngularVelocity` back, and
//! a script that sets them throws the part; [`Mass`] tells scripts how much
//! an impulse changes them.
//!
//! Parts held together by enabled WeldConstraints are one assembly: one
//! rapier body with a collider per part (see [`assembly`]). An anchored part
//! anchors its whole assembly.
//!
//! Hinge, ball socket, prismatic, cylindrical, spring, rope and rod
//! constraints join two parts' bodies with a rapier joint (see [`joints`]),
//! as do welds that can break. One held past its `BreakForce` or
//! `BreakTorque` turns off; the host collects it with
//! [`Physics::take_broken`] and fires `Broken`.
//! LinearVelocity, AngularVelocity, VectorForce, Torque, AlignPosition and
//! AlignOrientation push or turn a part's body every step (see `movers`).
//! A VehicleSeat drives the body it's welded into on its VehicleWheels
//! (see `vehicles`).
//!
//! [`cast_ray`], [`raycast`], [`shapecast`], the overlap queries and
//! [`debug_colliders`] read the world the same way the simulation does,
//! without stepping it or writing back.

mod api;
pub mod assembly;
mod balance;
mod ball_tree;
mod blast;
mod blend;
mod buoyancy;
mod carry;
mod cloths;
mod debug;
mod drag;
mod faces;
mod fracture;
mod gears;
mod held;
mod hulls;
pub mod joints;
mod load;
mod mass;
mod material;
mod memory;
mod movers;
mod overlaps;
mod owners;
mod ploughs;
mod progressive;
mod query;
mod rest;
mod riders;
mod ropes;
mod shapes;
mod shelter;
mod sync;
#[cfg(feature = "parallel")]
pub mod threads;
mod vehicles;

pub use api::{GRAVITY, STEP_SECONDS, SyncStats, WIND_DRAG, gravity};
pub use blend::{Blend, interpolates};
pub use debug::{
    DebugBody, DebugContact, DebugFloat, DebugView, MAX_DEBUG_CONTACTS, MAX_DEBUG_FLOATS,
};
pub use faces::{FaceHit, raycast_faces};
pub use fracture::{
    BROKE_FROM_COLOR, BROKE_FROM_MATERIAL, FractureConnections, fracture_connections,
};
pub use hulls::{ConvexMesh, MAX_PIECES, convex_hull_mesh, convex_pieces};
pub use mass::Mass;
pub use overlaps::{Overlap, overlaps};
pub use query::{
    CastShape, ColliderOutline, Column, PastPose, QueryParams, RayHit, Solid, cast_ray,
    cast_ray_excluding, debug_colliders, inside_solids, part_solids, parts_in_box, parts_in_part,
    parts_in_radius, raycast, raycast_rewound, shapecast, solids, surface_hits,
};
pub use shapes::{precise_pieces, prepare_precise, triangle_mesh};

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use axcenity_assets::Assets;
use axcenity_core::tool::Carried;
use axcenity_core::{
    ClassName, Instance, InstanceId, Material, PhysicalProperties, Value, Vector3, World,
};
use rapier3d::glamx::{EulerRot, Quat, Vec3};
use rapier3d::math::Pose;
use rapier3d::pipeline::PhysicsWorld;
use rapier3d::prelude::{
    Collider, ColliderHandle, Group, InteractionGroups, InteractionTestMode, RigidBody,
    RigidBodyHandle, RigidBodyType,
};
use shapes::{Fidelity, Form};

/// How far, in units, two touching colliders may move against each other
/// before rapier works out their contact points again instead of keeping
/// last step's (rapier's default is 0.05). Kept points carry their impulses
/// over, so stacks settle: at 0.05 a 2x2x2 block on a stack of five fell in
/// 4 of 6 slightly different builds, at 0.1 in none, at no measured cost
/// (docs/benchmarks.md, "Physics step, part 3"). At 0.2 parts landing on
/// edited terrain missed the edit.
const CONTACT_RECYCLE_DISTANCE: f32 = 0.1;

/// The most steps one frame may run. The player already caps a frame at
/// 0.1 s (6 steps), so this only matters if a host passes a huge time: the
/// rest is dropped rather than freezing the game while physics catches up.
const MAX_STEPS_PER_FRAME: u32 = 10;

/// A frame that is this close to a whole number of steps counts as reaching
/// it, so rounding in summed frame times (1/144 + 1/144 + …) never costs a step.
const STEP_TOLERANCE: f64 = 1e-6;

/// How many steps in a row two parts must be apart before touching again
/// counts as a new touch. Parts resting on each other can lose and regain
/// contact for a single step; this stops that from firing `Touched` again,
/// while a real bounce (apart for many steps) still does.
const SEPARATE_STEPS: u32 = 3;

/// Owns the rapier simulation and remembers which body belongs to which Part.
pub struct Physics {
    rapier: PhysicsWorld,
    /// The threads rapier's step runs on (see [`threads`]).
    #[cfg(feature = "parallel")]
    pool: Option<threads::Pool>,
    /// A `BTreeMap` (sorted) rather than a `HashMap` so bodies are always
    /// visited in the same order, which keeps the simulation repeatable.
    parts: BTreeMap<InstanceId, Body>,
    /// Time passed that hasn't been simulated yet, always less than one step
    /// after [`step`](Self::step).
    unsimulated_seconds: f64,
    /// Which part each collider belongs to, to name the parts in a contact.
    owners: owners::Owners,
    /// Pairs of parts that count as touching (smaller ID first), with how
    /// many steps in a row they've been apart (see [`SEPARATE_STEPS`]).
    /// Sorted by pair, so `find_touches` merges it with a step's contacts.
    touching: Vec<((InstanceId, InstanceId), u32)>,
    /// False until the first step has run. Contacts found in that step were
    /// there when the game started, so they aren't reported (decided in Phase 7).
    started: bool,
    /// Pairs that started touching since the last
    /// [`take_touches`](Self::take_touches).
    touches: Vec<(InstanceId, InstanceId)>,
    /// The bodies given a force or torque for the last step (by the wind
    /// or movers), which the next step resets.
    pushed: Vec<RigidBodyHandle>,
    /// How much of the wind reaches each wind-affected body past what
    /// stands upwind of it (climate stage 4).
    shelter: shelter::Shelter,
    /// Pairs that stopped touching since the last
    /// [`take_touch_ends`](Self::take_touch_ends).
    touch_ends: Vec<(InstanceId, InstanceId)>,
    /// Where MeshParts' models come from.
    assets: Assets,
    /// The joint of each enabled constraint between two bodies.
    joints: BTreeMap<InstanceId, joints::Joint>,
    /// The soft body of each enabled Rope (AP6, see [`ropes`]).
    ropes: BTreeMap<InstanceId, ropes::Rope>,
    cloths: BTreeMap<InstanceId, cloths::Cloth>,
    /// Each rope with the bodies at its ends, which it doesn't collide with.
    rope_ends: ropes::EndBodies,
    /// Jointed bodies that collide only away from their joint.
    apart: joints::Apart,
    /// The enabled gears, read again every frame, and where each one's
    /// joints have got to since it started.
    gears: Vec<gears::Gear>,
    gear_tracks: BTreeMap<InstanceId, gears::Track>,
    /// The enabled movers, read again every frame.
    movers: Vec<movers::Mover>,
    /// What each velocity and align mover learned about contacts and joints.
    learned: BTreeMap<InstanceId, movers::Learned>,
    /// The world's water (AP1), read again only when it changes, and each
    /// collider's points that float in it.
    water: axcenity_core::water::WaterCache,
    floats: buoyancy::Floats,
    /// The cars, read again every frame, and how far each wheel has rolled.
    vehicles: Vec<vehicles::Vehicle>,
    rolling: BTreeMap<InstanceId, vehicles::Rolling>,
    /// Where each VehicleSeat's `SteeringWheel` sits on its car, and each
    /// part a Mechanism moves on a car sits on its moved pivot, as first
    /// seen there (they're moved from that place). Not saved.
    steering_homes: BTreeMap<InstanceId, Pose>,
    /// Each VehicleSeat's gearbox, by seat.
    engines: BTreeMap<InstanceId, vehicles::Engine>,
    /// The bodies of the Ragdolls that are on, at the last sync.
    ragdoll_bodies: HashSet<InstanceId>,
    /// Constraints that broke since the last
    /// [`take_broken`](Self::take_broken).
    broken: Vec<InstanceId>,
    /// Parts with a generated Fracture, at the last sync.
    breakables: BTreeMap<InstanceId, fracture::Breakable>,
    /// The pieces of each shatter, until their `DebrisLifetime` is up.
    debris: Vec<fracture::Debris>,
    /// Each fresh piece of a shatter, the breakable parts the part it
    /// broke from touched (or stood a few millimetres into), and how many
    /// seconds more their contact breaks nothing
    /// ([`add_debris`](Self::add_debris)).
    made_touching: HashMap<InstanceId, (Vec<InstanceId>, f64)>,
    /// Progressive Fractures hit at least once (AP3b), by Fracture.
    progressive: BTreeMap<InstanceId, progressive::Progressive>,
    /// Blasts whose breaking isn't over (pieces still wait for the
    /// release budget): what rested on what they broke is looked under
    /// again as those pieces go ([`blast::Watch`]).
    blast_watches: Vec<blast::Watch>,
    /// Fractures' pieces files, read when they first sync (AP3c).
    piece_files: fracture::PieceFiles,
    /// Fractures with a `LoadStrength` (destruction D1), by Fracture, and
    /// the parts whose pushes load them: by part, its Fracture and its
    /// piece (`None` for the whole part, not yet broken).
    carriers: BTreeMap<InstanceId, load::Carrier>,
    load_targets: HashMap<InstanceId, (InstanceId, Option<usize>)>,
    /// What each parked car's wheels last pressed on, by seat.
    parked: BTreeMap<InstanceId, Vec<vehicles::GroundLoad>>,
    /// Fractures that shattered since the last
    /// [`take_shattered`](Self::take_shattered).
    shattered: Vec<InstanceId>,
    /// Parts held still as if anchored, whatever their `Anchored` says:
    /// another device moves them (Phase 66, network ownership).
    held: BTreeSet<InstanceId>,
    /// While streaming (Phase 80): the points parts stay awake near, and
    /// how near.
    far_sleep: Option<(Vec<Vector3>, f32)>,
    /// Where awake bodies last moved, so one rocking in place still sleeps.
    rest: rest::Rest,
    /// Bodies put to sleep for being far, to wake when they come near.
    far_asleep: HashSet<RigidBodyHandle>,
    /// Bodies the write-back looks at besides the awake ones: those the
    /// last sync built or changed, and those awake at the last write-back
    /// (which may have fallen asleep since, or stopped being dynamic).
    unwritten: HashSet<RigidBodyHandle>,
    /// What the last sync was made from; `None` before the first.
    synced: Option<sync::Synced>,
    /// `assets`' generation at the last sync: a model that changes is the
    /// only way a MeshPart changes without its Instance doing so.
    assets_generation: u64,
    /// The World (its identity) and its `revision_version` at the start of
    /// the last sync: the next one looks only at the parts revised since
    /// (performance PI-17).
    revisions_read: Option<(u64, u64)>,
    /// Tests only: look at every part as if the World couldn't say which
    /// changed, to compare with looking at only the revised ones.
    #[cfg(test)]
    look_at_every_part: bool,
    /// Time spent on buoyancy, for the AP1b bench.
    #[cfg(test)]
    buoyancy_time: std::time::Duration,
    stats: SyncStats,
    /// Where moving parts are drawn between steps (see [`blend`]).
    blending: blend::Blending,
    /// Root parts whose `RollingFriction` was above 0 when synced (see
    /// `drag`); ones that no longer are drop out lazily.
    rolling_parts: BTreeSet<InstanceId>,
    /// Characters standing on parts physics moves (AP2a).
    riders: riders::Riders,
    /// The standing Progressive parts something heavy goes through.
    ploughs: ploughs::Ploughs,
}

/// How a body moved before a step: its velocities and center of mass.
#[derive(Clone, Copy)]
struct Motion {
    velocity: Vec3,
    spin: Vec3,
    center: Vec3,
}

impl Motion {
    /// How fast the body's point `at` moves.
    fn at(self, at: Vec3) -> Vec3 {
        self.velocity + self.spin.cross(at - self.center)
    }
}

/// The most a hitter heavier than a breakable part multiplies the speed
/// its `Threshold` is checked against (see
/// `Physics::shatter_hit_parts`): 4, for one 16 or more times heavier.
const HEAVY_HIT_MOST: f32 = 4.0;
/// How many times heavier than a Progressive part what hits it must be to
/// push through it (`Physics::shatter_hit_parts`).
const HEAVY_PUSH: f32 = 4.0;
/// Seconds a shatter's pieces break none of the breakable parts the part
/// touched ([`Physics::add_debris`]): long enough to be thrown clear of
/// them (6 steps).
const MADE_TOUCHING_SECONDS: f64 = 0.1;
/// Units apart, or into each other, that the broken part and another
/// count as touching: a few millimetres.
const MADE_TOUCHING_GAP: f32 = 0.02;
/// How near a contact point's two surfaces must be to count it in a hit's
/// patch (units; negative is overlapping).
const TOUCHING: f32 = 0.05;

/// The hardest impact on a breakable part in a step.
struct Impact {
    point: Vec3,
    /// The box round every point where they touch (the hit's patch): a
    /// truck's bumper meets a rail along its width, not at one point.
    patch: (Vec3, Vec3),
    /// What hit it weighs (a body that moves; 0 for anchored).
    hitter_mass: f32,
    /// It is heavy enough to push through ([`HEAVY_PUSH`]).
    pushes: bool,
    /// How hard: the closing speed, times more for a heavy hitter.
    speed: f32,
    /// The momentum it brought: its speed times the reduced mass of the two.
    force: f32,
    /// The body that hit it, how it moved before and its mass, so it
    /// carries on.
    hitter: Option<(RigidBodyHandle, Vec3, f32)>,
    /// How the part moved before.
    velocity: Vec3,
}

/// One Part's collider on its assembly's rapier body, plus the part's
/// properties as physics last saw or wrote them. A property that differs
/// from these was changed by a script.
struct Body {
    /// Its assembly's body, which every part welded to it shares.
    body: RigidBodyHandle,
    collider: ColliderHandle,
    /// Where the part sits on the body: nowhere off for the root part, which
    /// the body is placed at.
    offset: Pose,
    /// True for its assembly's root part (see [`assembly`]).
    root: bool,
    /// Extra colliders for colliding foliage, parented to a Terrain.
    foliage: Vec<ColliderHandle>,
    seen: PartState,
    /// True if other parts share its body: a change to it rebuilds them.
    welded: bool,
    /// Its Instance's revision when `seen` was last compared with it.
    revision: u64,
    /// Its Instance's [`revision_without_motion`] when `seen` was last
    /// read whole: while it's the same, only the part's motion can have
    /// changed, so a part a script moves every frame isn't read whole.
    ///
    /// [`revision_without_motion`]: Instance::revision_without_motion
    static_revision: u64,
    /// True once its pose was written while its body slept: a body can
    /// fall asleep in any of a frame's steps, so the first write-back after
    /// that still copies where it came to rest.
    settled: bool,
}

/// The properties of a part that physics cares about.
#[derive(Clone, PartialEq)]
pub(crate) struct PartState {
    anchored: bool,
    /// False makes the collider a sensor: nothing bounces off it, but
    /// touches are still found.
    pub(crate) can_collide: bool,
    pub(crate) shape: Form,
    pub(crate) size: Vector3,
    pub(crate) position: Vector3,
    orientation: Vector3,
    /// True if the Workspace's wind pushes the part.
    wind_affected: bool,
    /// True if it adds no mass to the assembly it's welded into.
    massless: bool,
    /// Its `CustomPhysicalProperties`, or its material's.
    pub(crate) physical: PhysicalProperties,
    /// `AssemblyLinearVelocity` and `AssemblyAngularVelocity`.
    velocity: Vector3,
    spin: Vector3,
    /// Its collision group's bit, and the groups it collides with.
    pub(crate) groups: Groups,
    /// False: it touches nothing (`CanTouch`).
    can_touch: bool,
    /// False: scripts' queries pass it by (`CanQuery`).
    pub(crate) can_query: bool,
    /// True: characters' movement probes stop at it although `CanCollide`
    /// is off ([`axcenity_core::STOPS_CHARACTERS`]).
    pub(crate) stops_characters: bool,
    /// Its drag and rolling friction, which its body takes if it's the
    /// assembly's root.
    drag: drag::Drag,
}

/// A part's collision group as bits: its own, and every group it collides
/// with (see [`axcenity_core::CollisionGroups::mask`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Groups {
    member: u32,
    filter: u32,
}

impl Groups {
    /// The bits of the group `name`, which is Default if it isn't registered.
    pub(crate) fn of(world: &World, name: &str) -> Self {
        let groups = world.collision_groups();
        Self {
            member: 1 << groups.index(name),
            filter: groups.mask(name),
        }
    }

    /// True if parts in these two groups collide.
    pub(crate) fn collide(self, other: Self) -> bool {
        self.member & other.filter != 0 && other.member & self.filter != 0
    }

    pub(crate) fn interaction(self) -> InteractionGroups {
        InteractionGroups::new(
            Group::from_bits_retain(self.member),
            Group::from_bits_retain(self.filter),
            InteractionTestMode::And,
        )
    }
}

impl PartState {
    /// Reads a Part or MeshPart, or `None` for other classes. A part with a
    /// NaN or infinite Position, Orientation or Size also gives `None`, so
    /// it is left out of physics instead of breaking the simulation.
    pub(crate) fn read(world: &World, id: InstanceId, assets: &Assets) -> Option<Self> {
        let instance = world.get(id)?;
        if instance.class() == ClassName::Terrain {
            return Self::read_terrain(world, id, instance, assets);
        }
        let own = Self::read_own(instance, world, assets)?;
        own.carried(world, id)
    }

    /// What a part's own properties make it (and the collision groups and
    /// assets they name), as if nothing carried it: [`read`](Self::read)
    /// without [`carried`](Self::carried). Queries keep it per part until
    /// the part's revision changes (Shield Phase 11: reading a dozen
    /// properties by name for every part near every character's ray was 40%
    /// of a Strict host's frame at 64 players).
    pub(crate) fn read_own(instance: &Instance, world: &World, assets: &Assets) -> Option<Self> {
        let vector = |name| instance.property(name).and_then(Value::as_vector3);
        let anchored = match instance.property("Anchored") {
            Some(Value::Bool(anchored)) => *anchored,
            _ => return None,
        };
        let shape = match instance.class() {
            _ if axcenity_core::csg::uses_model(instance) => {
                let mesh_id = instance.property("MeshId").and_then(Value::as_str)?;
                let fidelity = match instance.property("CollisionFidelity") {
                    Some(Value::EnumItem(item)) => Fidelity::named(&item.item),
                    _ => Fidelity::Default,
                };
                Form::Mesh(assets.model_blocking(mesh_id), fidelity)
            }
            _ => Form::Primitive(instance.property("Shape").and_then(Value::as_part_type)?),
        };
        let can_collide = instance.property("CanCollide").and_then(Value::as_bool) != Some(false);
        let wind_affected =
            instance.property("WindAffected").and_then(Value::as_bool) == Some(true);
        let massless = instance.property("Massless").and_then(Value::as_bool) == Some(true);
        let flag = |name| instance.property(name).and_then(Value::as_bool) != Some(false);
        let group = instance
            .property("CollisionGroup")
            .and_then(Value::as_str)
            .unwrap_or(axcenity_core::DEFAULT_GROUP);
        // MeshParts have no Material, so they weigh what Plastic does.
        let material = instance
            .property("Material")
            .and_then(Value::as_material)
            .unwrap_or(Material::Plastic);
        let physical = instance
            .property("CustomPhysicalProperties")
            .and_then(Value::as_physical_properties)
            .flatten()
            .map_or_else(|| material.physical(), PhysicalProperties::clamped);
        let state = Self {
            anchored,
            can_collide,
            shape,
            size: vector("Size")?,
            position: vector("Position")?,
            orientation: vector("Orientation")?,
            wind_affected,
            massless,
            physical,
            velocity: vector("AssemblyLinearVelocity").unwrap_or_default(),
            spin: vector("AssemblyAngularVelocity").unwrap_or_default(),
            groups: Groups::of(world, group),
            can_touch: flag("CanTouch"),
            can_query: flag("CanQuery"),
            stops_characters: instance
                .attribute(axcenity_core::STOPS_CHARACTERS)
                .and_then(Value::as_bool)
                == Some(true),
            drag: drag::Drag::read(instance),
        };
        // A NaN or infinite velocity is ignored, not simulated.
        let placed = [state.size, state.position, state.orientation]
            .iter()
            .all(|v| finite(*v));
        placed.then_some(Self {
            velocity: Some(state.velocity)
                .filter(|v| finite(*v))
                .unwrap_or_default(),
            spin: Some(state.spin).filter(|v| finite(*v)).unwrap_or_default(),
            ..state
        })
    }

    /// This part's own state as where it is in the tree makes it: `None`
    /// for a Tool put away in an Inventory, which is out of the world, and
    /// for the parts kept inside a UnionOperation (Phase 50); a Tool in
    /// hand follows the hand, held still and walked through (Phase 45).
    pub(crate) fn carried(self, world: &World, id: InstanceId) -> Option<Self> {
        let carried = axcenity_core::tool::carried(world, id);
        if carried == Some(Carried::Stored) || axcenity_core::csg::in_union(world, id) {
            return None;
        }
        Some(if carried == Some(Carried::Held) {
            Self {
                anchored: true,
                can_collide: false,
                ..self
            }
        } else {
            self
        })
    }

    /// A Terrain: always anchored, never turned, colliding as its heightfield.
    fn read_terrain(
        world: &World,
        id: InstanceId,
        instance: &Instance,
        assets: &Assets,
    ) -> Option<Self> {
        let mut state = Self::read_terrain_ground(world, id, instance)?;
        if let Form::Terrain(terrain) = &mut state.shape {
            terrain.foliage_models = shapes::colliding_model_keys(&terrain.data, assets);
        }
        Some(state)
    }

    /// A Terrain's state without its colliding models' keys, which take a
    /// walk over all its foliage and only matter for noticing a change.
    pub(crate) fn read_terrain_ground(
        world: &World,
        id: InstanceId,
        instance: &Instance,
    ) -> Option<Self> {
        let vector = |name| instance.property(name).and_then(Value::as_vector3);
        let data = world.terrain(id)?.clone();
        let state = Self {
            anchored: true,
            can_collide: instance.property("CanCollide").and_then(Value::as_bool) != Some(false),
            shape: Form::Terrain(shapes::TerrainShape {
                foliage_models: Vec::new(),
                data,
            }),
            size: vector("Size")?,
            position: vector("Position")?,
            orientation: Vector3::default(),
            wind_affected: false,
            massless: false,
            physical: PhysicalProperties::CLASSIC,
            velocity: Vector3::default(),
            spin: Vector3::default(),
            groups: Groups::of(world, axcenity_core::DEFAULT_GROUP),
            can_touch: true,
            can_query: true,
            stops_characters: false,
            drag: drag::Drag::DEFAULT,
        };
        [state.size, state.position]
            .iter()
            .all(|v| finite(*v))
            .then_some(state)
    }

    /// `self`, with the part's motion ([`MOTION_PROPERTIES`]) read again
    /// from `instance`, for a part none of whose other properties changed
    /// since `self` was [`read`](Self::read). The same as reading it whole.
    ///
    /// [`MOTION_PROPERTIES`]: axcenity_core::MOTION_PROPERTIES
    pub(crate) fn moved(&self, instance: &Instance) -> Option<Self> {
        let vector = |name| instance.property(name).and_then(Value::as_vector3);
        let position = vector("Position")?;
        let orientation = vector("Orientation")?;
        if !finite(position) || !finite(orientation) {
            return None;
        }
        // A NaN or infinite velocity is ignored, as in `read`.
        let velocity = |name| vector(name).filter(|v| finite(*v)).unwrap_or_default();
        Some(Self {
            position,
            orientation,
            velocity: velocity("AssemblyLinearVelocity"),
            spin: velocity("AssemblyAngularVelocity"),
            ..self.clone()
        })
    }

    pub(crate) fn pose(&self) -> Pose {
        Pose::from_parts(
            to_vec3(self.position),
            orientation_to_quat(self.orientation),
        )
    }

    fn body_type(&self) -> RigidBodyType {
        if self.anchored {
            RigidBodyType::Fixed
        } else {
            RigidBodyType::Dynamic
        }
    }
}

impl Physics {
    /// Physics without models: MeshParts collide as their boxes. Fine for
    /// worlds without MeshParts, such as in tests.
    pub fn new() -> Self {
        Self::with_assets(Assets::default())
    }

    /// Physics whose MeshParts collide as their models from `assets`.
    pub fn with_assets(assets: Assets) -> Self {
        let mut rapier = PhysicsWorld::new();
        rapier.gravity = Vec3::new(0.0, -GRAVITY, 0.0);
        rapier.integration_parameters.dt = STEP_SECONDS as f32;
        rapier
            .integration_parameters
            .normalized_contact_recycle_distance = CONTACT_RECYCLE_DISTANCE;
        Self {
            rapier,
            #[cfg(feature = "parallel")]
            pool: threads::shared(),
            parts: BTreeMap::new(),
            unsimulated_seconds: 0.0,
            owners: owners::Owners::default(),
            touching: Vec::new(),
            started: false,
            touches: Vec::new(),
            pushed: Vec::new(),
            shelter: shelter::Shelter::default(),
            touch_ends: Vec::new(),
            assets,
            joints: BTreeMap::new(),
            ropes: BTreeMap::new(),
            cloths: BTreeMap::new(),
            rope_ends: ropes::EndBodies::default(),
            apart: joints::Apart::default(),
            gears: Vec::new(),
            gear_tracks: BTreeMap::new(),
            movers: Vec::new(),
            learned: BTreeMap::new(),
            water: Default::default(),
            floats: Default::default(),
            vehicles: Vec::new(),
            rolling: BTreeMap::new(),
            steering_homes: BTreeMap::new(),
            engines: BTreeMap::new(),
            ragdoll_bodies: HashSet::new(),
            broken: Vec::new(),
            breakables: BTreeMap::new(),
            debris: Vec::new(),
            made_touching: HashMap::new(),
            progressive: BTreeMap::new(),
            blast_watches: Vec::new(),
            piece_files: fracture::PieceFiles::default(),
            carriers: BTreeMap::new(),
            load_targets: HashMap::new(),
            parked: BTreeMap::new(),
            shattered: Vec::new(),
            held: BTreeSet::new(),
            far_sleep: None,
            rest: rest::Rest::default(),
            far_asleep: HashSet::new(),
            unwritten: HashSet::new(),
            synced: None,
            assets_generation: 0,
            revisions_read: None,
            #[cfg(test)]
            look_at_every_part: false,
            #[cfg(test)]
            buoyancy_time: std::time::Duration::ZERO,
            stats: SyncStats::default(),
            blending: blend::Blending::default(),
            rolling_parts: BTreeSet::new(),
            riders: riders::Riders::default(),
            ploughs: ploughs::Ploughs::default(),
        }
    }

    /// World streaming (Phase 80): from the next step on, unanchored parts
    /// further than `radius` units from every point of `focuses` sleep, and
    /// wake when one comes in range. Empty `focuses`: nothing is put to
    /// sleep (a server nobody is on still steps). `None` turns it off.
    pub fn set_far_sleep(&mut self, far: Option<(Vec<Vector3>, f32)>) {
        self.far_sleep = far;
        if self.far_sleep.is_none() {
            for handle in std::mem::take(&mut self.far_asleep) {
                if let Some(body) = self.rapier.bodies.get_mut(handle) {
                    body.wake_up(true);
                }
            }
        }
    }

    /// Puts far bodies to sleep and wakes those that came back in range.
    fn sleep_far_bodies(&mut self) {
        let Some((focuses, radius)) = &self.far_sleep else {
            return;
        };
        if focuses.is_empty() {
            return;
        }
        let radius_squared = radius * radius;
        // Read first: `get_mut` tells rapier the body changed.
        let mut wake = Vec::new();
        let mut far = Vec::new();
        for (handle, body) in self.rapier.bodies.iter() {
            if !body.is_dynamic() {
                continue;
            }
            let at = body.translation();
            let near = focuses.iter().any(|focus| {
                let (x, y, z) = (focus.x - at.x, focus.y - at.y, focus.z - at.z);
                x * x + y * y + z * z <= radius_squared
            });
            if near {
                if self.far_asleep.contains(&handle) {
                    wake.push(handle);
                }
            } else if !body.is_sleeping() {
                far.push(handle);
            }
        }
        for handle in wake {
            self.far_asleep.remove(&handle);
            self.rapier.wake_up(handle, true);
        }
        for handle in far {
            if let Some(body) = self.rapier.bodies.get_mut(handle) {
                body.sleep();
                self.far_asleep.insert(handle);
            }
        }
    }

    /// Holds `parts` still from the next step on, as if anchored, without
    /// changing their `Anchored`: a multiplayer device leaves to physics
    /// only the assemblies it simulates, and moves the rest as it's told.
    pub fn set_held(&mut self, parts: BTreeSet<InstanceId>) {
        self.held = parts;
    }

    /// Characters standing on parts this physics moves, for the next
    /// frame's steps (advanced physics AP2a): for each, the character's
    /// parts and the part it stands on. Their parts and that part's body
    /// make no contacts, so a lift or a boat moves under a character held
    /// still for physics instead of stalling against it; the character
    /// controller carries the character along. Hosts add
    /// `character::Controllers::riders` (and a server `net`'s riders) each
    /// frame before [`step`](Self::step), which uses them up.
    pub fn add_riders(&mut self, riders: Vec<(Vec<InstanceId>, InstanceId)>) {
        self.riders.add(riders);
    }

    /// Frame step 3: catches up with script changes, then runs as many fixed
    /// steps as fit in the time passed (0 to N), and writes positions back to
    /// `world` once after the last one. Returns how many steps ran.
    pub fn step(&mut self, world: &mut World, seconds: f64) -> u32 {
        profiling::scope!("Physics::step");
        self.stats = SyncStats::default();
        // Before syncing scripts' changes, which could make an unread list
        // of blends wrong.
        self.blending.start_frame();
        self.sync_from_world(world);
        self.riders.apply(&self.parts, &mut self.rapier.colliders);
        self.apart.refresh(&mut self.rapier, &self.joints);
        self.sleep_far_bodies();
        let wind = global_wind(world);
        let gravity = Vec3::new(0.0, -gravity(world), 0.0);
        if gravity != self.rapier.gravity {
            self.rapier.gravity = gravity;
            self.rapier.wake_up_all(true);
        }
        // Water that came, went or moved wakes the bodies in it, before and
        // after: one asleep on a lake bed may float now, one in a pool
        // drained may fall.
        let before = buoyancy::regions(self.water.bodies());
        let clock = world.game_clock();
        if let (water, true) = self.water.update(world) {
            let regions = [before, buoyancy::regions(water)].concat();
            buoyancy::wake_in(&regions, &mut self.rapier.bodies, &self.rapier.colliders);
        }
        self.floats.forget_removed(&self.rapier.colliders);

        // `max` also turns NaN into 0, so a bad time can't stop physics forever.
        self.unsimulated_seconds += seconds.max(0.0);
        let interpolating = blend::interpolates(world);
        let mut steps = 0;
        let mut wheels = BTreeMap::new();
        while self.unsimulated_seconds + STEP_TOLERANCE >= STEP_SECONDS {
            if steps == MAX_STEPS_PER_FRAME {
                self.unsimulated_seconds = 0.0;
                break;
            }
            // The frame's last step: the loop won't come round again.
            let last = steps + 1 == MAX_STEPS_PER_FRAME
                || self.unsimulated_seconds - STEP_SECONDS + STEP_TOLERANCE < STEP_SECONDS;
            if interpolating && last {
                self.remember_before_last_step(&wheels);
            }
            self.blow(wind);
            ropes::before_step(&mut self.rapier, &self.ropes, wind);
            cloths::before_step(&mut self.rapier, &self.cloths, wind);
            self.roll();
            joints::drive(&mut self.rapier, &mut self.joints);
            // After the servos and motors are set, so a driven joint leads.
            gears::apply(
                &mut self.rapier,
                &self.joints,
                &self.gears,
                &mut self.gear_tracks,
            );
            // After the wind, which `blow` adds once the forces are reset.
            movers::apply(
                &mut self.rapier.bodies,
                &self.movers,
                self.rapier.gravity,
                &mut self.learned,
            );
            self.pushed.extend(movers::bodies(&self.movers));
            // After the movers: buoyancy adds to their forces, with the
            // waves where they are at this step on the game's clock (the
            // frame's clock is where its last step ends).
            self.water
                .set_time(clock - (self.unsimulated_seconds - STEP_SECONDS).max(0.0));
            #[cfg(test)]
            let floating = web_time::Instant::now();
            self.floats.apply(
                self.water.bodies(),
                self.rapier.gravity,
                &mut self.rapier.bodies,
                &self.rapier.colliders,
                &mut self.pushed,
            );
            #[cfg(test)]
            {
                self.buoyancy_time += floating.elapsed();
            }
            vehicles::drive(
                &mut self.rapier,
                &mut self.vehicles,
                &mut self.rolling,
                &mut self.engines,
            );
            for fracture in self.progressive.values_mut() {
                fracture.new_step();
            }
            let before = self.motions_before_step();
            self.substep();
            self.rest.step(
                &self.rapier.islands,
                &mut self.rapier.bodies,
                STEP_SECONDS as f32,
            );
            self.broken.extend(joints::break_overloaded(
                world,
                &mut self.rapier,
                &mut self.joints,
            ));
            vehicles::place_wheels(&mut self.rapier.bodies, &self.vehicles, &mut wheels);
            self.find_touches();
            self.shatter_hit_parts(world, &before);
            self.carry_loads(world);
            fracture::age(world, &mut self.debris, STEP_SECONDS);
            self.step_progressive(world);
            self.unsimulated_seconds = (self.unsimulated_seconds - STEP_SECONDS).max(0.0);
            steps += 1;
        }
        // Once per frame, not per step: scripts and the renderer only see
        // where things are after the last step, so the steps before it
        // needn't convert and write every moving part.
        if steps > 0 {
            self.write_to_world(world);
            if interpolating {
                self.remember_wheels_before_writing();
            }
            vehicles::write_wheels(world, &mut self.parts, &wheels);
            vehicles::write_seats(world, &mut self.parts, &self.vehicles, &self.engines);
            ropes::write(world, &self.rapier, &mut self.ropes);
            cloths::write(world, &self.rapier, &mut self.cloths);
        }
        if !interpolating {
            self.blending.forget();
        }
        steps
    }

    /// rapier's step, on physics' own threads (see [`threads`]). The hooks
    /// only run for colliders with friction or elasticity weights (see
    /// `material`), for riding characters' colliders (see `riders`) and
    /// for standing Progressive parts (see `ploughs`).
    fn substep(&mut self) {
        profiling::scope!("Physics::substep");
        let rapier = &mut self.rapier;
        let hooks = riders::Hooks {
            riders: &self.riders,
            ploughs: &self.ploughs,
            ropes: &self.rope_ends,
            apart: &self.apart,
        };
        let mut step = || rapier.step_with_events(&hooks, &());
        #[cfg(feature = "parallel")]
        if let Some(pool) = &self.pool {
            pool.run(step);
            return;
        }
        step();
    }

    /// Runs rapier's step on a pool of its own of `threads` threads, for
    /// tests that compare thread counts.
    #[cfg(all(test, feature = "parallel"))]
    pub(crate) fn use_threads(&mut self, threads: usize) {
        self.pool = threads::make(threads);
    }

    /// True if `id` currently has a body in the simulation.
    pub fn has_body(&self, id: InstanceId) -> bool {
        self.parts.contains_key(&id)
    }

    /// Removes and returns the pairs of parts that started touching since the
    /// last call, in a fixed order. Each pair is listed once; frame step 4
    /// fires `Touched` on both parts.
    pub fn take_touches(&mut self) -> Vec<(InstanceId, InstanceId)> {
        std::mem::take(&mut self.touches)
    }

    /// Removes and returns the pairs of parts that stopped touching since
    /// the last call, in a fixed order: a pair counts once it has been
    /// apart for a few steps (see [`SEPARATE_STEPS`]), or at once when one
    /// of its parts can't touch the other any more (`CanTouch` off, or set
    /// not to collide). Frame step 4 fires `TouchEnded` on both parts.
    pub fn take_touch_ends(&mut self) -> Vec<(InstanceId, InstanceId)> {
        std::mem::take(&mut self.touch_ends)
    }

    /// Removes and returns the joints and welds that broke past their
    /// `BreakForce` or `BreakTorque` since the last call, each once, in the
    /// order they broke. Physics has already turned them off; the host
    /// fires `Broken` on each.
    pub fn take_broken(&mut self) -> Vec<InstanceId> {
        std::mem::take(&mut self.broken)
    }

    /// Replaces the part the Fracture `fracture` is in with its pieces now
    /// (`fracture:Shatter(point, force)`), flying from `point` (the part's
    /// middle if `None`) with up to `force` ÷ the part's mass units a
    /// second, on top of the part's own velocity. The pieces join the
    /// simulation at the next step. False, changing nothing, if the
    /// Fracture isn't in a part or its pieces aren't generated or can't be
    /// loaded.
    pub fn shatter(
        &mut self,
        world: &mut World,
        fracture: InstanceId,
        point: Option<Vector3>,
        force: f32,
    ) -> bool {
        let part = world
            .get(fracture)
            .and_then(Instance::parent)
            .and_then(|part| world.get(part));
        let vector = |name| part?.property(name).and_then(Value::as_vector3);
        let Some(point) = point.or_else(|| vector("Position")) else {
            return false;
        };
        let velocity = vector("AssemblyLinearVelocity").unwrap_or_default();
        // A Progressive one lets everything go at once (AP3b).
        if let Some(state) = self.progressive_state(world, fracture) {
            let outcome = state.shatter_all(world, to_vec3(point), force);
            if outcome.first_break {
                self.shattered.push(fracture);
            }
            return outcome.changed;
        }
        let shattered = fracture::shatter(
            world,
            &self.assets,
            &mut self.piece_files,
            fracture,
            point,
            force,
            velocity,
        );
        let Some(debris) = shattered else {
            return false;
        };
        self.shattered.push(fracture);
        self.add_debris(debris);
        true
    }

    /// Damages a Progressive Fracture's pieces near `point` as a hit with
    /// `force` would (AP3b; a script's `fracture:Damage(point, amount)`),
    /// breaking what that breaks. The pieces change at once; physics
    /// catches up at its next step. False, changing nothing, for a
    /// Fracture that isn't Progressive or whose pieces or connections
    /// can't be read.
    pub fn damage(
        &mut self,
        world: &mut World,
        fracture: InstanceId,
        point: Vector3,
        force: f32,
    ) -> bool {
        if !finite(point) || !force.is_finite() {
            return false;
        }
        let velocity = world
            .get(fracture)
            .and_then(Instance::parent)
            .and_then(|part| world.get(part))
            .and_then(|part| part.property("AssemblyLinearVelocity"))
            .and_then(Value::as_vector3)
            .map_or(Vec3::ZERO, to_vec3);
        let Some(state) = self.progressive_state(world, fracture) else {
            return false;
        };
        let outcome = state.hit(world, to_vec3(point), force, velocity);
        if outcome.first_break {
            self.shattered.push(fracture);
        }
        true
    }

    /// The state of the Progressive Fracture `fracture`, started now if
    /// it hasn't been hit before. `None` for one that isn't Progressive, or
    /// whose pieces or connections can't be read.
    fn progressive_state(
        &mut self,
        world: &World,
        fracture: InstanceId,
    ) -> Option<&mut progressive::Progressive> {
        if !self.progressive.contains_key(&fracture) {
            let instance = world.get(fracture)?;
            if !progressive::is_progressive(instance) {
                return None;
            }
            let state = progressive::Progressive::start(
                world,
                &self.assets,
                &mut self.piece_files,
                fracture,
            )?;
            self.progressive.insert(fracture, state);
        }
        self.progressive.get_mut(&fracture)
    }

    /// After each step: lets go the groups of Progressive Fractures waiting
    /// for the budget, ages what they let go, and forgets the ones gone.
    fn step_progressive(&mut self, world: &mut World) {
        if self.progressive.is_empty() {
            return;
        }
        let waiting = self
            .progressive
            .values()
            .any(|fracture| fracture.is_waiting());
        if waiting {
            self.write_to_world(world);
            for fracture in self.progressive.values_mut() {
                fracture.release_waiting(world);
            }
            self.watch_blasts(world);
        }
        for fracture in self.progressive.values_mut() {
            fracture.age(world, STEP_SECONDS);
        }
        self.progressive
            .retain(|_, fracture| !fracture.is_gone(world));
        if waiting {
            self.sync_from_world(world);
        }
    }

    /// Removes and returns the Fractures whose parts shattered since the
    /// last call, in order. The host fires `Shattered` on each.
    pub fn take_shattered(&mut self) -> Vec<InstanceId> {
        std::mem::take(&mut self.shattered)
    }

    /// The pieces of each shatter that hasn't reached its `DebrisLifetime`
    /// yet, with its Fracture.
    pub fn debris(&self) -> Vec<(InstanceId, Vec<InstanceId>)> {
        self.debris
            .iter()
            .map(|shatter| (shatter.fracture, shatter.pieces().collect()))
            .collect()
    }

    /// How every dynamic body moves before a step, when a breakable part
    /// might be hit in it.
    fn motions_before_step(&self) -> HashMap<RigidBodyHandle, Motion> {
        if self.breakables.is_empty() {
            return HashMap::new();
        }
        self.rapier
            .bodies
            .iter()
            .filter(|(_, body)| body.is_dynamic())
            .map(|(handle, body)| {
                let motion = Motion {
                    velocity: body.linvel(),
                    spin: body.angvel(),
                    center: body.center_of_mass(),
                };
                (handle, motion)
            })
            .collect()
    }

    /// After a step: shatters each breakable part that something hit
    /// faster than its Fracture's `Threshold`, where it was hit hardest,
    /// and lets what hit it carry on as it was going. The speed is how
    /// fast the two points in contact were closing before the step.
    ///
    /// Something heavier than the part hits it as hard as it would at the
    /// speed that brings the same energy for the part's own mass (the
    /// speed times the square root of how much heavier it is, at most
    /// [`HEAVY_HIT_MOST`] times): a truck at 25 units a second goes through
    /// a wooden fence whose `Threshold` a thrown stone must pass. Until
    /// 2026-12-20 only the speed counted, so a truck stopped dead against
    /// a picket fence and nothing broke.
    ///
    /// Something heavy enough to push through a Progressive part
    /// ([`HEAVY_PUSH`] times its mass or more) hits it at the whole speed
    /// they close at, not only the share along where they touch: a post
    /// can't turn a truck aside, it snaps. Until 2026-12-21 a truck's
    /// rounded wing glancing off a fence post was turned aside and held
    /// back by it unbroken, and stopped (the showcase's PC re-shoot).
    /// Keeps a shatter's pieces until their `DebrisLifetime` is up. They're
    /// made where the part was, touching what it touched (a railing's
    /// balusters reach 3 mm into its rails, a window's panes meet at
    /// their edges), and are thrown at the speed of what broke it: for
    /// [`MADE_TOUCHING_SECONDS`] they break none of the breakable parts it
    /// touched, so one break doesn't run on through everything made
    /// touching it. One thrown, or falling back, into such a part after
    /// that, or into any other part at once, breaks it as anything would.
    /// Until 2026-12-29 a rail's pieces broke the balusters they stood
    /// in, and theirs the next rails, round the porch: a small blast at a
    /// porch's front took its whole railing.
    pub(crate) fn add_debris(&mut self, debris: fracture::Debris) {
        use rapier3d::parry::bounding_volume::BoundingVolume;
        let near: Vec<InstanceId> = {
            let aabb = |part: &InstanceId| {
                let body = self.parts.get(part)?;
                Some(self.rapier.colliders.get(body.collider)?.compute_aabb())
            };
            let broke: Vec<_> = debris.broke.iter().filter_map(aabb).collect();
            self.breakables
                .keys()
                .filter(|part| !debris.broke.contains(part))
                .filter(|part| {
                    aabb(part).is_some_and(|other| {
                        let other = other.loosened(MADE_TOUCHING_GAP);
                        broke.iter().any(|aabb| aabb.intersects(&other))
                    })
                })
                .copied()
                .collect()
        };
        if !near.is_empty() {
            for piece in debris.pieces() {
                self.made_touching
                    .insert(piece, (near.clone(), MADE_TOUCHING_SECONDS));
            }
        }
        self.debris.push(debris);
    }

    fn shatter_hit_parts(&mut self, world: &mut World, before: &HashMap<RigidBodyHandle, Motion>) {
        self.made_touching.retain(|_, (_, left)| {
            *left -= STEP_SECONDS;
            *left > 0.0
        });
        if self.breakables.is_empty() {
            return;
        }
        let mut impacts: BTreeMap<InstanceId, Impact> = BTreeMap::new();
        let mut own_masses: HashMap<InstanceId, f32> = HashMap::new();
        for pair in self.rapier.contact_pairs() {
            if !pair.has_any_active_contact() {
                continue;
            }
            let (Some(&one), Some(&two)) = (
                self.owners.get(&pair.collider1),
                self.owners.get(&pair.collider2),
            ) else {
                continue;
            };
            if !self.breakables.contains_key(&one) && !self.breakables.contains_key(&two) {
                continue;
            }
            let made_touching = |piece: &InstanceId, part: &InstanceId| {
                self.made_touching
                    .get(piece)
                    .is_some_and(|(near, _)| near.contains(part))
            };
            if made_touching(&one, &two) || made_touching(&two, &one) {
                continue;
            }
            let (Some((manifold, contact)), Some(collider)) = (
                pair.find_deepest_contact(),
                self.rapier.colliders.get(pair.collider1),
            ) else {
                continue;
            };
            let point = *collider.position() * contact.local_p1;
            let patch = pair
                .manifolds()
                .iter()
                .flat_map(|manifold| &manifold.points)
                .filter(|touch| touch.dist <= TOUCHING)
                .map(|touch| *collider.position() * touch.local_p1)
                .fold((point, point), |(low, high), at| {
                    (low.min(at), high.max(at))
                });
            let motion = |part: InstanceId| {
                let body = self.parts.get(&part)?.body;
                let motion = before.get(&body)?;
                let mass = self.rapier.bodies.get(body)?.mass();
                Some((body, *motion, mass))
            };
            let (a, b) = (motion(one), motion(two));
            let speed_of = |m: Option<(RigidBodyHandle, Motion, f32)>| {
                m.map_or(Vec3::ZERO, |(_, motion, _)| motion.at(point))
            };
            let closing = speed_of(a) - speed_of(b);
            let along = closing.dot(manifold.data.normal).abs();
            // Momentum passed between them: the reduced mass, or the moving
            // one's own mass against something anchored.
            let reduced = match (a.map(|m| m.2), b.map(|m| m.2)) {
                (Some(m1), Some(m2)) if m1 + m2 > 0.0 => m1 * m2 / (m1 + m2),
                (Some(m), None) | (None, Some(m)) => m,
                _ => 0.0,
            };
            for (part, own, other) in [(one, a, b), (two, b, a)] {
                let Some(breakable) = self.breakables.get(&part) else {
                    continue;
                };
                // How much heavier the hitter is than the part, when it
                // could matter: the part's own mass, not its assembly's
                // (an anchored part's body is the ground's).
                // Only a body that moves: an anchored one's is the
                // ground's, and a closing speed against it is what the
                // Threshold means already.
                let hitter_mass = other
                    .filter(|(body, ..)| {
                        self.rapier
                            .bodies
                            .get(*body)
                            .is_some_and(|body| body.is_dynamic())
                    })
                    .map_or(0.0, |m| m.2);
                let own_mass = if hitter_mass > 0.0
                    && closing.length() * HEAVY_HIT_MOST > breakable.threshold
                {
                    *own_masses.entry(part).or_insert_with(|| {
                        mass::Mass::of(world, &self.assets, part).map_or(0.0, |m| m.mass)
                    })
                } else {
                    0.0
                };
                // Only into a part that stands (anchored): a loose piece
                // tumbling ahead of the truck is pushed along as it is.
                let stands = own.is_none_or(|(body, ..)| {
                    self.rapier
                        .bodies
                        .get(body)
                        .is_none_or(|body| !body.is_dynamic())
                });
                let pushes = breakable.progressive
                    && stands
                    && own_mass > 0.0
                    && hitter_mass >= HEAVY_PUSH * own_mass;
                let speed = if pushes { closing.length() } else { along };
                let heavier = if own_mass > 0.0 && speed * HEAVY_HIT_MOST > breakable.threshold {
                    (hitter_mass / own_mass).sqrt().clamp(1.0, HEAVY_HIT_MOST)
                } else {
                    1.0
                };
                let hard = speed * heavier;
                // Something pushing through comes before anything harder
                // that doesn't (a splinter spinning off it): else the
                // truck's push was dropped for a chip, and the rail held.
                let harder = impacts
                    .get(&part)
                    .is_none_or(|hit| (pushes, hard) > (hit.pushes, hit.speed));
                if hard <= breakable.threshold || !harder {
                    continue;
                }
                let impact = Impact {
                    point,
                    patch,
                    hitter_mass,
                    pushes,
                    speed: hard,
                    force: speed * reduced,
                    hitter: other.map(|(body, motion, mass)| (body, motion.velocity, mass)),
                    velocity: own.map_or(Vec3::ZERO, |(_, motion, _)| motion.velocity),
                };
                impacts.insert(part, impact);
            }
        }
        if impacts.is_empty() {
            return;
        }
        // Shattering reads where the part is and how fast it moves, which
        // the world only has after a write-back.
        self.write_to_world(world);
        let mut changed = false;
        for (part, impact) in impacts {
            let fracture = self.breakables[&part].fracture;
            // A Progressive one is damaged near the hit (AP3b), and what
            // hit it bounces off as from anything else.
            if self.breakables[&part].progressive
                && let Some(state) = self.progressive_state(world, fracture)
            {
                // Something much heavier than the whole part (4 times or
                // more: a truck at a fence) pushes through where it
                // touches it, breaking all of that; something lighter (a
                // brick at a wall) chips it where it struck.
                let heavy = impact.hitter_mass >= HEAVY_PUSH * state.mass();
                let outcome = if heavy {
                    state.hit_over(world, impact.patch, impact.force, impact.velocity)
                } else {
                    state.hit(world, impact.point, impact.force, impact.velocity)
                };
                if outcome.first_break {
                    self.shattered.push(fracture);
                }
                changed |= outcome.changed;
                // What it let go gave way: what hit it goes on as if it
                // had hit only those pieces and taken them along (its
                // momentum shared with their mass). A heavy truck ploughs
                // on through a fence; a stone breaking bricks out of a
                // wall slows to a crawl.
                if outcome.released_mass > 0.0
                    && let Some((body, velocity, mass)) = impact.hitter
                    && mass > 0.0
                    && let Some(body) = self.rapier.bodies.get_mut(body)
                {
                    let kept = mass / (mass + outcome.released_mass);
                    let now = body.linvel();
                    let on = velocity * kept;
                    // Only where the solver slowed it more than that.
                    if on.dot(velocity) > now.dot(velocity) {
                        body.set_linvel(on, true);
                    }
                }
                continue;
            }
            changed = true;
            let Some(debris) = fracture::shatter(
                world,
                &self.assets,
                &mut self.piece_files,
                fracture,
                to_vector3(impact.point),
                impact.force,
                to_vector3(impact.velocity),
            ) else {
                continue;
            };
            self.shattered.push(fracture);
            self.add_debris(debris);
            // It goes through, as if the part had never been there.
            if let Some((body, velocity, _)) = impact.hitter
                && let Some(body) = self.rapier.bodies.get_mut(body)
            {
                body.set_linvel(velocity, true);
            }
        }
        // The part goes and its pieces come before the next step.
        if changed {
            self.sync_from_world(world);
        }
    }

    /// How many parts are being simulated (anchored ones included).
    pub fn body_count(&self) -> usize {
        self.parts.len()
    }

    /// What the last [`step`](Self::step) read from the world to catch up.
    pub fn sync_stats(&self) -> SyncStats {
        self.stats
    }

    /// Sets the wind's push on every unanchored part for the next step. A
    /// body's force stays until it's reset, so the last step's pushes are
    /// reset first, in case its WindAffected was just turned off, the wind
    /// stopped or a mover was disabled.
    /// Each welded part pushes its assembly by its own faces.
    fn blow(&mut self, wind: Vec3) {
        // Only the bodies pushed in the last step can have a force, so
        // rather than looking at every body, those are reset. Torques too,
        // or a Torque mover's, added every step, would pile up.
        for handle in self.pushed.drain(..) {
            if let Some(body) = self.rapier.bodies.get_mut(handle) {
                body.reset_forces(false);
                body.reset_torques(false);
            }
        }
        if wind == Vec3::ZERO {
            self.shelter.clear();
            return;
        }
        self.shelter.forget_removed(&self.rapier);
        // What stands upwind of a part keeps the wind off it (shelter.rs):
        // looked at first, while nothing is borrowed for the pushes.
        let blown: Vec<(RigidBodyHandle, Vector3, f32)> = self
            .parts
            .values()
            .filter(|part| part.seen.wind_affected)
            .filter(|part| {
                self.rapier
                    .bodies
                    .get(part.body)
                    .is_some_and(|body| body.is_dynamic())
            })
            .map(|part| (part.body, part.seen.size))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|(handle, size)| {
                let open = self.shelter.open(&self.rapier, handle, size.y * 0.5, wind);
                (handle, size, open)
            })
            .collect();
        // Before the first step the colliders aren't in the query tree yet,
        // so what the rays found then isn't kept.
        if !self.started {
            self.shelter.clear();
        }
        for (handle, size, open) in blown {
            let Some(body) = self.rapier.bodies.get_mut(handle) else {
                continue;
            };
            let area = (size.x * size.y + size.y * size.z + size.z * size.x) / 3.0;
            // Waking the part means a resting part feels the wind too.
            body.add_force((wind * open - body.linvel()) * (WIND_DRAG * area), true);
            self.pushed.push(handle);
        }
    }

    /// Compares the parts touching after this step with those touching
    /// before, and records the pairs that are new and those that ended.
    fn find_touches(&mut self) {
        // Only contacts the solver acts on count, not pairs whose bounding
        // boxes merely overlap. Sorted, so the order is the same every run.
        // Parts with CanCollide off are sensors: their overlaps count too.
        // Parts with CanTouch off touch nothing.
        let pair_of = |one: &ColliderHandle, two: &ColliderHandle| {
            let (a, a_touches) = self.owners.touchable(one)?;
            let (b, b_touches) = self.owners.touchable(two)?;
            if !a_touches || !b_touches {
                return None;
            }
            Some(if a < b { (a, b) } else { (b, a) })
        };
        let contacts = self
            .rapier
            .contact_pairs()
            .filter(|pair| pair.has_any_active_contact())
            .filter_map(|pair| pair_of(&pair.collider1, &pair.collider2));
        let overlaps = self
            .rapier
            .intersection_pairs()
            .filter(|(_, _, _, _, intersecting)| *intersecting)
            .filter_map(|(one, _, two, _, _)| pair_of(&one, &two));
        let mut now: Vec<(InstanceId, InstanceId)> = contacts.chain(overlaps).collect();
        now.sort_unstable();
        now.dedup();

        // Both lists are sorted by pair: walk them together. A pair in
        // `now` touches (and is new if it wasn't in `touching`); a pair only
        // in `touching` is apart this step, and stops counting once it's
        // been apart for long enough. A pair that can't touch any more
        // (CanTouch off, or set not to collide) stops at once.
        let parts = &self.parts;
        let can_touch = |(a, b): (InstanceId, InstanceId)| match (parts.get(&a), parts.get(&b)) {
            (Some(a), Some(b)) => {
                a.seen.can_touch && b.seen.can_touch && a.seen.groups.collide(b.seen.groups)
            }
            _ => false,
        };
        let old = std::mem::take(&mut self.touching);
        let mut touching = Vec::with_capacity(old.len().max(now.len()));
        let (mut i, mut j) = (0, 0);
        while i < old.len() || j < now.len() {
            match (old.get(i), now.get(j)) {
                (Some(&(pair, _)), Some(&touch)) if pair == touch => {
                    touching.push((pair, 0));
                    i += 1;
                    j += 1;
                }
                (before, Some(&touch)) if before.is_none_or(|&(pair, _)| touch < pair) => {
                    if self.started {
                        self.touches.push(touch);
                    }
                    touching.push((touch, 0));
                    j += 1;
                }
                (Some(&(pair, steps_apart)), _) => {
                    let steps_apart = if can_touch(pair) {
                        steps_apart + 1
                    } else {
                        SEPARATE_STEPS
                    };
                    if steps_apart >= SEPARATE_STEPS {
                        self.touch_ends.push(pair);
                    } else {
                        touching.push((pair, steps_apart));
                    }
                    i += 1;
                }
                (None, _) => unreachable!("the loop runs while either list has more"),
            }
        }
        self.touching = touching;
        self.started = true;
    }

    /// Copies where each moving part is now, and how fast it moves, into
    /// its `Position`, `Orientation` and velocities, and remembers the
    /// values written. Welded parts share their assembly's velocities.
    ///
    /// Only the parts of awake bodies, and of bodies in `unwritten`, can
    /// have anything new to write: the rest of the world (anchored parts,
    /// bodies asleep since their last write) is skipped without a look.
    /// Parts are written in ID order, as a walk of every part would.
    fn write_to_world(&mut self, world: &mut World) {
        profiling::scope!("Physics::write_back");
        let awake: Vec<RigidBodyHandle> = self.rapier.islands.active_bodies().collect();
        let mut ids = Vec::with_capacity(awake.len() + self.unwritten.len());
        for handle in awake.iter().chain(self.unwritten.iter()) {
            let Some(body) = self.rapier.bodies.get(*handle) else {
                continue;
            };
            ids.extend(
                body.colliders()
                    .iter()
                    .filter_map(|collider| self.owners.get(collider).copied()),
            );
        }
        ids.sort_unstable();
        ids.dedup();
        self.stats.parts_written += ids.len();
        for id in ids {
            let Some(part) = self.parts.get_mut(&id) else {
                continue;
            };
            let Some(body) = self.rapier.bodies.get(part.body) else {
                continue;
            };
            let mut revision = part.revision;
            own_write(world, id, &mut revision, |world| {
                write_part(world, id, part, body);
            });
            part.revision = revision;
        }
        self.unwritten.clear();
        self.unwritten.extend(awake);
    }
}

/// Runs `write`, which sets properties of the part `id`, so that the next
/// sync doesn't take physics' own writes for someone else's: `revision`
/// (the part's) follows them, unless something else changed the part first
/// and the sync still has to look at that.
pub(crate) fn own_write(
    world: &mut World,
    id: InstanceId,
    revision: &mut u64,
    write: impl FnOnce(&mut World),
) {
    let in_step = world.get(id).map(Instance::revision) == Some(*revision);
    write(world);
    if in_step {
        *revision = world.get(id).map_or(0, Instance::revision);
    }
}

/// Copies one part's place and velocities from `body` into `world`.
fn write_part(world: &mut World, id: InstanceId, part: &mut Body, body: &RigidBody) {
    // An anchored part doesn't move, whatever was set; a part that
    // falls asleep stops. Either way its velocities become zero.
    let (velocity, spin) = if body.is_dynamic() {
        (to_vector3(body.linvel()), to_vector3(body.angvel()))
    } else {
        (Vector3::default(), Vector3::default())
    };
    if velocity != part.seen.velocity {
        part.seen.velocity = velocity;
        let _ = world.set_known_property(id, "AssemblyLinearVelocity", Value::Vector3(velocity));
    }
    if spin != part.seen.spin {
        part.seen.spin = spin;
        let _ = world.set_known_property(id, "AssemblyAngularVelocity", Value::Vector3(spin));
    }
    if !body.is_dynamic() {
        return;
    }
    if body.is_sleeping() {
        if part.settled {
            return;
        }
        part.settled = true;
    } else {
        part.settled = false;
    }
    let pose = if part.root {
        *body.position()
    } else {
        body.position() * part.offset
    };
    let position = to_vector3(pose.translation);
    let orientation = quat_to_orientation(pose.rotation);
    if position != part.seen.position {
        part.seen.position = position;
        // The part was checked to exist this frame, and scripts don't
        // run between physics steps, so this can't fail.
        let _ = world.set_known_property(id, "Position", Value::Vector3(position));
    }
    if orientation != part.seen.orientation {
        part.seen.orientation = orientation;
        let _ = world.set_known_property(id, "Orientation", Value::Vector3(orientation));
    }
}

/// The collider for a part, `offset` from its assembly's body. A
/// `weightless` one (Massless, and not the root) adds no mass.
fn part_collider(state: &PartState, offset: Pose, weightless: bool) -> Collider {
    let mut collider = shapes::collider(&state.shape, to_vec3(state.size));
    // A turned shape (a cylinder) keeps its turn within the part.
    collider.set_position(offset * *collider.position());
    collider.set_sensor(!state.can_collide);
    collider.set_collision_groups(state.groups.interaction());
    material::apply(&mut collider, state.physical);
    if weightless {
        collider.set_density(0.0);
    }
    collider
}

impl Default for Physics {
    fn default() -> Self {
        Self::new()
    }
}

/// The Workspace's `GlobalWind`, or none if it isn't a finite vector.
fn global_wind(world: &World) -> Vec3 {
    world
        .get(world.workspace())
        .and_then(|workspace| workspace.property("GlobalWind"))
        .and_then(Value::as_vector3)
        .map(to_vec3)
        .filter(|wind| wind.is_finite())
        .unwrap_or(Vec3::ZERO)
}

fn finite(v: Vector3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}

pub(crate) fn to_vec3(v: Vector3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

pub(crate) fn to_vector3(v: Vec3) -> Vector3 {
    Vector3::new(v.x, v.y, v.z)
}

/// `Orientation` is degrees around X, Y and Z, applied Z first, then X, then
/// Y (the same rule as the renderer in `player/src/scene.rs`).
fn orientation_to_quat(orientation: Vector3) -> Quat {
    let [x, y, z] = [orientation.x, orientation.y, orientation.z].map(f32::to_radians);
    Quat::from_euler(EulerRot::YXZ, y, x, z)
}

pub(crate) fn quat_to_orientation(rotation: Quat) -> Vector3 {
    let (y, x, z) = rotation.to_euler(EulerRot::YXZ);
    Vector3::new(x.to_degrees(), y.to_degrees(), z.to_degrees())
}

#[cfg(test)]
mod cloth_tests;
#[cfg(test)]
mod compound_rest_tests;
#[cfg(test)]
mod rope_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod volume_tests;

#[cfg(test)]
mod baseline_tests;

#[cfg(test)]
mod sync_tests;

#[cfg(test)]
mod revised_tests;

#[cfg(test)]
mod bounds_tree_tests;
#[cfg(test)]
mod query_cache_tests;

#[cfg(test)]
mod assembly_tests;

#[cfg(test)]
mod joint_tests;

#[cfg(test)]
mod gear_tests;

#[cfg(test)]
mod mover_tests;

#[cfg(test)]
mod query_tests;

#[cfg(test)]
mod vehicle_drive_tests;
#[cfg(test)]
mod vehicle_tests;

#[cfg(test)]
mod break_tests;

#[cfg(test)]
mod fracture_tests;

#[cfg(test)]
mod progressive_tests;

#[cfg(test)]
mod blend_tests;

#[cfg(test)]
mod buoyancy_tests;

#[cfg(test)]
mod property_tests;

#[cfg(test)]
mod load_tests;

#[cfg(test)]
mod blast_tests;

#[cfg(test)]
mod born_touching_tests;
