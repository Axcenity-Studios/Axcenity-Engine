//! Foundations (`floor_plan/foundation.rs`): a stem wall under the
//! outside walls onto a wider footing, mitred round the corners, on the
//! ground floor only.

use axcenity_core::{ClassName, Value, World};

use glam::Vec3;

use crate::floor_plan::{self, Layout, Plan};
use crate::floor_plan_tests::{floor_plan, make, parts, square, volume, wall};

#[test]
fn a_foundation_runs_down_under_the_outside_walls_onto_a_wider_footing() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    // An inside wall: no foundation of its own.
    let inside = wall(&mut world, plan, (10.0, 0.0), (10.0, 20.0));
    make(&mut world);
    let named = |world: &World, ids: &[_], name: &str| -> Vec<_> {
        parts(world, ids)
            .into_iter()
            .filter(|(n, ..)| n == name)
            .collect()
    };
    assert!(
        named(&world, &walls, "Foundation").is_empty(),
        "off by default"
    );
    world
        .set_property(plan, "Foundation", Value::Bool(true))
        .unwrap();
    make(&mut world);
    for &id in &walls {
        assert!(!named(&world, &[id], "Foundation").is_empty());
        assert!(!named(&world, &[id], "Footing").is_empty());
    }
    assert!(named(&world, &[inside], "Foundation").is_empty());
    // The stem: the walls' ring (21 x 21 outside, 19 x 19 inside) from
    // the footing's top (-4) up to the floors' underside (-1); the
    // footing 0.6 wider each side (22.2 and 17.8), from -5 to -4. Mitred,
    // so nothing is doubled at the corners.
    let stem = named(&world, &walls, "Foundation");
    let footing = named(&world, &walls, "Footing");
    assert!(
        (volume(&stem) - 80.0 * 3.0).abs() < 0.5,
        "{}",
        volume(&stem)
    );
    assert!(
        (volume(&footing) - 176.0).abs() < 0.5,
        "{}",
        volume(&footing)
    );
    // Its pieces' corners, turned as they're turned (slabs are wedge
    // pairs laid on their sides).
    let read = Plan::of(&world, plan).unwrap();
    let layout = Layout::of(&read);
    let (low, high) = (0..walls.len())
        .flat_map(|i| floor_plan::wall_blocks(&read, &layout, i))
        .filter(|b| b.name == "Foundation" || b.name == "Footing")
        .flat_map(|b| {
            (0..8).map(move |k| {
                let corner = Vec3::new(
                    if k & 1 == 0 { -0.5 } else { 0.5 },
                    if k & 2 == 0 { -0.5 } else { 0.5 },
                    if k & 4 == 0 { -0.5 } else { 0.5 },
                ) * b.size;
                (b.center + b.rotation * corner).y
            })
        })
        .fold((f32::MAX, f32::MIN), |(low, high), y| {
            (low.min(y), high.max(y))
        });
    assert!(
        (low + 5.0).abs() < 1e-3 && (high + 1.0).abs() < 1e-3,
        "{low} {high}"
    );

    // A level above stands on the walls below: no foundation.
    let level = world.create(ClassName::FloorPlan).unwrap();
    world
        .set_property(level, "Foundation", Value::Bool(true))
        .unwrap();
    world.set_parent(level, Some(plan)).unwrap();
    let upper = square(&mut world, level);
    make(&mut world);
    assert!(named(&world, &upper, "Foundation").is_empty());
}
