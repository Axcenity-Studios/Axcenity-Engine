//! Blasts (destruction D3): `Physics::blast` (a script's
//! `workspace:Blast(position, radius, force)`) breaks and throws what is
//! around a point. Every Fracture's part within `radius` is hit, harder the
//! nearer it is (`force` at the middle, nothing at `radius`): a Progressive
//! one's pieces take that as damage, as from a hit, and what it lets go is
//! thrown away from the blast; a Shatter one shatters when the force over
//! its part's mass passes its `Threshold`, as a hit that fast would. Then
//! every loose body within `radius` is pushed away from the point by the
//! same falling-off force, at most [`MAX_PUSH_SPEED`].
//!
//! Last, what rested on what the blast broke away falls
//! ([`crate::held`]): a roof on blown-out walls, and what stood on that.

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use rapier3d::glamx::Vec3;

use crate::{Mass, Physics, fracture, held, progressive, to_vec3, to_vector3};

/// The fastest a blast throws a loose body (units a second): a light one
/// next to a big blast would otherwise fly off at hundreds.
/// What a broken-off group of a Progressive Fracture is thrown at is held
/// to it too.
pub(crate) const MAX_PUSH_SPEED: f32 = 60.0;
/// How far past a blast's radius the Fractures whose supports it may take
/// away are looked at, in units (a shed's roof over walls it blew out).
const WATCH_REACH: f32 = 24.0;
/// How many times what fell is looked under again: a roof on the walls,
/// a chimney on the roof.
const FALL_PASSES: usize = 4;

impl Physics {
    /// A blast at `point` reaching `radius` units with `force` (mass times
    /// units a second) at its middle: see the module. Returns how many
    /// Fractures it broke or damaged. The pieces and pushes join the
    /// simulation at the next step.
    pub fn blast(&mut self, world: &mut World, point: Vector3, radius: f32, force: f32) -> usize {
        if !crate::finite(point)
            || radius.is_nan()
            || radius <= 0.0
            || !force.is_finite()
            || force <= 0.0
        {
            return 0;
        }
        let center = to_vec3(point);
        // Where everything is now, before any of it breaks.
        self.write_to_world(world);
        let near = |at: Vec3| (1.0 - at.distance(center) / radius).clamp(0.0, 1.0);
        let fractures: Vec<(InstanceId, InstanceId)> = world
            .all_of(ClassName::Fracture)
            .filter_map(|fracture| {
                let part = world.get(fracture)?.parent()?;
                world
                    .get(part)?
                    .class()
                    .is_base_part()
                    .then_some((fracture, part))
            })
            .collect();
        // What each support near the blast rests on, before it breaks
        // anything.
        let watch = radius + WATCH_REACH;
        let holders = held::Holders::near(world, center, watch + WATCH_REACH);
        let mut watched: Vec<(InstanceId, Vec<usize>)> = Vec::new();
        for &(fracture, part) in &fractures {
            let Some((closest, _)) = closest_point(world, part, center) else {
                continue;
            };
            if closest.distance(center) > watch
                || !world.get(fracture).is_some_and(progressive::is_progressive)
            {
                continue;
            }
            let Some(state) = self.progressive_state(world, fracture) else {
                continue;
            };
            let (balls, own) = state.support_balls(world);
            let resting: Vec<usize> = balls
                .into_iter()
                .filter(|&(_, at, size, height)| holders.hold_up(at, size, height, &own))
                .map(|(index, ..)| index)
                .collect();
            if !resting.is_empty() {
                watched.push((fracture, resting));
            }
        }
        let mut hit = 0;
        for (fracture, part) in fractures {
            let Some((closest, velocity)) = closest_point(world, part, center) else {
                continue;
            };
            let reach = near(closest);
            if reach <= 0.0 {
                continue;
            }
            if world.get(fracture).is_some_and(progressive::is_progressive)
                && let Some(state) = self.progressive_state(world, fracture)
            {
                let outcome = state.hit_within(world, center, force, velocity, radius);
                if outcome.first_break {
                    self.shattered.push(fracture);
                }
                hit += 1;
                continue;
            }
            // A Shatter part breaks if the blast throws it faster than
            // its Threshold.
            let threshold = world
                .get(fracture)
                .map_or(f32::INFINITY, fracture::threshold_of);
            let mass = Mass::of(world, &self.assets, part).map_or(1.0, |mass| mass.mass.max(1e-3));
            if force * reach / mass <= threshold {
                continue;
            }
            if let Some(debris) = fracture::shatter(
                world,
                &self.assets,
                &mut self.piece_files,
                fracture,
                point,
                force * reach,
                to_vector3(velocity),
            ) {
                self.shattered.push(fracture);
                self.debris.push(debris);
                hit += 1;
            }
        }
        // Loose bodies are pushed away (pieces made now move already).
        for (_, body) in self.rapier.bodies.iter_mut() {
            if !body.is_dynamic() {
                continue;
            }
            let at = body.center_of_mass();
            let reach = near(at);
            if reach <= 0.0 {
                continue;
            }
            let away = (at - center).normalize_or(Vec3::Y);
            let push = (force * reach).min(body.mass() * MAX_PUSH_SPEED);
            body.apply_impulse(away * push, true);
        }
        self.fall_unheld(world, center, watch, &mut watched);
        self.sync_from_world(world);
        hit
    }

    /// Lets go the supports in `watched` that rested on something and now
    /// rest on nothing, again while anything falls (at most
    /// [`FALL_PASSES`] times).
    fn fall_unheld(
        &mut self,
        world: &mut World,
        center: Vec3,
        watch: f32,
        watched: &mut [(InstanceId, Vec<usize>)],
    ) {
        for _ in 0..FALL_PASSES {
            let holders = held::Holders::near(world, center, watch + WATCH_REACH);
            let mut fell = false;
            for (fracture, resting) in watched.iter_mut() {
                let Some(state) = self.progressive.get_mut(fracture) else {
                    continue;
                };
                let (balls, own) = state.support_balls(world);
                let lost: Vec<usize> = resting
                    .iter()
                    .copied()
                    .filter(|index| {
                        balls.iter().find(|(at, ..)| at == index).is_none_or(
                            |&(_, at, size, height)| !holders.hold_up(at, size, height, &own),
                        )
                    })
                    .collect();
                if lost.is_empty() {
                    continue;
                }
                resting.retain(|index| !lost.contains(index));
                let outcome = state.lose_supports(world, &lost);
                if outcome.first_break {
                    self.shattered.push(*fracture);
                }
                fell |= outcome.changed;
            }
            if !fell {
                break;
            }
        }
    }
}

/// The point of `part`'s box nearest `to`, and how the part moves.
fn closest_point(world: &World, part: InstanceId, to: Vec3) -> Option<(Vec3, Vec3)> {
    let instance = world.get(part)?;
    let vector = |name| instance.property(name).and_then(Value::as_vector3);
    let (position, size) = (to_vec3(vector("Position")?), to_vec3(vector("Size")?));
    let turn = crate::orientation_to_quat(vector("Orientation").unwrap_or_default());
    let local = turn.inverse() * (to - position);
    let half = size.abs() / 2.0;
    let closest = position + turn * local.clamp(-half, half);
    let velocity = vector("AssemblyLinearVelocity").map_or(Vec3::ZERO, to_vec3);
    Some((closest, velocity))
}
