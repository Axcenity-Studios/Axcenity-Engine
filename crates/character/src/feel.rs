//! How movement feels (advanced physics AP2b): speeding up and slowing
//! down, steering in the air, coyote time, a buffered jump, more jumps in
//! the air, a jump cut short by letting go, a top falling speed and
//! slipping on slippery ground. Each is a controller property whose
//! default is what characters did before (instant speed, full steering
//! in the air, one jump, no buffer or coyote time, no cut, no top speed),
//! so a game that sets none of them moves exactly as it did.

use axcenity_core::{InstanceId, World};

use crate::{Fall, number};

/// A controller's feel settings, as its properties say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Feel {
    /// Units a second² it speeds up at toward the way it's asked to go;
    /// 0 is at once.
    acceleration: f32,
    /// Units a second² it slows at when nothing asks it to move; 0 is at
    /// once.
    deceleration: f32,
    /// 0 to 1: how much of that it gets in the air; 1 is all of it.
    air_control: f32,
    /// Seconds after walking off an edge a jump still works.
    pub(crate) coyote: f32,
    /// Seconds a Jump pressed in the air is kept for landing.
    pub(crate) buffer: f32,
    /// Jumps before landing again, the first one included.
    pub(crate) jumps: u8,
    /// 0 to 1: how much of its rising speed a jump loses when Jump is let
    /// go early.
    pub(crate) cutoff: f32,
    /// On: speeding up and slowing down scale with how much the ground
    /// grips (its friction against Plastic's 0.5), times this.
    ground_friction: f32,
}

impl Default for Feel {
    fn default() -> Self {
        Self {
            acceleration: 0.0,
            deceleration: 0.0,
            air_control: 1.0,
            coyote: 0.0,
            buffer: 0.0,
            jumps: 1,
            cutoff: 0.0,
            ground_friction: 0.0,
        }
    }
}

/// The least and most a ground's grip scales speeding up and slowing down.
const GRIP: (f32, f32) = (0.05, 2.0);
/// Plastic's friction, at which ground grips as it always did.
const PLASTIC_FRICTION: f32 = 0.5;

impl Feel {
    pub(crate) fn read(world: &World, id: InstanceId) -> Self {
        let at_least_0 = |name: &str, default: f32| {
            number(world, id, name)
                .filter(|n| n.is_finite())
                .map_or(default, |n| n.max(0.0))
        };
        let share = |name: &str, default: f32| {
            number(world, id, name)
                .filter(|n| n.is_finite())
                .map_or(default, |n| n.clamp(0.0, 1.0))
        };
        Self {
            acceleration: at_least_0("Acceleration", 0.0),
            deceleration: at_least_0("Deceleration", 0.0),
            air_control: share("AirControl", 1.0),
            coyote: at_least_0("CoyoteTime", 0.0),
            buffer: at_least_0("JumpBuffer", 0.0),
            jumps: number(world, id, "MaxJumps")
                .filter(|n| n.is_finite())
                .map_or(1, |n| n.round().clamp(1.0, 255.0) as u8),
            cutoff: share("JumpCutoff", 0.0),
            ground_friction: at_least_0("GroundFriction", 0.0),
        }
    }

    /// Whether walking keeps its speed between steps: speeding up or
    /// slowing down takes time, or steering in the air is less than full.
    /// When not, the character goes at the speed it's asked for at once.
    pub(crate) fn has_momentum(&self) -> bool {
        self.acceleration > 0.0 || self.deceleration > 0.0 || self.air_control < 1.0
    }

    /// The velocity across the ground (units a second) after a step of
    /// `dt` seconds from `now`, asked to go at `wanted`, on the ground or
    /// in the air, on ground that grips `friction` (`None`: not known, as
    /// Plastic).
    pub(crate) fn walk(
        &self,
        now: [f32; 2],
        wanted: [f32; 2],
        grounded: bool,
        friction: Option<f32>,
        dt: f32,
    ) -> [f32; 2] {
        let asked = wanted[0].hypot(wanted[1]) > 1e-6;
        let rate = if asked {
            self.acceleration
        } else {
            self.deceleration
        };
        let grip = if grounded && self.ground_friction > 0.0 {
            (friction.unwrap_or(PLASTIC_FRICTION) / PLASTIC_FRICTION * self.ground_friction)
                .clamp(GRIP.0, GRIP.1)
        } else {
            1.0
        };
        let on_ground = if rate > 0.0 {
            toward(now, wanted, rate * grip * dt)
        } else {
            wanted
        };
        if grounded || self.air_control >= 1.0 {
            return on_ground;
        }
        // In the air it takes AirControl's share of that change in each
        // sixtieth of a second, whatever the frame rate.
        let share = 1.0 - (1.0 - self.air_control).powf(dt * 60.0);
        [
            now[0] + (on_ground[0] - now[0]) * share,
            now[1] + (on_ground[1] - now[1]) * share,
        ]
    }
}

/// `from` moved toward `to` by at most `most`.
fn toward(from: [f32; 2], to: [f32; 2], most: f32) -> [f32; 2] {
    let (dx, dz) = (to[0] - from[0], to[1] - from[1]);
    let gap = dx.hypot(dz);
    if gap <= most || gap < 1e-6 {
        return to;
    }
    [from[0] + dx / gap * most, from[1] + dz / gap * most]
}

/// What a step does with Jump (AP2b on top of the jump characters always
/// had): `jump` is whether Jump is held or a script asked, `pressed`
/// whether it was pressed this step (not held at the last one) and `held`
/// whether the player holds it. True when the character launches now.
pub(crate) fn jumps(fall: &mut Fall, feel: &Feel, jump: bool, pressed: bool, dt: f32) -> bool {
    if fall.grounded {
        fall.since_ground = 0.0;
        fall.jumps = 0;
    } else if !fall.swimming {
        fall.since_ground += dt;
    }
    fall.buffer = if pressed {
        feel.buffer
    } else {
        (fall.buffer - dt).max(0.0)
    };
    let coyote =
        feel.coyote > 0.0 && !fall.grounded && fall.jumps == 0 && fall.since_ground <= feel.coyote;
    if (jump || fall.buffer > 0.0) && (fall.grounded || coyote) {
        fall.jumps = 1;
        fall.buffer = 0.0;
        return true;
    }
    // More jumps in the air, each on a new press. Off an edge without
    // jumping, the first one in the air counts as the second.
    if pressed && !fall.grounded && feel.jumps > 1 && fall.jumps.max(1) < feel.jumps {
        fall.jumps = fall.jumps.max(1) + 1;
        fall.buffer = 0.0;
        return true;
    }
    false
}

/// How much `part` grips: its `CustomPhysicalProperties`' friction, or
/// its Material's (MeshParts grip as Plastic), as physics has it.
pub(crate) fn friction(world: &World, part: InstanceId) -> Option<f32> {
    use axcenity_core::{Material, Value};
    let instance = world.get(part)?;
    let material = instance
        .property("Material")
        .and_then(Value::as_material)
        .unwrap_or(Material::Plastic);
    let physical = instance
        .property("CustomPhysicalProperties")
        .and_then(Value::as_physical_properties)
        .flatten()
        .unwrap_or_else(|| material.physical());
    Some(physical.friction).filter(|f| f.is_finite())
}
