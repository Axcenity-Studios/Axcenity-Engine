//! A motion sender that looks only at the parts the World's revision log
//! names, and at those the player doesn't have exactly yet, sends what one
//! looking at every part sends (performance PI-12's rest, after PI-17).

use std::collections::BTreeSet;

use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::motion::MotionSender;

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
        low + (high - low) * self.below(10_000) as f32 / 10_000.0
    }
}

fn part(world: &mut World, x: f32) -> InstanceId {
    let id = world.create(ClassName::Part).unwrap();
    world.set_parent(id, Some(world.workspace())).unwrap();
    world
        .set_property(id, "Position", Value::Vector3(Vector3::new(x, 2.0, 0.0)))
        .unwrap();
    id
}

#[test]
fn looking_at_only_the_revised_parts_sends_what_looking_at_every_part_does() {
    for seed in 0..6u64 {
        let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let mut world = World::new();
        let mut ids: Vec<InstanceId> = (0..300).map(|i| part(&mut world, i as f32 * 3.0)).collect();
        // A small budget, so priorities carry over from frame to frame.
        let rate = [2_000.0, 30_000.0, 1.0e6][seed as usize % 3];
        let mut fast = MotionSender::new(&world, &ids, rate);
        let mut slow = MotionSender::new(&world, &ids, rate);
        slow.look_at_every_part = true;
        let mut skip = BTreeSet::new();
        let step = 1.0 / 60.0;
        for frame in 0..400 {
            // Mostly a few parts moving (some for a while, so they settle
            // later); now and then many, a property that isn't motion, the
            // player's own parts changing, parts coming and going.
            let moving = match dice.below(20) {
                0 => 120,
                _ => dice.below(5),
            };
            for _ in 0..moving {
                let id = ids[dice.below(ids.len())];
                let at = Vector3::new(dice.number(-50.0, 50.0), 2.0, dice.number(-50.0, 50.0));
                let _ = match dice.below(6) {
                    0 => world.set_property(id, "Transparency", Value::Number(0.5)),
                    1 => world.set_property(
                        id,
                        "AssemblyLinearVelocity",
                        Value::Vector3(Vector3::new(0.0, dice.number(-5.0, 5.0), 0.0)),
                    ),
                    _ => world.set_property(id, "Position", Value::Vector3(at)),
                };
            }
            if dice.below(15) == 0 {
                let id = ids[dice.below(ids.len())];
                if !skip.remove(&id) {
                    skip.insert(id);
                }
            }
            if dice.below(40) == 0 {
                let gone = ids.remove(dice.below(ids.len()));
                world.destroy(gone).unwrap();
                ids.push(part(&mut world, dice.number(0.0, 900.0)));
            }
            if dice.below(60) == 0 {
                // Gone from the World but still in the player's list for a
                // frame (the list follows a frame later).
                let id = ids[dice.below(ids.len())];
                world.destroy(id).unwrap();
            }
            let focus = Some(Vector3::new(dice.number(0.0, 900.0), 0.0, 0.0));
            let time = frame as f64 * step;
            assert_eq!(
                fast.frame(&world, &ids, focus, &skip, step, time),
                slow.frame(&world, &ids, focus, &skip, step, time),
                "seed {seed} frame {frame}"
            );
            ids.retain(|&id| world.contains(id));
        }
    }
}
