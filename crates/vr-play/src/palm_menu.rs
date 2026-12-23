//! The game menu's button on a bare hand's palm (controller-free play,
//! H2): turn the turning hand's palm toward your eyes and, after
//! [`SHOW_AFTER`], a round button floats just over it; touch it with the
//! other hand's index fingertip and the game menu opens (or closes), as
//! the controller's menu button does.
//!
//! The button needs the palm held to the eyes first and a touch from the
//! other hand, not a pinch, so a hand that only passes the face, or the
//! headset's own palm-and-pinch gesture for its system menu, opens
//! nothing. After a press the fingertip has to leave before it presses
//! again. As the mocap HUD's wrist menu (`xr::controls`), whose limits
//! these are.
//!
//! In the room, in metres, as OpenXR places it (Y up). A palm joint faces
//! its -Y: +Y is out of the back of the hand.

use axcenity_render::glam::{Mat4, Quat, Vec3};
use axcenity_render::{DrawItem, Material, Shape};

use super::UNITS_PER_METRE;

/// How long the palm must face the eyes before its button shows, in
/// seconds.
pub(crate) const SHOW_AFTER: f32 = 0.4;
/// The palm faces the eyes from this cosine up...
const FACING: f32 = 0.6;
/// ...and while its button shows it may turn away to this before the
/// button goes.
const AWAY: f32 = 0.35;
/// How far over the palm the button floats, in metres.
const OVER_PALM: f32 = 0.05;
/// A fingertip this close to the button's middle (metres) touches it...
const TOUCH: f32 = 0.025;
/// ...and must go this far from it before it can press again.
const LEAVE: f32 = 0.045;

/// The button's look: its radius and thickness in metres, and its light
/// (dimmer until a fingertip is near).
const RADIUS: f32 = 0.018;
const THICKNESS: f32 = 0.004;
const LIGHT: [f32; 3] = [0.8, 0.92, 1.0];
const GLOW: f32 = 1.4;
const NEAR_GLOW: f32 = 2.6;
/// The button's draw id ([`super::pointer`]'s are near it).
const ID: u64 = 0x5652_506D_656E_0000;

/// A palm this frame: where it is and how it's turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Palm {
    pub(crate) position: Vec3,
    pub(crate) orientation: Quat,
}

impl Palm {
    /// The way out of the palm.
    fn out(&self) -> Vec3 {
        self.orientation * Vec3::NEG_Y
    }
}

/// The button as shown this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shown {
    /// Its middle, in the room, and the way it faces (toward the eyes).
    pub(crate) at: Vec3,
    pub(crate) facing: Vec3,
    /// Whether a fingertip is near it.
    pub(crate) near: bool,
}

/// The palm button's state from frame to frame.
#[derive(Clone, Debug, Default)]
pub(crate) struct PalmMenu {
    /// How long the palm has faced the eyes, while it does.
    facing_for: Option<f32>,
    /// Whether it is showing.
    shown: bool,
    /// Pressed: waiting for the fingertip to leave.
    pressed: bool,
}

impl PalmMenu {
    /// One frame, `seconds` after the last: the turning hand's `palm`,
    /// the other hand's index fingertip (`tip`), the `eyes`. Gives the
    /// button where it shows and whether it was pressed this frame.
    pub(crate) fn step(
        &mut self,
        palm: Option<Palm>,
        tip: Option<Vec3>,
        eyes: Option<Vec3>,
        seconds: f32,
    ) -> (Option<Shown>, bool) {
        let (Some(palm), Some(eyes)) = (palm, eyes) else {
            *self = Self::default();
            return (None, false);
        };
        let to_eyes = (eyes - palm.position).normalize_or_zero();
        let facing = palm.out().dot(to_eyes);
        let holds = if self.shown { AWAY } else { FACING };
        if facing < holds {
            *self = Self::default();
            return (None, false);
        }
        let facing_for = self.facing_for.unwrap_or(0.0) + seconds.max(0.0);
        self.facing_for = Some(facing_for);
        if facing_for < SHOW_AFTER && !self.shown {
            return (None, false);
        }
        let at = palm.position + palm.out() * OVER_PALM;
        let away = tip.map_or(f32::INFINITY, |tip| tip.distance(at));
        // A fingertip already there as the button appears (resting on the
        // palm) has to leave and come back to press it.
        if !self.shown {
            self.shown = true;
            self.pressed = away < LEAVE;
        }
        let mut pressed = false;
        if self.pressed {
            self.pressed = away < LEAVE;
        } else if away <= TOUCH {
            self.pressed = true;
            pressed = true;
        }
        let shown = Shown {
            at,
            facing: (eyes - at).normalize_or_zero(),
            near: away < LEAVE,
        };
        (Some(shown), pressed)
    }
}

/// The button's draw item, placed in the world by `place` (a room's
/// position) and `turn` (its turn).
pub(crate) fn item(shown: &Shown, place: impl Fn(Vec3) -> Vec3, turn: Quat) -> DrawItem {
    let at = place(shown.at);
    let facing = turn * shown.facing;
    // The engine's cylinder lies along X: its round faces face X.
    let rotation = if facing.length_squared() > 1e-6 {
        Quat::from_rotation_arc(Vec3::X, facing.normalize())
    } else {
        Quat::IDENTITY
    };
    let wide = 2.0 * RADIUS * UNITS_PER_METRE;
    let glow = if shown.near { NEAR_GLOW } else { GLOW };
    DrawItem {
        shape: Shape::Cylinder,
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(THICKNESS * UNITS_PER_METRE, wide, wide),
            rotation,
            at,
        ),
        material: Material {
            base_color: [0.0; 3],
            emissive: LIGHT.map(|channel| channel * glow),
            roughness: 1.0,
            ..Material::default()
        },
        uv_tile: 0.0,
        casts_shadow: false,
        id: ID,
        cull_distance: 0.0,
        lod_bias: 1.0,
        skin: None,
        sway: None,
        decal_role: Default::default(),
        weather: Default::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f32 = 1.0 / 90.0;
    const EYES: Vec3 = Vec3::new(0.0, 1.6, 0.0);

    /// A palm 40 cm ahead of the eyes and a little low, turned toward
    /// them (`toward`) or away.
    fn palm(toward: bool) -> Palm {
        let position = Vec3::new(-0.1, 1.4, -0.4);
        let to_eyes = (EYES - position).normalize();
        let out = if toward { to_eyes } else { -to_eyes };
        Palm {
            position,
            orientation: Quat::from_rotation_arc(Vec3::NEG_Y, out),
        }
    }

    /// Steps `frames` frames with the palm and tip as given; the last
    /// frame's button and whether any frame pressed it.
    fn hold(
        menu: &mut PalmMenu,
        palm: Palm,
        tip: Option<Vec3>,
        frames: usize,
    ) -> (Option<Shown>, bool) {
        let mut last = (None, false);
        let mut any = false;
        for _ in 0..frames {
            last = menu.step(Some(palm), tip, Some(EYES), FRAME);
            any |= last.1;
        }
        (last.0, any)
    }

    #[test]
    fn the_button_shows_only_after_the_palm_has_faced_the_eyes_a_while() {
        let mut menu = PalmMenu::default();
        // A third of a second: not yet.
        assert_eq!(hold(&mut menu, palm(true), None, 30).0, None);
        // Past 0.4 s: there, just over the palm, facing the eyes.
        let shown = hold(&mut menu, palm(true), None, 10).0.unwrap();
        let p = palm(true);
        assert!(shown.at.distance(p.position) > 0.04);
        assert!(shown.facing.dot((EYES - shown.at).normalize()) > 0.999);
        // Turned away, it goes, and showing again takes the wait again.
        assert_eq!(hold(&mut menu, palm(false), None, 1).0, None);
        assert_eq!(hold(&mut menu, palm(true), None, 5).0, None);
    }

    #[test]
    fn a_palm_turned_away_never_shows_it() {
        let mut menu = PalmMenu::default();
        assert_eq!(hold(&mut menu, palm(false), None, 200).0, None);
    }

    #[test]
    fn a_touch_from_the_other_fingertip_presses_once_until_it_leaves() {
        let mut menu = PalmMenu::default();
        let shown = hold(&mut menu, palm(true), None, 40).0.unwrap();
        let far = shown.at + Vec3::new(0.0, 0.0, 0.2);
        assert!(!hold(&mut menu, palm(true), Some(far), 5).1);
        // Touching: one press, however long it stays.
        assert!(hold(&mut menu, palm(true), Some(shown.at), 1).1);
        assert!(!hold(&mut menu, palm(true), Some(shown.at), 60).1);
        // It leaves and comes back: a second press.
        hold(&mut menu, palm(true), Some(far), 1);
        assert!(hold(&mut menu, palm(true), Some(shown.at), 1).1);
    }

    #[test]
    fn a_fingertip_resting_on_the_palm_as_the_button_shows_must_leave_before_it_presses() {
        let mut menu = PalmMenu::default();
        let p = palm(true);
        let there = p.position + p.out() * OVER_PALM;
        // Held there through the wait and after: the button shows, and
        // nothing is pressed.
        let (shown, pressed) = hold(&mut menu, p, Some(there), 90);
        assert!(shown.is_some() && !pressed);
        // Away and back: now it presses.
        hold(&mut menu, p, Some(there + Vec3::new(0.0, 0.0, 0.2)), 1);
        assert!(hold(&mut menu, p, Some(there), 1).1);
    }

    #[test]
    fn without_the_hand_or_the_eyes_there_is_no_button() {
        let mut menu = PalmMenu::default();
        hold(&mut menu, palm(true), None, 40);
        assert_eq!(menu.step(None, None, Some(EYES), FRAME), (None, false));
        assert_eq!(
            menu.step(Some(palm(true)), None, None, FRAME),
            (None, false)
        );
    }
}
