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

#[test]
fn rocks_stand_in_groups_along_a_cliffs_top_and_up_its_face_leaning_out_over_the_water() {
    let (data, placement, made, planned) = cliff(20.0);
    let rocks = cliff_rocks(&data, &placement, &made, &planned);
    let crest: Vec<_> = rocks
        .iter()
        .filter(|r| r.place == RockPlace::Crest)
        .collect();
    let face: Vec<_> = rocks
        .iter()
        .filter(|r| r.place == RockPlace::Face)
        .collect();
    // 120 long: about one every 4.5 on its top where they gather, fewer on
    // its face, none past its ends.
    assert!(crest.len() >= 12 && crest.len() <= 27, "{}", crest.len());
    assert!(
        !face.is_empty() && face.len() < crest.len(),
        "{}",
        face.len()
    );
    for rock in &rocks {
        assert!(rock.middle.z.abs() < 60.0, "{rock:?}");
        // The water is -X here.
        assert!(rock.facing.x < -0.99, "{rock:?}");
        let ground = placement
            .ground_y(&data, rock.middle.x, rock.middle.z)
            .unwrap();
        match rock.place {
            RockPlace::Crest => {
                // Leaning out, standing on the land at its top (as high
                // over the water as a cliff that gets rocks, its foot
                // sunk into the ground).
                assert!(rock.lean >= CREST_LEAN[0] && rock.lean <= 26.0, "{rock:?}");
                assert!(rock.middle.y > WATER + LEAST_RISE, "{rock:?}");
                let foot = rock.middle - rock.up() * rock.size.y * 0.5;
                let under = placement.ground_y(&data, foot.x, foot.z).unwrap();
                assert!(foot.y < under, "{rock:?} {under}");
                // Its top out over the face, past where its foot stands.
                let tip = rock.middle + rock.up() * rock.size.y * 0.5;
                assert!(tip.x < foot.x, "{rock:?}");
            }
            RockPlace::Face => {
                assert!(
                    rock.middle.y > WATER + 1.0 && rock.middle.y < WATER + 20.0,
                    "{rock:?}"
                );
                // Partly in the face: the ground at its middle within its
                // height of it.
                assert!(
                    (ground - rock.middle.y).abs() < rock.size.y,
                    "{rock:?} {ground}"
                );
            }
        }
        assert!(rock.size.y >= 1.5 && rock.size.y <= 12.0, "{rock:?}");
    }
    // Groups: some gaps along its top wider than two spacings.
    let mut zs: Vec<f32> = crest.iter().map(|r| r.middle.z).collect();
    zs.sort_by(f32::total_cmp);
    assert!(
        zs.windows(2).any(|p| p[1] - p[0] > 2.0 * CREST_EVERY),
        "{zs:?}"
    );
    // The same every time.
    assert_eq!(rocks, cliff_rocks(&data, &placement, &made, &planned));
}

#[test]
fn a_rock_is_turned_to_face_the_water_and_its_top_leans_that_way() {
    let rock = CoastRock {
        place: RockPlace::Crest,
        middle: Vec3::ZERO,
        facing: Vec2::new(-1.0, 0.0),
        lean: 20.0,
        size: Vec3::ONE,
        pick: 0,
    };
    let turn = rock.orientation();
    // -Z toward -X is a turn of 90 about Y; leaned out is pitched down.
    assert!((turn.y - 90.0).abs() < 1e-3, "{turn:?}");
    assert!((turn.x + 20.0).abs() < 1e-3, "{turn:?}");
    let up = rock.up();
    assert!(up.x < -0.3 && up.y > 0.9, "{up:?}");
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
