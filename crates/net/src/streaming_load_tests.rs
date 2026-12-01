//! Streaming with many players (PI-12): each player's tick has its own
//! turn in the 0.2 s, a region request hurries only its own player, and a
//! wave of teleports shares one budget a frame while everyone still gets
//! all of theirs.

use std::collections::BTreeSet;

use axcenity_core::streaming::Settings;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};

use crate::replicate::{Op, Update};
use crate::streaming::{
    CREATES_PER_FRAME, CREATES_PER_FRAME_ALL, Streams, TICK_SECONDS, Tick, tick_offset,
};

const FRAME: f64 = 1.0 / 60.0;

/// A streaming world with `count` anchored parts packed round `at`.
fn world_with_parts(count: usize, at: Vector3) -> World {
    let mut world = World::new();
    let workspace = world.workspace();
    for (name, value) in [
        ("StreamingEnabled", Value::Bool(true)),
        ("StreamingMinRadius", Value::Number(64.0)),
        ("StreamingTargetRadius", Value::Number(200.0)),
    ] {
        world.set_property(workspace, name, value).unwrap();
    }
    for index in 0..count {
        let part = world.create(ClassName::Part).unwrap();
        world
            .set_property(part, "Anchored", Value::Bool(true))
            .unwrap();
        let (x, z) = ((index % 50) as f32, (index / 50) as f32);
        world
            .set_property(
                part,
                "Position",
                Value::Vector3(Vector3::new(at.x + x * 0.5, at.y, at.z + z * 0.5)),
            )
            .unwrap();
        world.set_parent(part, Some(workspace)).unwrap();
    }
    world
}

/// One server frame: every peer's share, in `order`.
fn frame(
    streams: &mut Streams,
    world: &World,
    settings: &Settings,
    order: &[u32],
    clock: f64,
) -> Vec<(u32, Tick)> {
    streams.frame(world, FRAME);
    let mut order = order.to_vec();
    if let Some(first) = streams.first_in_line()
        && let Some(at) = order.iter().position(|&peer| peer == first)
    {
        order.rotate_left(at);
    }
    let owned = BTreeSet::new();
    order
        .into_iter()
        .map(|peer| {
            let tick = streams.for_peer(
                world,
                Some(settings),
                peer,
                None,
                &owned,
                &Update::default(),
                clock,
            );
            (peer, tick)
        })
        .collect()
}

fn creates(tick: &Tick) -> usize {
    tick.updates
        .iter()
        .flat_map(|update| &update.ops)
        .filter(|op| matches!(op, Op::Create(_)))
        .count()
}

fn started(world: &World, peers: &[u32]) -> (Streams, Settings) {
    let settings = Settings::of(world).expect("streaming is on");
    let mut streams = Streams::default();
    for &peer in peers {
        streams.start_peer(world, &settings, peer, None, &BTreeSet::new());
    }
    (streams, settings)
}

#[test]
fn players_ticks_are_spread_over_the_tick() {
    let world = world_with_parts(20, Vector3::default());
    let peers: Vec<u32> = (1..=64).collect();
    let (mut streams, settings) = started(&world, &peers);
    let frames_per_tick = (TICK_SECONDS / FRAME).round() as usize;
    let mut ticks = vec![0usize; peers.len()];
    let mut most_in_a_frame = 0;
    for index in 0..10 * frames_per_tick {
        let ticked: Vec<u32> = frame(
            &mut streams,
            &world,
            &settings,
            &peers,
            index as f64 * FRAME,
        )
        .into_iter()
        .filter(|(_, tick)| tick.ticked)
        .map(|(peer, _)| peer)
        .collect();
        most_in_a_frame = most_in_a_frame.max(ticked.len());
        for peer in ticked {
            ticks[peer as usize - 1] += 1;
        }
    }
    // Once every 0.2 s each, as with one shared tick.
    for (index, &count) in ticks.iter().enumerate() {
        assert!(
            (9..=11).contains(&count),
            "player {} ticked {count} times",
            index + 1
        );
    }
    // Spread out: 64 players over 12 frames is 5 or 6 a frame, never all.
    assert!(
        most_in_a_frame <= 9,
        "{most_in_a_frame} players ticked in one frame"
    );
}

#[test]
fn tick_offsets_stay_within_the_tick() {
    for peer in 0..1000 {
        let offset = tick_offset(peer);
        assert!((0.0..TICK_SECONDS).contains(&offset), "{peer}: {offset}");
    }
}

#[test]
fn a_region_request_hurries_only_its_own_player() {
    let world = world_with_parts(20, Vector3::default());
    let peers: Vec<u32> = (1..=24).collect();
    let (mut streams, settings) = started(&world, &peers);
    // Settle into their turns.
    for index in 0..30 {
        frame(
            &mut streams,
            &world,
            &settings,
            &peers,
            index as f64 * FRAME,
        );
    }
    // Which of them would tick on the next frame anyway: run it on a copy
    // of the schedule by asking first, without the request.
    let (mut twin, _) = started(&world, &peers);
    for index in 0..30 {
        frame(&mut twin, &world, &settings, &peers, index as f64 * FRAME);
    }
    let scheduled: BTreeSet<u32> = frame(&mut twin, &world, &settings, &peers, 30.0 * FRAME)
        .into_iter()
        .filter(|(_, tick)| tick.ticked)
        .map(|(peer, _)| peer)
        .collect();
    let asker = (1..=24).find(|peer| !scheduled.contains(peer)).unwrap();

    streams.request_region(asker, Vector3::new(500.0, 0.0, 0.0), 1, 30.0 * FRAME);
    let ticked: BTreeSet<u32> = frame(&mut streams, &world, &settings, &peers, 30.0 * FRAME)
        .into_iter()
        .filter(|(_, tick)| tick.ticked)
        .map(|(peer, _)| peer)
        .collect();
    let mut expected = scheduled.clone();
    expected.insert(asker);
    assert_eq!(ticked, expected, "only the asker joined the frame's turns");
}

#[test]
fn a_wave_of_teleports_shares_one_budget_and_everyone_gets_theirs() {
    let far = Vector3::new(3000.0, 0.0, 0.0);
    let parts = 3000;
    let world = world_with_parts(parts, far);
    let peers: Vec<u32> = (1..=12).collect();
    let (mut streams, settings) = started(&world, &peers);
    // Nothing is near the origin, where they all start.
    for index in 0..15 {
        frame(
            &mut streams,
            &world,
            &settings,
            &peers,
            index as f64 * FRAME,
        );
    }
    // Everyone teleports at once, asking for the region first.
    for &peer in &peers {
        streams.request_region(peer, far, u64::from(peer), 15.0 * FRAME);
    }
    let mut received = vec![0usize; peers.len()];
    let mut answered = BTreeSet::new();
    let mut frames = 0;
    while answered.len() < peers.len() {
        assert!(frames < 120, "after {frames} frames: {received:?}");
        let clock = (15 + frames) as f64 * FRAME;
        let mut this_frame = 0;
        for (peer, tick) in frame(&mut streams, &world, &settings, &peers, clock) {
            let count = creates(&tick);
            assert!(
                count <= CREATES_PER_FRAME,
                "player {peer} got {count} in a frame"
            );
            this_frame += count;
            received[peer as usize - 1] += count;
            answered.extend(tick.answered);
        }
        assert!(
            this_frame <= CREATES_PER_FRAME_ALL,
            "{this_frame} sent in one frame"
        );
        frames += 1;
    }
    // Each got the whole region before their request was answered.
    for (index, &count) in received.iter().enumerate() {
        assert_eq!(count, parts, "player {}", index + 1);
    }
    // 36,000 Instances at 4,000 a frame: about nine frames, not one.
    let least = (parts * peers.len()).div_ceil(CREATES_PER_FRAME_ALL);
    assert!(
        (least..least + 6).contains(&frames),
        "all answered after {frames} frames"
    );
}

/// A tiny deterministic random sequence.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn coordinate(&mut self) -> f32 {
        self.below(1200) as f32 - 600.0
    }
}

/// What a frame's updates did, in order: creates and destroys by ID, and
/// what streamed in and out.
fn ops_of(tick: &Tick) -> Vec<String> {
    let mut ops = Vec::new();
    for update in &tick.updates {
        for op in &update.ops {
            ops.push(match op {
                Op::Create(instance) => format!("create {}", instance.id),
                Op::Change(change) => format!("change {}", change.id),
                Op::Destroy { id } => format!("destroy {id}"),
            });
        }
        ops.extend(update.streamed_in.iter().map(|id| format!("in {id}")));
        ops.extend(update.streamed_out.iter().map(|id| format!("out {id}")));
    }
    ops.extend(
        tick.answered
            .iter()
            .map(|request| format!("answered {request}")),
    );
    ops
}

#[test]
fn going_over_only_what_comes_and_goes_matches_going_over_everything() {
    for seed in 1..=12u64 {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut world = world_with_parts(0, Vector3::default());
        let workspace = world.workspace();
        // Models of a few parts and loose parts, over a square 1,200 units
        // across, so a walk brings them in and out of range.
        let mut models = Vec::new();
        for _ in 0..60 {
            let model = world.create(ClassName::Model).unwrap();
            world.set_parent(model, Some(workspace)).unwrap();
            let (x, z) = (random.coordinate(), random.coordinate());
            for index in 0..4 {
                let part = world.create(ClassName::Part).unwrap();
                world
                    .set_property(
                        part,
                        "Position",
                        Value::Vector3(Vector3::new(x + index as f32, 0.0, z)),
                    )
                    .unwrap();
                world.set_parent(part, Some(model)).unwrap();
            }
            models.push(model);
        }
        let mut loose = Vec::new();
        for _ in 0..120 {
            let part = world.create(ClassName::Part).unwrap();
            let (x, z) = (random.coordinate(), random.coordinate());
            world
                .set_property(part, "Position", Value::Vector3(Vector3::new(x, 0.0, z)))
                .unwrap();
            world.set_parent(part, Some(workspace)).unwrap();
            loose.push(part);
        }

        let peers = [1, 2, 3];
        let (mut quick, settings) = started(&world, &peers);
        let (mut thorough, _) = started(&world, &peers);
        let mut walkers = [Vector3::default(); 3];
        let owned = BTreeSet::new();
        for index in 0..240 {
            let clock = index as f64 * FRAME;
            // Everyone walks; now and then the world changes or someone
            // asks for a region.
            for walker in &mut walkers {
                walker.x = (walker.x + random.coordinate() / 40.0).clamp(-600.0, 600.0);
                walker.z = (walker.z + random.coordinate() / 40.0).clamp(-600.0, 600.0);
            }
            match random.below(40) {
                0 => {
                    let part = world.create(ClassName::Part).unwrap();
                    let (x, z) = (random.coordinate(), random.coordinate());
                    world
                        .set_property(part, "Position", Value::Vector3(Vector3::new(x, 0.0, z)))
                        .unwrap();
                    let parent = if random.below(2) == 0 {
                        workspace
                    } else {
                        models[random.below(models.len() as u64) as usize]
                    };
                    world.set_parent(part, Some(parent)).unwrap();
                    loose.push(part);
                }
                1 if !loose.is_empty() => {
                    let part = loose.swap_remove(random.below(loose.len() as u64) as usize);
                    world.destroy(part).unwrap();
                }
                2 => {
                    let part = loose[random.below(loose.len() as u64) as usize];
                    let (x, z) = (random.coordinate(), random.coordinate());
                    world
                        .set_property(part, "Position", Value::Vector3(Vector3::new(x, 0.0, z)))
                        .unwrap();
                }
                3 => {
                    let peer = peers[random.below(3) as usize];
                    let at = Vector3::new(random.coordinate(), 0.0, random.coordinate());
                    quick.request_region(peer, at, index, clock);
                    thorough.request_region(peer, at, index, clock);
                }
                4 => {
                    // A new part in a Model a player already has.
                    let held: Vec<InstanceId> = quick
                        .holdings(peers[0])
                        .map(|holdings| holdings.in_units.into_iter().collect())
                        .unwrap_or_default();
                    if let Some(&model) = held.iter().find(|id| models.contains(id)) {
                        let part = world.create(ClassName::Part).unwrap();
                        world.set_parent(part, Some(model)).unwrap();
                        loose.push(part);
                    }
                }
                _ => {}
            }
            thorough.forget_settled();
            for streams in [&mut quick, &mut thorough] {
                streams.frame(&world, FRAME);
            }
            for (slot, &peer) in peers.iter().enumerate() {
                let mut ticks = [&mut quick, &mut thorough].map(|streams| {
                    streams.for_peer(
                        &world,
                        Some(&settings),
                        peer,
                        Some(walkers[slot]),
                        &owned,
                        &Update::default(),
                        clock,
                    )
                });
                let [quick_tick, thorough_tick] = &mut ticks;
                assert_eq!(
                    ops_of(quick_tick),
                    ops_of(thorough_tick),
                    "seed {seed}, frame {index}, player {peer}: what was sent"
                );
                assert_eq!(
                    quick.holdings(peer),
                    thorough.holdings(peer),
                    "seed {seed}, frame {index}, player {peer}: what they have"
                );
            }
        }
    }
}
