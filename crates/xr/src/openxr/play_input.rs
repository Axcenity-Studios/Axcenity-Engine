//! The controllers of a play session (VR play, VR4): each hand's poses,
//! stick, trigger, squeeze and buttons, read once a frame, and a pulse of
//! its haptics.
//!
//! One OpenXR action set, bound for every controller layout this knows
//! (a runtime picks the one that matches what the wearer holds). With
//! `XR_EXT_hand_interaction`, a bare tracked hand is one of them too: the
//! runtime's own aim pose for it, and its pinch as the trigger. Each hand
//! read says which it is ([`Holding`]), since a runtime may also stand a
//! bare hand in as the plain `khr/simple_controller` (WiVRn did, 2026-12). The
//! actions are the controllers' own inputs, not the game's: the player
//! turns them into the gamepad input its input map already binds, so a
//! game's actions can be rebound while it runs, which an OpenXR action
//! set can't be once a session has it.

use ::openxr as oxr;

use super::{ConnectError, failed, pose, valid};
use crate::frame::{HandSide, Pose, buttons};

/// One controller for a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayController {
    /// OpenXR's grip pose in the room (in the closed hand), where it will
    /// be when the frame is shown. `None` while it isn't tracked.
    pub grip: Option<Pose>,
    /// Its aim pose in the room (pointing forward).
    pub aim: Option<Pose>,
    /// The thumbstick (or a wand's trackpad), right and up positive, -1
    /// to 1.
    pub stick: [f32; 2],
    /// 0 (released) to 1 (pulled).
    pub trigger: f32,
    /// 0 to 1.
    pub squeeze: f32,
    /// Pressed buttons, one bit each ([`crate::frame::buttons`]).
    pub buttons: u32,
    /// What the hand holds, as the runtime's layout for it says.
    pub holding: Holding,
}

/// What a hand's input comes from: the layout its runtime picked for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Holding {
    /// A controller with a layout of its own (Touch, Index, a wand...).
    #[default]
    Controller,
    /// The bare hand, by `XR_EXT_hand_interaction`: the aim pose is the
    /// runtime's ray from the hand, the trigger its pinch, the squeeze
    /// its grasp.
    Hand,
    /// The plain `khr/simple_controller` layout, which a runtime may give
    /// a bare tracked hand too: a hand only if hand tracking sees it
    /// there.
    Simple,
}

/// What a controller layout calls one of the inputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Input {
    Grip,
    Aim,
    Stick,
    Trigger,
    Squeeze,
    Button(u32),
    Haptic,
}

struct Layout {
    profile: &'static str,
    /// The path under `/user/hand/<hand>/`, and `Some(hand)` when only
    /// one hand has it.
    inputs: Vec<(&'static str, Input, Option<HandSide>)>,
    /// Needs `XR_META_touch_controller_plus` (Quest 3's controllers).
    touch_plus: bool,
    /// The bare hand's layout, which needs `XR_EXT_hand_interaction` and
    /// has no haptics (a hand has nothing to buzz).
    hand: bool,
}

/// The bare hand's layout (`XR_EXT_hand_interaction`).
const HAND_PROFILE: &str = "/interaction_profiles/ext/hand_interaction_ext";
/// The plain layout every runtime has.
const SIMPLE_PROFILE: &str = "/interaction_profiles/khr/simple_controller";

/// The controller layouts suggested to the runtime.
fn layouts() -> Vec<Layout> {
    use HandSide::{Left, Right};
    let common = |inputs: &[(&'static str, Input, Option<HandSide>)]| {
        let mut all = vec![
            ("input/grip/pose", Input::Grip, None),
            ("input/aim/pose", Input::Aim, None),
            ("output/haptic", Input::Haptic, None),
        ];
        all.extend_from_slice(inputs);
        all
    };
    let primary = Input::Button(buttons::PRIMARY);
    let secondary = Input::Button(buttons::SECONDARY);
    let click = Input::Button(buttons::THUMBSTICK);
    let menu = Input::Button(buttons::MENU);
    // Quest's Touch controllers: A and B on the right, X and Y and the
    // menu button on the left.
    let touch = common(&[
        ("input/thumbstick", Input::Stick, None),
        ("input/thumbstick/click", click, None),
        ("input/trigger/value", Input::Trigger, None),
        ("input/squeeze/value", Input::Squeeze, None),
        ("input/x/click", primary, Some(Left)),
        ("input/y/click", secondary, Some(Left)),
        ("input/menu/click", menu, Some(Left)),
        ("input/a/click", primary, Some(Right)),
        ("input/b/click", secondary, Some(Right)),
    ]);
    vec![
        Layout {
            profile: "/interaction_profiles/meta/touch_controller_plus",
            inputs: touch.clone(),
            touch_plus: true,
            hand: false,
        },
        Layout {
            profile: "/interaction_profiles/oculus/touch_controller",
            inputs: touch,
            touch_plus: false,
            hand: false,
        },
        Layout {
            profile: "/interaction_profiles/valve/index_controller",
            inputs: common(&[
                ("input/thumbstick", Input::Stick, None),
                ("input/thumbstick/click", click, None),
                ("input/trigger/value", Input::Trigger, None),
                ("input/squeeze/value", Input::Squeeze, None),
                ("input/a/click", primary, None),
                ("input/b/click", secondary, None),
            ]),
            touch_plus: false,
            hand: false,
        },
        // A Vive wand's trackpad is its stick.
        Layout {
            profile: "/interaction_profiles/htc/vive_controller",
            inputs: common(&[
                ("input/trackpad", Input::Stick, None),
                ("input/trackpad/click", click, None),
                ("input/trigger/value", Input::Trigger, None),
                ("input/squeeze/click", Input::Squeeze, None),
                ("input/menu/click", menu, None),
            ]),
            touch_plus: false,
            hand: false,
        },
        Layout {
            profile: "/interaction_profiles/microsoft/motion_controller",
            inputs: common(&[
                ("input/thumbstick", Input::Stick, None),
                ("input/thumbstick/click", click, None),
                ("input/trigger/value", Input::Trigger, None),
                ("input/squeeze/click", Input::Squeeze, None),
                ("input/menu/click", menu, None),
            ]),
            touch_plus: false,
            hand: false,
        },
        // The plain layout every runtime has.
        Layout {
            profile: SIMPLE_PROFILE,
            inputs: common(&[
                ("input/select/click", Input::Trigger, None),
                ("input/menu/click", menu, None),
            ]),
            touch_plus: false,
            hand: false,
        },
        // A bare hand: its ray, the pinch and the grasp.
        Layout {
            profile: HAND_PROFILE,
            inputs: vec![
                ("input/grip/pose", Input::Grip, None),
                ("input/aim/pose", Input::Aim, None),
                ("input/pinch_ext/value", Input::Trigger, None),
                ("input/grasp_ext/value", Input::Squeeze, None),
            ],
            touch_plus: false,
            hand: true,
        },
    ]
}

const HANDS: [&str; 2] = ["/user/hand/left", "/user/hand/right"];

/// The buttons read, in the order of [`PlayInput::buttons`].
const BUTTONS: [(&str, &str, u32); 4] = [
    ("primary", "Primary button (A, X)", buttons::PRIMARY),
    ("secondary", "Secondary button (B, Y)", buttons::SECONDARY),
    ("stick_click", "Stick click", buttons::THUMBSTICK),
    ("menu", "Menu button", buttons::MENU),
];

/// The play session's controller actions.
pub(super) struct PlayInput {
    set: oxr::ActionSet,
    hands: [oxr::Path; 2],
    /// The bare hand's layout's path (`None` without the extension), and
    /// the plain layout's, to tell what each hand holds.
    hand_profile: Option<oxr::Path>,
    simple_profile: Option<oxr::Path>,
    /// Each hand's grip and aim spaces.
    spaces: [(oxr::Space, oxr::Space); 2],
    grip: oxr::Action<oxr::Posef>,
    stick: oxr::Action<oxr::Vector2f>,
    trigger: oxr::Action<f32>,
    squeeze: oxr::Action<f32>,
    buttons: Vec<(oxr::Action<bool>, u32)>,
    haptic: oxr::Action<oxr::Haptic>,
}

impl PlayInput {
    /// Makes the actions, suggests each layout's bindings and gives the
    /// set to `session` (which can then take no other). `touch_plus` says
    /// the instance has `XR_META_touch_controller_plus` on, `hand_interaction`
    /// `XR_EXT_hand_interaction`. A layout the
    /// runtime refuses is left out and named in the notes handed back.
    pub(super) fn new(
        instance: &oxr::Instance,
        session: &oxr::Session<oxr::Vulkan>,
        touch_plus: bool,
        hand_interaction: bool,
    ) -> Result<(Self, Vec<String>), ConnectError> {
        let path = |name: &str| instance.string_to_path(name).map_err(failed);
        let hands = [path(HANDS[0])?, path(HANDS[1])?];
        let set = instance
            .create_action_set("axcenity_play", "Axcenity game controllers", 0)
            .map_err(failed)?;
        let grip = set
            .create_action::<oxr::Posef>("grip_pose", "Grip", &hands)
            .map_err(failed)?;
        let aim = set
            .create_action::<oxr::Posef>("aim_pose", "Aim", &hands)
            .map_err(failed)?;
        let stick = set
            .create_action::<oxr::Vector2f>("stick", "Stick", &hands)
            .map_err(failed)?;
        let trigger = set
            .create_action::<f32>("trigger", "Trigger", &hands)
            .map_err(failed)?;
        let squeeze = set
            .create_action::<f32>("squeeze", "Squeeze", &hands)
            .map_err(failed)?;
        let haptic = set
            .create_action::<oxr::Haptic>("haptic", "Haptics", &hands)
            .map_err(failed)?;
        let mut buttons = Vec::new();
        for (name, label, bit) in BUTTONS {
            let action = set
                .create_action::<bool>(name, label, &hands)
                .map_err(failed)?;
            buttons.push((action, bit));
        }

        let mut notes = Vec::new();
        for layout in layouts()
            .iter()
            .filter(|layout| touch_plus || !layout.touch_plus)
            .filter(|layout| hand_interaction || !layout.hand)
        {
            let mut binds = Vec::new();
            let mut bad = None;
            for &(input, kind, only) in &layout.inputs {
                for side in HandSide::BOTH {
                    if only.is_some_and(|only| only != side) {
                        continue;
                    }
                    let name = format!("{}/{input}", HANDS[side.index()]);
                    let p = match instance.string_to_path(&name) {
                        Ok(p) => p,
                        Err(err) => {
                            bad = Some(format!("{name}: {err}"));
                            continue;
                        }
                    };
                    binds.push(match kind {
                        Input::Grip => oxr::Binding::new(&grip, p),
                        Input::Aim => oxr::Binding::new(&aim, p),
                        Input::Stick => oxr::Binding::new(&stick, p),
                        Input::Trigger => oxr::Binding::new(&trigger, p),
                        Input::Squeeze => oxr::Binding::new(&squeeze, p),
                        Input::Haptic => oxr::Binding::new(&haptic, p),
                        Input::Button(bit) => {
                            let Some((action, _)) = buttons.iter().find(|(_, b)| *b == bit) else {
                                continue;
                            };
                            oxr::Binding::new(action, p)
                        }
                    });
                }
            }
            let suggested = match bad {
                Some(why) => Err(why),
                None => instance
                    .string_to_path(layout.profile)
                    .and_then(|profile| {
                        instance.suggest_interaction_profile_bindings(profile, &binds)
                    })
                    .map_err(|err| err.to_string()),
            };
            if let Err(why) = suggested {
                notes.push(format!("{}: {why}", layout.profile));
            }
        }
        session.attach_action_sets(&[&set]).map_err(failed)?;
        let spaces = |hand: oxr::Path| -> Result<(oxr::Space, oxr::Space), ConnectError> {
            Ok((
                grip.create_space(session, hand, oxr::Posef::IDENTITY)
                    .map_err(failed)?,
                aim.create_space(session, hand, oxr::Posef::IDENTITY)
                    .map_err(failed)?,
            ))
        };
        let spaces = [spaces(hands[0])?, spaces(hands[1])?];
        let hand_profile = hand_interaction
            .then(|| instance.string_to_path(HAND_PROFILE).ok())
            .flatten();
        let simple_profile = instance.string_to_path(SIMPLE_PROFILE).ok();
        Ok((
            Self {
                set,
                hands,
                hand_profile,
                simple_profile,
                spaces,
                grip,
                stick,
                trigger,
                squeeze,
                buttons,
                haptic,
            },
            notes,
        ))
    }

    /// Reads the controllers as they are now, with their poses in `stage`
    /// at `time`. A hand that holds none (or whose controller is asleep)
    /// is `None`; so are both while the session hasn't the wearer's
    /// input.
    pub(super) fn read(
        &self,
        session: &oxr::Session<oxr::Vulkan>,
        stage: &oxr::Space,
        time: oxr::Time,
    ) -> [Option<PlayController>; 2] {
        if session
            .sync_actions(&[oxr::ActiveActionSet::new(&self.set)])
            .is_err()
        {
            return [None; 2];
        }
        HandSide::BOTH.map(|side| {
            let hand = self.hands[side.index()];
            if !self.grip.is_active(session, hand).unwrap_or(false) {
                return None;
            }
            let (grip, aim) = &self.spaces[side.index()];
            let located = |space: &oxr::Space| {
                space
                    .locate(stage, time)
                    .ok()
                    .filter(|location| location.location_flags.contains(valid()))
                    .map(|location| pose(&location.pose))
            };
            let value = |action: &oxr::Action<f32>| {
                action
                    .state(session, hand)
                    .map_or(0.0, |state| state.current_state)
                    .clamp(0.0, 1.0)
            };
            let stick = self
                .stick
                .state(session, hand)
                .map_or([0.0, 0.0], |state| {
                    [state.current_state.x, state.current_state.y]
                })
                .map(|axis| {
                    if axis.is_finite() {
                        axis.clamp(-1.0, 1.0)
                    } else {
                        0.0
                    }
                });
            let buttons = self
                .buttons
                .iter()
                .filter(|(action, _)| {
                    action
                        .state(session, hand)
                        .is_ok_and(|state| state.current_state)
                })
                .fold(0, |bits, (_, bit)| bits | bit);
            let profile = session.current_interaction_profile(hand).ok();
            let holding = if profile.is_some() && profile == self.hand_profile {
                Holding::Hand
            } else if profile.is_some() && profile == self.simple_profile {
                Holding::Simple
            } else {
                Holding::Controller
            };
            Some(PlayController {
                grip: located(grip),
                aim: located(aim),
                stick,
                trigger: value(&self.trigger),
                squeeze: value(&self.squeeze),
                buttons,
                holding,
            })
        })
    }

    /// Buzzes `side`'s controller for `seconds` at `strength` (0 to 1).
    /// A controller without haptics, or one that's asleep, does nothing.
    pub(super) fn pulse(
        &self,
        session: &oxr::Session<oxr::Vulkan>,
        side: HandSide,
        seconds: f32,
        strength: f32,
    ) {
        if !seconds.is_finite() || !strength.is_finite() || seconds <= 0.0 || strength <= 0.0 {
            return;
        }
        let nanoseconds = (f64::from(seconds.min(5.0)) * 1e9) as i64;
        let buzz = oxr::HapticVibration::new()
            .duration(oxr::Duration::from_nanos(nanoseconds))
            .frequency(oxr::FREQUENCY_UNSPECIFIED)
            .amplitude(strength.clamp(0.0, 1.0));
        let _ = self
            .haptic
            .apply_feedback(session, self.hands[side.index()], &buzz);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layout_has_both_hands_poses_haptics_and_a_trigger() {
        for layout in layouts() {
            for wanted in [Input::Grip, Input::Aim, Input::Haptic, Input::Trigger] {
                // A bare hand has nothing to buzz.
                if layout.hand && wanted == Input::Haptic {
                    continue;
                }
                assert!(
                    layout
                        .inputs
                        .iter()
                        .any(|&(_, kind, only)| kind == wanted && only.is_none()),
                    "{} lacks {wanted:?} on both hands",
                    layout.profile
                );
            }
        }
    }

    #[test]
    fn a_bare_hands_layout_is_its_ray_its_pinch_as_the_trigger_and_its_grasp() {
        let layouts = layouts();
        let hand = layouts.iter().find(|layout| layout.hand).unwrap();
        assert_eq!(hand.profile, HAND_PROFILE);
        let on = |input: &str| {
            hand.inputs
                .iter()
                .find(|(path, _, _)| *path == input)
                .map(|&(_, kind, _)| kind)
        };
        assert_eq!(on("input/aim/pose"), Some(Input::Aim));
        assert_eq!(on("input/pinch_ext/value"), Some(Input::Trigger));
        assert_eq!(on("input/grasp_ext/value"), Some(Input::Squeeze));
        assert!(
            hand.inputs
                .iter()
                .all(|&(_, kind, _)| kind != Input::Haptic)
        );
        // Only it is a hand's.
        assert_eq!(layouts.iter().filter(|layout| layout.hand).count(), 1);
    }

    #[test]
    fn no_layout_binds_a_path_twice_and_each_button_is_one_this_reads() {
        for layout in layouts() {
            let mut paths: Vec<_> = layout
                .inputs
                .iter()
                .flat_map(|&(input, _, only)| {
                    HandSide::BOTH
                        .into_iter()
                        .filter(move |side| only.is_none_or(|only| only == *side))
                        .map(move |side| format!("{}/{input}", HANDS[side.index()]))
                })
                .collect();
            let count = paths.len();
            paths.sort();
            paths.dedup();
            assert_eq!(paths.len(), count, "{}", layout.profile);
            for &(_, kind, _) in &layout.inputs {
                if let Input::Button(bit) = kind {
                    assert!(BUTTONS.iter().any(|&(_, _, known)| known == bit));
                }
            }
        }
    }

    #[test]
    fn the_touch_controllers_have_a_and_b_on_the_right_and_x_y_and_menu_on_the_left() {
        let layouts = layouts();
        let touch = layouts
            .iter()
            .find(|layout| layout.profile.ends_with("oculus/touch_controller"))
            .unwrap();
        let on = |input: &str| {
            touch
                .inputs
                .iter()
                .find(|(path, _, _)| *path == input)
                .map(|&(_, kind, only)| (kind, only))
        };
        let primary = Input::Button(buttons::PRIMARY);
        assert_eq!(on("input/a/click"), Some((primary, Some(HandSide::Right))));
        assert_eq!(on("input/x/click"), Some((primary, Some(HandSide::Left))));
        assert_eq!(
            on("input/menu/click"),
            Some((Input::Button(buttons::MENU), Some(HandSide::Left)))
        );
        assert_eq!(on("input/thumbstick"), Some((Input::Stick, None)));
    }
}
