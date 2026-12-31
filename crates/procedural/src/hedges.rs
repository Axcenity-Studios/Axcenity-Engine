//! What a Hedge in a Spline makes: the clipped hedge grown along the
//! curve (`hedge::along`), as anchored MeshParts named Hedge1, Hedge2, …
//! about [`hedge::PIECE_SIZE`] long, each with its own model and its
//! simpler copies, its foot on the ground under the curve (`surface`).

use std::sync::atomic::Ordering;

use axcenity_assets::{Assets, Model};
use axcenity_core::{EnumItem, InstanceId, Value, World};
use glam::Vec3;

use crate::hedge::{self, HedgeLook, HedgeRecipe};
use crate::surface::{self, Surfaces};
use crate::{NEXT_MODEL, Outcome, add_result, curve_of, vector3};

/// The Hedge `generator`'s pieces.
pub(crate) fn make_hedge(world: &mut World, assets: &Assets, generator: InstanceId) -> Outcome {
    let Some(instance) = world.get(generator) else {
        return (Vec::new(), Vec::new(), None);
    };
    let number = |key: &str, default: f32| {
        instance
            .property(key)
            .and_then(Value::as_number)
            .map_or(default, |n| n as f32)
    };
    let look = match instance.property("Look") {
        Some(Value::EnumItem(EnumItem { item, .. })) => {
            HedgeLook::from_item(item).unwrap_or(HedgeLook::Privet)
        }
        _ => HedgeLook::Privet,
    };
    let recipe = HedgeRecipe {
        look,
        seed: number("Seed", 1.0).max(0.0) as u32,
        growth: number("Growth", 0.3).clamp(0.0, 1.0),
        round: number("Round", 0.12).clamp(0.0, 1.0),
        ..HedgeRecipe::default()
    };
    let height = number("Height", 5.0).clamp(0.2, 60.0);
    let width = number("Width", 2.5).clamp(0.2, 30.0);
    let flags: Vec<(&str, Value)> = ["CanCollide", "CastShadow"]
        .into_iter()
        .filter_map(|key| Some((key, instance.property(key)?.clone())))
        .collect();
    let Some(curve) = curve_of(world, generator) else {
        return (Vec::new(), Vec::new(), None);
    };
    let surfaces = Surfaces::of(world, assets);
    // From only its own height over the curve (which is drawn on the
    // ground), 4 units at the least for a rise between its points: a
    // tree's branches or a porch roof over a hedge aren't its ground, and
    // the hedge doesn't climb onto them. The surfaces pass through leaves,
    // so a crown lower than that isn't either.
    let reach = height.clamp(4.0, surface::ABOVE);
    let ground = |point: Vec3| surfaces.below_within(point, reach).map(|(hit, _)| hit.y);
    let materials = hedge::textured(look);
    let mut results = Vec::new();
    let mut models = Vec::new();
    for (i, placed) in hedge::along(&curve, &recipe, height, width, &ground)
        .into_iter()
        .enumerate()
    {
        let Ok(model) = Model::from_objects(placed.piece.objects_with(materials, Vec3::ZERO))
        else {
            continue;
        };
        let model_id = format!(
            ":runtime/spline{}.glb",
            NEXT_MODEL.fetch_add(1, Ordering::Relaxed)
        );
        let center = placed.origin + Vec3::from(model.center);
        let size = Vec3::from(model.size);
        assets.insert(&model_id, model);
        let mut properties = vec![
            ("Anchored", Value::Bool(true)),
            ("MeshId", Value::String(model_id.clone())),
            ("Position", Value::Vector3(vector3(center))),
            ("Size", Value::Vector3(vector3(size))),
        ];
        properties.extend(flags.iter().cloned());
        if let Some(id) = add_result(world, generator, &format!("Hedge{}", i + 1), properties) {
            results.push(id);
        }
        models.push(model_id);
    }
    (results, models, None)
}
