use super::*;

/// A 257-sample terrain, 2 units between samples, 100 units of height,
/// sloping up along +X by `rise` units for every unit across, with its
/// middle at `middle` (world Y).
fn sloped(rise: f32, middle: f32) -> (TerrainData, Placement) {
    let mut data = TerrainData::flat(257, 257, 0.0).unwrap();
    let placement = Placement {
        position: Vec3::ZERO,
        size: Vec3::new(512.0, 100.0, 512.0),
    };
    let (size_x, size_z) = data.size();
    let rect = SampleRect::new(0, 0, size_x, size_z);
    let heights = data.heights_mut_in(rect);
    for z in 0..size_z {
        for x in 0..size_x {
            let world_x = x as f32 * 2.0 - 256.0;
            heights[z * size_x + x] = placement.height_of(middle + world_x * rise);
        }
    }
    (data, placement)
}

fn ground(data: &TerrainData, placement: &Placement, x: f32, z: f32) -> f32 {
    placement.ground_y(data, x, z).unwrap()
}

#[test]
fn a_pad_on_a_hillside_is_level_with_a_cut_behind_and_a_fill_in_front() {
    // A 1 in 5 slope, the pad 20 units square at the hill's height over
    // its middle.
    let (mut data, placement) = sloped(0.2, 50.0);
    let before = data.clone();
    let grade = Grade::new(Footprint::rectangle(
        Vec2::new(-10.0, -10.0),
        Vec2::new(10.0, 10.0),
        50.0,
    ));
    let planned = plan(&data, &placement, &grade);
    let applied = apply(&mut data, &placement, &grade);
    assert_eq!(planned, applied, "the preview is what's made");
    assert!(applied.cut > 0.0 && applied.fill > 0.0, "{applied:?}");
    // Level across the whole pad.
    for x in [-10.0, -4.0, 0.0, 6.0, 10.0] {
        for z in [-10.0, 0.0, 10.0] {
            let y = ground(&data, &placement, x, z);
            assert!((y - 50.0).abs() < 0.02, "pad at ({x}, {z}) is {y}");
        }
    }
    // Uphill the ground was cut: no steeper than 1 in 2 out from the pad's
    // edge, and below the hill.
    for away in [1.0f32, 2.0, 4.0, 6.0] {
        let x = 10.0 + away;
        let y = ground(&data, &placement, x, 0.0);
        assert!(y <= 50.0 + away / SIDE_SLOPE + 0.02, "cut at {x}: {y}");
        assert!(y < ground(&before, &placement, x, 0.0), "cut at {x}");
    }
    // Downhill it was filled, the same way.
    for away in [1.0f32, 2.0, 4.0, 6.0] {
        let x = -10.0 - away;
        let y = ground(&data, &placement, x, 0.0);
        assert!(y >= 50.0 - away / SIDE_SLOPE - 0.02, "fill at {x}: {y}");
        assert!(y > ground(&before, &placement, x, 0.0), "fill at {x}");
    }
    // The sides meet the hill: at 1 in 5 against 1 in 2, the cut side
    // meets it about 2 / 0.3 * 10 / 5 ... worked out: the hill is
    // 0.2 * (10 + d) over the pad, the side 0.5 * d, so they meet at
    // d = 6.67. Past that (and the rounding), the ground is as it was.
    for x in [20.0f32, 30.0, 60.0, -20.0, -30.0, -60.0] {
        let y = ground(&data, &placement, x, 0.0);
        let was = ground(&before, &placement, x, 0.0);
        assert!((y - was).abs() < 0.02, "untouched at {x}: {was} -> {y}");
    }
}

#[test]
fn ground_already_at_the_design_is_left_alone() {
    let (mut data, placement) = sloped(0.0, 30.0);
    let grade = Grade::new(Footprint::rectangle(
        Vec2::new(-40.0, -40.0),
        Vec2::new(40.0, 40.0),
        30.0,
    ));
    let applied = apply(&mut data, &placement, &grade);
    assert!(!applied.any(), "{applied:?}");
    assert_eq!(applied.cut, 0.0);
    assert_eq!(applied.fill, 0.0);
}

#[test]
fn a_ramp_rises_steadily_from_end_to_end_and_is_level_across() {
    let (mut data, placement) = sloped(0.0, 20.0);
    let grade = Grade::new(Footprint::ramp(
        Vec3::new(-50.0, 20.0, 0.0),
        Vec3::new(50.0, 40.0, 0.0),
        10.0,
    ));
    apply(&mut data, &placement, &grade);
    for x in [-50.0f32, -25.0, 0.0, 24.0, 50.0] {
        let want = 20.0 + (x + 50.0) / 100.0 * 20.0;
        for z in [-4.0, 0.0, 4.0] {
            let y = ground(&data, &placement, x, z);
            assert!(
                (y - want).abs() < 0.05,
                "ramp at ({x}, {z}): {y}, want {want}"
            );
        }
    }
    // Its sides come down to the flat ground at 1 in 2: at the top end,
    // 20 units up, they reach about 40 units out.
    let side = ground(&data, &placement, 50.0, 5.0 + 10.0);
    assert!((side - 35.0).abs() < 0.3, "side 10 out: {side}");
    let foot = ground(&data, &placement, 50.0, 5.0 + 44.0);
    assert!((foot - 20.0).abs() < 0.02, "past the foot: {foot}");
}

#[test]
fn cut_only_never_raises_and_fill_only_never_lowers() {
    let (data, placement) = sloped(0.2, 50.0);
    let footprint = Footprint::rectangle(Vec2::new(-10.0, -10.0), Vec2::new(10.0, 10.0), 50.0);
    let heights = data.heights();
    for earthwork in [Earthwork::CutOnly, Earthwork::FillOnly] {
        let grade = Grade {
            sides: Sides {
                earthwork,
                ..Sides::default()
            },
            ..Grade::new(footprint.clone())
        };
        let planned = plan(&data, &placement, &grade);
        assert!(planned.any(), "{earthwork:?}");
        for &(index, height) in &planned.changes {
            match earthwork {
                Earthwork::CutOnly => assert!(height < heights[index]),
                _ => assert!(height > heights[index]),
            }
        }
        match earthwork {
            Earthwork::CutOnly => assert!(planned.fill == 0.0 && planned.cut > 0.0),
            _ => assert!(planned.cut == 0.0 && planned.fill > 0.0),
        }
    }
}

#[test]
fn a_gentler_side_reaches_further_out() {
    let (data, placement) = sloped(0.0, 20.0);
    let footprint = Footprint::rectangle(Vec2::new(-5.0, -5.0), Vec2::new(5.0, 5.0), 30.0);
    let reach = |side_slope: f32| {
        let grade = Grade {
            sides: Sides {
                side_slope,
                ..Sides::default()
            },
            ..Grade::new(footprint.clone())
        };
        let rect = plan(&data, &placement, &grade).rect;
        rect.width()
    };
    assert!(reach(4.0) > reach(2.0) && reach(2.0) > reach(1.0));
}

#[test]
fn a_pad_follows_its_outline_not_its_box() {
    // An L-shaped pad 20 units up over flat ground: the missing corner of
    // its box isn't level at the pad's height.
    let (mut data, placement) = sloped(0.0, 10.0);
    let outline = vec![
        Vec2::new(-20.0, -20.0),
        Vec2::new(20.0, -20.0),
        Vec2::new(20.0, 0.0),
        Vec2::new(0.0, 0.0),
        Vec2::new(0.0, 20.0),
        Vec2::new(-20.0, 20.0),
    ];
    apply(
        &mut data,
        &placement,
        &Grade::new(Footprint::Pad {
            outline,
            height: 30.0,
        }),
    );
    assert!((ground(&data, &placement, -10.0, 10.0) - 30.0).abs() < 0.02);
    assert!((ground(&data, &placement, 10.0, -10.0) - 30.0).abs() < 0.02);
    let corner = ground(&data, &placement, 14.0, 14.0);
    assert!(corner < 30.0 - 3.0, "the L's missing corner: {corner}");
}

#[test]
fn rounding_softens_the_edges_but_not_the_pad() {
    let (data, placement) = sloped(0.0, 10.0);
    let footprint = Footprint::rectangle(Vec2::new(-10.0, -10.0), Vec2::new(10.0, 10.0), 20.0);
    let sharp = Sides {
        rounding: 0.0,
        ..Sides::default()
    };
    let round = Grade::new(footprint).sides;
    // At the toe, where the 1 in 2 fill side meets the flat ground (20
    // units out), the rounded one stands a little above the ground.
    let toe_sharp = sharp.graded(10.0, 20.0, 20.0);
    let toe_round = round.graded(10.0, 20.0, 20.0);
    assert_eq!(toe_sharp, 10.0);
    assert!(toe_round > 10.0 && toe_round < 10.0 + ROUNDING / 4.0 + 1e-4);
    // On the pad's edge it's exactly at the design.
    assert_eq!(round.graded(10.0, 0.0, 20.0), 20.0);
    let _ = (data, placement);
}
