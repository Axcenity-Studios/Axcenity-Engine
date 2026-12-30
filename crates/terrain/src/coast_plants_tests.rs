use super::*;
use crate::Placement;
use crate::coast::{self, Coast, Shore};
use crate::coast_rocks::{cliff_rocks, lay_soil};
use axcenity_core::TerrainData;
use glam::Vec2;

/// Flat (world X and Z) distance from `a` to `b`.
fn flat(a: Vec3, b: Vec3) -> f32 {
    Vec2::new(a.x - b.x, a.z - b.z).length()
}

/// A 20-unit cliff along x = -4 over a sea at 6 (as the coast rocks'
/// tests), its rocks stood and the soil laid.
fn cliff() -> (TerrainData, Placement, Vec<CoastRock>) {
    let mut data = TerrainData::flat(257, 257, 0.0).unwrap();
    let placement = Placement {
        position: Vec3::new(0.0, -20.0, 0.0),
        size: Vec3::new(256.0, 64.0, 256.0),
    };
    let all = data.bounds();
    let heights = data.heights_mut_in(all);
    for z in 0..257 {
        for x in 0..257 {
            let y = 2.0 + ((x as f32 - 108.0) * 0.25).clamp(0.0, 10.0);
            heights[z * 257 + x] = (y + 20.0) / 64.0;
        }
    }
    let line = vec![
        Vec2::new(-4.0, -60.0),
        Vec2::new(-4.0, 0.0),
        Vec2::new(-4.0, 60.0),
    ];
    let mut made = Coast::new(line, Shore::Cliff, 6.0);
    made.height = 20.0;
    let planned = coast::apply(&mut data, &placement, &made);
    let rocks = cliff_rocks(&data, &placement, &made, &planned);
    lay_soil(&mut data, &placement, &rocks, made.water);
    (data, placement, rocks)
}

#[test]
fn plants_grow_along_the_soils_edge_over_the_top_blocks_and_on_some_ledges() {
    let (data, placement, rocks) = cliff();
    let ground = |x: f32, z: f32| placement.ground_y(&data, x, z);
    let plants = lip_plants(&rocks, ground);
    let tops: Vec<_> = rocks.iter().filter(|r| r.place == RockPlace::Top).collect();
    let on_tops: Vec<_> = plants
        .iter()
        .filter(|p| {
            tops.iter()
                .any(|r| flat(p.foot, r.middle) < r.size.x.max(r.size.z) && p.foot.y > r.top())
        })
        .collect();
    // A plant every few units along the cliff's 100 or so.
    assert!(on_tops.len() >= 25, "{}", on_tops.len());
    for plant in &on_tops {
        // On the laid soil, not floating or buried.
        let ground = placement
            .ground_y(&data, plant.foot.x, plant.foot.z)
            .unwrap();
        assert!((plant.foot.y - ground).abs() < 0.8, "{plant:?} {ground}");
    }
    // Some lean well out over the lip, the rest stand nearly upright.
    let over = on_tops.iter().filter(|p| p.lean > 30.0).count();
    assert!(over >= 3 && over < on_tops.len(), "{over}");
    // Mostly grass, some sedge and shrubs.
    let grass = plants.iter().filter(|p| p.kind == LipKind::Grass).count();
    assert!(grass * 3 >= plants.len() && grass < plants.len(), "{grass}");
    // A few on ledges, none inside a block.
    let ledges = plants.len() - on_tops.len();
    assert!(
        ledges >= 2,
        "{ledges} of {} lower",
        rocks.iter().filter(|r| r.place == RockPlace::Lower).count()
    );
    for plant in &plants {
        let lifted = plant.foot + Vec3::Y * 0.4;
        assert!(!rocks.iter().any(|r| r.holds(lifted)), "{plant:?}");
    }
    assert_eq!(plants, lip_plants(&rocks, ground));
}
