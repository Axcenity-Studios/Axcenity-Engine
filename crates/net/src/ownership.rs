//! Network ownership and characters (Phase 66).
//!
//! A player's own character, and any assembly the server gives them
//! (`SetNetworkOwner`, Auto, or the VehicleSeat they drive), moves on
//! their device with no delay. Each frame the device sends where those
//! parts are ([`Owned`], on the unreliable channel), whether its player is
//! running, and the seat its character sits in. The server checks the
//! character against its controller's limits ([`CharacterCheck`]): how
//! far it may go at its `WalkSpeed` (or `RunSpeed`), how high at its
//! `JumpHeight`, and never more than [`TELEPORT_DISTANCE`] at once. What
//! passes is put in the server's world, so the other players see it, by
//! motion, like any part. What fails is left where the server had it, and
//! the device is told where that is ([`Message::Correction`]); so is a
//! device whose character a server Script moved.
//!
//! A character standing on a part a SplineFollower moves rides it on its
//! device (Phase 73), so the check takes off as far as that part went
//! since the last update before measuring the character's own movement.

use std::collections::{BTreeMap, BTreeSet};

use axcenity_assets::Assets;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_physics::{QueryParams, raycast};
use axcenity_shield::{EvidenceValue, MovementAllowance, MovementPolicy, Observation};

use crate::motion::{Motion, PartState, exact_motion};
use crate::movement::{
    IN_THE_AIR, PART_THROUGH_WALL, PART_TOO_FAST, SEAT_REFUSED, StillParts, Strikes, THROUGH_WALL,
    TOO_FAST, below_the_world, character_through_wall, clings, highest, supported, through_wall,
};
use crate::replicate::{Op, Update};

/// The first byte of an owned-parts packet on the unreliable channel.
pub const OWNED_TAG: u8 = b'O';
/// How far from a seat's box a character's root may be to sit in it, in
/// units: a device sits its character when it touches the seat, and the
/// server has the character up to an update behind.
pub const SEAT_REACH: f64 = 6.0;

/// A character never moves further than this in one update, in units,
/// under Shield's Standard policy (`MovementPolicy::teleport_distance`).
pub const TELEPORT_DISTANCE: f64 = MovementPolicy::STANDARD.teleport_distance;
/// The most distance saved up, in seconds of movement, plus [`SLACK`].
pub(crate) const BURST: f64 = 0.25;
pub(crate) const SLACK: f64 = 2.0;
/// The longest server frame whose moves count as one stall: beyond it a
/// character still goes at most this many seconds' worth at once.
pub(crate) const LONGEST_STALL: f64 = 1.0;
/// How far behind the newest update one may be, in seconds of the device's
/// clock, and still be a late one rather than a device whose clock started
/// again.
const RESTARTED: f64 = 5.0;
/// Movement smaller than this is the wire's rounding (positions go to
/// 1/128 unit), not the character's: it costs nothing, so a character
/// standing still is never moved back, even on its first update.
const ROUNDING: f64 = 1.0 / 64.0;

/// How far under a character's root the server looks for a part it rides
/// (AP2a): a tall character's root is this far above its feet at most.
const RIDE_REACH: f32 = 8.0;

/// How far behind the server's a device may show a part it rides, in
/// seconds of the part's speed: smoothing's delay and a slow trip both
/// ways, with room to spare.
const RIDE_LAG: f64 = 0.6;
/// The Workspace's default gravity, at which `JumpHeight` is measured.
pub(crate) const GRAVITY: f64 = 196.2;
/// A device sends all of its parts this often, in seconds, besides the
/// ones that moved, so a lost packet is soon made good.
pub const RESEND_ALL: f64 = 0.5;

/// What a device sends of the parts it moves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Owned {
    pub motion: Motion,
    /// Whether its player holds Run.
    pub running: bool,
    /// The seat its character sits in (a network ID).
    pub seat: Option<u64>,
    /// Loose parts its character pushed since the last packet (a network
    /// ID each) and how much it sped them up across the ground, x and z
    /// (advanced physics AP2a, `crate::push`). At most [`MOST_PUSHES`].
    pub pushes: Vec<(u64, [f32; 2])>,
}

/// The most pushed parts one packet carries.
pub const MOST_PUSHES: usize = 16;

/// One push on the wire: a network ID and two `f32`s.
const PUSH_BYTES: usize = 16;

impl Owned {
    /// The motion, then each push, how many pushes (one byte), whether it
    /// runs (one byte) and the seat (eight bytes).
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = self.motion.to_bytes();
        bytes[0] = OWNED_TAG;
        let pushes = &self.pushes[..self.pushes.len().min(MOST_PUSHES)];
        for (id, [x, z]) in pushes {
            bytes.extend(id.to_le_bytes());
            bytes.extend(x.to_le_bytes());
            bytes.extend(z.to_le_bytes());
        }
        bytes.push(pushes.len() as u8);
        bytes.push(u8::from(self.running));
        bytes.extend(self.seat.unwrap_or(0).to_le_bytes());
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Owned> {
        if bytes.first() != Some(&OWNED_TAG) || bytes.len() < 11 {
            return None;
        }
        let (rest, trailer) = bytes.split_at(bytes.len() - 10);
        let count = usize::from(trailer[0]);
        if count > MOST_PUSHES || rest.len() < 1 + count * PUSH_BYTES {
            return None;
        }
        let (body, pushed) = rest.split_at(rest.len() - count * PUSH_BYTES);
        let pushes = pushed
            .chunks_exact(PUSH_BYTES)
            .map(|push| {
                let id = u64::from_le_bytes(push[0..8].try_into().ok()?);
                let x = f32::from_le_bytes(push[8..12].try_into().ok()?);
                let z = f32::from_le_bytes(push[12..16].try_into().ok()?);
                Some((id, [x, z]))
            })
            .collect::<Option<Vec<_>>>()?;
        let mut body = body.to_vec();
        body[0] = crate::motion::MOTION_TAG;
        let motion = Motion::from_bytes(&body)?;
        let seat = u64::from_le_bytes(trailer[2..10].try_into().ok()?);
        Some(Owned {
            motion,
            running: trailer[1] != 0,
            seat: (seat != 0).then_some(seat),
            pushes,
        })
    }
}

/// The parts of `player`'s character: its BaseParts.
pub fn character_parts(world: &World, player: InstanceId) -> Vec<InstanceId> {
    let Some(character) = character_of(world, player) else {
        return Vec::new();
    };
    world
        .descendants_iter(character)
        .filter(|&id| world.get(id).is_some_and(|i| i.class().is_base_part()))
        .collect()
}

/// Whether `controller`, whose character is `character`, may sit in
/// `seat`: the server sat it there itself (`seat:Sit`, which writes the
/// seat's `Occupant` before the device hears: a ride's gate seats a
/// player in a `Disabled` car across the platform), or the seat is empty,
/// not `Disabled`, and the character's root is within [`SEAT_REACH`] of
/// the seat's box, taken as the sphere around it, so a turned seat
/// reaches as far.
fn may_sit(world: &World, seat: InstanceId, character: InstanceId, controller: InstanceId) -> bool {
    let occupant = world
        .get(seat)
        .and_then(|instance| instance.property("Occupant"))
        .and_then(Value::as_instance);
    match occupant {
        Some(occupant) if occupant == controller => true,
        Some(_) => false,
        None => could_sit(world, seat, character),
    }
}

/// Whether the character could sit in `seat` if it were empty: it's not
/// `Disabled` and in reach. A claim of such a seat that someone else holds
/// is an honest race (Shield Phase 11), not a cheat.
fn could_sit(world: &World, seat: InstanceId, character: InstanceId) -> bool {
    let Some(instance) = world.get(seat) else {
        return false;
    };
    if instance.property("Disabled") == Some(&Value::Bool(true)) {
        return false;
    }
    let (Some(position), Some(size)) = (
        instance.property("Position").and_then(Value::as_vector3),
        instance.property("Size").and_then(Value::as_vector3),
    ) else {
        return false;
    };
    let Some(root) = root_of(world, character)
        .and_then(|root| world.get(root)?.property("Position")?.as_vector3())
    else {
        return false;
    };
    let half_diagonal = 0.5 * f64::from(size.x.hypot(size.y).hypot(size.z));
    crate::motion::distance(position, root) <= half_diagonal + SEAT_REACH
}

/// Whether `controller` holds `seat` (its `Occupant`) and a root at `at`
/// is beside it: within [`SEAT_REACH`] of its box, taken as the sphere
/// around it, twice over, as the seat may have moved on since the device
/// drew it.
fn rides_in(world: &World, seat: InstanceId, controller: InstanceId, at: Vector3) -> bool {
    let Some(instance) = world.get(seat) else {
        return false;
    };
    if instance.property("Occupant").and_then(Value::as_instance) != Some(controller) {
        return false;
    }
    let (Some(position), Some(size)) = (
        instance.property("Position").and_then(Value::as_vector3),
        instance.property("Size").and_then(Value::as_vector3),
    ) else {
        return false;
    };
    let half_diagonal = 0.5 * f64::from(size.x.hypot(size.y).hypot(size.z));
    crate::motion::distance(position, at) <= half_diagonal + 2.0 * SEAT_REACH
}

pub fn character_of(world: &World, player: InstanceId) -> Option<InstanceId> {
    let character = world.get(player)?.property("Character")?.as_instance()?;
    world.contains(character).then_some(character)
}

/// The part a character is checked by: its PrimaryPart, else its
/// HumanoidRootPart, else its first part.
pub(crate) fn root_of(world: &World, character: InstanceId) -> Option<InstanceId> {
    world
        .get(character)?
        .property("PrimaryPart")
        .and_then(Value::as_instance)
        .filter(|&id| world.contains(id))
        .or_else(|| world.find_first_child(character, "HumanoidRootPart"))
        .or_else(|| {
            world
                .descendants_iter(character)
                .find(|&id| world.get(id).is_some_and(|i| i.class().is_base_part()))
        })
}

pub(crate) fn controller_of(world: &World, character: InstanceId) -> Option<InstanceId> {
    world
        .get(character)?
        .children()
        .iter()
        .copied()
        .find(|&id| {
            world
                .get(id)
                .is_some_and(|i| i.class().is_character_controller())
        })
}

fn number(world: &World, id: InstanceId, name: &str) -> Option<f64> {
    world.get(id)?.property(name)?.as_number()
}

/// The fastest a running character goes: its `RunSpeed`, or the
/// `SprintSpeed` holding Run builds up to when that's faster.
fn run_speed(world: &World, controller: InstanceId) -> Option<f64> {
    let run = number(world, controller, "RunSpeed")?;
    let sprint = number(world, controller, "SprintSpeed").unwrap_or(0.0);
    Some(if sprint.is_finite() {
        run.max(sprint)
    } else {
        run
    })
}

fn horizontal(a: Vector3, b: Vector3) -> f64 {
    f64::from((a.x - b.x).hypot(a.z - b.z))
}

/// How fast an owned part may go across or up, in units a second, under
/// Shield's Standard policy: faster than any car or thrown part a game
/// makes, slower than a teleport (`MovementPolicy::owned_part_speed`).
pub const ASSEMBLY_SPEED: f64 = MovementPolicy::STANDARD.owned_part_speed;

/// Whose update [`CharacterCheck::receive`] takes in, and what the game
/// lets them do.
#[derive(Clone, Copy)]
pub struct Sender<'a> {
    pub player: InstanceId,
    /// The parts the server gives that player.
    pub assemblies: &'a BTreeSet<InstanceId>,
    /// Every player's character.
    pub characters: &'a [InstanceId],
    /// The game's limits (Shield's policy).
    pub movement: &'a MovementPolicy,
    /// What the game lets this player's character do beyond them now.
    pub allowance: MovementAllowance,
    /// The game expects this player's character to teleport once.
    pub teleport: bool,
    /// Seconds between flags for a refusal with this reason (its rule's
    /// `flag_every_seconds`, Shield Phase 5).
    pub flag_every: &'a dyn Fn(&'static str) -> f64,
    /// Seconds the server's own frame took. A server that stalls takes in
    /// a stall's worth of moves at once (Shield Phase 11).
    pub frame: f64,
}

/// Why a move was refused, and what was seen, for Shield's evidence.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    /// What `Players.PlayerFlagged` gets.
    pub reason: &'static str,
    pub observed: Option<Observation>,
    pub context: Vec<(&'static str, EvidenceValue)>,
}

impl Refusal {
    fn new(reason: &'static str) -> Refusal {
        Refusal {
            reason,
            observed: None,
            context: Vec::new(),
        }
    }

    fn seen(mut self, quantity: &str, observed: f64, expected: f64) -> Refusal {
        self.observed = Some(Observation::new(quantity, observed, expected, "units"));
        self
    }

    fn with_part(mut self, part: InstanceId) -> Refusal {
        self.context
            .push(("part", EvidenceValue::Instance(part.to_bits())));
        self
    }

    fn path(mut self, from: Vector3, to: Vector3) -> Refusal {
        self.context.push(("from", vector(from)));
        self.context.push(("to", vector(to)));
        self
    }
}

fn collision_group(world: &World, id: InstanceId) -> Option<String> {
    world
        .get(id)
        .and_then(|i| i.property("CollisionGroup"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn vector(v: Vector3) -> EvidenceValue {
    EvidenceValue::Vector([f64::from(v.x), f64::from(v.y), f64::from(v.z)])
}

/// What came of an update from a device.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Received {
    /// The player is to be flagged, for this refusal (the last one when
    /// their strikes ran out).
    pub flag: Option<Refusal>,
    /// Why this update was refused, flagged or not.
    pub refused: Option<Refusal>,
    /// The character went further than a teleport because the game
    /// expected it to: that teleport is used.
    pub teleported: bool,
    /// The update came after a newer one and was dropped, pushes and all.
    pub stale: bool,
}

/// What [`CharacterCheck::allows`] checks a move with.
struct Move<'a> {
    assets: &'a Assets,
    character: InstanceId,
    controller: InstanceId,
    /// Every player's character: a path through one isn't through a wall.
    characters: &'a [InstanceId],
    running: bool,
    dt: f64,
    now: f64,
    /// Seconds the server's frame took.
    frame: f64,
    movement: &'a MovementPolicy,
    allowance: MovementAllowance,
    teleport: bool,
}

/// The server's check of one player's character.
#[derive(Default)]
pub struct CharacterCheck {
    /// Units it may still go across the ground.
    across: f64,
    /// Units it may still rise.
    rise: f64,
    /// The server's clock at the last update.
    last: Option<f64>,
    /// The device's clock on the newest update taken: an older one came
    /// late (datagrams reorder under jitter) and is dropped.
    newest: Option<f64>,
    /// What the server last put in its world from the device, or sent
    /// it, so a move of the server's own is told apart.
    pub(crate) applied: BTreeMap<InstanceId, PartState>,
    /// The device must be told where its character is.
    pub(crate) correct: bool,
    /// The seat the device last said its character sits in.
    seat: Option<Option<u64>>,
    /// Where each part a SplineFollower moves was at the last update.
    carriers: BTreeMap<InstanceId, Vector3>,
    /// Which parts its wall check met have stayed put (Shield Phase 11).
    still: StillParts,
    /// How far its moves down have lowered its root as a crouch does,
    /// feet still (`movement::character_through_wall`).
    lowered: f32,
    /// The unanchored part under the character at the last update, and
    /// where it was: physics moves it, and the device carries the
    /// character with it (advanced physics AP2a).
    ridden: Option<(InstanceId, Vector3)>,
    /// The height and time the character last stood on something, or
    /// `None` until it next does (or the server moved it).
    ground: Option<(f64, f64)>,
    /// When each owned assembly last moved.
    assembly_at: BTreeMap<InstanceId, f64>,
    /// Refused moves.
    strikes: Strikes,
    /// The world's water, read again only when it changes: a swimmer
    /// (advanced physics AP1d) isn't flying.
    water: axcenity_core::water::WaterCache,
}

impl CharacterCheck {
    /// Refused moves, to carry over a rejoin (Shield Phase 4).
    pub(crate) fn strikes(&self) -> Strikes {
        self.strikes
    }

    pub(crate) fn set_strikes(&mut self, strikes: Strikes) {
        self.strikes = strikes;
    }

    /// Whether an update stamped `time` on its device's clock is newer than
    /// every one taken, noting it if so. Datagrams reorder under jitter: an
    /// older update taken after a newer one would move the character back
    /// and the next one forward again, spending its distance twice (RP-01:
    /// 120 ms ±30 ms jitter got honest players kicked). A device's clock
    /// only goes forward, so one far behind started again: it's taken.
    pub(crate) fn fresh(&mut self, time: f64) -> bool {
        if let Some(newest) = self.newest
            && time <= newest
            && newest - time < RESTARTED
        {
            return false;
        }
        self.newest = Some(time);
        true
    }

    /// Takes in `owned` from `from`'s device at `now` on the server's
    /// clock: what it may move goes in `world`. Says why the player is to
    /// be flagged, when it keeps making moves that are refused.
    pub fn receive(
        &mut self,
        world: &mut World,
        assets: &Assets,
        from: &Sender,
        owned: &Owned,
        now: f64,
    ) -> Received {
        let Sender {
            player,
            assemblies,
            characters,
            movement,
            allowance,
            frame,
            ..
        } = *from;
        if !self.fresh(owned.motion.time) {
            return Received {
                stale: true,
                ..Received::default()
            };
        }
        let mut refused: Option<Refusal> = None;
        let mut teleported = false;
        let mut seat_refused = false;
        // The first update has a full burst to spend, as if the character
        // had stood still before it.
        let dt = self.last.map_or(BURST, |last| (now - last).max(0.0));
        self.last = Some(now);
        let character = character_of(world, player);
        let parts: BTreeSet<InstanceId> = character_parts(world, player).into_iter().collect();
        let states: BTreeMap<InstanceId, PartState> = owned
            .motion
            .parts
            .iter()
            .map(|&(id, state)| (InstanceId::from_bits(id), state))
            .collect();
        if let Some(character) = character
            && let Some(controller) = controller_of(world, character)
        {
            if self.seat != Some(owned.seat) {
                self.seat = Some(owned.seat);
                if !self.sit(world, character, controller, owned.seat) {
                    let in_reach = owned.seat.map(InstanceId::from_bits).is_some_and(|seat| {
                        world.get(seat).is_some_and(|i| i.class().is_seat())
                            && could_sit(world, seat, character)
                    });
                    if in_reach {
                        // Someone else took it a moment before this
                        // device heard (Phase 11): refused, one strike.
                        let mut refusal = Refusal::new(SEAT_REFUSED);
                        if let Some(seat) = owned.seat {
                            refusal
                                .context
                                .push(("seat", EvidenceValue::Instance(seat)));
                        }
                        refused = Some(refusal);
                    } else {
                        // No honest device claims a seat out of reach.
                        seat_refused = true;
                    }
                }
            }
            let check = Move {
                assets,
                character,
                controller,
                characters,
                running: owned.running,
                dt,
                now,
                frame,
                movement,
                allowance,
                teleport: from.teleport,
            };
            let ok =
                match root_of(world, character).and_then(|root| Some((root, states.get(&root)?))) {
                    Some((root, state)) => self.allows(world, &check, root, state),
                    // Only some parts came: they're checked with the root's next.
                    None => Ok(false),
                };
            match ok {
                Err(refusal) => {
                    refused = Some(refusal);
                    self.correct = true;
                }
                Ok(teleport) => teleported = teleport,
            }
            if refused.is_none() {
                for (&id, state) in &states {
                    if parts.contains(&id) {
                        place(world, id, state);
                        self.applied.insert(id, *state);
                    }
                }
            }
        }
        // Owned assemblies: they go where the device says, unless that's a
        // jump no simulation makes, faster than parts go, or (when the
        // game's policy says) through a wall.
        for (&id, state) in &states {
            if parts.contains(&id) || !assemblies.contains(&id) {
                continue;
            }
            let Some(was) = PartState::of(world, id) else {
                continue;
            };
            let (from, to) = (was.position(), state.position());
            let jump = crate::motion::distance(from, to);
            let seconds = self.assembly_at.get(&id).map_or(BURST, |&at| now - at);
            let across = horizontal(from, to).hypot(f64::from((to.y - from.y).max(0.0)));
            let reach =
                movement.owned_part_speed * movement.speed_tolerance * seconds.clamp(0.0, 1.0)
                    + SLACK;
            let refusal = if jump > movement.teleport_distance * 2.0 {
                Some(Refusal::new(PART_TOO_FAST).seen(
                    "distance in one update",
                    jump,
                    movement.teleport_distance * 2.0,
                ))
            } else if across > reach {
                Some(Refusal::new(PART_TOO_FAST).seen("distance", across, reach))
            } else if movement.owned_part_walls
                && !allowance.through_walls
                && through_wall(
                    world,
                    assets,
                    collision_group(world, id),
                    characters.to_vec(),
                    from,
                    to,
                )
            {
                Some(Refusal::new(PART_THROUGH_WALL))
            } else {
                None
            };
            match refusal {
                None => {
                    place(world, id, state);
                    self.assembly_at.insert(id, now);
                }
                Some(refusal) => {
                    let refusal = refusal.path(from, to).with_part(id);
                    refused = Some(refusal);
                }
            }
        }
        self.assembly_at.retain(|id, _| assemblies.contains(id));
        if seat_refused {
            let mut refusal = Refusal::new(SEAT_REFUSED);
            if let Some(seat) = owned.seat {
                refusal
                    .context
                    .push(("seat", EvidenceValue::Instance(seat)));
            }
            let every = (from.flag_every)(SEAT_REFUSED);
            let flag = self
                .strikes
                .strike_all(now, movement, every)
                .then(|| refusal.clone());
            return Received {
                flag,
                refused: Some(refusal),
                teleported,
                stale: false,
            };
        }
        let reason = refused.clone();
        let flag = refused.filter(|refusal| {
            let every = (from.flag_every)(refusal.reason);
            self.strikes.strike(now, movement, every)
        });
        Received {
            flag,
            refused: reason,
            teleported,
            stale: false,
        }
    }

    /// Whether the character's root may go to `state`, spending what it
    /// may move, with the game's policy and exceptions. `Ok(true)` when it
    /// went further than a teleport because the game expected it to.
    fn allows(
        &mut self,
        world: &World,
        check: &Move,
        root: InstanceId,
        state: &PartState,
    ) -> Result<bool, Refusal> {
        let Move {
            controller,
            running,
            dt,
            now,
            frame,
            movement: policy,
            allowance,
            ..
        } = *check;
        let tolerance = policy.speed_tolerance;
        let Some(was) = world
            .get(root)
            .and_then(|i| i.property("Position"))
            .and_then(Value::as_vector3)
        else {
            return Err(Refusal::new(TOO_FAST));
        };
        // The server moved it (or it's new): it stands where it was put.
        let moved = self
            .applied
            .get(&root)
            .is_some_and(|applied| applied.position() != was);
        if moved || self.ground.is_none() {
            self.ground = Some((f64::from(was.y), now));
        }
        let to = state.position();
        // Below everything the game has fixed in place, nothing is in
        // reach, so going across is never a cheat there (Shield Phase 11:
        // characters that fell off a map knocked each other hundreds of
        // units sideways). Going up is checked as anywhere else. Looked
        // for only when a move would be refused, as it scans the world.
        let mut lost = None;
        let mut below =
            || *lost.get_or_insert_with(|| below_the_world(world, check.characters, &[was, to]));
        // Falling is never a teleport: a character falls faster the longer
        // it falls (off the edge of a map, as far as it likes), so only
        // going across or up counts.
        let up = f64::from((to.y - was.y).max(0.0));
        let jump = horizontal(was, to).hypot(up);
        if jump > policy.teleport_distance && (up > policy.teleport_distance || !below()) {
            if check.teleport {
                // The game's own teleport: it stands where it arrived.
                self.ground = Some((f64::from(to.y), now));
                return Ok(true);
            }
            return Err(Refusal::new(TOO_FAST)
                .seen("distance in one update", jump, policy.teleport_distance)
                .path(was, to));
        }
        let mode = world
            .get(controller)
            .and_then(|c| c.property("Movement"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        // Sitting in the seat the device claimed and the server gave it,
        // and still beside it: the server's copy of a joined player's
        // controller never sits (its device moves it), so its Movement never
        // reads "Seated" here, and a rider carried by a car or a ride faster
        // than they walk was refused and flagged. Away from the seat (a
        // device that claims one and then flies off) it walks as anyone.
        let seated = self
            .seat
            .flatten()
            .map(InstanceId::from_bits)
            .is_some_and(|seat| rides_in(world, seat, controller, to));
        let speed = match mode.as_str() {
            _ if seated => None,
            "Run" => run_speed(world, controller),
            "Crouch" => number(world, controller, "WalkSpeed"),
            "" | "Walk" if running => run_speed(world, controller),
            "" | "Walk" => number(world, controller, "WalkSpeed"),
            // Seated, or a custom mode scripts move: only teleports are
            // checked.
            _ => None,
        };
        let Some(speed) = speed else {
            return Ok(false);
        };
        // In swimmable water where it was or is (AP1d), it swims: up and
        // down as it likes, at SwimSpeed with the current.
        let swim = {
            let (water, _) = self.water.update(world);
            [was, to]
                .into_iter()
                .filter_map(|at| water.at(at))
                .filter(|sample| sample.physics.swimmable)
                .map(|sample| {
                    let current = sample.physics.current;
                    f64::from(current.x.hypot(current.z))
                })
                .reduce(f64::max)
        };
        let speed = match swim {
            Some(current) => {
                speed.max(number(world, controller, "SwimSpeed").unwrap_or(0.0)) + current
            }
            None => speed,
        };
        // On a ladder or a wall where it was or is (AP2d), it climbs: up
        // and along at ClimbSpeed, held up however high. Beside a wall with
        // WallJump on, it may launch again as from the ground. Looked for
        // only when needed, as it casts rays round the character.
        let climb_speed = f64::from(axcenity_character::climb::climb_speed(world, controller));
        let holds_on = axcenity_character::climb::holds_on(world, controller);
        let mut clung = None;
        let mut clinging = || {
            *clung.get_or_insert_with(|| {
                holds_on
                    && [was, to]
                        .into_iter()
                        .any(|at| clings(world, check.assets, check.character, controller, at))
            })
        };
        let speed = if climb_speed > speed && clinging() {
            climb_speed
        } else {
            speed
        };
        // A game's exception may let it go faster (Shield Phase 2a).
        let speed = allowance.speed.map_or(speed, |allowed| speed.max(allowed));
        let jump_height = number(world, controller, "JumpHeight").unwrap_or(7.2);
        let gravity_scale = number(world, controller, "GravityScale")
            .filter(|n| n.is_finite())
            .map_or(1.0, |n| n.max(0.0));
        let launch = (2.0 * GRAVITY * gravity_scale * jump_height).sqrt();
        // More jumps in the air rise that many times as high, and coyote
        // time lets one start that much after it left the ground (AP2b).
        let (jumps, coyote) = air_jumps(world, controller);
        // Flying, it may climb as fast as it may go.
        let (climb, most_rise) = if allowance.fly {
            let climb = launch.max(speed);
            (climb, (jump_height * 1.5 * jumps).max(climb * BURST))
        } else {
            (launch.max(climb_speed), jump_height * 1.5 * jumps)
        };
        // A server that stalled takes in the stall's moves at once, so it
        // may save up its own frame's worth (Shield Phase 11). A device
        // that holds its moves back on a server that keeps up can't.
        let saved = BURST.max(frame.min(LONGEST_STALL));
        self.across = (self.across + speed * tolerance * dt).min(speed * tolerance * saved + SLACK);
        self.rise = (self.rise + climb * tolerance * dt).min(most_rise + SLACK);
        // What it stands on carried it this far; the rest is its own.
        let (carried_across, carried_up) = self.carried(world, was);
        let (ridden_across, ridden_up) = self.ridden(world, check, was);
        let (carried_across, carried_up) =
            (carried_across.max(ridden_across), carried_up.max(ridden_up));
        let mut across = (horizontal(was, to) - carried_across * tolerance - ROUNDING).max(0.0);
        let up = (f64::from((to.y - was.y).max(0.0)) - carried_up * tolerance - ROUNDING).max(0.0);
        if across > self.across {
            if !below() {
                return Err(Refusal::new(TOO_FAST)
                    .seen("distance", across, self.across)
                    .path(was, to));
            }
            across = 0.0;
        }
        if up > self.rise {
            return Err(Refusal::new(TOO_FAST)
                .seen("rise", up, self.rise)
                .path(was, to));
        }
        if !allowance.through_walls
            && character_through_wall(
                world,
                check.assets,
                controller,
                collision_group(world, root),
                check.characters,
                &mut self.still,
                &mut self.lowered,
                now,
                was,
                to,
            )
        {
            return Err(Refusal::new(THROUGH_WALL).path(was, to));
        }
        if allowance.fly
            || swim.is_some()
            || supported(world, check.assets, check.character, to)
            || clinging()
        {
            // Flying, it falls from where it was when the exception ends;
            // swimming, from where it leaves the water; climbing, from
            // where it lets go.
            self.ground = Some((f64::from(to.y), now));
        } else if let Some((height, since)) = self.ground
            && let Some(highest) = highest(
                world,
                height,
                jump_height * jumps,
                gravity_scale,
                now - since
                    - coyote
                    - (jumps - 1.0) * launch
                        / (f64::from(gravity_of(world)) * gravity_scale).max(1e-3),
                tolerance,
            )
            && f64::from(to.y) > highest
        {
            return Err(Refusal::new(IN_THE_AIR)
                .seen("height", f64::from(to.y), highest)
                .path(was, to));
        }
        self.across -= across;
        self.rise -= up;
        Ok(false)
    }

    /// The unanchored part under the character at the last update, if any.
    pub(crate) fn ridden_part(&self) -> Option<InstanceId> {
        self.ridden.map(|(part, _)| part)
    }

    /// How far across and up the unanchored part the character rides (AP2a)
    /// went since the last update; notes the part it rides now. The device
    /// carries the character with that part as it shows it, a moment behind
    /// the server's (smoothing and the trip here), so a part it rode is
    /// kept while the character's root (`at`, where the server had it) is
    /// over where the part was up to [`RIDE_LAG`] ago at its speed; a part
    /// is found anew straight under the root.
    fn ridden(&mut self, world: &World, check: &Move, at: Vector3) -> (f64, f64) {
        let kept = self
            .ridden
            .filter(|&(part, before)| rides(world, part, before, at));
        let under = kept.map(|(part, _)| part).or_else(|| {
            let params = QueryParams {
                filter: check.characters.to_vec(),
                respect_can_collide: true,
                ..QueryParams::default()
            };
            let down = Vector3::new(0.0, -RIDE_REACH, 0.0);
            raycast(world, check.assets, at, down, &params)
                .map(|hit| hit.instance)
                .filter(|&part| unanchored(world, part))
        });
        let under = under.and_then(|part| {
            let position = world.get(part)?.property("Position")?.as_vector3()?;
            Some((part, position))
        });
        let carried = match (kept, under) {
            (Some((was, before)), Some((part, now))) if was == part => (
                horizontal(before, now),
                f64::from((now.y - before.y).max(0.0)),
            ),
            _ => (0.0, 0.0),
        };
        self.ridden = under;
        carried
    }

    /// How far across and up the SplineFollower-moved part under `at` (a
    /// character's root, where the server had it) went since the last
    /// update, and notes where every such part is now.
    fn carried(&mut self, world: &World, at: Vector3) -> (f64, f64) {
        let mut carried = (0.0, 0.0);
        let mut now = BTreeMap::new();
        for part in carriers(world) {
            let Some(instance) = world.get(part) else {
                continue;
            };
            let (Some(position), Some(size)) = (
                instance.property("Position").and_then(Value::as_vector3),
                instance.property("Size").and_then(Value::as_vector3),
            ) else {
                continue;
            };
            now.insert(part, position);
            let Some(&before) = self.carriers.get(&part) else {
                continue;
            };
            // On it or in it (a train's car, a lift's cabin), where it
            // was, with room for a turned part and a character's height
            // above its top.
            let reach = 0.5 * size.x.max(size.z) + 2.0;
            let above = at.y - (before.y - 0.5 * size.y);
            if (at.x - before.x).abs() <= reach
                && (at.z - before.z).abs() <= reach
                && (-1.0..=size.y + 10.0).contains(&above)
            {
                let across = horizontal(before, position);
                if across >= carried.0 {
                    carried = (across, f64::from((position.y - before.y).max(0.0)));
                }
            }
        }
        self.carriers = now;
        carried
    }

    /// The character sits in `seat` on the device: so it does on the
    /// server, where scripts see `Occupant`, if the seat is in the
    /// Workspace, empty, not `Disabled`, and within [`SEAT_REACH`] of
    /// `character`'s root as the server has it (EA07-4: a VehicleSeat's
    /// occupant gets its whole vehicle). False when the claim was refused.
    fn sit(
        &self,
        world: &mut World,
        character: InstanceId,
        controller: InstanceId,
        seat: Option<u64>,
    ) -> bool {
        let seats: Vec<InstanceId> = world.all_below(world.workspace(), ClassName::is_seat);
        let wanted = seat.map(InstanceId::from_bits);
        let allowed =
            wanted.filter(|&id| seats.contains(&id) && may_sit(world, id, character, controller));
        for seat in seats {
            let occupant = world
                .get(seat)
                .and_then(|s| s.property("Occupant"))
                .and_then(Value::as_instance);
            if Some(seat) == allowed && occupant.is_none() {
                let _ = world.set_property(seat, "Occupant", Value::Instance(Some(controller)));
            } else if Some(seat) != allowed && occupant == Some(controller) {
                let _ = world.set_property(seat, "Occupant", Value::Instance(None));
            }
        }
        wanted == allowed
    }

    /// The correction for `player`'s device, when one is due: where the
    /// server has its character. Also due when the server moved it.
    pub fn correction(&mut self, world: &World, player: InstanceId, time: f64) -> Option<Update> {
        let parts = character_parts(world, player);
        let moved = parts
            .iter()
            .filter(|&&id| !ragdoll_body(world, id))
            .any(|&id| {
                let now = PartState::of(world, id);
                match (self.applied.get(&id), now) {
                    (Some(applied), Some(now)) => server_moved(applied, &now),
                    // Gone from the world: not a move.
                    (Some(_), None) => false,
                    // First seen: the device got it with the character.
                    (None, _) => false,
                }
            });
        for &id in &parts {
            if let Some(state) = PartState::of(world, id) {
                self.applied.insert(id, state);
            }
        }
        self.applied.retain(|id, _| parts.contains(id));
        if !(self.correct || moved) {
            return None;
        }
        if moved {
            self.ground = None;
        }
        self.correct = false;
        let ops: Vec<Op> = parts
            .into_iter()
            .filter_map(|id| exact_motion(world, id))
            .collect();
        Some(Update {
            ops,
            time,
            ..Update::default()
        })
    }
}

/// Whether `part` is a body of a Ragdoll (`anim` `ragdoll.rs`): each side's
/// Animators place it on the bones it follows while the ragdoll is off,
/// and each side's physics moves it while it's on, so the server's own
/// copy moving is no move of the character. A Fighter that falls when
/// knocked out (`CharacterFighting`) and an Avatar with `RagdollOnDeath`
/// get one as they spawn: the server's Animators placed its bodies on the
/// server's pose every frame, and a joined player was moved back nearly
/// every frame (the editor's first-game walk, 2026-12-30: 237 times in
/// 240). Where the character is stays checked by its other parts.
fn ragdoll_body(world: &World, part: InstanceId) -> bool {
    world
        .get(part)
        .and_then(|part| part.parent())
        .and_then(|parent| world.get(parent))
        .is_some_and(|parent| parent.class() == ClassName::Ragdoll)
}

/// The most a part may differ from what the server last put in its world
/// from the device, in steps of the wire's rounding, and not count as the
/// server moving it: its welds put a worn part (hair, eyes) back where the
/// weld says, which can round a step off where the device had it.
const SAME_STEPS: i32 = 2;

/// Whether a part the server holds at `now` was moved by the server's own
/// doing since it was `applied`, not by the wire's rounding.
fn server_moved(applied: &PartState, now: &PartState) -> bool {
    let apart = |a: i32, b: i32| (a - b).abs() > SAME_STEPS;
    // Angles wrap round: 65535 and 0 are a step apart.
    let turned = |a: u16, b: u16| i32::from(a.wrapping_sub(b).min(b.wrapping_sub(a))) > SAME_STEPS;
    (0..3).any(|axis| {
        apart(applied.position[axis], now.position[axis])
            || turned(applied.orientation[axis], now.orientation[axis])
            || apart(
                i32::from(applied.velocity[axis]),
                i32::from(now.velocity[axis]),
            )
    })
}

pub(crate) fn place(world: &mut World, id: InstanceId, state: &PartState) {
    for (name, value) in [
        ("Position", state.position()),
        ("Orientation", state.orientation()),
        ("AssemblyLinearVelocity", state.velocity()),
    ] {
        let same = world
            .get(id)
            .and_then(|i| i.property(name))
            .and_then(Value::as_vector3)
            == Some(value);
        if !same {
            let _ = world.set_property(id, name, Value::Vector3(value));
        }
    }
}

/// A device sends what it moves at most this often, in seconds, however
/// fast it draws: as often as moves go (`predict.rs`), so a 240 Hz screen
/// sends no more than a 60 Hz one and stays inside Shield's datagram
/// budget (`shield::NetworkPolicy::STANDARD`, 180 a second). Before this a
/// device sent a packet each frame a part changed, and Shield kicked
/// idle players on 240 Hz screens (production readiness B1).
pub const OWNED_SEND_EVERY: f64 = 1.0 / 60.0;

/// A device's side: what it last sent of the parts it moves.
#[derive(Default)]
pub struct OwnedSender {
    sent: BTreeMap<InstanceId, PartState>,
    since_all: f64,
    since_sent: f64,
}

impl OwnedSender {
    /// Whether a frame `seconds` long sends a packet: at least
    /// [`OWNED_SEND_EVERY`] since the last one. A host takes the frame's
    /// pushes only then, so the ones in between add up and go together.
    pub fn due(&self, seconds: f64) -> bool {
        self.since_sent + seconds >= OWNED_SEND_EVERY
    }

    /// The packet for this frame, of `parts`' changes (all of them every
    /// [`RESEND_ALL`]), or `None` when nothing is due: not yet
    /// [`OWNED_SEND_EVERY`] since the last packet, or nothing changed.
    /// `pushes` go with it whenever there are any (AP2a).
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        world: &World,
        parts: &[InstanceId],
        running: bool,
        seat: Option<InstanceId>,
        pushes: Vec<(u64, [f32; 2])>,
        seconds: f64,
        time: f64,
    ) -> Option<Owned> {
        self.since_all += seconds;
        if !self.due(seconds) {
            self.since_sent += seconds;
            return None;
        }
        self.since_sent = 0.0;
        let all = self.since_all >= RESEND_ALL;
        if all {
            self.since_all = 0.0;
        }
        let mut motion = Motion {
            time,
            parts: Vec::new(),
        };
        for &id in parts {
            let Some(state) = PartState::of(world, id) else {
                continue;
            };
            if all || self.sent.get(&id) != Some(&state) {
                motion.parts.push((id.to_bits(), state));
                self.sent.insert(id, state);
            }
        }
        self.sent.retain(|id, _| parts.contains(id));
        (!motion.parts.is_empty() || all || !pushes.is_empty()).then(|| Owned {
            motion,
            running,
            seat: seat.map(InstanceId::to_bits),
            pushes,
        })
    }
}

/// The controller's `MaxJumps` (at least 1) and `CoyoteTime` (seconds, at
/// most 1), for the rise and air checks (AP2b).
fn air_jumps(world: &World, controller: InstanceId) -> (f64, f64) {
    let jumps = number(world, controller, "MaxJumps")
        .filter(|n| n.is_finite())
        .map_or(1.0, |n| n.round().clamp(1.0, 255.0));
    let coyote = number(world, controller, "CoyoteTime")
        .filter(|n| n.is_finite())
        .map_or(0.0, |n| n.clamp(0.0, 1.0));
    (jumps, coyote)
}

/// The Workspace's gravity, never 0 (a time over it stays finite).
fn gravity_of(world: &World) -> f32 {
    axcenity_physics::gravity(world).max(1e-3)
}

/// Whether `part` is unanchored, so physics moves it.
fn unanchored(world: &World, part: InstanceId) -> bool {
    world
        .get(part)
        .and_then(|i| i.property("Anchored"))
        .and_then(Value::as_bool)
        == Some(false)
}

/// Whether a root at `at` still rides `part`, which was at `before` at the
/// last update: over its top (up to a tall character's height above it),
/// within its half width of where it was, or of where it was up to
/// [`RIDE_LAG`] earlier at its speed now.
fn rides(world: &World, part: InstanceId, before: Vector3, at: Vector3) -> bool {
    let Some(instance) = world.get(part) else {
        return false;
    };
    let vector = |name: &str| instance.property(name).and_then(Value::as_vector3);
    let (Some(size), Some(velocity)) = (vector("Size"), vector("AssemblyLinearVelocity")) else {
        return false;
    };
    if !unanchored(world, part) {
        return false;
    }
    let above = at.y - (before.y + 0.5 * size.y);
    let lag = f64::from(velocity.x.hypot(velocity.z)) * RIDE_LAG;
    let reach = 0.5 * f64::from(size.x.max(size.z)) + 2.0 + lag;
    (-1.0..=RIDE_REACH).contains(&above) && horizontal(before, at) <= reach
}

/// The parts SplineFollowers move: a follower's part and the parts welded
/// to it, or the parts in its Model; and the cars of each Train.
fn carriers(world: &World) -> Vec<InstanceId> {
    let mut parts = Vec::new();
    for id in world.all_below(world.workspace(), |class| {
        class == ClassName::SplineFollower
    }) {
        let Some(follower) = world.get(id) else {
            continue;
        };
        let Some(target) = follower.parent() else {
            continue;
        };
        parts.extend(
            std::iter::once(target)
                .chain(world.descendants_iter(target))
                .filter(|&part| world.get(part).is_some_and(|i| i.class().is_base_part())),
        );
    }
    // A Train's cars and doors, which it moves along its railway by the
    // shared clock, on the server as on the device.
    for train in world.all_below(world.workspace(), |class| class == ClassName::Train) {
        parts.extend(
            world
                .descendants_iter(train)
                .filter(|&part| world.get(part).is_some_and(|i| i.class().is_base_part())),
        );
    }
    parts
}
