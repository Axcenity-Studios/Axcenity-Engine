use super::*;
use crate::{ClassName, SampleRect, World};

/// A flat terrain `samples` a side, its ground at height 0.5.
fn flat(samples: usize) -> TerrainData {
    TerrainData::flat(samples, samples, 0.5).unwrap()
}

/// World Y from a height: a terrain 10 units high from Y 0.
fn world_y(height: f32) -> f32 {
    height * 10.0
}

/// Paints water in the cells of `rect`, its level (0 to 1) from `level`.
fn paint(data: &mut TerrainData, rect: SampleRect, level: impl Fn(usize, usize) -> f32) {
    let (size_x, _) = data.size();
    let water = data.water_mut_in(rect);
    for z in rect.z0..rect.z1 {
        for x in rect.x0..rect.x1 {
            water[z * size_x + x] = level(x, z);
        }
    }
}

#[test]
fn a_pond_is_as_wide_as_it_is_and_keeps_only_ripples() {
    let mut data = flat(129);
    // 20 cells across, a cell every 2 units: 40 units.
    paint(&mut data, SampleRect::new(40, 40, 60, 60), |_, _| 0.52);
    let shapes = shapes(&data, None, world_y, 2.0);
    let pond = shapes.painted((1, 1)).expect("the pond is in chunk (1, 1)");
    assert!((36.0..=46.0).contains(&pond.width), "{pond:?}");
    assert!(!pond.flows(), "still water doesn't flow");
    assert!(pond.share() < 0.15, "{}", pond.share());
    assert_eq!(shapes.painted((3, 3)), None, "no water there");
    assert_eq!(shapes.flood((1, 1)), None, "no flood");
}

#[test]
fn a_flood_that_runs_off_the_terrain_is_open_water() {
    // A 1025-sample terrain is read every few samples: the low half is
    // under the flood all the way to the edge.
    let size = 1025;
    let mut heights = vec![0.8; size * size];
    for z in 0..size {
        for x in 0..size / 2 {
            heights[z * size + x] = 0.1;
        }
    }
    let paint = vec![[0; crate::MAX_TERRAIN_LAYERS]; size * size];
    let data = TerrainData::from_parts(size, size, heights, paint).unwrap();
    let shapes = shapes(&data, Some(5.0), world_y, 1.0);
    let sea = shapes.flood((0, 10)).expect("the low half is flooded");
    assert!(sea.width >= OPEN_WATER, "{sea:?}");
    assert_eq!(sea.share(), 1.0);
    assert_eq!(shapes.flood((30, 10)), None, "the high half is dry");
}

#[test]
fn a_sloping_river_flows_down_it_and_its_waves_follow() {
    let mut data = flat(129);
    // 6 cells wide along X, falling 2 units over 100.
    paint(&mut data, SampleRect::new(10, 60, 110, 66), |x, _| {
        0.7 - 0.2 * (x - 10) as f32 / 100.0
    });
    let shapes = shapes(&data, None, world_y, 2.0);
    let river = shapes
        .painted((2, 1))
        .expect("the river crosses chunk (2, 1)");
    assert!(river.width < 20.0, "{river:?}");
    assert!(
        river.flow[0] > 0.2 && river.flow[1].abs() < 0.05,
        "{river:?}"
    );
    let waves = SizedWaves {
        height: 0.25,
        length: 12.0,
        direction: 1.0,
        current: [0.0, 0.0],
    };
    let all = Follows {
        waves: true,
        direction: true,
        current: true,
    };
    let fitted = river.waves(all, waves);
    assert!(fitted.height < 0.02, "{fitted:?}");
    assert_eq!(fitted.length, SHORTEST_WAVE);
    assert!(
        fitted.direction.abs() < 0.05,
        "they roll downstream: {fitted:?}"
    );
    assert_eq!(fitted.current, river.flow);
    // A setting the user changed is kept.
    let kept = river.waves(Follows::default(), waves);
    assert_eq!(kept, waves);
}

#[test]
fn only_a_terrains_default_wave_settings_follow_its_waters_size() {
    let mut world = World::new();
    let id = world.create(ClassName::Terrain).unwrap();
    let all = Follows::of(world.get(id).unwrap());
    assert!(all.waves && all.direction && all.current);
    world
        .set_property(id, "WaveHeight", Value::Number(0.6))
        .unwrap();
    world
        .set_property(
            id,
            "WaterCurrent",
            Value::Vector3(crate::Vector3::new(1.0, 0.0, 0.0)),
        )
        .unwrap();
    let some = Follows::of(world.get(id).unwrap());
    assert!(!some.waves && some.direction && !some.current);
}
