//! Dormers (`floor_plan/dormers.rs`): a gabled dormer standing out of a
//! roof's slope, the main roof leaving its footprint out.

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, Vector2, World};
use glam::Vec3;

use crate::floor_plan::{self, Layout, Plan};
use crate::floor_plan_tests::{floor_plan, make, parts, volume, wall};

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

fn roof_volume(world: &World, roof: InstanceId) -> f32 {
    let made: Vec<_> = parts(world, &[roof])
        .into_iter()
        .filter(|(n, ..)| n == "Roof")
        .collect();
    volume(&made)
}

#[test]
fn a_dormer_stands_out_of_the_slope_and_the_roof_leaves_its_footprint_out() {
    let mut world = World::new();
    let (plan, roof) = house(&mut world);
    make(&mut world);
    let whole = roof_volume(&world, roof);
    let dormer = world.create(ClassName::PlanDormer).unwrap();
    for (name, value) in [
        ("Point", Value::Vector2(Vector2::new(15.0, 1.0))),
        ("Width", Value::Number(4.0)),
        ("Height", Value::Number(3.0)),
    ] {
        world.set_property(dormer, name, value).unwrap();
    }
    world.set_parent(dormer, Some(plan)).unwrap();
    make(&mut world);
    // Its footprint on the plan: 4 across, back 3 / tan 30 to its cheeks'
    // ends and on 2 / tan 30 to its ridge's: 27.71, out of the slope's
    // whole thickness (1), 1 / cos 30 as much along the slope.
    let rise = 30f32.to_radians().tan();
    let area = 4.0 * 3.0 / rise + 4.0 * (2.0 / rise) / 2.0;
    let cut = whole - roof_volume(&world, roof);
    let wanted = area / 30f32.to_radians().cos();
    assert!((cut - wanted).abs() < 0.3, "{cut} {wanted}");
    let made = parts(&world, &[dormer]);
    for name in ["DormerWall", "DormerRoof", "Frame", "Glass"] {
        assert!(made.iter().any(|(n, ..)| n == name), "{name}");
    }
    // Its eaves 3 over the slope at its front (1.5 in from the walls'
    // outer face), its ridge 2 × tan 45 higher.
    let read = Plan::of(&world, plan).unwrap();
    let layout = Layout::of(&read);
    let blocks = floor_plan::dormer_blocks(&read, &layout, &read.dormers[0]);
    let highest = |name: &str| {
        blocks
            .iter()
            .filter(|b| b.name == name)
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
            .fold(f32::MIN, f32::max)
    };
    let surface = 10.0 + 1.5 * rise + 1.0 / 30f32.to_radians().cos();
    let ridge = surface + 3.0 + 2.0;
    assert!((highest("DormerWall") - ridge).abs() < 0.4, "{} {ridge}", highest("DormerWall"));
    assert!((highest("DormerRoof") - ridge).abs() < 0.6, "{} {ridge}", highest("DormerRoof"));

    // Off the roof, there's none, and the roof is whole.
    world
        .set_property(dormer, "Point", Value::Vector2(Vector2::new(60.0, 60.0)))
        .unwrap();
    make(&mut world);
    assert!(parts(&world, &[dormer]).is_empty());
    assert!((roof_volume(&world, roof) - whole).abs() < 1e-2);
}

#[test]
fn zz_debug_hole() {
    let mut world = World::new();
    let (plan, _roof) = house(&mut world);
    let dormer = world.create(ClassName::PlanDormer).unwrap();
    for (name, value) in [
        ("Point", Value::Vector2(Vector2::new(15.0, 1.0))),
        ("Width", Value::Number(4.0)),
        ("Height", Value::Number(3.0)),
    ] {
        world.set_property(dormer, name, value).unwrap();
    }
    world.set_parent(dormer, Some(plan)).unwrap();
    let read = Plan::of(&world, plan).unwrap();
    let layout = Layout::of(&read);
    let hole = floor_plan::dormer_hole(&read, &layout, &read.dormers[0]).unwrap();
    println!("{hole:?} area {}", crate::building::area(&hole));
}
