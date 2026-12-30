//! A door's surround (the whole-house pass, 2026-12-30): a row of lights
//! over its leaves (`Transom`), flat casing (`Casing` Flat) and a small
//! cornice over that (`HeadStyle` Cap), as round a Colonial front door.

use axcenity_core::{EnumItem, Value};

use crate::building::Block;
use crate::floor_plan::{OpeningHead, TRANSOM, opening_blocks};
use crate::floor_plan_shaped_tests::{house, read};
use crate::floor_plan_tests::make;

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A Panel Door 2.95 wide and `height` tall in a lap-sided house with
/// walls of 7.75, as `properties` set: its blocks, its hole's trim reach
/// and its worked-out head.
fn door(height: f64, properties: &[(&str, Value)]) -> (Vec<Block>, f32, OpeningHead) {
    let mut own = vec![
        ("Width", Value::Number(2.95)),
        ("Height", Value::Number(height)),
        ("Sill", Value::Number(0.0)),
    ];
    own.extend(properties.iter().cloned());
    let (mut world, plan, _) = house("Door", &own);
    world
        .set_property(plan, "WallHeight", Value::Number(7.75))
        .unwrap();
    world
        .set_property(plan, "OutsideFinish", item("PlanWallFinish", "LapSiding"))
        .unwrap();
    make(&mut world);
    let (plan, layout) = read(&world, plan);
    let opening = &plan.openings[0];
    let hole = plan.hole(opening).unwrap();
    (
        opening_blocks(&plan, &layout, opening),
        hole.trim,
        hole.surround.head,
    )
}

/// The highest any of `blocks` named `name` reaches.
fn top_of(blocks: &[Block], name: &str) -> f32 {
    blocks
        .iter()
        .filter(|b| b.name == name)
        .map(|b| b.center.y + b.size.y / 2.0)
        .fold(f32::MIN, f32::max)
}

#[test]
fn a_transom_puts_a_row_of_lights_over_the_leaves_inside_the_doors_height() {
    let tall = 6.0 + f64::from(TRANSOM);
    let (blocks, _, _) = door(tall, &[("Transom", Value::Number(5.0))]);
    // The leaves are a door's 6 tall under it, as without one.
    let leaves = top_of(&blocks, "Leaf");
    assert!(leaves < 6.0 && leaves > 5.8, "{leaves}");
    // Five lights over the transom's bar, with bars between them.
    let lights: Vec<&Block> = blocks
        .iter()
        .filter(|b| b.name == "Glass" && b.center.y > 6.0)
        .collect();
    assert_eq!(lights.len(), 5);
    let bars = blocks
        .iter()
        .filter(|b| b.name == "Bar" && b.center.y > 6.0)
        .count();
    assert_eq!(bars, 4);
    // All inside the hole, under its frame's head.
    assert!(top_of(&blocks, "Glass") < tall as f32);
    assert!((top_of(&blocks, "Frame") - tall as f32).abs() < 1e-3);
    // The casing runs round the whole of it, transom and all.
    assert!(top_of(&blocks, "Casing") > tall as f32);

    // Without a transom the same door's leaves fill its height.
    let (plain, _, _) = door(tall, &[]);
    assert!(top_of(&plain, "Leaf") > 6.5);
    assert!(!plain.iter().any(|b| b.name == "Glass"));
}

#[test]
fn a_door_too_short_for_its_transom_and_a_garage_door_get_none() {
    let (blocks, _, _) = door(5.5, &[("Transom", Value::Number(5.0))]);
    assert!(!blocks.iter().any(|b| b.name == "Glass"));
    assert!(top_of(&blocks, "Leaf") > 5.3);
    let (garage, _, _) = door(
        6.75,
        &[
            ("Transom", Value::Number(5.0)),
            ("Operation", item("PlanDoorOperation", "Sectional")),
        ],
    );
    assert!(!garage.iter().any(|b| b.name == "Bar" && b.center.y > 6.0));
}

#[test]
fn a_flat_casing_is_wider_and_a_cap_fits_over_a_transom_under_a_low_wall() {
    let surround = [
        ("Transom", Value::Number(5.0)),
        ("Casing", item("PlanCasing", "Flat")),
        ("HeadStyle", item("PlanOpeningHead", "Cap")),
    ];
    let (blocks, flat, head) = door(6.75, &surround);
    let (_, moulded, _) = door(6.75, &surround[..1]);
    assert!(flat > moulded + 0.05, "{flat} {moulded}");
    // The cap is made, under the wall's top, over the casing.
    assert_eq!(head, OpeningHead::Cap);
    let cap = top_of(&blocks, "Crown");
    assert!(cap > top_of(&blocks, "Casing") && cap < 7.75, "{cap}");
    // A crown is too tall to fit there, so it's left off.
    let crown = [
        ("Transom", Value::Number(5.0)),
        ("HeadStyle", item("PlanOpeningHead", "Crown")),
    ];
    let (blocks, _, head) = door(6.75, &crown);
    assert_eq!(head, OpeningHead::None);
    assert!(!blocks.iter().any(|b| b.name == "Crown"));
}
