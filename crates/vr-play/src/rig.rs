//! The player rig (VR play, VR3): where the wearer's room is in a game
//! with a character.
//!
//! The character's body is the wearer's. Each frame it is walked to under
//! the wearer's head (their own steps about the room, stopped by walls as
//! any walk is), and the room is placed by it: the spot of the room's
//! floor the body stands under goes where the body's feet are. Whatever
//! then moves the body (the keys or a stick, a fall, a platform, a
//! script's teleport, a respawn) carries the room, and the wearer, along.
//!
//! A head that walks on through a wall leaves its body behind at the
//! wall: the eyes go on, the body waits, and the view fades to black
//! (`moving.rs`).
//!
//! The wearer's sticks move the room too (VR5, `moving.rs`): turning
//! turns it about the body ([`Rig::turn_by`]), and a teleport that dashes
//! glides it to where the body already stands ([`Rig::glide`]).

use axcenity_assets::Assets;
use axcenity_character::Controllers;
use axcenity_core::World;
use axcenity_render::glam::{Quat, Vec3};

use super::{EYE_HEIGHT, Room, UNITS_PER_METRE, heading};

/// A head that moves further than this between two frames, in metres,
/// didn't walk there: the runtime re-centred the room (or tracking came
/// back somewhere else). The room moves with it, so nothing in the world
/// does.
const RECENTRED: f32 = 0.75;

/// How fast the room's floor comes level with ground the character
/// stepped onto, as a share of the gap a second: a stair is a short rise,
/// not a jolt.
const FLOOR_EASE: f32 = 14.0;

/// Ground further than this from the room's floor, in units, wasn't
/// stepped onto (a fall, a teleport, a respawn): the floor is there at
/// once.
const FLOOR_SNAP: f32 = 2.5;

/// A point of the room at floor height.
fn floor_under(point: Vec3) -> Vec3 {
    Vec3::new(point.x, 0.0, point.z)
}

/// Where the room is by the character's body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rig {
    /// The spot on the room's floor the body stands under, in metres.
    anchor: Vec3,
    /// The room's turn in the world, radians about +Y.
    turn: f32,
    /// The world height the room's floor is at, in units: the ground
    /// under the body, eased over steps.
    floor: f32,
    /// Where the head was at the last frame, on the room's floor.
    head: Vec3,
    /// The head's last known heading in the room (kept while it looks
    /// straight up or down).
    heading: f32,
    /// How high the head was when the wearer took the body, in metres:
    /// a seated wearer's sitting height.
    sat: f32,
    /// A dash under way: how far the room still is from the body's place,
    /// in units of the world, and how much of the dash is left (1 to 0).
    glide: (Vec3, f32),
    /// How long that dash takes, in seconds.
    glide_seconds: f32,
}

impl Rig {
    /// The rig for a wearer whose head is at `head` in the room, turned
    /// `orientation`, taking the body that stands with its feet at world
    /// height `feet_y`: they stand where it stands, facing the world's
    /// `facing` (radians about +Y, 0 toward -Z).
    pub(crate) fn start(head: Vec3, orientation: Quat, facing: f32, feet_y: f32) -> Self {
        let looked = heading(orientation * Vec3::NEG_Z).unwrap_or(0.0);
        Self {
            anchor: floor_under(head),
            turn: facing - looked,
            floor: feet_y,
            head: floor_under(head),
            heading: looked,
            sat: head.y,
            glide: (Vec3::ZERO, 0.0),
            glide_seconds: 0.0,
        }
    }

    /// Turns the room `angle` radians to the left about the body: a turn
    /// on the stick. The wearer, standing over the body, turns on the
    /// spot.
    pub(crate) fn turn_by(&mut self, angle: f32) {
        if angle.is_finite() {
            self.turn = (self.turn + angle).rem_euclid(std::f32::consts::TAU);
        }
    }

    /// The body was stood somewhere else at world height `feet_y` (a
    /// teleport): the room's floor is there at once.
    pub(crate) fn landed(&mut self, feet_y: f32) {
        if feet_y.is_finite() {
            self.floor = feet_y;
        }
    }

    /// Starts a dash: the body has just been moved by `moved` (units of
    /// the world), and the room follows it there over `seconds` rather
    /// than at once.
    pub(crate) fn glide(&mut self, moved: Vec3, seconds: f32) {
        if moved.is_finite() && seconds > 0.0 {
            self.glide = (-moved, 1.0);
            self.glide_seconds = seconds;
        }
    }

    /// Moves a dash on by `seconds`, and says whether one is under way.
    pub(crate) fn gliding(&mut self, seconds: f32) -> bool {
        if self.glide.1 <= 0.0 {
            return false;
        }
        let step = if seconds.is_finite() && self.glide_seconds > 0.0 {
            seconds.max(0.0) / self.glide_seconds
        } else {
            1.0
        };
        self.glide.1 = (self.glide.1 - step).max(0.0);
        true
    }

    /// The wearer's own steps: how far the body has to walk across the
    /// world's ground, in units along x and z, to be under a head now at
    /// `head`.
    pub(crate) fn steps(&mut self, head: Vec3) -> (f32, f32) {
        let head = floor_under(head);
        let jump = head - self.head;
        if jump.length() > RECENTRED {
            self.anchor += jump;
        }
        self.head = head;
        let walk = Quat::from_rotation_y(self.turn) * (head - self.anchor) * UNITS_PER_METRE;
        (walk.x, walk.z)
    }

    /// The body walked `(dx, dz)` units of those steps: that much of the
    /// room's floor has passed under it.
    pub(crate) fn walked(&mut self, dx: f32, dz: f32) {
        let passed = Quat::from_rotation_y(-self.turn) * Vec3::new(dx, 0.0, dz);
        self.anchor += passed / UNITS_PER_METRE;
    }

    /// The way the wearer looks in the world, for a head turned
    /// `orientation` in the room: round (radians about +Y, 0 toward -Z,
    /// growing to the left) and up.
    pub(crate) fn gaze(&mut self, orientation: Quat) -> (f32, f32) {
        let forward = orientation * Vec3::NEG_Z;
        if let Some(looked) = heading(forward) {
            self.heading = looked;
        }
        (self.turn + self.heading, forward.y.clamp(-1.0, 1.0).asin())
    }

    /// Follows the ground under the body, now at world height `feet_y`,
    /// `seconds` after the last frame: eased while it stands (`grounded`)
    /// and the ground is a step away, at once in the air and after
    /// anything further.
    pub(crate) fn settle(&mut self, feet_y: f32, grounded: bool, seconds: f32) {
        if !feet_y.is_finite() {
            return;
        }
        let gap = feet_y - self.floor;
        if !grounded || gap.abs() > FLOOR_SNAP || !seconds.is_finite() {
            self.floor = feet_y;
        } else {
            self.floor += gap * (1.0 - (-FLOOR_EASE * seconds.max(0.0)).exp());
        }
    }

    /// The room in the world for a body whose feet are at `feet`.
    /// `floor_level` says the headset's heights are above the floor.
    /// A `seated` wearer's head is lifted to where a standing one's is:
    /// sitting as they sat when they took the body, their eyes are the
    /// character's.
    pub(crate) fn room(&self, feet: Vec3, floor_level: bool, seated: bool) -> Room {
        Room {
            ground: Vec3::new(feet.x, self.floor, feet.z) + self.glide.0 * self.glide.1,
            turn: Quat::from_rotation_y(self.turn),
            floor: self.anchor,
            lift: if seated {
                EYE_HEIGHT - self.sat
            } else if floor_level {
                0.0
            } else {
                EYE_HEIGHT
            },
        }
    }
}

/// Before the character controllers step: the wearer's own steps about
/// the room since the last frame walk the body of the character that
/// takes input (walls stop it), and its camera turns to their gaze, so
/// the keys and a stick walk the way they look. `head` is their head in
/// the room, where it was last tracked. Without such a character there's
/// no rig, and nothing to walk. True when the body is the wearer's to
/// move: false while something holds it (a seat, a ragdoll, a script).
pub(crate) fn walk(
    rig: &mut Option<Rig>,
    head: Option<(Vec3, Quat)>,
    characters: &mut Controllers,
    world: &mut World,
    assets: &Assets,
) -> bool {
    let Some(standing) = characters.standing(world) else {
        *rig = None;
        return false;
    };
    let Some((position, orientation)) = head else {
        return false;
    };
    let rig = rig.get_or_insert_with(|| {
        // The wearer takes the body facing the way the game's camera
        // starts.
        let facing = characters
            .view(world)
            .map_or(0.0, |view| view.orientation.y.to_radians());
        log::info!("the VR wearer is the game's character");
        Rig::start(position, orientation, facing, standing.feet.y)
    });
    let (dx, dz) = rig.steps(position);
    let walked = characters.walk_by(world, assets, dx, dz);
    if let Some((dx, dz)) = walked {
        rig.walked(dx, dz);
    }
    let (yaw, pitch) = rig.gaze(orientation);
    characters.look(world, yaw, pitch);
    walked.is_some()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::f32::consts::FRAC_PI_2;

    use axcenity_character::MoveInput;
    use axcenity_core::{ClassName, InstanceId, Value, Vector3};

    use super::*;

    const FRAME: f32 = 1.0 / 72.0;

    pub(crate) fn part(
        world: &mut World,
        parent: InstanceId,
        size: Vector3,
        position: Vector3,
    ) -> InstanceId {
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(parent)).unwrap();
        world
            .set_property(part, "Anchored", Value::Bool(true))
            .unwrap();
        world
            .set_property(part, "Size", Value::Vector3(size))
            .unwrap();
        world
            .set_property(part, "Position", Value::Vector3(position))
            .unwrap();
        part
    }

    /// A wide floor with its top at y = 0, a wall across -Z whose near
    /// face is at z = -8, and a character 2 wide and 5 tall standing at
    /// the middle.
    pub(crate) fn game() -> (World, InstanceId) {
        let mut world = World::new();
        let workspace = world.workspace();
        part(
            &mut world,
            workspace,
            Vector3::new(80.0, 1.0, 80.0),
            Vector3::new(0.0, -0.5, 0.0),
        );
        part(
            &mut world,
            workspace,
            Vector3::new(40.0, 10.0, 1.0),
            Vector3::new(0.0, 5.0, -8.5),
        );
        let model = world.create(ClassName::Model).unwrap();
        world.set_parent(model, Some(workspace)).unwrap();
        let body = part(
            &mut world,
            model,
            Vector3::new(2.0, 5.0, 2.0),
            Vector3::new(0.0, 2.5, 0.0),
        );
        let controller = world.create(ClassName::ThirdPersonController).unwrap();
        world.set_parent(controller, Some(model)).unwrap();
        world
            .set_property(controller, "WalkSpeed", Value::Number(16.0))
            .unwrap();
        (world, body)
    }

    /// A frame of the game with the wearer's head at `head` in the room
    /// and `input` on the keys: the head in the world after it, and the
    /// middle of the body's feet.
    fn frame(
        world: &mut World,
        characters: &mut Controllers,
        rig: &mut Option<Rig>,
        head: (Vec3, Quat),
        input: MoveInput,
    ) -> (Vec3, Vec3) {
        let assets = Assets::default();
        walk(rig, Some(head), characters, world, &assets);
        characters.step(world, &assets, input, FRAME);
        let standing = characters.standing(world).unwrap();
        let feet = Vec3::new(standing.feet.x, standing.feet.y, standing.feet.z);
        let rig = rig.as_mut().unwrap();
        rig.settle(standing.feet.y, standing.grounded, FRAME);
        (rig.room(feet, true, false).place(head.0), feet)
    }

    #[test]
    fn walking_about_the_room_walks_the_character_about_the_game() {
        let (mut world, _) = game();
        let mut characters = Controllers::default();
        let mut rig = None;
        let level = Quat::IDENTITY;
        let start = Vec3::new(0.3, 1.7, -0.2);
        let idle = MoveInput::default();
        // A few frames standing still: the head is over the body, its
        // own height above the floor.
        let mut seen = Vec3::ZERO;
        for _ in 0..5 {
            (seen, _) = frame(&mut world, &mut characters, &mut rig, (start, level), idle);
        }
        assert!(
            near(seen, Vec3::new(0.0, 1.7 * UNITS_PER_METRE, 0.0)),
            "{seen}"
        );
        // A metre and a half forward over a second, and a metre to the
        // right: the eyes move exactly that far in the world, and the
        // body is under them.
        let to = start + Vec3::new(1.0, 0.0, -1.5);
        let mut feet = Vec3::ZERO;
        for i in 1..=72 {
            let head = start.lerp(to, i as f32 / 72.0);
            (seen, feet) = frame(&mut world, &mut characters, &mut rig, (head, level), idle);
        }
        let expected = Vec3::new(1.0, 1.7, -1.5) * UNITS_PER_METRE;
        assert!(near(seen, expected), "{seen}");
        assert!(near(feet, Vec3::new(expected.x, 0.0, expected.z)), "{feet}");
    }

    #[test]
    fn a_wall_stops_the_body_and_the_keys_walk_the_way_the_wearer_looks() {
        let (mut world, _) = game();
        let mut characters = Controllers::default();
        let mut rig = None;
        let level = Quat::IDENTITY;
        let start = Vec3::new(0.0, 1.7, 0.0);
        let idle = MoveInput::default();
        frame(&mut world, &mut characters, &mut rig, (start, level), idle);
        // Four metres forward is 11.4 units: through the wall at 8.
        let to = start + Vec3::new(0.0, 0.0, -4.0);
        let (mut seen, mut feet) = (Vec3::ZERO, Vec3::ZERO);
        for i in 1..=144 {
            let head = start.lerp(to, i as f32 / 144.0);
            (seen, feet) = frame(&mut world, &mut characters, &mut rig, (head, level), idle);
        }
        // The body is 2 deep: it waits a unit short of the wall. The
        // head went on where the wearer walked.
        assert!(feet.z < -6.5 && feet.z > -7.05, "{feet}");
        assert!((seen.z + 4.0 * UNITS_PER_METRE).abs() < 1e-2, "{seen}");
        // Back in the room, they're together again where they started.
        for i in 1..=144 {
            let head = to.lerp(start, i as f32 / 144.0);
            (seen, feet) = frame(&mut world, &mut characters, &mut rig, (head, level), idle);
        }
        assert!(
            near(seen, Vec3::new(0.0, 1.7 * UNITS_PER_METRE, 0.0)),
            "{seen}"
        );
        assert!(near(feet, Vec3::ZERO), "{feet}");
        // Looking to the left (the world's -X) and holding forward for
        // half a second walks 8 units that way, and takes the wearer
        // along without a step of their own.
        let left = Quat::from_rotation_y(FRAC_PI_2);
        let forward = MoveInput {
            forward: true,
            ..MoveInput::default()
        };
        for _ in 0..36 {
            (seen, feet) = frame(
                &mut world,
                &mut characters,
                &mut rig,
                (start, left),
                forward,
            );
        }
        assert!((feet.x + 8.0).abs() < 0.05 && feet.z.abs() < 1e-3, "{feet}");
        assert!(near(seen, feet + Vec3::Y * 1.7 * UNITS_PER_METRE), "{seen}");
    }

    #[test]
    fn a_game_without_a_character_has_no_rig() {
        let mut world = World::new();
        let mut characters = Controllers::default();
        let mut rig = Some(Rig::start(Vec3::ZERO, Quat::IDENTITY, 0.0, 0.0));
        let head = Some((Vec3::ZERO, Quat::IDENTITY));
        walk(
            &mut rig,
            head,
            &mut characters,
            &mut world,
            &Assets::default(),
        );
        assert_eq!(rig, None);
    }

    fn near(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-3
    }

    /// A wearer 1 m right of and 2 m behind the room's middle, eyes
    /// 1.6 m up, facing the room's -X, taking a body that faces the
    /// world's +X.
    fn started() -> (Rig, Vec3, Quat) {
        let head = Vec3::new(1.0, 1.6, 2.0);
        let turned = Quat::from_rotation_y(FRAC_PI_2);
        (Rig::start(head, turned, -FRAC_PI_2, 3.0), head, turned)
    }

    #[test]
    fn the_wearer_starts_over_the_body_facing_its_way() {
        let (mut rig, head, turned) = started();
        assert_eq!(rig.steps(head), (0.0, 0.0));
        let feet = Vec3::new(10.0, 3.0, 20.0);
        let room = rig.room(feet, true, false);
        // The head is over the feet, its real height up at the world's scale.
        let expected = feet + Vec3::Y * 1.6 * UNITS_PER_METRE;
        assert!(near(room.place(head), expected), "{}", room.place(head));
        assert!(near(room.facing(turned) * Vec3::NEG_Z, Vec3::X));
        let (yaw, pitch) = rig.gaze(turned);
        assert!((yaw + FRAC_PI_2).abs() < 1e-5 && pitch.abs() < 1e-5);
    }

    #[test]
    fn a_step_in_the_room_walks_the_body_and_the_room_stays_put() {
        let (mut rig, head, _) = started();
        // Half a metre the way the wearer faces: the room's -X, the
        // world's +X.
        let stepped = head + Vec3::new(-0.5, 0.0, 0.0);
        let (dx, dz) = rig.steps(stepped);
        assert!((dx - 0.5 * UNITS_PER_METRE).abs() < 1e-4 && dz.abs() < 1e-4);
        // The body walks all of it: the head is over the feet again, and
        // the spot where the wearer was is where it was in the world.
        let before = rig
            .room(Vec3::new(10.0, 3.0, 20.0), true, false)
            .place(head);
        rig.walked(dx, dz);
        let room = rig.room(Vec3::new(10.0 + dx, 3.0, 20.0 + dz), true, false);
        assert!(near(room.place(head), before));
        assert_eq!(rig.steps(stepped), (0.0, 0.0));
    }

    #[test]
    fn a_wall_holds_the_body_and_the_head_goes_on() {
        let (mut rig, head, _) = started();
        let stepped = head + Vec3::new(-0.5, 0.0, 0.0);
        let (dx, _) = rig.steps(stepped);
        // The body gets a fifth of the way.
        rig.walked(dx * 0.2, 0.0);
        let feet = Vec3::new(10.0 + dx * 0.2, 3.0, 20.0);
        let seen = rig.room(feet, true, false).place(stepped);
        // The head is the rest of the step past the body, and the body
        // still has that far to walk.
        assert!((seen.x - feet.x - dx * 0.8).abs() < 1e-3, "{seen}");
        let (left, _) = rig.steps(stepped);
        assert!((left - dx * 0.8).abs() < 1e-3);
    }

    #[test]
    fn what_moves_the_body_carries_the_wearer() {
        let (mut rig, head, _) = started();
        rig.steps(head);
        let at = |feet: Vec3| rig.room(feet, true, false).place(head);
        let moved = at(Vec3::new(14.0, 3.0, 13.0)) - at(Vec3::new(10.0, 3.0, 20.0));
        assert!(near(moved, Vec3::new(4.0, 0.0, -7.0)), "{moved}");
    }

    #[test]
    fn a_recentred_room_moves_nothing_in_the_world() {
        let (mut rig, head, _) = started();
        let feet = Vec3::new(10.0, 3.0, 20.0);
        let before = rig.room(feet, true, false).place(head);
        // The runtime puts the room's middle two metres away.
        let jumped = head + Vec3::new(2.0, 0.0, -1.0);
        assert_eq!(rig.steps(jumped), (0.0, 0.0));
        assert!(near(rig.room(feet, true, false).place(jumped), before));
    }

    #[test]
    fn a_stair_is_eased_onto_and_a_fall_is_followed_at_once() {
        let (mut rig, _, _) = started();
        // A step up of one unit, standing.
        rig.settle(4.0, true, 1.0 / 72.0);
        let risen = rig.room(Vec3::ZERO, true, false).ground.y;
        assert!(risen > 3.05 && risen < 3.5, "{risen}");
        for _ in 0..72 {
            rig.settle(4.0, true, 1.0 / 72.0);
        }
        assert!((rig.room(Vec3::ZERO, true, false).ground.y - 4.0).abs() < 1e-3);
        // Falling, and landing far below.
        rig.settle(3.2, false, 1.0 / 72.0);
        assert_eq!(rig.room(Vec3::ZERO, true, false).ground.y, 3.2);
        rig.settle(-40.0, true, 1.0 / 72.0);
        assert_eq!(rig.room(Vec3::ZERO, true, false).ground.y, -40.0);
    }

    #[test]
    fn looking_straight_up_keeps_the_way_the_wearer_faced() {
        let (mut rig, _, turned) = started();
        rig.gaze(turned);
        let up = Quat::from_rotation_x(FRAC_PI_2);
        let (yaw, pitch) = rig.gaze(up);
        assert!((yaw + FRAC_PI_2).abs() < 1e-5, "{yaw}");
        assert!((pitch - FRAC_PI_2).abs() < 1e-3, "{pitch}");
    }

    #[test]
    fn heights_from_where_the_head_started_stand_on_the_ground() {
        // No floor known: the headset's heights start at 0 at the head.
        let rig = Rig::start(Vec3::ZERO, Quat::IDENTITY, 0.0, 3.0);
        let seen = rig
            .room(Vec3::new(0.0, 3.0, 0.0), false, false)
            .place(Vec3::ZERO);
        assert!(near(
            seen,
            Vec3::new(0.0, 3.0 + EYE_HEIGHT * UNITS_PER_METRE, 0.0)
        ));
    }
}
