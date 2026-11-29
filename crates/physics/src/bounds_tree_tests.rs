//! Queries through the ball tree (PI-17) find what walking every part does,
//! however the parts move, grow and come and go between them.

use axcenity_assets::Assets;
use axcenity_core::{CFrame, ClassName, InstanceId, Value, Vector3, World};

use super::*;

fn part(world: &mut World, position: Vector3, size: Vector3) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    world
        .set_property(id, "Position", Value::Vector3(position))
        .unwrap();
    world
        .set_property(id, "Size", Value::Vector3(size))
        .unwrap();
    world
        .set_property(id, "Anchored", Value::Bool(true))
        .unwrap();
    id
}

struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % n
    }

    fn number(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.below(10_000) as f32 / 10_000.0
    }

    fn point(&mut self, size: f32) -> Vector3 {
        Vector3::new(
            self.number(-size, size),
            self.number(-size, size),
            self.number(-size, size),
        )
    }
}

/// The same ray walking every part: a rewound ray never uses the tree.
fn walked(world: &World, assets: &Assets, origin: Vector3, direction: Vector3) -> Option<RayHit> {
    raycast_rewound(
        world,
        assets,
        origin,
        direction,
        &QueryParams::default(),
        &|_| None,
    )
}

/// The same overlap on a thread of its own, whose bounds are new and so
/// walk every part.
fn walked_radius(world: &World, assets: &Assets, center: Vector3, radius: f32) -> Vec<InstanceId> {
    std::thread::scope(|scope| {
        scope
            .spawn(|| parts_in_radius(world, assets, center, radius, &QueryParams::default()))
            .join()
            .unwrap()
    })
}

#[test]
fn rays_and_overlaps_through_the_tree_match_walking_every_part() {
    let assets = Assets::default();
    for seed in 0..6u64 {
        let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let mut world = World::new();
        let mut parts: Vec<InstanceId> = (0..300)
            .map(|_| {
                let (at, size) = (dice.point(60.0), dice.point(4.0));
                part(
                    &mut world,
                    at,
                    Vector3::new(size.x.abs() + 0.5, size.y.abs() + 0.5, size.z.abs() + 0.5),
                )
            })
            .collect();
        for round in 0..300 {
            // Between queries: parts move (near and far), grow, are taken
            // out of queries, and now and then one comes or goes.
            for _ in 0..dice.below(4) {
                let id = parts[dice.below(parts.len())];
                let _ = match dice.below(10) {
                    0..=4 => world.set_property(id, "Position", Value::Vector3(dice.point(80.0))),
                    5 | 6 => world.set_property(
                        id,
                        "Size",
                        Value::Vector3(Vector3::new(
                            dice.number(0.5, 20.0),
                            dice.number(0.5, 3.0),
                            dice.number(0.5, 20.0),
                        )),
                    ),
                    7 => world.set_property(id, "CanQuery", Value::Bool(dice.below(2) == 0)),
                    8 if round % 25 == 0 => {
                        parts.push(part(
                            &mut world,
                            dice.point(60.0),
                            Vector3::new(2.0, 2.0, 2.0),
                        ));
                        Ok(())
                    }
                    9 if round % 25 == 0 => world
                        .destroy(id)
                        .map_err(|_| axcenity_core::PropertyError::Stale),
                    _ => Ok(()),
                };
            }
            // Several queries a round, so the tree is built and kept.
            for _ in 0..3 {
                let origin = dice.point(90.0);
                let direction = match dice.below(3) {
                    0 => Vector3::new(0.0, -dice.number(1.0, 200.0), 0.0),
                    1 => dice.point(150.0),
                    _ => dice.point(6.0),
                };
                let params = QueryParams::default();
                assert_eq!(
                    raycast(&world, &assets, origin, direction, &params),
                    walked(&world, &assets, origin, direction),
                    "seed {seed} round {round}: a ray from {origin:?} along {direction:?}"
                );
            }
            let center = dice.point(70.0);
            let radius = dice.number(0.5, 25.0);
            assert_eq!(
                parts_in_radius(&world, &assets, center, radius, &QueryParams::default()),
                walked_radius(&world, &assets, center, radius),
                "seed {seed} round {round}: parts within {radius} of {center:?}"
            );
            let cframe = CFrame {
                position: dice.point(60.0),
                ..CFrame::IDENTITY
            };
            let size = Vector3::new(
                dice.number(1.0, 30.0),
                dice.number(1.0, 30.0),
                dice.number(1.0, 30.0),
            );
            let in_box = std::thread::scope(|scope| {
                scope
                    .spawn(|| parts_in_box(&world, &assets, cframe, size, &QueryParams::default()))
                    .join()
                    .unwrap()
            });
            assert_eq!(
                parts_in_box(&world, &assets, cframe, size, &QueryParams::default()),
                in_box,
                "seed {seed} round {round}: parts in a box"
            );
        }
    }
}
