//! What a blow looks, sounds and feels like (hand combat C4, Paul's
//! 2026-12-25 ask for fights as fluid as the movement, kept realistic:
//! a real hit shows no sparks). For each blow the combat step lands
//! ([`crate::combat_system`]):
//!
//! - **A dull thud** where it landed, by weight ([`HitSet`]: a jab's soft
//!   knock to a hook's heavy one; a blow on a raised guard is duller and
//!   quieter), each take a little different in pitch and loudness, and a
//!   knocked-down body thuds as it meets the ground. CC0 takes built into
//!   the program; a game replaces a set with Sounds in a `Hits` Folder in
//!   SoundService.
//! - **A wince**: the face of the one struck takes the built-in `Pain`
//!   expression for a moment, stronger and longer the harder the blow,
//!   over whatever it showed, then lets go; the attacker's face sets
//!   (`Determined`, lightly) while it throws a blow.
//! - **The camera**: in first person, the body camera of the one struck
//!   snaps with the blow, and the attacker's gives a little as its blow
//!   lands ([`Controllers::jolt`], under the controller's `BodyCamera` and
//!   the player's Camera motion like the rest of its motion).
//!
//! The head and body giving way are the reactions' own: the ragdoll's
//! flinch at the bone struck, then the reaction clip and the stagger.

use std::collections::BTreeMap;

use axcenity_character::Controllers;
use axcenity_core::face::ExpressionPlay;
use axcenity_core::sound::SoundAction;
use axcenity_core::sound::hits::{DISTANCES_METRES, HitSet};
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use glam::Vec3;

use crate::combat::Weight;
use crate::combat_net::Order;

/// The expression a face takes when struck, and while throwing a blow.
const WINCE: &str = "Pain";
const EFFORT: &str = "Determined";
/// How it comes in and goes out (seconds), and the effort's strength.
const WINCE_IN: f64 = 0.05;
const WINCE_OUT: f64 = 0.45;
const EFFORT_IN: f64 = 0.12;
const EFFORT_OUT: f64 = 0.35;
const EFFORT_INTENSITY: f64 = 0.45;
/// Over a script's expressions of priority 0, under ones a game raises.
const PRIORITY: i32 = 5;

/// Seconds a knocked-down body is watched for meeting the ground.
pub(crate) const FALL_WATCH: f32 = 2.5;

/// What the blows of one step asked for, played once the step is done.
#[derive(Default)]
pub(crate) struct Feel {
    /// One-shot sounds for the host to play.
    sounds: Vec<SoundAction>,
    /// Faces wincing, and seconds before each lets go.
    winces: BTreeMap<InstanceId, f32>,
    /// Faces set in effort, while their fighter attacks.
    efforts: BTreeMap<InstanceId, bool>,
    /// Knocked-down characters not yet back on the ground: their
    /// controller, whether it has left the ground, and seconds left.
    falling: BTreeMap<InstanceId, (InstanceId, bool, f32)>,
    /// Knocked-down characters whose own device (which moves them) said
    /// they met the ground (`combat_system::LANDED_REQUEST`).
    landed_elsewhere: Vec<InstanceId>,
    /// For the takes' pick, pitch and loudness.
    seed: u32,
    /// The jolts given, for the devices that move those characters.
    pub(crate) orders: Vec<(InstanceId, Order)>,
}

impl Feel {
    /// A blow of `weight` landed at `point` on `target` (a character
    /// Model and its controller), pushing it along `travel`, from the
    /// character `attacker_controller` drives.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn hit(
        &mut self,
        world: &mut World,
        controllers: &mut Controllers,
        attacker_controller: Option<InstanceId>,
        (target, target_controller): (InstanceId, Option<InstanceId>),
        point: Vec3,
        travel: Vec3,
        weight: Weight,
    ) {
        let (set, volume) = match weight {
            Weight::Light => (HitSet::Light, 0.6),
            Weight::Medium => (HitSet::Body, 0.8),
            Weight::Heavy => (HitSet::Heavy, 0.95),
            Weight::Knockdown => (HitSet::Heavy, 1.0),
        };
        self.thud(world, set, point, volume, 1.0);
        let (intensity, hold) = match weight {
            Weight::Light => (0.45, 0.35),
            Weight::Medium => (0.7, 0.6),
            Weight::Heavy => (0.9, 0.9),
            Weight::Knockdown => (1.0, 1.4),
        };
        self.wince(world, target, intensity, hold);
        let felt = match weight {
            Weight::Light => 0.3,
            Weight::Medium => 0.55,
            Weight::Heavy => 0.85,
            Weight::Knockdown => 1.0,
        };
        let push = to_vector3(travel);
        if let Some(controller) = target_controller {
            Order::Jolt(push, felt).give(controllers, controller, &mut self.orders);
        }
        if let Some(controller) = attacker_controller {
            Order::Jolt(push, 0.1 + 0.1 * felt).give(controllers, controller, &mut self.orders);
        }
        if weight == Weight::Knockdown
            && let Some(controller) = target_controller
        {
            self.falling.insert(target, (controller, false, FALL_WATCH));
        }
    }

    /// A blow taken on a raised guard (`broke`: a heavy one broke it).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn blocked(
        &mut self,
        world: &mut World,
        controllers: &mut Controllers,
        target: (InstanceId, Option<InstanceId>),
        point: Vec3,
        travel: Vec3,
        broke: bool,
    ) {
        if broke {
            self.thud(world, HitSet::Body, point, 0.75, 1.0);
            self.wince(world, target.0, 0.5, 0.5);
        } else {
            // Forearms meeting: duller and quieter than a blow on the body.
            self.thud(world, HitSet::Light, point, 0.4, 0.85);
        }
        if let Some(controller) = target.1 {
            Order::Jolt(to_vector3(travel), if broke { 0.5 } else { 0.2 }).give(
                controllers,
                controller,
                &mut self.orders,
            );
        }
    }

    /// A blow turned aside at the last moment: the attacker reels.
    pub(crate) fn parried(
        &mut self,
        world: &mut World,
        controllers: &mut Controllers,
        attacker: (InstanceId, Option<InstanceId>),
        point: Vec3,
        travel: Vec3,
    ) {
        self.thud(world, HitSet::Body, point, 0.55, 1.1);
        if let Some(controller) = attacker.1 {
            Order::Jolt(to_vector3(-travel), 0.4).give(controllers, controller, &mut self.orders);
        }
    }

    /// Whether `holder` is throwing a blow: its face sets while it does.
    pub(crate) fn effort(&mut self, world: &mut World, holder: InstanceId, attacking: bool) {
        let Some(face) = face_of(world, holder) else {
            return;
        };
        if self.efforts.get(&face).copied().unwrap_or(false) == attacking {
            return;
        }
        self.efforts.insert(face, attacking);
        if attacking {
            set_expression(world, face, EFFORT, EFFORT_INTENSITY, EFFORT_IN);
        } else {
            clear_expression(world, face, EFFORT, EFFORT_OUT);
        }
    }

    /// One step: winces let go once held, and knocked-down bodies thud as
    /// they meet the ground.
    pub(crate) fn step(&mut self, world: &mut World, controllers: &Controllers, seconds: f32) {
        let mut done = Vec::new();
        for (&face, left) in &mut self.winces {
            *left -= seconds;
            if *left <= 0.0 {
                done.push(face);
            }
        }
        for face in done {
            self.winces.remove(&face);
            clear_expression(world, face, WINCE, WINCE_OUT);
        }
        let mut landed = Vec::new();
        let told = std::mem::take(&mut self.landed_elsewhere);
        for (&holder, (controller, airborne, left)) in &mut self.falling {
            *left -= seconds;
            if told.contains(&holder) {
                *airborne = true;
                landed.push(holder);
                continue;
            }
            let grounded = controllers
                .movement(*controller)
                .is_none_or(|frame| frame.grounded);
            if !grounded {
                *airborne = true;
            } else if *airborne {
                landed.push(holder);
                continue;
            }
            if *left <= 0.0 {
                landed.push(holder);
            }
        }
        for holder in landed {
            let Some((_, airborne, _)) = self.falling.remove(&holder) else {
                continue;
            };
            if airborne && let Some(at) = feet_of(world, holder) {
                self.thud(world, HitSet::Fall, at, 0.9, 1.0);
            }
        }
        self.efforts.retain(|&face, _| world.contains(face));
    }

    /// The device that moves `holder` says it met the ground: if it was
    /// knocked down and is still watched, it thuds at the next step.
    pub(crate) fn landed_elsewhere(&mut self, holder: InstanceId) {
        if self.falling.contains_key(&holder) {
            self.landed_elsewhere.push(holder);
        }
    }

    /// The sounds the blows since the last call asked for.
    pub(crate) fn take_sounds(&mut self) -> Vec<SoundAction> {
        std::mem::take(&mut self.sounds)
    }

    fn wince(&mut self, world: &mut World, holder: InstanceId, intensity: f64, hold: f32) {
        let Some(face) = face_of(world, holder) else {
            return;
        };
        set_expression(world, face, WINCE, intensity, WINCE_IN);
        let left = self.winces.entry(face).or_insert(0.0);
        *left = left.max(hold);
    }

    /// A take of `set` (the game's own, or the built-in ones) at `at`.
    fn thud(&mut self, world: &World, set: HitSet, at: Vec3, volume: f64, speed: f64) {
        let (takes, group) = custom_takes(world, set).unwrap_or_else(|| (set.built_in(), None));
        if takes.is_empty() {
            return;
        }
        let pick = (self.random() * takes.len() as f32) as usize;
        let take = takes[pick.min(takes.len() - 1)].clone();
        // ±4% pitch and ±1.5 dB: no two blows sound quite the same.
        let speed = speed * f64::from(1.0 + 0.04 * (2.0 * self.random() - 1.0));
        let gain = 10f64.powf(f64::from(1.5 * (2.0 * self.random() - 1.0)) / 20.0);
        let upm = axcenity_core::units::UNITS_PER_METRE as f32;
        self.sounds.push(SoundAction::PlayAt {
            sound_id: take,
            position: to_vector3(at),
            volume: volume * gain,
            speed,
            min_distance: DISTANCES_METRES.0 * upm,
            max_distance: DISTANCES_METRES.1 * upm,
            group,
            walls: 0.0,
            struck: None,
            reverb: None,
        });
    }

    /// 0 to 1, a different one each call.
    fn random(&mut self) -> f32 {
        // xorshift32
        let mut x = self.seed.wrapping_add(0x9E37_79B9);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.seed = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }
}

fn to_vector3(v: Vec3) -> Vector3 {
    Vector3::new(v.x, v.y, v.z)
}

/// The FaceControls in a character Model, if it has one.
fn face_of(world: &World, holder: InstanceId) -> Option<InstanceId> {
    world
        .all_below(holder, |class| class == ClassName::FaceControls)
        .into_iter()
        .next()
}

/// Where a character's feet are: its root part's bottom.
fn feet_of(world: &World, holder: InstanceId) -> Option<Vec3> {
    let model = world.get(holder)?;
    let root = model
        .property("PrimaryPart")
        .and_then(Value::as_instance)
        .or_else(|| world.find_first_child(holder, "HumanoidRootPart"))?;
    let part = world.get(root)?;
    let position = part.property("Position").and_then(Value::as_vector3)?;
    let size = part.property("Size").and_then(Value::as_vector3)?;
    Some(Vec3::new(position.x, position.y - size.y * 0.5, position.z))
}

/// The game's own takes for `set`: Sounds named after it in a Folder
/// named `Hits` in SoundService, and the SoundGroup the first is in.
fn custom_takes(world: &World, set: HitSet) -> Option<(Vec<String>, Option<InstanceId>)> {
    let folder = world.find_first_child(world.sound_service(), "Hits")?;
    if world.get(folder)?.class() != ClassName::Folder {
        return None;
    }
    let mut takes = Vec::new();
    let mut group = None;
    for &child in world.get(folder)?.children() {
        let Some(sound) = world.get(child).filter(|i| i.class() == ClassName::Sound) else {
            continue;
        };
        if HitSet::from_name(sound.name()) != Some(set) {
            continue;
        }
        if let Some(id) = sound
            .property("SoundId")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
        {
            takes.push(id.to_owned());
            group = group.or_else(|| axcenity_core::sound::sound_group(world, sound));
        }
    }
    (!takes.is_empty()).then_some((takes, group))
}

fn set_expression(world: &mut World, face: InstanceId, name: &str, intensity: f64, seconds: f64) {
    let Some(state) = world.face_mut(face) else {
        return;
    };
    let order = state.next_order;
    state.next_order += 1;
    match state
        .expressions
        .iter_mut()
        .find(|play| play.name.eq_ignore_ascii_case(name))
    {
        Some(play) => {
            play.target_intensity = play.target_intensity.max(intensity);
            play.target_presence = 1.0;
            play.transition = Some(seconds);
            play.order = order;
        }
        None => state.expressions.push(ExpressionPlay {
            name: name.to_owned(),
            intensity,
            target_intensity: intensity,
            presence: 0.0,
            target_presence: 1.0,
            transition: Some(seconds),
            weight: 1.0,
            priority: PRIORITY,
            asymmetry: 0.0,
            order,
        }),
    }
}

fn clear_expression(world: &mut World, face: InstanceId, name: &str, seconds: f64) {
    let Some(state) = world.face_mut(face) else {
        return;
    };
    for play in &mut state.expressions {
        if play.name.eq_ignore_ascii_case(name) {
            play.target_presence = 0.0;
            play.transition = Some(seconds);
        }
    }
}
