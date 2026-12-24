//! Layered outside walls (`floor_plan/cladding.rs`): a cladding layer and
//! a plinth within the outside walls' thickness, round the outside only,
//! cut round the openings.

use axcenity_core::{Value, World};

use crate::floor_plan_tests::{floor_plan, make, opening, parts, square, wall};

#[test]
fn cladding_skins_the_outside_faces_within_the_wall_and_round_its_openings() {
    let mut world = World::new();
    let plan = floor_plan(&mut world);
    let walls = square(&mut world, plan);
    // An inside wall across the middle: inside on both sides, no
    // cladding.
    let inside = wall(&mut world, plan, (10.0, 0.0), (10.0, 20.0));
    let window = opening(&mut world, plan, walls[0], "Window");
    world
        .set_property(window, "Offset", Value::Number(5.0))
        .unwrap();
    make(&mut world);
    let named = |world: &World, ids: &[_], name: &str| -> Vec<_> {
        parts(world, ids)
            .into_iter()
            .filter(|(n, ..)| n == name)
            .collect()
    };
    // Off by default.
    assert!(named(&world, &walls, "Cladding").is_empty());
    world
        .set_property(plan, "Cladding", Value::Bool(true))
        .unwrap();
    make(&mut world);
    for (i, &id) in walls.iter().enumerate() {
        assert!(!named(&world, &[id], "Cladding").is_empty(), "wall {i}");
    }
    assert!(named(&world, &[inside], "Cladding").is_empty());
    // The front wall (z 0, its outer face at -0.5): the skin is 0.3 into
    // the wall and 0.01 out of it, along the whole face to both corners,
    // never over the window (4 across 3 to 7 up, its middle 5 along). The
    // face runs from its corner at x 20.5, where a post 0.01 square closes
    // the corner between its skin and the next face's.
    let front = named(&world, &[walls[0]], "Cladding");
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for (_, at, size, _) in &front {
        low = low.min(at.x - size.x / 2.0);
        high = high.max(at.x + size.x / 2.0);
        if size.x < 0.02 {
            assert!(
                (at.x - 20.505).abs() < 1e-3 && (at.z + 0.505).abs() < 1e-3,
                "{at}"
            );
            assert!((size.z - 0.01).abs() < 1e-3, "{size}");
            continue;
        }
        assert!((at.z - (-0.5 + 0.145)).abs() < 1e-3, "{at}");
        assert!((size.z - 0.31).abs() < 1e-3, "{size}");
        let (x0, x1) = (at.x - size.x / 2.0, at.x + size.x / 2.0);
        let (y0, y1) = (at.y - size.y / 2.0, at.y + size.y / 2.0);
        let over_window = x0 < 7.0 - 0.01 && x1 > 3.0 + 0.01 && y0 < 7.0 - 0.01 && y1 > 3.0 + 0.01;
        assert!(!over_window, "{at} {size}");
    }
    assert!(
        (low + 0.5).abs() < 1e-3 && (high - 20.51).abs() < 1e-3,
        "{low} {high}"
    );
    // A plinth 2 up the walls, standing out past the cladding, and the
    // cladding above it.
    world
        .set_property(plan, "PlinthHeight", Value::Number(2.0))
        .unwrap();
    make(&mut world);
    let plinth = named(&world, &[walls[0]], "Plinth");
    assert!(!plinth.is_empty());
    for (_, at, size, _) in &plinth {
        assert!((at.y + size.y / 2.0 - 2.0).abs() < 1e-3, "{at} {size}");
        assert!(at.z - size.z / 2.0 < -0.5 - 0.05, "{at} {size}");
    }
    for (_, at, size, _) in named(&world, &[walls[0]], "Cladding") {
        assert!(at.y - size.y / 2.0 >= 2.0 - 1e-3, "{at} {size}");
    }
    // A door through it: the plinth stops at the door's casing (it stands
    // out past the casing's foot), so the casing runs down to the
    // threshold; over the floor nothing of it is in the doorway or under
    // the casing.
    let door = opening(&mut world, plan, walls[0], "Door");
    for (name, value) in [("Offset", 15.0), ("Width", 3.0), ("Sill", 0.0)] {
        world
            .set_property(door, name, Value::Number(value))
            .unwrap();
    }
    make(&mut world);
    let casing = crate::floor_plan::Plan::of(&world, plan)
        .unwrap()
        .holes(0)
        .into_iter()
        .max_by(|a, b| a.from.total_cmp(&b.from))
        .map(|hole| (hole.from - hole.trim, hole.to + hole.trim))
        .unwrap();
    assert!(casing.0 > 10.0 && casing.1 - casing.0 > 3.2, "{casing:?}");
    for (_, at, size, _) in named(&world, &[walls[0]], "Plinth") {
        let (from, to) = (at.x - size.x / 2.0, at.x + size.x / 2.0);
        let over_floor = at.y + size.y / 2.0 > 0.01;
        assert!(
            !(over_floor && from < casing.1 - 0.01 && to > casing.0 + 0.01),
            "{at} {size} {casing:?}"
        );
    }
}
