//! A lamp model lights up when it's placed: a model with a material named
//! `Bulb` (the architecture kit's way of making a lamp, `docs/editor/
//! assets.md`) gets a warm PointLight in the middle of its bulb as it's
//! dropped from the Assets panel or placed from the Place panel's
//! Furniture, so a table lamp on a nightstand glows without a trip to the
//! Lighting menu. A prefab carries its own lights and gets none.

use axcenity_assets::Model;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_render::glam::Vec3;

/// The material a lamp's bulb is drawn with.
const BULB: &str = "Bulb";

/// A household bulb: about 60 W's worth, 2700 K, reaching across a room.
const LUMENS: f64 = 800.0;
const KELVIN: f64 = 2700.0;
const RANGE: f64 = 14.0;

/// The middle of `model`'s `Bulb` triangles, from the middle of a MeshPart
/// showing it at its own size, in units; `None` without a bulb.
pub(super) fn bulb_middle(model: &Model) -> Option<Vec3> {
    let (low, high) = model
        .primitives
        .iter()
        .filter(|primitive| primitive.material.name.eq_ignore_ascii_case(BULB))
        .flat_map(|primitive| primitive.positions.iter())
        .map(|&p| Vec3::from(p))
        .fold(None, |found: Option<(Vec3, Vec3)>, p| {
            Some(found.map_or((p, p), |(low, high)| (low.min(p), high.max(p))))
        })?;
    // Its triangles are fitted into the 1 × 1 × 1 cube a part's Size
    // stretches.
    Some((low + high) / 2.0 * Vec3::from(model.size))
}

/// Puts a lamp's light in `part` (a MeshPart showing `model`) at its
/// bulb's middle, when it has a bulb. Returns the light.
pub(super) fn light_its_bulb(
    world: &mut World,
    part: InstanceId,
    model: &Model,
) -> Option<InstanceId> {
    let at = bulb_middle(model)?;
    let light = world.create(ClassName::PointLight).ok()?;
    let _ = world.set_name(light, "Light");
    for (property, value) in [
        ("SitsOnPart", Value::Bool(false)),
        ("Position", Value::Vector3(Vector3::new(at.x, at.y, at.z))),
        ("Lumens", Value::Number(LUMENS)),
        ("Temperature", Value::Number(KELVIN)),
        ("Range", Value::Number(RANGE)),
        ("Shadows", Value::Bool(true)),
    ] {
        let _ = world.set_property(light, property, value);
    }
    world.set_parent(light, Some(part)).ok()?;
    Some(light)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use axcenity_assets::{ModelMaterial, Primitive};

    /// A box from `low` to `high` drawn with the material `name`.
    pub(in crate::app) fn block(low: Vec3, high: Vec3, name: &str) -> Primitive {
        let corners: Vec<[f32; 3]> = (0..8)
            .map(|i| {
                let pick = |bit: u32, a: f32, b: f32| if i & bit == 0 { a } else { b };
                [
                    pick(1, low.x, high.x),
                    pick(2, low.y, high.y),
                    pick(4, low.z, high.z),
                ]
            })
            .collect();
        let indices = vec![
            0, 2, 1, 1, 2, 3, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4, 2, 6, 3, 3, 6, 7, 0, 4, 2, 2, 4,
            6, 1, 3, 5, 3, 7, 5,
        ];
        let material = ModelMaterial {
            name: name.to_owned(),
            ..ModelMaterial::default()
        };
        Primitive::new(
            corners,
            vec![[0.0, 1.0, 0.0]; 8],
            Vec::new(),
            indices,
            material,
        )
    }

    #[test]
    fn a_lamp_model_gets_a_warm_light_in_the_middle_of_its_bulb() {
        // A base 1 wide and 3 tall, a bulb at its top, 2.5 up.
        let lamp = Model::from_primitives(vec![
            block(
                Vec3::new(-0.5, 0.0, -0.5),
                Vec3::new(0.5, 2.0, 0.5),
                "Brass",
            ),
            block(Vec3::new(-0.2, 2.3, -0.2), Vec3::new(0.2, 2.7, 0.2), "Bulb"),
            block(
                Vec3::new(-0.5, 2.0, -0.5),
                Vec3::new(0.5, 3.0, 0.5),
                "Shade",
            ),
        ])
        .unwrap();
        // The part's middle is the model's: 1.5 up.
        let middle = bulb_middle(&lamp).unwrap();
        assert!(
            (middle - Vec3::new(0.0, 1.0, 0.0)).length() < 1e-3,
            "{middle}"
        );

        let mut world = World::new();
        let part = world.create(ClassName::MeshPart).unwrap();
        let light = light_its_bulb(&mut world, part, &lamp).unwrap();
        let light = world.get(light).unwrap();
        assert_eq!(light.parent(), Some(part));
        assert_eq!(light.class(), ClassName::PointLight);
        assert_eq!(
            light.property("SitsOnPart").and_then(Value::as_bool),
            Some(false),
            "shines from its bulb, not from on top of the lamp"
        );
        assert_eq!(
            light.property("Temperature").and_then(Value::as_number),
            Some(KELVIN)
        );

        let plain = Model::from_primitives(vec![block(Vec3::ZERO, Vec3::ONE, "Wood")]).unwrap();
        assert!(light_its_bulb(&mut world, part, &plain).is_none());
    }
}
