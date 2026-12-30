//! The computer's fighting: a Fighter whose `ControlledBy` is "Computer"
//! fights with no script, as the combat sample's `Opponent.server.lua`
//! does. It walks up to the nearest opponent, circles just out of a jab's
//! reach (now one way, now the other, now holding), a little in and a
//! little out, steps in to throw a jab, a combo or a heavy blow when its
//! pause runs out (its Fighter steps it back out after, `Run::rest`; the
//! pause counts only once its attack is over, so it moves its feet between
//! exchanges), and sometimes raises its guard as the other swings,
//! stepping back behind it. One that knocks its opponent down steps back
//! with its guard up and waits until they are standing, and a moment
//! more, rather than punching the air above them.
//! Its `Skill`, from 0 (easy) to 1 (hard), sets how long it waits between
//! attacks, how fast it closes in and how often it combos, throws a heavy
//! blow and guards.
//!
//! It runs where the Fighters are moved on: the server, or a game on one
//! device. It moves its character through the controller's
//! `MoveDirection` and fights through the same asks a script's
//! `Fighter:Attack()`, `HeavyAttack()` and `Block()` make.

use std::collections::BTreeMap;

use axcenity_core::{InstanceId, Value, Vector3, World};
use glam::Vec3;

use super::{Ask, Character, Control, control, number};

/// Units apart it keeps from a default-sized opponent (the default
/// character is 5 tall): just out of a jab's reach.
const REACH: f32 = 3.4;
/// Nearer than this, it steps back out.
const CLOSE: f32 = 2.8;
/// The height distances are given for.
const DEFAULT_HEIGHT: f32 = 5.0;
/// How fast it circles, times its walk speed.
const CIRCLE_SCALE: f32 = 0.4;
/// Seconds before it circles the other way, at random in this range.
const CIRCLE_TURN: (f32, f32) = (0.8, 2.2);
/// Seconds it holds a guard raised against a swing.
const GUARD_FOR: f32 = 0.6;
/// Seconds after a jab that the next presses of a combo come.
const COMBO_AT: (f32, f32) = (0.3, 0.65);
/// Seconds before its first attack once it's in reach.
const FIRST_PAUSE: f32 = 1.5;
/// Units (for a default-sized pair) it stands back from an opponent on
/// the floor, guard up: a long step and a half out of reach.
const WAIT_AT: f32 = 5.5;
/// Seconds it still waits, guard up, once a downed opponent is standing.
const WAIT_AFTER: f32 = 0.8;
/// Seconds after that before it attacks, at the least.
const AFTER_WAIT_PAUSE: f32 = 0.6;
/// Units in (less) and out (more) of `REACH` it moves between as it
/// circles, a new distance every so often (`RANGE_FOR` seconds).
const RANGE: (f32, f32) = (-0.35, 0.5);
const RANGE_FOR: (f32, f32) = (0.6, 1.4);
/// How often, as it changes the way it circles, it holds still instead.
const HOLD_CHANCE: f32 = 0.25;
/// How fast it backs off behind a raised guard, times its walk speed.
const GUARD_BACK: f32 = 0.35;

/// What its `Skill` makes of it, from easy (0) to hard (1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Style {
    /// Seconds between its attacks, at random in this range.
    pub pause: (f32, f32),
    /// How fast it closes in, times its walk speed.
    pub walk: f32,
    /// How often a jab goes on into the cross (and on into the hook).
    pub combo: f32,
    /// How often it throws a heavy blow instead.
    pub heavy: f32,
    /// How often it raises its guard when the other swings.
    pub block: f32,
}

impl Style {
    /// Halfway (0.5) is the combat sample's own opponent.
    pub fn of(skill: f32) -> Style {
        let s = if skill.is_finite() {
            skill.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let lerp = |easy: f32, hard: f32| easy + (hard - easy) * s;
        Style {
            pause: (lerp(1.5, 0.45), lerp(2.6, 1.1)),
            walk: lerp(0.45, 0.8),
            combo: lerp(0.15, 0.8),
            heavy: lerp(0.08, 0.3),
            block: lerp(0.05, 0.65),
        }
    }
}

/// One computer fighter's mind.
struct Mind {
    /// Seconds until its next attack.
    cooldown: f32,
    /// Seconds its guard stays up.
    guard_for: f32,
    /// Which way it circles (1 or -1, 0 holding), and for how many more
    /// seconds; the way it went last.
    circle: f32,
    circle_for: f32,
    went: f32,
    /// The distance it keeps (units past `REACH`, for a default-sized
    /// pair), and for how many more seconds.
    range: f32,
    range_for: f32,
    /// Seconds it still waits, guard up, for a downed opponent; it is
    /// waiting while this is above zero or they are down.
    waiting: f32,
    /// Whether the one it fights was swinging last step.
    saw_swing: bool,
    /// Presses still to come in a combo: seconds until each.
    combo: Vec<f32>,
    /// Its own dice (the same each run for the same Fighter).
    seed: u32,
    /// The controller it moves, to stop when it stops being the computer's.
    controller: Option<InstanceId>,
}

impl Mind {
    fn new(fighter: InstanceId) -> Mind {
        let bits = fighter.to_bits();
        let mut mind = Mind {
            cooldown: FIRST_PAUSE,
            guard_for: 0.0,
            circle: 1.0,
            circle_for: 0.0,
            went: 1.0,
            range: 0.0,
            range_for: 0.0,
            waiting: 0.0,
            saw_swing: false,
            combo: Vec::new(),
            seed: ((bits ^ (bits >> 32)) as u32) | 1,
            controller: None,
        };
        // Two set going at once don't swing in step.
        mind.cooldown *= 0.6 + 0.8 * mind.roll();
        mind
    }

    /// A number from 0 to 1 (xorshift).
    fn roll(&mut self) -> f32 {
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    fn between(&mut self, (low, high): (f32, f32)) -> f32 {
        low + self.roll() * (high - low)
    }
}

/// Every computer fighter's mind, by Fighter.
#[derive(Default)]
pub(super) struct Computers {
    minds: BTreeMap<InstanceId, Mind>,
}

impl Computers {
    /// One step for every computer Fighter in `all` (Fighter, character):
    /// moves their characters and returns what they ask of their Fighters.
    /// `down` are the Fighters knocked down, on the floor or getting up.
    pub fn step(
        &mut self,
        world: &mut World,
        all: &[(InstanceId, InstanceId)],
        down: &[InstanceId],
        seconds: f32,
    ) -> Vec<(InstanceId, Ask)> {
        let computers: Vec<(InstanceId, InstanceId)> = all
            .iter()
            .copied()
            .filter(|&(fighter, _)| control(world, fighter) == Control::Computer)
            .collect();
        // One that stopped being the computer's stops walking.
        let gone: Vec<InstanceId> = self
            .minds
            .keys()
            .copied()
            .filter(|id| !computers.iter().any(|(fighter, _)| fighter == id))
            .collect();
        for id in gone {
            if let Some(controller) = self.minds.remove(&id).and_then(|mind| mind.controller) {
                walk(world, controller, Vec3::ZERO);
            }
        }
        let mut asks = Vec::new();
        for (fighter, holder) in computers {
            let mind = self
                .minds
                .entry(fighter)
                .or_insert_with(|| Mind::new(fighter));
            think(world, all, down, fighter, holder, mind, seconds, &mut asks);
        }
        asks
    }
}

/// Sets a controller's `MoveDirection`, only when it changes.
fn walk(world: &mut World, controller: InstanceId, direction: Vec3) {
    let value = Value::Vector3(Vector3::new(direction.x, 0.0, direction.z));
    if world
        .get(controller)
        .and_then(|c| c.property("MoveDirection"))
        != Some(&value)
    {
        let _ = world.set_property(controller, "MoveDirection", value);
    }
}

fn state(world: &World, fighter: InstanceId) -> String {
    world
        .get(fighter)
        .and_then(|f| f.property("State"))
        .and_then(Value::as_str)
        .unwrap_or("Ready")
        .to_owned()
}

/// How tall a character stands: its skinned body's height, else its root
/// part's.
fn height(world: &World, me: &Character) -> f32 {
    me.body
        .or(Some(me.root))
        .and_then(|part| world.get(part)?.property("Size")?.as_vector3())
        .map_or(DEFAULT_HEIGHT, |size| size.y)
        .clamp(1.0, 20.0)
}

/// The one a computer fighter fights: the nearest standing character with
/// a Fighter that isn't the computer's (a player), else the nearest other
/// fighter, so two computer fighters on their own fight each other.
fn opponent(
    world: &World,
    all: &[(InstanceId, InstanceId)],
    me: &Character,
) -> Option<(InstanceId, Character)> {
    let mut best: Option<(bool, f32, InstanceId, Character)> = None;
    for &(fighter, holder) in all {
        if holder == me.holder {
            continue;
        }
        let Some(them) = Character::of(world, holder).filter(|c| c.alive(world)) else {
            continue;
        };
        let computer = control(world, fighter) == Control::Computer;
        let distance = (them.position - me.position).length();
        let better = best
            .as_ref()
            .is_none_or(|(was, d, ..)| (computer, distance) < (*was, *d));
        if better {
            best = Some((computer, distance, fighter, them));
        }
    }
    best.map(|(_, _, fighter, them)| (fighter, them))
}

/// One computer fighter's step: its walk and its asks.
#[allow(clippy::too_many_arguments)]
fn think(
    world: &mut World,
    all: &[(InstanceId, InstanceId)],
    down: &[InstanceId],
    fighter: InstanceId,
    holder: InstanceId,
    mind: &mut Mind,
    seconds: f32,
    asks: &mut Vec<(InstanceId, Ask)>,
) {
    let Some(me) = Character::of(world, holder) else {
        return;
    };
    let Some(controller) = me.controller else {
        return;
    };
    mind.controller = Some(controller);
    let enabled = world
        .get(fighter)
        .and_then(|f| f.property("Enabled"))
        .and_then(Value::as_bool)
        != Some(false);
    let target = opponent(world, all, &me);
    let (Some((theirs, them)), true, true) = (target, enabled, me.alive(world)) else {
        walk(world, controller, Vec3::ZERO);
        mind.combo.clear();
        return;
    };
    let style = Style::of(number(world, fighter, "Skill", 0.5) as f32);
    let scale = (height(world, &me) + height(world, &them)) * 0.5 / DEFAULT_HEIGHT;
    let (reach, close) = (REACH * scale, CLOSE * scale);
    let offset = Vec3::new(
        them.position.x - me.position.x,
        0.0,
        them.position.z - me.position.z,
    );
    let distance = offset.length();
    let toward = offset.normalize_or(me.facing);
    mind.guard_for -= seconds;
    let mine = state(world, fighter);
    // Its pause between attacks runs only once its own attack is over, so
    // after an exchange it moves its feet before the next (it still runs
    // while it's struck or guards, so it can answer back).
    if mine != "Attacking" {
        mind.cooldown -= seconds;
    }
    // A combo's next presses, while its attack plays.
    if !mind.combo.is_empty() {
        let mut pressed = false;
        mind.combo.retain_mut(|left| {
            *left -= seconds;
            let due = *left <= 0.0 && !pressed;
            pressed |= due;
            !due
        });
        if pressed {
            asks.push((fighter, Ask::Attack(None)));
        }
        if mine != "Attacking" && mine != "Ready" {
            mind.combo.clear();
        }
    }
    // The other on the floor: it steps back, guard up, and waits until
    // they're standing, and a moment more.
    if down.contains(&theirs) {
        mind.waiting = WAIT_AFTER;
    } else if mind.waiting > 0.0 {
        mind.waiting -= seconds;
        if mind.waiting <= 0.0 {
            mind.cooldown = mind.cooldown.max(AFTER_WAIT_PAUSE);
            if mine == "Blocking" {
                asks.push((fighter, Ask::Block(false)));
            }
            mind.saw_swing = false;
            walk(world, controller, Vec3::ZERO);
            return;
        }
    }
    if mind.waiting > 0.0 {
        mind.combo.clear();
        if mine == "Ready" {
            asks.push((fighter, Ask::Block(true)));
        }
        let wait_at = WAIT_AT * scale;
        let back = ((wait_at - distance) / scale).clamp(-0.4, 1.0);
        let going = if back.abs() < 0.15 {
            Vec3::ZERO
        } else {
            -toward * back
        };
        walk(world, controller, going);
        return;
    }
    // The other's swing: sometimes it guards, once a swing.
    let swinging = state(world, theirs) == "Attacking";
    if swinging
        && !mind.saw_swing
        && distance < reach + 2.0 * scale
        && mine != "Attacking"
        && mind.roll() < style.block
    {
        asks.push((fighter, Ask::Block(true)));
        mind.guard_for = GUARD_FOR;
        mind.combo.clear();
        mind.saw_swing = swinging;
        walk(world, controller, -toward * GUARD_BACK);
        return;
    }
    mind.saw_swing = swinging;
    if mine == "Blocking" {
        // Behind the guard it gives a little ground, up to just out of
        // reach.
        let back = if distance < reach {
            -toward * GUARD_BACK
        } else {
            Vec3::ZERO
        };
        walk(world, controller, back);
        if mind.guard_for <= 0.0 {
            asks.push((fighter, Ask::Block(false)));
        }
        return;
    }
    if mine != "Ready" {
        walk(world, controller, Vec3::ZERO);
        return;
    }
    if distance > reach + scale {
        walk(world, controller, toward * style.walk);
        return;
    }
    // In reach: round them, now one way, now the other, now holding,
    // and a little in and a little out about just out of their reach; it
    // steps in all the way only to punch.
    mind.circle_for -= seconds;
    if mind.circle_for <= 0.0 {
        if mind.circle != 0.0 && mind.roll() < HOLD_CHANCE {
            mind.circle = 0.0;
        } else {
            mind.went = -mind.went;
            mind.circle = mind.went;
        }
        mind.circle_for = mind.between(CIRCLE_TURN);
    }
    mind.range_for -= seconds;
    if mind.range_for <= 0.0 {
        mind.range = mind.between(RANGE);
        mind.range_for = mind.between(RANGE_FOR);
    }
    let round = Vec3::new(-toward.z, 0.0, toward.x) * mind.circle * CIRCLE_SCALE;
    let keep_at = reach + mind.range * scale;
    let keep = if distance < close {
        -toward * 0.5
    } else {
        toward * ((distance - keep_at) * 0.8 / scale).clamp(-0.5, 0.5)
    };
    walk(world, controller, round + keep);
    if mind.cooldown <= 0.0 {
        let roll = mind.roll();
        if roll < style.heavy {
            asks.push((fighter, Ask::Heavy));
        } else {
            asks.push((fighter, Ask::Attack(None)));
            if mind.roll() < style.combo {
                mind.combo.push(COMBO_AT.0);
                if mind.roll() < style.combo {
                    mind.combo.push(COMBO_AT.1);
                }
            }
        }
        mind.cooldown = mind.between(style.pause);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halfway_is_the_samples_opponent_and_hard_attacks_more_often() {
        let middle = Style::of(0.5);
        assert!((middle.combo - 0.475).abs() < 1e-6);
        assert!((middle.block - 0.35).abs() < 1e-6);
        let (easy, hard) = (Style::of(0.0), Style::of(1.0));
        assert!(hard.pause.1 < easy.pause.0, "{easy:?} {hard:?}");
        assert!(hard.block > easy.block && hard.combo > easy.combo && hard.walk > easy.walk);
        assert_eq!(Style::of(f32::NAN), middle);
        assert_eq!(Style::of(7.0), hard);
    }

    #[test]
    fn its_dice_fall_between_zero_and_one() {
        let mut mind = Mind::new(InstanceId::from_bits(12345));
        for _ in 0..1000 {
            let roll = mind.roll();
            assert!((0.0..1.0).contains(&roll), "{roll}");
        }
    }
}
