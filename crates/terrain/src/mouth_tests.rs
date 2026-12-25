use super::*;
use glam::Vec3;

/// A 257-sample terrain, 1 unit between samples, flat land at world Y 10
/// for x > 0 and a hill rising 0.8 a unit towards -X.
fn hillside() -> (TerrainData, Placement) {
    let mut data = TerrainData::flat(257, 257, 0.0).unwrap();
    let placement = Placement {
        position: Vec3::ZERO,
        size: Vec3::new(256.0, 100.0, 256.0),
    };
    let (size_x, size_z) = data.size();
    let heights = data.heights_mut_in(SampleRect::new(0, 0, size_x, size_z));
    for z in 0..size_z {
        for x in 0..size_x {
            let world_x = x as f32 - 128.0;
            heights[z * size_x + x] = placement.height_of(10.0 + (-world_x).max(0.0) * 0.8);
        }
    }
    (data, placement)
}

fn ground(data: &TerrainData, placement: &Placement, x: f32, z: f32) -> Option<f32> {
    placement.ground_y(data, x, z)
}

/// A mouth 8 wide and 6 high whose face is 20 units into the hill
/// (16 units of ground over it there), facing out to +X.
fn mouth() -> Mouth {
    Mouth {
        at: DVec3::new(-20.0, 10.0, 0.0),
        facing: DVec2::X,
        width: 8.0,
        height: 6.0,
        trim_back: 10.0,
        headwall: 0.0,
        rounding: 0.0,
    }
}

#[test]
fn a_mouth_cuts_a_level_cutting_up_to_an_upright_face_and_holes_the_opening() {
    let (mut data, placement) = hillside();
    let before = data.clone();
    let made = cut(&mut data, &placement, mouth(), OPENING_CLEAR);
    assert!(made.any());
    assert!(made.ground.cut > 0.0);
    assert_eq!(made.ground.fill, 0.0, "it never builds up");
    assert!(
        (made.cover - (16.0 - 6.5)).abs() < 1.0,
        "cover {}",
        made.cover
    );
    // The cutting's floor in front of the face is level with the opening's.
    for x in [-18.5f32, -15.0, -11.0] {
        for z in [-3.0f32, 0.0, 3.0] {
            let y = ground(&data, &placement, x, z).unwrap();
            assert!((y - 10.0).abs() < 1e-3, "floor at ({x}, {z}): {y}");
        }
    }
    // Behind the face the hill is untouched: the face stands up from the
    // floor at x = -20 (beside the opening, where it isn't holed).
    for z in [-20.0f32, 0.0, 20.0] {
        assert_eq!(
            data.heights()[(z as usize + 128) * 257 + 128 - 22],
            before.heights()[(z as usize + 128) * 257 + 128 - 22],
        );
    }
    let face = ground(&data, &placement, -21.0, 8.0).unwrap();
    assert!(
        face > 25.0,
        "the face beside the opening stands {face} high"
    );
    // Its sides slope back up at 1 in 2.
    let side = ground(&data, &placement, -15.0, 10.5).unwrap();
    assert!(
        (side - (10.0 + (10.5 - 4.5) / 2.0)).abs() < 0.3,
        "side {side}"
    );
    // The opening is holed where the face crosses it, and nowhere else.
    assert!(!made.holed.is_empty());
    for &(x, z) in &made.holed {
        let (wx, wz) = (x as f32 - 128.0, z as f32 - 128.0);
        assert!((-21.0..=-19.0).contains(&wx), "hole at x {wx}");
        assert!(wz.abs() <= 5.0, "hole at z {wz}");
        assert!(data.is_hole(x, z));
    }
    assert!(
        ground(&data, &placement, -20.5, 0.5).is_none(),
        "seen into at its middle"
    );
    // Nothing is ever raised.
    for (index, &height) in data.heights().iter().enumerate() {
        assert!(
            height <= before.heights()[index] + 1e-6,
            "raised at {index}"
        );
    }
}

/// With a headwall, the hill behind the face comes down to the
/// headwall's top over the opening and slopes back up beyond, so the
/// ground meets the portal's top rather than rising over it; beside the
/// headwall the ground behind the face is the cutting's own side slope.
/// Still only lowered, and a second cut changes (next to) nothing.
#[test]
fn a_headwall_brings_the_hill_behind_the_face_down_to_its_top() {
    let (mut data, placement) = hillside();
    let before = data.clone();
    let face = Mouth {
        headwall: 2.0,
        rounding: grade::ROUNDING,
        ..mouth()
    };
    let head = 10.0 + 6.0 + 0.5 + 2.0;
    cut(&mut data, &placement, face, OPENING_CLEAR);
    for x in [-21.5f32, -23.0] {
        for z in [-4.0f32, 0.0, 4.0] {
            let y = ground(&data, &placement, x, z).unwrap();
            assert!(
                (y - head).abs() < 0.35,
                "behind the face at ({x}, {z}): {y}"
            );
        }
    }
    // Back up the hill past HEAD_BACK, at 2 in 1, and the hill as it was
    // far behind.
    let up = ground(&data, &placement, -30.0, 0.0).unwrap();
    assert!(up > head + 10.5 && up < head + 12.5, "{up}");
    let far = ground(&data, &placement, -60.0, 0.0).unwrap();
    assert_eq!(far, ground(&before, &placement, -60.0, 0.0).unwrap());
    // Past the headwall's sides (where the cutting's sides reach its top,
    // 21.5 out), behind the face is as high as in front of it: no step.
    for z in [23.0f32, 25.0] {
        let behind = ground(&data, &placement, -21.0, z).unwrap();
        let front = ground(&data, &placement, -19.0, z).unwrap();
        assert!(
            (behind - front).abs() < 0.3,
            "at z {z}: {behind} behind, {front} in front"
        );
    }
    for (index, &height) in data.heights().iter().enumerate() {
        assert!(
            height <= before.heights()[index] + 1e-6,
            "raised at {index}"
        );
    }
    let once = data.clone();
    cut(&mut data, &placement, face, OPENING_CLEAR);
    let moved = data
        .heights()
        .iter()
        .zip(once.heights())
        .map(|(a, b)| (placement.world_y(*a) - placement.world_y(*b)).abs())
        .fold(0.0f32, f32::max);
    assert!(moved < 0.2, "a second cut moved the ground {moved}");
}

#[test]
fn cutting_the_same_mouth_again_changes_nothing() {
    let (mut data, placement) = hillside();
    cut(&mut data, &placement, mouth(), OPENING_CLEAR);
    let once = data.clone();
    let again = cut(&mut data, &placement, mouth(), OPENING_CLEAR);
    assert!(
        !again.any(),
        "{} changes, {} holes",
        again.ground.changes.len(),
        again.holed.len()
    );
    assert_eq!(data.heights(), once.heights());
    assert_eq!(data.holes(), once.holes());
}

#[test]
fn ground_already_lower_than_the_cutting_stays_as_it_is() {
    // A road's Apply dug the approach deeper already: the mouth leaves it.
    let (mut data, placement) = hillside();
    let (size_x, _) = data.size();
    let index = 128 * size_x + 128 - 12;
    data.heights_mut_in(SampleRect::new(0, 0, size_x, size_x))[index] = placement.height_of(7.0);
    cut(&mut data, &placement, mouth(), OPENING_CLEAR);
    assert!((placement.world_y(data.heights()[index]) - 7.0).abs() < 1e-3);
}

#[test]
fn with_too_little_hill_over_it_the_cover_says_so() {
    let (data, placement) = hillside();
    // 4 units in, the hill is 3.2 over the floor: under the opening's top.
    let shallow = Mouth {
        at: DVec3::new(-4.0, 10.0, 0.0),
        ..mouth()
    };
    let planned = plan(&data, &placement, &shallow, OPENING_CLEAR);
    assert!(planned.cover < 0.0, "{}", planned.cover);
    assert!(planned.cover < LEAST_COVER);
}

#[test]
fn a_mouth_with_no_size_or_way_out_does_nothing() {
    let (data, placement) = hillside();
    for face in [
        Mouth {
            width: 0.0,
            ..mouth()
        },
        Mouth {
            height: 0.0,
            ..mouth()
        },
        Mouth {
            facing: DVec2::ZERO,
            ..mouth()
        },
    ] {
        assert!(!plan(&data, &placement, &face, OPENING_CLEAR).any());
    }
}

#[test]
fn a_line_through_a_lined_mouth_finds_it_and_one_beside_it_does_not() {
    use axcenity_core::{ClassName, Value, Vector3, World};
    let mut world = World::new();
    let model = world.create(ClassName::Model).unwrap();
    world.set_name(model, MOUTH_MODEL).unwrap();
    world.set_parent(model, Some(world.workspace())).unwrap();
    // A bore running along X (turned 90°): its floor 8 wide, 20 long round
    // x = -10, its top at y = 10; its far end from 8.6 to 18.
    let part = |world: &mut World, name: &str, at: Vector3, size: Vector3| {
        let id = world.create(ClassName::Part).unwrap();
        world.set_name(id, name).unwrap();
        world
            .set_property(id, "Position", Value::Vector3(at))
            .unwrap();
        world
            .set_property(id, "Size", Value::Vector3(size))
            .unwrap();
        world
            .set_property(
                id,
                "Orientation",
                Value::Vector3(Vector3::new(0.0, 90.0, 0.0)),
            )
            .unwrap();
        world.set_parent(id, Some(model)).unwrap();
    };
    part(
        &mut world,
        MOUTH_FLOOR,
        Vector3::new(-10.0, 9.3, 0.0),
        Vector3::new(8.0, 1.4, 20.0),
    );
    part(
        &mut world,
        MOUTH_END,
        Vector3::new(-20.0, 13.3, 0.0),
        Vector3::new(10.8, 9.4, 0.5),
    );
    let road = [DVec3::new(20.0, 10.0, 0.0), DVec3::new(-60.0, 10.0, 0.0)];
    assert_eq!(mouths_on(&world, &road, 4.0), vec![model]);
    let beside = [DVec3::new(20.0, 10.0, 20.0), DVec3::new(-60.0, 10.0, 20.0)];
    assert!(mouths_on(&world, &beside, 4.0).is_empty());
    let over = [DVec3::new(20.0, 40.0, 0.0), DVec3::new(-60.0, 40.0, 0.0)];
    assert!(mouths_on(&world, &over, 4.0).is_empty());
}
