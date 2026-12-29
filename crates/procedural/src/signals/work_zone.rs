//! A **WorkZoneDevice**: one of the devices that guide traffic through
//! road works (MUTCD Part 6), at its real size: a 28 inch cone with its
//! two white bands, an 18 inch cone, a 42 inch channelizer cone, a
//! tubular marker, a drum, a Type II or Type III barricade (the Type III
//! with its ROAD CLOSED sign), a folding plastic barricade, a solar
//! hazard beacon or a temporary rumble strip. Its plastic carries a
//! season's road grime and scuffs near its foot.
//!
//! Its `Position` is the ground under its middle; its front (the side
//! traffic sees) looks along -Z. White bands and barricade rails are
//! retroreflective sheeting; a barricade's orange stripes slope down
//! toward the side traffic passes (`PassSide`). Drums and barricades can
//! carry warning lights (`WarningLight`), flashing or steady; a hazard
//! beacon always has its lamp. The lamps are MeshParts switched between
//! the traffic signals' shared yellow lens models by `run_signals`, on
//! the signals' clock, so every flashing light flashes together.

use std::sync::{Arc, OnceLock};

use axcenity_assets::{Assets, Image, Model, ModelMaterial};
use axcenity_core::{Color3, InstanceId, Material, Value, World};
use glam::{Vec2, Vec3};

use super::cabinet::{block, rod};
use super::{Head, HeadAt, Lamp, box_points, flash_on, item, number, quad, tube, visor};
use crate::signs::canvas::{self, Canvas, Rgb, UvMap, rect};
use crate::signs::faces::{self, Kind, Plaque, Spec};
use crate::signs::finish::hash;
use crate::signs::{INCH, Mesh, aluminium, galvanized};
use crate::{
    NEXT_MODEL, Outcome, add_result, orientation_from_rotation, rotation_from_orientation, v3,
    vector3,
};

/// Which device it is (`Device`, `Enum.WorkZoneDeviceKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    /// 28 inches, two white bands (6 inches and 4) near its top.
    Cone,
    /// 18 inches, plain orange (daytime, low speeds).
    SmallCone,
    /// 42 inches, two white and two orange stripes, a handle on top.
    ChannelizerCone,
    /// A 42 inch tube on a rubber base, two 3 inch white bands.
    TubularMarker,
    /// 36 by 18 inches, two white and three orange stripes, on a
    /// rubber ring.
    Drum,
    /// Two striped rails on a folding steel A-frame.
    TypeIIBarricade,
    /// Three striped rails on posts and skids, across a closed road.
    TypeIIIBarricade,
    /// A moulded plastic A-frame: on each leaf a striped band over two
    /// windows, a handle on its ridge.
    FoldingBarricade,
    /// A 12 inch amber lamp on a post with its solar panel.
    HazardBeacon,
    /// An 11 foot rubber strip across a lane.
    RumbleStrip,
    /// A Type C arrow board: a 96 by 48 inch panel of amber lamps on a
    /// two-post frame over a two-wheel trailer, its bottom 7 feet up.
    ArrowBoard,
    /// A 48 inch roll-up fabric sign on a spring stand.
    RollUpSign,
    /// A portable changeable message sign: three lines of eight 18 inch
    /// amber LED characters on a trailer, one message or two in turn.
    MessageBoard,
    /// A radar speed trailer: SPEED LIMIT over YOUR SPEED over the speed
    /// in 18 inch LED digits, flashing when it's over the limit.
    SpeedTrailer,
}

impl Device {
    fn named(name: &str) -> Device {
        match name {
            "SmallCone" => Device::SmallCone,
            "ChannelizerCone" => Device::ChannelizerCone,
            "TubularMarker" => Device::TubularMarker,
            "Drum" => Device::Drum,
            "TypeIIBarricade" => Device::TypeIIBarricade,
            "TypeIIIBarricade" => Device::TypeIIIBarricade,
            "FoldingBarricade" => Device::FoldingBarricade,
            "HazardBeacon" => Device::HazardBeacon,
            "RumbleStrip" => Device::RumbleStrip,
            "ArrowBoard" => Device::ArrowBoard,
            "RollUpSign" => Device::RollUpSign,
            "MessageBoard" => Device::MessageBoard,
            "SpeedTrailer" => Device::SpeedTrailer,
            _ => Device::Cone,
        }
    }

    /// Every device, in the order of the enum.
    #[cfg(test)]
    pub const ALL: [Device; 14] = [
        Device::Cone,
        Device::SmallCone,
        Device::ChannelizerCone,
        Device::TubularMarker,
        Device::Drum,
        Device::TypeIIBarricade,
        Device::TypeIIIBarricade,
        Device::FoldingBarricade,
        Device::HazardBeacon,
        Device::RumbleStrip,
        Device::ArrowBoard,
        Device::RollUpSign,
        Device::MessageBoard,
        Device::SpeedTrailer,
    ];

    /// How tall it stands, inches (to its top, lamps left out).
    #[cfg(test)]
    pub fn height(self) -> f32 {
        match self {
            Device::Cone => 28.0,
            Device::SmallCone => 18.0,
            Device::ChannelizerCone | Device::TubularMarker => 42.0,
            Device::Drum => 36.0,
            Device::TypeIIBarricade | Device::FoldingBarricade => 40.0,
            Device::TypeIIIBarricade => 62.0,
            Device::HazardBeacon => 82.0,
            Device::RumbleStrip => 0.75,
            Device::ArrowBoard => 132.0,
            // A foot up, then a 48 inch diamond, its rounded corners 65.4
            // apart.
            Device::RollUpSign => 78.4,
            // The solar panel over it.
            Device::MessageBoard => MESSAGE_MIDDLE + MESSAGE_HALF.y + SOLAR_RISE + 8.0,
            Device::SpeedTrailer => SPEED_MIDDLE + SPEED_HALF.y,
        }
    }

    /// Whether it carries warning lights when asked.
    pub fn takes_lights(self) -> bool {
        matches!(
            self,
            Device::Drum
                | Device::TypeIIBarricade
                | Device::TypeIIIBarricade
                | Device::FoldingBarricade
                | Device::HazardBeacon
        )
    }
}

/// Its warning lights (`WarningLight`, `Enum.WorkZoneLight`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarningLight {
    None,
    /// Type A: flashing amber, about once a second.
    Flashing,
    /// Type C: steady amber, for a line of devices along a curve.
    Steady,
}

impl WarningLight {
    fn named(name: &str) -> WarningLight {
        match name {
            "Flashing" => WarningLight::Flashing,
            "Steady" => WarningLight::Steady,
            _ => WarningLight::None,
        }
    }
}

/// What an arrow board shows (`ArrowMode`, `Enum.WorkZoneArrowMode`),
/// toward the side traffic passes (MUTCD 6K.04).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrowMode {
    /// The whole arrow flashing.
    FlashingArrow,
    /// The arrow's shaft lit a third at a time, then its head, then dark.
    SequentialArrow,
    /// Three chevrons lit one after another, then dark.
    SequentialChevron,
    /// An arrow each way, flashing: traffic passes either side.
    DoubleArrow,
    /// The four corner lamps flashing: take care, no lane closed.
    Caution,
}

impl ArrowMode {
    fn named(name: &str) -> ArrowMode {
        match name {
            "SequentialArrow" => ArrowMode::SequentialArrow,
            "SequentialChevron" => ArrowMode::SequentialChevron,
            "DoubleArrow" => ArrowMode::DoubleArrow,
            "Caution" => ArrowMode::Caution,
            _ => ArrowMode::FlashingArrow,
        }
    }
}

/// A WorkZoneDevice's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct DeviceSettings {
    pub device: Device,
    pub light: WarningLight,
    /// Traffic passes on the reader's left (stripes slope down that way).
    pub pass_left: bool,
    /// A Type III barricade's ROAD CLOSED sign.
    pub road_closed: bool,
    pub reflectivity: f32,
    /// What an arrow board shows.
    pub arrow: ArrowMode,
    /// A roll-up sign's face (`Sign`, `Enum.RoadSignKind`).
    pub sign: Kind,
    /// A message board's lines (`Message`, split at `|`), and the second
    /// message it shows in turn (`SecondMessage`), if any.
    pub message: String,
    pub second_message: String,
    /// A speed trailer's limit (`SpeedLimit`) and the speed it shows
    /// (`ShownSpeed`; 0 shows nothing), miles an hour.
    pub speed_limit: u32,
    pub shown_speed: u32,
    /// A SPEED LIMIT sign over a speed trailer's panel (`LimitSign`).
    pub limit_sign: bool,
}

/// `name`'s text, or empty.
fn text(instance: &axcenity_core::Instance, name: &str) -> String {
    instance
        .property(name)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

impl DeviceSettings {
    pub fn of(instance: &axcenity_core::Instance) -> DeviceSettings {
        DeviceSettings {
            device: Device::named(&item(instance, "Device")),
            light: WarningLight::named(&item(instance, "WarningLight")),
            pass_left: item(instance, "PassSide") == "Left",
            road_closed: instance.property("RoadClosed") != Some(&Value::Bool(false)),
            reflectivity: number(instance, "Reflectivity", 1.0).clamp(0.0, 1.0) as f32,
            arrow: ArrowMode::named(&item(instance, "ArrowMode")),
            sign: match item(instance, "Sign").as_str() {
                "" => Kind::RoadWorkAhead,
                name => Kind::named(name),
            },
            message: text(instance, "Message"),
            second_message: text(instance, "SecondMessage"),
            speed_limit: number(instance, "SpeedLimit", 25.0).clamp(5.0, 85.0) as u32,
            shown_speed: number(instance, "ShownSpeed", 0.0).clamp(0.0, 99.0) as u32,
            limit_sign: instance.property("LimitSign") == Some(&Value::Bool(true)),
        }
    }

    /// The lamps it has: none, or whether they're steady.
    fn lamps(&self) -> Option<bool> {
        match (self.device, self.light) {
            // A beacon always has its lamp; it flashes unless it's steady.
            (Device::HazardBeacon, light) => Some(light == WarningLight::Steady),
            (_, WarningLight::None) => None,
            (device, light) if device.takes_lights() => Some(light == WarningLight::Steady),
            _ => None,
        }
    }
}

/// Fluorescent orange and retroreflective white, sRGB.
const ORANGE: [f32; 3] = [1.0, 0.36, 0.04];
const WHITE: Rgb = [0.95, 0.95, 0.93];
/// A warning light's lens against a signal's 12 inch one.
const SMALL_LENS: f32 = 7.0 / 12.0;

/// Where a lamp's lens goes in the model: the middle of its back, units,
/// facing -Z, and how big it is against a signal's lens.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LampAt {
    pub at: Vec3,
    pub scale: f32,
}

/// How long an arrow board takes to show its pattern once, seconds: 37.5
/// flashes a minute (MUTCD 6K.04: 25 to 40).
const ARROW_CYCLE: f64 = 1.6;

/// How long a message board shows each of its two messages, seconds
/// (MUTCD 6K.02: at least two).
const MESSAGE_PHASE: f64 = 2.5;

/// When a work zone lamp is lit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Pattern {
    Steady,
    /// Half of each second, with the signals' flashing lights.
    Flash,
    /// Half of each `ARROW_CYCLE`.
    ArrowFlash,
    /// Step `index` of a sequence of `count` within each `ARROW_CYCLE`:
    /// lit from its step to the last, then all dark for one more step.
    Sequence {
        index: u8,
        count: u8,
    },
    /// The first of two messages: shown for `MESSAGE_PHASE`, then the
    /// second for as long.
    Alternate,
}

impl Pattern {
    pub(crate) fn lit(self, now: f64) -> bool {
        match self {
            Pattern::Steady => true,
            Pattern::Flash => flash_on(now),
            Pattern::ArrowFlash => now.rem_euclid(ARROW_CYCLE) < ARROW_CYCLE / 2.0,
            Pattern::Sequence { index, count } => {
                let step = ARROW_CYCLE / f64::from(count + 1);
                let at = now.rem_euclid(ARROW_CYCLE);
                at >= f64::from(index) * step && at < f64::from(count) * step
            }
            Pattern::Alternate => now.rem_euclid(MESSAGE_PHASE * 2.0) < MESSAGE_PHASE,
        }
    }

    /// Seconds from `now` until it may next change, if it ever does.
    fn wait(self, now: f64) -> Option<f64> {
        let every = match self {
            Pattern::Steady => return None,
            Pattern::Flash => 0.5,
            Pattern::ArrowFlash => ARROW_CYCLE / 2.0,
            Pattern::Sequence { count, .. } => ARROW_CYCLE / f64::from(count + 1),
            Pattern::Alternate => MESSAGE_PHASE,
        };
        Some(every - now.rem_euclid(every))
    }
}

/// One device's warning lamp (or an arrow board's group of lamps), lit
/// each frame by `run_signals`.
pub(crate) struct BeaconLamp {
    part: InstanceId,
    pattern: Pattern,
    dark: String,
    lit: String,
    shown: Option<bool>,
}

/// The meshes a device is gathered in, one a material.
#[derive(Default)]
struct Parts {
    orange: Mesh,
    /// Retroreflective white bands.
    bands: Mesh,
    /// A rail's or panel's own plastic, under its sheeting.
    board: Mesh,
    rubber: Mesh,
    steel: Mesh,
    /// Lamp housings and the beacon's head.
    yellow: Mesh,
    visors: Mesh,
    /// Black, both sides drawn: an arrow board's lamp hoods.
    hoods: Mesh,
    /// A roll-up sign's black vinyl back.
    vinyl: Mesh,
    /// Aluminium: a sign's back, a solar panel's frame.
    metal: Mesh,
    /// The striped sheeting on rails, drawn on `stripes`.
    rails: Mesh,
    stripes: Option<Arc<Image>>,
    /// A sign's face and its picture.
    signs: Vec<(Mesh, Arc<Image>)>,
    /// Solar cells and their picture.
    cells: Option<(Mesh, Arc<Image>)>,
    pieces: Vec<Vec<[f32; 3]>>,
    lamps: Vec<LampAt>,
}

/// The radius `profile` (inches: heights rising, each with its radius)
/// has at `y`.
fn radius_at(profile: &[(f32, f32)], y: f32) -> f32 {
    for pair in profile.windows(2) {
        let ((y0, r0), (y1, r1)) = (pair[0], pair[1]);
        if y <= y1 || std::ptr::eq(&pair[1], profile.last().unwrap()) {
            let t = if y1 > y0 {
                ((y - y0) / (y1 - y0)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return r0 + (r1 - r0) * t;
        }
    }
    profile.first().map_or(0.0, |p| p.1)
}

/// A round body turned on its upright axis through `profile` (inches),
/// orange but for the white `bands` (each a span of heights), which stand
/// a hair proud.
fn lathe(parts: &mut Parts, profile: &[(f32, f32)], bands: &[(f32, f32)], sides: u32) {
    let (bottom, top) = (profile[0].0, profile[profile.len() - 1].0);
    let mut cuts: Vec<f32> = profile.iter().map(|p| p.0).collect();
    for &(lo, hi) in bands {
        cuts.extend([lo, hi].into_iter().filter(|&y| y > bottom && y < top));
    }
    cuts.sort_by(f32::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    let white = |y: f32| bands.iter().any(|&(lo, hi)| y > lo && y < hi);
    let mut start = 0;
    while start + 1 < cuts.len() {
        let banded = white((cuts[start] + cuts[start + 1]) / 2.0);
        let mut end = start + 1;
        while end + 1 < cuts.len() && white((cuts[end] + cuts[end + 1]) / 2.0) == banded {
            end += 1;
        }
        let proud = if banded { 0.04 } else { 0.0 };
        let rings: Vec<(Vec3, f32)> = cuts[start..=end]
            .iter()
            .map(|&y| {
                (
                    Vec3::new(0.0, y, 0.0) * INCH,
                    (radius_at(profile, y) + proud) * INCH,
                )
            })
            .collect();
        let mesh = if banded {
            &mut parts.bands
        } else {
            &mut parts.orange
        };
        tube(mesh, &rings, sides, Vec3::Z, 4.0 * INCH);
        start = end;
    }
}

/// A rail's striped sheeting: white, orange stripes 6 inches wide at 45
/// degrees sloping down toward the side traffic passes, `size` inches.
fn stripes(size: Vec2, pass_left: bool) -> (Arc<Image>, UvMap) {
    let mut canvas = Canvas::new(size, 512, WHITE);
    let (w, h) = (size.x / 2.0 + 1.0, size.y / 2.0 + 1.0);
    let flip = if pass_left { -1.0 } else { 1.0 };
    let mut c = -w - h - 12.0;
    let mut solids = Vec::new();
    while c < w + h + 12.0 {
        // Lines of x + y = c run down to the right.
        let (c0, c1) = (c, c + 6.0);
        let p = |x: f32, y: f32| Vec2::new(x * flip, y);
        solids.push(vec![
            p(c0 + h, -h),
            p(c1 + h, -h),
            p(c1 - h, h),
            p(c0 - h, h),
        ]);
        c += 12.0;
    }
    canvas.fill(&solids, &[], ORANGE);
    let uv = canvas.uv_map();
    (Arc::new(canvas.image()), uv)
}

/// A rail `len` by `tall` inches, its face's middle at `middle`, `right`
/// the reader's right and `up` its up (units of direction): a board an
/// inch thick behind, striped sheeting on its face.
fn rail(parts: &mut Parts, middle: Vec3, right: Vec3, up: Vec3, size: Vec2, uv: &UvMap) {
    let out = right.cross(up).normalize();
    parts.board.cuboid(
        (middle - out * 0.5) * INCH,
        [right, up, out],
        [size.x / 2.0 * INCH, size.y / 2.0 * INCH, 0.5 * INCH],
    );
    let corners = [
        (-size.x / 2.0, -size.y / 2.0),
        (size.x / 2.0, -size.y / 2.0),
        (size.x / 2.0, size.y / 2.0),
        (-size.x / 2.0, size.y / 2.0),
    ];
    let face = middle + out * 0.03;
    quad(
        &mut parts.rails,
        corners.map(|(x, y)| (face + right * x + up * y) * INCH),
        [out; 4],
        corners.map(|(x, y)| uv.at(Vec2::new(x, y))),
        out,
    );
}

/// A warning light (Type A or C) on a bracket standing on `mount`
/// (inches): a yellow housing, its 7 inch lens toward -Z.
fn add_light(parts: &mut Parts, mount: Vec3) {
    rod(&mut parts.steel, mount, mount + Vec3::Y * 3.5, 0.35);
    let middle = mount + Vec3::new(0.0, 8.0, 0.0);
    let rings: Vec<(Vec3, f32)> = [(2.2, 4.3), (-1.6, 4.6), (-2.0, 4.4)]
        .iter()
        .map(|&(z, r)| ((middle + Vec3::Z * z) * INCH, r * INCH))
        .collect();
    tube(&mut parts.yellow, &rings, 24, Vec3::Y, 4.0 * INCH);
    // The battery box under it.
    block(
        &mut parts.yellow,
        mount + Vec3::new(0.0, 2.0, 0.0),
        Vec3::new(2.6, 1.6, 2.2),
    );
    parts.lamps.push(LampAt {
        at: (middle - Vec3::Z * 2.0) * INCH,
        scale: SMALL_LENS,
    });
}

/// A square rubber base `half` inches across and `tall` thick, its top
/// edge bevelled.
fn square_base(parts: &mut Parts, half: f32, tall: f32) {
    block(
        &mut parts.rubber,
        Vec3::new(0.0, tall * 0.35, 0.0),
        Vec3::new(half, tall * 0.35, half),
    );
    block(
        &mut parts.rubber,
        Vec3::new(0.0, tall * 0.85, 0.0),
        Vec3::new(half - 0.8, tall * 0.15, half - 0.8),
    );
}

fn add_cone(parts: &mut Parts, device: Device) {
    match device {
        Device::Cone => {
            square_base(parts, 7.0, 1.5);
            lathe(
                parts,
                &[(1.5, 5.4), (27.4, 1.15), (28.0, 0.9)],
                &[(18.5, 24.5), (12.5, 16.5)],
                28,
            );
        }
        Device::SmallCone => {
            square_base(parts, 5.25, 1.2);
            lathe(parts, &[(1.2, 3.9), (17.5, 0.85), (18.0, 0.7)], &[], 24);
        }
        _ => {
            // A 42 inch channelizer: a heavy base and a loop to lift it.
            square_base(parts, 8.0, 2.2);
            lathe(
                parts,
                &[(2.2, 4.8), (39.6, 1.9), (40.0, 1.6)],
                &[(33.0, 38.0), (23.0, 28.0)],
                28,
            );
            let loop_middle = Vec3::new(0.0, 42.0, 0.0);
            let steps = 12;
            for k in 0..steps {
                let angle = |k: usize| {
                    let a = k as f32 / steps as f32 * std::f32::consts::TAU;
                    loop_middle + Vec3::new(2.1 * a.cos(), 2.1 * a.sin(), 0.0)
                };
                rod(&mut parts.orange, angle(k), angle(k + 1), 0.45);
            }
        }
    }
    let (half, top) = match device {
        Device::Cone => (7.0, 28.0),
        Device::SmallCone => (5.25, 18.0),
        _ => (8.0, 44.5),
    };
    parts.pieces.push(box_points(
        Vec3::new(0.0, top / 2.0, 0.0) * INCH,
        Vec3::new(half, top / 2.0, half) * INCH,
    ));
}

fn add_tubular(parts: &mut Parts) {
    let base: Vec<(Vec3, f32)> = [(0.0, 6.0), (1.2, 6.0), (1.8, 5.2)]
        .iter()
        .map(|&(y, r)| (Vec3::new(0.0, y, 0.0) * INCH, r * INCH))
        .collect();
    tube(&mut parts.rubber, &base, 28, Vec3::Z, 4.0 * INCH);
    lathe(
        parts,
        &[(1.8, 1.6), (41.2, 1.6), (41.2, 1.95), (42.0, 1.95)],
        &[(37.0, 40.0), (28.0, 31.0)],
        20,
    );
    parts.pieces.push(box_points(
        Vec3::new(0.0, 21.0, 0.0) * INCH,
        Vec3::new(6.0, 21.0, 6.0) * INCH,
    ));
}

fn add_drum(parts: &mut Parts, light: bool) {
    // The ring of tyre rubber it stands in.
    let ring: Vec<(Vec3, f32)> = [(0.0, 13.0), (1.2, 13.6), (3.2, 13.4), (4.0, 12.2)]
        .iter()
        .map(|&(y, r)| (Vec3::new(0.0, y, 0.0) * INCH, r * INCH))
        .collect();
    tube(&mut parts.rubber, &ring, 32, Vec3::Z, 4.0 * INCH);
    // The drum tapers a little and is ribbed at each stripe's edge.
    let mut profile = vec![(2.0, 9.3)];
    for y in [12.0, 18.0, 24.0, 30.0] {
        let r = 9.3 - (y - 2.0) * 0.02;
        profile.extend([(y - 0.35, r), (y, r + 0.3), (y + 0.35, r)]);
    }
    profile.extend([(35.2, 8.6), (36.0, 7.6)]);
    lathe(parts, &profile, &[(24.2, 29.8), (12.2, 17.8)], 32);
    // The handle across its top.
    rod(
        &mut parts.orange,
        Vec3::new(-3.5, 37.2, 0.0),
        Vec3::new(3.5, 37.2, 0.0),
        0.55,
    );
    for x in [-3.5, 3.5] {
        rod(
            &mut parts.orange,
            Vec3::new(x, 35.8, 0.0),
            Vec3::new(x, 37.2, 0.0),
            0.55,
        );
    }
    if light {
        add_light(parts, Vec3::new(0.0, 37.8, 0.0));
    }
    parts.pieces.push(box_points(
        Vec3::new(0.0, 18.5, 0.0) * INCH,
        Vec3::new(13.6, 18.5, 13.6) * INCH,
    ));
}

fn add_type_ii(parts: &mut Parts, pass_left: bool, light: bool) {
    let (top, foot, spread) = (40.0, 11.0, 15.0);
    for x in [-spread, spread] {
        for z in [-foot, foot] {
            rod(
                &mut parts.steel,
                Vec3::new(x, top, 0.0),
                Vec3::new(x, 0.9, z * (1.0 - 0.9 / top)),
                0.6,
            );
            block(
                &mut parts.rubber,
                Vec3::new(x, 0.3, z),
                Vec3::new(1.2, 0.3, 1.2),
            );
        }
    }
    rod(
        &mut parts.steel,
        Vec3::new(-spread - 0.6, top, 0.0),
        Vec3::new(spread + 0.6, top, 0.0),
        0.7,
    );
    // Rails on the front legs, leaning with them.
    let size = Vec2::new(36.0, 8.0);
    let (image, uv) = stripes(size, pass_left);
    parts.stripes = Some(image);
    let up = Vec3::new(0.0, top, foot).normalize();
    let right = -Vec3::X;
    let out = right.cross(up);
    for y in [32.0, 16.0] {
        let leg = Vec3::new(0.0, y, -foot * (1.0 - y / top));
        rail(parts, leg + out * 1.1, right, up, size, &uv);
    }
    if light {
        for x in [-spread, spread] {
            add_light(parts, Vec3::new(x, top + 0.7, 0.0));
        }
    }
    parts.pieces.push(box_points(
        Vec3::new(0.0, top / 2.0, 0.0) * INCH,
        Vec3::new(18.0, top / 2.0, foot + 1.0) * INCH,
    ));
}

/// Half a Type III barricade's skid, inches: 5 feet front to back.
const SKID: f32 = 30.0;

fn add_type_iii(parts: &mut Parts, pass_left: bool, road_closed: bool, light: bool) {
    let (post, top) = (30.0, 62.0);
    for x in [-post, post] {
        block(
            &mut parts.steel,
            Vec3::new(x, top / 2.0, 0.0),
            Vec3::new(1.0, top / 2.0, 1.0),
        );
        // A long flat skid along the ground, front to back, a rubber pad
        // under each end, and a brace each way up to the post.
        block(
            &mut parts.steel,
            Vec3::new(x, 1.0, 0.0),
            Vec3::new(1.75, 0.75, SKID),
        );
        for z in [-SKID + 2.5, SKID - 2.5] {
            block(
                &mut parts.rubber,
                Vec3::new(x, 0.125, z),
                Vec3::new(2.0, 0.125, 2.5),
            );
        }
        for z in [-SKID + 6.0, SKID - 6.0] {
            rod(
                &mut parts.steel,
                Vec3::new(x, 1.75, z),
                Vec3::new(x, 24.0, z.signum() * 1.0),
                0.6,
            );
        }
    }
    let size = Vec2::new(72.0, 8.0);
    let (image, uv) = stripes(size, pass_left);
    parts.stripes = Some(image);
    for y in [56.0, 36.0, 16.0] {
        rail(parts, Vec3::new(0.0, y, -2.0), -Vec3::X, Vec3::Y, size, &uv);
    }
    if road_closed {
        let stack = faces::stack(&Spec {
            kind: Kind::RoadClosed,
            text: String::new(),
            cross_street: String::new(),
            left: false,
            plaque: Plaque::None,
            plaque_text: String::new(),
            fluorescent: true,
        });
        if let Some(plate) = stack.plates.first() {
            let face = &plate.face;
            let middle = Vec3::new(0.0, 46.0, -2.6);
            // Reader's right is -X.
            let at = |p: Vec2, z: f32| (middle + Vec3::new(-p.x, p.y, z)) * INCH;
            let mut mesh = Mesh::default();
            let front: Vec<Vec3> = face.outline.iter().map(|&p| at(p, 0.0)).collect();
            let uvs: Vec<[f32; 2]> = face.outline.iter().map(|&p| face.uv.at(p)).collect();
            mesh.polygon(&front, -Vec3::Z, &uvs);
            let back: Vec<Vec3> = face.outline.iter().rev().map(|&p| at(p, 0.1)).collect();
            parts
                .metal
                .polygon(&back, Vec3::Z, &vec![[0.0, 0.0]; back.len()]);
            parts.signs.push((mesh, face.image.clone()));
            // Its two brackets onto the rails.
            for x in [-12.0, 12.0] {
                block(
                    &mut parts.steel,
                    Vec3::new(x, 46.0, -2.3),
                    Vec3::new(1.0, 12.0, 0.25),
                );
            }
        }
    }
    if light {
        for x in [-post, post] {
            add_light(parts, Vec3::new(x, top, 0.0));
        }
    }
    parts.pieces.push(box_points(
        Vec3::new(0.0, top / 2.0, 0.0) * INCH,
        Vec3::new(36.0, top / 2.0, SKID) * INCH,
    ));
}

/// A moulded plastic A-frame: two leaves hinged at the top, each an open
/// frame with two windows through it under its striped band, a foot at
/// each corner, and a handle moulded on its ridge.
fn add_folding(parts: &mut Parts, pass_left: bool, light: bool) {
    let (top, foot, half) = (38.0, 10.0, 12.0);
    let size = Vec2::new(24.0, 8.0);
    let (image, uv) = stripes(size, pass_left);
    parts.stripes = Some(image);
    let hinge = Vec3::new(0.0, top, 0.0);
    for side in [-1.0_f32, 1.0] {
        // Down the leaf's slope, from the hinge to the ground.
        let down = Vec3::new(0.0, -top, side * foot);
        let length = down.length();
        let (along, up) = (down / length, -down / length);
        // Seen from its own side: the front leaf's reader's right is -X.
        let right = Vec3::X * side;
        let out = right.cross(up);
        // A piece of the leaf from `x0` to `x1` across and `s0` to `s1`
        // down from the hinge, 1.2 inches thick.
        let mut piece = |x0: f32, x1: f32, s0: f32, s1: f32| {
            let middle = hinge + along * ((s0 + s1) / 2.0) + right * ((x0 + x1) / 2.0) + out * 0.6;
            parts.orange.cuboid(
                middle * INCH,
                [right, up, out],
                [(x1 - x0) / 2.0 * INCH, (s1 - s0) / 2.0 * INCH, 0.6 * INCH],
            );
        };
        // The solid top holding the band, the two windows' frame (its
        // stiles and the mullion between them), and the bottom rail.
        let (windows, rail) = (15.0, 34.0);
        piece(-half, half, 0.0, windows);
        for (x0, x1) in [(-half, -9.5), (-1.5, 1.5), (9.5, half)] {
            piece(x0, x1, windows, rail);
        }
        piece(-half, half, rail, length);
        // A moulded rim round each window, standing out a little.
        for (x0, x1) in [(-9.5, -1.5), (1.5, 9.5)] {
            for (a, b, c, d) in [
                (x0, x1, windows, windows + 0.6),
                (x0, x1, rail - 0.6, rail),
                (x0, x0 + 0.6, windows, rail),
                (x1 - 0.6, x1, windows, rail),
            ] {
                let middle = hinge + along * ((c + d) / 2.0) + right * ((a + b) / 2.0) + out * 1.5;
                parts.orange.cuboid(
                    middle * INCH,
                    [right, up, out],
                    [(b - a) / 2.0 * INCH, (d - c) / 2.0 * INCH, 0.3 * INCH],
                );
            }
        }
        // A foot at each corner, flat on the ground.
        for x in [-half + 2.5, half - 2.5] {
            block(
                &mut parts.orange,
                Vec3::new(x, 0.75, side * (foot + 0.6)),
                Vec3::new(2.5, 0.75, 3.0),
            );
        }
        let band = hinge + along * 8.0 + out * 1.23;
        let corners = [
            (-size.x / 2.0, -size.y / 2.0),
            (size.x / 2.0, -size.y / 2.0),
            (size.x / 2.0, size.y / 2.0),
            (-size.x / 2.0, size.y / 2.0),
        ];
        quad(
            &mut parts.rails,
            corners.map(|(x, y)| (band + right * x + up * y) * INCH),
            [out; 4],
            corners.map(|(x, y)| uv.at(Vec2::new(x, y))),
            out,
        );
    }
    // The ridge the leaves hinge on, and the handle moulded on it.
    block(
        &mut parts.orange,
        Vec3::new(0.0, top + 0.2, 0.0),
        Vec3::new(half, 0.8, 1.4),
    );
    for x in [-4.5, 4.5] {
        rod(
            &mut parts.orange,
            Vec3::new(x, top + 0.8, 0.0),
            Vec3::new(x, top + 2.4, 0.0),
            0.7,
        );
    }
    rod(
        &mut parts.orange,
        Vec3::new(-5.0, top + 2.4, 0.0),
        Vec3::new(5.0, top + 2.4, 0.0),
        0.7,
    );
    if light {
        add_light(parts, Vec3::new(0.0, top + 3.1, 0.0));
    }
    parts.pieces.push(box_points(
        Vec3::new(0.0, (top + 3.1) / 2.0, 0.0) * INCH,
        Vec3::new(half, (top + 3.1) / 2.0, foot + 3.6) * INCH,
    ));
}

/// How far round (across) and up the worn finish runs before it repeats,
/// inches.
const WORN_ACROSS: f32 = 48.0;
const WORN_UP: f32 = 128.0;

/// Smooth noise from 0 to 1 at `x`, `y` (cells), repeating every
/// `period` cells across.
fn noise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let (cx, cy) = (x.floor(), y.floor());
    let (tx, ty) = (x - cx, y - cy);
    let (tx, ty) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let at = |i: i32, j: i32| hash((cx as i32 + i).rem_euclid(period), cy as i32 + j, seed);
    let (a, b) = (
        at(0, 0) + (at(1, 0) - at(0, 0)) * tx,
        at(0, 1) + (at(1, 1) - at(0, 1)) * tx,
    );
    a + (b - a) * ty
}

/// A season out on the road, as a picture laid round a device by height
/// (`WORN_ACROSS` round, `WORN_UP` up, the ground at its first row) to
/// darken its plastic: road grime splashed up its foot to a wandering
/// edge 4 to 9 inches up, specks of it higher, scuffs where it's been
/// kicked and dragged, and the colour a little uneven all over. Made
/// once, the same every time.
fn worn() -> Arc<Image> {
    static MADE: OnceLock<Arc<Image>> = OnceLock::new();
    MADE.get_or_init(|| {
        let n = 256;
        let (across, up) = (WORN_ACROSS / n as f32, WORN_UP / n as f32);
        // A scuff in each cell 8 inches round by 6 up, or none: where it
        // starts, how long, how tilted, how thick.
        let (cell_a, cell_h) = (8.0, 6.0);
        let cells_round = (WORN_ACROSS / cell_a) as i32;
        let scuff = |ci: i32, cj: i32| {
            let ci = ci.rem_euclid(cells_round);
            // Scuffs are commoner low down, where boots and bumpers reach.
            let likely = if cj < 4 { 0.55 } else { 0.2 };
            (hash(ci, cj, 31) < likely).then(|| {
                (
                    (ci as f32 + hash(ci, cj, 33)) * cell_a,
                    (cj as f32 + hash(ci, cj, 35)) * cell_h,
                    2.0 + hash(ci, cj, 37) * 4.0,
                    (hash(ci, cj, 39) - 0.5) * 0.5,
                    0.1 + hash(ci, cj, 41) * 0.2,
                )
            })
        };
        let mut rgba = Vec::with_capacity(n * n * 4);
        for row in 0..n {
            let h = (row as f32 + 0.5) * up;
            for col in 0..n {
                let a = (col as f32 + 0.5) * across;
                let period = |cell: f32| (WORN_ACROSS / cell) as i32;
                // Uneven colour, faded in patches.
                let mottle = 1.0
                    - 0.05 * noise(a / 6.0, h / 6.0, period(6.0), 3)
                    - 0.025 * noise(a / 1.5, h / 1.5, period(1.5), 5);
                // Grime up to a wandering edge, heaviest at the ground.
                let edge = 4.0 + 5.0 * noise(a / 5.0, 0.0, period(5.0), 7);
                let mut grime = ((edge - h) / edge).clamp(0.0, 1.0).powf(0.7)
                    * (0.55 + 0.45 * noise(a / 1.2, h / 1.2, period(1.2), 9));
                // Specks thrown higher by passing tyres.
                if h < 16.0 && hash(col as i32, row as i32, 11) > 0.97 + h / 16.0 * 0.025 {
                    grime = grime.max(0.6);
                }
                // The scuffs near this pixel: the colour rubbed grey.
                let (ci, cj) = ((a / cell_a).floor() as i32, (h / cell_h).floor() as i32);
                let mut rubbed = 0.0_f32;
                for dj in -1..=1 {
                    for di in -1..=1 {
                        let Some((sa, sh, long, tilt, thick)) = scuff(ci + di, cj + dj) else {
                            continue;
                        };
                        // Wrapped round, so a scuff crosses the seam.
                        let mut da = a - sa;
                        da -= (da / WORN_ACROSS).round() * WORN_ACROSS;
                        let along = da.clamp(0.0, long);
                        let off = (h - sh - along * tilt).abs();
                        if da >= 0.0 && da <= long && off < thick {
                            rubbed = rubbed.max(1.0 - off / thick);
                        }
                    }
                }
                let dirt = [0.5, 0.44, 0.37];
                let c: [f32; 3] = std::array::from_fn(|k| {
                    let grimed = 1.0 + (dirt[k] - 1.0) * grime;
                    mottle * grimed * (1.0 - 0.22 * rubbed)
                });
                rgba.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
                rgba.push(255);
            }
        }
        Arc::new(Image::new(n as u32, n as u32, rgba))
    })
    .clone()
}

/// Lays `worn` on a mesh: round by where it is across, up by height.
fn wear(mesh: &mut Mesh) {
    mesh.remap_uvs(|p| {
        let p = p / INCH;
        [(p.x + p.z) / WORN_ACROSS, p.y / WORN_UP]
    });
}

/// An arrow board's panel: its middle's height and its lamps' spacing
/// across and up, inches.
const PANEL_MIDDLE: f32 = 108.0;
const LAMP_ACROSS: f32 = 7.0;
const LAMP_UP: f32 = 9.0;
/// How far its lamps stand out of the panel's face, inches.
const LAMP_FACE: f32 = -1.7;

/// Where lamp `col`, `row` of an arrow board is (its lens's front middle,
/// inches), the arrow pointing toward the reader's right (-X) unless
/// `left`.
fn lamp_at(col: i32, row: i32, left: bool) -> Vec3 {
    let x = col as f32 * LAMP_ACROSS;
    Vec3::new(
        if left { x } else { -x },
        PANEL_MIDDLE + row as f32 * LAMP_UP,
        LAMP_FACE,
    )
}

/// The lamps an arrow board lights for `mode` (columns -6 to 6 toward
/// the arrow's point, rows -2 to 2), in groups each lit by its pattern.
fn arrow_groups(mode: ArrowMode) -> Vec<(Vec<(i32, i32)>, Pattern)> {
    let head = |tip: i32| {
        vec![
            (tip, 0),
            (tip - 1, 1),
            (tip - 1, -1),
            (tip - 2, 2),
            (tip - 2, -2),
        ]
    };
    let shaft = |from: i32, to: i32| (from..=to).map(|c| (c, 0)).collect::<Vec<_>>();
    let sequence = |groups: Vec<Vec<(i32, i32)>>| {
        let count = groups.len() as u8;
        groups
            .into_iter()
            .enumerate()
            .map(|(index, lamps)| {
                (
                    lamps,
                    Pattern::Sequence {
                        index: index as u8,
                        count,
                    },
                )
            })
            .collect()
    };
    match mode {
        ArrowMode::FlashingArrow => {
            let mut lamps = shaft(-6, 5);
            lamps.extend(head(6).into_iter().skip(1).chain([(6, 0)]));
            lamps.dedup();
            vec![(lamps, Pattern::ArrowFlash)]
        }
        ArrowMode::SequentialArrow => {
            let mut last = shaft(2, 5);
            last.extend(head(6).into_iter().skip(1).chain([(6, 0)]));
            sequence(vec![shaft(-6, -3), shaft(-2, 1), last])
        }
        ArrowMode::SequentialChevron => sequence(vec![head(-2), head(2), head(6)]),
        ArrowMode::DoubleArrow => {
            let mut lamps = shaft(-5, 5);
            for (c, r) in head(6) {
                lamps.extend([(c, r), (-c, r)]);
            }
            lamps.sort();
            lamps.dedup();
            vec![(lamps, Pattern::ArrowFlash)]
        }
        ArrowMode::Caution => vec![(
            vec![(-6, -2), (-6, 2), (6, -2), (6, 2)],
            Pattern::ArrowFlash,
        )],
    }
}

/// Every lamp the panel has, whichever way and whatever it shows.
fn every_lamp() -> Vec<(i32, i32)> {
    let mut lamps = Vec::new();
    for mode in [
        ArrowMode::FlashingArrow,
        ArrowMode::SequentialChevron,
        ArrowMode::DoubleArrow,
        ArrowMode::Caution,
    ] {
        for (group, _) in arrow_groups(mode) {
            for (c, r) in group {
                lamps.extend([(c, r), (-c, r)]);
            }
        }
    }
    lamps.sort();
    lamps.dedup();
    lamps
}

/// An arrow board's lamp: a 5 inch amber lens a little proud of its
/// hood's mouth.
const LAMP_RADIUS: f32 = 2.4;

/// A model of the lamps at `lamps` (inches), lit or dark.
fn arrow_lamps_model(lamps: &[Vec3], lit: bool) -> Option<Model> {
    let mut mesh = Mesh::default();
    for &at in lamps {
        mesh.bar(
            at * INCH,
            (at + Vec3::Z * 0.7) * INCH,
            LAMP_RADIUS * INCH,
            16,
        );
    }
    // Warm amber (linear), its glow held back so it stays amber.
    let amber = [1.0, 0.32, 0.015];
    let material = if lit {
        ModelMaterial {
            name: "ArrowBoardLampLit".to_owned(),
            base_color: [amber[0] * 0.8, amber[1] * 0.8, amber[2] * 0.8, 1.0],
            roughness: 0.3,
            emissive: amber.map(|c| c * 1.3),
            ..ModelMaterial::default()
        }
    } else {
        ModelMaterial {
            name: "ArrowBoardLampDark".to_owned(),
            base_color: [0.24, 0.1, 0.02, 1.0],
            roughness: 0.12,
            ..ModelMaterial::default()
        }
    };
    let (lo, hi) = lamps.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(lo, hi), &p| (lo.min(p), hi.max(p)),
    );
    let half = (hi - lo) / 2.0 + Vec3::new(LAMP_RADIUS, LAMP_RADIUS, 0.35);
    let primitives: Vec<_> = mesh.primitive(material).into_iter().collect();
    Model::from_primitives_with_copies(
        primitives,
        vec![box_points(
            ((lo + hi) / 2.0 + Vec3::Z * 0.35) * INCH,
            half * INCH,
        )],
    )
    .ok()
}

/// The trailer's deck (the top of its rails) and where the frame stands
/// on it, inches.
const DECK: f32 = 21.0;
const FRAME_Z: f32 = 4.0;

/// A trailer-mounted arrow board: its panel facing -Z, the lamps' hoods
/// (the lamps are parts of their own), on the frame over the trailer.
fn add_arrow_board(parts: &mut Parts) {
    add_panel(
        parts,
        PANEL_MIDDLE,
        Vec2::new(48.0, 24.0),
        PANEL_MIDDLE + 18.0,
    );
    for (c, r) in every_lamp() {
        let at = lamp_at(c, r, false);
        // An open hood round its top three quarters, shading it.
        let mouth = Vec3::new(at.x, at.y, -1.0);
        let steps = 12;
        let round = |k: i32| {
            let angle = (-45.0 + 270.0 * k as f32 / steps as f32).to_radians();
            Vec3::new(angle.cos(), angle.sin(), 0.0)
        };
        for k in 0..steps {
            let (a, b) = (round(k), round(k + 1));
            let ring = |d: Vec3, z: f32| (mouth + d * 2.9 - Vec3::Z * z) * INCH;
            quad(
                &mut parts.hoods,
                [ring(a, 0.0), ring(b, 0.0), ring(b, 3.0), ring(a, 3.0)],
                [a, b, b, a],
                [[0.0, 0.0]; 4],
                (a + b) / 2.0,
            );
        }
    }
    add_trailer(parts, true);
}

/// A black panel `half` inches each way round `middle` up, its face at z
/// -1, in an orange rim, bolted to the frame: two orange posts up to
/// `post_top` joined by cross rails, an X between the lower ones, braced
/// back to the trailer.
fn add_panel(parts: &mut Parts, middle: f32, half: Vec2, post_top: f32) {
    block(
        &mut parts.rubber,
        Vec3::new(0.0, middle, 0.0),
        Vec3::new(half.x, half.y, 1.0),
    );
    let (w, h) = (half.x + 0.4, half.y + 0.4);
    for (at, size) in [
        (
            Vec3::new(0.0, middle + half.y - 0.5, 0.0),
            Vec3::new(w, 0.9, 1.3),
        ),
        (
            Vec3::new(0.0, middle - half.y + 0.5, 0.0),
            Vec3::new(w, 0.9, 1.3),
        ),
        (Vec3::new(half.x - 0.5, middle, 0.0), Vec3::new(0.9, h, 1.3)),
        (
            Vec3::new(-half.x + 0.5, middle, 0.0),
            Vec3::new(0.9, h, 1.3),
        ),
    ] {
        block(&mut parts.orange, at, size);
    }
    add_frame(parts, middle - half.y, post_top);
    // Its brackets onto the frame's top rails.
    for y in rail_pair(middle, half.y) {
        frame_rail(parts, y);
        block(
            &mut parts.steel,
            Vec3::new(0.0, y, 2.0),
            Vec3::new((POST_X + 4.0).min(half.x - 1.0), 1.5, 1.0),
        );
    }
    parts.pieces.push(box_points(
        Vec3::new(0.0, middle, 0.0) * INCH,
        Vec3::new(half.x + 0.5, half.y + 0.5, 1.5) * INCH,
    ));
}

/// How far out the frame's posts stand, inches.
const POST_X: f32 = 16.0;

/// The two rails a panel `half_tall` round `middle` is bolted to.
fn rail_pair(middle: f32, half_tall: f32) -> [f32; 2] {
    let off = (half_tall - 10.0).max(half_tall * 0.5);
    [middle - off, middle + off]
}

/// The frame: two orange posts from the deck to `post_top`, cross rails
/// under `bottom` (the lowest panel's foot) with an X between them, and a
/// brace from each post back to the trailer.
fn add_frame(parts: &mut Parts, bottom: f32, post_top: f32) {
    for x in [-POST_X, POST_X] {
        block(
            &mut parts.orange,
            Vec3::new(x, (DECK + post_top) / 2.0, FRAME_Z),
            Vec3::new(1.5, (post_top - DECK) / 2.0, 1.5),
        );
        rod(
            &mut parts.orange,
            Vec3::new(x, DECK + 1.0, FRAME_Z + 26.0),
            Vec3::new(x, DECK + 40.0, FRAME_Z + 1.5),
            1.0,
        );
    }
    let (low, high) = (DECK + 8.0, bottom - 6.0);
    for y in [low, (low + high) / 2.0, high] {
        block(
            &mut parts.orange,
            Vec3::new(0.0, y, FRAME_Z),
            Vec3::new(POST_X + 1.5, 1.25, 1.25),
        );
    }
    for (from, to) in [(-1.0, 1.0), (1.0, -1.0)] {
        rod(
            &mut parts.orange,
            Vec3::new(from * POST_X, low + 1.0, FRAME_Z),
            Vec3::new(to * POST_X, high - 1.0, FRAME_Z),
            0.6,
        );
    }
}

/// A rail across the frame at `y`, for a panel's or sign's brackets.
fn frame_rail(parts: &mut Parts, y: f32) {
    block(
        &mut parts.orange,
        Vec3::new(0.0, y, FRAME_Z),
        Vec3::new(POST_X + 1.5, 1.25, 1.25),
    );
}

/// A solar panel `size` inches round `middle`, tilted `tilt` degrees up
/// from facing +Z (away from traffic, toward the sun): its frame and its
/// cells.
fn solar_panel(parts: &mut Parts, middle: Vec3, size: Vec2, tilt: f32) {
    let tilt = tilt.to_radians();
    let up = Vec3::new(0.0, tilt.sin(), -tilt.cos());
    let n = Vec3::X.cross(up);
    parts.metal.cuboid(
        middle * INCH,
        [Vec3::X, up, n],
        [size.x / 2.0 * INCH, size.y / 2.0 * INCH, 0.6 * INCH],
    );
    let size = size - Vec2::splat(1.0);
    let (image, uv) = cells(size);
    let mut mesh = Mesh::default();
    let face = middle + n * 0.62;
    let corners = [
        (-size.x / 2.0, -size.y / 2.0),
        (size.x / 2.0, -size.y / 2.0),
        (size.x / 2.0, size.y / 2.0),
        (-size.x / 2.0, size.y / 2.0),
    ];
    quad(
        &mut mesh,
        corners.map(|(x, y)| (face + Vec3::X * x + up * y) * INCH),
        [n; 4],
        corners.map(|(x, y)| uv.at(Vec2::new(x, y))),
        n,
    );
    parts.cells = Some((mesh, image));
}

/// The two-wheel trailer the boards stand on: its rails, axle, wheels,
/// fenders, levelling jacks, tongue and jack, and the battery box under a
/// tilted solar panel.
fn add_trailer(parts: &mut Parts, solar: bool) {
    let (deck, mast_z) = (DECK, FRAME_Z);
    // The trailer: two rails and three cross members, 19 up.
    let (rail_x, back, front) = (22.0, -2.0, 66.0);
    for x in [-rail_x, rail_x] {
        block(
            &mut parts.orange,
            Vec3::new(x, 19.0, (back + front) / 2.0),
            Vec3::new(1.5, 2.0, (front - back) / 2.0),
        );
    }
    for z in [back + 1.5, mast_z, 30.0, front - 1.5] {
        block(
            &mut parts.orange,
            Vec3::new(0.0, 19.0, z),
            Vec3::new(rail_x, 1.5, 1.5),
        );
    }
    // The tongue to its coupler, and the jack it stands on unhitched.
    let hitch = Vec3::new(0.0, 19.0, 112.0);
    for x in [-rail_x, rail_x] {
        rod(
            &mut parts.orange,
            Vec3::new(x, 19.0, front - 6.0),
            hitch,
            1.5,
        );
    }
    block(
        &mut parts.steel,
        hitch + Vec3::Z * 3.0,
        Vec3::new(2.0, 1.8, 4.0),
    );
    let jack = Vec3::new(5.0, 0.0, 100.0);
    rod(
        &mut parts.steel,
        jack + Vec3::Y * 2.0,
        jack + Vec3::Y * 30.0,
        1.1,
    );
    block(
        &mut parts.steel,
        jack + Vec3::Y * 0.5,
        Vec3::new(3.0, 0.5, 3.0),
    );
    rod(
        &mut parts.steel,
        jack + Vec3::Y * 30.0,
        jack + Vec3::new(5.0, 31.0, 0.0),
        0.3,
    );
    // The axle, its wheels and fenders.
    let axle = Vec3::new(0.0, 11.0, 30.0);
    rod(
        &mut parts.steel,
        axle - Vec3::X * 30.0,
        axle + Vec3::X * 30.0,
        1.25,
    );
    for side in [-1.0_f32, 1.0] {
        let wheel = axle + Vec3::X * side * 29.0;
        parts.rubber.bar(
            (wheel - Vec3::X * 3.0) * INCH,
            (wheel + Vec3::X * 3.0) * INCH,
            11.0 * INCH,
            28,
        );
        parts.steel.bar(
            (wheel + Vec3::X * side * 3.0) * INCH,
            (wheel + Vec3::X * side * 3.3) * INCH,
            5.5 * INCH,
            20,
        );
        block(
            &mut parts.orange,
            wheel + Vec3::new(0.0, 13.0, 0.0),
            Vec3::new(4.0, 0.25, 13.0),
        );
        for z in [-12.5, 12.5] {
            block(
                &mut parts.orange,
                wheel + Vec3::new(0.0, 8.0, z),
                Vec3::new(4.0, 5.0, 0.25),
            );
        }
    }
    // A levelling jack at each corner, down on its pad.
    for x in [-rail_x, rail_x] {
        for z in [back + 2.0, front - 2.0] {
            rod(
                &mut parts.steel,
                Vec3::new(x, 1.0, z),
                Vec3::new(x, 17.0, z),
                1.1,
            );
            block(
                &mut parts.steel,
                Vec3::new(x, 0.5, z),
                Vec3::new(3.0, 0.5, 3.0),
            );
        }
    }
    // The battery box with its lid, and the solar panel tilted over it.
    let lid = 39.0;
    block(
        &mut parts.orange,
        Vec3::new(0.0, (deck + lid) / 2.0, 52.0),
        Vec3::new(18.0, (lid - deck) / 2.0, 11.0),
    );
    block(
        &mut parts.orange,
        Vec3::new(0.0, lid + 0.4, 52.0),
        Vec3::new(18.6, 0.4, 11.6),
    );
    block(
        &mut parts.steel,
        Vec3::new(0.0, lid - 4.0, 63.2),
        Vec3::new(2.5, 1.5, 0.4),
    );
    if solar {
        let tilt = 25.0_f32.to_radians();
        for z in [44.0, 60.0] {
            rod(
                &mut parts.steel,
                Vec3::new(0.0, lid + 0.8, z),
                Vec3::new(0.0, lid + 7.0 - (z - 52.0) * tilt.tan(), z),
                0.5,
            );
        }
        solar_panel(
            parts,
            Vec3::new(0.0, lid + 7.0, 52.0),
            Vec2::new(38.0, 24.0),
            25.0,
        );
    }
    parts.pieces.push(box_points(
        Vec3::new(0.0, 22.0, 55.0) * INCH,
        Vec3::new(33.0, 22.0, 58.0) * INCH,
    ));
}

/// A message board's panel: 130 by 76 inches, its bottom 7 feet up.
const MESSAGE_HALF: Vec2 = Vec2::new(65.0, 38.0);
const MESSAGE_MIDDLE: f32 = 84.0 + 38.0;
/// A speed trailer's white panel, and its display box on it.
const SPEED_MIDDLE: f32 = 72.0;
const SPEED_HALF: Vec2 = Vec2::new(19.0, 24.0);
const SPEED_DISPLAY_MIDDLE: f32 = 65.0;
const SPEED_DISPLAY_HALF: Vec2 = Vec2::new(17.5, 12.5);
/// LED pixels' spacing, inches: seven rows make an 18 inch character.
const LED_PITCH: f32 = 18.0 / 7.0;

/// A character in five by seven LEDs, a row (its top first) to each byte,
/// its leftmost LED the 16s bit; blank for one it doesn't know.
pub(crate) fn glyph(c: char) -> [u8; 7] {
    match c.to_ascii_uppercase() {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 17, 25, 21, 19, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 17, 10, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [31, 2, 4, 2, 1, 17, 14],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 30, 1, 1, 17, 14],
        '6' => [6, 8, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 2, 12],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        ',' => [0, 0, 0, 0, 12, 4, 8],
        '/' => [1, 2, 2, 4, 8, 8, 16],
        '!' => [4, 4, 4, 4, 4, 0, 4],
        '?' => [14, 17, 1, 2, 4, 0, 4],
        ':' => [0, 12, 12, 0, 12, 12, 0],
        '>' => [8, 4, 2, 1, 2, 4, 8],
        '<' => [2, 4, 8, 16, 8, 4, 2],
        '&' => [12, 18, 20, 8, 21, 18, 13],
        '\'' => [4, 4, 8, 0, 0, 0, 0],
        _ => [0; 7],
    }
}

/// Which LEDs `text`'s lines (split at `|`, up to `lines` of `chars`
/// characters, each centred) light: rows from the top, each `chars * 6
/// - 1` across, two dark rows between lines.
fn led_matrix(text: &str, chars: usize, lines: usize) -> Vec<Vec<bool>> {
    let cols = chars * 6 - 1;
    let mut rows = vec![vec![false; cols]; lines * 9 - 2];
    for (line, words) in text.split('|').take(lines).enumerate() {
        let words: Vec<char> = words.trim().chars().take(chars).collect();
        let used = (words.len() * 6).saturating_sub(1);
        let left = (cols - used) / 2;
        for (k, &c) in words.iter().enumerate() {
            for (r, bits) in glyph(c).into_iter().enumerate() {
                for b in 0..5 {
                    if bits & (16 >> b) != 0 {
                        rows[line * 9 + r][left + k * 6 + b] = true;
                    }
                }
            }
        }
    }
    rows
}

/// An LED face showing `matrix`, its middle at `middle` (inches) facing
/// -Z: each LED a round dot, lit amber or dark, a margin of one LED
/// round them; lit ones glow.
fn led_model(matrix: &[Vec<bool>], middle: Vec3) -> Option<Model> {
    let (rows, cols) = (matrix.len(), matrix.first().map_or(0, Vec::len));
    let per = 8;
    let (w, h) = ((cols + 2) * per, (rows + 2) * per);
    let mut base = Vec::with_capacity(w * h * 4);
    let mut glow = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (cx, cy) = (x / per, y / per);
            let (fx, fy) = (
                (x % per) as f32 + 0.5 - per as f32 / 2.0,
                (y % per) as f32 + 0.5 - per as f32 / 2.0,
            );
            let r2 = fx * fx + fy * fy;
            let dot = r2 < 7.5;
            // A lit LED's glow fills most of its cell, so it reads from
            // afar (and through the smaller pictures far off) as amber.
            let lit = r2 < 13.0
                && cx >= 1
                && cy >= 1
                && matrix
                    .get(cy - 1)
                    .and_then(|row| row.get(cx - 1))
                    .copied()
                    .unwrap_or(false);
            let (b, g): ([u8; 3], [u8; 3]) = match (dot, lit) {
                (_, true) => ([255, 160, 30], [255, 130, 10]),
                (true, false) => ([42, 36, 28], [0; 3]),
                _ => ([10, 10, 10], [0; 3]),
            };
            base.extend(b.into_iter().chain([255]));
            glow.extend(g.into_iter().chain([255]));
        }
    }
    let (base, glow) = (
        Arc::new(Image::new(w as u32, h as u32, base)),
        Arc::new(Image::new(w as u32, h as u32, glow)),
    );
    let half = Vec2::new(
        (cols + 2) as f32 * LED_PITCH / 2.0,
        (rows + 2) as f32 * LED_PITCH / 2.0,
    );
    let mut mesh = Mesh::default();
    let at = |x: f32, y: f32, z: f32| (middle + Vec3::new(x, y, z)) * INCH;
    // Its reader's right is -X; the picture's top row is its top.
    quad(
        &mut mesh,
        [
            at(half.x, -half.y, 0.0),
            at(-half.x, -half.y, 0.0),
            at(-half.x, half.y, 0.0),
            at(half.x, half.y, 0.0),
        ],
        [-Vec3::Z; 4],
        [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        -Vec3::Z,
    );
    // A back, so the model isn't flat (a flat one isn't drawn).
    let mut back = Mesh::default();
    quad(
        &mut back,
        [
            at(-half.x, -half.y, 0.1),
            at(half.x, -half.y, 0.1),
            at(half.x, half.y, 0.1),
            at(-half.x, half.y, 0.1),
        ],
        [Vec3::Z; 4],
        [[0.0; 2]; 4],
        Vec3::Z,
    );
    let mut primitives = Vec::new();
    primitives.extend(mesh.primitive(ModelMaterial {
        name: "LedFace".to_owned(),
        base_color: [1.0; 4],
        roughness: 0.35,
        base_color_texture: Some(base),
        // Bright enough to read in daylight, as a real board's LEDs are.
        emissive: [4.0; 3],
        emissive_texture: Some(glow),
        ..ModelMaterial::default()
    }));
    primitives.extend(back.primitive(ModelMaterial {
        name: "LedBack".to_owned(),
        base_color: [0.02, 0.02, 0.02, 1.0],
        ..ModelMaterial::default()
    }));
    Model::from_primitives_with_copies(
        primitives,
        vec![box_points(
            (middle + Vec3::Z * 0.05) * INCH,
            Vec3::new(half.x, half.y, 0.05) * INCH,
        )],
    )
    .ok()
}

/// A sign plate on a frame rail: `face` (inches round its middle) at
/// `middle`, an aluminium back, two brackets.
fn plate(parts: &mut Parts, face: &faces::Face, middle: Vec3) {
    let at = |p: Vec2, z: f32| (middle + Vec3::new(-p.x, p.y, z)) * INCH;
    let mut mesh = Mesh::default();
    let front: Vec<Vec3> = face.outline.iter().map(|&p| at(p, 0.0)).collect();
    let uvs: Vec<[f32; 2]> = face.outline.iter().map(|&p| face.uv.at(p)).collect();
    mesh.polygon(&front, -Vec3::Z, &uvs);
    let back: Vec<Vec3> = face.outline.iter().rev().map(|&p| at(p, 0.1)).collect();
    parts
        .metal
        .polygon(&back, Vec3::Z, &vec![[0.0, 0.0]; back.len()]);
    parts.signs.push((mesh, face.image.clone()));
    // Two brackets behind it, back to the rail.
    for x in [-8.0, 8.0] {
        block(
            &mut parts.steel,
            middle + Vec3::new(x, 0.0, 1.6),
            Vec3::new(1.0, face.size.y / 2.0 - 2.0, 1.4),
        );
    }
}

/// The first face of the sign `kind` says `text`.
fn sign_face(kind: Kind, text: &str) -> Option<Arc<faces::Face>> {
    faces::stack(&Spec {
        kind,
        text: text.to_owned(),
        cross_street: String::new(),
        left: false,
        plaque: Plaque::None,
        plaque_text: String::new(),
        fluorescent: true,
    })
    .plates
    .into_iter()
    .next()
    .map(|plate| plate.face)
}

/// A message board on its trailer (the message is a part of its own).
fn add_message_board(parts: &mut Parts) {
    let top = MESSAGE_MIDDLE + MESSAGE_HALF.y;
    add_panel(parts, MESSAGE_MIDDLE, MESSAGE_HALF, top + 6.0);
    // The solar panel over the board, on the posts, tilted to the sky.
    for x in [-POST_X, POST_X] {
        rod(
            &mut parts.steel,
            Vec3::new(x, top + 5.0, FRAME_Z),
            Vec3::new(x * 0.8, top + SOLAR_RISE - 4.0, FRAME_Z + 6.0),
            0.6,
        );
    }
    solar_panel(
        parts,
        Vec3::new(0.0, top + SOLAR_RISE, FRAME_Z + 8.0),
        Vec2::new(44.0, 28.0),
        35.0,
    );
    add_trailer(parts, false);
}

/// How far over a message board's top its solar panel's middle is,
/// inches.
const SOLAR_RISE: f32 = 13.0;

/// A radar speed trailer: a small white trailer and one white panel on
/// a white mast, SPEED over the black display box (the speed is a part
/// of its own), and the SPEED LIMIT sign over it with `limit_sign`.
fn add_speed_trailer(parts: &mut Parts, limit: u32, limit_sign: bool) {
    // The trailer: the boards' one, smaller, painted white.
    let mut small = Parts::default();
    add_trailer(&mut small, true);
    let scale = SMALL_TRAILER;
    parts.board.append_scaled(small.orange, scale);
    parts.steel.append_scaled(small.steel, scale);
    parts.rubber.append_scaled(small.rubber, scale);
    parts.metal.append_scaled(small.metal, scale);
    if let Some((mut mesh, image)) = small.cells {
        let mut scaled = Mesh::default();
        scaled.append_scaled(std::mem::take(&mut mesh), scale);
        parts.cells = Some((scaled, image));
    }
    parts.pieces.extend(
        small
            .pieces
            .into_iter()
            .map(|piece| piece.into_iter().map(|p| p.map(|c| c * scale)).collect()),
    );
    // The mast, behind the panel.
    let deck = DECK * scale;
    let mast_z = 3.0;
    block(
        &mut parts.board,
        Vec3::new(0.0, (deck + SPEED_MIDDLE) / 2.0, mast_z),
        Vec3::new(1.6, (SPEED_MIDDLE - deck) / 2.0, 1.6),
    );
    // The panel: a white board, SPEED across its top, the display's black
    // box under it.
    block(
        &mut parts.board,
        Vec3::new(0.0, SPEED_MIDDLE, 0.0),
        Vec3::new(SPEED_HALF.x, SPEED_HALF.y, 1.0),
    );
    let mut canvas = Canvas::new(SPEED_HALF * 2.0, 512, WHITE);
    let edge = canvas::rect(-SPEED_HALF, SPEED_HALF);
    let inner = canvas::rect(
        -SPEED_HALF + Vec2::splat(0.8),
        SPEED_HALF - Vec2::splat(0.8),
    );
    canvas.fill(&[edge], &[inner], [0.05, 0.05, 0.05]);
    let display = speed_at() - Vec3::new(0.0, SPEED_MIDDLE, 0.0);
    let (box_min, box_max) = (
        Vec2::new(-SPEED_DISPLAY_HALF.x, display.y - SPEED_DISPLAY_HALF.y),
        Vec2::new(SPEED_DISPLAY_HALF.x, display.y + SPEED_DISPLAY_HALF.y),
    );
    canvas.fill(&[canvas::rect(box_min, box_max)], &[], [0.03, 0.03, 0.03]);
    let words = (SPEED_HALF.y + box_max.y) / 2.0;
    canvas.text(
        "SPEED",
        Vec2::new(0.0, words),
        6.0,
        SPEED_HALF.x * 1.6,
        [0.02, 0.02, 0.02],
    );
    let uv = canvas.uv_map();
    let mut mesh = Mesh::default();
    let at = |x: f32, y: f32| (Vec3::new(-x, SPEED_MIDDLE + y, -1.03)) * INCH;
    let corners = [
        (-SPEED_HALF.x, -SPEED_HALF.y),
        (SPEED_HALF.x, -SPEED_HALF.y),
        (SPEED_HALF.x, SPEED_HALF.y),
        (-SPEED_HALF.x, SPEED_HALF.y),
    ];
    quad(
        &mut mesh,
        corners.map(|(x, y)| at(x, y)),
        [-Vec3::Z; 4],
        corners.map(|(x, y)| uv.at(Vec2::new(x, y))),
        -Vec3::Z,
    );
    parts.signs.push((mesh, Arc::new(canvas.image())));
    parts.pieces.push(box_points(
        Vec3::new(0.0, SPEED_MIDDLE, 0.0) * INCH,
        Vec3::new(SPEED_HALF.x, SPEED_HALF.y, 1.1) * INCH,
    ));
    if limit_sign && let Some(face) = sign_face(Kind::SpeedLimit, &limit.to_string()) {
        let y = SPEED_MIDDLE + SPEED_HALF.y + face.size.y / 2.0 + 2.0;
        block(
            &mut parts.board,
            Vec3::new(0.0, y, mast_z),
            Vec3::new(1.6, face.size.y / 2.0, 1.6),
        );
        plate(parts, &face, Vec3::new(0.0, y, -0.3));
    }
}

/// How big the radar trailer is against the boards' trailer.
const SMALL_TRAILER: f32 = 0.7;

/// Where a message board's message goes and a speed trailer's speed.
fn message_at() -> Vec3 {
    Vec3::new(0.0, MESSAGE_MIDDLE, -1.05)
}

fn speed_at() -> Vec3 {
    Vec3::new(0.0, SPEED_DISPLAY_MIDDLE, -1.1)
}

/// A roll-up sign: its fabric face (any sign, fluorescent orange for
/// work zone ones) held by two crossed fibreglass ribs, clamped to a
/// short mast on two springs over four splayed legs.
fn add_roll_up(parts: &mut Parts, sign: Kind, left: bool) {
    let hub = 4.0;
    block(
        &mut parts.steel,
        Vec3::new(0.0, hub, 0.0),
        Vec3::new(2.0, 1.0, 2.0),
    );
    // The legs splay out to rubber feet, the front pair toward traffic.
    for angle in [45.0_f32, 135.0, 225.0, 315.0] {
        let (sin, cos) = angle.to_radians().sin_cos();
        let foot = Vec3::new(cos * 20.0, 0.6, sin * 20.0);
        rod(&mut parts.steel, Vec3::new(0.0, hub, 0.0), foot, 0.55);
        block(
            &mut parts.rubber,
            foot + Vec3::new(0.0, -0.1, 0.0),
            Vec3::new(1.2, 0.5, 1.2),
        );
    }
    // The two springs side by side, each a coil of wire.
    let (spring_lo, spring_hi) = (hub + 1.0, 10.0);
    for x in [-1.4_f32, 1.4] {
        let turns = 7.0;
        let steps = (turns * 12.0) as i32;
        let point = |i: i32| {
            let t = i as f32 / steps as f32;
            let angle = t * turns * std::f32::consts::TAU;
            Vec3::new(
                x + 0.9 * angle.cos(),
                spring_lo + (spring_hi - spring_lo) * t,
                0.9 * angle.sin(),
            )
        };
        for i in 0..steps {
            parts
                .steel
                .bar(point(i) * INCH, point(i + 1) * INCH, 0.16 * INCH, 6);
        }
    }
    block(
        &mut parts.steel,
        Vec3::new(0.0, spring_hi + 0.4, 0.0),
        Vec3::new(2.6, 0.4, 1.0),
    );
    let stack = faces::stack(&Spec {
        kind: sign,
        text: String::new(),
        cross_street: String::new(),
        left,
        plaque: Plaque::None,
        plaque_text: String::new(),
        fluorescent: true,
    });
    let Some(plate) = stack.plates.first() else {
        return;
    };
    let face = &plate.face;
    // Its lowest point a foot up (MUTCD 6F.03), on the mast's clamp.
    let bottom = face.outline.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    let top = face.outline.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let low = 13.0;
    let middle = Vec3::new(0.0, low - bottom, -0.8);
    rod(
        &mut parts.steel,
        Vec3::new(0.0, spring_hi + 0.8, 0.0),
        Vec3::new(0.0, low + 1.5, 0.0),
        0.7,
    );
    block(
        &mut parts.steel,
        Vec3::new(0.0, low + 1.5, -0.2),
        Vec3::new(1.0, 1.5, 0.5),
    );
    // Reader's right is -X.
    let at = |p: Vec2, z: f32| (middle + Vec3::new(-p.x, p.y, z)) * INCH;
    let mut mesh = Mesh::default();
    let front: Vec<Vec3> = face.outline.iter().map(|&p| at(p, 0.0)).collect();
    let uvs: Vec<[f32; 2]> = face.outline.iter().map(|&p| face.uv.at(p)).collect();
    mesh.polygon(&front, -Vec3::Z, &uvs);
    let back: Vec<Vec3> = face.outline.iter().rev().map(|&p| at(p, 0.08)).collect();
    parts
        .vinyl
        .polygon(&back, Vec3::Z, &vec![[0.0, 0.0]; back.len()]);
    parts.signs.push((mesh, face.image.clone()));
    // The ribs across its back, corner to corner, in pockets.
    let (half_x, half_y) = (face.size.x / 2.0 - 1.0, (top - bottom) / 2.0 - 1.0);
    let centre = Vec2::new(0.0, (top + bottom) / 2.0);
    for (from, to) in [
        (Vec2::new(-half_x, 0.0), Vec2::new(half_x, 0.0)),
        (Vec2::new(0.0, -half_y), Vec2::new(0.0, half_y)),
    ] {
        let (from, to) = (at(centre + from, 0.5), at(centre + to, 0.5));
        parts.rubber.bar(from, to, 0.3 * INCH, 8);
        for end in [from, to] {
            parts.rubber.bar(
                end - Vec3::Z * 0.3 * INCH,
                end + Vec3::Z * 0.4 * INCH,
                0.9 * INCH,
                8,
            );
        }
    }
    parts.pieces.push(box_points(
        Vec3::new(0.0, (low - bottom + top) / 2.0, 0.0) * INCH,
        Vec3::new(face.size.x / 2.0, (low - bottom + top) / 2.0, 14.0) * INCH,
    ));
}

/// Solar cells: dark blue, a silver grid, `size` inches.
fn cells(size: Vec2) -> (Arc<Image>, UvMap) {
    let mut canvas = Canvas::new(size, 256, [0.05, 0.08, 0.18]);
    let (w, h) = (size.x / 2.0, size.y / 2.0);
    let mut lines = Vec::new();
    for k in 1..6 {
        let x = -w + size.x * k as f32 / 6.0;
        lines.push(rect(Vec2::new(x - 0.06, -h), Vec2::new(x + 0.06, h)));
        let y = -h + size.y * k as f32 / 6.0;
        lines.push(rect(Vec2::new(-w, y - 0.06), Vec2::new(w, y + 0.06)));
    }
    canvas.fill(&lines, &[], [0.6, 0.62, 0.66]);
    let uv = canvas.uv_map();
    (Arc::new(canvas.image()), uv)
}

fn add_beacon(parts: &mut Parts) {
    block(
        &mut parts.rubber,
        Vec3::new(0.0, 1.5, 0.0),
        Vec3::new(10.0, 1.5, 10.0),
    );
    rod(
        &mut parts.steel,
        Vec3::new(0.0, 3.0, 0.0),
        Vec3::new(0.0, 57.0, 0.0),
        1.5,
    );
    // The head: a yellow 12 inch section, its visor, its lamp.
    let middle = Vec3::new(0.0, 64.0, 0.0);
    block(&mut parts.yellow, middle, Vec3::new(7.0, 7.0, 4.0));
    let head = HeadAt {
        head: Head::Through,
        back: (middle + Vec3::Z * 4.0) * INCH,
    };
    visor(&mut parts.visors, &head, Vec2::ZERO, 6.5, 8.0);
    parts.lamps.push(LampAt {
        at: head.at(0.0, 0.0, 8.0),
        scale: 1.0,
    });
    rod(
        &mut parts.steel,
        Vec3::new(0.0, 56.0, 0.0),
        Vec3::new(0.0, 57.5, 0.0),
        2.2,
    );
    // The solar panel over it, facing up and back.
    rod(
        &mut parts.steel,
        Vec3::new(0.0, 71.0, 0.0),
        Vec3::new(0.0, 76.0, 1.0),
        0.6,
    );
    let tilt = 35.0_f32.to_radians();
    let up = Vec3::new(0.0, tilt.sin(), -tilt.cos());
    let n = Vec3::X.cross(up);
    let panel = Vec3::new(0.0, 77.5, 1.5);
    parts.metal.cuboid(
        panel * INCH,
        [Vec3::X, up, n],
        [8.0 * INCH, 8.0 * INCH, 0.6 * INCH],
    );
    let size = Vec2::new(15.0, 15.0);
    let (image, uv) = cells(size);
    let mut mesh = Mesh::default();
    let face = panel + n * 0.62;
    let corners = [
        (-size.x / 2.0, -size.y / 2.0),
        (size.x / 2.0, -size.y / 2.0),
        (size.x / 2.0, size.y / 2.0),
        (-size.x / 2.0, size.y / 2.0),
    ];
    quad(
        &mut mesh,
        corners.map(|(x, y)| (face + Vec3::X * x + up * y) * INCH),
        [n; 4],
        corners.map(|(x, y)| uv.at(Vec2::new(x, y))),
        n,
    );
    parts.cells = Some((mesh, image));
    parts.pieces.push(box_points(
        Vec3::new(0.0, 41.0, 0.0) * INCH,
        Vec3::new(10.0, 41.0, 10.0) * INCH,
    ));
}

fn add_rumble_strip(parts: &mut Parts) {
    block(
        &mut parts.rubber,
        Vec3::new(0.0, 0.22, 0.0),
        Vec3::new(66.0, 0.22, 6.5),
    );
    block(
        &mut parts.rubber,
        Vec3::new(0.0, 0.5, 0.0),
        Vec3::new(65.5, 0.06, 5.5),
    );
    for z in [-3.6, 0.0, 3.6] {
        block(
            &mut parts.orange,
            Vec3::new(0.0, 0.62, z),
            Vec3::new(65.0, 0.13, 0.7),
        );
    }
    parts.pieces.push(box_points(
        Vec3::new(0.0, 0.375, 0.0) * INCH,
        Vec3::new(66.0, 0.375, 6.5) * INCH,
    ));
}

/// The device's model (its origin the ground under its middle) and its
/// lamps.
pub(crate) fn device_model(settings: &DeviceSettings) -> Result<(Model, Vec<LampAt>), String> {
    let mut parts = Parts::default();
    let light = settings.lamps().is_some();
    match settings.device {
        Device::Cone | Device::SmallCone | Device::ChannelizerCone => {
            add_cone(&mut parts, settings.device)
        }
        Device::TubularMarker => add_tubular(&mut parts),
        Device::Drum => add_drum(&mut parts, light),
        Device::TypeIIBarricade => add_type_ii(&mut parts, settings.pass_left, light),
        Device::TypeIIIBarricade => {
            add_type_iii(&mut parts, settings.pass_left, settings.road_closed, light)
        }
        Device::FoldingBarricade => add_folding(&mut parts, settings.pass_left, light),
        Device::HazardBeacon => add_beacon(&mut parts),
        Device::RumbleStrip => add_rumble_strip(&mut parts),
        Device::ArrowBoard => add_arrow_board(&mut parts),
        Device::RollUpSign => add_roll_up(&mut parts, settings.sign, settings.pass_left),
        Device::MessageBoard => add_message_board(&mut parts),
        Device::SpeedTrailer => {
            add_speed_trailer(&mut parts, settings.speed_limit, settings.limit_sign)
        }
    }
    let look = |material: Material, [r, g, b]: [f32; 3]| {
        crate::sketch::material_look(material, Color3::new(r, g, b))
    };
    let sheeting = |name: &str, picture: Option<Arc<Image>>| ModelMaterial {
        name: name.to_owned(),
        base_color: if picture.is_some() {
            [1.0; 4]
        } else {
            [0.9, 0.9, 0.88, 1.0]
        },
        metalness: 0.0,
        roughness: 0.42,
        base_color_texture: picture,
        retroreflection: settings.reflectivity,
        ..ModelMaterial::default()
    };
    // Plastic and sheeting a season old (`worn`).
    for mesh in [
        &mut parts.orange,
        &mut parts.bands,
        &mut parts.board,
        &mut parts.yellow,
        &mut parts.visors,
    ] {
        wear(mesh);
    }
    let worn_plastic = |name: &str, colour: [f32; 3]| ModelMaterial {
        name: name.to_owned(),
        base_color_texture: Some(worn()),
        ..look(Material::Plastic, colour)
    };
    let mut primitives = Vec::new();
    primitives.extend(
        parts
            .orange
            .primitive(worn_plastic("WorkZoneOrange", ORANGE)),
    );
    primitives.extend(parts.bands.primitive(ModelMaterial {
        base_color: [0.9, 0.9, 0.88, 1.0],
        ..sheeting("WorkZoneSheeting", Some(worn()))
    }));
    primitives.extend(
        parts
            .board
            .primitive(worn_plastic("WorkZoneBoard", [0.9, 0.9, 0.88])),
    );
    primitives.extend(
        parts
            .rubber
            .primitive(look(Material::Plastic, [0.05, 0.05, 0.05])),
    );
    primitives.extend(parts.steel.primitive(galvanized()));
    let yellow = worn_plastic("WorkZoneYellow", [0.95, 0.72, 0.05]);
    primitives.extend(parts.yellow.primitive(yellow.clone()));
    primitives.extend(parts.visors.primitive(ModelMaterial {
        double_sided: true,
        ..yellow
    }));
    primitives.extend(parts.hoods.primitive(ModelMaterial {
        double_sided: true,
        ..look(Material::Plastic, [0.03, 0.03, 0.03])
    }));
    primitives.extend(parts.vinyl.primitive(ModelMaterial {
        name: "RollUpVinyl".to_owned(),
        ..look(Material::Fabric, [0.08, 0.08, 0.08])
    }));
    primitives.extend(parts.metal.primitive(aluminium()));
    if let Some(picture) = parts.stripes.take() {
        primitives.extend(
            parts
                .rails
                .primitive(sheeting("WorkZoneRailSheeting", Some(picture))),
        );
    }
    for (mesh, picture) in std::mem::take(&mut parts.signs) {
        let material = if settings.device == Device::RollUpSign {
            // Fluorescent vinyl gives back more than it's lit by in its own
            // colour: a little of its face glows.
            ModelMaterial {
                emissive: [0.12; 3],
                emissive_texture: Some(picture.clone()),
                ..sheeting("RollUpSheeting", Some(picture))
            }
        } else {
            sheeting("RoadSignSheeting", Some(picture))
        };
        primitives.extend(mesh.primitive(material));
    }
    if let Some((mesh, picture)) = parts.cells.take() {
        primitives.extend(mesh.primitive(ModelMaterial {
            name: "SolarCells".to_owned(),
            base_color: [1.0; 4],
            metalness: 0.3,
            roughness: 0.12,
            base_color_texture: Some(picture),
            ..ModelMaterial::default()
        }));
    }
    let model = Model::from_primitives_with_copies(primitives, parts.pieces)
        .map_err(|err| format!("{err:?}"))?;
    Ok((model, parts.lamps))
}

/// A WorkZoneDevice's device: one MeshPart named Device and its lamps.
pub(crate) fn make_device(
    world: &mut World,
    assets: &Assets,
    id: InstanceId,
    signals: &mut super::Signals,
) -> Outcome {
    signals.beacons.remove(&id);
    let Some(instance) = world.get(id) else {
        return (Vec::new(), Vec::new(), None);
    };
    let settings = DeviceSettings::of(instance);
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
    let (model, lamps) = match device_model(&settings) {
        Ok(made) => made,
        Err(why) => {
            return (
                Vec::new(),
                Vec::new(),
                Some(format!("The WorkZoneDevice `{name}` can't be made: {why}.")),
            );
        }
    };
    let turn = rotation_from_orientation(orientation);
    let orientation = Value::Vector3(orientation_from_rotation(turn));
    let place = |at: Vec3| Value::Vector3(vector3(position + turn * at));
    let model_id = format!(
        ":runtime/workzone{}.glb",
        NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let (center, size) = (Vec3::from(model.center), Vec3::from(model.size));
    assets.insert(&model_id, model);
    let mut results: Vec<InstanceId> = add_result(
        world,
        id,
        "Device",
        vec![
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(model_id.clone())),
            ("Position", place(center)),
            ("Orientation", orientation.clone()),
            ("Size", Value::Vector3(vector3(size))),
            ("CanCollide", can_collide),
        ],
    )
    .into_iter()
    .collect();
    if let Some(steady) = settings.lamps() {
        let (dark, lit) = signals.lens_models(Lamp::Yellow);
        let mut beacons = Vec::new();
        for lamp in lamps {
            let Some(lens) = assets.model_blocking(&dark) else {
                continue;
            };
            let at = lamp.at + Vec3::from(lens.center) * lamp.scale;
            let shown = if steady { &lit } else { &dark };
            if let Some(part) = add_result(
                world,
                id,
                "WarningLamp",
                vec![
                    ("Anchored", Value::Bool(true)),
                    ("MeshId", Value::String(shown.clone())),
                    ("Position", place(at)),
                    ("Orientation", orientation.clone()),
                    (
                        "Size",
                        Value::Vector3(vector3(Vec3::from(lens.size) * lamp.scale)),
                    ),
                    ("CanCollide", Value::Bool(false)),
                    ("CastShadow", Value::Bool(false)),
                ],
            ) {
                results.push(part);
                beacons.push(BeaconLamp {
                    part,
                    pattern: if steady {
                        Pattern::Steady
                    } else {
                        Pattern::Flash
                    },
                    dark: dark.clone(),
                    lit: lit.clone(),
                    shown: Some(steady),
                });
            }
        }
        if !beacons.is_empty() {
            signals.beacons.insert(id, beacons);
        }
    }
    if settings.device == Device::ArrowBoard {
        let mut groups = Vec::new();
        let mode = format!("{:?}", settings.arrow).to_lowercase();
        let side = if settings.pass_left { "left" } else { "right" };
        for (index, (lamps, pattern)) in arrow_groups(settings.arrow).into_iter().enumerate() {
            let lamps: Vec<Vec3> = lamps
                .into_iter()
                .map(|(c, r)| lamp_at(c, r, settings.pass_left))
                .collect();
            let path = |lit: bool| {
                format!(
                    ":runtime/arrow-board-{mode}-{side}-{index}-{}.glb",
                    if lit { "lit" } else { "dark" }
                )
            };
            let (dark, lit) = (path(false), path(true));
            let mut made = None;
            for (name, glow) in [(&dark, false), (&lit, true)] {
                if let Some(model) = arrow_lamps_model(&lamps, glow) {
                    made.get_or_insert((Vec3::from(model.center), Vec3::from(model.size)));
                    signals.ensure(name, || model);
                }
            }
            let Some((center, size)) = made else {
                continue;
            };
            if let Some(part) = add_result(
                world,
                id,
                "ArrowLamps",
                vec![
                    ("Anchored", Value::Bool(true)),
                    ("MeshId", Value::String(dark.clone())),
                    ("Position", place(center)),
                    ("Orientation", orientation.clone()),
                    ("Size", Value::Vector3(vector3(size))),
                    ("CanCollide", Value::Bool(false)),
                    ("CastShadow", Value::Bool(false)),
                ],
            ) {
                results.push(part);
                groups.push(BeaconLamp {
                    part,
                    pattern,
                    dark,
                    lit,
                    // Lit by the next `run_signals`.
                    shown: None,
                });
            }
        }
        if !groups.is_empty() {
            signals.beacons.insert(id, groups);
        }
    }
    // A message board's message (two in turn) or a speed trailer's
    // speed (flashing over the limit): one LED face, its pictures swapped.
    let shows = match settings.device {
        Device::MessageBoard => {
            let first = led_matrix(&settings.message, 8, 3);
            let second = led_matrix(&settings.second_message, 8, 3);
            let alternate = second.iter().flatten().any(|&lit| lit);
            Some((
                "Message",
                message_at(),
                first,
                second,
                if alternate {
                    Pattern::Alternate
                } else {
                    Pattern::Steady
                },
            ))
        }
        Device::SpeedTrailer if settings.shown_speed > 0 => Some((
            "SpeedDisplay",
            speed_at(),
            led_matrix(&settings.shown_speed.to_string(), 2, 1),
            led_matrix("", 2, 1),
            if settings.shown_speed > settings.speed_limit {
                Pattern::Flash
            } else {
                Pattern::Steady
            },
        )),
        _ => None,
    };
    if let Some((part_name, middle, first, second, pattern)) = shows {
        let path = |matrix: &[Vec<bool>]| {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::hash::DefaultHasher::new();
            matrix.hash(&mut hasher);
            middle.to_array().map(f32::to_bits).hash(&mut hasher);
            format!(":runtime/led-{:016x}.glb", hasher.finish())
        };
        let (lit, dark) = (path(&first), path(&second));
        let mut made = None;
        for (name, matrix) in [(&lit, &first), (&dark, &second)] {
            if let Some(model) = led_model(matrix, middle) {
                made.get_or_insert((Vec3::from(model.center), Vec3::from(model.size)));
                signals.ensure(name, || model);
            }
        }
        if let Some((center, size)) = made
            && let Some(part) = add_result(
                world,
                id,
                part_name,
                vec![
                    ("Anchored", Value::Bool(true)),
                    ("MeshId", Value::String(lit.clone())),
                    ("Position", place(center)),
                    ("Orientation", orientation.clone()),
                    ("Size", Value::Vector3(vector3(size))),
                    ("CanCollide", Value::Bool(false)),
                    ("CastShadow", Value::Bool(false)),
                ],
            )
        {
            results.push(part);
            signals.beacons.entry(id).or_default().push(BeaconLamp {
                part,
                pattern,
                dark,
                lit,
                shown: None,
            });
        }
    }
    (results, vec![model_id], None)
}

impl super::Signals {
    /// Lights every work zone lamp: steady ones always, flashing ones half
    /// of each second.
    pub(super) fn run_beacons(&mut self, world: &mut World, now: f64) {
        for lamps in self.beacons.values_mut() {
            for lamp in lamps.iter_mut() {
                let lit = lamp.pattern.lit(now);
                if lamp.shown == Some(lit) {
                    continue;
                }
                let mesh = if lit { &lamp.lit } else { &lamp.dark };
                let _ = world.set_property(lamp.part, "MeshId", Value::String(mesh.clone()));
                lamp.shown = Some(lit);
            }
        }
    }

    /// Seconds from `now` until a work zone lamp may next change, if one
    /// ever does.
    pub(super) fn beacons_wait(&self, now: f64) -> Option<f64> {
        self.beacons
            .values()
            .flatten()
            .filter_map(|lamp| lamp.pattern.wait(now))
            .min_by(f64::total_cmp)
    }
}
