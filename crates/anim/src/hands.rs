//! A character controller's `HandPlacement` (2026-12-25, characters
//! reacting to their surroundings): a character's hands go to what's beside
//! it, the way a person puts a hand on a wall they walk close to or rests
//! it on a rail.
//!
//! Each frame, for each hand, it looks around that side's shoulder with the
//! host's rays (the [`GroundProbe`] that foot placement casts with):
//!
//! - **A top at waist height** beside the hip (a rail, a counter, a table,
//!   a low wall's top): the hand rests on it, palm down, fingers ahead.
//! - **A wall** close beside or ahead of the shoulder (within 75% of the
//!   arm's reach to take hold, and let go past 95%): the hand goes flat on
//!   it a little below the shoulder, palm to the wall, fingers up and
//!   ahead.
//!
//! A hand eases on in about a fifth of a second and off a little slower,
//! and slides with the body while it's on. It leaves surroundings alone
//! running (faster than 1.5 times its controller's WalkSpeed: 24 units a
//! second with Classic), in the air (by the movement record, or the box
//! rising or falling faster than three quarters of WalkSpeed), and while the character holds a
//! Tool (its hands are the Tool's). The arm reaches as a body does, on its
//! elbow's hinge within its joints' limits (`limb::reach_limb`).
//!
//! **Ledges** (2026-12-26): while the movement record
//! (`AnimatorState::movement`) says the character holds on to something
//! (`MoveKind::holds_on`: a vault, a mantle, a climb up, a hang or a
//! shimmy) and gives its [`Ledge`], both hands go on the ledge's top a
//! shoulder apart either side of its edge point, palms down and fingers
//! over the edge, whatever the speed. They take hold in under a tenth of a
//! second and let go as the body passes over: from 0.6 of a vault and 0.85
//! of a mantle or a climb up. A vault goes over on one hand (2026-12-29):
//! the one its take brings lower toward the top, kept once it holds.
//! Hanging (2026-12-29), the hands go along the ledge hand over hand
//! ([`hang_grips`]): each stays where it holds until it falls half a
//! stride behind its place, then reaches half a stride past it, lifted off
//! the top and opened, while the other holds. A held hand goes round the
//! corner: the palm on it and the fingers hooked over the top (pulling up,
//! it turns over flat onto the top as the arms press). A fight move owning the pose
//! (`AnimatorState::combat_weight`) fades the hands off walls and rails by
//! as much.

use axcenity_assets::{Assets, Pose, Rig};
use axcenity_core::locomotion::{Ledge, MoveFrame, MoveKind};
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::{Mat3, Quat, Vec3};

use crate::anatomy::Anatomy;
use crate::feet::GroundProbe;
use crate::limb::{self, Limb, Reach};
use crate::ragdoll;
use crate::retarget::{Digit, HumanBone, HumanoidMap, Segment, Side};

/// A wall nearer the shoulder than this share of the arm's reach is taken
/// hold of; one farther than the second is let go.
const TAKE_SHARE: f32 = 0.75;
const LET_GO_SHARE: f32 = 0.95;
/// A top this far below the shoulder (shares of the arm's reach) is at
/// waist height: rested on.
const TOP_BELOW: (f32, f32) = (0.45, 1.05);
/// How far out from the hip, and ahead, a hand looks for a top (shares of
/// the arm's reach).
const TOP_OUT: f32 = 0.3;
const TOP_AHEAD: f32 = 0.15;
/// Where on a wall the hand goes: this share of the arm's reach below the
/// shoulder, and ahead of it.
const WALL_BELOW: f32 = 0.15;
const WALL_AHEAD: f32 = 0.2;
/// The hand's joint sits this share of the arm's reach off what it's on:
/// the palm's thickness, so the palm rests on it.
const PALM_OFF: f32 = 0.06;
/// A finger's bones lie this share of the arm's reach off the surface:
/// its pad's thickness, thinner than the palm.
const FINGER_OFF: f32 = 0.025;
/// A hand goes on in about this many seconds, and off in this many.
const ON_TIME: f32 = 0.18;
const OFF_TIME: f32 = 0.3;
/// Faster than this share of the character's walk across, or this share
/// up or down (Classic: 24 and 12 units a second), hands leave the
/// surroundings alone.
const RUNNING: f32 = 1.5;
const AIRBORNE: f32 = 0.75;
/// A hand takes hold of a ledge in about this many seconds.
const LEDGE_ON_TIME: f32 = 0.06;
/// How far onto a ledge's top from its edge a hand goes (shares of the
/// arm's reach).
const LEDGE_IN: f32 = 0.06;
/// The share of a vault, and of a mantle or a climb up, after which the
/// hands let go of the ledge.
const VAULT_LET_GO: f32 = 0.6;
const CLIMB_LET_GO: f32 = 0.85;
/// A hang's hand steps this far along its ledge (a share of the arm's
/// reach: about 30 cm on the default character), lifted this far off the
/// top at its highest.
const STRIDE: f32 = 0.55;
const LIFT: f32 = 0.08;
/// A step along a ledge takes at least this long and at most this long
/// (seconds): faster than steps this short keep up with, the hands slide
/// along with the body.
const STEP_LEAST: f32 = 0.12;
/// A hang's hand goes round the ledge's corner (2026-12-29): the palm on
/// the corner, turned this far (degrees) from facing down toward facing the
/// wall, with the fingers hooked over the top. Its joint sits this share of
/// the arm's reach back from the middle of the palm along the hand.
const WRAP: f32 = 65.0;
const PALM_HALF: f32 = 0.09;
/// Round a corner the hand's joint sits this share of the arm's reach off
/// the palm's skin, and a finger's bones this share off the top: pressed
/// on, closer than a hand resting flat.
const HOOK_OFF: f32 = 0.035;
const HOOK_PAD: f32 = 0.016;
/// A hand stepping along a ledge turns this share of the way flat as it
/// lifts off, and its fingers loosen to open with this share of the
/// clip's curl kept.
const STEP_UNWRAP: f32 = 0.6;
const STEP_CURL: f32 = 0.4;
/// Round a corner, the elbow points away from the wall and this much out
/// to the side (shares of the way out of the wall).
const ELBOW_OUT: f32 = 0.5;
/// Pulling up, a take's hand this near its hold (a share of the arm's
/// reach) is on it already.
const TAKE_HOLDS: f32 = 0.06;
/// A thumb's pad is this many times a finger's. Under a ledge's corner it
/// points along the edge and this much down.
const THUMB_PAD: f32 = 1.5;
const THUMB_DOWN: f32 = 0.3;
/// Pulling up from a hang, the hands turn over from round the corner to
/// flat on the top between these shares of the climb.
const PRESS_FROM: f32 = 0.18;
const PRESS_BY: f32 = 0.33;
const STEP_MOST: f32 = 0.25;
/// Slower along the ledge than this share of the arm's reach a second, a
/// hang is still: a hand out of its place by over this share of a stride
/// steps back to it.
const HANG_STILL: f32 = 0.1;
const OUT_OF_PLACE: f32 = 0.15;
/// A hand on a ledge under the shoulder lets go past this share of the
/// arm's reach (it took hold within the whole reach).
const LEDGE_KEEP: f32 = 1.03;
/// A collarbone lifts at most this far (degrees) to bring a short arm's
/// hand onto a ledge, so the arm reaches this share of its length.
const SHRUG_MOST: f32 = 25.0;
const SHRUG_TO: f32 = 0.995;
/// A hand on something opens its fingers to rest, keeping this share of
/// the clip's curl so they don't look stiff.
const CURL_KEPT: f32 = 0.15;
/// A hand going onto a wall or a ledge, or leaving it, is posed on the
/// way there past this share of its weight, and mixed with the clip's arm
/// below it.
const MIX_IN: f32 = 0.2;
/// A hand this far onto what it's on is there.
const SETTLED: f32 = 0.999;
/// A wall's normal is about level: its height at most this.
const WALL_NORMAL_Y: f32 = 0.4;
/// A top's normal is about straight up: its height at least this.
const TOP_NORMAL_Y: f32 = 0.7;

/// One arm's bones and its hand's resting axes.
#[derive(Clone, Debug, PartialEq)]
struct Arm {
    limb: Limb,
    shoulder: usize,
    hand: usize,
    /// At rest in the file's space: the hand's turn, which way its fingers
    /// point and which way its palm faces.
    rest_turn: Quat,
    fingers: Vec3,
    palm: Vec3,
    /// Each digit's bones, from the hand out, with their turns at rest: a
    /// hand on something lies open on it (the walk's clip carries a loose
    /// fist).
    digits: Vec<[(usize, Quat); 3]>,
    /// Whether the first of `digits` is the thumb.
    thumb: bool,
}

/// The arms a character's hands are placed with, found once per model.
#[derive(Clone, Debug)]
pub(crate) struct HandBones {
    anatomy: Anatomy,
    arms: [Arm; 2],
    forward: Vec3,
}

impl HandBones {
    /// A humanoid skeleton's with both arms and fingers, or `None`.
    pub(crate) fn find(rig: &Rig) -> Option<Self> {
        let anatomy = Anatomy::of(rig)?;
        let map = HumanoidMap::detect(&rig.bones);
        let rest_pose = rig.rest_pose();
        let rest = rig.world(&rest_pose);
        let at = |bone: usize| rest[bone].w_axis.truncate();
        let arm = |side: Side| {
            let limb = Limb::Arm(side);
            let [shoulder, _, hand] = limb::bones(&anatomy, limb)?;
            let finger = |digit| map.get(HumanBone::Finger(side, digit, Segment::Proximal));
            let (index, middle, little) = (
                finger(Digit::Index)?,
                finger(Digit::Middle)?,
                finger(Digit::Little)?,
            );
            let fingers = (at(middle) - at(hand)).try_normalize()?;
            // Across the knuckles, from the little finger to the index.
            let across = at(index) - at(little);
            // The palm faces away from the back of the hand: in a T-pose
            // with the palms down, fingers x across points down for the
            // left hand, and across x fingers for the right.
            let palm = match side {
                Side::Left => fingers.cross(across),
                Side::Right => across.cross(fingers),
            };
            let palm = (palm - fingers * palm.dot(fingers)).try_normalize()?;
            let digits = Digit::ALL
                .into_iter()
                .filter_map(|digit| {
                    let bone = |segment| {
                        let bone = map.get(HumanBone::Finger(side, digit, segment))?;
                        Some((bone, rest_pose.get(bone)?.rotation))
                    };
                    Some([
                        bone(Segment::Proximal)?,
                        bone(Segment::Intermediate)?,
                        bone(Segment::Distal)?,
                    ])
                })
                .collect();
            Some(Arm {
                limb,
                shoulder,
                hand,
                rest_turn: rest[hand].to_scale_rotation_translation().1.normalize(),
                fingers,
                palm,
                thumb: map
                    .get(HumanBone::Finger(side, Digit::Thumb, Segment::Proximal))
                    .is_some()
                    && map
                        .get(HumanBone::Finger(side, Digit::Thumb, Segment::Distal))
                        .is_some()
                    && map
                        .get(HumanBone::Finger(side, Digit::Thumb, Segment::Intermediate))
                        .is_some(),
                digits,
            })
        };
        Some(Self {
            arms: [arm(Side::Left)?, arm(Side::Right)?],
            anatomy,
            forward: crate::feet::rig_forward(rig).unwrap_or(Vec3::Z),
        })
    }
}

/// What a hand is on: where its palm goes, which way the palm faces and
/// which way the fingers point, in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Contact {
    at: Vec3,
    palm: Vec3,
    fingers: Vec3,
    /// It's a wall (let go farther than it was taken).
    wall: bool,
    /// It's a ledge the movement holds: the hand goes all the way there.
    hold: bool,
    /// What it's on, which the hand going to it or leaving it stays out of.
    block: Option<Block>,
    /// Where the fingers lie when that isn't the palm's plane: a ledge's
    /// top (its normal, out of it, and a point on it), which a hand round
    /// the corner hooks its fingers over, and its face, which the thumb
    /// rests on below the edge.
    fingers_on: Option<[(Vec3, Vec3); 2]>,
    /// How far open the hand is, 0 to 1: a hang's hand stepping along
    /// opens off the ledge and closes on it again.
    open: f32,
}

/// A wall's face, or a ledge's face and top: what's behind the face (and
/// below the top) is solid.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Block {
    /// A point on the face (the world).
    point: Vec3,
    /// Out of the face, level.
    normal: Vec3,
    /// The top's height; infinite for a wall.
    top: f32,
}

impl Block {
    /// `p` moved out of the block by the shorter way, to `margin` off it.
    fn push_out(&self, p: Vec3, margin: f32) -> Vec3 {
        let out = margin - (p - self.point).dot(self.normal);
        let up = self.top + margin - p.y;
        if out <= 0.0 || up <= 0.0 {
            p
        } else if out <= up {
            p + self.normal * out
        } else {
            p + Vec3::Y * up
        }
    }
}

/// Where a character's hands have got to.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Run {
    contacts: [Option<Contact>; 2],
    /// The last contact each hand had, eased off from.
    last: [Option<Contact>; 2],
    weights: [f32; 2],
    /// Each arm's last turns on a hold (upper arm, forearm, hand): a hold
    /// no reach from the clip's arm gets to within the joints' limits
    /// starts from them, so the hand stays on it rather than jumping off
    /// for a frame.
    held_arms: [Option<[Quat; 3]>; 2],
    /// Whether the clip had each hand inside what it was on last frame: it's
    /// kept out of it until the clip's hand comes out by itself.
    inside: [bool; 2],
    /// Where each hand holds a hang's ledge, and the step it's taking.
    grips: [Option<Grip>; 2],
    at: Option<Vec3>,
    velocity: Vec3,
}

/// Where a hand holds a hang's ledge: how far along it (the ledge's
/// `along` from the world's middle), and the step it's taking.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Grip {
    pub(crate) at: f32,
    step: Option<Step>,
}

/// A hand's step along a ledge: how far through (0 to 1), how long it
/// takes (seconds) and the way the hang went when it set off (1, -1 or 0
/// still).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Step {
    through: f32,
    way: f32,
    length: f32,
}

impl Grip {
    /// How far the hand is lifted off the top (0 to 1 of the lift).
    pub(crate) fn lift(&self) -> f32 {
        self.step
            .map_or(0.0, |step| (step.through * std::f32::consts::PI).sin())
    }
}

/// A hang's hands along its ledge, hand over hand (2026-12-29). `body` is
/// the body's middle along the ledge and `velocity` how fast it goes along
/// it, `places` each hand's place beside its shoulder (from the body's
/// middle) and `stride` how far a hand steps; all in world units along the
/// ledge. Each hand holds where it is until it falls half a stride behind
/// its place, then steps to half a stride past it (where that will be when
/// the hand comes down), while the other holds; setting off, the leading
/// hand reaches first. Still, a hand out of its place steps back to it.
/// Faster than steps keep up with, the hands slide along with the body.
pub(crate) fn hang_grips(
    grips: &mut [Option<Grip>; 2],
    body: f32,
    velocity: f32,
    places: [f32; 2],
    stride: f32,
    seconds: f32,
) {
    let speed = velocity.abs();
    let length = if speed > 0.0 {
        (stride / (2.5 * speed)).min(STEP_MOST)
    } else {
        STEP_MOST
    };
    if length < STEP_LEAST {
        for (grip, place) in grips.iter_mut().zip(places) {
            *grip = Some(Grip {
                at: body + place,
                step: None,
            });
        }
        return;
    }
    let way = if speed > HANG_STILL * stride / STRIDE {
        velocity.signum()
    } else {
        0.0
    };
    // Where a step ends: half a stride past the hand's place, where the
    // body will be when it comes down.
    let target = |place: f32, left: f32| body + place + way * (stride * 0.5 + speed * left);
    let mut grips_now = [Grip::default(); 2];
    for (side, grip) in grips.iter_mut().enumerate() {
        let mut held = grip.unwrap_or(Grip {
            at: body + places[side],
            step: None,
        });
        if let Some(mut step) = held.step {
            // Eased along by the share of the way left that this step's
            // part of the ease is, so a target that moves (setting off the
            // other way, or stopping) bends the step rather than jumping it.
            let eased = |t: f32| t * t * (3.0 - 2.0 * t);
            // The hang set off another way while the hand came down: it
            // reaches again from where it is.
            if step.way != way {
                step.way = way;
                if step.through > 0.5 {
                    step.through = 0.0;
                }
            }
            let was = eased(step.through);
            step.through = (step.through + seconds / step.length.max(1e-3)).min(1.0);
            let to = target(places[side], (1.0 - step.through) * step.length);
            let share = if was < 1.0 {
                (eased(step.through) - was) / (1.0 - was)
            } else {
                1.0
            };
            held.at += (to - held.at) * share;
            held.step = (step.through < 1.0).then_some(step);
        }
        grips_now[side] = held;
    }
    if grips_now.iter().all(|grip| grip.step.is_none()) {
        let off = |side: usize| grips_now[side].at - body - places[side];
        let stepping = if way != 0.0 {
            let behind = [off(0) * way, off(1) * way];
            let most = usize::from(behind[1] < behind[0]);
            if behind[most] < -stride * 0.5 {
                Some(most)
            } else if (behind[0] - behind[1]).abs() < stride * 0.25 {
                // Together: the leading hand reaches first.
                (0..2).find(|&side| places[side] * way > 0.0)
            } else {
                None
            }
        } else {
            let out = [off(0).abs(), off(1).abs()];
            let most = usize::from(out[1] > out[0]);
            (out[most] > OUT_OF_PLACE * stride).then_some(most)
        };
        if let Some(side) = stepping {
            grips_now[side].step = Some(Step {
                through: 0.0,
                way,
                length,
            });
        }
    }
    *grips = grips_now.map(Some);
}

impl Run {
    pub(crate) fn busy(&self) -> bool {
        self.weights.iter().any(|&weight| weight > 1e-4)
    }
}

/// The controller's HandPlacement for the skinned MeshPart `owner`, and the
/// Instance the controller's parts are in. `None` with no controller.
pub(crate) fn wanted(world: &World, owner: InstanceId) -> Option<(bool, InstanceId)> {
    let mut at = Some(owner);
    while let Some(id) = at.filter(|&id| id != world.workspace()) {
        let instance = world.get(id)?;
        for &child in instance.children() {
            let Some(child) = world.get(child) else {
                continue;
            };
            if child.class().is_character_controller() {
                let on = child.property("HandPlacement").and_then(Value::as_bool);
                return Some((on == Some(true), id));
            }
        }
        at = instance.parent();
    }
    None
}

/// Whether the character in `holder` holds a Tool.
fn holds_a_tool(world: &World, holder: InstanceId) -> bool {
    world.get(holder).is_some_and(|instance| {
        instance.children().iter().any(|&child| {
            world
                .get(child)
                .is_some_and(|child| child.class() == ClassName::Tool)
        })
    })
}

/// Every part in the character, which the rays pass by.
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

fn vector(v: Vec3) -> Vector3 {
    Vector3::new(v.x, v.y, v.z)
}

/// What the character's movement and fighting say of its hands this
/// frame (from its Animator's live state).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Moving {
    /// The movement record (`AnimatorState::movement`).
    pub frame: Option<MoveFrame>,
    /// How much a fight move owns the pose, 0 to 1
    /// (`AnimatorState::combat_weight`).
    pub combat: f32,
}

impl Moving {
    /// The ledge the hands hold now, if the movement holds one and hasn't
    /// gone far enough over it to let go.
    fn ledge(&self) -> Option<Ledge> {
        let frame = self.frame?;
        if !frame.kind.holds_on() {
            return None;
        }
        let ledge = frame.ledge?;
        // A move that sets its own (a step over) lets go there.
        let let_go = ledge.let_go.unwrap_or(match frame.kind {
            MoveKind::Vault => VAULT_LET_GO,
            MoveKind::Mantle | MoveKind::ClimbUp => CLIMB_LET_GO,
            _ => f32::INFINITY,
        });
        (frame.phase.unwrap_or(0.0) < let_go).then_some(ledge)
    }
}

/// Opens a hand's `digits` (in `pose`; `before` has the clip's) on a
/// surface whose normal, out of it, is `surface` through `plane`, the
/// pads `pad` thick (the rig's file space): each finger to its rest turn
/// with a little of the clip's curl kept, then each of its bones turned
/// toward or away from the surface so the next joint lies a finger pad's
/// thickness off it (the pads rest on it, none in it).
fn open_on(
    rig: &Rig,
    pose: &mut [axcenity_assets::BoneTransform],
    before: &[axcenity_assets::BoneTransform],
    digits: &[[(usize, Quat); 3]],
    (surface, plane, pad): (Vec3, Vec3, f32),
    toward: Option<Vec3>,
) {
    for digit in digits {
        for &(bone, open) in digit {
            pose[bone].rotation = open.slerp(before[bone].rotation, CURL_KEPT).normalize();
        }
    }
    if surface == Vec3::ZERO || pad <= 0.0 {
        return;
    }
    for digit in digits {
        let bones = digit.map(|(bone, _)| bone);
        for (k, &bone) in bones.iter().enumerate() {
            let world = rig.world(pose);
            let at = world[bone].w_axis.truncate();
            // The next joint out: the next bone's, or the tip's from the
            // last bone's length along it.
            let next = match bones.get(k + 1) {
                Some(&child) => world[child].w_axis.truncate(),
                None => {
                    let previous = world[bones[k.saturating_sub(1)]].w_axis.truncate();
                    at + (at - previous)
                }
            };
            let length = at.distance(next);
            let Some(along) = (next - at).try_normalize() else {
                continue;
            };
            // Along the surface the way it points, or `toward`.
            let way = toward.unwrap_or(along);
            let Some(flat) = (way - surface * way.dot(surface)).try_normalize() else {
                continue;
            };
            let off = (at - plane).dot(surface);
            let rise = ((pad - off) / length.max(1e-6)).clamp(-0.7, 0.7);
            let wanted = flat * (1.0 - rise * rise).sqrt() + surface * rise;
            crate::ik::turn_bone(
                rig,
                pose,
                &world,
                bone,
                Quat::from_rotation_arc(along, wanted),
            );
        }
    }
}

/// Lifts the collarbone above `limb` (in `pose`) so its shoulder comes
/// within the arm's reach of `target` (the rig's file space), up to
/// [`SHRUG_MOST`]: a hang's arm that's a little short (the clip hangs one
/// shoulder lower) still gets its hand onto the ledge.
fn shrug_toward(
    anatomy: &Anatomy,
    rig: &Rig,
    pose: &mut [axcenity_assets::BoneTransform],
    limb: Limb,
    target: Vec3,
) {
    let Some([upper, lower, end]) = limb::bones(anatomy, limb) else {
        return;
    };
    let Some(collar) = rig.bones.get(upper).and_then(|bone| bone.parent) else {
        return;
    };
    let world = rig.world(pose);
    let at = |bone: usize| world[bone].w_axis.truncate();
    let length = at(upper).distance(at(lower)) + at(lower).distance(at(end));
    let (pivot, shoulder) = (at(collar), at(upper));
    let short = |shoulder: Vec3| shoulder.distance(target) - length * SHRUG_TO;
    if short(shoulder) <= 0.0 {
        return;
    }
    let (Some(from), Some(to)) = (
        (shoulder - pivot).try_normalize(),
        (target - pivot).try_normalize(),
    ) else {
        return;
    };
    let most = from.angle_between(to).min(SHRUG_MOST.to_radians());
    let Some(axis) = from.cross(to).try_normalize() else {
        return;
    };
    let turned = |angle: f32| pivot + Quat::from_axis_angle(axis, angle) * (shoulder - pivot);
    // The least turn that brings it within reach, by halving; all of
    // `most` when even that doesn't.
    let angle = if short(turned(most)) > 0.0 {
        most
    } else {
        let (mut low, mut high) = (0.0, most);
        for _ in 0..12 {
            let middle = (low + high) * 0.5;
            if short(turned(middle)) > 0.0 {
                low = middle;
            } else {
                high = middle;
            }
        }
        high
    };
    crate::ik::turn_bone(
        rig,
        pose,
        &world,
        collar,
        Quat::from_axis_angle(axis, angle),
    );
}

/// Whether a hand can be on a ledge's top at `at` from a shoulder at
/// `shoulder`, with an arm reaching `reach`: a top under the shoulder that's
/// out of reach isn't held (a low wall vaulted over, or a ledge climbed up
/// past the arm's length), and a hand on it (`held`) lets go a little
/// farther than it took hold. A top above the shoulder is always held: a
/// hang's arms are straight.
fn within_hold(shoulder: Vec3, at: Vec3, reach: f32, held: bool) -> bool {
    let most = if held { LEDGE_KEEP } else { 1.0 };
    at.y >= shoulder.y || shoulder.distance(at) <= reach * most
}

/// The contact of the hand on the side `out` of the body (the way that
/// side's shoulder faces) on `ledge`, with shoulders `apart` wide and an
/// arm reaching `reach`.
/// A hang's hand holds where its `grip` is along the ledge instead, lifted
/// and opened as it steps, and `wrap` (0 to 1) of the way round the corner
/// from flat on the top: the palm on the corner and the fingers hooked
/// over it.
fn on_ledge(
    ledge: &Ledge,
    out: Vec3,
    apart: f32,
    reach: f32,
    grip: Option<Grip>,
    wrap: f32,
) -> Option<Contact> {
    let edge = ragdoll::to_vec3(ledge.edge);
    let normal = Vec3::new(ledge.normal.x, 0.0, ledge.normal.z).try_normalize()?;
    let along = Vec3::new(ledge.along.x, 0.0, ledge.along.z).try_normalize()?;
    let block = Some(Block {
        point: edge,
        normal,
        top: ledge.top,
    });
    let Some(grip) = grip else {
        // Whichever way along the edge is this hand's side.
        let side = if along.dot(out) >= 0.0 { along } else { -along };
        let at = Vec3::new(edge.x, ledge.top, edge.z) + side * (apart * 0.5)
            - normal * ledge.hand_in.unwrap_or(reach * LEDGE_IN)
            + Vec3::Y * (reach * PALM_OFF);
        return at.is_finite().then_some(Contact {
            at,
            palm: Vec3::NEG_Y,
            fingers: -normal,
            wall: false,
            hold: true,
            block,
            fingers_on: None,
            open: 0.0,
        });
    };
    let corner = Vec3::new(edge.x, ledge.top, edge.z) + along * (grip.at - edge.dot(along));
    // Flat on the top: palm down, fingers over it.
    let flat = corner - normal * (reach * LEDGE_IN) + Vec3::Y * (reach * PALM_OFF);
    // Round the corner: the palm faces down and into the wall, the fingers
    // up and over the top, the joint out in front of the face and the
    // middle of the palm on the corner.
    let turn = WRAP.to_radians();
    let round_palm = Vec3::NEG_Y * turn.cos() - normal * turn.sin();
    let round_fingers = -normal * turn.cos() + Vec3::Y * turn.sin();
    let round = corner - round_fingers * (reach * PALM_HALF) - round_palm * (reach * HOOK_OFF);
    let open = (grip.lift() * 1.6).min(1.0);
    // A hand stepping off lets go of the corner: flatter, toward the top.
    let wrap = wrap.clamp(0.0, 1.0) * (1.0 - STEP_UNWRAP * open);
    let palm = Vec3::NEG_Y.lerp(round_palm, wrap).normalize();
    let fingers = (-normal).lerp(round_fingers, wrap).normalize();
    let at = flat.lerp(round, wrap) + Vec3::Y * (reach * grip.lift() * LIFT);
    at.is_finite().then_some(Contact {
        at,
        palm,
        fingers,
        wall: false,
        hold: true,
        block,
        // The thumb under the corner on the wall's face, or on the top
        // beside the fingers once the hand has turned over flat.
        fingers_on: Some([
            (Vec3::Y, corner),
            if wrap > 0.5 {
                (normal, corner)
            } else {
                (Vec3::Y, corner)
            },
        ]),
        open,
    })
}

/// Puts the hands of the skinned MeshPart `owner` in `pose` on what's
/// beside it (or on the ledge `moving` holds), with `on` saying its HandPlacement is on (off, they ease back
/// to the animation). `holder` is what the character's parts are in.
#[allow(clippy::too_many_arguments)]
pub(crate) fn place(
    world: &World,
    assets: &Assets,
    probe: GroundProbe,
    owner: InstanceId,
    holder: InstanceId,
    rig: &Rig,
    bones: &HandBones,
    pose: &mut Pose,
    run: &mut Run,
    on: bool,
    moving: Moving,
    dt: f64,
) {
    let seconds = (dt as f32).max(0.0);
    let ledge = moving.ledge().filter(|_| on);
    let combat = if moving.combat.is_finite() {
        moving.combat.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let Some(place) = ragdoll::placement(world, owner, rig) else {
        return;
    };
    let (_, turned, _) = place.to_scale_rotation_translation();
    let in_world = |point: Vec3| place.transform_point3(point);
    let ahead = turned * bones.forward;
    let Some(ahead) = Vec3::new(ahead.x, 0.0, ahead.z).try_normalize() else {
        return;
    };
    // How fast the character goes.
    let box_at = world
        .get(owner)
        .and_then(|part| part.property("Position"))
        .and_then(Value::as_vector3)
        .map(ragdoll::to_vec3);
    if let (Some(now), true) = (box_at, seconds > 0.0) {
        let moved = run.at.map_or(Vec3::ZERO, |was| (now - was) / seconds);
        let moved = if moved.length() > 400.0 {
            Vec3::ZERO
        } else {
            moved
        };
        run.velocity += (moved - run.velocity) * (1.0 - (-seconds / 0.1).exp());
        run.at = Some(now);
    }
    let across = Vec3::new(run.velocity.x, 0.0, run.velocity.z).length();
    let walk = crate::pace::Pace::of(world, owner).walk;
    // Off the ground by the movement record when there is one.
    let in_air = moving
        .frame
        .map_or(run.velocity.y.abs() > AIRBORNE * walk, |frame| {
            !frame.grounded
        });
    let free = on
        && ledge.is_none()
        && combat < 1.0
        && across <= RUNNING * walk
        && !in_air
        && !holds_a_tool(world, holder);

    let joints = rig.world(pose);
    let skip = if free {
        parts_of(world, holder)
    } else {
        Vec::new()
    };
    let right_of = ahead.cross(Vec3::Y);
    let shoulders = bones
        .arms
        .each_ref()
        .map(|arm| in_world(joints[arm.shoulder].w_axis.truncate()));
    let apart = shoulders[0].distance(shoulders[1]);
    // A vault at a run goes over on one hand: the one already on the top,
    // or else the one the take brings lower (the other is out for balance).
    let vault_hand = moving
        .frame
        .filter(|frame| frame.kind == MoveKind::Vault)
        .map(|_| {
            (0..2)
                .find(|&side| run.contacts[side].is_some_and(|contact| contact.hold))
                .unwrap_or_else(|| {
                    let low = bones
                        .arms
                        .each_ref()
                        .map(|arm| in_world(joints[arm.hand].w_axis.truncate()).y);
                    usize::from(low[1] < low[0])
                })
        });
    let reaches = bones.arms.each_ref().map(|arm| {
        let shoulder = in_world(joints[arm.shoulder].w_axis.truncate());
        limb::bones(&bones.anatomy, arm.limb).map_or(0.0, |[_, elbow, _]| {
            let elbow = in_world(joints[elbow].w_axis.truncate());
            let hand = in_world(joints[arm.hand].w_axis.truncate());
            shoulder.distance(elbow) + elbow.distance(hand)
        })
    });
    // Hanging, the hands go along the ledge hand over hand; pulling up
    // from a hang, they stay where they hold.
    let hang = moving
        .frame
        .map(|frame| frame.kind)
        .filter(|_| reaches.iter().all(|&reach| reach > 0.0));
    match (ledge, hang, box_at) {
        (Some(ledge), Some(MoveKind::Hang | MoveKind::Shimmy), Some(body)) => {
            let along = Vec3::new(ledge.along.x, 0.0, ledge.along.z).normalize_or_zero();
            let places = [-right_of, right_of].map(|out| {
                if along.dot(out) >= 0.0 {
                    apart * 0.5
                } else {
                    -apart * 0.5
                }
            });
            let reach = (reaches[0] + reaches[1]) * 0.5;
            hang_grips(
                &mut run.grips,
                body.dot(along),
                run.velocity.dot(along),
                places,
                reach * STRIDE,
                seconds,
            );
        }
        (Some(_), Some(kind), _) if kind.holds_on() && run.grips.iter().any(Option::is_some) => {
            for grip in run.grips.iter_mut().flatten() {
                grip.step = None;
            }
        }
        _ => run.grips = [None; 2],
    }
    // How far round the ledge's corner a held hand goes: all the way
    // hanging, turning over onto the top as a pull-up presses.
    let wrap = match moving.frame {
        Some(frame) if matches!(frame.kind, MoveKind::Hang | MoveKind::Shimmy) => 1.0,
        Some(frame) if frame.kind == MoveKind::ClimbUp => {
            let t = ((frame.phase.unwrap_or(0.0) - PRESS_FROM) / (PRESS_BY - PRESS_FROM))
                .clamp(0.0, 1.0);
            1.0 - t * t * (3.0 - 2.0 * t)
        }
        _ => 0.0,
    };
    // Whether a pull-up's take is playing (`PullUp`, or the library's
    // climb).
    let pulling_up = moving
        .frame
        .is_some_and(|frame| frame.kind == MoveKind::ClimbUp);
    for (side, arm) in bones.arms.iter().enumerate() {
        let out = if side == 0 { -right_of } else { right_of };
        let shoulder = in_world(joints[arm.shoulder].w_axis.truncate());
        let reach = reaches[side];
        let held = run.contacts[side].is_some_and(|contact| contact.hold);
        let on_ledge = ledge
            .filter(|_| reach > 0.0 && vault_hand.is_none_or(|hand| hand == side))
            .and_then(|ledge| on_ledge(&ledge, out, apart, reach, run.grips[side], wrap))
            .filter(|contact| within_hold(shoulder, contact.at, reach, held));
        let contact = if on_ledge.is_some() {
            on_ledge
        } else if free && reach > 0.0 {
            let held = run.contacts[side];
            find(
                world, assets, probe, &skip, shoulder, out, ahead, reach, held,
            )
        } else {
            None
        };
        run.contacts[side] = contact;
        if contact.is_some() {
            run.last[side] = contact;
        }
        // A fight move takes the hands off walls and rails as it owns the
        // pose (a ledge's hold isn't a fight's: attacks wait for it).
        let (wanted, time) = match contact {
            Some(_) if on_ledge.is_some() => (1.0, LEDGE_ON_TIME),
            Some(_) => (1.0 - combat, ON_TIME),
            None => (0.0, OFF_TIME),
        };
        let weight = &mut run.weights[side];
        *weight += (wanted - *weight) * (1.0 - (-seconds / time).exp());
        if *weight <= 1e-4 {
            *weight = 0.0;
            if !run.inside[side] {
                run.last[side] = None;
            }
        }
    }

    let place_inv = place.inverse();
    for (side, arm) in bones.arms.iter().enumerate() {
        let weight = run.weights[side];
        let Some(contact) = run.last[side].filter(|_| weight > 0.0 || run.inside[side]) else {
            run.inside[side] = false;
            continue;
        };
        let before = pose.clone();
        // The hand turned so its palm faces `palm` and its fingers point
        // along `fingers`, in the file's space.
        let rest = Mat3::from_cols(arm.fingers, arm.palm, arm.fingers.cross(arm.palm));
        let fingers = (turned.inverse() * contact.fingers).normalize_or_zero();
        let palm = (turned.inverse() * contact.palm).normalize_or_zero();
        let palm = (palm - fingers * palm.dot(fingers)).normalize_or_zero();
        if fingers == Vec3::ZERO || palm == Vec3::ZERO {
            continue;
        }
        let wanted = Mat3::from_cols(fingers, palm, fingers.cross(palm));
        let turn = Quat::from_mat3(&(wanted * rest.transpose())).normalize();
        let clip_world = rig.world(&before);
        let clip_hand = place.transform_point3(clip_world[arm.hand].w_axis.truncate());
        let margin = reaches[side] * PALM_OFF;
        // Coming onto a wall or a ledge, or leaving it, the hand goes along
        // the straight way from the clip's hand to it, kept out of what it's
        // on, and the arm is posed for that (mixing the clip's arm with the
        // arm on the ledge swings the hand through the wall). Only the last
        // bit of the way out is mixed back into the clip's arm, which is
        // near it by then. A block is only the face's half of space, so a
        // hand far off the hold (the body gone over the top and down the far
        // side) isn't in it, whatever side of the face it's on.
        let inside = contact.block.is_some_and(|block| {
            clip_hand.distance(contact.at) <= reaches[side]
                && block.push_out(clip_hand, margin) != clip_hand
        });
        run.inside[side] = inside;
        let (aim, mix, turn) = match contact.block {
            Some(block) if weight < SETTLED => {
                let clip_turn = clip_world[arm.hand].to_scale_rotation_translation().1;
                let turn = clip_turn.slerp(turn * arm.rest_turn, weight) * arm.rest_turn.inverse();
                let mix = if inside {
                    1.0
                } else {
                    (weight / MIX_IN).min(1.0)
                };
                let aim = block.push_out(clip_hand.lerp(contact.at, weight), margin);
                (aim, mix * mix * (3.0 - 2.0 * mix), turn)
            }
            _ => (contact.at, weight, turn),
        };
        let target = place_inv.transform_point3(aim);
        // Pulling up, a take whose hand is already on the hold keeps its
        // own arm (`PullUp`, made for the ledge): reached again within the
        // joints' limits, its elbows swung into the wall.
        let take_holds = pulling_up && clip_hand.distance(aim) <= reaches[side] * TAKE_HOLDS;
        if contact.hold && !take_holds {
            shrug_toward(&bones.anatomy, rig, pose, arm.limb, target);
        }
        // Round a ledge's corner the elbow points away from the wall and a
        // little out to the side, never into the wall below the hand.
        let pole = contact.fingers_on.zip(contact.block).map(|(_, block)| {
            let out = if side == 0 { -right_of } else { right_of };
            let middle = (shoulders[side] + aim) * 0.5;
            place_inv.transform_point3(middle + (block.normal + out * ELBOW_OUT) * reaches[side])
        });
        let reach = |pose: &mut [axcenity_assets::BoneTransform], end_turn| {
            limb::reach_limb(
                &bones.anatomy,
                rig,
                pose,
                arm.limb,
                Reach {
                    target,
                    pole,
                    end_turn,
                    soft: !contact.hold,
                    keep_end_turn: true,
                },
            )
        };
        let reached = take_holds || reach(pose, Some(turn * arm.rest_turn));
        // A hold the palm can't lie flat on within the wrist's and the
        // shoulder's limits keeps the hand on it turned as the forearm
        // leaves it, rather than off it: from the clip's arm, then from the
        // arm as it held last frame (the clip's can twist out of reach).
        let limb_bones = limb::bones(&bones.anatomy, arm.limb);
        if !reached && contact.hold {
            let miss = |pose: &[axcenity_assets::BoneTransform]| {
                rig.world(pose)[arm.hand].w_axis.truncate().distance(target)
            };
            let mut from_clip = before.clone();
            shrug_toward(&bones.anatomy, rig, &mut from_clip, arm.limb, target);
            let mut from_last = from_clip.clone();
            if let (Some(turns), Some(arm_bones)) = (run.held_arms[side], limb_bones) {
                for (bone, turn) in arm_bones.into_iter().zip(turns) {
                    from_last[bone].rotation = turn;
                }
            }
            // The nearest of: the first reach, the reach from the clip's arm
            // and from last frame's, and last frame's arm as it was.
            let mut best = (miss(pose), None);
            let mut tries = vec![from_clip, from_last.clone()];
            for free in &mut tries {
                reach(free, None);
            }
            if run.held_arms[side].is_some() {
                tries.push(from_last);
            }
            for (k, free) in tries.iter().enumerate() {
                let missed = miss(free);
                if missed < best.0 * 0.999 {
                    best = (missed, Some(k));
                }
            }
            if let Some(k) = best.1 {
                pose.copy_from_slice(&tries[k]);
            }
        }
        match contact.fingers_on {
            // Hooked over a ledge's top: the pads on the top.
            Some(planes) => {
                let pad = reaches[side] * HOOK_PAD;
                let [top, face] = planes.map(|(normal, point)| {
                    let plane = place_inv.transform_point3(point);
                    let pad = place_inv
                        .transform_point3(point + normal * pad)
                        .distance(plane);
                    ((turned.inverse() * normal).normalize_or_zero(), plane, pad)
                });
                let digits = &arm.digits;
                let (thumb, fingers) = digits.split_at(usize::from(arm.thumb).min(digits.len()));
                open_on(rig, pose, &before, fingers, top, None);
                // The thumb's pad is thicker. Under the corner it lies
                // along the front of the edge toward the other hand, a
                // little down, rather than out to the side.
                let out = if side == 0 { -right_of } else { right_of };
                let inward = contact
                    .block
                    .map(|block| block.normal.cross(Vec3::Y))
                    .and_then(|edge| edge.try_normalize())
                    .map(|edge| if edge.dot(out) > 0.0 { -edge } else { edge });
                let toward = inward
                    .filter(|_| face.0.dot(top.0).abs() < 0.5)
                    .map(|inward| (turned.inverse() * (inward - Vec3::Y * THUMB_DOWN)).normalize());
                open_on(
                    rig,
                    pose,
                    &before,
                    thumb,
                    (face.0, face.1, face.2 * THUMB_PAD),
                    toward,
                );
            }
            None => {
                let surface = (turned.inverse() * -contact.palm).normalize_or_zero();
                let wrist = rig.world(pose)[arm.hand].w_axis.truncate();
                let on = place_inv.transform_point3(contact.at + contact.palm * margin);
                let wrist_off = (wrist - on).dot(surface);
                let plane = wrist - surface * wrist_off;
                let pad = wrist_off * (FINGER_OFF / PALM_OFF);
                open_on(rig, pose, &before, &arm.digits, (surface, plane, pad), None);
            }
        }
        if contact.open > 0.0 {
            // Stepping off: loosened toward open, a little of the clip's
            // curl kept.
            for &(bone, open) in arm.digits.iter().flatten() {
                let loose = open.slerp(before[bone].rotation, STEP_CURL);
                pose[bone].rotation = pose[bone].rotation.slerp(loose, contact.open).normalize();
            }
        }
        if contact.block.is_some() && weight < SETTLED {
            // Only `weight` of the way open.
            for &(bone, _) in arm.digits.iter().flatten() {
                pose[bone] = before[bone].lerp(&pose[bone], weight);
            }
        }
        run.held_arms[side] = limb_bones
            .filter(|_| contact.hold)
            .map(|arm_bones| arm_bones.map(|bone| pose[bone].rotation));
        if mix < 1.0 {
            // Mixed in by the weight, bone by bone.
            for (now, was) in pose.iter_mut().zip(before.iter()) {
                *now = was.lerp(now, mix);
            }
        }
    }
}

/// What the hand on the side `out` of a shoulder at `shoulder` (in the
/// world) can go on, with an arm reaching `reach`. A wall it's on already
/// (`held`) is kept a little farther than one is taken.
#[allow(clippy::too_many_arguments)]
fn find(
    world: &World,
    assets: &Assets,
    probe: GroundProbe,
    skip: &[InstanceId],
    shoulder: Vec3,
    out: Vec3,
    ahead: Vec3,
    reach: f32,
    held: Option<Contact>,
) -> Option<Contact> {
    let off = reach * PALM_OFF;
    // A top at waist height beside the hip: look down onto it.
    let over = shoulder + out * (reach * TOP_OUT) + ahead * (reach * TOP_AHEAD);
    let down = probe(
        world,
        assets,
        vector(over),
        vector(Vec3::NEG_Y * (reach * TOP_BELOW.1)),
        skip,
    )
    .filter(|hit| hit.distance > 0.0 && hit.normal.y >= TOP_NORMAL_Y)
    .filter(|hit| shoulder.y - hit.position.y >= reach * TOP_BELOW.0);
    if let Some(hit) = down {
        let top = ragdoll::to_vec3(hit.position);
        return Some(Contact {
            at: top + Vec3::Y * off,
            palm: Vec3::NEG_Y,
            fingers: (ahead + out * 0.3).normalize(),
            wall: false,
            hold: false,
            block: None,
            fingers_on: None,
            open: 0.0,
        });
    }
    // A wall beside, ahead and out, or ahead.
    let keep = if held.is_some_and(|held| held.wall) {
        LET_GO_SHARE
    } else {
        TAKE_SHARE
    };
    let length = reach * keep;
    let mut nearest: Option<(f32, Vec3, Vec3)> = None;
    for direction in [out, (out + ahead).normalize(), ahead] {
        let Some(hit) = probe(
            world,
            assets,
            vector(shoulder),
            vector(direction * length),
            skip,
        ) else {
            continue;
        };
        let normal = ragdoll::to_vec3(hit.normal);
        if hit.distance <= 0.0 || normal.y.abs() > WALL_NORMAL_Y || normal.dot(direction) > -0.5 {
            continue;
        }
        if nearest.is_none_or(|(distance, _, _)| hit.distance < distance) {
            nearest = Some((hit.distance, ragdoll::to_vec3(hit.position), normal));
        }
    }
    let (_, point, normal) = nearest?;
    let normal = Vec3::new(normal.x, 0.0, normal.z).try_normalize()?;
    // On the wall's face, a little below the shoulder and ahead of it.
    let along = (ahead - normal * ahead.dot(normal)).normalize_or_zero();
    let at = point - Vec3::Y * (reach * WALL_BELOW) + along * (reach * WALL_AHEAD);
    // Back onto the wall's plane, off by the palm.
    let at = at - normal * (at - point).dot(normal) + normal * off;
    let fingers = (Vec3::Y + along * 0.6).normalize();
    Some(Contact {
        at,
        palm: -normal,
        fingers,
        wall: true,
        hold: false,
        block: Some(Block {
            point,
            normal,
            top: f32::INFINITY,
        }),
        fingers_on: None,
        open: 0.0,
    })
}

#[cfg(test)]
mod hang_tests {
    use super::*;

    const PLACES: [f32; 2] = [0.5, -0.5];
    const STRIDE_UNITS: f32 = 0.8;

    /// The hands' places along the ledge each frame of `frames` at 60 a
    /// second, the body going along at `speed` from 0.
    fn run(speed: f32, frames: usize) -> Vec<[(f32, bool); 2]> {
        let mut grips = [None; 2];
        let mut body = 0.0;
        let mut out = Vec::new();
        for _ in 0..frames {
            body += speed / 60.0;
            hang_grips(&mut grips, body, speed, PLACES, STRIDE_UNITS, 1.0 / 60.0);
            out.push(grips.map(|grip| {
                let grip = grip.unwrap();
                (grip.at, grip.step.is_some())
            }));
        }
        out
    }

    #[test]
    fn a_hang_goes_hand_over_hand_one_hand_holding_at_a_time() {
        let frames = run(2.0, 240);
        let mut steps = [0u32; 2];
        for (k, hands) in frames.iter().enumerate().skip(1) {
            // Never both off the ledge.
            assert!(!(hands[0].1 && hands[1].1), "frame {k}");
            let body = 2.0 * (k + 1) as f32 / 60.0;
            for side in 0..2 {
                let (at, stepping) = hands[side];
                let (was, was_stepping) = frames[k - 1][side];
                if !stepping && !was_stepping {
                    // A hand that holds stays where it is.
                    assert_eq!(at, was, "frame {k}");
                }
                if stepping && !was_stepping {
                    steps[side] += 1;
                }
                // Within a stride (and a little) of its place.
                assert!(
                    (at - body - PLACES[side]).abs() <= STRIDE_UNITS * 0.75,
                    "frame {k}"
                );
            }
        }
        // Four seconds going 8 units: each hand steps about seven times
        // (each step goes a stride, 0.8, and as far as the body goes while
        // it's off), taking turns.
        assert!(steps.iter().all(|&n| n >= 6), "{steps:?}");
        assert!(steps[0].abs_diff(steps[1]) <= 1, "{steps:?}");
    }

    #[test]
    fn a_hang_that_stops_steps_its_hands_back_beside_the_shoulders() {
        let mut grips = [None; 2];
        let mut body = 0.0;
        for k in 0..240 {
            let speed = if k < 50 { 2.0 } else { 0.0 };
            body += speed / 60.0;
            hang_grips(&mut grips, body, speed, PLACES, STRIDE_UNITS, 1.0 / 60.0);
        }
        for side in 0..2 {
            let grip = grips[side].unwrap();
            assert!(grip.step.is_none());
            assert!(
                (grip.at - body - PLACES[side]).abs() <= OUT_OF_PLACE * STRIDE_UNITS,
                "{grip:?}"
            );
        }
    }

    #[test]
    fn faster_than_the_hands_step_they_slide_along_with_the_body() {
        let frames = run(20.0, 30);
        let body = 20.0 * 30.0 / 60.0;
        let last = frames.last().unwrap();
        for side in 0..2 {
            assert!(!last[side].1);
            assert!((last[side].0 - body - PLACES[side]).abs() < 1e-4);
        }
    }

    #[test]
    fn turning_back_mid_step_bends_the_step_without_a_jump() {
        let mut grips = [None; 2];
        let mut body = 0.0;
        let mut was: Option<[f32; 2]> = None;
        for k in 0..200 {
            let speed = if k < 70 { 2.0 } else { -2.0 };
            body += speed / 60.0;
            hang_grips(&mut grips, body, speed, PLACES, STRIDE_UNITS, 1.0 / 60.0);
            let now = grips.map(|grip| grip.unwrap().at);
            if let Some(was) = was {
                for side in 0..2 {
                    // No faster than a step at its fastest (a stride and
                    // the body's way, eased over a sixth of a second).
                    assert!(
                        (now[side] - was[side]).abs() < 0.25,
                        "frame {k}: {was:?} -> {now:?}"
                    );
                }
            }
            was = Some(now);
        }
    }
}
