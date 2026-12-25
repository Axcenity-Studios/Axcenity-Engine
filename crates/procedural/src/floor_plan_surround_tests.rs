//! Heads and sills outside openings (`floor_plan/openings/surrounds.rs`):
//! by its wall on Auto (brick, stone, anything else), each one chosen by
//! hand, the wall's outside left out where they go, and none standing
//! past the wall's top.

use axcenity_core::{EnumItem, Value};
use glam::Vec3;

use crate::building::{Block, Look};
use crate::floor_plan::{OpeningHead, OpeningSill, opening_blocks, wall_blocks};
use crate::floor_plan_shaped_tests::{house, read};
use crate::floor_plan_tests::make;

fn item(enum_name: &str, item: &str) -> Value {
    Value::EnumItem(EnumItem {
        enum_name: enum_name.to_owned(),
        item: item.to_owned(),
    })
}

/// A square house of `outside` (a wall finish) with one opening of `kind`
/// in its first wall (z 0, 1 thick, 10 tall), set as `properties` say: the
/// opening's blocks, its first wall's, and its worked-out head and sill.
fn built(
    kind: &str,
    outside: &str,
    properties: &[(&str, Value)],
) -> (Vec<Block>, Vec<Block>, OpeningHead, OpeningSill) {
    let (mut world, plan, _) = house(kind, properties);
    world
        .set_property(plan, "OutsideFinish", item("PlanWallFinish", outside))
        .unwrap();
    make(&mut world);
    let (plan, layout) = read(&world, plan);
    let opening = &plan.openings[0];
    let hole = plan.hole(opening).unwrap();
    (
        opening_blocks(&plan, &layout, opening),
        wall_blocks(&plan, &layout, 0),
        hole.surround.head,
        hole.surround.sill,
    )
}

fn has(blocks: &[Block], name: &str) -> bool {
    blocks.iter().any(|b| b.name == name)
}

const HEADS: [&str; 6] = [
    "SoldierCourse",
    "FlatArch",
    "Lintel",
    "Keystone",
    "Crown",
    "Pediment",
];

#[test]
fn on_auto_a_window_s_head_and_sill_go_by_its_wall() {
    for (outside, head, sill, want) in [
        (
            "Brick",
            OpeningHead::Soldier,
            OpeningSill::Brick,
            &["SoldierCourse", "BrickSill"][..],
        ),
        (
            "OldBrick",
            OpeningHead::Soldier,
            OpeningSill::Brick,
            &["SoldierCourse", "BrickSill"],
        ),
        (
            "Fieldstone",
            OpeningHead::Lintel,
            OpeningSill::Stone,
            &["Lintel", "StoneSill"],
        ),
        (
            "LapSiding",
            OpeningHead::None,
            OpeningSill::Ledge,
            &["Ledge"],
        ),
        ("Plain", OpeningHead::None, OpeningSill::Ledge, &["Ledge"]),
    ] {
        let (blocks, _, got_head, got_sill) = built("Window", outside, &[]);
        assert_eq!((got_head, got_sill), (head, sill), "{outside}");
        for name in want {
            assert!(has(&blocks, name), "{outside}: no {name}");
        }
        // A stone or brick sill takes the wooden ledge's place.
        assert_eq!(
            has(&blocks, "Ledge"),
            sill == OpeningSill::Ledge,
            "{outside}"
        );
        if head == OpeningHead::None {
            assert!(!HEADS.iter().any(|h| has(&blocks, h)), "{outside}");
        }
    }
}

#[test]
fn each_head_and_sill_chosen_by_hand_is_made() {
    for (head, name) in [
        ("Soldier", "SoldierCourse"),
        ("FlatArch", "FlatArch"),
        ("Lintel", "Lintel"),
        ("Keystone", "Keystone"),
        ("Crown", "Crown"),
        ("Pediment", "Pediment"),
    ] {
        // On stucco too, which takes none on Auto.
        for outside in ["Brick", "Stucco"] {
            let (blocks, ..) = built(
                "Window",
                outside,
                &[("HeadStyle", item("PlanOpeningHead", head))],
            );
            assert!(has(&blocks, name), "{head} on {outside}");
            // Each one a mesh with something in it.
            for block in blocks.iter().filter(|b| b.name == name) {
                let Look::Swept(swept) = &block.look else {
                    panic!("{name} isn't a mesh");
                };
                assert!(swept.body.volume() > 1e-3, "{name}");
            }
        }
    }
    for (sill, name) in [
        ("Stone", "StoneSill"),
        ("Brick", "BrickSill"),
        ("Ledge", "Ledge"),
    ] {
        let (blocks, ..) = built(
            "Window",
            "Stucco",
            &[("SillStyle", item("PlanOpeningSill", sill))],
        );
        assert!(has(&blocks, name), "{sill}");
    }
    let (blocks, ..) = built(
        "Window",
        "Brick",
        &[("SillStyle", item("PlanOpeningSill", "None"))],
    );
    assert!(
        !["StoneSill", "BrickSill", "Ledge"]
            .iter()
            .any(|n| has(&blocks, n))
    );
}

#[test]
fn a_door_takes_a_head_but_no_sill() {
    let (blocks, _, head, sill) = built("Door", "Brick", &[]);
    assert_eq!((head, sill), (OpeningHead::Soldier, OpeningSill::None));
    assert!(has(&blocks, "SoldierCourse"));
    assert!(!has(&blocks, "BrickSill") && !has(&blocks, "StoneSill"));
}

/// Whether `p` is inside a box `block` (a part's).
fn inside(block: &Block, p: Vec3) -> bool {
    let Look::Part { .. } = &block.look else {
        return false;
    };
    let l = block.rotation.inverse() * (p - block.center) / (block.size / 2.0);
    l.abs().max_element() < 1.0
}

#[test]
fn the_brick_outside_is_left_out_where_a_head_or_sill_goes() {
    let (mut world, plan, _) = house("Window", &[]);
    world
        .set_property(plan, "OutsideFinish", item("PlanWallFinish", "Brick"))
        .unwrap();
    make(&mut world);
    let (plan, layout) = read(&world, plan);
    let hole = plan.hole(&plan.openings[0]).unwrap();
    let walls = wall_blocks(&plan, &layout, 0);
    let cladding: Vec<&Block> = walls.iter().filter(|b| b.name == "Cladding").collect();
    let covered = |x: f32, y: f32, z: f32| cladding.iter().any(|b| inside(b, Vec3::new(x, y, z)));
    // Wall 0 runs along x at z 0, 1 thick: its outside is the side its
    // cladding is on, beside the hole.
    let beside = hole.from - 2.0;
    let side = if covered(beside, 4.0, -0.505) {
        -1.0
    } else {
        1.0
    };
    assert!(covered(beside, 4.0, side * 0.505));
    let bands: Vec<_> = hole.surround.bands().collect();
    assert_eq!(bands.len(), 2, "{:?}", hole.surround);
    for band in bands {
        let (x, y) = ((band.from + band.to) / 2.0, (band.low + band.high) / 2.0);
        // Left out over the band, past the hole's own sides too.
        assert!(!covered(x, y, side * 0.505), "{band:?}");
        assert!(!covered(band.from + 0.05, y, side * 0.505), "{band:?}");
        // And there under and over it.
        assert!(covered(x, band.low - 0.1, side * 0.505) || band.low - 0.1 > hole.sill);
        assert!(covered(x, band.high + 0.1, side * 0.505) || band.high + 0.1 < hole.top);
    }
}

#[test]
fn a_head_that_would_stand_past_the_wall_s_top_is_left_off() {
    // A window right up under the 10-tall wall's top.
    let near_the_top = [("Sill", Value::Number(6.0)), ("Height", Value::Number(3.8))];
    for head in ["Soldier", "Lintel", "Crown", "Pediment"] {
        let mut properties = near_the_top.to_vec();
        properties.push(("HeadStyle", item("PlanOpeningHead", head)));
        let (blocks, _, got, _) = built("Window", "Brick", &properties);
        assert_eq!(got, OpeningHead::None, "{head}");
        assert!(!HEADS.iter().any(|h| has(&blocks, h)), "{head}");
    }
    // With room, it's there.
    let (_, _, got, _) = built(
        "Window",
        "Brick",
        &[("HeadStyle", item("PlanOpeningHead", "Soldier"))],
    );
    assert_eq!(got, OpeningHead::Soldier);
}

#[test]
fn a_low_window_without_room_for_a_stone_sill_keeps_its_ledge() {
    let (blocks, _, _, sill) = built(
        "Window",
        "Fieldstone",
        &[("Sill", Value::Number(0.3)), ("Height", Value::Number(4.0))],
    );
    assert_eq!(sill, OpeningSill::Ledge);
    assert!(!has(&blocks, "StoneSill"));
}

/// The corners of `block`'s mesh, where they are.
fn corners(block: &Block) -> Vec<Vec3> {
    let Look::Swept(swept) = &block.look else {
        return Vec::new();
    };
    swept
        .body
        .positions
        .iter()
        .map(|&p| block.center + Vec3::from(p))
        .collect()
}

#[test]
fn a_keystone_is_a_wedge_rising_over_its_lintel_and_standing_out_past_it() {
    let (blocks, ..) = built(
        "Window",
        "Brick",
        &[("HeadStyle", item("PlanOpeningHead", "Keystone"))],
    );
    let one = |name: &str| corners(blocks.iter().find(|b| b.name == name).unwrap());
    let (lintel, key) = (one("Lintel"), one("Keystone"));
    let top = |p: &[Vec3]| p.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let low = |p: &[Vec3]| p.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    // Wall 0 is at z 0, outside to -z: how far out each reaches.
    let reach = |p: &[Vec3]| p.iter().map(|p| p.z.abs()).fold(0.0, f32::max);
    assert!(
        top(&key) > top(&lintel) + 0.3,
        "{} {}",
        top(&key),
        top(&lintel)
    );
    assert!((low(&key) - low(&lintel)).abs() < 1e-3);
    assert!(reach(&key) > reach(&lintel) + 0.04);
    // Wider at its top than at its foot.
    let width_at = |y: f32| {
        let xs: Vec<f32> = key
            .iter()
            .filter(|p| (p.y - y).abs() < 0.05)
            .map(|p| p.x)
            .collect();
        xs.iter().fold(f32::MIN, |a, &b| a.max(b)) - xs.iter().fold(f32::MAX, |a, &b| a.min(b))
    };
    assert!(width_at(top(&key)) > width_at(low(&key)) + 0.15);
}

#[test]
fn stone_lintels_and_sills_have_worn_edges() {
    let (blocks, ..) = built("Window", "Fieldstone", &[]);
    for name in ["Lintel", "StoneSill"] {
        let points = corners(blocks.iter().find(|b| b.name == name).unwrap());
        let reach = points.iter().map(|p| p.z.abs()).fold(0.0, f32::max);
        let (left, right) = points
            .iter()
            .fold((f32::MAX, f32::MIN), |(l, r), p| (l.min(p.x), r.max(p.x)));
        // Its front face stops short of its ends and its arrises: no
        // corner of it is out at the front and at an end at once.
        assert!(
            !points
                .iter()
                .any(|p| p.z.abs() > reach - 1e-4 && (p.x - left < 1e-4 || right - p.x < 1e-4)),
            "{name}"
        );
    }
    // And the sill has its drip: a groove under its nose, out past the
    // wall, so some of its underside stands higher than the rest.
    let sill = corners(blocks.iter().find(|b| b.name == "StoneSill").unwrap());
    let low = sill.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    assert!(
        sill.iter().any(|p| (p.y - low - 0.03).abs() < 1e-3),
        "no drip under the sill"
    );
}
