//! The shared movement record ([`MoveFrame`]) and what other systems ask
//! of a character ([`MoveRequest`], [`Interrupt`]), from
//! `axcenity_core::locomotion`.
//!
//! [`Controllers::step`](crate::Controllers::step) records a frame for
//! each character it steps, after it moves it; the Humanoid copies it into
//! the Animator, and combat reads it with
//! [`Controllers::movement`](crate::Controllers::movement). Requests and
//! interrupts are kept per controller and applied inside the step, through
//! the controller's own probes, so a lunge stops at a wall like a walk.

use axcenity_assets::Assets;
use axcenity_core::locomotion::{
    BACK_FROM, BACK_UNTIL, Interrupt, Ledge, MoveFrame, MoveKind, MoveRequest, Warp,
};
use axcenity_core::{InstanceId, Vector3, World};

use crate::climb::{Hold, HoldKind, REACH};
use crate::{Body, Fall, SKIN, solid_hit, wrap_angle};

/// Slower across the ground than this (units a second), a character has
/// no heading.
const HEADING_FROM: f32 = 0.5;

/// Across-the-ground speed under which a character counts as standing
/// still, units a second (as the Humanoid's own cut-off).
const STILL: f32 = 0.5;
/// Seconds a landing reads as [`MoveKind::Land`].
const LAND_TIME: f32 = 0.25;
/// Seconds a knockback's push takes to fade.
const PUSH_FADE: f32 = 0.4;
/// How far behind a ledge's face a vault looks for the far side, units.
const DEPTH_REACH: f32 = 3.0;

/// One character's record between steps.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Tracked {
    pub(crate) frame: MoveFrame,
    /// Its feet's height when the current kind began.
    start_feet: f32,
    /// Whether it hung from a ledge before this mantle (a climb up).
    from_hang: bool,
}

/// An interrupt that's running: how long it has run.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Running {
    pub(crate) interrupt: Interrupt,
    pub(crate) elapsed: f32,
}

impl Running {
    pub(crate) fn new(mut interrupt: Interrupt) -> Self {
        if !interrupt.kind.interrupted() {
            interrupt.kind = MoveKind::Stagger;
        }
        if !(interrupt.seconds.is_finite() && interrupt.seconds > 0.0) {
            interrupt.seconds = 0.0;
        }
        Self {
            interrupt,
            elapsed: 0.0,
        }
    }

    pub(crate) fn phase(&self) -> f32 {
        if self.interrupt.seconds > 0.0 {
            (self.elapsed / self.interrupt.seconds).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// This step's share of the knockback across the ground, units: the
    /// push fades out over [`PUSH_FADE`] seconds.
    pub(crate) fn pushed(&self, dt: f32) -> (f32, f32) {
        let fade = (1.0 - self.elapsed / PUSH_FADE).max(0.0);
        (
            self.interrupt.push.x * fade * dt,
            self.interrupt.push.z * fade * dt,
        )
    }
}

/// A request's speed scale, in 0..=2 (1 when it isn't a number).
pub(crate) fn speed_scale(request: &MoveRequest) -> f32 {
    if request.speed_scale.is_finite() {
        request.speed_scale.clamp(0.0, 2.0)
    } else {
        1.0
    }
}

/// This step of a warp: the move across the ground toward its point, and
/// the warp as it's left (`None` once it's done).
pub(crate) fn warp_step(warp: Warp, body: &Body, dt: f32) -> ((f32, f32), Option<Warp>) {
    let (dx, dz) = (warp.to.x - body.pivot_x, warp.to.z - body.pivot_z);
    let distance = dx.hypot(dz);
    if !(warp.seconds.is_finite() && warp.seconds > 0.0)
        || !distance.is_finite()
        || distance < 0.05
        || warp.max_distance <= 0.0
    {
        return ((0.0, 0.0), None);
    }
    let share = (dt / warp.seconds).min(1.0);
    let step = (distance * share).min(warp.max_distance);
    let (sx, sz) = (dx / distance * step, dz / distance * step);
    let left = Warp {
        seconds: warp.seconds - dt,
        max_distance: warp.max_distance - step,
        ..warp
    };
    ((sx, sz), (left.seconds > 0.0).then_some(left))
}

/// A body with further than this (radians) still to turn toward its walk
/// is turning round to it, not walking backward.
pub const TURNING_ROUND: f32 = 45.0 * std::f32::consts::PI / 180.0;

/// The facing (radians, 0 is -Z) from the body toward `point`.
pub(crate) fn facing_toward(body: &Body, point: Vector3) -> Option<f32> {
    let (dx, dz) = (point.x - body.pivot_x, point.z - body.pivot_z);
    (dx.hypot(dz) > 1e-3).then(|| (-dx).atan2(-dz))
}

/// What a grounded or airborne character is doing from its fall state.
pub(crate) struct Seen<'a> {
    pub(crate) fall: Option<&'a Fall>,
    pub(crate) crouched: bool,
    pub(crate) seated: bool,
    pub(crate) custom: bool,
    pub(crate) down: bool,
    pub(crate) interrupt: Option<&'a Running>,
    pub(crate) landed: bool,
    /// Its feet's height before this step.
    pub(crate) feet_before: f32,
    /// Walk and run speeds, for telling a run.
    pub(crate) walk: f32,
    pub(crate) run: f32,
    /// Where its body faces (radians about up; 0 faces -Z), when the
    /// controller turns it.
    pub(crate) facing: Option<f32>,
    /// How far the body still turns to face where it goes (radians), when
    /// it's turning toward its walk (`Intent::turn`).
    pub(crate) turning: Option<f32>,
}

/// The kind a character's state reads as, before phases.
fn kind_of(seen: &Seen, last: &Tracked, velocity: Vector3, dt: f32) -> MoveKind {
    if seen.seated {
        return MoveKind::Seated;
    }
    if let Some(running) = seen.interrupt {
        return running.interrupt.kind;
    }
    if seen.down {
        return MoveKind::Down;
    }
    if seen.custom {
        return MoveKind::Custom;
    }
    let Some(fall) = seen.fall else {
        return MoveKind::Idle;
    };
    let across = velocity.x.hypot(velocity.z);
    if fall.swimming {
        return MoveKind::Swim;
    }
    if fall.vault.is_some() {
        return MoveKind::Vault;
    }
    if let Some(hold) = fall.climb {
        return match hold.kind {
            HoldKind::Climb => MoveKind::Climb,
            HoldKind::Hang if across > STILL => MoveKind::Shimmy,
            HoldKind::Hang => MoveKind::Hang,
            HoldKind::PullUp => MoveKind::ClimbUp,
            HoldKind::Mantle
                if matches!(last.frame.kind, MoveKind::Hang | MoveKind::Shimmy)
                    || (last.frame.kind == MoveKind::ClimbUp && last.from_hang) =>
            {
                MoveKind::ClimbUp
            }
            HoldKind::Mantle => match last.frame.kind {
                MoveKind::Vault | MoveKind::Mantle => last.frame.kind,
                _ => MoveKind::Mantle,
            },
        };
    }
    if fall.slide.is_some() || fall.run_slide.is_some() {
        return MoveKind::Slide;
    }
    // Out of a high landing: a roll, or a hard landing for as long as its
    // legs take it (`landing.rs`).
    if let Some(recovery) = fall.landing {
        return if recovery.roll {
            MoveKind::Roll
        } else {
            MoveKind::Land
        };
    }
    if !fall.grounded {
        if !fall.airborne {
            return MoveKind::Fall;
        }
        if fall.velocity > 0.0 {
            let kicked = fall.kick[0] != 0.0 || fall.kick[1] != 0.0;
            return if kicked || last.frame.kind == MoveKind::WallJump {
                MoveKind::WallJump
            } else {
                MoveKind::Jump
            };
        }
        return MoveKind::Fall;
    }
    // A landing reads Land for its first frame, and on for LAND_TIME while
    // it stands still.
    let landing = last.frame.kind == MoveKind::Land && last.frame.time + dt < LAND_TIME;
    if seen.landed || (landing && across < STILL) {
        return MoveKind::Land;
    }
    if seen.crouched {
        return if across < STILL {
            MoveKind::Crouch
        } else {
            MoveKind::CrouchWalk
        };
    }
    if across < STILL {
        MoveKind::Idle
    } else if seen.run > seen.walk && across > (seen.walk + seen.run) * 0.5 {
        MoveKind::Run
    } else {
        MoveKind::Walk
    }
}

/// The next record for a character from what it was and what it did this
/// step. `ledge` finds what the hands hold the first time a hold needs it.
pub(crate) fn next(
    seen: &Seen,
    last: &Tracked,
    body: &Body,
    velocity: Vector3,
    dt: f32,
    ledge: impl FnOnce(&Hold) -> Option<Ledge>,
) -> Tracked {
    let kind = kind_of(seen, last, velocity, dt);
    let same = kind == last.frame.kind;
    let time = if same { last.frame.time + dt } else { 0.0 };
    let start_feet = if same {
        last.start_feet
    } else {
        seen.feet_before
    };
    let from_hang = if same {
        last.from_hang
    } else {
        matches!(last.frame.kind, MoveKind::Hang | MoveKind::Shimmy)
    };
    // A vault at a run holds its wall's top as a mantle does.
    let vault = seen.fall.and_then(|fall| fall.vault);
    let recovery = seen.fall.and_then(|fall| fall.landing);
    let hold = seen
        .fall
        .and_then(|fall| fall.climb)
        .or(vault.map(|vault| Hold {
            wall: vault.wall,
            kind: HoldKind::Mantle,
            top: vault.top,
            on: 0.0,
        }));
    // The ledge is kept for the whole of a hold; a new hold finds it again.
    // Its edge point stays in front of the body's middle as a hang goes
    // along it (kept where it was grabbed, the hands stretched back there
    // and a pull-up after a shimmy reached for it).
    let ledge = match hold {
        Some(hold) if kind.holds_on() && kind != MoveKind::Climb => {
            let kept = last
                .frame
                .ledge
                .filter(|kept| last.frame.kind.holds_on() && (kept.top - hold.top).abs() < 0.01)
                .map(|kept| {
                    let along = (body.pivot_x - kept.edge.x) * kept.along.x
                        + (body.pivot_z - kept.edge.z) * kept.along.z;
                    Ledge {
                        edge: Vector3::new(
                            kept.edge.x + kept.along.x * along,
                            kept.edge.y,
                            kept.edge.z + kept.along.z * along,
                        ),
                        ..kept
                    }
                });
            kept.or_else(|| {
                ledge(&hold).map(|found| Ledge {
                    height: found.top - start_feet,
                    ..found
                })
            })
        }
        _ => None,
    };
    // A mantle over something too thin to stand on is a vault.
    let kind = match (kind, ledge) {
        (MoveKind::Mantle, Some(Ledge { depth: Some(_), .. })) => MoveKind::Vault,
        _ => kind,
    };
    // Stepping over, the hand goes most of the way across the top and stays
    // on it until the other foot is down beyond.
    let ledge = match (kind, vault) {
        (MoveKind::Vault, Some(vault)) if vault.steps => ledge.map(|ledge| Ledge {
            let_go: Some(crate::vault::STEP_LET_GO_PHASE),
            hand_in: Some(crate::vault::step_hand_in(ledge.across, body.height)),
            ..ledge
        }),
        _ => ledge,
    };
    let phase = match kind {
        MoveKind::Vault if vault.is_some() => vault.map(|vault| vault.phase()),
        // A pull-up's goes on as it steps on along the top.
        MoveKind::ClimbUp if hold.is_some_and(|hold| hold.kind == HoldKind::PullUp) => {
            hold.map(|hold| {
                let way =
                    (hold.top - start_feet).max(0.0) + crate::climb::pull_onto(body, hold.wall);
                if way > 1e-3 {
                    ((body.feet_y - start_feet + hold.on) / way).clamp(0.0, 1.0)
                } else {
                    1.0
                }
            })
        }
        MoveKind::Vault | MoveKind::Mantle | MoveKind::ClimbUp => hold
            .filter(|hold| hold.kind == HoldKind::Mantle)
            .map(|hold| {
                let rise = hold.top - start_feet;
                if rise > 1e-3 {
                    ((body.feet_y - start_feet) / rise).clamp(0.0, 1.0)
                } else {
                    1.0
                }
            }),
        MoveKind::Roll | MoveKind::Land if recovery.is_some() => {
            recovery.map(|recovery| recovery.phase())
        }
        MoveKind::Land => Some((time / LAND_TIME).clamp(0.0, 1.0)),
        MoveKind::Stagger | MoveKind::Down => seen.interrupt.map(Running::phase),
        _ => None,
    };
    // Which way it goes next to where it faces (0 ahead, left positive).
    let heading = seen
        .facing
        .filter(|_| velocity.x.hypot(velocity.z) > HEADING_FROM)
        .map(|facing| wrap_angle((-velocity.x).atan2(-velocity.z) - facing));
    // A body turning round to face its new way (third person) walks
    // round, not backward: only one that keeps facing ahead (first person,
    // a strafe) backs away.
    let turning_round = seen.turning.is_some_and(|turn| turn.abs() > TURNING_ROUND);
    let backward = !turning_round
        && heading.is_some_and(|heading| {
            heading.abs()
                > if last.frame.backward {
                    BACK_UNTIL
                } else {
                    BACK_FROM
                }
        });
    Tracked {
        frame: MoveFrame {
            kind,
            phase,
            time,
            velocity,
            grounded: seen.fall.is_some_and(|fall| fall.grounded),
            ledge,
            heading,
            backward,
        },
        start_feet,
        from_hang,
    }
}

/// What the hands of a character holding `hold` hold: the face ahead of
/// its middle at the ledge's height, its edge and how thick it is. `ahead`
/// is how much further than arm's length the face may be (a vault looks
/// for it from where it took off).
pub(crate) fn find_ledge(
    world: &World,
    assets: &Assets,
    body: &Body,
    hold: &Hold,
    ahead: f32,
) -> Option<Ledge> {
    let [nx, nz] = hold.wall;
    let (ux, uz) = (-nx, -nz);
    let reach = body.radius + REACH + 0.5 + ahead.max(0.0);
    let y = hold.top - 2.0 * SKIN - 0.05;
    let origin = Vector3::new(body.pivot_x, y, body.pivot_z);
    let hit = solid_hit(
        world,
        assets,
        body,
        origin,
        Vector3::new(ux * reach, 0.0, uz * reach),
    )?;
    let edge = Vector3::new(hit.position.x, hold.top, hit.position.z);
    // Thickness: the first point behind the face where the top is gone,
    // looking down from just over it.
    let mut depth = None;
    let mut land = None;
    let mut behind = 0.1;
    while behind <= DEPTH_REACH {
        let from = Vector3::new(
            edge.x + ux * behind,
            hold.top + SKIN + 0.05,
            edge.z + uz * behind,
        );
        let down = solid_hit(world, assets, body, from, Vector3::new(0.0, -0.2, 0.0));
        if down.is_none() {
            depth = Some(behind - 0.05);
            // Where the far side's ground is, from there.
            let past = Vector3::new(
                edge.x + ux * (behind + body.radius + 0.1),
                hold.top + SKIN,
                edge.z + uz * (behind + body.radius + 0.1),
            );
            land = solid_hit(world, assets, body, past, Vector3::new(0.0, -64.0, 0.0))
                .map(|ground| ground.position);
            break;
        }
        behind += 0.1;
    }
    let across = depth;
    // Deep enough to stand on: not a vault.
    if depth.is_some_and(|depth| depth >= 2.0 * body.radius) {
        depth = None;
        land = None;
    }
    let normal = Vector3::new(nx, 0.0, nz);
    Some(Ledge {
        part: hit.instance,
        edge,
        normal,
        along: Vector3::new(-nz, 0.0, nx),
        top: hold.top,
        height: hold.top - body.feet_y,
        depth,
        land,
        let_go: None,
        hand_in: None,
        across,
    })
}

/// Who asked what of whom, kept by [`Controllers`](crate::Controllers).
#[derive(Default)]
pub(crate) struct Asks {
    pub(crate) requests: std::collections::BTreeMap<InstanceId, MoveRequest>,
    pub(crate) interrupts: std::collections::BTreeMap<InstanceId, Running>,
    pub(crate) tracked: std::collections::BTreeMap<InstanceId, Tracked>,
}

impl Asks {
    pub(crate) fn retain(&mut self, world: &World) {
        self.requests.retain(|id, _| world.get(*id).is_some());
        self.interrupts.retain(|id, _| world.get(*id).is_some());
        self.tracked.retain(|id, _| world.get(*id).is_some());
    }

    /// Whether combat asks `id` to move: an interrupt running or a lunge
    /// to make, so a character standing idle that nothing else moves is
    /// staggered, knocked back and lunges too.
    pub(crate) fn moves(&self, id: InstanceId) -> bool {
        self.interrupts.contains_key(&id)
            || self
                .requests
                .get(&id)
                .is_some_and(|request| request.warp.is_some())
    }
}

/// The walk's own speed after a step that `moved` the body (units, across
/// the ground), for the controller's momentum: without what a knockback
/// pushed it by (`knocked`) or a lunge moved it (`lunging`), which aren't
/// the walk's and end on their own. A lunge replaces the walk, so nothing
/// of it is kept. A push that was stopped short (a wall, the one it was
/// pushed into) leaves no speed back against it: taking the whole push away
/// from a move that fell short of it would leave the body running the
/// other way (a lunge stopped by its target ran its attacker backwards).
pub(crate) fn walk_left(
    moved: (f32, f32),
    knocked: (f32, f32),
    lunging: bool,
    dt: f32,
) -> [f32; 2] {
    if lunging || dt <= 0.0 {
        return [0.0, 0.0];
    }
    let mut left = (moved.0 - knocked.0, moved.1 - knocked.1);
    let push = knocked.0.hypot(knocked.1);
    if push > 0.0 {
        let along = (left.0 * knocked.0 + left.1 * knocked.1) / push;
        if along < 0.0 {
            left.0 -= along * knocked.0 / push;
            left.1 -= along * knocked.1 / push;
        }
    }
    [left.0 / dt, left.1 / dt]
}
