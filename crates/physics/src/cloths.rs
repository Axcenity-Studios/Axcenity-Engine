//! Cloth (`Cloth`, advanced physics AP6): each enabled Cloth in the
//! Workspace with both Attachments is one of rapier's soft bodies, a grid
//! of particles joined by stretch and shear edges that only pull (cloth
//! folds and bunches freely) and, unless `BendStiffness` is 0, bend edges
//! two particles apart that resist folding.
//!
//! Its top edge runs from `Attachment0` to `Attachment1`. With `Pinned`
//! "Edge" every top particle is held, the half nearer each Attachment by
//! that one's part; with "Corners" only the two corners are, and the sheet
//! is made a little wider than the gap so it sags between them. A held
//! particle on an unanchored part is attached both ways (the cloth drags
//! the part), one on an anchored or held part (a character's, a pole) is
//! pinned and follows it. With `Pinned` "Edge" each column is also tethered
//! from its top so a long, heavy cloth doesn't stretch. Before each step
//! the Workspace's `GlobalWind` pushes each particle along its normal by
//! the wind's speed through the cloth there, which is what makes a flag
//! flap and a curtain billow.
//!
//! Like ropes, cloth isn't sent over the network: every device simulates
//! its own, from its held parts' motion. After the steps the particles go
//! into the World as a [`SoftShape`] a grid wide, which the scene draws.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use axcenity_core::cloth::{ClothSettings, Grid, Pinned, hang_direction, rest_points};
use axcenity_core::rope::SoftShape;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use rapier3d::dynamics::{SoftBodyBuilder, SoftBodyHandle, SoftBodyMaterial, SpringCoefficients};
use rapier3d::glamx::Vec3;
use rapier3d::pipeline::PhysicsWorld;
use rapier3d::prelude::{ActiveHooks, ColliderBuilder, RigidBodyHandle};

use crate::ropes::{
    ATTACHED_END_WEIGHT, BEND_RANGE, End, MOST_DAMPING, SOFTEST_BEND, SOFTEST_STRETCH,
    STRETCH_RANGE, VERSIONS, end_of, end_point,
};
use crate::{Body, WIND_DRAG, orientation_to_quat, to_vec3, to_vector3};

/// How much wider than the gap between its corners a Cloth pinned at its
/// corners is, so it sags between them.
const CORNER_SLACK: f32 = 1.15;
/// Tethers go from each top particle to every this many below it.
const TETHER_EVERY: usize = 4;
/// The share of the wind's push that acts along the cloth, not only
/// through it: a little, so a flag streams out downwind.
const ALONG_DRAG: f32 = 0.1;

/// One simulated Cloth.
pub(crate) struct Cloth {
    handle: SoftBodyHandle,
    built: Built,
    /// Its top particles that are pinned, with where between the ends
    /// each is held (0 at Attachment0, 1 at Attachment1).
    pins: Vec<(usize, f32)>,
    /// The cloth's area over its particles, for the wind.
    area: f32,
    moving: bool,
}

/// What a cloth's soft body was made from: when this changes it's made again.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Built {
    settings: ClothSettings,
    ends: [End; 2],
    grid: Grid,
    /// Which way it hangs from its top edge, as it was made.
    hang: Vec3,
}

impl Cloth {
    /// Its soft body with each unanchored part a top particle is attached
    /// to (see `ropes::EndBodies`).
    pub(crate) fn end_bodies(&self) -> impl Iterator<Item = (SoftBodyHandle, RigidBodyHandle)> {
        let handle = self.handle;
        self.built
            .ends
            .into_iter()
            .filter_map(move |end| match end {
                End::Body { body, .. } => Some((handle, body)),
                _ => None,
            })
    }
}

/// Makes, rebuilds and removes soft bodies to match the Cloths in `world`.
/// A cloth rebuilt with as many particles keeps where they are.
pub(crate) fn sync(
    world: &World,
    rapier: &mut PhysicsWorld,
    parts: &BTreeMap<InstanceId, Body>,
    cloths: &mut BTreeMap<InstanceId, Cloth>,
) {
    let mut wanted = BTreeMap::new();
    for id in world.all_of(ClassName::Cloth) {
        if !world.is_descendant_of(id, world.workspace()) {
            continue;
        }
        let cloth = world.get(id).expect("listed");
        let settings = ClothSettings::of(cloth);
        if !settings.enabled {
            continue;
        }
        let end = |name| end_of(world, cloth, name, parts, rapier);
        let (Some(start), Some(finish)) = (end("Attachment0"), end("Attachment1")) else {
            continue;
        };
        let (Some(a), Some(b)) = (end_point(rapier, start), end_point(rapier, finish)) else {
            continue;
        };
        let width = (b - a).length();
        if width < 1e-3 {
            continue;
        }
        let width = match settings.pinned {
            Pinned::Edge => width,
            Pinned::Corners => width * CORNER_SLACK,
        };
        let facing = facing(world, cloth.property("Attachment0")).unwrap_or(Vec3::X);
        let hang = to_vec3(hang_direction(
            to_vector3(a),
            to_vector3(b),
            to_vector3(facing),
        ));
        let built = Built {
            settings,
            ends: [start, finish],
            grid: settings.grid(width),
            hang,
        };
        wanted.insert(id, built);
    }
    cloths.retain(|id, cloth| {
        let keep = wanted.contains_key(id);
        if !keep {
            rapier.remove_soft_body(cloth.handle);
        }
        keep
    });
    for (id, built) in wanted {
        if let Some(cloth) = cloths.get(&id)
            && same(&cloth.built, &built)
            && rapier.soft_bodies.contains(cloth.handle)
        {
            continue;
        }
        let kept = cloths.remove(&id).and_then(|old| {
            let body = rapier.remove_soft_body(old.handle)?;
            let points: Vec<Vec3> = body.particle_positions().collect();
            (points.len() == built.grid.len()).then_some(points)
        });
        let cloth = make(rapier, built, kept);
        cloths.insert(id, cloth);
    }
}

/// True if a cloth built as `old` needn't be made again for `new`: the
/// same settings, ends and grid, hanging about the same way (the way only
/// matters for where it's laid out at first).
fn same(old: &Built, new: &Built) -> bool {
    old.settings == new.settings && old.ends == new.ends && old.grid == new.grid
}

/// The way the Attachment `attachment` (a property's value) faces in the
/// world: its X axis, turned by its part's `Orientation` and its own.
fn facing(world: &World, attachment: Option<&Value>) -> Option<Vec3> {
    let attachment = world.get(attachment?.as_instance()?)?;
    let part = world.get(attachment.parent()?)?;
    let turn = |instance: &axcenity_core::Instance| {
        instance
            .property("Orientation")
            .and_then(Value::as_vector3)
            .map(orientation_to_quat)
    };
    let x = turn(part)? * turn(attachment)? * Vec3::X;
    x.is_finite().then_some(x)
}

/// Makes `built`'s soft body, its particles at `kept` or else hanging flat
/// from its top edge, and holds its top edge.
fn make(rapier: &mut PhysicsWorld, built: Built, kept: Option<Vec<Vec3>>) -> Cloth {
    let settings = &built.settings;
    let grid = built.grid;
    let [a, b] = built
        .ends
        .map(|end| end_point(rapier, end).unwrap_or(Vec3::ZERO));
    let gap = (b - a).length();
    let slack = match settings.pinned {
        Pinned::Edge => 1.0,
        Pinned::Corners => CORNER_SLACK,
    };
    let edge = (b - a).try_normalize().unwrap_or(Vec3::X);
    // Laid out flat at its own size, so its edges' rest lengths are its
    // own however it starts; then put where it is.
    let du = edge * (gap * slack / (grid.across - 1) as f32);
    let dv = built.hang * (settings.height / (grid.down - 1) as f32);
    let mut builder = SoftBodyBuilder::cloth(a, du, dv, grid.across, grid.down);
    if settings.bend_stiffness <= 0.0 {
        builder.bend_edges.clear();
    }
    builder.tension_only_edges = (0..builder.edges.len() as u32).collect();
    let pins: Vec<(usize, f32)> = (0..grid.across)
        .filter(|&i| match settings.pinned {
            Pinned::Edge => true,
            Pinned::Corners => i == 0 || i + 1 == grid.across,
        })
        .map(|i| (grid.index(i, 0), i as f32 / (grid.across - 1) as f32))
        .collect();
    // The end that holds each top particle: the nearer one.
    let holder = |along: f32| built.ends[usize::from(along > 0.5)];
    if settings.pinned == Pinned::Edge {
        let mut tethers = Vec::new();
        for i in 0..grid.across {
            for j in (2..grid.down).filter(|j| j % TETHER_EVERY == 0 || j + 1 == grid.down) {
                tethers.push([grid.index(i, 0) as u32, grid.index(i, j) as u32]);
            }
        }
        let (first, added) = (builder.edges.len() as u32, tethers.len() as u32);
        builder = builder.add_edges(tethers);
        builder.tension_only_edges.extend(first..first + added);
    }
    let spacing = du.length().min(dv.length());
    builder = builder
        .masses(masses(&built, &pins, &holder))
        .particle_radius((settings.thickness / 2.0).max(spacing * 0.15))
        .linear_damping(settings.damping * MOST_DAMPING)
        .material(material(settings));
    builder = if settings.can_collide {
        builder.surface_collider(
            ColliderBuilder::ball(settings.thickness / 2.0)
                .friction(0.6)
                .active_hooks(ActiveHooks::FILTER_CONTACT_PAIRS),
        )
    } else {
        builder.no_surface_collider()
    };
    let pinned: Vec<u32> = pins
        .iter()
        .filter(|&&(_, along)| holder(along).pinned())
        .map(|&(particle, _)| particle as u32)
        .collect();
    let handle = rapier.insert_soft_body(builder.pinned_particles(pinned));
    let positions = kept.unwrap_or_else(|| {
        rest_points(
            to_vector3(a),
            to_vector3(b),
            to_vector3(built.hang),
            settings.height,
            grid,
        )
        .into_iter()
        .map(to_vec3)
        .collect()
    });
    let PhysicsWorld {
        soft_bodies,
        bodies,
        ..
    } = rapier;
    if let Some(soft) = soft_bodies.get_mut(handle) {
        for (i, &at) in positions.iter().enumerate() {
            soft.set_particle_position(i, at);
        }
        for &(particle, along) in &pins {
            if let End::Body { body, .. } = holder(along) {
                // On its edge exactly, whatever was kept.
                soft.set_particle_position(particle, a.lerp(b, along));
                soft.attach_particle(particle, body, bodies);
            }
        }
    }
    Cloth {
        handle,
        built,
        pins,
        area: gap * slack * settings.height / grid.len() as f32,
        moving: true,
    }
}

/// Each particle's mass: the cloth's shared evenly, but a top particle
/// attached to an unanchored part weighs [`ATTACHED_END_WEIGHT`] times as
/// much, so the solver keeps it on the part.
fn masses(built: &Built, pins: &[(usize, f32)], holder: &dyn Fn(f32) -> End) -> Vec<f32> {
    let mut shares = vec![1.0; built.grid.len()];
    for &(particle, along) in pins {
        if matches!(holder(along), End::Body { .. }) {
            shares[particle] = ATTACHED_END_WEIGHT;
        }
    }
    let total: f32 = shares.iter().sum();
    shares
        .into_iter()
        .map(|share| built.settings.mass * share / total)
        .collect()
}

/// The stiffness a cloth's settings give its edges, as a rope's.
fn material(settings: &ClothSettings) -> SoftBodyMaterial {
    let stretch = SOFTEST_STRETCH * STRETCH_RANGE.powf(settings.stiffness);
    let bend = SOFTEST_BEND * BEND_RANGE.powf(settings.bend_stiffness);
    SoftBodyMaterial {
        edge_softness: SpringCoefficients::new(stretch, 1.0),
        bend_softness: SpringCoefficients::new(bend, 1.0),
        ..SoftBodyMaterial::default()
    }
}

/// Before a step: each pinned top particle follows its place on the edge
/// between the ends' parts, and the wind pushes each wind-affected cloth.
pub(crate) fn before_step(
    rapier: &mut PhysicsWorld,
    cloths: &BTreeMap<InstanceId, Cloth>,
    wind: Vec3,
) {
    for cloth in cloths.values() {
        let ends = cloth.built.ends.map(|end| end_point(rapier, end));
        if let [Some(a), Some(b)] = ends
            && let Some(soft) = rapier.soft_bodies.get_mut(cloth.handle)
        {
            let holder = |along: f32| cloth.built.ends[usize::from(along > 0.5)];
            for &(particle, along) in &cloth.pins {
                let at = a.lerp(b, along);
                if holder(along).pinned() && soft.particle_position(particle) != at {
                    soft.set_particle_kinematic_target(particle, at);
                }
            }
        }
        if !cloth.built.settings.wind_affected {
            continue;
        }
        let Some(soft) = rapier.soft_bodies.get_mut(cloth.handle) else {
            continue;
        };
        if wind == Vec3::ZERO {
            if cloth.moving {
                soft.reset_forces(false);
            }
            continue;
        }
        let grid = cloth.built.grid;
        let points: Vec<Vec3> = soft.particle_positions().collect();
        if points.len() != grid.len() {
            continue;
        }
        soft.reset_forces(false);
        for i in 0..grid.across {
            for j in 0..grid.down {
                let particle = grid.index(i, j);
                let normal = normal_at(&points, grid, i, j);
                let through = wind - soft.particle_velocity(particle);
                let push = normal * normal.dot(through) + through * ALONG_DRAG;
                soft.add_particle_force(particle, push * (WIND_DRAG * cloth.area), true);
            }
        }
    }
}

/// Which way the cloth faces at its point `(i, j)`, from its neighbours.
pub(crate) fn normal_at(points: &[Vec3], grid: Grid, i: usize, j: usize) -> Vec3 {
    let at = |i: usize, j: usize| points[grid.index(i, j)];
    let across = at((i + 1).min(grid.across - 1), j) - at(i.saturating_sub(1), j);
    let down = at(i, (j + 1).min(grid.down - 1)) - at(i, j.saturating_sub(1));
    across.cross(down).try_normalize().unwrap_or(Vec3::Z)
}

/// After the frame's steps: writes each cloth's particles into `world`,
/// and forgets the shapes of cloths no longer simulated.
pub(crate) fn write(
    world: &mut World,
    rapier: &PhysicsWorld,
    cloths: &mut BTreeMap<InstanceId, Cloth>,
) {
    for id in world.all_of(ClassName::Cloth).collect::<Vec<_>>() {
        if !cloths.contains_key(&id) && world.soft_shape(id).is_some() {
            world.set_soft_shape(id, None);
        }
    }
    for (&id, cloth) in cloths.iter_mut() {
        let Some(soft) = rapier.soft_bodies.get(cloth.handle) else {
            continue;
        };
        let asleep = soft.is_sleeping();
        if asleep && !cloth.moving && world.soft_shape(id).is_some() {
            continue;
        }
        cloth.moving = !asleep;
        let points: Vec<Vector3> = soft.particle_positions().map(to_vector3).collect();
        if points.iter().any(|p| !crate::finite(*p)) {
            continue;
        }
        let shape = SoftShape {
            points,
            version: VERSIONS.fetch_add(1, Ordering::Relaxed),
            columns: cloth.built.grid.across,
        };
        world.set_soft_shape(id, Some(Arc::new(shape)));
    }
}
