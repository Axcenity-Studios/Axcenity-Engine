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
use crate::signs::canvas::{Canvas, Rgb, UvMap, rect};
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
            _ => Device::Cone,
        }
    }

    /// Every device, in the order of the enum.
    #[cfg(test)]
    pub const ALL: [Device; 10] = [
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
}

impl DeviceSettings {
    pub fn of(instance: &axcenity_core::Instance) -> DeviceSettings {
        DeviceSettings {
            device: Device::named(&item(instance, "Device")),
            light: WarningLight::named(&item(instance, "WarningLight")),
            pass_left: item(instance, "PassSide") == "Left",
            road_closed: instance.property("RoadClosed") != Some(&Value::Bool(false)),
            reflectivity: number(instance, "Reflectivity", 1.0).clamp(0.0, 1.0) as f32,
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

/// One device's warning lamp, lit each frame by `run_signals`.
pub(crate) struct BeaconLamp {
    part: InstanceId,
    steady: bool,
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
    /// Aluminium: a sign's back, a solar panel's frame.
    metal: Mesh,
    /// The striped sheeting on rails, drawn on `stripes`.
    rails: Mesh,
    stripes: Option<Arc<Image>>,
    /// A sign's face and its picture.
    sign: Option<(Mesh, Arc<Image>)>,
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
            parts.sign = Some((mesh, face.image.clone()));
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
    primitives.extend(parts.metal.primitive(aluminium()));
    if let Some(picture) = parts.stripes.take() {
        primitives.extend(
            parts
                .rails
                .primitive(sheeting("WorkZoneRailSheeting", Some(picture))),
        );
    }
    if let Some((mesh, picture)) = parts.sign.take() {
        primitives.extend(mesh.primitive(sheeting("RoadSignSheeting", Some(picture))));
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
                    steady,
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
    (results, vec![model_id], None)
}

impl super::Signals {
    /// Lights every work zone lamp: steady ones always, flashing ones half
    /// of each second.
    pub(super) fn run_beacons(&mut self, world: &mut World, now: f64) {
        let on = flash_on(now);
        for lamps in self.beacons.values_mut() {
            for lamp in lamps.iter_mut() {
                let lit = lamp.steady || on;
                if lamp.shown == Some(lit) {
                    continue;
                }
                let mesh = if lit { &lamp.lit } else { &lamp.dark };
                let _ = world.set_property(lamp.part, "MeshId", Value::String(mesh.clone()));
                lamp.shown = Some(lit);
            }
        }
    }

    /// Whether any work zone lamp flashes.
    pub(super) fn beacons_flash(&self) -> bool {
        self.beacons
            .values()
            .any(|lamps| lamps.iter().any(|lamp| !lamp.steady))
    }
}
