//! How a headset's wearer moves through the game (VR play, VR5): the two
//! built-in ways to move, turning, and what keeps them comfortable.
//!
//! - **Teleport**: pushing the move stick forward throws an arc from that
//!   hand, with a marker where the feet would land; turning the stick
//!   turns the marker's arrow, the way they will face; letting go moves
//!   them there, by a quick fade (blink) or a fast glide (dash). The
//!   marker is red where nobody can stand.
//! - **Smooth**: the move stick walks the character, as on a gamepad, the
//!   way the wearer looks or the way their hand points.
//! - The other stick turns them, in snaps or smoothly.
//! - Comfort: the edges of the view darken while they move or turn
//!   smoothly, and the view fades to black when their head goes into a
//!   wall their body couldn't follow it through.
//!
//! The move stick is whatever the input map's `Move` action is bound to
//! and the turn stick its `Look` action's sticks (`controllers.rs` makes
//! the headset's controllers the gamepad those are bound to), so a
//! player's rebinds hold here too.

use axcenity_platform::fs;
use std::path::Path;

use axcenity_assets::Assets;
use axcenity_character::{Controllers, MoveInput};
use axcenity_core::{Vector3, World};
use axcenity_render::glam::{Quat, Vec3};

use super::rig::{self, Rig};
use super::{UNITS_PER_METRE, heading};

use axcenity_script::{
    XR_REACH as REACH, XR_SNAP_DEGREES as SNAP_DEGREES, XR_TURN_SPEED as TURN_SPEED,
};
/// The wearer's movement settings, and what each can be: the same ones a
/// game's scripts see on `UserGameSettings` (`XRMoveMode` and the rest),
/// which is how the game menu's VR page shows and changes them. A new
/// game starts on Teleport with 45° snap turns (decision VD2).
pub(crate) use axcenity_script::{
    XrHand as Hand, XrMoveDirection as Steer, XrMoveMode as MoveMode, XrSettings as Settings,
    XrTeleportStyle as Arrive, XrTurnMode as TurnMode, XrVignette as Vignette,
};

/// The settings file's name in the game's player data folder, beside
/// `graphics.json`: they are the wearer's, for this computer.
pub(crate) const FILE_NAME: &str = "vr.json";

/// The settings as the settings file keeps them. (A trait, because the
/// settings are another crate's type: it adds these to them here.)
pub(crate) trait Kept: Sized {
    /// The settings `text` (a `vr.json`) holds. Anything it leaves out,
    /// or says wrongly, is as a new game has it.
    fn from_json(text: &str) -> Self;

    fn to_json(self) -> String;

    /// The settings saved in `folder`, or a new game's.
    fn load(folder: Option<&Path>) -> Self;

    /// Keeps the settings in `folder` for the next start (a failure is
    /// only logged).
    fn save(self, folder: Option<&Path>);
}

impl Kept for Settings {
    fn from_json(text: &str) -> Self {
        let json = serde_json::from_str::<serde_json::Value>(text).unwrap_or_default();
        let name = |key: &str| json.get(key).and_then(serde_json::Value::as_str);
        let number = |key: &str, (least, most): (f32, f32)| {
            json.get(key)
                .and_then(serde_json::Value::as_f64)
                .map(|number| number as f32)
                .filter(|number| number.is_finite())
                .map(|number| number.clamp(least, most))
        };
        let new = Self::default();
        Self {
            mode: name("move")
                .and_then(MoveMode::from_name)
                .unwrap_or(new.mode),
            arrive: name("arrive")
                .and_then(Arrive::from_name)
                .unwrap_or(new.arrive),
            reach: number("reach", REACH).unwrap_or(new.reach),
            steer: name("steer")
                .and_then(Steer::from_name)
                .unwrap_or(new.steer),
            turn: name("turn")
                .and_then(TurnMode::from_name)
                .unwrap_or(new.turn),
            snap_degrees: number("snap_degrees", SNAP_DEGREES).unwrap_or(new.snap_degrees),
            turn_speed: number("turn_speed", TURN_SPEED).unwrap_or(new.turn_speed),
            vignette: name("vignette")
                .and_then(Vignette::from_name)
                .unwrap_or(new.vignette),
            move_hand: name("move_hand")
                .and_then(Hand::from_name)
                .unwrap_or(new.move_hand),
            seated: json
                .get("seated")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(new.seated),
            hand_guides: json
                .get("hand_guides")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(new.hand_guides),
        }
    }

    fn to_json(self) -> String {
        let json = serde_json::json!({
            "move": self.mode.name(),
            "arrive": self.arrive.name(),
            "reach": self.reach,
            "steer": self.steer.name(),
            "turn": self.turn.name(),
            "snap_degrees": self.snap_degrees,
            "turn_speed": self.turn_speed,
            "vignette": self.vignette.name(),
            "move_hand": self.move_hand.name(),
            "seated": self.seated,
            "hand_guides": self.hand_guides,
        });
        serde_json::to_string_pretty(&json).unwrap_or_default()
    }

    fn load(folder: Option<&Path>) -> Self {
        folder
            .and_then(|folder| fs::read_to_string(folder.join(FILE_NAME)).ok())
            .map_or_else(Self::default, |text| Self::from_json(&text))
    }

    fn save(self, folder: Option<&Path>) {
        let Some(folder) = folder else {
            return;
        };
        if let Err(err) = fs::create_dir_all(folder)
            .and_then(|()| fs::write(folder.join(FILE_NAME), self.to_json()))
        {
            log::warn!("couldn't save the VR movement settings: {err}");
        }
    }
}

/// A stick pushed less than this isn't pushed.
const DEAD: f32 = 0.15;

/// The turn stick flicked this far over snaps a turn...
const SNAP_AT: f32 = 0.6;
/// ...and has to come back this near the middle before it snaps another.
const SNAP_AGAIN: f32 = 0.3;

/// The turn stick, as turns.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Turner {
    /// The stick is still over from the last snap.
    flicked: bool,
}

impl Turner {
    /// How far the wearer turns this frame, in radians to the left, for a
    /// turn stick at `stick` (right positive), `seconds` after the last
    /// frame; and whether that is a smooth turn (the world turning past,
    /// which the vignette is for).
    pub(crate) fn step(&mut self, settings: &Settings, stick: f32, seconds: f32) -> (f32, bool) {
        let stick = if stick.is_finite() {
            stick.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        match settings.turn {
            TurnMode::Snap => {
                if self.flicked {
                    if stick.abs() <= SNAP_AGAIN {
                        self.flicked = false;
                    }
                    return (0.0, false);
                }
                if stick.abs() < SNAP_AT {
                    return (0.0, false);
                }
                self.flicked = true;
                let snap = settings
                    .snap_degrees
                    .clamp(SNAP_DEGREES.0, SNAP_DEGREES.1)
                    .to_radians();
                (-stick.signum() * snap, false)
            }
            TurnMode::Smooth => {
                self.flicked = false;
                if stick.abs() < DEAD || !seconds.is_finite() {
                    return (0.0, false);
                }
                // From nothing at the edge of the dead middle to full
                // speed hard over.
                let pushed = (stick.abs() - DEAD) / (1.0 - DEAD) * stick.signum();
                let speed = settings
                    .turn_speed
                    .clamp(TURN_SPEED.0, TURN_SPEED.1)
                    .to_radians();
                (-pushed * speed * seconds.max(0.0), true)
            }
        }
    }
}

/// The move stick pushed forward this far starts pointing a teleport...
const AIM_AT: f32 = 0.5;
/// ...and nearer the middle than this, it has been let go.
const AIM_LET_GO: f32 = 0.25;

/// What the move stick says of a teleport this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Aimed {
    /// Nothing: the stick is at rest.
    Rest,
    /// Pointing, with the marker's arrow turned this far to the left of
    /// the way the arc points (radians).
    Pointing(f32),
    /// Let go, with the arrow turned this far: move there.
    LetGo(f32),
}

/// The move stick, as a teleport's pointing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Aim {
    /// While pointing: the arrow's turn.
    pointing: Option<f32>,
}

impl Aim {
    /// Follows the move stick at `stick` (right and forward positive).
    /// Pushing it forward starts pointing; round its rim it turns the
    /// arrow (straight on with the stick forward, to the left with it
    /// left, about-face with it pulled back); back in the middle it's
    /// let go.
    pub(crate) fn step(&mut self, stick: [f32; 2]) -> Aimed {
        let [x, y] = stick.map(|axis| if axis.is_finite() { axis } else { 0.0 });
        let pushed = x.hypot(y);
        match self.pointing {
            None => {
                if y >= AIM_AT {
                    self.pointing = Some(0.0);
                    Aimed::Pointing(0.0)
                } else {
                    Aimed::Rest
                }
            }
            Some(turn) if pushed < AIM_LET_GO => {
                self.pointing = None;
                Aimed::LetGo(turn)
            }
            Some(turn) => {
                // On its way back to the middle the stick's direction
                // means nothing: the arrow keeps the turn it had.
                let turn = if pushed >= AIM_AT {
                    (-x).atan2(y)
                } else {
                    turn
                };
                self.pointing = Some(turn);
                Aimed::Pointing(turn)
            }
        }
    }

    /// Stops pointing without moving anywhere.
    pub(crate) fn drop(&mut self) {
        self.pointing = None;
    }
}

/// A teleport's arc and marker, to draw: in the world, in units.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pointed {
    /// The arc, from the hand to where it ends.
    pub path: Vec<Vec3>,
    /// Where it ends: where the feet would stand.
    pub point: Vec3,
    /// The way the wearer would face there (radians about +Y, 0 toward
    /// -Z, growing to the left).
    pub facing: f32,
    /// Whether they can go there. The marker is red when they can't.
    pub open: bool,
}

/// How fast a teleport's arc leaves the hand, in metres a second, and how
/// fast it drops: thrown level from the shoulder it comes down about 5 m
/// out, and aimed up a little it reaches 10.
const ARC_SPEED: f32 = 9.5;
const ARC_DROP: f32 = 9.8;

/// How long a blink takes to fade out and to fade in again, in seconds.
const BLINK_OUT: f32 = 0.08;
const BLINK_IN: f32 = 0.14;

/// A dash covers this many metres a second, taking no less and no more
/// than these seconds.
const DASH_SPEED: f32 = 28.0;
const DASH_SECONDS: (f32, f32) = (0.08, 0.3);

/// How fast the vignette closes in and opens, as shares a second.
const VIGNETTE_IN: f32 = 9.0;
const VIGNETTE_OUT: f32 = 4.0;

/// The view starts to fade this far before the head reaches a wall, in
/// metres (the eyes see through anything nearer than they can focus),
/// and is black this far on.
const WALL_NEAR: f32 = 0.12;
const WALL_BLACK: f32 = 0.2;

/// A head lower than this share of its tallest is crouching, and higher
/// than the second it has stood up again.
const CROUCHED: f32 = 0.72;
const STOOD: f32 = 0.78;
/// Nobody's standing eye height is under this, in metres: a wearer who
/// started low isn't taken for one this short.
const SHORTEST: f32 = 1.2;
/// How long a head has to stay higher than it has been for most of that
/// to count as how tall the wearer stands, in seconds.
const GROWN: f32 = 1.0;

/// A blink under way: where to, facing which way, and how long it has
/// run.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Blink {
    to: Vec3,
    facing: f32,
    clock: f32,
    /// The body has been stood there (the fade is on its way back in).
    there: bool,
}

/// The wearer's head and pointing hand this frame, in the room (metres).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Tracked {
    pub head: (Vec3, Quat),
    /// The move hand's controller, where it aims: the arc leaves it, and
    /// hand-steered walking goes the way it points. `None` without one
    /// (bare hands, or a keyboard): the head stands in.
    pub pointer: Option<(Vec3, Quat)>,
    /// Whether the head's height is above the room's floor.
    pub floor_level: bool,
}

/// The wearer's movement: their settings, and what the sticks are in the
/// middle of.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Mover {
    pub settings: Settings,
    turner: Turner,
    aim: Aim,
    blink: Option<Blink>,
    /// The teleport being pointed, to draw.
    pointed: Option<Pointed>,
    /// How far the vignette is closed in, 0 to 1, before its strength.
    closing: f32,
    /// How far the head is into a wall, as a fade.
    walled: f32,
    /// The tallest the head has been, in metres, and whether the wearer
    /// crouches now.
    tallest: f32,
    crouched: bool,
    /// A buzz for the move hand's controller, until the host takes it:
    /// seconds and strength.
    buzz: Option<(f32, f32)>,
    /// Where a teleport stood the body, until the host takes it (a
    /// game's `XRService.Teleported`).
    landed: Option<Vec3>,
    /// The game moves its player itself (`XRService.MovementEnabled`
    /// false): the sticks neither move nor turn the wearer.
    off: bool,
}

impl Mover {
    pub(crate) fn new(settings: Settings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    /// The teleport being pointed, to draw this frame.
    pub(crate) fn pointed(&self) -> Option<&Pointed> {
        self.pointed.as_ref()
    }

    /// What is laid over the wearer's eyes this frame: how far the
    /// vignette is closed in, and how far the view is faded to black
    /// (both 0 to 1).
    pub(crate) fn shade(&self) -> (f32, f32) {
        let strength = match self.settings.vignette {
            Vignette::Off => 0.0,
            Vignette::Light => 0.6,
            Vignette::Strong => 1.0,
        };
        let blink = self.blink.map_or(0.0, |blink| {
            if blink.there {
                1.0 - (blink.clock - BLINK_OUT) / BLINK_IN
            } else {
                blink.clock / BLINK_OUT
            }
        });
        (
            self.closing * strength,
            blink.max(self.walled).clamp(0.0, 1.0),
        )
    }

    /// A buzz the move hand's controller owes the wearer (a teleport
    /// arriving, a snap turn): seconds and strength, once.
    pub(crate) fn take_buzz(&mut self) -> Option<(f32, f32)> {
        self.buzz.take()
    }

    /// Whether a teleport stood the body somewhere that hasn't been taken
    /// yet ([`Mover::take_landed`]).
    pub(crate) fn has_landed(&self) -> bool {
        self.landed.is_some()
    }

    /// Where a teleport stood the body's feet, once.
    pub(crate) fn take_landed(&mut self) -> Option<Vec3> {
        self.landed.take()
    }

    /// Turns the sticks' moving and turning on or off. Turned off, a
    /// teleport being pointed is dropped; one on its way still arrives.
    pub(crate) fn set_enabled(&mut self, on: bool) {
        if !on && !self.off {
            self.aim.drop();
            self.pointed = None;
        }
        self.off = !on;
    }

    /// Drops a teleport being pointed without going there (a bare hand
    /// opened flat as it let go, `bare_moves.rs`).
    pub(crate) fn drop_teleport(&mut self) {
        self.aim.drop();
        self.pointed = None;
    }

    /// Takes changed settings (the game menu's VR page, or a script).
    /// A teleport being pointed is dropped when the way to move changes.
    pub(crate) fn set(&mut self, settings: Settings) {
        if settings.mode != self.settings.mode {
            self.aim.drop();
            self.pointed = None;
        }
        self.settings = settings;
    }

    /// Before the character controllers step, `seconds` after the last
    /// frame: the wearer's own steps walk the body ([`rig::walk`]), the
    /// turn stick (`turn`, right positive) turns them, and the move stick
    /// (`motion`'s, as the input map's `Move` gave it) points a teleport
    /// or walks. `motion` leaves as the controllers should have it: no
    /// walking on the stick while it points, crouched while the wearer
    /// crouches.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step(
        &mut self,
        rig: &mut Option<Rig>,
        tracked: Option<Tracked>,
        motion: &mut MoveInput,
        turn: f32,
        characters: &mut Controllers,
        world: &mut World,
        assets: &Assets,
        seconds: f32,
    ) {
        let head = tracked.map(|tracked| tracked.head);
        let free = rig::walk(rig, head, characters, world, assets);
        self.pointed = None;
        // The game moves its player itself: the sticks are only its
        // gamepad's.
        let turn = if self.off { 0.0 } else { turn };
        if self.off {
            motion.stick = [0.0, 0.0];
            motion.forward = false;
            motion.back = false;
            motion.left = false;
            motion.right = false;
        }
        let (Some(rig), Some(tracked)) = (rig.as_mut(), tracked) else {
            self.aim.drop();
            self.blink = None;
            self.walled = 0.0;
            self.ease(false, seconds);
            return;
        };
        let (head, orientation) = tracked.head;

        let (angle, mut passing) = self.turner.step(&self.settings, turn, seconds);
        if angle != 0.0 {
            rig.turn_by(angle);
            let (yaw, pitch) = rig.gaze(orientation);
            characters.look(world, yaw, pitch);
            if !passing {
                self.buzz = Some((0.02, 0.25));
            }
        }

        motion.crouch |= self.crouching(tracked, seconds);

        let stick = motion.stick;
        match self.settings.mode {
            MoveMode::Teleport => {
                // The stick points; it doesn't walk.
                motion.stick = [0.0, 0.0];
                motion.forward = false;
                motion.back = false;
                motion.left = false;
                motion.right = false;
                if free && self.blink.is_none() {
                    self.point(rig, tracked, stick, characters, world, assets);
                } else {
                    self.aim.drop();
                }
            }
            MoveMode::Smooth => {
                self.aim.drop();
                let walking = stick[0].hypot(stick[1]) >= DEAD
                    || motion.forward
                    || motion.back
                    || motion.left
                    || motion.right;
                passing |= walking && free;
                if self.settings.steer == Steer::Hand
                    && let Some((_, hand)) = tracked.pointer
                    && let (Some(hand), Some(looked)) = (
                        heading(hand * Vec3::NEG_Z),
                        heading(orientation * Vec3::NEG_Z),
                    )
                {
                    // Forward on the stick is the way the hand points,
                    // not the way the eyes look.
                    let (sin, cos) = (hand - looked).sin_cos();
                    motion.stick = [
                        stick[0] * cos - stick[1] * sin,
                        stick[0] * sin + stick[1] * cos,
                    ];
                }
            }
        }
        self.blink(rig, orientation, characters, world, seconds);
        let gliding = rig.gliding(seconds);
        self.ease(passing || gliding, seconds);

        // The head, where the room now puts it, against the walls. Not
        // on its way to the body in a dash, when it's meant to be apart.
        let standing = characters.standing(world).filter(|_| !gliding);
        self.walled = standing.map_or(0.0, |standing| {
            let feet = Vec3::new(standing.feet.x, standing.feet.y, standing.feet.z);
            let room = rig.room(feet, tracked.floor_level, self.settings.seated);
            let at = room.place(head);
            let past = characters.head_past(
                world,
                assets,
                Vector3::new(at.x, at.y, at.z),
                WALL_NEAR * UNITS_PER_METRE,
            );
            (past / (WALL_BLACK * UNITS_PER_METRE)).clamp(0.0, 1.0)
        });
    }

    /// Whether the wearer crouches for real: their head well under the
    /// tallest it has been. Only where heights are above the floor, and
    /// never sitting down.
    fn crouching(&mut self, tracked: Tracked, seconds: f32) -> bool {
        let height = tracked.head.0.y;
        if !tracked.floor_level || self.settings.seated || !height.is_finite() {
            self.crouched = false;
            return false;
        }
        if self.tallest == 0.0 {
            self.tallest = height.max(SHORTEST);
        } else if height > self.tallest {
            // Taller takes standing there a moment: a hop, or a headset
            // lifted over the head, isn't how tall its wearer stands.
            let seconds = if seconds.is_finite() {
                seconds.max(0.0)
            } else {
                0.0
            };
            self.tallest += (height - self.tallest) * (1.0 - (-seconds / GROWN).exp());
        }
        let share = height / self.tallest;
        if share < CROUCHED {
            self.crouched = true;
        } else if share > STOOD {
            self.crouched = false;
        }
        self.crouched
    }

    /// Teleport's pointing: follows the move stick, throws the arc while
    /// it points, and goes where it landed when it's let go.
    fn point(
        &mut self,
        rig: &mut Rig,
        tracked: Tracked,
        stick: [f32; 2],
        characters: &mut Controllers,
        world: &mut World,
        assets: &Assets,
    ) {
        let (turn, let_go) = match self.aim.step(stick) {
            Aimed::Rest => return,
            Aimed::Pointing(turn) => (turn, false),
            Aimed::LetGo(turn) => (turn, true),
        };
        let Some(standing) = characters.standing(world) else {
            self.aim.drop();
            return;
        };
        let feet = Vec3::new(standing.feet.x, standing.feet.y, standing.feet.z);
        let room = rig.room(feet, tracked.floor_level, self.settings.seated);
        // From the hand on the stick; without a controller, from under
        // the chin, the way the head looks.
        let (from, turned) = tracked.pointer.unwrap_or_else(|| {
            let (head, orientation) = tracked.head;
            (head - Vec3::Y * 0.25, orientation)
        });
        let origin = room.place(from);
        let along = room.facing(turned) * Vec3::NEG_Z;
        let velocity = along * (ARC_SPEED * UNITS_PER_METRE);
        let landing = characters.arc_landing(
            world,
            assets,
            Vector3::new(origin.x, origin.y, origin.z),
            Vector3::new(velocity.x, velocity.y, velocity.z),
            ARC_DROP * UNITS_PER_METRE,
            self.settings.reach.clamp(REACH.0, REACH.1) * UNITS_PER_METRE,
        );
        let Some(landing) = landing else {
            self.aim.drop();
            return;
        };
        let glam = |point: Vector3| Vec3::new(point.x, point.y, point.z);
        // The arrow starts the way the arc points (or the head looks,
        // pointing straight down), turned by the stick.
        let ahead = heading(along)
            .or_else(|| heading(room.facing(tracked.head.1) * Vec3::NEG_Z))
            .unwrap_or(0.0);
        let facing = ahead + turn;
        let to = glam(landing.point);
        if !let_go {
            self.pointed = Some(Pointed {
                path: landing.path.into_iter().map(glam).collect(),
                point: to,
                facing,
                open: landing.open,
            });
            return;
        }
        if !landing.open {
            return;
        }
        match self.settings.arrive {
            Arrive::Blink => {
                self.blink = Some(Blink {
                    to,
                    facing,
                    clock: 0.0,
                    there: false,
                });
            }
            Arrive::Dash => {
                let moved = to - feet;
                if arrive(rig, tracked.head.1, to, facing, characters, world) {
                    let seconds = (moved.length() / UNITS_PER_METRE / DASH_SPEED)
                        .clamp(DASH_SECONDS.0, DASH_SECONDS.1);
                    rig.glide(moved, seconds);
                    self.buzz = Some((0.04, 0.4));
                    self.landed = Some(to);
                }
            }
        }
    }

    /// Moves a blink on: out, the body stood there, and in again.
    fn blink(
        &mut self,
        rig: &mut Rig,
        orientation: Quat,
        characters: &mut Controllers,
        world: &mut World,
        seconds: f32,
    ) {
        let Some(blink) = &mut self.blink else {
            return;
        };
        blink.clock += if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            BLINK_OUT + BLINK_IN
        };
        if !blink.there && blink.clock >= BLINK_OUT {
            blink.there = true;
            // The fade in starts from black, however long the frame was.
            blink.clock = BLINK_OUT;
            if arrive(rig, orientation, blink.to, blink.facing, characters, world) {
                self.buzz = Some((0.04, 0.4));
                self.landed = Some(blink.to);
            } else {
                self.blink = None;
            }
        } else if blink.there && blink.clock >= BLINK_OUT + BLINK_IN {
            self.blink = None;
        }
    }

    /// Closes the vignette in while the world is `passing`, and opens it
    /// after.
    fn ease(&mut self, passing: bool, seconds: f32) {
        let seconds = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
        self.closing = if passing {
            (self.closing + VIGNETTE_IN * seconds).min(1.0)
        } else {
            (self.closing - VIGNETTE_OUT * seconds).max(0.0)
        };
    }
}

/// Stands the body at `to` and turns the wearer, whose head is turned
/// `orientation` in the room, to face `facing` in the world. False when
/// the body couldn't be moved.
fn arrive(
    rig: &mut Rig,
    orientation: Quat,
    to: Vec3,
    facing: f32,
    characters: &mut Controllers,
    world: &mut World,
) -> bool {
    if !characters.stand_at(world, Vector3::new(to.x, to.y, to.z)) {
        return false;
    }
    rig.landed(to.y);
    let (looked, _) = rig.gaze(orientation);
    rig.turn_by(facing - looked);
    let (yaw, pitch) = rig.gaze(orientation);
    characters.look(world, yaw, pitch);
    true
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

    use super::super::rig::tests::{game, part};
    use super::*;

    const FRAME: f32 = 1.0 / 72.0;

    /// A wearer standing in the middle of their room, looking down its
    /// -Z.
    const HEAD: (Vec3, Quat) = (Vec3::new(0.0, 1.7, 0.0), Quat::IDENTITY);

    /// A game being played: `rig::tests::game`'s floor, wall across -Z
    /// and character, and a wearer moving in it.
    struct Play {
        world: World,
        characters: Controllers,
        rig: Option<Rig>,
        mover: Mover,
        assets: Assets,
    }

    impl Play {
        fn new(settings: Settings) -> Self {
            let (world, _) = game();
            let mut play = Self {
                world,
                characters: Controllers::default(),
                rig: None,
                mover: Mover::new(settings),
                assets: Assets::default(),
            };
            // A few frames standing still: the wearer has the body.
            for _ in 0..3 {
                play.frame(HEAD, None, [0.0, 0.0], 0.0, FRAME);
            }
            play
        }

        /// A frame, `seconds` long, with the head at `head` in the room,
        /// the move hand's controller aiming as `pointer`, the move stick
        /// at `stick` and the turn stick at `turn`. Gives back the input
        /// the controllers stepped with.
        fn frame(
            &mut self,
            head: (Vec3, Quat),
            pointer: Option<(Vec3, Quat)>,
            stick: [f32; 2],
            turn: f32,
            seconds: f32,
        ) -> MoveInput {
            let mut motion = MoveInput {
                stick,
                ..MoveInput::default()
            };
            let tracked = Tracked {
                head,
                pointer,
                floor_level: true,
            };
            self.mover.step(
                &mut self.rig,
                Some(tracked),
                &mut motion,
                turn,
                &mut self.characters,
                &mut self.world,
                &self.assets,
                seconds,
            );
            self.characters
                .step(&mut self.world, &self.assets, motion, seconds);
            let standing = self.characters.standing(&self.world).unwrap();
            self.rig
                .as_mut()
                .unwrap()
                .settle(standing.feet.y, standing.grounded, seconds);
            motion
        }

        fn feet(&self) -> Vec3 {
            let standing = self.characters.standing(&self.world).unwrap();
            Vec3::new(standing.feet.x, standing.feet.y, standing.feet.z)
        }

        fn room(&self) -> super::super::Room {
            self.rig
                .unwrap()
                .room(self.feet(), true, self.mover.settings.seated)
        }

        /// The way the wearer looks in the world, as a heading.
        fn looks(&self) -> f32 {
            heading(self.room().facing(HEAD.1) * Vec3::NEG_Z).unwrap()
        }

        /// A controller held at the wearer's side, aiming level along
        /// the world's `heading`.
        fn aiming(&self, heading: f32) -> Option<(Vec3, Quat)> {
            let turn = self.room().facing(Quat::IDENTITY);
            Some((
                Vec3::new(0.2, 1.3, -0.2),
                turn.inverse() * Quat::from_rotation_y(heading),
            ))
        }
    }

    /// The same angle, between -π and π.
    fn wrapped(angle: f32) -> f32 {
        (angle + PI).rem_euclid(2.0 * PI) - PI
    }

    #[test]
    fn the_settings_are_kept_and_what_a_file_says_wrongly_is_as_new() {
        let new = Settings::default();
        assert_eq!(new.mode, MoveMode::Teleport);
        assert_eq!((new.turn, new.snap_degrees), (TurnMode::Snap, 45.0));
        assert_eq!(Settings::from_json("not json"), new);
        let chosen = Settings {
            mode: MoveMode::Smooth,
            arrive: Arrive::Dash,
            reach: 5.0,
            steer: Steer::Hand,
            turn: TurnMode::Smooth,
            snap_degrees: 30.0,
            turn_speed: 200.0,
            vignette: Vignette::Strong,
            move_hand: Hand::Right,
            seated: true,
            hand_guides: false,
        };
        assert_eq!(Settings::from_json(&chosen.to_json()), chosen);
        // A file from before the hand guides keeps them on.
        assert!(Settings::from_json(r#"{"seated": true}"#).hand_guides);
        // Each value stands alone: one wrong one doesn't lose the rest.
        let mixed = Settings::from_json(
            r#"{"move": "Fly", "turn": "Smooth", "reach": 900, "snap_degrees": "wide"}"#,
        );
        assert_eq!(mixed.mode, MoveMode::Teleport);
        assert_eq!(mixed.turn, TurnMode::Smooth);
        assert_eq!(mixed.reach, 20.0);
        assert_eq!(mixed.snap_degrees, 45.0);

        let folder =
            std::env::temp_dir().join(format!("axcenity-vr-{}", axcenity_platform::process_id()));
        let _ = fs::remove_dir_all(&folder);
        assert_eq!(Settings::load(Some(&folder)), new, "none saved");
        chosen.save(Some(&folder));
        assert_eq!(Settings::load(Some(&folder)), chosen);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_flick_snaps_one_turn_and_a_held_stick_turns_smoothly() {
        let mut settings = Settings::default();
        let mut turner = Turner::default();
        // To the right is a turn to the right: the heading falls.
        let (angle, passing) = turner.step(&settings, 0.8, FRAME);
        assert!((angle + FRAC_PI_4).abs() < 1e-6 && !passing, "{angle}");
        // Held over, it turns no more; nor on its way back.
        assert_eq!(turner.step(&settings, 1.0, FRAME).0, 0.0);
        assert_eq!(turner.step(&settings, 0.4, FRAME).0, 0.0);
        // From the middle, the other way.
        assert_eq!(turner.step(&settings, 0.1, FRAME).0, 0.0);
        let (angle, _) = turner.step(&settings, -0.9, FRAME);
        assert!((angle - FRAC_PI_4).abs() < 1e-6);
        // A nudge isn't a flick.
        turner.step(&settings, 0.0, FRAME);
        assert_eq!(turner.step(&settings, 0.5, FRAME).0, 0.0);

        settings.turn = TurnMode::Smooth;
        settings.turn_speed = 120.0;
        let (angle, passing) = turner.step(&settings, 1.0, 0.5);
        assert!((angle + 60f32.to_radians()).abs() < 1e-5 && passing);
        assert_eq!(turner.step(&settings, 0.1, 0.5), (0.0, false));
        let (half, _) = turner.step(&settings, -(DEAD + (1.0 - DEAD) * 0.5), 0.5);
        assert!((half - 30f32.to_radians()).abs() < 1e-4, "{half}");
    }

    #[test]
    fn the_move_stick_points_turns_the_arrow_and_lets_go() {
        let mut aim = Aim::default();
        assert_eq!(aim.step([0.0, 0.0]), Aimed::Rest);
        // Sideways or back doesn't start it; forward does.
        assert_eq!(aim.step([0.9, 0.0]), Aimed::Rest);
        assert_eq!(aim.step([0.0, -0.9]), Aimed::Rest);
        assert_eq!(aim.step([0.0, 0.7]), Aimed::Pointing(0.0));
        // Round the rim to the left: the arrow turns left with it.
        let Aimed::Pointing(turn) = aim.step([-0.9, 0.0]) else {
            panic!("still pointing");
        };
        assert!((turn - FRAC_PI_2).abs() < 1e-6);
        // Pulled back, about-face.
        let Aimed::Pointing(turn) = aim.step([0.0, -0.9]) else {
            panic!("still pointing");
        };
        assert!((turn.abs() - PI).abs() < 1e-6);
        // On its way back to the middle the arrow keeps its turn...
        assert_eq!(aim.step([0.3, 0.2]), Aimed::Pointing(turn));
        // ...and in the middle it's let go with it.
        assert_eq!(aim.step([0.05, 0.0]), Aimed::LetGo(turn));
        assert_eq!(aim.step([0.0, 0.0]), Aimed::Rest);
    }

    #[test]
    fn a_blink_stands_the_wearer_where_they_pointed_facing_the_arrows_way() {
        let mut play = Play::new(Settings::default());
        let start = play.feet();
        // Pointing level along +X (a heading of -90 degrees), away from
        // the wall.
        let pointer = play.aiming(-FRAC_PI_2);
        let motion = play.frame(HEAD, pointer, [0.0, 1.0], 0.0, FRAME);
        // The stick points; the body doesn't walk on it.
        assert_eq!(motion.stick, [0.0, 0.0]);
        let pointed = play.mover.pointed().unwrap().clone();
        assert!(pointed.open, "{pointed:?}");
        // Thrown level from 1.3 m at 9.5 m/s it lands about 4.9 m out.
        let out = (pointed.point.x - start.x) / UNITS_PER_METRE;
        assert!((4.3..5.5).contains(&out), "{out} m");
        assert!(pointed.point.y.abs() < 1e-3 && (pointed.point.z - start.z).abs() < 1.5);
        assert!(wrapped(pointed.facing + FRAC_PI_2).abs() < 1e-3);
        assert!(pointed.path.len() > 5);
        assert_eq!(play.feet(), start, "pointing moves nobody");
        assert_eq!(play.mover.shade(), (0.0, 0.0));

        // The stick round to the left turns the arrow a quarter left of
        // the arc: toward -Z.
        play.frame(HEAD, pointer, [-1.0, 0.0], 0.0, FRAME);
        let facing = play.mover.pointed().unwrap().facing;
        assert!(wrapped(facing).abs() < 1e-3, "{facing}");

        // Let go: the view fades out, the body is stood there, and the
        // view fades in.
        play.frame(HEAD, pointer, [0.0, 0.0], 0.0, 0.03);
        assert!(play.mover.pointed().is_none());
        let (_, fade) = play.mover.shade();
        assert!(fade > 0.2 && fade < 1.0, "{fade}");
        assert_eq!(play.feet(), start, "not before it's dark");
        play.frame(HEAD, pointer, [0.0, 0.0], 0.0, 0.06);
        assert_eq!(play.mover.shade().1, 1.0);
        let there = play.feet();
        assert!((there - pointed.point).length() < 0.2, "{there}");
        assert_eq!(play.mover.take_buzz(), Some((0.04, 0.4)));
        play.frame(HEAD, pointer, [0.0, 0.0], 0.0, 0.07);
        let (_, fade) = play.mover.shade();
        assert!(fade > 0.2 && fade < 0.8, "{fade}");
        play.frame(HEAD, pointer, [0.0, 0.0], 0.0, 0.1);
        assert_eq!(play.mover.shade(), (0.0, 0.0));
        // Their head is over the body, and they face the arrow's way.
        let head = play.room().place(HEAD.0);
        assert!((head.x - there.x).hypot(head.z - there.z) < 1e-3);
        assert!(wrapped(play.looks()).abs() < 1e-3, "{}", play.looks());
        // A few more frames and the body stands there on the ground.
        for _ in 0..5 {
            play.frame(HEAD, pointer, [0.0, 0.0], 0.0, FRAME);
        }
        let standing = play.characters.standing(&play.world).unwrap();
        assert!(standing.grounded && (play.feet() - there).length() < 0.1);
    }

    #[test]
    fn a_bare_hands_pinch_teleports_and_opening_it_flat_stays_put() {
        use super::super::bare::BareHand;
        use super::super::bare_moves::{BareMoves, DECIDE, Gesturing};

        let mut play = Play::new(Settings {
            arrive: Arrive::Dash,
            ..Settings::default()
        });
        let start = play.feet();
        let (from, turn) = play.aiming(-FRAC_PI_2).unwrap();
        let hand = |pinched: bool, flat: bool| Gesturing {
            hand: BareHand {
                from,
                turn,
                pinch: if pinched { 1.0 } else { 0.0 },
                pinched,
                runtime_ray: false,
            },
            on_panel: false,
            flat,
        };
        // As `Vr::walk` hands the gestures to the mover.
        let frame = |play: &mut Play, moves: &mut BareMoves, gesturing: Gesturing| {
            let sticks = moves.step(
                Some(gesturing),
                None,
                Some((MoveMode::Teleport, TurnMode::Snap)),
                HEAD.1,
                FRAME,
            );
            if sticks.cancel {
                play.mover.drop_teleport();
            }
            play.frame(
                HEAD,
                sticks.pointer.or(Some((from, turn))),
                sticks.moving.unwrap(),
                0.0,
                FRAME,
            );
        };

        // Opened flat as it lets go: the arc goes and nobody moves.
        let mut moves = BareMoves::default();
        frame(&mut play, &mut moves, hand(true, false));
        assert!(play.mover.pointed().is_some_and(|pointed| pointed.open));
        frame(&mut play, &mut moves, hand(false, false));
        assert!(play.mover.pointed().is_some(), "waits for a flat hand");
        frame(&mut play, &mut moves, hand(false, true));
        assert!(play.mover.pointed().is_none());
        for _ in 0..30 {
            frame(&mut play, &mut moves, hand(false, true));
        }
        assert!((play.feet() - start).length() < 0.05, "stayed put");

        // Let go and left relaxed: after the wait, they go.
        frame(&mut play, &mut moves, hand(true, false));
        let pointed = play.mover.pointed().unwrap().clone();
        for _ in 0..(DECIDE / FRAME).ceil() as usize + 1 {
            frame(&mut play, &mut moves, hand(false, false));
        }
        assert!(play.mover.take_landed().is_some());
        assert!((play.feet() - pointed.point).length() < 0.2);
    }

    #[test]
    fn a_dash_glides_the_view_to_where_the_body_already_stands() {
        let mut play = Play::new(Settings {
            arrive: Arrive::Dash,
            ..Settings::default()
        });
        let start = play.room().place(HEAD.0);
        let pointer = play.aiming(-FRAC_PI_2);
        play.frame(HEAD, pointer, [0.0, 1.0], 0.0, FRAME);
        let to = play.mover.pointed().unwrap().point;
        // Let go: the body is there in the same frame, and the view has
        // only set off, the vignette closing in.
        play.frame(HEAD, pointer, [0.0, 0.0], 0.0, FRAME);
        assert!((play.feet() - to).length() < 0.2);
        let head = play.room().place(HEAD.0);
        let gone = (head.x - start.x) / (to.x - start.x);
        assert!(gone > 0.0 && gone < 0.3, "{gone} of the way");
        assert!(play.mover.shade().0 > 0.0);
        assert_eq!(play.mover.shade().1, 0.0, "a dash doesn't fade");
        // 4.9 m at 28 m/s is under 0.2 s: a steady glide, then there.
        let mut last = gone;
        for _ in 0..6 {
            play.frame(HEAD, pointer, [0.0, 0.0], 0.0, FRAME);
            let head = play.room().place(HEAD.0);
            let gone = (head.x - start.x) / (to.x - start.x);
            assert!(gone > last, "{gone} after {last}");
            last = gone;
        }
        for _ in 0..12 {
            play.frame(HEAD, pointer, [0.0, 0.0], 0.0, FRAME);
        }
        let head = play.room().place(HEAD.0);
        assert!((head.x - to.x).abs() < 0.05 && (head.z - to.z).abs() < 0.05);
        // And the vignette opens again.
        for _ in 0..30 {
            play.frame(HEAD, pointer, [0.0, 0.0], 0.0, FRAME);
        }
        assert_eq!(play.mover.shade(), (0.0, 0.0));
    }

    #[test]
    fn nobody_teleports_onto_a_wall_or_out_of_reach() {
        let mut play = Play::new(Settings::default());
        let start = play.feet();
        // Straight at the wall across -Z, 8 units off.
        let at_wall = play.aiming(0.0);
        play.frame(HEAD, at_wall, [0.0, 1.0], 0.0, FRAME);
        let pointed = play.mover.pointed().unwrap().clone();
        assert!(!pointed.open && (pointed.point.z + 8.0).abs() < 1e-3);
        for _ in 0..20 {
            play.frame(HEAD, at_wall, [0.0, 0.0], 0.0, FRAME);
        }
        assert!((play.feet() - start).length() < 1e-3);
        assert_eq!(play.mover.shade().1, 0.0);

        // The open floor, with a reach shorter than the arc.
        play.mover.settings.reach = 3.0;
        let pointer = play.aiming(-FRAC_PI_2);
        play.frame(HEAD, pointer, [0.0, 1.0], 0.0, FRAME);
        assert!(!play.mover.pointed().unwrap().open);

        // A body scripts hold points nothing at all.
        let controller = play
            .world
            .descendants(play.world.workspace())
            .into_iter()
            .find(|id| {
                play.world.get(*id).unwrap().class()
                    == axcenity_core::ClassName::ThirdPersonController
            })
            .unwrap();
        play.world
            .set_property(
                controller,
                "Movement",
                axcenity_core::Value::String("Flying".into()),
            )
            .unwrap();
        play.frame(HEAD, pointer, [0.0, 0.0], 0.0, FRAME);
        play.frame(HEAD, pointer, [0.0, 1.0], 0.0, FRAME);
        assert!(play.mover.pointed().is_none());
    }

    #[test]
    fn smooth_walks_on_the_stick_the_way_the_head_or_the_hand_points() {
        let mut play = Play::new(Settings {
            mode: MoveMode::Smooth,
            ..Settings::default()
        });
        let start = play.feet();
        let looks = play.looks();
        // Forward on the stick walks the way the wearer looks, and the
        // vignette closes in while the world goes by.
        let mut motion = MoveInput::default();
        for _ in 0..18 {
            motion = play.frame(HEAD, None, [0.0, 1.0], 0.0, FRAME);
        }
        assert_eq!(motion.stick, [0.0, 1.0]);
        let walked = play.feet() - start;
        let ahead = Vec3::new(-looks.sin(), 0.0, -looks.cos());
        assert!(walked.dot(ahead) > 3.0 && walked.cross(ahead).length() < 1e-2);
        assert!(play.mover.pointed().is_none());
        let (vignette, fade) = play.mover.shade();
        assert!(
            (vignette - 0.6).abs() < 1e-6 && fade == 0.0,
            "light: {vignette}"
        );
        play.mover.settings.vignette = Vignette::Strong;
        assert_eq!(play.mover.shade().0, 1.0);
        play.mover.settings.vignette = Vignette::Off;
        assert_eq!(play.mover.shade().0, 0.0);
        play.mover.settings.vignette = Vignette::Light;
        // Standing still it opens again.
        for _ in 0..30 {
            play.frame(HEAD, None, [0.0, 0.0], 0.0, FRAME);
        }
        assert_eq!(play.mover.shade(), (0.0, 0.0));

        // Hand steered, with the hand pointing a quarter to the left of
        // the eyes: forward on the stick is to the left.
        play.mover.settings.steer = Steer::Hand;
        let hand = Some((Vec3::new(-0.2, 1.3, -0.2), Quat::from_rotation_y(FRAC_PI_2)));
        let motion = play.frame(HEAD, hand, [0.0, 1.0], 0.0, FRAME);
        assert!((motion.stick[0] + 1.0).abs() < 1e-5 && motion.stick[1].abs() < 1e-5);
        // Without a controller the head steers.
        let motion = play.frame(HEAD, None, [0.0, 1.0], 0.0, FRAME);
        assert_eq!(motion.stick, [0.0, 1.0]);
    }

    #[test]
    fn a_teleport_says_once_where_it_stood_the_wearer() {
        let mut play = Play::new(Settings::default());
        let pointer = play.aiming(-FRAC_PI_2);
        play.frame(HEAD, pointer, [0.0, 1.0], 0.0, FRAME);
        let pointed = play.mover.pointed().unwrap().point;
        assert_eq!(play.mover.take_landed(), None, "pointing isn't landing");
        play.frame(HEAD, pointer, [0.0, 0.0], 0.0, 0.03);
        assert_eq!(play.mover.take_landed(), None, "not before it's dark");
        play.frame(HEAD, pointer, [0.0, 0.0], 0.0, 0.06);
        let landed = play.mover.take_landed().expect("the teleport arrived");
        assert!((landed - pointed).length() < 0.2, "{landed} for {pointed}");
        assert_eq!(play.mover.take_landed(), None, "said once");
    }

    #[test]
    fn with_movement_off_the_sticks_move_and_turn_nobody() {
        // Teleport: the stick points nothing, and a turn flick is kept.
        let mut play = Play::new(Settings::default());
        let start = play.feet();
        let looked = play.looks();
        let pointer = play.aiming(-FRAC_PI_2);
        play.frame(HEAD, pointer, [0.0, 1.0], 0.0, FRAME);
        assert!(play.mover.pointed().is_some());
        play.mover.set_enabled(false);
        assert!(
            play.mover.pointed().is_none(),
            "what was pointed is dropped"
        );
        for _ in 0..10 {
            let motion = play.frame(HEAD, pointer, [0.0, 1.0], 1.0, FRAME);
            assert_eq!(motion.stick, [0.0, 0.0]);
        }
        assert!(play.mover.pointed().is_none());
        assert!((play.feet() - start).length() < 1e-3);
        assert!(wrapped(play.looks() - looked).abs() < 1e-4);
        assert_eq!(play.mover.take_buzz(), None);
        assert_eq!(play.mover.take_landed(), None);

        // Smooth: the stick walks nobody either.
        let mut play = Play::new(Settings {
            mode: MoveMode::Smooth,
            ..Settings::default()
        });
        let start = play.feet();
        play.mover.set_enabled(false);
        for _ in 0..20 {
            play.frame(HEAD, None, [0.0, 1.0], 0.0, FRAME);
        }
        assert!((play.feet() - start).length() < 1e-3);
        // Turned on again, it walks.
        play.mover.set_enabled(true);
        for _ in 0..20 {
            play.frame(HEAD, None, [0.0, 1.0], 0.0, FRAME);
        }
        assert!((play.feet() - start).length() > 0.5);
    }

    #[test]
    fn the_turn_stick_turns_the_wearer_on_the_spot() {
        let mut play = Play::new(Settings::default());
        // Standing a step from the middle of the room, so a turn about
        // anywhere else would move the eyes.
        let head = (Vec3::new(0.4, 1.7, -0.3), Quat::IDENTITY);
        for _ in 0..40 {
            play.frame(head, None, [0.0, 0.0], 0.0, FRAME);
        }
        let before = play.room().place(head.0);
        let looked = play.looks();
        play.frame(head, None, [0.0, 0.0], 1.0, FRAME);
        let after = play.room().place(head.0);
        assert!((after - before).length() < 1e-3, "{before} to {after}");
        assert!(wrapped(play.looks() - looked + FRAC_PI_4).abs() < 1e-4);
        // A snap is a tick in the hand, and no vignette.
        assert_eq!(play.mover.take_buzz(), Some((0.02, 0.25)));
        assert_eq!(play.mover.shade(), (0.0, 0.0));
        // The character's camera looks the new way: the keys walk it.
        let view = play.characters.view(&play.world).unwrap();
        assert!(wrapped(view.orientation.y.to_radians() - play.looks()).abs() < 1e-3);

        // Smooth turning closes the vignette in while it turns.
        play.mover.settings.turn = TurnMode::Smooth;
        let looked = play.looks();
        for _ in 0..36 {
            play.frame(head, None, [0.0, 0.0], -1.0, FRAME);
        }
        let turned = wrapped(play.looks() - looked);
        assert!((turned - 60f32.to_radians()).abs() < 0.02, "{turned}");
        assert!(play.mover.shade().0 > 0.5);
        let after = play.room().place(head.0);
        assert!((after - before).length() < 1e-2);
    }

    #[test]
    fn crouching_for_real_crouches_the_character_unless_seated() {
        let mut play = Play::new(Settings::default());
        let low = (Vec3::new(0.0, 1.0, 0.0), Quat::IDENTITY);
        let motion = play.frame(low, None, [0.0, 0.0], 0.0, FRAME);
        assert!(motion.crouch);
        // Half way up isn't up yet (no flutter at the edge)...
        let half = (Vec3::new(0.0, 1.28, 0.0), Quat::IDENTITY);
        assert!(play.frame(half, None, [0.0, 0.0], 0.0, FRAME).crouch);
        // ...standing is.
        assert!(!play.frame(HEAD, None, [0.0, 0.0], 0.0, FRAME).crouch);
        // Sitting down, a low head is only a low chair, and the eyes
        // are a standing character's.
        let mut seated = Play::new(Settings {
            seated: true,
            ..Settings::default()
        });
        assert!(!seated.frame(low, None, [0.0, 0.0], 0.0, FRAME).crouch);
        let eyes = seated.room().place(HEAD.0);
        let standing = super::super::EYE_HEIGHT * UNITS_PER_METRE;
        assert!((eyes.y - standing).abs() < 1e-3, "{eyes}");
    }

    #[test]
    fn a_head_through_a_wall_sees_black_and_one_at_a_table_doesnt() {
        let mut play = Play::new(Settings::default());
        let workspace = play.world.workspace();
        // A table to the wearer's right, up to their waist.
        part(
            &mut play.world,
            workspace,
            Vector3::new(4.0, 2.6, 4.0),
            Vector3::new(4.0, 1.3, 0.0),
        );
        let looks = play.looks();
        let toward = |heading: f32, metres: f32| {
            // A head `metres` from the room's middle along the world's
            // `heading`, for a room turned as this one is.
            let turn = heading - looks;
            (
                Vec3::new(-turn.sin() * metres, 1.7, -turn.cos() * metres),
                Quat::IDENTITY,
            )
        };
        // Leaning out over the table (it starts 2 units, 0.7 m, away).
        for step in 1..=10 {
            play.frame(
                toward(-FRAC_PI_2, step as f32 * 0.1),
                None,
                [0.0; 2],
                0.0,
                FRAME,
            );
        }
        assert!(play.feet().x < 1.2, "the table stops the body");
        assert_eq!(play.mover.shade().1, 0.0, "but not the eyes");
        // Back, then on toward the wall across -Z (8 units, 2.8 m, off).
        for step in (0..10).rev() {
            play.frame(
                toward(-FRAC_PI_2, step as f32 * 0.1),
                None,
                [0.0; 2],
                0.0,
                FRAME,
            );
        }
        let mut fades = Vec::new();
        for step in 1..=32 {
            play.frame(toward(0.0, step as f32 * 0.1), None, [0.0; 2], 0.0, FRAME);
            fades.push(play.mover.shade().1);
        }
        // Clear until the head nears the wall, black once it's in it.
        assert_eq!(fades[20], 0.0, "2.1 m along");
        assert!(fades[26] > 0.0 && fades[26] < 1.0, "2.7 m: {}", fades[26]);
        assert_eq!(fades[31], 1.0, "3.2 m, through the wall");
        assert!(play.feet().z > -7.5, "the body waits at the wall");
    }
}
