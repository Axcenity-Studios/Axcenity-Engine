//! Humanoid (Phase 46): one front for a character's pieces.
//!
//! A Humanoid finds (or makes) its parent's character controller, Health,
//! Inventory and Animator, and stores nothing of its own but
//! `BreakJointsOnDeath` and `RagdollOnDeath`: its other properties read and
//! write the pieces' ([`CONTROLLER_FIELDS`], [`HEALTH_FIELDS`]), and its
//! methods call theirs. The runtime keeps what it needs between frames in
//! [`Humanoids`]: each `MoveTo` walk (along a path on the navigation mesh,
//! by the controller's `MoveDirection`), and each Humanoid's state, which
//! it works out from the pieces every frame and fires `StateChanged` for.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use axcenity_anim::files::Motion;
use axcenity_anim::read_state_machine;
use axcenity_assets::Assets;
use axcenity_character::Controllers;
use axcenity_character::climb::HoldKind;
use axcenity_core::locomotion::MoveKind;
use axcenity_core::{ClassName, InstanceId, PhaseHold, PlayRequest, Value, Vector3, World};
use axcenity_nav::{NavMesh, SharedNavMesh};
use mlua::{FromLua, Function, Lua};

use axcenity_script::LuaInstance;
use axcenity_script::system::{self, LuaVector3, destroyed, type_name};
use axcenity_script::{lent_world as world, lent_world_mut as world_mut};

use crate::health::{self, HealthEvent};

/// Humanoid properties that are its controller's.
pub const CONTROLLER_FIELDS: [&str; 7] = [
    "WalkSpeed",
    "RunSpeed",
    "JumpHeight",
    "Sit",
    "PlatformStand",
    "AutoRotate",
    "MoveDirection",
];
/// Humanoid properties that are its Health's.
pub const HEALTH_FIELDS: [&str; 4] = [
    "Health",
    "MaxHealth",
    "DisplayName",
    "HealthDisplayDistance",
];

/// A walk that hasn't arrived after this many seconds ends with
/// `MoveToFinished(false)`.
const MOVE_TIMEOUT: f32 = 8.0;
/// How near across the ground the feet come to a walk's end to arrive.
const ARRIVE: f32 = 0.5;
/// How near they come to a corner on the way before heading for the next.
const CORNER: f32 = 0.3;
/// A walk to a part plans again once the part has moved this far.
const REPLAN: f32 = 1.0;

/// What a Humanoid's character is doing: `Enum.HumanoidStateType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// On the ground, standing or walking.
    Running,
    /// Rising after a jump.
    Jumping,
    /// Falling.
    Freefall,
    /// The frame it lands.
    Landed,
    /// On a Seat.
    Seated,
    /// In water deep enough to swim (advanced physics AP1d).
    Swimming,
    /// On a ladder or a wall (advanced physics AP2d).
    Climbing,
    /// A Ragdoll in it is on.
    Ragdoll,
    /// Its Health is 0.
    Dead,
}

impl State {
    pub const ALL: [State; 9] = [
        State::Running,
        State::Jumping,
        State::Freefall,
        State::Landed,
        State::Seated,
        State::Swimming,
        State::Climbing,
        State::Ragdoll,
        State::Dead,
    ];

    pub fn name(self) -> &'static str {
        match self {
            State::Running => "Running",
            State::Jumping => "Jumping",
            State::Freefall => "Freefall",
            State::Landed => "Landed",
            State::Seated => "Seated",
            State::Swimming => "Swimming",
            State::Climbing => "Climbing",
            State::Ragdoll => "Ragdoll",
            State::Dead => "Dead",
        }
    }

    fn item(self) -> impl mlua::IntoLua {
        system::humanoid_state_item(self.name())
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.name() == name)
    }
}

/// Something a Humanoid did, waiting to be fired on both sides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HumanoidEvent {
    /// `MoveToFinished(reached)`.
    MoveToFinished { humanoid: InstanceId, reached: bool },
    /// `StateChanged(old, new)`.
    StateChanged {
        humanoid: InstanceId,
        old: State,
        new: State,
    },
    /// `Died()`.
    Died { humanoid: InstanceId },
}

impl HumanoidEvent {
    pub fn humanoid(self) -> InstanceId {
        match self {
            HumanoidEvent::MoveToFinished { humanoid, .. }
            | HumanoidEvent::StateChanged { humanoid, .. }
            | HumanoidEvent::Died { humanoid } => humanoid,
        }
    }
}

/// What a script asked of a Humanoid's walk, for the runtime to take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Request {
    /// `MoveTo(target, part?)`: with a part, the target keeps its offset
    /// from the part as it moves.
    MoveTo {
        humanoid: InstanceId,
        target: Vector3,
        part: Option<(InstanceId, Vector3)>,
    },
    /// `Move(direction)`: stop following any `MoveTo`.
    Stop { humanoid: InstanceId },
}

/// Scripts' requests on both sides, until the next step takes them.
#[derive(Clone, Default)]
pub struct Requests(pub Rc<RefCell<Vec<Request>>>);

/// Each Humanoid's state as the step last worked it out, which both
/// sides' `GetState` read.
#[derive(Clone, Default)]
pub struct States(pub Rc<RefCell<HashMap<InstanceId, State>>>);

/// The parent a Humanoid fronts: a Model, or a part.
fn holder(world: &World, humanoid: InstanceId) -> Option<InstanceId> {
    let parent = world.get(humanoid)?.parent()?;
    let class = world.get(parent)?.class();
    (class == ClassName::Model || class.is_base_part()).then_some(parent)
}

fn child_where(
    world: &World,
    holder: InstanceId,
    test: impl Fn(ClassName) -> bool,
) -> Option<InstanceId> {
    world
        .get(holder)?
        .children()
        .iter()
        .copied()
        .find(|&child| {
            world
                .get(child)
                .is_some_and(|instance| test(instance.class()))
        })
}

/// The character's pieces, as they are now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pieces {
    pub controller: Option<InstanceId>,
    pub health: Option<InstanceId>,
    pub inventory: Option<InstanceId>,
    pub animator: Option<InstanceId>,
}

impl Pieces {
    pub fn of(world: &World, holder: InstanceId) -> Self {
        let animator = world.descendants_iter(holder).find(|&id| {
            world
                .get(id)
                .is_some_and(|instance| instance.class() == ClassName::Animator)
                && axcenity_core::tool::tool_of(world, id).is_none()
        });
        Self {
            controller: child_where(world, holder, ClassName::is_character_controller),
            health: child_where(world, holder, |class| class == ClassName::Health),
            inventory: child_where(world, holder, |class| class == ClassName::Inventory),
            animator,
        }
    }
}

/// The pieces of the Humanoid's character, making each one it lacks in
/// its parent: a ThirdPersonController, a Health, an Inventory and an
/// Animator (with no state machine). `None` when it isn't in a Model or a
/// part.
pub fn ensure_pieces(world: &mut World, humanoid: InstanceId) -> Option<Pieces> {
    let holder = holder(world, humanoid)?;
    let mut pieces = Pieces::of(world, holder);
    let mut make = |class: ClassName| {
        let id = world.create(class).ok()?;
        world.set_name(id, class.as_str()).ok()?;
        world.set_parent(id, Some(holder)).ok()?;
        Some(id)
    };
    if pieces.controller.is_none() {
        pieces.controller = make(ClassName::ThirdPersonController);
    }
    if pieces.health.is_none() {
        pieces.health = make(ClassName::Health);
    }
    if pieces.inventory.is_none() {
        pieces.inventory = make(ClassName::Inventory);
    }
    if pieces.animator.is_none() {
        pieces.animator = make(ClassName::Animator);
    }
    Some(pieces)
}

/// The Humanoid in `holder`, if it has one.
fn humanoid_in(world: &World, holder: InstanceId) -> Option<InstanceId> {
    child_where(world, holder, |class| class == ClassName::Humanoid)
}

/// The piece and its property that the Humanoid property `key` is (made
/// in the character if it has none).
pub(crate) fn field(
    lua: &Lua,
    humanoid: InstanceId,
    key: &str,
) -> mlua::Result<(InstanceId, &'static str)> {
    let mut world = world_mut(lua)?;
    world.get(humanoid).ok_or_else(destroyed)?;
    let pieces = ensure_pieces(&mut world, humanoid).ok_or_else(|| {
        mlua::Error::runtime(format!(
            "Avatar.{key} needs the Avatar to be in a character's Model"
        ))
    })?;
    let (piece, name) = if let Some(&name) = CONTROLLER_FIELDS.iter().find(|&&f| f == key) {
        (pieces.controller, name)
    } else if let Some(&name) = HEALTH_FIELDS.iter().find(|&&f| f == key) {
        (pieces.health, name)
    } else {
        return Err(mlua::Error::runtime(format!("{key} isn't an Avatar field")));
    };
    piece
        .map(|piece| (piece, name))
        .ok_or_else(|| mlua::Error::runtime(format!("Avatar.{key}'s piece couldn't be made")))
}

/// Whether `key` is a property a Humanoid reads from its pieces.
pub fn is_field(key: &str) -> bool {
    CONTROLLER_FIELDS.contains(&key) || HEALTH_FIELDS.contains(&key)
}

/// Reading `humanoid.<key>`: the piece's property.
pub fn get(lua: &Lua, humanoid: InstanceId, key: &str) -> mlua::Result<mlua::Value> {
    let (piece, name) = field(lua, humanoid, key)?;
    system::get_property(lua, piece, name)
}

/// Writing `humanoid.<key>`: the piece's property, as setting it there
/// would (a Health's `Health` fires `HealthChanged`).
pub fn set(lua: &Lua, humanoid: InstanceId, key: &str, value: mlua::Value) -> mlua::Result<()> {
    let (piece, name) = field(lua, humanoid, key)?;
    system::set_property(lua, piece, name, value)
}

fn push_request(lua: &Lua, request: Request) -> mlua::Result<()> {
    let requests = lua
        .app_data_ref::<Requests>()
        .map(|requests| requests.clone())
        .ok_or_else(|| mlua::Error::runtime("Avatars aren't set up on this side"))?;
    requests.0.borrow_mut().push(request);
    Ok(())
}

/// The pieces of a Humanoid a method is called on.
/// The Inventory of the Humanoid's character, made if it has none (for
/// the Tools system's `EquipTool`).
pub fn inventory(lua: &Lua, humanoid: InstanceId, call: &str) -> mlua::Result<Option<InstanceId>> {
    Ok(pieces_for(lua, humanoid, call)?.inventory)
}

fn pieces_for(lua: &Lua, humanoid: InstanceId, call: &str) -> mlua::Result<Pieces> {
    let mut world = world_mut(lua)?;
    world.get(humanoid).ok_or_else(destroyed)?;
    ensure_pieces(&mut world, humanoid).ok_or_else(|| {
        mlua::Error::runtime(format!(
            "{call} needs the Avatar to be in a character's Model"
        ))
    })
}

fn vector_arg(lua: &Lua, value: mlua::Value, call: &str) -> mlua::Result<Vector3> {
    LuaVector3::from_lua(value.clone(), lua)
        .map(|v| v.0)
        .map_err(|_| {
            mlua::Error::runtime(format!(
                "{call} needs a Vector3, not {}",
                type_name(lua, &value)
            ))
        })
}

fn set_direction(world: &mut World, controller: InstanceId, x: f32, z: f32) {
    let _ = world.set_property(
        controller,
        "MoveDirection",
        Value::Vector3(Vector3::new(x, 0.0, z)),
    );
}

fn position(world: &World, id: InstanceId) -> Option<Vector3> {
    world.get(id)?.property("Position")?.as_vector3()
}

/// Turns every Ragdoll in `holder` on or off.
/// The skinned body a character is drawn by: a MeshPart in `holder` with
/// an Animator in it (the default character's `Body`).
fn skinned_body(world: &World, holder: InstanceId) -> Option<InstanceId> {
    world.descendants_iter(holder).find(|&id| {
        world.get(id).is_some_and(|instance| {
            instance.class() == ClassName::MeshPart
                && instance.children().iter().any(|&child| {
                    world
                        .get(child)
                        .is_some_and(|child| child.class() == ClassName::Animator)
                })
        })
    })
}

/// For `RagdollOnDeath` on a character that has no Ragdoll (the default
/// character, inserted or spawned, has none): one built in its skinned
/// body from its skeleton, off until it dies, so dying has a ragdoll to
/// turn on. Found in the showcase's session C shoot, where the default
/// character just vanished at Health 0.
fn make_ragdoll(world: &mut World, assets: &Assets, holder: InstanceId) {
    let has_one = world.descendants_iter(holder).any(|id| {
        world
            .get(id)
            .is_some_and(|instance| instance.class() == ClassName::Ragdoll)
    });
    if has_one {
        return;
    }
    let Some(body) = skinned_body(world, holder) else {
        return;
    };
    let Ok(ragdoll) = world.create(ClassName::Ragdoll) else {
        return;
    };
    let _ = world.set_name(ragdoll, "Ragdoll");
    let _ = world.set_parent(ragdoll, Some(body));
    // A body with no skeleton can't have one: it dies as it would without.
    if axcenity_anim::ragdoll::build(world, assets, ragdoll).is_err() {
        let _ = world.destroy(ragdoll);
    }
}

/// Whether `joint` holds a skinned body (a MeshPart with an Animator or a
/// Ragdoll in it) to the character. `BreakJointsOnDeath` keeps it: the
/// body collides with nothing, so let go it fell through the floor and the
/// character vanished.
fn holds_skinned_body(world: &World, joint: InstanceId) -> bool {
    let Some(instance) = world.get(joint) else {
        return false;
    };
    let skinned = |part: InstanceId| {
        world.get(part).is_some_and(|part| {
            part.class() == ClassName::MeshPart
                && part.children().iter().any(|&child| {
                    world.get(child).is_some_and(|child| {
                        matches!(child.class(), ClassName::Animator | ClassName::Ragdoll)
                    })
                })
        })
    };
    ["Part0", "Part1"].into_iter().any(|end| {
        instance
            .property(end)
            .and_then(|value| match value {
                Value::Instance(part) => *part,
                _ => None,
            })
            .is_some_and(skinned)
    })
}

fn set_ragdolls(world: &mut World, holder: InstanceId, on: bool) -> bool {
    let ragdolls: Vec<InstanceId> = world
        .descendants_iter(holder)
        .filter(|&id| {
            world
                .get(id)
                .is_some_and(|instance| instance.class() == ClassName::Ragdoll)
        })
        .collect();
    for &ragdoll in &ragdolls {
        let _ = world.set_property(ragdoll, "Enabled", Value::Bool(on));
    }
    !ragdolls.is_empty()
}

fn ragdolled(world: &World, holder: InstanceId) -> bool {
    world.descendants_iter(holder).any(|id| {
        world.get(id).is_some_and(|instance| {
            instance.class() == ClassName::Ragdoll
                && instance.property("Enabled").and_then(Value::as_bool) == Some(true)
        })
    })
}

fn flag(world: &World, id: InstanceId, name: &str) -> bool {
    world
        .get(id)
        .and_then(|instance| instance.property(name))
        .and_then(Value::as_bool)
        == Some(true)
}

fn number(world: &World, id: InstanceId, name: &str) -> f64 {
    world
        .get(id)
        .and_then(|instance| instance.property(name))
        .and_then(Value::as_number)
        .filter(|n| n.is_finite())
        .unwrap_or(0.0)
}

fn state_arg(lua: &Lua, value: mlua::Value) -> mlua::Result<State> {
    let Some(name) = system::humanoid_state_name(lua, &value) else {
        return Err(mlua::Error::runtime(format!(
            "ChangeState(state) needs an Enum.HumanoidStateType item, not {}",
            type_name(lua, &value)
        )));
    };
    State::from_name(&name).ok_or_else(|| {
        mlua::Error::runtime(format!(
            "{name} is not a valid member of Enum.HumanoidStateType"
        ))
    })
}

pub fn methods(lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
    let move_to = lua.create_function(
        |lua, (this, target, part): (LuaInstance, mlua::Value, mlua::Value)| {
            let call = "MoveTo(position, part)";
            let target = vector_arg(lua, target, call)?;
            pieces_for(lua, this.0, call)?;
            let part = match part {
                mlua::Value::Nil => None,
                value => {
                    let part = LuaInstance::from_lua(value.clone(), lua).map_err(|_| {
                        mlua::Error::runtime(format!(
                            "{call}'s part must be a part or nil, not {}",
                            type_name(lua, &value)
                        ))
                    })?;
                    let world = world(lua)?;
                    let at = position(&world, part.0).ok_or_else(|| {
                        mlua::Error::runtime(format!("{call}'s part must be a part"))
                    })?;
                    Some((
                        part.0,
                        Vector3::new(target.x - at.x, target.y - at.y, target.z - at.z),
                    ))
                }
            };
            push_request(
                lua,
                Request::MoveTo {
                    humanoid: this.0,
                    target,
                    part,
                },
            )?;
            Ok(())
        },
    )?;
    let walk = lua.create_function(
        |lua, (this, direction, relative): (LuaInstance, mlua::Value, Option<bool>)| {
            let call = "Move(direction, relativeToCamera)";
            let direction = vector_arg(lua, direction, call)?;
            let pieces = pieces_for(lua, this.0, call)?;
            let (mut x, mut z) = (direction.x, direction.z);
            if relative == Some(true)
                && let Some(yaw) = system::camera_yaw(lua)
            {
                let (sin, cos) = yaw.sin_cos();
                (x, z) = (x * cos + z * sin, -x * sin + z * cos);
            }
            if let Some(controller) = pieces.controller {
                set_direction(&mut *world_mut(lua)?, controller, x, z);
            }
            push_request(lua, Request::Stop { humanoid: this.0 })?;
            Ok(())
        },
    )?;
    let jump = lua.create_function(|lua, this: LuaInstance| {
        let pieces = pieces_for(lua, this.0, "Jump()")?;
        if let Some(controller) = pieces.controller {
            let _ = world_mut(lua)?.set_property(controller, "Jump", Value::Bool(true));
        }
        Ok(())
    })?;
    let take_damage = lua.create_function(
        |lua, (this, amount, source): (LuaInstance, mlua::Value, Option<LuaInstance>)| {
            let call = "TakeDamage(amount)";
            let amount = health::amount_arg(lua, amount, call)?;
            let pieces = pieces_for(lua, this.0, call)?;
            let Some(id) = pieces.health else {
                return Ok(());
            };
            let events = health::damage(&mut *world_mut(lua)?, id, amount, source.map(|s| s.0));
            health::push(lua, events);
            Ok(())
        },
    )?;
    let get_state = lua.create_function(|lua, this: LuaInstance| {
        world(lua)?.get(this.0).ok_or_else(destroyed)?;
        let state = lua
            .app_data_ref::<States>()
            .and_then(|states| states.0.borrow().get(&this.0).copied())
            .unwrap_or(State::Running);
        Ok(state.item())
    })?;
    let change_state = lua.create_function(|lua, (this, state): (LuaInstance, mlua::Value)| {
        let state = state_arg(lua, state)?;
        let pieces = pieces_for(lua, this.0, "ChangeState(state)")?;
        let holder = holder(&*world(lua)?, this.0).ok_or_else(destroyed)?;
        let mut world = world_mut(lua)?;
        match state {
            State::Running => {
                if let Some(controller) = pieces.controller {
                    let _ = world.set_property(controller, "Sit", Value::Bool(false));
                    let _ = world.set_property(controller, "PlatformStand", Value::Bool(false));
                }
                set_ragdolls(&mut world, holder, false);
            }
            State::Jumping => {
                if let Some(controller) = pieces.controller {
                    let _ = world.set_property(controller, "Jump", Value::Bool(true));
                }
            }
            State::Ragdoll => {
                if !set_ragdolls(&mut world, holder, true) {
                    return Err(mlua::Error::runtime(
                        "ChangeState(Ragdoll) needs a Ragdoll in the character",
                    ));
                }
            }
            State::Dead => {
                if let Some(id) = pieces.health {
                    let events = health::set_health(&mut world, id, 0.0);
                    drop(world);
                    health::push(lua, events);
                }
            }
            other => {
                return Err(mlua::Error::runtime(format!(
                    "ChangeState can't make an Avatar {}: that follows the character \
                     (it's Running, Jumping, Ragdoll or Dead that can be asked for)",
                    other.name()
                )));
            }
        }
        Ok(())
    })?;
    Ok(vec![
        (ClassName::Humanoid, "MoveTo", move_to),
        (ClassName::Humanoid, "Move", walk),
        (ClassName::Humanoid, "Jump", jump),
        (ClassName::Humanoid, "TakeDamage", take_damage),
        (ClassName::Humanoid, "GetState", get_state),
        (ClassName::Humanoid, "ChangeState", change_state),
    ])
}

/// One `MoveTo` being walked.
struct Walk {
    target: Vector3,
    part: Option<(InstanceId, Vector3)>,
    /// The path's corners after the start, and where it was planned to.
    corners: Vec<Vector3>,
    planned_for: Option<Vector3>,
    elapsed: f32,
}

impl Walk {
    fn goal(&self, world: &World) -> Vector3 {
        match self.part {
            Some((part, offset)) => position(world, part).map_or(self.target, |at| {
                Vector3::new(at.x + offset.x, at.y + offset.y, at.z + offset.z)
            }),
            None => self.target,
        }
    }
}

/// What the runtime keeps between frames for every Humanoid.
#[derive(Default)]
pub struct Humanoids {
    walks: HashMap<InstanceId, Walk>,
    /// Scripts' `MoveTo` and `Move` calls on both sides, not yet taken.
    pub requests: Requests,
    pub states: States,
    /// The Animator state each last asked for (or `None` while seated,
    /// dead or ragdolled), and its feet last frame, to tell walking from
    /// standing.
    playing: HashMap<InstanceId, Option<&'static str>>,
    /// Seconds each has played `SlideEnd` for, ending a slide from a run
    /// crouched: it gets up as far as the take's crouch, then crouches.
    settling: HashMap<InstanceId, f32>,
    feet: HashMap<InstanceId, Vector3>,
    /// Seconds each has been in the air since it went off an edge walking
    /// or running (not a jump), and the stride it was in: the stride holds,
    /// a foot reaching for the ground, before it falls ([`OFF_EDGE_TIME`]).
    off_edge: HashMap<InstanceId, (f32, &'static str)>,
    /// How fast each walks across the ground, eased (units a second), for
    /// its Animator's `Speed` parameter.
    speeds: HashMap<InstanceId, f32>,
    /// World-space displacement velocity per Humanoid, eased (units a second),
    /// used to synthesize `TrajectoryIntent` for remote characters whose
    /// controllers are not stepped on this device.
    velocities: HashMap<InstanceId, Vector3>,
    /// The movement record made up for a character whose controller isn't
    /// stepped on this device (another player's), from its replicated
    /// motion: which way it goes next to where it faces, so its walk turns
    /// toward a strafe and it backs away with the backward walk as it does
    /// on its own device ([`followed_movement`]).
    followed: HashMap<InstanceId, axcenity_core::locomotion::MoveFrame>,
    /// Characters whose Ragdoll was looked into for `RagdollOnDeath`: built
    /// in its skinned body, or none could be (no skeleton), so each is
    /// tried once.
    ragdolls_made: HashSet<InstanceId>,
    /// The navigation mesh walks plan on: the game's one mesh once the
    /// host shares it ([`Self::share_nav_mesh`]), until then one of its
    /// own, whose clock this steps.
    nav: SharedNavMesh,
    nav_shared: bool,
}

/// A movement record for `holder`, whose controller isn't stepped on this
/// device, from its Humanoid `state` and its eased `velocity` (world units
/// a second): walking or standing on the ground, falling in the air, with
/// the heading next to where its root part faces and `backward` held from
/// `last` as the controller holds it (`axcenity_core::locomotion`).
fn followed_movement(
    world: &World,
    holder: InstanceId,
    state: Option<State>,
    velocity: Vector3,
    last: &axcenity_core::locomotion::MoveFrame,
) -> axcenity_core::locomotion::MoveFrame {
    use axcenity_core::locomotion::{BACK_FROM, BACK_UNTIL, MoveFrame, MoveKind};
    let grounded = matches!(state, None | Some(State::Running | State::Landed));
    let moving = velocity.x.hypot(velocity.z) > FOLLOWED_MOVING;
    let facing = world
        .find_first_child(holder, "HumanoidRootPart")
        .or_else(|| {
            world
                .get(holder)?
                .property("PrimaryPart")
                .and_then(Value::as_instance)
        })
        .and_then(|root| world.get(root)?.property("Orientation")?.as_vector3())
        .filter(|orientation| orientation.y.is_finite())
        .map(|orientation| orientation.y.to_radians());
    let heading = facing.filter(|_| grounded && moving).map(|facing| {
        let turn = std::f32::consts::TAU;
        let angle = (-velocity.x).atan2(-velocity.z) - facing;
        angle - turn * ((angle + std::f32::consts::PI) / turn).floor()
    });
    let backward = heading
        .is_some_and(|heading| heading.abs() > if last.backward { BACK_UNTIL } else { BACK_FROM });
    let kind = match (grounded, moving) {
        (false, _) => MoveKind::Fall,
        (true, true) => MoveKind::Walk,
        (true, false) => MoveKind::Idle,
    };
    MoveFrame {
        kind,
        time: if kind == last.kind { last.time } else { 0.0 },
        velocity,
        grounded,
        heading,
        backward,
        ..MoveFrame::default()
    }
}

/// Slower across the ground than this (units a second), another player's
/// character reads as standing.
const FOLLOWED_MOVING: f32 = 0.8;

fn across(a: Vector3, b: Vector3) -> f32 {
    (b.x - a.x).hypot(b.z - a.z)
}

/// Where `holder`'s feet are: the bottom of its root part (E3), so a part
/// parented to the character (a magazine in the hand) doesn't read as
/// walking.
fn feet_of(world: &World, holder: InstanceId) -> Option<Vector3> {
    axcenity_nav::feet_of(world, &axcenity_character::feet_parts(world, holder))
}

impl Humanoids {
    /// Takes scripts' `MoveTo` and `Move` calls.
    fn note(&mut self) {
        let requests = std::mem::take(&mut *self.requests.0.borrow_mut());
        for request in requests {
            match request {
                Request::MoveTo {
                    humanoid,
                    target,
                    part,
                } => {
                    self.walks.insert(
                        humanoid,
                        Walk {
                            target,
                            part,
                            corners: Vec::new(),
                            planned_for: None,
                            elapsed: 0.0,
                        },
                    );
                }
                Request::Stop { humanoid } => {
                    self.walks.remove(&humanoid);
                }
            }
        }
    }

    /// Plans walks on `nav`, the mesh the game's NavigationAgents walk
    /// on, instead of building one of its own (roadmap item M13). Its
    /// owner steps its clock.
    pub fn share_nav_mesh(&mut self, nav: SharedNavMesh) {
        self.nav = nav;
        self.nav_shared = true;
    }

    fn mesh(&self, world: &World, assets: &Assets) -> Arc<NavMesh> {
        self.nav.refresh(world, assets).mesh
    }

    /// Frame step 1, after the controllers: makes missing pieces, walks
    /// each `MoveTo` on (setting its controller's `MoveDirection` for the
    /// next step), works out each Humanoid's state and plays the matching
    /// Animator state. Returns the events to fire.
    pub fn step(
        &mut self,
        world: &mut World,
        assets: &Assets,
        controllers: &Controllers,
        seconds: f64,
    ) -> Vec<HumanoidEvent> {
        let dt = if seconds.is_finite() {
            seconds.max(0.0) as f32
        } else {
            0.0
        };
        self.note();
        if !self.nav_shared {
            self.nav.advance(dt);
        }
        let humanoids: Vec<InstanceId> =
            world.all_below(world.workspace(), |class| class == ClassName::Humanoid);
        self.walks.retain(|id, _| humanoids.contains(id));
        self.states
            .0
            .borrow_mut()
            .retain(|id, _| humanoids.contains(id));
        self.playing.retain(|id, _| humanoids.contains(id));
        self.settling.retain(|id, _| humanoids.contains(id));
        self.feet.retain(|id, _| humanoids.contains(id));
        self.speeds.retain(|id, _| humanoids.contains(id));
        self.velocities.retain(|id, _| humanoids.contains(id));
        self.followed.retain(|id, _| humanoids.contains(id));
        self.ragdolls_made.retain(|id| humanoids.contains(id));
        let mut events = Vec::new();
        for &humanoid in &humanoids {
            let Some(pieces) = ensure_pieces(world, humanoid) else {
                continue;
            };
            let Some(holder) = holder(world, humanoid) else {
                continue;
            };
            if falls_dead(world, humanoid, holder) && self.ragdolls_made.insert(humanoid) {
                make_ragdoll(world, assets, holder);
            }
            self.walk(world, assets, humanoid, holder, pieces, dt, &mut events);
            let state = derive(
                world,
                controllers,
                holder,
                pieces,
                self.states.0.borrow().get(&humanoid),
            );
            events.extend(self.enter(world, humanoid, state));
            self.animate(world, assets, controllers, humanoid, holder, pieces, dt);
        }
        events
    }

    /// [`step`](Self::step) on a device following a server (Phase 64):
    /// every Humanoid it sees (its own character, other players' and NPCs)
    /// plays the Animator state that fits how it moves here, since
    /// animation belongs to players' devices. The server's Humanoids ask
    /// their Animators for states too, but only scripts' requests are sent
    /// (`WireAnimator::play`), so until 2026-12-21 every character on a
    /// joined device stood in Idle and slid where it went. Only states and
    /// animation: `MoveTo`, dying, ragdolls and events stay the server's,
    /// and nothing is made in the replica. Characters this device doesn't
    /// move have controllers it doesn't step, so their airborne Jump/Fall/Land
    /// states and locomotion `TrajectoryIntent` are inferred from their
    /// replicated feet motion.
    pub fn animate_following(
        &mut self,
        world: &mut World,
        assets: &Assets,
        controllers: &Controllers,
        seconds: f64,
    ) {
        let dt = if seconds.is_finite() {
            seconds.max(0.0) as f32
        } else {
            0.0
        };
        // MoveTo and Move calls a LocalScript made are the server's to walk.
        self.requests.0.borrow_mut().clear();
        let humanoids: Vec<InstanceId> =
            world.all_below(world.workspace(), |class| class == ClassName::Humanoid);
        self.states
            .0
            .borrow_mut()
            .retain(|id, _| humanoids.contains(id));
        self.playing.retain(|id, _| humanoids.contains(id));
        self.settling.retain(|id, _| humanoids.contains(id));
        self.feet.retain(|id, _| humanoids.contains(id));
        self.speeds.retain(|id, _| humanoids.contains(id));
        self.velocities.retain(|id, _| humanoids.contains(id));
        self.followed.retain(|id, _| humanoids.contains(id));
        for &humanoid in &humanoids {
            let Some(holder) = holder(world, humanoid) else {
                continue;
            };
            let pieces = Pieces::of(world, holder);
            let motion = match (feet_of(world, holder), self.feet.get(&humanoid).copied()) {
                (Some(now), Some(last)) if dt > 0.0 => Some(Vector3::new(
                    (now.x - last.x) / dt,
                    (now.y - last.y) / dt,
                    (now.z - last.z) / dt,
                )),
                _ => None,
            };
            let state = derive_following(
                world,
                controllers,
                holder,
                pieces,
                self.states.0.borrow().get(&humanoid),
                motion,
            );
            self.states.0.borrow_mut().insert(humanoid, state);
            self.animate(world, assets, controllers, humanoid, holder, pieces, dt);
        }
    }

    /// Records `state` for `humanoid`: `StateChanged` if it changed (not
    /// the first time it's seen), and, entering Dead, `Died` and what
    /// dying does ([`die`]).
    fn enter(
        &mut self,
        world: &mut World,
        humanoid: InstanceId,
        state: State,
    ) -> Vec<HumanoidEvent> {
        let old = self.states.0.borrow_mut().insert(humanoid, state);
        let mut events = Vec::new();
        if old == Some(state) {
            return events;
        }
        if let Some(old) = old {
            events.push(HumanoidEvent::StateChanged {
                humanoid,
                old,
                new: state,
            });
        }
        if state == State::Dead {
            if self.walks.remove(&humanoid).is_some() {
                events.push(HumanoidEvent::MoveToFinished {
                    humanoid,
                    reached: false,
                });
            }
            die(world, humanoid);
            events.push(HumanoidEvent::Died { humanoid });
        } else if old == Some(State::Dead) {
            revive(world, humanoid);
        }
        events
    }

    /// The Health `health` died: its Humanoid, if its Model has one, dies
    /// now, without waiting for the next step.
    pub fn died(&mut self, world: &mut World, health: InstanceId) -> Vec<HumanoidEvent> {
        self.note();
        let Some(humanoid) = world
            .get(health)
            .and_then(|instance| instance.parent())
            .and_then(|holder| humanoid_in(world, holder))
        else {
            return Vec::new();
        };
        self.enter(world, humanoid, State::Dead)
    }

    #[allow(clippy::too_many_arguments)]
    fn walk(
        &mut self,
        world: &mut World,
        assets: &Assets,
        humanoid: InstanceId,
        holder: InstanceId,
        pieces: Pieces,
        dt: f32,
        events: &mut Vec<HumanoidEvent>,
    ) {
        if !self.walks.contains_key(&humanoid) {
            return;
        }
        let finish = |world: &mut World, events: &mut Vec<HumanoidEvent>, reached: bool| {
            if let Some(controller) = pieces.controller {
                set_direction(world, controller, 0.0, 0.0);
            }
            events.push(HumanoidEvent::MoveToFinished { humanoid, reached });
        };
        let (Some(_), Some(feet)) = (pieces.controller, feet_of(world, holder)) else {
            self.walks.remove(&humanoid);
            finish(world, events, false);
            return;
        };
        let walk = self.walks.get_mut(&humanoid).expect("checked above");
        let goal = walk.goal(world);
        walk.elapsed += dt;
        if across(feet, goal) <= ARRIVE {
            self.walks.remove(&humanoid);
            finish(world, events, true);
            return;
        }
        if walk.elapsed > MOVE_TIMEOUT {
            self.walks.remove(&humanoid);
            finish(world, events, false);
            return;
        }
        let replan = walk
            .planned_for
            .is_none_or(|planned| across(planned, goal) > REPLAN);
        if replan {
            let path = self.mesh(world, assets).find_path(feet, goal);
            let walk = self.walks.get_mut(&humanoid).expect("checked above");
            match path {
                Ok(corners) => {
                    walk.corners = corners.into_iter().skip(1).collect();
                    walk.planned_for = Some(goal);
                }
                Err(_) => {
                    self.walks.remove(&humanoid);
                    finish(world, events, false);
                    return;
                }
            }
        }
        let walk = self.walks.get_mut(&humanoid).expect("checked above");
        // The last corner is where a part has moved to since.
        if let Some(last) = walk.corners.last_mut() {
            *last = goal;
        }
        while walk.corners.len() > 1 && across(feet, walk.corners[0]) <= CORNER {
            walk.corners.remove(0);
        }
        let next = walk.corners.first().copied().unwrap_or(goal);
        let (x, z) = (next.x - feet.x, next.z - feet.z);
        let length = x.hypot(z).max(1e-6);
        if let Some(controller) = pieces.controller {
            set_direction(world, controller, x / length, z / length);
        }
    }

    /// Plays the Animator state that matches the Humanoid's: Idle, Walk or
    /// Run on the ground (by how fast it moved since last frame), Jump and
    /// Fall in the air, if its state machine has a state by that name. One
    /// that comes down standing still plays Land first, where the state
    /// machine has a Land state that goes on to another by itself (the
    /// default character's goes back to Idle): moving, jumping again or
    /// crouching takes over from it at once.
    #[allow(clippy::too_many_arguments)]
    fn animate(
        &mut self,
        world: &mut World,
        assets: &Assets,
        controllers: &Controllers,
        humanoid: InstanceId,
        holder: InstanceId,
        pieces: Pieces,
        dt: f32,
    ) {
        let feet = feet_of(world, holder);
        let last = match feet {
            Some(feet) => self.feet.insert(humanoid, feet),
            None => self.feet.remove(&humanoid),
        };
        let raw_vel = match (feet, last) {
            (Some(now), Some(last)) if dt > 0.0 => Vector3::new(
                (now.x - last.x) / dt,
                (now.y - last.y) / dt,
                (now.z - last.z) / dt,
            ),
            _ => Vector3::new(0.0, 0.0, 0.0),
        };
        let speed = raw_vel.x.hypot(raw_vel.z);
        // The Animator's Number parameter `Speed`, where it has one: how
        // fast the feet go, eased over SPEED_EASE so a blend tree by it
        // (walk into run) moves between its clips smoothly.
        let eased = self.speeds.entry(humanoid).or_insert(speed);
        let alpha = if dt > 0.0 {
            1.0 - (-dt / SPEED_EASE).exp()
        } else {
            0.0
        };
        if dt > 0.0 && speed.is_finite() {
            *eased += (speed - *eased) * alpha;
        }
        let eased = *eased;
        let eased_vel = self.velocities.entry(humanoid).or_insert(raw_vel);
        if dt > 0.0 && raw_vel.x.is_finite() && raw_vel.y.is_finite() && raw_vel.z.is_finite() {
            eased_vel.x += (raw_vel.x - eased_vel.x) * alpha;
            eased_vel.y += (raw_vel.y - eased_vel.y) * alpha;
            eased_vel.z += (raw_vel.z - eased_vel.z) * alpha;
        }
        let eased_vel = *eased_vel;
        // As fast for a body of the clips' build: legs made shorter
        // (`BodyHeight`, `LegLength`) cover less ground in a stride of the
        // same clip, so that body walks as the clips do a little faster,
        // with quicker, shorter steps, and its feet keep up (2026-12-30).
        let legs = pieces
            .animator
            .and_then(|id| world.get(id))
            .and_then(|animator| animator.parent())
            .and_then(|body| axcenity_anim::BodyShape::read(world, body))
            .map_or(1.0, |shape| {
                shape.get("BodyHeight") * shape.get("LegLength")
            });
        // On a slope, quicker and so shorter steps: at the same pace
        // people's steps are about as long up 10° as on the flat and some
        // 5 to 10% shorter up 15 to 20° and down any slope (Silverman et
        // al. 2012), while the clip's steps, as long across the ground
        // as on the flat, came out 9% longer along a 20° slope, the back
        // leg stretched far behind (2026-12-31).
        let grounded = pieces
            .controller
            .is_none_or(|controller| controllers.in_air(controller).is_none());
        let across = eased_vel.x.hypot(eased_vel.z);
        let grade = if grounded && across > 1.0 {
            eased_vel.y / across
        } else {
            0.0
        };
        let quicker = if grade > 0.0 {
            1.0 + SLOPE_UP_QUICKER * (grade - SLOPE_UP_FROM).max(0.0)
        } else {
            1.0 + SLOPE_DOWN_QUICKER * -grade
        };
        let paced = eased * quicker.min(SLOPE_MOST_QUICKER) / legs.max(0.25);
        if let Some(live) = pieces.animator.and_then(|id| world.animator_mut(id))
            && let Some(axcenity_core::Parameter::Number(value)) =
                live.parameters.get_mut(SPEED_PARAMETER)
            && (*value - f64::from(paced)).abs() > 1e-4
        {
            *value = f64::from(paced);
        }
        // Where the controller means to go, for the Animator's predicted
        // path (MM2), unless a script set its own.
        // The controller says how far the body still turns; the Animator's
        // part (which may face another way in its model) turns as far.
        // For remote characters whose controllers are not stepped on this
        // device, synthesize the intent from their eased world motion so
        // motion matching and blend trees stay in sync instead of receiving
        // a zero velocity.
        let part_yaw = pieces
            .animator
            .and_then(|id| world.get(id))
            .and_then(|animator| animator.parent())
            .and_then(|part| world.get(part))
            .and_then(|part| part.property("Orientation"))
            .and_then(Value::as_vector3)
            .map_or(0.0, |orientation| orientation.y.to_radians());
        let local_intent = pieces
            .controller
            .and_then(|controller| controllers.intent(controller));
        if let (Some(_controller), Some(live)) = (
            pieces.controller,
            pieces.animator.and_then(|id| world.animator_mut(id)),
        ) && !live.intent.is_some_and(|intent| intent.from_script)
        {
            let (velocity, facing) = match local_intent {
                Some(intent) => (intent.velocity, intent.turn.map(|turn| part_yaw + turn)),
                None => {
                    let horiz = Vector3::new(eased_vel.x, 0.0, eased_vel.z);
                    let moving = horiz.x.hypot(horiz.z) > 0.5;
                    (horiz, moving.then_some(part_yaw))
                }
            };
            live.intent = Some(axcenity_core::TrajectoryIntent {
                velocity,
                facing,
                from_script: false,
            });
        }
        // What its movement did (vault, hang, slide...), for animation's
        // post-pass to place hands, feet and head by.
        // Another player's character has no record here: one is made from
        // its replicated motion.
        let movement = match pieces.controller {
            Some(controller) => match controllers.movement(controller) {
                Some(frame) => {
                    self.followed.remove(&humanoid);
                    Some(frame)
                }
                None => {
                    let state = self.states.0.borrow().get(&humanoid).copied();
                    let last = self.followed.get(&humanoid).copied().unwrap_or_default();
                    let frame = followed_movement(world, holder, state, eased_vel, &last);
                    self.followed.insert(humanoid, frame);
                    Some(frame)
                }
            },
            None => None,
        };
        if let Some(live) = pieces.animator.and_then(|id| world.animator_mut(id)) {
            live.movement = movement;
            // A pull-up's take keeps step with how far it has risen, and a
            // step over's with where its feet are along the course.
            let stepping = pieces
                .controller
                .is_some_and(|controller| controllers.stepping_over(controller));
            live.phase_hold = movement
                .filter(|frame| {
                    frame.kind == MoveKind::ClimbUp || (stepping && frame.kind == MoveKind::Vault)
                })
                .and_then(|frame| frame.phase.map(|phase| (frame.kind, phase)))
                .map(|(kind, phase)| PhaseHold {
                    state: if kind == MoveKind::Vault {
                        STEP_VAULT
                    } else {
                        PULL_UP
                    }
                    .to_owned(),
                    phase,
                });
        }
        let state = self.states.0.borrow().get(&humanoid).copied();
        let path = pieces
            .animator
            .and_then(|animator| world.get(animator))
            .and_then(|instance| instance.property("StateMachine"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        // Read only when needed: crouched, or the state to play changed.
        let machine = std::cell::OnceCell::new();
        let machine = || {
            machine.get_or_init(|| {
                (!path.is_empty())
                    .then(|| read_state_machine(assets, &path).ok())
                    .flatten()
            })
        };
        let has = |name: &str| {
            machine()
                .as_ref()
                .is_some_and(|file| file.state(name).is_some())
        };
        // A Walk that's a blend tree by Speed mixes into running itself:
        // it plays at every speed, and Run isn't switched to.
        let walk_blends = || {
            machine()
                .as_ref()
                .and_then(|file| file.state("Walk"))
                .is_some_and(|walk| {
                    matches!(&walk.motion, Motion::BlendTree(tree) if tree.parameter == SPEED_PARAMETER)
                })
        };
        // A Land that never ends by itself would be stood in for good.
        let lands = || {
            machine()
                .as_ref()
                .and_then(|file| file.state(LAND))
                .is_some_and(|land| land.returns.is_some())
        };
        // Land is still playing out: asked for and not yet started, or the
        // state the Animator is in.
        let landing = self.playing.get(&humanoid) == Some(&Some(LAND))
            && pieces
                .animator
                .and_then(|animator| world.animator(animator))
                .is_some_and(|live| {
                    live.current_state == LAND
                        || live.play.as_ref().is_some_and(|play| play.state == LAND)
                });
        let playing = self.playing.get(&humanoid).copied();
        let settle = self.settling.get(&humanoid).copied();
        // Down from high up (`HardLandingHeight`): a roll at a run, else a
        // hard landing, while the controller takes it.
        let recovery = pieces
            .controller
            .and_then(|controller| controllers.landing(controller));
        // A hard landing still playing out, standing still after it.
        let landed_hard = playing == Some(Some(LAND_HARD))
            && pieces
                .animator
                .and_then(|animator| world.animator(animator))
                .is_some_and(|live| {
                    live.current_state == LAND_HARD
                        || live
                            .play
                            .as_ref()
                            .is_some_and(|play| play.state == LAND_HARD)
                });
        let mut settled = None;
        let wanted = match state {
            Some(State::Running | State::Landed)
                if pieces
                    .controller
                    .is_some_and(|controller| controllers.vaulting(controller))
                    && (has(VAULT) || has(STEP_VAULT) || has("Jump")) =>
            {
                // Over a wall at a run (`vault.rs`): one hand on the top,
                // the legs swung over, down running. Stepping over at a
                // walk: a foot onto the top, a hand beside it, the other
                // leg through. A state machine without them hops.
                let stepping = pieces
                    .controller
                    .is_some_and(|controller| controllers.stepping_over(controller));
                Some(if stepping && has(STEP_VAULT) {
                    STEP_VAULT
                } else if has(VAULT) {
                    VAULT
                } else {
                    "Jump"
                })
            }
            Some(State::Running | State::Landed)
                if recovery.is_some_and(|recovery| recovery.roll)
                    && (has(LAND_ROLL) || has("Roll")) =>
            {
                // Rolling on out of a high landing at a run, up into the
                // jog; a state machine without it plays its own roll.
                Some(if has(LAND_ROLL) { LAND_ROLL } else { "Roll" })
            }
            Some(State::Running | State::Landed) if recovery.is_some() && has(LAND_HARD) => {
                // The legs take a high fall, low, then up.
                Some(LAND_HARD)
            }
            Some(State::Running | State::Landed)
                if pieces
                    .controller
                    .is_some_and(|controller| controllers.run_sliding(controller))
                    && (has(SLIDE_START) || has("Slide")) =>
            {
                // Along the ground from a run (RunSlide): down into the
                // slide, which goes on into its loop.
                Some(if has(SLIDE_START) {
                    SLIDE_START
                } else {
                    "Slide"
                })
            }
            Some(State::Running | State::Landed)
                if pieces
                    .controller
                    .is_some_and(|controller| controllers.sliding(controller))
                    && has("Slide") =>
            {
                // Down a steep slope (AP2d, SlopeSlide).
                Some("Slide")
            }
            Some(State::Running | State::Landed) => {
                let controller = pieces.controller.unwrap_or(humanoid);
                let walk = number(world, controller, "WalkSpeed") as f32;
                let run = number(world, controller, "RunSpeed") as f32;
                let crouched = controllers.crouched(controller);
                let backing = movement.is_some_and(|frame| frame.backward);
                // Remote characters (no locally-stepped controller intent) use
                // eased speed so a 1-frame packet stall never flickers Walk -> Idle.
                // Turning round, its speed passes nearly nothing for a frame
                // or two while it still means to walk: the eased speed keeps
                // it walking through, rather than a blink of Idle
                // (2026-12-26). Against a wall it eases to a stand.
                let wants =
                    local_intent.is_some_and(|intent| intent.asked.x.hypot(intent.asked.z) > 0.5);
                let (locomotion_speed, idle_cutoff) = if local_intent.is_some() {
                    (if wants { speed.max(eased) } else { speed }, 0.5)
                } else {
                    (eased, REMOTE_IDLE_SPEED)
                };
                // Let go of at a jog going ahead, it brakes on its next
                // step and stands (2026-12-26): from the moment it's let go
                // of until the stop has played, unless it moves again.
                let ahead = movement
                    .and_then(|frame| frame.heading)
                    .is_none_or(|heading| heading.abs() < STOP_AHEAD);
                let jogging = matches!(playing, Some(Some("Walk" | "Run")))
                    && run > walk
                    && speed > (walk + run) * 0.5;
                let stopping = playing == Some(Some(JOG_STOP))
                    && pieces
                        .animator
                        .and_then(|animator| world.animator(animator))
                        .is_some_and(|live| {
                            live.current_state == JOG_STOP
                                || machine()
                                    .as_ref()
                                    .and_then(|file| file.state(JOG_STOP))
                                    .and_then(|stop| stop.other_foot.as_deref())
                                    == Some(live.current_state.as_str())
                                || live
                                    .play
                                    .as_ref()
                                    .is_some_and(|play| play.state == JOG_STOP)
                        });
                // Out of a slide from a run, standing with no key held, it
                // gets up (`SlideEnd`), until that has played or it moves.
                let slid = playing == Some(Some(SLIDE_START));
                let rising = playing == Some(Some(SLIDE_END))
                    && pieces
                        .animator
                        .and_then(|animator| world.animator(animator))
                        .is_some_and(|live| {
                            live.current_state == SLIDE_END
                                || live
                                    .play
                                    .as_ref()
                                    .is_some_and(|play| play.state == SLIDE_END)
                        });
                if local_intent.is_some()
                    && !wants
                    && !crouched
                    && (slid || rising)
                    && has(SLIDE_END)
                {
                    Some(SLIDE_END)
                } else if local_intent.is_some()
                    && !wants
                    && crouched
                    && (slid || (settle.is_some() && playing == Some(Some(SLIDE_END))))
                    && has(SLIDE_END)
                    && has("Crouch")
                {
                    // Ending crouched, it gets up with `SlideEnd` as far as
                    // the take's crouch (its weight over its feet), then
                    // crouches from there: a blend from lying straight into
                    // the crouch sat it in the air halfway.
                    let time = settle.map_or(0.0, |time| time + dt);
                    if time < SETTLE_AT {
                        settled = Some(time);
                        Some(SLIDE_END)
                    } else {
                        Some("Crouch")
                    }
                } else if local_intent.is_some()
                    && !wants
                    && crouched
                    && (slid || playing == Some(Some("Crouch")))
                    && has("Crouch")
                {
                    // Ending crouched, it settles straight into the crouch
                    // and stays, with no key held, while the slide still
                    // creeps: through a crouched walk for those few frames,
                    // the blend started over and jumped.
                    Some("Crouch")
                } else if local_intent.is_some()
                    && !wants
                    && !crouched
                    && (stopping || (jogging && ahead && !backing && has(JOG_STOP)))
                {
                    Some(JOG_STOP)
                } else if locomotion_speed < idle_cutoff {
                    Some(if crouched && has("Crouch") {
                        "Crouch"
                    } else if landed_hard {
                        LAND_HARD
                    } else if landing || (state == Some(State::Landed) && !crouched && lands()) {
                        LAND
                    } else {
                        "Idle"
                    })
                } else if crouched && has("CrouchWalk") {
                    Some(if backing && has("CrouchWalkBack") {
                        "CrouchWalkBack"
                    } else {
                        "CrouchWalk"
                    })
                } else if backing && has("WalkBack") {
                    // Going more back than ahead (the movement record's
                    // `backward`): the walk played backward (2026-12-26).
                    Some("WalkBack")
                } else if run > walk && locomotion_speed > (walk + run) * 0.5 && !walk_blends() {
                    Some("Run")
                } else {
                    Some("Walk")
                }
            }
            Some(State::Jumping) => Some("Jump"),
            Some(State::Freefall) => {
                // Off an edge walking or running: the stride goes on, held
                // with a foot out ahead, for a moment (a short drop lands in
                // it and runs on); only then the fall (2026-12-30).
                let off = match (self.off_edge.get(&humanoid).copied(), playing) {
                    (Some((time, stride)), _) => Some((time + dt.max(0.0), stride)),
                    (None, Some(Some(stride @ ("Walk" | "Run" | "WalkBack")))) => {
                        Some((0.0, stride))
                    }
                    _ => None,
                };
                match off {
                    Some(off) => {
                        self.off_edge.insert(humanoid, off);
                        Some(if off.0 < OFF_EDGE_TIME { off.1 } else { "Fall" })
                    }
                    None => Some("Fall"),
                }
            }
            Some(State::Swimming) => Some(if speed < 0.5 { "SwimIdle" } else { "Swim" }),
            // Climb on a ladder or a wall, Hang from a ledge and ClimbUp
            // over one; a state machine without it stands still.
            Some(State::Climbing) => {
                let controller = pieces.controller.unwrap_or(humanoid);
                // Going along a ledge it shimmies the way it goes, where
                // the state machine has it (2026-12-29, `hang.py`).
                let shimmy = controllers
                    .movement(controller)
                    .filter(|frame| frame.kind == MoveKind::Shimmy)
                    .and_then(|frame| frame.heading)
                    .map(|heading| {
                        if heading > 0.0 {
                            SHIMMY_LEFT
                        } else {
                            SHIMMY_RIGHT
                        }
                    })
                    .filter(|&take| has(take));
                let take = match controllers.hold(controller) {
                    Some(HoldKind::Hang) => shimmy.unwrap_or(HANG),
                    // Up from a hang, the take that keeps step with it
                    // (2026-12-29, `pull_up.py`).
                    Some(HoldKind::PullUp) if has(PULL_UP) => PULL_UP,
                    Some(HoldKind::Mantle | HoldKind::PullUp) => "ClimbUp",
                    _ => "Climb",
                };
                Some(if has(take) { take } else { "Idle" })
            }
            _ => None,
        };
        // Off the end of a pull-up it stands first, at once: its take ends
        // standing, and anything else blends from that the frame after.
        let wanted = if playing == Some(Some(PULL_UP)) && wanted != Some(PULL_UP) && has("Idle") {
            Some("Idle")
        } else {
            wanted
        };
        if state != Some(State::Freefall) {
            self.off_edge.remove(&humanoid);
        }
        let holding = self
            .off_edge
            .get(&humanoid)
            .filter(|&&(_, stride)| wanted == Some(stride))
            .map(|&(_, stride)| stride.to_owned());
        if let Some(live) = pieces.animator.and_then(|id| world.animator_mut(id))
            && live.stride_hold != holding
        {
            live.stride_hold = holding;
        }
        match settled {
            Some(time) => self.settling.insert(humanoid, time),
            None => self.settling.remove(&humanoid),
        };
        if playing == Some(wanted) {
            return;
        }
        self.playing.insert(humanoid, wanted);
        let (Some(name), Some(animator)) = (wanted, pieces.animator) else {
            return;
        };
        // Land or a stop went back to Idle by itself: nothing to ask for.
        if name == "Idle"
            && matches!(
                playing,
                Some(Some(LAND | LAND_HARD | LAND_ROLL | JOG_STOP | SLIDE_END))
            )
            && world
                .animator(animator)
                .is_some_and(|live| live.current_state == "Idle")
        {
            return;
        }
        // A state machine that doesn't read still gets the request, as before.
        if path.is_empty() || (machine().is_some() && !has(name)) {
            return;
        }
        if let Some(live) = world.animator_mut(animator) {
            live.play = Some(PlayRequest {
                state: name.to_owned(),
                // The ground is met at once: a landing blends in faster
                // than the Animator's own quarter second. Moving again
                // cuts a stop short as quickly.
                blend: if settled.is_some() && name == SLIDE_END {
                    // Done blending in before it crouches from it: a blend
                    // started over drops the state it came from.
                    Some(SETTLE_BLEND)
                } else if playing == Some(Some(SLIDE_END)) && name == "Crouch" {
                    Some(SETTLE_BLEND)
                } else if playing == Some(Some(SLIDE_START)) && name == "Crouch" {
                    Some(SLIDE_SETTLE)
                } else if name == VAULT {
                    // It leaves the ground at once.
                    Some(VAULT_BLEND)
                } else if playing == Some(Some(VAULT)) {
                    // Down running: the take ends in the run's stride.
                    Some(VAULT_BLEND)
                } else if name == STEP_VAULT || playing == Some(Some(STEP_VAULT)) {
                    // From the walk's stride and back into it.
                    Some(STEP_VAULT_BLEND)
                } else if matches!(name, LAND_HARD | LAND_ROLL) {
                    // The ground is met at once.
                    Some(VAULT_BLEND)
                } else if playing == Some(Some(LAND_ROLL)) {
                    // Up running: the take ends in the jog's stride.
                    Some(ROLL_BLEND)
                } else if name == "Fall"
                    && matches!(playing, Some(Some("Walk" | "Run" | "WalkBack")))
                {
                    // From the held stride, off an edge.
                    Some(OFF_EDGE_BLEND)
                } else if name == PULL_UP {
                    Some(PULL_UP_BLEND)
                } else if playing == Some(Some(PULL_UP)) {
                    // Standing where the box has just stepped onto the top.
                    Some(0.0)
                } else if matches!(name, HANG | SHIMMY_LEFT | SHIMMY_RIGHT)
                    && matches!(playing, Some(Some(HANG | SHIMMY_LEFT | SHIMMY_RIGHT)))
                {
                    // Setting off along the ledge and stopping: the hips
                    // swing over into the trail and back.
                    Some(SHIMMY_BLEND)
                } else {
                    (name == LAND || matches!(playing, Some(Some(JOG_STOP | SLIDE_END))))
                        .then_some(LAND_BLEND)
                },
            });
        }
    }
}

/// The Animator state a Humanoid plays as it comes down standing still.
const LAND: &str = "Land";
/// The Animator state a Humanoid plays as it stops from a jog: braking on
/// the next step and standing (the machine plays it on the foot that
/// comes down next, `StateDef::other_foot`).
pub const JOG_STOP: &str = "JogStop";
/// The Animator states a Humanoid plays sliding along the ground from a
/// run (`RunSlide`): down into the slide (which goes on to its `Slide`
/// loop), and getting up out of it when it stands still after.
const SLIDE_START: &str = "SlideStart";
const SLIDE_END: &str = "SlideEnd";
/// The Animator state a Humanoid plays vaulting a wall at a run
/// (`axcenity_character::vault`), and how long it blends in and out.
const VAULT: &str = "Vault";
/// The Animator state a Humanoid plays stepping over a box at a walk
/// (`vault.rs`, 2026-12-31), played by how far along the course it is
/// (`AnimatorState::phase_hold`), and how long it blends in from the
/// walk and back out to it.
const STEP_VAULT: &str = "StepVault";
const STEP_VAULT_BLEND: f64 = 0.15;
/// The Animator states a Humanoid plays landing from high up
/// (`HardLandingHeight`): hard, and rolled out of at a run.
const LAND_HARD: &str = "LandHard";
const LAND_ROLL: &str = "LandRoll";
/// The Animator states a Humanoid plays hanging from a ledge, and going
/// along it to its left and its right, and how long it blends between them.
const HANG: &str = "Hang";
const SHIMMY_LEFT: &str = "ShimmyLeft";
const SHIMMY_RIGHT: &str = "ShimmyRight";
const SHIMMY_BLEND: f64 = 0.2;
/// The Animator state a Humanoid plays pulling up from a hang, played by
/// how far it has risen (`AnimatorState::phase_hold`); it ends standing on
/// the top where the controller steps the box, so what follows starts at
/// once, from standing.
const PULL_UP: &str = "PullUp";
const PULL_UP_BLEND: f64 = 0.12;
/// How long a character that went off an edge walking or running holds its
/// stride, a foot out ahead, before it falls, in seconds, and how long the
/// fall then blends in: about a 1.4 m drop at a run lands within it.
const OFF_EDGE_TIME: f32 = 0.45;
const OFF_EDGE_BLEND: f64 = 0.25;
/// How long up out of a roll blends into the run, in seconds.
const ROLL_BLEND: f64 = 0.15;
const VAULT_BLEND: f64 = 0.08;
/// How far from straight ahead (radians, 35°) a character may be going
/// for a stop to brake: strafing or turning, it just stands.
const STOP_AHEAD: f32 = 35.0 * std::f32::consts::PI / 180.0;
/// The Animator Number parameter a Humanoid keeps at how fast it walks,
/// for a body of the clips' build: over its legs' length factor
/// (`BodyHeight` times `LegLength`), so a shorter body's blend tree plays
/// its strides as fast as its feet go over the ground, and quicker on a
/// slope, where people take shorter steps.
pub const SPEED_PARAMETER: &str = "Speed";
/// How much quicker the steps go up a slope for each unit of its grade
/// (rise over run) past [`SLOPE_UP_FROM`]: 6% quicker up 10°, 20% up 20°.
const SLOPE_UP_QUICKER: f32 = 0.75;
/// The grade (rise over run) up to which the steps go as on the flat:
/// about 6°, since up 5° people's steps are as long or longer.
const SLOPE_UP_FROM: f32 = 0.1;
/// How much quicker the steps go down a slope for each unit of its grade:
/// 8% down 10°, 16% down 20°.
const SLOPE_DOWN_QUICKER: f32 = 0.45;
/// The quickest a slope makes the steps: 30% quicker.
const SLOPE_MOST_QUICKER: f32 = 1.3;
/// How long `Speed` takes to come most of the way (63%) to a new speed, in
/// seconds: a tenth, so a blend tree eases from walk to run as the
/// character speeds up, without lagging its feet.
const SPEED_EASE: f32 = 0.1;
/// How long the fall blends into the landing, in seconds.
const LAND_BLEND: f64 = 0.1;
/// How long a slide that ends crouched blends into the crouch, in seconds,
/// for a machine without `SlideEnd`: the body comes up off the floor onto
/// its feet, further than a step.
const SLIDE_SETTLE: f64 = 0.45;
/// How far into `SlideEnd` (seconds) the default character's take is
/// crouched over its feet, about as low as `Crouch`, to crouch from.
const SETTLE_AT: f32 = 0.2;
/// How long it blends into `SlideEnd`, and from there into the crouch:
/// short, since `SlideEnd` goes on standing up under a blend (at 0.35 s the
/// head rose 30 cm and came down again), and done before [`SETTLE_AT`].
const SETTLE_BLEND: f64 = 0.15;
/// Eased speed below which a remote character returns to Idle (prevents
/// single-frame network stalls from flickering Walk -> Idle while still
/// settling to Idle smoothly after stopping).
const REMOTE_IDLE_SPEED: f32 = 0.8;
/// Vertical velocity thresholds for inferring Jump / Fall / Land on remote
/// characters whose controllers aren't stepped locally.
const REMOTE_JUMP_RISE: f32 = 3.5;
const REMOTE_FALL_DROP: f32 = -4.5;
const REMOTE_LAND_VY: f32 = 1.5;
/// Minimum |vy| / horiz_speed ratio to distinguish a jump/fall from walking
/// up or down a steep slope.
const REMOTE_AIR_SLOPE: f32 = 0.85;

/// [`derive`] on a following device: when a character's controller is not
/// stepped locally (another player's replica), infer airborne Jump / Fall /
/// Land transitions from its replicated feet motion.
fn derive_following(
    world: &World,
    controllers: &Controllers,
    holder: InstanceId,
    pieces: Pieces,
    last: Option<&State>,
    motion: Option<Vector3>,
) -> State {
    let base = derive(world, controllers, holder, pieces, last);
    let Some(controller) = pieces.controller else {
        return base;
    };
    if controllers.intent(controller).is_some() || !matches!(base, State::Running | State::Landed) {
        return base;
    }
    let Some(vel) = motion else {
        return base;
    };
    let horiz = vel.x.hypot(vel.z);
    let vy = vel.y;
    let was_air = matches!(last, Some(State::Jumping | State::Freefall));
    if was_air {
        if vy.abs() < REMOTE_LAND_VY {
            State::Landed
        } else if vy > 0.0 && matches!(last, Some(State::Jumping)) {
            State::Jumping
        } else {
            State::Freefall
        }
    } else if vy > REMOTE_JUMP_RISE && vy > horiz * REMOTE_AIR_SLOPE {
        State::Jumping
    } else if vy < REMOTE_FALL_DROP && -vy > horiz * REMOTE_AIR_SLOPE {
        State::Freefall
    } else {
        base
    }
}

/// The state the pieces say the character is in.
fn derive(
    world: &World,
    controllers: &Controllers,
    holder: InstanceId,
    pieces: Pieces,
    last: Option<&State>,
) -> State {
    if pieces
        .health
        .is_some_and(|health| number(world, health, "Health") <= 0.0)
    {
        return State::Dead;
    }
    if ragdolled(world, holder) {
        return State::Ragdoll;
    }
    let Some(controller) = pieces.controller else {
        return State::Running;
    };
    if flag(world, controller, "Sit") {
        return State::Seated;
    }
    if controllers.swimming(controller) {
        return State::Swimming;
    }
    if controllers.climbing(controller) {
        return State::Climbing;
    }
    match controllers.in_air(controller) {
        Some(rising) if rising > 0.0 => State::Jumping,
        Some(_) => State::Freefall,
        None if matches!(last, Some(State::Jumping | State::Freefall)) => State::Landed,
        None => State::Running,
    }
}

/// What dying does: the controller stops moving the character
/// (`Movement` is [`axcenity_character::DEAD`]); with `RagdollOnDeath` its
/// Ragdolls go on; with `BreakJointsOnDeath` its welds and joints (but its
/// Ragdolls' and the one holding its skinned body) turn off and its parts
/// are let go, to fall.
fn die(world: &mut World, humanoid: InstanceId) {
    let Some(holder) = holder(world, humanoid) else {
        return;
    };
    go_down(
        world,
        holder,
        falls_dead(world, humanoid, holder),
        flag(world, humanoid, "BreakJointsOnDeath"),
    );
}

/// Whether `humanoid` falls as a ragdoll when it dies: its own
/// `RagdollOnDeath`, or a Fighter in its character whose
/// `FallWhenKnockedOut` is on (`combat_knockout.rs` puts down one with no
/// Avatar).
fn falls_dead(world: &World, humanoid: InstanceId, holder: InstanceId) -> bool {
    flag(world, humanoid, "RagdollOnDeath")
        || world.get(holder).is_some_and(|model| {
            model.children().iter().any(|&child| {
                world.get(child).is_some_and(|c| {
                    c.class() == ClassName::Fighter
                        && c.property("FallWhenKnockedOut").and_then(Value::as_bool) == Some(true)
                })
            })
        })
}

/// A Fighter's character with no Avatar knocked out (its
/// `FallWhenKnockedOut`, `combat_system.rs`): it goes down as an Avatar's
/// `RagdollOnDeath` puts one down, a ragdoll built for it first if it has
/// none.
pub(crate) fn fall_knocked_out(world: &mut World, assets: &Assets, holder: InstanceId) {
    make_ragdoll(world, assets, holder);
    go_down(world, holder, true, false);
}

/// Whether something has already put `holder` down: a ragdoll of its on,
/// or its controller's `Movement` dead.
pub(crate) fn already_down(world: &World, holder: InstanceId) -> bool {
    ragdolled(world, holder)
        || Pieces::of(world, holder)
            .controller
            .and_then(|controller| world.get(controller)?.property("Movement"))
            .and_then(Value::as_str)
            == Some(axcenity_character::DEAD)
}

/// Stops `holder`'s controller and lets it fall: its Ragdolls on (or its
/// welded limbs made into one) with `ragdoll`, its joints let go with
/// `break_joints`.
fn go_down(world: &mut World, holder: InstanceId, ragdoll: bool, break_joints: bool) {
    let pieces = Pieces::of(world, holder);
    if let Some(controller) = pieces.controller {
        set_direction(world, controller, 0.0, 0.0);
        let _ = world.set_property(
            controller,
            "Movement",
            Value::String(axcenity_character::DEAD.to_owned()),
        );
    }
    // Welded limbs to turn into a ragdoll, found before BreakJointsOnDeath
    // lets their welds go.
    let limbs = match ragdoll && !set_ragdolls(world, holder, true) {
        true => welded_limbs(world, holder),
        false => Vec::new(),
    };
    if break_joints {
        let joints: Vec<InstanceId> = world
            .descendants_iter(holder)
            .filter(|&id| {
                world.get(id).is_some_and(|instance| {
                    let class = instance.class();
                    (class == ClassName::WeldConstraint || class.is_joint())
                        && !in_ragdoll(world, id)
                        && !holds_skinned_body(world, id)
                })
            })
            .collect();
        for joint in joints {
            let _ = world.set_property(joint, "Enabled", Value::Bool(false));
        }
        for part in axcenity_character::body_parts(world, holder) {
            let _ = world.set_property(part, "Anchored", Value::Bool(false));
        }
    }
    if !limbs.is_empty() {
        for limb in limbs {
            limb.join(world);
        }
        for part in axcenity_character::body_parts(world, holder) {
            let _ = world.set_property(part, "Anchored", Value::Bool(false));
        }
    }
}

/// A weld between two of a character's parts that `RagdollOnDeath` turns
/// into a ball socket, on a character of welded parts with no Ragdoll
/// (Insert > Character's six parts, or a blocky rig of a game's own).
struct WeldedLimb {
    weld: InstanceId,
    /// What the limb hangs from (the torso) and the limb.
    from: InstanceId,
    limb: InstanceId,
}

/// How far a ragdolled limb leans from where it hung, in degrees: arms
/// and legs, and a head (a limb above what it's welded to).
const LIMB_LEAN: f64 = 80.0;
const HEAD_LEAN: f64 = 40.0;

/// The welds between `holder`'s own parts, other than those holding its
/// HumanoidRootPart or a skinned body.
fn welded_limbs(world: &World, holder: InstanceId) -> Vec<WeldedLimb> {
    let part_of = |weld: &axcenity_core::Instance, name| {
        weld.property(name)
            .and_then(Value::as_instance)
            .filter(|&part| world.get(part).is_some_and(|p| p.class().is_base_part()))
            .filter(|&part| world.is_descendant_of(part, holder))
            .filter(|&part| {
                world
                    .get(part)
                    .is_some_and(|p| p.name() != "HumanoidRootPart")
            })
    };
    let mut limbs: Vec<WeldedLimb> = world
        .descendants_iter(holder)
        .filter_map(|id| {
            let weld = world.get(id)?;
            if weld.class() != ClassName::WeldConstraint
                || weld.property("Enabled").and_then(Value::as_bool) == Some(false)
                || holds_skinned_body(world, id)
            {
                return None;
            }
            Some(WeldedLimb {
                weld: id,
                from: part_of(weld, "Part0")?,
                limb: part_of(weld, "Part1")?,
            })
        })
        .collect();
    // The part most welds hold (the torso) is what the others hang from,
    // whichever way round each weld names them.
    let welds_on = |part| {
        limbs
            .iter()
            .filter(|limb| limb.from == part || limb.limb == part)
            .count()
    };
    let swapped: Vec<bool> = limbs
        .iter()
        .map(|limb| welds_on(limb.limb) > welds_on(limb.from))
        .collect();
    for (limb, swap) in limbs.iter_mut().zip(swapped) {
        if swap {
            std::mem::swap(&mut limb.from, &mut limb.limb);
        }
    }
    limbs
}

impl WeldedLimb {
    /// Lets the weld go and joins the limb to what it hung from with a
    /// ball socket where they meet: a limb above it (a head) turns at its
    /// bottom, one beside or below it (arms, legs) at its top, leaning at
    /// most [`HEAD_LEAN`] or [`LIMB_LEAN`].
    fn join(self, world: &mut World) {
        use glam::{EulerRot, Quat, Vec3};
        let pose = |world: &World, part: InstanceId| {
            let vector = |name| {
                world
                    .get(part)
                    .and_then(|p| p.property(name))
                    .and_then(Value::as_vector3)
                    .map(|v| Vec3::new(v.x, v.y, v.z))
            };
            let o = vector("Orientation")?;
            let [x, y, z] = [o.x, o.y, o.z].map(f32::to_radians);
            Some((
                vector("Position")?,
                Quat::from_euler(EulerRot::YXZ, y, x, z),
                vector("Size")?,
            ))
        };
        let (Some((at0, turn0, size0)), Some((at1, turn1, size1))) =
            (pose(world, self.from), pose(world, self.limb))
        else {
            return;
        };
        let above = (turn0.inverse() * (at1 - at0)).y > size0.y * 0.5;
        let up = turn1 * Vec3::Y * (size1.y * 0.5);
        // The joint, and the way from it along the limb.
        let (pivot, along) = match above {
            true => (at1 - up, up.normalize_or_zero()),
            false => (at1 + up, -up.normalize_or_zero()),
        };
        let attach = |world: &mut World, part: InstanceId, at: Vec3, turn: Quat| {
            let local = turn.inverse() * (pivot - at);
            let axis = Quat::from_rotation_arc(Vec3::X, (turn.inverse() * along).normalize());
            let (y, x, z) = axis.to_euler(EulerRot::YXZ);
            let id = world.create(ClassName::Attachment).ok()?;
            let _ = world.set_name(id, "RagdollJoint");
            let vector = |v: Vec3| Value::Vector3(Vector3::new(v.x, v.y, v.z));
            let _ = world.set_property(id, "Position", vector(local));
            let degrees = Vec3::new(x, y, z) * (180.0 / std::f32::consts::PI);
            let _ = world.set_property(id, "Orientation", vector(degrees));
            world.set_parent(id, Some(part)).ok()?;
            Some(id)
        };
        let (Some(a0), Some(a1)) = (
            attach(world, self.from, at0, turn0),
            attach(world, self.limb, at1, turn1),
        ) else {
            return;
        };
        let _ = world.set_property(self.weld, "Enabled", Value::Bool(false));
        let Ok(socket) = world.create(ClassName::BallSocketConstraint) else {
            return;
        };
        let lean = if above { HEAD_LEAN } else { LIMB_LEAN };
        for (name, value) in [
            ("Attachment0", Value::Instance(Some(a0))),
            ("Attachment1", Value::Instance(Some(a1))),
            ("LimitsEnabled", Value::Bool(true)),
            ("UpperAngle", Value::Number(lean)),
        ] {
            let _ = world.set_property(socket, name, value);
        }
        let _ = world.set_name(socket, "RagdollSocket");
        let _ = world.set_parent(socket, Some(self.limb));
    }
}

/// Coming back to life (a script set `Health` above 0): the controller
/// moves the character again.
fn revive(world: &mut World, humanoid: InstanceId) {
    let Some(holder) = holder(world, humanoid) else {
        return;
    };
    if let Some(controller) = Pieces::of(world, holder).controller {
        let dead = world
            .get(controller)
            .and_then(|instance| instance.property("Movement"))
            .and_then(Value::as_str)
            == Some(axcenity_character::DEAD);
        if dead {
            let _ = world.set_property(controller, "Movement", Value::String(String::new()));
        }
    }
}

fn in_ragdoll(world: &World, id: InstanceId) -> bool {
    let mut at = world.get(id).and_then(|instance| instance.parent());
    while let Some(parent) = at {
        let Some(instance) = world.get(parent) else {
            return false;
        };
        if instance.class() == ClassName::Ragdoll {
            return true;
        }
        at = instance.parent();
    }
    false
}

/// The event's arguments for the Humanoid's `StateChanged`.
pub fn state_items(old: State, new: State) -> (impl mlua::IntoLua, impl mlua::IntoLua) {
    (old.item(), new.item())
}

/// Whether the Health event `event` killed a Health.
pub fn died_health(event: &HealthEvent) -> Option<InstanceId> {
    match *event {
        HealthEvent::Died { health } => Some(health),
        _ => None,
    }
}
