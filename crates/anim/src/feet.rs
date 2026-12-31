//! A character controller's `FootPlacement` (Phase 79): each foot is
//! planted on what's under it, on slopes and stairs, and the hips lower to
//! match. It runs on each device, after the Animator's pose, from the
//! MeshPart's bones and rays the host's [`GroundProbe`] casts (`anim` has no
//! physics of its own).
//!
//! A foot keeps the height the animation gives it above the character's
//! feet, moved by how much higher or lower the ground under it is than the
//! bottom of the MeshPart: a walk's lifted foot stays lifted, and on flat
//! ground nothing changes. So a character in the air, with no ground near
//! its feet, plays its plain animation.
//!
//! A foot the animation puts down stays where it was put (foot locking,
//! 2026-12-20, Paul's showcase review: foot placement and weight): while
//! its ankle is down, a walk or a turn played at a speed that doesn't match
//! the character's doesn't slide it along the ground. It's held in the
//! space of the part it stands on, so it rides a moving platform or a
//! turning carousel, and let go, easing back to the animation in a short
//! step, once the animation lifts it or would carry it more than a share
//! of the leg away.
//!
//! Heel and toes (2026-12-25, characters reacting to their surroundings):
//! each foot looks at the ground under its heel and under the ball of its
//! foot. On a slope both agree and the foot lies along it. At a stair's
//! edge they don't: a foot whose toes are on the step above stands on the
//! ball of its foot, heel down, pitched up no more than an ankle bends; one
//! whose toes hang over a drop stays flat on its heel, as a foot does at
//! the top of a stair, rather than tipping into the air.
//!
//! Step smoothing: the controller lifts its box onto a step, or drops it
//! off one, in a single frame. The hips don't jump with it: they keep the
//! height they had and ease to the new one over a short moment, while the
//! feet stay on the ground, so walking up and down stairs is a rise and
//! fall instead of a string of pops. Only the step is eased; walking along
//! a slope (where the box's height changes as the ground does) and falls
//! and jumps (with no ground near the feet) follow the box at once.

use axcenity_assets::{Assets, Pose, Rig};
use axcenity_core::{InstanceId, Value, Vector3, World};
use glam::{Quat, Vec3};

use crate::ik;
use crate::ragdoll::{self, Side, bone_kind, common_ancestor};

/// A foot or the hips are this many seconds from where they're going.
const SMOOTHING: f32 = 0.06;
/// Ground steeper than this (the normal's height) isn't stood on: it's a
/// wall beside the foot.
const SHALLOWEST_NORMAL: f32 = 0.5;
/// On a slope steeper than this (rise over run), the hips go down for the
/// lower foot only `SLOPE_DIP_SHARE` of the leg (about 5 cm) past standing
/// over the ground under the box's middle (2026-12-30, the coordinator on
/// the uphill film: he climbed in lunges, the hips sunk 14 to 16 cm on 20
/// degrees, the back leg stretched far behind).
const SLOPE_FROM: f32 = 0.05;
const SLOPE_DIP_SHARE: f32 = 0.06;
/// How far up or down a foot looks, as a share of the leg's length.
const REACH_SHARE: f32 = 0.5;
/// A foot this far above its resting height, as a share of the leg's
/// length, has left the ground and isn't laid flat on it.
const LIFTED_SHARE: f32 = 0.25;
/// An animated ankle within this share of the leg above its resting height
/// is down: the foot is held where it was put.
const DOWN_SHARE: f32 = 0.06;
/// Going faster than this along the ground (units a second), a foot the
/// animation carries forward from the box faster than this share of the
/// box's speed is swinging through the air, never down.
const SWINGING_FROM: f32 = 3.0;
const SWINGING_PACE: f32 = 0.25;
/// A held foot the animation would carry farther than this share of the
/// leg from where it was put (along the ground) is let go: the step the
/// animation would have taken.
const DRIFT_SHARE: f32 = 0.5;
/// A held foot rolls onto the ball of its foot once the animation has the
/// ball this share of the leg lower than the ankle (measured from where
/// each rests), and back onto the heel the other way.
const ROLL_SHARE: f32 = 0.01;
/// A foot is held in this many seconds, and let go in this many.
const HOLD_IN: f32 = 0.03;
const LET_GO: f32 = 0.12;
/// A held foot farther from its hip than this share of its leg is let go:
/// the leg can't reach it, so holding it would lift it off the ground.
const HELD_REACH_SHARE: f32 = 0.99;
const HOVER_SHARE: f32 = 0.015;
/// A foot let go while the animation still has it down steps across to the
/// animation: lifted at the middle by this share of how far it goes, at
/// most `STEP_LIFT_SHARE` of the leg, instead of sliding along the ground.
const STEP_RISE: f32 = 0.5;
const STEP_LIFT_SHARE: f32 = 0.12;
/// Such a step takes this many seconds.
const STEP_TIME_TAKEN: f32 = 0.22;
/// Past half way, a step waits in the air while the animation's foot is
/// still moving along (as the walk blends into standing): at this speed
/// (units a second) it goes on at half its pace, faster slower still.
const STEP_WAIT_SPEED: f32 = 0.5;
/// The longest a step waits so, in seconds.
const STEP_MOST_WAIT: f32 = 0.3;
/// It waits only while the other foot stays planted (else both were off
/// the ground at once), and while the body is stopping, the box slowing by
/// more than `STEP_WAIT_SLOWING` (units a second, each second), or stopped,
/// slower than `STEP_WAIT_STILL` (units a second): setting off, the
/// animation's feet slip along the ground as the body speeds up, and
/// waiting on them slid the foot along.
const STEP_WAIT_SLOWING: f32 = 2.0;
const STEP_WAIT_STILL: f32 = 1.0;
/// Standing still, a foot held heel up (`SETTLE_HEEL`) more than this
/// share of the leg (about 7 cm) from where the animation has it steps
/// across to it, once the box has gone slower than `SETTLE_SPEED` (units
/// a second) for `SETTLE_AFTER` seconds, and the animation's foot as long
/// (so a fighter's footwork and a turn on the spot are left to their own
/// steps), one foot at a time and low, as a person shuffles a foot in
/// after stopping. (2026-12-30, Paul: feet off the
/// ground standing. A foot left behind by a stop, or where it landed,
/// was held 11 to 27 cm from the idle's for good, its heel raised up to
/// 6 cm to reach the ground.)
const SETTLE_SHARE: f32 = 0.08;
const SETTLE_SPEED: f32 = 0.2;
const SETTLE_AFTER: f32 = 0.3;
/// ... and only a foot held with its heel raised more than this (radians)
/// to reach: a fighter's stance, held a little off the clip's, is its own.
const SETTLE_HEEL: f32 = 0.05;
/// A step asked for (`Run::step_foot`: a punch's step-in, say) skims the
/// floor: lifted by this share of how far it goes, at most
/// `SKIM_LIFT_SHARE` of the leg (about 2.5 cm).
const SKIM_RISE: f32 = 0.15;
const SKIM_LIFT_SHARE: f32 = 0.03;
/// A step that follows the other foot's asked one (the rear foot coming up
/// behind a punch's step-in) lifts a little higher, by this share of how far
/// it goes, at most `FOLLOW_LIFT_SHARE` of the leg (about 5 cm): low, but
/// clear of the floor.
const FOLLOW_RISE: f32 = 0.3;
const FOLLOW_LIFT_SHARE: f32 = 0.06;
/// A foot held on its ball turns heel up to keep its ankle within reach of
/// the hip, as the heel lifts at toe-off, until its sole is pitched this
/// far (radians, 55°) from the ground: as far as a shoe bends at the ball.
/// The toes stay on the ground, bent there.
const MOST_SHOE_PITCH: f32 = 0.96;
/// Past that, the toes turn on their tips, lifting the ball and the foot
/// with it (the foot no steeper), at most this far (radians, 40°). A hip
/// that needs more peels the tips off the ground too, as at the end of a
/// stride.
const MOST_TIP_PITCH: f32 = 0.7;
/// The toes reach this share of the way from the ankle to the ball past the
/// ball.
const TOE_SHARE: f32 = 0.45;
/// The hips dip at most this share of the leg so a foot on its toes can
/// reach, past what the shoe allows, going down and up again over about
/// `DIP_TIME` seconds, so quick turns don't bob the body.
const MOST_DIP_SHARE: f32 = 0.03;
const DIP_TIME: f32 = 0.15;
/// The heel goes up and down again over about this many seconds.
const HEEL_TIME: f32 = 0.06;
/// A character moved farther than this share of a leg in one frame along
/// the ground was put there (teleported): its feet aren't held.
const PUT_SHARE: f32 = 0.5;
/// How far a foot standing on the ball of its foot pitches up at most
/// (heel down), and down at most along a slope (toes down), in radians:
/// about as far as an ankle bends with the body's weight on it.
const MOST_TOES_UP: f32 = 0.52;
const MOST_TOES_DOWN: f32 = 0.35;
/// Heel and toes this far apart in height (a share of the foot's length)
/// beyond what the ground's slope under the heel says are at an edge.
const EDGE_SHARE: f32 = 0.2;
/// The hips ease onto a new step in about this many seconds.
const STEP_TIME: f32 = 0.11;
/// A change of the box's height, beyond what the slope gives, smaller
/// than this (units) isn't a step; larger than this share of the leg is a
/// jump or a teleport, not eased.
const SMALLEST_STEP: f32 = 0.02;
const TALLEST_STEP_SHARE: f32 = 0.7;
/// The hips are never more than this share of the leg above the box while
/// a step down eases.
const MOST_STEP_SHARE: f32 = 0.4;

/// What a ray found (see [`GroundProbe`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundHit {
    pub position: Vector3,
    pub normal: Vector3,
    /// How far along the ray; 0 if the ray started inside something.
    pub distance: f32,
    /// The part it hit, if it was a part (a planted foot is held in its
    /// space, so it moves with it).
    pub part: Option<InstanceId>,
}

/// Casts a ray at solid ground from a point along a direction (its length
/// is how far it reaches), passing by the given parts. The hosts give
/// `character::foot_ground`.
pub type GroundProbe = fn(&World, &Assets, Vector3, Vector3, &[InstanceId]) -> Option<GroundHit>;

/// A leg's bones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Leg {
    foot: usize,
    calf: usize,
    thigh: usize,
    /// The bone under the foot, if it has one: the way the toes point.
    toe: Option<usize>,
}

/// The bones foot placement moves, and where the ankles rest.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Legs {
    hips: usize,
    legs: [Leg; 2],
    /// Each ankle's resting place in the file's space.
    rest: [Vec3; 2],
    /// Each ball of the foot's (the toe bone's joint), with toe bones.
    rest_toes: [Option<Vec3>; 2],
    /// The chest and arms that take a landing too.
    upper: Option<crate::landing_give::Upper>,
}

impl Legs {
    /// The bones of a two-legged skeleton, found by name (`LeftFoot`,
    /// `rig:RightFoot`, `foot.L`), or `None` without them.
    pub(crate) fn find(rig: &Rig) -> Option<Self> {
        let leg = |side: Side| {
            let foot = rig.bones.iter().position(|bone| {
                let (kind, on) = bone_kind(&bone.name);
                on == Some(side) && (kind == "foot" || kind == "ankle")
            })?;
            let above = ik::chain(rig, foot, 2, |_| true);
            let (&calf, &thigh) = (above.first()?, above.get(1)?);
            let toe = rig.bones.iter().position(|bone| bone.parent == Some(foot));
            Some(Leg {
                foot,
                calf,
                thigh,
                toe,
            })
        };
        let legs = [leg(Side::Left)?, leg(Side::Right)?];
        let hips = common_ancestor(rig, legs[0].thigh, legs[1].thigh)?;
        let joints = ik::joint_positions(rig, &rig.rest_pose());
        Some(Self {
            hips,
            legs,
            rest: [joints[legs[0].foot], joints[legs[1].foot]],
            rest_toes: legs.map(|leg| leg.toe.map(|toe| joints[toe])),
            upper: crate::landing_give::Upper::find(rig),
        })
    }
}

/// The way a two-legged skeleton's toes point at rest, in the file's space.
pub(crate) fn rig_forward(rig: &Rig) -> Option<Vec3> {
    let legs = Legs::find(rig)?;
    let joints = ik::joint_positions(rig, &rig.rest_pose());
    let along: Vec3 = legs
        .legs
        .iter()
        .filter_map(|leg| Some(joints[leg.toe?] - joints[leg.foot]))
        .sum();
    Vec3::new(along.x, 0.0, along.z).try_normalize()
}

/// How far a foot has been moved, and the ground it's on.
#[derive(Clone, Copy, Debug)]
struct Planted {
    lift: f32,
    normal: Vec3,
    /// Whether there's ground under it to stand on, and the part that is
    /// (`None` for ground that isn't a part, such as terrain).
    ground: Option<Option<InstanceId>>,
    /// The highest ground under the ball of the foot and the tips of its
    /// toes, from the character's bottom, for a foot in the air to clear.
    toes: Option<f32>,
}

impl Default for Planted {
    fn default() -> Self {
        Self {
            lift: 0.0,
            normal: Vec3::Y,
            ground: None,
            toes: None,
        }
    }
}

/// How high the animation lifts a foot's toes (a share of the leg) before
/// they're kept above the ground under them: a foot in the air.
const SWINGING_SHARE: f32 = 0.02;

/// Landing faster along the ground than this (units a second), the foot
/// behind steps on as soon as it's held, for this long after the touch
/// (seconds).
const LAND_STEP_SPEED: f32 = 3.0;
const LAND_STEP_TIME: f32 = 0.15;

/// Which of the two feet (`Run::holds`, `Run::step_now`) is on `side`.
fn side_index(side: Side) -> usize {
    match side {
        Side::Left => 0,
        Side::Right => 1,
    }
}

/// A foot held where it was put down.
#[derive(Clone, Copy, Debug, Default)]
struct Hold {
    /// Where it was put, in the space of the part it stands on (the world's
    /// for other ground), while it's held.
    put: Option<(Option<InstanceId>, Vec3)>,
    /// Where it was last held in the world, eased away from once let go.
    at: Vec3,
    /// How much of the way it's held there, 0 to 1.
    weight: f32,
    /// Whether what's held is the ball of the foot (the heel lifting as
    /// the foot rolls onto it) rather than the ankle.
    on_ball: bool,
    /// Whether the animation has lifted the foot since it was last let go:
    /// one let go still down isn't put down again until it has stepped.
    stepped: bool,
    /// How high the step of a foot let go while down lifts at its middle
    /// (0 for one the animation lifted).
    step: f32,
    /// How much of that step is still to go, 1 to 0.
    step_left: f32,
    /// Whether that step keeps low and within the leg's reach (asked for,
    /// or taken while the other foot's asked step is under way).
    skim: bool,
    /// How that step lifts: by this share of how far it goes, at most the
    /// second share of the leg.
    lifts: (f32, f32),
    /// How much it was held when that step began.
    from_weight: f32,
    /// While it steps, how much higher than the box's bottom the ground is
    /// where the animation has the foot, eased: the step goes from the
    /// ground where it was held to there, as a foot steps up onto a stair,
    /// instead of following the ground under it on the way (which ran the
    /// toes into the riser, and up a slope dragged the foot behind).
    ahead: f32,
    /// How long that step has waited for the animation's foot to settle.
    waited: f32,
    /// Where the animation had the ball of the foot last frame.
    was_target: Option<Vec3>,
    /// How far (radians) the heel is turned up about the ball, and the toes
    /// about their tips to lift the ball, eased.
    heel: f32,
    tip: f32,
}

/// Where a part is in the world, unscaled: what a foot standing on it is
/// held in. Ground that isn't a part is the world; `None` once the part is
/// gone.
fn ground_space(world: &World, ground: Option<InstanceId>) -> Option<glam::Mat4> {
    let Some(part) = ground else {
        return Some(glam::Mat4::IDENTITY);
    };
    let instance = world.get(part)?;
    let vector = |name| instance.property(name).and_then(Value::as_vector3);
    // Ground with no place of its own (a Terrain) is the world's.
    let (Some(orientation), Some(position)) = (vector("Orientation"), vector("Position")) else {
        return Some(glam::Mat4::IDENTITY);
    };
    let space = glam::Mat4::from_rotation_translation(
        ragdoll::rotation_of(orientation),
        ragdoll::to_vec3(position),
    );
    space.is_finite().then_some(space)
}

/// Where a character's foot placement has got to.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Run {
    /// `false` until it first runs: the feet start planted.
    started: bool,
    feet: [Planted; 2],
    holds: [Hold; 2],
    /// How far the hips are moved up (positive) or down from where the
    /// box puts them: down as far as the lowest foot needs, and, just
    /// after a step, by as much as the box jumped, easing from there.
    hips: f32,
    /// How far the hips dip so a foot on its toes at the end of a stride
    /// can still reach.
    dip: f32,
    /// Where the bottom of the box was last frame and the ground under its
    /// middle, while it stood on something.
    stood: Option<(Vec3, Vec3)>,
    /// The feet asked to step this frame (`step_foot`), left then right.
    step_now: [bool; 2],
    /// How fast the box went along the ground last frame (units a second).
    box_speed: Option<f32>,
    /// The knees giving on landing.
    give: crate::landing_give::Give,
    /// How much longer (seconds) the foot behind may still be asked to
    /// step after a landing going along.
    land_step: f32,
    /// Where the animation had each ankle last frame from the box's
    /// bottom, along the ground: how fast it swings forward.
    ankles_from_box: [Option<Vec3>; 2],
    /// How long (seconds) the box has stood still (`SETTLE_SPEED`), and
    /// each of the animation's ankles by it, and where those were by the
    /// box last frame.
    still: f32,
    anim_still: [f32; 2],
    anim_feet: [Option<Vec3>; 2],
}

impl Run {
    /// Asks the foot on `side` to step across to where the animation has
    /// it, now, if it's held: lifted a little, skimming the floor, in
    /// `STEP_TIME_TAKEN`. The other foot waits for it to land before it
    /// steps itself.
    pub(crate) fn step_foot(&mut self, side: Side) {
        self.step_now[side_index(side)] = true;
    }

    /// Whether the feet are still off where the animation has them.
    pub(crate) fn busy(&self) -> bool {
        self.feet
            .iter()
            .any(|foot| foot.lift.abs() > 1e-4 || foot.normal.y < 1.0 - 1e-5)
            || self.holds.iter().any(|hold| hold.weight > 1e-4)
            || self.hips.abs() > 1e-4
    }
}

/// The controller's `FootPlacement` for the skinned MeshPart `owner`, and
/// the Instance the controller's parts are in. `None` with no controller.
pub(crate) fn wanted(world: &World, owner: InstanceId) -> Option<(bool, InstanceId)> {
    let mut at = Some(owner);
    while let Some(id) = at.filter(|&id| id != world.workspace()) {
        let instance = world.get(id)?;
        for &child in instance.children() {
            let Some(child) = world.get(child) else {
                continue;
            };
            if child.class().is_character_controller() {
                let on = child.property("FootPlacement").and_then(Value::as_bool);
                return Some((on == Some(true), id));
            }
        }
        at = instance.parent();
    }
    None
}

/// Plants the feet of the skinned MeshPart `owner` on the ground under them
/// in `pose`, with `on` saying its `FootPlacement` is on (off, they ease back
/// to the animation). `holder` is what the character's parts are in.
#[allow(clippy::too_many_arguments)]
pub(crate) fn plant(
    world: &World,
    assets: &Assets,
    probe: GroundProbe,
    owner: InstanceId,
    holder: InstanceId,
    rig: &Rig,
    legs: &Legs,
    pose: &mut Pose,
    run: &mut Run,
    on: bool,
    frame: Option<axcenity_core::locomotion::MoveFrame>,
    dt: f64,
) {
    if !on && !run.busy() {
        return;
    }
    let Some(place) = ragdoll::placement(world, owner, rig) else {
        return;
    };
    let Some(bottom) = bottom_of(world, owner) else {
        return;
    };
    let joints = ik::joint_positions(rig, pose);
    let place_inv = place.inverse();
    let in_world = |point: Vec3| place.transform_point3(point);
    let ankles = legs.legs.map(|leg| in_world(joints[leg.foot]));
    let rest_ankles = legs.rest.map(in_world);
    let rest_toes = legs.rest_toes.map(|toe| toe.map(in_world));
    let reach = legs.legs.map(|leg| {
        let thigh = in_world(joints[leg.thigh]);
        let knee = in_world(joints[leg.calf]);
        thigh.distance(knee) + knee.distance(in_world(joints[leg.foot]))
    });
    let reach = reach[0].max(reach[1]);
    if !reach.is_finite() || reach <= 0.0 {
        return;
    }

    let toes = legs
        .legs
        .map(|leg| leg.toe.map(|toe| in_world(joints[toe])));
    // The ground is looked at where each foot is: held (or easing from a
    // hold), not where the animation has it, or a foot held on a slope
    // would sink into it or stand over it as the animation's foot moves on.
    // (Where it was held last frame; farther than a leg is a teleport.) A
    // foot stepping across looks where it left, and where it's going.
    let stepping = run
        .holds
        .map(|hold| hold.put.is_none() && hold.step_left > 0.0);
    let held_by = [0, 1].map(|side| {
        let hold = &run.holds[side];
        let by = (hold.at - ankles[side]) * if stepping[side] { 1.0 } else { hold.weight };
        let by = Vec3::new(by.x, 0.0, by.z);
        if by.length() <= reach { by } else { Vec3::ZERO }
    });
    // And from as high as a held foot is (down stairs, the box can be a
    // few steps below the foot still on the step above).
    let held_at = [0, 1].map(|side| {
        let hold = &run.holds[side];
        (hold.weight > 0.0 && held_by[side] != Vec3::ZERO).then_some(hold.at.y)
    });
    let ground = if on {
        let feet = [0, 1].map(|side| ankles[side] + held_by[side]);
        let balls = [0, 1].map(|side| toes[side].map(|toe| toe + held_by[side]));
        goals(
            world, assets, probe, owner, holder, bottom, &feet, &balls, &held_at, reach,
        )
    } else {
        Ground::default()
    };
    let ahead = if on && stepping.contains(&true) {
        goals(
            world, assets, probe, owner, holder, bottom, &ankles, &toes, &[None; 2], reach,
        )
        .feet
    } else {
        ground.feet
    };
    let goals = ground.feet;
    let seconds = (dt as f32).max(0.0);
    let follow = if !run.started {
        1.0
    } else {
        1.0 - (-seconds / SMOOTHING).exp()
    };

    // The box stepped up or down this frame: the feet and hips are where
    // they were in the world, and ease from there.
    let middle = world
        .get(owner)
        .and_then(|part| part.property("Position"))
        .and_then(Value::as_vector3)
        .map(|at| Vec3::new(at.x, bottom, at.z));
    let stepped = match (run.started, middle, ground.under, run.stood) {
        (true, Some(now), Some(_), Some((was, normal))) => {
            stepped_by(was, now, normal).filter(|jump| jump.abs() <= reach * TALLEST_STEP_SHARE)
        }
        _ => None,
    }
    .unwrap_or(0.0);
    // Which way the box goes along the ground, if it goes.
    let travel = match (middle, run.stood) {
        (Some(now), Some((was, _))) => Vec3::new(now.x - was.x, 0.0, now.z - was.z).try_normalize(),
        _ => None,
    };
    // How fast the box goes along the ground (units a second).
    let box_speed = match (middle, run.stood) {
        (Some(now), Some((was, _))) => {
            Vec3::new(now.x - was.x, 0.0, now.z - was.z).length() / (dt as f32).max(1e-4)
        }
        _ => f32::INFINITY,
    };
    let stopping = box_speed < STEP_WAIT_STILL
        || run
            .box_speed
            .is_some_and(|was| box_speed < was - STEP_WAIT_SLOWING * seconds);
    run.box_speed = box_speed.is_finite().then_some(box_speed);
    // The way the box goes, while it goes faster than `SWINGING_FROM`.
    let going = match (middle, run.stood) {
        (Some(now), Some((was, _))) if box_speed.is_finite() && box_speed > SWINGING_FROM => {
            Vec3::new(now.x - was.x, 0.0, now.z - was.z).try_normalize()
        }
        _ => None,
    };
    run.still = if box_speed < SETTLE_SPEED {
        run.still + seconds
    } else {
        0.0
    };
    // The knees give landing, by the clip's hips over the box.
    let give = match (on, middle) {
        (true, Some(now)) => {
            let clip = in_world(joints[legs.hips]).y - now.y;
            run.give
                .update(frame, now.y, clip, box_speed, reach, seconds)
        }
        _ => {
            run.give = Default::default();
            0.0
        }
    };
    // Landing going along, the foot behind steps on at once, so one foot
    // takes the landing while the other swings through.
    if run.give.landed() {
        run.land_step = LAND_STEP_TIME;
    }
    if run.land_step > 0.0 {
        run.land_step -= seconds;
        if box_speed.is_finite()
            && box_speed > LAND_STEP_SPEED
            && let (Some(now), Some((was, _))) = (middle, run.stood)
        {
            let way = Vec3::new(now.x - was.x, 0.0, now.z - was.z).normalize_or_zero();
            let behind = usize::from(ankles[1].dot(way) < ankles[0].dot(way));
            if run.holds[behind].put.is_some() {
                run.step_now[behind] = true;
                run.land_step = 0.0;
            }
        }
    }
    // Put somewhere new (moved farther than half a leg in one frame): nothing
    // held is kept where it was.
    if let (Some(now), Some((was, _))) = (middle, run.stood)
        && Vec3::new(now.x - was.x, 0.0, now.z - was.z).length() > reach * PUT_SHARE
    {
        run.holds = Default::default();
    }
    // How far the box went down (or up) along the ground, beyond a step.
    let along = match (middle, run.stood) {
        (Some(now), Some((was, _))) => now.y - was.y - stepped,
        _ => 0.0,
    };
    run.stood = middle.zip(ground.under);
    for (side, (foot, hold)) in run.feet.iter_mut().zip(&run.holds).enumerate() {
        // A held foot's ground stays where it is as the box goes on down a
        // slope (or up it): only what's new about it is eased, or the foot
        // would lag into the slope (or over it) by as far as the box goes
        // in `SMOOTHING`.
        let held = if held_by[side] == Vec3::ZERO {
            0.0
        } else if stepping[side] {
            1.0
        } else {
            hold.weight
        };
        foot.lift -= stepped + along * held;
    }
    run.hips -= stepped;

    for (side, (foot, goal)) in run.feet.iter_mut().zip(goals).enumerate() {
        let hold = &mut run.holds[side];
        foot.lift += (goal.lift - foot.lift) * follow;
        // Never eased into the ground: a foot whose ground rises faster than
        // that (running up stairs, the box climbs a step every 0.05 s) goes
        // up with it, as far as the animation has it down.
        let up = (ankles[side].y - rest_ankles[side].y)
            .min(
                toes[side]
                    .zip(rest_toes[side])
                    .map_or(f32::INFINITY, |(toe, rest)| toe.y - rest.y),
            )
            .max(0.0);
        if goal.ground.is_some() {
            foot.lift = foot.lift.max(goal.lift - up);
        }
        hold.ahead = if stepping[side] {
            let was = hold.ahead - stepped;
            was + (ahead[side].lift - was) * follow
        } else {
            foot.lift
        };
        // A foot in the air keeps its toes above the ground under them, so
        // they go over a stair's nosing instead of into the riser: a brisk
        // walk's toes pass a few centimetres off the ground (2026-12-30).
        if let (Some(ground), Some(toe), Some(rest)) = (goal.toes, toes[side], rest_toes[side]) {
            let toe_up = toe.y - rest.y;
            if toe_up > reach * SWINGING_SHARE {
                foot.lift = foot.lift.max(ground - toe_up);
                hold.ahead = hold.ahead.max(ground - toe_up);
            }
        }
        foot.normal = foot
            .normal
            .lerp(goal.normal, follow)
            .try_normalize()
            .unwrap_or(Vec3::Y);
        foot.ground = goal.ground;
    }
    // The hips go down as far as the lowest foot needs, so it can reach.
    let mut wanted_hips = goals[0].lift.min(goals[1].lift).min(0.0);
    // For a foot behind on a slope (the box's ground, or the foot's), only
    // as far as stands them over the ground under the middle of the box
    // (which rests on its uphill edge, its middle off the ground), and
    // `SLOPE_DIP_SHARE` of the leg more: a walker going up a slope, or over
    // its top, doesn't crouch to keep the foot behind on the ground, it
    // comes up on its toes and lifts it.
    let slope_of = |normal: Vec3| {
        let ny = normal.y.max(SHALLOWEST_NORMAL);
        (1.0 - ny * ny).max(0.0).sqrt() / ny
    };
    let lowest = usize::from(goals[1].lift < goals[0].lift);
    let sloped = slope_of(goals[lowest].normal) > SLOPE_FROM
        || ground
            .under
            .is_some_and(|normal| slope_of(normal) > SLOPE_FROM);
    let behind = match (travel, middle) {
        (Some(way), Some(now)) => way.dot(ankles[lowest] - now) <= 0.0,
        _ => true,
    };
    if sloped && behind && ground.under.is_some() {
        let middle = ground.middle.unwrap_or(0.0).min(0.0);
        wanted_hips = wanted_hips.max(middle - reach * SLOPE_DIP_SHARE);
    }
    let wanted_hips = wanted_hips - run.dip;
    let ease = if !run.started {
        1.0
    } else {
        1.0 - (-seconds / STEP_TIME).exp()
    };
    run.hips += (wanted_hips - run.hips) * ease;
    run.hips = run.hips.min(reach * MOST_STEP_SHARE);
    if run.hips.abs() <= 1e-4 {
        run.hips = 0.0;
    }
    run.started = true;

    // A foot the animation has down stays where it was put, along the
    // ground, until the animation lifts it or would carry it too far. It
    // turns on the end the animation has lower: the heel, then the ball of
    // the foot once the heel lifts, so the ankle rolls forward over the
    // held ball instead of dragging it.
    let mut targets = [0, 1].map(|side| ankles[side] + Vec3::Y * run.feet[side].lift);
    // How long each of the animation's feet has kept still by the box
    // (turning with it counts as moving).
    for side in [0, 1] {
        let by_box = middle.map(|middle| ankles[side] - middle);
        let moved = match (by_box, run.anim_feet[side]) {
            (Some(now), Some(was)) => now.distance(was) / seconds.max(1e-4),
            _ => f32::INFINITY,
        };
        run.anim_still[side] = if moved < SETTLE_SPEED {
            run.anim_still[side] + seconds
        } else {
            0.0
        };
        run.anim_feet[side] = by_box;
    }
    let mut heels_up = [Quat::IDENTITY; 2];
    let mut tips_up = [Quat::IDENTITY; 2];
    // How much farther than it reaches the hip is from a foot held on its
    // toes (less than nothing: how much nearer).
    let mut short = -run.dip;
    // How high the animation has each ankle and ball of the foot over where
    // they rest, and whether it has the foot down.
    let ups = [0, 1].map(|side| {
        let ankle_up = ankles[side].y - rest_ankles[side].y;
        let ball_up = toes[side]
            .zip(rest_toes[side])
            .map(|(toe, rest)| toe.y - rest.y);
        // A foot the animation swings forward faster than `SWINGING_PACE`
        // of the box's speed, as it walks on (`SWINGING_FROM`; a fighter's
        // lunge is slower), is in the air, however low: a brisk walk's
        // toes pass a few centimetres off the ground (2026-12-30), and taken
        // as down mid-swing the foot was put down and stepped again.
        let from_box =
            middle.map(|now| Vec3::new(ankles[side].x - now.x, 0.0, ankles[side].z - now.z));
        let swinging = match (going, from_box, run.ankles_from_box[side]) {
            (Some(way), Some(now), Some(was)) => {
                (now - was).dot(way) / (dt as f32).max(1e-4) > box_speed * SWINGING_PACE
            }
            _ => false,
        };
        let down =
            !swinging && ankle_up.min(ball_up.unwrap_or(f32::INFINITY)) <= reach * DOWN_SHARE;
        (ankle_up, ball_up, down)
    });
    run.ankles_from_box = [0, 1].map(|side| {
        middle.map(|now| Vec3::new(ankles[side].x - now.x, 0.0, ankles[side].z - now.z))
    });
    // One foot steps at a time, the one leading the way the body moves
    // first: the foot farther along the way the animation carries the feet
    // from where they're held.
    let carried = [0, 1]
        .into_iter()
        .filter(|&side| run.holds[side].put.is_some())
        .map(|side| targets[side] - run.holds[side].at)
        .fold(Vec3::ZERO, |sum, by| sum + Vec3::new(by.x, 0.0, by.z));
    let lead = usize::from(run.holds[1].at.dot(carried) > run.holds[0].at.dot(carried));
    let step_now = std::mem::take(&mut run.step_now);
    let in_air = frame.is_some_and(|frame| !frame.grounded);
    for side in [lead, 1 - lead] {
        // Whether the other foot is stepping: this one waits for it to land.
        let other = run.holds[1 - side];
        let other_stepping = other.put.is_none() && other.step_left > 0.0;
        let other_skims = other_stepping && other.skim;
        let other_held = other.put.is_some();
        // Asked while the other foot steps, it waits for it to land.
        let asked = step_now[side] && !other_stepping;
        let settled = run.still >= SETTLE_AFTER && run.anim_still[side] >= SETTLE_AFTER;
        run.step_now[side] |= step_now[side] && other_stepping && run.holds[side].put.is_some();
        let hold = &mut run.holds[side];
        let target = targets[side];
        let (ankle_up, ball_up, down) = ups[side];
        // Whether the other foot is down too, so this one can step. While
        // it isn't, this one carries the body and is held however far the
        // animation would carry it, while it can reach.
        let both_down = ups[1 - side].2;
        // With some give, so a foot flat on the ground keeps to one end.
        let give = reach * ROLL_SHARE * if hold.on_ball { 1.0 } else { -1.0 };
        let on_ball = ball_up.is_some_and(|up| up < ankle_up + give);
        // From the ankle to the ball, along the ground, when the ball is
        // what's held.
        let to_ball = toes[side].filter(|_| on_ball).map_or(Vec3::ZERO, |toe| {
            Vec3::new(toe.x - ankles[side].x, 0.0, toe.z - ankles[side].z)
        });
        let pivot = target + to_ball;
        // The ball of the animation's foot (its ankle without toes).
        let ball = toes[side].unwrap_or(target);
        // Where the hip will be, and how long this leg is.
        let leg = legs.legs[side];
        let hip = in_world(joints[leg.thigh]) + Vec3::Y * (run.hips + give);
        let knee = in_world(joints[leg.calf]);
        let length = hip.distance(knee) + knee.distance(ankles[side]);
        let most = length * HELD_REACH_SHARE;
        // How far the ankle is above the ball of the foot as it rests (the
        // shoe's pitch is measured from that, on the ground's slope).
        let rest_rise = rest_toes[side].map_or(0.0, |toe| rise(toe, rest_ankles[side]));
        let normal = run.feet[side].normal;
        // How the foot turns heel up on this ground.
        let shoe = Shoe {
            toes: rest_toes[side].map_or(0.0, |toe| {
                let along = toe - rest_ankles[side];
                Vec3::new(along.x, 0.0, along.z).length() * TOE_SHARE
            }),
            flat: rest_rise,
            normal,
        };
        let to_toe = toes[side].map(|toe| toe - ankles[side]);
        // A foot held flat must be within reach, or it would hang in the
        // air. One on its ball is kept, turning heel up as far as a shoe
        // allows and then lifting on the tips of the toes (`Shoe::heel_up`);
        // past that it peels off where it is, as at the end of a stride,
        // until the animation lifts it. (As far as the animation has
        // the ankle, if that's farther, and a little past: a straight
        // standing leg is let go only once its foot would lift off the ground
        // by more than `HOVER_SHARE` of the leg.)
        let longest = hip.distance(target).max(most);
        let farthest = longest + length * HOVER_SHARE;
        let reachable = |put: Vec3| {
            let ankle = Vec3::new(put.x - to_ball.x, target.y, put.z - to_ball.z);
            match to_toe.filter(|_| on_ball) {
                // Kept while it carries the body; with the other foot down
                // too it steps off instead.
                Some(to_toe) => !both_down || shoe.heel_up(hip, farthest, ankle + to_toe, ankle).2,
                None => hip.distance(ankle) <= farthest,
            }
        };
        let ground = goals[side].ground;
        let space = |part| ground_space(world, part);
        // Onto the other end: held from where the foot is now.
        if let Some((part, _)) = hold.put
            && hold.on_ball != on_ball
        {
            hold.put = space(part)
                .map(|space| (part, space.inverse().transform_point3(hold.at + to_ball)));
        }
        hold.on_ball = on_ball;
        let put = hold
            .put
            .and_then(|(part, local)| Some(space(part)?.transform_point3(local)));
        // In the air counts as a step, so a foot comes down where it lands.
        hold.stepped |= !down || in_air;
        let was_held = hold.put.is_some();
        let weight_was = hold.weight;
        // Standing a while with this foot held off the animation's: it
        // steps in.
        let settle = settled
            && hold.heel > SETTLE_HEEL
            && both_down
            && !other_stepping
            && !in_air
            && put.is_some_and(|put| {
                Vec3::new(put.x - pivot.x, 0.0, put.z - pivot.z).length() > reach * SETTLE_SHARE
            });
        hold.put = match (down, ground, put) {
            // Put down where it is now: where the animation has it, or, still
            // easing away from a hold just let go, on the way from there, so
            // nothing jumps.
            // Not while still well short of where the animation has it
            // (a start's first step, its swing cut short): that ends as a
            // step, below, so it's put down there rather than far behind.
            (true, Some(part), None)
                if !in_air
                    && (hold.stepped || hold.weight == 0.0)
                    && !short_of(hold, target, reach) =>
            {
                space(part).map(|space| {
                    hold.stepped = false;
                    let now = target + (hold.at - target) * Vec3::new(1.0, 0.0, 1.0) * hold.weight;
                    hold.at = now;
                    hold.weight = 1.0;
                    (part, space.inverse().transform_point3(now + to_ball))
                })
            }
            (true, Some(_), Some(put))
                if !asked
                    && !in_air
                    && !settle
                    && (!both_down
                        || other_stepping
                        || Vec3::new(put.x - pivot.x, 0.0, put.z - pivot.z).length()
                            <= reach * DRIFT_SHARE)
                    && reachable(put) =>
            {
                hold.at = put - to_ball;
                hold.put
            }
            _ => None,
        };
        // Let go while still down (a stop or a turn), the other foot down
        // too, or asked to step: it steps across to the animation.
        if was_held && hold.put.is_none() && down && (both_down || asked) {
            // One that has to follow the other foot's asked step (the body
            // lunging on past it in a punch's step-in) keeps low too, as a
            // fighter's rear foot comes up behind.
            hold.skim = asked || other_skims;
            hold.lifts = if asked {
                (SKIM_RISE, SKIM_LIFT_SHARE)
            } else if other_skims {
                (FOLLOW_RISE, FOLLOW_LIFT_SHARE)
            } else if settle {
                (STEP_RISE, FOLLOW_LIFT_SHARE)
            } else if other_stepping && box_speed < STEP_WAIT_STILL {
                // One the body, stopped, has left out of reach while the
                // other foot still steps (a stop's front foot) waits for it
                // and then takes one small step, no higher than a follow.
                // (Turning back needs the higher step: 5 cm slid 60 to 76.)
                (STEP_RISE, FOLLOW_LIFT_SHARE)
            } else {
                (STEP_RISE, STEP_LIFT_SHARE)
            };
            hold.step = 0.0;
            hold.step_left = hold.weight;
            hold.from_weight = hold.weight;
            hold.waited = 0.0;
        } else if !was_held && down && !in_air && !other_stepping && short_of(hold, target, reach) {
            // Coming down short (see above): on across to the animation's
            // foot in the air, as a step from where it is.
            hold.stepped = false;
            hold.skim = false;
            hold.lifts = (STEP_RISE, STEP_LIFT_SHARE);
            hold.step = 0.0;
            hold.step_left = hold.weight;
            hold.from_weight = hold.weight;
            hold.waited = 0.0;
        } else if hold.put.is_some() {
            hold.step = 0.0;
            hold.step_left = 0.0;
        }
        let mut lift = 0.0;
        if hold.put.is_none() && hold.step_left > 0.0 {
            // A step: across in a set time, eased at both ends, up and down
            // again on the way, highest half way: lifted for as far as it
            // goes, which grows if the animation's foot moves on meanwhile
            // (as the feet blend into standing once the body stops).
            let far = Vec3::new(hold.at.x - target.x, 0.0, hold.at.z - target.z).length();
            let (rise, most) = hold.lifts;
            hold.step = hold
                .step
                .max((far * rise).min(reach * most) * hold.from_weight);
            // Landing on a foot the animation still carries along would
            // slide it: wait for it, a little, up in the air. (By its ball,
            // which stays put as a foot rolls off it.) A low step keeps the
            // time it was given (a punch's step-in).
            let speed = hold.was_target.map_or(0.0, |was| {
                Vec3::new(ball.x - was.x, 0.0, ball.z - was.z).length() / seconds.max(1e-4)
            });
            let mut pace = 1.0;
            // One let go while the other foot still steps waits for it to
            // land before it lifts, so one foot is always down, while the
            // leg still reaches it (past that the leg would drag it). A low
            // step following an asked one comes on along the floor instead.
            let waiting_to_start =
                !hold.skim && other_stepping && hold.step_left >= hold.from_weight;
            if waiting_to_start && hold.waited < STEP_MOST_WAIT {
                pace = 0.0;
                hold.waited += seconds;
            } else if !hold.skim
                && stopping
                && other_held
                && hold.step_left < 0.5
                && hold.waited < STEP_MOST_WAIT
            {
                pace = STEP_WAIT_SPEED / (STEP_WAIT_SPEED + speed);
                hold.waited += seconds * (1.0 - pace);
            }
            hold.step_left = (hold.step_left - seconds * pace / STEP_TIME_TAKEN).max(0.0);
            let done = 1.0 - hold.step_left;
            hold.weight = 1.0 - done * done * (3.0 - 2.0 * done);
            lift = hold.step * (done * std::f32::consts::PI).sin();
        } else {
            let (wanted, time) = if hold.put.is_some() {
                (1.0, HOLD_IN)
            } else {
                (0.0, LET_GO)
            };
            hold.weight += (wanted - hold.weight) * (1.0 - (-seconds / time).exp());
        }
        hold.was_target = Some(ball);
        // A step that has landed stands on the ground it went to, and one
        // put down on the way on the ground where it was then.
        // (Eased this close, the step is over: see below.)
        if stepping[side] && !(hold.put.is_none() && hold.step_left > 0.0 && hold.weight > 1e-4) {
            let lift = run.feet[side].lift;
            let weight = if hold.put.is_some() {
                weight_was
            } else {
                hold.weight
            };
            let now = lift + (hold.ahead - lift) * (1.0 - weight);
            targets[side].y += now - lift;
            run.feet[side].lift = now;
        }
        if hold.weight > 1e-4 {
            let held = hold.at;
            targets[side].x += (held.x - target.x) * hold.weight;
            targets[side].z += (held.z - target.z) * hold.weight;
            // From the ground it left to the ground it's going to (not the
            // ground under it on the way), up and down again as it eases
            // across, highest half way.
            if hold.put.is_none() && hold.step_left > 0.0 {
                targets[side].y += (hold.ahead - run.feet[side].lift) * (1.0 - hold.weight);
            }
            if hold.put.is_none() && hold.step > 0.0 {
                targets[side].y += lift;
            }
            // A skimming step the body has gone on past (a punch's
            // step-in carrying the hips away from the rear foot) keeps in
            // reach of the hip, coming on along the floor, rather than the
            // stretched leg lifting it into the air behind.
            // (On the ball of the foot, heel up as far as the shoe allows.)
            let out = |ankle: Vec3| match to_toe.filter(|_| hold.on_ball) {
                Some(to_toe) => !shoe.heel_up(hip, longest, ankle + to_toe, ankle).2,
                None => hip.distance(ankle) > longest,
            };
            if hold.put.is_none() && hold.skim && out(targets[side]) {
                let from = targets[side];
                let to = Vec3::new(target.x, from.y, target.z);
                let (mut near, mut far) = (1.0f32, 0.0f32);
                for _ in 0..12 {
                    let mid = 0.5 * (near + far);
                    if out(from.lerp(to, mid)) {
                        far = mid;
                    } else {
                        near = mid;
                    }
                }
                targets[side] = from.lerp(to, near);
                hold.at = Vec3::new(
                    target.x + (targets[side].x - target.x) / hold.weight,
                    hold.at.y,
                    target.z + (targets[side].z - target.z) / hold.weight,
                );
            }
        } else {
            hold.weight = 0.0;
            hold.step = 0.0;
            hold.step_left = 0.0;
        }
        // Held on the ball, the heel goes up as far as the hip needs, and
        // down again, eased, once it's let go or flat.
        if let Some(to_toe) = to_toe {
            let ball = targets[side] + to_toe;
            // (A low step keeps it heel up as it goes, as far as it needs.)
            let (heel, tip) =
                if (hold.put.is_some() || hold.skim && hold.step_left > 0.0) && hold.on_ball {
                    let (heel, tip, _) = shoe.heel_up(hip, longest, ball, targets[side]);
                    (heel, tip)
                } else {
                    (0.0, 0.0)
                };
            let ease = 1.0 - (-seconds / HEEL_TIME).exp();
            hold.heel += (heel - hold.heel) * ease;
            hold.tip += (tip - hold.tip) * ease;
            if hold.heel + hold.tip > 1e-4 {
                let (turn, tip, ankle) = shoe.turned(ball, targets[side], hold.heel, hold.tip);
                targets[side] = ankle;
                heels_up[side] = turn;
                tips_up[side] = tip;
                if hold.put.is_some() {
                    short = short.max(hip.distance(ankle) - longest);
                }
            } else {
                hold.heel = 0.0;
                hold.tip = 0.0;
            }
        }
    }

    let dip = (run.dip + short).clamp(0.0, reach * MOST_DIP_SHARE);
    run.dip += (dip - run.dip) * (1.0 - (-seconds / DIP_TIME).exp());
    let drop = run.hips + give;
    let before = rig.world(pose);
    if drop != 0.0 {
        let in_file = place_inv.transform_vector3(Vec3::Y * drop);
        let parent = rig.bones[legs.hips]
            .parent
            .map_or(glam::Mat4::IDENTITY, |parent| before[parent]);
        pose[legs.hips].translation += parent.inverse().transform_vector3(in_file);
    }

    // Leans the file's space as `normal` leans from straight up.
    let (_, turned, _) = place.to_scale_rotation_translation();
    // The chest and arms take the landing too.
    if let Some(upper) = &legs.upper
        && run.give.busy()
    {
        let left = in_world(joints[legs.legs[0].thigh]) - in_world(joints[legs.legs[1].thigh]);
        let left = Vec3::new(left.x, 0.0, left.z).normalize_or_zero();
        run.give.take_up(rig, pose, turned, upper, left, reach);
    }
    for (side, leg) in legs.legs.iter().enumerate() {
        let planted = run.feet[side];
        if drop == 0.0
            && planted.lift.abs() <= 1e-4
            && planted.normal.y >= 1.0 - 1e-5
            && run.holds[side].weight == 0.0
        {
            continue;
        }
        let target = targets[side];
        let pole = leg.toe.and_then(|toe| {
            let toes = (joints[toe] - joints[leg.foot]).try_normalize()?;
            Some(joints[leg.calf] + toes * joints[leg.thigh].distance(joints[leg.calf]))
        });
        ik::reach_toward(
            rig,
            pose,
            &[leg.calf, leg.thigh],
            leg.foot,
            place_inv.transform_point3(target),
            pole,
        );
        // A foot on the ground lies flat on it, keeping the animation's
        // turn; one the animation lifts away is left as it is.
        let lifted = (ankles[side].y - rest_ankles[side].y) / (reach * LIFTED_SHARE);
        let flat = 1.0 - lifted.clamp(0.0, 1.0);
        let lean = Quat::IDENTITY.slerp(Quat::from_rotation_arc(Vec3::Y, planted.normal), flat);
        let in_file = |turn: Quat| turned.inverse() * turn * lean * turned;
        let now = rig.world(pose);
        let animated = before[leg.foot].to_scale_rotation_translation().1;
        let parent = ik::parent_turn(rig, &now, leg.foot);
        pose[leg.foot].rotation =
            (parent.inverse() * in_file(heels_up[side]) * animated).normalize();
        // The toes bend at the ball, staying on the ground as the heel goes
        // up: they turn only to lift the ball on their tips.
        if let Some(toe) = leg.toe
            && heels_up[side] != tips_up[side]
        {
            let now = rig.world(pose);
            let animated = before[toe].to_scale_rotation_translation().1;
            let parent = ik::parent_turn(rig, &now, toe);
            pose[toe].rotation = (parent.inverse() * in_file(tips_up[side]) * animated).normalize();
        }
    }
}

/// How far short of where the animation has it (along the ground, a share
/// of the leg) a foot easing back from a hold it was let go of may be put
/// down; farther, it steps on across first.
const PUT_SHORT_SHARE: f32 = 0.15;
/// And how much of its way back from the hold it must still have to go
/// (its weight): nearly done, it's put down where it is, since a step
/// over what is left would take a frame or two and jump.
const PUT_SHORT_WEIGHT: f32 = 0.3;

/// Whether a foot easing back from where it was held (`hold`, let go and
/// not stepping) is still more than [`PUT_SHORT_SHARE`] of the leg short of
/// `target`, the animation's foot, with at least [`PUT_SHORT_WEIGHT`] of
/// its way to go.
fn short_of(hold: &Hold, target: Vec3, reach: f32) -> bool {
    let by = (hold.at - target) * hold.weight;
    hold.put.is_none()
        && hold.step_left == 0.0
        && hold.weight >= PUT_SHORT_WEIGHT
        && Vec3::new(by.x, 0.0, by.z).length() > reach * PUT_SHORT_SHARE
}

/// How far (radians) ground with this `normal` rises along `toward`, level.
fn slope_rise(normal: Vec3, toward: Vec3) -> f32 {
    let Some(along) = Vec3::new(toward.x, 0.0, toward.z).try_normalize() else {
        return 0.0;
    };
    if normal.y <= 1e-3 {
        return 0.0;
    }
    (-(normal.x * along.x + normal.z * along.z) / normal.y).atan()
}

/// How far (radians) `ankle` is above `ball`, as the line between them
/// pitches up from level.
fn rise(ball: Vec3, ankle: Vec3) -> f32 {
    let from = ankle - ball;
    from.y.atan2(Vec3::new(from.x, 0.0, from.z).length())
}

/// How a foot turns heel up: about the ball, bending at the toes, then
/// about the tips of the toes.
#[derive(Clone, Copy, Debug)]
struct Shoe {
    /// How far the tips of the toes are past the ball, along the ground.
    toes: f32,
    /// How far (radians) the ankle is above the ball as the foot rests on
    /// level ground.
    flat: f32,
    /// The ground under the foot.
    normal: Vec3,
}

impl Shoe {
    /// The turn of the foot that lifts the heel `heel` radians about the
    /// ball (at `ball`), the turn of the toes that then lifts the ball `tip`
    /// radians about their tips (the foot carried up with it, not turned),
    /// and where the ankle (at `ankle`) is then.
    fn turned(&self, ball: Vec3, ankle: Vec3, heel: f32, tip: f32) -> (Quat, Quat, Vec3) {
        let from = ankle - ball;
        let back = Vec3::new(from.x, 0.0, from.z);
        // About the foot's sideways axis, the way that lifts the heel.
        let Some(axis) = back.cross(Vec3::Y).try_normalize() else {
            return (Quat::IDENTITY, Quat::IDENTITY, ankle);
        };
        let tips = ball - back.normalize() * self.toes;
        let heel = Quat::from_axis_angle(axis, heel);
        let tip = Quat::from_axis_angle(axis, tip);
        let ball = tips + tip * (ball - tips);
        (heel, tip, ball + heel * from)
    }

    /// How far (radians) a foot must turn heel up, about the ball (at
    /// `ball`) and then about the tips of the toes, for its ankle (at
    /// `ankle`) to be within `most` of the hip, and whether it can: about
    /// the ball until the sole is pitched `MOST_SHOE_PITCH` from this
    /// ground, then the ball lifted at most `MOST_TIP_PITCH` about the tips
    /// of the toes. Past that, as far as both go and `false`.
    fn heel_up(&self, hip: Vec3, most: f32, ball: Vec3, ankle: Vec3) -> (f32, f32, bool) {
        if hip.distance(ankle) <= most {
            return (0.0, 0.0, true);
        }
        let flat = self.flat + slope_rise(self.normal, ankle - ball);
        let heel = (flat + MOST_SHOE_PITCH - rise(ball, ankle)).max(0.0);
        let out = |heel: f32, tip: f32| hip.distance(self.turned(ball, ankle, heel, tip).2) > most;
        if !out(heel, 0.0) {
            return (least(heel, |heel| out(heel, 0.0)), 0.0, true);
        }
        if out(heel, MOST_TIP_PITCH) {
            return (heel, MOST_TIP_PITCH, false);
        }
        (heel, least(MOST_TIP_PITCH, |tip| out(heel, tip)), true)
    }
}

/// The least angle up to `most` (which isn't `out`) that isn't `out`, when
/// every angle short of some point is.
fn least(most: f32, out: impl Fn(f32) -> bool) -> f32 {
    let (mut low, mut high) = (0.0, most);
    for _ in 0..12 {
        let middle = 0.5 * (low + high);
        if out(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    high
}

/// What's under the character: each foot's ground, and the ground under
/// the middle of the box when it stands on something.
#[derive(Clone, Copy, Debug, Default)]
struct Ground {
    feet: [Planted; 2],
    /// The normal of the ground the box stands on; `None` in the air.
    under: Option<Vec3>,
    /// How high the ground under the middle of the box is above its
    /// bottom (below 0 on a slope, where the box rests on its uphill edge).
    middle: Option<f32>,
}

/// How far the box jumped up (positive) or down since it was at `was`,
/// standing on ground whose normal is `normal`, beyond what walking along
/// that ground gives: a step. `None` for no step.
fn stepped_by(was: Vec3, now: Vec3, normal: Vec3) -> Option<f32> {
    let along = -(normal.x * (now.x - was.x) + normal.z * (now.z - was.z))
        / normal.y.max(SHALLOWEST_NORMAL);
    let jump = now.y - was.y - along;
    (jump.is_finite() && jump.abs() >= SMALLEST_STEP).then_some(jump)
}

/// A foot's ground from what's under its heel (`heel`, a lift over the
/// box's bottom and the normal there) and under the ball of its foot
/// (`ball`, `length` across from the heel along `forward`, flat). Along a
/// slope it lies on it; at an edge it stands on the ball of its foot if the
/// toes are higher, or flat on its heel if they hang over a drop.
fn heel_and_toes(
    heel: Option<(f32, Vec3)>,
    ball: Option<(f32, Vec3)>,
    forward: Vec3,
    length: f32,
) -> Option<(f32, Vec3)> {
    let (heel, ball) = match (heel, ball) {
        (Some(heel), Some(ball)) if length > 1e-3 => (heel, ball),
        // Ground under one end only: the foot stands on that.
        (Some(only), _) | (None, Some(only)) => return Some(only),
        (None, None) => return None,
    };
    let (heel_lift, normal) = heel;
    // How much higher the toes would be along the ground under the heel.
    let slope_rise =
        -(normal.x * forward.x + normal.z * forward.z) / normal.y.max(SHALLOWEST_NORMAL);
    let along = slope_rise * length;
    let rise = ball.0 - heel_lift;
    let edge = (rise - along).abs() > EDGE_SHARE * length;
    let pitch = if edge && rise < along {
        // The toes over a drop: flat on the heel's ground.
        slope_rise.atan()
    } else {
        (rise / length).atan()
    }
    .clamp(-MOST_TOES_DOWN, MOST_TOES_UP);
    // Low enough that neither end is in the ground, at that pitch.
    let lift = heel_lift.max(ball.0 - length * pitch.tan());
    // The ground's sideways tilt under the heel, pitched along the foot.
    let sideways = (normal - forward * normal.dot(forward))
        .try_normalize()
        .unwrap_or(Vec3::Y);
    let pitched = (sideways - forward * pitch.tan() * sideways.y)
        .try_normalize()
        .unwrap_or(Vec3::Y);
    Some((lift, pitched))
}

/// What's under each foot: how far to move it, and the ground's normal. An
/// ankle with no ground near it, or a character in the air, stays put.
/// `toes` are where the balls of the feet are, for skeletons with toes.
#[allow(clippy::too_many_arguments)]
fn goals(
    world: &World,
    assets: &Assets,
    probe: GroundProbe,
    owner: InstanceId,
    holder: InstanceId,
    bottom: f32,
    ankles: &[Vec3; 2],
    toes: &[Option<Vec3>; 2],
    held_at: &[Option<f32>; 2],
    reach: f32,
) -> Ground {
    let skip = parts_of(world, holder);
    let range = reach * REACH_SHARE;
    // From `range` above `from` (the box's bottom, or a held foot higher
    // than it) down to `range` below the box's bottom.
    let look_from = |x: f32, z: f32, from: f32| {
        let from = from.max(bottom);
        let origin = Vector3::new(x, from + range, z);
        let hit = probe(
            world,
            assets,
            origin,
            Vector3::new(0.0, -2.0 * range - (from - bottom), 0.0),
            &skip,
        )?;
        if hit.distance <= 0.0 || hit.normal.y < SHALLOWEST_NORMAL {
            return None;
        }
        Some(hit)
    };
    let look = |x: f32, z: f32| look_from(x, z, bottom);
    let hits = [0, 1].map(|side| {
        look_from(
            ankles[side].x,
            ankles[side].z,
            held_at[side].unwrap_or(bottom),
        )
    });
    let middle = world
        .get(owner)
        .and_then(|part| part.property("Position"))
        .and_then(Value::as_vector3)
        .and_then(|at| look(at.x, at.z));
    // Something within this of the character's bottom is what it stands on.
    let tolerance = (reach * 0.05).max(0.05);
    // On a slope a box rests on its uphill edge, its middle above the
    // ground by its half width times the slope (2026-12-30, Paul: feet off
    // the ground; on 20 degrees the box rode 10 cm up and the feet found
    // nothing "near" on most frames, so they hung as the clip had them).
    let half = half_across(world, owner).unwrap_or(0.0);
    let near = |hit: &&GroundHit| {
        let ny = hit.normal.y.max(SHALLOWEST_NORMAL);
        // (No steeper than 45 degrees counts: past that it's a wall.)
        let slope = ((1.0 - ny * ny).max(0.0).sqrt() / ny).min(1.0);
        hit.position.y - bottom >= -(tolerance + half * slope)
    };
    let standing = hits.iter().chain([&middle]).flatten().any(|hit| near(&hit));
    if !standing {
        return Ground::default();
    }
    let normal_of = |hit: &GroundHit| Vec3::new(hit.normal.x, hit.normal.y, hit.normal.z);
    let under = middle
        .as_ref()
        .filter(near)
        .or_else(|| hits.iter().flatten().find(near))
        .map(normal_of);
    let feet = [0, 1].map(|side| {
        let heel = hits[side];
        let Some(ball_at) = toes[side] else {
            return heel.map_or_else(Planted::default, |hit| Planted {
                lift: hit.position.y - bottom,
                normal: normal_of(&hit),
                ground: Some(hit.part),
                toes: None,
            });
        };
        let across = Vec3::new(ball_at.x - ankles[side].x, 0.0, ball_at.z - ankles[side].z);
        let length = across.length();
        let forward = across.try_normalize().unwrap_or(Vec3::Z);
        let ball = look_from(ball_at.x, ball_at.z, held_at[side].unwrap_or(bottom));
        let tip = ball_at + forward * length * TOE_SHARE;
        let toes = [
            ball,
            look_from(tip.x, tip.z, held_at[side].unwrap_or(bottom)),
        ]
        .into_iter()
        .flatten()
        .map(|hit| hit.position.y - bottom)
        .reduce(f32::max);
        let part = heel.or(ball).map(|hit| hit.part);
        let found = heel_and_toes(
            heel.map(|hit| (hit.position.y - bottom, normal_of(&hit))),
            ball.map(|hit| (hit.position.y - bottom, normal_of(&hit))),
            forward,
            length,
        );
        match (found, part) {
            (Some((lift, normal)), Some(part)) => Planted {
                lift,
                normal,
                ground: Some(part),
                toes,
            },
            _ => Planted::default(),
        }
    });
    let middle = middle
        .as_ref()
        .filter(near)
        .map(|hit| hit.position.y - bottom);
    Ground {
        feet,
        under,
        middle,
    }
}

/// Every part in the character.
fn parts_of(world: &World, holder: InstanceId) -> Vec<InstanceId> {
    std::iter::once(holder)
        .chain(world.descendants_iter(holder))
        .filter(|&id| {
            world
                .get(id)
                .is_some_and(|instance| instance.class().is_base_part())
        })
        .collect()
}

/// Half the widest way across a part's box, along the ground.
fn half_across(world: &World, part: InstanceId) -> Option<f32> {
    let size = world
        .get(part)?
        .property("Size")
        .and_then(Value::as_vector3)?;
    Some(size.x.abs().max(size.z.abs()) * 0.5)
}

/// The height of the bottom of a part's box.
fn bottom_of(world: &World, part: InstanceId) -> Option<f32> {
    let instance = world.get(part)?;
    let vector = |name| instance.property(name).and_then(Value::as_vector3);
    Some(vector("Position")?.y - vector("Size")?.y.abs() * 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LENGTH: f32 = 0.4;

    fn flat(lift: f32) -> Option<(f32, Vec3)> {
        Some((lift, Vec3::Y))
    }

    fn pitch_of(normal: Vec3) -> f32 {
        // Toes up tips the normal back, away from +Z.
        (-normal.z).atan2(normal.y)
    }

    #[test]
    fn on_flat_ground_heel_and_toes_change_nothing() {
        let (lift, normal) = heel_and_toes(flat(0.0), flat(0.0), Vec3::Z, LENGTH).unwrap();
        assert!(lift.abs() < 1e-6);
        assert!(normal.abs_diff_eq(Vec3::Y, 1e-6));
    }

    #[test]
    fn along_a_slope_the_foot_lies_on_it() {
        let normal = Vec3::new(0.0, 1.0, -0.3).normalize();
        let rise = 0.3 * LENGTH;
        let (lift, laid) = heel_and_toes(
            Some((0.1, normal)),
            Some((0.1 + rise, normal)),
            Vec3::Z,
            LENGTH,
        )
        .unwrap();
        assert!(
            (lift - 0.1).abs() < 1e-5,
            "the heel is on the ground: {lift}"
        );
        assert!(laid.abs_diff_eq(normal, 1e-5), "{laid} lies along {normal}");
    }

    #[test]
    fn toes_on_the_step_above_stand_on_the_ball_of_the_foot_heel_down() {
        // Heel over the lower tread, toes on one 0.6 higher.
        let (lift, normal) = heel_and_toes(flat(0.0), flat(0.6), Vec3::Z, LENGTH).unwrap();
        let pitch = pitch_of(normal);
        assert!(
            (pitch - MOST_TOES_UP).abs() < 1e-4,
            "pitched up as far as an ankle bends: {pitch}"
        );
        assert!(
            (lift + LENGTH * pitch.tan() - 0.6).abs() < 1e-4,
            "the ball of the foot is on the step: heel at {lift}"
        );
        assert!(lift > 0.0, "the heel is off the lower tread");
    }

    #[test]
    fn toes_over_a_drop_keep_the_foot_flat_on_its_heel() {
        // The heel on the top step, the toes past its edge, 0.6 above the
        // next one down.
        let (lift, normal) = heel_and_toes(flat(0.0), flat(-0.6), Vec3::Z, LENGTH).unwrap();
        assert!(lift.abs() < 1e-6, "the heel stays on the step: {lift}");
        assert!(
            normal.abs_diff_eq(Vec3::Y, 1e-6),
            "the foot stays flat: {normal}"
        );
    }

    #[test]
    fn a_small_bump_under_the_toes_tilts_the_foot_without_sinking_it() {
        let (lift, normal) = heel_and_toes(flat(0.0), flat(0.05), Vec3::Z, LENGTH).unwrap();
        assert!(lift.abs() < 1e-6);
        let pitch = pitch_of(normal);
        assert!((pitch - (0.05f32 / LENGTH).atan()).abs() < 1e-4, "{pitch}");
    }

    #[test]
    fn a_step_is_what_the_box_jumped_beyond_the_slope() {
        // Flat ground: a 0.8 rise is a step.
        let step = stepped_by(Vec3::ZERO, Vec3::new(0.0, 0.8, 0.5), Vec3::Y).unwrap();
        assert!((step - 0.8).abs() < 1e-6);
        // Walking up a slope rising 0.5 a unit isn't one.
        let slope = Vec3::new(0.0, 1.0, -0.5).normalize();
        assert!(stepped_by(Vec3::ZERO, Vec3::new(0.0, 0.25, 0.5), slope).is_none());
        // But a step onto the slope is the part beyond it.
        let step = stepped_by(Vec3::ZERO, Vec3::new(0.0, 0.75, 0.5), slope).unwrap();
        assert!((step - 0.5).abs() < 1e-5, "{step}");
    }
}
