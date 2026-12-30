//! A **TrafficSignal** makes a traffic signal standing where it is: its
//! heads (12 inch lenses in polycarbonate sections, tunnel visors, black
//! backplates with a retroreflective yellow border) on a tapered
//! galvanized mast arm over the road, on an aluminium pedestal, or hung
//! from a span wire between two wooden poles, with a head on the pole for
//! whoever stops beside it.
//!
//! Its `Position` is its pole's foot; its heads look along -Z (toward the
//! traffic they serve) and a mast arm reaches along +X, out over the road
//! from the right curb. The signal is one MeshPart, `Signal`
//! (`:runtime/signal<N>.glb`), and a MeshPart for each lamp, named for
//! it (`RedLamp`, `GreenArrowLamp`, ...), drawn with one of two models
//! shared by every signal: the lamp lit or dark. [`Signals::run`] turns
//! the lamps on and off each frame from a clock every device shares (the
//! time of day), so its settings for what it shows (`Mode`, `Light`, the
//! times and `Offset`) never make it again.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use axcenity_assets::{Assets, Image, Model, ModelMaterial, Primitive};
use axcenity_core::{Color3, EnumItem, InstanceId, Material, Value, World};
use glam::{Vec2, Vec3};

use crate::signs::faces;
use crate::signs::{INCH, Mesh, aluminium, face_material, galvanized, treated_wood};

pub(crate) mod cabinet;
pub(crate) mod pedestrian;
pub(crate) mod work_zone;
use crate::{
    NEXT_MODEL, Outcome, add_result, orientation_from_rotation, rotation_from_orientation, v3,
    vector3,
};

/// The properties that only say what it shows, so they're left out of
/// what it's made from.
pub(crate) const RUNNING: [&str; 6] = [
    "Mode",
    "Light",
    "GreenTime",
    "YellowTime",
    "RedTime",
    "Offset",
];

/// A lens across, inches.
const LENS: f32 = 12.0;
/// A section of a head: its housing's width and height, inches.
const SECTION_WIDTH: f32 = 14.0;
const SECTION_HEIGHT: f32 = 13.0;
/// How deep a head's housing is, inches.
const HOUSING_DEPTH: f32 = 7.5;
/// How far a backplate reaches past its head, inches.
const BACKPLATE_REACH: f32 = 5.0;
/// Its retroreflective border, inches.
const BORDER: f32 = 2.5;
/// One lane: where the heads over the road stand apart, units (12 feet).
const LANE: f32 = 12.0 * 12.0 * INCH;
/// How far a copy of wood grain reaches up a wooden pole, units.
const WOOD_COPY: f32 = 4.0;

/// What holds the heads up (`Mount`, `Enum.TrafficSignalMount`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mount {
    MastArm,
    Pedestal,
    SpanWire,
}

/// The left turn lane's head (`TurnHead`, `Enum.TrafficSignalTurnHead`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnHead {
    None,
    /// Red, yellow and green arrows: turns go when the arrow is green.
    Arrows,
    /// Four sections: red arrow, yellow arrow, flashing yellow arrow
    /// (turn when clear) and green arrow.
    FlashingYellowArrow,
}

/// What the signal does (`Mode`, `Enum.TrafficSignalMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Cycle,
    FlashingYellow,
    FlashingRed,
    Dark,
    Manual,
}

/// What it shows (`Light`, `Enum.TrafficSignalLight`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Green,
    Yellow,
    Red,
    /// The turn heads' green arrow (a protected turn), the rest red.
    GreenArrow,
    /// The turn heads' yellow arrow, the rest red.
    YellowArrow,
}

impl Light {
    fn named(name: &str) -> Light {
        match name {
            "Yellow" => Light::Yellow,
            "Red" => Light::Red,
            "GreenArrow" => Light::GreenArrow,
            "YellowArrow" => Light::YellowArrow,
            _ => Light::Green,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Light::Green => "Green",
            Light::Yellow => "Yellow",
            Light::Red => "Red",
            Light::GreenArrow => "GreenArrow",
            Light::YellowArrow => "YellowArrow",
        }
    }
}

/// One lamp: what it shows when lit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lamp {
    Red,
    Yellow,
    Green,
    RedArrow,
    YellowArrow,
    /// The flashing yellow arrow's own section (drawn as a yellow arrow).
    FlashingYellowArrow,
    GreenArrow,
}

impl Lamp {
    /// The lamp part's name.
    pub fn part_name(self) -> &'static str {
        match self {
            Lamp::Red => "RedLamp",
            Lamp::Yellow => "YellowLamp",
            Lamp::Green => "GreenLamp",
            Lamp::RedArrow => "RedArrowLamp",
            Lamp::YellowArrow => "YellowArrowLamp",
            Lamp::FlashingYellowArrow => "FlashingYellowArrowLamp",
            Lamp::GreenArrow => "GreenArrowLamp",
        }
    }

    /// The lens it's drawn as: its colour and whether it's an arrow.
    fn lens(self) -> (Colour, bool) {
        match self {
            Lamp::Red => (Colour::Red, false),
            Lamp::Yellow => (Colour::Yellow, false),
            Lamp::Green => (Colour::Green, false),
            Lamp::RedArrow => (Colour::Red, true),
            Lamp::YellowArrow | Lamp::FlashingYellowArrow => (Colour::Yellow, true),
            Lamp::GreenArrow => (Colour::Green, true),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Colour {
    Red,
    Yellow,
    Green,
}

/// What a head is: its lamps, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    /// Red, yellow and green balls.
    Through,
    Turn(TurnHead),
}

impl Head {
    pub fn lamps(self) -> &'static [Lamp] {
        match self {
            Head::Through | Head::Turn(TurnHead::None) => &[Lamp::Red, Lamp::Yellow, Lamp::Green],
            Head::Turn(TurnHead::Arrows) => &[Lamp::RedArrow, Lamp::YellowArrow, Lamp::GreenArrow],
            Head::Turn(TurnHead::FlashingYellowArrow) => &[
                Lamp::RedArrow,
                Lamp::YellowArrow,
                Lamp::FlashingYellowArrow,
                Lamp::GreenArrow,
            ],
        }
    }

    /// The lamp it shows for `state`, and whether it flashes.
    pub fn showing(self, state: State) -> Option<(Lamp, bool)> {
        let turn = match self {
            Head::Through | Head::Turn(TurnHead::None) => None,
            Head::Turn(kind) => Some(kind),
        };
        match (turn, state) {
            (_, State::Dark) => None,
            (None, State::Steady(Light::Green)) => Some((Lamp::Green, false)),
            (None, State::Steady(Light::Yellow)) => Some((Lamp::Yellow, false)),
            (None, State::Steady(_)) => Some((Lamp::Red, false)),
            (None, State::Flashing(Light::Yellow)) => Some((Lamp::Yellow, true)),
            (None, State::Flashing(_)) => Some((Lamp::Red, true)),
            // Turn when it's clear: the flashing yellow arrow, while the
            // through heads are green.
            (Some(TurnHead::FlashingYellowArrow), State::Steady(Light::Green))
            | (Some(TurnHead::FlashingYellowArrow), State::Flashing(Light::Yellow)) => {
                Some((Lamp::FlashingYellowArrow, true))
            }
            (Some(_), State::Steady(Light::Green | Light::GreenArrow)) => {
                Some((Lamp::GreenArrow, false))
            }
            (Some(_), State::Steady(Light::Yellow | Light::YellowArrow)) => {
                Some((Lamp::YellowArrow, false))
            }
            (Some(_), State::Steady(Light::Red)) => Some((Lamp::RedArrow, false)),
            (Some(_), State::Flashing(Light::Yellow)) => Some((Lamp::YellowArrow, true)),
            (Some(_), State::Flashing(_)) => Some((Lamp::RedArrow, true)),
        }
    }
}

/// What every head of a signal is showing at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Steady(Light),
    /// Flashing yellow or red, about once a second.
    Flashing(Light),
    Dark,
}

/// A TrafficSignal's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct SignalSettings {
    pub mount: Mount,
    /// Units the arm reaches, or the span wire runs.
    pub reach: f32,
    pub heads: usize,
    pub turn_head: TurnHead,
    pub pole_head: bool,
    /// Units from the road to the bottom of the heads over it.
    pub clearance: f32,
    pub backplates: bool,
    /// sRGB.
    pub housing: [f32; 3],
    pub preemption: bool,
    pub reflectivity: f32,
    /// The street name sign on a mast arm (none when empty).
    pub street_name: String,
}

/// A TrafficSignal's settings for what it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    pub mode: Mode,
    pub light: Light,
    pub green: f64,
    pub yellow: f64,
    pub red: f64,
    pub offset: f64,
}

fn item(instance: &axcenity_core::Instance, name: &str) -> String {
    match instance.property(name) {
        Some(Value::EnumItem(EnumItem { item, .. })) => item.clone(),
        _ => String::new(),
    }
}

fn number(instance: &axcenity_core::Instance, name: &str, or: f64) -> f64 {
    instance
        .property(name)
        .and_then(Value::as_number)
        .filter(|n| n.is_finite())
        .unwrap_or(or)
}

impl SignalSettings {
    pub fn of(instance: &axcenity_core::Instance) -> SignalSettings {
        let flag = |name: &str, or: bool| match instance.property(name) {
            Some(Value::Bool(on)) => *on,
            _ => or,
        };
        let housing = instance
            .property("HousingColor")
            .and_then(Value::as_color3)
            .unwrap_or(Color3::new(0.06, 0.06, 0.06));
        SignalSettings {
            mount: match item(instance, "Mount").as_str() {
                "Pedestal" => Mount::Pedestal,
                "SpanWire" => Mount::SpanWire,
                _ => Mount::MastArm,
            },
            reach: number(instance, "Reach", 26.0).clamp(4.0, 90.0) as f32,
            heads: number(instance, "Heads", 2.0).round().clamp(0.0, 6.0) as usize,
            turn_head: match item(instance, "TurnHead").as_str() {
                "Arrows" => TurnHead::Arrows,
                "FlashingYellowArrow" => TurnHead::FlashingYellowArrow,
                _ => TurnHead::None,
            },
            pole_head: flag("PoleHead", true),
            clearance: number(instance, "Clearance", 14.4).clamp(4.0, 40.0) as f32,
            backplates: flag("Backplates", true),
            housing: [housing.r, housing.g, housing.b],
            preemption: flag("PreemptionDetector", false),
            reflectivity: number(instance, "Reflectivity", 1.0).clamp(0.0, 1.0) as f32,
            street_name: match instance.property("StreetName") {
                Some(Value::String(name)) => name.trim().to_owned(),
                _ => String::new(),
            },
        }
    }
}

impl Timing {
    pub fn of(instance: &axcenity_core::Instance) -> Timing {
        let seconds = |name: &str, or: f64| number(instance, name, or).clamp(0.0, 3600.0);
        Timing {
            mode: match item(instance, "Mode").as_str() {
                "FlashingYellow" => Mode::FlashingYellow,
                "FlashingRed" => Mode::FlashingRed,
                "Dark" => Mode::Dark,
                "Manual" => Mode::Manual,
                _ => Mode::Cycle,
            },
            light: Light::named(&item(instance, "Light")),
            green: seconds("GreenTime", 25.0),
            yellow: seconds("YellowTime", 4.0),
            red: seconds("RedTime", 31.0),
            offset: number(instance, "Offset", 0.0),
        }
    }

    /// What it shows `now` seconds into the shared clock.
    pub fn state(&self, now: f64) -> State {
        match self.mode {
            Mode::Cycle => {
                let cycle = self.green + self.yellow + self.red;
                if cycle <= 0.0 {
                    return State::Steady(Light::Red);
                }
                let at = (now - self.offset).rem_euclid(cycle);
                State::Steady(if at < self.green {
                    Light::Green
                } else if at < self.green + self.yellow {
                    Light::Yellow
                } else {
                    Light::Red
                })
            }
            Mode::FlashingYellow => State::Flashing(Light::Yellow),
            Mode::FlashingRed => State::Flashing(Light::Red),
            Mode::Dark => State::Dark,
            Mode::Manual => State::Steady(self.light),
        }
    }
}

/// The clock signals keep time by: seconds since 1970, the same on every
/// device whose clock is set, moved by [`shift_clock`] (none unless the
/// editor asked).
pub fn clock() -> f64 {
    let wall = web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .map_or(0.0, |since| since.as_secs_f64());
    wall + f64::from_bits(CLOCK_SHIFT.load(Ordering::Relaxed))
}

/// Seconds [`clock`] is moved by, as an `f64`'s bits (an atomic, so any
/// thread reads the same clock; 0 is 0.0 seconds).
static CLOCK_SHIFT: AtomicU64 = AtomicU64::new(0);

/// Moves the shared clock by `seconds` for this process (0 puts it back).
/// The editor's "Play to watch it run" uses it so a train comes into the
/// first station a few seconds after Play: the trains, boards and
/// announcements all read this one clock, so they still agree.
pub fn shift_clock(seconds: f64) {
    let seconds = if seconds.is_finite() { seconds } else { 0.0 };
    CLOCK_SHIFT.store(seconds.to_bits(), Ordering::Relaxed);
}

/// Whether a flashing lamp is on `now`: half of each second (MUTCD: 50 to
/// 60 flashes a minute, about half the time lit).
pub fn flash_on(now: f64) -> bool {
    now.rem_euclid(1.0) < 0.5
}

/// Where one head is in the signal's model: the middle of its housing's
/// back, its face toward -Z.
#[derive(Clone, Copy, Debug)]
struct HeadAt {
    head: Head,
    back: Vec3,
}

impl HeadAt {
    /// A point `x` inches to the reader's right, `y` up and `out` toward
    /// the reader of its back's middle.
    fn at(&self, x: f32, y: f32, out: f32) -> Vec3 {
        self.back + Vec3::new(-x, y, -out) * INCH
    }

    fn height(&self) -> f32 {
        head_height(self.head)
    }
}

/// A head's housing's height, inches.
fn head_height(head: Head) -> f32 {
    head.lamps().len() as f32 * SECTION_HEIGHT
}

/// The signal's layout: its heads and what holds them, in its model's
/// own space (its foot at the origin).
struct Layout {
    heads: Vec<HeadAt>,
    street_sign: Option<StreetSign>,
}

/// A street name sign hung under a mast arm, between the pole and the
/// heads.
struct StreetSign {
    face: Arc<faces::Face>,
    /// Its face's middle, in the signal's own space (units).
    middle: Vec3,
}

/// Units out along the arm from the pole's middle a street name sign
/// begins (1.5 ft: clear of the pole and the arm's flange).
const STREET_SIGN_FROM: f32 = 1.3;
/// Units between a street name sign and the nearest head's housing.
const STREET_SIGN_GAP: f32 = 1.5;

/// The shortest mast arm that holds a street name sign `wide` units long
/// and a head past it (a shorter one hangs no sign).
fn street_sign_reach(wide: f32) -> f32 {
    STREET_SIGN_FROM + wide + STREET_SIGN_GAP + SECTION_WIDTH * INCH + 1.5
}

/// The shortest mast arm that holds the street name sign saying `name`
/// and a head past it.
pub(crate) fn street_sign_needs(name: &str) -> f32 {
    if name.trim().is_empty() {
        return 0.0;
    }
    street_sign_reach(faces::overhead_street_name(name).size.x * INCH)
}

/// The heads over the road, from the arm's end inward (or round the
/// span's middle), the turn head first.
fn road_heads(settings: &SignalSettings) -> Vec<Head> {
    let mut heads = Vec::new();
    if settings.turn_head != TurnHead::None {
        heads.push(Head::Turn(settings.turn_head));
    }
    heads.extend(std::iter::repeat_n(Head::Through, settings.heads));
    heads
}

/// The mast arm's height above the ground `x` units out along it, and
/// its radius there.
fn arm_at(settings: &SignalSettings, root: f32, x: f32) -> (f32, f32) {
    let s = (x / settings.reach).clamp(0.0, 1.0);
    // It rises a little toward its end (the arm's camber).
    let rise = 0.025 * settings.reach * s * s;
    let radius = (4.5 - 1.75 * s) * INCH;
    (root + rise, radius)
}

/// How high the arm leaves the pole: its heads' bottoms at the
/// clearance, hung 6 inches below it.
fn arm_root(settings: &SignalSettings, heads: &[Head]) -> f32 {
    let tallest = heads
        .iter()
        .map(|&h| head_height(h))
        .fold(SECTION_HEIGHT * 3.0, f32::max);
    settings.clearance + (tallest + 6.0 + 4.5) * INCH
}

/// Where the span wire is `x` units along it: it sags 4% of its span.
fn wire_at(settings: &SignalSettings, attach: f32, x: f32) -> f32 {
    let s = (x / settings.reach).clamp(0.0, 1.0);
    attach - 0.04 * settings.reach * 4.0 * s * (1.0 - s)
}

/// How long a span wire head's hanger is, inches.
const HANGER: f32 = 14.0;

fn wire_attach(settings: &SignalSettings, heads: &[Head]) -> f32 {
    let tallest = heads
        .iter()
        .map(|&h| head_height(h))
        .fold(SECTION_HEIGHT * 3.0, f32::max);
    settings.clearance + (tallest + HANGER) * INCH + 0.04 * settings.reach
}

/// Places the heads over the road `spacing` apart.
fn spread(count: usize, from: f32, to: f32) -> Vec<f32> {
    if count == 0 {
        return Vec::new();
    }
    let spacing = if count > 1 {
        LANE.min((to - from).abs() / (count - 1) as f32)
    } else {
        0.0
    };
    (0..count)
        .map(|i| to - i as f32 * spacing * (to - from).signum())
        .collect()
}

fn layout(settings: &SignalSettings) -> Layout {
    let over = road_heads(settings);
    let mut heads = Vec::new();
    let mut street_sign = None;
    match settings.mount {
        Mount::MastArm => {
            let root = arm_root(settings, &over);
            let tip = settings.reach - 1.5;
            let mut start = 3.0_f32.min(tip);
            let face = (!settings.street_name.is_empty())
                .then(|| faces::overhead_street_name(&settings.street_name))
                .filter(|face| street_sign_reach(face.size.x * INCH) <= settings.reach);
            if let Some(face) = face {
                let wide = face.size.x * INCH;
                let x = STREET_SIGN_FROM + wide / 2.0;
                // Hung level under the arm, its top 3 in below the arm's
                // underside where it's lowest (by the pole).
                let (y, r) = arm_at(settings, root, STREET_SIGN_FROM);
                let top = y - r - 3.0 * INCH;
                street_sign = Some(StreetSign {
                    middle: Vec3::new(x, top - face.size.y / 2.0 * INCH, 0.0),
                    face,
                });
                // The heads go past it, out toward the arm's end.
                let past = STREET_SIGN_FROM + wide + STREET_SIGN_GAP + SECTION_WIDTH / 2.0 * INCH;
                start = past.max(start).min(tip);
            }
            for (head, x) in over.iter().zip(spread(over.len(), start, tip)) {
                let (y, r) = arm_at(settings, root, x);
                let top = y - r - 6.0 * INCH;
                heads.push(HeadAt {
                    head: *head,
                    back: Vec3::new(x, top - head_height(*head) / 2.0 * INCH, 0.0),
                });
            }
        }
        Mount::SpanWire => {
            let attach = wire_attach(settings, &over);
            let middle = settings.reach / 2.0;
            let half = (over.len().saturating_sub(1)) as f32 * LANE / 2.0;
            let half = half.min(middle - 2.0).max(0.0);
            for (head, x) in over
                .iter()
                .zip(spread(over.len(), middle - half, middle + half))
            {
                let top = wire_at(settings, attach, x) - HANGER * INCH;
                heads.push(HeadAt {
                    head: *head,
                    back: Vec3::new(x, top - head_height(*head) / 2.0 * INCH, 0.0),
                });
            }
        }
        Mount::Pedestal => {}
    }
    match settings.mount {
        Mount::Pedestal => heads.push(HeadAt {
            head: Head::Through,
            back: Vec3::new(
                0.0,
                PEDESTAL_TOP + (4.0 + head_height(Head::Through) / 2.0) * INCH,
                -2.25 * INCH,
            ),
        }),
        _ if settings.pole_head => {
            // Beside the pole on the road's side, its bottom 9 feet up.
            let side = pole_radius(settings.mount, 0.0) + (SECTION_WIDTH / 2.0 + 6.0) * INCH;
            heads.push(HeadAt {
                head: Head::Through,
                back: Vec3::new(
                    side,
                    (108.0 + head_height(Head::Through) / 2.0) * INCH,
                    -2.0 * INCH,
                ),
            })
        }
        _ => {}
    }
    Layout { heads, street_sign }
}

/// A pedestal's post top, units (10 feet).
const PEDESTAL_TOP: f32 = 120.0 * INCH;

/// The pole's radius `y` units up (`None` mounts have no pole).
fn pole_radius(mount: Mount, y: f32) -> f32 {
    match mount {
        // 12 inches at the foot, tapering 0.14 inch a foot.
        Mount::MastArm => (6.0 - 0.07 * (y / (12.0 * INCH))) * INCH,
        // A class 3 wooden pole.
        Mount::SpanWire => (5.5 - 0.035 * (y / (12.0 * INCH))) * INCH,
        Mount::Pedestal => 2.25 * INCH,
    }
}

/// A TrafficSignal's signal: one MeshPart named Signal and its lamps.
pub(crate) fn make_signal(
    world: &mut World,
    assets: &Assets,
    id: InstanceId,
    signals: &mut Signals,
) -> Outcome {
    let Some(instance) = world.get(id) else {
        return (Vec::new(), Vec::new(), None);
    };
    let settings = SignalSettings::of(instance);
    let position = instance
        .property("Position")
        .and_then(Value::as_vector3)
        .map_or(Vec3::ZERO, v3);
    let orientation = instance
        .property("Orientation")
        .and_then(Value::as_vector3)
        .map_or(Vec3::ZERO, v3);
    let can_collide = instance
        .property("CanCollide")
        .cloned()
        .unwrap_or(Value::Bool(true));
    let name = instance.name().to_owned();
    let layout = layout(&settings);
    let model = match signal_model(&settings, &layout) {
        Ok(model) => model,
        Err(why) => {
            return (
                Vec::new(),
                Vec::new(),
                Some(format!("The TrafficSignal `{name}` can't be made: {why}.")),
            );
        }
    };
    let turn = rotation_from_orientation(orientation);
    let orientation = Value::Vector3(orientation_from_rotation(turn));
    let center = position + turn * Vec3::from(model.center);
    let size = Vec3::from(model.size);
    let model_id = format!(
        ":runtime/signal{}.glb",
        NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    assets.insert(&model_id, model);
    let mut results: Vec<InstanceId> = add_result(
        world,
        id,
        "Signal",
        vec![
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(model_id.clone())),
            ("Position", Value::Vector3(vector3(center))),
            ("Orientation", orientation.clone()),
            ("Size", Value::Vector3(vector3(size))),
            ("CanCollide", can_collide),
        ],
    )
    .into_iter()
    .collect();
    let mut lamps = Vec::new();
    for head in &layout.heads {
        let count = head.head.lamps().len();
        for (k, &lamp) in head.head.lamps().iter().enumerate() {
            let (dark, lit) = signals.lens_models(lamp);
            let Some(lens) = assets.model_blocking(&dark) else {
                continue;
            };
            let y = ((count - 1) as f32 / 2.0 - k as f32) * SECTION_HEIGHT;
            let middle = head.at(0.0, y, HOUSING_DEPTH) + Vec3::from(lens.center);
            let part = add_result(
                world,
                id,
                lamp.part_name(),
                vec![
                    ("Anchored", Value::Bool(true)),
                    ("MeshId", Value::String(dark.clone())),
                    (
                        "Position",
                        Value::Vector3(vector3(position + turn * middle)),
                    ),
                    ("Orientation", orientation.clone()),
                    ("Size", Value::Vector3(vector3(Vec3::from(lens.size)))),
                    ("CanCollide", Value::Bool(false)),
                    ("CastShadow", Value::Bool(false)),
                ],
            );
            if let Some(part) = part {
                results.push(part);
                lamps.push(LampPart {
                    part,
                    head: head.head,
                    lamp,
                    dark,
                    lit,
                    shown: false,
                });
            }
        }
    }
    signals.rig(id, lamps);
    (results, vec![model_id], None)
}

/// One lamp's part.
struct LampPart {
    part: InstanceId,
    head: Head,
    lamp: Lamp,
    dark: String,
    lit: String,
    shown: bool,
}

/// Every signal's lamps in one world, and the lens models they're drawn
/// with.
#[derive(Default)]
pub(crate) struct Signals {
    rigs: HashMap<InstanceId, Vec<LampPart>>,
    /// Every PedestrianSignal's lamps.
    walks: HashMap<InstanceId, pedestrian::WalkRig>,
    /// Every WorkZoneDevice's warning lamps.
    beacons: HashMap<InstanceId, Vec<work_zone::BeaconLamp>>,
    /// The lens models put in `assets`.
    lenses: HashSet<String>,
    assets: Option<Assets>,
}

impl Signals {
    pub(crate) fn forget(&mut self, id: InstanceId) {
        self.rigs.remove(&id);
        self.walks.remove(&id);
        self.beacons.remove(&id);
    }

    fn walk_rig(&mut self, id: InstanceId, rig: pedestrian::WalkRig) {
        self.walks.insert(id, rig);
    }

    /// Puts the shared lens model `name` in the assets, made by `make`,
    /// the first time.
    fn ensure(&mut self, name: &str, make: impl FnOnce() -> Model) {
        if let Some(assets) = &self.assets
            && self.lenses.insert(name.to_owned())
        {
            assets.insert(name, make());
        }
    }

    /// The lens models shared by every signal (forgotten with the
    /// generators), made the first time.
    pub(crate) fn models(&self) -> impl Iterator<Item = &String> {
        self.lenses.iter()
    }

    /// The assets lens models go in: when they're new, the lens models
    /// are made again in them.
    pub(crate) fn use_assets(&mut self, assets: &Assets) {
        if !self.assets.as_ref().is_some_and(|old| old.same_as(assets)) {
            self.lenses.clear();
            self.assets = Some(assets.clone());
        }
    }

    fn rig(&mut self, id: InstanceId, lamps: Vec<LampPart>) {
        if lamps.is_empty() {
            self.rigs.remove(&id);
        } else {
            self.rigs.insert(id, lamps);
        }
    }

    /// The dark and lit lens models of `lamp`, made the first time.
    fn lens_models(&mut self, lamp: Lamp) -> (String, String) {
        let (colour, arrow) = lamp.lens();
        let path = |lit: bool| {
            format!(
                ":runtime/signal-lens-{colour:?}{}-{}.glb",
                if arrow { "-arrow" } else { "" },
                if lit { "lit" } else { "dark" }
            )
            .to_lowercase()
        };
        let (dark, lit) = (path(false), path(true));
        self.ensure(&dark, || lens_model(colour, arrow, false));
        self.ensure(&lit, || lens_model(colour, arrow, true));
        (dark, lit)
    }

    /// Seconds from `now` until a lamp next changes on its own (a cycle's
    /// next light, a flash), if one ever does.
    pub(crate) fn next_change(&self, world: &World, now: f64) -> Option<f64> {
        let mut soonest: Option<f64> = None;
        // A following pedestrian head flashes and counts down.
        if self.walks.keys().any(|&id| {
            world
                .get(id)
                .is_some_and(|i| pedestrian::WalkTiming::of(i).mode == pedestrian::WalkMode::Follow)
        }) {
            soonest = Some(0.5 - now.rem_euclid(0.5));
        }
        if let Some(wait) = self.beacons_wait(now) {
            soonest = Some(soonest.map_or(wait, |s| s.min(wait)));
        }
        for &id in self.rigs.keys() {
            let Some(instance) = world.get(id) else {
                continue;
            };
            let timing = Timing::of(instance);
            let wait = match timing.mode {
                Mode::Cycle => {
                    let cycle = timing.green + timing.yellow + timing.red;
                    if cycle <= 0.0 {
                        continue;
                    }
                    let at = (now - timing.offset).rem_euclid(cycle);
                    [timing.green, timing.green + timing.yellow, cycle]
                        .into_iter()
                        .find(|&end| end > at)
                        .map_or(cycle - at, |end| end - at)
                        // A flashing yellow arrow flashes while it's green.
                        .min(if at < timing.green {
                            0.5 - now.rem_euclid(0.5)
                        } else {
                            f64::INFINITY
                        })
                }
                Mode::FlashingYellow | Mode::FlashingRed => 0.5 - now.rem_euclid(0.5),
                Mode::Dark | Mode::Manual => continue,
            };
            soonest = Some(soonest.map_or(wait, |s| s.min(wait)));
        }
        soonest
    }

    /// Lights each signal's lamps for `now` (seconds of a clock every
    /// device shares). With `report`, a cycling signal's `Light` is kept
    /// saying what it shows (in a game, not while editing, where it
    /// would be saved).
    pub(crate) fn run(&mut self, world: &mut World, now: f64, report: bool) {
        self.run_walks(world, now, report);
        self.run_beacons(world, now);
        let on = flash_on(now);
        for (&id, lamps) in &mut self.rigs {
            let Some(instance) = world.get(id) else {
                continue;
            };
            let timing = Timing::of(instance);
            let state = timing.state(now);
            if report
                && timing.mode == Mode::Cycle
                && let State::Steady(light) = state
                && item(instance, "Light") != light.name()
            {
                let _ = world.set_property(
                    id,
                    "Light",
                    Value::EnumItem(EnumItem {
                        enum_name: "TrafficSignalLight".to_owned(),
                        item: light.name().to_owned(),
                    }),
                );
            }
            for lamp in lamps.iter_mut() {
                let lit = lamp
                    .head
                    .showing(state)
                    .is_some_and(|(shown, flashes)| shown == lamp.lamp && (on || !flashes));
                if lit == lamp.shown {
                    continue;
                }
                lamp.shown = lit;
                let model = if lit { &lamp.lit } else { &lamp.dark };
                let _ = world.set_property(lamp.part, "MeshId", Value::String(model.clone()));
            }
        }
    }
}

// ---------------------------------------------------------------------
// The model.

/// A mesh's corner `p` with its normal and texture coordinates.
fn corner(mesh: &mut Mesh, p: Vec3, n: Vec3, uv: [f32; 2]) -> u32 {
    mesh.corner(p, n, uv)
}

/// A quad `p` (four corners round it), its corners' normals `n`, wound to
/// face `facing`.
fn quad(mesh: &mut Mesh, p: [Vec3; 4], n: [Vec3; 4], uv: [[f32; 2]; 4], facing: Vec3) {
    let base = mesh.positions_len();
    for k in 0..4 {
        corner(mesh, p[k], n[k], uv[k]);
    }
    let front = (p[1] - p[0]).cross(p[2] - p[0]).dot(facing) >= 0.0;
    if front {
        mesh.push_indices([base, base + 1, base + 2, base, base + 2, base + 3]);
    } else {
        mesh.push_indices([base, base + 2, base + 1, base, base + 3, base + 2]);
    }
}

/// A tube through `rings` (each a middle and a radius), `sides` round,
/// its ends closed; `across` is any direction not along it. Texture
/// copies every `per` units.
fn tube(mesh: &mut Mesh, rings: &[(Vec3, f32)], sides: u32, across: Vec3, per: f32) {
    if rings.len() < 2 {
        return;
    }
    let mut along = 0.0;
    let mut frames = Vec::new();
    for (i, &(p, r)) in rings.iter().enumerate() {
        let t = if i == 0 {
            rings[1].0 - p
        } else if i == rings.len() - 1 {
            p - rings[i - 1].0
        } else {
            rings[i + 1].0 - rings[i - 1].0
        }
        .normalize_or_zero();
        let a = (across - t * across.dot(t)).normalize_or_zero();
        let b = t.cross(a);
        if i > 0 {
            along += (p - rings[i - 1].0).length();
        }
        frames.push((p, r, a, b, along));
    }
    let base = mesh.positions_len();
    for &(p, r, a, b, along) in &frames {
        for k in 0..=sides {
            let angle = k as f32 / sides as f32 * std::f32::consts::TAU;
            let n = a * angle.cos() + b * angle.sin();
            let round = std::f32::consts::TAU * r * k as f32 / sides as f32;
            corner(mesh, p + n * r, n, [round / per, along / per]);
        }
    }
    let row = sides + 1;
    for i in 0..frames.len() as u32 - 1 {
        for k in 0..sides {
            let (p, q) = (base + i * row + k, base + (i + 1) * row + k);
            // a, b, along: anticlockwise round `t` seen from its end.
            mesh.push_indices([p, p + 1, q + 1, p, q + 1, q]);
        }
    }
    for (index, sign) in [(0, -1.0), (frames.len() - 1, 1.0)] {
        let (p, r, a, b, _) = frames[index];
        let t = a.cross(b) * sign;
        let mut points: Vec<Vec3> = (0..sides)
            .map(|k| {
                let angle = k as f32 / sides as f32 * std::f32::consts::TAU;
                p + (a * angle.cos() + b * angle.sin()) * r
            })
            .collect();
        if sign < 0.0 {
            points.reverse();
        }
        let uvs = vec![[0.0, 0.0]; points.len()];
        mesh.polygon(&points, t, &uvs);
    }
}

/// A rounded rectangle `w` by `h` round the origin, its corners `r`
/// round, anticlockwise.
fn rounded(w: f32, h: f32, r: f32) -> Vec<Vec2> {
    let r = r.min(w / 2.0).min(h / 2.0);
    let mut points = Vec::new();
    for (cx, cy, start) in [
        (w / 2.0 - r, -h / 2.0 + r, -90.0_f32),
        (w / 2.0 - r, h / 2.0 - r, 0.0),
        (-w / 2.0 + r, h / 2.0 - r, 90.0),
        (-w / 2.0 + r, -h / 2.0 + r, 180.0),
    ] {
        for k in 0..=4 {
            let angle = (start + k as f32 * 22.5).to_radians();
            points.push(Vec2::new(cx + r * angle.cos(), cy + r * angle.sin()));
        }
    }
    points
}

/// A prism of `outline` (inches, anticlockwise seen from the front) of
/// the head `head`, from `back` to `front` inches out; its front cap in
/// `face` (with texture coordinates across `plate`, when given), the rest
/// in `mesh`.
fn prism(
    mesh: &mut Mesh,
    head: &HeadAt,
    middle: Vec2,
    outline: &[Vec2],
    back: f32,
    front: f32,
    face: Option<(&mut Mesh, Vec2)>,
) {
    let at = |p: Vec2, out: f32| head.at(middle.x + p.x, middle.y + p.y, out);
    let normal = head.at(0.0, 0.0, 1.0) - head.at(0.0, 0.0, 0.0);
    let normal = normal.normalize();
    let count = outline.len();
    let side = |i: usize| {
        let (a, b) = (outline[i], outline[(i + 1) % count]);
        let d = (b - a).normalize_or_zero();
        // Outward, in the head's own right and up.
        Vec2::new(d.y, -d.x)
    };
    let flat = |v: Vec2| (head.at(v.x, v.y, 0.0) - head.at(0.0, 0.0, 0.0)).normalize_or_zero();
    for i in 0..count {
        let j = (i + 1) % count;
        let ni = flat((side((i + count - 1) % count) + side(i)).normalize_or_zero());
        let nj = flat((side(i) + side(j)).normalize_or_zero());
        let (a, b) = (outline[i], outline[j]);
        let length = (b - a).length() * INCH;
        quad(
            mesh,
            [at(a, back), at(b, back), at(b, front), at(a, front)],
            [ni, nj, nj, ni],
            [
                [0.0, 0.0],
                [length * 4.0, 0.0],
                [length * 4.0, 1.0],
                [0.0, 1.0],
            ],
            flat(side(i)),
        );
    }
    let back_points: Vec<Vec3> = outline.iter().rev().map(|&p| at(p, back)).collect();
    let uvs: Vec<[f32; 2]> = outline
        .iter()
        .rev()
        .map(|p| [p.x / 4.0, p.y / 4.0])
        .collect();
    mesh.polygon(&back_points, -normal, &uvs);
    let front_points: Vec<Vec3> = outline.iter().map(|&p| at(p, front)).collect();
    match face {
        Some((face, plate)) => {
            let uvs: Vec<[f32; 2]> = outline
                .iter()
                .map(|p| [0.5 + p.x / plate.x, 0.5 - p.y / plate.y])
                .collect();
            face.polygon(&front_points, normal, &uvs);
        }
        None => {
            let uvs: Vec<[f32; 2]> = outline.iter().map(|p| [p.x / 4.0, p.y / 4.0]).collect();
            mesh.polygon(&front_points, normal, &uvs);
        }
    }
}

/// A ring round a lens: `inner` to `outer` inches round `middle`, from
/// `back` to `front` out.
fn lens_ring(
    mesh: &mut Mesh,
    head: &HeadAt,
    middle: Vec2,
    inner: f32,
    outer: f32,
    back: f32,
    front: f32,
) {
    let sides = 24;
    let normal = (head.at(0.0, 0.0, 1.0) - head.at(0.0, 0.0, 0.0)).normalize();
    let point = |angle: f32, r: f32, out: f32| {
        head.at(middle.x + r * angle.cos(), middle.y + r * angle.sin(), out)
    };
    let radial =
        |angle: f32| (head.at(angle.cos(), angle.sin(), 0.0) - head.at(0.0, 0.0, 0.0)).normalize();
    for k in 0..sides {
        let (a, b) = (
            k as f32 / sides as f32 * std::f32::consts::TAU,
            (k + 1) as f32 / sides as f32 * std::f32::consts::TAU,
        );
        let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        // Its outside, its face and its inside.
        quad(
            mesh,
            [
                point(a, outer, back),
                point(b, outer, back),
                point(b, outer, front),
                point(a, outer, front),
            ],
            [radial(a), radial(b), radial(b), radial(a)],
            uv,
            radial((a + b) / 2.0),
        );
        quad(
            mesh,
            [
                point(a, inner, front),
                point(b, inner, front),
                point(b, outer, front),
                point(a, outer, front),
            ],
            [normal; 4],
            uv,
            normal,
        );
        quad(
            mesh,
            [
                point(a, inner, back),
                point(b, inner, back),
                point(b, inner, front),
                point(a, inner, front),
            ],
            [-radial(a), -radial(b), -radial(b), -radial(a)],
            uv,
            -radial((a + b) / 2.0),
        );
    }
}

/// A tunnel visor over a lens: a shell `radius` round, open below, longer
/// at its top.
fn visor(mesh: &mut Mesh, head: &HeadAt, middle: Vec2, radius: f32, from: f32) {
    let steps = 16;
    let radial =
        |angle: f32| (head.at(angle.cos(), angle.sin(), 0.0) - head.at(0.0, 0.0, 0.0)).normalize();
    // From 30 degrees below the right, over the top, to 30 below the left.
    let (start, end) = (-30.0_f32.to_radians(), 210.0_f32.to_radians());
    for k in 0..steps {
        let (a, b) = (
            start + (end - start) * k as f32 / steps as f32,
            start + (end - start) * (k + 1) as f32 / steps as f32,
        );
        let length = |angle: f32| 6.0 + 3.5 * angle.sin().max(0.0);
        let point = |angle: f32, out: f32| {
            head.at(
                middle.x + radius * angle.cos(),
                middle.y + radius * angle.sin(),
                out,
            )
        };
        quad(
            mesh,
            [
                point(a, from),
                point(b, from),
                point(b, from + length(b)),
                point(a, from + length(a)),
            ],
            [radial(a), radial(b), radial(b), radial(a)],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            radial((a + b) / 2.0),
        );
    }
}

/// A head: its sections' housings, lens doors, visors and backplate.
fn add_head(
    head: &HeadAt,
    backplates: bool,
    housing: &mut Mesh,
    visors: &mut Mesh,
    plate_faces: &mut HashMap<usize, Mesh>,
    pieces: &mut Vec<Vec<[f32; 3]>>,
) {
    let lamps = head.head.lamps().len();
    let height = head.height();
    for k in 0..lamps {
        let y = ((lamps - 1) as f32 / 2.0 - k as f32) * SECTION_HEIGHT;
        let middle = Vec2::new(0.0, y);
        let outline = rounded(SECTION_WIDTH, SECTION_HEIGHT - 0.2, 1.6);
        prism(housing, head, middle, &outline, 0.0, HOUSING_DEPTH, None);
        lens_ring(
            housing,
            head,
            middle,
            LENS / 2.0,
            LENS / 2.0 + 0.6,
            HOUSING_DEPTH,
            HOUSING_DEPTH + 0.5,
        );
        visor(visors, head, middle, LENS / 2.0 + 0.45, HOUSING_DEPTH + 0.3);
    }
    let w = SECTION_WIDTH + 2.0 * BACKPLATE_REACH;
    let h = height + 2.0 * BACKPLATE_REACH;
    if backplates {
        let outline = rounded(w, h, 3.0);
        let face = plate_faces.entry(lamps).or_default();
        prism(
            housing,
            head,
            Vec2::ZERO,
            &outline,
            1.0,
            1.12,
            Some((face, Vec2::new(w, h))),
        );
    }
    let (w, h) = if backplates {
        (w, h)
    } else {
        (SECTION_WIDTH, height)
    };
    let mut hull = Vec::new();
    for x in [-w / 2.0, w / 2.0] {
        for y in [-h / 2.0, h / 2.0] {
            for out in [0.0, HOUSING_DEPTH + 9.5] {
                hull.push(head.at(x, y, out).to_array());
            }
        }
    }
    pieces.push(hull);
}

/// A box's corners, for a collision piece.
fn box_points(center: Vec3, half: Vec3) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    for x in [-1.0, 1.0] {
        for y in [-1.0, 1.0] {
            for z in [-1.0, 1.0] {
                out.push((center + half * Vec3::new(x, y, z)).to_array());
            }
        }
    }
    out
}

/// A hex nut (or bolt head) on the face facing `n` at `at`, `across`
/// inches across its flats.
fn nut(mesh: &mut Mesh, at: Vec3, n: Vec3, across: f32, tall: f32) {
    let a = n.any_orthonormal_vector();
    let b = n.cross(a);
    let r = across / 2.0 / (30.0_f32.to_radians().cos()) * INCH;
    let points = |out: f32| -> Vec<Vec3> {
        (0..6)
            .map(|k| {
                let angle = (k as f32 * 60.0 + 30.0).to_radians();
                at + (a * angle.cos() + b * angle.sin()) * r + n * out
            })
            .collect()
    };
    let (low, high) = (points(0.0), points(tall * INCH));
    for k in 0..6 {
        let j = (k + 1) % 6;
        let side = ((low[k] + low[j]) / 2.0 - at).normalize_or_zero();
        quad(
            mesh,
            [low[k], low[j], high[j], high[k]],
            [side; 4],
            [[0.0, 0.0], [0.3, 0.0], [0.3, 0.3], [0.0, 0.3]],
            side,
        );
    }
    let uvs = vec![[0.0, 0.0]; 6];
    mesh.polygon(&high, n, &uvs);
}

/// A mast arm pole: a concrete foundation, its base plate and anchor
/// bolts, the tapered pole with its handhole and cap, the arm's flange
/// and the arm.
fn add_mast_arm(
    settings: &SignalSettings,
    root: f32,
    steel: &mut Mesh,
    concrete: &mut Mesh,
    pieces: &mut Vec<Vec<[f32; 3]>>,
) {
    let plinth = 3.0 * INCH;
    // The foundation, a little above the ground.
    tube(
        concrete,
        &[
            (Vec3::new(0.0, -1.0, 0.0), 15.0 * INCH),
            (Vec3::new(0.0, plinth, 0.0), 15.0 * INCH),
        ],
        24,
        Vec3::Z,
        8.0 * 12.0 * INCH,
    );
    let plate_top = plinth + 1.5 * INCH;
    steel.cuboid(
        Vec3::new(0.0, plinth + 0.75 * INCH, 0.0),
        [Vec3::X, Vec3::Y, Vec3::Z],
        [9.0 * INCH, 0.75 * INCH, 9.0 * INCH],
    );
    for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let at = Vec3::new(x * 7.0 * INCH, plate_top, z * 7.0 * INCH);
        nut(steel, at, Vec3::Y, 1.5, 1.0);
        steel.bar(at, at + Vec3::Y * 2.5 * INCH, 0.5 * INCH, 8);
    }
    let top = root + 30.0 * INCH;
    let rings: Vec<(Vec3, f32)> = (0..=8)
        .map(|k| {
            let y = plate_top + (top - plate_top) * k as f32 / 8.0;
            (Vec3::new(0.0, y, 0.0), pole_radius(Mount::MastArm, y))
        })
        .collect();
    tube(steel, &rings, 20, Vec3::Z, 4.0 * INCH);
    // Its cap, and the handhole's cover on the back.
    let cap = pole_radius(Mount::MastArm, top) + 0.25 * INCH;
    tube(
        steel,
        &[
            (Vec3::new(0.0, top, 0.0), cap),
            (Vec3::new(0.0, top + 1.5 * INCH, 0.0), cap * 0.8),
        ],
        20,
        Vec3::Z,
        4.0 * INCH,
    );
    let back = pole_radius(Mount::MastArm, 18.0 * INCH);
    steel.cuboid(
        Vec3::new(0.0, 18.0 * INCH, back + 0.1 * INCH),
        [Vec3::X, Vec3::Y, Vec3::Z],
        [2.25 * INCH, 3.5 * INCH, 0.3 * INCH],
    );
    pieces.push(box_points(
        Vec3::new(0.0, top / 2.0, 0.0),
        Vec3::new(6.0 * INCH, top / 2.0, 6.0 * INCH),
    ));
    // The arm's flange: a plate on the pole, bolted through a clamp.
    let r = pole_radius(Mount::MastArm, root);
    steel.cuboid(
        Vec3::new(r + 0.6 * INCH, root, 0.0),
        [Vec3::X, Vec3::Y, Vec3::Z],
        [0.75 * INCH, 8.0 * INCH, 7.0 * INCH],
    );
    tube(
        steel,
        &[
            (Vec3::new(0.0, root - 7.0 * INCH, 0.0), r + 0.4 * INCH),
            (Vec3::new(0.0, root + 7.0 * INCH, 0.0), r + 0.4 * INCH),
        ],
        20,
        Vec3::Z,
        4.0 * INCH,
    );
    for (y, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        nut(
            steel,
            Vec3::new(r + 1.35 * INCH, root + y * 6.0 * INCH, z * 5.0 * INCH),
            Vec3::X,
            1.25,
            0.8,
        );
    }
    let start = r + 1.35 * INCH;
    let steps = 12;
    let rings: Vec<(Vec3, f32)> = (0..=steps)
        .map(|k| {
            let x = start + (settings.reach - start) * k as f32 / steps as f32;
            let (y, radius) = arm_at(settings, root, x);
            (Vec3::new(x, y, 0.0), radius)
        })
        .collect();
    tube(steel, &rings, 16, Vec3::Y, 4.0 * INCH);
    let (end, radius) = arm_at(settings, root, settings.reach);
    tube(
        steel,
        &[
            (Vec3::new(settings.reach, end, 0.0), radius + 0.2 * INCH),
            (
                Vec3::new(settings.reach + 1.0 * INCH, end, 0.0),
                radius * 0.6,
            ),
        ],
        16,
        Vec3::Y,
        4.0 * INCH,
    );
    for pair in rings.windows(3).step_by(2) {
        let (a, b) = (pair[0].0, pair[2].0);
        pieces.push(box_points(
            (a + b) / 2.0,
            Vec3::new((b.x - a.x) / 2.0, 5.0 * INCH, 5.0 * INCH),
        ));
    }
}

/// A rigid mount from the arm down to a head's top: a clamp round the
/// arm and a pipe to the head.
/// A street name sign under the mast arm: its face (returned, to be drawn
/// in its own sheeting), an aluminium back, a channel across its back and
/// two straps up round the arm.
fn add_street_sign(
    settings: &SignalSettings,
    root: f32,
    sign: &StreetSign,
    metal: &mut Mesh,
    steel: &mut Mesh,
    pieces: &mut Vec<Vec<[f32; 3]>>,
) -> (Mesh, Arc<faces::Face>) {
    let face = &sign.face;
    let at = |p: Vec2, z: f32| sign.middle + Vec3::new(-p.x, p.y, z) * INCH;
    let mut front = Mesh::default();
    let points: Vec<Vec3> = face.outline.iter().map(|&p| at(p, -0.05)).collect();
    let uvs: Vec<[f32; 2]> = face.outline.iter().map(|&p| face.uv.at(p)).collect();
    front.polygon(&points, -Vec3::Z, &uvs);
    let back: Vec<Vec3> = face.outline.iter().rev().map(|&p| at(p, 0.05)).collect();
    metal.polygon(&back, Vec3::Z, &vec![[0.0, 0.0]; back.len()]);
    let half = face.size / 2.0;
    // An extruded channel across its back, a third down.
    steel.cuboid(
        sign.middle + Vec3::new(0.0, half.y / 3.0, 0.6) * INCH,
        [Vec3::X, Vec3::Y, Vec3::Z],
        [(half.x - 3.0) * INCH, 1.0 * INCH, 0.5 * INCH],
    );
    // Two straps from the channel up round the arm, a foot in from each
    // end.
    for x in [-(half.x - 12.0), half.x - 12.0] {
        let along = sign.middle.x + x * INCH;
        let (y, r) = arm_at(settings, root, along);
        let low = sign.middle.y + (half.y / 3.0 - 1.0) * INCH;
        let high = y + r + 0.5 * INCH;
        steel.cuboid(
            Vec3::new(along, (low + high) / 2.0, 1.3 * INCH + r / 2.0),
            [Vec3::X, Vec3::Y, Vec3::Z],
            [1.0 * INCH, (high - low) / 2.0, 0.2 * INCH],
        );
        steel.cuboid(
            Vec3::new(along, high, 0.0),
            [Vec3::X, Vec3::Y, Vec3::Z],
            [1.0 * INCH, 0.25 * INCH, r + 1.5 * INCH],
        );
    }
    pieces.push(box_points(
        sign.middle,
        Vec3::new(half.x, half.y, 1.0) * INCH,
    ));
    (front, face.clone())
}

fn add_arm_mount(settings: &SignalSettings, root: f32, head: &HeadAt, steel: &mut Mesh) {
    let x = head.back.x;
    let (y, r) = arm_at(settings, root, x);
    let top = head.at(0.0, head.height() / 2.0, HOUSING_DEPTH / 2.0);
    tube(
        steel,
        &[
            (Vec3::new(x - 2.0 * INCH, y, 0.0), r + 0.3 * INCH),
            (Vec3::new(x + 2.0 * INCH, y, 0.0), r + 0.3 * INCH),
        ],
        16,
        Vec3::Y,
        4.0 * INCH,
    );
    let hang = Vec3::new(top.x, y - r, top.z);
    steel.bar(hang, top, 1.0 * INCH, 10);
    steel.cuboid(
        top + Vec3::Y * 0.4 * INCH,
        [Vec3::X, Vec3::Y, Vec3::Z],
        [3.0 * INCH, 0.4 * INCH, 2.5 * INCH],
    );
    // Its bottom tied back too: a strap down the head's back.
    let bottom = head.at(0.0, -head.height() / 2.0, -0.5);
    steel.cuboid(
        (head.at(0.0, head.height() / 2.0, -0.5) + bottom) / 2.0,
        [Vec3::X, Vec3::Y, Vec3::Z],
        [1.0 * INCH, head.height() / 2.0 * INCH, 0.5 * INCH],
    );
}

/// A head beside the pole on two brackets.
fn add_side_mount(mount: Mount, head: &HeadAt, steel: &mut Mesh) {
    for y in [head.height() / 2.0 - 3.0, -head.height() / 2.0 + 3.0] {
        let at = head.at(SECTION_WIDTH / 2.0, y, HOUSING_DEPTH / 2.0);
        let r = pole_radius(mount, at.y);
        tube(
            steel,
            &[
                (Vec3::new(0.0, at.y - 1.5 * INCH, 0.0), r + 0.3 * INCH),
                (Vec3::new(0.0, at.y + 1.5 * INCH, 0.0), r + 0.3 * INCH),
            ],
            16,
            Vec3::Z,
            4.0 * INCH,
        );
        steel.bar(Vec3::new(r, at.y, at.z), at + Vec3::X * 0.0, 1.0 * INCH, 10);
    }
}

/// A pedestal: a concrete pad, a cast aluminium base, the post and the
/// slipfitter on its top.
fn add_pedestal(metal: &mut Mesh, concrete: &mut Mesh, pieces: &mut Vec<Vec<[f32; 3]>>) {
    let pad = 3.0 * INCH;
    concrete.cuboid(
        Vec3::new(0.0, (pad - 1.0) / 2.0, 0.0),
        [Vec3::X, Vec3::Y, Vec3::Z],
        [12.0 * INCH, (pad + 1.0) / 2.0, 12.0 * INCH],
    );
    // The base tapers from 15 to 11 inches square, 17 high.
    let base = 17.0 * INCH;
    let half = |y: f32| (7.5 - 2.0 * y / base) * INCH;
    for (n, across) in [
        (Vec3::X, Vec3::Z),
        (-Vec3::X, -Vec3::Z),
        (Vec3::Z, -Vec3::X),
        (-Vec3::Z, Vec3::X),
    ] {
        let p = |y: f32, s: f32| n * half(y) + across * (s * half(y)) + Vec3::Y * (pad + y);
        let side = (n * (base) + Vec3::Y * (2.0 * INCH)).normalize();
        quad(
            metal,
            [p(0.0, -1.0), p(0.0, 1.0), p(base, 1.0), p(base, -1.0)],
            [side; 4],
            [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]],
            side,
        );
    }
    let top = pad + base;
    let h = half(base);
    let lid = [
        Vec3::new(-h, top, -h),
        Vec3::new(-h, top, h),
        Vec3::new(h, top, h),
        Vec3::new(h, top, -h),
    ];
    metal.polygon(&lid, Vec3::Y, &[[0.0, 0.0]; 4]);
    let rings: Vec<(Vec3, f32)> = [top, PEDESTAL_TOP]
        .iter()
        .map(|&y| (Vec3::new(0.0, y, 0.0), 2.25 * INCH))
        .collect();
    tube(metal, &rings, 16, Vec3::Z, 4.0 * INCH);
    tube(
        metal,
        &[
            (Vec3::new(0.0, PEDESTAL_TOP - 1.0 * INCH, 0.0), 2.7 * INCH),
            (Vec3::new(0.0, PEDESTAL_TOP + 4.0 * INCH, 0.0), 2.7 * INCH),
        ],
        16,
        Vec3::Z,
        4.0 * INCH,
    );
    pieces.push(box_points(
        Vec3::new(0.0, PEDESTAL_TOP / 2.0, 0.0),
        Vec3::new(7.5 * INCH, PEDESTAL_TOP / 2.0, 7.5 * INCH),
    ));
}

/// A span wire: two wooden poles and the wire sagging between them, each
/// head on a hanger.
fn add_span(
    settings: &SignalSettings,
    attach: f32,
    heads: &[HeadAt],
    wood: &mut Mesh,
    steel: &mut Mesh,
    pieces: &mut Vec<Vec<[f32; 3]>>,
) {
    let top = attach + 24.0 * INCH;
    for x in [0.0, settings.reach] {
        let rings: Vec<(Vec3, f32)> = (0..=4)
            .map(|k| {
                let y = -1.0 + (top + 1.0) * k as f32 / 4.0;
                (
                    Vec3::new(x, y, 0.0),
                    pole_radius(Mount::SpanWire, y.max(0.0)),
                )
            })
            .collect();
        tube(wood, &rings, 16, Vec3::Z, WOOD_COPY);
        pieces.push(box_points(
            Vec3::new(x, top / 2.0, 0.0),
            Vec3::new(5.5 * INCH, top / 2.0, 5.5 * INCH),
        ));
        // The wire's eye bolt through the pole.
        let r = pole_radius(Mount::SpanWire, attach);
        steel.bar(
            Vec3::new(x - (r + 1.5 * INCH), attach, 0.0),
            Vec3::new(x + r + 1.5 * INCH, attach, 0.0),
            0.4 * INCH,
            8,
        );
    }
    let steps = 32;
    let points: Vec<(Vec3, f32)> = (0..=steps)
        .map(|k| {
            let x = settings.reach * k as f32 / steps as f32;
            (Vec3::new(x, wire_at(settings, attach, x), 0.0), 0.25 * INCH)
        })
        .collect();
    tube(steel, &points, 6, Vec3::Y, 4.0 * INCH);
    for head in heads {
        let x = head.back.x;
        let y = wire_at(settings, attach, x);
        let top = head.at(0.0, head.height() / 2.0, HOUSING_DEPTH / 2.0);
        // The clamp on the wire, the hanger's box and its pipe.
        steel.cuboid(
            Vec3::new(top.x, y, 0.0),
            [Vec3::X, Vec3::Y, Vec3::Z],
            [2.5 * INCH, 1.0 * INCH, 1.0 * INCH],
        );
        steel.cuboid(
            Vec3::new(top.x, y - 4.0 * INCH, top.z * 0.5),
            [Vec3::X, Vec3::Y, Vec3::Z],
            [2.0 * INCH, 3.0 * INCH, 2.0 * INCH],
        );
        steel.bar(Vec3::new(top.x, y - 7.0 * INCH, top.z), top, 1.0 * INCH, 10);
    }
}

/// An emergency vehicle preemption detector under the arm, near the
/// pole, looking up the road.
fn add_detector(
    settings: &SignalSettings,
    root: f32,
    plastic: &mut Mesh,
    steel: &mut Mesh,
    lens: &mut Mesh,
) {
    let x = pole_radius(Mount::MastArm, root) + 30.0 * INCH;
    let (y, r) = arm_at(settings, root, x);
    let middle = Vec3::new(x, y - r - 6.0 * INCH, -INCH);
    steel.bar(
        Vec3::new(x, y - r, 0.0),
        middle + Vec3::Y * 1.75 * INCH,
        0.6 * INCH,
        8,
    );
    plastic.cuboid(
        middle,
        [Vec3::X, Vec3::Y, Vec3::Z],
        [2.25 * INCH, 1.75 * INCH, 2.0 * INCH],
    );
    lens.cuboid(
        middle - Vec3::Z * 2.05 * INCH,
        [Vec3::X, Vec3::Y, Vec3::Z],
        [1.6 * INCH, 1.1 * INCH, 0.05 * INCH],
    );
}

/// The signal's model, its foot at the origin, its heads toward -Z.
fn signal_model(settings: &SignalSettings, layout: &Layout) -> Result<Model, String> {
    let mut housing = Mesh::default();
    let mut visors = Mesh::default();
    let mut plate_faces: HashMap<usize, Mesh> = HashMap::new();
    let mut steel = Mesh::default();
    let mut metal = Mesh::default();
    let mut concrete = Mesh::default();
    let mut wood = Mesh::default();
    let mut plastic = Mesh::default();
    let mut glass = Mesh::default();
    let mut street_faces = Vec::new();
    let mut pieces = Vec::new();
    let over: Vec<Head> = road_heads(settings);
    let overhead =
        layout.heads.len() - usize::from(settings.mount == Mount::Pedestal || settings.pole_head);
    match settings.mount {
        Mount::MastArm => {
            let root = arm_root(settings, &over);
            add_mast_arm(settings, root, &mut steel, &mut concrete, &mut pieces);
            for head in &layout.heads[..overhead] {
                add_arm_mount(settings, root, head, &mut steel);
            }
            if settings.preemption {
                add_detector(settings, root, &mut plastic, &mut steel, &mut glass);
            }
            if let Some(sign) = &layout.street_sign {
                street_faces.push(add_street_sign(
                    settings,
                    root,
                    sign,
                    &mut metal,
                    &mut steel,
                    &mut pieces,
                ));
            }
        }
        Mount::SpanWire => {
            let attach = wire_attach(settings, &over);
            add_span(
                settings,
                attach,
                &layout.heads[..overhead],
                &mut wood,
                &mut steel,
                &mut pieces,
            );
        }
        Mount::Pedestal => add_pedestal(&mut metal, &mut concrete, &mut pieces),
    }
    if settings.mount != Mount::Pedestal
        && let Some(head) = layout.heads.get(overhead)
    {
        add_side_mount(settings.mount, head, &mut steel);
    }
    for head in &layout.heads {
        add_head(
            head,
            settings.backplates,
            &mut housing,
            &mut visors,
            &mut plate_faces,
            &mut pieces,
        );
    }
    let shell = crate::sketch::material_look(
        Material::Plastic,
        Color3::new(
            settings.housing[0],
            settings.housing[1],
            settings.housing[2],
        ),
    );
    let mut primitives = Vec::new();
    primitives.extend(housing.primitive(shell.clone()));
    primitives.extend(visors.primitive(ModelMaterial {
        double_sided: true,
        ..shell
    }));
    let mut faces: Vec<(usize, Mesh)> = plate_faces.into_iter().collect();
    faces.sort_by_key(|(lamps, _)| *lamps);
    for (lamps, mesh) in faces {
        primitives.extend(mesh.primitive(backplate_material(lamps, settings.reflectivity)));
    }
    for (mesh, face) in street_faces {
        primitives.extend(mesh.primitive(face_material(&face, settings.reflectivity)));
    }
    primitives.extend(steel.primitive(galvanized()));
    primitives.extend(metal.primitive(aluminium()));
    primitives.extend(wood.primitive(treated_wood()));
    primitives.extend(concrete.primitive(crate::sketch::material_look(
        Material::Concrete,
        Color3::new(0.62, 0.61, 0.58),
    )));
    primitives.extend(plastic.primitive(crate::sketch::material_look(
        Material::Plastic,
        Color3::new(0.2, 0.2, 0.21),
    )));
    primitives.extend(glass.primitive(ModelMaterial {
        name: "SignalDetectorLens".to_owned(),
        base_color: [0.01, 0.01, 0.012, 1.0],
        metalness: 0.0,
        roughness: 0.08,
        ..ModelMaterial::default()
    }));
    Model::from_primitives_with_copies(primitives, pieces).map_err(|err| format!("{err:?}"))
}

/// A backplate's face for a head of `lamps` sections: black, its border
/// yellow retroreflective sheeting.
fn backplate_material(lamps: usize, reflectivity: f32) -> ModelMaterial {
    ModelMaterial {
        name: "SignalBackplate".to_owned(),
        base_color: [1.0; 4],
        metalness: 0.0,
        roughness: 0.55,
        base_color_texture: Some(backplate_face(lamps)),
        retroreflection: reflectivity,
        ..ModelMaterial::default()
    }
}

/// How far a point is inside a rounded rectangle `w` by `h` (corners `r`)
/// round the origin: negative outside.
fn inside_rounded(p: Vec2, w: f32, h: f32, r: f32) -> f32 {
    let q = Vec2::new(p.x.abs() - (w / 2.0 - r), p.y.abs() - (h / 2.0 - r));
    let outside = q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0);
    r - outside
}

/// The picture on a backplate's face, two pixels an inch.
fn backplate_face(lamps: usize) -> Arc<Image> {
    static FACES: OnceLock<std::sync::Mutex<HashMap<usize, Arc<Image>>>> = OnceLock::new();
    let faces = FACES.get_or_init(Default::default);
    let mut faces = faces.lock().unwrap_or_else(|e| e.into_inner());
    faces
        .entry(lamps)
        .or_insert_with(|| {
            let w = SECTION_WIDTH + 2.0 * BACKPLATE_REACH;
            let h = lamps as f32 * SECTION_HEIGHT + 2.0 * BACKPLATE_REACH;
            let per = 4.0;
            let (pw, ph) = ((w * per) as u32, (h * per) as u32);
            let mut rgba = Vec::with_capacity((pw * ph * 4) as usize);
            for y in 0..ph {
                for x in 0..pw {
                    let p = Vec2::new(
                        (x as f32 + 0.5) / per - w / 2.0,
                        h / 2.0 - (y as f32 + 0.5) / per,
                    );
                    let depth = inside_rounded(p, w, h, 3.0);
                    // Yellow within the border, black inside it.
                    let t = ((depth - BORDER) * per + 0.5).clamp(0.0, 1.0);
                    let yellow = [255.0, 200.0, 0.0];
                    let black = [16.0, 16.0, 17.0];
                    let c: Vec<u8> = (0..3)
                        .map(|i| (yellow[i] * (1.0 - t) + black[i] * t) as u8)
                        .collect();
                    rgba.extend([c[0], c[1], c[2], 255]);
                }
            }
            Arc::new(Image::new(pw, ph, rgba))
        })
        .clone()
}

/// A lens's look: its LEDs (and arrow, for an arrow lens) as a picture,
/// lit parts white.
fn lens_pattern(arrow: bool) -> Arc<Image> {
    static PATTERNS: OnceLock<[Arc<Image>; 2]> = OnceLock::new();
    PATTERNS.get_or_init(|| [false, true].map(|arrow| Arc::new(lens_picture(arrow))))
        [usize::from(arrow)]
    .clone()
}

/// Whether the point `p` (the lens's middle at 0, its edge at 1, x to the
/// reader's right) is in a left arrow.
fn in_left_arrow(p: Vec2) -> bool {
    let shaft = p.x > -0.12 && p.x < 0.62 && p.y.abs() < 0.13;
    // The head: a triangle pointing left, its tip at x -0.65.
    let head = p.x <= -0.1 && p.x >= -0.65 && p.y.abs() <= (p.x + 0.65) * 0.85;
    shaft || head
}

fn lens_picture(arrow: bool) -> Image {
    let n = 128;
    let mut rgba = Vec::with_capacity(n * n * 4);
    // LEDs in rows across the lens, about 0.6 inch apart.
    let pitch = 0.1;
    for y in 0..n {
        for x in 0..n {
            let p = Vec2::new(
                (x as f32 + 0.5) / n as f32 * 2.0 - 1.0,
                1.0 - (y as f32 + 0.5) / n as f32 * 2.0,
            );
            let row = (p.y / (pitch * 0.866)).round();
            let shift = if row as i32 % 2 == 0 {
                0.0
            } else {
                pitch / 2.0
            };
            let column = ((p.x - shift) / pitch).round();
            let led = Vec2::new(column * pitch + shift, row * pitch * 0.866);
            let near = (p - led).length() / (pitch * 0.5);
            let dot = (1.0 - near).clamp(0.0, 1.0).powf(0.6);
            let shape = if arrow {
                in_left_arrow(p)
            } else {
                p.length() < 0.97
            };
            let v = if shape { 0.55 + 0.45 * dot } else { 0.0 };
            let c = (v * 255.0) as u8;
            rgba.extend([c, c, c, 255]);
        }
    }
    Image::new(n as u32, n as u32, rgba)
}

/// A lens's colours, linear: lit (its glow), and dark (the tinted lens
/// with nothing behind it).
fn lens_colours(colour: Colour) -> ([f32; 3], [f32; 3]) {
    match colour {
        Colour::Red => ([1.0, 0.03, 0.015], [0.13, 0.012, 0.01]),
        Colour::Yellow => ([1.0, 0.42, 0.0], [0.14, 0.07, 0.006]),
        Colour::Green => ([0.0, 0.85, 0.5], [0.012, 0.075, 0.055]),
    }
}

/// How brightly a lit lens glows: an LED signal is bright in sunshine.
const GLOW: f32 = 4.0;

/// A 12 inch lens, a little domed, its middle's back at the origin, its
/// face toward -Z: lit or dark.
fn lens_model(colour: Colour, arrow: bool, lit: bool) -> Model {
    let mut mesh = Mesh::default();
    let (glow, dark) = lens_colours(colour);
    let radius = LENS / 2.0 * INCH;
    let dome = 0.6 * INCH;
    let rings = 8;
    let sides = 32;
    let point = |r: f32, angle: f32| {
        let s = r / radius;
        // Reader's right is -X.
        Vec3::new(
            -r * angle.cos(),
            r * angle.sin(),
            -(0.3 * INCH + dome * (1.0 - s * s)),
        )
    };
    let normal = |r: f32, angle: f32| {
        let slope = 2.0 * dome * r / (radius * radius);
        Vec3::new(-slope * angle.cos(), slope * angle.sin(), -1.0).normalize()
    };
    let uv = |r: f32, angle: f32| {
        let s = r / radius;
        [0.5 + 0.5 * s * angle.cos(), 0.5 - 0.5 * s * angle.sin()]
    };
    let base = mesh.positions_len();
    for i in 0..=rings {
        let r = radius * i as f32 / rings as f32;
        for k in 0..=sides {
            let angle = k as f32 / sides as f32 * std::f32::consts::TAU;
            corner(&mut mesh, point(r, angle), normal(r, angle), uv(r, angle));
        }
    }
    let row = sides + 1;
    for i in 0..rings {
        for k in 0..sides {
            let (p, q) = (base + i * row + k, base + (i + 1) * row + k);
            // Wound to face -Z.
            mesh.push_indices([p, q + 1, p + 1, p, q, q + 1]);
        }
    }
    let rim: Vec<Vec3> = (0..sides)
        .map(|k| {
            let angle = k as f32 / sides as f32 * std::f32::consts::TAU;
            Vec3::new(-radius * angle.cos(), radius * angle.sin(), 0.0)
        })
        .collect();
    mesh.polygon(&rim, Vec3::Z, &vec![[0.5, 0.5]; sides as usize]);
    let pattern = lens_pattern(arrow);
    let material = if lit {
        ModelMaterial {
            name: "SignalLensLit".to_owned(),
            base_color: [glow[0] * 0.8, glow[1] * 0.8, glow[2] * 0.8, 1.0],
            metalness: 0.0,
            roughness: 0.3,
            emissive: glow.map(|c| c * GLOW),
            emissive_texture: Some(pattern.clone()),
            base_color_texture: Some(pattern),
            ..ModelMaterial::default()
        }
    } else {
        ModelMaterial {
            name: "SignalLensDark".to_owned(),
            base_color: [dark[0], dark[1], dark[2], 1.0],
            metalness: 0.0,
            roughness: 0.12,
            base_color_texture: Some(pattern),
            ..ModelMaterial::default()
        }
    };
    let primitives: Vec<Primitive> = mesh.primitive(material).into_iter().collect();
    let hull = vec![
        [-radius, -radius, -(0.3 * INCH + dome)],
        [radius, radius, 0.0],
    ];
    Model::from_primitives_with_copies(primitives, vec![hull]).expect("a lens is a model")
}
