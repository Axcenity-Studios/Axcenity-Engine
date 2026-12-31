//! What a character's movement is doing this frame, and what other systems
//! may ask of it (Paul's 2026-12-25 movement brief).
//!
//! The character controller (`axcenity-character`) steps the body; every
//! other system reads a [`MoveFrame`] instead of the controller's own
//! state: the Humanoid picks animations from it, the anim crate's
//! post-animation pass (feet, hands, head, lean) ramps its IK by
//! [`MoveKind`] and phase, and combat refuses or changes attacks by it.
//! The frame is copied into `AnimatorState::movement` each frame, so code
//! that only sees the Animator can read it too.
//!
//! Combat and scripts don't move the body themselves: they hand the
//! controller a [`MoveRequest`] (slower, a limited turn, a lunge toward a
//! point) or an [`Interrupt`] (a stagger or a knockdown), and the
//! controller applies it inside its own step, through its own walls and
//! ground probes.

use crate::{InstanceId, Vector3};

/// What a character is doing, as its controller last stepped it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MoveKind {
    /// On the ground, not moving.
    #[default]
    Idle,
    Walk,
    Run,
    /// Crouched, not moving.
    Crouch,
    CrouchWalk,
    /// Sliding along the ground: a slide from a run (Crouch while
    /// running) or down a slope too steep to walk (`SlopeSlide`).
    Slide,
    /// Rising from a jump.
    Jump,
    /// Falling, after a jump's top or off an edge.
    Fall,
    /// Just met the ground after a fall.
    Land,
    /// A roll: out of a hard landing while moving, or a dodge.
    Roll,
    /// Over a low obstacle thin enough not to stand on, hands on its top.
    Vault,
    /// Up onto a ledge from the ground or a jump, hands on its top.
    Mantle,
    /// Pulling up from a hang onto the ledge held.
    ClimbUp,
    /// Hanging from a ledge by the hands, still.
    Hang,
    /// Hanging from a ledge and moving along it.
    Shimmy,
    /// On a ladder or a climbable wall.
    Climb,
    /// Kicked off a wall (`WallJump`), rising.
    WallJump,
    Swim,
    Seated,
    /// Thrown off balance by a hit: move input is ignored for a time
    /// ([`Interrupt`]).
    Stagger,
    /// Knocked to the ground by a hit, until it gets up ([`Interrupt`]).
    Down,
    /// A custom `Movement` mode: scripts move the body.
    Custom,
}

impl MoveKind {
    /// Its name, for messages and scripts.
    pub fn name(self) -> &'static str {
        match self {
            MoveKind::Idle => "Idle",
            MoveKind::Walk => "Walk",
            MoveKind::Run => "Run",
            MoveKind::Crouch => "Crouch",
            MoveKind::CrouchWalk => "CrouchWalk",
            MoveKind::Slide => "Slide",
            MoveKind::Jump => "Jump",
            MoveKind::Fall => "Fall",
            MoveKind::Land => "Land",
            MoveKind::Roll => "Roll",
            MoveKind::Vault => "Vault",
            MoveKind::Mantle => "Mantle",
            MoveKind::ClimbUp => "ClimbUp",
            MoveKind::Hang => "Hang",
            MoveKind::Shimmy => "Shimmy",
            MoveKind::Climb => "Climb",
            MoveKind::WallJump => "WallJump",
            MoveKind::Swim => "Swim",
            MoveKind::Seated => "Seated",
            MoveKind::Stagger => "Stagger",
            MoveKind::Down => "Down",
            MoveKind::Custom => "Custom",
        }
    }

    /// Whether the character's hands hold the world (a ledge, a ladder, an
    /// obstacle's top): attacks are refused, and hand IK goes to
    /// [`MoveFrame::ledge`].
    pub fn holds_on(self) -> bool {
        matches!(
            self,
            MoveKind::Vault
                | MoveKind::Mantle
                | MoveKind::ClimbUp
                | MoveKind::Hang
                | MoveKind::Shimmy
                | MoveKind::Climb
        )
    }

    /// Whether a hit has taken control away ([`Interrupt`]).
    pub fn interrupted(self) -> bool {
        matches!(self, MoveKind::Stagger | MoveKind::Down)
    }

    /// Whether the feet are on the ground.
    pub fn on_ground(self) -> bool {
        matches!(
            self,
            MoveKind::Idle
                | MoveKind::Walk
                | MoveKind::Run
                | MoveKind::Crouch
                | MoveKind::CrouchWalk
                | MoveKind::Slide
                | MoveKind::Land
                | MoveKind::Roll
        )
    }
}

/// A ledge or an obstacle top the character holds or goes over, in the
/// world, kept the same for the whole of a vault, mantle, climb up, hang
/// or shimmy (the hands stay on the edge throughout).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge {
    /// The part whose top it is.
    pub part: InstanceId,
    /// A point on the top edge, in front of the body's middle (where the
    /// hands go, half a shoulder apart along [`Ledge::along`]).
    pub edge: Vector3,
    /// The face below the edge's normal, flat (no Y) and of length 1,
    /// pointing toward the character.
    pub normal: Vector3,
    /// The way along the edge, flat and of length 1: `normal` crossed with
    /// up (the character's left as it faces the wall).
    pub along: Vector3,
    /// The top's height in the world (Y).
    pub top: f32,
    /// How far the top is over the character's feet when the move began.
    pub height: f32,
    /// How thick the obstacle is, front face to back: `Some` for one too
    /// thin to stand on (a vault goes over it), `None` for one deep enough.
    pub depth: Option<f32>,
    /// Where a vault comes down: the ground beyond the obstacle.
    pub land: Option<Vector3>,
    /// The share of the move after which the hands let go of it, where the
    /// move sets its own (a step over holds on until the other foot is
    /// down beyond); `None` keeps the kind's own.
    pub let_go: Option<f32>,
    /// How far onto the top from the edge the hands go, units, where the
    /// move sets it (a step over's hand goes most of the way across, so it
    /// can stay on the top as the body goes past); `None` keeps the hold's
    /// own, just past the edge.
    pub hand_in: Option<f32>,
    /// How far it is across the top from the edge to the far side, units,
    /// where the far side was found (however deep: [`Ledge::depth`] only
    /// says so for one too thin to stand on).
    pub across: Option<f32>,
}

/// One character's movement this frame ([`MoveKind`] and how far into it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoveFrame {
    pub kind: MoveKind,
    /// For moves that run a set course (Vault, Mantle, ClimbUp, Roll,
    /// Land, Slide, Stagger, Down): 0 when it began, 1 when it ends.
    /// `None` for ones that last as long as they're held (Walk, Hang).
    pub phase: Option<f32>,
    /// Seconds since this kind began.
    pub time: f32,
    /// How the body moved itself this step, units a second: a part it
    /// stands on carrying it (a train, a lift) doesn't count.
    pub velocity: Vector3,
    pub grounded: bool,
    /// What the hands hold or go over, while [`MoveKind::holds_on`].
    pub ledge: Option<Ledge>,
    /// Which way it goes across the ground next to where it faces, in
    /// radians: 0 straight ahead, positive to its left, ±π straight back.
    /// `None` while it stands (or creeps slower than half a unit a
    /// second), or when the controller doesn't turn the body.
    pub heading: Option<f32>,
    /// Going more back than ahead: set once [`heading`](Self::heading) is
    /// past [`BACK_FROM`] either way and kept until it comes back within
    /// [`BACK_UNTIL`], so a strafe straight to the side doesn't flicker
    /// between walking ahead and walking back.
    pub backward: bool,
}

/// How far (radians) a character's heading turns from straight ahead
/// before it counts as going backward (105°), and how close it comes back
/// before it no longer does (75°).
pub const BACK_FROM: f32 = 105.0 * std::f32::consts::PI / 180.0;
pub const BACK_UNTIL: f32 = 75.0 * std::f32::consts::PI / 180.0;

/// A lunge: the body goes to `to` over `seconds` through the controller's
/// own wall and ground probes, never further than `max_distance` in all,
/// and stops early where something is in the way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Warp {
    /// Where the feet go (its Y is ignored: the ground decides).
    pub to: Vector3,
    pub seconds: f32,
    pub max_distance: f32,
    /// A point to turn toward over the warp (with `AutoRotate`), such as a
    /// target's middle.
    pub face: Option<Vector3>,
}

/// What another system (combat, a script) asks of a character's movement
/// until it clears it ([`MoveRequest::default`] asks nothing).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveRequest {
    /// Times the walk, run and crouch speed; 1 changes nothing, 0 stands
    /// still. Clamped to 0..=2.
    pub speed_scale: f32,
    /// The fastest it may turn, degrees a second; `None` is its own
    /// `TurnSpeed`.
    pub turn_limit: Option<f32>,
    /// A lunge toward a point, used up as it goes.
    pub warp: Option<Warp>,
    /// Someone to square up to (with `AutoRotate`): it turns toward them
    /// under its `TurnSpeed` while it stands, or always (`while_moving`),
    /// walking backward or to the side rather than turning away.
    pub face: Option<Face>,
}

/// Who a [`MoveRequest`] keeps a character turned toward.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    /// The character (its Model) to face.
    pub target: InstanceId,
    /// If true it keeps facing them while it walks too (a guard held up).
    pub while_moving: bool,
}

impl Default for MoveRequest {
    fn default() -> Self {
        Self {
            speed_scale: 1.0,
            turn_limit: None,
            warp: None,
            face: None,
        }
    }
}

/// A hit takes control: any hold, vault or slide is dropped at once, move
/// input and jumps are ignored for `seconds`, and the frame reads `kind`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interrupt {
    /// [`MoveKind::Stagger`] or [`MoveKind::Down`]; anything else is read
    /// as Stagger.
    pub kind: MoveKind,
    pub seconds: f32,
    /// A knockback, units a second, given to the body as it begins (its Y
    /// lifts it off the ground).
    pub push: Vector3,
}
