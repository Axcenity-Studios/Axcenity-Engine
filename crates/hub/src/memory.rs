//! The hub's memory store (Roblox parity RP-03b): sorted maps and queues
//! that every server of the game reads and writes, kept in the hub's
//! memory for a while (each item until its time runs out, at most
//! [`MAX_MEMORY_SECONDS`]). For what changes fast and needn't last:
//! matchmaking queues, a server list, a live leaderboard, a lock for a
//! minute. What must last goes in `DatabaseService`.
//!
//! A sorted map keeps a value for each key, with an optional sort key
//! (a number or text), read back in order a page at a time; every write
//! gives the key a new version, so a server can write only if the version
//! is still the one it read. A queue hands its items out in order
//! (higher priority first, then oldest): a read hides them from other
//! readers for a while, and the reader removes them once it's done; if it
//! doesn't, they come back.

use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap};

use serde::{Deserialize, Serialize};

use crate::{Json, MAX_DATA_BYTES, MAX_NAME_BYTES};

/// The longest an item stays, in seconds (30 days).
pub const MAX_MEMORY_SECONDS: f64 = 30.0 * 24.0 * 3600.0;
/// The most items the hub keeps, maps and queues together.
pub const MAX_MEMORY_ITEMS: usize = 1_000_000;
/// The most the items' data may add up to, in bytes as JSON.
pub const MAX_MEMORY_BYTES: usize = 512 * 1024 * 1024;
/// The most a range gives back at once.
pub const MAX_RANGE: usize = 200;
/// The most items one queue read takes.
pub const MAX_READ: usize = 100;
/// The longest a read hides its items, in seconds.
pub const MAX_HIDDEN_SECONDS: f64 = 3600.0;
/// The longest sort key that is text, in bytes.
pub const MAX_SORT_KEY_BYTES: usize = 128;

/// What a sorted map's items are ordered by, before their key: none
/// first, then numbers, then text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SortKey {
    Number(f64),
    Text(String),
}

/// A sort key that orders: `None` < numbers (by value) < text.
#[derive(Clone, Debug, PartialEq)]
struct Order(Option<SortKey>);

impl Eq for Order {}

impl PartialOrd for Order {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Order {
    fn cmp(&self, other: &Self) -> Ordering {
        let rank = |key: &Option<SortKey>| match key {
            None => 0,
            Some(SortKey::Number(_)) => 1,
            Some(SortKey::Text(_)) => 2,
        };
        match (&self.0, &other.0) {
            (Some(SortKey::Number(a)), Some(SortKey::Number(b))) => a.total_cmp(b),
            (Some(SortKey::Text(a)), Some(SortKey::Text(b))) => a.cmp(b),
            (a, b) => rank(a).cmp(&rank(b)),
        }
    }
}

/// A sorted map's item, as read.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub key: String,
    pub value: Json,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<SortKey>,
    pub version: u64,
    /// When it goes, in milliseconds since 1970.
    pub expires: u64,
}

/// A memory store call; each gets one [`Answer`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "call", rename_all = "snake_case")]
pub enum Call {
    MapGet {
        map: String,
        key: String,
    },
    /// Writes the key for `seconds`. With `expect`, only if its version is
    /// still that (0: only if it has none).
    MapSet {
        map: String,
        key: String,
        value: Json,
        seconds: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sort: Option<SortKey>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        expect: Option<u64>,
    },
    MapRemove {
        map: String,
        key: String,
    },
    /// Up to `count` items in order (from the end with `descending`),
    /// after the item `after` names (its sort key and key), for pages.
    MapRange {
        map: String,
        count: usize,
        #[serde(default)]
        descending: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after: Option<(Option<SortKey>, String)>,
    },
    QueueAdd {
        queue: String,
        value: Json,
        seconds: f64,
        #[serde(default)]
        priority: f64,
    },
    /// Takes up to `count` items and hides them for `hidden` seconds.
    QueueRead {
        queue: String,
        count: usize,
        hidden: f64,
    },
    /// Removes the items a read took, if it still holds them.
    QueueRemove {
        queue: String,
        read: String,
    },
}

/// The hub's answer to a [`Call`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum Answer {
    Item {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        entry: Option<Entry>,
    },
    Written {
        version: u64,
    },
    /// `MapSet` with `expect` found another version (0: none).
    Conflict {
        version: u64,
    },
    Removed {
        existed: bool,
    },
    Range {
        entries: Vec<Entry>,
    },
    Added,
    Read {
        /// What `QueueRemove` takes; none when nothing was read.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        read: Option<String>,
        values: Vec<Json>,
    },
    QueueRemoved {
        count: usize,
    },
    Refused {
        reason: String,
    },
}

/// What's wrong with a call, before it reaches the store.
pub fn check_call(call: &Call) -> Result<(), String> {
    let name = |what: &str, name: &str| {
        if name.is_empty() || name.len() > MAX_NAME_BYTES {
            Err(format!(
                "{what} must be 1 to {MAX_NAME_BYTES} bytes of text"
            ))
        } else {
            Ok(())
        }
    };
    let data = |value: &Json| {
        let bytes = value.to_string().len();
        if bytes > MAX_DATA_BYTES {
            Err(format!(
                "the value is {bytes} bytes as JSON; at most {MAX_DATA_BYTES}"
            ))
        } else {
            Ok(())
        }
    };
    let seconds = |seconds: f64| {
        if seconds.is_finite() && seconds > 0.0 && seconds <= MAX_MEMORY_SECONDS {
            Ok(())
        } else {
            Err(format!(
                "seconds must be above 0 and at most {MAX_MEMORY_SECONDS} (30 days)"
            ))
        }
    };
    let sort = |sort: &Option<SortKey>| match sort {
        Some(SortKey::Number(n)) if !n.is_finite() => {
            Err("a sort key must be a finite number or text".to_owned())
        }
        Some(SortKey::Text(text)) if text.len() > MAX_SORT_KEY_BYTES => Err(format!(
            "a sort key is at most {MAX_SORT_KEY_BYTES} bytes of text"
        )),
        _ => Ok(()),
    };
    match call {
        Call::MapGet { map, key } | Call::MapRemove { map, key } => {
            name("a map name", map)?;
            name("a key", key)
        }
        Call::MapSet {
            map,
            key,
            value,
            seconds: time,
            sort: order,
            ..
        } => {
            name("a map name", map)?;
            name("a key", key)?;
            data(value)?;
            seconds(*time)?;
            sort(order)
        }
        Call::MapRange {
            map, count, after, ..
        } => {
            name("a map name", map)?;
            if *count == 0 || *count > MAX_RANGE {
                return Err(format!("count must be 1 to {MAX_RANGE}"));
            }
            match after {
                Some((order, key)) => {
                    sort(order)?;
                    name("the key to start after", key)
                }
                None => Ok(()),
            }
        }
        Call::QueueAdd {
            queue,
            value,
            seconds: time,
            priority,
        } => {
            name("a queue name", queue)?;
            data(value)?;
            seconds(*time)?;
            if priority.is_finite() {
                Ok(())
            } else {
                Err("a priority must be a finite number".to_owned())
            }
        }
        Call::QueueRead {
            queue,
            count,
            hidden,
        } => {
            name("a queue name", queue)?;
            if *count == 0 || *count > MAX_READ {
                return Err(format!("count must be 1 to {MAX_READ}"));
            }
            if hidden.is_finite() && *hidden > 0.0 && *hidden <= MAX_HIDDEN_SECONDS {
                Ok(())
            } else {
                Err(format!(
                    "items are hidden for more than 0 and at most {MAX_HIDDEN_SECONDS} seconds"
                ))
            }
        }
        Call::QueueRemove { queue, read } => {
            name("a queue name", queue)?;
            name("a read ID", read)
        }
    }
}

struct Item {
    value: Json,
    sort: Option<SortKey>,
    version: u64,
    expires: u64,
    bytes: usize,
}

#[derive(Default)]
struct Map {
    items: HashMap<String, Item>,
    order: BTreeSet<(Order, String)>,
}

struct Queued {
    value: Json,
    bytes: usize,
    /// Hidden from readers until then, by the read that took it.
    hidden: Option<(u64, String)>,
}

#[derive(Default)]
struct Queue {
    /// By priority (highest first), then the order they came in.
    items: BTreeMap<(Reverse<OrderedPriority>, u64), Queued>,
    next: u64,
}

/// A queue priority that orders (`total_cmp`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct OrderedPriority(f64);

impl Eq for OrderedPriority {}

impl PartialOrd for OrderedPriority {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for OrderedPriority {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// Where an item that runs out lives, to find it when its time comes.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    Map(String, String, u64),
    Queue(String, (Reverse<OrderedPriority>, u64)),
}

/// The memory store: every map and queue, and how much they hold.
#[derive(Default)]
pub(crate) struct Memory {
    maps: HashMap<String, Map>,
    queues: HashMap<String, Queue>,
    items: usize,
    bytes: usize,
    /// When each item runs out, soonest first.
    expiring: BinaryHeap<Reverse<(u64, Place)>>,
    version: u64,
    reads: u64,
}

impl Memory {
    /// Takes away what ran out by `now`.
    pub(crate) fn expire(&mut self, now: u64) {
        while let Some(Reverse((at, _))) = self.expiring.peek() {
            if *at > now {
                break;
            }
            let Some(Reverse((_, place))) = self.expiring.pop() else {
                break;
            };
            match place {
                Place::Map(map, key, version) => {
                    let current = self
                        .maps
                        .get(&map)
                        .and_then(|m| m.items.get(&key))
                        .is_some_and(|item| item.version == version && item.expires <= now);
                    if current {
                        self.remove_from_map(&map, &key);
                    }
                }
                Place::Queue(queue, slot) => {
                    let gone = self
                        .queues
                        .get_mut(&queue)
                        .and_then(|q| q.items.remove(&slot));
                    if let Some(gone) = gone {
                        self.items -= 1;
                        self.bytes -= gone.bytes;
                    }
                    if self.queues.get(&queue).is_some_and(|q| q.items.is_empty()) {
                        self.queues.remove(&queue);
                    }
                }
            }
        }
    }

    fn remove_from_map(&mut self, map: &str, key: &str) -> Option<Item> {
        let entries = self.maps.get_mut(map)?;
        let item = entries.items.remove(key)?;
        entries
            .order
            .remove(&(Order(item.sort.clone()), key.to_owned()));
        if entries.items.is_empty() {
            self.maps.remove(map);
        }
        self.items -= 1;
        self.bytes -= item.bytes;
        Some(item)
    }

    fn room_for(&self, bytes: usize, replacing: usize) -> Result<(), String> {
        if replacing == 0 && self.items >= MAX_MEMORY_ITEMS {
            return Err(format!(
                "the hub's memory store holds {MAX_MEMORY_ITEMS} items already"
            ));
        }
        if self.bytes - replacing + bytes > MAX_MEMORY_BYTES {
            return Err("the hub's memory store is full".to_owned());
        }
        Ok(())
    }

    /// Does `call`, as of `now` (milliseconds since 1970).
    pub(crate) fn call(&mut self, call: Call, now: u64) -> Answer {
        if let Err(reason) = check_call(&call) {
            return Answer::Refused { reason };
        }
        self.expire(now);
        let until = |seconds: f64| now + (seconds * 1000.0) as u64;
        match call {
            Call::MapGet { map, key } => Answer::Item {
                entry: self.maps.get(&map).and_then(|m| {
                    m.items.get(&key).map(|item| Entry {
                        key: key.clone(),
                        value: item.value.clone(),
                        sort: item.sort.clone(),
                        version: item.version,
                        expires: item.expires,
                    })
                }),
            },
            Call::MapSet {
                map,
                key,
                value,
                seconds,
                sort,
                expect,
            } => {
                let current = self
                    .maps
                    .get(&map)
                    .and_then(|m| m.items.get(&key))
                    .map(|item| (item.version, item.bytes));
                if let Some(expected) = expect {
                    let version = current.map_or(0, |(version, _)| version);
                    if version != expected {
                        return Answer::Conflict { version };
                    }
                }
                let bytes = value.to_string().len();
                if let Err(reason) = self.room_for(bytes, current.map_or(0, |(_, b)| b)) {
                    return Answer::Refused { reason };
                }
                self.remove_from_map(&map, &key);
                self.version += 1;
                let version = self.version;
                let expires = until(seconds);
                let entries = self.maps.entry(map.clone()).or_default();
                entries.order.insert((Order(sort.clone()), key.clone()));
                entries.items.insert(
                    key.clone(),
                    Item {
                        value,
                        sort,
                        version,
                        expires,
                        bytes,
                    },
                );
                self.items += 1;
                self.bytes += bytes;
                self.expiring
                    .push(Reverse((expires, Place::Map(map, key, version))));
                Answer::Written { version }
            }
            Call::MapRemove { map, key } => Answer::Removed {
                existed: self.remove_from_map(&map, &key).is_some(),
            },
            Call::MapRange {
                map,
                count,
                descending,
                after,
            } => {
                let Some(entries) = self.maps.get(&map) else {
                    return Answer::Range {
                        entries: Vec::new(),
                    };
                };
                let after = after.map(|(sort, key)| (Order(sort), key));
                let keys: Vec<&String> = match (&after, descending) {
                    (None, false) => entries.order.iter().take(count).map(|(_, k)| k).collect(),
                    (None, true) => entries
                        .order
                        .iter()
                        .rev()
                        .take(count)
                        .map(|(_, k)| k)
                        .collect(),
                    (Some(after), false) => entries
                        .order
                        .range((
                            std::ops::Bound::Excluded(after.clone()),
                            std::ops::Bound::Unbounded,
                        ))
                        .take(count)
                        .map(|(_, k)| k)
                        .collect(),
                    (Some(after), true) => entries
                        .order
                        .range((
                            std::ops::Bound::Unbounded,
                            std::ops::Bound::Excluded(after.clone()),
                        ))
                        .rev()
                        .take(count)
                        .map(|(_, k)| k)
                        .collect(),
                };
                Answer::Range {
                    entries: keys
                        .into_iter()
                        .filter_map(|key| {
                            entries.items.get(key).map(|item| Entry {
                                key: key.clone(),
                                value: item.value.clone(),
                                sort: item.sort.clone(),
                                version: item.version,
                                expires: item.expires,
                            })
                        })
                        .collect(),
                }
            }
            Call::QueueAdd {
                queue,
                value,
                seconds,
                priority,
            } => {
                let bytes = value.to_string().len();
                if let Err(reason) = self.room_for(bytes, 0) {
                    return Answer::Refused { reason };
                }
                let expires = until(seconds);
                let entries = self.queues.entry(queue.clone()).or_default();
                entries.next += 1;
                let slot = (Reverse(OrderedPriority(priority)), entries.next);
                entries.items.insert(
                    slot,
                    Queued {
                        value,
                        bytes,
                        hidden: None,
                    },
                );
                self.items += 1;
                self.bytes += bytes;
                self.expiring
                    .push(Reverse((expires, Place::Queue(queue, slot))));
                Answer::Added
            }
            Call::QueueRead {
                queue,
                count,
                hidden,
            } => {
                let Some(entries) = self.queues.get_mut(&queue) else {
                    return Answer::Read {
                        read: None,
                        values: Vec::new(),
                    };
                };
                self.reads += 1;
                let read = format!("{}-{}", self.reads, now);
                let until = until(hidden);
                let mut values = Vec::new();
                for item in entries.items.values_mut() {
                    if values.len() >= count {
                        break;
                    }
                    if item.hidden.as_ref().is_some_and(|(at, _)| *at > now) {
                        continue;
                    }
                    item.hidden = Some((until, read.clone()));
                    values.push(item.value.clone());
                }
                Answer::Read {
                    read: (!values.is_empty()).then_some(read),
                    values,
                }
            }
            Call::QueueRemove { queue, read } => {
                let Some(entries) = self.queues.get_mut(&queue) else {
                    return Answer::QueueRemoved { count: 0 };
                };
                let taken: Vec<_> = entries
                    .items
                    .iter()
                    .filter(|(_, item)| {
                        item.hidden
                            .as_ref()
                            .is_some_and(|(at, by)| *at > now && *by == read)
                    })
                    .map(|(slot, _)| *slot)
                    .collect();
                for slot in &taken {
                    if let Some(gone) = entries.items.remove(slot) {
                        self.items -= 1;
                        self.bytes -= gone.bytes;
                    }
                }
                if entries.items.is_empty() {
                    self.queues.remove(&queue);
                }
                Answer::QueueRemoved { count: taken.len() }
            }
        }
    }

    /// How many items it holds (tests).
    pub(crate) fn len(&self) -> usize {
        self.items
    }
}
