//! Wall jumps (advanced physics AP2d). With `WallJump` on, Jump pressed in
//! the air beside a wall (anything upright too steep to walk on, within a
//! grab's reach of the body's side) launches the character as a jump from
//! the ground does and kicks it away from the wall at its walking speed.
//! The kick fades over about half a second, and the character's own walk
//! and the kick together never go faster than it walks, so the server's
//! speed check holds. A wall jump counts as the first jump again, so with
//! `MaxJumps` 2 a double jump follows it. Off by default.

use axcenity_assets::Assets;
use axcenity_core::{InstanceId, Vector3, World};

use crate::climb::REACH;
use crate::{Body, Limits, flag, heading, solid_hit};

/// How fast a kick fades: this share of it a second, as an exponent.
const KICK_FADE: f32 = 4.0;
/// A kick slower than this, units a second, is over.
const KICK_DONE: f32 = 0.05;
/// A face whose normal points further up or down than this is a floor or
/// a ceiling, not a wall to jump off.
const UPRIGHT: f32 = 0.7;

/// Whether controller `id` wall jumps.
pub(crate) fn on(world: &World, id: InstanceId) -> bool {
    flag(world, id, "WallJump")
}

/// The way across the ground the nearest wall beside the body faces
/// (toward the character): rays from its middle in eight directions,
/// reaching its side and a grab's reach beyond.
pub(crate) fn wall(
    world: &World,
    assets: &Assets,
    body: &Body,
    limits: &Limits,
) -> Option<[f32; 2]> {
    let reach = body.radius + REACH;
    let origin = Vector3::new(body.pivot_x, body.feet_y + 0.5 * body.height, body.pivot_z);
    (0..8)
        .filter_map(|turn| {
            let angle = turn as f32 * std::f32::consts::FRAC_PI_4;
            let (ux, uz) = (angle.sin(), angle.cos());
            solid_hit(
                world,
                assets,
                body,
                origin,
                Vector3::new(ux * reach, 0.0, uz * reach),
            )
        })
        .filter(|hit| {
            hit.distance > 0.0 && hit.normal.y.abs() < UPRIGHT && !limits.walkable(hit.normal)
        })
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
        .and_then(|hit| heading(hit.normal.x, hit.normal.z).map(|(x, z)| [x, z]))
}

/// The move across the ground for a step with a kick going: the walk
/// asked `(dx, dz)` plus the kick, no longer than `most` (what a walk
/// goes in the step). The kick fades by the step's share.
pub(crate) fn kicked(kick: &mut [f32; 2], (dx, dz): (f32, f32), most: f32, dt: f32) -> (f32, f32) {
    if *kick == [0.0, 0.0] || dt <= 0.0 {
        return (dx, dz);
    }
    let (mut x, mut z) = (dx + kick[0] * dt, dz + kick[1] * dt);
    let len = x.hypot(z);
    if len > most && len > 0.0 {
        (x, z) = (x / len * most, z / len * most);
    }
    let fade = (-KICK_FADE * dt).exp();
    *kick = [kick[0] * fade, kick[1] * fade];
    if kick[0].hypot(kick[1]) < KICK_DONE {
        *kick = [0.0, 0.0];
    }
    (x, z)
}
