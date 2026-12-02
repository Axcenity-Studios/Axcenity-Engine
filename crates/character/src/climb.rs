//! Climbing (advanced physics AP2d): ladders, and walls for a character
//! with `WallClimb` on. Walking into a ladder (a part tagged "Ladder", or
//! in a Model tagged so) or a climbable wall, as high as the body's
//! middle, grabs it. Then the character hangs there without falling and
//! faces it: pushing toward the wall climbs up at `ClimbSpeed`, pulling
//! away climbs down, and sideways goes along it, no further than its
//! edge. At the top it climbs over onto what's there; at the bottom it
//! stands. Jump leaps off and Crouch lets go. `ClimbSpeed` 0 never
//! climbs. Still a ray-probe controller (ADR-0007), in the same step.

use axcenity_assets::Assets;
use axcenity_core::{InstanceId, Vector3, World};
use axcenity_physics::{GRAVITY, RayHit};

use crate::{Body, Fall, Limits, SKIN, flag, ground, heading, number, solid_hit, walls};

/// The tag that makes a part, or every part in a Model, a ladder.
pub const LADDER: &str = "Ladder";
/// How far past its side a character reaches for a wall, in units.
pub(crate) const REACH: f32 = 0.4;
/// The least share of a push that must go into a wall to grab it (the
/// cosine of 60°): walking along a wall doesn't grab it.
const GRAB: f32 = 0.5;
/// Seconds after leaping off or letting go before it grabs again, so it
/// falls clear instead of catching the same rung.
const REGRAB: f32 = 0.3;
/// A leap off rises with this share of a jump's launch speed.
const LEAP: f32 = 0.5;
/// A face whose normal points further up or down than this (the sine of
/// about 45°) is a floor or a ceiling, not something to climb.
const UPRIGHT: f32 = 0.7;

/// How one controller climbs, read from its properties each step.
pub(crate) struct Grip {
    /// `ClimbSpeed`, units a second; 0 doesn't climb.
    speed: f32,
    /// `WallClimb`: any wall too steep to walk climbs, not only ladders.
    walls: bool,
    /// Whether the game has a ladder anywhere: without one, and without
    /// `WallClimb`, nothing is looked for (walking costs what it did).
    ladders: bool,
}

impl Grip {
    pub(crate) fn read(world: &World, id: InstanceId) -> Self {
        let walls = flag(world, id, "WallClimb");
        let ladders = world.tagged_iter(LADDER).next().is_some();
        Self {
            // Not read when there's nothing to climb.
            speed: if walls || ladders {
                number(world, id, "ClimbSpeed").unwrap_or(8.0).max(0.0)
            } else {
                0.0
            },
            walls,
            ladders,
        }
    }
}

/// Whether `part` is a ladder: it, or a Model or Folder it's in, has the
/// [`LADDER`] tag.
pub fn is_ladder(world: &World, part: InstanceId) -> bool {
    let mut at = Some(part);
    while let Some(id) = at {
        let Some(instance) = world.get(id) else {
            return false;
        };
        if instance.has_tag(LADDER) {
            return true;
        }
        at = instance.parent();
    }
    false
}

/// Whether what `hit` found can be climbed: an upright face of a ladder,
/// or with `walls` any face too steep to walk on that isn't an overhang.
pub fn climbable(world: &World, hit: &RayHit, walls: bool, slope_cos: f32) -> bool {
    hit.distance > 0.0
        && hit.normal.y.abs() < UPRIGHT
        && (is_ladder(world, hit.instance) || (walls && hit.normal.y < slope_cos - 1e-4))
}

/// The way across the ground `normal` points, if it points across at all.
fn across(normal: Vector3) -> Option<[f32; 2]> {
    heading(normal.x, normal.z).map(|(x, z)| [x, z])
}

/// The nearest climbable face along `(ux, uz)` from the body's middle at
/// each of `heights`, within its radius and [`REACH`].
fn probe(
    world: &World,
    assets: &Assets,
    body: &Body,
    limits: &Limits,
    grip: &Grip,
    (ux, uz): (f32, f32),
    heights: &[f32],
) -> Option<RayHit> {
    let reach = body.radius + REACH;
    heights
        .iter()
        .filter_map(|&y| {
            let origin = Vector3::new(body.pivot_x, y, body.pivot_z);
            solid_hit(
                world,
                assets,
                body,
                origin,
                Vector3::new(ux * reach, 0.0, uz * reach),
            )
        })
        .filter(|hit| climbable(world, hit, grip.walls, limits.slope_cos))
        .min_by(|a, b| a.distance.total_cmp(&b.distance))
}

/// Where a grab looks: the body's middle, so a wall has to be as high as
/// that to grab. One ray, as every walking character looks.
fn grab_heights(body: &Body) -> [f32; 1] {
    [body.feet_y + 0.5 * body.height]
}

/// Where it keeps its hold: its feet as well, so it climbs until its feet
/// are over the top, and can then walk on.
fn hold_heights(body: &Body) -> [f32; 3] {
    [
        body.feet_y + 2.0 * SKIN,
        body.feet_y + 0.5 * body.height,
        body.feet_y + body.height - SKIN,
    ]
}

/// What one step asks of a climber.
pub(crate) struct Ask {
    /// The move asked across the ground this step, and how far a full
    /// push would go (so their ratio is how hard it's pushed).
    pub(crate) wish: (f32, f32),
    pub(crate) full: f32,
    /// Jump newly pressed, and Crouch held.
    pub(crate) leap: bool,
    pub(crate) let_go: bool,
}

/// One step of climbing. Grabs a ladder or a climbable wall it's pushed
/// into and climbs it; returns the way to face (a facing, 0 is -Z) while
/// it's on it, when the step is done. `None` when it isn't climbing (or
/// just let go or leapt off), and the step goes on as a walk or a fall.
#[allow(clippy::too_many_arguments)]
pub(crate) fn climb(
    world: &mut World,
    assets: &Assets,
    body: &mut Body,
    limits: &Limits,
    grip: &Grip,
    fall: &mut Fall,
    ask: &Ask,
    dt: f32,
) -> Option<f32> {
    if fall.climb.is_none() {
        fall.regrab = (fall.regrab - dt).max(0.0);
        if grip.speed <= 0.0
            || !(grip.ladders || grip.walls)
            || fall.regrab > 0.0
            || ask.let_go
            || ask.leap
        {
            return None;
        }
        let ahead = heading(ask.wish.0, ask.wish.1)?;
        let hit = probe(
            world,
            assets,
            body,
            limits,
            grip,
            ahead,
            &grab_heights(body),
        )?;
        let [nx, nz] = across(hit.normal)?;
        if -(ahead.0 * nx + ahead.1 * nz) < GRAB {
            return None;
        }
        fall.climb = Some([nx, nz]);
        fall.velocity = 0.0;
        fall.grounded = false;
        fall.airborne = false;
        fall.landed = None;
        fall.jumps = 0;
        fall.since_ground = 0.0;
        fall.buffer = 0.0;
        fall.cut = false;
    }
    let [nx, nz] = fall.climb?;
    fall.run = [0.0, 0.0];
    if ask.let_go || ask.leap {
        fall.climb = None;
        fall.airborne = true;
        fall.regrab = REGRAB;
        fall.velocity = if ask.leap {
            fall.jumps = 1;
            LEAP * (2.0 * GRAVITY * limits.jump_height).sqrt()
        } else {
            0.0
        };
        return None;
    }
    let face = nx.atan2(nz);
    // How hard it's pushed, toward the wall (up) and along it.
    let (sx, sz) = if ask.full > 0.0 {
        (ask.wish.0 / ask.full, ask.wish.1 / ask.full)
    } else {
        (0.0, 0.0)
    };
    let into = -(sx * nx + sz * nz);
    let step = grip.speed * dt;
    let (along_x, along_z) = (sx + into * nx, sz + into * nz);
    if heading(along_x, along_z).is_some() {
        let mut pushing = crate::push::Pushing::default();
        let (mx, mz) = walls(
            world,
            assets,
            body,
            limits,
            &mut pushing,
            along_x * step,
            along_z * step,
        );
        body.shift(world, mx, 0.0, mz);
        // Past its edge it goes no further.
        if probe(
            world,
            assets,
            body,
            limits,
            grip,
            (-nx, -nz),
            &hold_heights(body),
        )
        .is_none()
        {
            body.shift(world, -mx, 0.0, -mz);
        }
    }
    let up = into.clamp(-1.0, 1.0) * step;
    if up > 0.0 {
        let head = Vector3::new(body.pivot_x, body.feet_y + body.height - SKIN, body.pivot_z);
        let rise = match solid_hit(world, assets, body, head, Vector3::new(0.0, up + SKIN, 0.0)) {
            Some(hit) => (hit.distance - 2.0 * SKIN).clamp(0.0, up),
            None => up,
        };
        body.shift(world, 0.0, rise, 0.0);
    } else if up < 0.0 {
        let feet = Vector3::new(body.pivot_x, body.feet_y + SKIN, body.pivot_z);
        if let Some(hit) = solid_hit(world, assets, body, feet, Vector3::new(0.0, up - SKIN, 0.0))
            && hit.distance > 0.0
            && limits.walkable(hit.normal)
        {
            // Down at the ground: it stands.
            body.shift(world, 0.0, hit.position.y - body.feet_y, 0.0);
            fall.climb = None;
            fall.grounded = true;
            return Some(face);
        }
        body.shift(world, 0.0, up, 0.0);
    }
    match probe(
        world,
        assets,
        body,
        limits,
        grip,
        (-nx, -nz),
        &hold_heights(body),
    ) {
        Some(hit) => {
            // Kept just off it, turned with it round a curve.
            let gap = hit.distance - body.radius - 2.0 * SKIN;
            if gap > 0.0 {
                body.shift(world, -nx * gap, 0.0, -nz * gap);
            }
            if let Some(normal) = across(hit.normal) {
                fall.climb = Some(normal);
            }
        }
        None if up > 0.0 => {
            // Over the top: it steps onto what's there, its front over
            // the top's edge, and walks on from there. A step no further
            // than a grab reaches, as a walk would take it (the server
            // checks how far a character goes in a frame).
            fall.climb = None;
            let reach = REACH;
            let mut pushing = crate::push::Pushing::default();
            let (mx, mz) = walls(
                world,
                assets,
                body,
                limits,
                &mut pushing,
                -nx * reach,
                -nz * reach,
            );
            body.shift(world, mx, 0.0, mz);
            if let Some(dy) = ground(world, assets, body, limits, heading(mx, mz), mx.hypot(mz)) {
                body.shift(world, 0.0, dy, 0.0);
                fall.grounded = true;
            }
        }
        None => {
            // Off the bottom of it: it falls from here.
            fall.climb = None;
            fall.airborne = true;
            fall.regrab = REGRAB;
        }
    }
    Some(face)
}

/// Whether a character whose root is at `at`, reaching `half_width`
/// across from it and with its feet `feet` below it, is beside something controller `id` lets it
/// climb: a ladder, or with `WallClimb` a wall (the server's check of a
/// climbing character, `net`'s `CharacterCheck`). Looks round it in
/// eight directions, at its feet, its root and as far above, a little
/// further than a grab reaches. Never with `ClimbSpeed` 0.
pub fn clings(
    world: &World,
    assets: &Assets,
    character: InstanceId,
    id: InstanceId,
    at: Vector3,
    half_width: f32,
    feet: f32,
) -> bool {
    let grip = Grip::read(world, id);
    if grip.speed <= 0.0 || !(grip.ladders || grip.walls) {
        return false;
    }
    let slope_cos = Limits::read(world, id).slope_cos;
    let params = axcenity_physics::QueryParams {
        filter: vec![character],
        respect_can_collide: true,
        ..Default::default()
    };
    let reach = half_width.max(0.25) + REACH + 0.5;
    let heights = [at.y - feet + 2.0 * SKIN, at.y, at.y + feet];
    (0..8).any(|turn| {
        let angle = turn as f32 * std::f32::consts::FRAC_PI_4;
        let (ux, uz) = (angle.sin(), angle.cos());
        heights.iter().any(|&y| {
            axcenity_physics::raycast(
                world,
                assets,
                Vector3::new(at.x, y, at.z),
                Vector3::new(ux * reach, 0.0, uz * reach),
                &params,
            )
            .is_some_and(|hit| climbable(world, &hit, grip.walls, slope_cos))
        })
    })
}

/// `ClimbSpeed` of controller `id`, units a second (0: it doesn't climb).
pub fn climb_speed(world: &World, id: InstanceId) -> f32 {
    Grip::read(world, id).speed
}
