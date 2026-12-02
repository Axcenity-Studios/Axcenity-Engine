//! Sliding down steep slopes (advanced physics AP2d). With `SlopeSlide`
//! on, a character standing on ground steeper than `MaxSlopeAngle` (but
//! not a wall) slides down it instead of standing still: it speeds up as
//! gravity pulls it along the slope, no faster than it walks (or runs),
//! steers across the slope but not up it, and stops sliding where the
//! ground is walkable again, keeping its speed there as momentum if it
//! has any (AP2b). Off a slope's edge it falls. Off by default: a
//! character on a steep slope stands still, as always.

use axcenity_assets::Assets;
use axcenity_core::{InstanceId, Vector3, World};
use axcenity_physics::gravity;

use crate::{Body, Fall, Limits, SKIN, flag, heading, solid_hit, walls};

/// A face whose normal points less far up than this is a wall, not a
/// slope to slide down.
const WALL: f32 = 0.1;

/// Whether controller `id` slides down steep slopes.
pub(crate) fn on(world: &World, id: InstanceId) -> bool {
    flag(world, id, "SlopeSlide")
}

/// The ground right under the middle of the body's feet, if it's too
/// steep to stand on and not a wall: its normal.
fn steep_under(world: &World, assets: &Assets, body: &Body, limits: &Limits) -> Option<Vector3> {
    let origin = Vector3::new(body.pivot_x, body.feet_y + SKIN, body.pivot_z);
    let hit = solid_hit(
        world,
        assets,
        body,
        origin,
        Vector3::new(0.0, -(4.0 * SKIN + 0.1), 0.0),
    )?;
    (hit.distance > 0.0 && !limits.walkable(hit.normal) && hit.normal.y >= WALL)
        .then_some(hit.normal)
}

/// One step of a grounded character on a steep slope: true when it slid
/// (the step's walk is done), false when the ground isn't steep and it
/// walks as usual. `wish` is the walk asked this step, `speed` its walk
/// speed (the most it slides at).
#[allow(clippy::too_many_arguments)]
pub(crate) fn slide(
    world: &mut World,
    assets: &Assets,
    body: &mut Body,
    limits: &Limits,
    fall: &mut Fall,
    (dx, dz): (f32, f32),
    speed: f32,
    dt: f32,
) -> bool {
    let steep = if fall.grounded && dt > 0.0 {
        steep_under(world, assets, body, limits)
    } else {
        None
    };
    let Some(normal) = steep else {
        if let Some(velocity) = fall.slide.take() {
            // Off the slope: what it slid at is how it goes on, if it
            // keeps its speed between steps.
            fall.run = velocity;
        }
        return false;
    };
    let Some((ux, uz)) = heading(normal.x, normal.z) else {
        return false;
    };
    // Downhill across the ground, how steep (rise over run), and gravity
    // along the slope, across the ground.
    let across = normal.x.hypot(normal.z);
    let tan = across / normal.y.max(1e-3);
    let pull = gravity(world) * across * normal.y;
    let [mut vx, mut vz] = fall.slide.unwrap_or_default();
    // Only downhill is kept: a slide that turned onto a new face goes
    // down that one.
    let down = (vx * ux + vz * uz).max(0.0) + pull * dt;
    (vx, vz) = (ux * down, uz * down);
    let fastest = speed.max(0.0);
    let len = vx.hypot(vz);
    if len > fastest && len > 0.0 {
        (vx, vz) = (vx / len * fastest, vz / len * fastest);
    }
    // It steers across the slope, never up it.
    let into = dx * ux + dz * uz;
    let (sx, sz) = (dx - into * ux, dz - into * uz);
    let (mx, mz) = (vx * dt + sx, vz * dt + sz);
    let mut pushing = crate::push::Pushing::default();
    let (mx, mz) = walls(world, assets, body, limits, &mut pushing, mx, mz);
    body.shift(world, mx, 0.0, mz);
    // Down to the slope where it is now.
    let moved = mx.hypot(mz);
    let up = limits.step + SKIN;
    let reach = up + moved * tan + limits.step + SKIN;
    let origin = Vector3::new(body.pivot_x, body.feet_y + up, body.pivot_z);
    match solid_hit(world, assets, body, origin, Vector3::new(0.0, -reach, 0.0)) {
        Some(hit) if hit.distance > 0.0 => {
            body.shift(world, 0.0, hit.position.y - body.feet_y, 0.0);
            fall.slide = Some([vx, vz]);
            fall.grounded = true;
            fall.airborne = false;
            fall.velocity = 0.0;
        }
        _ => {
            // Off its edge: it falls, going down as fast as it slid.
            fall.slide = None;
            fall.run = [vx, vz];
            fall.grounded = false;
            fall.airborne = true;
            fall.velocity = -(vx.hypot(vz) * tan);
        }
    }
    true
}
