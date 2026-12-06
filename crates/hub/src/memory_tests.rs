//! RP-03b's checks: sorted maps in order and a page at a time, writes
//! that name the version they read, queues that hide what's read and give
//! it back if it isn't removed, items that run out, the limits, and a call
//! answered over TCP.

use serde_json::json;

use super::memory::Memory;
use super::*;

const T: u64 = 1_000_000;

fn set(memory: &mut Memory, key: &str, value: Json, sort: Option<SortKey>) -> Answer {
    memory.call(
        Call::MapSet {
            map: "m".to_owned(),
            key: key.to_owned(),
            value,
            seconds: 60.0,
            sort,
            expect: None,
        },
        T,
    )
}

fn range(
    memory: &mut Memory,
    count: usize,
    descending: bool,
    after: Option<&Entry>,
) -> Vec<String> {
    match memory.call(
        Call::MapRange {
            map: "m".to_owned(),
            count,
            descending,
            after: after.map(|e| (e.sort.clone(), e.key.clone())),
        },
        T,
    ) {
        Answer::Range { entries } => entries.into_iter().map(|e| e.key).collect(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_sorted_map_reads_back_in_order_a_page_at_a_time() {
    let mut memory = Memory::default();
    set(
        &mut memory,
        "text-b",
        json!(1),
        Some(SortKey::Text("b".into())),
    );
    set(&mut memory, "ten", json!(1), Some(SortKey::Number(10.0)));
    set(&mut memory, "none", json!(1), None);
    set(&mut memory, "minus", json!(1), Some(SortKey::Number(-2.5)));
    set(
        &mut memory,
        "text-a",
        json!(1),
        Some(SortKey::Text("a".into())),
    );
    set(
        &mut memory,
        "also-ten",
        json!(1),
        Some(SortKey::Number(10.0)),
    );
    let all = range(&mut memory, 200, false, None);
    // None first, numbers by value (ties by key), then text.
    assert_eq!(
        all,
        ["none", "minus", "also-ten", "ten", "text-a", "text-b"]
    );
    let mut back = all.clone();
    back.reverse();
    assert_eq!(range(&mut memory, 200, true, None), back);
    // Pages: after the last item of the page before, both ways.
    let entry = |memory: &mut Memory, key: &str| match memory.call(
        Call::MapGet {
            map: "m".to_owned(),
            key: key.to_owned(),
        },
        T,
    ) {
        Answer::Item { entry: Some(entry) } => entry,
        other => panic!("{other:?}"),
    };
    let page_end = entry(&mut memory, "also-ten");
    assert_eq!(
        range(&mut memory, 2, false, Some(&page_end)),
        ["ten", "text-a"]
    );
    assert_eq!(
        range(&mut memory, 5, true, Some(&page_end)),
        ["minus", "none"]
    );
    // Moving an item's sort key moves it.
    set(&mut memory, "none", json!(1), Some(SortKey::Number(100.0)));
    assert_eq!(
        range(&mut memory, 3, false, None),
        ["minus", "also-ten", "ten"]
    );
    assert_eq!(memory.len(), 6);
}

#[test]
fn a_write_naming_an_old_version_is_refused_with_the_current_one() {
    let mut memory = Memory::default();
    let write = |memory: &mut Memory, value: i64, expect: Option<u64>| {
        memory.call(
            Call::MapSet {
                map: "m".to_owned(),
                key: "k".to_owned(),
                value: json!(value),
                seconds: 60.0,
                sort: None,
                expect,
            },
            T,
        )
    };
    // 0: only if there's none.
    let Answer::Written { version: first } = write(&mut memory, 1, Some(0)) else {
        panic!()
    };
    assert_eq!(
        write(&mut memory, 2, Some(0)),
        Answer::Conflict { version: first }
    );
    let Answer::Written { version: second } = write(&mut memory, 2, Some(first)) else {
        panic!()
    };
    assert!(second > first);
    assert_eq!(
        write(&mut memory, 3, Some(first)),
        Answer::Conflict { version: second }
    );
    let removed = memory.call(
        Call::MapRemove {
            map: "m".to_owned(),
            key: "k".to_owned(),
        },
        T,
    );
    assert_eq!(removed, Answer::Removed { existed: true });
    assert_eq!(
        write(&mut memory, 4, Some(second)),
        Answer::Conflict { version: 0 }
    );
    assert_eq!(memory.len(), 0);
}

#[test]
fn items_run_out_and_a_rewrite_keeps_its_new_time() {
    let mut memory = Memory::default();
    let put = |memory: &mut Memory, seconds: f64, now: u64| {
        memory.call(
            Call::MapSet {
                map: "m".to_owned(),
                key: "k".to_owned(),
                value: json!("v"),
                seconds,
                sort: None,
                expect: None,
            },
            now,
        )
    };
    put(&mut memory, 1.0, T);
    // Written again for longer before the first time ran out.
    put(&mut memory, 10.0, T + 500);
    memory.expire(T + 2_000);
    assert_eq!(memory.len(), 1, "the old time doesn't take the new write");
    memory.expire(T + 10_500);
    assert_eq!(memory.len(), 0);
    memory.call(
        Call::QueueAdd {
            queue: "q".to_owned(),
            value: json!(1),
            seconds: 1.0,
            priority: 0.0,
        },
        T,
    );
    assert_eq!(memory.len(), 1);
    let read = memory.call(
        Call::QueueRead {
            queue: "q".to_owned(),
            count: 10,
            hidden: 30.0,
        },
        T + 1_000,
    );
    assert_eq!(
        read,
        Answer::Read {
            read: None,
            values: Vec::new()
        }
    );
    assert_eq!(memory.len(), 0);
}

#[test]
fn a_queue_hides_what_was_read_and_gives_it_back_unless_removed() {
    let mut memory = Memory::default();
    let add = |memory: &mut Memory, value: &str, priority: f64| {
        assert_eq!(
            memory.call(
                Call::QueueAdd {
                    queue: "q".to_owned(),
                    value: json!(value),
                    seconds: 600.0,
                    priority,
                },
                T,
            ),
            Answer::Added
        );
    };
    add(&mut memory, "first", 0.0);
    add(&mut memory, "second", 0.0);
    add(&mut memory, "urgent", 5.0);
    add(&mut memory, "third", 0.0);
    let read = |memory: &mut Memory, count: usize, now: u64| match memory.call(
        Call::QueueRead {
            queue: "q".to_owned(),
            count,
            hidden: 10.0,
        },
        now,
    ) {
        Answer::Read { read, values } => (read, values),
        other => panic!("{other:?}"),
    };
    // Higher priority first, then oldest.
    let (a, values) = read(&mut memory, 2, T);
    assert_eq!(values, [json!("urgent"), json!("first")]);
    // Another reader gets what isn't hidden.
    let (b, values) = read(&mut memory, 10, T + 1);
    assert_eq!(values, [json!("second"), json!("third")]);
    assert_ne!(a, b);
    let remove = |memory: &mut Memory, read: &Option<String>, now: u64| {
        memory.call(
            Call::QueueRemove {
                queue: "q".to_owned(),
                read: read.clone().unwrap(),
            },
            now,
        )
    };
    assert_eq!(
        remove(&mut memory, &b, T + 2),
        Answer::QueueRemoved { count: 2 }
    );
    // `a` was never removed: once hidden time is over its items are back,
    // and a remove that comes too late takes nothing.
    let (_, values) = read(&mut memory, 10, T + 5_000);
    assert!(values.is_empty());
    let (c, values) = read(&mut memory, 10, T + 10_001);
    assert_eq!(values, [json!("urgent"), json!("first")]);
    assert_eq!(
        remove(&mut memory, &a, T + 10_002),
        Answer::QueueRemoved { count: 0 }
    );
    assert_eq!(
        remove(&mut memory, &c, T + 10_003),
        Answer::QueueRemoved { count: 2 }
    );
    assert_eq!(memory.len(), 0);
}

#[test]
fn calls_outside_the_limits_are_refused_with_why() {
    let mut memory = Memory::default();
    let refused = |answer: Answer| match answer {
        Answer::Refused { reason } => reason,
        other => panic!("{other:?}"),
    };
    let big = json!("x".repeat(MAX_DATA_BYTES));
    assert!(refused(set(&mut memory, "k", big, None)).contains("bytes"));
    assert!(refused(set(&mut memory, "", json!(1), None)).contains("a key"));
    assert!(
        refused(set(
            &mut memory,
            "k",
            json!(1),
            Some(SortKey::Number(f64::NAN))
        ))
        .contains("finite")
    );
    let forever = memory.call(
        Call::MapSet {
            map: "m".to_owned(),
            key: "k".to_owned(),
            value: json!(1),
            seconds: MAX_MEMORY_SECONDS * 2.0,
            sort: None,
            expect: None,
        },
        T,
    );
    assert!(refused(forever).contains("30 days"));
    let too_many = memory.call(
        Call::MapRange {
            map: "m".to_owned(),
            count: MAX_RANGE + 1,
            descending: false,
            after: None,
        },
        T,
    );
    assert!(refused(too_many).contains("count"));
    let hidden_long = memory.call(
        Call::QueueRead {
            queue: "q".to_owned(),
            count: 1,
            hidden: MAX_HIDDEN_SECONDS + 1.0,
        },
        T,
    );
    assert!(refused(hidden_long).contains("hidden"));
    assert_eq!(memory.len(), 0);
}

#[test]
fn a_call_over_tcp_is_answered_under_its_id() {
    let hub = Hub::new();
    let listener = hub
        .listen("127.0.0.1:0".parse().unwrap(), "a long enough secret")
        .unwrap();
    let address = listener.address().to_string();
    let client = HubClient::connect(&address, "a long enough secret", "far");
    let start = std::time::Instant::now();
    while !client.is_connected() {
        assert!(start.elapsed().as_secs() < 3, "never connected");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let local = hub.connect("near");
    local
        .send(Request::Call {
            id: 7,
            call: Call::QueueAdd {
                queue: "matches".to_owned(),
                value: json!({"mode": "duel"}),
                seconds: 60.0,
                priority: 0.0,
            },
        })
        .unwrap();
    client
        .send(Request::Call {
            id: 41,
            call: Call::QueueRead {
                queue: "matches".to_owned(),
                count: 5,
                hidden: 30.0,
            },
        })
        .unwrap();
    let mut answer = None;
    while answer.is_none() {
        assert!(start.elapsed().as_secs() < 3, "no answer");
        for event in client.poll() {
            if let Event::Reply { id, answer: a } = event {
                assert_eq!(id, 41);
                answer = Some(a);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let Some(Answer::Read { read, values }) = answer else {
        panic!("{answer:?}")
    };
    assert!(read.is_some());
    assert_eq!(values, [json!({"mode": "duel"})]);
    // The local server got its own answer, and only its own.
    let replies: Vec<_> = local
        .poll()
        .into_iter()
        .filter(|e| matches!(e, Event::Reply { .. }))
        .collect();
    assert_eq!(
        replies,
        [Event::Reply {
            id: 7,
            answer: Answer::Added
        }]
    );
    assert_eq!(hub.memory_len(), 1);
}
