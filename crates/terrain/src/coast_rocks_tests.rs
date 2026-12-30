use super::*;
use crate::coast::{self, Coast, Shore};
use axcenity_core::TerrainData;

/// Sea floor at 2 for x < -20, rising to land at 12 by x = 20 (as the
/// coast tests' shore), water at 6.
fn shore_ground() -> (TerrainData, Placement) {
    let mut data = TerrainData::flat(257, 257, 0.0).unwrap();
    let placement = Placement {
        position: Vec3::new(0.0, -20.0, 0.0),
        size: Vec3::new(256.0, 64.0, 256.0),
    };
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..257 {
        for x in 0..257 {
            let world_x = x as f32 - 128.0;
            let y = 2.0 + ((world_x + 20.0) * 0.25).clamp(0.0, 10.0);
            heights[z * 257 + x] = (y + 20.0) / 64.0;
        }
    }
    (data, placement)
}

const WATER: f32 = 6.0;

fn cliff(height: f32) -> (TerrainData, Placement, Coast, coast::CoastPlan) {
    let (mut data, placement) = shore_ground();
    let line = vec![
        Vec2::new(-4.0, -60.0),
        Vec2::new(-4.0, 0.0),
        Vec2::new(-4.0, 60.0),
    ];
    let mut made = Coast::new(line, Shore::Cliff, WATER);
    made.height = height;
    let planned = coast::apply(&mut data, &placement, &made);
    (data, placement, made, planned)
}

fn blocks(rocks: &[CoastRock]) -> Vec<&CoastRock> {
    rocks
        .iter()
        .filter(|r| matches!(r.place, RockPlace::Top | RockPlace::Lower))
        .collect()
}

#[test]
fn fins_build_a_cliffs_face_its_whole_height_from_its_top_down_to_the_water() {
    let (data, placement, made, planned) = cliff(20.0);
    let rocks = cliff_rocks(&data, &placement, &made, &planned);
    let tops: Vec<_> = rocks.iter().filter(|r| r.place == RockPlace::Top).collect();
    assert!(tops.len() >= 10, "{}", tops.len());
    let ground = |x: f32, z: f32| placement.ground_y(&data, x, z).unwrap();
    for rock in &rocks {
        assert!(rock.middle.z.abs() < 60.0, "{rock:?}");
        // The water is -X here.
        assert!(rock.facing.x < -0.99, "{rock:?}");
    }
    // Each top just under the land's edge, never over it.
    for rock in &tops {
        // (Away from its ends, which come down to the water.)
        if rock.middle.z.abs() < 40.0 {
            let land = (-40..120)
                .map(|i| ground(i as f32 * 0.25, rock.middle.z))
                .fold(f32::MIN, f32::max);
            assert!(
                rock.top() < land && rock.top() > land - 4.0,
                "{rock:?} {land}"
            );
        }
        assert_eq!(rock.lean, 0.0);
    }
    // Over most of the face, from just over the water to under its top,
    // the face stands inside a block.
    let (mut covered, mut all) = (0, 0);
    for z in (-50..=50).step_by(2) {
        let z = z as f32;
        let mut y = WATER + 1.0;
        while y < ground(30.0, z) - 3.0 {
            // The face at this height: the first ground over `y` going
            // inland.
            let Some(face) = (-160..160)
                .map(|i| i as f32 * 0.25)
                .find(|&x| ground(x, z) >= y)
            else {
                break;
            };
            all += 1;
            let inside = blocks(&rocks).iter().any(|r| {
                let d = Vec2::new(face - r.middle.x, z - r.middle.z);
                d.dot(r.facing.perp()).abs() <= r.size.x * 0.5
                    && d.dot(r.facing).abs() <= r.size.z * 0.5
                    && (y - r.middle.y).abs() <= r.size.y * 0.5
            });
            covered += usize::from(inside);
            y += 2.0;
        }
    }
    assert!(covered * 10 >= all * 9, "{covered} of {all}");
    // A wet block along the waterline in front of many columns, and
    // slabs fallen on the strips of beach in front of the rest.
    let feet: Vec<_> = rocks
        .iter()
        .filter(|r| r.place == RockPlace::Foot)
        .collect();
    assert!(
        feet.len() * 3 >= tops.len(),
        "{} {}",
        feet.len(),
        tops.len()
    );
    let slabs = rocks
        .iter()
        .filter(|r| r.place == RockPlace::Rubble && r.size.y < r.size.x * 0.4)
        .count();
    assert!(slabs >= 3, "{slabs}");
    for foot in feet {
        assert_eq!(foot.stone, WET_STONE);
        assert!(foot.top() > WATER && foot.top() < WATER + 3.0, "{foot:?}");
    }
    // Narrow and wide columns.
    let widths = tops.iter().map(|r| r.size.x);
    let (narrowest, widest) = widths.fold((f32::MAX, 0.0f32), |(a, b), w| (a.min(w), b.max(w)));
    assert!(widest > narrowest * 1.8, "{narrowest} {widest}");
    // Fins, not stacked blocks: most tops run down the face's whole
    // height to just over the wet band, a few from a break across part way
    // up (the piece under it, standing out, a ledge); every one cut out of
    // its box (its joints and its front at least: a stone wedged across
    // a narrow recess's top has no more).
    for rock in blocks(&rocks) {
        assert!(rock.cuts.len() >= 3, "{rock:?}");
    }
    let fins: Vec<_> = tops.iter().filter(|r| r.size.y > 3.0).collect();
    let whole = fins
        .iter()
        .filter(|r| r.middle.y - r.size.y * 0.5 < WATER + 3.0)
        .count();
    assert!(
        whole * 3 >= fins.len() * 2,
        "{whole} of {} ({} tops)",
        fins.len(),
        tops.len()
    );
    let ledges = rocks.iter().filter(|r| r.place == RockPlace::Lower).count();
    assert!(ledges >= 1 && ledges * 2 < tops.len(), "{ledges}");
    // Some fins stand out, some are set back into recesses: their fronts
    // a little under the top lie over a unit apart.
    let fronts: Vec<f32> = tops
        .iter()
        .filter(|r| r.middle.z.abs() < 40.0)
        .filter_map(|r| {
            let y = r.top() - 2.0;
            (-80..80)
                .map(|i| i as f32 * 0.25)
                .find(|&x| r.holds(Vec3::new(x, y, r.middle.z)))
        })
        .collect();
    let (nearest, furthest) = fronts
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    assert!(furthest - nearest > 1.0, "{fronts:?}");
    // The colour drifts from grey to tan along it: several stones, the
    // next top's never far from this one's.
    let mut stones: Vec<usize> = tops.iter().map(|r| r.stone).collect();
    for pair in stones.windows(2) {
        assert!(pair[0].abs_diff(pair[1]) <= 2, "{stones:?}");
    }
    stones.sort();
    stones.dedup();
    assert!(stones.len() >= 3, "{stones:?}");
    // The soil at one level along each run of tops, over every top in
    // it, and a run's tops within TOP_RUN of each other; bare only where
    // the cliff comes down to the water, at its ends.
    let bare: Vec<_> = tops.iter().filter(|r| r.soil == BARE).collect();
    assert!(
        !bare.is_empty() && bare.iter().all(|r| r.middle.z.abs() > 40.0),
        "{bare:?}"
    );
    for rock in tops.iter().filter(|r| r.soil != BARE) {
        assert!(rock.soil >= rock.top() + SOIL_OVER - 1e-4, "{rock:?}");
        assert!(
            rock.soil <= rock.top() + SOIL_OVER + TOP_RUN + 0.5,
            "{rock:?}"
        );
    }
    // (Away from its ends, which come down to the water.)
    let middle: Vec<_> = tops.iter().filter(|r| r.middle.z.abs() < 40.0).collect();
    let runs = middle
        .windows(2)
        .filter(|pair| pair[0].soil != pair[1].soil)
        .count()
        + 1;
    assert!(runs * 3 <= middle.len(), "{runs} runs of {}", middle.len());
    // A run is one stone.
    for pair in tops.windows(2) {
        assert!(
            pair[0].soil != pair[1].soil || pair[0].soil == BARE || pair[0].stone == pair[1].stone
        );
    }
    // The same every time.
    assert_eq!(rocks, cliff_rocks(&data, &placement, &made, &planned));
}

#[test]
fn a_low_cliffs_face_gets_as_many_blocks_as_a_high_ones() {
    let count = |height: f32| {
        let (data, placement, made, planned) = cliff(height);
        blocks(&cliff_rocks(&data, &placement, &made, &planned)).len()
    };
    let (low, high) = (count(12.0), count(20.0));
    assert!(low * 10 >= high * 8, "{low} and {high}");
}

#[test]
fn the_soil_is_laid_over_the_top_blocks_to_a_ragged_edge_and_eased_back_to_the_land() {
    let (mut data, placement, made, planned) = cliff(20.0);
    let rocks = cliff_rocks(&data, &placement, &made, &planned);
    let before = data.clone();
    assert!(lay_soil(&mut data, &placement, &rocks, WATER).is_some());
    let ground = |data: &TerrainData, p: Vec2| placement.ground_y(data, p.x, p.y).unwrap();
    let highest_soil = rocks
        .iter()
        .filter(|r| r.place == RockPlace::Top && r.soil != BARE)
        .map(|r| r.top() + SOIL_OVER + r.size.x * 0.5 * r.roll.to_radians().sin().abs())
        .fold(f32::MIN, f32::max);
    let mut showing = 0;
    for rock in rocks
        .iter()
        .filter(|r| r.place == RockPlace::Top && r.soil != BARE)
    {
        let middle = Vec2::new(rock.middle.x, rock.middle.z);
        // Toward its back: soil on it.
        let back = middle - rock.facing * rock.size.z * 0.3;
        let on = ground(&data, back);
        // (Or a taller neighbour's, where they overlap.)
        assert!(
            on > rock.top() && on <= highest_soil + 0.05,
            "{rock:?} {on}"
        );
        // At its very front, here and there under its top: rock showing.
        let front = middle + rock.facing * (rock.size.z * 0.5 - 0.5);
        // (Or cut out of the terrain: the rock's the surface there.)
        showing += usize::from(
            placement
                .ground_y(&data, front.x, front.y)
                .is_none_or(|g| g < rock.top()),
        );
    }
    assert!(showing > 0);
    // Cells that would hang as a wall of soil down a rock's front or side
    // cut out, and only beside the rocks.
    let (size_x, _) = data.size();
    let holes: Vec<usize> = (0..data.holes().len())
        .filter(|&i| data.holes()[i])
        .collect();
    assert!(!holes.is_empty());
    for i in holes {
        let p = placement.to_world_xz(
            &data,
            Vec2::new((i % size_x) as f32 + 0.5, (i / size_x) as f32 + 0.5),
        );
        assert!(
            rocks
                .iter()
                .any(|r| (p - Vec2::new(r.middle.x, r.middle.z)).length() < r.size.x.max(r.size.z)),
            "{p}"
        );
    }
    // Away from the blocks, the land is untouched; next to them it's only
    // lowered.
    for z in (-56..56).step_by(4) {
        for x in [-30.0f32, 0.0, 10.0, 30.0, 60.0] {
            let p = Vec2::new(x, z as f32);
            let covered = rocks.iter().any(|r| {
                r.place == RockPlace::Top
                    && (p - Vec2::new(r.middle.x, r.middle.z)).length()
                        < r.size.x.max(r.size.z) * 0.75
            });
            if !covered {
                assert!(ground(&data, p) <= ground(&before, p) + 1e-3, "{p}");
            }
        }
    }
    assert!(
        (ground(&data, Vec2::new(60.0, 0.0)) - ground(&before, Vec2::new(60.0, 0.0))).abs() < 1e-3
    );
}

#[test]
fn the_soil_slopes_from_a_higher_top_block_over_a_lower_neighbour_with_no_step() {
    // Two top blocks side by side facing -X, their tops 1.5 apart, on flat
    // land at 10.
    let mut data = TerrainData::flat(129, 129, 0.5).unwrap();
    let placement = Placement {
        position: Vec3::new(0.0, -10.0, 0.0),
        size: Vec3::new(128.0, 40.0, 128.0),
    };
    let block = |z: f32, top: f32| CoastRock {
        place: RockPlace::Top,
        middle: Vec3::new(0.0, top - 3.0, z),
        facing: Vec2::new(-1.0, 0.0),
        turn: 0.0,
        lean: 0.0,
        roll: 0.0,
        size: Vec3::new(12.0, 6.0, 10.0),
        cuts: Vec::new(),
        stone: 0,
        soil: 0.0,
    };
    let rocks = [block(-6.0, 11.0), block(6.0, 9.5)];
    assert!(lay_soil(&mut data, &placement, &rocks, WATER).is_some());
    // Across both, well back from their fronts: no step a character
    // would stop at (one of 1.5 did, as one of 2 on a coast).
    let ground = |z: f32| placement.ground_y(&data, 3.0, z).unwrap();
    let mut last = ground(-10.0);
    assert!((last - 11.0 - SOIL_OVER).abs() < 1e-2, "{last}");
    for i in 1..=40 {
        let here = ground(-10.0 + i as f32 * 0.5);
        assert!(
            (here - last).abs() < 0.25,
            "{} {last} {here}",
            -10.0 + i as f32 * 0.5
        );
        assert!(
            here > 9.5,
            "under the lower top at {}",
            -10.0 + i as f32 * 0.5
        );
        last = here;
    }
}

#[test]
fn the_soils_edge_over_a_top_block_runs_straight_back_from_its_front() {
    // One top block facing -X, its top at 11, on flat land at 10.
    let mut data = TerrainData::flat(129, 129, 0.5).unwrap();
    let placement = Placement {
        position: Vec3::new(0.0, -10.0, 0.0),
        size: Vec3::new(128.0, 40.0, 128.0),
    };
    let rocks = [CoastRock {
        place: RockPlace::Top,
        middle: Vec3::new(0.0, 8.0, 0.0),
        facing: Vec2::new(-1.0, 0.0),
        turn: 0.0,
        lean: 0.0,
        roll: 0.0,
        size: Vec3::new(30.0, 6.0, 10.0),
        cuts: Vec::new(),
        stone: 0,
        soil: 0.0,
    }];
    assert!(lay_soil(&mut data, &placement, &rocks, WATER).is_some());
    // Along each line in from its front, the rock shows and then the soil
    // starts and goes on: none standing alone in front of the rock (one
    // held a character up).
    let heights = data.heights();
    for z in -14..=14 {
        let at = |x: i32| placement.world_y(heights[((z + 64) * 129 + x + 64) as usize]);
        let soiled: Vec<bool> = (-5..=4).map(|x| at(x) > 11.2).collect();
        let first = soiled.iter().position(|&s| s).unwrap_or(soiled.len());
        assert!(soiled[first..].iter().all(|&s| s), "z {z}: {soiled:?}");
    }
}

#[test]
fn a_rock_is_turned_to_face_the_water_and_leaned_and_rolled() {
    let rock = CoastRock {
        place: RockPlace::Lower,
        middle: Vec3::ZERO,
        facing: Vec2::new(-1.0, 0.0),
        turn: 5.0,
        lean: 4.0,
        roll: -3.0,
        size: Vec3::ONE,
        cuts: Vec::new(),
        stone: 0,
        soil: 0.0,
    };
    let turn = rock.orientation();
    // -Z toward -X is a turn of 90 about Y, and its own 5 more.
    assert!((turn.y - 95.0).abs() < 1e-3, "{turn:?}");
    assert!((turn.x + 4.0).abs() < 1e-3, "{turn:?}");
    assert!((turn.z + 3.0).abs() < 1e-3, "{turn:?}");
}

#[test]
fn a_beach_or_a_low_cliff_gets_no_rocks() {
    let (mut data, placement) = shore_ground();
    let line = vec![Vec2::new(-4.0, -60.0), Vec2::new(-4.0, 60.0)];
    let beach = Coast::new(line, Shore::Beach, WATER);
    let planned = coast::apply(&mut data, &placement, &beach);
    assert!(cliff_rocks(&data, &placement, &beach, &planned).is_empty());
    let (data, placement, made, planned) = cliff(2.0);
    assert!(cliff_rocks(&data, &placement, &made, &planned).is_empty());
}

#[test]
fn soil_along_a_faces_edge_lies_level_over_its_top_and_is_cut_under_it_in_front() {
    let (mut data, placement, made, planned) = cliff(20.0);
    let rocks = cliff_rocks(&data, &placement, &made, &planned);
    // A straight edge along the cliff's top, its soil edge a metre back
    // here and right at the front there.
    let top = rocks
        .iter()
        .filter(|r| r.place == RockPlace::Top)
        .map(|r| r.top())
        .fold(f32::MIN, f32::max);
    // The face's front stands on the coast's line.
    let front = -4.0;
    let edge: Vec<SoilEdge> = (0..60)
        .map(|k| SoilEdge {
            at: Vec3::new(front, top, -30.0 + k as f32),
            out: Vec2::new(-1.0, 0.0),
            lip: if k < 30 { 1.0 } else { 0.0 },
            beyond: match k {
                0 => Vec2::new(0.0, -1.0),
                59 => Vec2::new(0.0, 1.0),
                _ => Vec2::ZERO,
            },
        })
        .collect();
    let land = data.clone();
    assert!(lay_soil_along(&mut data, &placement, &edge, &rocks, WATER).is_some());
    let ground = |data: &TerrainData, x: f32, z: f32| placement.ground_y(data, x, z).unwrap();
    for z in [-20.0, -5.0, 10.0, 25.0] {
        // Just behind the soil's edge: one level over the top, easing
        // from there to the land (lower here: the shaped ground slopes
        // down behind a cliff), never with a step.
        let lip = if z < 0.0 { 1.0 } else { 0.0 };
        let at = ground(&data, front + lip + 0.5, z);
        assert!((at - (top + SOIL_OVER)).abs() < 0.1, "{z} {at}");
        let mut last = at;
        for back in 1..30 {
            let x = front + lip + 0.5 + back as f32;
            let on = ground(&data, x, z);
            assert!((on - last).abs() < 0.45, "{z} {back} {last} {on}");
            // Past where it eases from the top, built up over the land
            // behind, never dug into it.
            if back > 6 {
                assert!(on >= ground(&land, x, z) - 1e-3, "{z} {back} {on}");
            }
            last = on;
        }
    }
    // In front of the soil's edge, under the top (the rock rolls over
    // there; a cell cut out is fine too).
    let under = placement.ground_y(&data, front + 0.2, -20.0);
    assert!(under.is_none_or(|y| y <= top - 1.0), "{under:?}");
}

#[test]
fn soil_along_a_faces_edge_leaves_higher_land_past_its_end_as_it_is() {
    let (mut data, placement, made, planned) = cliff(20.0);
    let rocks = cliff_rocks(&data, &placement, &made, &planned);
    let top = rocks
        .iter()
        .filter(|r| r.place == RockPlace::Top)
        .map(|r| r.top())
        .fold(f32::MIN, f32::max);
    // An edge that ends at Z 0, and an earlier, higher cliff's top past
    // its end, from Z 8 on, out to just behind this one's front.
    let front = -4.0;
    let edge: Vec<SoilEdge> = (0..30)
        .map(|k| SoilEdge {
            at: Vec3::new(front, top, -29.0 + k as f32),
            out: Vec2::new(-1.0, 0.0),
            lip: 0.5,
            beyond: match k {
                0 => Vec2::new(0.0, -1.0),
                29 => Vec2::new(0.0, 1.0),
                _ => Vec2::ZERO,
            },
        })
        .collect();
    let (size_x, size_z) = data.size();
    let high = placement.height_of(top + 12.0);
    let mut raised = Vec::new();
    for z in 0..size_z {
        for x in 0..size_x {
            let at = placement.to_world_xz(&data, Vec2::new(x as f32, z as f32));
            if at.y >= 8.0 && at.x >= front + 1.0 {
                raised.push(z * size_x + x);
            }
        }
    }
    let heights = data.heights_mut_in(SampleRect::new(0, 0, size_x, size_z));
    for &i in &raised {
        heights[i] = high;
    }
    let land = data.clone();
    lay_soil_along(&mut data, &placement, &edge, &rocks, WATER);
    let ground = |data: &TerrainData, x: f32, z: f32| placement.ground_y(data, x, z).unwrap();
    for z in [12.0, 20.0, 30.0] {
        for x in [front + 1.5, front + 3.0, front + 8.0, front + 20.0] {
            let (was, now) = (ground(&land, x, z), ground(&data, x, z));
            assert!(now >= was - 0.05, "{x} {z}: {was} -> {now}");
        }
    }
}

#[test]
fn soil_along_a_faces_edge_rises_to_higher_land_behind_a_dip_with_no_bank() {
    let (mut data, placement, made, planned) = cliff(20.0);
    let rocks = cliff_rocks(&data, &placement, &made, &planned);
    let top = rocks
        .iter()
        .filter(|r| r.place == RockPlace::Top)
        .map(|r| r.top())
        .fold(f32::MIN, f32::max);
    let front = -4.0;
    let edge: Vec<SoilEdge> = (0..60)
        .map(|k| SoilEdge {
            at: Vec3::new(front, top, -30.0 + k as f32),
            out: Vec2::new(-1.0, 0.0),
            lip: 0.5,
            beyond: match k {
                0 => Vec2::new(0.0, -1.0),
                59 => Vec2::new(0.0, 1.0),
                _ => Vec2::ZERO,
            },
        })
        .collect();
    // A dip 3 under the top from 8 to 18 behind it, and land 3 over it
    // from there on.
    let (size_x, size_z) = data.size();
    let mut set = Vec::new();
    for z in 0..size_z {
        for x in 0..size_x {
            let at = placement.to_world_xz(&data, Vec2::new(x as f32, z as f32));
            let back = at.x - front;
            if back >= 8.0 {
                let y = if back < 18.0 { top - 3.0 } else { top + 3.0 };
                set.push((z * size_x + x, placement.height_of(y)));
            }
        }
    }
    let heights = data.heights_mut_in(SampleRect::new(0, 0, size_x, size_z));
    for (i, h) in set {
        heights[i] = h;
    }
    lay_soil_along(&mut data, &placement, &edge, &rocks, WATER);
    let ground = |x: f32, z: f32| placement.ground_y(&data, x, z).unwrap();
    for z in [-20.0, 0.0, 20.0] {
        let mut last = ground(front + 1.0, z);
        for back in 2..30 {
            let on = ground(front + back as f32, z);
            assert!((on - last).abs() < 0.6, "{z} {back}: {last} -> {on}");
            last = on;
        }
    }
}

#[test]
fn the_cliffs_paint_comes_off_the_ground_along_its_top_but_not_further_back() {
    let mut data = TerrainData::flat(129, 129, 0.5).unwrap();
    let placement = Placement {
        position: Vec3::ZERO,
        size: Vec3::new(128.0, 64.0, 128.0),
    };
    let all = data.bounds();
    for weights in data.paint_mut_in(all) {
        weights[2] = 200;
    }
    // A straight top along X at z = 0, facing -Z, its soil's edge 1 back.
    let edge: Vec<SoilEdge> = (0..40)
        .map(|i| SoilEdge {
            at: Vec3::new(-12.0 + 0.6 * i as f32, 10.0, 0.0),
            out: Vec2::new(0.0, -1.0),
            lip: 1.0,
            beyond: match i {
                0 => Vec2::new(-1.0, 0.0),
                39 => Vec2::new(1.0, 0.0),
                _ => Vec2::ZERO,
            },
        })
        .collect();
    assert!(clear_rim_paint(&mut data, &placement, &edge, 2).is_some());
    let rock_at = |x: f32, z: f32| {
        let g = placement.to_grid(&data, x, z);
        data.paint()[g.y.round() as usize * 129 + g.x.round() as usize][2]
    };
    // Off the ground from in front of the top to past the soil's edge.
    for z in [-1.0, 0.0, 1.0, 2.0, 3.0, 4.0] {
        assert_eq!(rock_at(0.0, z), 0, "{z}");
    }
    // Kept further back, further out and past the edge's ends.
    assert_eq!(rock_at(0.0, 6.0), 200);
    assert_eq!(rock_at(0.0, -3.0), 200);
    assert_eq!(rock_at(20.0, 2.0), 200);
    assert_eq!(clear_rim_paint(&mut data, &placement, &edge, 99), None);
}

#[test]
fn soil_fills_the_corner_where_a_faces_edge_steps_back_but_not_in_front_of_it() {
    let mut data = TerrainData::flat(129, 129, 0.0).unwrap();
    let placement = Placement {
        position: Vec3::ZERO,
        size: Vec3::new(128.0, 64.0, 128.0),
    };
    // Ground low, at the face's foot, everywhere.
    let low = placement.height_of(2.0);
    let all = data.bounds();
    for h in data.heights_mut_in(all) {
        *h = low;
    }
    // A top along X at z = 0 to x = 0, then stepping 4 seaward (-Z) along
    // the face's front, then on along X at z = -4: stations 2 apart down
    // the step, where the edge turns.
    let station = |x: f32, z: f32| SoilEdge {
        at: Vec3::new(x, 10.0, z),
        out: Vec2::new(0.0, -1.0),
        lip: 0.5,
        beyond: Vec2::ZERO,
    };
    let mut edge: Vec<SoilEdge> = (0..20)
        .map(|i| station(-12.0 + 0.6 * i as f32, 0.0))
        .collect();
    edge.extend([station(0.0, -1.0), station(0.0, -2.0), station(0.0, -3.0)]);
    edge.extend((0..20).map(|i| station(0.6 * i as f32, -4.0)));
    edge[0].beyond = Vec2::new(-1.0, 0.0);
    let last = edge.len() - 1;
    edge[last].beyond = Vec2::new(1.0, 0.0);
    lay_soil_along(&mut data, &placement, &edge, &[], 0.0);
    let ground = |x: f32, z: f32| placement.ground_y(&data, x, z).unwrap();
    // In the corner, beside the step but behind the edge along z = -4:
    // soil at the top's level, not a slot down to the foot.
    for (x, z) in [(2.0, -1.0), (3.0, -2.0), (1.5, 0.0)] {
        assert!(
            (ground(x, z) - (10.0 + SOIL_OVER)).abs() < 0.3,
            "{x} {z}: {}",
            ground(x, z)
        );
    }
    // Seaward of the edge along z = 0: left at the foot.
    assert!(ground(-6.0, -3.0) < 2.5, "{}", ground(-6.0, -3.0));
}

#[test]
fn soil_right_behind_the_edge_stays_up_to_the_turf_where_the_top_steps_down() {
    let mut data = TerrainData::flat(129, 129, 0.0).unwrap();
    let placement = Placement {
        position: Vec3::ZERO,
        size: Vec3::new(128.0, 64.0, 128.0),
    };
    // Land lower than the top behind it.
    let low = placement.height_of(5.0);
    let all = data.bounds();
    for h in data.heights_mut_in(all) {
        *h = low;
    }
    // A top along X at z = 0 facing -Z, stepping down 1.5 at x = 0.
    let mut edge: Vec<SoilEdge> = (0..40)
        .map(|i| {
            let x = -12.0 + 0.6 * i as f32;
            SoilEdge {
                at: Vec3::new(x, if x < 0.0 { 10.0 } else { 8.5 }, 0.0),
                out: Vec2::new(0.0, -1.0),
                lip: 0.5,
                beyond: Vec2::ZERO,
            }
        })
        .collect();
    edge[0].beyond = Vec2::new(-1.0, 0.0);
    edge[39].beyond = Vec2::new(1.0, 0.0);
    lay_soil_along(&mut data, &placement, &edge, &[], 0.0);
    let ground = |x: f32, z: f32| placement.ground_y(&data, x, z).unwrap();
    // Each side of the step, from the soil's edge to 3 behind it: up to
    // its own top's soil, where the turf over the edge lies.
    for back in [1.0, 2.0, 3.0] {
        let z = 0.5 + back;
        assert!(
            ground(-2.0, z) > 10.0 + SOIL_OVER - 0.15,
            "{back}: {}",
            ground(-2.0, z)
        );
        assert!(
            ground(2.0, z) > 8.5 + SOIL_OVER - 0.15,
            "{back}: {}",
            ground(2.0, z)
        );
    }
}
