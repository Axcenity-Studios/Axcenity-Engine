//! Punches aimed at the other's real height (2026-12-29: a tall fighter's
//! jab went over a shorter one's head). A punch's clip throws the fist at
//! the head of someone as tall as the one throwing it; as the attack
//! starts, the fist is raised or lowered by the difference ([`rise`]): to
//! the other's head if a shoulder can get it there ([`UP`], [`DOWN`]),
//! else to their chest. The sweep that finds what the fist touches is
//! moved by the same amount ([`share`] of it as the clip goes), and so is
//! the arm: an `IKControl` ([`PUNCH_AIM`]) in the body draws the wrist
//! toward the clip's wrist moved by that much, so what's seen is what
//! lands.

use axcenity_anim::body_capsules::Capsule;
use axcenity_anim::strike::StrikePath;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::{Mat4, Quat, Vec3};

/// The IKControl that moves a punching arm, and the Attachment (in the
/// character's root part) it reaches for.
pub(super) const PUNCH_AIM: &str = "PunchAim";
const PUNCH_AIM_TARGET: &str = "PunchAimTarget";

/// Metres a shoulder raises a punch above its clip's line at most, and
/// lowers it below, for a body the base's size (scaled by the puncher's).
pub(super) const UP: f32 = 0.2;
pub(super) const DOWN: f32 = 0.35;
/// Metres below the head's middle a body blow aims, for a body the base's
/// size (scaled by the other's): the chest.
const CHEST_BELOW_HEAD: f32 = 0.38;
/// Metres apart two heads can be and count as the same height.
const SAME_HEIGHT: f32 = 0.04;
/// The base's height, metres.
const BASE_HEIGHT: f32 = 1.75;
/// The clip's last part over which the aim lets go, as a share of the time
/// from the window's end to the clip's end.
const LET_GO: f32 = 0.6;

/// How far up (world units; down is negative) to move a punch thrown by a
/// body whose capsules are `mine` at one whose capsules are `them`. The
/// clip aims at the head of someone as tall as the puncher, so the rise is
/// from the puncher's head to theirs, or to their chest when a shoulder
/// can't get the fist to the head.
pub(super) fn rise(mine: &[Capsule], them: &[Capsule], upm: f32) -> f32 {
    let (Some((my_head, my_height)), Some((their_head, their_height))) =
        (head_of(mine), head_of(them))
    else {
        return 0.0;
    };
    let mine = (my_height / upm / BASE_HEIGHT).clamp(0.3, 3.0);
    let theirs = (their_height / upm / BASE_HEIGHT).clamp(0.3, 3.0);
    let rise = rise_to(
        my_head,
        their_head,
        CHEST_BELOW_HEAD * theirs * upm,
        (UP * mine * upm, DOWN * mine * upm),
    );
    // Two of a height, as the clip was made for: left as it is (their
    // heads bob a little apart in the stance).
    if rise.abs() < SAME_HEIGHT * upm {
        0.0
    } else {
        rise
    }
}

/// The height of a body's head's middle (its highest capsule's), and how
/// tall it stands.
fn head_of(body: &[Capsule]) -> Option<(f32, f32)> {
    let top_of = |c: &Capsule| c.a.y.max(c.b.y) + c.radius;
    let head = body.iter().max_by(|a, b| top_of(a).total_cmp(&top_of(b)))?;
    let lowest = body
        .iter()
        .map(|c| c.a.y.min(c.b.y) - c.radius)
        .fold(f32::INFINITY, f32::min);
    Some(((head.a.y + head.b.y) * 0.5, top_of(head) - lowest))
}

/// The rise from a punch aimed at `from` (the puncher's own head height)
/// to a head at `head` (or the chest, `chest_below` under it), within
/// `(up, down)`.
fn rise_to(from: f32, head: f32, chest_below: f32, (up, down): (f32, f32)) -> f32 {
    let to_head = head - from;
    if (-down..=up).contains(&to_head) {
        to_head
    } else {
        (head - chest_below - from).clamp(-down, up)
    }
}

/// How much of the rise the fist has at `time` into the clip: easing in up
/// to the window, all of it through the window, letting go after.
pub(super) fn share(path: &StrikePath, time: f32) -> f32 {
    let window = path.window;
    let ease = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    if time <= window.end {
        ease(time / window.start.max(1e-3))
    } else {
        let after = ((path.duration - window.end) * LET_GO).max(1e-3);
        1.0 - ease((time - window.end) / after)
    }
}

/// `capsules` moved up by `by`.
pub(super) fn raised(mut capsules: Vec<Capsule>, by: f32) -> Vec<Capsule> {
    for capsule in &mut capsules {
        capsule.a.y += by;
        capsule.b.y += by;
    }
    capsules
}

/// Moves the punching arm of the character whose skinned body is `body`
/// and root part `root` (at `at`, turned `turn`): its wrist drawn toward
/// the clip's (`path` at `time`, from `place`, moved by `bias`: where the
/// pose has it apart from the clip's own, [`Bias`]) raised by `rise`, as
/// much as `weight`. Makes the IKControl and its Attachment the first time.
/// Returns the clip's wrist and the forearm's bone.
#[allow(clippy::too_many_arguments)]
pub(super) fn move_arm(
    world: &mut World,
    body: InstanceId,
    root: InstanceId,
    (at, turn): (Vec3, Quat),
    path: &StrikePath,
    time: f32,
    place: Mat4,
    rise: f32,
    weight: f32,
    bias: Vec3,
) -> Option<(Vec3, String)> {
    let capsules = path.capsules_at(time, place);
    let (Some(hand), Some(forearm)) = (capsules.first(), capsules.get(1)) else {
        return None;
    };
    let goal = forearm.b + bias + Vec3::Y * rise;
    let local = turn.inverse() * (goal - at);
    let target = made(world, root, PUNCH_AIM_TARGET, ClassName::Attachment, &[])?;
    let _ = world.set_property(
        target,
        "Position",
        Value::Vector3(Vector3::new(local.x, local.y, local.z)),
    );
    let control = made(
        world,
        body,
        PUNCH_AIM,
        ClassName::IKControl,
        &[
            ("Type", Value::String("Position".to_owned())),
            ("SmoothTime", Value::Number(0.0)),
            ("Target", Value::Instance(Some(target))),
        ],
    )?;
    let effector = Value::String(hand.bone.clone());
    if world.get(control).and_then(|c| c.property("EndEffector")) != Some(&effector) {
        let _ = world.set_property(control, "EndEffector", effector);
    }
    set_weight(world, control, weight);
    Some((forearm.b, forearm.bone.clone()))
}

/// Where the pose has a punching wrist apart from its clip's own (the
/// legs and hips are the stance's, the clip fades in), worked out each
/// frame from where the last one posed it: what was posed, less the share
/// of the rise asked for, less the clip's wrist then. Its error shrinks by
/// the weight each frame, and the aim starts at none.
#[derive(Clone, Debug, Default)]
pub(super) struct Bias {
    pub by: Vec3,
    /// The clip's wrist, the forearm's bone, and the weight, as last asked.
    pub last: Option<(Vec3, String, f32)>,
}

impl Bias {
    /// Takes in where the last frame posed the wrist (`posed`, the
    /// forearm capsules' far ends by bone).
    pub fn update(&mut self, posed: &[Capsule], rise: f32) {
        let Some((wrist, bone, weight)) = &self.last else {
            return;
        };
        if let Some(forearm) = posed.iter().find(|c| &c.bone == bone) {
            self.by = forearm.b - Vec3::Y * rise * weight - *wrist;
        }
    }
}

/// Lets go of the punching arm of the character whose body is `body`.
pub(super) fn rest_arm(world: &mut World, body: InstanceId) {
    if let Some(control) = world.find_first_child(body, PUNCH_AIM) {
        set_weight(world, control, 0.0);
    }
}

/// Takes the punch aim out of a character (its Fighter gone).
pub(super) fn remove(world: &mut World, body: Option<InstanceId>, root: InstanceId) {
    let found = [
        body.and_then(|body| world.find_first_child(body, PUNCH_AIM)),
        world.find_first_child(root, PUNCH_AIM_TARGET),
    ];
    for id in found.into_iter().flatten() {
        let _ = world.destroy(id);
    }
}

fn set_weight(world: &mut World, control: InstanceId, weight: f32) {
    let weight = Value::Number(f64::from(weight.clamp(0.0, 1.0)));
    if world.get(control).and_then(|c| c.property("Weight")) != Some(&weight) {
        let _ = world.set_property(control, "Weight", weight);
    }
}

/// `parent`'s child `name`, made a `class` with `properties` if it has none.
fn made(
    world: &mut World,
    parent: InstanceId,
    name: &str,
    class: ClassName,
    properties: &[(&str, Value)],
) -> Option<InstanceId> {
    if let Some(id) = world.find_first_child(parent, name) {
        return Some(id);
    }
    let id = world.create(class).ok()?;
    world.set_name(id, name).ok()?;
    for (property, value) in properties {
        let _ = world.set_property(id, property, value.clone());
    }
    world.set_parent(id, Some(parent)).ok()?;
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fist_goes_to_the_head_within_reach_else_to_the_chest() {
        let limits = (0.2, 0.35);
        // The same height: no change.
        assert_eq!(rise_to(1.6, 1.6, 0.38, limits), 0.0);
        // A head 15 cm lower: down to it.
        assert!((rise_to(1.6, 1.45, 0.38, limits) + 0.15).abs() < 1e-6);
        // A head 30 cm higher: out of reach, the chest instead.
        assert!((rise_to(1.6, 1.9, 0.38, limits) + 0.08).abs() < 1e-6);
        // A head 60 cm lower: the chest too, as low as the shoulder goes.
        assert_eq!(rise_to(1.6, 1.0, 0.38, limits), -0.35);
    }
}
