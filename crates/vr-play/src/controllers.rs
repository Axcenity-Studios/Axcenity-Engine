//! A headset's controllers as the game's gamepad (VR play, VR4).
//!
//! The two controllers together are one gamepad to the game, laid out as
//! a gamepad is: the left hand's stick is `Thumbstick1` and the right's
//! `Thumbstick2`, the right hand's buttons are A and B and the left's X
//! and Y, the triggers are `ButtonR2` and `ButtonL2`, the grips
//! `ButtonR1` and `ButtonL1`, a stick's click `ButtonL3` or `ButtonR3`,
//! and the menu button `ButtonStart`. So whatever the input map binds to
//! a gamepad (Move, Jump, Interact, a game's own actions, a player's
//! rebinds) works from the controllers with nothing changed, and scripts
//! hear the same `InputBegan` a gamepad sends.

use std::collections::BTreeSet;

use axcenity_core::KeyCode;
use axcenity_core::input::{InputEvent, InputKind};

/// The gamepad number the headset's controllers are, well above any
/// plugged-in gamepad's.
pub(crate) const PAD: u8 = 200;

/// A trigger or grip counts as pressed from here up...
pub(crate) const PRESSED: f32 = 0.6;
/// ...and as let go from here down, so one held at the edge doesn't
/// flutter.
pub(crate) const RELEASED: f32 = 0.4;

/// A stick that moved less than this hasn't moved.
const STICK_STEP: f32 = 0.004;

/// Controller button bits, as `axcenity_xr::frame::buttons` has them.
pub(crate) mod bits {
    pub(crate) const PRIMARY: u32 = 1;
    pub(crate) const SECONDARY: u32 = 1 << 1;
    pub(crate) const STICK: u32 = 1 << 2;
    pub(crate) const MENU: u32 = 1 << 3;
}

/// What one controller holds this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Held {
    /// Right and up positive, -1 to 1.
    pub stick: [f32; 2],
    /// 0 to 1.
    pub trigger: f32,
    /// 0 to 1.
    pub squeeze: f32,
    /// [`bits`].
    pub buttons: u32,
}

/// The gamepad buttons of one hand (0 left, 1 right): its stick, the
/// stick's click, the trigger, the grip, and the primary, secondary and
/// menu buttons.
struct Keys {
    stick: KeyCode,
    click: KeyCode,
    trigger: KeyCode,
    squeeze: KeyCode,
    primary: KeyCode,
    secondary: KeyCode,
    menu: KeyCode,
}

const KEYS: [Keys; 2] = [
    Keys {
        stick: KeyCode::Thumbstick1,
        click: KeyCode::ButtonL3,
        trigger: KeyCode::ButtonL2,
        squeeze: KeyCode::ButtonL1,
        primary: KeyCode::ButtonX,
        secondary: KeyCode::ButtonY,
        menu: KeyCode::ButtonStart,
    },
    Keys {
        stick: KeyCode::Thumbstick2,
        click: KeyCode::ButtonR3,
        trigger: KeyCode::ButtonR2,
        squeeze: KeyCode::ButtonR1,
        primary: KeyCode::ButtonA,
        secondary: KeyCode::ButtonB,
        menu: KeyCode::ButtonSelect,
    },
];

/// The controllers' gamepad: what it held at the last frame, to tell the
/// game only what changed.
#[derive(Debug, Default)]
pub(crate) struct Pad {
    connected: bool,
    sticks: [[f32; 2]; 2],
    pressed: BTreeSet<KeyCode>,
}

impl Pad {
    /// What changed since the last frame, as a gamepad's events:
    /// `controllers` are the left and right hands', `None` for a hand
    /// that holds none (its buttons are let go and its stick centred).
    /// The gamepad connects when the first controller shows up and
    /// disconnects when both are gone. `swapped` is a left-handed
    /// wearer's choice (VR5): the sticks change hands, so the right
    /// hand's is `Thumbstick1`, the one that moves, and its click
    /// `ButtonL3`; the buttons, triggers and grips stay where they are.
    pub(crate) fn events(
        &mut self,
        controllers: [Option<Held>; 2],
        swapped: bool,
    ) -> Vec<InputEvent> {
        let mut events = Vec::new();
        let any = controllers.iter().any(Option::is_some);
        if any && !self.connected {
            self.connected = true;
            events.push(InputEvent::new(InputKind::PadConnected(PAD)));
        }
        if !self.connected {
            return events;
        }
        let mut pressed = BTreeSet::new();
        for (hand, keys) in KEYS.iter().enumerate() {
            let held = controllers[hand].unwrap_or_default();
            // Which of the gamepad's two sticks this hand's is.
            let side = if swapped { 1 - hand } else { hand };
            let stick = held.stick.map(|axis| {
                if axis.is_finite() {
                    axis.clamp(-1.0, 1.0)
                } else {
                    0.0
                }
            });
            let was = self.sticks[side];
            let moved = (stick[0] - was[0]).abs().max((stick[1] - was[1]).abs());
            // Back to the middle is always told, however small the step.
            if moved >= STICK_STEP || (stick == [0.0, 0.0] && was != [0.0, 0.0]) {
                self.sticks[side] = stick;
                events.push(InputEvent::new(InputKind::PadStick {
                    pad: PAD,
                    stick: KEYS[side].stick,
                    position: stick,
                }));
            }
            let mut pulled = |value: f32, key: KeyCode| {
                let limit = if self.pressed.contains(&key) {
                    RELEASED
                } else {
                    PRESSED
                };
                if value > limit {
                    pressed.insert(key);
                }
            };
            pulled(held.trigger, keys.trigger);
            pulled(held.squeeze, keys.squeeze);
            for (bit, key) in [
                (bits::PRIMARY, keys.primary),
                (bits::SECONDARY, keys.secondary),
                (bits::STICK, KEYS[side].click),
                (bits::MENU, keys.menu),
            ] {
                if held.buttons & bit != 0 {
                    pressed.insert(key);
                }
            }
        }
        for &key in self.pressed.difference(&pressed) {
            events.push(InputEvent::new(InputKind::PadButton {
                pad: PAD,
                key,
                pressed: false,
            }));
        }
        for &key in pressed.difference(&self.pressed) {
            events.push(InputEvent::new(InputKind::PadButton {
                pad: PAD,
                key,
                pressed: true,
            }));
        }
        self.pressed = pressed;
        if !any {
            self.connected = false;
            self.sticks = [[0.0; 2]; 2];
            events.push(InputEvent::new(InputKind::PadDisconnected(PAD)));
        }
        events
    }
}

/// The bare hands (`bare`, left then right) as the gamepad: a controller
/// with nothing held, so a pinch isn't a trigger pull (the built-in
/// pointing and moving have it), and the palm's menu button (`menu`, this
/// frame) as the menu button.
pub(crate) fn bare_as_pad(controllers: &mut [Option<Held>; 2], bare: [bool; 2], menu: bool) {
    for (controller, bare) in controllers.iter_mut().zip(bare) {
        if bare {
            *controller = Some(Held {
                buttons: if menu { bits::MENU } else { 0 },
                ..Held::default()
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use axcenity_core::input::{InputMap, InputState};

    use super::*;

    /// The game's held input after `pad` hears `controllers`.
    fn after(pad: &mut Pad, state: &mut InputState, controllers: [Option<Held>; 2]) -> usize {
        let events = pad.events(controllers, false);
        for event in &events {
            state.follow(event);
        }
        events.len()
    }

    #[test]
    fn the_default_actions_work_from_the_controllers() {
        let map = InputMap::default();
        let mut pad = Pad::default();
        let mut state = InputState::default();
        let left = Held {
            stick: [0.0, 1.0],
            buttons: bits::PRIMARY | bits::STICK,
            ..Held::default()
        };
        let right = Held {
            stick: [-0.8, 0.0],
            trigger: 1.0,
            buttons: bits::PRIMARY,
            ..Held::default()
        };
        after(&mut pad, &mut state, [Some(left), Some(right)]);
        // The left stick walks and its click runs; X interacts; the
        // right stick looks, A jumps and the right trigger is Primary.
        assert_eq!(map.axis("Move", &state), [0.0, 1.0]);
        let look = map.axis("Look", &state);
        assert!(look[0] < -0.7 && look[1] == 0.0, "{look:?}");
        for action in ["Jump", "Run", "Interact", "Primary"] {
            assert!(map.is_pressed(action, &state), "{action}");
        }
        for action in ["Crouch", "Secondary", "Drop", "Menu"] {
            assert!(!map.is_pressed(action, &state), "{action}");
        }
        // The same frame again changes nothing.
        assert_eq!(after(&mut pad, &mut state, [Some(left), Some(right)]), 0);
        // Everything let go.
        after(
            &mut pad,
            &mut state,
            [Some(Held::default()), Some(Held::default())],
        );
        assert_eq!(map.axis("Move", &state), [0.0, 0.0]);
        for action in ["Jump", "Run", "Interact", "Primary"] {
            assert!(!map.is_pressed(action, &state), "{action}");
        }
    }

    #[test]
    fn the_left_hand_has_x_y_menu_and_the_left_trigger_and_grip() {
        let map = InputMap::default();
        let mut pad = Pad::default();
        let mut state = InputState::default();
        let left = Held {
            trigger: 0.9,
            squeeze: 0.9,
            buttons: bits::SECONDARY | bits::MENU,
            ..Held::default()
        };
        after(&mut pad, &mut state, [Some(left), None]);
        for action in ["Secondary", "Drop", "Menu"] {
            assert!(map.is_pressed(action, &state), "{action}");
        }
        let held = &state.pad(PAD).unwrap().buttons;
        assert!(held.contains(&KeyCode::ButtonL1) && held.contains(&KeyCode::ButtonL2));
        // The right hand's grip and B.
        let right = Held {
            squeeze: 1.0,
            buttons: bits::SECONDARY,
            ..Held::default()
        };
        after(&mut pad, &mut state, [None, Some(right)]);
        assert!(map.is_pressed("Crouch", &state));
        assert!(!map.is_pressed("Menu", &state), "the left hand let go");
        assert!(state.pad(PAD).unwrap().buttons.contains(&KeyCode::ButtonR1));
    }

    #[test]
    fn a_trigger_held_at_the_edge_doesnt_flutter() {
        let mut pad = Pad::default();
        let mut state = InputState::default();
        let pulled = |trigger: f32| {
            [
                None,
                Some(Held {
                    trigger,
                    ..Held::default()
                }),
            ]
        };
        let held =
            |state: &InputState| state.pad(PAD).unwrap().buttons.contains(&KeyCode::ButtonR2);
        after(&mut pad, &mut state, pulled(0.55));
        assert!(!held(&state), "not pulled far enough yet");
        after(&mut pad, &mut state, pulled(0.65));
        assert!(held(&state));
        for trigger in [0.55, 0.62, 0.45, 0.58] {
            assert_eq!(after(&mut pad, &mut state, pulled(trigger)), 0, "{trigger}");
            assert!(held(&state));
        }
        after(&mut pad, &mut state, pulled(0.35));
        assert!(!held(&state));
    }

    #[test]
    fn controllers_put_down_let_go_of_everything_and_the_gamepad_goes() {
        let mut pad = Pad::default();
        let mut state = InputState::default();
        // No controllers yet: no gamepad, nothing said.
        assert_eq!(after(&mut pad, &mut state, [None, None]), 0);
        assert!(state.pad(PAD).is_none());
        let walking = Held {
            stick: [1.0, 0.0],
            buttons: bits::PRIMARY,
            ..Held::default()
        };
        after(&mut pad, &mut state, [Some(walking), None]);
        assert!(state.pad(PAD).is_some());
        assert_eq!(state.stick(KeyCode::Thumbstick1), [1.0, 0.0]);
        // The headset's menu opens (or the controller sleeps): the stick
        // centres, the button is let go, the gamepad disconnects.
        let events = pad.events([None, None], false);
        assert!(events.iter().any(|event| matches!(
            event.kind,
            InputKind::PadButton {
                key: KeyCode::ButtonX,
                pressed: false,
                ..
            }
        )));
        assert!(matches!(
            events.last().unwrap().kind,
            InputKind::PadDisconnected(PAD)
        ));
        for event in &events {
            state.follow(event);
        }
        assert!(state.pad(PAD).is_none());
        assert_eq!(state.stick(KeyCode::Thumbstick1), [0.0, 0.0]);
        // And comes back with them.
        after(&mut pad, &mut state, [Some(Held::default()), None]);
        assert!(state.pad(PAD).is_some());
    }

    #[test]
    fn a_stick_tells_real_movement_and_always_its_way_back_to_the_middle() {
        let mut pad = Pad::default();
        let mut state = InputState::default();
        let at = |x: f32| {
            [
                Some(Held {
                    stick: [x, 0.0],
                    ..Held::default()
                }),
                None,
            ]
        };
        after(&mut pad, &mut state, at(0.5));
        assert_eq!(after(&mut pad, &mut state, at(0.501)), 0, "noise");
        assert_eq!(after(&mut pad, &mut state, at(0.6)), 1);
        after(&mut pad, &mut state, at(0.002));
        assert_eq!(after(&mut pad, &mut state, at(0.0)), 1);
        assert_eq!(state.pad(PAD).unwrap().sticks[0], [0.0, 0.0]);
        // A stick that reports nonsense is centred.
        after(&mut pad, &mut state, at(f32::NAN));
        assert_eq!(state.pad(PAD).unwrap().sticks[0], [0.0, 0.0]);
    }
    #[test]
    fn a_left_handed_wearers_sticks_change_hands_and_their_buttons_dont() {
        let map = InputMap::default();
        let mut pad = Pad::default();
        let mut state = InputState::default();
        let left = Held {
            stick: [1.0, 0.0],
            buttons: bits::PRIMARY,
            ..Held::default()
        };
        let right = Held {
            stick: [0.0, 1.0],
            buttons: bits::PRIMARY | bits::STICK,
            ..Held::default()
        };
        for event in pad.events([Some(left), Some(right)], true) {
            state.follow(&event);
        }
        // The right stick walks and its click runs; the left looks.
        assert_eq!(map.axis("Move", &state), [0.0, 1.0]);
        let look = map.axis("Look", &state);
        assert!(look[0] > 0.5 && look[1] == 0.0, "{look:?}");
        // A is still the right hand's, X the left's.
        for action in ["Run", "Jump", "Interact"] {
            assert!(map.is_pressed(action, &state), "{action}");
        }
        // Swapping back while they're held hands each stick's place over.
        for event in pad.events([Some(left), Some(right)], false) {
            state.follow(&event);
        }
        assert_eq!(map.axis("Move", &state), [1.0, 0.0]);
        assert!(!map.is_pressed("Run", &state));
    }

    #[test]
    fn a_bare_hands_pinch_isnt_a_trigger_and_its_palm_button_is_the_menu_button() {
        let mut pad = Pad::default();
        let mut state = InputState::default();
        let map = InputMap::default();
        // The simple layout a runtime gives a bare hand pulls its trigger
        // as the hand pinches: as a bare hand, nothing is pulled.
        let pinching = Held {
            trigger: 1.0,
            ..Held::default()
        };
        let mut controllers = [Some(pinching), Some(pinching)];
        bare_as_pad(&mut controllers, [true, true], false);
        after(&mut pad, &mut state, controllers);
        let held = &state.pad(PAD).unwrap().buttons;
        assert!(!held.contains(&KeyCode::ButtonR2) && !held.contains(&KeyCode::ButtonL2));
        // The palm's button: the menu, pressed for that frame...
        let mut controllers = [None, None];
        bare_as_pad(&mut controllers, [true, true], true);
        after(&mut pad, &mut state, controllers);
        assert!(map.is_pressed("Menu", &state));
        // ...and let go the next.
        let mut controllers = [None, None];
        bare_as_pad(&mut controllers, [true, true], false);
        after(&mut pad, &mut state, controllers);
        assert!(!map.is_pressed("Menu", &state));
        // A hand holding a controller keeps what it holds.
        let mut controllers = [Some(pinching), None];
        bare_as_pad(&mut controllers, [false, true], false);
        assert_eq!(controllers[0], Some(pinching));
    }
}
