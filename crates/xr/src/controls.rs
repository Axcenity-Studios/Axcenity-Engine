//! Working the recorder from inside the headset: controller buttons while
//! holding controllers, and with bare hands a wrist menu pressed by the
//! other hand's index fingertip.
//!
//! Controllers (Meta Touch layout): A records and stops, B calibrates, X
//! saves, Y mirrors, and the left menu button hides or shows the panel.
//! Bare hands: turn a palm toward your face and a menu appears over it;
//! hold the other index fingertip on a button until it fills. The menu and
//! the hold keep two-handed moments (claps, interlaced fingers) from
//! pressing anything by accident.

use crate::frame::{HandJoint, HandSide, Pose, TrackedFrame, buttons};
use crate::hud::{self, MenuView, PALM_FACING};
use crate::{ALL_JOINTS, Hand};

/// Something the wearer asked for from inside the headset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Record, or stop if recording (or counting down).
    RecordOrStop,
    /// Calibrate after a short countdown: stand straight, look ahead.
    Calibrate,
    Save,
    /// Turn mirroring (left-handed as right-handed) on or off.
    Mirror,
    /// Lock or unlock that hand's grip.
    Lock(HandSide),
    /// Hide or show the panel.
    ShowPanel,
}

/// Seconds a palm must face the eyes before its menu shows.
pub const MENU_AFTER: f64 = 0.4;
/// Seconds a fingertip must stay on a button to press it.
pub const PRESS_FOR: f64 = 0.35;
/// A fingertip this close to the menu (metres, either side) is on it.
const TOUCH: f32 = 0.025;
/// After a press, the fingertip must leave the menu this far (metres)
/// before it presses again.
const LEAVE: f32 = 0.04;
/// The palm must turn away below this (cosine) for its menu to go.
const PALM_AWAY: f32 = 0.35;

/// Which buttons each controller command is on: (hand, button bit).
const BUTTONS: [(Command, HandSide, u32); 5] = [
    (Command::RecordOrStop, HandSide::Right, buttons::PRIMARY),
    (Command::Calibrate, HandSide::Right, buttons::SECONDARY),
    (Command::Save, HandSide::Left, buttons::PRIMARY),
    (Command::Mirror, HandSide::Left, buttons::SECONDARY),
    (Command::ShowPanel, HandSide::Left, buttons::MENU),
];

/// Reads commands from frames: button presses and wrist-menu presses.
#[derive(Clone, Debug, Default)]
pub struct Controls {
    /// Buttons held on the last frame, `[left, right]`.
    held: [u32; 2],
    /// Since when each palm has faced the eyes.
    facing_since: [Option<f64>; 2],
    /// The hand the menu shows over.
    menu: Option<HandSide>,
    /// The button under the fingertip, and since when.
    hovering: Option<(usize, f64)>,
    /// Pressed: waiting for the fingertip to leave.
    pressed: bool,
}

/// Where the wrist menu is now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MenuState {
    /// The hand it shows over, if it shows.
    pub side: Option<HandSide>,
    /// The button under the fingertip.
    pub hovered: Option<usize>,
    /// How far that button is to pressing, 0 to 1.
    pub progress: f32,
}

impl MenuState {
    /// The menu's picture's state for `buttons`.
    pub fn view(&self, buttons: Vec<hud::MenuButton>) -> MenuView {
        MenuView {
            buttons,
            hovered: self.hovered,
            progress: self.progress,
        }
    }
}

impl Controls {
    /// Reads `frame` (at `now`, seconds): the commands pressed on it, the
    /// wrist menu's state, given the menu's `items` now.
    pub fn read(
        &mut self,
        frame: &TrackedFrame,
        now: f64,
        items: &[Command],
    ) -> (Vec<Command>, MenuState) {
        let mut commands = Vec::new();
        let held = frame
            .controllers
            .map(|controller| controller.map_or(0, |c| c.buttons));
        for (command, side, bit) in BUTTONS {
            let s = side.index();
            if held[s] & bit != 0 && self.held[s] & bit == 0 {
                commands.push(command);
            }
        }
        self.held = held;
        let menu = self.menu(frame, now, items, &mut commands);
        (commands, menu)
    }

    fn menu(
        &mut self,
        frame: &TrackedFrame,
        now: f64,
        items: &[Command],
        commands: &mut Vec<Command>,
    ) -> MenuState {
        let Some(head) = frame.head else {
            self.close();
            return MenuState::default();
        };
        let seen = |side: HandSide| {
            frame.hands[side.index()].filter(|hand| hand.trusted(ALL_JOINTS))
        };
        for side in HandSide::BOTH {
            let facing = seen(side).map(|hand| hud::palm_toward(&hand, &head));
            let s = side.index();
            self.facing_since[s] = match facing {
                Some(f) if f >= PALM_FACING => Some(self.facing_since[s].unwrap_or(now)),
                Some(f) if f >= PALM_AWAY && self.menu == Some(side) => self.facing_since[s],
                _ => None,
            };
        }
        // Keep the menu where it is while its palm still faces the eyes;
        // else open it over a palm that has faced them long enough.
        let keep = self
            .menu
            .filter(|side| self.facing_since[side.index()].is_some());
        let side = keep.or_else(|| {
            HandSide::BOTH.into_iter().find(|side| {
                self.facing_since[side.index()].is_some_and(|since| now - since >= MENU_AFTER)
            })
        });
        if side != self.menu {
            self.hovering = None;
            self.pressed = false;
        }
        self.menu = side;
        let (Some(side), Some(hand)) = (side, side.and_then(seen)) else {
            self.close();
            return MenuState::default();
        };
        let presser = frame.hands[side.other().index()];
        let touch = presser.map(|other| self.touch(&hand, &other, &head, items.len()));
        let (hovered, near) = touch.unwrap_or((None, false));
        if self.pressed {
            if !near {
                self.pressed = false;
            }
            return MenuState {
                side: Some(side),
                hovered,
                progress: 0.0,
            };
        }
        let since = match (hovered, self.hovering) {
            (Some(button), Some((was, since))) if button == was => since,
            (Some(_), _) => now,
            (None, _) => {
                self.hovering = None;
                return MenuState {
                    side: Some(side),
                    hovered: None,
                    progress: 0.0,
                };
            }
        };
        let button = hovered.unwrap_or_default();
        self.hovering = Some((button, since));
        let progress = ((now - since) / PRESS_FOR).min(1.0) as f32;
        if progress >= 1.0 {
            if let Some(command) = items.get(button) {
                commands.push(*command);
            }
            self.pressed = true;
            self.hovering = None;
        }
        MenuState {
            side: Some(side),
            hovered: Some(button),
            progress,
        }
    }

    /// The button `other`'s index fingertip is on, if any, and whether the
    /// fingertip is still near the menu over `hand`.
    fn touch(&self, hand: &Hand, other: &Hand, head: &Pose, count: usize) -> (Option<usize>, bool) {
        let menu = hud::menu_pose(hand, head);
        let tip = other.position(HandJoint::IndexTip);
        let (at, depth) = hud::on_menu(&menu, tip);
        let inside = at.x.abs() <= hud::MENU_SIZE.x / 2.0 + LEAVE
            && at.y.abs() <= hud::MENU_SIZE.y / 2.0 + LEAVE;
        let near = inside && depth.abs() <= LEAVE;
        let button = (depth.abs() <= TOUCH)
            .then(|| hud::menu_button_at(at, count))
            .flatten();
        (button, near)
    }

    fn close(&mut self) {
        self.menu = None;
        self.hovering = None;
        self.pressed = false;
    }
}

#[cfg(test)]
mod tests {
    use glam::{Quat, Vec3};

    use super::*;
    use crate::frame::{Controller, HAND_JOINTS};

    /// A hand whose palm faces +Z (toward a head at +Z) at `palm`.
    fn hand_facing(palm: Vec3) -> Hand {
        // Palm faces -Y of its joint: turn -Y onto +Z.
        let turn = Quat::from_rotation_arc(Vec3::NEG_Y, Vec3::Z);
        let mut joints = [Pose::new(palm, turn); HAND_JOINTS];
        joints[HandJoint::Wrist as usize].position = palm - Vec3::Y * 0.05;
        Hand::new(joints)
    }

    /// A hand whose index tip is at `tip`, palm turned away.
    fn pointing(tip: Vec3) -> Hand {
        let turn = Quat::from_rotation_arc(Vec3::NEG_Y, Vec3::NEG_Z);
        let mut joints = [Pose::new(tip - Vec3::X * 0.1, turn); HAND_JOINTS];
        joints[HandJoint::IndexTip as usize].position = tip;
        Hand::new(joints)
    }

    fn frame(left: Option<Hand>, right: Option<Hand>) -> TrackedFrame {
        TrackedFrame {
            head: Some(Pose::new(Vec3::new(0.0, 1.6, 0.5), Quat::IDENTITY)),
            hands: [left, right],
            ..TrackedFrame::default()
        }
    }

    const ITEMS: [Command; 6] = [
        Command::RecordOrStop,
        Command::Calibrate,
        Command::Save,
        Command::Mirror,
        Command::Lock(HandSide::Left),
        Command::Lock(HandSide::Right),
    ];

    #[test]
    fn controller_buttons_fire_once_a_press() {
        let mut controls = Controls::default();
        let mut with = TrackedFrame::default();
        with.controllers[1] = Some(Controller {
            buttons: buttons::PRIMARY,
            ..Controller::default()
        });
        let (first, _) = controls.read(&with, 0.0, &ITEMS);
        assert_eq!(first, [Command::RecordOrStop]);
        let (held, _) = controls.read(&with, 0.1, &ITEMS);
        assert!(held.is_empty());
        controls.read(&TrackedFrame::default(), 0.2, &ITEMS);
        with.controllers[0] = Some(Controller {
            buttons: buttons::SECONDARY,
            ..Controller::default()
        });
        let (again, _) = controls.read(&with, 0.3, &ITEMS);
        assert_eq!(again, [Command::RecordOrStop, Command::Mirror]);
    }

    #[test]
    fn a_palm_held_toward_the_eyes_opens_its_menu_and_a_held_fingertip_presses() {
        let mut controls = Controls::default();
        let palm = Vec3::new(-0.1, 1.3, 0.1);
        let left = hand_facing(palm);
        let away = pointing(Vec3::new(0.3, 1.0, 0.0));
        // Not long enough yet.
        let (_, menu) = controls.read(&frame(Some(left), Some(away)), 0.0, &ITEMS);
        assert_eq!(menu.side, None);
        let (_, menu) = controls.read(&frame(Some(left), Some(away)), 0.5, &ITEMS);
        assert_eq!(menu.side, Some(HandSide::Left));

        // The right index on the top-left button (Record).
        let head = frame(None, None).head.unwrap();
        let pose = hud::menu_pose(&left, &head);
        let spot = pose.position
            + pose.orientation * Vec3::new(-hud::MENU_SIZE.x / 4.0, hud::MENU_SIZE.y / 3.0, 0.0);
        let on = frame(Some(left), Some(pointing(spot)));
        let (pressed, menu) = controls.read(&on, 0.6, &ITEMS);
        assert!(pressed.is_empty());
        assert_eq!(menu.hovered, Some(0));
        let (pressed, menu) = controls.read(&on, 0.8, &ITEMS);
        assert!(pressed.is_empty());
        assert!(menu.progress > 0.5 && menu.progress < 1.0);
        let (pressed, _) = controls.read(&on, 1.0, &ITEMS);
        assert_eq!(pressed, [Command::RecordOrStop]);
        // Staying there doesn't press again; leaving and coming back does.
        let (pressed, _) = controls.read(&on, 1.5, &ITEMS);
        assert!(pressed.is_empty());
        controls.read(&frame(Some(left), Some(away)), 1.6, &ITEMS);
        controls.read(&on, 1.7, &ITEMS);
        let (pressed, _) = controls.read(&on, 2.1, &ITEMS);
        assert_eq!(pressed, [Command::RecordOrStop]);
    }

    #[test]
    fn a_quick_touch_of_two_hands_presses_nothing() {
        let mut controls = Controls::default();
        let left = hand_facing(Vec3::new(-0.1, 1.3, 0.1));
        let head = frame(None, None).head.unwrap();
        let pose = hud::menu_pose(&left, &head);
        let on = frame(Some(left), Some(pointing(pose.position)));
        // The palm turns up and the other hand is already there: a clap.
        for i in 0..6 {
            let (pressed, _) = controls.read(&on, f64::from(i) * 0.1, &ITEMS);
            assert!(pressed.is_empty(), "at {i}");
        }
    }
}
