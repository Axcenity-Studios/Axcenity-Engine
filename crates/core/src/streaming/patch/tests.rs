use std::collections::{BTreeMap, BTreeSet};

use super::super::{Partition, streaming_mode};
use crate::{ClassName, InstanceId, Value, Vector3, World};

/// A small, fixed sequence of numbers, so a failure repeats.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }
}

/// What a partition holds, in an order that doesn't depend on how it was
/// built.
#[derive(Debug, PartialEq)]
struct Shape {
    units: BTreeMap<u64, UnitShape>,
    always: BTreeSet<u64>,
}

/// A unit: whether it keeps its root, its members and tops, what it was
/// found in, and its box.
type UnitShape = (bool, Vec<u64>, Vec<u64>, u64, [f32; 6]);

fn sorted(mut ids: Vec<u64>) -> Vec<u64> {
    ids.sort_unstable();
    ids
}

/// Whether each unit's members come after their parents.
fn parents_first(world: &World, partition: &Partition) {
    for unit in partition.units() {
        for (at, &member) in unit.members.iter().enumerate() {
            let parent = world.get(member).and_then(|i| i.parent()).unwrap();
            if let Some(before) = unit.members.iter().position(|&id| id == parent) {
                assert!(before < at, "a member after its parent");
            }
        }
    }
}

fn shape(partition: &Partition) -> Shape {
    let bits = |ids: &[InstanceId]| ids.iter().map(|id| id.to_bits()).collect::<Vec<_>>();
    let units = partition
        .units()
        .iter()
        .map(|unit| {
            let (min, max) = unit.bounds();
            (
                unit.root.to_bits(),
                (
                    unit.keeps_root,
                    // Siblings that only swapped places keep the order
                    // they were split in (the tree's structure version
                    // doesn't count them), which `parents_first` checks.
                    sorted(bits(&unit.members)),
                    sorted(bits(&unit.tops)),
                    unit.parent.to_bits(),
                    [min.x, min.y, min.z, max.x, max.y, max.z],
                ),
            )
        })
        .collect();
    for (index, unit) in partition.units().iter().enumerate() {
        assert_eq!(partition.unit_rooted_at(unit.root), Some(index));
        for &member in &unit.members {
            assert_eq!(partition.unit_of(member), Some(index));
        }
    }
    let always = partition
        .always_there()
        .iter()
        .map(|id| id.to_bits())
        .collect();
    Shape { units, always }
}

fn part_in(world: &mut World, parent: InstanceId, x: f32) -> InstanceId {
    let part = world.create(ClassName::Part).unwrap();
    world
        .set_property(
            part,
            "Position",
            Value::Vector3(Vector3::new(x, 0.0, x / 2.0)),
        )
        .unwrap();
    world.set_parent(part, Some(parent)).unwrap();
    part
}

/// Everything in the Workspace, the Workspace too.
fn places(world: &World) -> Vec<InstanceId> {
    let workspace = world.workspace();
    std::iter::once(workspace)
        .chain(world.descendants_iter(workspace))
        .collect()
}

#[test]
fn a_patched_partition_matches_a_fresh_split_through_random_edits() {
    // 200 seeds passed when this was written; a few keep it quick.
    for seed in 1..=8u64 {
        random_edits(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    }
}

/// 600 random edits to a small city, the partition patched after each
/// and checked against a fresh split.
fn random_edits(seed: u64) {
    let mut world = World::new();
    let workspace = world.workspace();
    let city = world.create(ClassName::Model).unwrap();
    world.set_parent(city, Some(workspace)).unwrap();
    let block = world.create(ClassName::Model).unwrap();
    world.set_parent(block, Some(city)).unwrap();
    for x in 0..20 {
        part_in(&mut world, block, x as f32);
        part_in(&mut world, workspace, x as f32 * 10.0);
    }
    let player = world.create(ClassName::Player).unwrap();
    let players = world.players();
    world.set_parent(player, Some(players)).unwrap();

    let mut partition = Partition::new(&world);
    let mut dice = Dice(seed);
    let rounds = 600;
    let splits_before = partition.splits;
    for round in 0..rounds {
        let here = places(&world);
        let target = here[dice.roll(here.len())];
        match dice.roll(9) {
            0 | 1 => {
                part_in(&mut world, target, dice.roll(500) as f32);
            }
            2 => {
                let folder = world.create(ClassName::Folder).unwrap();
                let _ = world.set_parent(folder, Some(target));
            }
            3 => {
                let model = world.create(ClassName::Model).unwrap();
                let mode = ["Default", "Default", "Atomic", "Persistent"][dice.roll(4)];
                world
                    .set_property(model, "ModelStreamingMode", streaming_mode(mode))
                    .unwrap();
                let _ = world.set_parent(model, Some(target));
                part_in(&mut world, model, dice.roll(500) as f32);
            }
            4 if target != workspace => {
                world.destroy(target).unwrap();
            }
            5 if target != workspace => {
                let to = here[dice.roll(here.len())];
                // Into itself is refused, as it should be.
                let _ = world.set_parent(target, Some(to));
            }
            6 => {
                let class = [ClassName::LocalScript, ClassName::Script][dice.roll(2)];
                let script = world.create(class).unwrap();
                let _ = world.set_parent(script, Some(target));
            }
            7 => {
                let models: Vec<InstanceId> = here
                    .iter()
                    .copied()
                    .filter(|&id| world.get(id).unwrap().class() == ClassName::Model)
                    .collect();
                let character = (!models.is_empty() && dice.roll(3) > 0)
                    .then(|| models[dice.roll(models.len())]);
                world
                    .set_property(player, "Character", Value::Instance(character))
                    .unwrap();
            }
            _ => {
                // Out of the Workspace and back in a moment later.
                if target != workspace {
                    let storage = world.replicated_storage();
                    world.set_parent(target, Some(storage)).unwrap();
                    partition.refresh(&world);
                    world.set_parent(target, Some(workspace)).unwrap();
                }
            }
        }
        partition.refresh(&world);
        parents_first(&world, &partition);
        assert_eq!(
            shape(&partition),
            shape(&Partition::new(&world)),
            "seed {seed}, round {round}"
        );
    }
    let splits = partition.splits - splits_before;
    assert!(
        splits < rounds / 3,
        "most edits are followed without a full split ({splits} of {rounds})"
    );
}

#[test]
fn a_spawned_part_and_a_characters_forcefield_dont_split_everything_again() {
    let mut world = World::new();
    let workspace = world.workspace();
    for x in 0..100 {
        part_in(&mut world, workspace, x as f32);
    }
    let character = world.create(ClassName::Model).unwrap();
    world.set_parent(character, Some(workspace)).unwrap();
    let player = world.create(ClassName::Player).unwrap();
    let players = world.players();
    world.set_parent(player, Some(players)).unwrap();
    world
        .set_property(player, "Character", Value::Instance(Some(character)))
        .unwrap();
    let shield = world.create(ClassName::ForceField).unwrap();
    world.set_parent(shield, Some(character)).unwrap();
    let mut partition = Partition::new(&world);
    let splits = partition.splits;

    world.destroy(shield).unwrap();
    partition.refresh(&world);
    let bullet = part_in(&mut world, workspace, 5.0);
    partition.refresh(&world);
    assert!(partition.unit_rooted_at(bullet).is_some());
    world.destroy(bullet).unwrap();
    partition.refresh(&world);
    assert!(partition.unit_rooted_at(bullet).is_none());
    assert_eq!(partition.splits, splits);
    assert_eq!(shape(&partition), shape(&Partition::new(&world)));
}
