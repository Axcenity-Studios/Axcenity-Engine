//! Physics Drop: the selected parts fall, tumble and settle under physics
//! while editing, without pressing Play, and the result is kept (Apply) or
//! thrown away (Discard). Good for scattering rocks, crates or debris so
//! they rest naturally on the ground and on each other
//! (`docs/editor/physics-drop.md`).
//!
//! [`DropSim`] runs physics on a copy of the world. In the copy only the
//! dropped parts, and the parts welded to them, are unanchored; every other
//! part is anchored, so nothing else moves and the edit world's `Anchored`
//! settings never change. The app (`app/physics_drop.rs`) copies the
//! dropped parts' `Position` and `Orientation` into the edit world each
//! frame, so they're seen falling, and makes Apply one undo step.
//!
//! So that things drop and stop rather than bounce and creep: dropped parts
//! don't bounce (no elasticity in the copy), and each welded group is
//! frozen where it is (anchored in the copy) once it has barely moved for
//! [`FREEZE_SECONDS`]. A rock on uneven ground otherwise rocks and creeps
//! for as long as it's simulated. What's shown is blended between physics
//! steps, so a fall looks smooth at any frame rate, not 60 Hz jumps.

use std::collections::{BTreeMap, BTreeSet};

use axcenity_assets::Assets;
use axcenity_core::{InstanceId, Material, PhysicalProperties, Value, Vector3, World};
use axcenity_physics::{Physics, assembly};
use axcenity_scene::{orientation_from_rotation, rotation_from_orientation};

/// How long a welded group must barely move before it's frozen where it
/// is, in seconds.
pub const FREEZE_SECONDS: f64 = 0.3;
/// The longest a drop runs, in seconds: something rolling down a long hill
/// stops here, where it got to.
pub const MAX_SECONDS: f64 = 30.0;
/// How far a group may move in [`FREEZE_SECONDS`] and still count as
/// still, in units.
const FREEZE_MOVE: f32 = 0.05;
/// How far a group may turn in [`FREEZE_SECONDS`] and still count as
/// still, in degrees (`Orientation` is in degrees).
const FREEZE_TURN: f32 = 1.5;
/// How fast a group may still be moving when it's frozen, in units a
/// second: the top of a bounce barely moves for an instant, but not slowly.
const FREEZE_SPEED: f32 = 1.0;
/// How fast a group may still be turning when it's frozen, in radians a
/// second.
const FREEZE_SPIN: f32 = 0.5;
/// The sideways speed a part gets at full Scatter, in units a second.
pub const SCATTER_SPEED: f32 = 40.0;
/// The spin a part gets at full Scatter, in radians a second.
pub const SCATTER_SPIN: f32 = 8.0;
/// Most parts one drop takes, so a stray Ctrl+A on a big map doesn't
/// simulate it all.
pub const MAX_PARTS: usize = 2000;

/// Where a drop has got to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropState {
    /// Parts are still moving.
    Falling,
    /// Every part has come to rest and been frozen there.
    Settled,
    /// It ran for [`MAX_SECONDS`] and stopped where things were.
    TimedOut,
}

/// One running drop: the copy of the world it simulates and what moves in it.
pub struct DropSim {
    world: World,
    physics: Physics,
    /// The parts that move, in tree order: the chosen ones and the parts
    /// welded to them.
    parts: Vec<InstanceId>,
    /// Each part's `Position` and `Orientation` where it's shown now:
    /// blended between the last two physics steps.
    shown: Vec<(Vector3, Vector3)>,
    /// The welded groups, each frozen on its own once it comes to rest.
    groups: Vec<Group>,
    /// How long it has run, in seconds of simulated time.
    elapsed: f64,
    /// Paused by the person: [`DropSim::step`] does nothing.
    pub paused: bool,
}

/// Parts welded together, which fall and stop as one.
struct Group {
    /// Indices into [`DropSim::parts`].
    parts: Vec<usize>,
    /// Where its first part was when it last moved more than a little, and
    /// when (seconds into the drop).
    still_since: (Vector3, Vector3, f64),
    /// Anchored in the copy where it came to rest.
    frozen: bool,
}
impl DropSim {
    /// Starts dropping the parts among `chosen` (anything else, such as an
    /// Attachment, is left out), with the parts welded to them. `scatter`
    /// (0 to 1) gives each assembly a random sideways push and spin, from
    /// `seed`, so a pile spreads out. `None` if there's no part to drop.
    pub fn start(
        world: &World,
        assets: Assets,
        chosen: &[InstanceId],
        scatter: f32,
        seed: u64,
    ) -> Option<Self> {
        let parts = droppable(world, chosen);
        if parts.is_empty() {
            return None;
        }
        let moving: BTreeSet<InstanceId> = parts.iter().copied().collect();
        let mut copy = world.clone();
        let workspace = copy.workspace();
        // Shown blended between steps even where the game turns that off.
        let _ = copy.set_property(workspace, "PhysicsInterpolation", Value::Bool(true));
        for part in copy.all_below(workspace, |class| class.is_base_part()) {
            let free = moving.contains(&part);
            // Terrain and the like have no Anchored; they stay put anyway.
            let _ = copy.set_property(part, "Anchored", Value::Bool(!free));
            if free {
                let _ = copy.set_property(
                    part,
                    "AssemblyLinearVelocity",
                    Value::Vector3(Vector3::default()),
                );
                let _ = copy.set_property(
                    part,
                    "AssemblyAngularVelocity",
                    Value::Vector3(Vector3::default()),
                );
            }
        }
        for &part in &parts {
            // No bounce: a dropped rock lands and stays down.
            if let Some(dead) = deadened(&copy, part) {
                let _ = copy.set_property(
                    part,
                    "CustomPhysicalProperties",
                    Value::PhysicalProperties(Some(dead)),
                );
            }
        }
        let welds = assembly::welds(world);
        let assemblies = assembly::group(&parts, &welds);
        let scatter = scatter.clamp(0.0, 1.0);
        if scatter > 0.0 {
            for group in assemblies.clone() {
                let (push, spin) = toss(group[0], seed, scatter);
                for part in group {
                    let _ = copy.set_property(part, "AssemblyLinearVelocity", Value::Vector3(push));
                    let _ =
                        copy.set_property(part, "AssemblyAngularVelocity", Value::Vector3(spin));
                }
            }
        }
        let shown: Vec<_> = parts.iter().map(|&part| pose(&copy, part)).collect();
        let groups = assemblies
            .into_iter()
            .map(|members| {
                let parts: Vec<usize> = members
                    .iter()
                    .filter_map(|member| parts.iter().position(|part| part == member))
                    .collect();
                let (position, orientation) = shown[parts[0]];
                Group {
                    parts,
                    still_since: (position, orientation, 0.0),
                    frozen: false,
                }
            })
            .collect();
        Some(Self {
            world: copy,
            physics: Physics::with_assets(assets),
            parts,
            shown,
            groups,
            elapsed: 0.0,
            paused: false,
        })
    }

    /// The parts that move.
    pub fn parts(&self) -> &[InstanceId] {
        &self.parts
    }

    /// How long it has run, in seconds.
    pub fn elapsed(&self) -> f64 {
        self.elapsed
    }

    /// Where it has got to.
    pub fn state(&self) -> DropState {
        if self.groups.iter().all(|group| group.frozen) {
            DropState::Settled
        } else if self.elapsed >= MAX_SECONDS {
            DropState::TimedOut
        } else {
            DropState::Falling
        }
    }

    /// Whether it still moves things: not paused, settled or timed out.
    pub fn running(&self) -> bool {
        !self.paused && self.state() == DropState::Falling
    }

    /// Simulates `seconds` more (a frame), unless it isn't [`running`].
    ///
    /// [`running`]: Self::running
    pub fn step(&mut self, seconds: f64) {
        if !self.running() {
            return;
        }
        // A long hitch (a window drag) doesn't throw things across the map.
        let seconds = seconds.clamp(0.0, 0.1);
        let steps = self.physics.step(&mut self.world, seconds);
        self.elapsed += seconds;
        if steps > 0 {
            self.freeze_resting();
        }
        self.show_blended();
    }

    /// Freezes each group that has barely moved for [`FREEZE_SECONDS`] and
    /// is barely moving now: anchored in the copy, it stops dead.
    fn freeze_resting(&mut self) {
        let elapsed = self.elapsed;
        for group in &mut self.groups {
            if group.frozen {
                continue;
            }
            let first = self.parts[group.parts[0]];
            let (position, orientation) = pose(&self.world, first);
            let (since_position, since_orientation, since) = group.still_since;
            if distance(position, since_position) > FREEZE_MOVE
                || turn(orientation, since_orientation) > FREEZE_TURN
            {
                group.still_since = (position, orientation, elapsed);
                continue;
            }
            let speed = length(velocity(&self.world, first, "AssemblyLinearVelocity"));
            let spin = length(velocity(&self.world, first, "AssemblyAngularVelocity"));
            if elapsed - since < FREEZE_SECONDS || speed > FREEZE_SPEED || spin > FREEZE_SPIN {
                continue;
            }
            group.frozen = true;
            for &index in &group.parts {
                let part = self.parts[index];
                let _ = self.world.set_property(part, "Anchored", Value::Bool(true));
            }
        }
    }

    /// Works out where each part is shown: as far between where the
    /// frame's last step found it and left it as the time not simulated
    /// yet is of a step, as Play draws moving parts (`physics::blend`).
    fn show_blended(&mut self) {
        let alpha = self.physics.blend_alpha();
        let blends = self.physics.blends(&[]);
        for (index, &part) in self.parts.iter().enumerate() {
            let (position, orientation) = pose(&self.world, part);
            let blend = blends.iter().find(|blend| blend.part == part);
            self.shown[index] = match blend {
                Some(blend) if blend.to_position == position => {
                    let from = rotation_from_orientation(blend.from_orientation);
                    let to = rotation_from_orientation(blend.to_orientation);
                    (
                        lerp(blend.from_position, blend.to_position, alpha),
                        orientation_from_rotation(from.slerp(to, alpha)),
                    )
                }
                // Frozen, asleep or not moved this step: where it is.
                _ => (position, orientation),
            };
        }
    }

    /// Each moving part's `Position` and `Orientation` now, to show in the
    /// edit world. A part the simulation lost (it broke, say) is left out.
    pub fn poses(&self) -> impl Iterator<Item = (InstanceId, Vector3, Vector3)> + '_ {
        self.parts
            .iter()
            .zip(&self.shown)
            .filter(|(part, _)| self.world.get(**part).is_some())
            .map(|(&part, &(position, orientation))| (part, position, orientation))
    }
}

/// Whether a drop of `chosen` would move anything: [`droppable`] without
/// following welds, cheap enough for every frame's ribbon.
pub fn any_droppable(world: &World, chosen: &[InstanceId]) -> bool {
    let workspace = world.workspace();
    chosen.iter().any(|&id| {
        world
            .get(id)
            .is_some_and(|instance| instance.class().is_base_part())
            && world.is_descendant_of(id, workspace)
    })
}

/// The parts a drop of `chosen` moves: the Parts and MeshParts among them
/// that are in the Workspace, and every part welded to those, in tree order.
pub fn droppable(world: &World, chosen: &[InstanceId]) -> Vec<InstanceId> {
    let workspace = world.workspace();
    let mut parts: BTreeSet<InstanceId> = chosen
        .iter()
        .copied()
        .filter(|&id| {
            world
                .get(id)
                .is_some_and(|instance| instance.class().is_base_part())
                && world.is_descendant_of(id, workspace)
        })
        .collect();
    if parts.is_empty() {
        return Vec::new();
    }
    // Welded parts fall together, so the whole assembly is unanchored.
    let welds = assembly::welds(world);
    let mut joined: BTreeMap<InstanceId, Vec<InstanceId>> = BTreeMap::new();
    for &(a, b) in &welds {
        joined.entry(a).or_default().push(b);
        joined.entry(b).or_default().push(a);
    }
    let mut stack: Vec<InstanceId> = parts.iter().copied().collect();
    while let Some(part) = stack.pop() {
        for &other in joined.get(&part).into_iter().flatten() {
            if world.get(other).is_some() && parts.insert(other) {
                stack.push(other);
            }
        }
    }
    let parts = world.in_tree_order(parts.into_iter().collect());
    parts.into_iter().take(MAX_PARTS).collect()
}

/// A part's `Position` and `Orientation` in `world`.
fn pose(world: &World, part: InstanceId) -> (Vector3, Vector3) {
    let read = |name| {
        world
            .get(part)
            .and_then(|instance| instance.property(name))
            .and_then(Value::as_vector3)
            .unwrap_or_default()
    };
    (read("Position"), read("Orientation"))
}

/// A part's `CustomPhysicalProperties` with no bounce: its own (or its
/// material's) density and friction, elasticity 0 and weighted to win
/// over what it lands on.
fn deadened(world: &World, part: InstanceId) -> Option<PhysicalProperties> {
    let instance = world.get(part)?;
    let own = instance
        .property("CustomPhysicalProperties")
        .and_then(Value::as_physical_properties)
        .flatten();
    let material = instance
        .property("Material")
        .and_then(Value::as_material)
        .unwrap_or(Material::Plastic);
    let base = own.unwrap_or_else(|| material.physical());
    Some(
        PhysicalProperties {
            elasticity: 0.0,
            elasticity_weight: 100.0,
            ..base
        }
        .clamped(),
    )
}

fn velocity(world: &World, part: InstanceId, name: &str) -> Vector3 {
    world
        .get(part)
        .and_then(|instance| instance.property(name))
        .and_then(Value::as_vector3)
        .unwrap_or_default()
}

fn length(v: Vector3) -> f32 {
    (v.x * v.x + v.y * v.y + v.z * v.z).sqrt()
}

fn lerp(a: Vector3, b: Vector3, t: f32) -> Vector3 {
    Vector3::new(
        a.x + (b.x - a.x) * t,
        a.y + (b.y - a.y) * t,
        a.z + (b.z - a.z) * t,
    )
}

fn distance(a: Vector3, b: Vector3) -> f32 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt()
}

/// The largest change of one Euler angle, in degrees, the short way round.
fn turn(a: Vector3, b: Vector3) -> f32 {
    let angle = |x: f32, y: f32| {
        let d = (x - y).rem_euclid(360.0);
        d.min(360.0 - d)
    };
    angle(a.x, b.x).max(angle(a.y, b.y)).max(angle(a.z, b.z))
}

/// A random sideways push and spin for the assembly whose first part is
/// `part`: the same for the same part and seed, so a test can count on it.
fn toss(part: InstanceId, seed: u64, scatter: f32) -> (Vector3, Vector3) {
    let mut state = part.to_bits() ^ seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let mut next = || {
        // SplitMix64: a well-mixed number from a counter.
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        // -1 to 1.
        (z >> 11) as f32 / (1u64 << 53) as f32 * 2.0 - 1.0
    };
    let heading = next() * std::f32::consts::PI;
    let speed = SCATTER_SPEED * scatter * (0.5 + 0.5 * next().abs());
    let push = Vector3::new(heading.cos() * speed, 0.0, heading.sin() * speed);
    let spin = Vector3::new(next(), next(), next());
    let spin = Vector3::new(
        spin.x * SCATTER_SPIN * scatter,
        spin.y * SCATTER_SPIN * scatter,
        spin.z * SCATTER_SPIN * scatter,
    );
    (push, spin)
}

#[cfg(test)]
#[path = "physics_drop_tests.rs"]
mod tests;
