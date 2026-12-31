//! Prediction and reconciliation for server-moved characters (multiplayer
//! readiness MP6a, plan D3).
//!
//! With `Players.CharacterAuthority` set to "Server", a player's device no
//! longer says where its character is. Each step it takes of its own
//! character is a numbered [`Move`]: the keys, the camera's turn and how
//! long the step was. The device takes the step at once (its prediction)
//! and sends its moves the server hasn't confirmed, several times over on
//! the unreliable channel. The server takes the same steps with the same
//! character controller, within the time that has passed on its own clock,
//! and answers with where that left the character ([`Moved`]). The device
//! compares that with what it predicted for the same move; when they
//! differ, it puts its character where the server has it and takes its
//! moves since again (the rollback). A small difference is eased away
//! over a few frames; a large one (a respawn, a teleport) snaps.
//!
//! Floats differ between machines and so do other players' positions, so
//! the answer and the prediction are close, not equal: the comparison
//! ignores what no one would see ([`CharacterState::matches`]).

use std::collections::{BTreeMap, VecDeque};
use web_time::Instant;

use axcenity_assets::Assets;
use axcenity_character::climb::{Hold, HoldKind};
use axcenity_character::{CharacterState, ClimbState, Controllers, Drive, FeelState, MoveInput};
use axcenity_core::{InstanceId, Vector3, World};
use serde::{Deserialize, Serialize};

/// The first byte of a device's moves on the unreliable channel.
pub const MOVES_TAG: u8 = b'P';
/// The first byte of the server's answer.
pub const MOVED_TAG: u8 = b'Q';

/// The most moves in one packet: the newest the server hasn't answered.
const MOST_SENT: usize = 32;
/// Moves a device sends at most this often (each packet carries all the
/// unanswered ones, so a fast frame rate doesn't send more packets).
const SEND_EVERY: f64 = 1.0 / 60.0;
/// The most moves the server keeps waiting for one player.
const MOST_WAITING: usize = 256;
/// The most moves the server takes for one player in a frame.
const MOST_PER_FRAME: usize = 64;
/// A move is at most this long, in seconds (the player's frames are
/// shorter than this, except after a hitch).
const LONGEST: f32 = 0.25;
/// And counts as at least this long against the player's time, so a
/// flood of tiny moves can't cost the server more than real ones.
const SHORTEST: f64 = 0.002;
/// How far a player's moves may run ahead of the server's clock, in
/// seconds: time saved up while no moves came (a late packet, a pause) is
/// spent when they arrive, never more than this.
pub const AHEAD: f64 = 0.5;
/// A correction further than this snaps; a nearer one is eased.
pub const SNAP: f32 = 4.0;
/// How fast an eased correction goes: half of what's left in this long.
const EASE_HALF_LIFE: f32 = 0.05;

const FORWARD: u16 = 1;
const BACK: u16 = 2;
const LEFT: u16 = 4;
const RIGHT: u16 = 8;
const JUMP: u16 = 16;
const CROUCH: u16 = 32;
const RUN: u16 = 64;
/// The camera was at the eyes (`Drive::eyes`).
const EYES: u16 = 128;
/// Interact (gets out of a VehicleSeat; protocol 43).
const INTERACT: u16 = 256;

/// One step a device took of its own character.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Move {
    pub seq: u32,
    pub seconds: f32,
    pub yaw: f32,
    pub keys: u16,
    pub stick: Option<[f32; 2]>,
}

impl Move {
    fn of(seq: u32, drive: &Drive) -> Move {
        let input = drive.input;
        let keys = [
            (input.forward, FORWARD),
            (input.back, BACK),
            (input.left, LEFT),
            (input.right, RIGHT),
            (input.jump, JUMP),
            (input.crouch, CROUCH),
            (input.run, RUN),
            (drive.eyes, EYES),
            (input.interact, INTERACT),
        ]
        .into_iter()
        .filter(|&(held, _)| held)
        .fold(0, |keys, (_, bit)| keys | bit);
        Move {
            seq,
            seconds: drive.seconds,
            yaw: drive.yaw,
            keys,
            stick: (input.stick != [0.0, 0.0]).then_some(input.stick),
        }
    }

    pub fn drive(&self) -> Drive {
        let held = |bit: u16| self.keys & bit != 0;
        Drive {
            input: MoveInput {
                forward: held(FORWARD),
                back: held(BACK),
                left: held(LEFT),
                right: held(RIGHT),
                jump: held(JUMP),
                crouch: held(CROUCH),
                run: held(RUN),
                interact: held(INTERACT),
                // A modified device's NaN or huge stick, or yaw, would
                // go into the server's character (BUG-005).
                stick: self
                    .stick
                    .filter(|stick| stick.iter().all(|n| n.is_finite()))
                    .map_or([0.0; 2], |[x, y]| [x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0)]),
                ..MoveInput::default()
            },
            yaw: if self.yaw.is_finite() {
                self.yaw.rem_euclid(std::f32::consts::TAU)
            } else {
                0.0
            },
            eyes: held(EYES),
            seconds: if self.seconds.is_finite() {
                self.seconds.clamp(0.0, LONGEST)
            } else {
                0.0
            },
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Moves {
    moves: Vec<Move>,
}

/// A packet of `moves`.
pub fn moves_to_bytes(moves: &[Move]) -> Vec<u8> {
    let mut bytes = vec![MOVES_TAG];
    bytes.extend(
        postcard::to_allocvec(&Moves {
            moves: moves.to_vec(),
        })
        .unwrap_or_default(),
    );
    bytes
}

pub fn moves_from_bytes(bytes: &[u8]) -> Option<Vec<Move>> {
    let (&tag, rest) = bytes.split_first()?;
    if tag != MOVES_TAG {
        return None;
    }
    let moves: Moves = postcard::from_bytes(rest).ok()?;
    (moves.moves.len() <= MOST_SENT).then_some(moves.moves)
}

/// The server's answer: where its character was after move `seq`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Moved {
    pub seq: u32,
    pub feet: [f32; 3],
    pub facing: f32,
    pub rising: f32,
    /// Grounded 1, airborne 2, crouched 4, swimming 8 (AP1d), Jump held
    /// 16, a jump that letting go cuts 32 (AP2b), holding on 64 and
    /// sliding down a slope 128 (AP2d).
    pub flags: u8,
    /// AP2b's movement feel: how it moved across the ground (x, z), the
    /// seconds since it stood and of a buffered Jump, then (AP2d) before
    /// it may grab a ladder again, and its jumps since it stood.
    pub run: [f32; 2],
    pub timers: [f32; 4],
    pub jumps: u8,
    /// While it holds on (AP2d), the way the face it holds points (x, z),
    /// a ledge's top and how far a pull-up has gone on along it, and what
    /// it holds (0 climbs, 1 hangs, 2 mantles, 3 pulls up).
    pub hold: [f32; 4],
    pub kind: u8,
    /// A wall jump's fading kick and, while it slides down a steep slope
    /// (flag 128), how fast, across the ground (AP2d).
    pub kick: [f32; 2],
    pub slide: [f32; 2],
    /// While it slides along the ground from a run (`RunSlide`), how
    /// fast, across the ground.
    pub run_slide: Option<[f32; 2]>,
    /// While it vaults a wall at a run, the course it's on
    /// (`axcenity_character::vault::Vault::to_array`).
    pub vault: Option<[f32; 18]>,
    /// While it takes a landing from high up, a roll or a hard landing
    /// (`axcenity_character::landing::Recovery::to_array`).
    pub landing: Option<[f32; 4]>,
}

impl Moved {
    fn of(seq: u32, state: &CharacterState) -> Moved {
        Moved {
            seq,
            feet: [state.feet.x, state.feet.y, state.feet.z],
            facing: state.facing,
            rising: state.rising,
            flags: u8::from(state.grounded)
                | (u8::from(state.airborne) << 1)
                | (u8::from(state.crouched) << 2)
                | (u8::from(state.swimming) << 3)
                | (u8::from(state.feel.held) << 4)
                | (u8::from(state.feel.cut) << 5)
                | (u8::from(state.climb.hold.is_some()) << 6)
                | (u8::from(state.climb.slide.is_some()) << 7),
            run: state.feel.run,
            timers: [
                state.feel.since_ground,
                state.feel.buffer,
                state.climb.regrab,
                state.feel.sprint,
            ],
            jumps: state.feel.jumps,
            hold: state.climb.hold.map_or([0.0; 4], |hold| {
                [hold.wall[0], hold.wall[1], hold.top, hold.on]
            }),
            kind: state.climb.hold.map_or(0, |hold| hold.kind.index()),
            kick: state.climb.kick,
            slide: state.climb.slide.unwrap_or_default(),
            run_slide: state.climb.run_slide,
            vault: state.climb.vault.map(|vault| vault.to_array()),
            landing: state.climb.landing.map(|landing| landing.to_array()),
        }
    }

    pub fn state(&self) -> CharacterState {
        let [x, y, z] = self.feet;
        CharacterState {
            feet: Vector3::new(x, y, z),
            facing: self.facing,
            rising: self.rising,
            grounded: self.flags & 1 != 0,
            airborne: self.flags & 2 != 0,
            crouched: self.flags & 4 != 0,
            swimming: self.flags & 8 != 0,
            feel: FeelState {
                run: self.run,
                since_ground: self.timers[0],
                buffer: self.timers[1],
                jumps: self.jumps,
                held: self.flags & 16 != 0,
                cut: self.flags & 32 != 0,
                sprint: self.timers[3],
            },
            climb: ClimbState {
                hold: (self.flags & 64 != 0).then_some(Hold {
                    wall: [self.hold[0], self.hold[1]],
                    kind: HoldKind::from_index(self.kind),
                    top: self.hold[2],
                    on: self.hold[3],
                }),
                regrab: self.timers[2],
                kick: self.kick,
                slide: (self.flags & 128 != 0).then_some(self.slide),
                run_slide: self.run_slide,
                vault: self.vault.map(axcenity_character::vault::Vault::from_array),
                landing: self
                    .landing
                    .map(axcenity_character::landing::Recovery::from_array),
            },
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = vec![MOVED_TAG];
        bytes.extend(postcard::to_allocvec(self).unwrap_or_default());
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Moved> {
        let (&tag, rest) = bytes.split_first()?;
        if tag != MOVED_TAG {
            return None;
        }
        postcard::from_bytes(rest).ok()
    }
}

/// How prediction went on a device, since it joined.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PredictionStats {
    /// Moves taken, and answers that differed from the prediction.
    pub moves: u64,
    pub corrections: u64,
    /// Moves taken again after corrections.
    pub replayed: u64,
    /// The time those took, in seconds, and the longest one frame's did.
    pub replay_seconds: f64,
    pub longest_replay: f64,
    /// The largest correction, and how far all of them went (units), so
    /// a mean is `total / corrections`.
    pub largest: f32,
    pub total: f64,
    /// Corrections that snapped rather than eased.
    pub snaps: u64,
    /// Moves dropped unanswered because too many waited (a server that
    /// answers nothing: an older one, or a lost link).
    pub dropped: u64,
}

/// A device's side: its moves, what it predicted after each, and how far
/// its character is shown from where it predicts it.
#[derive(Default)]
pub struct Predictor {
    /// The controller the moves are for (a respawn starts again).
    controller: Option<InstanceId>,
    next: u32,
    /// Moves the server hasn't answered, each with the state predicted
    /// after it (without the eased offset).
    history: VecDeque<(Move, CharacterState)>,
    /// The newest answer not yet compared.
    answer: Option<Moved>,
    /// Where the character is shown, less where it's predicted.
    offset: Vector3,
    since_sent: f64,
    stats: PredictionStats,
}

impl Predictor {
    pub fn stats(&self) -> PredictionStats {
        self.stats
    }

    /// Starts the counts again (a measurement's warm-up).
    #[cfg(test)]
    pub fn reset_stats(&mut self) {
        self.stats = PredictionStats::default();
    }

    /// The server's answer arrived (the newest one counts).
    pub fn heard(&mut self, moved: Moved) {
        if self
            .answer
            .is_none_or(|known| seq_before(known.seq, moved.seq))
        {
            self.answer = Some(moved);
        }
    }

    /// After the device's step: the move it took, for controller `id`.
    pub fn record(
        &mut self,
        world: &World,
        controllers: &Controllers,
        id: InstanceId,
        drive: Drive,
    ) {
        if self.controller != Some(id) {
            // A new character: nothing before it applies.
            self.controller = Some(id);
            self.history.clear();
            self.offset = Vector3::default();
        }
        let Some(mut state) = controllers.state(world, id) else {
            return;
        };
        state.feet = sub(state.feet, self.offset);
        self.next = self.next.wrapping_add(1);
        self.history.push_back((Move::of(self.next, &drive), state));
        self.stats.moves += 1;
        // A server that answers nothing (an older one, or a lost link)
        // leaves the history to grow; only the newest matter.
        while self.history.len() > MOST_WAITING {
            self.history.pop_front();
            self.stats.dropped += 1;
        }
    }

    /// The packet of moves to send this frame, if one is due.
    pub fn packet(&mut self, seconds: f64) -> Option<Vec<u8>> {
        self.since_sent += seconds;
        if self.since_sent < SEND_EVERY || self.history.is_empty() {
            return None;
        }
        self.since_sent = 0.0;
        let skip = self.history.len().saturating_sub(MOST_SENT);
        let moves: Vec<Move> = self.history.iter().skip(skip).map(|(m, _)| *m).collect();
        Some(moves_to_bytes(&moves))
    }

    /// Before the frame's step: compares the server's newest answer with
    /// the prediction for that move, and when they differ puts the
    /// character where the server had it and takes the moves since again;
    /// then eases the shown character toward the predicted one.
    pub fn reconcile(
        &mut self,
        world: &mut World,
        assets: &Assets,
        controllers: &mut Controllers,
        seconds: f32,
    ) {
        let Some(id) = self.controller else {
            return;
        };
        if let Some(answer) = self.answer.take() {
            self.compare(world, assets, controllers, id, answer);
        }
        self.ease(world, controllers, id, seconds);
    }

    fn compare(
        &mut self,
        world: &mut World,
        assets: &Assets,
        controllers: &mut Controllers,
        id: InstanceId,
        answer: Moved,
    ) {
        while self
            .history
            .front()
            .is_some_and(|(m, _)| seq_before(m.seq, answer.seq))
        {
            // Taken in the same server frame as the answered one.
            self.history.pop_front();
        }
        if self.history.front().map(|(m, _)| m.seq) != Some(answer.seq) {
            return;
        }
        let Some((_, predicted)) = self.history.pop_front() else {
            return;
        };
        let server = answer.state();
        if predicted.matches(&server) {
            return;
        }
        let Some(shown) = controllers.state(world, id) else {
            return;
        };
        let started = Instant::now();
        controllers.set_state(world, assets, id, &server);
        for (m, state) in self.history.iter_mut() {
            controllers.drive_again(world, assets, id, m.drive());
            if let Some(now) = controllers.state(world, id) {
                *state = now;
            }
        }
        let took = started.elapsed().as_secs_f64();
        self.stats.replayed += self.history.len() as u64;
        self.stats.replay_seconds += took;
        self.stats.longest_replay = self.stats.longest_replay.max(took);
        let Some(now) = controllers.state(world, id) else {
            return;
        };
        // How far the prediction moved, and where that leaves the shown
        // character from the new prediction.
        let jump = length(sub(now.feet, sub(shown.feet, self.offset)));
        self.stats.corrections += 1;
        self.stats.total += f64::from(jump);
        self.stats.largest = self.stats.largest.max(jump);
        let offset = sub(shown.feet, now.feet);
        if length(offset) > SNAP {
            self.offset = Vector3::default();
            self.stats.snaps += 1;
        } else {
            self.offset = offset;
            controllers.nudge(world, id, offset);
        }
    }

    fn ease(
        &mut self,
        world: &mut World,
        controllers: &mut Controllers,
        id: InstanceId,
        seconds: f32,
    ) {
        if self.offset == Vector3::default() {
            return;
        }
        let keep = 0.5f32.powf(seconds.max(0.0) / EASE_HALF_LIFE);
        let mut next = scale(self.offset, keep);
        if length(next) < 0.001 {
            next = Vector3::default();
        }
        controllers.nudge(world, id, sub(next, self.offset));
        self.offset = next;
    }
}

#[cfg(test)]
impl Predictor {
    /// Numbers the next move after `seq` (a device that has played long
    /// enough to count round, or a modified one that starts anywhere).
    pub fn number_moves_from(&mut self, seq: u32) {
        self.next = seq;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn numbered(seq: u32) -> Move {
        Move {
            seq,
            seconds: 0.01,
            yaw: 0.0,
            keys: 0,
            stick: None,
        }
    }

    fn waiting(driven: &Driven) -> Vec<u32> {
        driven.waiting.values().map(|m| m.seq).collect()
    }

    #[test]
    fn moves_counting_round_past_u32_max_wait_in_the_order_they_were_made() {
        let mut driven = Driven::default();
        let around = [u32::MAX - 1, u32::MAX, 0, 1];
        driven.receive(vec![
            numbered(1),
            numbered(u32::MAX),
            numbered(0),
            numbered(u32::MAX - 1),
        ]);
        assert_eq!(waiting(&driven), around);
        // Taken up to MAX: the ones before it are old, the rest still come.
        driven.waiting.pop_first();
        driven.last = driven.waiting.pop_first().map(|(at, _)| at);
        driven.receive(vec![numbered(u32::MAX - 1), numbered(2)]);
        assert_eq!(waiting(&driven), [0, 1, 2]);
    }

    #[test]
    fn a_devices_nan_or_huge_yaw_and_stick_drive_nothing_odd() {
        let mut odd = numbered(1);
        odd.yaw = f32::NAN;
        odd.stick = Some([f32::INFINITY, 0.5]);
        let drive = odd.drive();
        assert_eq!(drive.yaw, 0.0);
        assert_eq!(drive.input.stick, [0.0, 0.0]);
        odd.yaw = 1.0e9;
        odd.stick = Some([40.0, -40.0]);
        let drive = odd.drive();
        assert!((0.0..std::f32::consts::TAU).contains(&drive.yaw));
        assert_eq!(drive.input.stick, [1.0, -1.0]);
    }
}

/// `a` comes before `b`, counting round when the numbers wrap.
fn seq_before(a: u32, b: u32) -> bool {
    a != b && b.wrapping_sub(a) < u32::MAX / 2
}

fn sub(a: Vector3, b: Vector3) -> Vector3 {
    Vector3::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn scale(a: Vector3, by: f32) -> Vector3 {
    Vector3::new(a.x * by, a.y * by, a.z * by)
}

fn length(a: Vector3) -> f32 {
    (a.x * a.x + a.y * a.y + a.z * a.z).sqrt()
}

/// The server's side for one player: their moves waiting, the last one
/// taken, and how much time they have to spend.
///
/// Moves are numbered with a `u32` that wraps round, so the server counts
/// on past `u32::MAX` (BUG-005): `waiting` and `last` are by where a move
/// comes, a `u64` whose low 32 bits are its number.
#[derive(Default)]
pub(crate) struct Driven {
    waiting: BTreeMap<u64, Move>,
    /// The last move taken, or the one before the first.
    last: Option<u64>,
    allowance: Option<f64>,
    /// The answer to send this frame.
    answer: Option<Moved>,
}

impl Driven {
    /// Moves that arrived; old ones (taken already) are dropped.
    pub fn receive(&mut self, moves: Vec<Move>) {
        if self.last.is_none() {
            let first = moves
                .iter()
                .map(|m| m.seq)
                .reduce(|a, b| if seq_before(b, a) { b } else { a });
            // Counted from 2^32, so the one before move 0 is still a
            // number.
            self.last = first.map(|first| (1 << 32) + u64::from(first) - 1);
        }
        let Some(last) = self.last else {
            return;
        };
        for m in moves {
            if !seq_before(last as u32, m.seq) {
                continue;
            }
            let at = last + u64::from(m.seq.wrapping_sub(last as u32));
            self.waiting.insert(at, m);
        }
        while self.waiting.len() > MOST_WAITING {
            self.waiting.pop_first();
        }
    }

    /// The server's frame of `seconds`: takes the waiting moves in order
    /// with controller `id`, as far as the player's time allows.
    pub fn step(
        &mut self,
        world: &mut World,
        assets: &Assets,
        controllers: &mut Controllers,
        id: InstanceId,
        seconds: f64,
    ) {
        let allowance = self
            .allowance
            .map_or(AHEAD, |allowance| (allowance + seconds.max(0.0)).min(AHEAD));
        let mut allowance = allowance;
        let mut taken = 0;
        while taken < MOST_PER_FRAME {
            let Some((&at, m)) = self.waiting.first_key_value() else {
                break;
            };
            let drive = m.drive();
            let cost = f64::from(drive.seconds).max(SHORTEST);
            if cost > allowance {
                break;
            }
            allowance -= cost;
            self.waiting.pop_first();
            controllers.drive(world, assets, id, drive);
            self.last = Some(at);
            taken += 1;
        }
        self.allowance = Some(allowance);
        if taken > 0
            && let (Some(at), Some(state)) = (self.last, controllers.state(world, id))
        {
            self.answer = Some(Moved::of(at as u32, &state));
        }
    }

    pub fn take_answer(&mut self) -> Option<Moved> {
        self.answer.take()
    }
}
