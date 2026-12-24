//! Teleporting and snap turning by bare hand (controller-free play, H3).
//! The gestures become the sticks a controller would give [`Mover`],
//! so teleports and turns go the same way whatever the hands hold.
//!
//! - **Teleport** (the move hand, with Movement on Teleport): pinch
//!   while the hand's ray is off the panel and the arc is thrown along
//!   it, as when the move stick is pushed forward. Let the pinch go to
//!   move there. Open the hand flat as you let go to stay where you are.
//!   A release can't be told from a hand opening flat on its first
//!   frame, so the arc holds still for [`DECIDE`] seconds after the
//!   pinch opens and goes only if the hand isn't flat by then.
//! - **Snap turn** (the other hand, with Turning on Snap): pinch and
//!   swipe sideways [`SWIPE`] or more, and the wearer turns one snap
//!   that way (right for a swipe to the right, as a turn stick flicked
//!   right). Keep swiping for another snap.
//! - **Smooth movement** (the move hand, with Movement on Smooth, H4):
//!   pinch and push the hand the way to walk. Where it pinched is the
//!   stick's middle, and [`PUSH`] away is the stick hard over, level
//!   and by the gaze (forward is the way the head looks).
//! - **Smooth turn** (the other hand, with Turning on Smooth, H4): pinch
//!   and move the hand sideways, the same way: [`PUSH`] is full speed.
//!
//! A pinch that starts on the panel where the panel takes it (the open
//! menu, or one of the game's controls) is the panel's (`ui_input`), not
//! a teleport, a walk or a turn.
//!
//! [`Mover`]: super::moving::Mover

use axcenity_render::glam::{Quat, Vec3};

use super::bare::BareHand;
use super::moving::{MoveMode, TurnMode};

/// How far a pinched turn hand moves sideways to snap a turn, in metres.
pub(crate) const SWIPE: f32 = 0.08;

/// How long after a teleport's pinch opens the arc waits for a flat hand
/// before it goes, in seconds.
pub(crate) const DECIDE: f32 = 0.2;

/// How far a pinched hand moves from where it pinched to push a stick
/// hard over, for smooth movement and turning, in metres. Under a
/// stick's dead middle (0.15 of this) it isn't pushed.
pub(crate) const PUSH: f32 = 0.10;

/// A finger whose tip is at least this share of its joints' length from
/// its knuckle is straight.
const STRAIGHT: f32 = 0.9;

/// One bare hand this frame, for its gestures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Gesturing {
    /// Its ray and pinch (`bare.rs`).
    pub hand: BareHand,
    /// Its ray is on the panel where the panel takes its pinch.
    pub on_panel: bool,
    /// Its four fingers are straight: the hand is open flat.
    pub flat: bool,
}

/// What the bare hands give the sticks this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Sticks {
    /// The move stick, while the move hand is bare: pushed forward while
    /// a teleport is pointed, the way the pinch is pushed in smooth
    /// movement, at rest otherwise.
    pub moving: Option<[f32; 2]>,
    /// The ray a teleport's arc leaves, while one is pointed (held still
    /// while it waits for a flat hand).
    pub pointer: Option<(Vec3, Quat)>,
    /// A teleport pointed was let go of with the hand flat: drop it.
    pub cancel: bool,
    /// The turn stick, while the turn hand is bare: hard over for the
    /// frame a swipe snaps, as far over as the pinch is moved in smooth
    /// turning, in the middle otherwise.
    pub turning: Option<f32>,
}

/// The teleport's pinch, between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Pointing {
    /// No teleport by hand.
    #[default]
    Not,
    /// Pinched off the panel: the arc is out along the ray, as it was
    /// this frame.
    Held((Vec3, Quat)),
    /// The pinch opened this long ago, with the ray the arc leaves held
    /// as it was.
    Deciding(f32, (Vec3, Quat)),
    /// A pinch that started on the panel, or one let go of: nothing
    /// until it opens.
    Spent,
}

/// The bare hands' gestures, kept from frame to frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct BareMoves {
    pointing: Pointing,
    /// Where the turn hand was when it pinched or last snapped, while it
    /// pinches off the panel; `None` for a pinch the panel has.
    swiped_from: Option<Option<Vec3>>,
    /// Where the move hand pinched in smooth movement, while it pinches
    /// off the panel; `None` for a pinch the panel has.
    pushed_from: Option<Option<Vec3>>,
    /// Where the turn hand pinched in smooth turning, the same way.
    pushed_turn: Option<Option<Vec3>>,
}

impl BareMoves {
    /// The sticks the bare hands give this frame. `moving` is the move
    /// hand, `turning` the other, each `None` unless bare and seen;
    /// `ways` is how the wearer moves and turns (the settings'), `None`
    /// while the game menu is open, when neither hand moves anyone;
    /// `head` is the head's turn (forward and sideways are by its
    /// gaze); `seconds` since the last frame.
    pub(crate) fn step(
        &mut self,
        moving: Option<Gesturing>,
        turning: Option<Gesturing>,
        ways: Option<(MoveMode, TurnMode)>,
        head: Quat,
        seconds: f32,
    ) -> Sticks {
        let mut sticks = Sticks::default();
        let (mode, turn) = ways.unzip();
        if let Some(hand) = moving {
            self.point(hand, mode == Some(MoveMode::Teleport), seconds, &mut sticks);
            let pushed = Self::push(
                &mut self.pushed_from,
                hand,
                mode == Some(MoveMode::Smooth),
                head,
            );
            if let Some(pushed) = pushed {
                sticks.moving = Some(pushed);
            }
        } else {
            self.pointing = Pointing::Not;
            self.pushed_from = None;
        }
        match turning {
            Some(hand) if turn == Some(TurnMode::Smooth) => {
                self.swiped_from = None;
                // Only its sideways share turns.
                sticks.turning = Some(
                    Self::push(&mut self.pushed_turn, hand, true, head).map_or(0.0, |[x, _]| x),
                );
            }
            Some(hand) => {
                self.pushed_turn = None;
                sticks.turning = Some(self.swipe(hand, turn == Some(TurnMode::Snap), head));
            }
            None => {
                self.swiped_from = None;
                self.pushed_turn = None;
            }
        }
        sticks
    }

    /// A pinch pushed as a stick (right and forward positive, each -1 to
    /// 1, no longer than 1), by how far the hand is from `from`, where it
    /// pinched: `None` while it isn't, or `on` is false (that way of
    /// moving isn't the wearer's), or the pinch started on the panel.
    fn push(
        from: &mut Option<Option<Vec3>>,
        gesturing: Gesturing,
        on: bool,
        head: Quat,
    ) -> Option<[f32; 2]> {
        let hand = gesturing.hand;
        if !hand.pinched || !on {
            *from = None;
            return None;
        }
        let from = (*from.get_or_insert((!gesturing.on_panel).then_some(hand.from)))?;
        let level = |along: Vec3| Vec3::new(along.x, 0.0, along.z).normalize_or_zero();
        let moved = hand.from - from;
        let stick = [
            moved.dot(level(head * Vec3::X)),
            moved.dot(level(head * Vec3::NEG_Z)),
        ]
        .map(|axis| axis / PUSH);
        let length = stick[0].hypot(stick[1]);
        Some(if length > 1.0 {
            stick.map(|axis| axis / length)
        } else {
            stick
        })
    }

    fn point(&mut self, gesturing: Gesturing, teleport: bool, seconds: f32, sticks: &mut Sticks) {
        let hand = gesturing.hand;
        let seconds = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            DECIDE
        };
        let ray = (hand.from, hand.turn);
        self.pointing = match self.pointing {
            _ if !teleport => {
                if hand.pinched {
                    Pointing::Spent
                } else {
                    Pointing::Not
                }
            }
            Pointing::Not if hand.pinched && !gesturing.on_panel => Pointing::Held(ray),
            Pointing::Not if hand.pinched => Pointing::Spent,
            Pointing::Not => Pointing::Not,
            Pointing::Held(_) if hand.pinched => Pointing::Held(ray),
            // The ray as it was while still pinched: opening the hand
            // moves it.
            Pointing::Held(held) => Pointing::Deciding(0.0, held),
            Pointing::Deciding(..) if gesturing.flat => {
                sticks.cancel = true;
                Pointing::Spent
            }
            // Pinched again before it went: still pointing.
            Pointing::Deciding(..) if hand.pinched => Pointing::Held(ray),
            Pointing::Deciding(clock, held) => {
                let clock = clock + seconds;
                if clock >= DECIDE {
                    // Let go: the stick back to the middle moves them.
                    Pointing::Not
                } else {
                    Pointing::Deciding(clock, held)
                }
            }
            Pointing::Spent if hand.pinched => Pointing::Spent,
            Pointing::Spent => Pointing::Not,
        };
        let (pushed, pointer) = match self.pointing {
            Pointing::Held(held) | Pointing::Deciding(_, held) => (true, Some(held)),
            Pointing::Not | Pointing::Spent => (false, None),
        };
        sticks.moving = Some(if pushed { [0.0, 1.0] } else { [0.0, 0.0] });
        sticks.pointer = pointer;
    }

    fn swipe(&mut self, gesturing: Gesturing, snap: bool, head: Quat) -> f32 {
        let hand = gesturing.hand;
        if !hand.pinched {
            self.swiped_from = None;
            return 0.0;
        }
        let at = self.swiped_from.get_or_insert_with(|| {
            // A pinch the panel has, or one while snapping is off (the
            // game menu is open), never swipes.
            (!gesturing.on_panel && snap).then_some(hand.from)
        });
        let Some(from) = at else {
            return 0.0;
        };
        // Across the gaze, level.
        let right = head * Vec3::X;
        let right = Vec3::new(right.x, 0.0, right.z).normalize_or_zero();
        let across = (hand.from - *from).dot(right);
        if across.abs() < SWIPE {
            return 0.0;
        }
        *at = Some(hand.from);
        across.signum()
    }
}

/// Whether a hand's four fingers are straight, by its joints
/// (`XR_EXT_hand_tracking`'s order): each finger's tip at least
/// [`STRAIGHT`] of its length from its knuckle. `tracked` has a bit for
/// each joint seen; a finger not seen isn't straight.
pub(crate) fn flat(positions: &[Vec3; 26], tracked: u32) -> bool {
    // Each finger's knuckle (proximal), its next two joints, and its tip.
    const FINGERS: [[usize; 4]; 4] = [
        [7, 8, 9, 10],
        [12, 13, 14, 15],
        [17, 18, 19, 20],
        [22, 23, 24, 25],
    ];
    FINGERS.iter().all(|finger| {
        if finger.iter().any(|&joint| tracked & (1 << joint) == 0) {
            return false;
        }
        let [knuckle, middle, last, tip] = finger.map(|joint| positions[joint]);
        let length = knuckle.distance(middle) + middle.distance(last) + last.distance(tip);
        length > 0.0 && knuckle.distance(tip) >= STRAIGHT * length
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const TELEPORT: Option<(MoveMode, TurnMode)> = Some((MoveMode::Teleport, TurnMode::Snap));
    const SMOOTH: Option<(MoveMode, TurnMode)> = Some((MoveMode::Smooth, TurnMode::Smooth));

    fn hand(from: Vec3, pinched: bool) -> Gesturing {
        Gesturing {
            hand: BareHand {
                from,
                turn: Quat::IDENTITY,
                pinch: if pinched { 1.0 } else { 0.0 },
                pinched,
                runtime_ray: false,
            },
            on_panel: false,
            flat: false,
        }
    }

    const FRAME: f32 = 1.0 / 90.0;

    /// Steps the move hand alone, for teleports.
    fn teleport(moves: &mut BareMoves, gesturing: Gesturing) -> Sticks {
        moves.step(Some(gesturing), None, TELEPORT, Quat::IDENTITY, FRAME)
    }

    #[test]
    fn a_pinch_off_the_panel_points_a_teleport_and_letting_go_moves_there() {
        let mut moves = BareMoves::default();
        let at = Vec3::new(0.2, 1.2, -0.3);
        assert_eq!(
            teleport(&mut moves, hand(at, false)).moving,
            Some([0.0, 0.0])
        );
        let pointed = teleport(&mut moves, hand(at, true));
        assert_eq!(pointed.moving, Some([0.0, 1.0]));
        assert_eq!(pointed.pointer, Some((at, Quat::IDENTITY)));
        // Let go: the arc holds still while it waits for a flat hand...
        let moved = Vec3::new(0.3, 1.1, -0.3);
        let mut frames = 0;
        loop {
            let sticks = teleport(&mut moves, hand(moved, false));
            assert!(!sticks.cancel);
            if sticks.moving == Some([0.0, 0.0]) {
                break;
            }
            assert_eq!(sticks.pointer, Some((at, Quat::IDENTITY)), "held still");
            frames += 1;
        }
        // ...and then the stick goes back to the middle: they go.
        assert_eq!(frames, (DECIDE / FRAME).ceil() as usize);
    }

    #[test]
    fn opening_the_hand_flat_as_it_lets_go_drops_the_teleport() {
        let mut moves = BareMoves::default();
        teleport(&mut moves, hand(Vec3::ZERO, true));
        teleport(&mut moves, hand(Vec3::ZERO, false));
        let flat = Gesturing {
            flat: true,
            ..hand(Vec3::ZERO, false)
        };
        let sticks = teleport(&mut moves, flat);
        assert!(sticks.cancel);
        assert_eq!(sticks.moving, Some([0.0, 0.0]));
        // And nothing more until the next pinch.
        assert!(!teleport(&mut moves, flat).cancel);
        assert_eq!(
            teleport(&mut moves, hand(Vec3::ZERO, true)).moving,
            Some([0.0, 1.0])
        );
    }

    #[test]
    fn a_pinch_on_the_panel_is_the_panels_not_a_teleport() {
        let mut moves = BareMoves::default();
        let on_panel = Gesturing {
            on_panel: true,
            ..hand(Vec3::ZERO, true)
        };
        assert_eq!(teleport(&mut moves, on_panel).moving, Some([0.0, 0.0]));
        // Dragged off the panel, still pinched: still the panel's.
        assert_eq!(
            teleport(&mut moves, hand(Vec3::ZERO, true)).moving,
            Some([0.0, 0.0])
        );
        teleport(&mut moves, hand(Vec3::ZERO, false));
        assert_eq!(
            teleport(&mut moves, hand(Vec3::ZERO, true)).moving,
            Some([0.0, 1.0])
        );
    }

    #[test]
    fn with_smooth_movement_a_pinch_points_no_teleport() {
        let mut moves = BareMoves::default();
        let sticks = moves.step(
            Some(hand(Vec3::ZERO, true)),
            None,
            SMOOTH,
            Quat::IDENTITY,
            FRAME,
        );
        // Where it pinched is the stick's middle.
        assert_eq!(sticks.moving, Some([0.0, 0.0]));
        assert_eq!(sticks.pointer, None);
    }

    #[test]
    fn a_pinched_swipe_snaps_a_turn_each_way_and_again_as_it_goes_on() {
        let mut moves = BareMoves::default();
        let mut turn = |x: f32, pinched: bool| {
            moves
                .step(
                    None,
                    Some(hand(Vec3::new(x, 1.2, -0.3), pinched)),
                    TELEPORT,
                    Quat::IDENTITY,
                    FRAME,
                )
                .turning
        };
        assert_eq!(turn(0.0, true), Some(0.0));
        assert_eq!(turn(SWIPE * 0.9, true), Some(0.0), "not far enough");
        assert_eq!(turn(SWIPE * 1.1, true), Some(1.0), "right");
        assert_eq!(turn(SWIPE * 1.2, true), Some(0.0), "once");
        assert_eq!(turn(SWIPE * 2.2, true), Some(1.0), "and again");
        // Back a little isn't a swipe the other way.
        assert_eq!(turn(SWIPE * 1.5, true), Some(0.0));
        assert_eq!(turn(SWIPE * 1.5, false), Some(0.0));
        assert_eq!(turn(0.0, true), Some(0.0));
        assert_eq!(turn(-SWIPE * 1.1, true), Some(-1.0), "left");
    }

    #[test]
    fn a_swipe_is_across_the_gaze_and_up_or_toward_the_face_isnt() {
        // Looking left (+X is then toward the face): a swipe along the
        // room's X moves toward or away from the eyes, not across.
        let looking_left = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let mut moves = BareMoves::default();
        let mut turn = |at: Vec3| {
            moves
                .step(None, Some(hand(at, true)), TELEPORT, looking_left, FRAME)
                .turning
        };
        turn(Vec3::ZERO);
        assert_eq!(turn(Vec3::X * 0.2), Some(0.0));
        assert_eq!(turn(Vec3::X * 0.2 + Vec3::Y * 0.2), Some(0.0));
        // Across this gaze is along -Z (the wearer's right).
        assert_eq!(turn(Vec3::X * 0.2 - Vec3::Z * 0.1), Some(1.0));
    }

    #[test]
    fn a_turn_pinch_on_the_panel_or_with_the_menu_open_never_snaps() {
        let mut moves = BareMoves::default();
        let on_panel = Gesturing {
            on_panel: true,
            ..hand(Vec3::ZERO, true)
        };
        moves.step(None, Some(on_panel), TELEPORT, Quat::IDENTITY, FRAME);
        let swiped = moves.step(
            None,
            Some(hand(Vec3::X * 0.2, true)),
            TELEPORT,
            Quat::IDENTITY,
            FRAME,
        );
        assert_eq!(swiped.turning, Some(0.0));
        let mut menu_open = BareMoves::default();
        for at in [Vec3::ZERO, Vec3::X * 0.2] {
            let sticks = menu_open.step(
                Some(hand(at, true)),
                Some(hand(at, true)),
                None,
                Quat::IDENTITY,
                FRAME,
            );
            assert_eq!(sticks.turning, Some(0.0));
            assert_eq!(sticks.moving, Some([0.0, 0.0]));
        }
    }

    #[test]
    fn a_pinch_pushed_walks_like_a_stick_by_the_gaze() {
        // Looking left: forward is -X, the wearer's right is -Z.
        let looking_left = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let mut moves = BareMoves::default();
        let mut walk = |at: Vec3, pinched: bool| {
            moves
                .step(Some(hand(at, pinched)), None, SMOOTH, looking_left, FRAME)
                .moving
                .unwrap()
        };
        let start = Vec3::new(0.3, 1.1, -0.2);
        assert_eq!(walk(start, true), [0.0, 0.0]);
        // Half way forward, and up doesn't count.
        let [x, y] = walk(start + Vec3::new(-PUSH / 2.0, 0.1, 0.0), true);
        assert!(x.abs() < 1e-5 && (y - 0.5).abs() < 1e-5, "{x} {y}");
        // Right, past the full push: no longer than hard over.
        let [x, y] = walk(start + Vec3::new(0.0, 0.0, -PUSH * 3.0), true);
        assert!((x - 1.0).abs() < 1e-5 && y.abs() < 1e-5, "{x} {y}");
        let [x, y] = walk(start + Vec3::new(-PUSH, 0.0, -PUSH), true);
        assert!((x.hypot(y) - 1.0).abs() < 1e-5 && (x - y).abs() < 1e-5);
        // Let go: the stick is at rest, and the next pinch is a new middle.
        assert_eq!(walk(start + Vec3::new(-PUSH, 0.0, 0.0), false), [0.0, 0.0]);
        assert_eq!(walk(start + Vec3::new(-PUSH, 0.0, 0.0), true), [0.0, 0.0]);
    }

    #[test]
    fn with_smooth_turning_a_pinch_moved_sideways_turns_like_a_stick() {
        let mut moves = BareMoves::default();
        let mut turn = |x: f32, pinched: bool| {
            moves
                .step(
                    None,
                    Some(hand(Vec3::new(x, 1.2, -0.3), pinched)),
                    SMOOTH,
                    Quat::IDENTITY,
                    FRAME,
                )
                .turning
                .unwrap()
        };
        assert_eq!(turn(0.1, true), 0.0);
        assert!((turn(0.1 - PUSH * 0.4, true) + 0.4).abs() < 1e-5, "left");
        assert!(
            (turn(0.1 + PUSH * 2.0, true) - 1.0).abs() < 1e-5,
            "hard right"
        );
        assert_eq!(turn(0.1 + PUSH, false), 0.0);
        // A pinch on the panel turns nobody.
        let mut moves = BareMoves::default();
        let on_panel = Gesturing {
            on_panel: true,
            ..hand(Vec3::ZERO, true)
        };
        moves.step(None, Some(on_panel), SMOOTH, Quat::IDENTITY, FRAME);
        let turned = moves.step(
            None,
            Some(hand(Vec3::X * 0.2, true)),
            SMOOTH,
            Quat::IDENTITY,
            FRAME,
        );
        assert_eq!(turned.turning, Some(0.0));
    }

    #[test]
    fn a_hand_with_four_straight_fingers_is_flat_and_a_curled_one_isnt() {
        let mut positions = [Vec3::ZERO; 26];
        for (finger, first) in [7, 12, 17, 22].into_iter().enumerate() {
            for joint in 0..4 {
                positions[first + joint] =
                    Vec3::new(finger as f32 * 0.02, 0.0, -0.03 * joint as f32);
            }
        }
        let all = (1 << 26) - 1;
        assert!(flat(&positions, all));
        // The little finger curled back toward the palm.
        positions[24] = Vec3::new(0.06, -0.02, -0.04);
        positions[25] = Vec3::new(0.06, -0.02, -0.01);
        assert!(!flat(&positions, all));
        positions[24] = Vec3::new(0.06, 0.0, -0.06);
        positions[25] = Vec3::new(0.06, 0.0, -0.09);
        assert!(flat(&positions, all));
        // Not seen: not flat.
        assert!(!flat(&positions, all & !(1 << 10)));
    }
}
