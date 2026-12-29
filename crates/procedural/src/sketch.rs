//! Sketches (sketch modeling): what a Sketch's Extrude makes.
//!
//! A Sketch is a flat plane at its `Position`, turned by its
//! `Orientation`; its SketchProfiles are closed shapes on the plane's X
//! and Z (a profile's `Vector2` Y is the plane's Z). An Extrude in it
//! pushes every shape up the plane's Y into one solid, holes and all
//! (`mesh_edit::profile`), and that solid is its child: a MeshPart named
//! Body drawing a made-up model, `:runtime/sketch<N>.glb`, made again
//! whenever the sketch or the Extrude changes and never saved, like every
//! generator's results (`core::spline::is_generator`). A Sweep carries
//! the same shapes along a Spline instead (`sweep`).

use std::collections::hash_map::DefaultHasher;
use std::hash::Hash;

use axcenity_assets::{AlphaMode, Assets, Model, ModelMaterial, Primitive};
use axcenity_core::spline::TangentMode;
use axcenity_core::{ClassName, Color3, InstanceId, Material, Value, Vector2, World};
use axcenity_mesh_edit::Mesh;
use axcenity_mesh_edit::profile::{
    self, Edge, Extrusion, HoleKind, MOST_COPIES, Open, PathPoint, Pattern, Place, Shape, Shell,
};
use glam::{DVec2, Vec3};

use super::*;

pub mod constraints;
pub mod formulas;
mod sweep;
mod turned;
pub use axcenity_mesh_edit::profile::Moulding;
pub(crate) use sweep::{make_sweep, sweep_inputs};
pub use sweep::{path_up, sweep_model, sweep_path};
pub use turned::{loft_model, revolve_model};
pub(crate) use turned::{make_turned, turned_inputs};

/// The Sketch `extrude` is in, if it's in one.
pub fn sketch_of(world: &World, extrude: InstanceId) -> Option<InstanceId> {
    let parent = world.get(extrude)?.parent()?;
    (world.get(parent)?.class() == ClassName::Sketch).then_some(parent)
}

/// The Sketch's plane in the world: where its origin is and how it's
/// turned (its local Y is up off the plane).
pub fn frame(world: &World, sketch: InstanceId) -> (Vec3, Quat) {
    let Some(instance) = world.get(sketch) else {
        return (Vec3::ZERO, Quat::IDENTITY);
    };
    let at = |name| {
        instance
            .property(name)
            .and_then(Value::as_vector3)
            .map_or(Vec3::ZERO, v3)
    };
    (at("Position"), rotation_from_orientation(at("Orientation")))
}

/// Where `point` on the sketch's plane is in the world, `up` units off it.
pub fn to_world(world: &World, sketch: InstanceId, point: DVec2, up: f64) -> Vec3 {
    let (origin, turn) = frame(world, sketch);
    origin + turn * Vec3::new(point.x as f32, up as f32, point.y as f32)
}

/// Where `position` in the world is on the sketch's plane, and how far
/// off it.
pub fn to_plane(world: &World, sketch: InstanceId, position: Vec3) -> (DVec2, f64) {
    let (origin, turn) = frame(world, sketch);
    let local = turn.inverse() * (position - origin);
    (DVec2::new(local.x.into(), local.z.into()), local.y.into())
}

fn number(instance: &axcenity_core::Instance, name: &str, default: f64) -> f64 {
    instance
        .property(name)
        .and_then(Value::as_number)
        .filter(|n| n.is_finite())
        .unwrap_or(default)
}

fn vector2(instance: &axcenity_core::Instance, name: &str) -> DVec2 {
    match instance.property(name) {
        Some(Value::Vector2(v)) if v.x.is_finite() && v.y.is_finite() => {
            DVec2::new(v.x.into(), v.y.into())
        }
        _ => DVec2::ZERO,
    }
}

fn item<'a>(instance: &'a axcenity_core::Instance, name: &str) -> &'a str {
    match instance.property(name) {
        Some(Value::EnumItem(item)) => item.item.as_str(),
        _ => "",
    }
}

/// The shape of the SketchProfile `profile`, or `None` if it isn't one.
pub fn shape_of(world: &World, profile: InstanceId) -> Option<Shape> {
    let instance = world.get(profile)?;
    if instance.class() != ClassName::SketchProfile {
        return None;
    }
    let center = vector2(instance, "Center");
    let size = vector2(instance, "Size");
    let rotation = number(instance, "Rotation", 0.0);
    let radius = number(instance, "Radius", 1.0);
    Some(match item(instance, "Shape") {
        "Circle" => Shape::Circle { center, radius },
        "Polygon" => Shape::Polygon {
            center,
            radius,
            sides: number(instance, "Sides", 6.0).round().clamp(3.0, 256.0) as u32,
            rotation,
        },
        "Slot" => Shape::Slot {
            center,
            length: size.x,
            width: size.y,
            rotation,
        },
        "Path" => Shape::Path(
            instance
                .children()
                .iter()
                .filter_map(|&id| point_of(world, id))
                .collect(),
        ),
        _ => Shape::Rectangle {
            center,
            size,
            corner_radius: number(instance, "CornerRadius", 0.0),
            rotation,
        },
    })
}

/// The SketchPoint `id` as a path point.
pub fn point_of(world: &World, id: InstanceId) -> Option<PathPoint> {
    let point = world.get(id)?;
    if point.class() != ClassName::SketchPoint {
        return None;
    }
    Some(PathPoint {
        position: vector2(point, "Position"),
        mode: TangentMode::from_name(item(point, "TangentMode")).unwrap_or(TangentMode::Linear),
        in_tangent: vector2(point, "InTangent"),
        out_tangent: vector2(point, "OutTangent"),
        radius: number(point, "CornerRadius", 0.0),
    })
}

/// Every SketchProfile in `sketch`, in order, with its shape.
pub fn profiles(world: &World, sketch: InstanceId) -> Vec<(InstanceId, Shape)> {
    world
        .get(sketch)
        .map(|s| s.children().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|id| Some((id, shape_of(world, id)?)))
        .collect()
}

/// The outline of each of `sketch`'s profiles on its plane, in order
/// (empty for one with no area), for drawing and picking.
pub fn outlines(world: &World, sketch: InstanceId) -> Vec<(InstanceId, Vec<DVec2>)> {
    profiles(world, sketch)
        .into_iter()
        .map(|(id, shape)| (id, profile::outline(&shape)))
        .collect()
}

/// The names a sketch feature's `Shapes` setting lists (one a line),
/// empty when it uses every shape.
pub fn chosen_names(instance: &axcenity_core::Instance) -> Vec<String> {
    instance
        .property("Shapes")
        .and_then(Value::as_str)
        .unwrap_or("")
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The outline of each of `sketch`'s shapes the feature `feature` is made
/// from: the ones its `Shapes` names, with every shape inside one of them
/// (their holes), or every shape when it names none of the sketch's.
pub fn feature_outlines(
    world: &World,
    sketch: InstanceId,
    feature: InstanceId,
) -> Vec<(InstanceId, Vec<DVec2>)> {
    let all = outlines(world, sketch);
    let names = world.get(feature).map(chosen_names).unwrap_or_default();
    if names.is_empty() {
        return all;
    }
    let named = |id: InstanceId| {
        world
            .get(id)
            .is_some_and(|p| names.iter().any(|name| name == p.name()))
    };
    let chosen: Vec<&Vec<DVec2>> = all
        .iter()
        .filter(|(id, o)| named(*id) && o.len() >= 3)
        .map(|(_, o)| o)
        .collect();
    if chosen.is_empty() {
        return all;
    }
    all.iter()
        .filter(|(id, o)| {
            named(*id)
                || o.first()
                    .is_some_and(|&p| chosen.iter().any(|c| profile::contains(c, p)))
        })
        .cloned()
        .collect()
}

/// Feeds what an Extrude makes its solid from into `hasher`: its own
/// properties, its Sketch's, every profile and point in the sketch, and
/// (for a NewBody one) every cut in the world that could cut it: each
/// Cut Extrude with its sketch, and each SketchHole with its sketch.
pub(crate) fn inputs(world: &World, extrude: InstanceId, hasher: &mut DefaultHasher) {
    let Some(instance) = world.get(extrude) else {
        return;
    };
    feed(instance, hasher);
    if let Some(sketch) = sketch_of(world, extrude) {
        feed_sketch(world, sketch, hasher);
    }
    if is_cut(instance) {
        return;
    }
    for tool in world.all_of(ClassName::Extrude) {
        let Some(other) = world.get(tool).filter(|i| is_cut(i)) else {
            continue;
        };
        tool.hash(hasher);
        feed(other, hasher);
        if let Some(sketch) = sketch_of(world, tool) {
            feed_sketch(world, sketch, hasher);
        }
    }
    for hole in world.all_of(ClassName::SketchHole) {
        let Some(instance) = world.get(hole) else {
            continue;
        };
        hole.hash(hasher);
        feed(instance, hasher);
        if let Some(sketch) = sketch_of(world, hole).and_then(|id| world.get(id)) {
            feed(sketch, hasher);
        }
    }
}

fn feed(instance: &axcenity_core::Instance, hasher: &mut DefaultHasher) {
    instance.class().hash(hasher);
    for (name, value) in instance.properties() {
        name.hash(hasher);
        format!("{value:?}").hash(hasher);
    }
}

/// Feeds a Sketch, its profiles and their points into `hasher`.
fn feed_sketch(world: &World, sketch: InstanceId, hasher: &mut DefaultHasher) {
    let Some(sketch) = world.get(sketch) else {
        return;
    };
    feed(sketch, hasher);
    for &child in sketch.children() {
        let Some(profile) = world
            .get(child)
            .filter(|c| c.class() == ClassName::SketchProfile)
        else {
            continue;
        };
        feed(profile, hasher);
        for &point in profile.children() {
            if let Some(point) = world.get(point) {
                feed(point, hasher);
            }
        }
    }
}

/// Feeds what `sketch` cuts with into `hasher`: the sketch, its shapes,
/// and each of its Cut Extrudes and SketchHoles.
pub(crate) fn feed_cuts(world: &World, sketch: InstanceId, hasher: &mut DefaultHasher) {
    feed_sketch(world, sketch, hasher);
    for &child in world.get(sketch).map_or(&[][..], |s| s.children()) {
        let Some(instance) = world.get(child) else {
            continue;
        };
        let cuts = match instance.class() {
            ClassName::Extrude => is_cut(instance),
            ClassName::SketchHole => true,
            _ => false,
        };
        if cuts {
            child.hash(hasher);
            feed(instance, hasher);
        }
    }
}

/// Whether the Extrude `instance` cuts rather than makes a solid.
pub fn is_cut(instance: &axcenity_core::Instance) -> bool {
    item(instance, "Operation") == "Cut"
}

/// Whether `class` is a sketch feature or hole: what can be turned off.
pub fn is_feature(class: ClassName) -> bool {
    matches!(
        class,
        ClassName::Extrude
            | ClassName::SketchHole
            | ClassName::Sweep
            | ClassName::Revolve
            | ClassName::Loft
    )
}

/// Whether the sketch feature or hole `instance` is on (`Enabled`, tool
/// comparison stage 9): off, it makes and cuts nothing.
pub fn is_on(instance: &axcenity_core::Instance) -> bool {
    !matches!(instance.property("Enabled"), Some(Value::Bool(false)))
}

/// The solid the Extrude `extrude`'s shapes make pushed as it says, in
/// its sketch's frame, before any cut.
fn pushed(world: &World, extrude: InstanceId) -> Result<profile::Body, String> {
    let instance = world.get(extrude).ok_or("it's gone")?;
    let sketch = sketch_of(world, extrude).ok_or("it isn't in a Sketch")?;
    let shapes: Vec<Vec<DVec2>> = feature_outlines(world, sketch, extrude)
        .into_iter()
        .map(|(_, outline)| outline)
        .collect();
    if shapes.iter().all(Vec::is_empty) {
        return Err("its Sketch has no closed shape yet".to_owned());
    }
    let body = profile::extrude(&profile::arrange(shapes), &extrusion_of(instance))?;
    Ok(body.patterned(&places_of(instance)))
}

/// How the sketch feature or hole `instance` sets out copies of itself
/// (its Pattern settings), or `None` when it makes just the one.
pub fn pattern_of(instance: &axcenity_core::Instance) -> Option<Pattern> {
    let count = |name: &str, default: f64| {
        number(instance, name, default)
            .round()
            .clamp(1.0, f64::from(MOST_COPIES)) as u32
    };
    let spacing = vector2(instance, "PatternSpacing");
    match item(instance, "Pattern") {
        "Row" => Some(Pattern::Row {
            count: count("PatternCount", 3.0),
            step: spacing,
        }),
        "Grid" => Some(Pattern::Grid {
            columns: count("PatternCount", 3.0),
            rows: count("PatternRows", 2.0),
            spacing,
        }),
        "Circle" => Some(Pattern::Circle {
            count: count("PatternCount", 3.0),
            center: vector2(instance, "PatternCenter"),
            angle: number(instance, "PatternAngle", 360.0),
        }),
        _ => None,
    }
}

/// Where each of `instance`'s copies goes on its sketch, the original's
/// own place first (the only one without a pattern).
pub fn places_of(instance: &axcenity_core::Instance) -> Vec<Place> {
    pattern_of(instance).map_or_else(|| vec![Place::SAME], |p| p.places())
}

/// Where the copies of the SketchHole `hole` are on its sketch, besides
/// the hole itself, for drawing.
pub fn hole_copies(world: &World, hole: InstanceId) -> Vec<DVec2> {
    let Some(instance) = world.get(hole) else {
        return Vec::new();
    };
    let at = vector2(instance, "Position");
    places_of(instance)
        .iter()
        .skip(1)
        .map(|place| place.apply(at))
        .collect()
}

/// How the SketchHole `instance` is shaped.
pub fn hole_kind(instance: &axcenity_core::Instance) -> HoleKind {
    match item(instance, "HoleType") {
        "Counterbore" => HoleKind::Counterbore {
            diameter: number(instance, "HeadDiameter", 2.0),
            depth: number(instance, "HeadDepth", 0.5),
        },
        "Countersink" => HoleKind::Countersink {
            diameter: number(instance, "HeadDiameter", 2.0),
            angle: number(instance, "CountersinkAngle", 90.0),
        },
        _ => HoleKind::Simple,
    }
}

/// The drill the SketchHole `hole` cuts with, in its sketch's frame:
/// down from the plane at its Position.
pub fn drill(world: &World, hole: InstanceId) -> Option<(profile::Body, DVec2)> {
    let instance = world.get(hole)?;
    let section = profile::hole_section(
        number(instance, "Diameter", 1.0),
        number(instance, "Depth", 2.0),
        hole_kind(instance),
    );
    let body = profile::revolve(&section, 8.0).ok()?;
    Some((body, vector2(instance, "Position")))
}

/// Every cutting tool in the world, as a mesh in the world: each Cut
/// Extrude's pushed shapes and each SketchHole's drill.
pub fn cut_tools(world: &World) -> Vec<Mesh> {
    let mut sketches: Vec<InstanceId> = world
        .all_of(ClassName::Extrude)
        .filter(|&id| world.get(id).is_some_and(is_cut))
        .chain(world.all_of(ClassName::SketchHole))
        .filter(|&id| world.get(id).is_some_and(is_on))
        .filter_map(|id| sketch_of(world, id))
        .collect();
    sketches.sort();
    sketches.dedup();
    sketches
        .into_iter()
        .flat_map(|sketch| tools_of(world, sketch))
        .collect()
}

/// How the Extrude `instance` pushes its sketch's shapes off the plane.
pub fn extrusion_of(instance: &axcenity_core::Instance) -> Extrusion {
    let distance = number(instance, "Distance", 4.0);
    let (bottom, top) = if item(instance, "Direction") == "Symmetric" {
        (-distance.abs() / 2.0, distance.abs() / 2.0)
    } else {
        let start = number(instance, "StartOffset", 0.0);
        (start, start + distance)
    };
    let size = number(instance, "EdgeSize", 0.25);
    let edge = match item(instance, "Edges") {
        "Fillet" => Edge::Fillet(size),
        "Chamfer" => Edge::Chamfer(size),
        _ => Edge::Sharp,
    };
    let on = item(instance, "EdgesOn");
    let thickness = number(instance, "ShellThickness", 0.0);
    Extrusion {
        bottom,
        top,
        taper: number(instance, "Taper", 0.0),
        tile: number(instance, "TileSize", 8.0),
        bottom_edge: if on == "Top" { Edge::Sharp } else { edge },
        top_edge: if on == "Bottom" { Edge::Sharp } else { edge },
        shell: (thickness > 0.0).then(|| Shell {
            thickness,
            open: match item(instance, "ShellOpen") {
                "Bottom" => Open::Bottom,
                "Both" => Open::Both,
                _ => Open::Top,
            },
        }),
    }
}

/// The solid the Extrude `extrude` makes, as a model in its sketch's
/// frame (not yet fitted), or why it can't.
pub fn extrude_model(world: &World, extrude: InstanceId) -> Result<Model, String> {
    let instance = world.get(extrude).ok_or("it's gone")?;
    let sketch = sketch_of(world, extrude).ok_or("it isn't in a Sketch")?;
    let mut body = pushed(world, extrude)?;
    if !is_cut(instance) {
        let (origin, turn) = frame(world, sketch);
        let tile = number(instance, "TileSize", 8.0);
        if let Some(cut) = profile::cut(&body, origin, turn, &cut_tools(world), tile)? {
            body = cut;
        }
    }
    let look = look_of(instance);
    let primitive = Primitive::new(body.positions, body.normals, body.uvs, body.indices, look);
    Model::from_primitives_with_copies(vec![primitive], body.pieces)
        .map_err(|err| format!("its solid can't be made: {err:?}"))
}

/// The material a sketch solid (an Extrude's or a Sweep's) is drawn
/// with, from its Material and Color: the built-in look by its name.
pub(crate) fn look_of(instance: &axcenity_core::Instance) -> ModelMaterial {
    let material = instance
        .property("Material")
        .and_then(Value::as_material)
        .unwrap_or(Material::SmoothPlastic);
    let color = instance
        .property("Color")
        .and_then(Value::as_color3)
        .unwrap_or(Color3::new(0.64, 0.66, 0.7));
    material_look(material, color)
}

/// The built-in look of `material` in the part colour `color` (sRGB), as
/// a model's material.
pub(crate) fn material_look(material: Material, color: Color3) -> ModelMaterial {
    let preset = material.preset();
    // A part's Color is sRGB; a model's colours are linear light (the
    // scene turns them back), so the solid matches a Part of its Color.
    let [r, g, b] = [color.r, color.g, color.b].map(axcenity_assets::srgb_to_linear);
    ModelMaterial {
        name: material.model_material_name(),
        base_color: [r, g, b, preset.opacity],
        metalness: preset.metalness as f32,
        roughness: preset.roughness as f32,
        emissive: if preset.glows { [r, g, b] } else { [0.0; 3] },
        alpha_mode: if preset.opacity < 1.0 {
            AlphaMode::Blend
        } else {
            AlphaMode::Opaque
        },
        ..ModelMaterial::default()
    }
}

/// An Extrude's solid: a MeshPart named Body where the sketch is.
pub(crate) fn make_extrude(world: &mut World, assets: &Assets, extrude: InstanceId) -> Outcome {
    let Some(instance) = world.get(extrude) else {
        return (Vec::new(), Vec::new(), None);
    };
    let name = instance.name().to_owned();
    let Some(sketch) = sketch_of(world, extrude) else {
        return (Vec::new(), Vec::new(), None);
    };
    let look: Vec<(&str, Value)> = ["MaterialVariant", "CanCollide", "CastShadow"]
        .into_iter()
        .filter_map(|key| Some((key, instance.property(key)?.clone())))
        .collect();
    // A Cut makes nothing of its own: it cuts the solids it reaches. One
    // that's off makes nothing at all.
    if is_cut(instance) || !is_on(instance) {
        return (Vec::new(), Vec::new(), None);
    }
    let model = match extrude_model(world, extrude) {
        Ok(model) => model,
        // No shape yet isn't a problem worth a warning: it's being drawn.
        Err(why) if why.contains("no closed shape") => return (Vec::new(), Vec::new(), None),
        Err(why) => {
            return (
                Vec::new(),
                Vec::new(),
                Some(format!("The Extrude `{name}` can't be made: {why}.")),
            );
        }
    };
    let (origin, turn) = frame(world, sketch);
    let center = origin + turn * Vec3::from(model.center);
    let size = Vec3::from(model.size);
    let model_id = format!(
        ":runtime/sketch{}.glb",
        NEXT_MODEL.fetch_add(1, Ordering::Relaxed)
    );
    let uncut = !model.collision.is_empty();
    assets.insert(&model_id, model);
    let mut properties = vec![
        ("Anchored", Value::Bool(true)),
        ("MeshId", Value::String(model_id.clone())),
        ("Position", Value::Vector3(vector3(center))),
        (
            "Orientation",
            Value::Vector3(orientation_from_rotation(turn)),
        ),
        ("Size", Value::Vector3(vector3(size))),
    ];
    properties.extend(look);
    // A cut solid has no convex pieces of its own: it collides as its
    // precise decomposition, holes open.
    if !uncut {
        properties.push((
            "CollisionFidelity",
            Value::EnumItem(axcenity_core::EnumItem {
                enum_name: "CollisionFidelity".to_owned(),
                item: "PreciseConvexDecomposition".to_owned(),
            }),
        ));
    }
    let results = add_result(world, extrude, "Body", properties)
        .into_iter()
        .collect();
    (results, vec![model_id], None)
}

/// A Vector2 of `p`, for setting a profile's or point's place.
pub fn vector2_of(p: DVec2) -> Value {
    Value::Vector2(Vector2::new(p.x as f32, p.y as f32))
}

/// A SketchHole as it's drawn on its sketch: where it is, its radius, and
/// its counterbore's or countersink's radius at the face (its own radius
/// for a plain hole).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoleMark {
    pub id: InstanceId,
    pub position: DVec2,
    pub radius: f64,
    pub head_radius: f64,
}

/// `sketch`'s SketchHoles, in order, for drawing and picking.
pub fn holes(world: &World, sketch: InstanceId) -> Vec<HoleMark> {
    world
        .get(sketch)
        .map(|s| s.children().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|id| {
            let instance = world
                .get(id)
                .filter(|i| i.class() == ClassName::SketchHole)?;
            let radius = number(instance, "Diameter", 1.0) / 2.0;
            let head_radius = match hole_kind(instance) {
                HoleKind::Simple => radius,
                HoleKind::Counterbore { diameter, .. } | HoleKind::Countersink { diameter, .. } => {
                    (diameter / 2.0).max(radius)
                }
            };
            Some(HoleMark {
                id,
                position: vector2(instance, "Position"),
                radius,
                head_radius,
            })
        })
        .collect()
}

/// The cutting tools of `sketch` alone (its Cut Extrudes' shapes and its
/// holes' drills), in the world: what Cut Parts cuts parts with.
pub fn tools_of(world: &World, sketch: InstanceId) -> Vec<Mesh> {
    let children = world
        .get(sketch)
        .map(|s| s.children().to_vec())
        .unwrap_or_default();
    let (origin, turn) = frame(world, sketch);
    let mut tools = Vec::new();
    for id in children {
        let Some(instance) = world.get(id).filter(|i| is_on(i)) else {
            continue;
        };
        match instance.class() {
            ClassName::Extrude if is_cut(instance) => {
                if let Ok(body) = pushed(world, id) {
                    tools.push(profile::body_mesh(&body, origin, turn));
                }
            }
            ClassName::SketchHole => {
                if let Some((body, at)) = drill(world, id) {
                    for place in places_of(instance) {
                        let at = place.apply(at);
                        let center = origin + turn * Vec3::new(at.x as f32, 0.0, at.y as f32);
                        tools.push(profile::body_mesh(&body, center, turn));
                    }
                }
            }
            _ => {}
        }
    }
    tools
}
