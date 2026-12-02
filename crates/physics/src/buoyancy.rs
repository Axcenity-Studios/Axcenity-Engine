//! Buoyancy and water drag (advanced physics AP1b, `docs/architecture/water.md`).
//!
//! Before each step, after the movers, every awake dynamic body whose
//! colliders reach into water ([`core::water`](axcenity_core::water)) is
//! pushed up at each of its colliders' sample points that are under the
//! surface, by the weight of the water that point stands for (Archimedes:
//! `FluidDensity × g × volume`), and slowed against the water's current.
//! Points are spread through each collider's shape once (at most
//! [`MOST_SAMPLES`] a collider) and kept while its shape is the same, so a
//! body floats level, lists toward a load and rights itself as its shape
//! says. Bodies far from any water cost one box test each.
//!
//! A body's mass is its colliders' `Density` × volume (`material.rs`), in
//! the same units as `FluidDensity`: a part less dense than the water
//! floats with that share of it under, a denser one sinks, and one as
//! dense (Plastic in fresh water) hovers.

use std::collections::HashMap;
use std::sync::Arc;

use axcenity_core::water::WaterBodies;
use rapier3d::glamx::{Mat3, Quat, Vec3};
use rapier3d::parry::bounding_volume::Aabb;
use rapier3d::parry::shape::Shape;
use rapier3d::prelude::{ColliderHandle, ColliderSet, RigidBody, RigidBodyHandle, RigidBodySet};

use crate::{STEP_SECONDS, to_vec3, to_vector3};

/// Most sample points spread through one collider.
pub(crate) const MOST_SAMPLES: usize = 27;

/// A collider's sample points, in its own space, each the middle of one
/// cell of a grid over its box and standing for an equal share of its
/// volume.
#[derive(Clone, Debug)]
struct Samples {
    /// The shape they were spread through (its address): a new shape, as
    /// a resized part gets, spreads them again.
    shape: usize,
    points: Vec<Vec3>,
    /// The volume each point stands for.
    volume: f32,
    /// A cell's size, in the collider's space: a point goes from dry to
    /// under over its cell's height in the world.
    cell: Vec3,
}

impl Samples {
    fn spread(shape: &dyn Shape, address: usize) -> Samples {
        let volume = shape.mass_properties(1.0).mass().max(0.0);
        let aabb = shape.compute_local_aabb();
        let extent = (aabb.maxs - aabb.mins).max(Vec3::splat(1e-4));
        let [nx, ny, nz] = cuts(extent);
        let cell = extent / Vec3::new(nx as f32, ny as f32, nz as f32);
        let mut all = Vec::with_capacity(nx * ny * nz);
        for k in 0..nz {
            for j in 0..ny {
                for i in 0..nx {
                    let index = Vec3::new(i as f32, j as f32, k as f32);
                    all.push(aabb.mins + cell * (index + 0.5));
                }
            }
        }
        let mut points: Vec<Vec3> = all
            .iter()
            .copied()
            .filter(|&point| shape.contains_local_point(point))
            .collect();
        // A shape too thin for any cell's middle to be in it, or one that
        // can't say what's inside (an open mesh), floats by its whole box.
        if points.is_empty() {
            points = all;
        }
        Samples {
            shape: address,
            volume: volume / points.len() as f32,
            points,
            cell,
        }
    }

    /// How tall a cell stands in the world when turned by `rotation`: the
    /// height of its box there.
    fn height(&self, rotation: Quat) -> f32 {
        let up = |axis: Vec3| (rotation * axis).y.abs();
        (up(Vec3::X) * self.cell.x + up(Vec3::Y) * self.cell.y + up(Vec3::Z) * self.cell.z)
            .max(1e-4)
    }
}

/// How many cells to cut a box of `extent` into along each axis: as near
/// cubes as can be, at most [`MOST_SAMPLES`] in all. Cut evenly, so a
/// symmetric part's points are symmetric too and it floats level.
fn cuts(extent: Vec3) -> [usize; 3] {
    let side = (extent.x * extent.y * extent.z / MOST_SAMPLES as f32).cbrt();
    let lengths = [extent.x, extent.y, extent.z];
    let mut cuts = lengths.map(|length| ((length / side).round() as usize).clamp(1, MOST_SAMPLES));
    while cuts.iter().product::<usize>() > MOST_SAMPLES {
        // Take one off the axis whose cells are the shortest.
        let axis = (0..3)
            .filter(|&axis| cuts[axis] > 1)
            .min_by(|&a, &b| {
                let cell = |axis: usize| lengths[axis] / cuts[axis] as f32;
                cell(a).total_cmp(&cell(b))
            })
            .unwrap_or(0);
        cuts[axis] -= 1;
    }
    cuts
}

/// Each collider's sample points, kept between steps.
#[derive(Default)]
pub(crate) struct Floats {
    samples: HashMap<ColliderHandle, Samples>,
}

/// How fast water slows what moves through it, per second, at
/// `FluidDrag` 1: a part floating at rest bobs back to it in about a
/// second, and a part twice as dense as water sinks at about `GRAVITY` /
/// 6 a second (1.6 m/s at 20 studs a metre), as a brick does.
pub(crate) const WATER_DRAG: f32 = 6.0;

/// What a body felt from the water in one step, summed over its points
/// under the surface, each weighted by the water it displaces, that
/// water's density and its `FluidDrag`.
#[derive(Default)]
struct Under {
    /// The points' volume under water, and all of it.
    submerged: f32,
    total: f32,
    /// Σ density × drag × volume: how hard the water holds the body.
    hold: f32,
    /// The current, weighted by `hold`.
    current: Vec3,
    /// How hard the water holds the body against turning: Σ density ×
    /// drag × volume × (|r|² 1 − r rᵀ) about its centre of mass, like an
    /// inertia of the points under.
    turn: Mat3,
    /// `FluidAngularDrag`, weighted by volume under.
    angular_drag: f32,
    /// Whether any of it is in water whose waves move what floats.
    waves: bool,
}

impl Floats {
    /// Pushes every awake dynamic body in `water` up by the water it
    /// displaces and slows it against the water, for the next step. Bodies
    /// given a force are added to `pushed`, so the step after resets it.
    pub(crate) fn apply(
        &mut self,
        water: &WaterBodies,
        gravity: Vec3,
        bodies: &mut RigidBodySet,
        colliders: &ColliderSet,
        pushed: &mut Vec<RigidBodyHandle>,
    ) {
        if water.is_empty() {
            return;
        }
        let g = gravity.length();
        let dt = STEP_SECONDS as f32;
        // Every awake body, in the order rapier keeps them (the same every
        // run). Not rapier's active set: a body added this frame isn't in
        // it until after its first step.
        for (handle, body) in bodies.iter_mut() {
            if !body.is_dynamic() || body.is_sleeping() {
                continue;
            }
            let center = body.mass_properties().world_com;
            let mut under = Under::default();
            let mut forces: Vec<(Vec3, Vec3)> = Vec::new();
            for &collider_handle in body.colliders() {
                let Some(collider) = colliders.get(collider_handle) else {
                    continue;
                };
                if !reaches_water(water, &collider.compute_aabb()) {
                    continue;
                }
                let shape = collider.shared_shape();
                let address = Arc::as_ptr(&shape.0) as *const () as usize;
                let samples = self
                    .samples
                    .entry(collider_handle)
                    .and_modify(|samples| {
                        if samples.shape != address {
                            *samples = Samples::spread(shape.as_ref(), address);
                        }
                    })
                    .or_insert_with(|| Samples::spread(shape.as_ref(), address));
                let pose = *collider.position();
                let height = samples.height(pose.rotation);
                for &local in &samples.points {
                    let point = pose * local;
                    under.total += samples.volume;
                    let Some((found, share)) = submerged(water, point, height) else {
                        continue;
                    };
                    let physics = &found.physics;
                    let displaced = samples.volume * share;
                    forces.push((Vec3::new(0.0, physics.density * g * displaced, 0.0), point));
                    let hold = physics.density * physics.drag * displaced;
                    let r = point - center;
                    under.submerged += displaced;
                    under.hold += hold;
                    under.current += to_vec3(physics.current) * hold;
                    under.turn += (Mat3::IDENTITY * r.length_squared()
                        - Mat3::from_cols(r * r.x, r * r.y, r * r.z))
                        * hold;
                    under.angular_drag += physics.angular_drag * displaced;
                    under.waves |= physics.waves;
                }
            }
            if forces.is_empty() {
                continue;
            }
            // Without waking: only awake bodies get here, and a body that
            // has come to rest floating on still water may fall asleep
            // like any other.
            for (force, point) in forces {
                body.add_force_at_point(force, point, false);
            }
            pushed.push(handle);
            slow(body, &under, dt);
            // Waves never rest, so neither does what rides them.
            if under.waves {
                body.wake_up(true);
            }
        }
    }

    /// Every sample point of the dynamic bodies' colliders that have
    /// reached water, where it is and how hard the water pushes it up
    /// (the Water overlay, AP1e). At most `most`. Read only: what the next
    /// step would push with, from where the bodies are now.
    pub(crate) fn debug_points(
        &self,
        water: &WaterBodies,
        gravity: Vec3,
        bodies: &RigidBodySet,
        colliders: &ColliderSet,
        most: usize,
    ) -> Vec<(Vec3, f32)> {
        let mut found = Vec::new();
        if water.is_empty() {
            return found;
        }
        let g = gravity.length();
        for (_, body) in bodies.iter() {
            if !body.is_dynamic() {
                continue;
            }
            for collider_handle in body.colliders() {
                let (Some(collider), Some(samples)) = (
                    colliders.get(*collider_handle),
                    self.samples.get(collider_handle),
                ) else {
                    continue;
                };
                let pose = *collider.position();
                let height = samples.height(pose.rotation);
                for &local in &samples.points {
                    if found.len() == most {
                        return found;
                    }
                    let point = pose * local;
                    let push = submerged(water, point, height).map_or(0.0, |(water, share)| {
                        water.physics.density * g * samples.volume * share
                    });
                    found.push((point, push));
                }
            }
        }
        found
    }

    /// Forgets the samples of colliders that are gone. Only colliders that
    /// reached water have any, so this is cheap every frame.
    pub(crate) fn forget_removed(&mut self, colliders: &ColliderSet) {
        if self.samples.is_empty() {
            return;
        }
        self.samples
            .retain(|&handle, _| colliders.get(handle).is_some());
    }
}

/// The water a sample point at `point` whose cell stands `height` tall
/// is in, and the share of its cell under the surface, if any of it is and
/// the water holds things up.
fn submerged(
    water: &WaterBodies,
    point: Vec3,
    height: f32,
) -> Option<(axcenity_core::water::WaterSample, f32)> {
    // Asked at the bottom of the point's cell, so a cell part out of the
    // water still finds it; at the point itself when the bottom is below a
    // volume's floor.
    let bottom = point - Vec3::new(0.0, height / 2.0, 0.0);
    let found = water
        .at(to_vector3(bottom))
        .or_else(|| water.at(to_vector3(point)))?;
    if !found.physics.buoyancy {
        return None;
    }
    // The share of the point's little cube under the surface.
    let share = ((found.surface - point.y) / height + 0.5).clamp(0.0, 1.0);
    (share > 0.0).then_some((found, share))
}

/// Slows `body` against the water it is in. Every point under drags with
/// a force against its speed through the water (`WATER_DRAG` × density ×
/// drag × volume), which slows the body's move and its turn alike, and
/// rights a listing raft no faster than its shape lets it. Solved
/// implicitly, so a light part held under (whose drag outweighs it many
/// times) stops rather than shoots back.
fn slow(body: &mut RigidBody, under: &Under, dt: f32) {
    let props = body.mass_properties();
    let inverse_mass = props.effective_inv_mass;
    let inverse_inertia = props.effective_world_inv_inertia;
    let hold = WATER_DRAG * under.hold;
    if hold > 0.0 {
        let current = under.current / under.hold;
        // Per axis, so an axis a part can't move along stays still.
        let keep = (-hold * inverse_mass * dt).exp();
        let velocity = current + (body.linvel() - current) * keep;
        body.set_linvel(velocity, false);
    }
    let turn = inverse_inertia.mul_mat(under.turn * (WATER_DRAG * dt));
    let mut spin = (Mat3::IDENTITY + turn).inverse() * body.angvel();
    if !spin.is_finite() {
        spin = body.angvel();
    }
    // FluidAngularDrag on top: spin lost per second, by the share under.
    let share = (under.submerged / under.total.max(f32::MIN_POSITIVE)).min(1.0);
    let angular_drag = under.angular_drag / under.submerged.max(f32::MIN_POSITIVE);
    body.set_angvel(spin * (-angular_drag * share * dt).exp(), false);
}

/// Each body of water's bounds, as boxes.
pub(crate) fn regions(water: &WaterBodies) -> Vec<Aabb> {
    water
        .bodies
        .iter()
        .map(|body| Aabb::new(to_vec3(body.min), to_vec3(body.max)))
        .collect()
}

/// Wakes every dynamic body with a collider in any of `regions`.
pub(crate) fn wake_in(regions: &[Aabb], bodies: &mut RigidBodySet, colliders: &ColliderSet) {
    if regions.is_empty() {
        return;
    }
    for (_, collider) in colliders.iter() {
        let Some(parent) = collider.parent() else {
            continue;
        };
        let aabb = collider.compute_aabb();
        if !regions.iter().any(|region| overlaps(region, &aabb)) {
            continue;
        }
        if let Some(body) = bodies.get_mut(parent)
            && body.is_dynamic()
            && body.is_sleeping()
        {
            body.wake_up(true);
        }
    }
}

/// Whether `aabb` (world) overlaps any body of water's bounds.
fn reaches_water(water: &WaterBodies, aabb: &Aabb) -> bool {
    water
        .bodies
        .iter()
        .any(|body| overlaps(&Aabb::new(to_vec3(body.min), to_vec3(body.max)), aabb))
}

fn overlaps(a: &Aabb, b: &Aabb) -> bool {
    a.mins.cmple(b.maxs).all() && a.maxs.cmpge(b.mins).all()
}

#[cfg(test)]
impl Floats {
    pub(crate) fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
}
