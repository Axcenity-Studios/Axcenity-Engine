//! Queries keep each part's own state between them until the part changes
//! (Shield Phase 11: reading a dozen properties by name for every part near
//! every character's ray was 40% of a Strict host's frame at 64 players).
//! What they find is what a query reading every part afresh finds, however
//! the parts change, whatever carries them and whatever groups say.

use axcenity_assets::Assets;
use axcenity_core::{ClassName, CollisionGroups, InstanceId, PartType, Value, Vector3, World};

use super::*;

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

fn part(world: &mut World, parent: InstanceId, at: Vector3) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(parent)).unwrap();
    for (name, value) in [
        ("Position", Value::Vector3(at)),
        ("Size", Value::Vector3(Vector3::new(4.0, 4.0, 4.0))),
        ("Anchored", Value::Bool(true)),
    ] {
        world.set_property(id, name, value).unwrap();
    }
    id
}

/// The same query on a thread of its own, whose bounds are new and so
/// read every part afresh.
fn afresh<T: Send>(query: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| scope.spawn(query).join().unwrap())
}

#[test]
fn queries_keeping_parts_states_find_what_reading_them_afresh_does() {
    let assets = Assets::default();
    for seed in 0..6u64 {
        let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let mut world = World::new();
        let mut groups = CollisionGroups::default();
        groups.register("Ghosts").unwrap();
        groups.set_collidable("Ghosts", "Default", false).unwrap();
        world.set_collision_groups(groups);
        let workspace = world.workspace();
        // A character with an Inventory holding two Tools, one in hand.
        let character = world.create(ClassName::Model).unwrap();
        world.set_parent(character, Some(workspace)).unwrap();
        let inventory = world.create(ClassName::Inventory).unwrap();
        world.set_parent(inventory, Some(character)).unwrap();
        let tools: Vec<InstanceId> = (0..2)
            .map(|_| {
                let tool = world.create(ClassName::Tool).unwrap();
                world.set_parent(tool, Some(inventory)).unwrap();
                tool
            })
            .collect();
        let union = world.create(ClassName::UnionOperation).unwrap();
        world.set_parent(union, Some(workspace)).unwrap();
        let parents = [workspace, workspace, workspace, tools[0], tools[1], union];
        let parts: Vec<InstanceId> = (0..120)
            .map(|n| part(&mut world, parents[n % parents.len()], dice.point(30.0)))
            .collect();
        for round in 0..400 {
            for _ in 0..dice.below(4) {
                let id = parts[dice.below(parts.len())];
                let _ = match dice.below(12) {
                    0 | 1 => world.set_property(id, "Position", Value::Vector3(dice.point(30.0))),
                    2 => world.set_property(
                        id,
                        "Size",
                        Value::Vector3(Vector3::new(
                            dice.number(0.5, 8.0),
                            dice.number(0.5, 8.0),
                            dice.number(0.5, 8.0),
                        )),
                    ),
                    3 => world.set_property(
                        id,
                        "Shape",
                        Value::PartType(
                            [
                                PartType::Block,
                                PartType::Ball,
                                PartType::Cylinder,
                                PartType::Wedge,
                            ][dice.below(4)],
                        ),
                    ),
                    4 => world.set_property(id, "CanCollide", Value::Bool(dice.below(2) == 0)),
                    5 => world.set_property(id, "CanQuery", Value::Bool(dice.below(2) == 0)),
                    6 => world.set_property(
                        id,
                        "CollisionGroup",
                        Value::String(["Default", "Ghosts"][dice.below(2)].into()),
                    ),
                    7 => world.set_property(
                        id,
                        "Orientation",
                        Value::Vector3(Vector3::new(0.0, dice.number(0.0, 90.0), 0.0)),
                    ),
                    8 => world.set_property(id, "Anchored", Value::Bool(dice.below(2) == 0)),
                    // The other Tool in hand, or none: no part changes.
                    9 => world.set_property(
                        inventory,
                        "Equipped",
                        Value::Instance([None, Some(tools[0]), Some(tools[1])][dice.below(3)]),
                    ),
                    // Groups that collide, or not, with nothing else changed.
                    10 => {
                        let collide = dice.below(2) == 0;
                        world
                            .collision_groups_mut()
                            .set_collidable("Ghosts", "Default", collide)
                            .map_err(|_| axcenity_core::PropertyError::Stale)
                    }
                    _ => world
                        .set_parent(id, Some(parents[dice.below(parents.len())]))
                        .map_err(|_| axcenity_core::PropertyError::Stale),
                };
            }
            for _ in 0..3 {
                let origin = dice.point(40.0);
                let direction = dice.point(60.0);
                let params = QueryParams {
                    collision_group: [None, Some("Default".to_string())][dice.below(2)].clone(),
                    respect_can_collide: dice.below(2) == 0,
                    respect_can_query: dice.below(2) == 0,
                    ..QueryParams::default()
                };
                let found = raycast(&world, &assets, origin, direction, &params);
                assert_eq!(
                    found,
                    afresh(|| raycast(&world, &assets, origin, direction, &params)),
                    "seed {seed} round {round}: a ray from {origin:?} along {direction:?}"
                );
            }
            let center = dice.point(30.0);
            let radius = dice.number(1.0, 15.0);
            let params = QueryParams::default();
            assert_eq!(
                parts_in_radius(&world, &assets, center, radius, &params),
                afresh(|| parts_in_radius(&world, &assets, center, radius, &params)),
                "seed {seed} round {round}: parts within {radius} of {center:?}"
            );
        }
    }
}
