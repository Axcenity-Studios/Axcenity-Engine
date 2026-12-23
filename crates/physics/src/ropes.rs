//! Ropes and cords (`Rope`, advanced physics AP6): each enabled Rope in the
//! Workspace is one of rapier's soft bodies, a chain of particles joined by
//! stretch edges and, for stiffer cords, bend edges one particle apart.
//!
//! An end on a part is attached to that part's body with a two-way
//! constraint, so a rope holds up, drags and swings what hangs on it, and
//! an anchored part holds its end still (and carries it along when a
//! script moves it). A rope with `CanCollide` collides through its
//! segments (a wire), so it rests on and wraps over parts and terrain.
//! The Workspace's `GlobalWind` blows each particle by its share of the
//! rope's side, as it blows parts (see [`WIND_DRAG`]).
//!
//! After its steps physics writes each rope's particles into the World as
//! a [`SoftShape`] (`World::set_soft_shape`), which the scene draws. Every
//! device simulates its own ropes: nothing about them is sent, only their
//! ends' parts, whose motion is.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axcenity_core::rope::{RopeSettings, SoftShape, rest_points};
use axcenity_core::{ClassName, Instance, InstanceId, Value, Vector3, World};
use rapier3d::dynamics::{SoftBodyBuilder, SoftBodyHandle, SoftBodyMaterial, SpringCoefficients};
use rapier3d::glamx::Vec3;
use rapier3d::math::Pose;
use rapier3d::pipeline::PhysicsWorld;
use rapier3d::prelude::{ActiveHooks, ColliderBuilder, PairFilterContext, RigidBodyHandle};

use crate::joints::attachment_on_part;
use crate::{Body, WIND_DRAG, orientation_to_quat, to_vec3, to_vector3};

/// How fast a rope's stretch edges spring back, in Hz, at `Stiffness` 0
/// (a bungee), growing by [`STRETCH_RANGE`] times at 1, where rapier's
/// solver can't be any stiffer.
pub(crate) const SOFTEST_STRETCH: f32 = 1.5;
pub(crate) const STRETCH_RANGE: f32 = 2000.0;
/// Likewise for its bend edges, from `BendStiffness` just above 0 to 1 (a
/// stiff cable). At 0 it has none.
pub(crate) const SOFTEST_BEND: f32 = 0.3;
pub(crate) const BEND_RANGE: f32 = 300.0;
/// How much of its speed a particle loses a second at `Damping` 1.
pub(crate) const MOST_DAMPING: f32 = 4.0;
/// Tethers go from a pinned end to every this many particles.
const TETHER_EVERY: u32 = 4;
/// How many particles' worth of the rope's mass an end attached to an
/// unanchored part takes.
pub(crate) const ATTACHED_END_WEIGHT: f32 = 8.0;

/// Gives each written shape its own version.
pub(crate) static VERSIONS: AtomicU64 = AtomicU64::new(1);

/// One simulated Rope.
pub(crate) struct Rope {
    handle: SoftBodyHandle,
    built: Built,
    /// False once its shape was written while it slept, so a sleeping
    /// rope isn't written again every frame.
    moving: bool,
}

/// What a rope's soft body was made from: when this changes it's made again.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Built {
    settings: RopeSettings,
    ends: [Option<End>; 2],
}

/// Where one end of a rope is held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum End {
    /// On an unanchored part's body, at this point in the body's own
    /// space: attached both ways, so the rope pulls the part.
    Body { body: RigidBodyHandle, local: Vec3 },
    /// On an anchored (or held) part's body, at this point in its space:
    /// the end particle is pinned there and follows the part if it moves.
    Pinned { body: RigidBodyHandle, local: Vec3 },
    /// Still, here in the world: on a part physics has no body for.
    Fixed(Vec3),
}

impl End {
    /// True if the end particle is pinned rather than attached.
    pub(crate) fn pinned(self) -> bool {
        !matches!(self, End::Body { .. })
    }
}

/// Each rope's (and cloth's) soft body with the bodies its ends are
/// attached to, in order. A rope doesn't collide with those: its end sits on the part's
/// surface, so the part would push it off its own attachment. It still
/// collides with every other part, an end part's welded neighbours too
/// only if they're another body.
#[derive(Default)]
pub(crate) struct EndBodies(Vec<(SoftBodyHandle, RigidBodyHandle)>);

impl EndBodies {
    pub(crate) fn of(
        ropes: &BTreeMap<InstanceId, Rope>,
        cloths: &BTreeMap<InstanceId, crate::cloths::Cloth>,
    ) -> Self {
        let mut pairs: Vec<_> = ropes
            .values()
            .flat_map(|rope| {
                rope.built.ends.iter().filter_map(move |end| match end {
                    Some(End::Body { body, .. }) => Some((rope.handle, *body)),
                    _ => None,
                })
            })
            .chain(cloths.values().flat_map(crate::cloths::Cloth::end_bodies))
            .collect();
        pairs.sort_unstable_by_key(|&(soft, body)| {
            (soft.0.into_raw_parts(), body.0.into_raw_parts())
        });
        pairs.dedup();
        Self(pairs)
    }

    /// True if the pair in `context` is a rope and a body at its end.
    pub(crate) fn skips(&self, context: &PairFilterContext) -> bool {
        if self.0.is_empty() {
            return false;
        }
        let soft_of = |collider| {
            context
                .colliders
                .get(collider)?
                .deformable_mesh_ref()
                .map(|mesh| mesh.body)
        };
        let ends = |soft: Option<SoftBodyHandle>, body: Option<RigidBodyHandle>| {
            let (Some(soft), Some(body)) = (soft, body) else {
                return false;
            };
            self.0
                .binary_search_by_key(
                    &(soft.0.into_raw_parts(), body.0.into_raw_parts()),
                    |&(s, b)| (s.0.into_raw_parts(), b.0.into_raw_parts()),
                )
                .is_ok()
        };
        ends(soft_of(context.collider1), context.rigid_body2)
            || ends(soft_of(context.collider2), context.rigid_body1)
    }
}

/// The enabled Ropes in the Workspace with at least `Attachment0`, by ID.
fn ropes(world: &World) -> Vec<InstanceId> {
    world
        .all_of(ClassName::Rope)
        .filter(|&id| world.is_descendant_of(id, world.workspace()))
        .collect()
}

/// Makes, rebuilds and removes soft bodies to match the Ropes in `world`.
/// A rope rebuilt (its settings or the bodies at its ends changed) keeps
/// where its particles are, if it still has as many.
pub(crate) fn sync(
    world: &World,
    rapier: &mut PhysicsWorld,
    parts: &BTreeMap<InstanceId, Body>,
    ropes_now: &mut BTreeMap<InstanceId, Rope>,
) {
    let mut wanted = BTreeMap::new();
    for id in ropes(world) {
        let rope = world.get(id).expect("listed");
        let settings = RopeSettings::of(rope);
        if !settings.enabled {
            continue;
        }
        let end = |name| end_of(world, rope, name, parts, rapier);
        let Some(start) = end("Attachment0") else {
            continue;
        };
        let built = Built {
            settings,
            ends: [Some(start), end("Attachment1")],
        };
        wanted.insert(id, built);
    }
    ropes_now.retain(|id, rope| {
        let keep = wanted.contains_key(id);
        if !keep {
            rapier.remove_soft_body(rope.handle);
        }
        keep
    });
    for (id, built) in wanted {
        if let Some(rope) = ropes_now.get(&id)
            && rope.built == built
            && rapier.soft_bodies.contains(rope.handle)
        {
            continue;
        }
        // Where its particles are now, if it's being rebuilt.
        let kept = ropes_now.remove(&id).and_then(|old| {
            let body = rapier.remove_soft_body(old.handle)?;
            let points: Vec<Vec3> = body.particle_positions().collect();
            (points.len() == built.settings.points).then_some(points)
        });
        let handle = make(rapier, &built, kept);
        ropes_now.insert(
            id,
            Rope {
                handle,
                built,
                moving: true,
            },
        );
    }
}

/// Where the Attachment named by `rope`'s (or a cloth's) property `name`
/// holds it.
pub(crate) fn end_of(
    world: &World,
    rope: &Instance,
    name: &str,
    parts: &BTreeMap<InstanceId, Body>,
    rapier: &PhysicsWorld,
) -> Option<End> {
    let attachment = rope.property(name)?.as_instance()?;
    let (part, local) = attachment_on_part(world, attachment)?;
    if let Some(body) = parts.get(&part)
        && let Some(rigid) = rapier.bodies.get(body.body)
    {
        let local = (body.offset * local).translation;
        let body = body.body;
        return Some(if rigid.is_dynamic() {
            End::Body { body, local }
        } else {
            End::Pinned { body, local }
        });
    }
    let instance = world.get(part)?;
    let vector = |name| instance.property(name).and_then(Value::as_vector3);
    let pose = Pose::from_parts(
        to_vec3(vector("Position")?),
        orientation_to_quat(vector("Orientation")?),
    );
    let at = (pose * local).translation;
    at.is_finite().then_some(End::Fixed(at))
}

/// Where `end` is in the world now.
pub(crate) fn end_point(rapier: &PhysicsWorld, end: End) -> Option<Vec3> {
    match end {
        End::Body { body, local } | End::Pinned { body, local } => {
            Some(rapier.bodies.get(body)?.position() * local)
        }
        End::Fixed(at) => Some(at),
    }
}

/// Makes `built`'s soft body, its particles at `kept` or else hanging at
/// rest between its ends, and holds its ends.
fn make(rapier: &mut PhysicsWorld, built: &Built, kept: Option<Vec<Vec3>>) -> SoftBodyHandle {
    let settings = &built.settings;
    let count = settings.points;
    let ends = built
        .ends
        .map(|end| end.and_then(|end| end_point(rapier, end)));
    let start = ends[0].unwrap_or(Vec3::ZERO);
    let positions = kept.unwrap_or_else(|| {
        rest_points(
            to_vector3(start),
            ends[1].map(to_vector3),
            settings.length,
            count,
        )
        .into_iter()
        .map(to_vec3)
        .collect()
    });
    // Built laid out straight, Length long, so each edge's rest length is
    // its share of Length however tight or slack the rope starts; then
    // the particles are put where they are.
    let toward = ends[1]
        .map(|end| end - start)
        .filter(|way| way.length() > 1e-4)
        .map_or(Vec3::NEG_Y, Vec3::normalize);
    let segment = settings.length / (count - 1) as f32;
    let laid_out: Vec<Vec3> = (0..count)
        .map(|i| start + toward * (segment * i as f32))
        .collect();
    let last = count as u32 - 1;
    let edges: Vec<[u32; 2]> = (0..last).map(|i| [i, i + 1]).collect();
    let mut builder = SoftBodyBuilder::new(laid_out)
        .edges(edges.clone())
        .particle_radius(settings.thickness / 2.0)
        .masses(masses(built, count))
        .linear_damping(settings.damping * MOST_DAMPING)
        .material(material(settings));
    if settings.bend_stiffness > 0.0 {
        builder = builder.bend_edges((0..last.saturating_sub(1)).map(|i| [i, i + 2]).collect());
    }
    // Each stretch edge is as long as its share of Length, whatever the
    // gap the particles start in, and slack doesn't push back: only the
    // bend edges (a cable's) resist folding.
    builder.tension_only_edges = (0..edges.len() as u32).collect();
    builder = if settings.can_collide {
        builder.wire(edges).surface_collider(
            ColliderBuilder::ball(settings.thickness / 2.0)
                .friction(0.6)
                // So it can leave out the parts at its ends (`EndBodies`).
                .active_hooks(ActiveHooks::FILTER_CONTACT_PAIRS),
        )
    } else {
        builder.no_surface_collider()
    };
    let pinned: Vec<u32> = built
        .ends
        .iter()
        .zip([0, last])
        .filter(|(end, _)| end.is_some_and(End::pinned))
        .map(|(_, particle)| particle)
        .collect();
    // Tethers from each pinned end to every particle, as long as the rope
    // between them, that only pull (long-range attachments): a light rope
    // holding up a heavy part would otherwise stretch, since the solver
    // passes the weight down a long chain of light particles.
    for &end in &pinned {
        let tethers: Vec<[u32; 2]> = (0..count as u32)
            .filter(|&i| {
                i.abs_diff(end) > 1
                    && (i.abs_diff(end) % TETHER_EVERY == 0 || i == 0 || i + 1 == count as u32)
            })
            .map(|i| [end.min(i), end.max(i)])
            .collect();
        let (first, added) = (builder.edges.len() as u32, tethers.len() as u32);
        builder = builder.add_edges(tethers);
        builder.tension_only_edges.extend(first..first + added);
    }
    let handle = rapier.insert_soft_body(builder.pinned_particles(pinned));
    let PhysicsWorld {
        soft_bodies,
        bodies,
        ..
    } = rapier;
    if let Some(soft) = soft_bodies.get_mut(handle) {
        for (i, &at) in positions.iter().enumerate() {
            soft.set_particle_position(i, at);
        }
        for (end, particle) in built.ends.iter().zip([0, last as usize]) {
            if let (Some(End::Body { body, .. }), Some(at)) = (end, ends[particle.min(1)]) {
                // On the attachment exactly, whatever was kept.
                soft.set_particle_position(particle, at);
                soft.attach_particle(particle, *body, bodies);
            }
        }
    }
    handle
}

/// Each particle's mass: the rope's shared evenly, but an end attached
/// to an unanchored part weighs [`ATTACHED_END_WEIGHT`] times as much (and
/// the rest a little less), so the solver keeps it on the part.
fn masses(built: &Built, count: usize) -> Vec<f32> {
    let attached = |end: Option<End>| matches!(end, Some(End::Body { .. }));
    let heavy = [attached(built.ends[0]), attached(built.ends[1])];
    let shares: Vec<f32> = (0..count)
        .map(|i| {
            let end = (i == 0 && heavy[0]) || (i == count - 1 && heavy[1]);
            if end { ATTACHED_END_WEIGHT } else { 1.0 }
        })
        .collect();
    let total: f32 = shares.iter().sum();
    shares
        .into_iter()
        .map(|share| built.settings.mass * share / total)
        .collect()
}

/// The stiffness a rope's settings give its edges.
fn material(settings: &RopeSettings) -> SoftBodyMaterial {
    let stretch = SOFTEST_STRETCH * STRETCH_RANGE.powf(settings.stiffness);
    let bend = SOFTEST_BEND * BEND_RANGE.powf(settings.bend_stiffness);
    SoftBodyMaterial {
        edge_softness: SpringCoefficients::new(stretch, 1.0),
        bend_softness: SpringCoefficients::new(bend, 1.0),
        ..SoftBodyMaterial::default()
    }
}

/// Before a step: each pinned end follows its part, and the wind pushes
/// each wind-affected rope's particles, in place of the last step's push.
pub(crate) fn before_step(
    rapier: &mut PhysicsWorld,
    ropes: &BTreeMap<InstanceId, Rope>,
    wind: Vec3,
) {
    for rope in ropes.values() {
        let last = rope.built.settings.points - 1;
        for (end, particle) in rope.built.ends.iter().zip([0, last]) {
            if let Some(End::Pinned { body, local }) = *end
                && let Some(at) = rapier.bodies.get(body).map(|b| b.position() * local)
                && let Some(soft) = rapier.soft_bodies.get_mut(rope.handle)
                && soft.particle_position(particle) != at
            {
                soft.set_particle_kinematic_target(particle, at);
            }
        }
        let settings = &rope.built.settings;
        if !settings.wind_affected {
            continue;
        }
        let Some(soft) = rapier.soft_bodies.get_mut(rope.handle) else {
            continue;
        };
        if wind == Vec3::ZERO {
            if rope.moving {
                soft.reset_forces(false);
            }
            continue;
        }
        // Each particle's share of the rope's side facing the wind.
        let count = soft.num_particles();
        let area = settings.thickness * settings.length / count as f32;
        soft.reset_forces(false);
        for i in 0..count {
            let velocity = soft.particle_velocity(i);
            soft.add_particle_force(i, (wind - velocity) * (WIND_DRAG * area), true);
        }
    }
}

/// After the frame's steps: writes each rope's particles into `world`,
/// and forgets the shapes of ropes no longer simulated.
pub(crate) fn write(
    world: &mut World,
    rapier: &PhysicsWorld,
    ropes: &mut BTreeMap<InstanceId, Rope>,
) {
    for id in world.all_of(ClassName::Rope).collect::<Vec<_>>() {
        if !ropes.contains_key(&id) && world.soft_shape(id).is_some() {
            world.set_soft_shape(id, None);
        }
    }
    for (&id, rope) in ropes.iter_mut() {
        let Some(soft) = rapier.soft_bodies.get(rope.handle) else {
            continue;
        };
        let asleep = soft.is_sleeping();
        if asleep && !rope.moving && world.soft_shape(id).is_some() {
            continue;
        }
        rope.moving = !asleep;
        let points: Vec<Vector3> = soft.particle_positions().map(to_vector3).collect();
        if points.iter().any(|p| !crate::finite(*p)) {
            continue;
        }
        let shape = SoftShape {
            points,
            version: VERSIONS.fetch_add(1, Ordering::Relaxed),
            columns: 0,
        };
        world.set_soft_shape(id, Some(Arc::new(shape)));
    }
}
