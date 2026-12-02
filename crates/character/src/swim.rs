//! Swimming (advanced physics AP1d, `docs/architecture/water.md`). In
//! swimmable water at its chest (`SwimDepth` of its height above its
//! feet) a character swims instead of walking: across at `SwimSpeed`, up
//! with Jump and down with Crouch at `SwimVerticalSpeed`, and otherwise
//! toward its swimming line, where the surface is at its chest. The water
//! slows a fall into it and carries a swimmer with its current. It steps
//! up onto what it meets as it walks, so it walks out up a bank; at the
//! surface, Jump leaps out as from the ground. Still a ray-probe
//! controller (ADR-0007), time-based like falling.

use axcenity_assets::Assets;
use axcenity_core::water::{WaterBodies, WaterSample};
use axcenity_core::{InstanceId, Vector3, World};
use axcenity_physics::GRAVITY;

use crate::{Body, Fall, Limits, MAX_SLICE, MAX_SLICES, SKIN, heading, landing_hit, number};
use crate::{solid_hit, walls};

/// How quickly a swimmer's rise or sink closes on the one it's asked for,
/// a second, at `FluidDrag` 1: a fall into water slows to a swim within
/// half a second.
const SWIM_RESPONSE: f32 = 6.0;
/// Above this many units a second off what it's asked for, the water
/// holds a swimmer back harder (as the square of its speed), so a fall
/// from high up stops within a few units instead of at the bottom.
const SPLASH_SPEED: f32 = 10.0;
/// The least `FluidDrag` counts as, so water with none still lets a
/// swimmer steer up and down.
const LEAST_DRAG: f32 = 0.25;
/// How fast a swimmer with no key held drifts to its swimming line, a
/// second per unit away (no faster than `SwimVerticalSpeed`).
const FLOAT_PULL: f32 = 4.0;
/// A swimmer keeps swimming until its chest is this share of its height
/// above the surface, so one at its swimming line doesn't flicker in and
/// out, and one walking up a bank leaves the water once clear of it.
const STAY_SLACK: f32 = 0.1;
/// Within this of its swimming line, a swimmer is at the surface: Jump
/// leaps out from there.
const LEAP_REACH: f32 = 0.05;

/// How one controller swims, read from its properties each step.
pub(crate) struct Stroke {
    /// `SwimDepth`, 0 to 1.
    pub(crate) depth: f32,
    /// `SwimSpeed` and `SwimVerticalSpeed`, units a second.
    pub(crate) speed: f32,
    pub(crate) vertical: f32,
}

impl Stroke {
    pub(crate) fn read(world: &World, id: InstanceId) -> Self {
        Self {
            depth: number(world, id, "SwimDepth")
                .unwrap_or(0.7)
                .clamp(0.0, 1.0),
            speed: number(world, id, "SwimSpeed").unwrap_or(12.0).max(0.0),
            vertical: number(world, id, "SwimVerticalSpeed")
                .unwrap_or(8.0)
                .max(0.0),
        }
    }
}

/// The swimmable water `body` swims in, if it's deep enough at its chest:
/// `standing` is its standing height (a crouched body's before its
/// crouch). A body rising from a jump or a leap out doesn't start
/// swimming until it comes down.
pub(crate) fn water_for(
    water: &WaterBodies,
    body: &Body,
    standing: f32,
    stroke: &Stroke,
    fall: &Fall,
) -> Option<WaterSample> {
    if water.is_empty() || (!fall.swimming && fall.velocity > 0.0) {
        return None;
    }
    let slack = if fall.swimming {
        STAY_SLACK * standing
    } else {
        0.0
    };
    let chest = Vector3::new(
        body.pivot_x,
        body.feet_y + stroke.depth * standing - slack,
        body.pivot_z,
    );
    water.at(chest).filter(|sample| sample.physics.swimmable)
}

/// One step of a swimmer: across by `(dx, dz)` and the water's current,
/// stepping up onto what it meets, then up or down: `rise` 1 (Jump) up to
/// the surface, -1 (Crouch) down, 0 to its swimming line. Jump at the
/// surface leaps out with the jump's speed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn swim(
    world: &mut World,
    assets: &Assets,
    body: &mut Body,
    limits: &Limits,
    fall: &mut Fall,
    water: &WaterSample,
    stroke: &Stroke,
    (dx, dz): (f32, f32),
    rise: f32,
    dt: f32,
) {
    fall.swimming = true;
    fall.climb = None;
    fall.grounded = false;
    fall.airborne = false;
    fall.landed = None;
    let current = water.physics.current;
    let (dx, dz) = (dx + current.x * dt, dz + current.z * dt);
    let slices = (dx.hypot(dz) / MAX_SLICE).ceil().clamp(1.0, MAX_SLICES);
    // Swimming doesn't push what floats yet (AP2a pushes on foot).
    let mut pushing = crate::push::Pushing::default();
    for _ in 0..slices as usize {
        let (sx, sz) = walls(
            world,
            assets,
            body,
            limits,
            &mut pushing,
            dx / slices,
            dz / slices,
        );
        body.shift(world, sx, 0.0, sz);
        if let Some(up) = climb(world, assets, body, limits, heading(sx, sz)) {
            body.shift(world, 0.0, up, 0.0);
        }
    }
    // Where its feet are when the surface is at its chest.
    let line = water.surface - stroke.depth * body.height;
    let target = if rise > 0.0 {
        stroke.vertical
    } else if rise < 0.0 {
        -stroke.vertical
    } else {
        ((line - body.feet_y) * FLOAT_PULL).clamp(-stroke.vertical, stroke.vertical)
    };
    if rise > 0.0 && body.feet_y >= line - LEAP_REACH && limits.jump_height > 0.0 {
        // At the surface, Jump leaps out, as from the ground.
        fall.velocity = (2.0 * GRAVITY * limits.jump_height).sqrt();
        fall.swimming = false;
        fall.airborne = true;
        return;
    }
    let drag = water.physics.drag.max(LEAST_DRAG);
    let hard = ((fall.velocity - target).abs() / SPLASH_SPEED).max(1.0);
    let response = 1.0 - (-SWIM_RESPONSE * drag * hard * dt).exp();
    fall.velocity += (target - fall.velocity) * response;
    let mut dy = fall.velocity * dt;
    if dy > 0.0 {
        // No higher than its swimming line, nor through a ceiling.
        let room = (line - body.feet_y).max(0.0);
        let origin = Vector3::new(body.pivot_x, body.feet_y + body.height - SKIN, body.pivot_z);
        let ceiling = solid_hit(
            world,
            assets,
            body,
            origin,
            Vector3::new(0.0, dy + SKIN, 0.0),
        )
        .map(|hit| (hit.distance - 2.0 * SKIN).max(0.0));
        let most = ceiling.map_or(room, |ceiling| ceiling.min(room));
        if dy > most {
            dy = most;
            fall.velocity = if dt > 0.0 { dy / dt } else { 0.0 };
        }
    } else if dy < 0.0 {
        // Down to the bottom, and no further.
        let mut bottom: Option<f32> = None;
        for (x, z) in body.ground_points(None) {
            let origin = Vector3::new(x, body.feet_y + SKIN, z);
            let direction = Vector3::new(0.0, dy - SKIN, 0.0);
            if let Some(hit) = landing_hit(world, assets, body, origin, direction, limits.step) {
                let to = hit.position.y - body.feet_y;
                bottom = Some(bottom.map_or(to, |bottom| bottom.max(to)));
            }
        }
        if let Some(to) = bottom {
            dy = to.max(dy);
            fall.velocity = 0.0;
        }
    }
    body.shift(world, 0.0, dy, 0.0);
}

/// How far up to lift the feet onto walkable ground they've reached, no
/// higher than a step: a swimmer meeting a bank or a ledge walks up it.
fn climb(
    world: &World,
    assets: &Assets,
    body: &Body,
    limits: &Limits,
    ahead: Option<(f32, f32)>,
) -> Option<f32> {
    let up = limits.step + SKIN;
    let mut best: Option<f32> = None;
    for (x, z) in body.ground_points(ahead) {
        let origin = Vector3::new(x, body.feet_y + up, z);
        let Some(hit) = solid_hit(world, assets, body, origin, Vector3::new(0.0, -up, 0.0)) else {
            continue;
        };
        let dy = hit.position.y - body.feet_y;
        if hit.distance > 0.0 && dy > 0.0 && dy <= limits.step && limits.walkable(hit.normal) {
            best = Some(best.map_or(dy, |best| best.max(dy)));
        }
    }
    best
}
