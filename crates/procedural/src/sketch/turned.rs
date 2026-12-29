//! A Sketch's Revolve (its shapes turned round one of its axes) and Loft
//! (a solid from its shape to another sketch's), through
//! `mesh_edit::profile`'s `revolve_outline` and `loft`.

use std::collections::hash_map::DefaultHasher;

use axcenity_assets::{Assets, Model};
use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_mesh_edit::profile;
use glam::{DVec2, DVec3, Quat, Vec3};

use super::sweep::{body_model, body_part, look_settings};
use super::{Outcome, feed, feed_sketch, frame, item, number, sketch_of, to_world};

/// `sketch`'s outermost shapes (those inside no other) that `feature` is
/// made from (all of them for none), biggest first.
fn outer_shapes(world: &World, sketch: InstanceId, feature: Option<InstanceId>) -> Vec<Vec<DVec2>> {
    let outlines: Vec<Vec<DVec2>> = match feature {
        Some(feature) => super::feature_outlines(world, sketch, feature),
        None => super::outlines(world, sketch),
    }
    .into_iter()
    .map(|(_, o)| o)
    .filter(|o| o.len() >= 3)
    .collect();
    let mut outer: Vec<Vec<DVec2>> = outlines
        .iter()
        .enumerate()
        .filter(|(i, o)| {
            !outlines
                .iter()
                .enumerate()
                .any(|(j, other)| j != *i && profile::contains(other, o[0]))
        })
        .map(|(_, o)| o.clone())
        .collect();
    outer.sort_by(|a, b| profile::signed_area(b).total_cmp(&profile::signed_area(a)));
    outer
}

/// The Sketch a Loft `instance` goes to, if it's set and is one.
fn target_of(world: &World, instance: &axcenity_core::Instance) -> Option<InstanceId> {
    match instance.property("To") {
        Some(Value::Instance(Some(id))) => world
            .get(*id)
            .filter(|s| s.class() == ClassName::Sketch)
            .map(|_| *id),
        _ => None,
    }
}

/// Feeds what a Revolve or Loft is made from into `hasher`: its own
/// properties and its Sketch (and a Loft's other Sketch) with every shape.
pub(crate) fn turned_inputs(world: &World, id: InstanceId, hasher: &mut DefaultHasher) {
    let Some(instance) = world.get(id) else {
        return;
    };
    feed(instance, hasher);
    if let Some(sketch) = sketch_of(world, id) {
        feed_sketch(world, sketch, hasher);
    }
    if instance.class() == ClassName::Loft
        && let Some(to) = target_of(world, instance)
    {
        feed_sketch(world, to, hasher);
    }
}

/// The solid a Revolve makes, in its sketch's frame, or why it can't.
pub fn revolve_model(world: &World, revolve: InstanceId) -> Result<Model, String> {
    let instance = world.get(revolve).ok_or("it's gone")?;
    let sketch = sketch_of(world, revolve).ok_or("it isn't in a Sketch")?;
    let shapes = outer_shapes(world, sketch, Some(revolve));
    if shapes.is_empty() {
        return Err("it has no closed shape to revolve".to_owned());
    }
    let axis = if item(instance, "Axis") == "X" {
        DVec2::X
    } else {
        DVec2::Y
    };
    let angle = number(instance, "Angle", 360.0);
    let tile = number(instance, "TileSize", 8.0);
    let mut body = profile::Body::default();
    for shape in shapes {
        let part = profile::revolve_outline(&shape, DVec2::ZERO, axis, angle, tile)?;
        let base = body.positions.len() as u32;
        body.positions.extend(part.positions);
        body.normals.extend(part.normals);
        body.uvs.extend(part.uvs);
        body.indices
            .extend(part.indices.into_iter().map(|i| i + base));
        body.pieces.extend(part.pieces);
    }
    body_model(instance, body.patterned(&super::places_of(instance)))
}

/// The solid a Loft makes, in the world's frame, or why it can't.
pub fn loft_model(world: &World, loft: InstanceId) -> Result<Model, String> {
    let instance = world.get(loft).ok_or("it's gone")?;
    let sketch = sketch_of(world, loft).ok_or("it isn't in a Sketch")?;
    let to = target_of(world, instance).ok_or("it has no Sketch to go to")?;
    if to == sketch {
        return Err("it goes to its own sketch".to_owned());
    }
    let section = |of: InstanceId| -> Option<Vec<DVec3>> {
        let shape = outer_shapes(world, of, None).into_iter().next()?;
        Some(
            shape
                .into_iter()
                .map(|p| to_world(world, of, p, 0.0).as_dvec3())
                .collect(),
        )
    };
    let from = section(sketch).ok_or("it has no closed shape to loft")?;
    let target = section(to).ok_or("its other sketch has no closed shape")?;
    let body = profile::loft(&[from, target], number(instance, "TileSize", 8.0))?;
    let (origin, turn) = super::frame(world, sketch);
    let body = body.patterned_in(
        &super::places_of(instance),
        origin.as_dvec3(),
        turn.as_dquat(),
    );
    body_model(instance, body)
}

/// A Revolve's or Loft's solid: a MeshPart named Body.
pub(crate) fn make_turned(world: &mut World, assets: &Assets, id: InstanceId) -> Outcome {
    let Some(instance) = world.get(id).filter(|i| super::is_on(i)) else {
        return (Vec::new(), Vec::new(), None);
    };
    let (name, class) = (instance.name().to_owned(), instance.class());
    let look = look_settings(instance);
    let made = if class == ClassName::Revolve {
        let place = sketch_of(world, id).map(|s| frame(world, s));
        revolve_model(world, id).map(|m| (m, place.unwrap_or((Vec3::ZERO, Quat::IDENTITY))))
    } else {
        loft_model(world, id).map(|m| (m, (Vec3::ZERO, Quat::IDENTITY)))
    };
    match made {
        Ok((model, (origin, turn))) => body_part(world, assets, id, model, origin, turn, look),
        // Not set up yet: nothing to warn about.
        Err(why) if why.contains("no closed shape") || why.contains("no Sketch to go to") => {
            (Vec::new(), Vec::new(), None)
        }
        Err(why) => (
            Vec::new(),
            Vec::new(),
            Some(format!(
                "The {} `{name}` can't be made: {why}.",
                class.as_str()
            )),
        ),
    }
}
