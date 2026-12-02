//! The items benchmark (feature expansion AE-01.2, design acceptance): 100
//! players' Backpacks of 40 records each, 1,000 moves a second between
//! them (17 a frame at 60 Hz), each frame's moves through the item rules
//! followed by the server's script step (ItemService's `Changed`, starting
//! items, equipment). Run it on the benchmark PC:
//! `cargo test --release -p axcenity-gameplay -- --ignored bench_item_moves --nocapture`.
//! A plain test runs the same work, small, for correctness.

use std::collections::BTreeMap;
use std::time::Instant;

use axcenity_assets::{Assets, Cell, ColumnType, DataTable, data_table_path};
use axcenity_core::{ClassName, InstanceId, Value, World};

use crate::items::{Ledger, give, move_item};

/// What one run did.
struct Run {
    /// Each frame's item moves plus script step, in milliseconds.
    frames_ms: Vec<f64>,
    moves: usize,
    refused: usize,
}

fn assets() -> Assets {
    let mut table = DataTable {
        kind: Some("items".into()),
        ..DataTable::default()
    };
    table.add_column("MaxStack", ColumnType::Integer).unwrap();
    table.add_column("Weight", ColumnType::Number).unwrap();
    for (key, stack) in [("sword", 1), ("heal", 5), ("arrow", 50), ("ore", 20)] {
        let row = table.add_row(key, None);
        table
            .set_cell(&row, "MaxStack", Cell::Integer(stack))
            .unwrap();
        table.set_cell(&row, "Weight", Cell::Number(0.5)).unwrap();
    }
    let assets = Assets::new(std::env::temp_dir().join("axcenity-items-bench"));
    assets.put_data_table(&data_table_path("loot"), table);
    assets
}

/// `players` Players with a Backpack of `items` records each, then
/// `frames` frames of `moves_per_frame` moves between random Backpacks.
fn run(players: usize, items: usize, frames: usize, moves_per_frame: usize) -> Run {
    let assets = assets();
    let mut world = World::new();
    let mut runtime = crate::script_runtime();
    runtime.set_assets(assets.clone());
    let mut backpacks: Vec<InstanceId> = Vec::new();
    for i in 0..players {
        let player = world.create(ClassName::Player).unwrap();
        world.set_name(player, format!("P{i}")).unwrap();
        world.set_parent(player, Some(world.players())).unwrap();
        let backpack = world.create(ClassName::ItemContainer).unwrap();
        world.set_name(backpack, "Backpack").unwrap();
        // Room for what others move in.
        world
            .set_property(backpack, "Slots", Value::Number((items * 2) as f64))
            .unwrap();
        world.set_parent(backpack, Some(player)).unwrap();
        backpacks.push(backpack);
    }
    let mut ledger = Ledger::default();
    let kinds = ["loot:sword", "loot:heal", "loot:arrow", "loot:ore"];
    for &backpack in &backpacks {
        for n in 0..items {
            // Different attributes keep each record its own.
            let attributes = BTreeMap::from([("N".to_owned(), Value::Number(n as f64))]);
            give(
                &mut world,
                &assets,
                &mut ledger,
                backpack,
                kinds[n % kinds.len()],
                1,
                attributes,
            )
            .unwrap();
        }
    }
    runtime.step(&mut world, 0.0);

    // A small fixed-seed generator, so runs compare.
    let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let mut run = Run {
        frames_ms: Vec::with_capacity(frames),
        moves: 0,
        refused: 0,
    };
    for _ in 0..frames {
        let start = Instant::now();
        for _ in 0..moves_per_frame {
            let from = backpacks[next(players)];
            let to = backpacks[next(players)];
            let records = world.items().records(from);
            if records.is_empty() {
                continue;
            }
            let id = records[next(records.len())].id;
            match move_item(&mut world, &assets, from, to, id, None) {
                Ok(()) => run.moves += 1,
                Err(_) => run.refused += 1,
            }
        }
        runtime.step(&mut world, 1.0 / 60.0);
        run.frames_ms.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    // Moves never make or lose items.
    let held: u64 = world.items().totals().values().sum();
    assert_eq!(held, (players * items) as u64);
    run
}

#[test]
fn the_benchmarks_work_moves_items_and_keeps_every_one() {
    let run = run(4, 6, 10, 5);
    assert_eq!(run.frames_ms.len(), 10);
    assert!(run.moves > 0, "{} refused", run.refused);
}

#[test]
#[ignore = "benchmark: run with --release -- --ignored bench_item_moves --nocapture"]
fn bench_item_moves() {
    let mut run = run(100, 40, 600, 17);
    run.frames_ms.sort_by(f64::total_cmp);
    let at = |q: f64| run.frames_ms[((run.frames_ms.len() - 1) as f64 * q) as usize];
    println!(
        "items bench: 100 players x 40 records, 17 moves a frame ({} moved, {} refused); \
         frame median {:.3} ms, p95 {:.3} ms, max {:.3} ms (budget 0.5 ms)",
        run.moves,
        run.refused,
        at(0.5),
        at(0.95),
        at(1.0)
    );
}
