//! A Sketch's Sweep: the sketch's shapes carried along a Spline into one
//! solid (`mesh_edit::profile::sweep`), a handrail, moulding or gutter.
//!
//! The shapes are drawn across the path on the sketch's plane: the
//! plane's X is the path's right and its Y (a profile's `Vector2` Y) is
//! up, the origin on the path, wherever the sketch itself stands. So a
//! sketch beside the building shows the profile flat, and editing it
//! remakes every Sweep in it. Each outermost shape is swept; shapes
//! inside others (holes) are left out for now.

use std::collections::hash_map::DefaultHasher;

use axcenity_assets::{Assets, Model, Primitive};
use axcenity_core::spline::{ControlPoint, bezier_controls};
use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_mesh_edit::profile::{self, Joins, Sweep};
use glam::{DVec2, DVec3, Quat, Vec3};

use super::{
    NEXT_MODEL, Ordering, Outcome, add_result, feed, feed_sketch, item, look_of, number, sketch_of,
    vector3,
};

/// The Spline the Sweep `instance` follows, if it's set and is one.
fn path_of(world: &World, instance: &axcenity_core::Instance) -> Option<InstanceId> {
    match instance.property("Path") {
        Some(Value::Instance(Some(id))) => world
            .get(*id)
            .filter(|s| s.class() == ClassName::Spline)
            .map(|_| *id),
        _ => None,
    }
}

/// The points the Sweep `sweep`'s Spline runs through, flattened, and
/// whether it's Closed; `None` with no Spline (or one with no stretch).
pub fn sweep_path(world: &World, sweep: InstanceId) -> Option<(Vec<DVec3>, bool)> {
    let spline = world.get(path_of(world, world.get(sweep)?)?)?;
    let closed = spline.property("Closed") == Some(&Value::Bool(true));
    let points: Vec<ControlPoint> = spline
        .children()
        .iter()
        .filter_map(|&child| ControlPoint::of(world, child))
        .collect();
    let stretches: Vec<[DVec3; 4]> = bezier_controls(&points, closed)
        .into_iter()
        .map(|c| c.map(|v| DVec3::new(v.x.into(), v.y.into(), v.z.into())))
        .collect();
    (!stretches.is_empty()).then(|| (profile::flatten(&stretches), closed))
}

/// The way up a sweep along `path` takes: the world's Y, but for a closed
/// path flat in a plane that stands up (round a wall's face, Sweep
/// Around), which has stretches straight up the Y: then that plane's
/// normal, the way that puts the profile's X (the path's right) out of
/// the loop, as Y does for a loop round a top face.
pub fn path_up(path: &[DVec3], closed: bool) -> DVec3 {
    let n = path.len();
    if !closed || n < 3 {
        return DVec3::Y;
    }
    // Newell's normal of the loop.
    let normal = (0..n)
        .map(|i| {
            let (a, b) = (path[i], path[(i + 1) % n]);
            DVec3::new(
                (a.y - b.y) * (a.z + b.z),
                (a.z - b.z) * (a.x + b.x),
                (a.x - b.x) * (a.y + b.y),
            )
        })
        .sum::<DVec3>();
    let Some(normal) = normal.try_normalize() else {
        return DVec3::Y;
    };
    let middle = path.iter().copied().sum::<DVec3>() / n as f64;
    let size = path.iter().map(|p| p.distance(middle)).fold(0.0, f64::max);
    let flat = path
        .iter()
        .all(|p| (*p - middle).dot(normal).abs() <= 1e-3 * size.max(1.0));
    if normal.y.abs() >= 0.5 || !flat {
        return DVec3::Y;
    }
    let out: f64 = (0..n)
        .map(|i| {
            let (a, b) = (path[i], path[(i + 1) % n]);
            (b - a).cross(normal).dot((a + b) / 2.0 - middle)
        })
        .sum();
    if out < 0.0 { -normal } else { normal }
}

/// Feeds what a Sweep is made from into `hasher`: its own properties, its
/// Sketch with every shape, and its Spline with every point.
pub(crate) fn sweep_inputs(world: &World, sweep: InstanceId, hasher: &mut DefaultHasher) {
    let Some(instance) = world.get(sweep) else {
        return;
    };
    feed(instance, hasher);
    if let Some(sketch) = sketch_of(world, sweep) {
        feed_sketch(world, sketch, hasher);
    }
    if let Some(spline) = path_of(world, instance).and_then(|id| world.get(id)) {
        feed(spline, hasher);
        for &point in spline.children() {
            if let Some(point) = world.get(point) {
                feed(point, hasher);
            }
        }
    }
}

/// The solid the Sweep `sweep` makes, as a model in the world's frame
/// (not yet fitted), or why it can't.
pub fn sweep_model(world: &World, sweep: InstanceId) -> Result<Model, String> {
    let instance = world.get(sweep).ok_or("it's gone")?;
    let sketch = sketch_of(world, sweep).ok_or("it isn't in a Sketch")?;
    let (path, closed) = sweep_path(world, sweep).ok_or("it has no Spline to follow")?;
    let outlines: Vec<Vec<DVec2>> = super::feature_outlines(world, sketch, sweep)
        .into_iter()
        .map(|(_, o)| o)
        .filter(|o| o.len() >= 3)
        .collect();
    // The outermost shapes: those inside no other.
    let outer: Vec<&Vec<DVec2>> = outlines
        .iter()
        .enumerate()
        .filter(|(i, o)| {
            !outlines
                .iter()
                .enumerate()
                .any(|(j, other)| j != *i && profile::contains(other, o[0]))
        })
        .map(|(_, o)| o)
        .collect();
    if outer.is_empty() {
        return Err("it has no closed shape to sweep".to_owned());
    }
    let how = Sweep {
        closed,
        joins: if item(instance, "Joins") == "Round" {
            Joins::Round {
                radius: number(instance, "JoinRadius", 1.0),
            }
        } else {
            Joins::Mitre
        },
        up: path_up(&path, closed),
        flip: instance.property("Flip") == Some(&Value::Bool(true)),
        tile: number(instance, "TileSize", 8.0),
        ends: None,
    };
    let mut body = profile::Body::default();
    for shape in outer {
        let part = profile::sweep(shape, &path, &how)?;
        let base = body.positions.len() as u32;
        body.positions.extend(part.positions);
        body.normals.extend(part.normals);
        body.uvs.extend(part.uvs);
        body.indices
            .extend(part.indices.into_iter().map(|i| i + base));
        body.pieces.extend(part.pieces);
    }
    let (origin, turn) = super::frame(world, sketch);
    let body = body.patterned_in(
        &super::places_of(instance),
        origin.as_dvec3(),
        turn.as_dquat(),
    );
    body_model(instance, body)
}

/// A Sweep's solid: a MeshPart named Body along its Spline.
pub(crate) fn make_sweep(world: &mut World, assets: &Assets, sweep: InstanceId) -> Outcome {
    let Some(instance) = world.get(sweep).filter(|i| super::is_on(i)) else {
        return (Vec::new(), Vec::new(), None);
    };
    let name = instance.name().to_owned();
    let look = look_settings(instance);
    let model = match sweep_model(world, sweep) {
        Ok(model) => model,
        // Not set up yet (no Spline picked, no shape drawn): nothing to
        // warn about.
        Err(why) if why.contains("no closed shape") || why.contains("no Spline") => {
            return (Vec::new(), Vec::new(), None);
        }
        Err(why) => {
            return (
                Vec::new(),
                Vec::new(),
                Some(format!("The Sweep `{name}` can't be made: {why}.")),
            );
        }
    };
    body_part(
        world,
        assets,
        sweep,
        model,
        Vec3::ZERO,
        Quat::IDENTITY,
        look,
    )
}

/// A sketch solid's `model` as a MeshPart named Body in `generator`, in
/// the frame at `origin` turned by `turn` (the world's for a Sweep or a
/// Loft, its sketch's for a Revolve), with the generator's `look`
/// settings.
pub(crate) fn body_part(
    world: &mut World,
    assets: &Assets,
    generator: InstanceId,
    model: Model,
    origin: Vec3,
    turn: Quat,
    look: Vec<(&str, Value)>,
) -> Outcome {
    let center = origin + turn * Vec3::from(model.center);
    let size = Vec3::from(model.size);
    let model_id = format!(
        ":runtime/sketch{}.glb",
        NEXT_MODEL.fetch_add(1, Ordering::Relaxed)
    );
    assets.insert(&model_id, model);
    let mut properties = vec![
        ("Anchored", Value::Bool(true)),
        ("MeshId", Value::String(model_id.clone())),
        ("Position", Value::Vector3(vector3(center))),
        (
            "Orientation",
            Value::Vector3(super::orientation_from_rotation(turn)),
        ),
        ("Size", Value::Vector3(vector3(size))),
    ];
    properties.extend(look);
    let results = add_result(world, generator, "Body", properties)
        .into_iter()
        .collect();
    (results, vec![model_id], None)
}

/// The look settings a sketch solid's Body copies from its generator.
pub(crate) fn look_settings(instance: &axcenity_core::Instance) -> Vec<(&'static str, Value)> {
    ["MaterialVariant", "CanCollide", "CastShadow"]
        .into_iter()
        .filter_map(|key| Some((key, instance.property(key)?.clone())))
        .collect()
}

/// `body` as a model drawn with `instance`'s Material and Color.
pub(crate) fn body_model(
    instance: &axcenity_core::Instance,
    body: profile::Body,
) -> Result<Model, String> {
    let primitive = Primitive::new(
        body.positions,
        body.normals,
        body.uvs,
        body.indices,
        look_of(instance),
    );
    Model::from_primitives_with_copies(vec![primitive], body.pieces)
        .map_err(|err| format!("its solid can't be made: {err:?}"))
}
