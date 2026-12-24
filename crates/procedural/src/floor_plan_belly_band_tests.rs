//! Building realism item 5: a belly band across each gable's foot, where
//! the gable's finish meets the wall's.

use axcenity_core::{EnumItem, InstanceId, Value, World};
use glam::Vec2;

use crate::building::Block;
use crate::floor_plan::{Layout, Plan, roof_blocks};
use crate::floor_plan_tests::{floor_plan, square};

fn roof(world: &mut World, plan: InstanceId, shape: &str) -> InstanceId {
    let id = world.create(axcenity_core::ClassName::PlanRoof).unwrap();
    let shape = Value::EnumItem(EnumItem {
        enum_name: "PlanRoofShape".to_owned(),
        item: shape.to_owned(),
    });
    world.set_property(id, "Shape", shape).unwrap();
    world.set_parent(id, Some(plan)).unwrap();
    id
}

fn finish(world: &mut World, walls: &[InstanceId], finish: &str) {
    for &wall in walls {
        let finish = Value::EnumItem(EnumItem {
            enum_name: "PlanWallFinish".to_owned(),
            item: finish.to_owned(),
        });
        world.set_property(wall, "OutsideFinish", finish).unwrap();
    }
}

/// The roof's pieces named `name`, and its plan's wall thickness.
fn named(world: &World, plan: InstanceId, roof: InstanceId, name: &str) -> (Vec<Block>, f32) {
    let read = Plan::of(world, plan).unwrap();
    let layout = Layout::of(&read);
    let made = read.roofs.iter().find(|r| r.id == roof).unwrap();
    let blocks = roof_blocks(&read, &layout.roof_outlines(&read, made), made)
        .into_iter()
        .filter(|b| b.name == name)
        .collect();
    (blocks, read.settings.wall_thickness)
}

#[test]
fn a_belly_band_runs_across_each_gables_foot_on_the_sidings_faces() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    let gable = roof(&mut world, plan, "Gable");
    // Plain walls have no joint to cover.
    assert!(named(&world, plan, gable, "BellyBand").0.is_empty());

    finish(&mut world, &walls, "LapSiding");
    let (bands, thickness) = named(&world, plan, gable, "BellyBand");
    // One across each of the gable roof's two ends.
    assert_eq!(bands.len(), 2, "{bands:?}");
    let middle = Vec2::splat(10.0);
    for band in &bands {
        // Centred on the walls' top (10), 0.6 tall, 0.08 deep.
        assert!((band.center.y - 10.0).abs() < 1e-4, "{}", band.center);
        assert!((band.size.y - 0.6).abs() < 1e-4 && (band.size.z - 0.08).abs() < 1e-4);
        // Its back on the siding's courses: the wall's face (10 + half out
        // of the middle) plus the skin's 0.01 and the courses' 0.085.
        let out = (Vec2::new(band.center.x, band.center.z) - middle)
            .abs()
            .max_element();
        let back = out - 0.04;
        assert!(
            (back - (10.0 + thickness / 2.0 + 0.095)).abs() < 1e-3,
            "{back}"
        );
        // Corner to corner, on past each end flush with the side walls'
        // corner boards (0.11 out of their faces).
        let across = 20.0 + thickness + 2.0 * 0.11;
        assert!(
            (band.size.x - across).abs() < 1e-3,
            "{} {across}",
            band.size.x
        );
    }
    // A drip cap on each, out past its face and ends.
    let (caps, _) = named(&world, plan, gable, "BellyBandCap");
    assert_eq!(caps.len(), 2);
    for (cap, band) in caps.iter().zip(&bands) {
        assert!((cap.center.y - cap.size.y / 2.0 - (band.center.y + 0.3)).abs() < 1e-4);
        assert!((cap.size.z - 0.12).abs() < 1e-4 && (cap.size.x - band.size.x - 0.08).abs() < 1e-3);
    }

    // On brick (no corner boards) it stands off by the bricks' 0.03 and
    // ends flush with the side walls' brick faces.
    finish(&mut world, &walls, "Brick");
    let (bands, _) = named(&world, plan, gable, "BellyBand");
    assert_eq!(bands.len(), 2);
    for band in &bands {
        let out = (Vec2::new(band.center.x, band.center.z) - middle)
            .abs()
            .max_element();
        assert!(
            (out - 0.04 - (10.0 + thickness / 2.0 + 0.04)).abs() < 1e-3,
            "{out}"
        );
        assert!((band.size.x - (20.0 + thickness + 2.0 * 0.04)).abs() < 1e-3);
    }

    // BellyBand off: none.
    world
        .set_property(gable, "BellyBand", Value::Bool(false))
        .unwrap();
    assert!(named(&world, plan, gable, "BellyBand").0.is_empty());
}

#[test]
fn a_shed_roofs_filled_up_walls_and_no_hip_get_belly_bands() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    finish(&mut world, &walls, "BoardAndBatten");
    // A shed fills up every wall but its low one.
    let shed = roof(&mut world, plan, "Shed");
    assert_eq!(named(&world, plan, shed, "BellyBand").0.len(), 3);
    world.set_parent(shed, None).unwrap();
    // A hip roof has no gables, and a Dutch gable's stand on its hips.
    for shape in ["Hip", "DutchGable"] {
        let hip = roof(&mut world, plan, shape);
        assert!(
            named(&world, plan, hip, "BellyBand").0.is_empty(),
            "{shape}"
        );
        world.set_parent(hip, None).unwrap();
    }
}
