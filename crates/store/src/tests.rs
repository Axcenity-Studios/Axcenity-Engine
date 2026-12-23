use std::path::PathBuf;

use serde_json::json;

use super::*;

fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-store-{name}-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    folder.join("store.sqlite3")
}

/// Adds `amount` to the number under `key` the way `Store:Update` does:
/// read, change, write naming the version read, and again on a conflict.
/// How many tries it took.
fn add(db: &mut Sqlite, key: &str, amount: i64) -> u32 {
    for tries in 1.. {
        let (value, version) = match db.get("coins", key).unwrap() {
            Some(record) => (record.value.as_i64().unwrap(), record.version),
            None => (0, 0),
        };
        let text = (value + amount).to_string();
        match db.put("coins", key, &text, Expect::Version(version), now()) {
            Ok(_) => return tries,
            Err(StoreError::Conflict { .. }) => continue,
            Err(err) => panic!("{err}"),
        }
    }
    unreachable!()
}

#[test]
fn two_servers_updating_the_same_keys_lose_no_update() {
    let path = scratch("race");
    Sqlite::open(&path).unwrap();
    let servers: Vec<_> = (0..2)
        .map(|server| {
            let path = path.clone();
            std::thread::spawn(move || {
                let mut db = Sqlite::open(&path).unwrap();
                let mut seed = 0x9E37_79B9_u64 + server;
                let mut conflicts = 0;
                for _ in 0..2_500 {
                    seed ^= seed << 13;
                    seed ^= seed >> 7;
                    seed ^= seed << 17;
                    let key = format!("player{}", seed % 50);
                    conflicts += add(&mut db, &key, 1) - 1;
                }
                conflicts
            })
        })
        .collect();
    let conflicts: u32 = servers.into_iter().map(|s| s.join().unwrap()).sum();
    let mut db = Sqlite::open(&path).unwrap();
    let total: i64 = (0..50)
        .filter_map(|i| db.get("coins", &format!("player{i}")).unwrap())
        .map(|record| record.value.as_i64().unwrap())
        .sum();
    assert_eq!(
        total, 5_000,
        "every update counted ({conflicts} conflicts retried)"
    );
}

#[test]
fn a_write_naming_an_old_version_is_refused_and_says_where_it_is_now() {
    let mut db = Sqlite::in_memory().unwrap();
    assert_eq!(db.put("s", "k", "1", Expect::Version(0), 1).unwrap(), 1);
    assert_eq!(
        db.put("s", "k", "2", Expect::Version(0), 2),
        Err(StoreError::Conflict { current: 1 })
    );
    assert_eq!(db.put("s", "k", "2", Expect::Version(1), 2).unwrap(), 2);
    assert_eq!(db.get("s", "k").unwrap().unwrap().value, json!(2));
    assert_eq!(db.get("other", "k").unwrap(), None, "stores are apart");
}

#[test]
fn the_last_ten_values_are_kept_and_versions_count_on_past_a_removal() {
    let mut db = Sqlite::in_memory().unwrap();
    for n in 1..=12 {
        db.put("s", "k", &n.to_string(), Expect::Any, n).unwrap();
    }
    let kept = db.versions("s", "k", 100).unwrap();
    assert_eq!(kept.len(), KEEP_VERSIONS);
    assert_eq!(kept[0].version, 12);
    assert_eq!(kept[0].value, json!(12));
    assert_eq!(kept[9].version, 3);

    let removed = db.remove("s", "k", 13).unwrap().unwrap();
    assert_eq!(removed.value, json!(12));
    assert_eq!(db.get("s", "k").unwrap(), None);
    assert_eq!(db.versions("s", "k", 1).unwrap()[0].value, json!(null));
    assert_eq!(
        db.put("s", "k", "\"back\"", Expect::Version(0), 14)
            .unwrap(),
        14,
        "a new value after a removal doesn't reuse a version"
    );
    assert_eq!(db.remove("s", "missing", 1).unwrap(), None);
}

#[test]
fn a_damaged_value_is_refused_and_reported_not_read_as_nothing() {
    let path = scratch("damaged");
    let mut db = Sqlite::open(&path).unwrap();
    db.put("s", "ok", "{\"a\":1}", Expect::Any, 1).unwrap();
    db.put("s", "bad", "1", Expect::Any, 1).unwrap();
    let raw = rusqlite::Connection::open(&path).unwrap();
    raw.execute(
        "UPDATE records SET value = '{cut sho' WHERE key = 'bad'",
        [],
    )
    .unwrap();
    assert_eq!(
        db.get("s", "bad"),
        Err(StoreError::Damaged {
            store: "s".to_owned(),
            key: "bad".to_owned()
        })
    );
    assert_eq!(db.get("s", "ok").unwrap().unwrap().value, json!({"a": 1}));
    // Nothing that isn't JSON is ever written.
    assert!(db.put("s", "ok", "not json", Expect::Any, 2).is_err());
}

#[test]
fn values_too_big_or_badly_named_are_refused() {
    let mut db = Sqlite::in_memory().unwrap();
    let big = format!("\"{}\"", "x".repeat(MAX_VALUE_BYTES));
    assert!(matches!(
        db.put("s", "k", &big, Expect::Any, 1),
        Err(StoreError::TooBig { .. })
    ));
    assert!(matches!(db.get("", "k"), Err(StoreError::BadName(_))));
    assert!(matches!(
        db.get("s", &"k".repeat(MAX_NAME_BYTES + 1)),
        Err(StoreError::BadName(_))
    ));
}

#[test]
fn a_lease_stops_a_second_server_until_it_is_let_go_or_runs_out() {
    let path = scratch("lease");
    let mut first = Sqlite::open(&path).unwrap();
    let mut second = Sqlite::open(&path).unwrap();
    assert_eq!(
        first
            .lock("sessions", "101", "server-a", 30.0, 1_000)
            .unwrap(),
        Lease::Held { expires: 31_000 }
    );
    assert_eq!(
        second
            .lock("sessions", "101", "server-b", 30.0, 2_000)
            .unwrap(),
        Lease::Taken {
            owner: "server-a".to_owned(),
            expires: 31_000
        }
    );
    // Its holder renews it.
    assert_eq!(
        first
            .lock("sessions", "101", "server-a", 30.0, 20_000)
            .unwrap(),
        Lease::Held { expires: 50_000 }
    );
    // A crashed holder's lease runs out.
    assert_eq!(
        second
            .lock("sessions", "101", "server-b", 30.0, 50_001)
            .unwrap(),
        Lease::Held { expires: 80_001 }
    );
    assert!(
        !first.unlock("sessions", "101", "server-a").unwrap(),
        "not its own now"
    );
    assert!(second.unlock("sessions", "101", "server-b").unwrap());
    assert_eq!(
        first
            .lock("sessions", "101", "server-a", 30.0, 50_002)
            .unwrap(),
        Lease::Held { expires: 80_002 }
    );
}

#[test]
fn a_ranking_reads_back_in_order_as_a_sort_would() {
    let mut db = Sqlite::in_memory().unwrap();
    let mut scores = Vec::new();
    let mut seed = 12345_u64;
    for i in 0..300 {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let score = (seed >> 40) as f64 % 1000.0;
        let key = format!("p{i:03}");
        db.set_score("wins", &key, score).unwrap();
        scores.push((key, score));
    }
    scores.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    assert_eq!(db.top("wins", 10, 0, true).unwrap(), scores[..10]);
    assert_eq!(db.top("wins", 10, 20, true).unwrap(), scores[20..30]);
    let mut lowest = scores.clone();
    lowest.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    assert_eq!(db.top("wins", 5, 0, false).unwrap(), lowest[..5]);
    assert_eq!(
        db.score("wins", "p007").unwrap(),
        Some(scores.iter().find(|s| s.0 == "p007").unwrap().1)
    );
    assert!(db.remove_score("wins", "p007").unwrap());
    assert_eq!(db.score("wins", "p007").unwrap(), None);
    assert!(db.set_score("wins", "x", f64::NAN).is_err());
}

#[test]
fn a_worker_answers_by_number_without_the_caller_waiting() {
    let mut worker = Worker::in_memory();
    let put = worker.submit(Op::Put {
        store: "s".to_owned(),
        key: "k".to_owned(),
        value: "[1,2]".to_owned(),
        expected: Expect::Version(0),
    });
    let get = worker.submit(Op::Get {
        store: "s".to_owned(),
        key: "k".to_owned(),
    });
    assert_eq!(worker.wait(put), Ok(Reply::Version(1)));
    match worker.wait(get) {
        Ok(Reply::Record(Some(record))) => assert_eq!(record.value, json!([1, 2])),
        other => panic!("{other:?}"),
    }
    assert!(worker.poll().is_empty());
}

#[test]
fn a_worker_on_a_file_it_cannot_open_says_why_for_every_operation() {
    let blocked = scratch("blocked");
    std::fs::create_dir_all(blocked.parent().unwrap()).unwrap();
    std::fs::create_dir_all(&blocked).unwrap(); // a folder where the file goes
    let mut worker = Worker::open(blocked);
    let id = worker.submit(Op::Score {
        ranking: "r".to_owned(),
        key: "k".to_owned(),
    });
    assert!(matches!(worker.wait(id), Err(StoreError::Backend(_))));
}

#[test]
fn what_a_killed_server_committed_is_there_when_the_next_one_opens_the_file() {
    let path = scratch("restart");
    {
        let mut db = Sqlite::open(&path).unwrap();
        db.put("s", "k", "41", Expect::Any, 1).unwrap();
        db.put("s", "k", "42", Expect::Any, 2).unwrap();
        // Not closed cleanly: the connection is leaked, as a killed process's is.
        std::mem::forget(db);
    }
    let mut db = Sqlite::open(&path).unwrap();
    assert_eq!(db.get("s", "k").unwrap().unwrap().value, json!(42));
}

#[test]
fn increment_adds_in_one_transaction_and_refuses_what_isnt_a_number() {
    let path = scratch("increment");
    Sqlite::open(&path).unwrap();
    let servers: Vec<_> = (0..2)
        .map(|_| {
            let path = path.clone();
            std::thread::spawn(move || {
                let mut db = Sqlite::open(&path).unwrap();
                for _ in 0..500 {
                    db.increment("s", "pot", 1.0, now()).unwrap();
                }
            })
        })
        .collect();
    for server in servers {
        server.join().unwrap();
    }
    let mut db = Sqlite::open(&path).unwrap();
    assert_eq!(db.get("s", "pot").unwrap().unwrap().value, json!(1000));
    assert_eq!(db.increment("s", "pot", 0.5, 1).unwrap().0, 1000.5);
    db.put("s", "name", "\"ann\"", Expect::Any, 1).unwrap();
    assert_eq!(
        db.increment("s", "name", 1.0, 1),
        Err(StoreError::NotANumber {
            key: "name".to_owned(),
            kind: "a string".to_owned()
        })
    );
}
