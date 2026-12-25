//! A StreetFixture: one [`KIT`](super::KIT) piece standing on its own,
//! its model filling its `Size` box, and the lines strung from its points
//! to the points of the same name on its `LinesTo` (another StreetFixture).
//! Either pole moving changes what the one with the lines hashes as its
//! inputs ([`inputs`]), so its lines are strung again to follow.

use std::hash::{Hash, Hasher};

use axcenity_assets::Assets;
use axcenity_core::{ClassName, Instance, InstanceId, Value, Vector3, World};
use glam::{DVec3, Vec3};

use super::wires::{self, Wire};
use super::{Fixture, Part, Place, make};
use crate::{NEXT_MODEL, add_instance, add_result, rotation_from_orientation, vector3};

/// A StreetFixture's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Standing {
    /// The kit piece's name.
    pub piece: String,
    /// The middle of its box, how it's turned (degrees, as `Orientation`)
    /// and the box's size.
    pub position: Vec3,
    pub orientation: Vec3,
    pub size: Vec3,
    pub lines_to: Option<InstanceId>,
    pub collides: bool,
}

impl Standing {
    /// A StreetFixture's settings, or `None` for anything else.
    pub fn of(instance: &Instance) -> Option<Standing> {
        if instance.class() != ClassName::StreetFixture {
            return None;
        }
        let vector = |name| {
            instance
                .property(name)
                .and_then(Value::as_vector3)
                .map(|v| Vec3::new(v.x, v.y, v.z))
                .unwrap_or(Vec3::ZERO)
        };
        Some(Standing {
            piece: instance
                .property("Piece")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_owned(),
            position: vector("Position"),
            orientation: vector("Orientation"),
            size: vector("Size"),
            lines_to: match instance.property("LinesTo") {
                Some(Value::Instance(to)) => *to,
                _ => None,
            },
            collides: instance.property("CanCollide") != Some(&Value::Bool(false)),
        })
    }

    /// How a point in the piece's own space (`box_center` and `box_size`
    /// being its model's box there) is carried into the world: the box
    /// stretched to `size`, turned and moved to `position`.
    pub fn place(&self, box_center: DVec3, box_size: DVec3) -> Place {
        let rotation = rotation_from_orientation(self.orientation).as_dquat();
        let scale = |axis: usize| {
            let real = box_size[axis];
            if real > 1e-6 && self.size[axis] > 0.0 {
                f64::from(self.size[axis]) / real
            } else {
                1.0
            }
        };
        let x = rotation * DVec3::X * scale(0);
        let y = rotation * DVec3::Y * scale(1);
        let z = rotation * DVec3::Z * scale(2);
        let origin =
            self.position.as_dvec3() - (x * box_center.x + y * box_center.y + z * box_center.z);
        Place { origin, x, y, z }
    }
}

/// What a StreetFixture is made from: its own settings, and its `LinesTo`
/// pole's (where it stands, its piece, and whether it's still there).
pub(crate) fn inputs(world: &World, id: InstanceId, hasher: &mut impl Hasher) {
    let Some(standing) = world.get(id).and_then(Standing::of) else {
        return;
    };
    format!("{standing:?}").hash(hasher);
    if let Some(to) = standing.lines_to {
        format!("{:?}", world.get(to).and_then(Standing::of)).hash(hasher);
    }
}

/// The piece `standing` names, made, with its model's box in its own
/// space. `None` for a name the kit doesn't have.
fn made(standing: &Standing) -> Option<(Fixture, axcenity_assets::Model)> {
    let fixture = make(&standing.piece)?;
    let model = fixture.model()?;
    Some((fixture, model))
}

fn dvec(v: [f32; 3]) -> DVec3 {
    DVec3::new(f64::from(v[0]), f64::from(v[1]), f64::from(v[2]))
}

/// The lines from `from`'s points to `to`'s points of the same names, in
/// the world.
pub fn lines_between(from: &Standing, to: &Standing) -> Vec<Part> {
    let (Some((from_piece, from_model)), Some((to_piece, to_model))) = (made(from), made(to))
    else {
        return Vec::new();
    };
    let from_place = from.place(dvec(from_model.center), dvec(from_model.size));
    let to_place = to.place(dvec(to_model.center), dvec(to_model.size));
    let mut parts = Vec::new();
    for (name, at) in &from_piece.points {
        let Some(wire) = Wire::of_point(name) else {
            continue;
        };
        let Some((_, there)) = to_piece.points.iter().find(|(other, _)| other == name) else {
            continue;
        };
        wires::string(
            wire,
            from_place.point(*at),
            to_place.point(*there),
            &mut parts,
        );
    }
    parts
}

/// Makes what the StreetFixture `id` makes: its piece as a MeshPart
/// filling its box, and a MeshPart of its lines when its `LinesTo` is
/// another StreetFixture. Returns the results, the models it put in
/// `assets`, and what went wrong.
pub(crate) fn make_fixture(
    world: &mut World,
    assets: &Assets,
    id: InstanceId,
) -> (Vec<InstanceId>, Vec<String>, Option<String>) {
    let mut results = Vec::new();
    let mut models = Vec::new();
    let Some(standing) = world.get(id).and_then(Standing::of) else {
        return (results, models, None);
    };
    let Some((fixture, model)) = made(&standing) else {
        let name = world
            .get(id)
            .map(|i| i.name().to_owned())
            .unwrap_or_default();
        return (
            results,
            models,
            Some(format!(
                "`{name}`: the street kit has no piece named `{}`.",
                standing.piece
            )),
        );
    };
    let model_id = next_model_id();
    let place = standing.place(dvec(model.center), dvec(model.size));
    assets.insert(&model_id, model);
    results.extend(add_result(
        world,
        id,
        &standing.piece,
        vec![
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(model_id.clone())),
            ("Position", Value::Vector3(vector3(standing.position))),
            ("Orientation", Value::Vector3(vector3(standing.orientation))),
            ("Size", Value::Vector3(vector3(standing.size))),
            ("CanCollide", Value::Bool(standing.collides)),
        ],
    ));
    models.push(model_id);
    // The lights it shines, carried into the world with it.
    for light in &fixture.lights {
        let toward = place.direction(light.toward).normalize_or(DVec3::NEG_Y);
        let vector = |v: DVec3| Value::Vector3(Vector3::new(v.x as f32, v.y as f32, v.z as f32));
        results.extend(add_instance(
            world,
            id,
            ClassName::SpotLight,
            "Light",
            vec![
                ("Position", vector(place.point(light.at))),
                ("Direction", vector(toward)),
                ("Angle", Value::Number(light.angle)),
                ("Range", Value::Number(light.range)),
                ("Brightness", Value::Number(2.0)),
                ("Lumens", Value::Number(light.lumens)),
                ("Color", Value::Color3(light.color)),
            ],
        ));
    }
    let to = standing
        .lines_to
        .filter(|&to| to != id)
        .and_then(|to| world.get(to))
        .and_then(Standing::of);
    if let Some(to) = to
        && let Some(lines) = (Fixture {
            parts: lines_between(&standing, &to),
            points: Vec::new(),
            lights: Vec::new(),
        })
        .model()
    {
        let (center, size) = (lines.center, lines.size);
        let model_id = next_model_id();
        assets.insert(&model_id, lines);
        results.extend(add_result(
            world,
            id,
            "Lines",
            vec![
                ("Anchored", Value::Bool(true)),
                ("MeshId", Value::String(model_id.clone())),
                (
                    "Position",
                    Value::Vector3(Vector3::new(center[0], center[1], center[2])),
                ),
                (
                    "Size",
                    Value::Vector3(Vector3::new(size[0], size[1], size[2])),
                ),
                // Lines are too thin to stand on or bump into.
                ("CanCollide", Value::Bool(false)),
            ],
        ));
        models.push(model_id);
    }
    (results, models, None)
}

fn next_model_id() -> String {
    format!(
        ":runtime/street{}.glb",
        NEXT_MODEL.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    )
}
