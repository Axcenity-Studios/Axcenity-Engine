//! Where the streaming partition stops scaling (performance initiative
//! PI-13). A measurement, not a check: run with
//! `cargo test -p axcenity-core --release --lib -- --ignored bench_partition --nocapture`.

use std::time::Duration;
use web_time::Instant;

use super::{Partition, Settings};
use crate::{ClassName, InstanceId, Value, Vector3, World};

/// `count` anchored parts in Models of 50, the Models in Folders of 100
/// Models, spread over a square of ground; streaming on.
fn world_of(count: usize) -> (World, Vec<InstanceId>) {
    let mut world = World::new();
    let workspace = world.workspace();
    world
        .set_property(workspace, "StreamingEnabled", Value::Bool(true))
        .unwrap();
    let side = (count as f32).sqrt().ceil() as usize;
    let mut models = Vec::new();
    let mut folder = workspace;
    let mut model = workspace;
    for index in 0..count {
        if index % 5_000 == 0 {
            folder = world.create(ClassName::Folder).unwrap();
            world.set_parent(folder, Some(workspace)).unwrap();
        }
        if index % 50 == 0 {
            model = world.create(ClassName::Model).unwrap();
            world.set_parent(model, Some(folder)).unwrap();
            models.push(model);
        }
        let part = world.create(ClassName::Part).unwrap();
        world.set_parent(part, Some(model)).unwrap();
        let (x, z) = ((index % side) as f32 * 4.0, (index / side) as f32 * 4.0);
        world
            .set_property(part, "Position", Value::Vector3(Vector3::new(x, 1.0, z)))
            .unwrap();
        world
            .set_property(part, "Anchored", Value::Bool(true))
            .unwrap();
    }
    (world, models)
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

fn ms(time: Duration) -> String {
    format!("{:.3} ms", time.as_secs_f64() * 1000.0)
}

#[test]
#[ignore = "benchmark: run with --release -- --ignored bench_partition --nocapture"]
fn bench_partition_scaling() {
    let sizes: Vec<usize> = std::env::var("BENCH_SIZES")
        .ok()
        .map(|sizes| sizes.split(',').filter_map(|n| n.parse().ok()).collect())
        .unwrap_or_else(|| vec![10_000, 50_000, 100_000, 200_000, 400_000]);
    const RUNS: usize = 21;
    for count in sizes {
        let (mut world, models) = world_of(count);
        let start = Instant::now();
        let mut partition = Partition::new(&world);
        let split = start.elapsed();

        // Nothing moved: a share of the boxes is measured again.
        let still = median(
            (0..RUNS)
                .map(|_| {
                    let start = Instant::now();
                    partition.refresh(&world);
                    start.elapsed()
                })
                .collect(),
        );
        // One part of one Model moved (a door opening): no tree change.
        let part = world.get(models[0]).unwrap().children()[0];
        let moved = median(
            (0..RUNS)
                .map(|run| {
                    let at = Vector3::new(run as f32, 1.0, 0.0);
                    world
                        .set_property(part, "Position", Value::Vector3(at))
                        .unwrap();
                    let start = Instant::now();
                    partition.refresh(&world);
                    start.elapsed()
                })
                .collect(),
        );
        // A Model moved to another Folder: the moves log is followed.
        let folders: Vec<InstanceId> = world.get(world.workspace()).unwrap().children().to_vec();
        let reparented = median(
            (0..RUNS)
                .map(|run| {
                    let model = models[run * 7 % models.len()];
                    let to = folders[run % folders.len()];
                    world.set_parent(model, Some(to)).unwrap();
                    let start = Instant::now();
                    partition.refresh(&world);
                    start.elapsed()
                })
                .collect(),
        );
        // A part spawned loose in the Workspace, then removed (a projectile).
        let spawned = median(
            (0..RUNS)
                .map(|_| {
                    let part = world.create(ClassName::Part).unwrap();
                    world.set_parent(part, Some(world.workspace())).unwrap();
                    let start = Instant::now();
                    partition.refresh(&world);
                    let took = start.elapsed();
                    world.set_parent(part, None).unwrap();
                    partition.refresh(&world);
                    took
                })
                .collect(),
        );
        let settings = Settings::of(&world).unwrap();
        let summary = median(
            (0..RUNS)
                .map(|_| {
                    let start = Instant::now();
                    let _ = partition.summary(&settings, Vector3::new(0.0, 0.0, 0.0));
                    start.elapsed()
                })
                .collect(),
        );
        println!(
            "bench_partition_scaling: {count} parts in {} units: split {}, refresh still {}, \
             one part moved {}, a Model reparented {}, a part spawned {}, summary {}",
            partition.units().len(),
            ms(split),
            ms(still),
            ms(moved),
            ms(reparented),
            ms(spawned),
            ms(summary)
        );
    }
}
