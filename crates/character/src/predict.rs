//! What prediction needs from the controllers (multiplayer readiness
//! MP6a, `docs/architecture/networking.md`): each step of the character
//! that takes input, as it was taken (a [`Drive`]), so the server can take
//! the same step from the player's input; a step driven from one; and a
//! character's [`CharacterState`], to read and to put back, so a device
//! can rewind its character to where the server had it and take its
//! steps since again.

use axcenity_assets::Assets;
use axcenity_core::{InstanceId, Value, Vector3, World};

use crate::{Body, Controllers, Eye, Fall, Limits, MoveInput, SKIN, set_crouch, wall_heights};

/// One step of a character as its device took it: the keys, the camera's
/// turn (radians) the keys walk by, how long the step was, and whether the
/// camera was at the eyes (a third-person one zoomed all the way in), when
/// the character faces the camera's turn at once instead of turning toward
/// the way it walks. Mouse look and zoom are the camera's, not the
/// character's, and stay out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drive {
    pub input: MoveInput,
    pub yaw: f32,
    pub seconds: f32,
    pub eyes: bool,
}

/// Where a character is and how it moves, as prediction compares and puts
/// it back: the middle of its feet, which way its first part faces
/// (`Orientation.Y`, degrees), how fast it rises (units a second, up
/// positive; while it swims, how fast it swims up), and whether it
/// stands, has been in the air, crouches, and swims (AP1d), and how it
/// climbs (AP2d).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CharacterState {
    pub feet: Vector3,
    pub facing: f32,
    pub rising: f32,
    pub grounded: bool,
    pub airborne: bool,
    pub crouched: bool,
    pub swimming: bool,
    /// How it moved across the ground at its last step, and its jump's
    /// state (AP2b's movement feel: momentum, coyote time, the jump
    /// buffer, jumps in the air, a jump that letting go cuts short).
    pub feel: FeelState,
    /// What it holds on to (a ladder, a wall or a ledge), and how long
    /// before it may grab again (AP2d).
    pub climb: ClimbState,
}

/// The part of a [`CharacterState`] climbing, ledges, wall jumps and
/// slope slides (AP2d) keep between steps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClimbState {
    /// While it climbs, hangs or mantles: what it holds.
    pub hold: Option<crate::climb::Hold>,
    /// A wall jump's fading kick, units a second across the ground.
    pub kick: [f32; 2],
    /// While it slides down a steep slope, how fast across the ground.
    pub slide: Option<[f32; 2]>,
    /// While it slides along the ground from a run (`RunSlide`), how fast
    /// across the ground.
    pub run_slide: Option<[f32; 2]>,
    /// While it vaults a wall at a run (`vault.rs`), the course it's on.
    pub vault: Option<crate::vault::Vault>,
    /// While it takes a landing from high up (`landing.rs`): a roll or a
    /// hard landing.
    pub landing: Option<crate::landing::Recovery>,
    /// Seconds before it may grab again.
    pub regrab: f32,
}

/// The part of a [`CharacterState`] the movement feel settings (AP2b)
/// keep between steps. All default for a character that never jumped or
/// walked.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FeelState {
    /// Units a second across the ground, x and z.
    pub run: [f32; 2],
    /// Seconds since it last stood on the ground.
    pub since_ground: f32,
    /// Seconds a pressed Jump is kept for yet.
    pub buffer: f32,
    /// Jumps since it last stood on the ground.
    pub jumps: u8,
    /// Jump held at its last step.
    pub held: bool,
    /// Rising from a jump that letting go cuts short.
    pub cut: bool,
    /// Seconds Run has been held while running on the ground, which
    /// builds a run into a sprint (`SprintSpeed`).
    pub sprint: f32,
}

impl CharacterState {
    /// Whether `other` is this, but for differences no one would see.
    pub fn matches(&self, other: &CharacterState) -> bool {
        let gap = Vector3::new(
            self.feet.x - other.feet.x,
            self.feet.y - other.feet.y,
            self.feet.z - other.feet.z,
        );
        let facing = crate::wrap_angle((self.facing - other.facing).to_radians()).abs();
        gap.x.abs() <= 0.01
            && gap.y.abs() <= 0.01
            && gap.z.abs() <= 0.01
            && (self.rising - other.rising).abs() <= 0.05
            && facing <= 0.01
            && self.grounded == other.grounded
            && self.crouched == other.crouched
            && self.swimming == other.swimming
            && (self.feel.run[0] - other.feel.run[0]).abs() <= 0.05
            && (self.feel.run[1] - other.feel.run[1]).abs() <= 0.05
            && (self.feel.since_ground - other.feel.since_ground).abs() <= 0.01
            && (self.feel.buffer - other.feel.buffer).abs() <= 0.01
            && self.feel.jumps == other.feel.jumps
            && self.feel.held == other.feel.held
            && self.feel.cut == other.feel.cut
            && (self.feel.sprint - other.feel.sprint).abs() <= 0.01
            && match (self.climb.hold, other.climb.hold) {
                (Some(a), Some(b)) => {
                    a.kind == b.kind
                        && (a.wall[0] - b.wall[0]).abs() <= 0.05
                        && (a.wall[1] - b.wall[1]).abs() <= 0.05
                        && (a.top - b.top).abs() <= 0.01
                }
                (a, b) => a.is_none() && b.is_none(),
            }
            && (self.climb.regrab - other.climb.regrab).abs() <= 0.01
            && (self.climb.kick[0] - other.climb.kick[0]).abs() <= 0.05
            && (self.climb.kick[1] - other.climb.kick[1]).abs() <= 0.05
            && [
                (self.climb.slide, other.climb.slide),
                (self.climb.run_slide, other.climb.run_slide),
            ]
            .into_iter()
            .all(|pair| match pair {
                (Some(a), Some(b)) => (a[0] - b[0]).abs() <= 0.05 && (a[1] - b[1]).abs() <= 0.05,
                (a, b) => a.is_none() && b.is_none(),
            })
            && match (self.climb.vault, other.climb.vault) {
                (Some(a), Some(b)) => a
                    .to_array()
                    .iter()
                    .zip(b.to_array())
                    .all(|(a, b)| (a - b).abs() <= 0.01),
                (a, b) => a.is_none() && b.is_none(),
            }
            && match (self.climb.landing, other.climb.landing) {
                (Some(a), Some(b)) => a
                    .to_array()
                    .iter()
                    .zip(b.to_array())
                    .all(|(a, b)| (a - b).abs() <= 0.05),
                (a, b) => a.is_none() && b.is_none(),
            }
    }
}

impl Controllers {
    /// The step [`step`](Self::step) took of the character that takes
    /// input, since the last call: its controller and how it was driven
    /// (the jump and crouch it used, scripts' included).
    pub fn take_drive(&mut self) -> Option<(InstanceId, Drive)> {
        self.driven.take()
    }

    /// One step of controller `id`'s character, driven as `drive` says,
    /// as if it took input: the server's step of a player's character
    /// from their device's input, and a device's step again after a
    /// rewind. Seats aren't sat on here, and landings are queued as
    /// [`step`](Self::step) queues them.
    pub fn drive(&mut self, world: &mut World, assets: &Assets, id: InstanceId, drive: Drive) {
        let Some(eye) = Eye::of(world, id) else {
            return;
        };
        let eye = if drive.eyes { Eye::Eyes } else { eye };
        let dt = if drive.seconds.is_finite() && drive.seconds > 0.0 {
            drive.seconds
        } else {
            0.0
        };
        let yaw = if drive.yaw.is_finite() {
            drive.yaw
        } else {
            0.0
        };
        let mut input = drive.input;
        input.look_dx = 0.0;
        input.look_dy = 0.0;
        input.zoom = 0.0;
        let [x, y] = input.stick;
        input.stick = if x.is_finite() && y.is_finite() {
            [x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0)]
        } else {
            [0.0, 0.0]
        };
        // The Game Console's noclip is this device's own character's,
        // never a step taken for another device or taken again.
        let noclip = std::mem::take(&mut self.noclip);
        self.move_character(world, assets, id, Some((yaw, eye)), input, dt);
        self.noclip = noclip;
        self.driven = None;
    }

    /// [`drive`](Self::drive) again for a step already taken once: the
    /// landing it may cause was heard the first time.
    pub fn drive_again(
        &mut self,
        world: &mut World,
        assets: &Assets,
        id: InstanceId,
        drive: Drive,
    ) {
        let landings = self.landings.len();
        self.drive(world, assets, id, drive);
        self.landings.truncate(landings);
    }

    /// Controller `id`'s character as it is now; `None` without a body.
    pub fn state(&self, world: &World, id: InstanceId) -> Option<CharacterState> {
        let body = Body::read(world, id)?;
        let fall = self.falls.get(&id).copied().unwrap_or_default();
        Some(CharacterState {
            feet: Vector3::new(body.pivot_x, body.feet_y, body.pivot_z),
            facing: facing(world, &body).unwrap_or(0.0),
            rising: fall.velocity,
            grounded: fall.grounded,
            airborne: fall.airborne,
            crouched: self.crouches.contains_key(&id),
            swimming: fall.swimming,
            feel: FeelState {
                run: fall.run,
                since_ground: fall.since_ground,
                buffer: fall.buffer,
                jumps: fall.jumps,
                held: fall.held,
                cut: fall.cut,
                sprint: fall.sprint,
            },
            climb: ClimbState {
                hold: fall.climb,
                kick: fall.kick,
                slide: fall.slide,
                run_slide: fall.run_slide,
                vault: fall.vault,
                landing: fall.landing,
                regrab: fall.regrab,
            },
        })
    }

    /// Puts controller `id`'s character as `state` says: crouched or not,
    /// turned, moved, and rising or standing.
    pub fn set_state(
        &mut self,
        world: &mut World,
        assets: &Assets,
        id: InstanceId,
        state: &CharacterState,
    ) {
        set_crouch(world, assets, id, &mut self.crouches, state.crouched);
        let Some(mut body) = Body::read(world, id) else {
            return;
        };
        if let Some(now) = facing(world, &body)
            && state.facing.is_finite()
        {
            let base = *self.facing.entry(id).or_insert(now.to_radians());
            let face = state.facing.to_radians() - base;
            if self.turn(world, &body, id, face)
                && let Some(turned) = Body::read(world, id)
            {
                body = turned;
            }
        }
        let feet = state.feet;
        if crate::finite(feet) {
            body.shift(
                world,
                feet.x - body.pivot_x,
                feet.y - body.feet_y,
                feet.z - body.pivot_z,
            );
        }
        self.falls.insert(
            id,
            Fall {
                velocity: if state.rising.is_finite() {
                    state.rising
                } else {
                    0.0
                },
                grounded: state.grounded,
                airborne: state.airborne,
                landed: None,
                swimming: state.swimming,
                run: if state.feel.run.iter().all(|v| v.is_finite()) {
                    state.feel.run
                } else {
                    [0.0, 0.0]
                },
                since_ground: finite_or_0(state.feel.since_ground),
                buffer: finite_or_0(state.feel.buffer),
                jumps: state.feel.jumps,
                held: state.feel.held,
                cut: state.feel.cut,
                sprint: finite_or_0(state.feel.sprint),
                climb: state.climb.hold.filter(|hold| {
                    let [x, z] = hold.wall;
                    x.is_finite() && z.is_finite() && x.hypot(z) > 1e-3 && hold.top.is_finite()
                }),
                regrab: finite_or_0(state.climb.regrab),
                kick: state.climb.kick.map(finite_or_0),
                slide: state.climb.slide.map(|v| v.map(finite_or_0)),
                run_slide: state.climb.run_slide.map(|v| v.map(finite_or_0)),
                vault: state.climb.vault.filter(crate::vault::Vault::sane),
                landing: state.climb.landing.filter(crate::landing::Recovery::sane),
            },
        );
    }

    /// Moves controller `id`'s character by `by` and nothing else (no
    /// collisions): a device easing its character toward where it should
    /// be after a correction.
    pub fn nudge(&mut self, world: &mut World, id: InstanceId, by: Vector3) {
        if let Some(mut body) = Body::read(world, id)
            && crate::finite(by)
        {
            body.shift(world, by.x, by.y, by.z);
        }
    }
}

/// Which way `body`'s first part faces: its `Orientation.Y`, in degrees.
fn facing(world: &World, body: &Body) -> Option<f32> {
    let first = *body.parts.first()?;
    world
        .get(first)?
        .property("Orientation")
        .and_then(Value::as_vector3)
        .map(|orientation| orientation.y)
        .filter(|y| y.is_finite())
}

fn finite_or_0(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

/// The heights controller `id`'s character probes the world at, where
/// it stands now (Shield Phase 11: a part none of them meets never stops
/// it, so the server's wall check looks at these too).
#[derive(Clone, Debug, PartialEq)]
pub struct ProbeHeights {
    /// Just over its feet: its landing rays look down from here.
    pub feet: f32,
    /// Just under the top of its head: its ceiling ray looks up from here.
    pub head: f32,
    /// Where it looks for walls as it walks: just over its feet (a low
    /// face it steps onto or stops at) and its wall rays over the step
    /// limit.
    pub walls: Vec<f32>,
    /// How far a crouch lowers its root's middle: a root that comes down
    /// no further than this may only have crouched (or slid from a run),
    /// its feet staying where they were.
    pub crouch: f32,
}

/// [`ProbeHeights`] for controller `id`. `None` without a body, or under
/// `CollisionMode` "Sweep", whose swept shape stops at whatever the body
/// meets.
pub fn probe_heights(world: &World, id: InstanceId) -> Option<ProbeHeights> {
    let body = Body::read(world, id)?;
    let limits = Limits::read(world, id);
    if limits.sweep {
        return None;
    }
    let feet = body.feet_y + SKIN;
    let mut walls = vec![feet];
    walls.extend(wall_heights(&body, &limits));
    // As `set_crouch` squashes it toward the feet.
    let crouched = crate::number(world, id, "CrouchHeight")
        .unwrap_or(3.0)
        .max(crate::MIN_CROUCH_HEIGHT)
        .min(body.height);
    let above = body
        .parts
        .first()
        .and_then(|&root| world.get(root)?.property("Position")?.as_vector3())
        .map_or(0.0, |root| (root.y - body.feet_y).max(0.0));
    let crouch = if body.height > 0.0 {
        above * (1.0 - crouched / body.height)
    } else {
        0.0
    };
    Some(ProbeHeights {
        feet,
        head: body.feet_y + body.height - SKIN,
        walls,
        crouch: if crouch.is_finite() { crouch } else { 0.0 },
    })
}
