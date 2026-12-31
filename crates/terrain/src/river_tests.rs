use super::*;
use axcenity_core::NO_WATER;

/// A 257-sample terrain, 2 units between samples, 100 units of height,
/// falling along +X by `fall` units for every unit across, with a bump
/// `bump` units high (0 for none) across it at x = 40, and its middle at
/// world Y 50.
fn valley(fall: f32, bump: f32) -> (TerrainData, Placement) {
    let mut data = TerrainData::flat(257, 257, 0.0).unwrap();
    let placement = Placement {
        position: Vec3::ZERO,
        size: Vec3::new(512.0, 100.0, 512.0),
    };
    let (size_x, size_z) = data.size();
    let heights = data.heights_mut_in(SampleRect::new(0, 0, size_x, size_z));
    for z in 0..size_z {
        for x in 0..size_x {
            let world_x = x as f32 * 2.0 - 256.0;
            let hump = bump * (-((world_x - 40.0) / 12.0).powi(2)).exp();
            heights[z * size_x + x] = placement.height_of(50.0 - world_x * fall + hump);
        }
    }
    (data, placement)
}

fn ground(data: &TerrainData, placement: &Placement, x: f32, z: f32) -> f32 {
    placement.ground_y(data, x, z).unwrap()
}

/// The painted water's level over world (`x`, `z`), world Y.
fn water(data: &TerrainData, placement: &Placement, x: f32, z: f32) -> Option<f32> {
    let grid = placement.to_grid(data, x, z);
    data.water_at(grid.x as usize, grid.y as usize)
        .map(|level| placement.world_y(level))
}

/// A river straight along X, its width even.
/// Every edge between a cell with water and one without is where the
/// water meets the ground: both its corners are at least as high as the
/// water (to 0.05 units, under 2 cm), so no edge of the water's mesh
/// shows as a step.
fn assert_waterline_on_the_ground(data: &TerrainData, placement: &Placement, flood: Option<f32>) {
    let (size_x, size_z) = data.size();
    let level = |x: usize, z: usize| {
        data.water_at(x, z)
            .map(|level| placement.world_y(level))
            .or(flood)
    };
    let ground = |x: usize, z: usize| placement.world_y(data.heights()[z * size_x + x]);
    for z in 0..size_z - 1 {
        for x in 0..size_x - 1 {
            let Some(wet) = data.water_at(x, z).map(|l| placement.world_y(l)) else {
                continue;
            };
            // Each neighbour, and the two corners it shares with this cell.
            let sides = [
                (x.wrapping_sub(1), z, (x, z), (x, z + 1)),
                (x + 1, z, (x + 1, z), (x + 1, z + 1)),
                (x, z.wrapping_sub(1), (x, z), (x + 1, z)),
                (x, z + 1, (x, z + 1), (x + 1, z + 1)),
            ];
            for (nx, nz, a, b) in sides {
                if nx >= size_x - 1 || nz >= size_z - 1 {
                    continue;
                }
                if level(nx, nz).is_some() {
                    continue;
                }
                let low = ground(a.0, a.1).min(ground(b.0, b.1));
                assert!(
                    low >= wet - 0.05,
                    "the water at cell ({x}, {z}), {wet}, ends over ground {low} beside ({nx}, {nz}): a step shows"
                );
            }
        }
    }
}

/// The width these tests' rivers are (the default until 2026-12-30): the
/// shapes they check are measured at it.
const WIDE: f32 = 14.0;

fn straight(from: f32, to: f32) -> River {
    River {
        wander: 0.0,
        width: WIDE,
        ..River::new(vec![Vec2::new(from, 0.0), Vec2::new(to, 0.0)])
    }
}

/// A straight river at the default width.
fn stream(from: f32, to: f32) -> River {
    River {
        width: RIVER_WIDTH,
        ..straight(from, to)
    }
}

#[test]
fn a_river_down_a_slope_is_dug_in_with_water_that_falls_smoothly() {
    for river in [straight(-150.0, 150.0), stream(-150.0, 150.0)] {
        down_a_slope(river);
    }
}

fn down_a_slope(river: River) {
    let (mut data, placement) = valley(0.05, 0.0);
    let before = data.clone();
    let planned = plan(&data, &placement, &river);
    let applied = apply(&mut data, &placement, &river);
    assert_eq!(planned, applied, "the preview is what's made");
    assert!(!applied.reversed);
    assert!(applied.ground.cut > 0.0);
    assert!(applied.fall > 10.0, "{}", applied.fall);
    let mut last = f32::INFINITY;
    for x in (-130..=130).step_by(2) {
        let x = x as f32;
        let level = water(&data, &placement, x, 0.0).expect("water down the middle");
        // Below the old ground, by about the bank's height.
        let old = ground(&before, &placement, x, 0.0);
        assert!(
            level < old && level > old - 1.5,
            "water at {x}: {level}, ground {old}"
        );
        // The bed is under it, deepest in the middle, once past where it
        // fades in at its source.
        let bed = ground(&data, &placement, x, 0.0);
        // (Past where it fades in and short of where it runs out, and the
        // couple of cells its banks are blended over.)
        let blend = 4.0;
        if x > -150.0 + SOURCE_WIDTHS * river.width + blend
            && x < 150.0 - END_WIDTHS * river.width - blend
        {
            // At the default width the channel's sides and their blend
            // leave its middle 1.7 deep of the 2.5 asked for (0.6 m in a
            // stream 3 m across): a bed, if not the full depth.
            let least = if river.width < WIDE {
                1.5
            } else {
                river.depth - 0.3
            };
            assert!(
                level - bed > least && level - bed < river.depth + 0.3,
                "bed at {x}: {bed}, water {level}, width {}",
                river.width
            );
        }
        // It never rises downstream, and falls a cell's worth at most from
        // cell to cell (no steps).
        assert!(level <= last + 1e-4, "water rises at {x}");
        assert!(last == f32::INFINITY || last - level < 0.25, "step at {x}");
        last = level;
    }
    // Shallower towards the banks, and dry at their top.
    let bed = |z: f32| ground(&data, &placement, 0.0, z);
    assert!(bed(0.0) < bed(4.0) && bed(4.0) < bed(6.5));
    assert!(water(&data, &placement, 0.0, 9.0).is_none());
    // Far away nothing changed, nor well past its ends: it closes there.
    for (x, z) in [(0.0, 60.0), (-200.0, 0.0), (200.0, 0.0)] {
        assert_eq!(
            ground(&before, &placement, x, z),
            ground(&data, &placement, x, z),
            "at ({x}, {z})"
        );
    }
}

#[test]
fn the_curve_runs_smoothly_through_every_clicked_point() {
    let points = [
        Vec2::new(0.0, 0.0),
        Vec2::new(40.0, 0.0),
        Vec2::new(40.0, 40.0),
        Vec2::new(90.0, 50.0),
    ];
    let line = curve(&points, 0.5);
    for point in points {
        let nearest = line
            .iter()
            .map(|p| p.distance(point))
            .fold(f32::INFINITY, f32::min);
        assert!(nearest < 1e-3, "{point} is on the curve");
    }
    // No corners: it turns a little from step to step, even at the
    // square corner between the second and third points.
    for three in line.windows(3) {
        let (a, b) = (three[1] - three[0], three[2] - three[1]);
        let turn = a.perp_dot(b).atan2(a.dot(b)).abs();
        assert!(turn < 0.2, "turns {turn} at {}", three[1]);
    }
    // And it stays near the points rather than looping out.
    assert!(
        line.iter()
            .all(|p| p.x > -5.0 && p.x < 95.0 && p.y > -10.0 && p.y < 55.0)
    );
}

#[test]
fn round_a_bend_the_outside_is_deep_and_steep_the_inside_shelves() {
    let (mut data, placement) = valley(0.02, 0.0);
    // Half a circle 40 units across round (0, 0), bulging to +Z.
    let line: Vec<Vec2> = (0..=8)
        .map(|i| {
            let angle = std::f32::consts::PI * i as f32 / 8.0;
            Vec2::new(-40.0 * angle.cos(), 40.0 * angle.sin())
        })
        .collect();
    let river = River {
        wander: 0.0,
        width: WIDE,
        ..River::new(line)
    };
    apply(&mut data, &placement, &river);
    // Blended over several cells: walking along a bank, its height
    // changes smoothly, with no sawtooth where it runs across the grid.
    for radius in [31.0, 33.0, 35.0, 45.0, 47.0, 49.0] {
        let along: Vec<f32> = (0..=300)
            .map(|i| {
                let angle = std::f32::consts::PI * (0.25 + 0.5 * i as f32 / 300.0);
                ground(
                    &data,
                    &placement,
                    -radius * angle.cos(),
                    radius * angle.sin(),
                )
            })
            .collect();
        let rough = along
            .windows(3)
            .map(|y| (y[0] - 2.0 * y[1] + y[2]).abs())
            .fold(0.0f32, f32::max);
        assert!(
            rough < 0.03,
            "a sawtooth {rough} at {radius} from the bend's middle"
        );
    }
    assert_waterline_on_the_ground(&data, &placement, None);
    let bed = |z: f32| ground(&data, &placement, 0.0, z);
    // At the top of the bend +Z is the outside.
    for offset in [2.0, 4.0] {
        assert!(
            bed(40.0 + offset) < bed(40.0 - offset) - 0.1,
            "outside {} inside {} at {offset}",
            bed(40.0 + offset),
            bed(40.0 - offset)
        );
    }
}

#[test]
fn it_fades_in_at_its_source_and_its_width_wanders() {
    let (data, placement) = valley(0.05, 0.0);
    let even = plan(&data, &placement, &straight(-150.0, 150.0));
    let n = even.halves.len();
    let source = even.halves[0];
    let middle = even.halves[n / 2];
    assert!(
        source < middle * 0.45,
        "a spring, not a full river: {source}, middle {middle}"
    );
    // A rounded start, not a long spike: one width on, it's most of the
    // way open (2026-12-29 review).
    let one_width = ((WIDE / 300.0) * (n - 1) as f32).round() as usize;
    assert!(
        even.halves[one_width] > middle * 0.7,
        "{} at one width, middle {middle}",
        even.halves[one_width]
    );
    // Its first stretch is a damp groove; water shows a little way on.
    let (mut dug, placement) = (data.clone(), placement);
    write(&mut dug, &even);
    assert!(water(&dug, &placement, -148.0, 0.0).is_none());
    assert!(water(&dug, &placement, -120.0, 0.0).is_some());
    let beyond = (n * 3 / 10)..(n * 7 / 10);
    let spread = |halves: &[f32]| {
        let part = &halves[beyond.clone()];
        part.iter().fold(0.0f32, |a, &b| a.max(b))
            - part.iter().fold(f32::INFINITY, |a, &b| a.min(b))
    };
    assert!(spread(&even.halves) < 1e-3);
    let wandering = plan(
        &data,
        &placement,
        &River::new(vec![Vec2::new(-150.0, 0.0), Vec2::new(150.0, 0.0)]),
    );
    let by = spread(&wandering.halves);
    assert!(by > 0.3 && by < RIVER_WIDTH * WANDER * 1.01, "{by}");
}

#[test]
fn reaching_a_lake_it_spreads_into_it_and_stops_at_its_level() {
    let (mut data, placement) = valley(0.05, 0.0);
    let before = data.clone();
    // The terrain's flood stands at 45: over the land past x = 100.
    let river = River {
        flood: Some(45.0),
        ..straight(-150.0, 150.0)
    };
    let planned = apply(&mut data, &placement, &river);
    // No bank is built up out of the lake.
    for x in (104..=160).step_by(4) {
        for z in (-30..=30).step_by(2) {
            let (x, z) = (x as f32, z as f32);
            let (old, new) = (
                ground(&before, &placement, x, z),
                ground(&data, &placement, x, z),
            );
            assert!(new <= old + 1e-3, "built up at ({x}, {z}): {old} -> {new}");
        }
    }
    assert_eq!(planned.mouth, Some(45.0));
    assert!(planned.surface.iter().all(|p| p.y >= 45.0 - 1e-4));
    let n = planned.halves.len();
    assert!(planned.halves[n - 1] > planned.halves[n / 2] * 1.5);
    assert_waterline_on_the_ground(&data, &placement, Some(45.0));
    // No water of its own over the lake: what it paints there is at the
    // lake's own level (not drawn, but its water beside it meets it).
    assert!(water(&data, &placement, 140.0, 0.0).is_none_or(|level| (level - 45.0).abs() < 1e-3));
    assert!(water(&data, &placement, 0.0, 0.0).is_some());
    // It comes down to the lake's level as it reaches it: no step where
    // the two meet.
    let levels: Vec<(f32, f32)> = (0..=150)
        .filter_map(|x| water(&data, &placement, x as f32, 0.0).map(|w| (x as f32, w)))
        .collect();
    let meets = levels
        .windows(2)
        .find(|pair| pair[1].1 <= 45.0 + 1e-3)
        .expect("its water reaches the lake's level");
    assert!(
        meets[0].1 - 45.0 < 0.15,
        "{:?} then {:?}",
        meets[0],
        meets[1]
    );
}

#[test]
fn its_edge_is_painted_round_the_waterline_but_not_in_the_deep() {
    let (mut data, placement) = valley(0.05, 0.0);
    let river = River {
        edge: Some(1),
        ..straight(-150.0, 150.0)
    };
    let planned = apply(&mut data, &placement, &river);
    assert!(planned.paint.len() > 100, "{}", planned.paint.len());
    let layer_at = |x: f32, z: f32| {
        let grid = placement.to_grid(&data, x, z).round();
        let (size_x, _) = data.size();
        data.paint()[grid.y as usize * size_x + grid.x as usize][1]
    };
    // Nothing down the deep middle, nor far off on the land.
    assert_eq!(layer_at(0.0, 0.0), 0);
    assert_eq!(layer_at(0.0, 40.0), 0);
    // Somewhere along the edge, both sides.
    let edge = |side: f32| {
        (-100..100)
            .step_by(2)
            .any(|x| layer_at(x as f32, side * 7.0) > 0)
    };
    assert!(edge(1.0) && edge(-1.0));
}

/// Stones lie in small spots along the edge (a few samples here and
/// there, never the whole band), and where the edge meets the grass it
/// does so at different places along the river, not along one line.
#[test]
fn stones_lie_in_spots_along_the_edge_and_its_top_wanders() {
    let (mut data, placement) = valley(0.05, 0.0);
    let river = River {
        edge: Some(1),
        stones: Some(2),
        ..straight(-150.0, 150.0)
    };
    let planned = apply(&mut data, &placement, &river);
    let stony = planned.paint.iter().filter(|(_, w)| w[2] > 40).count();
    let edged = planned.paint.iter().filter(|(_, w)| w[1] > 40).count();
    assert!(stony > 10, "{stony} stony samples");
    assert!(stony * 3 < edged, "{stony} stony, {edged} edged");
    // How far out from the water the edge reaches over this flat land, at
    // each x along one side: it varies, by a sample (2 units) or more.
    let (size_x, _) = data.size();
    let reaches: Vec<f32> = (-100..100)
        .step_by(4)
        .filter_map(|x| {
            (0..30)
                .map(|step| 7.0 + step as f32 * 0.5)
                .filter(|&z| {
                    let grid = placement.to_grid(&data, x as f32, z).round();
                    data.paint()[grid.y as usize * size_x + grid.x as usize][1] > 40
                })
                .reduce(f32::max)
        })
        .collect();
    let (low, high) = reaches
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), &r| {
            (l.min(r), h.max(r))
        });
    assert!(
        reaches.len() > 20 && high - low >= 2.0,
        "{low} to {high} over {}",
        reaches.len()
    );
}

#[test]
fn a_river_drawn_uphill_still_runs_downhill() {
    let (data, placement) = valley(0.05, 0.0);
    let down = plan(&data, &placement, &straight(-100.0, 100.0));
    let up = plan(&data, &placement, &straight(100.0, -100.0));
    assert!(up.reversed && !down.reversed);
    assert!((up.fall - down.fall).abs() < 1e-3);
    assert_eq!(up.ground.changes.len(), down.ground.changes.len());
}

#[test]
fn a_river_cuts_through_a_rise_instead_of_climbing_it() {
    // A ridge 8 units high across the slope at x = 40.
    let (mut data, placement) = valley(0.05, 8.0);
    let before = data.clone();
    apply(&mut data, &placement, &straight(-120.0, 120.0));
    let upstream = water(&data, &placement, 20.0, 0.0).unwrap();
    let over = water(&data, &placement, 40.0, 0.0).unwrap();
    let downstream = water(&data, &placement, 60.0, 0.0).unwrap();
    assert!(upstream >= over && over >= downstream);
    // The ridge was cut well down to let it through.
    let cut = ground(&before, &placement, 40.0, 0.0) - ground(&data, &placement, 40.0, 0.0);
    assert!(cut > 8.0, "{cut}");
}

#[test]
fn where_the_land_beside_is_lower_the_banks_are_built_up() {
    // Across a slope falling to -Z, so the land on the low side is below
    // the water: the river stays on a bank, not spilling out.
    let (mut data, placement) = valley(0.0, 0.0);
    let (size_x, size_z) = data.size();
    let heights = data.heights_mut_in(SampleRect::new(0, 0, size_x, size_z));
    for z in 0..size_z {
        let world_z = z as f32 * 2.0 - 256.0;
        for x in 0..size_x {
            heights[z * size_x + x] = placement.height_of(50.0 + world_z * 0.2);
        }
    }
    let before = data.clone();
    let planned = apply(&mut data, &placement, &straight(-80.0, 80.0));
    assert!(planned.ground.fill > 0.0);
    let level = water(&data, &placement, 0.0, 0.0).unwrap();
    // The low side's bank top is at least as high as the water.
    let bank = ground(&data, &placement, 0.0, -8.0);
    assert!(bank >= level, "bank {bank}, water {level}");
    assert!(bank > ground(&before, &placement, 0.0, -8.0));
    // No water outside the channel.
    assert!(water(&data, &placement, 0.0, -12.0).is_none());
}

#[test]
fn too_short_a_line_or_one_off_the_terrain_does_nothing() {
    let (data, placement) = valley(0.05, 0.0);
    assert!(!plan(&data, &placement, &straight(0.0, 1.0)).any());
    assert!(!plan(&data, &placement, &River::new(vec![Vec2::ZERO])).any());
    assert!(!plan(&data, &placement, &straight(900.0, 1200.0)).any());
    assert_eq!(data.water().iter().filter(|&&w| w != NO_WATER).count(), 0);
}

/// Sinks a round hollow `depth` deep and `r` across round (`x`, 0).
fn hollow(data: &mut TerrainData, placement: &Placement, x: f32, r: f32, depth: f32) {
    let (size_x, size_z) = data.size();
    let heights = data.heights_mut_in(SampleRect::new(0, 0, size_x, size_z));
    for gz in 0..size_z {
        for gx in 0..size_x {
            let (wx, wz) = (gx as f32 * 2.0 - 256.0, gz as f32 * 2.0 - 256.0);
            let d = ((wx - x).powi(2) + wz.powi(2)).sqrt() / r;
            if d < 1.0 {
                let sink = depth * 0.5 * (1.0 + (d * std::f32::consts::PI).cos());
                heights[gz * size_x + gx] -= sink / placement.size.y;
            }
        }
    }
}

/// Paints a lake at world Y `level` over the cells round (`x`, `z`), `r`
/// units across each way, where the ground is under it.
fn paint_lake(data: &mut TerrainData, placement: &Placement, x: f32, z: f32, r: f32, level: f32) {
    let (size_x, size_z) = data.size();
    let height = placement.height_of(level);
    let grounds: Vec<f32> = data.heights().to_vec();
    let water = data.water_mut_in(SampleRect::new(0, 0, size_x, size_z));
    for gz in 0..size_z - 1 {
        for gx in 0..size_x - 1 {
            let (wx, wz) = (gx as f32 * 2.0 - 256.0 + 1.0, gz as f32 * 2.0 - 256.0 + 1.0);
            if (wx - x).abs() <= r && (wz - z).abs() <= r && grounds[gz * size_x + gx] < height {
                water[gz * size_x + gx] = height;
            }
        }
    }
}

/// Out of a lake, or into one, a river keeps its full width (spreading a
/// little at the lake) and its water meets the lake's at the lake's level:
/// no spring narrowing to a thread at the shore (coordinator 2026-12-29,
/// from the layout thread's walk: a river drawn into a painted lake higher
/// than its other end ran out of it as a spring).
#[test]
fn out_of_a_lake_it_starts_at_full_width_and_at_the_lakes_level() {
    let (mut data, placement) = valley(0.05, 0.0);
    // A lake in a hollow 6 deep round x = -130, at Y 55: its downhill
    // rim stands about half a unit over it.
    hollow(&mut data, &placement, -130.0, 16.0, 6.0);
    paint_lake(&mut data, &placement, -130.0, 0.0, 20.0, 55.0);
    // Drawn from the far end into the lake: it runs out of it.
    let river = straight(150.0, -130.0);
    let planned = apply(&mut data, &placement, &river);
    assert_eq!(planned.head, Some(55.0));
    assert!(planned.reversed, "it runs from the lake");
    let n = planned.halves.len();
    let middle = planned.halves[n / 2];
    assert!(
        planned.halves[0] >= middle,
        "full width at the lake: {} against {middle}",
        planned.halves[0]
    );
    // A mouth in the lake's shore, not the lake spreading out along it
    // (2026-12-30 beginner's walk).
    assert!(
        planned.halves[0] <= middle * HEAD_SPREAD * 1.05,
        "{} against {middle}",
        planned.halves[0]
    );
    assert!(
        (planned.surface[0].y - 55.0).abs() < 1e-3,
        "{:?}",
        planned.surface[0]
    );
    assert!(planned.surface.iter().all(|p| p.y <= 55.0 + 1e-3));
    // Along its middle the water has no step where it leaves the lake.
    let levels: Vec<f32> = (-130..=0)
        .filter_map(|x| water(&data, &placement, x as f32, 0.0))
        .collect();
    assert!(levels.len() > 100, "{}", levels.len());
    for pair in levels.windows(2) {
        assert!((pair[0] - pair[1]).abs() < 0.15, "{pair:?}");
    }
}

/// An end drawn to the shore of a lake, not into it, joins it too.
#[test]
fn an_end_beside_a_lake_joins_it() {
    let (mut data, placement) = valley(0.05, 0.0);
    // A lake past x = 110 at Y 44, low on the slope.
    paint_lake(&mut data, &placement, 140.0, 0.0, 30.0, 44.0);
    let shore = (50.0 - 44.0) / 0.05;
    let river = straight(-150.0, shore - 4.0);
    let planned = plan(&data, &placement, &river);
    assert_eq!(planned.mouth, Some(44.0));
    let n = planned.halves.len();
    assert!(planned.halves[n - 1] > planned.halves[n / 2] * 1.3);
}

/// A river drawn into another one keeps its width to the join, and its
/// water comes down to the other's level there.
#[test]
fn a_river_drawn_into_another_meets_it_at_its_level() {
    let (mut data, placement) = valley(0.05, 0.0);
    // The main river runs down the slope along z = 0.
    let main = apply(&mut data, &placement, &straight(-150.0, 150.0));
    let level_at = |x: f32| water(&data, &placement, x, 0.0).unwrap();
    let joined = level_at(40.0);
    // A side stream comes in from the side, its end on the main river.
    let side = River {
        wander: 0.0,
        ..River::new(vec![Vec2::new(-20.0, 90.0), Vec2::new(40.0, 2.0)])
    };
    let planned = plan(&data, &placement, &side);
    assert!(main.surface.len() > 10);
    let mouth = planned.mouth.expect("it runs into the main river");
    assert!((mouth - joined).abs() < 0.3, "{mouth} against {joined}");
    let n = planned.halves.len();
    assert!(
        planned.halves[n - 1] >= planned.halves[n / 2],
        "{:?}",
        &planned.halves[n - 5..]
    );
    let end = planned.surface[n - 1];
    assert!((end.y - mouth).abs() < 1e-3, "{end:?} against {mouth}");
}

/// A short river on flat ground still has a bed and water: its spring and
/// its end take shares of its length (2026-12-30 beginner's walk: one 12
/// long dug nothing).
#[test]
fn a_short_river_on_flat_ground_still_has_a_bed_and_water() {
    let (data, placement) = valley(0.0, 0.0);
    let planned = plan(&data, &placement, &straight(-6.0, 6.0));
    assert!(planned.ground.cut > 20.0, "{}", planned.ground.cut);
    assert!(!planned.water.is_empty());
}

/// Ending on dry land it runs out, narrower and shallower, not in a round
/// pool as wide as the river.
#[test]
fn ending_on_dry_land_it_narrows_and_runs_out() {
    let (data, placement) = valley(0.05, 0.0);
    let planned = plan(&data, &placement, &straight(-150.0, 150.0));
    let n = planned.halves.len();
    let middle = planned.halves[n / 2];
    let last = planned.halves[n - 1];
    assert!(
        last < middle * (END_NARROW + 0.1),
        "{last} against {middle}"
    );
}
