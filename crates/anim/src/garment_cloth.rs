//! Clothing that moves as cloth (`ClothSimulation`, advanced physics AP6):
//! a worn garment MeshPart with an enabled ClothSimulation inside has its
//! loose parts simulated after it's posed each update, so a skirt's hem, a
//! coat's tails or a cape swing, sway and settle as the character moves.
//!
//! The garment is skinned on the CPU ([`Posed::primitive`]) to where the
//! body puts each corner (its target). Corners at the same place (seams)
//! are one particle. Each particle may swing up to a radius from its target:
//! 0 where the garment lies on the body, growing with how far it hangs
//! away from the body's capsules ([`crate::body_capsules`]) when the cloth
//! starts, times `Looseness`. So what fits close never leaves the skin, and
//! nothing needs painting. Between, a few rounds of position-based
//! constraints keep each edge as long as it is on the skinned garment
//! (`Stiffness`), keep each particle within its radius, and push particles
//! out of the body's capsules. Gravity, `Damping` and the Workspace's
//! `GlobalWind` (`WindAffected`) act on the free ones.
//!
//! The corners, in the world, go to `World::set_soft_shape(garment)`, one
//! point per corner of each primitive in turn; the scene draws those in
//! place of the GPU-skinned garment. A garment with nothing loose writes
//! nothing and is drawn skinned as before. It needs a humanoid it's worn
//! on (the body capsules); elsewhere nothing moves.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axcenity_assets::{Model, Posed};
use axcenity_core::rope::SoftShape;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::{Mat4, Vec3};

use crate::body_capsules::Capsule;

/// Units a corner hanging this far or less off the body stays on it.
const TIGHT: f32 = 0.05;
/// How much swing each unit a corner hangs off the body gives it, at
/// `Looseness` 1, and the most it can have.
const SWING_PER_GAP: f32 = 4.0;
const MOST_SWING: f32 = 1.5;
/// Rounds of constraints each update.
const ROUNDS: usize = 4;
/// How far off a capsule's skin a particle is kept.
const MARGIN: f32 = 0.02;
/// Speed lost a second at `Damping` 1.
const MOST_DAMPING: f32 = 6.0;
/// How strongly the wind pulls a free particle toward its own speed, a
/// second.
const WIND_PULL: f32 = 0.6;
/// A target further than this from its particle (a teleport, a
/// respawn) starts the cloth again where the body is.
const JUMP: f32 = 4.0;
/// The longest update simulated: slower frames take smaller steps.
const LONGEST_STEP: f32 = 1.0 / 30.0;

static VERSIONS: AtomicU64 = AtomicU64::new(1);

/// A ClothSimulation's settings, in range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GarmentSettings {
    pub enabled: bool,
    pub looseness: f32,
    pub stiffness: f32,
    pub damping: f32,
    pub wind_affected: bool,
}

impl GarmentSettings {
    pub fn of(instance: &axcenity_core::Instance) -> Self {
        let number = |name, default: f32| {
            instance
                .property(name)
                .and_then(Value::as_number)
                .map(|n| n as f32)
                .filter(|n| n.is_finite())
                .unwrap_or(default)
                .clamp(0.0, 1.0)
        };
        let flag = |name, default| {
            instance
                .property(name)
                .and_then(Value::as_bool)
                .unwrap_or(default)
        };
        Self {
            enabled: flag("Enabled", true),
            looseness: number("Looseness", 0.5),
            stiffness: number("Stiffness", 0.8),
            damping: number("Damping", 0.15),
            wind_affected: flag("WindAffected", true),
        }
    }
}

/// Each simulated garment, by MeshPart.
#[derive(Default)]
pub(crate) struct Garments {
    sims: HashMap<InstanceId, Sim>,
}

/// One garment to step: its MeshPart, settings, the body it's worn on.
pub(crate) struct Worn {
    pub(crate) garment: InstanceId,
    pub(crate) settings: GarmentSettings,
    pub(crate) model: Arc<Model>,
    pub(crate) posed: Arc<Posed>,
    /// From the model's fitted space into the world.
    pub(crate) place: Mat4,
    pub(crate) body: Vec<Capsule>,
}

impl Garments {
    /// The enabled ClothSimulations in the Workspace, as (ClothSimulation,
    /// garment MeshPart, the MeshPart it's worn on).
    pub(crate) fn wanted(world: &World) -> Vec<(InstanceId, InstanceId, InstanceId)> {
        world
            .all_of(ClassName::ClothSimulation)
            .filter(|&id| world.is_descendant_of(id, world.workspace()))
            .filter_map(|id| {
                let garment = world.get(id)?.parent()?;
                let body = world.get(garment)?.parent()?;
                (world.get(garment)?.class() == ClassName::MeshPart).then_some((id, garment, body))
            })
            .collect()
    }

    /// Steps each of `worn` by `dt` seconds and writes its corners into
    /// `world`; forgets the rest, and their shapes.
    pub(crate) fn step(&mut self, world: &mut World, worn: Vec<Worn>, dt: f64) {
        let stepped: HashSet<InstanceId> = worn.iter().map(|worn| worn.garment).collect();
        let gone: Vec<InstanceId> = self
            .sims
            .keys()
            .copied()
            .filter(|id| !stepped.contains(id))
            .collect();
        for id in gone {
            self.sims.remove(&id);
            if world.contains(id) {
                world.set_soft_shape(id, None);
            }
        }
        let workspace = world.workspace();
        let property = |name| world.get(workspace).and_then(|w| w.property(name).cloned());
        let gravity = property("Gravity")
            .and_then(|v| v.as_number())
            .unwrap_or(196.2) as f32;
        let wind = property("GlobalWind")
            .and_then(|v| v.as_vector3())
            .map_or(Vec3::ZERO, |w| Vec3::new(w.x, w.y, w.z));
        let dt = (dt as f32).clamp(0.0, LONGEST_STEP);
        for worn in worn {
            let sim = match self.sims.get_mut(&worn.garment) {
                Some(sim)
                    if sim.model_key == worn.model.key()
                        && sim.looseness == worn.settings.looseness =>
                {
                    sim
                }
                _ => {
                    let Some(sim) = Sim::new(&worn) else {
                        self.sims.remove(&worn.garment);
                        world.set_soft_shape(worn.garment, None);
                        continue;
                    };
                    self.sims.entry(worn.garment).insert_entry(sim).into_mut()
                }
            };
            let targets = sim.targets(&worn);
            if targets.len() != sim.x.len() {
                continue;
            }
            let wind = if worn.settings.wind_affected {
                wind
            } else {
                Vec3::ZERO
            };
            sim.step(&targets, &worn, Vec3::new(0.0, -gravity, 0.0), wind, dt);
            if !sim.radius.iter().any(|&r| r > 0.0) {
                world.set_soft_shape(worn.garment, None);
                continue;
            }
            let points: Vec<Vector3> = sim
                .particle_of
                .iter()
                .map(|&p| {
                    let at = sim.x[p as usize];
                    Vector3::new(at.x, at.y, at.z)
                })
                .collect();
            world.set_soft_shape(
                worn.garment,
                Some(Arc::new(SoftShape {
                    points,
                    version: VERSIONS.fetch_add(1, Ordering::Relaxed),
                    columns: 0,
                })),
            );
        }
    }

    #[cfg(test)]
    pub(crate) fn sim(&self, garment: InstanceId) -> Option<&Sim> {
        self.sims.get(&garment)
    }
}

/// One garment's particles.
pub(crate) struct Sim {
    model_key: u64,
    looseness: f32,
    /// Each corner's particle: the corners of each primitive in turn.
    particle_of: Vec<u32>,
    /// Each particle's first corner, as (primitive, corner).
    corner_of: Vec<(usize, usize)>,
    /// Particles joined by a triangle's side, one of them free to swing.
    edges: Vec<[u32; 2]>,
    /// The particles free to swing (radius above 0).
    free: Vec<u32>,
    pub(crate) x: Vec<Vec3>,
    previous: Vec<Vec3>,
    /// How far each particle may swing from its target.
    pub(crate) radius: Vec<f32>,
}

impl Sim {
    /// The garment `worn` as particles at its targets, or `None` if it has
    /// no corners or no body to hang off.
    fn new(worn: &Worn) -> Option<Self> {
        if worn.body.is_empty() {
            return None;
        }
        let mut particles: HashMap<[u32; 3], u32> = HashMap::new();
        let mut particle_of = Vec::new();
        let mut corner_of = Vec::new();
        let mut edges = HashSet::new();
        let mut first_corner = 0;
        for (index, primitive) in worn.model.primitives.iter().enumerate() {
            for (corner, position) in primitive.positions.iter().enumerate() {
                let key = position.map(f32::to_bits);
                let particle = *particles.entry(key).or_insert_with(|| {
                    corner_of.push((index, corner));
                    corner_of.len() as u32 - 1
                });
                particle_of.push(particle);
            }
            for triangle in primitive.indices.chunks_exact(3) {
                for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                    let pa = particle_of[first_corner + triangle[a] as usize];
                    let pb = particle_of[first_corner + triangle[b] as usize];
                    if pa != pb {
                        edges.insert([pa.min(pb), pa.max(pb)]);
                    }
                }
            }
            first_corner = particle_of.len();
        }
        if corner_of.is_empty() {
            return None;
        }
        let mut edges: Vec<[u32; 2]> = edges.into_iter().collect();
        edges.sort_unstable();
        let mut sim = Self {
            model_key: worn.model.key(),
            looseness: worn.settings.looseness,
            particle_of,
            corner_of,
            edges,
            free: Vec::new(),
            x: Vec::new(),
            previous: Vec::new(),
            radius: Vec::new(),
        };
        let targets = sim.targets(worn);
        sim.radius = targets
            .iter()
            .map(|&at| swing(at, &worn.body, worn.settings.looseness))
            .collect();
        // Only edges with a free end move anything.
        sim.edges
            .retain(|&[a, b]| sim.radius[a as usize] > 0.0 || sim.radius[b as usize] > 0.0);
        sim.free = (0..targets.len() as u32)
            .filter(|&i| sim.radius[i as usize] > 0.0)
            .collect();
        sim.x = targets.clone();
        sim.previous = targets;
        Some(sim)
    }

    /// Where the body puts each particle this update, in the world.
    fn targets(&self, worn: &Worn) -> Vec<Vec3> {
        let posed: Vec<_> = (0..worn.model.primitives.len())
            .map(|index| worn.posed.primitive(&worn.model, index, 0))
            .collect();
        self.corner_of
            .iter()
            .map(|&(index, corner)| {
                let at = posed[index]
                    .positions
                    .get(corner)
                    .or_else(|| worn.model.primitives[index].positions.get(corner))
                    .copied()
                    .unwrap_or_default();
                worn.place.transform_point3(Vec3::from_array(at))
            })
            .collect()
    }

    /// One update `dt` long toward `targets`.
    fn step(&mut self, targets: &[Vec3], worn: &Worn, gravity: Vec3, wind: Vec3, dt: f32) {
        let jumped = self
            .x
            .iter()
            .zip(targets)
            .zip(&self.radius)
            .any(|((x, t), r)| (*x - *t).length() > r + JUMP);
        if jumped || dt <= 0.0 {
            for (i, &target) in targets.iter().enumerate() {
                if jumped || self.radius[i] <= 0.0 {
                    self.x[i] = target;
                    self.previous[i] = target;
                }
            }
            return;
        }
        let settings = worn.settings;
        let keep = (1.0 - settings.damping * MOST_DAMPING * dt).clamp(0.0, 1.0);
        for (((x, previous), &target), &radius) in self
            .x
            .iter_mut()
            .zip(&mut self.previous)
            .zip(targets)
            .zip(&self.radius)
        {
            if radius <= 0.0 {
                *previous = target;
                *x = target;
                continue;
            }
            let velocity = (*x - *previous) * keep;
            let pull = (wind - velocity / dt) * (WIND_PULL * dt);
            *previous = *x;
            *x += velocity + pull * dt + gravity * (dt * dt);
        }
        let share = 0.2 + 0.8 * settings.stiffness;
        // Each edge as long as the body has it now.
        let rests: Vec<f32> = self
            .edges
            .iter()
            .map(|&[a, b]| targets[a as usize].distance(targets[b as usize]))
            .collect();
        for round in 0..ROUNDS {
            for (&[a, b], &rest) in self.edges.iter().zip(&rests) {
                let (a, b) = (a as usize, b as usize);
                let (free_a, free_b) = (self.radius[a] > 0.0, self.radius[b] > 0.0);
                let between = self.x[b] - self.x[a];
                let length = between.length();
                if length < 1e-6 {
                    continue;
                }
                let fix = between * ((length - rest) / length * share);
                match (free_a, free_b) {
                    (true, true) => {
                        self.x[a] += fix * 0.5;
                        self.x[b] -= fix * 0.5;
                    }
                    (true, false) => self.x[a] += fix,
                    _ => self.x[b] -= fix,
                }
            }
            for &i in &self.free {
                let i = i as usize;
                let radius = self.radius[i];
                let off = self.x[i] - targets[i];
                let far = off.length();
                if far > radius {
                    self.x[i] = targets[i] + off * (radius / far);
                }
                // Out of the body once the cloth has moved this update.
                if round + 1 < ROUNDS {
                    continue;
                }
                for capsule in &worn.body {
                    let skin = capsule.radius + MARGIN;
                    let centre = closest(capsule, self.x[i]);
                    let out = self.x[i] - centre;
                    let gap = out.length();
                    // Only if the body itself keeps the corner outside.
                    if gap < skin
                        && (targets[i] - closest(capsule, targets[i])).length() >= skin * 0.9
                    {
                        let way = out.try_normalize().unwrap_or(targets[i] - centre);
                        self.x[i] = centre + way.normalize_or(Vec3::Y) * skin;
                    }
                }
            }
        }
    }
}

/// How far a corner at `at` may swing: by how far it hangs off `body`.
pub(crate) fn swing(at: Vec3, body: &[Capsule], looseness: f32) -> f32 {
    let gap = body
        .iter()
        .map(|capsule| (at - closest(capsule, at)).length() - capsule.radius)
        .fold(f32::INFINITY, f32::min);
    if !gap.is_finite() {
        return 0.0;
    }
    (looseness * (gap - TIGHT) * SWING_PER_GAP).clamp(0.0, looseness * MOST_SWING)
}

/// The point on `capsule`'s line nearest `at`.
fn closest(capsule: &Capsule, at: Vec3) -> Vec3 {
    let line = capsule.b - capsule.a;
    let length = line.length_squared();
    if length < 1e-12 {
        return capsule.a;
    }
    let t = ((at - capsule.a).dot(line) / length).clamp(0.0, 1.0);
    capsule.a + line * t
}
