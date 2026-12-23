//! A bare tracked hand as something to point and press with
//! (controller-free play, H1): each hand's ray and its pinch, the thumb's
//! tip against the index finger's, while the wearer holds no controller
//! in it.
//!
//! Its ray is the runtime's own aim pose for the hand where it reads bare
//! hands as a layout (`XR_EXT_hand_interaction`). Otherwise it is worked
//! out from the joints as the headsets' own system rays are: from a
//! shoulder, guessed from where the head is, through the hand, starting
//! between the thumb and the index finger's knuckle. A line from the
//! shoulder holds steady where the wrist's own turn would shake. Its turn
//! is eased over a few hundredths of a second so a tremor doesn't jitter
//! what it points at.
//!
//! A pinch closes with the tips within [`PINCHED`] and opens past
//! [`OPENED`], so a hand resting half-closed doesn't flicker between the
//! two. A hand that loses its tracking lets go of its pinch: what it was
//! doing is called off, not finished (a teleport isn't taken).
//!
//! Everything is in the room, in metres, as OpenXR places it (Y up, -Z
//! ahead); nothing here knows about OpenXR, so tests make hands by hand.

use axcenity_render::glam::{Quat, Vec3};

use super::hands::JOINTS;

/// The joints this reads ([`super::hands`] has their order).
const PALM: usize = 0;
const WRIST: usize = 1;
const THUMB_PROXIMAL: usize = 3;
const THUMB_TIP: usize = 5;
const INDEX_PROXIMAL: usize = 7;
const INDEX_TIP: usize = 10;

/// The tips closer than this (metres) close a pinch...
pub(crate) const PINCHED: f32 = 0.015;
/// ...and further apart than this open it again.
pub(crate) const OPENED: f32 = 0.03;

/// A pinch by the runtime's reading of it (0 open, 1 closed), when its
/// joints can't say: closed at this much, open again below the second.
const RUNTIME_PINCHED: f32 = 0.9;
const RUNTIME_OPENED: f32 = 0.6;

/// Where a shoulder is from the head, in metres, the head turned only
/// about the vertical: out to the hand's side, down and a little back.
const SHOULDER_OUT: f32 = 0.17;
const SHOULDER_DOWN: f32 = 0.15;
const SHOULDER_BACK: f32 = 0.05;

/// How long the ray's turn takes to catch up with the hand, in seconds
/// (the time constant of its easing).
const RAY_EASE: f32 = 0.05;

/// A tracked hand's joints in the room, and which the headset sees
/// (`1 << joint`), as [`axcenity_xr::Hand`] has them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Joints {
    pub(crate) positions: [Vec3; JOINTS],
    pub(crate) tracked: u32,
}

impl Joints {
    fn seen(&self, joint: usize) -> bool {
        self.tracked & (1 << joint) != 0
    }

    /// Whether enough of the hand is seen to point with it.
    fn can_point(&self) -> bool {
        [PALM, WRIST, THUMB_PROXIMAL, INDEX_PROXIMAL]
            .iter()
            .all(|&joint| self.seen(joint))
    }

    /// How far apart the thumb's and index finger's tips are, in metres,
    /// while both are seen.
    fn pinch_gap(&self) -> Option<f32> {
        (self.seen(THUMB_TIP) && self.seen(INDEX_TIP))
            .then(|| self.positions[THUMB_TIP].distance(self.positions[INDEX_TIP]))
    }
}

/// What a hand's input comes from this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Held {
    /// Nothing the runtime reads as input: the hand's joints alone.
    #[default]
    Nothing,
    /// A controller. The hand isn't bare.
    Controller,
    /// The runtime reads the bare hand itself: its aim pose (the way it
    /// points, -Z ahead) and its pinch, 0 to 1.
    Hand {
        aim: Option<(Vec3, Quat)>,
        pinch: f32,
    },
}

/// A bare hand this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BareHand {
    /// Where its ray starts, and its turn: it points along -Z.
    pub(crate) from: Vec3,
    pub(crate) turn: Quat,
    /// How closed the pinch is, 0 to 1: 1 with the tips at [`PINCHED`]
    /// or closer.
    pub(crate) pinch: f32,
    /// Whether it pinches: closed at [`PINCHED`], open past [`OPENED`].
    pub(crate) pinched: bool,
    /// Whether the ray is the runtime's own (else it's from the joints).
    pub(crate) runtime_ray: bool,
}

/// Both hands' rays and pinches, kept from frame to frame.
#[derive(Clone, Debug, Default)]
pub(crate) struct BareHands {
    /// Each hand's eased ray turn and pinch, left then right, while bare.
    kept: [Option<(Quat, bool)>; 2],
}

impl BareHands {
    /// Each hand this frame, left then right: `None` for one holding a
    /// controller or not seen well enough to point with. `head` is where
    /// the head is and how it's turned; `seconds` since the last step.
    pub(crate) fn step(
        &mut self,
        head: Option<(Vec3, Quat)>,
        joints: [Option<&Joints>; 2],
        held: [Held; 2],
        seconds: f32,
    ) -> [Option<BareHand>; 2] {
        [0, 1].map(|side| {
            let hand = self.one(side, head, joints[side], held[side], seconds);
            if hand.is_none() {
                self.kept[side] = None;
            }
            hand
        })
    }

    fn one(
        &mut self,
        side: usize,
        head: Option<(Vec3, Quat)>,
        joints: Option<&Joints>,
        held: Held,
        seconds: f32,
    ) -> Option<BareHand> {
        let (runtime_aim, runtime_pinch) = match held {
            Held::Controller => return None,
            Held::Nothing => (None, None),
            Held::Hand { aim, pinch } => (aim, Some(pinch)),
        };
        let joints = joints.filter(|joints| joints.can_point());
        let (from, wanted, runtime_ray) = match (runtime_aim, joints) {
            (Some((from, turn)), _) => (from, turn, true),
            (None, Some(joints)) => {
                let (from, turn) = joint_ray(side, head?, joints)?;
                (from, turn, false)
            }
            (None, None) => return None,
        };
        let (was_turn, was_pinched) = self.kept[side].unwrap_or((wanted, false));
        // The runtime's ray is steady already; the joints' is eased.
        let turn = if runtime_ray {
            wanted
        } else {
            let share = 1.0 - (-seconds.max(0.0) / RAY_EASE).exp();
            was_turn.slerp(wanted, share).normalize()
        };
        let (pinch, pinched) = match (joints.and_then(Joints::pinch_gap), runtime_pinch) {
            (Some(gap), _) => (
                ((OPENED - gap) / (OPENED - PINCHED)).clamp(0.0, 1.0),
                if was_pinched {
                    gap <= OPENED
                } else {
                    gap < PINCHED
                },
            ),
            (None, Some(value)) => (
                value.clamp(0.0, 1.0),
                if was_pinched {
                    value >= RUNTIME_OPENED
                } else {
                    value >= RUNTIME_PINCHED
                },
            ),
            // The tips aren't seen: a pinch can't be told, so none holds.
            (None, None) => (0.0, false),
        };
        self.kept[side] = Some((turn, pinched));
        Some(BareHand {
            from,
            turn,
            pinch,
            pinched,
            runtime_ray,
        })
    }
}

/// A ray from the joints of the hand on `side` (0 left, 1 right): from a
/// shoulder guessed from the `head`, through the point between the
/// thumb's and the index finger's knuckles, where it starts. `None` when
/// the hand is where the shoulder is.
fn joint_ray(side: usize, head: (Vec3, Quat), joints: &Joints) -> Option<(Vec3, Quat)> {
    let (head_at, head_turn) = head;
    let ahead = head_turn * Vec3::NEG_Z;
    let level = Vec3::new(ahead.x, 0.0, ahead.z);
    let yaw = if level.length_squared() > 1e-6 {
        Quat::from_rotation_arc(Vec3::NEG_Z, level.normalize())
    } else {
        // Looking straight up or down: the head's own turn about Y.
        Quat::from_rotation_y(head_turn.to_euler(axcenity_render::glam::EulerRot::YXZ).0)
    };
    let out = if side == 0 {
        -SHOULDER_OUT
    } else {
        SHOULDER_OUT
    };
    let shoulder = head_at + yaw * Vec3::new(out, -SHOULDER_DOWN, SHOULDER_BACK);
    let from = (joints.positions[THUMB_PROXIMAL] + joints.positions[INDEX_PROXIMAL]) * 0.5;
    let along = from - shoulder;
    if along.length_squared() < 1e-6 {
        return None;
    }
    Some((from, look_along(along.normalize())))
}

/// A turn whose -Z is `way`, kept upright (its X level) where it can be.
fn look_along(way: Vec3) -> Quat {
    let side = way.cross(Vec3::Y);
    if side.length_squared() < 1e-6 {
        return Quat::from_rotation_arc(Vec3::NEG_Z, way);
    }
    let x = side.normalize();
    let y = x.cross(way);
    Quat::from_mat3(&axcenity_render::glam::Mat3::from_cols(x, y, -way)).normalize()
}

/// A hand's pinch as read this frame, for a game's `XRService.Pinched`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Pinch {
    /// Not seen.
    None,
    /// A bare hand: whether it pinches ([`BareHand::pinched`]).
    Bare(bool),
    /// A controller: how far its trigger is pulled, 0 to 1.
    Trigger(f32),
}

/// Each hand's pinch from frame to frame, so a game hears each one close
/// once.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Pinches {
    closed: [bool; 2],
}

impl Pinches {
    /// The hands (0 left, 1 right) whose pinch closed this frame. A
    /// trigger closes as a runtime's pinch does (at [`RUNTIME_PINCHED`],
    /// open below [`RUNTIME_OPENED`]). `clicking` is the hand whose
    /// press is clicking the screen UI: that one isn't the game's.
    pub(crate) fn step(&mut self, read: [Pinch; 2], clicking: Option<usize>) -> Vec<usize> {
        let mut closed_now = Vec::new();
        for (side, pinch) in read.into_iter().enumerate() {
            let was = self.closed[side];
            let closed = match pinch {
                Pinch::None => false,
                Pinch::Bare(pinched) => pinched,
                Pinch::Trigger(pulled) => {
                    pulled >= RUNTIME_PINCHED || (was && pulled >= RUNTIME_OPENED)
                }
            };
            self.closed[side] = closed;
            if closed && !was && clicking != Some(side) {
                closed_now.push(side);
            }
        }
        closed_now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A right hand held out ahead of a head 1.6 m up, pointing ahead:
    /// every joint seen, the tips `gap` metres apart.
    fn hand(gap: f32) -> Joints {
        let mut positions = [Vec3::new(0.2, 1.2, -0.45); JOINTS];
        positions[PALM] = Vec3::new(0.2, 1.2, -0.42);
        positions[WRIST] = Vec3::new(0.2, 1.2, -0.36);
        positions[THUMB_PROXIMAL] = Vec3::new(0.18, 1.21, -0.45);
        positions[INDEX_PROXIMAL] = Vec3::new(0.2, 1.22, -0.47);
        positions[INDEX_TIP] = Vec3::new(0.2, 1.2, -0.53);
        positions[THUMB_TIP] = positions[INDEX_TIP] + Vec3::new(gap, 0.0, 0.0);
        Joints {
            positions,
            tracked: (1 << JOINTS) - 1,
        }
    }

    impl BareHand {
        /// The way the ray points.
        fn aim(&self) -> Vec3 {
            self.turn * Vec3::NEG_Z
        }
    }

    const HEAD: (Vec3, Quat) = (Vec3::new(0.0, 1.6, 0.0), Quat::IDENTITY);
    const FRAME: f32 = 1.0 / 90.0;

    fn step(hands: &mut BareHands, joints: &Joints, held: Held) -> Option<BareHand> {
        hands.step(
            Some(HEAD),
            [None, Some(joints)],
            [Held::Nothing, held],
            FRAME,
        )[1]
    }

    #[test]
    fn a_bare_hand_points_from_between_thumb_and_index_away_from_the_shoulder() {
        let joints = hand(0.05);
        let bare = step(&mut BareHands::default(), &joints, Held::Nothing).unwrap();
        let from = (joints.positions[THUMB_PROXIMAL] + joints.positions[INDEX_PROXIMAL]) * 0.5;
        assert!(bare.from.distance(from) < 1e-6);
        assert!(!bare.runtime_ray);
        // Ahead, a little down and out to the right, as from a right
        // shoulder through a hand held low in front.
        let aim = bare.aim();
        assert!(aim.z < -0.8, "{aim}");
        assert!(aim.y < 0.0 && aim.x.abs() < 0.3, "{aim}");
        // Upright: its sideways is level.
        assert!((bare.turn * Vec3::X).y.abs() < 1e-4);
    }

    #[test]
    fn a_hand_holding_a_controller_is_not_bare_and_the_runtimes_ray_wins_over_the_joints() {
        let joints = hand(0.05);
        let mut hands = BareHands::default();
        assert_eq!(step(&mut hands, &joints, Held::Controller), None);
        let aim = (Vec3::new(1.0, 2.0, 3.0), Quat::from_rotation_y(0.5));
        let bare = step(
            &mut hands,
            &joints,
            Held::Hand {
                aim: Some(aim),
                pinch: 0.0,
            },
        )
        .unwrap();
        assert!(bare.runtime_ray);
        assert_eq!((bare.from, bare.turn), aim);
    }

    #[test]
    fn putting_a_controller_down_makes_the_hand_bare_and_picking_it_up_again_ends_that() {
        let joints = hand(0.05);
        let mut hands = BareHands::default();
        let held = [Held::Controller, Held::Nothing, Held::Controller];
        let bare: Vec<bool> = held
            .iter()
            .map(|&held| step(&mut hands, &joints, held).is_some())
            .collect();
        assert_eq!(bare, [false, true, false]);
    }

    #[test]
    fn a_pinch_closes_under_its_gap_and_opens_only_past_the_wider_one() {
        let mut hands = BareHands::default();
        let mut pinched = |gap: f32| step(&mut hands, &hand(gap), Held::Nothing).unwrap().pinched;
        // Closing: half-closed isn't a pinch...
        assert!(!pinched(0.025));
        assert!(!pinched(0.016));
        // ...under 1.5 cm is.
        assert!(pinched(0.012));
        // Opening: it holds through the half-closed rest...
        assert!(pinched(0.02));
        assert!(pinched(0.029));
        // ...and opens past 3 cm.
        assert!(!pinched(0.032));
        assert!(!pinched(0.02));
    }

    #[test]
    fn a_pinchs_strength_rises_from_open_to_closed() {
        let mut hands = BareHands::default();
        let mut pinch = |gap: f32| step(&mut hands, &hand(gap), Held::Nothing).unwrap().pinch;
        assert_eq!(pinch(0.05), 0.0);
        assert!((pinch(0.0225) - 0.5).abs() < 1e-3);
        assert_eq!(pinch(0.01), 1.0);
    }

    #[test]
    fn a_hand_that_loses_tracking_lets_go_of_its_pinch() {
        let mut hands = BareHands::default();
        assert!(
            step(&mut hands, &hand(0.01), Held::Nothing)
                .unwrap()
                .pinched
        );
        // The tips go out of sight: it still points, but doesn't pinch.
        let mut hidden = hand(0.01);
        hidden.tracked &= !(1 << THUMB_TIP);
        let bare = step(&mut hands, &hidden, Held::Nothing).unwrap();
        assert!(!bare.pinched);
        // The whole hand goes: nothing, and seen again it starts open.
        let mut gone = hand(0.01);
        gone.tracked = 0;
        assert_eq!(step(&mut hands, &gone, Held::Nothing), None);
        assert!(
            !step(&mut hands, &hand(0.02), Held::Nothing)
                .unwrap()
                .pinched
        );
    }

    #[test]
    fn without_its_joints_a_runtime_hand_pinches_by_the_runtimes_reading() {
        let mut hands = BareHands::default();
        let aim = Some((Vec3::ZERO, Quat::IDENTITY));
        let mut pinched = |pinch: f32| {
            hands.step(
                None,
                [None, None],
                [Held::Nothing, Held::Hand { aim, pinch }],
                FRAME,
            )[1]
            .unwrap()
            .pinched
        };
        assert!(!pinched(0.7));
        assert!(pinched(0.95));
        assert!(pinched(0.7));
        assert!(!pinched(0.5));
    }

    #[test]
    fn the_joints_ray_eases_after_a_quick_turn_of_the_hand() {
        let mut hands = BareHands::default();
        let before = step(&mut hands, &hand(0.05), Held::Nothing).unwrap();
        // The hand jumps 10 cm to the right in one frame.
        let mut moved = hand(0.05);
        for position in &mut moved.positions {
            *position += Vec3::new(0.1, 0.0, 0.0);
        }
        let wanted = joint_ray(1, HEAD, &moved).unwrap().1;
        let after = step(&mut hands, &moved, Held::Nothing).unwrap();
        let turned = before.turn.angle_between(after.turn);
        let all = before.turn.angle_between(wanted);
        assert!(turned > 0.0 && turned < all * 0.5, "{turned} of {all}");
        // A few frames on, it has caught up.
        let mut last = after;
        for _ in 0..30 {
            last = step(&mut hands, &moved, Held::Nothing).unwrap();
        }
        assert!(last.turn.angle_between(wanted) < 0.01);
    }

    #[test]
    fn without_a_head_or_a_runtime_ray_a_hand_cant_point() {
        let joints = hand(0.05);
        let mut hands = BareHands::default();
        let none = hands.step(None, [None, Some(&joints)], [Held::Nothing; 2], FRAME);
        assert_eq!(none, [None, None]);
    }

    #[test]
    fn the_left_hands_ray_comes_from_the_left_shoulder() {
        let mut joints = hand(0.05);
        // The right hand's joints, mirrored to the left.
        for position in &mut joints.positions {
            position.x = -position.x;
        }
        let left =
            BareHands::default().step(Some(HEAD), [Some(&joints), None], [Held::Nothing; 2], FRAME)
                [0]
            .unwrap();
        let right = step(&mut BareHands::default(), &hand(0.05), Held::Nothing).unwrap();
        assert!((left.aim().x + right.aim().x).abs() < 1e-4);
        assert!((left.aim().z - right.aim().z).abs() < 1e-4);
    }

    #[test]
    fn a_pinch_or_a_trigger_closing_is_heard_once_and_not_while_it_clicks_the_ui() {
        let mut pinches = Pinches::default();
        let bare = |pinched| Pinch::Bare(pinched);
        assert!(
            pinches
                .step([bare(false), Pinch::Trigger(0.2)], None)
                .is_empty()
        );
        assert_eq!(
            pinches.step([bare(true), Pinch::Trigger(0.95)], None),
            [0, 1]
        );
        assert!(
            pinches
                .step([bare(true), Pinch::Trigger(0.7)], None)
                .is_empty(),
            "held"
        );
        // The trigger eased off a little is still held; well off, let go.
        assert!(
            pinches
                .step([bare(false), Pinch::Trigger(0.65)], None)
                .is_empty()
        );
        assert!(
            pinches
                .step([bare(false), Pinch::Trigger(0.3)], None)
                .is_empty()
        );
        // A press clicking the UI isn't the game's, nor is it later.
        assert_eq!(
            pinches.step([bare(true), Pinch::Trigger(1.0)], Some(0)),
            [1]
        );
        assert!(pinches.step([bare(true), Pinch::None], None).is_empty());
        // A hand lost and found pinching again closes again.
        assert_eq!(pinches.step([bare(false), Pinch::Trigger(1.0)], None), [1]);
    }
}
