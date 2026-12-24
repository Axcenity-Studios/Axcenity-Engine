//! Roof coverings (PlanRoof `Covering`; `floor_plan/roofing.rs`).

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};

use crate::floor_plan::RoofCovering as Covering;
use crate::floor_plan_tests::{floor_plan, make, square};

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

fn roof(world: &mut World, plan: InstanceId, shape: &str, covering: Covering) -> InstanceId {
    let id = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(id, "Shape", item("PlanRoofShape", shape))
        .unwrap();
    world
        .set_property(id, "Covering", item("PlanRoofCovering", covering.name()))
        .unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

/// What the plan made: (name, class) of each part.
fn made(world: &World, plan: InstanceId) -> Vec<(String, ClassName)> {
    world
        .all_below(plan, |_| true)
        .into_iter()
        .filter_map(|id| world.get(id))
        .filter(|part| !matches!(part.class(), ClassName::PlanWall | ClassName::PlanRoof))
        .map(|part| (part.name().to_owned(), part.class()))
        .collect()
}

#[test]
fn every_covering_makes_a_roof_of_a_few_parts() {
    for shape in ["Gable", "Hip"] {
        for covering in Covering::ALL {
            let mut world = World::new();
            let plan = floor_plan(&mut world);
            square(&mut world, plan);
            roof(&mut world, plan, shape, covering);
            make(&mut world);
            let parts = made(&world, plan);
            let pieces = parts.iter().filter(|(name, _)| name == "Covering").count();
            eprintln!(
                "{shape} {covering:?}: {} parts, {pieces} covering",
                parts.len()
            );
            assert!(parts.len() < 400, "{shape} {covering:?}: {}", parts.len());
            let wanted = !matches!(covering, Covering::Plain | Covering::Gravel);
            assert_eq!(pieces, usize::from(wanted), "{shape} {covering:?}");
        }
    }
}

#[test]
fn a_covered_roof_draws_its_covering_tinted_by_its_color_caps_too() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    square(&mut world, plan);
    let id = roof(&mut world, plan, "Hip", Covering::ClayTiles);
    let color = axcenity_core::Color3::new(0.7, 0.3, 0.2);
    world
        .set_property(id, "Color", Value::Color3(color))
        .unwrap();
    make(&mut world);
    let file = Covering::ClayTiles.material_file().unwrap();
    let variant = |part: &axcenity_core::Instance| {
        part.property("MaterialVariant")
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    let parts: Vec<_> = world
        .all_below(id, |_| true)
        .into_iter()
        .filter_map(|id| world.get(id))
        .collect();
    let slabs: Vec<_> = parts.iter().filter(|p| p.name() == "Roof").collect();
    assert!(!slabs.is_empty());
    for slab in &slabs {
        assert_eq!(variant(slab).as_deref(), Some(file.as_str()));
        assert_eq!(slab.property("Color"), Some(&Value::Color3(color)));
    }
    let caps = parts
        .iter()
        .find(|p| p.name() == "Covering")
        .expect("ridge and hip tiles");
    assert_eq!(caps.class(), ClassName::MeshPart);
    assert_eq!(variant(caps).as_deref(), Some(file.as_str()));
    let tint = caps
        .attributes()
        .iter()
        .find(|(name, _)| name.ends_with("_tint"))
        .map(|(_, value)| value.clone());
    assert_eq!(tint, Some(Value::Color3(color)));
    // Its own caps stand in for the plain RidgeCap.
    assert!(parts.iter().all(|p| p.name() != "RidgeCap"));
}

#[test]
fn every_roof_shapes_slabs_are_laid_along_their_slopes_plain_or_covered() {
    use crate::building::Look;
    use crate::floor_plan::{Layout, Plan, RoofShape, roof_blocks};
    for (shape, covering) in RoofShape::ALL
        .into_iter()
        .flat_map(|shape| [(shape, Covering::Plain), (shape, Covering::Slate)])
    {
        let mut world = World::new();
        let plan = floor_plan(&mut world);
        square(&mut world, plan);
        let id = roof(&mut world, plan, shape.name(), covering);
        let read = Plan::of(&world, plan).unwrap();
        let layout = Layout::of(&read);
        let made = read.roofs.iter().find(|r| r.id == id).unwrap();
        let blocks = roof_blocks(&read, &layout.roof_outlines(&read, made), made);
        let slabs: Vec<_> = blocks.iter().filter(|b| b.name == "Roof").collect();
        assert!(!slabs.is_empty(), "{shape:?}");
        // A flat roof's slab is laid as the ground is, by its own box.
        if shape == RoofShape::Flat {
            continue;
        }
        for slab in slabs {
            let Look::Part { place, .. } = &slab.look else {
                panic!("{shape:?}: a slab that isn't a part");
            };
            assert!(
                place.is_some(),
                "{shape:?} {covering:?}: a slab not laid at {}",
                slab.center
            );
        }
    }
}
