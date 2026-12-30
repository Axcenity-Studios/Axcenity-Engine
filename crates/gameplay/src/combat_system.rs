//! Hand combat in the game (hand combat C2, `docs/scripting/api-combat.md`):
//! the `Fighter` a character carries, the player's keys for it, and the
//! step that plays its attacks, finds what each blow touches and deals the
//! damage and the reaction.
//!
//! The rules (combos, buffered presses, hit stop, blocks, parries) are
//! [`crate::combat`]'s. [`step_combat`] runs once a frame after physics:
//!
//! - On the device of the player whose character holds a Fighter
//!   `ControlledBy` "Player", pressing Primary attacks, holding it [`HEAVY_HOLD`] seconds
//!   asks for a heavy attack (a combo's heavy finisher, or the moveset's
//!   heavy attack from rest), and holding Block keeps the guard up. A
//!   device following a server sends these as [`ASK_REQUEST`]s; scripts
//!   call `Attack`, `HeavyAttack` and `Block`.
//! - On the server (or a game on one device), a Fighter `ControlledBy`
//!   "Computer" fights the nearest opponent with no script
//!   (`computer.rs`): it circles, steps in to attack and guards, by its
//!   `Skill`.
//! - The server (or a game on one device) moves each Fighter on. An attack
//!   plays its Animator state's clip as an AnimationTrack over the state
//!   machine, turns to the nearest opponent ahead and steps in
//!   (`AutoTarget`), and while its window is open sweeps the striking
//!   hand, foot or blade ([`axcenity_anim::strike`]) against every other
//!   character with a Health: its body's capsules where the last frame
//!   posed it, or its root part where nothing poses it (a dedicated
//!   server). Each character is struck once per attack.
//! - What a blow does is [`combat::resolve`]'s: a hit deals its damage
//!   through the Health (times `DamageScale`), freezes both for the
//!   weight's hit stop, stuns the other's Fighter, and plays a reaction (a
//!   ragdoll flinch or `HitReact` for a light blow, `HitReact`/`HitHead`
//!   and a stagger for heavier ones, `KnockedDown` then `GetUp` for a
//!   knockdown); a block takes it (a heavy blow breaks the guard); a parry
//!   makes the attacker recoil.
//!
//! The movement controller is told through its request (`set_request`:
//! slower and turning less while attacking or blocking, a lunge with a
//! turn toward the target) and interrupts (a stagger, a knockdown). Its
//! `Roll` makes a fighter untouchable. The Animator's `combat_weight`
//! eases to 1 while a fight move owns the pose, so animation's post-pass
//! keeps the feet planted and leaves the hands alone.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::Arc;

use axcenity_anim::body_capsules::{BodyCapsules, BodyPart, Capsule};
use axcenity_anim::files::Motion;
use axcenity_anim::strike::{self, StrikePath};
use axcenity_anim::{Animators, Side as BodySide, load_clip, ragdoll, read_state_machine};
use axcenity_assets::{Assets, Model, Slot};
use axcenity_character::Controllers;
use axcenity_core::input::InputMap;
use axcenity_core::locomotion::{Face, Interrupt, MoveKind, MoveRequest, Warp};
use axcenity_core::{ClassName, InstanceId, RagdollHit, Value, Vector3, World};
use axcenity_script::system;
use axcenity_script::{
    GameSystem, LuaInstance, PromptInput, RemoteValue, ScriptRuntime, ShieldRequest, Side,
};
use glam::{EulerRot, Quat, Vec3};
use mlua::{Function, Lua};

use crate::combat::{
    self, Attack, Defender, Fighter, FighterEvent, Moveset, Outcome, Phase, Press, Striker, Timing,
    Weight,
};
use crate::combat_feel::{FALL_WATCH, Feel};
use crate::combat_net::{FIGHTER_ORDER, Order, Told};
use crate::health::{self, HealthEvent};

mod aim;
mod computer;
mod predict;

/// The request a player's device sends for its Fighter
/// (`MessageKind::Request`, the Fighter as its target): `"Attack"`,
/// `"Heavy"`, or `"Block"` with whether it's held.
pub const ASK_REQUEST: &str = "FighterAsk";

/// The request a joined player's device sends when its own character,
/// knocked down, meets the ground (the character as its target): the
/// server, which doesn't move it, plays the thud for everyone.
pub const LANDED_REQUEST: &str = "FighterLanded";

/// Seconds Primary is held for a heavy attack.
pub const HEAVY_HOLD: f32 = 0.35;

/// Degrees either side of straight ahead `AutoTarget` looks.
const TARGET_HALF_ANGLE: f32 = 75.0;

/// How fast a fighter moves while blocking (times its speed), and how
/// fast it may turn while attacking (degrees a second). How fast it moves
/// while attacking is [`attack_speed_scale`].
const BLOCK_SPEED_SCALE: f32 = 0.45;
const ATTACK_TURN_LIMIT: f32 = 270.0;

/// How fast the fight clips' share of the hips and legs moves toward 0
/// (walking: the legs keep walking under the punch) or 1 (standing: the
/// clip's own footwork), a second.
const LEGS_RATE: f32 = 6.0;

/// Units a second of walk a fighter means to go above which it counts as
/// walking (a quarter of a metre a second).
const WALKING: f32 = 0.7;

/// How fast a fighter may move while an attack of `weight` plays (times
/// its speed): a jab can be thrown on the move, a haymaker plants the feet.
fn attack_speed_scale(weight: Weight) -> f32 {
    match weight {
        Weight::Light => 0.65,
        Weight::Medium => 0.5,
        Weight::Heavy | Weight::Knockdown => 0.3,
    }
}

/// How fast `combat_weight` moves toward 0 or 1, a second.
const WEIGHT_RATE: f32 = 6.0;

/// Seconds a fight clip fades in and out over.
const FADE_IN: f32 = 0.06;
const FADE_OUT: f32 = 0.2;

/// The longest step taken at once, so a hitch doesn't skip a blow.
const MAX_STEP: f32 = 0.1;

/// The state the guard holds, and how far into its clip it's up.
const GUARD_STATE: &str = "SwordBlock";
/// The unarmed guard and stance (`fight_stance.py`), where the character's
/// state machine has them.
const BOXER_GUARD_STATE: &str = "Guard";
const STANCE_STATE: &str = "FightStance";
/// Seconds the stance fades over as it gives way to a guard or a blow.
const STANCE_FADE: f32 = 0.15;
/// The stance eased between exchanges (`stance_breath.py`): a little
/// taller, the hands a little lower, breathing and rocking its weight. It
/// fades in over `EASE_IN` seconds once a fighter has been free for
/// `EASE_AFTER` (each fighter its own, up to `EASE_VARY` either way), and
/// out over `EASE_OUT` the moment it attacks, guards or is struck.
const EASE_STATE: &str = "FightStanceEasy";
const EASE_AFTER: f32 = 1.0;
const EASE_VARY: f32 = 0.35;
const EASE_IN: f32 = 0.8;
const EASE_OUT: f32 = 0.15;
/// How much one fighter's stance bounces quicker or slower than another's,
/// either way.
const STANCE_PACE: f32 = 0.08;
/// Seconds getting up turns into the stance over, and lying into getting
/// up (`LIE_BLEND`): long enough to read as one movement (cut, the knee raised on
/// the floor went flat first, and the body stood to attention before its
/// guard came up).
const RISE_BLEND: f32 = 0.3;
const LIE_BLEND: f32 = 0.4;
/// How far through `GetUp` (its share of the clip) the fighter is up
/// enough to fight: half crouched, the hips about halfway up, where its
/// stance takes over and the guard comes up as the legs straighten.
const RISE_AT: f32 = 0.66;
const GUARD_HOLD: f32 = 0.35;

/// The reactions' states.
const HIT_REACT: &str = "HitReact";
const HIT_HEAD: &str = "HitHead";
const KNOCKBACK: &str = "KnockedDown";
const GET_UP: &str = "GetUp";
/// Getting up with the hands brought in to the chest (`body_blows.py`),
/// for the stance's guard to take over from: over `GetUp`, the guard came
/// in with both forearms pointing ahead a moment. A state machine without
/// it gets `GetUp`.
const BOXER_GET_UP: &str = "BoxingGetUp";
/// A boxer's reactions (`hit_reactions.py`): a fighter in the stance
/// struck straight on, on its left or right, or from behind, keeps its guard up and
/// gives way with the head and shoulders, where the library's `HitReact`
/// swung its arms down to the waist (side-view strips, 2026-12-29).
const BOXER_HIT_HEAD: &str = "BoxingHitHead";
const BOXER_HIT_LEFT: &str = "BoxingHitLeft";
const BOXER_HIT_RIGHT: &str = "BoxingHitRight";
const BOXER_HIT_BACK: &str = "BoxingHitBack";
/// A boxer's blow taken on its raised guard (the fists driven back to the
/// face, the upper body rocked back) and one to its body (folded forward),
/// so each kind of blow lands its own way (`contact_reactions.py`).
const BOXER_BLOCKED: &str = "BoxingBlocked";
const BOXER_HIT_BODY: &str = "BoxingHitBody";
/// How much of `BoxingBlocked` a blow on the guard gives, by its weight:
/// a jab's under a cross's, a hook's (or a guard broken) all of it.
fn blocked_share(weight: Weight) -> f32 {
    match weight {
        Weight::Light => 0.6,
        Weight::Medium => 0.85,
        Weight::Heavy | Weight::Knockdown => 1.0,
    }
}
/// How fast a light blow's reaction plays: a jab snaps the head back and
/// lets it go quicker than a cross.
const BOXER_LIGHT_SPEED: f32 = 1.3;
/// Seconds after a blow drives a boxer back that it steps, the rear foot
/// first: a blow that pushes it costs it a step back, not a slide.
const GIVE_STEP_AT: f32 = 0.05;
/// How much of a boxer's reaction a light blow (a jab) gives: less than a
/// cross's or hook's, and quicker ([`BOXER_LIGHT_SPEED`]); the harder
/// blows also cost a longer step back. At 0.45 a jab moved the head little
/// more than the stance's own sway (`measure_how_each_blow_lands`).
const BOXER_LIGHT: f32 = 0.7;
/// Units a second a light blow pushes a boxer back by (a knockback fades
/// over 0.4 s, so about 0.2 m): it gives ground with a step rather than
/// bending away where it stands (2026-12-29, beside real boxers).
const BOXER_GIVE: f32 = 3.0;
/// Seconds a boxer takes to step back out after its blows (to where it
/// stood before it stepped in).
const STEP_OUT_TIME: f32 = 0.4;
/// Squared up close and walking, a fighter shuffles as a boxer does: its
/// legs keep the stance and its feet step in turn every this many seconds,
/// the one on the side it goes first, so they never cross (the forward
/// walk turned sideways crossed them).
const SHUFFLE_EVERY: f32 = 0.3;
/// How far into a step in or out (a share of its time) the feet are asked
/// to step: by then the body has carried them off where the clip has them.
const FEET_STEP_AT: f32 = 0.5;
/// Metres within which a fighter squared up to an opponent keeps facing
/// them as it walks (circling, stepping in and out), as with its guard up.
const SQUARED_RANGE: f32 = 2.0;
/// How far along the way it faces a blow must travel, as a share of its
/// speed, to count as coming from behind.
const BACK_BLOW: f32 = 0.5;
/// How far across a blow must travel, as a share of its speed, to count as
/// landing on the side (a hook) rather than straight on.
const SIDE_BLOW: f32 = 0.4;

/// A sword's reach past the hand, metres, when the Tool in hand doesn't
/// say (its longest side), and its radius.
const BLADE_LENGTH: f32 = 0.85;
const BLADE_RADIUS: f32 = 0.04;
/// Metres a lunging blow's far end gets into the one it's at, at least.
const STRIKE_DEPTH: f32 = 0.15;
/// Metres short of the other's middle a lunging punch's fist stops: in
/// the face of a fighter in the stance, whose head is forward, but not
/// out past the back of it (at `STRIKE_DEPTH` a jab went past the ear,
/// side-view strips 2026-12-29). From behind, as far past the middle.
const PUNCH_SHORT: f32 = 0.08;

/// How fast a knockdown lifts the body as it drives it back (units a
/// second, up): enough to take the feet off the floor by a few
/// centimetres, so the body is driven back and falls rather than flies.
const KNOCKDOWN_LIFT: f32 = 2.0;

/// Units a second a blow of each weight knocks the one it lands on back
/// by (a knockdown also lifts them, [`KNOCKDOWN_LIFT`]).
fn knockback(weight: Weight) -> f32 {
    match weight {
        Weight::Light => 0.0,
        Weight::Medium => 5.0,
        Weight::Heavy => 9.0,
        // The fall takes the body back too (`KnockedDown` lies about 0.8 m
        // behind where it stood): 15 slid it a metre more.
        Weight::Knockdown => 11.0,
    }
}

/// The boxer's reaction to `blow`: from behind when the blow travels the
/// way it faces ([`BACK_BLOW`]), on its left or right when it travels
/// across it ([`SIDE_BLOW`]), else straight on.
fn boxer_reaction(blow: &Landed) -> &'static str {
    let facing = blow.target.facing;
    // The target's right, along the ground (it faces `facing`).
    let right = facing.cross(Vec3::Y).normalize_or_zero();
    let travel = Vec3::new(blow.travel.x, 0.0, blow.travel.z);
    let across = travel.dot(right);
    let length = travel.length().max(1e-6);
    let straight = across.abs() < SIDE_BLOW * length;
    if travel.dot(facing) > BACK_BLOW * length {
        // Going the way it faces: it came from behind.
        BOXER_HIT_BACK
    } else if body_bone(&blow.bone) && (straight || blow.bone != "UpperChest") {
        // To the body: a straight blow to the chest, or any below it (a
        // hook on the upper chest is on the shoulder: it turns it).
        BOXER_HIT_BODY
    } else if straight {
        BOXER_HIT_HEAD
    } else if across > 0.0 {
        // Going toward its right, it came in on its left.
        BOXER_HIT_LEFT
    } else {
        BOXER_HIT_RIGHT
    }
}

/// Whether `bone` (a hurt capsule's) is the body's, below the neck and not
/// a limb.
fn body_bone(bone: &str) -> bool {
    matches!(bone, "Hips" | "Spine" | "Chest" | "UpperChest")
}

/// Hand combat: see the module documentation. One per runtime;
/// [`crate::install`] adds it.
#[derive(Clone, Default)]
pub struct CombatSystem {
    state: Shared,
}

#[derive(Clone, Default)]
struct Shared(Rc<RefCell<State>>);

#[derive(Default)]
struct State {
    /// The server's fighters, by Fighter.
    runs: BTreeMap<InstanceId, Run>,
    /// Asks to serve: (Fighter, ask, the Player who sent it, if a device
    /// did).
    asks: Vec<(InstanceId, Ask, Option<InstanceId>)>,
    /// Events to fire on the server's side (and its own device's).
    fired: Vec<Fired>,
    /// (the winner's Fighter, the model knocked out) since
    /// [`CombatSystem::take_knockouts`] last took them, for Win or Lose.
    knocked_out: Vec<(InstanceId, InstanceId)>,
    /// The player's keys on this device.
    keys: Keys,
    /// Strike paths, by (model, clip, striker).
    paths: HashMap<(u64, String, Striker), Arc<StrikePath>>,
    /// Clip lengths, by clip.
    lengths: HashMap<String, f32>,
    /// A state machine's state's clip, by (state machine, state).
    clips: HashMap<(String, String), Option<String>>,
    /// The track playing each clip on each Animator.
    tracks: HashMap<(InstanceId, String), InstanceId>,
    /// What the fight clips playing do as they end, by track.
    plays: BTreeMap<InstanceId, Play>,
    /// Characters reacting to a blow, by character.
    reactions: BTreeMap<InstanceId, Reaction>,
    /// Tracks kept at full weight under one fading in over them, then
    /// stopped: a cross-fade between two of the fight's own clips (both
    /// fading at once lets the state machine's standing pose show through
    /// halfway, and a lying body tipped up stiff), with seconds left.
    retiring: Vec<(InstanceId, f32)>,
    /// The blows' thuds, winces and camera jolts (`combat_feel.rs`).
    feel: Feel,
    /// What this step asked of controllers, for the devices that move
    /// those characters (`combat_net.rs`), and the requests they have.
    orders: Vec<(InstanceId, Order)>,
    told: Told,
    /// On a device: orders the server told it, by controller.
    received: Vec<(InstanceId, Order)>,
    /// On a device: its guess at its own character's Fighter, whose
    /// attacks it plays at once (`predict.rs`).
    guess: Option<predict::Guess>,
    /// On a device: its own character, knocked down, until it meets the
    /// ground: its controller, whether it has left the ground, seconds
    /// left to watch.
    falling: Option<(InstanceId, bool, f32)>,
    /// On the server: characters whose device said they met the ground,
    /// and the Player who said so.
    landings: Vec<(InstanceId, InstanceId)>,
    /// Knocked-out fighters put down (`combat_knockout.rs`).
    knockouts: crate::combat_knockout::Knockouts,
    /// On the server: the computer's fighters (`computer.rs`).
    computers: computer::Computers,
    /// Feet to step this frame (`Animators::step_foot`): a skinned body
    /// and which foot, the one to go first first.
    foot_steps: Vec<(InstanceId, ragdoll::Side)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Ask {
    Attack(Option<String>),
    Heavy,
    Block(bool),
}

impl Ask {
    fn remote(&self) -> Vec<RemoteValue> {
        let text = |s: &str| RemoteValue::String(s.as_bytes().to_vec());
        match self {
            Ask::Attack(None) => vec![text("Attack")],
            Ask::Attack(Some(name)) => vec![text("Attack"), text(name)],
            Ask::Heavy => vec![text("Heavy")],
            Ask::Block(held) => vec![text("Block"), RemoteValue::Bool(*held)],
        }
    }

    fn from_remote(args: &[RemoteValue]) -> Option<Ask> {
        let text = |value: Option<&RemoteValue>| match value {
            Some(RemoteValue::String(bytes)) => Some(String::from_utf8_lossy(bytes).into_owned()),
            _ => None,
        };
        match text(args.first())?.as_str() {
            "Attack" => Some(Ask::Attack(text(args.get(1)))),
            "Heavy" => Some(Ask::Heavy),
            "Block" => Some(Ask::Block(matches!(
                args.get(1),
                Some(RemoteValue::Bool(true))
            ))),
            _ => None,
        }
    }
}

#[derive(Default)]
struct Keys {
    /// Seconds Primary has been held, while it is.
    held: Option<f32>,
    heavy_sent: bool,
    block: bool,
}

/// A Fighter the server moves on.
struct Run {
    fighter: Fighter,
    /// The moveset's name, as the property had it.
    moveset: String,
    /// Characters the attack playing has struck.
    struck: Vec<InstanceId>,
    /// The attack's clip time at the last sweep.
    last_time: Option<f32>,
    /// The attack's clip, recovery and guard tracks.
    attack_track: Option<InstanceId>,
    recover: Option<(String, f32, bool)>,
    guard_track: Option<InstanceId>,
    /// Its fighting stance, while it squares up to someone unarmed, and
    /// the stance eased over it between exchanges; seconds it has been
    /// free in the stance.
    stance_track: Option<InstanceId>,
    ease_track: Option<InstanceId>,
    quiet: f32,
    /// The opponent it turned to.
    target: Option<InstanceId>,
    /// True while it has a move request in place.
    requested: bool,
    /// Who its request keeps it squared up to, and whether while it walks
    /// (as last asked, so it's asked again only when that changes).
    squared: Option<Face>,
    /// How much of the hips and legs its fight clips move, 0 to 1 (eased:
    /// 0 while it walks, so the legs keep walking), and the seconds left of
    /// the attack's lunge, whose footwork is the clip's own.
    legs: f32,
    lunging: f32,
    /// The State property last written.
    shown: (String, String, Option<InstanceId>),
    /// The lunge the attack playing asked of a character another device
    /// moves: its blows are judged from where that lunge takes it, since
    /// the server has the character a round trip late (`combat_net.rs`).
    lunge: Option<Lunge>,
    /// How far from the one it struck at it stood before its first blow
    /// stepped in: back in the stance, it steps back out to there.
    rest: Option<f32>,
    /// How far up (units) the punch playing is aimed from its clip's line,
    /// at the other's head or chest (`aim.rs`), and where the pose has
    /// its wrist apart from the clip's.
    aim: f32,
    aim_bias: aim::Bias,
    /// Where the attack playing steps it in to, while it plays: another
    /// stepping in at it at the same time stops a reach from there, not
    /// from where it stood (both stepping in to where the other stood ran
    /// their bodies into each other).
    heading_to: Option<Vec3>,
    /// Seconds until its feet are asked to step, and which goes first: a
    /// way into a step in or out, once the body has moved them off where
    /// the animation has them.
    step_feet: Option<(f32, ragdoll::Side)>,
    /// Seconds until its next shuffle step, circling close in.
    shuffle: f32,
}

/// A lunge the server asked of another device's character.
#[derive(Clone, Copy, Debug)]
struct Lunge {
    from: Vec3,
    to: Vec3,
    face: Option<Vec3>,
    seconds: f32,
    elapsed: f32,
}

impl Lunge {
    /// Turns and moves `place` (the body as the server has it, at `at`
    /// facing `facing`) to where the lunge has it by now.
    /// Once the device's own updates have it further along (they come a
    /// round trip late, and its lunge runs on a little), it's left as it
    /// is.
    fn place(&self, place: glam::Mat4, at: Vec3, facing: Vec3) -> glam::Mat4 {
        let t = (self.elapsed / self.seconds.max(1e-3)).clamp(0.0, 1.0);
        let way = Vec3::new(self.to.x - self.from.x, 0.0, self.to.z - self.from.z);
        let along = Vec3::new(at.x - self.from.x, 0.0, at.z - self.from.z).dot(way)
            / way.length_squared().max(1e-6);
        if along >= t {
            return place;
        }
        let now = self.from + (self.to - self.from) * t;
        let offset = Vec3::new(now.x - at.x, 0.0, now.z - at.z);
        let turn = self
            .face
            .map(|face| Vec3::new(face.x - now.x, 0.0, face.z - now.z).normalize_or_zero())
            .filter(|ahead| *ahead != Vec3::ZERO)
            .map_or(Quat::IDENTITY, |ahead| {
                Quat::from_rotation_arc(facing, ahead)
            });
        glam::Mat4::from_translation(at + offset)
            * glam::Mat4::from_quat(turn)
            * glam::Mat4::from_translation(-at)
            * place
    }
}

impl Run {
    fn new(moveset: &str, fighter: InstanceId) -> Run {
        Run {
            fighter: varied(Fighter::new(moveset_named(moveset)), fighter),
            moveset: moveset.to_owned(),
            struck: Vec::new(),
            last_time: None,
            attack_track: None,
            recover: None,
            guard_track: None,
            stance_track: None,
            ease_track: None,
            quiet: 0.0,
            target: None,
            legs: 1.0,
            lunging: 0.0,
            requested: false,
            squared: None,
            shown: ("Ready".to_owned(), String::new(), None),
            lunge: None,
            rest: None,
            aim: 0.0,
            aim_bias: aim::Bias::default(),
            heading_to: None,
            step_feet: None,
            shuffle: 0.0,
        }
    }
}

fn moveset_named(name: &str) -> Moveset {
    match name {
        "Sword" => Moveset::sword(),
        _ => Moveset::unarmed(),
    }
}

/// A fight clip playing: when it ends, it fades out or holds its last
/// frame.
struct Play {
    length: f32,
    time: f32,
    speed: f32,
    hold_at: Option<f32>,
    /// It goes round until stopped (the stance and the guard).
    looping: bool,
}

/// A character reacting to a blow.
struct Reaction {
    track: Option<InstanceId>,
    left: f32,
    get_up: bool,
    /// Its track is `GetUp`: the stance takes over from it.
    rising: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Fired {
    AttackStarted {
        fighter: InstanceId,
        attack: String,
    },
    Hit {
        fighter: InstanceId,
        model: InstanceId,
        damage: f64,
        weight: Weight,
    },
    Blocked {
        fighter: InstanceId,
        model: InstanceId,
        broke: bool,
    },
    Parried {
        fighter: InstanceId,
        model: InstanceId,
    },
    /// Its blow took the other's Health to 0 (after its `Hit` or
    /// `Blocked`).
    KnockedOut {
        fighter: InstanceId,
        model: InstanceId,
    },
}

/// A character's pieces, as they are this step.
#[derive(Clone, Copy, Debug)]
struct Character {
    holder: InstanceId,
    root: InstanceId,
    body: Option<InstanceId>,
    animator: Option<InstanceId>,
    controller: Option<InstanceId>,
    health: Option<InstanceId>,
    position: Vec3,
    facing: Vec3,
    /// How far its body is moved back to where an attacker's device saw
    /// it (lag compensation, `combat_net.rs`); `position` is already.
    rewound: Vec3,
}

impl Character {
    fn of(world: &World, holder: InstanceId) -> Option<Character> {
        let instance = world.get(holder)?;
        let body = skinned_body(world, holder);
        let primary = instance
            .property("PrimaryPart")
            .and_then(Value::as_instance)
            .filter(|&id| world.contains(id));
        let root = primary
            .or_else(|| world.find_first_child(holder, "HumanoidRootPart"))
            .or(body)
            .or_else(|| instance.class().is_base_part().then_some(holder))?;
        let (position, turn) = place_of(world, root)?;
        let facing = turn * Vec3::NEG_Z;
        let animator = body.and_then(|body| child_of(world, body, ClassName::Animator));
        let child = |test: fn(ClassName) -> bool| {
            instance
                .children()
                .iter()
                .copied()
                .find(|&id| world.get(id).is_some_and(|child| test(child.class())))
        };
        Some(Character {
            holder,
            root,
            body,
            animator,
            controller: child(ClassName::is_character_controller),
            health: child(|class| class == ClassName::Health),
            position,
            facing: Vec3::new(facing.x, 0.0, facing.z).normalize_or(Vec3::NEG_Z),
            rewound: Vec3::ZERO,
        })
    }

    fn alive(&self, world: &World) -> bool {
        self.health.is_none_or(|health| {
            world
                .get(health)
                .and_then(|h| h.property("Health"))
                .and_then(Value::as_number)
                .is_none_or(|n| n > 0.0)
        })
    }

    /// Its body's capsules where the last frame posed it, else one
    /// upright capsule filling its root part.
    fn hurt_capsules(
        &self,
        world: &World,
        assets: &Assets,
        animators: Option<&Animators>,
    ) -> Vec<Capsule> {
        if let Some(capsules) = self
            .body
            .zip(animators)
            .and_then(|(body, animators)| animators.body_capsules(world, assets, body))
            .filter(|capsules| !capsules.is_empty())
        {
            return capsules
                .into_iter()
                .map(|capsule| Capsule {
                    a: capsule.a + self.rewound,
                    b: capsule.b + self.rewound,
                    ..capsule
                })
                .collect();
        }
        let size = world
            .get(self.root)
            .and_then(|root| root.property("Size"))
            .and_then(Value::as_vector3)
            .map_or(Vec3::new(2.0, 5.0, 1.0), to_vec3);
        let radius = (size.x.min(size.z) * 0.5).max(0.3);
        let half = (size.y * 0.5 - radius).max(0.0);
        vec![Capsule {
            bone: String::new(),
            a: self.position - Vec3::Y * half,
            b: self.position + Vec3::Y * half,
            radius,
        }]
    }
}

impl Character {
    /// The capsule a raised guard covers: upright, a little in front of
    /// the root part, from its middle's height less a fifth of it to the
    /// top of the head.
    fn guard_capsule(&self, world: &World) -> Capsule {
        let height = world
            .get(self.root)
            .and_then(|root| root.property("Size"))
            .and_then(Value::as_vector3)
            .map_or(5.0, |size| size.y);
        let upm = axcenity_core::units::UNITS_PER_METRE as f32;
        let front = self.position + self.facing * 0.3 * upm;
        Capsule {
            bone: "Guard".to_owned(),
            a: front - Vec3::Y * height * 0.2,
            b: front + Vec3::Y * height * 0.45,
            radius: 0.25 * upm,
        }
    }
}

fn child_of(world: &World, parent: InstanceId, class: ClassName) -> Option<InstanceId> {
    world
        .get(parent)?
        .children()
        .iter()
        .copied()
        .find(|&id| world.get(id).is_some_and(|child| child.class() == class))
}

/// The skinned body a character is drawn by: a MeshPart in `holder` with
/// an Animator in it (the default character's `Body`).
fn skinned_body(world: &World, holder: InstanceId) -> Option<InstanceId> {
    world.descendants_iter(holder).find(|&id| {
        world.get(id).is_some_and(|instance| {
            instance.class() == ClassName::MeshPart
                && child_of(world, id, ClassName::Animator).is_some()
        })
    })
}

/// A part's middle and turn in the world.
fn place_of(world: &World, part: InstanceId) -> Option<(Vec3, Quat)> {
    let instance = world.get(part)?;
    let vector = |name| instance.property(name).and_then(Value::as_vector3);
    let position = to_vec3(vector("Position")?);
    let o = vector("Orientation").unwrap_or_default();
    let turn = Quat::from_euler(
        EulerRot::YXZ,
        o.y.to_radians(),
        o.x.to_radians(),
        o.z.to_radians(),
    );
    Some((position, turn))
}

fn to_vec3(v: Vector3) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}

fn to_vector3(v: Vec3) -> Vector3 {
    Vector3::new(v.x, v.y, v.z)
}

fn flag(world: &World, id: InstanceId, name: &str) -> bool {
    world.get(id).and_then(|i| i.property(name)) == Some(&Value::Bool(true))
}

fn number(world: &World, id: InstanceId, name: &str, default: f64) -> f64 {
    world
        .get(id)
        .and_then(|i| i.property(name))
        .and_then(Value::as_number)
        .filter(|n| n.is_finite())
        .unwrap_or(default)
}

fn moveset_property(world: &World, fighter: InstanceId) -> String {
    match world.get(fighter).and_then(|i| i.property("Moveset")) {
        Some(Value::EnumItem(item)) => item.item.to_string(),
        _ => "Unarmed".to_owned(),
    }
}

/// Who fights with a Fighter (its `ControlledBy`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Control {
    Player,
    Computer,
    Nothing,
}

/// Who fights with `fighter`: its `ControlledBy`, where "Player" with the
/// older `PlayerControlled` off (a game made before `ControlledBy`) is
/// "Nothing", left to scripts.
fn control(world: &World, fighter: InstanceId) -> Control {
    let Some(instance) = world.get(fighter) else {
        return Control::Nothing;
    };
    match instance.property("ControlledBy") {
        Some(Value::EnumItem(item)) if item.item == "Computer" => Control::Computer,
        Some(Value::EnumItem(item)) if item.item == "Nothing" => Control::Nothing,
        _ if instance.property("PlayerControlled") == Some(&Value::Bool(false)) => Control::Nothing,
        _ => Control::Player,
    }
}

/// Every Fighter in the Workspace, with the character it's in.
fn fighters(world: &World) -> Vec<(InstanceId, InstanceId)> {
    world
        .all_below(world.workspace(), |class| class == ClassName::Fighter)
        .into_iter()
        .filter_map(|id| Some((id, world.get(id)?.parent()?)))
        .collect()
}

/// How much each blow's pace differs from the next, either way: no two
/// jabs alike (2026-12-29, Paul found the fighting stiff).
const PACE_VARIATION: f32 = 0.06;

/// `rules` varying each blow's pace, from the Fighter's own seed (the same
/// on the server and on the device that guesses at it, `predict.rs`).
fn varied(mut rules: Fighter, fighter: InstanceId) -> Fighter {
    let bits = fighter.to_bits();
    rules.vary(PACE_VARIATION, (bits ^ (bits >> 32)) as u32);
    rules
}

/// The Fighter in a character, if it has one.
fn fighter_in(world: &World, holder: InstanceId) -> Option<InstanceId> {
    child_of(world, holder, ClassName::Fighter)
}

/// The Tool in a character's hand.
fn tool_in_hand(world: &World, holder: InstanceId) -> Option<InstanceId> {
    let inventory = axcenity_core::tool::inventory_in(world, holder)?;
    axcenity_core::tool::equipped(world, inventory)
}

/// The character the player on this device plays (as the hotbar finds
/// it: `crate::own_inventory`).
fn own_character(runtime: &ScriptRuntime, world: &World) -> Option<InstanceId> {
    let local = runtime.local_player();
    local
        .and_then(|player| world.get(player)?.property("Character")?.as_instance())
        .or_else(|| {
            let character = axcenity_character::player_character(world)?;
            let owner = system::player_of(world, character);
            (!runtime.is_client_only()
                && !runtime.is_dedicated()
                && (owner.is_none() || owner == local))
                .then_some(character)
        })
}

/// Hand combat's frame step, after physics: the player's keys, then on
/// the server every Fighter's attacks, blows and reactions (see the module
/// documentation). `animators` gives the last frame's poses, where this
/// host poses characters.
pub fn step_combat(
    runtime: &mut ScriptRuntime,
    world: &mut World,
    controllers: &mut Controllers,
    animators: Option<&mut Animators>,
    seconds: f64,
) {
    let Some(shared) = runtime.system::<CombatSystem>().map(|s| s.state.clone()) else {
        return;
    };
    let seconds = (seconds as f32).clamp(0.0, MAX_STEP);
    let following = runtime.is_client_only();
    let input = runtime.prompt_input();
    let locked = runtime.movement_locked(world);
    let mine = own_character(runtime, world);
    let asks = shared
        .0
        .borrow_mut()
        .keys_step(world, mine, &input, locked, seconds);
    if following {
        let assets = runtime.assets();
        shared
            .0
            .borrow_mut()
            .predict(world, &assets, controllers, mine, &asks, seconds);
    }
    if !asks.is_empty() {
        let local = runtime.local_player();
        if following {
            if let Some(player) = local {
                runtime.run_on(Side::Client, world, |lua| {
                    for (fighter, ask) in &asks {
                        system::send_request(lua, ASK_REQUEST, *fighter, player, ask.remote());
                    }
                });
            }
        } else {
            let mut state = shared.0.borrow_mut();
            state
                .asks
                .extend(asks.into_iter().map(|(fighter, ask)| (fighter, ask, None)));
        }
    }
    if following {
        // What the server told this device to give its own character's
        // controller (`combat_net.rs`).
        let received = std::mem::take(&mut shared.0.borrow_mut().received);
        for (controller, order) in received {
            let own = world.get(controller).and_then(|c| c.parent());
            if own.is_some() && own == mine {
                if let Order::Interrupt(Interrupt {
                    kind: MoveKind::Down,
                    ..
                }) = order
                {
                    shared.0.borrow_mut().falling = Some((controller, false, FALL_WATCH));
                }
                order.apply(controllers, controller);
            }
        }
        if let (Some(holder), Some(player)) = (mine, runtime.local_player())
            && own_fall_ended(&mut shared.0.borrow_mut().falling, controllers, seconds)
        {
            runtime.run_on(Side::Client, world, |lua| {
                system::send_request(lua, LANDED_REQUEST, holder, player, Vec::new());
            });
        }
        let guessing = shared
            .0
            .borrow()
            .guess
            .as_ref()
            .and_then(predict::Guess::busy);
        ease_following(world, guessing, seconds);
        return;
    }
    {
        let mut state = shared.0.borrow_mut();
        // The computer's fighters fight through the asks a script makes.
        let all = fighters(world);
        // Fighters on the floor (and getting up): the computer waits for
        // them rather than punching the air above them.
        let down: Vec<InstanceId> = state
            .runs
            .iter()
            .filter(|(_, run)| {
                matches!(
                    run.fighter.phase,
                    Phase::Stunned {
                        weight: Weight::Knockdown,
                        ..
                    }
                )
            })
            .map(|(&fighter, _)| fighter)
            .collect();
        let thought = state.computers.step(world, &all, &down, seconds);
        state.asks.extend(
            thought
                .into_iter()
                .map(|(fighter, ask)| (fighter, ask, None)),
        );
        for (holder, player) in std::mem::take(&mut state.landings) {
            if system::player_of(world, holder) == Some(player) {
                state.feel.landed_elsewhere(holder);
            }
        }
    }
    let assets = runtime.assets();
    let health_events = {
        let runtime: &ScriptRuntime = runtime;
        let seen = |player: InstanceId, part: InstanceId| runtime.seen_pose(player, part);
        let local = runtime.local_player();
        shared.0.borrow_mut().step(
            world,
            &assets,
            controllers,
            animators.as_deref(),
            &seen,
            local,
            seconds,
        )
    };
    // The feet step as a fighter steps in or out, one at a time, rather
    // than sliding until the body has carried them too far.
    let steps = std::mem::take(&mut shared.0.borrow_mut().foot_steps);
    if let Some(animators) = animators {
        for (body, side) in steps {
            animators.step_foot(body, side);
        }
    }
    let all = fighters(world);
    shared.0.borrow_mut().knockouts.step(world, &assets, &all);
    tell_devices(runtime, world, &shared);
    if !health_events.is_empty() {
        crate::character_system::queue_health_events(runtime, health_events);
    }
    // The blows' thuds, played where scripts' one-shots are (and shared
    // with the devices of a multiplayer game like a server Script's).
    let sounds = shared.0.borrow_mut().feel.take_sounds();
    if !sounds.is_empty() {
        runtime.run_on(Side::Server, world, |lua| {
            for sound in sounds {
                system::play_sound(lua, sound);
            }
        });
    }
    runtime.fire_changes(world);
}

/// Whether this device's own knocked-down character just met the ground
/// (it left it first); a watch that runs out ends with no word.
fn own_fall_ended(
    falling: &mut Option<(InstanceId, bool, f32)>,
    controllers: &Controllers,
    seconds: f32,
) -> bool {
    let Some((controller, airborne, left)) = falling.as_mut() else {
        return false;
    };
    *left -= seconds;
    let grounded = controllers
        .movement(*controller)
        .is_none_or(|frame| frame.grounded);
    let landed = grounded && *airborne;
    *airborne |= !grounded;
    if landed || *left <= 0.0 {
        *falling = None;
    }
    landed
}

/// Each order this step gave a controller whose character a joined
/// player's device moves goes to that device (`combat_net.rs`), unless
/// it's a request the device already has.
fn tell_devices(runtime: &mut ScriptRuntime, world: &mut World, shared: &Shared) {
    let mut state = shared.0.borrow_mut();
    let mut orders = std::mem::take(&mut state.orders);
    orders.append(&mut state.feel.orders);
    state.told.keep(world);
    let local = runtime.local_player();
    let mut telling = Vec::new();
    for (controller, order) in orders {
        let player = world
            .get(controller)
            .and_then(|c| c.parent())
            .and_then(|holder| system::player_of(world, holder))
            .filter(|&player| Some(player) != local);
        if let Some(player) = player
            && state.told.is_news(controller, order)
        {
            telling.push((controller, player, order));
        }
    }
    drop(state);
    if telling.is_empty() {
        return;
    }
    // A lunge or a knockback moves the character faster than it walks:
    // the server's movement check lets it, for as long as it lasts and
    // the round trip after.
    for (_, player, order) in &telling {
        if let Some((speed, seconds)) = order.allowance() {
            runtime.ask_shield(ShieldRequest::AllowMovement {
                player: *player,
                speed: Some(speed),
                fly: false,
                through_walls: false,
                seconds,
            });
        }
    }
    runtime.run_on(Side::Server, world, |lua| {
        for (controller, player, order) in telling {
            system::tell_player(lua, FIGHTER_ORDER, controller, player, order.remote());
        }
    });
}

/// On a device following a server: each Fighter's Animator weight from
/// its replicated State, or its own guess at its own (`predict.rs`).
fn ease_following(world: &mut World, guessing: Option<InstanceId>, seconds: f32) {
    for (fighter, holder) in fighters(world) {
        let busy = guessing == Some(fighter)
            || world
                .get(fighter)
                .and_then(|f| f.property("State"))
                .and_then(Value::as_str)
                .is_some_and(|state| state != "Ready");
        let animator =
            skinned_body(world, holder).and_then(|body| child_of(world, body, ClassName::Animator));
        if let Some(state) = animator.and_then(|a| world.animator_mut(a)) {
            state.combat_weight = eased(state.combat_weight, busy, seconds);
        }
    }
}

fn eased(weight: f32, toward_one: bool, seconds: f32) -> f32 {
    let target = if toward_one { 1.0 } else { 0.0 };
    let step = WEIGHT_RATE * seconds;
    weight + (target - weight).clamp(-step, step)
}

/// A blow that touched someone this step, judged once every fighter has
/// moved.
struct Landed {
    fighter: InstanceId,
    attacker: Character,
    target: Character,
    attack: Attack,
    point: Vec3,
    travel: Vec3,
    bone: String,
}

impl State {
    /// The player's keys on this device: asks for the Fighter of their
    /// character.
    fn keys_step(
        &mut self,
        world: &World,
        mine: Option<InstanceId>,
        input: &PromptInput,
        locked: bool,
        seconds: f32,
    ) -> Vec<(InstanceId, Ask)> {
        let fighter = mine
            .and_then(|holder| Some((fighter_in(world, holder)?, holder)))
            .filter(|&(fighter, _)| {
                flag(world, fighter, "Enabled") && control(world, fighter) == Control::Player
            });
        let Some((fighter, holder)) = fighter.filter(|_| !locked) else {
            let mut asks = Vec::new();
            if let Some((fighter, _)) = fighter
                && self.keys.block
            {
                asks.push((fighter, Ask::Block(false)));
            }
            self.keys = Keys::default();
            return asks;
        };
        let mut asks = Vec::new();
        // Bare hands don't punch with something in them (Primary uses
        // the Tool); a sword needs one.
        let holding = tool_in_hand(world, holder).is_some();
        let armed = moveset_property(world, fighter) == "Sword";
        let primary = holding == armed && input.map.is_pressed("Primary", &input.game);
        match (primary, self.keys.held) {
            (true, None) => {
                self.keys.held = Some(0.0);
                self.keys.heavy_sent = false;
                asks.push((fighter, Ask::Attack(None)));
            }
            (true, Some(held)) => {
                let held = held + seconds;
                self.keys.held = Some(held);
                if held >= HEAVY_HOLD && !self.keys.heavy_sent {
                    self.keys.heavy_sent = true;
                    asks.push((fighter, Ask::Heavy));
                }
            }
            (false, Some(_)) => self.keys.held = None,
            (false, None) => {}
        }
        let block = if input.map.action("Block").is_some() {
            input.map.is_pressed("Block", &input.game)
        } else {
            InputMap::default().is_pressed("Block", &input.game)
        };
        if block != self.keys.block {
            self.keys.block = block;
            asks.push((fighter, Ask::Block(block)));
        }
        asks
    }

    /// The server's step: every Fighter, then the blows that landed, then
    /// reactions and clips. Returns the Health events the blows caused.
    /// `seen(player, part)` is where `player`'s device saw `part` (lag
    /// compensation: `ScriptRuntime::seen_pose`); `local` is this
    /// device's own player.
    #[allow(clippy::too_many_arguments)]
    fn step(
        &mut self,
        world: &mut World,
        assets: &Assets,
        controllers: &mut Controllers,
        animators: Option<&Animators>,
        seen: &dyn Fn(InstanceId, InstanceId) -> Option<(Vector3, Vector3)>,
        local: Option<InstanceId>,
        seconds: f32,
    ) -> Vec<HealthEvent> {
        let all = fighters(world);
        self.runs
            .retain(|id, _| all.iter().any(|(fighter, _)| fighter == id));
        let targets: Vec<Character> = world
            .all_below(world.workspace(), |class| class == ClassName::Health)
            .into_iter()
            .filter_map(|health| world.get(health)?.parent())
            .filter_map(|holder| Character::of(world, holder))
            .collect();
        let asks = std::mem::take(&mut self.asks);
        let mut landed = Vec::new();
        // Under "Server" the server moves players' characters itself.
        let server_moves = world
            .get(world.players())
            .and_then(|players| players.property("CharacterAuthority"))
            .and_then(Value::as_str)
            == Some("Server");
        for (fighter, holder) in all {
            let Some(me) = Character::of(world, holder) else {
                continue;
            };
            if !flag(world, fighter, "Enabled") || !me.alive(world) {
                if self.runs.contains_key(&fighter) {
                    self.end_run(world, controllers, fighter, &me);
                }
                continue;
            }
            let wanted = moveset_property(world, fighter);
            let run = self
                .runs
                .entry(fighter)
                .or_insert_with(|| Run::new(&wanted, fighter));
            if run.moveset != wanted && run.fighter.phase == Phase::Ready {
                *run = Run::new(&wanted, fighter);
            }
            let mine: Vec<Ask> = asks
                .iter()
                .filter(|(id, _, player)| {
                    *id == fighter
                        && player
                            .is_none_or(|player| system::player_of(world, holder) == Some(player))
                })
                .map(|(_, ask, _)| ask.clone())
                .collect();
            // A joined player's blows meet the others where their device
            // showed them, and are thrown from where their device has
            // them (`combat_net.rs`).
            let player = system::player_of(world, holder);
            let elsewhere = !server_moves && player.is_some() && player != local;
            let rewound: Vec<Character> = targets
                .iter()
                .map(|&target| match player.and_then(|p| seen(p, target.root)) {
                    Some((at, _)) => {
                        let rewound = to_vec3(at) - target.position;
                        Character {
                            position: target.position + rewound,
                            rewound,
                            ..target
                        }
                    }
                    None => target,
                })
                .collect();
            self.fighter_step(
                world,
                assets,
                controllers,
                animators,
                fighter,
                me,
                &mine,
                &rewound,
                elsewhere,
                seconds,
                &mut landed,
            );
        }
        let mut health_events = Vec::new();
        for blow in landed {
            health_events.extend(self.land(world, assets, controllers, blow));
        }
        self.step_reactions(world, assets, seconds);
        self.feel.step(world, controllers, seconds);
        self.step_plays(world, seconds);
        self.step_weights(world, seconds);
        self.show_all(world);
        health_events
    }

    /// One Fighter's step: its asks, its rules, its clips and its sweep.
    #[allow(clippy::too_many_arguments)]
    fn fighter_step(
        &mut self,
        world: &mut World,
        assets: &Assets,
        controllers: &mut Controllers,
        animators: Option<&Animators>,
        fighter: InstanceId,
        me: Character,
        asks: &[Ask],
        targets: &[Character],
        elsewhere: bool,
        seconds: f32,
        landed: &mut Vec<Landed>,
    ) {
        let movement = me.controller.and_then(|c| controllers.movement(c));
        let busy_moving = movement.is_some_and(|m| {
            m.kind.holds_on() || matches!(m.kind, MoveKind::Swim | MoveKind::Seated)
        });
        let prepared = if asks.is_empty() && self.runs[&fighter].fighter.phase == Phase::Ready {
            HashMap::new()
        } else {
            let moveset = self.runs[&fighter].fighter.moveset.clone();
            self.prepare(world, assets, &moveset, &me)
        };
        let run = self.runs.get_mut(&fighter).expect("made above");
        let mut restore_first = None;
        for ask in asks {
            match ask {
                Ask::Block(held) => run.fighter.set_block(*held),
                _ if busy_moving => {}
                Ask::Attack(None) => run.fighter.press(Press::Attack),
                Ask::Heavy => run.fighter.press(Press::Heavy),
                Ask::Attack(Some(name)) => {
                    // A named attack from rest starts as the light press's
                    // first would; during an attack it's a plain press.
                    if run.fighter.moveset.attack(name).is_some() {
                        if run.fighter.phase == Phase::Ready {
                            restore_first = Some(run.fighter.moveset.first.replace(name.clone()));
                        }
                        run.fighter.press(Press::Attack);
                    }
                }
            }
        }
        let timing = |attack: &Attack| prepared.get(&attack.name).map(Prepared::timing);
        let events = run.fighter.step(seconds, &timing);
        if let Some(lunge) = &mut run.lunge {
            lunge.elapsed += seconds;
        }
        if let Some((left, first)) = &mut run.step_feet {
            *left -= seconds;
            if *left <= 0.0 {
                let first = *first;
                run.step_feet = None;
                if let Some(body) = me.body {
                    let second = match first {
                        ragdoll::Side::Left => ragdoll::Side::Right,
                        ragdoll::Side::Right => ragdoll::Side::Left,
                    };
                    self.foot_steps.extend([(body, first), (body, second)]);
                }
            }
        }
        if let Some(first) = restore_first {
            run.fighter.moveset.first = first;
        }
        let mut started = None;
        for event in events {
            match event {
                FighterEvent::Started { attack } => started = Some(attack),
                FighterEvent::Ended { .. } => {
                    let run = self.runs.get_mut(&fighter).expect("made above");
                    run.lunge = None;
                    run.aim = 0.0;
                    run.heading_to = None;
                    let tracks = [run.attack_track.take()];
                    run.recover = None;
                    run.last_time = None;
                    for track in tracks.into_iter().flatten() {
                        self.stop(world, track, FADE_OUT);
                    }
                }
                _ => {}
            }
        }
        if let Some(name) = started {
            self.start_attack(
                world,
                assets,
                controllers,
                animators,
                fighter,
                &me,
                &name,
                &prepared,
                targets,
                elsewhere,
            );
        }
        let square = flag(world, fighter, "AutoTarget")
            .then(|| {
                let range = number(world, fighter, "TargetRange", 12.0) as f32;
                let candidates: Vec<(InstanceId, Vec3)> = targets
                    .iter()
                    .filter(|t| t.holder != me.holder && t.alive(world))
                    .map(|t| (t.holder, t.position))
                    .collect();
                combat::pick_target(me.position, me.facing, &candidates, range, 180.0)
            })
            .flatten();
        self.sync_run(world, assets, controllers, fighter, &me, &prepared, square);
        let going = me
            .controller
            .and_then(|c| controllers.intent(c))
            .map_or(Vec3::ZERO, |intent| {
                Vec3::new(intent.velocity.x, 0.0, intent.velocity.z)
            });
        self.sync_ease(world, assets, fighter, &me, seconds);
        self.sync_legs(world, fighter, going, me.facing, me.body, seconds);
        self.aim_arm(world, assets, animators, fighter, &me, &prepared);
        let attacking = matches!(self.runs[&fighter].fighter.phase, Phase::Attacking { .. });
        self.feel.effort(world, me.holder, attacking);
        // The sweep.
        let run = self.runs.get_mut(&fighter).expect("made above");
        let (Some(attack), Some(now)) = (run.fighter.attack().cloned(), run.fighter.clip_time())
        else {
            return;
        };
        let last = run.last_time.unwrap_or(now);
        run.last_time = Some(now);
        if !run.fighter.can_hit() {
            return;
        }
        let Some(ready) = prepared.get(&attack.name) else {
            return;
        };
        let Some(mut place) = me.body.and_then(|body| {
            let model = model_of(world, assets, body)?;
            ragdoll::placement(world, body, model.rig.as_deref()?)
        }) else {
            return;
        };
        if let Some(lunge) = &run.lunge {
            place = lunge.place(place, me.position, me.facing);
        }
        let aimed = run.aim;
        let striking = |time: f32| {
            aim::raised(
                striking_capsules(&ready.path, &attack, time, place, ready.blade),
                aimed * aim::share(&ready.path, time),
            )
        };
        let (from, to) = (striking(last), striking(now));
        let struck = run.struck.clone();
        let guarding: Vec<InstanceId> = self
            .runs
            .iter()
            .filter(|(_, other)| other.fighter.is_blocking())
            .filter_map(|(&id, _)| world.get(id)?.parent())
            .collect();
        let mut hits = Vec::new();
        for target in targets {
            if target.holder == me.holder
                || struck.contains(&target.holder)
                || !target.alive(world)
                || target.position.distance(me.position) > 15.0
            {
                continue;
            }
            let mut hurt = target.hurt_capsules(world, assets, animators);
            // A raised guard covers the front, from the belly to over the
            // head, whatever the guard's clip does with the body: a
            // blow that comes at it is blocked, not ducked.
            if guarding.contains(&target.holder) {
                hurt.push(target.guard_capsule(world));
            }
            let best = from
                .iter()
                .zip(&to)
                .flat_map(|(a, b)| {
                    hurt.iter().filter_map(move |h| {
                        strike::swept_contact(a, b, h).map(|c| (c, h.bone.clone(), b.b - a.b))
                    })
                })
                .min_by(|x, y| x.0.at.total_cmp(&y.0.at));
            if let Some((contact, bone, moved)) = best {
                let travel = Vec3::new(moved.x, 0.0, moved.z).normalize_or(me.facing);
                let travel = (travel + me.facing).normalize_or(me.facing);
                hits.push(Landed {
                    fighter,
                    attacker: me,
                    target: *target,
                    attack: attack.clone(),
                    point: contact.point,
                    travel,
                    bone,
                });
            }
        }
        let run = self.runs.get_mut(&fighter).expect("made above");
        run.struck.extend(hits.iter().map(|hit| hit.target.holder));
        landed.extend(hits);
    }

    /// Everything a fighter's attacks need, by attack name: their clips
    /// and strike paths on its body (made once per model and clip).
    fn prepare(
        &mut self,
        world: &World,
        assets: &Assets,
        moveset: &Moveset,
        me: &Character,
    ) -> HashMap<String, Prepared> {
        let mut ready = HashMap::new();
        let (Some(body), Some(animator)) = (me.body, me.animator) else {
            return ready;
        };
        let Some(model) = model_of(world, assets, body) else {
            return ready;
        };
        let Some(shape) = BodyCapsules::of(&model) else {
            return ready;
        };
        let machine = world
            .get(animator)
            .and_then(|a| a.property("StateMachine"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let blade = tool_in_hand(world, me.holder)
            .map(|tool| tool_length(world, tool))
            .unwrap_or(BLADE_LENGTH);
        for attack in &moveset.attacks {
            let Some(clip) = self.clip_of(assets, &machine, &attack.state) else {
                continue;
            };
            let key = (model.key(), clip.clone(), attack.striker);
            let path = match self.paths.get(&key) {
                Some(path) => path.clone(),
                None => {
                    let Some(path) = load_clip(assets, &clip)
                        .and_then(|loaded| loaded.bind(model.rig.as_deref()))
                        .ok()
                        .and_then(|bound| {
                            StrikePath::bake(&model, &shape, &bound, &parts_of(attack.striker))
                        })
                    else {
                        continue;
                    };
                    let path = Arc::new(path);
                    self.paths.insert(key, path.clone());
                    path
                }
            };
            let recover = self
                .clip_of(assets, &machine, &format!("{}Recover", attack.state))
                .and_then(|clip| Some((clip.clone(), self.length_of(assets, &clip)?)));
            ready.insert(
                attack.name.clone(),
                Prepared {
                    clip,
                    path,
                    recover,
                    blade,
                },
            );
        }
        ready
    }

    /// The clip a state machine's state plays, if it's one clip.
    fn clip_of(&mut self, assets: &Assets, machine: &str, state: &str) -> Option<String> {
        if machine.is_empty() {
            return None;
        }
        let key = (machine.to_owned(), state.to_owned());
        if let Some(found) = self.clips.get(&key) {
            return found.clone();
        }
        let found = read_state_machine(assets, machine).ok().and_then(|file| {
            file.states
                .iter()
                .find(|s| s.name == state)
                .and_then(|s| match &s.motion {
                    Motion::Clip(path) => Some(path.clone()),
                    _ => None,
                })
        });
        self.clips.insert(key, found.clone());
        found
    }

    /// The clip a knocked-down fighter gets up with.
    fn get_up_clip(&mut self, assets: &Assets, machine: &str) -> Option<String> {
        self.clip_of(assets, machine, BOXER_GET_UP)
            .or_else(|| self.clip_of(assets, machine, GET_UP))
    }

    /// Seconds a blow of `weight` keeps `target` from fighting and moving:
    /// its stun, and for a knockdown the time on the floor and then its
    /// `GetUp` (before, the stance came back the moment it began getting
    /// up and covered it: up in about 0.2 s, the body tipping up stiff).
    fn down_for(
        &mut self,
        world: &World,
        assets: &Assets,
        target: &Character,
        weight: Weight,
    ) -> f32 {
        if weight != Weight::Knockdown {
            return weight.stun();
        }
        let machine = target
            .animator
            .and_then(|a| world.get(a))
            .and_then(|a| a.property("StateMachine"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let get_up = self
            .get_up_clip(assets, &machine)
            .and_then(|clip| self.length_of(assets, &clip))
            .unwrap_or(0.0);
        weight.stun() + get_up * RISE_AT
    }

    /// Between exchanges the stance eases (`EASE_STATE`): once a fighter
    /// has been free in its stance a moment, the eased stance fades in
    /// over it, in step with it, and goes the moment it attacks, guards
    /// or is struck, so two fighters aren't held in one bent stance from
    /// blow to blow (the Enemy Fighter film, 2026-12-29).
    fn sync_ease(
        &mut self,
        world: &mut World,
        assets: &Assets,
        fighter: InstanceId,
        me: &Character,
        seconds: f32,
    ) {
        let run = self.runs.get_mut(&fighter).expect("made above");
        let free = matches!(run.fighter.phase, Phase::Ready) && run.stance_track.is_some();
        run.quiet = if free { run.quiet + seconds } else { 0.0 };
        let bits = fighter.to_bits();
        let own = ((bits ^ (bits >> 31)).wrapping_mul(0xD6E8_FEB8_6659_FD93) >> 40) as f32
            / (1u64 << 24) as f32;
        let wanted = run.quiet > EASE_AFTER + EASE_VARY * (2.0 * own - 1.0);
        let (stance, ease) = (run.stance_track, run.ease_track);
        if !wanted {
            if let Some(track) = ease {
                run.ease_track = None;
                self.stop(world, track, EASE_OUT);
            }
            return;
        }
        let (Some(stance), None, Some(animator)) = (stance, ease, me.animator) else {
            return;
        };
        let Some(machine) = world
            .get(animator)
            .and_then(|a| a.property("StateMachine"))
            .and_then(Value::as_str)
            .map(str::to_owned)
        else {
            return;
        };
        let Some(clip) = self.clip_of(assets, &machine, EASE_STATE) else {
            return;
        };
        let length = self.length_of(assets, &clip).unwrap_or(4.4);
        let Some(track) = self.play_loop(world, animator, &clip, length) else {
            return;
        };
        let (time, speed) = world
            .animation_track(stance)
            .map_or((0.0, 1.0), |state| (state.time, state.speed));
        if let Some(state) = world.animation_track_mut(track) {
            state.time = time;
            state.speed = speed;
            state.fade = f64::from(EASE_IN);
        }
        self.runs.get_mut(&fighter).expect("made above").ease_track = Some(track);
    }

    fn length_of(&mut self, assets: &Assets, clip: &str) -> Option<f32> {
        if let Some(&length) = self.lengths.get(clip) {
            return Some(length);
        }
        let length = load_clip(assets, clip).ok()?.file.duration as f32;
        self.lengths.insert(clip.to_owned(), length);
        Some(length)
    }

    /// An attack began: its clip, its target, the turn and the lunge.
    #[allow(clippy::too_many_arguments)]
    fn start_attack(
        &mut self,
        world: &mut World,
        assets: &Assets,
        controllers: &mut Controllers,
        animators: Option<&Animators>,
        fighter: InstanceId,
        me: &Character,
        name: &str,
        prepared: &HashMap<String, Prepared>,
        targets: &[Character],
        elsewhere: bool,
    ) {
        let Some(ready) = prepared.get(name) else {
            return;
        };
        let (attack, old, pace) = {
            let run = self.runs.get_mut(&fighter).expect("made above");
            run.struck.clear();
            run.last_time = Some(0.0);
            (
                run.fighter.attack().cloned(),
                [run.attack_track.take(), run.guard_track.take()],
                run.fighter.pace,
            )
        };
        let Some(attack) = attack else {
            return;
        };
        for track in old.into_iter().flatten() {
            self.stop(world, track, FADE_IN);
        }
        let track = me.animator.and_then(|animator| {
            self.play(
                world,
                animator,
                &ready.clip,
                ready.path.duration,
                attack.speed * pace,
                None,
            )
        });
        // The nearest opponent ahead, turned to and stepped toward.
        let target = flag(world, fighter, "AutoTarget")
            .then(|| {
                let range = number(world, fighter, "TargetRange", 12.0) as f32;
                let candidates: Vec<(InstanceId, Vec3)> = targets
                    .iter()
                    .filter(|t| t.holder != me.holder && t.alive(world))
                    .map(|t| (t.holder, t.position))
                    .collect();
                combat::pick_target(
                    me.position,
                    me.facing,
                    &candidates,
                    range,
                    TARGET_HALF_ANGLE,
                )
            })
            .flatten();
        let target_at = target.and_then(|t| targets.iter().find(|c| c.holder == t));
        let upm = axcenity_core::units::UNITS_PER_METRE as f32;
        let warp = target_at.map(|t| {
            // Close enough that the blow lands inside the other body, not
            // at its skin: three quarters of the reach, plus a torso.
            // ... or nearer, for a blow whose far end gets less far ahead of
            // the body than from the chest (the Charge's forearm): it
            // lands from where the lunge stops, not from running on past
            // it, which a server can't see of a joined player in time.
            let reach = (ready.path.reach * 0.75 + 0.1) * upm;
            let punch = matches!(attack.striker, Striker::LeftFist | Striker::RightFist)
                && attack.contact == 0.0;
            // From behind, the back of the head is about at the middle, so
            // the fist goes as far past it instead (short of it, a punch
            // from behind never reached).
            let behind = t.facing.dot(t.position - me.position) > 0.0;
            let short = if behind { -PUNCH_SHORT } else { PUNCH_SHORT };
            let reach = forward_reach(world, assets, me, ready, &attack).map_or(reach, |ahead| {
                if punch {
                    ahead + short * upm
                } else {
                    reach.min(ahead - STRIKE_DEPTH * upm)
                }
            });
            // Where the other will be: where it's stepping in to, if it is.
            let there = fighter_in(world, t.holder)
                .and_then(|theirs| self.runs.get(&theirs)?.heading_to)
                .unwrap_or(t.position);
            let to = combat::lunge_to(me.position, there, reach, attack.lunge * upm)
                .unwrap_or(me.position);
            Warp {
                to: to_vector3(to),
                seconds: (ready.timing().window_start / attack.speed.max(0.1)).max(0.08),
                max_distance: attack.lunge * upm,
                face: Some(to_vector3(t.position)),
            }
        });
        let lunging = warp.map_or(0.0, |w| w.seconds);
        // A punch goes at the other's head, or chest, at their height.
        let punch = matches!(attack.striker, Striker::LeftFist | Striker::RightFist)
            && attack.contact == 0.0;
        let aim = target_at.filter(|_| punch).map_or(0.0, |t| {
            aim::rise(
                &me.hurt_capsules(world, assets, animators),
                &t.hurt_capsules(world, assets, animators),
                upm,
            )
        });
        // Stepping in from out of reach, a boxer steps back out once its
        // blows are done (`sync_run`).
        let stepped_in = warp.filter(|w| to_vec3(w.to).distance(me.position) > 0.05 * upm);
        let from = target_at
            .filter(|_| stepped_in.is_some() && tool_in_hand(world, me.holder).is_none())
            .map(|t| {
                Vec3::new(
                    t.position.x - me.position.x,
                    0.0,
                    t.position.z - me.position.z,
                )
                .length()
            });
        if let Some(controller) = me.controller {
            Order::Request(MoveRequest {
                speed_scale: attack_speed_scale(attack.weight),
                turn_limit: Some(ATTACK_TURN_LIMIT),
                warp,
                // Its front stays on the one it hits at as it steps, as a
                // boxer's does: walking, a blow used to turn the body the
                // way it went (round to the side while circling), so the
                // punch swung wide.
                face: target.map(|target| Face {
                    target,
                    while_moving: true,
                }),
            })
            .give(controllers, controller, &mut self.orders);
            if let Some(target) = target {
                let _ = world.set_property(controller, "LookTarget", Value::Instance(Some(target)));
            }
        }
        let run = self.runs.get_mut(&fighter).expect("made above");
        run.attack_track = track;
        run.recover = ready
            .recover
            .clone()
            .map(|(clip, length)| (clip, length, false));
        run.requested = me.controller.is_some();
        run.lunging = lunging;
        if run.rest.is_none() {
            run.rest = from;
        }
        run.aim = aim;
        run.aim_bias = aim::Bias::default();
        run.heading_to = Some(warp.map_or(me.position, |w| to_vec3(w.to)));
        // Stepping in, the lead (left) foot goes first, then the rear.
        if let Some(warp) = stepped_in {
            run.step_feet = Some((warp.seconds * FEET_STEP_AT, ragdoll::Side::Left));
        }
        run.lunge = warp.filter(|_| elsewhere).map(|warp| Lunge {
            from: me.position,
            to: to_vec3(warp.to),
            face: warp.face.map(to_vec3),
            seconds: warp.seconds,
            elapsed: 0.0,
        });
        if target.is_some() {
            run.target = target;
        }
        self.fired.push(Fired::AttackStarted {
            fighter,
            attack: attack.name,
        });
    }

    /// Keeps a fighter's clips, move request and properties in step with
    /// its phase. `square` is the opponent it squares up to.
    #[allow(clippy::too_many_arguments)]
    fn sync_run(
        &mut self,
        world: &mut World,
        assets: &Assets,
        controllers: &mut Controllers,
        fighter: InstanceId,
        me: &Character,
        prepared: &HashMap<String, Prepared>,
        square: Option<InstanceId>,
    ) {
        let run = self.runs.get_mut(&fighter).expect("made above");
        let frozen = run.fighter.frozen > 0.0;
        let phase = run.fighter.phase.clone();
        let speed = run.fighter.attack().map_or(1.0, |a| a.speed);
        // The recovery follows the attack's own clip.
        let mut recover = None;
        if let (Phase::Attacking { attack, .. }, Some(time)) = (&phase, run.fighter.clip_time())
            && let Some((clip, length, started)) = run.recover.as_mut()
            && !*started
            && prepared
                .get(attack)
                .is_some_and(|ready| time >= ready.path.duration - FADE_IN)
        {
            *started = true;
            recover = Some((clip.clone(), *length, run.attack_track.take()));
        }
        let attack_track = run.attack_track;
        let guard_track = run.guard_track;
        let blocking = matches!(phase, Phase::Blocking { .. });
        let guarded = blocking || (matches!(phase, Phase::Stunned { .. }) && guard_track.is_some());
        if let Some((clip, length, old)) = recover
            && let Some(animator) = me.animator
        {
            if let Some(old) = old {
                self.stop(world, old, FADE_IN);
            }
            let track = self.play(world, animator, &clip, length, speed, None);
            self.runs
                .get_mut(&fighter)
                .expect("made above")
                .attack_track = track;
        }
        // Hit stop holds the attack still.
        if let Some(track) = self.runs[&fighter].attack_track {
            let speed = if frozen { 0.0 } else { speed };
            if let Some(play) = self.plays.get_mut(&track) {
                play.speed = speed;
            }
            if let Some(state) = world.animation_track_mut(track) {
                state.speed = f64::from(speed);
            }
        }
        if !matches!(phase, Phase::Attacking { .. }) && attack_track.is_some() {
            self.runs
                .get_mut(&fighter)
                .expect("made above")
                .attack_track = None;
            self.runs.get_mut(&fighter).expect("made above").recover = None;
            if let Some(track) = attack_track {
                self.stop(world, track, FADE_OUT);
            }
        }
        // The guard: unarmed, a boxer's (`Guard`, round and round); with a
        // sword, or a character without one, the sword block held part way.
        let machine = me.animator.and_then(|a| {
            world
                .get(a)?
                .property("StateMachine")?
                .as_str()
                .map(str::to_owned)
        });
        let unarmed = moveset_property(world, fighter) == "Unarmed";
        if blocking && guard_track.is_none() {
            let boxer = unarmed
                .then(|| {
                    machine
                        .as_deref()
                        .and_then(|m| self.clip_of(assets, m, BOXER_GUARD_STATE))
                })
                .flatten();
            let track = match (me.animator, boxer) {
                (Some(animator), Some(clip)) => {
                    let length = self.length_of(assets, &clip).unwrap_or(1.1);
                    self.play_loop(world, animator, &clip, length)
                }
                (Some(animator), None) => machine
                    .as_deref()
                    .and_then(|m| self.clip_of(assets, m, GUARD_STATE))
                    .and_then(|clip| {
                        let length = self.length_of(assets, &clip).unwrap_or(1.2);
                        self.play(
                            world,
                            animator,
                            &clip,
                            length,
                            1.0,
                            Some(length * GUARD_HOLD),
                        )
                    }),
                _ => None,
            };
            if track.is_some() {
                self.runs.get_mut(&fighter).expect("made above").guard_track = track;
            }
        } else if !guarded && let Some(track) = guard_track {
            self.runs.get_mut(&fighter).expect("made above").guard_track = None;
            self.stop(world, track, FADE_OUT);
        }
        // The stance: squared up to someone unarmed, between blows (an
        // attack plays over it), and through a blow that doesn't put it
        // down, so the hands stay up as the head snaps back; not with the
        // guard up, which has its own.
        let stance = self.runs[&fighter].stance_track;
        let wants_stance = unarmed
            && square.is_some()
            && match &phase {
                Phase::Ready | Phase::Attacking { .. } => true,
                // Not while the guard stays up through a blow on it: the
                // stance started over the guard's own reaction and hid it.
                Phase::Stunned { weight, .. } => {
                    *weight < Weight::Knockdown && self.runs[&fighter].guard_track.is_none()
                }
                Phase::Blocking { .. } => false,
            };
        if wants_stance && stance.is_none() {
            if let (Some(animator), Some(clip)) = (
                me.animator,
                machine
                    .as_deref()
                    .and_then(|m| self.clip_of(assets, m, STANCE_STATE)),
            ) {
                let length = self.length_of(assets, &clip).unwrap_or(1.1);
                let track = self.play_loop(world, animator, &clip, length);
                // Each fighter bounces at its own pace and from its own
                // place in the loop, so two fighters are never in step.
                let bits = fighter.to_bits();
                let own = ((bits ^ (bits >> 29)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as f32
                    / (1u64 << 24) as f32;
                if let Some(state) = track.and_then(|t| world.animation_track_mut(t)) {
                    state.speed = f64::from(1.0 + STANCE_PACE * (2.0 * own - 1.0));
                    state.time = f64::from(length * own);
                }
                // Getting up, it comes up into the stance: the guard rising
                // and the body turning to its opponent as the legs
                // straighten, `GetUp` held under it until it's in.
                let rising = self
                    .reactions
                    .get(&me.holder)
                    .filter(|r| r.rising)
                    .and_then(|r| r.track);
                if let Some(rise) = rising {
                    self.reactions.remove(&me.holder);
                    self.retiring.push((rise, RISE_BLEND));
                    if let Some(state) = track.and_then(|t| world.animation_track_mut(t)) {
                        state.fade = f64::from(RISE_BLEND);
                    }
                } else if let Some(reacting) = self.reactions.get(&me.holder).and_then(|r| r.track)
                    && let Some(order) = world.animator_mut(animator).map(|a| a.start_order())
                    && let Some(state) = world.animation_track_mut(reacting)
                {
                    // A reaction playing as the stance comes in (a guard
                    // broken) stays over it.
                    state.order = order;
                }
                self.runs
                    .get_mut(&fighter)
                    .expect("made above")
                    .stance_track = track;
            }
        } else if !wants_stance && let Some(track) = stance {
            self.runs
                .get_mut(&fighter)
                .expect("made above")
                .stance_track = None;
            self.stop(world, track, STANCE_FADE);
        }
        // In the stance it keeps its eyes on the one it's squared up to,
        // down on the floor too.
        if wants_stance
            && let (Some(controller), Some(target)) = (me.controller, square)
            && world
                .get(controller)
                .and_then(|c| c.property("LookTarget"))
                .and_then(Value::as_instance)
                != Some(target)
        {
            let _ = world.set_property(controller, "LookTarget", Value::Instance(Some(target)));
        }
        // The move request.
        let run = self.runs.get_mut(&fighter).expect("made above");
        if let Some(controller) = me.controller {
            // Standing or guarding, it squares up to its nearest opponent
            // (`AutoTarget`): it turns to face them, and with its guard up
            // keeps facing them as it steps (so the guard covers them).
            let face = |while_moving| {
                square.map(|target| Face {
                    target,
                    while_moving,
                })
            };
            match phase {
                Phase::Blocking { .. } => {
                    let face = face(true);
                    if !run.requested || run.squared != face {
                        Order::Request(MoveRequest {
                            speed_scale: BLOCK_SPEED_SCALE,
                            turn_limit: None,
                            warp: None,
                            face,
                        })
                        .give(controllers, controller, &mut self.orders);
                    }
                    run.requested = true;
                    run.squared = face;
                }
                Phase::Ready if square.is_some() => {
                    // Near, it keeps facing them as it steps, circling or
                    // backing off as a boxer does; farther off it turns
                    // the way it walks.
                    let near = square
                        .and_then(|t| Character::of(world, t))
                        .is_some_and(|them| {
                            Vec3::new(
                                them.position.x - me.position.x,
                                0.0,
                                them.position.z - me.position.z,
                            )
                            .length()
                                < SQUARED_RANGE * axcenity_core::units::UNITS_PER_METRE as f32
                        });
                    let face = face(near);
                    let back = run.rest.take().and_then(|rest| {
                        let them = square.and_then(|t| Character::of(world, t))?;
                        let out = Vec3::new(
                            me.position.x - them.position.x,
                            0.0,
                            me.position.z - them.position.z,
                        );
                        let now = out.length();
                        let upm = axcenity_core::units::UNITS_PER_METRE as f32;
                        (now > 1e-3 && rest - now > 0.05 * upm).then(|| Warp {
                            to: to_vector3(them.position + out / now * rest),
                            seconds: STEP_OUT_TIME,
                            max_distance: rest - now,
                            face: Some(to_vector3(them.position)),
                        })
                    });
                    if let Some(warp) = &back {
                        // Stepping back out, the rear (right) foot first.
                        run.step_feet = Some((warp.seconds * FEET_STEP_AT, ragdoll::Side::Right));
                    }
                    if let Some(warp) = back {
                        Order::Request(MoveRequest {
                            face,
                            warp: Some(warp),
                            ..MoveRequest::default()
                        })
                        .give(controllers, controller, &mut self.orders);
                    } else if !run.requested || run.squared != face {
                        Order::Request(MoveRequest {
                            face,
                            ..MoveRequest::default()
                        })
                        .give(controllers, controller, &mut self.orders);
                    }
                    run.requested = true;
                    run.squared = face;
                }
                Phase::Ready | Phase::Stunned { .. } if run.requested => {
                    Order::Clear.give(controllers, controller, &mut self.orders);
                    run.requested = false;
                    run.squared = None;
                }
                Phase::Attacking { .. } => run.squared = None,
                _ => {}
            }
        }
    }

    /// Walking, a fighter's attack and guard leave the hips and legs to
    /// the walk (`LowerBodyWeight`), so a jab is thrown on the move;
    /// standing, or lunging at a target, the clip's own footwork plays.
    /// Squared up close, it shuffles instead (`SHUFFLE_EVERY`). `going` is
    /// how its controller means to walk (units a second: the player's keys
    /// or its `MoveDirection`, not a lunge or a push).
    fn sync_legs(
        &mut self,
        world: &mut World,
        fighter: InstanceId,
        going: Vec3,
        facing: Vec3,
        body: Option<InstanceId>,
        seconds: f32,
    ) {
        let Some(run) = self.runs.get_mut(&fighter) else {
            return;
        };
        run.lunging = (run.lunging - seconds).max(0.0);
        let walk = going.length();
        // Driven back by a blow isn't walking: a boxer keeps its stance's
        // legs and steps back (`react`). The push read as a walk and gave
        // the hips to the walk, which leaned the body 14 degrees into the
        // blow and hid its reaction.
        let reeling = matches!(run.fighter.phase, Phase::Stunned { .. });
        let moving = run.lunging <= 0.0 && walk > WALKING && !reeling;
        let shuffling = moving
            && matches!(run.fighter.phase, Phase::Ready)
            && run.stance_track.is_some()
            && run.squared.is_some_and(|face| face.while_moving);
        // A boxer's punch keeps its own footwork on the move too: the hips
        // turn into it and the rear heel comes up (the walk's legs under it
        // turned the hips 110 degrees off the punch and stepped through it).
        let boxing =
            matches!(run.fighter.phase, Phase::Attacking { .. }) && run.stance_track.is_some();
        let walking = moving && !shuffling && !boxing;
        run.shuffle = (run.shuffle - seconds).max(0.0);
        if shuffling
            && run.shuffle <= 0.0
            && run.step_feet.is_none()
            && let Some(body) = body
        {
            run.shuffle = SHUFFLE_EVERY;
            // The foot on the side it goes leads: going left, the left;
            // going in, the lead (left) foot; backing off, the rear.
            let left = Vec3::Y.cross(facing).normalize_or_zero();
            let (across, ahead) = (going.dot(left), going.dot(facing));
            let first = if across.abs() > ahead.abs() {
                if across > 0.0 {
                    ragdoll::Side::Left
                } else {
                    ragdoll::Side::Right
                }
            } else if ahead > 0.0 {
                ragdoll::Side::Left
            } else {
                ragdoll::Side::Right
            };
            let second = match first {
                ragdoll::Side::Left => ragdoll::Side::Right,
                ragdoll::Side::Right => ragdoll::Side::Left,
            };
            self.foot_steps.extend([(body, first), (body, second)]);
        }
        let Some(run) = self.runs.get_mut(&fighter) else {
            return;
        };
        let step = LEGS_RATE * seconds;
        let target = if walking { 0.0 } else { 1.0 };
        run.legs += (target - run.legs).clamp(-step, step);
        for track in [
            run.attack_track,
            run.guard_track,
            run.stance_track,
            run.ease_track,
        ]
        .into_iter()
        .flatten()
        {
            if let Some(state) = world.animation_track_mut(track) {
                state.lower_body = f64::from(run.legs);
            }
        }
    }

    /// The properties scripts read, as each fighter is after this step's
    /// blows.
    fn show_all(&mut self, world: &mut World) {
        for (&fighter, run) in self.runs.iter_mut() {
            let shown = (
                match run.fighter.phase {
                    Phase::Ready => "Ready",
                    Phase::Attacking { .. } => "Attacking",
                    Phase::Blocking { .. } => "Blocking",
                    Phase::Stunned { .. } => "Stunned",
                }
                .to_owned(),
                run.fighter
                    .attack()
                    .map(|a| a.name.clone())
                    .unwrap_or_default(),
                run.target.filter(|&t| world.contains(t)),
            );
            if shown != run.shown {
                let _ = world.set_property(fighter, "State", Value::String(shown.0.clone()));
                let _ =
                    world.set_property(fighter, "CurrentAttack", Value::String(shown.1.clone()));
                let _ = world.set_property(fighter, "Target", Value::Instance(shown.2));
                run.shown = shown;
            }
        }
    }

    /// A Fighter turned off, died or went away: its clips stop and its
    /// controller is its own again.
    /// The punching arm raised or lowered toward the other's head or chest
    /// as the punch plays (`aim.rs`); let go otherwise.
    fn aim_arm(
        &mut self,
        world: &mut World,
        assets: &Assets,
        animators: Option<&Animators>,
        fighter: InstanceId,
        me: &Character,
        prepared: &HashMap<String, Prepared>,
    ) {
        let Some(body) = me.body else {
            return;
        };
        let run = self.runs.get_mut(&fighter).expect("made above");
        if run.aim != 0.0
            && let Some(posed) = animators.and_then(|a| a.body_capsules(world, assets, body))
        {
            run.aim_bias.update(&posed, run.aim);
        }
        let playing = run
            .fighter
            .attack()
            .zip(run.fighter.clip_time())
            .filter(|_| run.aim != 0.0)
            .and_then(|(attack, time)| Some((prepared.get(&attack.name)?, time)));
        let placed = playing.and_then(|(ready, time)| {
            let model = model_of(world, assets, body)?;
            let mut place = ragdoll::placement(world, body, model.rig.as_deref()?)?;
            if let Some(lunge) = &run.lunge {
                place = lunge.place(place, me.position, me.facing);
            }
            Some((ready, time, place, place_of(world, me.root)?))
        });
        match placed {
            Some((ready, time, place, root)) => {
                let weight = aim::share(&ready.path, time);
                let asked = aim::move_arm(
                    world,
                    body,
                    me.root,
                    root,
                    &ready.path,
                    time,
                    place,
                    run.aim,
                    weight,
                    run.aim_bias.by,
                );
                run.aim_bias.last = asked.map(|(wrist, bone)| (wrist, bone, weight));
            }
            None => {
                run.aim_bias.last = None;
                aim::rest_arm(world, body);
            }
        }
    }

    fn end_run(
        &mut self,
        world: &mut World,
        controllers: &mut Controllers,
        fighter: InstanceId,
        me: &Character,
    ) {
        let Some(run) = self.runs.remove(&fighter) else {
            return;
        };
        aim::remove(world, me.body, me.root);
        for track in [
            run.attack_track,
            run.guard_track,
            run.stance_track,
            run.ease_track,
        ]
        .into_iter()
        .flatten()
        {
            self.stop(world, track, FADE_OUT);
        }
        if let Some(controller) = me.controller
            && run.requested
        {
            Order::Clear.give(controllers, controller, &mut self.orders);
        }
        let _ = world.set_property(fighter, "State", Value::String("Ready".to_owned()));
        let _ = world.set_property(fighter, "CurrentAttack", Value::String(String::new()));
    }

    /// What a blow does, once every fighter has moved.
    fn land(
        &mut self,
        world: &mut World,
        assets: &Assets,
        controllers: &mut Controllers,
        blow: Landed,
    ) -> Vec<HealthEvent> {
        let mut events = Vec::new();
        let defender_fighter = fighter_in(world, blow.target.holder)
            .filter(|&f| flag(world, f, "Enabled") && self.runs.contains_key(&f));
        let rolling = blow
            .target
            .controller
            .and_then(|c| controllers.movement(c))
            .is_some_and(|m| m.kind == MoveKind::Roll);
        let defender = Defender {
            facing: blow.target.facing,
            block_age: defender_fighter
                .and_then(|f| self.runs.get(&f))
                .and_then(|run| run.fighter.block_age()),
            invulnerable: rolling,
        };
        let scale = number(world, blow.fighter, "DamageScale", 1.0).max(0.0);
        // True when the blow ran the other's Health out.
        let mut deal = |world: &mut World, damage: f64| {
            if let Some(health) = blow.target.health
                && damage > 0.0
            {
                let dealt =
                    health::damage(world, health, damage * scale, Some(blow.attacker.holder));
                let died = dealt
                    .iter()
                    .any(|event| matches!(event, HealthEvent::Died { .. }));
                events.extend(dealt);
                return died;
            }
            false
        };
        match combat::resolve(&blow.attack, blow.travel, &defender) {
            Outcome::Hit { damage, weight, .. } => {
                let knocked_out = deal(world, damage);
                if let Some(run) = self.runs.get_mut(&blow.fighter) {
                    run.fighter.freeze(weight.hit_stop());
                }
                // In its stance (squared up, bare hands) as the blow lands.
                let mut boxer = false;
                // Knocked down, it's down until it's up again: on the floor,
                // then its `GetUp` (it fights again, and squares up in its
                // stance, only once it stands).
                let down = self.down_for(world, assets, &blow.target, weight);
                if let Some(run) = defender_fighter.and_then(|f| self.runs.get_mut(&f)) {
                    boxer = run.stance_track.is_some();
                    run.fighter.freeze(weight.hit_stop());
                    run.fighter.stun(down, weight);
                }
                self.react(world, assets, controllers, &blow, weight, boxer, false);
                self.feel.hit(
                    world,
                    controllers,
                    blow.attacker.controller,
                    (blow.target.holder, blow.target.controller),
                    blow.point,
                    blow.travel,
                    weight,
                );
                self.fired.push(Fired::Hit {
                    fighter: blow.fighter,
                    model: blow.target.holder,
                    damage: damage * scale,
                    weight,
                });
                if knocked_out {
                    self.fired.push(Fired::KnockedOut {
                        fighter: blow.fighter,
                        model: blow.target.holder,
                    });
                }
            }
            Outcome::Blocked {
                damage,
                stun,
                broke,
            } => {
                let knocked_out = deal(world, damage);
                if let Some(run) = self.runs.get_mut(&blow.fighter) {
                    run.fighter.freeze(Weight::Light.hit_stop());
                }
                // A boxer's guard (or its stance, raised at the last moment)
                // takes it.
                let mut boxer = false;
                if let Some(run) = defender_fighter.and_then(|f| self.runs.get_mut(&f)) {
                    boxer = run.guard_track.is_some() || run.stance_track.is_some();
                    run.fighter.freeze(Weight::Light.hit_stop());
                    run.fighter
                        .stun(stun, if broke { Weight::Heavy } else { Weight::Light });
                    if broke && let Some(track) = run.guard_track.take() {
                        self.stop(world, track, FADE_IN);
                    }
                }
                // On the guard it pushes the fists back and rocks the body;
                // a guard broken drives it back a step too.
                let weight = if broke {
                    Weight::Medium
                } else {
                    blow.attack.weight
                };
                if broke || boxer {
                    self.react(world, assets, controllers, &blow, weight, boxer, true);
                }
                self.feel.blocked(
                    world,
                    controllers,
                    (blow.target.holder, blow.target.controller),
                    blow.point,
                    blow.travel,
                    broke,
                );
                self.fired.push(Fired::Blocked {
                    fighter: blow.fighter,
                    model: blow.target.holder,
                    broke,
                });
                if knocked_out {
                    self.fired.push(Fired::KnockedOut {
                        fighter: blow.fighter,
                        model: blow.target.holder,
                    });
                }
            }
            Outcome::Parried { stun } => {
                if let Some(run) = self.runs.get_mut(&blow.fighter) {
                    run.fighter.stun(stun, Weight::Medium);
                }
                // The attacker recoils.
                let recoil = Landed {
                    fighter: blow.fighter,
                    attacker: blow.target,
                    target: blow.attacker,
                    attack: blow.attack.clone(),
                    point: blow.point,
                    travel: -blow.travel,
                    bone: String::new(),
                };
                self.react(
                    world,
                    assets,
                    controllers,
                    &recoil,
                    Weight::Light,
                    false,
                    false,
                );
                self.feel.parried(
                    world,
                    controllers,
                    (recoil.target.holder, recoil.target.controller),
                    recoil.point,
                    recoil.travel,
                );
                self.fired.push(Fired::Parried {
                    fighter: blow.fighter,
                    model: blow.target.holder,
                });
            }
            Outcome::Missed => {}
        }
        events
    }

    /// The one a blow landed on reacts by its weight; a `boxer` (in its
    /// stance) with the boxer's reactions by where it was struck, or with
    /// its guard's when it was `blocked` (on its guard: pushed only when
    /// the guard broke, as `weight` Medium says).
    #[allow(clippy::too_many_arguments)]
    fn react(
        &mut self,
        world: &mut World,
        assets: &Assets,
        controllers: &mut Controllers,
        blow: &Landed,
        weight: Weight,
        boxer: bool,
        blocked: bool,
    ) {
        let target = &blow.target;
        let machine = target
            .animator
            .and_then(|a| world.get(a))
            .and_then(|a| a.property("StateMachine"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let boxing = (boxer && weight < Weight::Knockdown)
            .then(|| {
                if blocked {
                    BOXER_BLOCKED
                } else {
                    boxer_reaction(blow)
                }
            })
            .filter(|state| self.clip_of(assets, &machine, state).is_some());
        // A ragdoll that's off flinches from the blow where it landed (a
        // boxer's own reaction does instead: the flinch threw its arms).
        let mut flinched = false;
        if boxing.is_none()
            && let Some(ragdoll) = target
                .body
                .and_then(|body| ragdoll::ragdoll_of(world, body))
            && !flag(world, ragdoll, "Enabled")
        {
            let bone = if blow.bone.is_empty() {
                "UpperChest"
            } else {
                &blow.bone
            };
            let body = ragdoll::body_of(world, ragdoll, bone)
                .or_else(|| ragdoll::body_of(world, ragdoll, "UpperChest"));
            if let (Some(body), Some(state)) = (body, world.ragdoll_mut(ragdoll)) {
                state.hits.push(RagdollHit {
                    body,
                    impulse: to_vector3(blow.travel * blow.attack.impulse),
                    point: Some(to_vector3(blow.point)),
                });
                flinched = true;
            }
        }
        let head = blow.bone.contains("Head") || blow.bone.contains("Neck");
        let (state, weight_of_clip) = match weight {
            _ if blocked && boxing.is_some() => (boxing, blocked_share(blow.attack.weight)),
            // A light blow gives way less.
            Weight::Light if boxing.is_some() => (boxing, BOXER_LIGHT),
            _ if boxing.is_some() => (boxing, 1.0),
            Weight::Light if flinched => (None, 0.0),
            Weight::Light => (Some(HIT_REACT), 0.5),
            Weight::Medium => (Some(HIT_REACT), 1.0),
            Weight::Heavy if head => (Some(HIT_HEAD), 1.0),
            Weight::Heavy => (Some(HIT_REACT), 1.0),
            Weight::Knockdown => (Some(KNOCKBACK), 1.0),
        };
        // On the guard it's only pushed when the guard broke.
        let gives = weight == Weight::Light && boxing.is_some() && !blocked;
        let pushed = weight >= Weight::Medium || gives;
        // A boxer driven back steps back, the rear (right) foot first,
        // rather than sliding on its feet.
        if pushed
            && boxing.is_some()
            && let Some(run) = fighter_in(world, target.holder).and_then(|f| self.runs.get_mut(&f))
        {
            run.step_feet = Some((GIVE_STEP_AT, ragdoll::Side::Right));
        }
        if pushed && let Some(controller) = target.controller {
            let mut push = blow.travel * if gives { BOXER_GIVE } else { knockback(weight) };
            // Driven back off its feet, not thrown: a lift of 2 units a
            // second takes the feet about 2.5 cm off the floor (6 did 13 cm,
            // and the body looked thrown).
            if weight == Weight::Knockdown {
                push.y = KNOCKDOWN_LIFT;
            }
            Order::Interrupt(Interrupt {
                kind: if weight == Weight::Knockdown {
                    MoveKind::Down
                } else {
                    MoveKind::Stagger
                },
                seconds: self.down_for(world, assets, target, weight),
                push: to_vector3(push),
            })
            .give(controllers, controller, &mut self.orders);
        }
        let Some(state) = state else {
            return;
        };
        let Some(animator) = target.animator else {
            return;
        };
        let Some(clip) = self.clip_of(assets, &machine, state) else {
            return;
        };
        let length = self.length_of(assets, &clip).unwrap_or(0.4);
        if let Some(old) = self.reactions.remove(&target.holder).and_then(|r| r.track) {
            self.stop(world, old, FADE_IN);
        }
        let knockdown = weight == Weight::Knockdown;
        // A jab's snaps back quicker.
        let speed = if weight == Weight::Light && boxing.is_some() && !blocked {
            BOXER_LIGHT_SPEED
        } else {
            1.0
        };
        let track = self.play_weighted(
            world,
            animator,
            &clip,
            length,
            speed,
            knockdown.then_some(length),
            weight_of_clip,
        );
        self.reactions.insert(
            target.holder,
            Reaction {
                track,
                left: if knockdown {
                    weight.stun()
                } else {
                    length / speed
                },
                get_up: knockdown,
                rising: false,
            },
        );
    }

    fn step_reactions(&mut self, world: &mut World, assets: &Assets, seconds: f32) {
        let mut retired = Vec::new();
        self.retiring.retain_mut(|(track, left)| {
            *left -= seconds;
            let done = *left <= 0.0;
            if done {
                retired.push(*track);
            }
            !done
        });
        for track in retired {
            self.stop(world, track, 0.0);
        }
        let holders: Vec<InstanceId> = self.reactions.keys().copied().collect();
        for holder in holders {
            let Some(reaction) = self.reactions.get_mut(&holder) else {
                continue;
            };
            reaction.left -= seconds;
            if reaction.left > 0.0 {
                continue;
            }
            let Some(reaction) = self.reactions.remove(&holder) else {
                continue;
            };
            if !reaction.get_up {
                // A clip that played out has faded already.
                continue;
            }
            let Some(me) = Character::of(world, holder).filter(|c| c.alive(world)) else {
                continue;
            };
            let Some(animator) = me.animator else {
                continue;
            };
            let machine = world
                .get(animator)
                .and_then(|a| a.property("StateMachine"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            let clip = self.get_up_clip(assets, &machine);
            let old = reaction.track;
            if let Some(clip) = clip {
                let length = self.length_of(assets, &clip).unwrap_or(1.5);
                let track = self.play(world, animator, &clip, length, 1.0, None);
                // From the settled pose on the floor into getting up, the
                // lying clip held under it until it's in.
                if let Some(state) = track.and_then(|t| world.animation_track_mut(t)) {
                    state.fade = f64::from(LIE_BLEND);
                }
                if let Some(old) = old {
                    self.retiring.push((old, LIE_BLEND));
                }
                self.reactions.insert(
                    holder,
                    Reaction {
                        track,
                        left: length,
                        get_up: false,
                        rising: true,
                    },
                );
            } else if let Some(old) = old {
                self.stop(world, old, FADE_IN);
            }
        }
    }

    /// Fight clips near their end fade out (or hold their last frame), so
    /// the state machine takes over smoothly.
    fn step_plays(&mut self, world: &mut World, seconds: f32) {
        let mut ending = Vec::new();
        for (&track, play) in self.plays.iter_mut() {
            if !world.contains(track) {
                ending.push((track, None));
                continue;
            }
            play.time += seconds * play.speed;
            if play.looping {
                play.time %= play.length.max(1.0e-3);
                continue;
            }
            if let Some(hold) = play.hold_at {
                if play.time >= hold && play.speed != 0.0 {
                    play.speed = 0.0;
                    play.time = hold;
                    if let Some(state) = world.animation_track_mut(track) {
                        state.speed = 0.0;
                        state.time = f64::from(hold);
                    }
                }
                continue;
            }
            let left = (play.length - play.time) / play.speed.max(0.01);
            if play.speed > 0.0 && left <= FADE_OUT {
                ending.push((track, Some(left.max(0.03))));
            }
        }
        for (track, fade) in ending {
            self.plays.remove(&track);
            if let Some(fade) = fade {
                stop_track(world, track, fade);
            }
        }
    }

    fn step_weights(&mut self, world: &mut World, seconds: f32) {
        let mut busy: BTreeMap<InstanceId, bool> = BTreeMap::new();
        for (&fighter, run) in &self.runs {
            let animator = world
                .get(fighter)
                .and_then(|f| f.parent())
                .and_then(|holder| skinned_body(world, holder))
                .and_then(|body| child_of(world, body, ClassName::Animator));
            if let Some(animator) = animator {
                *busy.entry(animator).or_default() |= run.fighter.phase != Phase::Ready;
            }
        }
        for &holder in self.reactions.keys() {
            if let Some(animator) = skinned_body(world, holder)
                .and_then(|body| child_of(world, body, ClassName::Animator))
            {
                busy.insert(animator, true);
            }
        }
        for (animator, busy) in busy {
            if let Some(state) = world.animator_mut(animator) {
                state.combat_weight = eased(state.combat_weight, busy, seconds);
            }
        }
    }

    /// Plays `clip` on `animator` from its start, over the state machine,
    /// at full weight.
    fn play(
        &mut self,
        world: &mut World,
        animator: InstanceId,
        clip: &str,
        length: f32,
        speed: f32,
        hold_at: Option<f32>,
    ) -> Option<InstanceId> {
        self.play_weighted(world, animator, clip, length, speed, hold_at, 1.0)
    }

    #[allow(clippy::too_many_arguments)]
    fn play_weighted(
        &mut self,
        world: &mut World,
        animator: InstanceId,
        clip: &str,
        length: f32,
        speed: f32,
        hold_at: Option<f32>,
        weight: f32,
    ) -> Option<InstanceId> {
        let key = (animator, clip.to_owned());
        let track = match self.tracks.get(&key) {
            Some(&track) if world.animation_track(track).is_some() => track,
            _ => {
                let animation = world.create(ClassName::Animation).ok()?;
                let name = clip
                    .rsplit('/')
                    .next()
                    .unwrap_or(clip)
                    .trim_end_matches(".anim.json");
                let _ = world.set_name(animation, name);
                let _ = world.set_property(animation, "Clip", Value::String(clip.to_owned()));
                let _ = world.set_parent(animation, Some(animator));
                let track = world.load_animation(animator, animation)?;
                self.tracks.insert(key, track);
                track
            }
        };
        let order = world.animator_mut(animator)?.start_order();
        let state = world.animation_track_mut(track)?;
        state.playing = true;
        state.stopping = false;
        state.time = 0.0;
        state.speed = f64::from(speed);
        state.target_weight = f64::from(weight);
        state.fade = f64::from(FADE_IN);
        state.order = order;
        self.plays.insert(
            track,
            Play {
                length,
                time: 0.0,
                speed,
                hold_at: hold_at.map(|h| h.min(length - 1.0 / 60.0).max(0.0)),
                looping: false,
            },
        );
        Some(track)
    }

    /// Plays `clip` round and round until it's stopped.
    fn play_loop(
        &mut self,
        world: &mut World,
        animator: InstanceId,
        clip: &str,
        length: f32,
    ) -> Option<InstanceId> {
        let track = self.play(world, animator, clip, length, 1.0, None)?;
        if let Some(state) = world.animation_track_mut(track) {
            state.looped = Some(true);
        }
        if let Some(play) = self.plays.get_mut(&track) {
            play.looping = true;
        }
        Some(track)
    }

    fn stop(&mut self, world: &mut World, track: InstanceId, fade: f32) {
        self.plays.remove(&track);
        stop_track(world, track, fade);
    }
}

fn stop_track(world: &mut World, track: InstanceId, fade: f32) {
    if let Some(state) = world.animation_track_mut(track)
        && (state.playing || state.weight > 0.0)
    {
        state.playing = false;
        state.stopping = true;
        state.target_weight = 0.0;
        state.fade = f64::from(fade);
        if state.speed == 0.0 {
            state.speed = 1.0;
        }
    }
}

/// An attack's clip, its strike path on this body, its recovery clip and
/// (with a blade) the blade's length in metres.
#[derive(Clone)]
struct Prepared {
    clip: String,
    path: Arc<StrikePath>,
    recover: Option<(String, f32)>,
    blade: f32,
}

impl Prepared {
    fn timing(&self) -> Timing {
        Timing {
            duration: self.path.duration
                + self
                    .recover
                    .as_ref()
                    .map_or(0.0, |(_, length)| length - FADE_IN),
            window_start: self.path.window.start,
            window_end: self.path.window.end,
        }
    }
}

/// The body parts a striker strikes with, the leading one first.
fn parts_of(striker: Striker) -> Vec<BodyPart> {
    match striker {
        Striker::LeftFist => vec![
            BodyPart::Hand(BodySide::Left),
            BodyPart::Forearm(BodySide::Left),
        ],
        Striker::RightFist | Striker::RightWeapon => vec![
            BodyPart::Hand(BodySide::Right),
            BodyPart::Forearm(BodySide::Right),
        ],
        Striker::LeftFoot => vec![
            BodyPart::Foot(BodySide::Left),
            BodyPart::Shin(BodySide::Left),
        ],
        Striker::RightFoot => vec![
            BodyPart::Foot(BodySide::Right),
            BodyPart::Shin(BodySide::Right),
        ],
    }
}

/// How far ahead of `me` (its root, along its facing) the far end of
/// `ready`'s blow gets in its window, in units, posed as `me` is now.
fn forward_reach(
    world: &World,
    assets: &Assets,
    me: &Character,
    ready: &Prepared,
    attack: &Attack,
) -> Option<f32> {
    let model = model_of(world, assets, me.body?)?;
    let place = ragdoll::placement(world, me.body?, model.rig.as_deref()?)?;
    let window = ready.path.window;
    let steps = ((window.end - window.start) * 60.0).ceil().max(1.0) as usize;
    (0..=steps)
        .map(|step| window.start + (window.end - window.start) * step as f32 / steps as f32)
        .flat_map(|time| striking_capsules(&ready.path, attack, time, place, ready.blade))
        .flat_map(|capsule| {
            [capsule.a, capsule.b].map(|end| (end - me.position).dot(me.facing) + capsule.radius)
        })
        .reduce(f32::max)
}

/// The capsules that strike at `time`, in the world; a weapon adds its
/// blade past the hand, along the forearm, and an attack's `contact`
/// widens them.
fn striking_capsules(
    path: &StrikePath,
    attack: &Attack,
    time: f32,
    place: glam::Mat4,
    blade: f32,
) -> Vec<Capsule> {
    let mut capsules = path.capsules_at(time, place);
    let (scale, _, _) = place.to_scale_rotation_translation();
    let scale = (scale.x.abs() * scale.y.abs() * scale.z.abs()).cbrt();
    for capsule in &mut capsules {
        capsule.radius += attack.contact * scale;
    }
    if attack.striker == Striker::RightWeapon
        && let (Some(hand), Some(forearm)) = (capsules.first(), capsules.get(1))
    {
        let along = (hand.b - forearm.a).normalize_or_zero();
        let blade = Capsule {
            bone: hand.bone.clone(),
            a: hand.b,
            b: hand.b + along * blade * scale,
            radius: BLADE_RADIUS * scale,
        };
        capsules.insert(0, blade);
    }
    capsules
}

/// A Tool's longest side, in metres: its blade's length.
fn tool_length(world: &World, tool: InstanceId) -> f32 {
    let longest = world
        .descendants_iter(tool)
        .filter_map(|id| {
            let part = world.get(id)?;
            part.class()
                .is_base_part()
                .then(|| part.property("Size").and_then(Value::as_vector3))
                .flatten()
        })
        .map(|size| size.x.max(size.y).max(size.z))
        .fold(0.0f32, f32::max);
    if longest > 0.0 {
        longest * axcenity_core::units::METRES_PER_UNIT as f32
    } else {
        BLADE_LENGTH
    }
}

fn model_of(world: &World, assets: &Assets, part: InstanceId) -> Option<Arc<Model>> {
    let mesh = world.get(part)?.property("MeshId")?.as_str()?.to_owned();
    match assets.model_slot(&mesh) {
        Slot::Ready(model) => Some(model),
        _ => None,
    }
}

impl CombatSystem {
    /// The knockouts since the last call, on the server: (the winner's
    /// Fighter, the model it knocked out). Win or Lose counts them
    /// (`crate::game_result`).
    pub(crate) fn take_knockouts(&self) -> Vec<(InstanceId, InstanceId)> {
        std::mem::take(&mut self.state.0.borrow_mut().knocked_out)
    }
}

impl GameSystem for CombatSystem {
    fn added(&self, lua: &Lua) {
        lua.set_app_data(self.state.clone());
    }

    fn methods(&self, lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
        methods(lua)
    }

    fn read_only(&self, class: ClassName, key: &str) -> Option<String> {
        if class != ClassName::Fighter {
            return None;
        }
        axcenity_core::schema::SCRIPT_READ_ONLY
            .iter()
            .find(|(c, k, _)| *c == class && *k == key)
            .map(|(_, _, why)| (*why).to_owned())
    }

    fn requested(&self, name: &str, target: InstanceId, player: InstanceId, args: &[RemoteValue]) {
        if name == ASK_REQUEST
            && let Some(ask) = Ask::from_remote(args)
        {
            self.state
                .0
                .borrow_mut()
                .asks
                .push((target, ask, Some(player)));
        } else if name == LANDED_REQUEST {
            self.state.0.borrow_mut().landings.push((target, player));
        } else if name == FIGHTER_ORDER
            && let Some(order) = Order::from_remote(args)
        {
            // Only from the server, on a device (`ScriptRuntime` routes
            // it); `step_combat` gives it to this device's own character.
            self.state.0.borrow_mut().received.push((target, order));
        }
    }

    /// `AttackStarted`, `Hit`, `Blocked`, `Parried` and `KnockedOut`, on the server's
    /// side and its own device's.
    fn fire_events(&self, runtime: &mut ScriptRuntime, world: &mut World) -> bool {
        let fired = {
            let mut state = self.state.0.borrow_mut();
            let fired = std::mem::take(&mut state.fired);
            for event in &fired {
                if let Fired::KnockedOut { fighter, model } = event {
                    state.knocked_out.push((*fighter, *model));
                }
            }
            fired
        };
        if fired.is_empty() {
            return false;
        }
        let sides: &[Side] = if runtime.is_dedicated() {
            &[Side::Server]
        } else {
            &[Side::Server, Side::Client]
        };
        for &side in sides {
            runtime.run_on(side, world, |lua| {
                let exists =
                    |id: InstanceId| axcenity_script::lent_world(lua).is_ok_and(|w| w.contains(id));
                for event in &fired {
                    match event {
                        Fired::AttackStarted { fighter, attack } if exists(*fighter) => {
                            system::fire_instance_event(
                                lua,
                                *fighter,
                                "AttackStarted",
                                attack.as_str(),
                            );
                        }
                        Fired::Hit {
                            fighter,
                            model,
                            damage,
                            weight,
                        } if exists(*fighter) => {
                            system::fire_instance_event(
                                lua,
                                *fighter,
                                "Hit",
                                (
                                    exists(*model).then_some(LuaInstance(*model)),
                                    *damage,
                                    weight.name(),
                                ),
                            );
                        }
                        Fired::Blocked {
                            fighter,
                            model,
                            broke,
                        } if exists(*fighter) => {
                            system::fire_instance_event(
                                lua,
                                *fighter,
                                "Blocked",
                                (exists(*model).then_some(LuaInstance(*model)), *broke),
                            );
                        }
                        Fired::Parried { fighter, model } if exists(*fighter) => {
                            system::fire_instance_event(
                                lua,
                                *fighter,
                                "Parried",
                                exists(*model).then_some(LuaInstance(*model)),
                            );
                        }
                        Fired::KnockedOut { fighter, model } if exists(*fighter) => {
                            system::fire_instance_event(
                                lua,
                                *fighter,
                                "KnockedOut",
                                exists(*model).then_some(LuaInstance(*model)),
                            );
                        }
                        _ => {}
                    }
                }
            });
            runtime.fire_change_rounds(world);
        }
        true
    }
}

/// `Attack(name?)`, `HeavyAttack()` and `Block(held)`. On the server they
/// ask for any Fighter; in a ClientScript, only for the player's own
/// character's (sent to the server when this device follows one).
fn methods(lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
    fn ask(lua: &Lua, fighter: InstanceId, ask: Ask, method: &str) -> mlua::Result<()> {
        let holder = {
            let world = axcenity_script::lent_world(lua)?;
            world.get(fighter).ok_or_else(system::destroyed)?.parent()
        };
        if system::side(lua) == Side::Client {
            let player = system::local_player(lua);
            let owner = holder.and_then(|holder| {
                let world = axcenity_script::lent_world(lua).ok()?;
                system::player_of(&world, holder)
            });
            if player.is_none() || owner != player {
                return Err(mlua::Error::runtime(format!(
                    "Fighter:{method} in a ClientScript works only on the Fighter in the player's own character; a Script can call it on any"
                )));
            }
            if system::is_following(lua) {
                if let Some(player) = player {
                    system::send_request(lua, ASK_REQUEST, fighter, player, ask.remote());
                }
                return Ok(());
            }
        }
        let Some(shared) = lua.app_data_ref::<Shared>().map(|s| s.clone()) else {
            return Ok(());
        };
        shared.0.borrow_mut().asks.push((fighter, ask, None));
        Ok(())
    }
    let attack = lua.create_function(|lua, (this, name): (LuaInstance, Option<String>)| {
        ask(lua, this.0, Ask::Attack(name), "Attack")
    })?;
    let heavy =
        lua.create_function(|lua, this: LuaInstance| ask(lua, this.0, Ask::Heavy, "HeavyAttack"))?;
    let block = lua.create_function(|lua, (this, held): (LuaInstance, Option<bool>)| {
        ask(lua, this.0, Ask::Block(held.unwrap_or(true)), "Block")
    })?;
    Ok(vec![
        (ClassName::Fighter, "Attack", attack),
        (ClassName::Fighter, "HeavyAttack", heavy),
        (ClassName::Fighter, "Block", block),
    ])
}

#[cfg(test)]
mod tests {
    use axcenity_core::input::{InputKind, InputState};
    use axcenity_core::{KeyCode, UserInputType};

    use super::*;

    /// A character Model holding a player-controlled Fighter.
    fn world_with_fighter() -> (World, InstanceId, InstanceId) {
        let mut world = World::new();
        let model = world.create(ClassName::Model).unwrap();
        world.set_parent(model, Some(world.workspace())).unwrap();
        let fighter = world.create(ClassName::Fighter).unwrap();
        world.set_parent(fighter, Some(model)).unwrap();
        (world, model, fighter)
    }

    fn input(state: &InputState) -> PromptInput {
        PromptInput {
            game: state.clone(),
            map: InputMap::default(),
            gamepad: false,
            clicks: Vec::new(),
            mouse: [0.0, 0.0],
            wheel: 0.0,
        }
    }

    fn click(state: &mut InputState, pressed: bool) {
        state.apply(&InputKind::MouseButton {
            button: UserInputType::MouseButton1,
            pressed,
            position: [0.0, 0.0],
        });
    }

    /// Primary attacks as it goes down; held, it asks once for a heavy
    /// attack; Block asks as it's pressed and let go.
    #[test]
    fn the_players_keys_attack_hold_for_heavy_and_block() {
        let (world, model, fighter) = world_with_fighter();
        let mut state = State::default();
        let mut held = InputState::default();
        let step = |state: &mut State, held: &InputState| {
            state.keys_step(&world, Some(model), &input(held), false, 0.1)
        };
        assert_eq!(step(&mut state, &held), []);
        click(&mut held, true);
        assert_eq!(step(&mut state, &held), [(fighter, Ask::Attack(None))]);
        // Held 0.1, 0.2, 0.3 s, then past HEAVY_HOLD.
        for _ in 0..3 {
            assert_eq!(step(&mut state, &held), []);
        }
        assert_eq!(step(&mut state, &held), [(fighter, Ask::Heavy)]);
        assert_eq!(step(&mut state, &held), []);
        click(&mut held, false);
        assert_eq!(step(&mut state, &held), []);
        held.apply(&InputKind::Key {
            key: KeyCode::F,
            pressed: true,
        });
        assert_eq!(step(&mut state, &held), [(fighter, Ask::Block(true))]);
        assert_eq!(step(&mut state, &held), []);
        // Locked (a dialogue), the guard drops and nothing attacks.
        click(&mut held, true);
        assert_eq!(
            state.keys_step(&world, Some(model), &input(&held), true, 0.1),
            [(fighter, Ask::Block(false))]
        );
    }

    /// Not player controlled, or holding a Tool with bare hands, the keys
    /// leave it alone.
    #[test]
    fn the_keys_leave_a_scripted_fighter_and_a_tool_in_hand_alone() {
        let (mut world, model, fighter) = world_with_fighter();
        let mut held = InputState::default();
        click(&mut held, true);
        world
            .set_property(fighter, "PlayerControlled", Value::Bool(false))
            .unwrap();
        let mut state = State::default();
        assert_eq!(
            state.keys_step(&world, Some(model), &input(&held), false, 0.1),
            []
        );
        world
            .set_property(fighter, "PlayerControlled", Value::Bool(true))
            .unwrap();
        let inventory = world.create(ClassName::Inventory).unwrap();
        world.set_parent(inventory, Some(model)).unwrap();
        let tool = world.create(ClassName::Tool).unwrap();
        world.set_parent(tool, Some(inventory)).unwrap();
        world
            .set_property(inventory, "Equipped", Value::Instance(Some(tool)))
            .unwrap();
        assert_eq!(axcenity_core::tool::equipped(&world, inventory), Some(tool));
        assert_eq!(
            state.keys_step(&world, Some(model), &input(&held), false, 0.1),
            []
        );
    }

    #[test]
    fn asks_go_through_a_request_and_back() {
        for ask in [
            Ask::Attack(None),
            Ask::Attack(Some("Hook".into())),
            Ask::Heavy,
            Ask::Block(true),
            Ask::Block(false),
        ] {
            assert_eq!(Ask::from_remote(&ask.remote()), Some(ask));
        }
    }
}
