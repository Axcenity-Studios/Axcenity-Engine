//! Skylights (`floor_plan/skylights.rs`): a hole in a gable or hip
//! roof's slope, with a curb round it and glass over it in the slope's
//! plane.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, World};

use crate::floor_plan_tests::{floor_plan, make, parts, wall};

fn house(world: &mut World) -> (InstanceId, InstanceId) {
    let plan = floor_plan(world);
    for (a, b) in [
        ((0.0, 0.0), (30.0, 0.0)),
        ((30.0, 0.0), (30.0, 20.0)),
        ((30.0, 20.0), (0.0, 20.0)),
        ((0.0, 20.0), (0.0, 0.0)),
    ] {
        wall(world, plan, a, b);
    }
    let roof = world.create(ClassName::PlanRoof).unwrap();
    world
        .set_property(
            roof,
            "Shape",
            Value::EnumItem(EnumItem {
                enum_name: "PlanRoofShape".to_owned(),
                item: "Gable".to_owned(),
            }),
        )
        .unwrap();
    world.set_parent(roof, Some(plan)).unwrap();
    (plan, roof)
}

fn skylight(world: &mut World, plan: InstanceId, at: (f32, f32)) -> InstanceId {
    let id = world.create(ClassName::PlanSkylight).unwrap();
    world
        .set_property(id, "Point", Value::Vector2(Vector2::new(at.0, at.1)))
        .unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

fn roof_volume(world: &World, roof: InstanceId) -> f32 {
    // Its slabs as they're made (some mitred where slopes meet, models).
    let plan = world.get(roof).unwrap().parent().unwrap();
    let read = crate::floor_plan::Plan::of(world, plan).unwrap();
    let layout = crate::floor_plan::Layout::of(&read);
    let made = read.roofs.iter().find(|r| r.id == roof).unwrap();
    crate::floor_plan::roof_blocks(&read, &layout.roof_outlines(&read, made), made)
        .iter()
        .filter(|b| b.name == "Roof")
        .map(crate::floor_plan::roof_slabs::volume)
        .sum()
}

#[test]
fn a_skylight_cuts_its_hole_in_the_slope_and_sits_in_it_with_a_curb_and_glass() {
    let mut world = World::new();
    let (plan, roof) = house(&mut world);
    make(&mut world);
    let whole = roof_volume(&world, roof);
    let thickness = match world.get(roof).unwrap().property("Thickness") {
        Some(Value::Number(t)) => *t as f32,
        other => panic!("{other:?}"),
    };
    // Over the front slope (the long wall at Y 0; the short ends are
    // gables).
    let light = skylight(&mut world, plan, (10.0, 5.0));
    make(&mut world);
    // The hole: 3 along the eave by 4 up the slope, out of the slope's
    // whole thickness.
    let cut = whole - roof_volume(&world, roof);
    assert!((cut / thickness - 12.0).abs() < 0.2, "{cut} {thickness}");
    let made = parts(&world, &[light]);
    let names: Vec<&str> = made.iter().map(|(n, ..)| n.as_str()).collect();
    let count = |name: &str| names.iter().filter(|n| **n == name).count();
    assert_eq!(names.len(), 13, "{names:?}");
    assert_eq!(
        (
            count("SkylightCurb"),
            count("SkylightFlashing"),
            count("Glass")
        ),
        (4, 8, 1),
        "{names:?}"
    );
    // A flashing collar round the curb: on each side a sheet lying on
    // the slope (its top 0.015 over it, its underside just under it, so
    // no gap shows) and one turned up 0.15 against the curb.
    let pitch = 30f32.to_radians();
    let surface_at = |z: f32| 10.0 + (z + 0.5) * pitch.tan() + thickness / pitch.cos();
    let flashing: Vec<_> = made
        .iter()
        .filter(|(n, ..)| n == "SkylightFlashing")
        .collect();
    let (lying, standing): (Vec<_>, Vec<_>) = flashing
        .into_iter()
        .partition(|(_, _, size, _)| (size.y - 0.02).abs() < 1e-4);
    assert_eq!((lying.len(), standing.len()), (4, 4));
    for (_, at, size, _) in &lying {
        // Measured square to the slope at its middle.
        let off = (at.y - surface_at(at.z)) * pitch.cos();
        assert!((off - 0.005).abs() < 2e-3, "{at} {size} {off}");
    }
    for (_, at, size, _) in &standing {
        assert!((size.y - 0.15).abs() < 1e-4, "{size}");
        let off = (at.y - surface_at(at.z)) * pitch.cos();
        assert!((off - 0.07).abs() < 2e-3, "{at} {off}");
    }
    // Widest at the head, up the slope: the lying sheet furthest up.
    let head = lying.iter().max_by(|a, b| a.1.z.total_cmp(&b.1.z)).unwrap();
    assert!((head.2.z - 0.5).abs() < 1e-3, "{:?}", head.2);
    // The glass is over its point, above the roof there.
    let (_, glass, size, _) = made.iter().find(|(n, ..)| n == "Glass").unwrap();
    assert!(
        (glass.x - 10.0).abs() < 0.3 && (glass.z - 5.0).abs() < 0.4,
        "{glass}"
    );
    assert!(
        (size.x - 3.0).abs() < 1e-3 && (size.z - 4.0).abs() < 1e-3,
        "{size}"
    );
    let pitch = 30f32.to_radians();
    // The slope's surface over Y 5 (5.5 in from the walls' outer faces).
    let surface = 10.0 + 5.5 * pitch.tan() + thickness / pitch.cos();
    assert!(
        glass.y > surface + 0.2 && glass.y < surface + 0.5,
        "{} {surface}",
        glass.y
    );

    // Moved over a gable end or off the roof, there's none, and the roof
    // is whole.
    for at in [(-5.0, 10.0), (60.0, 60.0)] {
        world
            .set_property(light, "Point", Value::Vector2(Vector2::new(at.0, at.1)))
            .unwrap();
        make(&mut world);
        assert!(parts(&world, &[light]).is_empty(), "{at:?}");
        assert!((roof_volume(&world, roof) - whole).abs() < 1e-2);
    }
}
