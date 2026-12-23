//! Where a game's screen UI stands in a headset (VR play, VR6): a flat
//! panel floating in front of the wearer, which the renderer draws the UI
//! onto (`render::EyePanel`), and what a hand's pointer lands on.
//!
//! The panel is kept in the room, so turning on the stick and
//! teleporting take it along. It follows the wearer lazily: it stays
//! where it is while they look about it, and comes round in front of them
//! again once they have turned or walked away from it. While the game
//! menu is open it holds still for longer, so a pointer isn't chasing it.
//! While the game is loading behind its loading screen or the splash, the
//! panel is twice the size and nothing in the world hides it, and the host
//! fades the world out around it, so the loading screen fills the view.

use axcenity_render::glam::{Quat, Vec3};
use axcenity_render::{Camera, DrawItem, EyePanel};

use super::{Room, UNITS_PER_METRE, pointer};

/// The size the game's screen UI is laid out for in a headset, in pixels:
/// the panel is the game's screen.
pub(crate) const PIXELS: (u32, u32) = (1280, 720);

/// The panel's width and height, in metres.
const SIZE: [f32; 2] = [1.6, 0.9];
/// How far in front of the wearer its middle stands, in metres, and how
/// far below their eyes.
const AWAY: f32 = 1.5;
const BELOW: f32 = 0.1;
/// What is nearer the eye than this, in metres, passes in front of the
/// panel: the wearer's hands, and what they hold.
const WITHIN_REACH: f32 = 1.1;
/// How much bigger the panel is while a loading screen covers the game:
/// at [`AWAY`] it spans some 93 degrees across and 62 up and down.
const COVERING: f32 = 2.0;

/// How far the wearer turns from the panel, in radians, before it comes
/// round: with only the game's own UI on it, and with the menu open.
const TURNED: f32 = 0.6;
const TURNED_OPEN: f32 = 1.15;
/// How far they walk from where it was put, or rise or sink, in metres,
/// before it comes along.
const WALKED: f32 = 0.45;
const RISEN: f32 = 0.3;
/// How fast it comes round, a second: the share of what's left.
const COMES: f32 = 7.0;
/// It has arrived within this, in metres and radians.
const ARRIVED: (f32, f32) = (0.01, 0.01);

/// How long the pointer's beam is drawn from the hand, in metres: its dot
/// on the panel says where it lands.
const BEAM: f32 = 0.45;

/// A direction's heading about +Y, as [`super::heading`].
fn heading(forward: Vec3) -> Option<f32> {
    super::heading(forward)
}

/// The smallest turn from `from` to `to`, in radians.
fn turn_between(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

/// Where the panel stands in the room: its middle (metres) and the
/// heading of whoever reads it square on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stand {
    pub centre: Vec3,
    pub yaw: f32,
}

impl Stand {
    /// In front of a head at `position` in the room, facing `yaw`.
    fn before(position: Vec3, yaw: f32) -> Self {
        let ahead = Quat::from_rotation_y(yaw) * Vec3::NEG_Z;
        Self {
            centre: position + ahead * AWAY - Vec3::Y * BELOW,
            yaw,
        }
    }

    /// The panel in the room's own metres, the size `size` and hidden by
    /// what is `within_reach` of the eye.
    fn in_room(&self, size: [f32; 2], within_reach: f32) -> EyePanel {
        EyePanel {
            centre: self.centre,
            orientation: Quat::from_rotation_y(self.yaw),
            size,
            pixels: PIXELS,
            pointer: None,
            within_reach,
            opacity: 1.0,
        }
    }
}

/// A hand pointing at the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pointing {
    /// Where on the game's screen, in [`PIXELS`] from the top left.
    pub pixel: [f32; 2],
    /// The hand's place in the room and how far from it the panel is
    /// along its aim, in metres.
    pub from: Vec3,
    pub along: f32,
    /// Which way it points, in the room.
    pub aim: Vec3,
}

/// The panel, from frame to frame.
#[derive(Debug, Default)]
pub(crate) struct Panel {
    stand: Option<Stand>,
    /// Coming round to the wearer's front.
    coming: bool,
    /// The game menu was open at the last step.
    open: bool,
    /// A loading screen covers the game ([`Panel::set_covering`]).
    covering: bool,
}

impl Panel {
    /// Where it stands, once a head has been seen.
    #[cfg(test)]
    pub(crate) fn stand(&self) -> Option<Stand> {
        self.stand
    }

    /// Whether a loading screen (the game's own, or the splash) covers
    /// the game. As one starts the panel stands straight in front of the
    /// wearer, as an opening menu does.
    pub(crate) fn set_covering(&mut self, covering: bool) {
        if covering && !self.covering {
            self.stand = None;
            self.coming = false;
        }
        self.covering = covering;
    }

    /// Its size in metres, bigger while a loading screen covers the game.
    fn size(&self) -> [f32; 2] {
        let scale = if self.covering { COVERING } else { 1.0 };
        SIZE.map(|metres| metres * scale)
    }

    /// In metres: nothing in the world hides a loading screen.
    fn within_reach(&self) -> f32 {
        if self.covering { 0.0 } else { WITHIN_REACH }
    }

    /// Moves on `seconds` with the wearer's head at `position`, turned
    /// `orientation`, in the room; `open` says the game menu is showing.
    pub(crate) fn step(&mut self, position: Vec3, orientation: Quat, open: bool, seconds: f32) {
        // A head looking straight up or down keeps the panel as it is.
        let Some(yaw) = heading(orientation * Vec3::NEG_Z) else {
            return;
        };
        if !position.is_finite() {
            return;
        }
        let wanted = Stand::before(position, yaw);
        let opened = open && !self.open;
        self.open = open;
        let Some(stand) = &mut self.stand else {
            self.stand = Some(wanted);
            return;
        };
        if opened {
            // A menu opens where the wearer is looking.
            *stand = wanted;
            self.coming = false;
            return;
        }
        // How far round from the wearer's gaze it is, and how far they
        // have gone from where it was put for them.
        let to_panel = stand.centre - position;
        let round = heading(to_panel).map_or(0.0, |towards| turn_between(yaw, towards).abs());
        let put_for = stand.centre - Quat::from_rotation_y(stand.yaw) * Vec3::NEG_Z * AWAY;
        let walked = Vec3::new(put_for.x - position.x, 0.0, put_for.z - position.z).length();
        let risen = (put_for.y + BELOW - position.y).abs();
        let limit = if open { TURNED_OPEN } else { TURNED };
        if round > limit || walked > WALKED || risen > RISEN {
            self.coming = true;
        }
        if !self.coming {
            return;
        }
        let share = 1.0 - (-COMES * seconds.clamp(0.0, 0.25)).exp();
        stand.centre += (wanted.centre - stand.centre) * share;
        stand.yaw += turn_between(stand.yaw, wanted.yaw) * share;
        if (wanted.centre - stand.centre).length() < ARRIVED.0
            && turn_between(stand.yaw, wanted.yaw).abs() < ARRIVED.1
        {
            *stand = wanted;
            self.coming = false;
        }
    }

    /// Where a hand at `from` in the room, turned `orientation`, points
    /// on the panel.
    pub(crate) fn pointed(&self, from: Vec3, orientation: Quat) -> Option<Pointing> {
        let aim = orientation * Vec3::NEG_Z;
        let (pixel, along) = self
            .stand?
            .in_room(self.size(), self.within_reach())
            .hit(from, aim)?;
        Some(Pointing {
            pixel,
            from,
            along,
            aim,
        })
    }

    /// The panel in the world, for the renderer, with the pointer's dot
    /// at `pointer`.
    pub(crate) fn in_world(&self, room: &Room, pointer: Option<[f32; 2]>) -> Option<EyePanel> {
        let stand = self.stand?;
        Some(EyePanel {
            centre: room.place(stand.centre),
            orientation: room.facing(Quat::from_rotation_y(stand.yaw)),
            size: self.size().map(|metres| metres * UNITS_PER_METRE),
            pixels: PIXELS,
            pointer,
            within_reach: self.within_reach() * UNITS_PER_METRE,
            opacity: 1.0,
        })
    }

    /// The camera whose picture the panel is, for a head at `head` in
    /// the world: what's drawn on the screen over a thing in the world
    /// (a name over a character) is then on the panel in front of that
    /// thing.
    pub(crate) fn camera(&self, room: &Room, head: Vec3) -> Option<Camera> {
        let panel = self.in_world(room, None)?;
        let away = (panel.centre - head).length();
        (away > 1e-3).then(|| Camera {
            position: head,
            look_at: panel.centre,
            fov_y_degrees: (2.0 * (panel.size[1] * 0.5 / away).atan()).to_degrees(),
        })
    }
}

/// The start of a pointer's beam, drawn from the hand: a short bar of
/// light toward where it lands.
pub(crate) fn beam_items(room: &Room, pointing: &Pointing) -> Vec<DrawItem> {
    let length = BEAM.min(pointing.along);
    if !(pointing.from.is_finite() && pointing.aim.is_finite()) || length <= 0.0 {
        return Vec::new();
    }
    let from = room.place(pointing.from);
    let to = room.place(pointing.from + pointing.aim * length);
    vec![pointer::beam(from, to)]
}

/// A stick pushed less than this far up or down doesn't scroll.
const SCROLL_FROM: f32 = 0.25;

/// How fast a stick held right over scrolls a list, in the panel's
/// pixels a second.
const SCROLL_SPEED: f32 = 900.0;

/// How far, in pixels up or down, a bare hand's pinch moves on the open
/// menu before it scrolls the list instead of only clicking.
pub(crate) const DRAG_FROM: f32 = 12.0;

/// A bare hand's pinch held on the open menu, which scrolls the list
/// under it once it has moved more than [`DRAG_FROM`] up or down: the list
/// follows it, as under a finger on a touch screen.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PinchDrag {
    /// Where the pinch began on the panel, where it was last frame, and
    /// whether it has moved far enough to scroll.
    held: Option<([f32; 2], [f32; 2], bool)>,
}

impl PinchDrag {
    /// How far the list scrolls this frame, in pixels down the screen, for
    /// a pointer at `pixel` (`None` off the panel), the pinch `held`,
    /// with the menu `open`.
    pub(crate) fn step(&mut self, pixel: Option<[f32; 2]>, held: bool, open: bool) -> f32 {
        let (Some(pixel), true, true) = (pixel, held, open) else {
            self.held = None;
            return 0.0;
        };
        let (start, last, dragging) = self.held.unwrap_or((pixel, pixel, false));
        let dragging = dragging || (pixel[1] - start[1]).abs() > DRAG_FROM;
        self.held = Some((start, pixel, dragging));
        if dragging { last[1] - pixel[1] } else { 0.0 }
    }
}

/// How far a stick held at `stick` (up positive) for `seconds` scrolls
/// what the pointer is over, in pixels down the screen: pushed up, the
/// list goes back toward its top, as a mouse wheel rolled away does.
pub(crate) fn scrolled(stick: f32, seconds: f32) -> f32 {
    if stick.abs() < SCROLL_FROM {
        return 0.0;
    }
    let pushed = (stick.abs() - SCROLL_FROM) / (1.0 - SCROLL_FROM);
    // A frame that took long (a hitch) doesn't fling the list.
    -stick.signum() * pushed.min(1.0) * SCROLL_SPEED * seconds.clamp(0.0, 0.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pinch_dragged_up_the_open_menu_scrolls_it_down_once_it_has_moved_a_little() {
        let mut drag = PinchDrag::default();
        // A small wobble while pinching is a click, not a scroll.
        assert_eq!(drag.step(Some([600.0, 400.0]), true, true), 0.0);
        assert_eq!(drag.step(Some([601.0, 392.0]), true, true), 0.0);
        // Past 12 px it scrolls, following the hand: up 20 px, down 20 px.
        assert_eq!(drag.step(Some([601.0, 372.0]), true, true), 20.0);
        assert_eq!(drag.step(Some([601.0, 392.0]), true, true), -20.0);
        // Let go, and the next pinch starts afresh.
        assert_eq!(drag.step(Some([601.0, 392.0]), false, true), 0.0);
        assert_eq!(drag.step(Some([601.0, 380.0]), true, true), 0.0);
    }

    #[test]
    fn a_pinch_scrolls_nothing_with_the_menu_shut_or_off_the_panel() {
        let mut drag = PinchDrag::default();
        drag.step(Some([600.0, 400.0]), true, false);
        assert_eq!(drag.step(Some([600.0, 300.0]), true, false), 0.0);
        assert_eq!(drag.step(None, true, true), 0.0);
    }

    const EYES: Vec3 = Vec3::new(0.3, 1.6, -0.2);

    fn look(yaw: f32) -> Quat {
        Quat::from_rotation_y(yaw)
    }

    #[test]
    fn the_panel_starts_square_in_front_of_the_wearer() {
        let mut panel = Panel::default();
        assert!(panel.stand().is_none());
        panel.step(EYES, look(0.4), false, 0.011);
        let stand = panel.stand().unwrap();
        let ahead = look(0.4) * Vec3::NEG_Z;
        assert!((stand.centre - (EYES + ahead * AWAY - Vec3::Y * BELOW)).length() < 1e-5);
        // Its middle is where a hand pointing along the gaze from just
        // under the eyes lands, and its top left is up and to the left.
        let middle = panel.pointed(EYES - Vec3::Y * BELOW, look(0.4)).unwrap();
        assert!((middle.pixel[0] - 640.0).abs() < 0.5 && (middle.pixel[1] - 360.0).abs() < 0.5);
        assert!((middle.along - AWAY).abs() < 1e-4);
        let up_left = look(0.4) * Quat::from_rotation_y(0.2) * Quat::from_rotation_x(0.15);
        let corner = panel.pointed(EYES - Vec3::Y * BELOW, up_left).unwrap();
        assert!(corner.pixel[0] < 500.0 && corner.pixel[1] < 250.0);
        // A hand pointing away, or past its edge, points at nothing.
        assert!(panel.pointed(EYES, look(0.4 + 3.0)).is_none());
        assert!(panel.pointed(EYES, look(0.4 + 0.7)).is_none());
    }

    #[test]
    fn a_loading_screen_stands_in_front_twice_the_size_and_nothing_hides_it() {
        let near = |a: Stand, b: Stand| {
            (a.centre - b.centre).length() < 1e-5 && turn_between(a.yaw, b.yaw).abs() < 1e-5
        };
        let mut panel = Panel::default();
        panel.step(EYES, look(0.0), false, 0.011);
        let room = Room {
            ground: Vec3::ZERO,
            turn: Quat::IDENTITY,
            floor: Vec3::ZERO,
            lift: 0.0,
        };
        let flat = panel.in_world(&room, None).unwrap();
        // Looked away from, then covering: it's put in front at once.
        panel.step(EYES, look(0.4), false, 0.011);
        panel.set_covering(true);
        panel.step(EYES, look(0.4), false, 0.011);
        assert!(near(panel.stand().unwrap(), Stand::before(EYES, 0.4)));
        let covering = panel.in_world(&room, None).unwrap();
        assert_eq!(covering.size, flat.size.map(|side| side * COVERING));
        assert_eq!(covering.within_reach, 0.0);
        // Its middle is still the screen's, and a hand reaches further
        // across it.
        let middle = panel.pointed(EYES - Vec3::Y * BELOW, look(0.4)).unwrap();
        assert!((middle.pixel[0] - 640.0).abs() < 0.5 && (middle.pixel[1] - 360.0).abs() < 0.5);
        assert!(panel.pointed(EYES, look(0.4 + 0.7)).is_some());
        // Loaded, it's the game's screen again, where it was.
        panel.set_covering(false);
        panel.step(EYES, look(0.4), false, 0.011);
        let after = panel.in_world(&room, None).unwrap();
        assert_eq!(after.size, flat.size);
        assert_eq!(after.within_reach, flat.within_reach);
        assert!(near(panel.stand().unwrap(), Stand::before(EYES, 0.4)));
    }

    #[test]
    fn it_stays_while_the_wearer_looks_about_it_and_comes_round_when_they_turn_away() {
        let mut panel = Panel::default();
        panel.step(EYES, look(0.0), false, 0.011);
        let put = panel.stand().unwrap();
        // Looking at its edges, leaning and nodding move nothing.
        for (yaw, lean) in [(0.3, 0.0), (-0.45, 0.1), (0.45, -0.1), (0.0, 0.3)] {
            panel.step(
                EYES + Vec3::new(lean, lean * 0.5, 0.0),
                look(yaw),
                false,
                0.011,
            );
            assert_eq!(panel.stand().unwrap(), put);
        }
        // Turned right away, it comes round over a few frames, not at
        // once, and stops in front of them.
        panel.step(EYES, look(1.5), false, 0.011);
        let first = panel.stand().unwrap();
        assert!(first != put && turn_between(first.yaw, 1.5).abs() > 1.0);
        for _ in 0..200 {
            panel.step(EYES, look(1.5), false, 0.011);
        }
        assert_eq!(panel.stand().unwrap(), Stand::before(EYES, 1.5));
        // Walking away brings it along too, and so does sitting down.
        let walked = EYES + Vec3::new(0.0, 0.0, 0.8);
        for _ in 0..200 {
            panel.step(walked, look(1.5), false, 0.011);
        }
        assert_eq!(panel.stand().unwrap(), Stand::before(walked, 1.5));
        let sat = walked - Vec3::Y * 0.5;
        for _ in 0..200 {
            panel.step(sat, look(1.5), false, 0.011);
        }
        assert_eq!(panel.stand().unwrap(), Stand::before(sat, 1.5));
    }

    #[test]
    fn a_menu_opens_where_the_wearer_looks_and_holds_still_for_longer() {
        let mut panel = Panel::default();
        panel.step(EYES, look(0.0), false, 0.011);
        // Looking off to one side, short of bringing it round.
        panel.step(EYES, look(0.5), false, 0.011);
        assert_eq!(panel.stand().unwrap(), Stand::before(EYES, 0.0));
        panel.step(EYES, look(0.5), true, 0.011);
        assert_eq!(panel.stand().unwrap(), Stand::before(EYES, 0.5), "at once");
        // Open, a glance that would have moved the game's own UI leaves
        // the menu where it is.
        panel.step(EYES, look(0.5 + 0.9), true, 0.011);
        assert_eq!(panel.stand().unwrap(), Stand::before(EYES, 0.5));
        // Looking straight up, or a head that isn't tracked, changes
        // nothing.
        panel.step(EYES, Quat::from_rotation_x(1.570_796_4), true, 0.011);
        panel.step(Vec3::NAN, look(2.0), true, 0.011);
        assert_eq!(panel.stand().unwrap(), Stand::before(EYES, 0.5));
    }

    #[test]
    fn the_panel_is_in_the_world_at_its_scale_and_turns_with_the_room() {
        let mut panel = Panel::default();
        panel.step(Vec3::new(0.0, 1.6, 0.0), look(0.0), false, 0.011);
        let camera = Camera {
            position: Vec3::new(10.0, 1.63 * UNITS_PER_METRE, 5.0),
            look_at: Vec3::new(11.0, 1.63 * UNITS_PER_METRE, 5.0),
            fov_y_degrees: 70.0,
        };
        // A room lined up so its -Z is the world's +X.
        let centre = super::super::Centre::at(Vec3::new(0.0, 1.6, 0.0), Quat::IDENTITY);
        let room = Room::under(&camera, centre, true);
        let shown = panel.in_world(&room, Some([3.0, 4.0])).unwrap();
        assert_eq!(shown.pixels, PIXELS);
        assert_eq!(shown.pointer, Some([3.0, 4.0]));
        assert!((shown.size[0] - SIZE[0] * UNITS_PER_METRE).abs() < 1e-4);
        let expected = Vec3::new(
            10.0 + AWAY * UNITS_PER_METRE,
            (1.6 - BELOW) * UNITS_PER_METRE,
            5.0,
        );
        assert!(
            (shown.centre - expected).length() < 1e-3,
            "{:?}",
            shown.centre
        );
        // Read from the wearer's side: its front faces back at them.
        let front = shown.orientation * Vec3::Z;
        assert!((front - Vec3::NEG_X).length() < 1e-4);

        // The camera whose picture it is looks at its middle from the
        // head, and its picture's height is the panel's.
        let head = room.place(Vec3::new(0.0, 1.6, 0.0));
        let seen = panel.camera(&room, head).unwrap();
        assert_eq!(seen.look_at, shown.centre);
        let away = (shown.centre - head).length();
        let half = (seen.fov_y_degrees.to_radians() * 0.5).tan() * away;
        assert!((half - shown.size[1] * 0.5).abs() < 1e-3);

        // The beam starts at the hand and stops short of the panel.
        let pointing = panel
            .pointed(Vec3::new(0.2, 1.2, -0.3), Quat::IDENTITY)
            .unwrap();
        let beam = beam_items(&room, &pointing);
        assert_eq!(beam.len(), 1);
        let ends = [-0.5, 0.5].map(|x| beam[0].transform.transform_point3(Vec3::new(x, 0.0, 0.0)));
        assert!((ends[0] - room.place(pointing.from)).length() < 1e-3);
        assert!(((ends[1] - ends[0]).length() - BEAM * UNITS_PER_METRE).abs() < 1e-3);
    }

    #[test]
    fn a_stick_held_up_scrolls_a_list_back_toward_its_top() {
        assert_eq!(scrolled(0.1, 0.02), 0.0, "a resting stick scrolls nothing");
        assert!(scrolled(1.0, 0.02) < 0.0);
        assert!(scrolled(-1.0, 0.02) > 0.0);
        assert!(scrolled(-0.5, 0.02) < scrolled(-1.0, 0.02));
        // A long frame scrolls no further than a tenth of a second does.
        assert_eq!(scrolled(-1.0, 3.0), scrolled(-1.0, 0.1));
    }
}
