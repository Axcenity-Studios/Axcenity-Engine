//! A StreetFixture: one [`KIT`](super::KIT) piece standing on its own,
//! its model filling its `Size` box, and the lines strung from its points
//! to the points of the same name on its `LinesTo` (another StreetFixture).
//! Either pole moving changes what the one with the lines hashes as its
//! inputs ([`inputs`]), so its lines are strung again to follow.
//!
//! A pole is guyed as a road's drawn poles are (`wires::lay`): at the end
//! of a line (one pole strung to or from it) and where its line turns more
//! than `GUY_TURN`, the guy pulling against the lines, its anchor on the
//! ground out from the foot. The poles strung on from each one
//! ([`strung_to`]) count as much as the one it strings to, so moving
//! either neighbour guys it again.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use axcenity_assets::Assets;
use axcenity_core::{ClassName, Color3, Instance, InstanceId, Material, Value, Vector3, World};
use glam::{DVec2, DVec3, Vec3};

use super::poles::{self, GUY_POINT};
use super::wires::{self, GUY_LEAD, GUY_TURN, Wire};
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
    /// The colour its lights shine and its lamps glow, or `None` for the
    /// piece's own (`LightColor` black).
    pub light_color: Option<Color3>,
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
            light_color: instance
                .property("LightColor")
                .and_then(Value::as_color3)
                .filter(|c| c.r > 0.0 || c.g > 0.0 || c.b > 0.0),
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

/// The StreetFixtures whose lines run to each one (`LinesTo`): the
/// poles strung on from it, in tree order.
pub(crate) type StrungTo = HashMap<InstanceId, Vec<InstanceId>>;

/// Which StreetFixtures string their lines to each one, in `world`.
pub(crate) fn strung_to(world: &World) -> StrungTo {
    let mut strung = StrungTo::new();
    for id in world.all_below(world.root(), |class| class == ClassName::StreetFixture) {
        let to = world
            .get(id)
            .and_then(Standing::of)
            .and_then(|standing| standing.lines_to)
            .filter(|&to| to != id);
        if let Some(to) = to {
            strung.entry(to).or_default().push(id);
        }
    }
    strung
}

/// What a StreetFixture is made from: its own settings, and its `LinesTo`
/// pole's and those of the poles strung on from it (`strung`): where each
/// stands, its piece, and whether it's still there.
pub(crate) fn inputs(world: &World, id: InstanceId, strung: &StrungTo, hasher: &mut impl Hasher) {
    let Some(standing) = world.get(id).and_then(Standing::of) else {
        return;
    };
    format!("{standing:?}").hash(hasher);
    if let Some(to) = standing.lines_to {
        format!("{:?}", world.get(to).and_then(Standing::of)).hash(hasher);
    }
    for from in strung.get(&id).into_iter().flatten() {
        format!("{:?}", world.get(*from).and_then(Standing::of)).hash(hasher);
    }
}

/// Where `standing`'s foot is: the origin of its piece's own space.
fn foot_of(standing: &Standing) -> Option<DVec3> {
    let (_, model) = made(standing)?;
    Some(
        standing
            .place(dvec(model.center), dvec(model.size))
            .point(DVec3::ZERO),
    )
}

/// The guy wire of the pole `id` (placed at `place`, its guy fixed at
/// `guy` in its own space), as world parts: none unless the lines strung
/// to and from it (`neighbours`, their poles' feet) pull it to one side,
/// at the end of a line or where it turns. Its anchor stands on the
/// ground `ground` reads, or level with the foot.
fn guy(
    place: &Place,
    guy: DVec3,
    neighbours: &[DVec3],
    ground: impl Fn(DVec2) -> Option<f64>,
) -> Vec<Part> {
    let foot = place.point(DVec3::ZERO);
    let pull: DVec3 = neighbours
        .iter()
        .map(|&n| (n - foot).with_y(0.0).normalize_or_zero())
        .sum();
    // Two lines turning GUY_TURN pull this hard; a line's end pulls 1.
    let least = 2.0 * (GUY_TURN.to_radians() / 2.0).sin();
    let mut parts = Vec::new();
    if neighbours.is_empty() || pull.length() <= least {
        return parts;
    }
    let attach = place.point(guy);
    let away = -pull.normalize();
    let at = foot + away * (attach.y - foot.y) * GUY_LEAD;
    let y = ground(DVec2::new(at.x, at.z)).unwrap_or(foot.y);
    poles::guy_parts(attach, DVec3::new(at.x, y, at.z), &mut parts);
    parts
}

/// The piece `standing` names, made, with its model's box in its own
/// space (all its parts', so the box is the same whatever they're drawn
/// in). `None` for a name the kit doesn't have.
fn made(standing: &Standing) -> Option<(Fixture, axcenity_assets::Model)> {
    let mut fixture = make(&standing.piece)?;
    let model = fixture.model()?;
    if let Some(color) = standing.light_color {
        for light in &mut fixture.lights {
            light.color = color;
        }
        // Its lamps glow in the colour they shine.
        for part in &mut fixture.parts {
            if part.material == Material::Neon {
                part.color = color;
            }
        }
    }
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
/// filling its box, a MeshPart of its lines when its `LinesTo` is
/// another StreetFixture, and one of its guy wire when the poles strung
/// to and from it (`strung`) pull it to one side. Returns the results, the models it put in
/// `assets`, and what went wrong.
pub(crate) fn make_fixture(
    world: &mut World,
    assets: &Assets,
    id: InstanceId,
    strung: &StrungTo,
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
    let place = standing.place(dvec(model.center), dvec(model.size));
    let whole_size = model.size;
    // Parts drawn in a project material (galvanized steel's maps) are
    // MeshParts of their own with it, carried into the world; the rest are
    // one model filling its box.
    let (variants, plain): (Vec<Part>, Vec<Part>) = fixture
        .parts
        .iter()
        .cloned()
        .partition(|part| !part.variant.is_empty());
    let whole = plain.len() == fixture.parts.len();
    let own = if whole {
        Some(model)
    } else {
        Fixture {
            parts: plain,
            points: Vec::new(),
            lights: Vec::new(),
        }
        .model()
    };
    if let Some(own) = own {
        let model_id = next_model_id();
        let (center, size) = if whole {
            (standing.position, standing.size)
        } else {
            // Its own box inside the whole one: where its middle is
            // carried, stretched as the whole box is.
            let middle = place.point(dvec(own.center));
            let scale = |axis: usize| {
                let real = whole_size[axis];
                if real > 1e-6 && standing.size[axis] > 0.0 {
                    standing.size[axis] / real
                } else {
                    1.0
                }
            };
            (
                middle.as_vec3(),
                Vec3::new(
                    own.size[0] * scale(0),
                    own.size[1] * scale(1),
                    own.size[2] * scale(2),
                ),
            )
        };
        assets.insert(&model_id, own);
        results.extend(add_result(
            world,
            id,
            &standing.piece,
            vec![
                ("Anchored", Value::Bool(true)),
                ("MeshId", Value::String(model_id.clone())),
                ("Position", Value::Vector3(vector3(center))),
                ("Orientation", Value::Vector3(vector3(standing.orientation))),
                ("Size", Value::Vector3(vector3(size))),
                ("CanCollide", Value::Bool(standing.collides)),
            ],
        ));
        models.push(model_id);
    }
    for part in variants {
        let variant = part.variant.clone();
        let (name, collides) = (part.name, part.collides && standing.collides);
        let (material, color) = (part.material, part.color);
        let carried = Part {
            body: place.body(&part.body),
            ..part
        };
        let Some(drawn) = (Fixture {
            parts: vec![carried],
            points: Vec::new(),
            lights: Vec::new(),
        })
        .model() else {
            continue;
        };
        let (center, size) = (drawn.center, drawn.size);
        let model_id = next_model_id();
        assets.insert(&model_id, drawn);
        results.extend(add_result(
            world,
            id,
            name,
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
                ("Material", Value::Material(material)),
                ("Color", Value::Color3(color)),
                ("CanCollide", Value::Bool(collides)),
                ("MaterialVariant", Value::String(variant)),
            ],
        ));
        models.push(model_id);
    }
    // The lights it shines, carried into the world with it.
    for light in &fixture.lights {
        let (class, properties) =
            crate::road_props::light_properties(light, |p| place.point(p), |d| place.direction(d));
        results.extend(add_instance(world, id, class, "Light", properties));
    }
    let to = standing
        .lines_to
        .filter(|&to| to != id)
        .and_then(|to| world.get(to))
        .and_then(Standing::of);
    let lines = to
        .as_ref()
        .map(|to| lines_between(&standing, to))
        .unwrap_or_default();
    // Its guy, against the pull of the lines strung to and from it.
    let mut guys = Vec::new();
    if let Some((_, at)) = fixture.points.iter().find(|(name, _)| name == GUY_POINT) {
        let neighbours: Vec<DVec3> = to
            .iter()
            .cloned()
            .chain(
                strung
                    .get(&id)
                    .into_iter()
                    .flatten()
                    .filter_map(|&from| world.get(from).and_then(Standing::of)),
            )
            .filter_map(|pole| foot_of(&pole))
            .collect();
        let ground = crate::road_props::ground_reader(world);
        guys = guy(&place, *at, &neighbours, ground);
    }
    for (name, parts) in [("Lines", lines), ("Guy", guys)] {
        let Some(model) = (Fixture {
            parts,
            points: Vec::new(),
            lights: Vec::new(),
        })
        .model() else {
            continue;
        };
        let (center, size) = (model.center, model.size);
        let model_id = next_model_id();
        assets.insert(&model_id, model);
        results.extend(add_result(
            world,
            id,
            name,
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
                // Lines and guys are too thin to stand on or bump into.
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
