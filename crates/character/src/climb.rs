//! Climbing, ledges and mantling (advanced physics AP2d). Each is a hold
//! on a wall the character faces, with no falling while it lasts:
//!
//! - **Climb**: ladders (a part tagged "Ladder", or in a Model tagged so)
//!   and, with `WallClimb` on, any wall too steep to walk on. Walking into
//!   one as high as the body's middle grabs it. Pushing toward the wall
//!   climbs up at `ClimbSpeed`, pulling away climbs down, and sideways
//!   goes along it, no further than its edge. At the top it climbs over
//!   onto what's there; at the bottom it stands.
//! - **Mantle**: with `MantleHeight` over `MaxStepHeight`, walking or
//!   jumping into a ledge whose top is no higher than that over the feet
//!   (with room to stand on it) climbs up onto it at `ClimbSpeed` and
//!   walks on; over a thin wall it carries on off the far side, a vault.
//! - **Hang**: with `LedgeGrab` on, falling with a push toward a ledge
//!   whose top is within the hands' reach grabs it, the head at its top.
//!   Toward the wall or Jump pulls up (a mantle); sideways goes along the
//!   ledge to its end; away or Crouch drops.
//!
//! Jump leaps off a climb, and Crouch lets go of any hold. `ClimbSpeed` 0
//! never holds on. Still a ray-probe controller (ADR-0007), in the same
//! step.

use axcenity_assets::Assets;
use axcenity_core::{InstanceId, Vector3, World};
use axcenity_physics::RayHit;

use crate::{Body, Fall, Limits, SKIN, flag, ground, heading, number, solid_hit, walls};

/// The tag that makes a part, or every part in a Model, a ladder.
pub const LADDER: &str = "Ladder";
/// How far past its side a character reaches for a wall, in units, and
/// how far over its head its hands reach for a ledge.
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
/// Seconds a character hangs from a ledge it just grabbed before
/// pushing toward the wall pulls it up (Jump pulls up at once), so the
/// push that grabbed it doesn't climb straight over.
const SETTLE: f32 = 0.25;
/// How far a ledge's top may be from where a hanging character holds it
/// as it goes along: further, and the ledge has ended.
const LEDGE_SLACK: f32 = 0.3;

/// What a character holds on to (AP2d).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HoldKind {
    /// A ladder, or a wall with `WallClimb`.
    #[default]
    Climb,
    /// A ledge's top, by the hands (`LedgeGrab`).
    Hang,
    /// Up over a ledge onto its top from beside it (`MantleHeight`).
    Mantle,
    /// Up from a hang onto the ledge's top and on along it (`PullUpSpeed`,
    /// 2026-12-29).
    PullUp,
}

impl HoldKind {
    /// 0, 1 and 2, as `net` sends them.
    pub fn index(self) -> u8 {
        match self {
            HoldKind::Climb => 0,
            HoldKind::Hang => 1,
            HoldKind::Mantle => 2,
            HoldKind::PullUp => 3,
        }
    }

    pub fn from_index(index: u8) -> Self {
        match index {
            1 => HoldKind::Hang,
            2 => HoldKind::Mantle,
            3 => HoldKind::PullUp,
            _ => HoldKind::Climb,
        }
    }
}

/// A hold: the way across the ground the face held points (toward the
/// character), what kind it is, and for a hang or a mantle the height of
/// the ledge's top.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hold {
    pub wall: [f32; 2],
    pub kind: HoldKind,
    pub top: f32,
    /// A pull-up's way onto the top once up, units so far (0 otherwise).
    pub on: f32,
}

/// How one controller climbs, read from its properties each step.
pub(crate) struct Grip {
    /// `ClimbSpeed`, units a second; 0 doesn't hold on to anything.
    speed: f32,
    /// `ShimmySpeed`: units a second a hang goes along its ledge; 0 at
    /// `speed`.
    shimmy: f32,
    /// `PullUpSpeed`: units a second a pull-up from a hang rises; 0 at
    /// `speed`, ending as a mantle does.
    pull_up: f32,
    /// `WallClimb`: any wall too steep to walk climbs, not only ladders.
    walls: bool,
    /// Whether the game has a ladder anywhere.
    ladders: bool,
    /// `MantleHeight`: ledges whose top is over the step limit and no
    /// higher than this over the feet are climbed onto; 0 none.
    pub(crate) mantle: f32,
    /// `LedgeGrab`.
    ledges: bool,
}

impl Grip {
    pub(crate) fn read(world: &World, id: InstanceId) -> Self {
        let walls = flag(world, id, "WallClimb");
        let ladders = world.tagged_iter(LADDER).next().is_some();
        let mantle = number(world, id, "MantleHeight").unwrap_or(0.0).max(0.0);
        let ledges = flag(world, id, "LedgeGrab");
        Self {
            // Not read when there's nothing to hold on to.
            speed: if walls || ladders || mantle > 0.0 || ledges {
                number(world, id, "ClimbSpeed").unwrap_or(8.0).max(0.0)
            } else {
                0.0
            },
            shimmy: number(world, id, "ShimmySpeed").unwrap_or(0.0).max(0.0),
            pull_up: number(world, id, "PullUpSpeed").unwrap_or(0.0).max(0.0),
            walls,
            ladders,
            mantle,
            ledges,
        }
    }

    /// Whether there's anything to look for: without a ladder in the
    /// game, `WallClimb`, `MantleHeight` or `LedgeGrab`, walking costs
    /// what it did.
    fn looks(&self) -> bool {
        self.speed > 0.0 && (self.ladders || self.walls || self.mantle > 0.0 || self.ledges)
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
pub(crate) fn across(normal: Vector3) -> Option<[f32; 2]> {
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

/// A ledge along `(ux, uz)`: an upright face that isn't walkable, met by
/// a ray from the body's middle at height `y` within its radius and
/// [`REACH`], whose top is walkable, over `low` and no higher than
/// `high`, with room for the body to stand on it. The face's direction
/// across the ground and the top's height.
#[allow(clippy::too_many_arguments)]
fn ledge(
    world: &World,
    assets: &Assets,
    body: &Body,
    limits: &Limits,
    (ux, uz): (f32, f32),
    y: f32,
    low: f32,
    high: f32,
) -> Option<([f32; 2], f32)> {
    if high <= low {
        return None;
    }
    let reach = body.radius + REACH;
    let origin = Vector3::new(body.pivot_x, y, body.pivot_z);
    let hit = solid_hit(
        world,
        assets,
        body,
        origin,
        Vector3::new(ux * reach, 0.0, uz * reach),
    )?;
    if hit.distance <= 0.0 || hit.normal.y.abs() >= UPRIGHT || limits.walkable(hit.normal) {
        return None;
    }
    let [nx, nz] = across(hit.normal)?;
    top_at(world, assets, body, limits, &hit, [nx, nz], low, high).map(|top| ([nx, nz], top))
}

/// The walkable top over the face `hit` found, just behind it, between
/// `low` and `high`, with room above it for the body.
#[allow(clippy::too_many_arguments)]
pub(crate) fn top_at(
    world: &World,
    assets: &Assets,
    body: &Body,
    limits: &Limits,
    hit: &RayHit,
    [nx, nz]: [f32; 2],
    low: f32,
    high: f32,
) -> Option<f32> {
    let inside = 2.0 * SKIN + 0.05;
    let (x, z) = (hit.position.x - nx * inside, hit.position.z - nz * inside);
    let from = Vector3::new(x, high + SKIN, z);
    let down = solid_hit(
        world,
        assets,
        body,
        from,
        Vector3::new(0.0, low - high - SKIN, 0.0),
    )?;
    if down.distance <= 0.0 || !limits.walkable(down.normal) {
        return None;
    }
    let top = down.position.y;
    let above = Vector3::new(x, top + SKIN, z);
    solid_hit(
        world,
        assets,
        body,
        above,
        Vector3::new(0.0, body.height, 0.0),
    )
    .is_none()
    .then_some(top)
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

/// What it holds now, if anything it walked or fell into can be held:
/// a ladder or climbable wall first, then a ledge to mantle onto, then
/// (falling) a ledge to hang from. A hang moves the feet under the ledge.
fn grab(
    world: &mut World,
    assets: &Assets,
    body: &mut Body,
    limits: &Limits,
    grip: &Grip,
    fall: &Fall,
    ahead: (f32, f32),
) -> Option<Hold> {
    let toward = |[nx, nz]: [f32; 2]| -(ahead.0 * nx + ahead.1 * nz) >= GRAB;
    if (grip.ladders || grip.walls)
        && let Some(hit) = probe(
            world,
            assets,
            body,
            limits,
            grip,
            ahead,
            &grab_heights(body),
        )
        && let Some(wall) = across(hit.normal)
        && toward(wall)
    {
        return Some(Hold {
            wall,
            kind: HoldKind::Climb,
            top: 0.0,
            on: 0.0,
        });
    }
    if grip.mantle > limits.step {
        let low = body.feet_y + limits.step;
        if let Some((wall, top)) = ledge(
            world,
            assets,
            body,
            limits,
            ahead,
            low + 2.0 * SKIN,
            low,
            body.feet_y + grip.mantle,
        ) && toward(wall)
        {
            return Some(Hold {
                wall,
                kind: HoldKind::Mantle,
                top,
                on: 0.0,
            });
        }
    }
    if grip.ledges && !fall.grounded && fall.velocity <= 0.0 {
        let middle = body.feet_y + 0.5 * body.height;
        if let Some((wall, top)) = ledge(
            world,
            assets,
            body,
            limits,
            ahead,
            middle + SKIN,
            middle + SKIN,
            body.feet_y + body.height + REACH,
        ) && toward(wall)
        {
            // Its head at the top, as if its hands were on it.
            body.shift(world, 0.0, top - body.height - body.feet_y, 0.0);
            return Some(Hold {
                wall,
                kind: HoldKind::Hang,
                top,
                on: 0.0,
            });
        }
    }
    None
}

/// One step of climbing, hanging or mantling. Grabs what it's pushed
/// into and holds on; returns the way to face (a facing, 0 is -Z) while
/// it holds on, when the step is done. `None` when it doesn't hold on
/// (or just let go or leapt off), and the step goes on as a walk or a
/// fall.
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
        if !grip.looks() || fall.regrab > 0.0 || ask.let_go || ask.leap {
            return None;
        }
        let ahead = heading(ask.wish.0, ask.wish.1)?;
        let hold = grab(world, assets, body, limits, grip, fall, ahead)?;
        fall.climb = Some(hold);
        fall.velocity = 0.0;
        fall.grounded = false;
        fall.airborne = false;
        fall.landed = None;
        fall.jumps = 0;
        fall.since_ground = 0.0;
        fall.buffer = 0.0;
        fall.cut = false;
        if hold.kind == HoldKind::Hang {
            fall.regrab = SETTLE;
        }
    }
    let hold = fall.climb?;
    let [nx, nz] = hold.wall;
    fall.run = [0.0, 0.0];
    let face = nx.atan2(nz);
    // How hard it's pushed, toward the wall and along it.
    let (sx, sz) = if ask.full > 0.0 {
        (ask.wish.0 / ask.full, ask.wish.1 / ask.full)
    } else {
        (0.0, 0.0)
    };
    let into = -(sx * nx + sz * nz);
    let step = grip.speed * dt;
    let leaps = ask.leap && hold.kind == HoldKind::Climb;
    let drops = hold.kind == HoldKind::Hang && into < -GRAB;
    if ask.let_go || leaps || drops {
        fall.climb = None;
        fall.airborne = true;
        fall.regrab = REGRAB;
        fall.velocity = if leaps {
            fall.jumps = 1;
            LEAP * limits.launch()
        } else {
            0.0
        };
        return None;
    }
    match hold.kind {
        HoldKind::Climb => climbing(
            world,
            assets,
            body,
            limits,
            grip,
            fall,
            (sx, sz),
            into,
            step,
        ),
        HoldKind::Hang => {
            fall.regrab = (fall.regrab - dt).max(0.0);
            if ask.leap || (into > GRAB && fall.regrab <= 0.0) {
                // Pulls up, if there's room on top.
                if room_on_top(world, assets, body, hold) {
                    // At its own speed, with its own take; else as a
                    // mantle from beside the wall does.
                    let kind = if grip.pull_up > 0.0 {
                        HoldKind::PullUp
                    } else {
                        HoldKind::Mantle
                    };
                    fall.climb = Some(Hold { kind, ..hold });
                }
            } else {
                let along = if grip.shimmy > 0.0 {
                    grip.shimmy * dt
                } else {
                    step
                };
                shimmy(
                    world,
                    assets,
                    body,
                    limits,
                    fall,
                    hold,
                    (sx, sz),
                    into,
                    along,
                );
            }
        }
        HoldKind::Mantle => mantling(world, assets, body, limits, fall, hold, step),
        HoldKind::PullUp => {
            let speed = if grip.pull_up > 0.0 {
                grip.pull_up
            } else {
                grip.speed
            };
            pulling_up(world, assets, body, limits, fall, hold, speed * dt);
        }
    }
    Some(face)
}

/// Whether there's room to stand on the ledge a hang holds.
fn room_on_top(world: &World, assets: &Assets, body: &Body, hold: Hold) -> bool {
    let [nx, nz] = hold.wall;
    let reach = body.radius + REACH;
    let (x, z) = (body.pivot_x - nx * reach, body.pivot_z - nz * reach);
    let above = Vector3::new(x, hold.top + SKIN, z);
    solid_hit(
        world,
        assets,
        body,
        above,
        Vector3::new(0.0, body.height, 0.0),
    )
    .is_none()
}

/// A climbing step: along the wall, then up or down by how hard it's
/// pushed toward or away; over the top, or down to stand.
#[allow(clippy::too_many_arguments)]
fn climbing(
    world: &mut World,
    assets: &Assets,
    body: &mut Body,
    limits: &Limits,
    grip: &Grip,
    fall: &mut Fall,
    (sx, sz): (f32, f32),
    into: f32,
    step: f32,
) {
    let Some(hold) = fall.climb else {
        return;
    };
    let [nx, nz] = hold.wall;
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
        rise(world, assets, body, up);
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
            return;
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
            if let Some(wall) = across(hit.normal) {
                fall.climb = Some(Hold { wall, ..hold });
            }
        }
        None if up > 0.0 => over_the_top(world, assets, body, limits, fall, hold.wall),
        None => {
            // Off the bottom of it: it falls from here.
            fall.climb = None;
            fall.airborne = true;
            fall.regrab = REGRAB;
        }
    }
}

/// Up by `up`, stopping under a ceiling.
fn rise(world: &mut World, assets: &Assets, body: &mut Body, up: f32) {
    let head = Vector3::new(body.pivot_x, body.feet_y + body.height - SKIN, body.pivot_z);
    let rise = match solid_hit(world, assets, body, head, Vector3::new(0.0, up + SKIN, 0.0)) {
        Some(hit) => (hit.distance - 2.0 * SKIN).clamp(0.0, up),
        None => up,
    };
    body.shift(world, 0.0, rise, 0.0);
}

/// Over the top: it steps onto what's there, its front over the top's
/// edge, and walks on from there (or, over a thin wall, falls off its far
/// side as it walks on: a vault). A step no further than a grab reaches,
/// as a walk would take it (the server checks how far a character goes in
/// a frame).
fn over_the_top(
    world: &mut World,
    assets: &Assets,
    body: &mut Body,
    limits: &Limits,
    fall: &mut Fall,
    [nx, nz]: [f32; 2],
) {
    fall.climb = None;
    let mut pushing = crate::push::Pushing::default();
    let (mx, mz) = walls(
        world,
        assets,
        body,
        limits,
        &mut pushing,
        -nx * REACH,
        -nz * REACH,
    );
    body.shift(world, mx, 0.0, mz);
    if let Some(dy) = ground(world, assets, body, limits, heading(mx, mz), mx.hypot(mz)) {
        body.shift(world, 0.0, dy, 0.0);
        fall.grounded = true;
    }
}

/// How far a pull-up steps on once up: its whole box onto the top, and a
/// skin.
pub(crate) fn pull_onto(body: &Body, [nx, nz]: [f32; 2]) -> f32 {
    2.0 * (body.half[0] * nx.abs() + body.half[1] * nz.abs()) + SKIN
}

/// A pull-up's step (`PullUpSpeed`): up toward the ledge's top by `step`,
/// then on along the top by `step` at a time until its whole box is on
/// it ([`pull_onto`]), so its take (`PullUp`) stands up and steps on in
/// time. A ceiling that stops it rising lets go; a wall on the top ends it
/// where it is.
fn pulling_up(
    world: &mut World,
    assets: &Assets,
    body: &mut Body,
    limits: &Limits,
    fall: &mut Fall,
    hold: Hold,
    step: f32,
) {
    let left = hold.top - body.feet_y;
    if left > 1e-3 {
        let before = body.feet_y;
        rise(world, assets, body, step.min(left));
        if body.feet_y - before < 1e-4 && step > 0.0 {
            fall.climb = None;
            fall.airborne = true;
            fall.regrab = REGRAB;
        }
        return;
    }
    let [nx, nz] = hold.wall;
    let go = (pull_onto(body, hold.wall) - hold.on).min(step).max(0.0);
    let mut pushing = crate::push::Pushing::default();
    let (mx, mz) = walls(
        world,
        assets,
        body,
        limits,
        &mut pushing,
        -nx * go,
        -nz * go,
    );
    body.shift(world, mx, 0.0, mz);
    let moved = mx.hypot(mz);
    let on = hold.on + moved;
    if on >= pull_onto(body, hold.wall) - 1e-4 || moved < go * 0.5 {
        fall.climb = None;
        if let Some(dy) = ground(world, assets, body, limits, heading(mx, mz), moved) {
            body.shift(world, 0.0, dy, 0.0);
        }
        fall.grounded = true;
    } else {
        fall.climb = Some(Hold { on, ..hold });
    }
}

/// A mantling step: up toward the ledge's top at `ClimbSpeed`, then over.
/// A ceiling that stops it lets go.
fn mantling(
    world: &mut World,
    assets: &Assets,
    body: &mut Body,
    limits: &Limits,
    fall: &mut Fall,
    hold: Hold,
    step: f32,
) {
    let left = hold.top - body.feet_y;
    if left > 1e-3 {
        let before = body.feet_y;
        rise(world, assets, body, step.min(left));
        if body.feet_y - before < 1e-4 && step > 0.0 {
            fall.climb = None;
            fall.airborne = true;
            fall.regrab = REGRAB;
            return;
        }
    }
    if hold.top - body.feet_y <= 1e-3 {
        over_the_top(world, assets, body, limits, fall, hold.wall);
    }
}

/// A hanging step: along the ledge, no further than its end.
#[allow(clippy::too_many_arguments)]
fn shimmy(
    world: &mut World,
    assets: &Assets,
    body: &mut Body,
    limits: &Limits,
    fall: &mut Fall,
    hold: Hold,
    (sx, sz): (f32, f32),
    into: f32,
    step: f32,
) {
    let [nx, nz] = hold.wall;
    let (along_x, along_z) = (sx + into * nx, sz + into * nz);
    if heading(along_x, along_z).is_none() {
        return;
    }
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
    let y = hold.top - LEDGE_SLACK - SKIN;
    let still = ledge(
        world,
        assets,
        body,
        limits,
        (-nx, -nz),
        y,
        hold.top - LEDGE_SLACK,
        hold.top + LEDGE_SLACK,
    );
    match still {
        Some((wall, top)) => {
            body.shift(world, 0.0, top - body.height - body.feet_y, 0.0);
            fall.climb = Some(Hold { wall, top, ..hold });
        }
        // The ledge ends: it goes no further.
        None => body.shift(world, -mx, 0.0, -mz),
    }
}

/// Whether a character whose root is at `at`, reaching `half_width`
/// across from it and with its feet `feet` below it, is beside something
/// controller `id` lets it hold on to (the server's check of a climbing,
/// hanging or mantling character, `net`'s `CharacterCheck`): a ladder,
/// with `WallClimb` or `WallJump` a wall, and with `MantleHeight` or
/// `LedgeGrab` a ledge whose top is no further than its height from its
/// root. Looks
/// round it in eight directions, at its feet, its root and as far above,
/// a little further than a grab reaches. Never with `ClimbSpeed` 0.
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
    let wall_jump = crate::wall_jump::on(world, id);
    if !grip.looks() && !wall_jump {
        return false;
    }
    let slope_cos = Limits::read(world, id).slope_cos;
    let ledges = grip.mantle > 0.0 || grip.ledges;
    let params = axcenity_physics::QueryParams {
        filter: vec![character],
        respect_can_collide: true,
        characters: true,
        ..Default::default()
    };
    let reach = half_width.max(0.25) + REACH + 0.5;
    let heights = [at.y - feet + 2.0 * SKIN, at.y, at.y + feet];
    (0..8).any(|turn| {
        let angle = turn as f32 * std::f32::consts::FRAC_PI_4;
        let (ux, uz) = (angle.sin(), angle.cos());
        heights.iter().any(|&y| {
            let Some(hit) = axcenity_physics::raycast(
                world,
                assets,
                Vector3::new(at.x, y, at.z),
                Vector3::new(ux * reach, 0.0, uz * reach),
                &params,
            ) else {
                return false;
            };
            if climbable(world, &hit, grip.walls, slope_cos) {
                return true;
            }
            // A wall it may jump off.
            if wall_jump
                && hit.distance > 0.0
                && hit.normal.y.abs() < UPRIGHT
                && hit.normal.y < slope_cos - 1e-4
            {
                return true;
            }
            if !ledges || hit.distance <= 0.0 || hit.normal.y.abs() >= UPRIGHT {
                return false;
            }
            // A ledge's top just behind the face, within its height.
            let inside = 2.0 * SKIN + 0.05;
            let (x, z) = (hit.position.x + ux * inside, hit.position.z + uz * inside);
            let span = 2.0 * feet + REACH + 1.0;
            let from = Vector3::new(x, at.y + feet + REACH + 0.5, z);
            axcenity_physics::raycast(world, assets, from, Vector3::new(0.0, -span, 0.0), &params)
                .is_some_and(|top| top.distance > 0.0 && top.normal.y >= slope_cos - 1e-4)
        })
    })
}

/// Whether controller `id` may be held up beside something: it climbs,
/// mantles, hangs from ledges or wall jumps. When false, [`clings`] is
/// always false and needn't be asked.
pub fn holds_on(world: &World, id: InstanceId) -> bool {
    Grip::read(world, id).looks() || crate::wall_jump::on(world, id)
}

/// How fast controller `id` may go holding on, units a second: its
/// `ClimbSpeed`, or `ShimmySpeed` where a hang goes along faster, or
/// `PullUpSpeed` where a pull-up rises faster (0: it holds on to nothing).
pub fn climb_speed(world: &World, id: InstanceId) -> f32 {
    let grip = Grip::read(world, id);
    if grip.looks() {
        grip.speed.max(grip.shimmy).max(grip.pull_up)
    } else {
        0.0
    }
}
