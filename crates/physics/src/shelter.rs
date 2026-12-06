//! Shelter from the wind for WindAffected parts (climate stage 4,
//! 2026-12-06): a part behind a wall, a house or a crate upwind of it is
//! out of the wind, so the wind pushes it less, or not at all right behind
//! it. Rays cast upwind from the part's middle and top find the nearest
//! thing standing in the way; the share of the wind kept off falls from
//! whole right behind it to none [`SHELTER_REACH`] units on. The same rule
//! as the scene's shelter grid (`weather/wind_shelter.rs`), which sways plants
//! and blows leaves, so a part and a leaf beside it agree.

use std::collections::HashMap;

use rapier3d::glamx::Vec3;
use rapier3d::pipeline::PhysicsWorld;
use rapier3d::prelude::{QueryFilter, Ray, RigidBodyHandle};

/// How far downwind something shelters, in units. Must match the scene's
/// `SHELTER_REACH` (`weather/wind_shelter.rs`).
pub(crate) const SHELTER_REACH: f32 = 24.0;
/// Steps a part's shelter is kept before it's looked at again (a quarter
/// of a second at 60 steps a second).
const REFRESH_STEPS: u32 = 15;
/// The turn of the wind (its cosine) past which every part looks again.
const TURNED: f32 = 0.966;
/// A surface facing up more than this (its normal's height) is ground or
/// a slope the ray grazes, not something standing in the wind's way.
const GROUND_FACING: f32 = 0.7;

/// What a part last found upwind.
#[derive(Clone, Copy, Debug)]
struct Known {
    /// How much of the wind reaches it, 0 to 1.
    open: f32,
    /// Which way the wind blew (level, unit length) when it looked.
    heading: Vec3,
    /// Steps since it looked.
    age: u32,
}

/// Each wind-affected body's shelter from the wind.
#[derive(Debug, Default)]
pub(crate) struct Shelter {
    known: HashMap<RigidBodyHandle, Known>,
}

impl Shelter {
    /// Forgets every part's shelter, such as when the wind stops.
    pub(crate) fn clear(&mut self) {
        self.known.clear();
    }

    /// How much of `wind` reaches `body` (`half_height` units from its
    /// middle to its top), 0 to 1: looked at again every
    /// [`REFRESH_STEPS`] steps or when the wind turns.
    pub(crate) fn open(
        &mut self,
        rapier: &PhysicsWorld,
        body: RigidBodyHandle,
        half_height: f32,
        wind: Vec3,
    ) -> f32 {
        let level = Vec3::new(wind.x, 0.0, wind.z);
        if level.length() < 1e-3 {
            return 1.0;
        }
        let heading = level.normalize();
        if let Some(known) = self.known.get_mut(&body)
            && known.age < REFRESH_STEPS
            && known.heading.dot(heading) >= TURNED
        {
            known.age += 1;
            return known.open;
        }
        let open = look_upwind(rapier, body, half_height, heading);
        self.known.insert(
            body,
            Known {
                open,
                heading,
                age: 0,
            },
        );
        open
    }

    /// Drops the bodies that are gone.
    pub(crate) fn forget_removed(&mut self, rapier: &PhysicsWorld) {
        self.known
            .retain(|&handle, _| rapier.bodies.get(handle).is_some());
    }
}

/// Casts upwind (against `heading`) from `body`'s middle and its top:
/// how much of the wind gets past what the rays meet first.
fn look_upwind(
    rapier: &PhysicsWorld,
    body: RigidBodyHandle,
    half_height: f32,
    heading: Vec3,
) -> f32 {
    let Some(at) = rapier.bodies.get(body).map(|body| body.translation()) else {
        return 1.0;
    };
    let filter = QueryFilter::default()
        .exclude_rigid_body(body)
        .exclude_sensors();
    let queries = rapier.broad_phase.as_query_pipeline(
        rapier.narrow_phase.query_dispatcher(),
        &rapier.bodies,
        &rapier.colliders,
        filter,
    );
    let mut kept = 0.0f32;
    for lift in [0.0, half_height.max(0.0)] {
        let ray = Ray::new(at + Vec3::Y * lift, -heading);
        if let Some((_, hit)) = queries.cast_ray_and_get_normal(&ray, SHELTER_REACH, true)
            && hit.normal.y.abs() < GROUND_FACING
        {
            kept = kept.max(1.0 - hit.time_of_impact / SHELTER_REACH);
        }
    }
    1.0 - kept.clamp(0.0, 1.0)
}
