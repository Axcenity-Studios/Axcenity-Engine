//! The sync looking only at the parts the World says were revised (PI-17)
//! finds everything that looking at every part does.

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use super::*;

fn part(world: &mut World, position: Vector3, anchored: bool) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    world
        .set_property(id, "Position", Value::Vector3(position))
        .unwrap();
    world
        .set_property(id, "Anchored", Value::Bool(anchored))
        .unwrap();
    id
}

#[test]
fn a_still_world_looks_only_at_what_changed() {
    let mut world = World::new();
    for i in 0..2_000 {
        let (x, z) = ((i % 50) as f32 * 6.0, (i / 50) as f32 * 6.0);
        part(&mut world, Vector3::new(x, 0.0, z), true);
    }
    let turned = part(&mut world, Vector3::new(0.0, 20.0, 0.0), true);
    let mut physics = Physics::new();
    physics.step(&mut world, STEP_SECONDS);
    physics.step(&mut world, STEP_SECONDS);
    for frame in 0..10 {
        let y = 21.0 + frame as f32;
        world
            .set_property(
                turned,
                "Position",
                Value::Vector3(Vector3::new(0.0, y, 0.0)),
            )
            .unwrap();
        physics.step(&mut world, STEP_SECONDS);
        let stats = physics.sync_stats();
        assert_eq!(stats.parts_looked, 1, "only the moved part");
        assert_eq!(stats.parts_read, 1);
        assert!(!stats.full_sync);
    }
    // Nothing changed: nothing looked at.
    physics.step(&mut world, STEP_SECONDS);
    assert_eq!(physics.sync_stats().parts_looked, 0);
}

#[test]
fn a_tree_change_looks_at_every_part_as_before() {
    let mut world = World::new();
    for i in 0..100 {
        part(&mut world, Vector3::new(i as f32 * 6.0, 0.0, 0.0), true);
    }
    let mut physics = Physics::new();
    physics.step(&mut world, STEP_SECONDS);
    part(&mut world, Vector3::new(0.0, 30.0, 0.0), true);
    physics.step(&mut world, STEP_SECONDS);
    assert_eq!(physics.sync_stats().parts_looked, 100);
}

/// A small random source, the same on every machine.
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
        low + (high - low) * self.below(1_000) as f32 / 1_000.0
    }
}

/// One edit a script could make, the same in both worlds.
fn edit(dice: &mut Dice, worlds: [&mut World; 2], parts: &mut Vec<InstanceId>) {
    let id = parts[dice.below(parts.len())];
    let choice = dice.below(12);
    let position = Vector3::new(
        dice.number(-40.0, 40.0),
        dice.number(0.0, 30.0),
        dice.number(-40.0, 40.0),
    );
    let size = Vector3::new(
        dice.number(1.0, 6.0),
        dice.number(1.0, 6.0),
        dice.number(1.0, 6.0),
    );
    let flag = dice.below(2) == 0;
    let mut made = Vec::new();
    for world in worlds {
        match choice {
            0..=2 => {
                let _ = world.set_property(id, "Position", Value::Vector3(position));
            }
            3 => {
                let _ = world.set_property(id, "Anchored", Value::Bool(flag));
            }
            4 => {
                let _ = world.set_property(id, "Size", Value::Vector3(size));
            }
            5 => {
                let _ = world.set_property(id, "CanCollide", Value::Bool(flag));
            }
            6 => {
                let _ = world.set_property(
                    id,
                    "AssemblyLinearVelocity",
                    Value::Vector3(Vector3::new(0.0, 10.0, 0.0)),
                );
            }
            7 => {
                let _ = world.set_property(id, "Transparency", Value::Number(0.5));
                let _ = world.set_name(id, "Seen");
            }
            8 => {
                let _ = world.set_attribute(id, "Speed", Some(Value::Number(2.0)));
                let _ = world.add_tag(id, "Hot");
            }
            9 => {
                let at = parts[dice_free(id, parts)];
                let weld = world.create(ClassName::WeldConstraint).unwrap();
                let _ = world.set_property(weld, "Part0", Value::Instance(Some(id)));
                let _ = world.set_property(weld, "Part1", Value::Instance(Some(at)));
                let _ = world.set_parent(weld, Some(id));
            }
            10 => {
                made.push(part(world, position, flag));
            }
            _ => {
                let _ = world.destroy(id);
            }
        }
    }
    if let [a, b] = made[..] {
        assert_eq!(a, b, "a copy of a World makes the same IDs");
        parts.push(a);
    }
}

/// Another part than `id` (the first one, or the second if `id` is it).
fn dice_free(id: InstanceId, parts: &[InstanceId]) -> usize {
    usize::from(parts[0] == id)
}

fn motion(world: &World, id: InstanceId) -> Option<[Value; 4]> {
    let instance = world.get(id)?;
    let read = |name| {
        instance
            .property(name)
            .cloned()
            .unwrap_or(Value::Bool(false))
    };
    Some([
        read("Position"),
        read("Orientation"),
        read("AssemblyLinearVelocity"),
        read("AssemblyAngularVelocity"),
    ])
}

#[test]
fn looking_at_only_the_revised_parts_matches_looking_at_every_part() {
    for seed in 0..8u64 {
        let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let mut revised = World::new();
        let mut parts = Vec::new();
        for i in 0..400 {
            let anchored = i % 10 != 0;
            let position = Vector3::new((i % 20) as f32 * 7.0, (i / 20) as f32 * 4.0, 0.0);
            parts.push(part(&mut revised, position, anchored));
        }
        let floor = part(&mut revised, Vector3::new(0.0, -5.0, 0.0), true);
        revised
            .set_property(
                floor,
                "Size",
                Value::Vector3(Vector3::new(200.0, 2.0, 200.0)),
            )
            .unwrap();
        let mut every = revised.clone();
        let mut fast = Physics::new();
        let mut slow = Physics::new();
        slow.look_at_every_part = true;
        let mut looked = [0usize; 2];
        for frame in 0..240 {
            // Mostly frames with a few property edits; now and then none,
            // or a tree change.
            for _ in 0..dice.below(4) {
                edit(&mut dice, [&mut revised, &mut every], &mut parts);
            }
            fast.step(&mut revised, STEP_SECONDS);
            slow.step(&mut every, STEP_SECONDS);
            looked[0] += fast.sync_stats().parts_looked;
            looked[1] += slow.sync_stats().parts_looked;
            for &id in parts.iter().chain([&floor]) {
                assert_eq!(
                    motion(&revised, id),
                    motion(&every, id),
                    "seed {seed} frame {frame}: part {id:?} differs"
                );
            }
            let ids: Vec<_> = fast.parts.keys().copied().collect();
            assert_eq!(
                ids,
                slow.parts.keys().copied().collect::<Vec<_>>(),
                "seed {seed} frame {frame}: bodies"
            );
            for id in ids {
                let (a, b) = (&fast.parts[&id], &slow.parts[&id]);
                assert!(
                    a.seen == b.seen,
                    "seed {seed} frame {frame}: what physics saw of {id:?}"
                );
                assert_eq!(
                    a.revision, b.revision,
                    "seed {seed} frame {frame}: {id:?}'s revision"
                );
            }
        }
        assert!(
            looked[0] < looked[1],
            "seed {seed}: the revised look should look at fewer ({looked:?})"
        );
    }
}
