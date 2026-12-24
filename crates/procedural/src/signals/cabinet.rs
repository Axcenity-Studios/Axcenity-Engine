//! A **SignalCabinet**: the box at the corner of a signalled junction
//! holding its controller. It's mill-finish aluminium (or painted), with a
//! full-height front door on a continuous hinge, a three-point latch
//! handle and its lock, the small police door (a switch panel to flash or
//! turn off the signals), filtered louvres at the door's foot, a roof that
//! overhangs to shed rain and a vent under it.
//!
//! Its `Position` is the ground under its middle (or under the middle of
//! the pole it's strapped to); its door looks along -Z, toward whoever
//! services it. `BaseMounted` stands on a concrete pad, 44 by 56 by 26
//! inches (a NEMA "P" cabinet); `Tall` is 24 by 66 by 30 (a narrow
//! cabinet with doors front and back); `PoleMounted` is 24 by 40 by 16,
//! 30 inches off the ground on two band clamps. `BatteryBackup` adds the
//! battery cabinet beside it; `ServiceMeter` the power company's meter
//! pedestal on the other side.

use axcenity_assets::{Assets, Model, ModelMaterial};
use axcenity_core::{Color3, InstanceId, Material, Value, World};
use glam::Vec3;

use super::{box_points, item, nut, tube};
use crate::signs::{INCH, Mesh, aluminium, galvanized};
use crate::{
    NEXT_MODEL, Outcome, add_result, orientation_from_rotation, rotation_from_orientation, v3,
    vector3,
};

/// Which cabinet it is (`Kind`, `Enum.SignalCabinetKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CabinetKind {
    BaseMounted,
    Tall,
    PoleMounted,
}

impl CabinetKind {
    fn named(name: &str) -> CabinetKind {
        match name {
            "Tall" => CabinetKind::Tall,
            "PoleMounted" => CabinetKind::PoleMounted,
            _ => CabinetKind::BaseMounted,
        }
    }

    /// Its width, height and depth, inches.
    pub(crate) fn size(self) -> Vec3 {
        match self {
            CabinetKind::BaseMounted => Vec3::new(44.0, 56.0, 26.0),
            CabinetKind::Tall => Vec3::new(24.0, 66.0, 30.0),
            CabinetKind::PoleMounted => Vec3::new(24.0, 40.0, 16.0),
        }
    }
}

/// A SignalCabinet's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct CabinetSettings {
    pub kind: CabinetKind,
    pub battery_backup: bool,
    pub service_meter: bool,
    /// Its paint, sRGB, or None for bare aluminium.
    pub paint: Option<[f32; 3]>,
}

impl CabinetSettings {
    pub fn of(instance: &axcenity_core::Instance) -> CabinetSettings {
        let flag = |name: &str| instance.property(name) == Some(&Value::Bool(true));
        let paint = instance
            .property("PaintColor")
            .and_then(|value| match value {
                Value::Color3(c) => Some([c.r, c.g, c.b]),
                _ => None,
            })
            .unwrap_or([0.29, 0.37, 0.27]);
        CabinetSettings {
            kind: CabinetKind::named(&item(instance, "Kind")),
            battery_backup: flag("BatteryBackup"),
            service_meter: flag("ServiceMeter"),
            paint: flag("Painted").then_some(paint),
        }
    }
}

/// A SignalCabinet's cabinet: one MeshPart named Cabinet.
pub(crate) fn make_cabinet(world: &mut World, assets: &Assets, id: InstanceId) -> Outcome {
    let Some(instance) = world.get(id) else {
        return (Vec::new(), Vec::new(), None);
    };
    let settings = CabinetSettings::of(instance);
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
    let model = match cabinet_model(&settings) {
        Ok(model) => model,
        Err(why) => {
            return (
                Vec::new(),
                Vec::new(),
                Some(format!("The SignalCabinet `{name}` can't be made: {why}.")),
            );
        }
    };
    let turn = rotation_from_orientation(orientation);
    let model_id = format!(
        ":runtime/cabinet{}.glb",
        NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    );
    let (center, size) = (Vec3::from(model.center), Vec3::from(model.size));
    assets.insert(&model_id, model);
    let properties = vec![
        ("Anchored", Value::Bool(true)),
        ("MeshId", Value::String(model_id.clone())),
        (
            "Position",
            Value::Vector3(vector3(position + turn * center)),
        ),
        (
            "Orientation",
            Value::Vector3(orientation_from_rotation(turn)),
        ),
        ("Size", Value::Vector3(vector3(size))),
        ("CanCollide", can_collide),
    ];
    let results = add_result(world, id, "Cabinet", properties)
        .into_iter()
        .collect();
    (results, vec![model_id], None)
}

/// The meshes a cabinet is gathered in, one a material.
#[derive(Default)]
struct Parts {
    shell: Mesh,
    /// Gaps, vent openings and gaskets.
    dark: Mesh,
    /// Stainless handles, hinges and locks.
    steel: Mesh,
    galvanized: Mesh,
    /// The meter pedestal's grey paint.
    grey: Mesh,
    concrete: Mesh,
    glass: Mesh,
    pieces: Vec<Vec<[f32; 3]>>,
}

/// A box round `center`, `half` along each axis, both in inches.
pub(super) fn block(mesh: &mut Mesh, center: Vec3, half: Vec3) {
    mesh.cuboid(
        center * INCH,
        [Vec3::X, Vec3::Y, Vec3::Z],
        (half * INCH).to_array(),
    );
}

/// A round bar from `from` to `to` (inches), `radius` inches thick.
pub(super) fn rod(mesh: &mut Mesh, from: Vec3, to: Vec3, radius: f32) {
    mesh.bar(from * INCH, to * INCH, radius * INCH, 12);
}

/// What a cabinet body has on its door.
#[derive(Clone, Copy)]
struct Door {
    police: bool,
}

/// A cabinet body `size` (inches) standing on `foot`, its middle at
/// `middle` across and deep: its walls, roof, base rail, door with
/// hinge, handle, lock and louvres, and the vent under its roof.
fn add_body(parts: &mut Parts, middle: Vec3, foot: f32, size: Vec3, door: Door) {
    let (w, h, d) = (size.x, size.y, size.z);
    let at = |x: f32, y: f32, z: f32| middle + Vec3::new(x, foot + y, z);
    let front = -d / 2.0;
    block(
        &mut parts.shell,
        at(0.0, h / 2.0, 0.0),
        Vec3::new(w / 2.0, h / 2.0, d / 2.0),
    );
    // The roof: a drip edge an inch out all round, a crown on it.
    block(
        &mut parts.shell,
        at(0.0, h + 0.6, 0.0),
        Vec3::new(w / 2.0 + 1.0, 0.6, d / 2.0 + 1.0),
    );
    block(
        &mut parts.shell,
        at(0.0, h + 1.45, 0.0),
        Vec3::new(w / 2.0 + 0.5, 0.25, d / 2.0 + 0.5),
    );
    // The base rail round its foot.
    block(
        &mut parts.shell,
        at(0.0, 0.75, 0.0),
        Vec3::new(w / 2.0 + 0.35, 0.75, d / 2.0 + 0.35),
    );
    // The vent under the roof's front edge.
    block(
        &mut parts.dark,
        at(0.0, h - 0.9, front - 0.01),
        Vec3::new(w / 2.0 - 2.0, 0.35, 0.02),
    );
    // The door: 1.2 inches in from each side, 2 from the foot and the
    // top, standing an eighth out; the gap round it dark.
    let (door_half, door_bottom, door_top) = (w / 2.0 - 1.2, 2.0, h - 2.0);
    let door_mid = (door_bottom + door_top) / 2.0;
    let door_half_h = (door_top - door_bottom) / 2.0;
    let face = front - 0.12;
    block(
        &mut parts.dark,
        at(0.0, door_mid, front - 0.03),
        Vec3::new(door_half + 0.2, door_half_h + 0.2, 0.03),
    );
    block(
        &mut parts.shell,
        at(0.0, door_mid, front - 0.07),
        Vec3::new(door_half, door_half_h, 0.06),
    );
    // A continuous hinge down the door's edge on the reader's right
    // (-X); its knuckle every 4 inches.
    rod(
        &mut parts.steel,
        at(-door_half - 0.1, door_bottom + 0.5, face - 0.2),
        at(-door_half - 0.1, door_top - 0.5, face - 0.2),
        0.28,
    );
    let mut y = door_bottom + 2.0;
    while y < door_top - 1.5 {
        rod(
            &mut parts.steel,
            at(-door_half - 0.1, y, face - 0.2),
            at(-door_half - 0.1, y + 0.15, face - 0.2),
            0.36,
        );
        y += 4.0;
    }
    // The three-point latch handle near the other edge, its lock above.
    let handle_x = door_half - 3.0;
    let handle_y = door_bottom + (door_top - door_bottom) * 0.42;
    block(
        &mut parts.steel,
        at(handle_x, handle_y, face - 0.08),
        Vec3::new(1.1, 3.6, 0.08),
    );
    rod(
        &mut parts.steel,
        at(handle_x, handle_y + 2.2, face - 0.1),
        at(handle_x, handle_y + 2.2, face - 1.5),
        0.4,
    );
    rod(
        &mut parts.steel,
        at(handle_x, handle_y + 2.6, face - 1.5),
        at(handle_x, handle_y - 3.2, face - 1.5),
        0.45,
    );
    rod(
        &mut parts.steel,
        at(handle_x, handle_y + 5.2, face),
        at(handle_x, handle_y + 5.2, face - 0.45),
        0.55,
    );
    block(
        &mut parts.dark,
        at(handle_x, handle_y + 5.2, face - 0.46),
        Vec3::new(0.06, 0.28, 0.01),
    );
    // The police door: 9 by 11 inches in the door's top corner on the
    // handle's side, its own small lock.
    if door.police {
        let (px, py) = (door_half - 7.0, door_top - 9.0);
        block(
            &mut parts.dark,
            at(px, py, face - 0.02),
            Vec3::new(4.7, 5.7, 0.02),
        );
        block(
            &mut parts.shell,
            at(px, py, face - 0.06),
            Vec3::new(4.5, 5.5, 0.05),
        );
        rod(
            &mut parts.steel,
            at(px + 3.2, py, face - 0.1),
            at(px + 3.2, py, face - 0.45),
            0.4,
        );
        rod(
            &mut parts.steel,
            at(px - 4.6, py - 4.5, face - 0.15),
            at(px - 4.6, py + 4.5, face - 0.15),
            0.2,
        );
    }
    // The filtered louvres at the door's foot: slats turned down, a
    // frame round them, dark behind.
    let vent_w = (w - 14.0).max(w / 2.0).min(20.0);
    let (vent_y, vent_h) = (door_bottom + 6.5, 7.0);
    block(
        &mut parts.dark,
        at(0.0, vent_y, face - 0.01),
        Vec3::new(vent_w / 2.0, vent_h / 2.0, 0.01),
    );
    for (x, y, hx, hy) in [
        (0.0, vent_y + vent_h / 2.0 + 0.25, vent_w / 2.0 + 0.5, 0.25),
        (0.0, vent_y - vent_h / 2.0 - 0.25, vent_w / 2.0 + 0.5, 0.25),
        (vent_w / 2.0 + 0.25, vent_y, 0.25, vent_h / 2.0),
        (-vent_w / 2.0 - 0.25, vent_y, 0.25, vent_h / 2.0),
    ] {
        block(
            &mut parts.shell,
            at(x, y, face - 0.35),
            Vec3::new(hx, hy, 0.35),
        );
    }
    let slant = 40.0_f32.to_radians();
    let across = Vec3::new(0.0, slant.cos(), -slant.sin());
    let slats = (vent_h / 1.0).floor() as usize;
    for k in 0..slats {
        let y = vent_y - vent_h / 2.0 + 0.5 + k as f32;
        parts.shell.cuboid(
            at(0.0, y, face - 0.35) * INCH,
            [Vec3::X, across, Vec3::X.cross(across)],
            [vent_w / 2.0 * INCH, 0.55 * INCH, 0.05 * INCH],
        );
    }
    parts.pieces.push(box_points(
        at(0.0, (h + 1.7) / 2.0, 0.0) * INCH,
        Vec3::new(w / 2.0 + 1.0, (h + 1.7) / 2.0, d / 2.0 + 1.0) * INCH,
    ));
}

/// A concrete pad `half` (inches) round `middle`, its top `top` inches
/// up and its foot 3 inches down.
fn add_pad(parts: &mut Parts, middle: Vec3, half: Vec2In, top: f32) {
    block(
        &mut parts.concrete,
        middle + Vec3::new(0.0, (top - 3.0) / 2.0, 0.0),
        Vec3::new(half.0, (top + 3.0) / 2.0, half.1),
    );
}

/// Half a pad's width and depth, inches.
#[derive(Clone, Copy)]
struct Vec2In(f32, f32);

/// The power company's meter pedestal: a grey painted steel box on its own
/// pad, the meter's glass dome on its front.
fn add_meter(parts: &mut Parts, middle: Vec3) {
    add_pad(parts, middle, Vec2In(9.0, 9.0), 3.0);
    let box_at = middle + Vec3::new(0.0, 3.0, 0.0);
    block(
        &mut parts.grey,
        box_at + Vec3::new(0.0, 26.0, 0.0),
        Vec3::new(5.5, 26.0, 4.5),
    );
    block(
        &mut parts.grey,
        box_at + Vec3::new(0.0, 52.6, 0.0),
        Vec3::new(6.2, 0.6, 5.2),
    );
    // The disconnect switch's handle under the meter.
    block(
        &mut parts.steel,
        box_at + Vec3::new(-3.0, 26.0, -4.7),
        Vec3::new(0.5, 2.0, 0.4),
    );
    // The meter: its ring and the dome.
    let meter = box_at + Vec3::new(0.0, 40.0, -4.5);
    let ring: Vec<(Vec3, f32)> = [(0.0, 3.9), (-1.2, 3.9), (-1.2, 3.5)]
        .iter()
        .map(|&(z, r)| ((meter + Vec3::new(0.0, 0.0, z)) * INCH, r * INCH))
        .collect();
    tube(&mut parts.steel, &ring, 24, Vec3::Y, 4.0 * INCH);
    let dome: Vec<(Vec3, f32)> = [
        (-1.2, 3.4),
        (-3.6, 3.4),
        (-4.6, 3.0),
        (-5.2, 2.2),
        (-5.5, 1.0),
        (-5.55, 0.1),
    ]
    .iter()
    .map(|&(z, r)| ((meter + Vec3::new(0.0, 0.0, z)) * INCH, r * INCH))
    .collect();
    tube(&mut parts.glass, &dome, 24, Vec3::Y, 4.0 * INCH);
    parts.pieces.push(box_points(
        (box_at + Vec3::new(0.0, 26.6, 0.0)) * INCH,
        Vec3::new(6.2, 26.6, 5.2) * INCH,
    ));
}

/// The band clamps strapping a pole-mounted cabinet to a 12 inch pole
/// behind it, the pole's middle at `pole`.
fn add_clamps(parts: &mut Parts, pole: Vec3, back: f32, foot: f32, height: f32) {
    let radius = 6.0;
    for y in [foot + 6.0, foot + height - 6.0] {
        let rings: Vec<(Vec3, f32)> = [y - 1.0, y + 1.0]
            .iter()
            .map(|&y| ((pole + Vec3::Y * y) * INCH, (radius + 0.2) * INCH))
            .collect();
        tube(&mut parts.galvanized, &rings, 24, Vec3::Z, 4.0 * INCH);
        // A channel from the band to the cabinet's back, its bolts.
        let reach = pole.z - radius - back;
        block(
            &mut parts.galvanized,
            Vec3::new(pole.x, y, back + reach / 2.0),
            Vec3::new(1.5, 1.5, reach / 2.0 + 0.1),
        );
        for x in [-0.8, 0.8] {
            nut(
                &mut parts.galvanized,
                Vec3::new(pole.x + x, y + 1.5, back + reach / 2.0) * INCH,
                Vec3::Y,
                0.56,
                0.35,
            );
        }
    }
}

/// The cabinet's model, its origin the ground under its middle (or
/// under its pole's).
pub(crate) fn cabinet_model(settings: &CabinetSettings) -> Result<Model, String> {
    let mut parts = Parts::default();
    let size = settings.kind.size();
    let (w, d) = (size.x, size.z);
    let battery = Vec3::new(16.0, (size.y - 10.0).min(44.0), d.min(18.0));
    let battery_at = Vec3::new(
        w / 2.0 + 0.8 + battery.x / 2.0,
        0.0,
        -d / 2.0 + battery.z / 2.0,
    );
    match settings.kind {
        CabinetKind::BaseMounted | CabinetKind::Tall => {
            let top = 4.0;
            // The pad: 4 inches round the back and sides, 8 in front.
            let right = w / 2.0 + 4.0;
            let left = if settings.battery_backup {
                battery_at.x + battery.x / 2.0 + 4.0
            } else {
                right
            };
            add_pad(
                &mut parts,
                Vec3::new((left - right) / 2.0, 0.0, -2.0),
                Vec2In((left + right) / 2.0, d / 2.0 + 6.0),
                top,
            );
            add_body(&mut parts, Vec3::ZERO, top, size, Door { police: true });
            if settings.battery_backup {
                add_body(&mut parts, battery_at, top, battery, Door { police: false });
            }
            if settings.service_meter {
                add_meter(&mut parts, Vec3::new(-(right + 16.0), 0.0, 0.0));
            }
        }
        CabinetKind::PoleMounted => {
            let foot = 30.0;
            // The pole's middle is the origin; the cabinet in front.
            let middle = Vec3::new(0.0, 0.0, -(d / 2.0 + 1.5 + 6.0));
            add_body(&mut parts, middle, foot, size, Door { police: true });
            add_clamps(&mut parts, Vec3::ZERO, middle.z + d / 2.0, foot, size.y);
            if settings.battery_backup {
                add_body(
                    &mut parts,
                    middle + battery_at,
                    foot,
                    battery,
                    Door { police: false },
                );
            }
            if settings.service_meter {
                add_meter(&mut parts, Vec3::new(-(w / 2.0 + 20.0), 0.0, middle.z));
            }
        }
    }
    let shell = match settings.paint {
        Some([r, g, b]) => {
            crate::sketch::material_look(Material::SmoothPlastic, Color3::new(r, g, b))
        }
        // Mill finish reads light grey, not a mirror: oxidised and
        // dusty, it scatters most of the light.
        None => ModelMaterial {
            name: "CabinetAluminium".to_owned(),
            base_color: [0.86, 0.87, 0.88, 1.0],
            metalness: 0.45,
            roughness: 0.55,
            ..aluminium()
        },
    };
    let mut primitives = Vec::new();
    primitives.extend(parts.shell.primitive(shell));
    primitives.extend(parts.dark.primitive(ModelMaterial {
        name: "CabinetGap".to_owned(),
        base_color: [0.02, 0.02, 0.02, 1.0],
        metalness: 0.0,
        roughness: 0.9,
        ..ModelMaterial::default()
    }));
    primitives.extend(parts.steel.primitive(ModelMaterial {
        name: "CabinetStainless".to_owned(),
        base_color: [0.62, 0.62, 0.63, 1.0],
        metalness: 1.0,
        roughness: 0.28,
        ..ModelMaterial::default()
    }));
    primitives.extend(parts.galvanized.primitive(galvanized()));
    primitives.extend(parts.grey.primitive(crate::sketch::material_look(
        Material::SmoothPlastic,
        Color3::new(0.58, 0.6, 0.6),
    )));
    primitives.extend(parts.concrete.primitive(crate::sketch::material_look(
        Material::Concrete,
        Color3::new(0.62, 0.61, 0.58),
    )));
    primitives.extend(parts.glass.primitive(ModelMaterial {
        name: "MeterGlass".to_owned(),
        base_color: [0.55, 0.58, 0.6, 1.0],
        metalness: 0.0,
        roughness: 0.05,
        ..ModelMaterial::default()
    }));
    Model::from_primitives_with_copies(primitives, parts.pieces).map_err(|err| format!("{err:?}"))
}
