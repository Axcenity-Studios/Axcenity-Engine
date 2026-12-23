//! A game's servers talking to each other (Roblox parity RP-03,
//! `HubService`): messages published on a topic reach every server
//! subscribed to it, and presence (a key and a value, such as which room a
//! player is in) is shared by them all and leaves with the server that set
//! it.
//!
//! One server runs the [`Hub`]. Rooms in its process connect with
//! [`Hub::connect`]; other servers over TCP ([`Hub::listen`],
//! [`HubClient::connect`]), as JSON lines after a shared secret. No cloud
//! service is involved.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

mod memory;
mod tcp;

#[cfg(test)]
mod memory_tests;
#[cfg(test)]
mod tests;

pub use memory::{
    Answer, Call, Entry, MAX_HIDDEN_SECONDS, MAX_MEMORY_BYTES, MAX_MEMORY_ITEMS,
    MAX_MEMORY_SECONDS, MAX_RANGE, MAX_READ, MAX_SORT_KEY_BYTES, SortKey, check_call,
};
pub use tcp::{Listener, MIN_SECRET};

/// A value carried between servers, as JSON.
pub type Json = serde_json::Value;

/// The most a message's or a presence's data may be, as JSON text.
pub const MAX_DATA_BYTES: usize = 64 * 1024;
/// The longest topic or presence key, in bytes.
pub const MAX_NAME_BYTES: usize = 100;
/// How many messages a server may publish a second, saved up for a
/// second at most.
pub const PUBLISH_PER_SECOND: f64 = 100.0;
/// The most presence entries the hub keeps.
pub const MAX_PRESENCE: usize = 100_000;

/// A presence entry: its data, which server set it, and when it runs out
/// (milliseconds since 1970), if it does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Presence {
    pub data: Json,
    pub server: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<u64>,
}

/// What the hub tells a server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Event {
    /// The server is (again) connected: forget every presence known; the
    /// hub's whole presence follows.
    Reset,
    /// The connection to the hub was lost (a server joined over TCP): what
    /// it held of anyone is unknown, and calls in flight won't be
    /// answered. `Reset` follows once it's reached again.
    Lost,
    /// A message on a topic this server subscribed to.
    Message {
        topic: String,
        data: Json,
        from: String,
        /// When it was published, in milliseconds since 1970.
        sent: u64,
    },
    /// A presence entry was set (`Some`) or went (`None`).
    Presence {
        key: String,
        presence: Option<Presence>,
    },
    /// The answer to this server's memory store call `id`.
    Reply { id: u64, answer: Answer },
}

/// What a server asks of the hub.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    Publish {
        topic: String,
        data: Json,
    },
    Subscribe {
        topic: String,
    },
    Unsubscribe {
        topic: String,
    },
    /// Sets `key` for every server, until `seconds` pass (if given),
    /// it's removed, or this server leaves.
    SetPresence {
        key: String,
        data: Json,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seconds: Option<f64>,
    },
    RemovePresence {
        key: String,
    },
    /// A memory store call (RP-03b); the hub answers with
    /// [`Event::Reply`] under the same `id`.
    Call {
        id: u64,
        call: Call,
    },
}

/// Why a request is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HubError {
    BadName(String),
    TooBig(usize),
    BadSeconds,
    TooFast,
    TooMany,
}

impl std::fmt::Display for HubError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HubError::BadName(what) => {
                write!(f, "{what} must be 1 to {MAX_NAME_BYTES} bytes of text")
            }
            HubError::TooBig(bytes) => write!(
                f,
                "the data is {bytes} bytes as JSON; at most {MAX_DATA_BYTES}"
            ),
            HubError::BadSeconds => write!(f, "seconds must be a number above 0"),
            HubError::TooFast => write!(
                f,
                "this server publishes more than {PUBLISH_PER_SECOND} messages a second; the rest are dropped"
            ),
            HubError::TooMany => write!(f, "the hub holds {MAX_PRESENCE} presence entries already"),
        }
    }
}

impl std::error::Error for HubError {}

/// Checks a request as the hub will: what a Script did wrong is an error
/// at its line, and a remote server's is refused at the hub too.
pub fn check(request: &Request) -> Result<(), HubError> {
    let name = |what: &str, name: &str| {
        if name.is_empty() || name.len() > MAX_NAME_BYTES {
            Err(HubError::BadName(what.to_owned()))
        } else {
            Ok(())
        }
    };
    let data = |data: &Json| {
        let bytes = data.to_string().len();
        if bytes > MAX_DATA_BYTES {
            Err(HubError::TooBig(bytes))
        } else {
            Ok(())
        }
    };
    match request {
        Request::Publish { topic, data: value } => {
            name("a topic", topic)?;
            data(value)
        }
        Request::Subscribe { topic } | Request::Unsubscribe { topic } => name("a topic", topic),
        Request::SetPresence {
            key,
            data: value,
            seconds,
        } => {
            name("a presence key", key)?;
            if seconds.is_some_and(|s| !s.is_finite() || s <= 0.0) {
                return Err(HubError::BadSeconds);
            }
            data(value)
        }
        Request::RemovePresence { key } => name("a presence key", key),
        // Checked by the memory store, which answers with why.
        Request::Call { .. } => Ok(()),
    }
}

/// Milliseconds since 1970.
pub fn now() -> u64 {
    axcenity_platform::system_now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The hub: who is connected, what each subscribed to, and presence.
/// Cloning shares it.
#[derive(Clone, Default)]
pub struct Hub(Arc<Mutex<Core>>);

#[derive(Default)]
struct Core {
    peers: BTreeMap<u64, Peer>,
    next: u64,
    /// Each key's presence and the peer that set it.
    presence: BTreeMap<String, (u64, Presence)>,
    /// Sorted maps and queues (RP-03b).
    memory: memory::Memory,
}

struct Peer {
    name: String,
    topics: BTreeSet<String>,
    outbox: Sender<Event>,
    /// Messages it may still publish, and when that was worked out.
    budget: (f64, u64),
}

impl Core {
    fn broadcast(&self, event: &Event) {
        for peer in self.peers.values() {
            let _ = peer.outbox.send(event.clone());
        }
    }

    fn expire(&mut self, now: u64) {
        self.memory.expire(now);
        let gone: Vec<String> = self
            .presence
            .iter()
            .filter(|(_, (_, p))| p.expires.is_some_and(|at| at <= now))
            .map(|(key, _)| key.clone())
            .collect();
        for key in gone {
            self.presence.remove(&key);
            self.broadcast(&Event::Presence {
                key,
                presence: None,
            });
        }
    }
}

impl Hub {
    pub fn new() -> Hub {
        Hub::default()
    }

    fn core(&self) -> MutexGuard<'_, Core> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// A server named `name` in this process (a room) joins.
    pub fn connect(&self, name: &str) -> HubClient {
        let (peer, events) = self.join(name);
        HubClient {
            link: Link::Local {
                hub: self.clone(),
                peer,
            },
            events,
        }
    }

    /// A peer joins: it hears `Reset` and every presence now.
    fn join(&self, name: &str) -> (u64, Receiver<Event>) {
        let (outbox, events) = mpsc::channel();
        let mut core = self.core();
        core.expire(now());
        let _ = outbox.send(Event::Reset);
        for (key, (_, presence)) in &core.presence {
            let _ = outbox.send(Event::Presence {
                key: key.clone(),
                presence: Some(presence.clone()),
            });
        }
        core.next += 1;
        let peer = core.next;
        core.peers.insert(
            peer,
            Peer {
                name: name.to_owned(),
                topics: BTreeSet::new(),
                outbox,
                budget: (PUBLISH_PER_SECOND, now()),
            },
        );
        (peer, events)
    }

    /// A peer leaves (its server stopped or lost the connection): the
    /// presence it set goes.
    fn leave(&self, peer: u64) {
        let mut core = self.core();
        core.peers.remove(&peer);
        let gone: Vec<String> = core
            .presence
            .iter()
            .filter(|(_, (owner, _))| *owner == peer)
            .map(|(key, _)| key.clone())
            .collect();
        for key in gone {
            core.presence.remove(&key);
            core.broadcast(&Event::Presence {
                key,
                presence: None,
            });
        }
    }

    /// Does what `peer` asked.
    fn handle(&self, peer: u64, request: Request) -> Result<(), HubError> {
        check(&request)?;
        let now = now();
        let mut guard = self.core();
        guard.expire(now);
        let Core {
            peers,
            presence,
            memory,
            ..
        } = &mut *guard;
        let Some(from) = peers.get_mut(&peer) else {
            return Ok(());
        };
        let name = from.name.clone();
        let tell_all = |peers: &BTreeMap<u64, Peer>, event: Event| {
            for peer in peers.values() {
                let _ = peer.outbox.send(event.clone());
            }
        };
        match request {
            Request::Publish { topic, data } => {
                let (tokens, at) = from.budget;
                let tokens = (tokens + now.saturating_sub(at) as f64 / 1000.0 * PUBLISH_PER_SECOND)
                    .min(PUBLISH_PER_SECOND);
                if tokens < 1.0 {
                    from.budget = (tokens, now);
                    return Err(HubError::TooFast);
                }
                from.budget = (tokens - 1.0, now);
                let event = Event::Message {
                    topic: topic.clone(),
                    data,
                    from: name,
                    sent: now,
                };
                for peer in peers.values() {
                    if peer.topics.contains(&topic) {
                        let _ = peer.outbox.send(event.clone());
                    }
                }
            }
            Request::Subscribe { topic } => {
                from.topics.insert(topic);
            }
            Request::Unsubscribe { topic } => {
                from.topics.remove(&topic);
            }
            Request::SetPresence { key, data, seconds } => {
                if presence.len() >= MAX_PRESENCE && !presence.contains_key(&key) {
                    return Err(HubError::TooMany);
                }
                let entry = Presence {
                    data,
                    server: name,
                    expires: seconds.map(|s| now + (s * 1000.0) as u64),
                };
                presence.insert(key.clone(), (peer, entry.clone()));
                tell_all(
                    peers,
                    Event::Presence {
                        key,
                        presence: Some(entry),
                    },
                );
            }
            Request::Call { id, call } => {
                let answer = memory.call(call, now);
                let _ = from.outbox.send(Event::Reply { id, answer });
            }
            Request::RemovePresence { key } => {
                if presence.remove(&key).is_some() {
                    tell_all(
                        peers,
                        Event::Presence {
                            key,
                            presence: None,
                        },
                    );
                }
            }
        }
        Ok(())
    }

    /// Takes away presence whose time ran out.
    pub fn expire(&self) {
        self.core().expire(now());
    }

    /// How many items the memory store holds.
    pub fn memory_len(&self) -> usize {
        self.core().memory.len()
    }

    /// How many servers are connected.
    pub fn peer_count(&self) -> usize {
        self.core().peers.len()
    }

    /// The connected servers' names, such as `eu-1/room-3`.
    pub fn peer_names(&self) -> Vec<String> {
        self.core()
            .peers
            .values()
            .map(|peer| peer.name.clone())
            .collect()
    }
}

/// A server's link to the hub: what it asks goes there, and what the hub
/// tells it waits in [`HubClient::poll`].
pub struct HubClient {
    link: Link,
    events: Receiver<Event>,
}

enum Link {
    Local { hub: Hub, peer: u64 },
    Remote(tcp::Remote),
}

impl HubClient {
    /// A link to the hub at `address` (another server's `--hub`), as the
    /// server `name`, with the hub's `secret`. It connects in the
    /// background and again whenever the connection is lost; until then,
    /// what's asked is kept (subscriptions and this server's presence) or
    /// dropped (messages).
    pub fn connect(address: &str, secret: &str, name: &str) -> HubClient {
        let (remote, events) = tcp::Remote::start(address, secret, name);
        HubClient {
            link: Link::Remote(remote),
            events,
        }
    }

    /// Asks the hub for `request`; an error says what's wrong with it.
    pub fn send(&self, request: Request) -> Result<(), HubError> {
        check(&request)?;
        match &self.link {
            Link::Local { hub, peer } => hub.handle(*peer, request),
            Link::Remote(remote) => {
                remote.send(request);
                Ok(())
            }
        }
    }

    /// What the hub said since the last poll, in order.
    pub fn poll(&self) -> Vec<Event> {
        if let Link::Local { hub, .. } = &self.link {
            hub.expire();
        }
        self.events.try_iter().collect()
    }

    /// Whether it's connected to the hub now.
    pub fn is_connected(&self) -> bool {
        match &self.link {
            Link::Local { .. } => true,
            Link::Remote(remote) => remote.is_connected(),
        }
    }
}

impl Drop for HubClient {
    fn drop(&mut self) {
        match &self.link {
            Link::Local { hub, peer } => hub.leave(*peer),
            Link::Remote(remote) => remote.stop(),
        }
    }
}
