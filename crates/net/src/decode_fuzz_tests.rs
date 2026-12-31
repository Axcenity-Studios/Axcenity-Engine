//! Randomized input for `net`'s decoders (engineering audit R21.20,
//! EA08-10): real messages with bytes changed, cut short or lengthened,
//! and random bytes, through every decoder a peer's bytes reach: the join
//! handshake and every `Message` (JSON and postcard), parts' motion and an
//! owner's motion, prediction's moves and answers, and replay files. A
//! decoded world update is also applied to a replica World, as a joined
//! device does. Nothing may panic; bad bytes are `None` or an error.
//!
//! Plain seeded loops, as `collab`'s `wire_fuzz_tests`, so they run with
//! every `cargo test`. `AXCENITY_FUZZ_ROUNDS` runs more (or fewer).

use axcenity_core::{ClassName, Value, Vector3, World};

use crate::handshake::{Message, Peer};
use crate::motion::{Motion, PartState};
use crate::ownership::Owned;
use crate::predict::{Move, Moved, moves_from_bytes, moves_to_bytes};
use crate::replay::{Recorder, Replay};
use crate::replicate::{Replicator, apply};
use crate::replication_tests::{castle, info};
use crate::wire::{WireArg, WireKind, WireMessage};

/// xorshift64*: enough randomness for fuzzing, no dependency.
pub(crate) struct Rng(pub(crate) u64);

impl Rng {
    pub(crate) fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    pub(crate) fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// Mutated messages per decoder: 100,000 unless `AXCENITY_FUZZ_ROUNDS`
/// says otherwise.
pub(crate) fn rounds() -> usize {
    std::env::var("AXCENITY_FUZZ_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100_000)
}

/// `bytes`, changed the way a broken or hostile peer might. The first
/// byte (each format's tag) is kept most of the time, so the decoder gets
/// past it.
pub(crate) fn mutate(rng: &mut Rng, bytes: &[u8]) -> Vec<u8> {
    let mut out = bytes.to_vec();
    for _ in 0..1 + rng.below(4) {
        match rng.below(7) {
            // Change a byte.
            0 | 1 if out.len() > 1 => {
                let at = 1 + rng.below(out.len() - 1);
                out[at] = rng.next() as u8;
            }
            // Cut it short.
            2 => out.truncate(rng.below(out.len() + 1)),
            // A huge length or count (a postcard varint).
            3 => {
                let at = rng.below(out.len() + 1);
                let huge = [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x7f];
                out.splice(at..at, huge);
            }
            // Random bytes in the middle.
            4 => {
                let at = rng.below(out.len() + 1);
                let n = rng.below(16);
                let noise: Vec<u8> = (0..n).map(|_| rng.next() as u8).collect();
                out.splice(at..at, noise);
            }
            // Two bytes swapped.
            5 if out.len() > 2 => {
                let a = 1 + rng.below(out.len() - 1);
                let b = 1 + rng.below(out.len() - 1);
                out.swap(a, b);
            }
            // The tag too, now and then.
            _ if !out.is_empty() => out[0] = rng.next() as u8,
            _ => {}
        }
    }
    out
}

/// Runs `decode` on `rounds()` mutations of each of `samples` and on as
/// many random byte strings, and checks each sample still decodes as it is.
fn fuzz(seed: u64, samples: &[Vec<u8>], mut decode: impl FnMut(&[u8]) -> bool) {
    assert!(!samples.is_empty());
    for sample in samples {
        assert!(decode(sample), "a real message must decode: {sample:?}");
    }
    let mut rng = Rng(seed);
    let rounds = rounds();
    for round in 0..rounds {
        let sample = &samples[round % samples.len()];
        decode(&mutate(&mut rng, sample));
    }
    for _ in 0..rounds / 10 {
        let len = rng.below(64);
        let noise: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
        decode(&noise);
    }
}

fn peer(id: u32, name: &str) -> Peer {
    Peer {
        id,
        name: name.to_owned(),
        display_name: name.to_owned(),
        user_id: 1_000 + u64::from(id),
    }
}

/// The castle as players get it: a snapshot, then a frame that changed
/// something.
fn updates() -> (World, Vec<crate::replicate::Update>) {
    let mut world = castle().world;
    let mut replicator = Replicator::default();
    replicator.frame(&world);
    let snapshot = replicator.snapshot(&world);
    let gate = world.find_first_child(world.workspace(), "Gate").unwrap();
    world
        .set_property(
            gate,
            "Position",
            Value::Vector3(Vector3::new(1.0, 2.0, 3.0)),
        )
        .unwrap();
    world
        .set_attribute(gate, "Locked", Some(Value::Bool(false)))
        .unwrap();
    let spark = world.create(ClassName::Part).unwrap();
    world.set_name(spark, "Spark").unwrap();
    world.set_parent(spark, Some(world.workspace())).unwrap();
    let changes = replicator.frame(&world);
    (world, vec![snapshot, changes])
}

/// One of each message a host or a player sends.
fn messages() -> Vec<Message> {
    let (_, updates) = updates();
    let [snapshot, changes] = <[_; 2]>::try_from(updates).ok().unwrap();
    vec![
        Message::Hello {
            protocol: crate::PROTOCOL_VERSION,
            game: "Castle".to_owned(),
            version: "1.0".to_owned(),
            name: "Ann".to_owned(),
            password: Some("swordfish".to_owned()),
            user_id: 77,
            defaults: crate::handshake::class_defaults(),
            rejoin: 9,
            content: String::new(),
            room: String::new(),
        },
        Message::Welcome {
            you: peer(2, "Ann"),
            players: vec![peer(1, "Host"), peer(2, "Ann")],
            rejoin: 12_345,
        },
        Message::Refused {
            reason: "The server is full.".to_owned(),
        },
        Message::Joined {
            player: peer(3, "Bo"),
        },
        Message::Left { id: 3 },
        Message::Snapshot {
            you: 4,
            update: snapshot,
        },
        Message::Update { update: changes },
        Message::Remote {
            message: WireMessage {
                remote: 5,
                player: 0,
                kind: WireKind::Invoke { call: 6 },
                args: vec![
                    WireArg::Nil,
                    WireArg::Bool(true),
                    WireArg::Integer(-3),
                    WireArg::Number(0.5),
                    WireArg::String(b"hi".to_vec()),
                    WireArg::Vector3([1.0, 2.0, 3.0]),
                    WireArg::Instance(7),
                    WireArg::Table(vec![(
                        WireArg::String(b"k".to_vec()),
                        WireArg::Table(vec![(WireArg::Integer(1), WireArg::Bool(false))]),
                    )]),
                ],
            },
        },
        Message::Ownership {
            parts: vec![8, 9, 10],
        },
        Message::Chat {
            text: "hello".to_owned(),
        },
        Message::ChatLine {
            player: 4,
            text: "hello".to_owned(),
        },
        Message::Console {
            line: "give 5".to_owned(),
        },
        Message::StreamAround {
            request: 1,
            position: [0.0, 5.0, 0.0],
        },
        Message::StreamedAround { request: 1 },
        Message::Items {
            containers: vec![crate::item_sync::WireContainer {
                container: 12,
                records: vec![crate::item_sync::WireItem {
                    id: 3,
                    item: "loot:heal".to_owned(),
                    count: 2,
                    durability: Some(0.5),
                    attributes: vec![(
                        "Brand".to_owned(),
                        crate::item_sync::WireItemValue::String("Ash".to_owned()),
                    )],
                }],
            }],
        },
        Message::Remote {
            message: WireMessage {
                remote: 12,
                player: 0,
                kind: WireKind::Request {
                    name: "ItemService.Move".to_owned(),
                },
                args: vec![WireArg::Instance(13), WireArg::Integer(3)],
            },
        },
    ]
}

#[test]
fn every_message_survives_damaged_bytes() {
    let samples: Vec<Vec<u8>> = messages().iter().map(Message::to_bytes).collect();
    fuzz(0x5eed_0001, &samples, |bytes| {
        Message::from_bytes(bytes).is_some()
    });
}

#[test]
fn a_damaged_world_update_decodes_or_not_and_applies_without_panicking() {
    let (world, updates) = updates();
    let replica = world.empty_replica();
    let samples: Vec<Vec<u8>> = updates
        .into_iter()
        .map(|update| Message::Update { update }.to_bytes())
        .collect();
    let mut applied = 0;
    // Applying costs more than decoding: a tenth as many rounds.
    let mut rng = Rng(0x5eed_0002);
    for round in 0..rounds() / 10 {
        let bytes = mutate(&mut rng, &samples[round % samples.len()]);
        if let Some(Message::Update { update }) = Message::from_bytes(&bytes) {
            let mut device = replica.clone();
            apply(&mut device, &update);
            applied += 1;
        }
    }
    assert!(applied > 0, "some damaged updates still decode");
}

pub(crate) fn motion() -> Motion {
    let state = PartState {
        position: [100, -200, 300],
        orientation: [1, 2, 3],
        velocity: [-4, 5, 6],
    };
    Motion {
        time: 12.5,
        parts: vec![(1, state), (2, state), (3, state)],
    }
}

#[test]
fn motion_and_an_owners_motion_survive_damaged_bytes() {
    fuzz(0x5eed_0003, &[motion().to_bytes()], |bytes| {
        Motion::from_bytes(bytes).is_some()
    });
    let owned = Owned {
        motion: motion(),
        running: true,
        seat: Some(42),
        pushes: vec![(7, [3.0, -1.5])],
    };
    fuzz(0x5eed_0004, &[owned.to_bytes()], |bytes| {
        Owned::from_bytes(bytes).is_some()
    });
}

#[test]
fn moves_and_their_answers_survive_damaged_bytes() {
    let moves: Vec<Move> = (0..4)
        .map(|seq| Move {
            seq,
            seconds: 1.0 / 60.0,
            yaw: 0.25 * seq as f32,
            keys: 0b101,
            stick: (seq % 2 == 0).then_some([0.5, -0.5]),
        })
        .collect();
    fuzz(0x5eed_0005, &[moves_to_bytes(&moves)], |bytes| {
        moves_from_bytes(bytes).is_some()
    });
    let moved = Moved {
        seq: 9,
        feet: [1.0, 2.0, 3.0],
        facing: 0.5,
        rising: -1.0,
        flags: 1,
        run: [4.0, -2.0],
        timers: [0.1, 0.0, 0.2, 0.0],
        jumps: 1,
        hold: [0.0, 1.0, 4.0, 0.0],
        kind: 1,
        kick: [2.0, 0.0],
        slide: [0.0, -3.0],
        run_slide: Some([1.0, -9.0]),
        vault: Some([
            0.0, -1.0, 0.0, 1.0, 12.0, 0.0, 3.0, 1.7, 0.0, 0.0, 0.0, 0.0, 0.2, 0.22, 0.42, 0.64,
            0.64, 0.0,
        ]),
        landing: Some([1.0, 0.2, 0.0, -12.0]),
    };
    fuzz(0x5eed_0006, &[moved.to_bytes()], |bytes| {
        Moved::from_bytes(bytes).is_some()
    });
}

#[test]
fn a_damaged_replay_file_is_an_error() {
    let (mut world, _) = updates();
    let mut recorder = Recorder::new();
    let gate = world.find_first_child(world.workspace(), "Gate").unwrap();
    for frame in 0..3 {
        world
            .set_property(
                gate,
                "Position",
                Value::Vector3(Vector3::new(frame as f32, 0.0, 0.0)),
            )
            .unwrap();
        recorder.frame(&world, f64::from(frame) / 60.0);
    }
    let replay = recorder.replay(&info());
    fuzz(0x5eed_0007, &[replay.to_bytes()], |bytes| {
        Replay::from_bytes(bytes).is_ok()
    });
}
