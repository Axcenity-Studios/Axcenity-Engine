//! Hosting and joining over a [`Server`] or [`Client`]: the handshake
//! (`handshake`), then the roster, so every end knows who is in the game,
//! then the game's own messages (Phase 64), which `Network` reads and
//! writes.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use crate::PROTOCOL_VERSION;
use crate::handshake::{
    Admission, GameInfo, Message, Peer, Refusal, admit, check_bounds, clean_name, unique_name,
};
use crate::identity::{KeyStore, identify};
use crate::limits::{Kind, Limits};
use crate::replicate::Update;
use crate::transport::{Channel, Client, ConnectionId, LinkStats, Server, ServerEvent};
use crate::turn_away::TurnAway;
use crate::wire::WireMessage;
use axcenity_shield::{
    AddressGuard, Category, ContentMatch, CoolOff, CoolOffPolicy, Identity, JoinFacts, JoinRefusal,
    Link, NetworkPolicy, Requirements,
};

/// The most an [`Message::Update`] holds on the wire before it's sent in
/// parts: a fifth of a channel, so parts flow as acknowledgements come.
pub const PART_BYTES: usize = 1024 * 1024;

/// The biggest join snapshot sent (in parts): a world bigger than this
/// without StreamingEnabled refuses players with a reason. Below the
/// transport's backlog limit, so the parts all fit.
pub const MAX_SNAPSHOT_BYTES: usize = 48 * 1024 * 1024;

/// How long a connection may take to say who it is, and a joining player
/// to hear back, before giving up.
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// A refused connection stays open this long, so the reason arrives
/// before it closes.
const REFUSAL_GRACE: Duration = Duration::from_secs(1);
/// A listen server's own player.
const HOST_PLAYER: u32 = 1;
/// Why a player is flagged for a message the server can't read.
pub const UNREADABLE: &str = "sent a message the server can't read";
/// Why a player is flagged for a message only the server sends.
pub const NOT_A_PLAYERS: &str = "sent a message only the server sends";

/// Something a session tells its game.
#[derive(Clone, Debug, PartialEq)]
pub enum SessionEvent {
    /// Someone else is in the game: they go in `Players`.
    Joined(Peer),
    /// They left.
    Left(u32),
    /// The host took this player in, with this name.
    Welcomed(Peer),
    /// The join failed or was refused, with why.
    Failed(String),
    /// Player `from`'s device sent something breaking a rule (over a
    /// budget, unreadable, or only the server's to send), so it was
    /// dropped: at most once a frame for each reason (MP3); the host's
    /// Shield decides how often one counts (`flag_every_seconds`).
    Flagged {
        from: u32,
        reason: &'static str,
        /// For a budget run dry, how fast the device sent against what the
        /// budget allows (Shield's evidence).
        observed: Option<axcenity_shield::Observation>,
    },
    /// The connection to the host was lost after joining (it crashed,
    /// stopped or the network failed), with why: the device may rejoin
    /// (multiplayer readiness MP2).
    Lost(String),
    /// The host turned a join request away (logged on the host and kept
    /// as Shield evidence, Phase 4): why, worded for the host with where
    /// it came from, under which rule, and from which address.
    Refused {
        why: String,
        rule: &'static str,
        category: Category,
        address: Option<std::net::IpAddr>,
    },
    /// An address refused too often is turned away for a while (Shield
    /// Phase 4).
    CooledOff(CoolOff),
    /// The game's Shield requirements turned a player away (Phase 3): who
    /// they said they were, how they came, and why.
    JoinRefused {
        name: String,
        user_id: u64,
        identity: Identity,
        refusal: JoinRefusal,
        from: String,
    },
    /// The game's Shield requirements let player `player` in with
    /// something to keep as evidence (Phase 7: game content that isn't the
    /// host's).
    JoinNoted { player: u32, note: JoinRefusal },
    /// The server's world, for this player, whose Player is `you`.
    Snapshot { you: u64, update: Update },
    /// What changed in the server's world.
    Update(Update),
    /// A RemoteEvent or RemoteFunction message from player `from` (on the
    /// host), or from the server (`from` 0, on a player's device).
    Remote { from: u32, message: WireMessage },
    /// What came on the unreliable channel from player `from` (or the
    /// server, 0): motion, newest first wins.
    Datagram { from: u32, bytes: Vec<u8> },
    /// The parts this device now moves besides its character.
    Ownership(Vec<u64>),
    /// Where the server has this device's character.
    Correction(Update),
    /// Player `from` sent a chat message (on the host).
    Chat { from: u32, text: String },
    /// A chat message from the server for everyone: from a Player (a
    /// network ID), or 0 for a system message.
    ChatLine { player: u64, text: String },
    /// Player `from` typed a console command for the server (on the host).
    Console { from: u32, line: String },
    /// Player `from` asked for what's around `position` (on the host).
    StreamAround {
        from: u32,
        request: u64,
        position: [f32; 3],
    },
    /// The server sent what's around a place this device asked for.
    StreamedAround(u64),
    /// Chunks of Terrains server Scripts changed (SC3).
    TerrainPatch(Vec<crate::terrain_sync::WireTerrainChunk>),
    /// Item records of containers this player may see (AE-01.2).
    Items(Vec<crate::item_sync::WireContainer>),
    /// Sounds and particle bursts the server's Scripts started.
    Effects {
        sounds: Vec<crate::effects::WireSound>,
        emits: Vec<(u64, u32)>,
    },
    /// The multi-room server put this device in room `room`, called
    /// `name`.
    InRoom { room: String, name: String },
    /// This device moved to room `room`: it greets again, and the room's
    /// players and world follow as at a join.
    Transferred { room: String, name: String },
    /// A move this device asked for wasn't made, and why.
    TransferRefused(String),
    /// The server sent this device to another server (a join link).
    Redirected(String),
}

/// What a host is.
pub struct HostSettings {
    pub game: GameInfo,
    /// Players at most, the host's own among them.
    pub max_players: usize,
    pub password: Option<String>,
    /// A listen server's own player's name; `None` for a dedicated server.
    pub own_player: Option<String>,
}

/// A game hosted on this device.
pub struct Host {
    server: Server,
    settings: HostSettings,
    /// The host's own player, for a listen server.
    own: Option<Peer>,
    /// Connections that haven't said who they are yet, since when.
    waiting: BTreeMap<ConnectionId, (u64, Duration)>,
    /// Connections so far, so they're greeted in the order they came.
    arrivals: u64,
    /// Refused connections, since when, until they close.
    refused: BTreeMap<ConnectionId, Duration>,
    players: BTreeMap<ConnectionId, Peer>,
    /// Each player's rejoin key (see [`Message::Welcome`]).
    rejoin_keys: BTreeMap<ConnectionId, u64>,
    /// What each player may still send (MP3).
    limits: BTreeMap<ConnectionId, Limits>,
    clock: Duration,
    next_id: u32,
    /// The key each `UserId` proved itself with first (R21.3).
    keys: KeyStore,
    /// Players who proved their `UserId` (with a key, or by Steam).
    verified: BTreeSet<ConnectionId>,
    /// Each kind of traffic's budget (Axcenity Shield's network policy).
    budgets: NetworkPolicy,
    /// Who may join (Axcenity Shield's requirements, Phase 3).
    requirements: Requirements,
    /// The game's content hash as the host loaded it (Shield Phase 7).
    content: Option<String>,
    /// Known-bad builds' content hashes, and why (a rule bundle's, Shield
    /// Phase 10).
    blocked_content: std::collections::BTreeMap<String, String>,
    /// Addresses refused too often, turned away (Shield Phase 4).
    guard: AddressGuard,
    cool_off: CoolOffPolicy,
    /// Cool-offs and bans, shared with the token port (Shield Phase 6).
    turn_away: TurnAway,
}

/// A secret no one can guess: a player's rejoin key. Never 0, which
/// means "no key".
/// A random number naming a hosting session in Shield's evidence.
pub(crate) fn fresh_session_id() -> u64 {
    fresh_key()
}

fn fresh_key() -> u64 {
    use ring::rand::SecureRandom;
    let mut bytes = [0; 8];
    loop {
        if ring::rand::SystemRandom::new().fill(&mut bytes).is_err() {
            // No system randomness: no key, so this player can't rejoin
            // in place of a lost connection (they still join as new).
            return 0;
        }
        let key = u64::from_le_bytes(bytes);
        if key != 0 {
            return key;
        }
    }
}

impl Host {
    pub fn new(server: Server, settings: HostSettings) -> Host {
        let own = settings.own_player.as_ref().map(|name| Peer {
            id: HOST_PLAYER,
            name: name.clone(),
            display_name: name.clone(),
            user_id: 0,
        });
        Host {
            server,
            settings,
            own,
            waiting: BTreeMap::new(),
            arrivals: 0,
            refused: BTreeMap::new(),
            players: BTreeMap::new(),
            rejoin_keys: BTreeMap::new(),
            limits: BTreeMap::new(),
            clock: Duration::ZERO,
            next_id: HOST_PLAYER + 1,
            keys: KeyStore::default(),
            verified: BTreeSet::new(),
            budgets: NetworkPolicy::STANDARD,
            requirements: Requirements::default(),
            content: None,
            blocked_content: std::collections::BTreeMap::new(),
            guard: AddressGuard::default(),
            cool_off: CoolOffPolicy::OFF,
            turn_away: TurnAway::default(),
        }
    }

    /// Cool-offs and bans this host shares with its token port (Shield
    /// Phase 6): the host's `Network` keeps the bans in it.
    pub fn set_turn_away(&mut self, turn_away: TurnAway) {
        self.turn_away = turn_away;
    }

    /// The address player `peer` connected from.
    pub fn address_of_player(&self, peer: u32) -> Option<std::net::IpAddr> {
        let connection = self.connection_of(peer)?;
        Some(self.server.address_of(connection)?.ip())
    }

    /// When an address refused too often is turned away (the game's
    /// Shield policy; never until set).
    pub fn set_cool_off(&mut self, cool_off: CoolOffPolicy) {
        self.cool_off = cool_off;
    }

    /// Whether this computer's own addresses are never turned away: true
    /// but in tests that need them to be.
    pub fn spare_this_computer(&mut self, spare: bool) {
        self.guard.spare_this_computer(spare);
    }

    /// Counts a refusal of connection `id` towards cooling its address
    /// off: the event that says so, if it's the one too many.
    fn note_refusal(&mut self, id: ConnectionId) -> Option<SessionEvent> {
        let address = self.server.address_of(id)?.ip();
        let now = self.clock.as_secs_f64();
        let cool_off = self.guard.refused(&self.cool_off, address, now)?;
        // The token port turns it away too (Phase 6).
        self.turn_away.cool_off(address, cool_off.seconds);
        Some(SessionEvent::CooledOff(cool_off))
    }

    /// Who may join from now on (the game's Shield requirements; none
    /// until set).
    pub fn set_requirements(&mut self, requirements: Requirements) {
        self.requirements = requirements;
    }

    /// The game's content hash as the host loaded it, which joining
    /// players' are compared with (Shield Phase 7); `None` checks none.
    pub fn set_content(&mut self, content: Option<String>) {
        self.content = content.filter(|content| !content.is_empty());
    }

    /// The content hashes of known-bad builds, refused whatever the
    /// requirements say, with why (Shield Phase 10).
    pub fn set_blocked_content(&mut self, blocked: std::collections::BTreeMap<String, String>) {
        self.blocked_content = blocked;
    }

    /// How a joining player's content hash compares with the host's.
    fn content_match(&self, theirs: &str, link: Link) -> ContentMatch {
        let Some(ours) = &self.content else {
            return ContentMatch::Unchecked;
        };
        match theirs {
            // In the host's own process: the host's game.
            "" if link == Link::Host => ContentMatch::Same,
            "" => ContentMatch::Missing,
            theirs if theirs == ours => ContentMatch::Same,
            _ => ContentMatch::Different,
        }
    }

    /// The budgets players' devices are held to from now on (the game's
    /// Shield policy; the Standard profile's until set).
    pub fn set_budgets(&mut self, budgets: NetworkPolicy) {
        self.budgets = budgets;
    }

    /// How player `id`'s identity was proved, for Shield's evidence.
    pub fn identity_of(&self, id: u32) -> Identity {
        if self.own.as_ref().is_some_and(|own| own.id == id) {
            return Identity::Host;
        }
        let Some(connection) = self
            .players
            .iter()
            .find_map(|(connection, peer)| (peer.id == id).then_some(*connection))
        else {
            return Identity::Unverified;
        };
        if self.server.steam_id_of(connection).is_some() {
            Identity::Steam
        } else if self.server.is_loopback(connection) {
            Identity::Host
        } else if self.verified.contains(&connection) {
            Identity::Key
        } else {
            Identity::Unverified
        }
    }

    /// Keeps the key each `UserId` proved itself with in `data_folder` (a
    /// server's own, never a project), so a server started again still
    /// knows them; without it they're kept for this run only.
    pub fn set_key_folder(&mut self, data_folder: Option<&std::path::Path>) {
        self.keys = KeyStore::in_folder(data_folder);
    }

    /// Whether player `id` proved their `UserId`: with their key on a
    /// secured server, or by Steam. The host's own player and loopback
    /// players (in this process) have.
    pub fn is_verified(&self, id: u32) -> bool {
        if self.own.as_ref().is_some_and(|own| own.id == id) {
            return true;
        }
        self.players
            .iter()
            .any(|(connection, peer)| peer.id == id && self.verified.contains(connection))
    }

    /// The UDP port it listens on; `None` in memory.
    pub fn port(&self) -> Option<u16> {
        self.server.port()
    }

    pub fn server(&self) -> &Server {
        &self.server
    }

    /// Nobody here, and nobody on the way: no player, no connection
    /// waiting to say who it is or closing after a refusal, and no
    /// connection open in renet. A listen server's own player counts.
    pub fn is_empty(&self) -> bool {
        self.own.is_none()
            && self.players.is_empty()
            && self.waiting.is_empty()
            && self.refused.is_empty()
            && self.server.connection_count() == 0
    }

    pub fn server_mut(&mut self) -> &mut Server {
        &mut self.server
    }

    pub fn settings(&self) -> &HostSettings {
        &self.settings
    }

    /// Everyone in the game, the host's own player first.
    pub fn players(&self) -> Vec<Peer> {
        self.own
            .iter()
            .chain(self.players.values())
            .cloned()
            .collect()
    }

    /// Receives: takes in connections, join requests and departures.
    pub fn update(&mut self, elapsed: Duration) -> Vec<SessionEvent> {
        self.clock += elapsed;
        let mut events = Vec::new();
        for event in self.server.update(elapsed) {
            match event {
                ServerEvent::Connected(id) => {
                    // From an address cooling off: told so, not heard.
                    let now = self.clock.as_secs_f64();
                    let cooling = self
                        .server
                        .address_of(id)
                        .and_then(|address| self.guard.cooling(address.ip(), now));
                    if let Some(seconds) = cooling {
                        let minutes = (seconds / 60.0).ceil().max(1.0);
                        self.send(
                            id,
                            &Message::Refused {
                                reason: format!(
                                    "Too many join requests from your address were refused: \
                                     try again in {minutes} minute{}.",
                                    if minutes == 1.0 { "" } else { "s" }
                                ),
                            },
                        );
                        self.refused.insert(id, self.clock);
                        continue;
                    }
                    // From a banned address range (Shield Phase 6).
                    let banned = self
                        .server
                        .address_of(id)
                        .and_then(|address| self.turn_away.address_ban(address.ip()));
                    if let Some(ban) = banned {
                        self.send(
                            id,
                            &Message::Refused {
                                reason: ban.to_player(),
                            },
                        );
                        self.refused.insert(id, self.clock);
                        events.push(SessionEvent::Refused {
                            why: format!(
                                "Refused a connection from a banned address range (ban {}{})",
                                ban.id,
                                self.server
                                    .describe(id)
                                    .map(|address| format!(", {address}"))
                                    .unwrap_or_default()
                            ),
                            rule: axcenity_shield::JOIN_BANNED,
                            category: Category::Identity,
                            address: self.server.address_of(id).map(|address| address.ip()),
                        });
                        continue;
                    }
                    self.arrivals += 1;
                    self.waiting.insert(id, (self.arrivals, self.clock));
                }
                ServerEvent::Disconnected { id, reason } => {
                    self.waiting.remove(&id);
                    self.refused.remove(&id);
                    self.rejoin_keys.remove(&id);
                    self.limits.remove(&id);
                    self.verified.remove(&id);
                    if let Some(peer) = self.players.remove(&id) {
                        log::info!("{} left: {reason}", peer.name);
                        self.broadcast(&Message::Left { id: peer.id });
                        events.push(SessionEvent::Left(peer.id));
                    }
                }
            }
        }
        let mut waiting: Vec<(u64, ConnectionId, Duration)> = self
            .waiting
            .iter()
            .map(|(&id, &(arrival, since))| (arrival, id, since))
            .collect();
        waiting.sort();
        for (_, id, since) in waiting {
            match self.server.receive(id, Channel::ReliableOrdered) {
                Some(bytes) => {
                    self.waiting.remove(&id);
                    let hello = Message::from_bytes(&bytes);
                    events.extend(self.greet(id, hello, bytes.len()));
                }
                None if self.clock - since > HANDSHAKE_TIMEOUT => {
                    self.waiting.remove(&id);
                    let refusal = Refusal::silent();
                    events.push(self.refused_event(id, &refusal));
                    events.extend(self.note_refusal(id));
                    self.server.disconnect(id);
                }
                None => {}
            }
        }
        // Then the players' game messages, each within its budget (MP3).
        let clock = self.clock;
        let mut flags: Vec<(ConnectionId, u32, &'static str, Option<Kind>)> = Vec::new();
        // Moves asked of a host without rooms (a multi-room host's router
        // answers them before its rooms see them).
        let mut no_rooms: Vec<ConnectionId> = Vec::new();
        for (&id, peer) in &self.players {
            let budgets = &self.budgets;
            let limits = self
                .limits
                .entry(id)
                .or_insert_with(|| Limits::new(clock, budgets));
            let mut flag = |reason: &'static str| {
                let kind = Kind::ALL.into_iter().find(|kind| kind.reason() == reason);
                flags.push((id, peer.id, reason, kind));
            };
            while let Some(bytes) = self.server.receive(id, Channel::ReliableOrdered) {
                if !limits.take(Kind::Bytes, bytes.len() as f64, clock, budgets) {
                    flag(Kind::Bytes.reason());
                    continue;
                }
                let (kind, event) = match Message::from_bytes(&bytes) {
                    Some(Message::Remote { message }) => (
                        Kind::Remote,
                        SessionEvent::Remote {
                            from: peer.id,
                            message,
                        },
                    ),
                    Some(Message::Chat { text }) => (
                        Kind::Chat,
                        SessionEvent::Chat {
                            from: peer.id,
                            text,
                        },
                    ),
                    Some(Message::Console { line }) => (
                        Kind::Console,
                        SessionEvent::Console {
                            from: peer.id,
                            line,
                        },
                    ),
                    // NaN or infinity: no place to stream around (BUG-005).
                    Some(Message::StreamAround { position, .. })
                        if !position.iter().all(|n| n.is_finite()) =>
                    {
                        flag(UNREADABLE);
                        continue;
                    }
                    Some(Message::StreamAround { request, position }) => (
                        Kind::Stream,
                        SessionEvent::StreamAround {
                            from: peer.id,
                            request,
                            position,
                        },
                    ),
                    Some(Message::TransferRoom { .. }) => {
                        if limits.take(Kind::Console, 1.0, clock, budgets) {
                            no_rooms.push(id);
                        } else {
                            flag(Kind::Console.reason());
                        }
                        continue;
                    }
                    // Tables nested too deep, or bytes that aren't a message.
                    None => {
                        flag(UNREADABLE);
                        continue;
                    }
                    Some(_) => {
                        flag(NOT_A_PLAYERS);
                        continue;
                    }
                };
                if limits.take(kind, 1.0, clock, budgets) {
                    events.push(event);
                } else {
                    flag(kind.reason());
                }
            }
            while let Some(bytes) = self.server.receive(id, Channel::Unreliable) {
                // An unreliable NetworkEvent's firing counts as a remote
                // message (RP-06), not against the motion datagrams.
                let kind = if bytes.first() == Some(&crate::wire::REMOTE_TAG) {
                    Kind::Remote
                } else {
                    Kind::Datagram
                };
                if !limits.take(Kind::Bytes, bytes.len() as f64, clock, budgets) {
                    flag(Kind::Bytes.reason());
                } else if !limits.take(kind, 1.0, clock, budgets) {
                    flag(kind.reason());
                } else {
                    events.push(SessionEvent::Datagram {
                        from: peer.id,
                        bytes,
                    });
                }
            }
        }
        for id in no_rooms {
            self.send(
                id,
                &Message::TransferRefused {
                    reason: "This server has no other rooms.".to_owned(),
                },
            );
        }
        // One flag a frame for each player and reason, however much their
        // device sent: how often a flag counts is the game's Shield policy
        // (`flag_every_seconds`, Phase 5), which the host applies.
        let mut seen = std::collections::BTreeSet::new();
        for (id, from, reason, kind) in flags {
            if seen.insert((from, reason)) {
                let observed = kind.zip(self.limits.get(&id)).map(|(kind, limits)| {
                    let quantity = match kind {
                        Kind::Bytes => "bytes",
                        _ => "messages",
                    };
                    axcenity_shield::Observation::new(
                        quantity,
                        limits.rate(kind, clock).round(),
                        self.budgets.budget(kind).per_second,
                        "per second",
                    )
                });
                events.push(SessionEvent::Flagged {
                    from,
                    reason,
                    observed,
                });
            }
        }
        let clock = self.clock;
        let server = &mut self.server;
        self.refused.retain(|&id, &mut since| {
            let keep = clock - since < REFUSAL_GRACE;
            if !keep {
                server.disconnect(id);
            }
            keep
        });
        events
    }

    /// A refusal of connection `id`, for the host's log and evidence.
    fn refused_event(&self, id: ConnectionId, refusal: &Refusal) -> SessionEvent {
        let from = self
            .server
            .describe(id)
            .map(|address| format!(" from {address}"))
            .unwrap_or_default();
        SessionEvent::Refused {
            why: format!("{}{from}", refusal.for_host),
            rule: refusal.rule,
            category: refusal.category(),
            address: self.server.address_of(id).map(|address| address.ip()),
        }
    }

    /// Answers a connection's first message: a Welcome, or a refusal.
    fn greet(
        &mut self,
        id: ConnectionId,
        hello: Option<Message>,
        size: usize,
    ) -> Vec<SessionEvent> {
        let from = self
            .server
            .describe(id)
            .map(|address| format!(" from {address}"))
            .unwrap_or_default();
        // A player back after losing their connection, which the host
        // hasn't noticed is gone yet (netcode waits 15 seconds): their old
        // connection doesn't count, and goes once they're let in.
        let stale = match &hello {
            Some(Message::Hello { rejoin, .. }) if *rejoin != 0 => self
                .rejoin_keys
                .iter()
                .find(|&(&connection, &key)| key == *rejoin && connection != id)
                .map(|(&connection, _)| connection),
            _ => None,
        };
        let admission = Admission {
            game: &self.settings.game,
            password: self.settings.password.as_deref(),
            players: self.own.iter().count() + self.players.len() - usize::from(stale.is_some()),
            max_players: self.settings.max_players,
        };
        let admitted =
            check_bounds(hello.as_ref(), size).and_then(|()| admit(hello.as_ref(), &admission));
        if let Err(refusal) = admitted {
            self.send(
                id,
                &Message::Refused {
                    reason: refusal.to_player.clone(),
                },
            );
            self.refused.insert(id, self.clock);
            let mut events = vec![self.refused_event(id, &refusal)];
            if refusal.counts_against_address() {
                events.extend(self.note_refusal(id));
            }
            return events;
        }
        let Some(Message::Hello {
            name,
            user_id,
            content,
            ..
        }) = hello
        else {
            unreachable!("admit only takes a Hello")
        };
        // Over Steam the player is the Steam account on the connection, as
        // Steam checked it, not whatever their device says (SH3). Else the
        // UserId their token's request proved, or the one they say
        // (`identity.rs`). A loopback player is in this process: what it
        // says is what the host says.
        let (user_id, verified) = match self.server.steam_id_of(id) {
            Some(account) => (u64::from(account.account_id()), true),
            None if self.server.is_loopback(id) => (user_id, true),
            None => {
                let on_steam = self.server.is_on_steam();
                let who = match self.server.take_claim(id) {
                    Some(claim) => identify(&mut self.keys, claim.user_id, claim.key, on_steam),
                    None => identify(&mut self.keys, user_id, None, on_steam),
                };
                if let Some(moved) = &who.moved {
                    log::warn!("{}{from} {moved}", name.trim());
                }
                (who.user_id, who.verified)
            }
        };
        let link = self.server.link_of(id);
        let facts = JoinFacts {
            link,
            verified,
            content: self.content_match(&content, link),
        };
        // A banned player (Shield Phase 6), then the game's requirements.
        let banned = self.turn_away.player_ban(user_id).map(|ban| JoinRefusal {
            rule: axcenity_shield::JOIN_BANNED,
            category: Category::Identity,
            to_player: ban.to_player(),
            for_host: format!("banned (ban {}): {}", ban.id, ban.reason),
        });
        let blocked = self
            .blocked_content
            .get(&content.to_ascii_lowercase())
            .map(|why| axcenity_shield::blocked_build(why));
        if let Some(refusal) = banned
            .or(blocked)
            .or_else(|| self.requirements.check_join(&facts))
        {
            self.send(
                id,
                &Message::Refused {
                    reason: refusal.to_player.clone(),
                },
            );
            self.refused.insert(id, self.clock);
            let identity = match link {
                Link::Host => Identity::Host,
                Link::Steam => Identity::Steam,
                _ if verified => Identity::Key,
                _ => Identity::Unverified,
            };
            let mut events = vec![SessionEvent::JoinRefused {
                name: clean_name(&name),
                user_id,
                identity,
                refusal,
                from,
            }];
            events.extend(self.note_refusal(id));
            return events;
        }
        let mut events = Vec::new();
        if let Some(old) = stale {
            self.rejoin_keys.remove(&old);
            self.limits.remove(&old);
            self.verified.remove(&old);
            if let Some(peer) = self.players.remove(&old) {
                log::info!("{} is back: their lost connection is dropped", peer.name);
                self.broadcast(&Message::Left { id: peer.id });
                events.push(SessionEvent::Left(peer.id));
            }
            self.server.disconnect(old);
        }
        let everyone = self.players();
        // Without newlines, zero-width or right-to-left marks (EA07-7).
        let name = clean_name(&name);
        let display_name = match name.as_str() {
            "" => "Player".to_owned(),
            name => name.to_owned(),
        };
        let name = unique_name(&name, everyone.iter().map(|peer| peer.name.as_str()));
        let peer = Peer {
            id: self.next_id,
            name,
            display_name,
            user_id,
        };
        self.next_id += 1;
        let rejoin = fresh_key();
        self.rejoin_keys.insert(id, rejoin);
        self.send(
            id,
            &Message::Welcome {
                you: peer.clone(),
                players: everyone,
                rejoin,
            },
        );
        self.broadcast(&Message::Joined {
            player: peer.clone(),
        });
        log::info!("{} joined{from}", peer.name);
        self.players.insert(id, peer.clone());
        if verified {
            self.verified.insert(id);
        }
        self.limits
            .insert(id, Limits::new(self.clock, &self.budgets));
        let player = peer.id;
        events.push(SessionEvent::Joined(peer));
        if let Some(note) = self.requirements.note_join(&facts) {
            events.push(SessionEvent::JoinNoted { player, note });
        }
        events
    }

    /// Sends `message` to connection `id`, in order with the rest. An
    /// [`Message::Update`] or join snapshot over [`PART_BYTES`] goes as
    /// several, so a burst of changes or a big world fits the channel
    /// (engineering audit EA07-14). A snapshot over [`MAX_SNAPSHOT_BYTES`]
    /// refuses the player with a reason.
    fn send(&mut self, id: ConnectionId, message: &Message) {
        let bytes = message.to_bytes();
        if bytes.len() <= PART_BYTES {
            self.server.send(id, Channel::ReliableOrdered, bytes);
            return;
        }
        match message {
            Message::Update { update } => {
                for update in update.clone().split(PART_BYTES) {
                    let part = Message::Update { update }.to_bytes();
                    self.server.send(id, Channel::ReliableOrdered, part);
                }
            }
            Message::Snapshot { you, update } if bytes.len() <= MAX_SNAPSHOT_BYTES => {
                // In parts the device holds until the last, the Snapshot,
                // so it starts on the whole world at once.
                let mut parts = update.clone().split(PART_BYTES);
                let last = parts.pop().expect("never empty");
                for update in parts {
                    let part = Message::SnapshotPart { update }.to_bytes();
                    self.server.send(id, Channel::ReliableOrdered, part);
                }
                let last = Message::Snapshot {
                    you: *you,
                    update: last,
                }
                .to_bytes();
                self.server.send(id, Channel::ReliableOrdered, last);
            }
            Message::Snapshot { .. } => {
                let megabytes = bytes.len() as f64 / (1024.0 * 1024.0);
                let who = self
                    .players
                    .get(&id)
                    .map_or_else(|| "a player".to_owned(), |peer| peer.name.clone());
                log::warn!(
                    "{who} can't join: the world is {megabytes:.1} MB, too big to send. Turn on Workspace.StreamingEnabled, or make the world smaller"
                );
                let reason = format!(
                    "This game's world is too big to send ({megabytes:.1} MB). Its maker can turn on StreamingEnabled."
                );
                self.server.send(
                    id,
                    Channel::ReliableOrdered,
                    Message::Refused { reason }.to_bytes(),
                );
                self.refused.insert(id, self.clock);
            }
            _ => self.server.send(id, Channel::ReliableOrdered, bytes),
        }
    }

    /// Sends `message` to every player in the game.
    fn broadcast(&mut self, message: &Message) {
        let ids: Vec<ConnectionId> = self.players.keys().copied().collect();
        for id in ids {
            self.send(id, message);
        }
    }

    /// Sends `message` to player `peer` (by their id), if they're in.
    pub fn send_to(&mut self, peer: u32, message: &Message) {
        if let Some(connection) = self.connection_of(peer) {
            self.send(connection, message);
        }
    }

    /// Sends `bytes` to player `peer` on the unreliable channel.
    pub fn send_datagram(&mut self, peer: u32, bytes: Vec<u8>) {
        if let Some(connection) = self.connection_of(peer) {
            self.server.send(connection, Channel::Unreliable, bytes);
        }
    }

    /// A room's server on a multi-room host: asks the router to move
    /// player `peer` to the room `to` asks for, with `arrival` (JSON text)
    /// for that room. False when this server has no rooms or `peer` isn't
    /// in.
    pub fn move_to_room(
        &mut self,
        peer: u32,
        to: crate::rooms::RoomRequest,
        arrival: Option<String>,
    ) -> bool {
        match self.connection_of(peer) {
            Some(connection) => self.server.move_to_room(connection, to, arrival),
            None => false,
        }
    }

    /// Moves the router refused since the last take: each player's peer id
    /// and why.
    pub fn take_refused_moves(&mut self) -> Vec<(u32, String)> {
        let refused = self.server.take_refused_moves();
        refused
            .into_iter()
            .filter_map(|(connection, reason)| Some((self.players.get(&connection)?.id, reason)))
            .collect()
    }

    /// What player `peer` carried from the room it was moved from.
    pub fn arrival_of(&self, peer: u32) -> Option<String> {
        self.server
            .arrival(self.connection_of(peer)?)
            .map(str::to_owned)
    }

    fn connection_of(&self, peer: u32) -> Option<ConnectionId> {
        self.players
            .iter()
            .find(|(_, p)| p.id == peer)
            .map(|(&connection, _)| connection)
    }

    /// How player `peer`'s connection is doing.
    pub fn stats_of(&self, peer: u32) -> Option<LinkStats> {
        self.server.stats(self.connection_of(peer)?)
    }

    /// Every byte sent to player `peer` so far, on the loopback.
    pub fn loopback_bytes_sent_to(&self, peer: u32) -> Option<u64> {
        self.server.loopback_bytes_sent(self.connection_of(peer)?)
    }

    /// Takes player `peer` out of the game, as `Player:Kick` does: they're
    /// told `reason`, and the connection closes a moment later.
    pub fn kick(&mut self, peer: u32, reason: &str) {
        if let Some(connection) = self.connection_of(peer) {
            self.send(
                connection,
                &Message::Refused {
                    reason: reason.to_owned(),
                },
            );
            self.refused.insert(connection, self.clock);
        }
    }

    /// Sends what's queued.
    pub fn flush(&mut self) {
        self.server.flush();
    }

    /// Stops hosting, telling every player and every connection still
    /// joining why first (`Refused`), so their devices show `reason` and
    /// don't try to rejoin (EA07-12).
    pub fn shut_down_saying(&mut self, reason: &str) {
        let connections: Vec<ConnectionId> = self
            .players
            .keys()
            .chain(self.waiting.keys())
            .copied()
            .collect();
        for connection in connections {
            self.send(
                connection,
                &Message::Refused {
                    reason: reason.to_owned(),
                },
            );
        }
        self.flush();
        self.shut_down();
    }

    /// Stops hosting, telling every player.
    pub fn shut_down(&mut self) {
        self.server.shut_down();
        self.players.clear();
    }
}

enum JoinState {
    /// Waiting for the connection, then the host's answer.
    Asking,
    /// In the game as `you`.
    In {
        you: Peer,
    },
    Over,
}

/// Joining a game hosted elsewhere.
pub struct Join {
    client: Client,
    hello: Message,
    /// When the Hello went, once it has.
    asked: Option<Duration>,
    state: JoinState,
    clock: Duration,
    /// The key the host gave this player to rejoin with.
    rejoin_key: u64,
    /// The parts of a join snapshot so far, waiting for its last
    /// ([`Message::SnapshotPart`]).
    snapshot_parts: Vec<crate::replicate::Op>,
    /// The room a multi-room server put this device in ([`Message::InRoom`]).
    room: Option<String>,
}

impl Join {
    /// Joins through `client` as `name` (the host may number it), with this
    /// install's `user_id`.
    pub fn start(
        client: Client,
        game: &GameInfo,
        name: &str,
        password: Option<String>,
        user_id: u64,
    ) -> Join {
        Join {
            client,
            hello: Message::Hello {
                protocol: PROTOCOL_VERSION,
                game: game.name.clone(),
                version: game.version.clone(),
                name: name.to_owned(),
                password,
                user_id,
                defaults: crate::handshake::class_defaults(),
                rejoin: 0,
                content: String::new(),
                room: String::new(),
            },
            asked: None,
            state: JoinState::Asking,
            clock: Duration::ZERO,
            rejoin_key: 0,
            snapshot_parts: Vec::new(),
            room: None,
        }
    }

    /// Asks a multi-room server for `room` ([`crate::rooms::RoomRequest`]'s
    /// text: empty for any, `new`, or a room's ID).
    pub fn in_room(mut self, room: &str) -> Join {
        if let Message::Hello { room: hello, .. } = &mut self.hello {
            *hello = room.to_owned();
        }
        self
    }

    /// The room a multi-room server has this device in, if it has rooms.
    pub fn room(&self) -> Option<&str> {
        self.room.as_deref()
    }

    /// Asks the multi-room server to move this player to the room `to`
    /// asks for: [`SessionEvent::Transferred`] or
    /// [`SessionEvent::TransferRefused`] follows.
    pub fn move_to_room(&mut self, to: crate::rooms::RoomRequest) {
        self.send(&Message::TransferRoom { to });
    }

    /// Says the game's content hash is `content` (Shield Phase 7), for
    /// the host to compare with its own.
    pub fn with_content(mut self, content: Option<&str>) -> Join {
        if let Message::Hello { content: hello, .. } = &mut self.hello {
            *hello = content.unwrap_or_default().to_owned();
        }
        self
    }

    /// Joins again after losing the connection, with the key the host gave
    /// last time, so the host drops the old connection (MP2).
    pub fn rejoining(mut self, key: u64) -> Join {
        if let Message::Hello { rejoin, .. } = &mut self.hello {
            *rejoin = key;
        }
        self
    }

    /// The key to rejoin with, once the host took this player in; 0 before.
    pub fn rejoin_key(&self) -> u64 {
        self.rejoin_key
    }

    /// Whether the connection is encrypted with a connect token (MP4).
    pub fn is_secured(&self) -> bool {
        self.client.is_secured()
    }

    /// How the connection reached the host (MP5).
    pub fn route(&self) -> Option<crate::relayed::Route> {
        self.client.route()
    }

    /// This player, once the host took them in.
    pub fn you(&self) -> Option<&Peer> {
        match &self.state {
            JoinState::In { you } => Some(you),
            _ => None,
        }
    }

    pub fn is_over(&self) -> bool {
        matches!(self.state, JoinState::Over)
    }

    /// Receives: the connection, the host's answer, and the roster.
    pub fn update(&mut self, elapsed: Duration) -> Vec<SessionEvent> {
        self.clock += elapsed;
        self.client.update(elapsed);
        if self.is_over() {
            return Vec::new();
        }
        if let Some(reason) = self.client.ended() {
            let reason = reason.to_owned();
            let was_in = matches!(self.state, JoinState::In { .. });
            self.state = JoinState::Over;
            return vec![if was_in {
                SessionEvent::Lost(reason)
            } else {
                SessionEvent::Failed(reason)
            }];
        }
        if self.client.is_connected() && self.asked.is_none() {
            self.client
                .send(Channel::ReliableOrdered, self.hello.to_bytes());
            self.asked = Some(self.clock);
        }
        let mut events = Vec::new();
        while let Some(bytes) = self.client.receive(Channel::ReliableOrdered) {
            match Message::from_bytes(&bytes) {
                Some(Message::Welcome {
                    you,
                    players,
                    rejoin,
                }) => {
                    self.rejoin_key = rejoin;
                    events.push(SessionEvent::Welcomed(you.clone()));
                    events.extend(players.into_iter().map(SessionEvent::Joined));
                    self.state = JoinState::In { you };
                }
                Some(Message::Refused { reason }) => {
                    self.client.disconnect();
                    self.state = JoinState::Over;
                    events.push(SessionEvent::Failed(reason));
                    return events;
                }
                Some(Message::Joined { player }) => events.push(SessionEvent::Joined(player)),
                Some(Message::Left { id }) => events.push(SessionEvent::Left(id)),
                Some(Message::SnapshotPart { update }) => {
                    self.snapshot_parts.extend(update.ops);
                }
                Some(Message::Snapshot { you, mut update }) => {
                    if !self.snapshot_parts.is_empty() {
                        let mut ops = std::mem::take(&mut self.snapshot_parts);
                        ops.append(&mut update.ops);
                        update.ops = ops;
                    }
                    events.push(SessionEvent::Snapshot { you, update });
                }
                Some(Message::Update { update }) => events.push(SessionEvent::Update(update)),
                Some(Message::Remote { message }) => {
                    events.push(SessionEvent::Remote { from: 0, message });
                }
                Some(Message::Ownership { parts }) => events.push(SessionEvent::Ownership(parts)),
                Some(Message::Correction { update }) => {
                    events.push(SessionEvent::Correction(update));
                }
                Some(Message::ChatLine { player, text }) => {
                    events.push(SessionEvent::ChatLine { player, text });
                }
                Some(Message::TerrainPatch { chunks }) => {
                    events.push(SessionEvent::TerrainPatch(chunks));
                }
                Some(Message::Items { containers }) => {
                    events.push(SessionEvent::Items(containers));
                }
                Some(Message::Effects { sounds, emits }) => {
                    events.push(SessionEvent::Effects { sounds, emits });
                }
                Some(Message::StreamedAround { request }) => {
                    events.push(SessionEvent::StreamedAround(request));
                }
                Some(Message::InRoom { room, name }) => {
                    self.room = Some(room.clone());
                    // A rejoin asks for this room again.
                    if let Message::Hello { room: hello, .. } = &mut self.hello {
                        *hello = room.clone();
                    }
                    events.push(SessionEvent::InRoom { room, name });
                }
                Some(Message::Transferred { room, name }) => {
                    // Greets again on this connection; the room's own
                    // `Welcome` and snapshot follow.
                    self.room = Some(room.clone());
                    if let Message::Hello {
                        room: hello,
                        rejoin,
                        ..
                    } = &mut self.hello
                    {
                        *hello = room.clone();
                        *rejoin = 0;
                    }
                    self.state = JoinState::Asking;
                    self.asked = None;
                    self.snapshot_parts.clear();
                    events.push(SessionEvent::Transferred { room, name });
                    // What follows on this channel is the new room's,
                    // after the new `Hello`.
                    break;
                }
                Some(Message::TransferRefused { reason }) => {
                    events.push(SessionEvent::TransferRefused(reason));
                }
                Some(Message::Redirect { link }) => {
                    events.push(SessionEvent::Redirected(link));
                }
                Some(
                    Message::TransferRoom { .. }
                    | Message::Hello { .. }
                    | Message::Chat { .. }
                    | Message::Console { .. }
                    | Message::StreamAround { .. },
                )
                | None => {}
            }
        }
        if matches!(self.state, JoinState::In { .. }) {
            while let Some(bytes) = self.client.receive(Channel::Unreliable) {
                events.push(SessionEvent::Datagram { from: 0, bytes });
            }
        } else {
            while self.client.receive(Channel::Unreliable).is_some() {}
        }
        let answered = matches!(self.state, JoinState::In { .. });
        if !answered
            && self
                .asked
                .is_some_and(|asked| self.clock - asked > HANDSHAKE_TIMEOUT)
        {
            self.client.disconnect();
            self.state = JoinState::Over;
            events.push(SessionEvent::Failed(
                "The server didn't answer the join request.".to_owned(),
            ));
        }
        events
    }

    /// Sends `message` to the host, once taken in.
    pub fn send(&mut self, message: &Message) {
        if self.you().is_some() {
            self.client
                .send(Channel::ReliableOrdered, message.to_bytes());
        }
    }

    /// Sends `bytes` as they are, once taken in: for tests of what a
    /// modified client might send.
    #[cfg(test)]
    pub(crate) fn send_bytes(&mut self, channel: Channel, bytes: Vec<u8>) {
        if self.you().is_some() {
            self.client.send(channel, bytes);
        }
    }

    /// Sends `bytes` to the host on the unreliable channel, once taken in.
    pub fn send_datagram(&mut self, bytes: Vec<u8>) {
        if self.you().is_some() {
            self.client.send(Channel::Unreliable, bytes);
        }
    }

    /// How the connection is doing.
    pub fn stats(&self) -> LinkStats {
        self.client.stats()
    }

    /// Sends what's queued.
    pub fn flush(&mut self) {
        self.client.flush();
    }

    /// Leaves the game, telling the host.
    pub fn leave(&mut self) {
        self.client.disconnect();
        self.state = JoinState::Over;
    }
}
