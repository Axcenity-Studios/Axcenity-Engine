//! A **PedestrianSignal**: a 16 inch pedestrian head (the raised hand in
//! Portland orange and the walking person in lunar white, with a
//! countdown of the seconds left to cross) on its own aluminium post or
//! clamped to a pole, with a push button and its sign 42 inches up.
//!
//! Its `Position` is its post's foot (or the pole's middle on the
//! ground); its head looks along -Z, across the street to whoever waits
//! on the far side, and the push button faces +X, its arrow along the
//! crosswalk. It shows WALK with the TrafficSignal it follows (`Signal`,
//! the one for traffic going the same way) for `WalkTime` seconds, then
//! the flashing hand counting down to the end of the green, then the
//! steady hand. Its lamps are MeshParts switched between shared models,
//! as a traffic signal's are.

use std::sync::Arc;

use axcenity_assets::{Assets, Image, Model, ModelMaterial, Primitive};
use axcenity_core::{ClassName, Color3, EnumItem, InstanceId, Material, Value, World};
use glam::{Vec2, Vec3};

use super::{
    Head, HeadAt, State, Timing, box_points, item, number, nut, prism, quad, rounded, tube,
};
use crate::signs::canvas::{Canvas, Rgb, rect};
use crate::signs::{INCH, Mesh, aluminium, galvanized};
use crate::{
    NEXT_MODEL, Outcome, add_instance, add_result, orientation_from_rotation,
    rotation_from_orientation, v3, vector3,
};

/// The properties that only say what it shows.
pub(crate) const RUNNING: [&str; 4] = ["Signal", "WalkTime", "Mode", "Light"];

/// Its housing: 18.5 inches square, 7 deep.
const HOUSING: f32 = 18.5;
const DEPTH: f32 = 7.0;
/// The lens: 16 inches square.
const LENS: f32 = 16.0;
/// A post's top, inches: the head sits on it, its bottom 8 feet up.
const POST_TOP: f32 = 96.0;
/// The push button's height, inches (an accessible reach).
const BUTTON: f32 = 42.0;
/// The pole it's clamped to: a mast arm pole 8 feet up, inches.
const POLE: f32 = 5.5;

/// Portland orange and lunar white, sRGB.
const HAND: Rgb = [1.0, 0.45, 0.05];
const PERSON: Rgb = [0.95, 0.95, 0.9];

/// What holds it up (`Mount`, `Enum.PedestrianSignalMount`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkMount {
    /// Its own 4.5 inch aluminium post, the head on its top.
    Post,
    /// Clamped to the pole whose middle is at its Position (a traffic
    /// signal's or a light's).
    Pole,
}

/// What it does (`Mode`, `Enum.PedestrianSignalMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkMode {
    Follow,
    Manual,
    Dark,
}

/// What it shows (`Light`, `Enum.PedestrianSignalLight`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalkLight {
    Walk,
    FlashingDontWalk,
    DontWalk,
}

impl WalkLight {
    fn named(name: &str) -> WalkLight {
        match name {
            "Walk" => WalkLight::Walk,
            "FlashingDontWalk" => WalkLight::FlashingDontWalk,
            _ => WalkLight::DontWalk,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            WalkLight::Walk => "Walk",
            WalkLight::FlashingDontWalk => "FlashingDontWalk",
            WalkLight::DontWalk => "DontWalk",
        }
    }
}

/// What the head shows at one moment: its symbol lit (or none), and the
/// countdown's number (or none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub walk: Option<WalkLight>,
    pub countdown: Option<u32>,
}

/// A PedestrianSignal's settings for what it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WalkTiming {
    pub mode: WalkMode,
    pub light: WalkLight,
    pub walk: f64,
}

impl WalkTiming {
    pub fn of(instance: &axcenity_core::Instance) -> WalkTiming {
        WalkTiming {
            mode: match item(instance, "Mode").as_str() {
                "Manual" => WalkMode::Manual,
                "Dark" => WalkMode::Dark,
                _ => WalkMode::Follow,
            },
            light: WalkLight::named(&item(instance, "Light")),
            walk: number(instance, "WalkTime", 7.0).clamp(0.0, 600.0),
        }
    }

    /// What it shows `now`, following `signal` (its timing) when it
    /// follows one.
    pub fn shown(&self, signal: Option<&Timing>, now: f64) -> Shown {
        match self.mode {
            WalkMode::Dark => Shown {
                walk: None,
                countdown: None,
            },
            WalkMode::Manual => Shown {
                walk: Some(self.light),
                countdown: None,
            },
            WalkMode::Follow => {
                let Some(signal) = signal else {
                    return Shown {
                        walk: Some(WalkLight::DontWalk),
                        countdown: None,
                    };
                };
                match signal.state(now) {
                    // Signals flashing or dark: pedestrian heads are dark.
                    State::Flashing(_) | State::Dark => Shown {
                        walk: None,
                        countdown: None,
                    },
                    State::Steady(super::Light::Green) if signal.mode == super::Mode::Cycle => {
                        let cycle = signal.green + signal.yellow + signal.red;
                        let at = (now - signal.offset).rem_euclid(cycle.max(1e-6));
                        // WalkLight, then the flashing hand until the yellow:
                        // the yellow and red are the buffer after it.
                        let walk = self.walk.min(signal.green);
                        if at < walk {
                            Shown {
                                walk: Some(WalkLight::Walk),
                                countdown: None,
                            }
                        } else {
                            Shown {
                                walk: Some(WalkLight::FlashingDontWalk),
                                countdown: Some((signal.green - at).ceil().max(0.0) as u32),
                            }
                        }
                    }
                    State::Steady(super::Light::Green) => Shown {
                        walk: Some(WalkLight::Walk),
                        countdown: None,
                    },
                    State::Steady(_) => Shown {
                        walk: Some(WalkLight::DontWalk),
                        countdown: None,
                    },
                }
            }
        }
    }
}

/// A PedestrianSignal's settings for what it looks like.
#[derive(Clone, Debug, PartialEq)]
pub struct WalkSettings {
    pub mount: WalkMount,
    pub countdown: bool,
    pub button: bool,
    /// The push button's arrow points to the reader's left.
    pub arrow_left: bool,
    /// sRGB.
    pub housing: [f32; 3],
}

impl WalkSettings {
    pub fn of(instance: &axcenity_core::Instance) -> WalkSettings {
        let flag = |name: &str, or: bool| match instance.property(name) {
            Some(Value::Bool(on)) => *on,
            _ => or,
        };
        let housing = instance
            .property("HousingColor")
            .and_then(Value::as_color3)
            .unwrap_or(Color3::new(0.06, 0.06, 0.06));
        WalkSettings {
            mount: match item(instance, "Mount").as_str() {
                "Pole" => WalkMount::Pole,
                _ => WalkMount::Post,
            },
            countdown: flag("Countdown", true),
            button: flag("Button", true),
            arrow_left: item(instance, "ButtonArrow") == "Left",
            housing: [housing.r, housing.g, housing.b],
        }
    }
}

/// The head, as a traffic signal's heads are placed: its back's middle.
fn head_at(settings: &WalkSettings) -> HeadAt {
    let (y, z) = match settings.mount {
        WalkMount::Post => (POST_TOP + 4.0 + HOUSING / 2.0, DEPTH / 2.0),
        WalkMount::Pole => (POST_TOP + HOUSING / 2.0, -(POLE + 1.5)),
    };
    HeadAt {
        head: Head::Through,
        back: Vec3::new(0.0, y * INCH, z * INCH),
    }
}

/// Where the push button's face is, in the model: its middle, facing
/// +X.
fn button_at(settings: &WalkSettings) -> Vec3 {
    let r = match settings.mount {
        WalkMount::Post => 2.25,
        WalkMount::Pole => POLE,
    };
    Vec3::new((r + 2.5) * INCH, BUTTON * INCH, 0.0)
}

/// One pedestrian head's lamp parts.
pub(super) struct WalkRig {
    symbol: InstanceId,
    countdown: Option<InstanceId>,
    side_by_side: bool,
    shown: Option<Shown>,
}

/// A PedestrianSignal: its post and head (one MeshPart, `Signal`), its
/// symbol lamp and countdown, and its push button with its prompt.
pub(crate) fn make_walk_signal(
    world: &mut World,
    assets: &Assets,
    id: InstanceId,
    signals: &mut super::Signals,
) -> Outcome {
    let Some(instance) = world.get(id) else {
        return (Vec::new(), Vec::new(), None);
    };
    let settings = WalkSettings::of(instance);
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
    let model = match walk_model(&settings) {
        Ok(model) => model,
        Err(why) => {
            return (
                Vec::new(),
                Vec::new(),
                Some(format!(
                    "The PedestrianSignal `{name}` can't be made: {why}."
                )),
            );
        }
    };
    let turn = rotation_from_orientation(orientation);
    let orientation = Value::Vector3(orientation_from_rotation(turn));
    let place = |at: Vec3| Value::Vector3(vector3(position + turn * at));
    let model_id = format!(
        ":runtime/signal{}.glb",
        NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let (center, size) = (Vec3::from(model.center), Vec3::from(model.size));
    assets.insert(&model_id, model);
    let mut results: Vec<InstanceId> = add_result(
        world,
        id,
        "Signal",
        vec![
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(model_id.clone())),
            ("Position", place(center)),
            ("Orientation", orientation.clone()),
            ("Size", Value::Vector3(vector3(size))),
            ("CanCollide", can_collide.clone()),
        ],
    )
    .into_iter()
    .collect();
    let head = head_at(&settings);
    let lamp = |world: &mut World, name: &str, mesh: String, middle: Vec2| {
        let model = assets.model_blocking(&mesh)?;
        let at = head.at(middle.x, middle.y, DEPTH + 0.05) + Vec3::from(model.center);
        add_result(
            world,
            id,
            name,
            vec![
                ("Anchored", Value::Bool(true)),
                ("MeshId", Value::String(mesh)),
                ("Position", place(at)),
                ("Orientation", orientation.clone()),
                ("Size", Value::Vector3(vector3(Vec3::from(model.size)))),
                ("CanCollide", Value::Bool(false)),
                ("CastShadow", Value::Bool(false)),
            ],
        )
    };
    let side_by_side = !settings.countdown;
    let symbol_middle = if side_by_side {
        Vec2::ZERO
    } else {
        // The reader's left half.
        Vec2::new(-LENS / 4.0, 0.0)
    };
    let symbol = lamp(
        world,
        "SymbolLamp",
        signals.walk_model(side_by_side, None),
        symbol_middle,
    );
    let countdown = if settings.countdown {
        lamp(
            world,
            "CountdownLamp",
            signals.countdown_model(None),
            Vec2::new(LENS / 4.0, 0.0),
        )
    } else {
        None
    };
    results.extend(symbol);
    results.extend(countdown);
    if settings.button {
        let button_id = format!(
            ":runtime/signal{}.glb",
            NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        let button = assets.insert(&button_id, button_model());
        let at = button_at(&settings) + Vec3::from(button.center);
        if let Some(part) = add_result(
            world,
            id,
            "PushButton",
            vec![
                ("Anchored", Value::Bool(true)),
                ("MeshId", Value::String(button_id)),
                ("Position", place(at)),
                ("Orientation", orientation.clone()),
                ("Size", Value::Vector3(vector3(Vec3::from(button.size)))),
                ("CanCollide", Value::Bool(false)),
            ],
        ) {
            add_instance(
                world,
                part,
                ClassName::ProximityPrompt,
                "Prompt",
                vec![
                    ("ActionText", Value::String("Push".to_owned())),
                    ("ObjectText", Value::String("Push button".to_owned())),
                    ("MaxActivationDistance", Value::Number(6.0)),
                ],
            );
            results.push(part);
        }
    }
    if let Some(symbol) = symbol {
        signals.walk_rig(
            id,
            WalkRig {
                symbol,
                countdown,
                side_by_side,
                shown: None,
            },
        );
    } else {
        signals.forget(id);
    }
    (results, vec![model_id], None)
}

impl super::Signals {
    /// Lights each pedestrian head for `now`.
    pub(super) fn run_walks(&mut self, world: &mut World, now: f64, report: bool) {
        let on = super::flash_on(now);
        let ids: Vec<InstanceId> = self.walks.keys().copied().collect();
        for id in ids {
            let Some(instance) = world.get(id) else {
                continue;
            };
            let timing = WalkTiming::of(instance);
            let followed = instance
                .property("Signal")
                .and_then(Value::as_instance)
                .and_then(|signal| world.get(signal))
                .filter(|signal| signal.class() == ClassName::TrafficSignal)
                .map(Timing::of);
            let mut shown = timing.shown(followed.as_ref(), now);
            if report
                && timing.mode == WalkMode::Follow
                && let Some(walk) = shown.walk
                && item(instance, "Light") != walk.name()
            {
                let _ = world.set_property(
                    id,
                    "Light",
                    Value::EnumItem(EnumItem {
                        enum_name: "PedestrianSignalLight".to_owned(),
                        item: walk.name().to_owned(),
                    }),
                );
            }
            if shown.walk == Some(WalkLight::FlashingDontWalk) && !on {
                shown.walk = None;
            }
            let Some(rig) = self.walks.get(&id) else {
                continue;
            };
            if rig.shown == Some(shown) {
                continue;
            }
            let (symbol, countdown, side_by_side) = (rig.symbol, rig.countdown, rig.side_by_side);
            let mesh = self.walk_model(side_by_side, shown.walk);
            let _ = world.set_property(symbol, "MeshId", Value::String(mesh));
            if let Some(part) = countdown {
                let mesh = self.countdown_model(shown.countdown);
                let _ = world.set_property(part, "MeshId", Value::String(mesh));
            }
            if let Some(rig) = self.walks.get_mut(&id) {
                rig.shown = Some(shown);
            }
        }
    }

    fn walk_model_named(&self, side_by_side: bool, walk: Option<WalkLight>) -> String {
        format!(
            ":runtime/signal-walk-{}-{}.glb",
            if side_by_side { "side" } else { "over" },
            match walk {
                Some(WalkLight::Walk) => "walk",
                Some(_) => "hand",
                None => "dark",
            }
        )
    }

    fn walk_model(&mut self, side_by_side: bool, walk: Option<WalkLight>) -> String {
        let name = self.walk_model_named(side_by_side, walk);
        self.ensure(&name, || walk_lens(side_by_side, walk));
        name
    }

    fn countdown_model(&mut self, count: Option<u32>) -> String {
        let name = countdown_name(count);
        self.ensure(&name, || countdown_lens(count));
        name
    }
}

fn countdown_name(count: Option<u32>) -> String {
    match count {
        Some(n) => format!(":runtime/signal-countdown-{}.glb", n.min(99)),
        None => ":runtime/signal-countdown-dark.glb".to_owned(),
    }
}

/// A flat lens `w` by `h` inches, its back's middle at the origin, facing
/// -Z, showing `picture` (lit `glow` times as bright as white where it
/// shows, or dim).
fn flat_lens(w: f32, h: f32, picture: Arc<Image>, lit: bool) -> Model {
    let mut mesh = Mesh::default();
    let (x, y) = (w / 2.0 * INCH, h / 2.0 * INCH);
    // The reader's right is -X.
    quad(
        &mut mesh,
        [
            Vec3::new(x, -y, -0.1 * INCH),
            Vec3::new(-x, -y, -0.1 * INCH),
            Vec3::new(-x, y, -0.1 * INCH),
            Vec3::new(x, y, -0.1 * INCH),
        ],
        [-Vec3::Z; 4],
        [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        -Vec3::Z,
    );
    // A back, so the lens has depth: a model flat in Z is drawn
    // squashed to nothing.
    quad(
        &mut mesh,
        [
            Vec3::new(x, -y, 0.1 * INCH),
            Vec3::new(-x, -y, 0.1 * INCH),
            Vec3::new(-x, y, 0.1 * INCH),
            Vec3::new(x, y, 0.1 * INCH),
        ],
        [Vec3::Z; 4],
        [[0.0, 0.0]; 4],
        Vec3::Z,
    );
    let material = if lit {
        ModelMaterial {
            name: "SignalLensLit".to_owned(),
            base_color: [0.3, 0.3, 0.3, 1.0],
            metalness: 0.0,
            roughness: 0.35,
            emissive: [super::GLOW; 3],
            emissive_texture: Some(picture.clone()),
            base_color_texture: Some(picture),
            ..ModelMaterial::default()
        }
    } else {
        ModelMaterial {
            name: "SignalLensDark".to_owned(),
            base_color: [0.1, 0.1, 0.1, 1.0],
            metalness: 0.0,
            roughness: 0.2,
            base_color_texture: Some(picture),
            ..ModelMaterial::default()
        }
    };
    let primitives: Vec<Primitive> = mesh.primitive(material).into_iter().collect();
    let hull = vec![[-x, -y, -0.1 * INCH], [x, y, 0.1 * INCH]];
    Model::from_primitives_with_copies(primitives, vec![hull]).expect("a lens is a model")
}

/// A raised hand, its palm's middle at `at`, `scale` times a 10 inch
/// one.
fn hand(c: &mut Canvas, at: Vec2, scale: f32, color: Rgb) {
    let p = |x: f32, y: f32| at + Vec2::new(x, y) * scale;
    // The palm, then four fingers and the thumb.
    c.fill(
        &[crate::signs::canvas::rounded(
            &rect(p(-2.2, -3.6), p(2.2, 1.0)),
            0.9 * scale,
        )],
        &[],
        color,
    );
    for (x, top) in [(-1.65, 4.3), (-0.55, 4.9), (0.55, 4.7), (1.65, 3.9)] {
        c.stroke(&[p(x, 0.5), p(x, top)], 0.95 * scale, true, color);
    }
    c.stroke(
        &[p(-2.0, -1.6), p(-3.1, 0.4), p(-3.5, 1.6)],
        1.0 * scale,
        true,
        color,
    );
    c.fill(&[rect(p(-2.0, -4.8), p(2.0, -3.2))], &[], color);
}

/// The symbol lens's picture: the hand and the person (overlaid on an 8
/// inch half, or side by side on the whole lens), `walk` lit.
fn walk_picture(side_by_side: bool, walk: Option<WalkLight>, lit: bool) -> Arc<Image> {
    let w = if side_by_side { LENS } else { LENS / 2.0 };
    let mut c = Canvas::new(Vec2::new(w, LENS), 256, [0.0; 3]);
    let dim = |color: Rgb| color.map(|v| v * 0.13);
    let (hand_at, person_at) = if side_by_side {
        (Vec2::new(-4.0, 0.0), Vec2::new(4.0, 0.0))
    } else {
        (Vec2::ZERO, Vec2::ZERO)
    };
    let hand_lit = lit
        && matches!(
            walk,
            Some(WalkLight::DontWalk | WalkLight::FlashingDontWalk)
        );
    let person_lit = lit && walk == Some(WalkLight::Walk);
    // Unlit, both outlines show faintly through the lens.
    let draw_hand =
        |c: &mut Canvas| hand(c, hand_at, 1.25, if hand_lit { HAND } else { dim(HAND) });
    let draw_person = |c: &mut Canvas| {
        crate::signs::faces::walker(
            c,
            person_at,
            0.55,
            false,
            if person_lit { PERSON } else { dim(PERSON) },
        )
    };
    // Overlaid: the lit one drawn last.
    if person_lit {
        draw_hand(&mut c);
        draw_person(&mut c);
    } else {
        draw_person(&mut c);
        draw_hand(&mut c);
    }
    Arc::new(c.image())
}

fn walk_lens(side_by_side: bool, walk: Option<WalkLight>) -> Model {
    let w = if side_by_side { LENS } else { LENS / 2.0 };
    flat_lens(
        w,
        LENS,
        walk_picture(side_by_side, walk, walk.is_some()),
        walk.is_some(),
    )
}

/// A digit's seven segments (a to g), lit for each digit.
const SEGMENTS: [[bool; 7]; 10] = [
    [true, true, true, true, true, true, false],
    [false, true, true, false, false, false, false],
    [true, true, false, true, true, false, true],
    [true, true, true, true, false, false, true],
    [false, true, true, false, false, true, true],
    [true, false, true, true, false, true, true],
    [true, false, true, true, true, true, true],
    [true, true, true, false, false, false, false],
    [true, true, true, true, true, true, true],
    [true, true, true, true, false, true, true],
];

/// A digit's segments, its middle at `at`, `h` inches tall.
fn digit(c: &mut Canvas, at: Vec2, h: f32, which: Option<usize>, lit: Rgb, dim: Rgb) {
    let w = h * 0.42;
    let t = h * 0.12;
    let (hw, hh) = (w / 2.0, h / 2.0);
    let bars: [(Vec2, Vec2); 7] = [
        (Vec2::new(-hw, hh), Vec2::new(hw, hh)),
        (Vec2::new(hw, hh), Vec2::new(hw, 0.0)),
        (Vec2::new(hw, 0.0), Vec2::new(hw, -hh)),
        (Vec2::new(-hw, -hh), Vec2::new(hw, -hh)),
        (Vec2::new(-hw, 0.0), Vec2::new(-hw, -hh)),
        (Vec2::new(-hw, hh), Vec2::new(-hw, 0.0)),
        (Vec2::new(-hw, 0.0), Vec2::new(hw, 0.0)),
    ];
    for (k, (a, b)) in bars.into_iter().enumerate() {
        let on = which.is_some_and(|d| SEGMENTS[d][k]);
        let along = (b - a).normalize() * (t * 0.7);
        c.stroke(
            &[at + a + along, at + b - along],
            t,
            false,
            if on { lit } else { dim },
        );
    }
}

/// The countdown's half of the lens: `count` in two digits, or dark.
fn countdown_lens(count: Option<u32>) -> Model {
    let w = LENS / 2.0;
    let mut c = Canvas::new(Vec2::new(w, LENS), 256, [0.0; 3]);
    let dim = HAND.map(|v| v * 0.1);
    let n = count.map(|n| n.min(99) as usize);
    let tens = n.filter(|&n| n >= 10).map(|n| n / 10);
    let ones = n.map(|n| n % 10);
    digit(&mut c, Vec2::new(-2.05, 0.0), 7.0, tens, HAND, dim);
    digit(&mut c, Vec2::new(2.05, 0.0), 7.0, ones, HAND, dim);
    flat_lens(w, LENS, Arc::new(c.image()), count.is_some())
}

/// The push button with its sign, its face's middle at the origin facing
/// +X: a housing, the round button and the R10-3 sign above it.
fn button_model() -> Model {
    {
        {
            let mut housing = Mesh::default();
            let mut face = Mesh::default();
            // The housing on the pole's side: 2.5 out, 4.5 across, 6 up.
            housing.cuboid(
                Vec3::new(-1.25 * INCH, 0.0, 0.0),
                [Vec3::X, Vec3::Y, Vec3::Z],
                [1.25 * INCH, 3.0 * INCH, 2.25 * INCH],
            );
            // The button, 2 inches across, standing out half an inch.
            let mut button = Mesh::default();
            tube(
                &mut button,
                &[
                    (Vec3::new(0.0, -0.6 * INCH, 0.0), 1.0 * INCH),
                    (Vec3::new(0.5 * INCH, -0.6 * INCH, 0.0), 0.9 * INCH),
                ],
                20,
                Vec3::Y,
                4.0 * INCH,
            );
            // The sign above it, 9 by 12 inches, its face toward +X.
            let (sw, sh) = (9.0, 12.0);
            let bottom = 3.5;
            let plate = Vec3::new(0.15 * INCH, (bottom + sh / 2.0) * INCH, 0.0);
            let canvas = button_sign();
            let uv = canvas.uv_map();
            // Reader's right is -Z for a face toward +X.
            let corners = [
                (-sw / 2.0, -sh / 2.0),
                (sw / 2.0, -sh / 2.0),
                (sw / 2.0, sh / 2.0),
                (-sw / 2.0, sh / 2.0),
            ];
            let at = |x: f32, y: f32| plate + Vec3::new(0.0, y * INCH, -x * INCH);
            quad(
                &mut face,
                corners.map(|(x, y)| at(x, y)),
                [Vec3::X; 4],
                corners.map(|(x, y)| uv.at(Vec2::new(x, y))),
                Vec3::X,
            );
            housing.cuboid(
                plate - Vec3::X * 0.1 * INCH,
                [Vec3::X, Vec3::Y, Vec3::Z],
                [0.08 * INCH, sh / 2.0 * INCH, sw / 2.0 * INCH],
            );
            let mut primitives = Vec::new();
            primitives.extend(housing.primitive(aluminium()));
            primitives.extend(button.primitive(ModelMaterial {
                name: "PushButton".to_owned(),
                base_color: [0.55, 0.55, 0.57, 1.0],
                metalness: 1.0,
                roughness: 0.3,
                ..ModelMaterial::default()
            }));
            primitives.extend(face.primitive(ModelMaterial {
                name: "RoadSignSheeting".to_owned(),
                base_color: [1.0; 4],
                roughness: 0.42,
                base_color_texture: Some(Arc::new(canvas.image())),
                retroreflection: 1.0,
                ..ModelMaterial::default()
            }));
            let pieces = vec![box_points(
                Vec3::new(-1.25 * INCH, 4.0 * INCH, 0.0),
                Vec3::new(1.4 * INCH, 10.0 * INCH, 4.5 * INCH),
            )];
            Model::from_primitives_with_copies(primitives, pieces)
                .expect("a push button is a model")
        }
    }
}

/// The R10-3 sign: PUSH BUTTON FOR, the walking person, and an arrow
/// along the crosswalk (drawn pointing right; the model turns it).
fn button_sign() -> Canvas {
    use crate::signs::faces::{BLACK, WHITE};
    let (w, h) = (9.0, 12.0);
    let mut c = Canvas::new(Vec2::new(w, h), 256, WHITE);
    let border = crate::signs::canvas::rounded(
        &rect(
            Vec2::new(-w / 2.0 + 0.3, -h / 2.0 + 0.3),
            Vec2::new(w / 2.0 - 0.3, h / 2.0 - 0.3),
        ),
        0.6,
    );
    let inner = crate::signs::canvas::inset(&border, 0.3);
    c.fill(&[border], &[inner], BLACK);
    c.text("PUSH BUTTON", Vec2::new(0.0, 4.0), 0.95, 7.6, BLACK);
    c.text("FOR", Vec2::new(0.0, 2.6), 0.95, 7.6, BLACK);
    crate::signs::faces::walker(&mut c, Vec2::new(0.0, -0.6), 0.16, false, BLACK);
    // The arrow along the crosswalk.
    c.stroke(
        &[Vec2::new(-3.0, -4.0), Vec2::new(2.2, -4.0)],
        0.6,
        false,
        BLACK,
    );
    c.fill(
        &[vec![
            Vec2::new(3.4, -4.0),
            Vec2::new(1.8, -3.0),
            Vec2::new(1.8, -5.0),
        ]],
        &[],
        BLACK,
    );
    c
}

/// The post (or the pole's clamp), the head's housing and its hood.
fn walk_model(settings: &WalkSettings) -> Result<Model, String> {
    let mut housing = Mesh::default();
    let mut metal = Mesh::default();
    let mut steel = Mesh::default();
    let mut concrete = Mesh::default();
    let mut pieces = Vec::new();
    let head = head_at(settings);
    match settings.mount {
        WalkMount::Post => {
            concrete.cuboid(
                Vec3::new(0.0, (3.0 * INCH - 1.0) / 2.0, 0.0),
                [Vec3::X, Vec3::Y, Vec3::Z],
                [9.0 * INCH, (3.0 * INCH + 1.0) / 2.0, 9.0 * INCH],
            );
            // A small cast base, the post and the slipfitter on its top.
            tube(
                &mut metal,
                &[
                    (Vec3::new(0.0, 3.0 * INCH, 0.0), 5.0 * INCH),
                    (Vec3::new(0.0, 9.0 * INCH, 0.0), 3.6 * INCH),
                    (Vec3::new(0.0, 12.0 * INCH, 0.0), 2.6 * INCH),
                ],
                16,
                Vec3::Z,
                4.0 * INCH,
            );
            for (x, z) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                nut(
                    &mut steel,
                    Vec3::new(x * 3.8 * INCH, 4.0 * INCH, z * 3.8 * INCH),
                    Vec3::Y,
                    1.0,
                    0.7,
                );
            }
            tube(
                &mut metal,
                &[
                    (Vec3::new(0.0, 12.0 * INCH, 0.0), 2.25 * INCH),
                    (Vec3::new(0.0, POST_TOP * INCH, 0.0), 2.25 * INCH),
                ],
                16,
                Vec3::Z,
                4.0 * INCH,
            );
            tube(
                &mut metal,
                &[
                    (Vec3::new(0.0, (POST_TOP - 1.0) * INCH, 0.0), 2.7 * INCH),
                    (Vec3::new(0.0, (POST_TOP + 4.0) * INCH, 0.0), 2.7 * INCH),
                ],
                16,
                Vec3::Z,
                4.0 * INCH,
            );
            pieces.push(box_points(
                Vec3::new(0.0, POST_TOP / 2.0 * INCH, 0.0),
                Vec3::new(5.0 * INCH, POST_TOP / 2.0 * INCH, 5.0 * INCH),
            ));
        }
        WalkMount::Pole => {
            // A clamshell bracket: bands round the pole, arms to the
            // head's back.
            for y in [-HOUSING / 2.0 + 3.0, HOUSING / 2.0 - 3.0] {
                let at = head.at(0.0, y, 0.0);
                tube(
                    &mut steel,
                    &[
                        (Vec3::new(0.0, at.y - 1.0 * INCH, 0.0), (POLE + 0.3) * INCH),
                        (Vec3::new(0.0, at.y + 1.0 * INCH, 0.0), (POLE + 0.3) * INCH),
                    ],
                    16,
                    Vec3::Z,
                    4.0 * INCH,
                );
                steel.cuboid(
                    Vec3::new(0.0, at.y, at.z / 2.0 - POLE * INCH / 2.0),
                    [Vec3::X, Vec3::Y, Vec3::Z],
                    [
                        1.0 * INCH,
                        0.75 * INCH,
                        (at.z.abs() - POLE * INCH) / 2.0 + 0.3 * INCH,
                    ],
                );
            }
        }
    }
    if settings.button {
        let at = button_at(settings);
        // Its bands round the post or pole.
        let r = match settings.mount {
            WalkMount::Post => 2.25,
            WalkMount::Pole => POLE,
        };
        for y in [-2.0, 2.0] {
            tube(
                &mut steel,
                &[
                    (
                        Vec3::new(0.0, at.y + (y - 0.5) * INCH, 0.0),
                        (r + 0.2) * INCH,
                    ),
                    (
                        Vec3::new(0.0, at.y + (y + 0.5) * INCH, 0.0),
                        (r + 0.2) * INCH,
                    ),
                ],
                16,
                Vec3::Z,
                4.0 * INCH,
            );
        }
    }
    // The housing, its door's frame round the lens, and the hood over it.
    let outline = rounded(HOUSING, HOUSING, 1.5);
    prism(&mut housing, &head, Vec2::ZERO, &outline, 0.0, DEPTH, None);
    let hood = 6.0;
    let half = HOUSING / 2.0;
    for (center, half_size) in [
        (Vec2::new(0.0, half - 0.06), Vec2::new(half, 0.06)),
        (Vec2::new(half - 0.06, 0.0), Vec2::new(0.06, half)),
        (Vec2::new(-half + 0.06, 0.0), Vec2::new(0.06, half)),
    ] {
        let middle = head.at(center.x, center.y, DEPTH + hood / 2.0);
        housing.cuboid(
            middle,
            [Vec3::X, Vec3::Y, Vec3::Z],
            [half_size.x * INCH, half_size.y * INCH, hood / 2.0 * INCH],
        );
    }
    let mut hull = Vec::new();
    for x in [-half, half] {
        for y in [-half, half] {
            for out in [0.0, DEPTH + hood] {
                hull.push(head.at(x, y, out).to_array());
            }
        }
    }
    pieces.push(hull);
    let shell = crate::sketch::material_look(
        Material::Plastic,
        Color3::new(
            settings.housing[0],
            settings.housing[1],
            settings.housing[2],
        ),
    );
    let mut primitives = Vec::new();
    primitives.extend(housing.primitive(shell));
    primitives.extend(metal.primitive(aluminium()));
    primitives.extend(steel.primitive(galvanized()));
    primitives.extend(concrete.primitive(crate::sketch::material_look(
        Material::Concrete,
        Color3::new(0.62, 0.61, 0.58),
    )));
    Model::from_primitives_with_copies(primitives, pieces).map_err(|err| format!("{err:?}"))
}
