//! A built-in vehicle made into a project: its model files
//! ([`files`]) and the Instances that drive it ([`build`]). The files are
//! the body (with its cabin and the convex pieces it collides as), one
//! wheel and the steering wheel, in units, each centred on its own
//! middle; the Instances are a Model of ordinary MeshParts with a
//! VehicleSeat, a Seat per passenger and a VehicleWheel per wheel, as
//! Make Drivable would leave an imported car. The body's paint is a
//! SurfaceAppearance (`Paint`), so a car is repainted by its Color.

use axcenity_assets::Primitive;
use axcenity_core::{ClassName, Color3, InstanceId, Value, Vector3, World};
use axcenity_mesh_edit::MaterialMaps;
use glam::{DQuat, DVec3};

use super::panel_line::{COLOR_FILE, NORMAL_FILE};
use super::{LIVERY, Look, Mesh, PAINT, UPHOLSTERY, Vehicle, units};
use crate::street_kit::m;

/// The model files a vehicle is drawn from, by file name.
pub const BODY_FILE: &str = "Body.glb";
pub const WHEEL_FILE: &str = "Wheel.glb";
pub const STEERING_FILE: &str = "SteeringWheel.glb";
/// A sign's file: its plate, a centimetre thick, its face to -Z.
pub fn sign_file(name: &str) -> String {
    format!("{name}.glb")
}

/// The body's paint in its file: white, so the `Paint` SurfaceAppearance's
/// Color is the colour it's drawn.
const PAINT_BASE: Color3 = Color3::new(1.0, 1.0, 1.0);

/// Where the cabin's photographed maps go, in each vehicle's own folder
/// (`assets/vehicles/<Name>/textures/`): a model's files must be beside it.
pub const TEXTURES_FOLDER: &str = "textures";

/// The cabin's maps (`assets/vehicles/textures/README.md`): each look
/// drawn with one, the set's name and the metres one copy covers.
pub const TEXTURED: [(Look, &str, f64); 6] = [
    (Look::Upholstery, "seat_fabric", 0.25),
    (Look::SeatInsert, "seat_fabric", 0.25),
    (Look::Headliner, "seat_fabric", 0.4),
    (Look::Carpet, "car_carpet", 0.6),
    (Look::DashSoft, "soft_grain", 0.35),
    (Look::InteriorPlastic, "soft_grain", 0.2),
];

/// Every map file the cabin uses, by its name in its [`TEXTURES_FOLDER`].
pub fn texture_files() -> Vec<String> {
    let mut sets: Vec<&str> = TEXTURED.iter().map(|(_, set, _)| *set).collect();
    sets.dedup();
    sets.sort();
    sets.dedup();
    sets.iter()
        .flat_map(|set| ["color", "normal", "orm"].map(|map| format!("{set}_{map}.jpg")))
        .collect()
}

/// The grey a cabin map averages (linear), which its look's colour is
/// divided by so a textured look comes out its own colour.
const MAP_GREY: f32 = 0.62;

/// The maps `look` is drawn with, named from a vehicle's own folder, and
/// how many copies a metre holds, if it has any.
fn maps_of(look: Look) -> Option<(MaterialMaps, f64)> {
    let (_, set, metres) = TEXTURED.iter().find(|(l, _, _)| *l == look)?;
    let file = |map: &str| Some(format!("{TEXTURES_FOLDER}/{set}_{map}.jpg"));
    Some((
        MaterialMaps {
            base_color: file("color"),
            normal: file("normal"),
            metal_rough: file("orm"),
            occlusion: file("orm"),
            ..MaterialMaps::default()
        },
        1.0 / metres,
    ))
}

/// A mesh's box in metres: its middle and size.
fn bounds(mesh: &Mesh) -> (DVec3, DVec3) {
    let (mut low, mut high) = (DVec3::splat(f64::MAX), DVec3::splat(f64::MIN));
    for (_, body) in &mesh.bodies {
        for p in &body.positions {
            let p = DVec3::new(p[0].into(), p[1].into(), p[2].into());
            low = low.min(p);
            high = high.max(p);
        }
    }
    ((low + high) / 2.0, high - low)
}

/// `mesh` moved by `by` metres.
fn moved(mesh: &Mesh, by: DVec3) -> Mesh {
    let mut out = mesh.clone();
    let shift = |p: &mut [f32; 3]| {
        p[0] += by.x as f32;
        p[1] += by.y as f32;
        p[2] += by.z as f32;
    };
    for (_, body) in &mut out.bodies {
        body.positions.iter_mut().for_each(shift);
        for piece in &mut body.pieces {
            piece.iter_mut().for_each(shift);
        }
    }
    out
}

/// `mesh` turned `pitch` degrees about X (round the origin).
fn pitched(mesh: &Mesh, pitch: f64) -> Mesh {
    let turn = DQuat::from_rotation_x(pitch.to_radians());
    let mut out = mesh.clone();
    let apply = |p: &mut [f32; 3]| {
        let v = turn * DVec3::new(p[0].into(), p[1].into(), p[2].into());
        *p = [v.x as f32, v.y as f32, v.z as f32];
    };
    for (_, body) in &mut out.bodies {
        body.positions.iter_mut().for_each(apply);
        body.normals.iter_mut().for_each(apply);
        for piece in &mut body.pieces {
            piece.iter_mut().for_each(apply);
        }
    }
    out
}

/// The steering wheel turned so its column runs along +Z (toward the
/// driver), as physics turns a VehicleSeat's `SteeringWheel` round its
/// own Z, and the degrees about X that tip it back to where it's held.
fn upright_steering_wheel(vehicle: &Vehicle) -> (Mesh, f64) {
    let axis = vehicle.steering_axis;
    let tip = axis.y.atan2(axis.z).to_degrees();
    (pitched(&vehicle.steering_wheel, tip), -tip)
}

/// `mesh` as glTF objects in units: one object named `name` with a
/// primitive per look, and an object `<name>_COL<n>` per convex piece it
/// collides as (only the corners of a piece are read). Untextured, the
/// mapped looks are plain colours.
fn objects(mesh: &Mesh, name: &str, textured: bool) -> Vec<(String, Vec<Primitive>)> {
    let mut primitives = Vec::new();
    let mut pieces = Vec::new();
    for (look, body) in &mesh.bodies {
        let mut material = look.material(PAINT_BASE, UPHOLSTERY);
        let mut uvs = body.uvs.clone();
        // The paint is drawn with the panel line's map: all of it at the
        // map's plain edge, but the strips along its panels' edges.
        if matches!(look, Look::Paint | Look::Livery) {
            uvs = vec![[0.0, 0.0]; uvs.len()];
        }
        if let Some((_, per_metre)) = maps_of(*look).filter(|_| textured) {
            // Mapped in metres along the way each face faces, so a map's
            // threads and grain are their real size everywhere.
            uvs = body
                .positions
                .iter()
                .zip(&body.normals)
                .map(|(p, n)| {
                    let at = |v: &[f32; 3]| DVec3::new(v[0].into(), v[1].into(), v[2].into());
                    super::shell::uv(at(p), at(n)).map(|c| (c * per_metre) as f32)
                })
                .collect();
            for c in &mut material.base_color[..3] {
                *c = (*c / MAP_GREY).min(1.0);
            }
        }
        let body = units(body);
        primitives.push(Primitive::new(
            body.positions.clone(),
            body.normals.clone(),
            uvs,
            body.indices.clone(),
            material,
        ));
        pieces.extend(body.pieces.iter().cloned());
    }
    let mut objects = vec![(name.to_owned(), primitives)];
    for (n, piece) in pieces.into_iter().enumerate() {
        let count = piece.len() as u32;
        let indices = (1..count.saturating_sub(1))
            .flat_map(|k| [0, k, k + 1])
            .collect();
        let corners = Primitive::new(
            piece,
            vec![[0.0, 1.0, 0.0]; count as usize],
            Vec::new(),
            indices,
            Look::Underbody.material(PAINT_BASE, UPHOLSTERY),
        );
        objects.push((format!("{name}_COL{}", n + 1), vec![corners]));
    }
    objects
}

/// Puts the panel line's maps into `assets` for a vehicle whose files are
/// kept in memory under `folder` ([`plain_files`]), where they can't be
/// read from a folder: its paint's SurfaceAppearances name them there.
pub fn put_line_maps(assets: &axcenity_assets::Assets, folder: &str) {
    for (name, image) in super::panel_line::images() {
        assets.put_texture(&format!("{folder}/{TEXTURES_FOLDER}/{name}"), image);
    }
}

/// The vehicle's model files, by name ([`BODY_FILE`], [`WHEEL_FILE`],
/// [`STEERING_FILE`]): `.glb` bytes, each centred on its middle (the
/// wheel on its axle). The cabin's maps are read from
/// [`TEXTURES_FOLDER`] beside them ([`texture_files`]); the panel line's
/// maps, which are made, are among the files, in that folder.
pub fn files(vehicle: &Vehicle) -> Vec<(String, Vec<u8>)> {
    files_with(vehicle, true)
}

/// [`files`] with no cabin maps, its looks in plain colours: for a
/// vehicle kept only in memory, where there's no folder for the maps
/// beside its models (a transit line's buses, when the project has no
/// City Bus of its own).
pub fn plain_files(vehicle: &Vehicle) -> Vec<(String, Vec<u8>)> {
    files_with(vehicle, false)
}

fn files_with(vehicle: &Vehicle, textured: bool) -> Vec<(String, Vec<u8>)> {
    let (body_middle, _) = bounds(&vehicle.body);
    let (steering, _) = upright_steering_wheel(vehicle);
    let (steering_middle, _) = bounds(&steering);
    let maps: Vec<(String, MaterialMaps)> = TEXTURED
        .iter()
        .filter(|_| textured)
        .filter_map(|(look, _, _)| Some((look.name().to_owned(), maps_of(*look)?.0)))
        .collect();
    let glb = |mesh: &Mesh, name: &str| {
        axcenity_mesh_edit::write_objects_glb(&objects(mesh, name, textured), &maps)
    };
    let mut files = vec![
        (
            BODY_FILE.to_owned(),
            glb(&moved(&vehicle.body, -body_middle), "Body"),
        ),
        (WHEEL_FILE.to_owned(), glb(&wheel_centred(vehicle), "Wheel")),
        (
            STEERING_FILE.to_owned(),
            glb(&moved(&steering, -steering_middle), "SteeringWheel"),
        ),
    ];
    for (name, bytes) in super::panel_line::files() {
        files.push((format!("{TEXTURES_FOLDER}/{name}"), bytes));
    }
    for sign in &vehicle.signs {
        let mut plate = Mesh::default();
        plate.add(
            Look::GlossBlack,
            crate::vehicles::trim::blob(
                DVec3::ZERO,
                [DVec3::X, DVec3::Y, DVec3::Z],
                [sign.size.0 / 2.0, sign.size.1 / 2.0, 0.005],
                12.0,
                8,
            ),
        );
        files.push((sign_file(sign.name), glb(&plate, sign.name)));
    }
    for leaf in &vehicle.doors {
        let (middle, _) = bounds(&leaf.mesh);
        files.push((
            format!("{}.glb", leaf.name),
            glb(&moved(&leaf.mesh, -middle), leaf.name),
        ));
    }
    for script in &vehicle.scripts {
        files.push((script_file(script.name), script.source.as_bytes().to_vec()));
    }
    files
}

/// The file a vehicle's script `name` is written to beside its models.
pub fn script_file(name: &str) -> String {
    format!("{name}.server.lua")
}

/// The wheel moved so its box's middle is on its axle (across, the brake
/// disc inside makes it a little off).
fn wheel_centred(vehicle: &Vehicle) -> Mesh {
    let (middle, _) = bounds(&vehicle.wheel);
    moved(&vehicle.wheel, DVec3::new(0.0, -middle.y, -middle.z))
}

fn v3(p: DVec3) -> Vector3 {
    let tidy = |v: f64| ((v * 1000.0).round() / 1000.0 + 0.0) as f32;
    Vector3::new(tidy(p.x), tidy(p.y), tidy(p.z))
}

fn units_of(p: DVec3) -> DVec3 {
    DVec3::new(m(p.x), m(p.y), m(p.z))
}

/// How hard a car falls, units a second squared, when the Workspace
/// doesn't say.
const GRAVITY: f64 = 196.2;

/// A new `class` named `name` in `parent`, with `properties`.
fn make(
    world: &mut World,
    class: ClassName,
    name: &str,
    parent: InstanceId,
    properties: Vec<(&str, Value)>,
) -> InstanceId {
    let id = world.create(class).expect("not a service");
    world.set_name(id, name).expect("just made");
    for (property, value) in properties {
        world
            .set_property(id, property, value)
            .unwrap_or_else(|_| panic!("{class:?} has {property}"));
    }
    world.set_parent(id, Some(parent)).expect("a new Instance");
    id
}

/// `part` welded to `body`, the weld in `part`.
fn weld(world: &mut World, body: InstanceId, part: InstanceId, name: &str) {
    make(
        world,
        ClassName::WeldConstraint,
        name,
        part,
        vec![
            ("Part0", Value::Instance(Some(body))),
            ("Part1", Value::Instance(Some(part))),
        ],
    );
}

/// Makes `vehicle` in `world` with no parent yet, standing on the ground
/// at `at` (units), facing -Z, its files at `folder` in the project
/// (`assets/vehicles/Sedan`): returns the Model.
pub fn build(world: &mut World, vehicle: &Vehicle, folder: &str, at: Vector3) -> InstanceId {
    let at = DVec3::new(at.x.into(), at.y.into(), at.z.into());
    let place = |p: DVec3| v3(at + units_of(p));
    let model = world.create(ClassName::Model).expect("not a service");
    world.set_name(model, vehicle.name).expect("just made");
    let file = |name: &str| Value::String(format!("{folder}/{name}"));
    let line_map = |name: &str| Value::String(format!("{folder}/{TEXTURES_FOLDER}/{name}"));
    let (body_middle, body_size) = bounds(&vehicle.body);
    let body = make(
        world,
        ClassName::MeshPart,
        "Body",
        model,
        vec![
            ("MeshId", file(BODY_FILE)),
            ("Size", Value::Vector3(v3(units_of(body_size)))),
            ("Position", Value::Vector3(place(body_middle))),
            ("Anchored", Value::Bool(false)),
        ],
    );
    make(
        world,
        ClassName::SurfaceAppearance,
        "Paint",
        body,
        vec![
            ("MaterialName", Value::String(Look::Paint.name().to_owned())),
            ("Color", Value::Color3(PAINT)),
            ("ClearCoat", Value::Number(1.0)),
            (
                "ClearCoatRoughness",
                Value::Number(super::PAINT_COAT_ROUGHNESS),
            ),
            ("ColorMap", line_map(COLOR_FILE)),
            ("NormalMap", line_map(NORMAL_FILE)),
        ],
    );
    // A livery band, where the body has one: its own colour to set.
    if vehicle
        .body
        .bodies
        .iter()
        .any(|(look, _)| *look == Look::Livery)
    {
        make(
            world,
            ClassName::SurfaceAppearance,
            "Livery",
            body,
            vec![
                (
                    "MaterialName",
                    Value::String(Look::Livery.name().to_owned()),
                ),
                ("Color", Value::Color3(LIVERY)),
                ("ClearCoat", Value::Number(1.0)),
                (
                    "ClearCoatRoughness",
                    Value::Number(super::PAINT_COAT_ROUGHNESS),
                ),
                ("ColorMap", line_map(COLOR_FILE)),
                ("NormalMap", line_map(NORMAL_FILE)),
            ],
        );
    }
    // The headlamps' beams, kept on the body as it moves (an offset on
    // it, not on its top), casting no shadows so a street of cars costs
    // little to light.
    for light in &vehicle.lights {
        let (class, mut properties) =
            crate::road_props::light_properties(light, |p| units_of(p - body_middle), |d| d);
        properties.extend([
            ("SitsOnPart", Value::Bool(false)),
            ("Shadows", Value::Bool(false)),
            ("ConeSoftness", Value::Number(0.8)),
        ]);
        make(world, class, "Headlight", body, properties);
    }
    // The signs: flat parts welded on, for a script to show a route on.
    for sign in &vehicle.signs {
        let part = make(
            world,
            ClassName::MeshPart,
            sign.name,
            model,
            vec![
                ("MeshId", file(&sign_file(sign.name))),
                (
                    "Size",
                    Value::Vector3(v3(units_of(DVec3::new(sign.size.0, sign.size.1, 0.01)))),
                ),
                ("Position", Value::Vector3(place(sign.at))),
                (
                    "Orientation",
                    Value::Vector3(Vector3::new(0.0, sign.yaw as f32, 0.0)),
                ),
                ("Anchored", Value::Bool(false)),
                ("CanCollide", Value::Bool(false)),
            ],
        );
        weld(world, body, part, &format!("{}Weld", sign.name));
    }
    // The doorways' stops: invisible, welded on, colliding while their
    // doors are shut (the vehicle's script turns them off as they open).
    for doorway in &vehicle.doorways {
        let part = make(
            world,
            ClassName::Part,
            doorway.name,
            model,
            vec![
                (
                    "Size",
                    Value::Vector3(v3(units_of(doorway.high - doorway.low))),
                ),
                (
                    "Position",
                    Value::Vector3(place((doorway.low + doorway.high) / 2.0)),
                ),
                ("Anchored", Value::Bool(false)),
                ("CanCollide", Value::Bool(true)),
                ("Massless", Value::Bool(true)),
                ("Transparency", Value::Number(1.0)),
                ("CastShadow", Value::Bool(false)),
            ],
        );
        weld(world, body, part, &format!("{}Weld", doorway.name));
    }
    // The door leaves: anchored and unwelded, as the wheels are, each
    // swung by its Mechanism round a Pivot on the body (the Pivot's X axis
    // is the upright hinge line), so it follows the body as it moves.
    for leaf in &vehicle.doors {
        let (middle, size) = bounds(&leaf.mesh);
        let part = make(
            world,
            ClassName::MeshPart,
            leaf.name,
            model,
            vec![
                ("MeshId", file(&format!("{}.glb", leaf.name))),
                ("Size", Value::Vector3(v3(units_of(size)))),
                ("Position", Value::Vector3(place(middle))),
                ("Anchored", Value::Bool(true)),
                ("CanCollide", Value::Bool(false)),
            ],
        );
        let pivot = make(
            world,
            ClassName::Attachment,
            &format!("{}Hinge", leaf.name),
            body,
            vec![
                (
                    "Position",
                    Value::Vector3(v3(units_of(leaf.hinge - body_middle))),
                ),
                ("Orientation", Value::Vector3(Vector3::new(0.0, 0.0, 90.0))),
            ],
        );
        make(
            world,
            ClassName::Mechanism,
            "Mechanism",
            part,
            vec![
                ("Pivot", Value::Instance(Some(pivot))),
                ("OpenAmount", Value::Number(leaf.swing)),
                ("OpenTime", Value::Number(leaf.open_time)),
                ("Interactive", Value::Bool(false)),
            ],
        );
    }
    for script in &vehicle.scripts {
        make(
            world,
            ClassName::Script,
            script.name,
            model,
            vec![(
                "SourceFile",
                Value::String(format!("{folder}/{}", script_file(script.name))),
            )],
        );
    }
    for (name, value) in &vehicle.attributes {
        world
            .set_attribute(model, name, Some(value.clone()))
            .expect("a plain attribute");
    }
    // The steering wheel: unwelded and anchored, as a wheel's part is, so
    // the driver's seat turns it as the car steers (its file's Z is the
    // column, tipped back here to where it's held).
    let (upright, tip) = upright_steering_wheel(vehicle);
    let (upright_middle, steering_size) = bounds(&upright);
    let steering_middle = DQuat::from_rotation_x(tip.to_radians()) * upright_middle;
    let steering = make(
        world,
        ClassName::MeshPart,
        "SteeringWheel",
        model,
        vec![
            ("MeshId", file(STEERING_FILE)),
            ("Size", Value::Vector3(v3(units_of(steering_size)))),
            ("Position", Value::Vector3(place(steering_middle))),
            (
                "Orientation",
                Value::Vector3(Vector3::new(tip as f32, 0.0, 0.0)),
            ),
            ("Anchored", Value::Bool(true)),
            ("CanCollide", Value::Bool(false)),
        ],
    );

    // The wheels: springs most of a radius long, stiff enough that the
    // car's weight squashes them a third, so it sits as it was modelled
    // (as Make Drivable sets them).
    let gravity = world
        .get(world.workspace())
        .and_then(|w| w.property("Gravity"))
        .and_then(Value::as_number)
        .unwrap_or(GRAVITY);
    let radius = m(vehicle.wheel_radius);
    let count = vehicle.wheels.len() as f64;
    let rest = radius * 0.9;
    let squash = rest / 3.0;
    let stiffness = gravity / (count * squash);
    let damping = 2.0 * (stiffness / count).sqrt() * 0.6;
    let (_, wheel_size) = bounds(&wheel_centred(vehicle));
    let body_at = units_of(body_middle);
    for spot in &vehicle.wheels {
        let turn = if spot.left { 180.0 } else { 0.0 };
        let part = make(
            world,
            ClassName::MeshPart,
            &format!("{}Wheel", spot.name),
            model,
            vec![
                ("MeshId", file(WHEEL_FILE)),
                ("Size", Value::Vector3(v3(units_of(wheel_size)))),
                ("Position", Value::Vector3(place(spot.at))),
                ("Orientation", Value::Vector3(Vector3::new(0.0, turn, 0.0))),
                ("Anchored", Value::Bool(true)),
                ("CanCollide", Value::Bool(false)),
            ],
        );
        let on_body = units_of(spot.at) - body_at - DVec3::Y * squash;
        make(
            world,
            ClassName::VehicleWheel,
            spot.name,
            body,
            vec![
                ("Position", Value::Vector3(v3(on_body))),
                ("Radius", Value::Number(radius)),
                ("SuspensionRestLength", Value::Number(rest)),
                ("SuspensionStiffness", Value::Number(stiffness)),
                ("SuspensionDamping", Value::Number(damping)),
                ("Steers", Value::Bool(spot.steers)),
                ("Driven", Value::Bool(spot.driven)),
                ("Brakes", Value::Bool(true)),
                ("WheelPart", Value::Instance(Some(part))),
                (
                    "WheelPartOrientation",
                    Value::Vector3(Vector3::new(0.0, turn, 0.0)),
                ),
            ],
        );
    }

    // The seats: each an invisible cushion whose top is where its
    // sitter's hips go, got into with a prompt, out on its own side.
    let seat_size = DVec3::new(0.5, 0.1, 0.5);
    let reach = m(bounds(&vehicle.body).1.x / 2.0) + 6.0;
    for spot in &vehicle.seats {
        let class = if spot.driver {
            ClassName::VehicleSeat
        } else {
            ClassName::Seat
        };
        let middle = spot.at - DVec3::Y * (seat_size.y / 2.0);
        let mut properties = vec![
            ("Size", Value::Vector3(v3(units_of(seat_size)))),
            ("Position", Value::Vector3(place(middle))),
            (
                "Orientation",
                Value::Vector3(Vector3::new(0.0, spot.facing as f32, 0.0)),
            ),
            ("Anchored", Value::Bool(false)),
            ("CanCollide", Value::Bool(false)),
            ("Transparency", Value::Number(1.0)),
            ("Disabled", Value::Bool(true)),
        ];
        if spot.driver {
            properties.push(("VehiclePreset", Value::String(vehicle.preset.to_owned())));
            // After the preset, which writes its own.
            for &(name, value) in &vehicle.drive {
                properties.push((name, Value::Number(value)));
            }
            properties.push(("SteeringWheel", Value::Instance(Some(steering))));
        }
        let seat = make(world, class, &spot.name, model, properties);
        weld(world, body, seat, "SeatWeld");
        make(
            world,
            ClassName::ProximityPrompt,
            if spot.driver {
                "DrivePrompt"
            } else {
                "SitPrompt"
            },
            seat,
            vec![
                (
                    "ActionText",
                    Value::String(if spot.driver { "Drive" } else { "Sit" }.to_owned()),
                ),
                ("ObjectText", Value::String(vehicle.name.to_owned())),
                ("RequiresLineOfSight", Value::Bool(false)),
                (
                    "MaxActivationDistance",
                    // A seat inside (a bus's) is sat on from beside it.
                    Value::Number(if spot.stand_at.is_some() { 5.0 } else { reach }),
                ),
            ],
        );
        // Out beside its door, on the ground: the driver where the
        // vehicle says, the rest the same way on their own side.
        let side = if spot.at.x < -0.05 {
            -1.0
        } else if spot.at.x > 0.05 {
            1.0
        } else {
            -1.0
        };
        let out = DVec3::new(side * vehicle.exit.x.abs(), vehicle.exit.y, spot.at.z) - middle;
        let out = match spot.stand_at {
            Some(stand) => stand - middle,
            None if spot.driver => vehicle.exit - middle,
            None => out,
        };
        // In the seat's own frame, which turns with its facing.
        let out = DQuat::from_rotation_y(-spot.facing.to_radians()) * out;
        make(
            world,
            ClassName::Attachment,
            "Exit",
            seat,
            vec![(
                "Position",
                Value::Vector3(v3(units_of(out) + DVec3::Y * 0.1)),
            )],
        );
    }
    model
}
