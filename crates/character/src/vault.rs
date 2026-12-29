//! Vaulting at a run (Paul's movement brief, 2026-12-25; coordinator,
//! 2026-12-29: "vaulting, then landings"). With `MantleHeight` on, a
//! character running at a thin wall (thinner than its body is wide) whose
//! top is over its step and no higher than [`HIGHEST`] of its height (and
//! `MantleHeight`) takes off before the wall and goes over it in one
//! movement at the speed it ran, as a person does a speed vault: its hand
//! on the top, its legs swung over, landing running on the far side.
//!
//! The way over is a set course of [`SECONDS`]: [`UP`] seconds rising
//! until its front is at the wall's face, [`OVER`] more while its middle
//! goes over the top (still rising, a little), then [`DOWN`] coming down
//! to the ground beyond. It takes off where the rise brings its front to
//! the wall at the speed it goes ([`starts`]), so the faster it runs, the
//! further out it leaves the ground (a metre at a sprint). Over the wall
//! its box sinks [`TUCK`] of its height below the top: what the box
//! stands for is the body, and the body's hips go over a little above
//! the top with the legs drawn up (the take, and animation's post-pass,
//! keep the legs out of the wall). The course is checked clear before it
//! starts (nothing on the wall's top, over it at head height, or where
//! it comes down), and walls aren't probed while it runs.
//!
//! Slower than a run, onto something thick enough to stand on, or with
//! the way over blocked, it mantles as before (`climb.rs`). A hit drops
//! the vault; it then falls from where it is.
//!
//! Its state ([`Vault`]) goes into a `CharacterState` and over the
//! network, so a prediction steps the same course. It goes no faster
//! across the ground than the run it came from (a server's budget for a
//! running character covers it), and it rises less than a jump would.

use axcenity_assets::Assets;
use axcenity_core::{Vector3, World};

use crate::climb::{self, Grip};
use crate::{Body, Fall, Limits, SKIN, solid_hit};

/// Seconds from leaving the ground until its front is at the wall.
pub const UP: f32 = 0.22;
/// Seconds after that while its middle goes over the top.
pub const OVER: f32 = 0.2;
/// Seconds coming down to the ground beyond.
pub const DOWN: f32 = 0.22;
/// The whole course, seconds (the `Vault` take's length).
pub const SECONDS: f32 = UP + OVER + DOWN;
/// The highest top it vaults, as a share of its height over its feet
/// (a little over hip height on the default body: 1.07 m of 1.75).
pub const HIGHEST: f32 = 0.62;
/// How far its box sinks below the top going over, as a share of its
/// height: the hips go over about a fifth of its height above it.
pub const TUCK: f32 = 0.33;
/// The least it rises, as a share of its height, over a wall so low the
/// tuck alone would clear it.
const HOP: f32 = 0.08;
/// How much higher it goes over the top than at the face, as a share of
/// its height: still rising as its middle passes over, never sinking
/// toward the wall until it's past it.
const CREST: f32 = 0.02;
/// How much higher it goes over a top for each unit the top is deep.
const DEEPER: f32 = 0.12;
/// The least share of its run that must go toward the wall (the cosine
/// of 45°): a run along a wall doesn't vault it.
const TOWARD: f32 = 0.7;

/// A vault under way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vault {
    /// The way it goes across the ground (x, z), of length 1.
    pub way: [f32; 2],
    /// The way the wall's face points across the ground (toward where it
    /// came from).
    pub wall: [f32; 2],
    /// How fast it goes across the ground, units a second.
    pub speed: f32,
    /// Its feet's height as it left the ground, the wall's top, its feet's
    /// height at the crest (over the top) and the ground beyond.
    pub from: f32,
    pub top: f32,
    pub crest: f32,
    pub land: f32,
    /// Seconds since it left the ground.
    pub time: f32,
}

impl Vault {
    /// Its feet's height `time` seconds in: up quickly from the push off
    /// the ground and slowing to the crest as its middle passes over, then
    /// down, quickening, to the ground beyond.
    pub fn feet_at(&self, time: f32) -> f32 {
        let rise = UP + OVER;
        if time <= rise {
            let u = (time / rise).clamp(0.0, 1.0);
            self.from + (self.crest - self.from) * (1.0 - (1.0 - u).powi(3))
        } else {
            let u = ((time - rise) / DOWN).clamp(0.0, 1.0);
            self.crest + (self.land - self.crest) * u * u
        }
    }

    /// How far through it is, 0 to 1.
    pub fn phase(&self) -> f32 {
        (self.time / SECONDS).clamp(0.0, 1.0)
    }

    /// The values `net` sends, and back.
    pub fn to_array(&self) -> [f32; 10] {
        [
            self.way[0],
            self.way[1],
            self.wall[0],
            self.wall[1],
            self.speed,
            self.from,
            self.top,
            self.crest,
            self.land,
            self.time,
        ]
    }

    pub fn from_array(v: [f32; 10]) -> Self {
        Self {
            way: [v[0], v[1]],
            wall: [v[2], v[3]],
            speed: v[4],
            from: v[5],
            top: v[6],
            crest: v[7],
            land: v[8],
            time: v[9],
        }
    }

    /// Whether every value is a number, its ways have length and its
    /// speed and time are sensible: what a `CharacterState` put back
    /// keeps.
    pub fn sane(&self) -> bool {
        self.to_array().iter().all(|v| v.is_finite())
            && (self.way[0].hypot(self.way[1]) - 1.0).abs() < 0.01
            && self.speed >= 0.0
            && (0.0..=SECONDS + 0.1).contains(&self.time)
    }
}

/// The vault that starts this step, if one does. `run` is how it moved
/// across the ground at its last step; `from` the least speed that's a
/// run (halfway from `WalkSpeed` to `RunSpeed`, as the Humanoid plays a
/// run from), and `wish` the move the keys ask for. It starts only on the ground, holding and sliding nothing,
/// running at least that fast toward a wall it may vault, at the distance
/// the rise takes it to the face.
#[allow(clippy::too_many_arguments)]
pub(crate) fn starts(
    world: &World,
    assets: &Assets,
    body: &Body,
    limits: &Limits,
    grip: &Grip,
    fall: &Fall,
    wish: (f32, f32),
    from: f32,
) -> Option<Vault> {
    if !fall.grounded
        || fall.climb.is_some()
        || fall.slide.is_some()
        || fall.run_slide.is_some()
        || fall.vault.is_some()
        || grip.mantle <= limits.step
    {
        return None;
    }
    let [vx, vz] = fall.run;
    let speed = vx.hypot(vz);
    if !(speed.is_finite() && speed > from.max(1.0)) {
        return None;
    }
    let way = [vx / speed, vz / speed];
    // The keys still ask for that way: let go of, it doesn't vault.
    let asked = wish.0.hypot(wish.1);
    if asked <= 1e-6 || (wish.0 * way[0] + wish.1 * way[1]) / asked < TOWARD {
        return None;
    }
    let highest = body.feet_y + grip.mantle.min(HIGHEST * body.height);
    let low = body.feet_y + limits.step;
    if highest <= low {
        return None;
    }
    // The wall's face, along the way it runs, low enough that any wall it
    // might vault is met, and no further than the rise would take it.
    let ahead = body.radius + speed * UP;
    let origin = Vector3::new(body.pivot_x, low + 2.0 * SKIN, body.pivot_z);
    let hit = solid_hit(
        world,
        assets,
        body,
        origin,
        Vector3::new(way[0] * ahead, 0.0, way[1] * ahead),
    )?;
    if hit.distance <= 0.0 || hit.normal.y.abs() >= 0.7 || limits.walkable(hit.normal) {
        return None;
    }
    let wall = climb::across(hit.normal)?;
    let facing = -(way[0] * wall[0] + way[1] * wall[1]);
    if facing < TOWARD {
        return None;
    }
    let top = climb::top_at(world, assets, body, limits, &hit, wall, low, highest)?;
    // How thick it is along the way it goes: the first point behind the
    // face where its top is gone, no further than the body is wide.
    let edge = hit.position;
    let widest = 2.0 * body.radius;
    let mut depth = None;
    let mut behind = 0.1;
    while behind <= widest + 0.05 {
        let probe = Vector3::new(
            edge.x + way[0] * behind,
            top + SKIN + 0.05,
            edge.z + way[1] * behind,
        );
        if solid_hit(world, assets, body, probe, Vector3::new(0.0, -0.2, 0.0)).is_none() {
            depth = Some(behind);
            break;
        }
        behind += 0.1;
    }
    let depth = depth.filter(|depth| *depth < widest)?;
    // Its middle must be past the far face by the end of OVER, at the
    // speed it runs: too slow for that, it mantles.
    let to_face = hit.distance - body.radius;
    if speed * OVER < body.radius + depth {
        return None;
    }
    // Over a deeper top the hips are over it for longer, sitting lower
    // by the middle: it goes that much higher.
    let crest = (top - TUCK * body.height).max(body.feet_y + HOP * body.height)
        + CREST * body.height
        + DEEPER * depth;
    // Where it comes down, and the ground there: no higher than the crest
    // leaves room for, no lower than a step below where it set off (a
    // drop beyond is left to an ordinary fall, which this isn't yet).
    let end = speed * SECONDS;
    let (ex, ez) = (body.pivot_x + way[0] * end, body.pivot_z + way[1] * end);
    let down = solid_hit(
        world,
        assets,
        body,
        Vector3::new(ex, crest + SKIN, ez),
        Vector3::new(0.0, -(crest - body.feet_y + limits.step + SKIN), 0.0),
    )?;
    if !limits.walkable(down.normal) || down.distance <= 0.0 {
        return None;
    }
    let land = down.position.y;
    if (land - body.feet_y).abs() > limits.step {
        return None;
    }
    // The way over is clear: nothing on the top, over it at head height or
    // where it comes down, all the way from here.
    let clear = |y: f32, from: f32, length: f32| {
        let origin = Vector3::new(
            body.pivot_x + way[0] * from,
            y,
            body.pivot_z + way[1] * from,
        );
        solid_hit(
            world,
            assets,
            body,
            origin,
            Vector3::new(way[0] * length, 0.0, way[1] * length),
        )
        .is_none()
    };
    let past = hit.distance + depth + 0.1;
    let span = end + body.radius;
    if !clear(top + SKIN, 0.0, span)
        || !clear(crest + 0.5 * body.height, 0.0, span)
        || !clear(crest + body.height - SKIN, 0.0, span)
        || !clear(land + limits.step + SKIN, past, (span - past).max(0.0))
    {
        return None;
    }
    // It leaves the ground once the rise at this speed brings its front to
    // the face; further out, it runs on until then.
    if to_face > speed * UP {
        return None;
    }
    Some(Vault {
        way,
        wall,
        speed,
        from: body.feet_y,
        top,
        crest,
        land,
        time: 0.0,
    })
}

/// One step of a vault under way: along the course, standing on the
/// ground beyond at its end. The way to face (a facing, 0 is -Z) when it
/// vaulted this step; `None` when no vault is under way.
pub(crate) fn step(world: &mut World, body: &mut Body, fall: &mut Fall, dt: f32) -> Option<f32> {
    let mut vault = fall.vault?;
    let time = (vault.time + dt).min(SECONDS);
    // The whole step across the ground, the last one too: it runs on at
    // the same speed.
    let along = vault.speed * dt;
    let rise = vault.feet_at(time) - body.feet_y;
    body.shift(world, vault.way[0] * along, rise, vault.way[1] * along);
    vault.time = time;
    fall.run = [vault.way[0] * vault.speed, vault.way[1] * vault.speed];
    fall.velocity = 0.0;
    fall.grounded = false;
    fall.airborne = false;
    fall.landed = None;
    fall.since_ground = 0.0;
    fall.jumps = 0;
    fall.buffer = 0.0;
    fall.cut = false;
    if time >= SECONDS {
        // Down on the far side: it runs on from the next step, which finds
        // the ground as any walk does.
        fall.vault = None;
        fall.grounded = true;
    } else {
        fall.vault = Some(vault);
    }
    Some((-vault.way[0]).atan2(-vault.way[1]))
}
