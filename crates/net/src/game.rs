//! [`Network`]: a game's hosting and joining, between the session and the
//! game's scripts and `Players`. The player and `axcenity-server` both run
//! it, in the frame's network receive and network send steps.
//!
//! Hosting, it sends players the world (a snapshot when they join, then
//! each frame's changes, see `replicate`) and carries RemoteEvent and
//! RemoteFunction messages between them and its scripts. Joined, the
//! device follows the server (Phase 64): its world becomes a replica of the
//! server's, and only its LocalScripts run, again from the start.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;
use web_time::Instant;

use axcenity_core::streaming::Settings;
use axcenity_core::{ClassName, InstanceId, Value, Vector3, World};
use axcenity_script::{
    ConsoleRun, JoinInfo, LanGame, MessageKind, NetworkRequest, ScriptRuntime, Side,
};

use crate::discovery::{HostInfo, LanAnswerer, LanSearch};
use crate::handshake::{GameInfo, Message};
use crate::identity::PlayerKey;
use crate::item_sync::{self, ItemSync};
use crate::motion::{MOTION_BUDGET, Motion, MotionSender, MotionStates, Smoother};
use crate::movement::Strikes;
use crate::ownership::{
    CharacterCheck, OWNED_TAG, Owned, OwnedSender, Refusal, Sender, character_of, character_parts,
};
use crate::port_map::{MapEvent, PortMapper, is_public};
use crate::predict::{
    Driven, MOVED_TAG, MOVES_TAG, Moved, PredictionStats, Predictor, moves_from_bytes,
};
use crate::relayed::{RelayEvent, Route};
use crate::replay::{BufferPlay, Replay, Replays};
use crate::replicate::{LevelState, Replicator, Update, apply};
use crate::secure::{Secured, ServerCert, TokenRequest, TokenRules, Trust, short, split_join_link};
use crate::session::{Host, HostSettings, Join, SessionEvent};
use crate::streaming::{PeerStream, Streams};
use crate::terrain_sync::{self, TerrainSync};
use crate::transport::{Client, Conditions, LinkStats, Server};
use crate::wire::{REMOTE_TAG, WireKind, WireMessage};
use crate::{DEFAULT_PORT, DISCOVERY_PORT};
use axcenity_relay::protocol::{display_code, normalize_code};
use axcenity_shield::{
    ADDRESS_COOL_OFF, Category, Finding, HIT_REFUSED, HitClaim, Hosting, Identity, Moment,
    MovementAllowance, PlayerRef, Policy, ProtocolRefusal, SessionRef, Shield, ShieldError,
    Transport,
};

mod enforcement;
mod ledger;
mod script_shield;
mod script_travel;

/// Why a move between rooms fails on a server without them (tests).
#[cfg(test)]
pub(crate) fn script_travel_no_rooms() -> &'static str {
    script_travel::NO_ROOMS
}
mod steam_lobby;

/// Shield events waiting for the evidence file's thread, at most: past
/// it a slow disk loses events from the file (counted), never a frame.
const EVIDENCE_QUEUE: usize = 4096;

/// Netcode takes this many connections beyond `MaxPlayers`, so a player
/// who finds the game full is told so by the handshake.
const SPARE_CONNECTIONS: usize = 4;

/// How long a device that lost its connection tries to rejoin, in seconds
/// (multiplayer readiness MP2).
pub const REJOIN_SECONDS: f64 = 60.0;
/// The longest wait between two tries, in seconds; the first is 1.
const REJOIN_MOST_WAIT: f64 = 8.0;

/// What a device joined over UDP, to rejoin the same server with.
#[derive(Clone)]
struct JoinedTo {
    /// The address, or the relay's for a join by code.
    address: String,
    /// The join code on that relay (MP5).
    code: Option<String>,
    password: Option<String>,
    trust: Trust,
}

/// The file in the data folder with this install's server certificate.
const CERT_FILE: &str = "server-certificate.json";
/// The file in the data folder with the servers its player has joined.
const KNOWN_SERVERS_FILE: &str = "known-servers.json";

/// A device that lost its connection, trying to rejoin.
struct Rejoining {
    /// The server clock's time to give up at.
    deadline: f64,
    /// When to try next, and how long the wait after that is.
    next_try: f64,
    wait: f64,
    /// Why the connection was lost.
    reason: String,
}

/// A script's code, which a joined device starts again on the server's
/// world: its LocalScripts and the ModuleScripts they require.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptCode {
    /// Its Instance, at the same ID in the server's world (both load the
    /// same version of the game).
    pub instance: InstanceId,
    pub path: String,
    pub source: String,
}

/// One connection's numbers, for the Profiler's Network section.
#[derive(Clone, Debug, PartialEq)]
pub struct PeerStats {
    /// The other player's Player, while hosting; `None` for the server.
    pub player: Option<InstanceId>,
    pub link: LinkStats,
    /// Every byte sent to them so far, over the loopback.
    pub loopback_bytes_sent: Option<u64>,
}

enum Session {
    Offline,
    Hosting(Box<Host>),
    Joined(Box<Join>),
}

/// One game's place on the network: offline, hosting or joined.
pub struct Network {
    game: GameInfo,
    session: Session,
    /// The Players of the other players in the game, by their id.
    players: BTreeMap<u32, InstanceId>,
    discovery_port: u16,
    /// Whether hosting answers LAN searches (EA07-9): on unless the host
    /// turns it off ([`set_lan_discovery`](Self::set_lan_discovery)).
    lan_discovery: bool,
    answerer: Option<LanAnswerer>,
    search: Option<LanSearch>,
    /// What happened, for the host to print.
    log: Vec<String>,
    /// What each player was last sent of the world, while hosting.
    replicator: Replicator,
    /// Players who joined and haven't been sent the world yet, by id.
    need_snapshot: BTreeSet<u32>,
    /// The Terrain chunks server Scripts changed that each player still
    /// needs, while hosting (scripting coverage SC3).
    terrain: TerrainSync,
    /// The item records (AE-01.2) each player's device has been sent.
    items: ItemSync,
    /// The code to start again once joined (see [`ScriptCode`]).
    client_scripts: Vec<ScriptCode>,
    /// Seconds since the session started: the server's clock, which
    /// motion and updates carry.
    clock: f64,
    /// The last frame's length, in seconds.
    seconds: f64,
    /// Each player's motion, while hosting, by their id.
    motion: BTreeMap<u32, MotionSender>,
    /// Moved parts' states this frame, read once for every player.
    motion_states: MotionStates,
    /// Bytes a second of motion each player may get.
    motion_budget: f64,
    /// The levels players were last told of.
    sent_levels: Option<LevelState>,
    /// Joined: the server's parts, smoothed.
    smoother: Smoother,
    /// Joined: the server's clock as heard (the newest time an update or
    /// motion carried), and the estimate of it that moves on each frame
    /// (AP1c, the game's clock).
    heard_clock: Option<f64>,
    server_clock: Option<f64>,
    /// Hosting: each player's character check, by their id (Phase 66).
    checks: BTreeMap<u32, CharacterCheck>,
    /// Each player's key to carry their flags, strikes and balances over a
    /// rejoin by (Shield Phase 4): a UserId a key or Steam proved.
    carry_keys: BTreeMap<u32, u64>,
    /// Whether this computer's addresses are never cooled off (true but
    /// in tests).
    spare_this_computer: bool,
    /// Movement strikes of players who left, by that key.
    departed_strikes: BTreeMap<u64, Strikes>,
    /// Hosting with `Players.CharacterAuthority` "Server": each player's
    /// moves, by their id (MP6a).
    driven: BTreeMap<u32, Driven>,
    /// Joined with "Server": this device's moves and its prediction.
    predictor: Predictor,
    /// Hosting: the parts each player moves besides their character, as
    /// last worked out and sent them.
    owned_by: BTreeMap<u32, BTreeSet<InstanceId>>,
    /// Joined: the parts the server gives this device besides its
    /// character.
    owned: BTreeSet<InstanceId>,
    /// Joined: what was sent of them.
    owned_sender: OwnedSender,
    /// Joined with "Client": loose parts this device's character pushed
    /// and how much, not sent yet (AP2a), by network ID.
    pushed: BTreeMap<u64, [f32; 2]>,
    /// Hosting: when each player's pushes last came (AP2a).
    pushes: crate::push::Pushes,
    /// Joined: whether this device's player holds Run.
    running: bool,
    /// Why the player on this device was kicked (`Player:Kick`), for the
    /// host to end the game with.
    kicked: Option<String>,
    /// Hosting: what each player has of the world, while streaming is on
    /// (Phase 80).
    streams: Streams,
    /// `RequestStreamAroundAsync` calls this host's own scripts made for
    /// other players: each player's id and the request's number.
    script_requests: BTreeSet<(u32, u64)>,
    /// Requests whose regions have been sent, for the next receive to
    /// answer (the scripts wait, and `send` can't resume them).
    finished_requests: Vec<u64>,
    /// `RequestStreamAroundAsync` calls for the player on this device, for
    /// the host to load around (see [`take_viewer_requests`](Self::take_viewer_requests)).
    viewer_requests: Vec<(u64, Vector3)>,
    /// `ReplayService`'s recording and buffer (Phase 81).
    replays: Replays,
    /// The name to join with instead of the local Player's (bots, MP1).
    join_name: Option<String>,
    /// Joined: how many times the server moved this device's character
    /// back (`Correction`), since the session started.
    corrections: u64,
    /// Joined over UDP: the address, password and trusted certificate, to
    /// rejoin with.
    joined_to: Option<JoinedTo>,
    /// Joined to a multi-room server: the room it put this device in (its
    /// ID and name), which a rejoin asks for again.
    room: Option<(String, String)>,
    /// A join link the server sent this device to (`Message::Redirect`),
    /// joined after this frame's events.
    redirect: Option<String>,
    /// Hosting on the network: secured with connect tokens (MP4), unless
    /// it's a LAN game or `--insecure`.
    secure: bool,
    /// Where this install keeps its server certificate and the servers its
    /// player has joined (`None`: a new certificate each time, and any
    /// server is trusted).
    data_folder: Option<std::path::PathBuf>,
    /// This install's player key, once a join needed it.
    player_key: Option<Arc<PlayerKey>>,
    /// The relay hosts register with and codes are joined through (MP5).
    relay: Option<String>,
    /// Joining by code: try a direct path first.
    punch: bool,
    /// Hosting through a relay: the game's join code.
    join_code: Option<String>,
    /// Hosting secured asks the router to forward the port (MP5b; off by
    /// default, so tests leave routers alone).
    port_mapping: bool,
    /// Hosting: the router's mapping of the port, while it lasts.
    mapper: Option<PortMapper>,
    /// Hosting: the address the router forwards to the game.
    public_address: Option<std::net::SocketAddr>,
    /// Hosting on the network: this computer's address on its network and
    /// the game's port, for LAN players (SH1).
    lan_address: Option<std::net::SocketAddr>,
    /// Steam, when the game runs on it (player-hosted SH3): hosting
    /// listens there, `steam:<id>` joins over it.
    steam: Option<std::rc::Rc<axcenity_steam::Steam>>,
    /// Hosting on Steam also opens the UDP port (`steam.also_direct`).
    steam_direct: bool,
    /// Hosting also takes players in web pages on this TCP port (browser
    /// plan W6, `--websocket`).
    websocket_port: Option<u16>,
    /// The Steam lobbies this device made or is in (SH4).
    lobbies: steam_lobby::Lobbies,
    /// Tests' fake routers.
    #[cfg(test)]
    pub(crate) map_gateways: Option<crate::port_map::Gateways>,
    /// The key the server gave this device to rejoin with.
    rejoin_key: u64,
    /// Lost the connection and trying to rejoin.
    rejoining: Option<Rejoining>,
    /// How long to try to rejoin for; 0 never tries.
    rejoin_seconds: f64,
    /// Times this device rejoined since it first joined.
    rejoins: u64,
    /// Times this device's world became the server's (joins and rejoins).
    follows: u64,
    /// Hosting: every flag so far.
    flag_count: u64,
    /// Hosting: time spent in the checks Shield governs since it was last
    /// taken (Phase 11, `take_shield_time`).
    shield_time: Duration,
    /// Hosting: the policy's event schemas were checked against the
    /// game's remotes (a typo in a name protects nothing).
    events_checked: bool,
    /// Whether the log said Shield put `Players.CharacterAuthority` back
    /// to "Server" under this policy (Phase 3).
    authority_noted: bool,
    /// Hosting: Axcenity Shield (ADR-0057): the game's security policy,
    /// the evidence of every flag, and when flags become a kick.
    shield: Shield,
    /// Who runs this host's server, for Shield's sessions.
    hosting_kind: Hosting,
    /// Cool-offs and bans, shared with the token port (Shield Phase 6).
    turn_away: crate::TurnAway,
    /// Where the bans are kept, if anywhere (Phase 6).
    ban_file: Option<std::path::PathBuf>,
    /// The ban revision last shared and saved.
    bans_seen: u64,
    /// The game's content hash as this device loaded it (Shield Phase 7):
    /// sent when joining, compared with players' when hosting.
    content: Option<String>,
    /// Known-bad builds a rule bundle names, and why (Shield Phase 10).
    blocked_content: std::collections::BTreeMap<String, String>,
    /// What Scripts were last told of players' standing with Shield
    /// (Phase 8): the evidence count then, when, and how many times.
    standing: script_shield::Shared,
}

impl Network {
    /// The name this device's player plays under: their Steam name on
    /// Steam, else the local Player's.
    fn local_name(&self, world: &World, scripts: &ScriptRuntime) -> String {
        match &self.steam {
            Some(steam) if !steam.name().trim().is_empty() => steam.name(),
            _ => local_name(world, scripts),
        }
    }

    /// On Steam, the host's own player plays under its Steam name, as
    /// the players who join it do.
    fn use_steam_name(&self, world: &mut World, scripts: &mut ScriptRuntime) {
        let Some(steam) = &self.steam else { return };
        let name = steam.name();
        if name.trim().is_empty() {
            return;
        }
        scripts.rename_local_player(world, &name);
        if let Some(player) = scripts.local_player() {
            let _ = world.set_property(player, "DisplayName", Value::String(name));
        }
    }

    /// Offline, for `game`.
    pub fn new(game: GameInfo) -> Network {
        Network {
            game,
            session: Session::Offline,
            players: BTreeMap::new(),
            discovery_port: DISCOVERY_PORT,
            lan_discovery: true,
            answerer: None,
            search: None,
            log: Vec::new(),
            replicator: Replicator::default(),
            need_snapshot: BTreeSet::new(),
            terrain: TerrainSync::default(),
            items: ItemSync::default(),
            client_scripts: Vec::new(),
            clock: 0.0,
            seconds: 0.0,
            motion: BTreeMap::new(),
            motion_states: MotionStates::default(),
            motion_budget: MOTION_BUDGET,
            sent_levels: None,
            smoother: Smoother::default(),
            heard_clock: None,
            server_clock: None,
            checks: BTreeMap::new(),
            carry_keys: BTreeMap::new(),
            spare_this_computer: true,
            departed_strikes: BTreeMap::new(),
            driven: BTreeMap::new(),
            predictor: Predictor::default(),
            owned_by: BTreeMap::new(),
            owned: BTreeSet::new(),
            owned_sender: OwnedSender::default(),
            pushed: BTreeMap::new(),
            pushes: crate::push::Pushes::default(),
            running: false,
            kicked: None,
            streams: Streams::default(),
            script_requests: BTreeSet::new(),
            finished_requests: Vec::new(),
            viewer_requests: Vec::new(),
            replays: Replays::default(),
            join_name: None,
            corrections: 0,
            joined_to: None,
            secure: true,
            data_folder: None,
            player_key: None,
            relay: None,
            punch: true,
            join_code: None,
            port_mapping: false,
            mapper: None,
            public_address: None,
            lan_address: None,
            steam: None,
            steam_direct: false,
            websocket_port: None,
            lobbies: steam_lobby::Lobbies::default(),
            #[cfg(test)]
            map_gateways: None,
            rejoin_key: 0,
            rejoining: None,
            room: None,
            redirect: None,
            rejoin_seconds: REJOIN_SECONDS,
            rejoins: 0,
            follows: 0,
            flag_count: 0,
            shield_time: Duration::ZERO,
            events_checked: false,
            authority_noted: false,
            shield: Shield::default(),
            turn_away: crate::TurnAway::default(),
            ban_file: None,
            bans_seen: 0,
            content: None,
            blocked_content: std::collections::BTreeMap::new(),
            hosting_kind: Hosting::Listen,
            standing: script_shield::Shared::default(),
        }
    }

    /// Where `ReplayService:StopRecording` saves: the player's data
    /// folder's `replays` (Phase 81). Without one, finished replays wait
    /// in [`take_replays`](Self::take_replays).
    pub fn set_replay_folder(&mut self, folder: Option<std::path::PathBuf>) {
        self.replays.set_folder(folder);
    }

    /// Recordings finished with no folder to save them in, by name.
    pub fn take_replays(&mut self) -> Vec<(String, Replay)> {
        self.replays.take_kept()
    }

    /// The buffer a script's `ReplayService:PlayBuffer()` asked to show,
    /// for the host to play over the game.
    pub fn take_buffer_play(&mut self) -> Option<BufferPlay> {
        self.replays.take_play()
    }

    /// `RequestStreamAroundAsync` calls for the player on this device,
    /// each a request and where: the host loads around there, then calls
    /// `ScriptRuntime::finish_stream_around`.
    pub fn take_viewer_requests(&mut self) -> Vec<(u64, Vector3)> {
        std::mem::take(&mut self.viewer_requests)
    }

    /// Hosting: where each joined player's character is, so physics stays
    /// awake around them while streaming (Phase 80).
    pub fn player_focuses(&self, world: &World) -> Vec<Vector3> {
        self.players
            .values()
            .filter_map(|&player| character_position(world, player))
            .collect()
    }

    /// What each joined player has, while streaming is on (tests and the
    /// Profiler).
    pub fn streams(&self) -> &Streams {
        &self.streams
    }

    /// Why the player on this device was kicked, once: the host ends the
    /// game (the player quits; the editor stops Play) with the reason.
    pub fn take_kicked(&mut self) -> Option<String> {
        self.kicked.take()
    }

    /// Joined: whether this device's player holds Run this frame, so the
    /// server allows their character `RunSpeed`.
    pub fn set_running(&mut self, running: bool) {
        self.running = running;
    }

    /// With `Players.CharacterAuthority` "Server" (MP6a), right after
    /// [`receive`](Self::receive): hosting, takes each player's moves
    /// that arrived with their character's controller; joined, compares
    /// the server's newest answer with this device's prediction, takes
    /// its moves again from where the server had the character when they
    /// differ, and eases what's shown toward it.
    pub fn step_characters(
        &mut self,
        world: &mut World,
        assets: &axcenity_assets::Assets,
        controllers: &mut axcenity_character::Controllers,
    ) {
        if !server_moves_characters(world) {
            return;
        }
        match &self.session {
            Session::Offline => {}
            Session::Hosting(_) => {
                for (&peer, &player) in &self.players {
                    let Some(controller) = controller_of(world, player) else {
                        continue;
                    };
                    self.driven.entry(peer).or_default().step(
                        world,
                        assets,
                        controllers,
                        controller,
                        self.seconds,
                    );
                }
            }
            Session::Joined(_) => {
                self.predictor
                    .reconcile(world, assets, controllers, self.seconds as f32);
            }
        }
    }

    /// After the frame's character step, before [`send`](Self::send):
    /// joined with "Server", the step this device took of its own
    /// character is a move for the server (MP6a).
    pub fn record_move(
        &mut self,
        world: &World,
        scripts: &ScriptRuntime,
        controllers: &mut axcenity_character::Controllers,
    ) {
        let pushes = controllers.take_pushes();
        // Under "Client" this device's pushes go to the server, which
        // moves the parts (AP2a); the parts this device moves itself
        // already have them.
        if matches!(self.session, Session::Joined(_)) && !server_moves_characters(world) {
            for (part, change) in pushes {
                if part.is_local() || self.owned.contains(&part) {
                    continue;
                }
                let sum = self.pushed.entry(part.to_bits()).or_default();
                sum[0] += change.x;
                sum[1] += change.z;
            }
        }
        let Some((id, drive)) = controllers.take_drive() else {
            return;
        };
        if !matches!(self.session, Session::Joined(_)) || !server_moves_characters(world) {
            return;
        }
        let own = scripts
            .local_player()
            .and_then(|me| controller_of(world, me));
        if own == Some(id) {
            self.predictor.record(world, controllers, id, drive);
        }
    }

    /// Joined: how this device's prediction went (MP6a).
    pub fn prediction(&self) -> PredictionStats {
        self.predictor.stats()
    }

    /// Numbers this device's next move after `seq` (prediction tests).
    #[cfg(test)]
    pub(crate) fn number_moves_from(&mut self, seq: u32) {
        self.predictor.number_moves_from(seq);
    }

    /// Joined: starts the prediction counts again.
    #[cfg(test)]
    pub(crate) fn reset_prediction(&mut self) {
        self.predictor.reset_stats();
    }

    /// Joined: sends `bytes` to the server on the unreliable channel as
    /// they are (tests of modified clients).
    #[cfg(test)]
    pub(crate) fn send_raw(&mut self, bytes: Vec<u8>) {
        if let Session::Joined(join) = &mut self.session {
            join.send_datagram(bytes);
            join.flush();
        }
    }

    /// Joined: sends `bytes` to the server on the reliable channel as
    /// they are, as a modified client's message (tests).
    #[cfg(test)]
    pub(crate) fn send_raw_reliable(&mut self, bytes: Vec<u8>) {
        if let Session::Joined(join) = &mut self.session {
            join.send_bytes(crate::transport::Channel::ReliableOrdered, bytes);
            join.flush();
        }
    }

    /// Whether this device follows a server it joined.
    pub fn is_following(&self) -> bool {
        matches!(self.session, Session::Joined(_)) || self.rejoining.is_some()
    }

    /// How long a device that lost its connection tries to rejoin, in
    /// seconds ([`REJOIN_SECONDS`] unless set); 0 gives up at once.
    pub fn set_rejoin_seconds(&mut self, seconds: f64) {
        self.rejoin_seconds = seconds.max(0.0);
    }

    /// Lost the connection and trying to rejoin.
    pub fn is_rejoining(&self) -> bool {
        self.rejoining.is_some()
    }

    /// Times this device rejoined after losing its connection.
    pub fn rejoins(&self) -> u64 {
        self.rejoins
    }

    /// Hosting: kick a player flagged `flags` times in a minute; 0 never
    /// kicks (scripts still hear `Players.PlayerFlagged`). The game's
    /// Shield policy says 5 unless its `shield.json` changes it (MP3's
    /// number: a game client is never flagged; a device sending junk as
    /// fast as it can is flagged about once a second for each rule it
    /// breaks).
    pub fn set_kick_flags(&mut self, flags: usize) {
        self.shield.policy_mut().enforcement.kick_after_flags =
            u32::try_from(flags).unwrap_or(u32::MAX);
    }

    /// Hosting: the game's Shield policy (its `shield.json`; ADR-0057),
    /// from now on. Set it before `--kick-flags` and the like, which
    /// change it.
    pub fn set_shield_policy(&mut self, policy: Policy) {
        let words = policy.requirements_in_words();
        if !words.is_empty() {
            self.log.push(format!(
                "Shield's {} profile: {}.",
                policy.profile,
                words.join(", ")
            ));
        }
        self.shield.set_policy(policy);
        self.events_checked = false;
        self.authority_noted = false;
        if let Session::Hosting(host) = &mut self.session {
            host.set_budgets(self.shield.policy().network);
            host.set_requirements(self.shield.policy().requirements);
            host.set_cool_off(self.shield.policy().cool_off);
            host.spare_this_computer(self.spare_this_computer);
            self.note_unsecured_hosting();
            self.note_unchecked_content();
        }
    }

    /// The game's content hash as this device loaded it
    /// (`axcenity_project::content_hash`, Shield Phase 7): a joining device
    /// sends it, and a host compares players' with it as the game's
    /// `requirements.matching_content` says. `None` (the editor's Play, a
    /// game whose files didn't hash) sends and checks none.
    pub fn set_content(&mut self, content: Option<String>) {
        self.content = content.filter(|content| !content.is_empty());
        if let Session::Hosting(host) = &mut self.session {
            host.set_content(self.content.clone());
        }
        self.note_unchecked_content();
    }

    /// Hosting: the content hashes of known-bad builds a Shield rule
    /// bundle names, and why (Phase 10): a player whose game is one is
    /// refused, whatever the game's `matching_content` says.
    pub fn set_blocked_content(&mut self, blocked: std::collections::BTreeMap<String, String>) {
        self.blocked_content = blocked
            .into_iter()
            .map(|(content, why)| (content.to_ascii_lowercase(), why))
            .collect();
        if let Session::Hosting(host) = &mut self.session {
            host.set_blocked_content(self.blocked_content.clone());
        }
    }

    /// The game's content hash as this device loaded it, if it has one.
    pub fn content(&self) -> Option<&str> {
        self.content.as_deref()
    }

    /// Hosting under a policy that checks content, with no hash to check
    /// against: says so, rather than letting everyone in silently.
    fn note_unchecked_content(&mut self) {
        let check = self.shield.policy().requirements.matching_content;
        if self.is_hosting()
            && self.content.is_none()
            && check != axcenity_shield::ContentCheck::Off
        {
            self.log.push(format!(
                "warning: Shield's matching_content is \"{}\", but this host has no content hash of its game, so it checks no one's",
                check.name()
            ));
        }
    }

    /// Hosting unsecured under a policy that refuses unsecured joins from
    /// outside the local network: says who can still join.
    fn note_unsecured_hosting(&mut self) {
        let policy = self.shield.policy();
        if self.shield.session().transport != Transport::Unsecured {
            return;
        }
        let requirements = &policy.requirements;
        if requirements.verified_identity {
            // Nothing proves a player over an unsecured connection.
            self.log.push(format!(
                "warning: this server isn't secured, so nothing proves who players are and Shield's {} profile refuses everyone who joins over the network. Host it secured.",
                policy.profile
            ));
        } else if requirements.secure_connections {
            self.log.push(format!(
                "warning: this server isn't secured, so Shield's {} profile lets in only players on its local network.",
                policy.profile
            ));
        }
    }

    /// Hosting under a policy that requires server-moved characters
    /// (Shield Phase 3): `Players.CharacterAuthority` is "Server", and put
    /// back if a Script changes it.
    fn require_server_movement(&mut self, world: &mut World) {
        if !self.is_hosting()
            || !self.shield.policy().requirements.server_moved_characters
            || server_moves_characters(world)
        {
            return;
        }
        let players = world.players();
        if world
            .set_property(
                players,
                "CharacterAuthority",
                Value::String("Server".to_owned()),
            )
            .is_ok()
            && !self.authority_noted
        {
            self.authority_noted = true;
            self.log.push(format!(
                "Shield's {} profile moves players' characters on the server: Players.CharacterAuthority is \"Server\".",
                self.shield.policy().profile
            ));
        }
    }

    /// Warns, once a policy is in place, about event schemas that name no
    /// NetworkEvent or NetworkFunction in the game: probably a typo, and
    /// one that protects nothing.
    fn check_event_names(&mut self, world: &World) {
        if self.events_checked || !self.is_hosting() {
            return;
        }
        self.events_checked = true;
        if self.shield.policy().events.is_empty() {
            return;
        }
        let remotes: BTreeSet<String> = world
            .descendants(world.root())
            .into_iter()
            .filter(|&id| {
                world.get(id).is_some_and(|i| {
                    matches!(
                        i.class(),
                        ClassName::RemoteEvent | ClassName::RemoteFunction
                    )
                })
            })
            .filter_map(|id| world.full_name(id))
            .collect();
        let unknown: Vec<String> = self
            .shield
            .policy()
            .events
            .keys()
            .filter(|path| !remotes.contains(*path))
            .cloned()
            .collect();
        for path in unknown {
            self.log.push(format!(
                "warning: Shield's events name \"{path}\", which isn't a NetworkEvent or NetworkFunction in this game; its schema checks nothing."
            ));
        }
    }

    /// Who runs this host: a dedicated server, a player or the editor's
    /// Play (a listen server unless said).
    pub fn set_hosting_kind(&mut self, hosting: Hosting) {
        self.hosting_kind = hosting;
        if self.is_hosting() {
            let mut session = self.shield.session().clone();
            session.hosting = hosting;
            self.shield.set_session(session);
        }
    }

    /// Axcenity Shield: the policy, the evidence recorded and the session.
    pub fn shield(&self) -> &Shield {
        &self.shield
    }

    pub fn shield_mut(&mut self) -> &mut Shield {
        &mut self.shield
    }

    /// A hosting session starts: the host takes the game's budgets, and
    /// Shield's evidence names the session.
    fn start_shield_session(&mut self, host: &mut Host, transport: Transport) {
        host.set_turn_away(self.turn_away.clone());
        self.turn_away.set_bans(self.shield.bans());
        host.set_budgets(self.shield.policy().network);
        host.set_requirements(self.shield.policy().requirements);
        host.set_content(self.content.clone());
        host.set_blocked_content(self.blocked_content.clone());
        host.set_cool_off(self.shield.policy().cool_off);
        host.spare_this_computer(self.spare_this_computer);
        let id = format!("{:016x}", crate::session::fresh_session_id());
        self.shield
            .set_session(SessionRef::new(&id, self.hosting_kind, transport));
        self.authority_noted = false;
        self.note_unsecured_hosting();
        self.note_unchecked_content();
    }

    /// Hosting: how many times players were flagged since hosting began.
    pub fn flag_count(&self) -> u64 {
        self.flag_count
    }

    /// Hosting: the time spent in the checks Shield governs since this was
    /// last called (Phase 11): players' moves and owned parts, NetworkEvent
    /// schemas and cooldowns, the ledger, Scripts' `ShieldService`
    /// requests, and enforcement after them, each with the evidence it
    /// records. A joined device spends none.
    pub fn take_shield_time(&mut self) -> Duration {
        std::mem::take(&mut self.shield_time)
    }

    /// Hosting: each player's Shield risk score now, highest first, by
    /// name (Phase 5): their flags weighed by severity and confidence,
    /// halving every `SCORE_HALF_LIFE_SECONDS`. Players never flagged
    /// aren't listed.
    pub fn player_scores(&self, world: &World) -> Vec<(String, f64)> {
        let mut scores: Vec<(String, f64)> = self
            .shield
            .scores(self.clock)
            .into_iter()
            .filter_map(|(connection, score)| {
                let player = *self.players.get(&connection)?;
                Some((world.get(player)?.name().to_owned(), score))
            })
            .collect();
        scores.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        scores
    }

    /// Hosting: writes this session's Shield evidence, from now on, to
    /// `shield-<session>.jsonl` in `folder` (one JSON object a line, on a
    /// thread of its own so a slow disk never holds a frame), after
    /// removing evidence files there older than the policy's
    /// `retention_days` (Phase 5). The file's path, or why it can't.
    pub fn write_evidence(
        &mut self,
        folder: &std::path::Path,
    ) -> std::io::Result<std::path::PathBuf> {
        let session = self.shield.session().id.clone();
        if !self.is_hosting() || session.is_empty() {
            return Err(std::io::Error::other(
                "only a host has a session's evidence to write",
            ));
        }
        let days = self.shield.policy().evidence.retention_days;
        let removed = axcenity_shield::remove_expired_evidence(
            folder,
            days,
            axcenity_platform::system_now(),
        )?;
        if removed > 0 {
            self.log.push(format!(
                "Shield removed {removed} evidence file(s) older than {days} days (evidence.retention_days)."
            ));
        }
        let (file, path) = axcenity_shield::EvidenceFile::create(folder, &session)?;
        self.shield
            .set_sink(axcenity_shield::ThreadSink::spawn(file, EVIDENCE_QUEUE));
        Ok(path)
    }

    /// Times this device's world became the server's: on joining and on
    /// each rejoin. A host starts its physics, characters and Animators
    /// again on the new world whenever this changes.
    pub fn follows(&self) -> u64 {
        self.follows
    }

    /// The characters other devices move, which this device's controllers
    /// leave alone: hosting, the other players'; joined, everyone's but
    /// this device's own.
    pub fn other_characters(&self, world: &World, scripts: &ScriptRuntime) -> BTreeSet<InstanceId> {
        match &self.session {
            Session::Offline => BTreeSet::new(),
            Session::Hosting(_) => self
                .players
                .values()
                .filter_map(|&player| character_of(world, player))
                .collect(),
            Session::Joined(_) => {
                let me = scripts.local_player();
                world
                    .get(world.players())
                    .map(|players| players.children().to_vec())
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|&player| Some(player) != me)
                    .filter_map(|player| character_of(world, player))
                    .collect()
            }
        }
    }

    /// Parts physics holds still on this device because another moves
    /// them: hosting, the other players' characters and what they own;
    /// joined, every unanchored part but this device's own.
    /// Hosting: the players' characters that stand on parts physics moves,
    /// as their devices move them (advanced physics AP2a): each one's
    /// parts and the part under it, for `Physics::add_riders` before the
    /// step, so a lift or a boat on the server moves under them. Empty
    /// otherwise.
    pub fn riders(&self, world: &World) -> Vec<(Vec<InstanceId>, InstanceId)> {
        if !matches!(self.session, Session::Hosting(_)) {
            return Vec::new();
        }
        self.checks
            .iter()
            .filter_map(|(client, check)| {
                let part = check.ridden_part()?;
                let player = *self.players.get(client)?;
                world.get(part)?;
                Some((character_parts(world, player), part))
            })
            .collect()
    }

    pub fn held_parts(&self, world: &World, scripts: &ScriptRuntime) -> BTreeSet<InstanceId> {
        match &self.session {
            Session::Offline => BTreeSet::new(),
            Session::Hosting(_) => {
                let mut held: BTreeSet<InstanceId> =
                    self.owned_by.values().flatten().copied().collect();
                for &player in self.players.values() {
                    held.extend(character_parts(world, player));
                }
                held
            }
            Session::Joined(_) => {
                let mine = self.moved_here(world, scripts);
                world
                    .descendants_iter(world.workspace())
                    .filter(|id| !mine.contains(id))
                    .filter(|&id| {
                        world.get(id).is_some_and(|i| {
                            i.class().is_base_part()
                                && i.property("Anchored").and_then(Value::as_bool) == Some(false)
                        })
                    })
                    .collect()
            }
        }
    }

    /// Joined: whether this device simulates anything (an assembly the
    /// server gave it), so it steps physics.
    pub fn simulates_physics(&self) -> bool {
        match &self.session {
            Session::Joined(_) => !self.owned.is_empty(),
            _ => true,
        }
    }

    /// Joined: the parts this device moves: its character's, and those the
    /// server gave it.
    fn moved_here(&self, world: &World, scripts: &ScriptRuntime) -> BTreeSet<InstanceId> {
        let mut parts: BTreeSet<InstanceId> = scripts
            .local_player()
            .map(|me| character_parts(world, me))
            .unwrap_or_default()
            .into_iter()
            .collect();
        parts.extend(self.owned.iter().copied().filter(|&id| world.contains(id)));
        parts
    }

    /// Gives each player `bytes_per_second` of motion (tests).
    pub fn with_motion_budget(mut self, bytes_per_second: f64) -> Network {
        self.motion_budget = bytes_per_second;
        self
    }

    /// The game's ModuleScripts and LocalScripts (in the order they start),
    /// to start again on the server's world once joined.
    pub fn set_client_scripts(&mut self, scripts: Vec<ScriptCode>) {
        self.client_scripts = scripts;
    }

    /// Another loopback player for an in-memory host (tests, and the
    /// editor's Play with several clients).
    pub fn connect_loopback(&mut self) -> Option<Client> {
        match &mut self.session {
            Session::Hosting(host) if host.port().is_none() => {
                Some(host.server_mut().connect_loopback())
            }
            _ => None,
        }
    }

    /// Makes the in-memory host's connections as bad as `conditions`
    /// (the editor's Play settings, and tests). Nothing for UDP.
    pub fn emulate(&mut self, conditions: Conditions) {
        if let Session::Hosting(host) = &mut self.session {
            host.server_mut().emulate(conditions);
        }
    }

    /// Makes the UDP host's datagrams as bad as `conditions`
    /// (`axcenity-server --emulate`, engineering audit EA07-10). Nothing
    /// when not hosting over UDP.
    pub fn emulate_udp(&mut self, conditions: Conditions) {
        if let Session::Hosting(host) = &mut self.session {
            host.server_mut().emulate_udp(conditions);
        }
    }

    /// How each other player's connection is doing, while hosting; this
    /// device's connection to the server, joined.
    pub fn stats(&self) -> Vec<PeerStats> {
        match &self.session {
            Session::Offline => Vec::new(),
            Session::Hosting(host) => self
                .players
                .iter()
                .map(|(&peer, &player)| PeerStats {
                    player: Some(player),
                    link: host.stats_of(peer).unwrap_or_default(),
                    loopback_bytes_sent: host.loopback_bytes_sent_to(peer),
                })
                .collect(),
            Session::Joined(join) => vec![PeerStats {
                player: None,
                link: join.stats(),
                loopback_bytes_sent: None,
            }],
        }
    }

    /// The Player of the player with session id `peer`, while hosting.
    pub fn player_of(&self, peer: u32) -> Option<InstanceId> {
        self.players.get(&peer).copied()
    }

    /// Uses another port for LAN discovery (tests, so they don't meet a
    /// game running on the same computer). 0 makes a host answer on a free
    /// port, which [`Self::discovery_port`] then names.
    pub fn with_discovery_port(mut self, port: u16) -> Network {
        self.discovery_port = port;
        self
    }

    /// The port LAN searches find this host on, while it answers them.
    pub fn discovery_port(&self) -> Option<u16> {
        self.answerer.as_ref().and_then(LanAnswerer::port)
    }

    /// The UDP port hosted on, while hosting.
    pub fn port(&self) -> Option<u16> {
        match &self.session {
            Session::Hosting(host) => host.port(),
            _ => None,
        }
    }

    pub fn is_hosting(&self) -> bool {
        matches!(self.session, Session::Hosting(_))
    }

    /// Hosting with no player and no connection open or waiting to say
    /// who it is: when a dedicated server's `--idle-tick-rate` applies. A
    /// player still in netcode's handshake (before renet counts the
    /// connection) isn't seen; it is answered at the idle rate until then.
    pub fn is_hosting_nobody(&self) -> bool {
        matches!(&self.session, Session::Hosting(host) if host.is_empty())
    }

    /// Rests up to `timeout` between frames, waking at once (true) when a
    /// packet reaches a hosting server's socket: a player connecting to a
    /// server resting at its idle rate is answered within the tick rate's
    /// frame, not the idle one's (performance initiative PI-1b). Otherwise
    /// it just sleeps. An error means the socket couldn't be made
    /// non-blocking again: stop hosting rather than block in a frame.
    pub fn rest(&mut self, timeout: Duration) -> std::io::Result<bool> {
        match &mut self.session {
            Session::Hosting(host) => host.server_mut().wait_for_packet(timeout),
            _ => {
                std::thread::sleep(timeout);
                Ok(false)
            }
        }
    }

    /// Joined to a server elsewhere: sends `line`, typed in the Developer
    /// Console, to it for its commands (Phase 71). False, and nothing
    /// sent, when not joined.
    pub fn send_console_command(&mut self, line: &str) -> bool {
        match &mut self.session {
            Session::Joined(join) if join.you().is_some() => {
                join.send(&Message::Console {
                    line: line.to_owned(),
                });
                true
            }
            _ => false,
        }
    }

    /// Joined and taken in by the host.
    pub fn is_joined(&self) -> bool {
        matches!(&self.session, Session::Joined(join) if join.you().is_some())
    }

    /// What happened since the last call (players joining and leaving,
    /// refusals, failures), oldest first, for the host to print.
    pub fn take_log(&mut self) -> Vec<String> {
        std::mem::take(&mut self.log)
    }

    /// Hosts the game on UDP `port` (`None`: [`DEFAULT_PORT`]; 0: any free
    /// port). `own_player` is a listen server, whose player on this device
    /// is in the game; a dedicated server has none. `Players.MaxPlayers`
    /// is how many it takes. Returns the port, or why it can't host.
    pub fn host(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        port: Option<u16>,
        password: Option<String>,
        own_player: bool,
    ) -> Result<u16, String> {
        self.disconnect(world, scripts);
        if own_player {
            self.use_steam_name(world, scripts);
            // The host shows the name it plays under, as the players who
            // join show theirs (a game menu may have just renamed it).
            if let Some(player) = scripts.local_player() {
                let name = self.local_name(world, scripts);
                let _ = world.set_property(player, "DisplayName", Value::String(name));
            }
        }
        let max_players = max_players(world);
        if let Some(steam) = self.steam.clone()
            && !self.steam_direct
        {
            return self.host_on_steam(world, scripts, steam, password, own_player);
        }
        let port = port.unwrap_or(DEFAULT_PORT);
        let mut server = if self.secure {
            let rules = TokenRules {
                game: self.game.clone(),
                password: password.clone(),
                turn_away: self.turn_away.clone(),
            };
            Server::listen_secure(
                port,
                max_players + SPARE_CONNECTIONS,
                Secured::new(self.certificate()),
                rules,
            )
            .map_err(|err| format!("Can't host on port {port} (UDP and TCP): {err}."))?
        } else {
            Server::listen(port, max_players + SPARE_CONNECTIONS)
                .map_err(|err| format!("Can't host on port {port}: {err}."))?
        };
        if let Some(steam) = self.steam.clone() {
            server
                .start_steam(steam, max_players + SPARE_CONNECTIONS)
                .map_err(|err| format!("Can't host on Steam: {err}."))?;
        }
        if let Some(websocket) = self.websocket_port {
            server
                .start_websocket(websocket, max_players + SPARE_CONNECTIONS)
                .map_err(|err| {
                    format!("Can't take players in web pages on TCP port {websocket}: {err}.")
                })?;
        }
        let port = server.port().unwrap_or(port);
        let websocket = server.websocket_port();
        // Without a network, only this computer can join.
        let ip = crate::port_map::this_computers_address().unwrap_or(std::net::Ipv4Addr::LOCALHOST);
        self.lan_address = Some(std::net::SocketAddr::from((ip, port)));
        let fingerprint = server.fingerprint().map(str::to_owned);
        let own_player = own_player.then(|| self.local_name(world, scripts));
        let mut host = Host::new(
            server,
            HostSettings {
                game: self.game.clone(),
                max_players,
                password,
                own_player,
            },
        );
        host.set_key_folder(self.data_folder.as_deref());
        let transport = if fingerprint.is_some() {
            Transport::Secured
        } else {
            Transport::Unsecured
        };
        self.start_shield_session(&mut host, transport);
        self.session = Session::Hosting(Box::new(host));
        let answerer = self
            .lan_discovery
            .then(|| LanAnswerer::bind(self.discovery_port));
        self.answerer = match answerer {
            None => None,
            Some(Ok(answerer)) => Some(answerer),
            Some(Err(err)) => {
                self.log.push(format!(
                    "warning: LAN searches won't find this game (discovery port {}: {err}); \
                     players can still join by address",
                    self.discovery_port
                ));
                None
            }
        };
        self.log.push(format!(
            "Hosting \"{}\" (version {}) on UDP port {port}, for {max_players} players.",
            self.game.name, self.game.version
        ));
        match fingerprint {
            Some(fingerprint) => self.log.push(format!(
                "Secured: connect tokens on TCP port {port}, every packet encrypted. \
                 Certificate {}; players join with \
                 axcenity://join/<this computer's address>:{port}#{fingerprint}",
                short(&fingerprint)
            )),
            None => self.log.push(
                "warning: not secured (LAN hosting or --insecure): packets aren't encrypted \
                 and anyone who can reach the port can try to join."
                    .to_owned(),
            ),
        }
        if let Some(websocket) = websocket {
            let ip = self
                .lan_address
                .map_or(std::net::Ipv4Addr::LOCALHOST.into(), |address| address.ip());
            self.log.push(format!(
                "Players in web pages join at ws://{ip}:{websocket} (TCP). Not encrypted: on the \
                 internet, put a web server with a certificate in front and give them its \
                 wss:// address."
            ));
        }
        self.start_relay();
        self.start_port_mapping(port);
        if self.steam.is_some() {
            self.log_steam_hosting();
            self.open_lobby(max_players);
        }
        Ok(port)
    }

    /// Hosts on Steam only (SH3): a listen socket on the signed-in
    /// account, no UDP port, so nothing to forward and no firewall to ask.
    /// Returns port 0.
    fn host_on_steam(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        steam: std::rc::Rc<axcenity_steam::Steam>,
        password: Option<String>,
        own_player: bool,
    ) -> Result<u16, String> {
        let max_players = max_players(world);
        let mut server = Server::in_memory();
        server
            .start_steam(steam, max_players + SPARE_CONNECTIONS)
            .map_err(|err| format!("Can't host on Steam: {err}."))?;
        let own_player = own_player.then(|| self.local_name(world, scripts));
        let mut host = Host::new(
            server,
            HostSettings {
                game: self.game.clone(),
                max_players,
                password,
                own_player,
            },
        );
        host.set_key_folder(self.data_folder.as_deref());
        self.start_shield_session(&mut host, Transport::Steam);
        self.session = Session::Hosting(Box::new(host));
        self.lan_address = None;
        self.log.push(format!(
            "Hosting \"{}\" (version {}) on Steam, for {max_players} players.",
            self.game.name, self.game.version
        ));
        self.log_steam_hosting();
        self.open_lobby(max_players);
        Ok(0)
    }

    fn log_steam_hosting(&mut self) {
        if let Some(steam) = &self.steam {
            self.log.push(format!(
                "On Steam as {}: players join with steam:{}",
                steam.name(),
                steam.user()
            ));
        }
    }

    /// Plays on Steam (player-hosted SH3): hosting listens on the
    /// signed-in account, and `steam:<SteamID64>` joins one. `None` plays
    /// without it. Takes effect at the next [`host`](Self::host).
    pub fn set_steam(&mut self, steam: Option<std::rc::Rc<axcenity_steam::Steam>>) {
        self.steam = steam;
    }

    /// Hosting on Steam also opens the UDP port, for LAN players and
    /// players without Steam (`steam.also_direct`); off, it's Steam only.
    pub fn set_steam_direct(&mut self, on: bool) {
        self.steam_direct = on;
    }

    /// Steam, when the game runs on it.
    pub fn steam(&self) -> Option<&std::rc::Rc<axcenity_steam::Steam>> {
        self.steam.as_ref()
    }

    /// Hosting secured with port mapping on: asks the router to forward
    /// the port; the answer arrives in a later receive.
    fn start_port_mapping(&mut self, port: u16) {
        self.public_address = None;
        if !self.port_mapping || !self.secure {
            return;
        }
        self.log.push(format!(
            "Asking the router to forward port {port} (UDP and TCP) to this computer..."
        ));
        #[cfg(test)]
        if let Some(gateways) = self.map_gateways.clone() {
            self.mapper = Some(PortMapper::start_with(port, gateways));
            return;
        }
        self.mapper = Some(PortMapper::start(port));
    }

    /// Whether hosting answers LAN searches on the discovery port (on by
    /// default; `axcenity-server` turns it off unless `--lan-discovery`).
    /// Takes effect at the next [`host`](Self::host).
    pub fn set_lan_discovery(&mut self, on: bool) {
        self.lan_discovery = on;
    }

    /// Hosting secured asks the router to forward the game's port (UPnP,
    /// PCP or NAT-PMP), so players on the internet can join by address.
    /// Takes effect at the next [`host`](Self::host).
    pub fn set_port_mapping(&mut self, on: bool) {
        self.port_mapping = on;
    }

    /// Hosting also takes players in web pages, over WebSockets on TCP
    /// `port` (browser plan W6; 0 picks a free one); `None` doesn't. Takes
    /// effect at the next [`host`](Self::host).
    pub fn set_websocket_port(&mut self, port: Option<u16>) {
        self.websocket_port = port;
    }

    /// Hosting: the TCP port players in web pages join on, if it takes
    /// them.
    pub fn hosted_websocket_port(&self) -> Option<u16> {
        match &self.session {
            Session::Hosting(host) => host.server().websocket_port(),
            _ => None,
        }
    }

    /// Hosting: the router's outside address and port that it forwards to
    /// the game, once it has mapped them.
    pub fn public_address(&self) -> Option<std::net::SocketAddr> {
        self.public_address
    }

    /// Logs what the router said about the port.
    fn port_mapping_events(&mut self) {
        let Some(mapper) = &self.mapper else {
            return;
        };
        for event in mapper.take_events() {
            match event {
                MapEvent::Mapped {
                    external,
                    method,
                    permanent,
                } => {
                    let link = match self.fingerprint() {
                        Some(fingerprint) => {
                            crate::secure::join_link(&external.to_string(), &fingerprint)
                        }
                        None => external.to_string(),
                    };
                    let lasts = if permanent {
                        " (the router keeps it until the game stops)"
                    } else {
                        ""
                    };
                    self.log.push(format!(
                        "The router forwards {external} to this game ({method}){lasts}; players \
                         on the internet join with {link}"
                    ));
                    if !is_public(external.ip()) {
                        self.log.push(format!(
                            "warning: the router's own outside address {} is a shared or \
                             private one, so another router (often the internet provider's) is \
                             in front of it and players outside still can't reach this game; \
                             use a relay (--relay)",
                            external.ip()
                        ));
                    }
                    self.public_address = Some(external);
                }
                MapEvent::Failed(why) => self.log.push(format!(
                    "The router didn't forward the port ({why}). Players on other networks need \
                     the port forwarded by hand or a relay (--relay)."
                )),
                MapEvent::Lost(why) => {
                    self.public_address = None;
                    self.log.push(format!(
                        "warning: the router stopped forwarding the port ({why}); trying again \
                         each minute"
                    ));
                }
            }
        }
    }

    /// Hosting secured with a relay set: registers with it for a join
    /// code, which arrives in a later receive.
    fn start_relay(&mut self) {
        self.join_code = None;
        let Some(relay) = self.relay.clone() else {
            return;
        };
        if !self.secure {
            self.log.push(format!(
                "warning: a LAN game isn't put on the relay at {relay}; host secured to get a \
                 join code"
            ));
            return;
        }
        let name = self.game.name.clone();
        let Session::Hosting(host) = &mut self.session else {
            return;
        };
        let started = crate::transport::resolve(&relay)
            .and_then(|address| host.server_mut().start_relay(address, &name));
        match started {
            Ok(()) => self
                .log
                .push(format!("Asking the relay at {relay} for a join code...")),
            Err(err) => self
                .log
                .push(format!("warning: can't use the relay at {relay}: {err}")),
        }
    }

    /// Hosts register with, and players join codes through, the relay at
    /// `relay` (`"host:port"`, MP5); `None` uses none.
    pub fn set_relay(&mut self, relay: Option<String>) {
        self.relay = relay;
    }

    /// Joining by code tries a direct path first (on by default; off
    /// always goes through the relay, for tests).
    pub fn set_punching(&mut self, punch: bool) {
        self.punch = punch;
    }

    /// Hosting through a relay: the game's join code, once it has one.
    pub fn join_code(&self) -> Option<&str> {
        self.join_code.as_deref()
    }

    /// While hosting on the network: what other players join with
    /// (`NetworkService:GetJoinInfo()`, SH1). Empty otherwise.
    pub fn join_info(&self) -> JoinInfo {
        let Session::Hosting(host) = &self.session else {
            return JoinInfo::default();
        };
        let on_steam = match (&self.steam, host.server().is_on_steam(), self.steam_lobby()) {
            (Some(_), true, Some(lobby)) => Some(format!("steam-lobby:{lobby}")),
            (Some(steam), true, None) => Some(format!("steam:{}", steam.user())),
            _ => None,
        };
        let Some(lan) = self.lan_address.filter(|_| host.server().port().is_some()) else {
            return JoinInfo {
                link: on_steam,
                ..JoinInfo::default()
            };
        };
        let fingerprint = host.server().fingerprint();
        let code = self.join_code.as_deref();
        let link = fingerprint.map(
            |fingerprint| match (code, &self.relay, self.public_address) {
                (Some(code), Some(relay), _) => {
                    crate::secure::join_link(&format!("{relay}/{code}"), fingerprint)
                }
                (_, _, Some(public)) => crate::secure::join_link(&public.to_string(), fingerprint),
                _ => crate::secure::join_link(&lan.to_string(), fingerprint),
            },
        );
        JoinInfo {
            address: Some(lan.to_string()),
            public_address: self.public_address.map(|address| address.to_string()),
            link,
            code: code.map(display_code),
        }
    }

    /// Joined: how this device reached the host.
    pub fn route(&self) -> Option<Route> {
        match &self.session {
            Session::Joined(join) => join.route(),
            _ => None,
        }
    }

    /// Hosts secured (the default) or not: LAN games and `--insecure`
    /// aren't. Takes effect at the next [`host`](Self::host).
    pub fn set_secure(&mut self, secure: bool) {
        self.secure = secure;
    }

    /// Where this install keeps its server certificate (so players who
    /// joined before still trust it) and the certificates of servers its
    /// player joined: the engine's data folder, never a project.
    pub fn set_data_folder(&mut self, folder: Option<std::path::PathBuf>) {
        self.data_folder = folder;
        self.player_key = None;
    }

    /// While hosting secured: the certificate's fingerprint, which join
    /// links carry.
    pub fn fingerprint(&self) -> Option<String> {
        match &self.session {
            Session::Hosting(host) => host.server().fingerprint().map(str::to_owned),
            _ => None,
        }
    }

    /// While hosting secured: how many connect tokens were handed out.
    pub fn tokens_issued(&self) -> usize {
        match &self.session {
            Session::Hosting(host) => host.server().tokens_issued(),
            _ => 0,
        }
    }

    /// This install's player key (R21.3), which proves its `UserId` to
    /// secured servers: the one in the data folder, made there the first
    /// time it's needed.
    fn player_key(&mut self) -> Option<Arc<PlayerKey>> {
        if self.player_key.is_none() {
            self.player_key = PlayerKey::load_or_create(self.data_folder.as_deref()).map(Arc::new);
        }
        self.player_key.clone()
    }

    /// The fingerprint of the server certificate kept in `folder`, if one
    /// is (Shield Phase 10: what a stopped server's exports name it by).
    /// Makes none.
    pub fn saved_fingerprint(folder: &std::path::Path) -> Option<String> {
        let text = axcenity_platform::fs::read_to_string(folder.join(CERT_FILE)).ok()?;
        serde_json::from_str::<ServerCert>(&text)
            .ok()
            .map(|cert| cert.fingerprint())
    }

    /// This install's server certificate: the one in the data folder (made
    /// there the first time), else a new one.
    fn certificate(&mut self) -> ServerCert {
        let Some(folder) = &self.data_folder else {
            return ServerCert::generate();
        };
        let path = folder.join(CERT_FILE);
        match ServerCert::load_or_make(&path) {
            Ok(cert) => cert,
            Err(err) => {
                self.log.push(format!(
                    "warning: can't use the server certificate at {} ({err}); using a new \
                     one, so players who joined before are told it changed",
                    path.display()
                ));
                ServerCert::generate()
            }
        }
    }

    /// Which certificate to accept from the server at `link`'s address: the
    /// link's fingerprint, else the one remembered for the address.
    fn trust_for(&self, fingerprint: Option<String>) -> Trust {
        match (fingerprint, &self.data_folder) {
            (Some(fingerprint), _) => Trust::Pinned(fingerprint),
            (None, Some(folder)) => Trust::Remember(folder.join(KNOWN_SERVERS_FILE)),
            (None, None) => Trust::Any,
        }
    }

    /// A client joining `to`, secured when the server is.
    fn client_for(&mut self, to: &JoinedTo, user_id: u64) -> std::io::Result<Client> {
        if crate::websocket::is_websocket(&to.address) {
            if to
                .password
                .as_deref()
                .is_some_and(|password| !password.is_empty())
                && !crate::websocket::may_send_password(&to.address)
            {
                return Err(std::io::Error::other(
                    "a password isn't sent over an unencrypted ws:// address on the internet: \
                     join the host's wss:// address",
                ));
            }
            return Client::connect_websocket(&to.address);
        }
        if let Some(host) = steam_host(&to.address) {
            let Some(steam) = self.steam.clone() else {
                return Err(std::io::Error::other(
                    "this game isn't running on Steam, so it can't join a Steam host",
                ));
            };
            return Client::join_steam(steam, host);
        }
        let game = self.game.clone();
        let password = to.password.clone();
        let key = self.player_key();
        let request =
            move |address| TokenRequest::new(&game, password, address).signed_by(user_id, key);
        match &to.code {
            Some(code) => {
                Client::join_code(&to.address, code, request, to.trust.clone(), self.punch)
            }
            None => Client::join(&to.address, request, to.trust.clone()),
        }
    }

    /// What `text` joins: an address, a code on the relay set, or a link
    /// with either (`axcenity://join/relay:port/CODE#fingerprint`).
    fn join_target(&self, text: &str, password: Option<String>) -> Result<JoinedTo, String> {
        if crate::websocket::is_websocket(text) {
            return Ok(JoinedTo {
                address: text.trim().to_owned(),
                code: None,
                password,
                trust: Trust::Any,
            });
        }
        if text.trim().starts_with("steam:") {
            if steam_host(text).is_none() {
                return Err(format!(
                    "\"{}\" isn't a Steam host: steam: and a SteamID64, such as \
                     steam:76561197960287930.",
                    text.trim()
                ));
            }
            return Ok(JoinedTo {
                address: text.trim().to_owned(),
                code: None,
                password,
                trust: Trust::Any,
            });
        }
        let (address, fingerprint) = split_join_link(text);
        let relayed = match address.rsplit_once('/') {
            Some((relay, code)) => Some((relay.to_owned(), code.to_owned())),
            None if !address.contains(':') && normalize_code(&address).is_some() => {
                let Some(relay) = self.relay.clone() else {
                    return Err(format!(
                        "To join with the code {}, say which relay it's on (--relay \
                         address:port), or join with the host's link.",
                        address.trim()
                    ));
                };
                Some((relay, address.clone()))
            }
            None => None,
        };
        Ok(match relayed {
            Some((relay, code)) => {
                let Some(code) = normalize_code(&code) else {
                    return Err(format!("\"{code}\" isn't a join code, such as K7Q-M2P."));
                };
                JoinedTo {
                    address: relay,
                    code: Some(code),
                    password,
                    // A code is new each time a game is hosted, so there's
                    // nothing to remember: a link pins the host, a bare
                    // code trusts the relay.
                    trust: fingerprint.map_or(Trust::Any, Trust::Pinned),
                }
            }
            None => JoinedTo {
                address,
                code: None,
                password,
                trust: self.trust_for(fingerprint),
            },
        })
    }

    /// Hosts with an in-memory server only loopback clients reach, and
    /// returns one (single-player and editor Play, and tests).
    pub fn host_in_memory(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        own_player: bool,
    ) -> Client {
        self.disconnect(world, scripts);
        let own_player = own_player.then(|| local_name(world, scripts));
        let mut host = Host::new(
            Server::in_memory(),
            HostSettings {
                game: self.game.clone(),
                max_players: max_players(world),
                password: None,
                own_player,
            },
        );
        let client = host.server_mut().connect_loopback();
        self.start_shield_session(&mut host, Transport::Loopback);
        self.session = Session::Hosting(Box::new(host));
        client
    }

    /// Joins the game at `address` (`"host:port"`, or a join link
    /// `axcenity://join/host:port#fingerprint`), or says why it can't
    /// start. A refusal or failure later fires `ConnectionFailed`. A
    /// secured server's certificate must match the link's fingerprint, or
    /// the one remembered for the address (MP4).
    pub fn join(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        address: &str,
        password: Option<String>,
    ) -> Result<(), String> {
        if address.trim().starts_with("steam-lobby:") {
            let Some(lobby) = steam_lobby::steam_lobby(address) else {
                return Err(format!(
                    "\"{}\" isn't a Steam lobby: steam-lobby: and the lobby's number.",
                    address.trim()
                ));
            };
            return self.join_lobby(world, scripts, lobby);
        }
        let to = self.join_target(address, password)?;
        let client = self
            .client_for(&to, scripts.user_id() as u64)
            .map_err(|err| format!("Can't join {}: {err}.", to.address))?;
        self.join_through(world, scripts, client, to.password.clone());
        self.log.push(match &to.code {
            Some(code) => format!(
                "Joining {} through the relay at {}...",
                display_code(code),
                to.address
            ),
            None if steam_host(&to.address).is_some() => {
                format!("Joining {} over Steam...", to.address)
            }
            None => format!("Joining {}...", to.address),
        });
        self.joined_to = Some(to);
        self.rejoins = 0;
        Ok(())
    }

    /// Joined to a multi-room server: the room this device is in, its ID
    /// and name.
    pub fn room(&self) -> Option<(&str, &str)> {
        self.room
            .as_ref()
            .map(|(id, name)| (id.as_str(), name.as_str()))
    }

    /// Joined to a multi-room server: asks to move this player to the
    /// room `to` asks for, on the same connection. The log says when it's
    /// refused.
    pub fn move_to_room(&mut self, to: crate::rooms::RoomRequest) {
        if let Session::Joined(join) = &mut self.session {
            join.move_to_room(to);
        }
    }

    /// Hosting: sends `player`'s device to the server at `link` (a join
    /// link, `axcenity://join/host:port#fingerprint`): it leaves and joins
    /// there with a token of its own. False when `player` isn't a
    /// connected player's.
    pub fn redirect(&mut self, player: InstanceId, link: &str) -> bool {
        let Some(peer) = self
            .players
            .iter()
            .find(|(_, id)| **id == player)
            .map(|(peer, _)| *peer)
        else {
            return false;
        };
        let Session::Hosting(host) = &mut self.session else {
            return false;
        };
        host.send_to(
            peer,
            &Message::Redirect {
                link: link.to_owned(),
            },
        );
        true
    }

    /// Hosts one room of a multi-room server (`rooms::Router`): its
    /// players come from the router over `port`, which owns the socket
    /// (and the certificate, when secured). `Players.MaxPlayers` is the
    /// room's cap.
    pub fn host_routed(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        port: crate::rooms::RoomPort,
        password: Option<String>,
    ) {
        self.disconnect(world, scripts);
        let max_players = max_players(world);
        let room = port.room().clone();
        let server = Server::routed(port);
        let secured = server.fingerprint().is_some();
        let mut host = Host::new(
            server,
            HostSettings {
                game: self.game.clone(),
                max_players,
                password,
                own_player: None,
            },
        );
        host.set_key_folder(self.data_folder.as_deref());
        let transport = if secured {
            Transport::Secured
        } else {
            Transport::Unsecured
        };
        self.start_shield_session(&mut host, transport);
        self.session = Session::Hosting(Box::new(host));
        self.log.push(format!(
            "Hosting \"{}\" (version {}) in room {room}, for {max_players} players.",
            self.game.name, self.game.version
        ));
    }

    /// Shares cool-offs and bans with `turn_away` (a multi-room server's,
    /// which its router's token port and every room use), instead of this
    /// network's own. Call before hosting.
    pub fn set_turn_away(&mut self, turn_away: crate::TurnAway) {
        turn_away.set_bans(self.shield.bans());
        self.turn_away = turn_away;
    }

    /// This install's server certificate (the data folder's, made there
    /// the first time), for a multi-room server's router to listen with.
    pub fn server_certificate(&mut self) -> crate::ServerCert {
        self.certificate()
    }

    /// Hosting a room of a multi-room server whose router closed it (the
    /// room closes, or the host stops): time to shut down.
    pub fn is_room_closed(&self) -> bool {
        matches!(&self.session, Session::Hosting(host) if host.server().is_router_gone())
    }

    /// Joins with `name` instead of the local Player's name, which a
    /// headless device such as a bot (`axcenity-bots`) doesn't have.
    pub fn set_join_name(&mut self, name: impl Into<String>) {
        self.join_name = Some(name.into());
    }

    /// Joined: how many times the server moved this device's character
    /// back since it joined.
    pub fn corrections(&self) -> u64 {
        self.corrections
    }

    /// Joins through `client`, such as a loopback one.
    pub fn join_through(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        client: Client,
        password: Option<String>,
    ) {
        self.disconnect(world, scripts);
        let join = self.start_join(world, scripts, client, password);
        self.corrections = 0;
        self.session = Session::Joined(Box::new(join));
    }

    fn start_join(
        &self,
        world: &World,
        scripts: &ScriptRuntime,
        client: Client,
        password: Option<String>,
    ) -> Join {
        let name = self
            .join_name
            .clone()
            .unwrap_or_else(|| self.local_name(world, scripts));
        let user_id = scripts.user_id() as u64;
        Join::start(client, &self.game, &name, password, user_id)
            .with_content(self.content.as_deref())
    }

    /// While rejoining, tries again when it's time; gives up at the
    /// deadline, as a failed join does.
    fn try_rejoin(&mut self, world: &mut World, scripts: &mut ScriptRuntime) {
        let Some(rejoining) = &mut self.rejoining else {
            return;
        };
        if !matches!(self.session, Session::Offline) || self.clock < rejoining.next_try {
            return;
        }
        if self.clock >= rejoining.deadline {
            let reason = format!(
                "Lost the connection to the server and couldn't rejoin: {}",
                rejoining.reason
            );
            self.rejoining = None;
            self.joined_to = None;
            self.remove_players(world, scripts);
            self.log.push(format!("warning: {reason}"));
            say_disconnected(scripts, &reason);
            scripts.fire_connection_failed(world, &reason);
            return;
        }
        rejoining.next_try = self.clock + rejoining.wait;
        rejoining.wait = (rejoining.wait * 2.0).min(REJOIN_MOST_WAIT);
        let Some(to) = self.joined_to.clone() else {
            return;
        };
        match self.client_for(&to, scripts.user_id() as u64) {
            Ok(client) => {
                let room = self.room.as_ref().map_or("", |(id, _)| id.as_str());
                let join = self
                    .start_join(world, scripts, client, to.password)
                    .rejoining(self.rejoin_key)
                    .in_room(room);
                self.session = Session::Joined(Box::new(join));
                self.log.push(format!("Rejoining {}...", to.address));
            }
            Err(err) => self
                .log
                .push(format!("Can't rejoin {} yet: {err}.", to.address)),
        }
    }

    /// Whether a host spares this computer's own addresses from Shield's
    /// cool-off (true, so bots and tools on it always get in). Tests turn
    /// it off to check the cool-off over the loopback. Takes effect at the
    /// next [`host`](Self::host).
    pub fn spare_this_computer(&mut self, spare: bool) {
        self.spare_this_computer = spare;
    }

    /// Leaves the game or stops hosting; the other players leave `Players`.
    pub fn disconnect(&mut self, world: &mut World, scripts: &mut ScriptRuntime) {
        self.disconnect_saying(world, scripts, None);
    }

    /// Like [`disconnect`](Self::disconnect); a host first tells every
    /// player `reason` (as a refusal), so their devices show it at once and
    /// don't try to rejoin. The dedicated server says "The server is
    /// shutting down." when it's stopped (EA07-12).
    pub fn shut_down(&mut self, world: &mut World, scripts: &mut ScriptRuntime, reason: &str) {
        self.disconnect_saying(world, scripts, Some(reason));
    }

    fn disconnect_saying(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        reason: Option<&str>,
    ) {
        match std::mem::replace(&mut self.session, Session::Offline) {
            Session::Offline => {}
            Session::Hosting(mut host) => {
                match reason {
                    Some(reason) => host.shut_down_saying(reason),
                    None => host.shut_down(),
                }
                scripts.share_server_effects(false);
                self.log.push("Stopped hosting.".to_owned());
            }
            Session::Joined(mut join) => {
                join.leave();
                self.log.push("Left the game.".to_owned());
            }
        }
        self.leave_lobbies();
        self.answerer = None;
        self.join_code = None;
        // Dropping the mapper removes the router's mappings.
        self.mapper = None;
        self.public_address = None;
        self.joined_to = None;
        self.rejoining = None;
        self.replicator = Replicator::default();
        self.need_snapshot.clear();
        self.motion.clear();
        self.sent_levels = None;
        self.smoother = Smoother::default();
        self.streams.clear();
        self.script_requests.clear();
        self.finished_requests.clear();
        self.checks.clear();
        self.carry_keys.clear();
        self.departed_strikes.clear();
        self.driven.clear();
        self.predictor = Predictor::default();
        self.owned_by.clear();
        self.owned.clear();
        self.owned_sender = OwnedSender::default();
        self.pushed.clear();
        self.remove_players(world, scripts);
    }

    fn remove_players(&mut self, world: &mut World, scripts: &mut ScriptRuntime) {
        let mut players: Vec<InstanceId> =
            std::mem::take(&mut self.players).into_values().collect();
        // A replica has the server's Players; the device keeps its own.
        if scripts.is_client_only() {
            players.extend(world.get(world.players()).into_iter().flat_map(|service| {
                service.children().iter().copied().filter(|&id| {
                    world
                        .get(id)
                        .is_some_and(|i| i.class() == ClassName::Player)
                })
            }));
        }
        for player in players {
            scripts.remove_player(world, player);
        }
    }

    /// Frame order's network receive, before input: does what scripts
    /// asked of `NetworkService` last frame, then takes in what arrived,
    /// so `Players` has whoever joined or left, and answers LAN searches.
    pub fn receive(&mut self, world: &mut World, scripts: &mut ScriptRuntime, seconds: f64) {
        if let Some(steam) = &self.steam {
            steam.run_frame();
        }
        for request in scripts.take_network_requests() {
            self.follow(world, scripts, request);
        }
        self.follow_lobbies(world, scripts);
        let elapsed = Duration::from_secs_f64(seconds.max(0.0));
        self.seconds = seconds.max(0.0);
        self.clock += self.seconds;
        self.check_event_names(world);
        self.require_server_movement(world);
        self.try_rejoin(world, scripts);
        self.port_mapping_events();
        // Players whose RemoteFunction questions piled up last frame
        // (EA07-5).
        for player in scripts.take_remote_flags() {
            let from = self
                .players
                .iter()
                .find(|&(_, &id)| id == player)
                .map(|(&from, _)| from);
            if let Some(from) = from {
                self.flag(world, scripts, from, axcenity_script::BACKLOG_REASON, None);
            }
        }
        let events = match &mut self.session {
            Session::Offline => Vec::new(),
            Session::Hosting(host) => {
                self.log.extend(host.server().take_token_log());
                for event in host.server().relay_events() {
                    match event {
                        RelayEvent::Hosted { code } => {
                            let relay = self.relay.clone().unwrap_or_default();
                            let link = match host.server().fingerprint() {
                                Some(fingerprint) => crate::secure::join_link(
                                    &format!("{relay}/{code}"),
                                    fingerprint,
                                ),
                                None => format!("axcenity://join/{relay}/{code}"),
                            };
                            self.log.push(format!(
                                "Join code {} on the relay at {relay}; players join with {link}",
                                display_code(&code)
                            ));
                            self.join_code = Some(code);
                        }
                        RelayEvent::Trouble(trouble) => {
                            self.log.push(format!("warning: {trouble}"));
                        }
                    }
                }
                host.update(elapsed)
            }
            Session::Joined(join) => join.update(elapsed),
        };
        for event in events {
            self.apply(world, scripts, event);
        }
        if let Some(link) = self.redirect.take() {
            self.log
                .push(format!("The server sent this device to {link}."));
            let password = self.joined_to.as_ref().and_then(|to| to.password.clone());
            if let Err(why) = self.join(world, scripts, &link, password) {
                self.log.push(format!("warning: {why}"));
                scripts.fire_connection_failed(world, &why);
            }
        }
        let checking = Instant::now();
        self.after_shield();
        if self.is_hosting() {
            self.shield_time += checking.elapsed();
        }
        scripts.set_network_status(self.is_hosting(), self.is_hosting() || self.is_joined());
        scripts.set_steam_running(self.steam.is_some());
        scripts.set_join_info(world, &self.join_info());
        self.chat_and_kicks(world, scripts);
        if scripts.is_client_only() && matches!(self.session, Session::Joined(_)) {
            self.smoother.step(world, self.seconds);
        }
        self.set_game_clock(world);
        for request in std::mem::take(&mut self.finished_requests) {
            scripts.finish_stream_around(world, request);
        }
        if let (Some(answerer), Session::Hosting(host)) = (&self.answerer, &self.session) {
            let settings = host.settings();
            answerer.answer(&HostInfo {
                game: settings.game.name.clone(),
                version: settings.game.version.clone(),
                port: host.port().unwrap_or_default(),
                players: host.players().len() as u32,
                max_players: settings.max_players as u32,
                password: settings.password.is_some(),
            });
        }
        if let Some(search) = &mut self.search
            && let Some(games) = search.update(elapsed)
        {
            self.search = None;
            scripts.finish_lan_search(world, &games);
        }
    }

    /// The game's clock is the server's (AP1c): the server's own, and on a
    /// player's device the moment the parts it shows are at ([`DELAY`]
    /// behind the server's clock as heard), so the waves under what floats
    /// are where they were for the server. The estimate moves on with the
    /// frame and eases toward what's heard, so it never jumps unless it's
    /// far off (a join, a stall).
    ///
    /// [`DELAY`]: crate::motion::DELAY
    fn set_game_clock(&mut self, world: &mut World) {
        match self.session {
            Session::Hosting(_) => world.set_game_clock(self.clock),
            Session::Joined(_) => {
                let Some(heard) = self.heard_clock else {
                    return;
                };
                let estimate = match self.server_clock {
                    Some(clock) if (clock + self.seconds - heard).abs() < 0.5 => {
                        let clock = clock + self.seconds;
                        clock + (heard - clock) * 0.1
                    }
                    _ => heard,
                };
                self.server_clock = Some(estimate);
                world.set_game_clock(estimate - crate::motion::DELAY);
                // Until something newer is heard, the server's clock goes on.
                self.heard_clock = Some(heard + self.seconds);
            }
            Session::Offline => {
                self.heard_clock = None;
                self.server_clock = None;
            }
        }
    }

    /// Joined: an update or motion carried the server's clock at `time`.
    fn hear_clock(&mut self, time: f64) {
        self.heard_clock = Some(self.heard_clock.map_or(time, |heard| heard.max(time)));
    }

    /// Frame order's network send, after the frame's scripts and physics.
    /// Hosting: each player gets what changed in `world` (a player who
    /// just joined, all of it), then the scripts' messages for them.
    /// Joined: the server gets the scripts' messages. Hosting under a
    /// Shield ledger, players' balances and items are checked first.
    pub fn send(&mut self, world: &mut World, scripts: &mut ScriptRuntime) {
        // Scripts' ShieldService calls first (Phase 8): an AllowGain this
        // frame counts in this frame's ledger check.
        let checking = Instant::now();
        self.follow_shield_requests(world, scripts);
        self.follow_travel_requests(world, scripts);
        self.record_script_http(scripts);
        self.check_ledger(world, scripts);
        if self.is_hosting() {
            self.shield_time += checking.elapsed();
        }
        let world = &*world;
        self.record_targets(world);
        // Replays (Phase 81) note the world as this frame left it.
        let requests = scripts.take_replay_requests();
        self.replays
            .frame(world, requests, self.seconds, &self.game, &mut self.log);
        let messages = scripts.take_remote_messages();
        let mine = self.moved_here(world, scripts);
        match &mut self.session {
            Session::Offline => {}
            Session::Hosting(host) => {
                let levels = level_state(scripts);
                // With nobody to send it to there's nothing to compare yet.
                let mut update = if self.players.is_empty() {
                    Update::default()
                } else {
                    self.replicator.frame_at(world, Some(self.clock))
                };
                update.time = self.clock;
                if levels != self.sent_levels {
                    update.levels.clone_from(&levels);
                    self.sent_levels.clone_from(&levels);
                }
                // Streaming (Phase 80): each player gets their share of
                // this, and what's come into range and left it.
                let settings = Settings::of(world);
                let streaming = settings.is_some() || self.streams.is_active();
                if streaming {
                    self.streams.frame(world, self.seconds);
                    // Whoever the shared budget left waiting last frame
                    // goes first (PI-12).
                    let mut order: Vec<(u32, InstanceId)> = self
                        .players
                        .iter()
                        .map(|(&peer, &player)| (peer, player))
                        .collect();
                    if let Some(first) = self.streams.first_in_line()
                        && let Some(at) = order.iter().position(|&(peer, _)| peer == first)
                    {
                        order.rotate_left(at);
                    }
                    for (peer, player) in order {
                        if self.need_snapshot.contains(&peer) {
                            continue;
                        }
                        let character = character_position(world, player);
                        let owned = self.owned_by.get(&peer).cloned().unwrap_or_default();
                        let result = self.streams.for_peer(
                            world,
                            settings.as_ref(),
                            peer,
                            character,
                            &owned,
                            &update,
                            self.clock,
                        );
                        for mut update in result.updates {
                            update.time = self.clock;
                            host.send_to(peer, &Message::Update { update });
                        }
                        for request in result.answered {
                            if self.script_requests.remove(&(peer, request)) {
                                self.finished_requests.push(request);
                            } else {
                                host.send_to(peer, &Message::StreamedAround { request });
                            }
                        }
                    }
                } else if !update.is_empty() {
                    let message = Message::Update { update };
                    for &peer in self.players.keys() {
                        if !self.need_snapshot.contains(&peer) {
                            host.send_to(peer, &message);
                        }
                    }
                }
                let parts = if streaming {
                    Vec::new()
                } else {
                    self.replicator.parts(world)
                };
                // Lag compensation (Phase 81): where moving parts are now,
                // and how late each player sees them: their round trip
                // plus the smoothing delay.
                if !self.players.is_empty() {
                    let rewinds: Vec<(InstanceId, f64)> = self
                        .players
                        .iter()
                        .map(|(&peer, &player)| {
                            let rtt = host.stats_of(peer).map_or(0.0, |stats| stats.rtt);
                            (player, rtt + crate::motion::DELAY)
                        })
                        .collect();
                    scripts.record_lag(world, self.clock, &rewinds);
                }
                // Who moves what (Phase 66): each player their character,
                // and the assemblies the server gives them.
                let owned = scripts.owned_parts(world);
                for (&peer, &player) in &self.players {
                    let now: BTreeSet<InstanceId> =
                        owned.get(&player).into_iter().flatten().copied().collect();
                    if self.owned_by.get(&peer) != Some(&now) {
                        let parts = now.iter().map(|id| id.to_bits()).collect();
                        host.send_to(peer, &Message::Ownership { parts });
                        self.owned_by.insert(peer, now);
                    }
                }
                self.owned_by
                    .retain(|peer, _| self.players.contains_key(peer));
                let server_moved = server_moves_characters(world);
                for (&peer, &player) in &self.players {
                    // A server-moved character's device hears where it is
                    // in the answers to its moves instead (MP6a).
                    if server_moved {
                        if let Some(answer) =
                            self.driven.get_mut(&peer).and_then(Driven::take_answer)
                        {
                            host.send_datagram(peer, answer.to_bytes());
                        }
                        continue;
                    }
                    let check = self.checks.entry(peer).or_default();
                    if let Some(update) = check.correction(world, player, self.clock) {
                        host.send_to(peer, &Message::Correction { update });
                    }
                }
                self.checks
                    .retain(|peer, _| self.players.contains_key(peer));
                self.driven
                    .retain(|peer, _| self.players.contains_key(peer));
                // Terrain server Scripts changed (SC3): everyone in the
                // game needs it; who joins now gets it after their snapshot.
                let edited = scripts.take_terrain_edits();
                let joined = self
                    .players
                    .keys()
                    .copied()
                    .filter(|peer| !self.need_snapshot.contains(peer));
                self.terrain.edited(&edited, joined);
                for peer in std::mem::take(&mut self.need_snapshot) {
                    let Some(&you) = self.players.get(&peer) else {
                        continue;
                    };
                    let mut update = if let Some(settings) = &settings {
                        let owned = self.owned_by.get(&peer).cloned().unwrap_or_default();
                        let character = character_position(world, you);
                        self.streams
                            .start_peer(world, settings, peer, character, &owned);
                        let streams = &self.streams;
                        let mut update = self
                            .replicator
                            .snapshot_of(world, |id| streams.snapshot_has(peer, id));
                        update.streamed_out = self.streams.out_of(peer);
                        update
                    } else {
                        self.replicator.snapshot(world)
                    };
                    update.time = self.clock;
                    update.levels.clone_from(&levels);
                    host.send_to(
                        peer,
                        &Message::Snapshot {
                            you: you.to_bits(),
                            update,
                        },
                    );
                    let theirs = self
                        .streams
                        .of(peer)
                        .map_or(parts.as_slice(), PeerStream::parts);
                    self.motion
                        .insert(peer, MotionSender::new(world, theirs, self.motion_budget));
                    self.terrain.joined(peer, scripts.all_terrain_edits());
                    self.items.joined(peer);
                }
                self.terrain.retain(|peer| self.players.contains_key(&peer));
                for &peer in self.players.keys() {
                    let chunks = self.terrain.take(world, peer);
                    if !chunks.is_empty() {
                        host.send_to(peer, &Message::TerrainPatch { chunks });
                    }
                }
                // Item records (AE-01.2): each player's own containers and
                // the Public ones, after the Instances that hold them.
                self.items.retain(|peer| self.players.contains_key(&peer));
                let streams = &self.streams;
                let sends = self.items.frame(world, &self.players, |peer, id| {
                    streams.snapshot_has(peer, id)
                });
                for (peer, containers) in sends {
                    host.send_to(peer, &Message::Items { containers });
                }
                // What server Scripts played and emitted, after the
                // Instances they're in (P1.4).
                scripts.share_server_effects(!self.players.is_empty());
                let effects = scripts.take_server_effects();
                if !effects.is_empty() {
                    for &peer in self.players.keys() {
                        let (sounds, emits) = crate::effects::for_player(&effects, |id| {
                            streams.snapshot_has(peer, id)
                        });
                        if !sounds.is_empty() || !emits.is_empty() {
                            host.send_to(peer, &Message::Effects { sounds, emits });
                        }
                    }
                }
                // Then each player's share of the parts that moved.
                self.motion_states.clear();
                for (&peer, sender) in &mut self.motion {
                    let Some(&player) = self.players.get(&peer) else {
                        continue;
                    };
                    let focus = character_position(world, player);
                    // A player isn't sent what they move themselves.
                    let mut theirs: BTreeSet<InstanceId> =
                        character_parts(world, player).into_iter().collect();
                    theirs.extend(self.owned_by.get(&peer).into_iter().flatten().copied());
                    let (packets, settled) = sender.frame_sharing(
                        world,
                        self.streams
                            .of(peer)
                            .map_or(parts.as_slice(), PeerStream::parts),
                        focus,
                        &theirs,
                        self.seconds,
                        self.clock,
                        &mut self.motion_states,
                    );
                    if !settled.is_empty() {
                        let update = Update {
                            ops: settled,
                            time: self.clock,
                            ..Update::default()
                        };
                        host.send_to(peer, &Message::Update { update });
                    }
                    for packet in packets {
                        host.send_datagram(peer, packet);
                    }
                }
                // Players never hear of the server's own Instances.
                let visible = |id: InstanceId| world.contains(id) && !world.is_server_only(id);
                for message in messages {
                    let peer = self
                        .players
                        .iter()
                        .find(|&(_, &player)| player == message.player)
                        .map(|(&peer, _)| peer);
                    if message.to == Side::Client
                        && let Some(peer) = peer
                    {
                        let unreliable = message.kind == MessageKind::Event
                            && axcenity_script::is_unreliable(world, message.remote);
                        let message = WireMessage::from_message(&message, &visible);
                        if !unreliable {
                            host.send_to(peer, &Message::Remote { message });
                        } else if let Some(datagram) = message.to_datagram() {
                            host.send_datagram(peer, datagram);
                        } else {
                            log::warn!("an Unreliable NetworkEvent's firing was too big to send");
                        }
                    }
                }
                host.flush();
            }
            Session::Joined(join) => {
                // What this device moves goes to the server, and isn't
                // smoothed from what the server sends back.
                if scripts.is_client_only() && join.you().is_some() {
                    self.smoother.set_owned(mine.clone());
                    let mut mine: Vec<InstanceId> = mine.into_iter().collect();
                    // A server-moved character goes as moves (MP6a), never
                    // as where it is.
                    if server_moves_characters(world) {
                        let character: BTreeSet<InstanceId> = scripts
                            .local_player()
                            .map(|me| character_parts(world, me))
                            .unwrap_or_default()
                            .into_iter()
                            .collect();
                        mine.retain(|id| !character.contains(id));
                        if let Some(packet) = self.predictor.packet(self.seconds) {
                            join.send_datagram(packet);
                        }
                    }
                    let seat = own_seat(world, scripts);
                    // Pushes add up between packets (`OwnedSender::due`).
                    let pushes: Vec<(u64, [f32; 2])> = if self.owned_sender.due(self.seconds) {
                        std::mem::take(&mut self.pushed)
                            .into_iter()
                            .take(crate::ownership::MOST_PUSHES)
                            .collect()
                    } else {
                        Vec::new()
                    };
                    if let Some(owned) = self.owned_sender.frame(
                        world,
                        &mine,
                        self.running,
                        seat,
                        pushes,
                        self.seconds,
                        self.clock,
                    ) {
                        join.send_datagram(owned.to_bytes());
                    }
                }
                // The server never had this device's own Instances.
                let shared = |id: InstanceId| !id.is_local();
                for message in messages {
                    let unreliable = message.kind == MessageKind::Event
                        && axcenity_script::is_unreliable(world, message.remote);
                    let message = WireMessage::from_message(&message, &shared);
                    if !unreliable {
                        join.send(&Message::Remote { message });
                    } else if let Some(datagram) = message.to_datagram() {
                        join.send_datagram(datagram);
                    } else {
                        log::warn!("an Unreliable NetworkEvent's firing was too big to send");
                    }
                }
                join.flush();
            }
        }
    }

    fn follow(&mut self, world: &mut World, scripts: &mut ScriptRuntime, request: NetworkRequest) {
        let result = match request {
            NetworkRequest::Host { port, password } => {
                self.host(world, scripts, port, password, true).map(|_| ())
            }
            NetworkRequest::Join { address, password } => {
                self.join(world, scripts, &address, password)
            }
            NetworkRequest::Disconnect => {
                self.disconnect(world, scripts);
                Ok(())
            }
            NetworkRequest::InviteFriends => {
                self.invite_friends();
                Ok(())
            }
            NetworkRequest::StreamAround {
                player,
                position,
                request,
            } => {
                self.stream_around(world, scripts, player, position, request);
                Ok(())
            }
            NetworkRequest::FindLanGames => {
                if self.search.is_none() {
                    match LanSearch::start(self.discovery_port, &self.game.name) {
                        Ok(search) => self.search = Some(search),
                        Err(err) => {
                            self.log
                                .push(format!("warning: can't search the LAN: {err}"));
                            scripts.finish_lan_search(world, &Vec::<LanGame>::new());
                        }
                    }
                }
                Ok(())
            }
        };
        if let Err(reason) = result {
            self.log.push(format!("warning: {reason}"));
            scripts.fire_connection_failed(world, &reason);
        }
    }

    fn apply(&mut self, world: &mut World, scripts: &mut ScriptRuntime, event: SessionEvent) {
        match event {
            SessionEvent::Joined(peer) => self.player_joined(world, scripts, peer),
            SessionEvent::Left(id) => self.player_left(world, scripts, id),
            SessionEvent::Welcomed(you) => {
                if let Session::Joined(join) = &self.session {
                    self.rejoin_key = join.rejoin_key();
                }
                scripts.rename_local_player(world, &you.name);
                let how = match self.route() {
                    Some(Route::Punched(host)) => format!(", directly at {host}"),
                    Some(Route::Relayed(relay)) => format!(", through the relay at {relay}"),
                    Some(Route::Steam) => " over Steam".to_owned(),
                    _ => String::new(),
                };
                self.log.push(format!(
                    "Joined \"{}\" as {}{how}.",
                    self.game.name, you.name
                ));
            }
            SessionEvent::Refused {
                why,
                rule,
                category,
                address,
            } => {
                self.log.push(format!("warning: {why}"));
                let at = self.moment();
                self.shield.record_protocol_refusal(
                    at,
                    address,
                    &ProtocolRefusal {
                        rule,
                        category,
                        for_host: why,
                    },
                );
            }
            SessionEvent::CooledOff(cool_off) => {
                let why = format!(
                    "turned {} away for {} seconds: {} join requests from it were refused within {} seconds (Shield's network.cool_off)",
                    cool_off.address,
                    cool_off.seconds,
                    cool_off.refusals,
                    self.shield.policy().cool_off.window_seconds
                );
                self.log.push(format!("warning: Shield {why}."));
                let at = self.moment();
                self.shield.record_protocol_refusal(
                    at,
                    Some(cool_off.address),
                    &ProtocolRefusal {
                        rule: ADDRESS_COOL_OFF,
                        category: Category::Network,
                        for_host: why,
                    },
                );
            }
            SessionEvent::JoinRefused {
                name,
                user_id,
                identity,
                refusal,
                from,
            } => {
                self.log.push(format!(
                    "warning: Refused {name}{from}: {}",
                    refusal.for_host
                ));
                let who = PlayerRef {
                    connection: 0,
                    user_id,
                    name,
                    identity,
                };
                let at = self.moment();
                self.shield.record_join_refusal(at, &who, &refusal);
            }
            SessionEvent::JoinNoted { player, note } => {
                let Some(who) = self.player_ref(world, player) else {
                    return;
                };
                self.log.push(format!(
                    "warning: Shield noted {}: {}",
                    who.name, note.for_host
                ));
                let at = self.moment();
                self.shield.record_join_note(at, &who, &note);
            }
            SessionEvent::Snapshot { you, update } => {
                if !self.is_hosting() {
                    self.follow_server(world, scripts, InstanceId::from_bits(you), &update);
                    self.follows += 1;
                    if self.rejoining.take().is_some() {
                        self.rejoins += 1;
                        self.log.push("Rejoined the game.".to_owned());
                    }
                }
            }
            SessionEvent::TerrainPatch(chunks) => {
                if !self.is_hosting() {
                    for chunk in &chunks {
                        terrain_sync::apply(world, chunk);
                    }
                }
            }
            SessionEvent::Items(containers) => {
                if !self.is_hosting() {
                    for container in &containers {
                        item_sync::apply(world, container);
                    }
                }
            }
            SessionEvent::Effects { sounds, emits } => {
                if !self.is_hosting() && scripts.is_client_only() {
                    scripts.play_server_effects(world, crate::effects::received(&sounds, &emits));
                }
            }
            SessionEvent::Update(update) => {
                if !self.is_hosting() && scripts.is_client_only() {
                    self.hear_clock(update.time);
                    let applied = apply(world, &update);
                    for id in applied.placed {
                        self.smoother.settle(id, update.time);
                    }
                    if !applied.streamed_out.is_empty() || !applied.streamed_in.is_empty() {
                        scripts.note_streaming(world, &applied.streamed_out, &applied.streamed_in);
                    }
                    if let Some(levels) = &update.levels {
                        follow_levels(scripts, levels, true);
                    }
                    for player in applied.players_leaving {
                        scripts.remove_player(world, player);
                    }
                    for player in applied.players_added {
                        scripts.add_replicated_player(world, player);
                    }
                }
            }
            SessionEvent::Remote { from, message } => self.deliver(world, scripts, from, &message),
            SessionEvent::Datagram { from, bytes } => {
                self.hear_datagram(world, scripts, from, &bytes)
            }
            SessionEvent::Flagged {
                from,
                reason,
                observed,
            } => self.flag(world, scripts, from, reason, observed),
            SessionEvent::Chat { from, text } => {
                let Some(&player) = self.players.get(&from) else {
                    return;
                };
                let Some(text) = crate::chat_text(&text) else {
                    return;
                };
                if let Some(text) = scripts.filter_chat(world, Some(player), &text) {
                    self.deliver_chat(scripts, Some(player), text);
                }
            }
            SessionEvent::Console { from, line } => {
                self.run_console_line(world, scripts, from, &line)
            }
            SessionEvent::ChatLine { player, text } => {
                if !self.is_hosting() && scripts.is_client_only() {
                    let player = (player != 0)
                        .then(|| InstanceId::from_bits(player))
                        .filter(|&id| world.contains(id));
                    scripts.receive_chat(player, text);
                }
            }
            SessionEvent::Ownership(parts) => {
                if !self.is_hosting() {
                    self.owned = parts.into_iter().map(InstanceId::from_bits).collect();
                }
            }
            SessionEvent::Correction(update) => {
                if !self.is_hosting() && scripts.is_client_only() {
                    apply(world, &update);
                    self.corrections += 1;
                    self.log
                        .push("The server moved your character back.".to_owned());
                }
            }
            SessionEvent::StreamAround {
                from,
                request,
                position,
            } => {
                if self.players.contains_key(&from) {
                    let [x, y, z] = position;
                    self.stream_around_for_peer(world, from, Vector3::new(x, y, z), request, false);
                }
            }
            SessionEvent::StreamedAround(request) => {
                scripts.finish_stream_around(world, request);
            }
            SessionEvent::InRoom { room, name } => {
                self.log.push(format!("In room \"{name}\" ({room})."));
                self.room = Some((room, name));
            }
            // Moving room on the same connection: this room's players and
            // what this device moved go; the new room's `Welcome` and
            // snapshot follow, as at a join.
            SessionEvent::Transferred { room, name } => {
                self.forget_what_this_device_moves();
                self.remove_players(world, scripts);
                self.log
                    .push(format!("Moving to room \"{name}\" ({room})..."));
                self.room = Some((room, name));
            }
            SessionEvent::TransferRefused(reason) => {
                self.log
                    .push(format!("warning: Couldn't move room: {reason}"));
            }
            SessionEvent::Redirected(link) => self.redirect = Some(link),
            // Lost after joining (the server crashed or stopped, or the
            // network failed): the world stays as it was while this device
            // tries to rejoin (MP2).
            SessionEvent::Lost(reason) if self.rejoin_seconds > 0.0 && self.joined_to.is_some() => {
                self.start_rejoining(reason)
            }
            // A try at rejoining that failed: the next waits longer.
            SessionEvent::Failed(reason) if self.rejoining.is_some() => {
                self.session = Session::Offline;
                self.log.push(format!("Couldn't rejoin yet: {reason}"));
            }
            SessionEvent::Failed(reason) | SessionEvent::Lost(reason) => {
                self.session = Session::Offline;
                self.joined_to = None;
                self.remove_players(world, scripts);
                self.log.push(format!("warning: {reason}"));
                say_disconnected(scripts, &reason);
                scripts.fire_connection_failed(world, &reason);
            }
        }
    }

    /// A player joined the game this computer hosts: they get a Player,
    /// a snapshot of the world and what they carried from another room.
    fn player_joined(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        peer: crate::handshake::Peer,
    ) {
        let you = match &self.session {
            Session::Joined(join) => join.you().map(|you| you.id),
            _ => None,
        };
        if you == Some(peer.id) || self.players.contains_key(&peer.id) {
            return;
        }
        // A player's device gets everyone's Player with the
        // server's world.
        if !self.is_hosting() {
            return;
        }
        self.log.push(format!("{} joined.", peer.name));
        // What the room it came from gave it (RP-04), read before
        // PlayerAdded fires.
        let arrival = match &self.session {
            Session::Hosting(host) => host.arrival_of(peer.id),
            _ => None,
        };
        let player = scripts.add_arriving_player(
            world,
            &peer.name,
            &peer.display_name,
            peer.user_id as f64,
            arrival,
        );
        self.players.insert(peer.id, player);
        self.need_snapshot.insert(peer.id);
        self.carry_over(&peer);
    }

    /// A player left: their Shield record is kept for a rejoin, and
    /// their Player goes.
    fn player_left(&mut self, world: &mut World, scripts: &mut ScriptRuntime, id: u32) {
        self.need_snapshot.remove(&id);
        // Kept for a rejoin by the same proved player (Phase 4).
        let carry = self.carry_keys.remove(&id);
        let at = self.moment();
        self.shield.player_left(at, id, carry);
        if let (Some(key), Some(check)) = (carry, self.checks.remove(&id)) {
            if self.departed_strikes.len() >= axcenity_shield::MOST_DEPARTED {
                self.departed_strikes.pop_first();
            }
            self.departed_strikes.insert(key, check.strikes());
        }
        self.streams.remove(id);
        self.pushes.forget(id);
        if let Some(player) = self.players.remove(&id) {
            if self.is_hosting() {
                let name = world
                    .get(player)
                    .map(|player| player.name().to_owned())
                    .unwrap_or_default();
                self.log.push(format!("{name} left."));
            }
            scripts.remove_player(world, player);
        }
    }

    /// An unreliable message from player `from`'s device (or, on a
    /// player's device, from the server): an unreliable RemoteEvent, a
    /// server-moved character's input, the parts the device moves, or
    /// where the server has things.
    fn hear_datagram(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        from: u32,
        bytes: &[u8],
    ) {
        if bytes.first() == Some(&REMOTE_TAG) {
            self.hear_unreliable(world, scripts, from, bytes);
        } else if self.is_hosting() {
            // Restricted by Shield: the character stays where the
            // server has it, and its device is told (Phase 6).
            if self.shield.restricted(from, Category::Movement, self.clock) {
                if bytes.first() == Some(&OWNED_TAG) {
                    self.checks.entry(from).or_default().correct = true;
                }
            } else if bytes.first() == Some(&MOVES_TAG) {
                if server_moves_characters(world)
                    && self.players.contains_key(&from)
                    && let Some(moves) = moves_from_bytes(bytes)
                {
                    self.driven.entry(from).or_default().receive(moves);
                }
            } else if bytes.first() == Some(&OWNED_TAG)
                && let Some(owned) = Owned::from_bytes(bytes)
                && let Some(&player) = self.players.get(&from)
            {
                self.hear_owned(world, scripts, from, player, owned);
            }
        } else if scripts.is_client_only() && bytes.first() == Some(&MOVED_TAG) {
            if let Some(moved) = Moved::from_bytes(bytes) {
                self.predictor.heard(moved);
            }
        } else if scripts.is_client_only()
            && let Some(motion) = Motion::from_bytes(bytes)
        {
            self.hear_clock(motion.time);
            self.smoother.receive(world, &motion);
        }
    }

    /// Where player `from`'s device says the parts it moves are, on the
    /// host. Shield checks them against the game's movement limits and
    /// this player's exceptions (Phase 2a) and flags what breaks them;
    /// what the player's character pushed is taken within what it could
    /// push (AP2a).
    fn hear_owned(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        from: u32,
        player: InstanceId,
        mut owned: Owned,
    ) {
        // Shield's share of the frame (Phase 11).
        let checking = Instant::now();
        // The server moves a server-moved character: where
        // its device says it is doesn't count (MP6a).
        if server_moves_characters(world) {
            let character = character_parts(world, player);
            owned
                .motion
                .parts
                .retain(|(id, _)| !character.contains(&InstanceId::from_bits(*id)));
        }
        let assemblies = self.owned_by.get(&from).cloned().unwrap_or_default();
        let characters: Vec<InstanceId> = self
            .players
            .values()
            .filter_map(|&player| character_of(world, player))
            .collect();
        // The game's limits and this player's exceptions
        // (Shield Phase 2a).
        let policy = self.shield.policy();
        let flag_every = |reason: &'static str| {
            policy.flag_every_seconds(crate::shield_rules::rule_name(reason))
        };
        let sender = Sender {
            player,
            assemblies: &assemblies,
            characters: &characters,
            movement: &policy.movement,
            allowance: self.shield.movement_allowance(from, self.clock),
            teleport: self.shield.teleport_expected(from, self.clock),
            flag_every: &flag_every,
            frame: self.seconds,
        };
        let received = self.checks.entry(from).or_default().receive(
            world,
            &scripts.assets(),
            &sender,
            &owned,
            self.clock,
        );
        if received.teleported {
            self.shield.take_teleport(from, self.clock);
        }
        // What its character pushed, within what it could
        // (AP2a). A server-moved character pushes as the
        // server steps it.
        if !server_moves_characters(world) && !received.stale && !owned.pushes.is_empty() {
            let moved: BTreeSet<InstanceId> = self.owned_by.values().flatten().copied().collect();
            self.pushes.receive(
                world,
                &scripts.assets(),
                from,
                player,
                &owned.pushes,
                &moved,
                self.clock,
            );
        }
        if let Some(refusal) = received.flag {
            self.flag_refusal(world, scripts, from, refusal);
        }
        self.shield_time += checking.elapsed();
    }

    /// A console command typed by player `from`, run when their UserId
    /// is verified and in ConsoleService.AllowedUserIds.
    fn run_console_line(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        from: u32,
        line: &str,
    ) {
        let Some(&player) = self.players.get(&from) else {
            return;
        };
        let name = world
            .get(player)
            .map(|p| p.name().to_owned())
            .unwrap_or_default();
        // AllowedUserIds means something only for a UserId the
        // player proved (R21.3): anyone can say anyone's.
        let verified = match &self.session {
            Session::Hosting(host) => host.is_verified(from),
            _ => false,
        };
        if !verified {
            self.log.push(format!(
                "warning: {name} may not run `{line}`: their UserId isn't verified \
                 (join a secured server with this version or later, or over Steam)"
            ));
            return;
        }
        match scripts.run_remote_console_command(world, player, line) {
            ConsoleRun::Ran => self.log.push(format!("{name} ran `{line}`")),
            ConsoleRun::NotAllowed => self.log.push(format!(
                "warning: {name} may not run `{line}`: their UserId isn't in ConsoleService.AllowedUserIds"
            )),
            ConsoleRun::Unknown => self
                .log
                .push(format!("warning: {name} typed an unknown command `{line}`")),
        }
    }

    /// The connection to the server was lost after joining (it crashed
    /// or stopped, or the network failed): the world stays as it was
    /// while this device tries to rejoin (MP2).
    fn start_rejoining(&mut self, reason: String) {
        self.session = Session::Offline;
        self.forget_what_this_device_moves();
        self.log.push(format!(
            "warning: Lost the connection to the server: {reason} Trying to rejoin for {} seconds.",
            self.rejoin_seconds
        ));
        self.rejoining = Some(Rejoining {
            deadline: self.clock + self.rejoin_seconds,
            next_try: self.clock + 1.0,
            wait: 1.0,
            reason,
        });
    }

    /// Forgets the parts this device moved and pushed, and its
    /// predictions, for a new room or a rejoin.
    fn forget_what_this_device_moves(&mut self) {
        self.owned.clear();
        self.owned_sender = OwnedSender::default();
        self.pushed.clear();
        self.predictor = Predictor::default();
    }
}

/// Tells the player on this device why their game ended (a kick, a ban,
/// the server stopping, a lost connection; readiness P1.5): a system
/// line in the chat window, which stays on screen. A game's own
/// `NetworkService.ConnectionFailed` handler can show more.
fn say_disconnected(scripts: &mut ScriptRuntime, reason: &str) {
    scripts.receive_chat(None, format!("Disconnected: {reason}"));
}

impl Network {
    /// This device joined: its world becomes `update`, the server's world,
    /// with its own copy's Terrain landscapes (the same version of the
    /// game), and its LocalScripts start again there as `you`'s.
    fn follow_server(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        you: InstanceId,
        update: &Update,
    ) {
        let mut replica = world.empty_replica();
        let applied = apply(&mut replica, update);
        self.smoother = Smoother::default();
        if let Some(levels) = &update.levels {
            follow_levels(scripts, levels, false);
        }
        let terrains: Vec<InstanceId> = replica
            .descendants_iter(replica.root())
            .filter(|&id| {
                replica
                    .get(id)
                    .is_some_and(|i| i.class() == ClassName::Terrain)
            })
            .collect();
        for id in terrains {
            if let Some(data) = world.terrain(id) {
                replica.set_terrain(id, data.clone());
            }
        }
        // Scripts inside objects (G2) that aren't in the server's world
        // yet: templates the server will clone, and those in models not
        // streamed in. They start with their file's code when they arrive.
        let objects: BTreeSet<InstanceId> = self
            .client_scripts
            .iter()
            .filter(|code| {
                world
                    .get(code.instance)
                    .is_some_and(|i| i.source_file().is_some())
            })
            .map(|code| code.instance)
            .collect();
        scripts.become_client(world, replica, you);
        scripts.note_streaming(world, &applied.streamed_out, &[]);
        let mut modules_first = Vec::new();
        for class in [ClassName::ModuleScript, ClassName::LocalScript] {
            for code in &self.client_scripts {
                if world.get(code.instance).map(|i| i.class()) == Some(class) {
                    modules_first.push(code.clone());
                }
            }
        }
        for code in modules_first {
            scripts.start_script(world, code.instance, &code.path, &code.source);
        }
        let mut missing = 0;
        for code in &self.client_scripts {
            if objects.contains(&code.instance) {
                scripts.know_code(&code.path, &code.source);
            } else if !world.contains(code.instance) {
                missing += 1;
            }
        }
        // What the server placed before this device joined, such as a
        // clone of a template, starts with its file's code.
        let root = world.root();
        scripts.start_arrived(world, &[root]);
        if missing > 0 {
            self.log.push(format!(
                "warning: {missing} of this game's scripts aren't in the server's world"
            ));
        }
        self.log.push(format!(
            "Following the server's world ({} Instances).",
            update.ops.len()
        ));
    }

    /// A script's `RequestStreamAroundAsync` for `player`, once its host
    /// has it: another device's player here, this device's player to the
    /// server, or to the host's drawing for a player on this device.
    fn stream_around(
        &mut self,
        world: &World,
        scripts: &mut ScriptRuntime,
        player: InstanceId,
        position: Vector3,
        request: u64,
    ) {
        if Settings::of(world).is_none() {
            // Nothing streams: it's all here already.
            self.finished_requests.push(request);
            return;
        }
        if let Session::Joined(join) = &mut self.session {
            if scripts.local_player() == Some(player) {
                join.send(&Message::StreamAround {
                    request,
                    position: [position.x, position.y, position.z],
                });
            } else {
                self.finished_requests.push(request);
            }
            return;
        }
        let peer = self
            .players
            .iter()
            .find(|&(_, &p)| p == player)
            .map(|(&peer, _)| peer);
        match (peer, self.is_hosting()) {
            (Some(peer), true) => {
                self.stream_around_for_peer(world, peer, position, request, true);
            }
            _ => self.viewer_requests.push((request, position)),
        }
    }

    fn stream_around_for_peer(
        &mut self,
        world: &World,
        peer: u32,
        position: Vector3,
        request: u64,
        from_script: bool,
    ) {
        if Settings::of(world).is_none() {
            if from_script {
                self.finished_requests.push(request);
            } else if let Session::Hosting(host) = &mut self.session {
                host.send_to(peer, &Message::StreamedAround { request });
            }
            return;
        }
        if from_script {
            self.script_requests.insert((peer, request));
        }
        self.streams
            .request_region(peer, position, request, self.clock);
    }

    /// An unreliable NetworkEvent's firing (RP-06): delivered as a
    /// reliable one is, if it names a NetworkEvent that is `Unreliable`
    /// here too. Anything else in such a datagram is dropped.
    pub(crate) fn hear_unreliable(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        from: u32,
        bytes: &[u8],
    ) {
        let Some(message) = WireMessage::from_datagram(bytes) else {
            log::info!("dropped an unreadable unreliable message from player {from}");
            return;
        };
        if !axcenity_script::is_unreliable(world, InstanceId::from_bits(message.remote)) {
            log::info!("dropped an unreliable message from player {from} for a reliable remote");
            return;
        }
        self.deliver(world, scripts, from, &message);
    }

    /// A remote message arrived. On the host it's from player `from`, so
    /// it's theirs whatever it says, and it must name a RemoteEvent or
    /// RemoteFunction players can see; Instances in it that they can't
    /// arrive as nil. On a player's device it's from the server.
    pub(crate) fn deliver(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        from: u32,
        message: &WireMessage,
    ) {
        if self.is_hosting() {
            let Some(&player) = self.players.get(&from) else {
                return;
            };
            // Restricted by Shield: nothing they send reaches the game's
            // scripts for a while (Phase 6).
            if self.shield.restricted(from, Category::Network, self.clock) {
                self.refuse_restricted(from, message);
                return;
            }
            let remote = InstanceId::from_bits(message.remote);
            let reachable = |id: InstanceId| world.contains(id) && !world.is_server_only(id);
            // An activation names an Ability (Phase 76); the server checks
            // it's theirs, its cost, cooldown and tags. A game system's
            // request (AE-01.2) names what it's for, which the system
            // checks.
            let is_remote = world
                .get(remote)
                .is_some_and(|instance| match message.kind {
                    WireKind::Activate => instance.class() == ClassName::Ability,
                    WireKind::Request { .. } => true,
                    _ => matches!(
                        instance.class(),
                        ClassName::RemoteEvent | ClassName::RemoteFunction
                    ),
                });
            if !is_remote || !reachable(remote) {
                log::info!("dropped a message from player {from} for no remote it can reach");
                return;
            }
            // The game's schema for this remote, and its cooldown (Shield
            // Phase 2b).
            let checking = Instant::now();
            let refused = match message.kind {
                WireKind::Event | WireKind::Invoke { .. }
                    if !self.shield.policy().events.is_empty() =>
                {
                    world.full_name(remote).and_then(|path| {
                        let args = crate::shield_rules::args(world, &message.args, &reachable);
                        self.shield.check_event(from, &path, &args, self.clock)
                    })
                }
                _ => None,
            };
            if let Some(finding) = refused {
                self.refuse_remote(world, scripts, from, message, finding);
                self.shield_time += checking.elapsed();
                return;
            }
            self.shield_time += checking.elapsed();
            let message = message.to_message(Side::Server, player, &reachable);
            scripts.receive_remote_messages(vec![message]);
        } else if scripts.is_client_only() {
            let player = InstanceId::from_bits(message.player);
            let exists = |id: InstanceId| world.contains(id);
            let message = message.to_message(Side::Client, player, &exists);
            scripts.receive_remote_messages(vec![message]);
        }
    }
}

impl Network {
    /// Hosting: where each player's character is as this frame sends it,
    /// so hits on it can be judged as players' devices showed it (Shield
    /// Phase 2b).
    fn record_targets(&mut self, world: &World) {
        if !self.is_hosting() {
            return;
        }
        let mut roots = BTreeSet::new();
        for &player in self.players.values() {
            if let Some(character) = character_of(world, player)
                && let Some(root) = crate::ownership::root_of(world, character)
                && let Some(at) = position_of(world, root)
            {
                self.shield.record_position(root.to_bits(), self.clock, at);
                roots.insert(root.to_bits());
            }
        }
        // Characters that left or respawned, and other targets judged
        // before: nothing to rewind to any more.
        self.shield
            .retain_targets(&|target| roots.contains(&target));
    }

    /// Judges a hit `shooter` (a Player) claims on `target` (a part) at
    /// `hit`, within `max_range` of their character if given: against
    /// where the target was as the shooter's device showed it (half the
    /// round trip and the display delay ago) when it's a player's
    /// character, else where it is, with room for how far it moves in
    /// that time. False refuses it: the player is flagged (at most once a
    /// second) and it's kept as Shield evidence (Phase 2b; Luau gets it in
    /// Phase 8).
    pub fn validate_hit(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        shooter: InstanceId,
        target: InstanceId,
        hit: Vector3,
        max_range: Option<f64>,
    ) -> Result<bool, ShieldError> {
        let is_player = world
            .get(shooter)
            .is_some_and(|i| i.class() == ClassName::Player);
        if !is_player {
            return Err(ShieldError::InvalidHit(
                "only a Player claims hits".to_owned(),
            ));
        }
        let Some(target_at) = position_of(world, target) else {
            return Err(ShieldError::InvalidHit(
                "a hit's target is a part in the world".to_owned(),
            ));
        };
        let hit = [f64::from(hit.x), f64::from(hit.y), f64::from(hit.z)];
        let connection = self.connection_of(shooter);
        // How far behind the server the shooter's device shows others.
        let behind = match (&self.session, connection) {
            (Session::Hosting(host), Some(from)) => {
                host.stats_of(from).map_or(0.0, |stats| stats.rtt / 2.0) + crate::motion::DELAY
            }
            // The host's own player sees the server's world as it is.
            _ => 0.0,
        };
        let shooter_at = character_of(world, shooter)
            .and_then(|character| crate::ownership::root_of(world, character))
            .and_then(|root| position_of(world, root))
            .unwrap_or(hit);
        // A player's character: its recorded history and its size.
        let character = self
            .players
            .values()
            .filter_map(|&player| character_of(world, player))
            .find(|&character| character == target || world.is_descendant_of(target, character));
        let (key, radius, seconds_ago) = match character
            .and_then(|character| Some((character, crate::ownership::root_of(world, character)?)))
        {
            Some((character, root)) => (root.to_bits(), reach_of(world, character, root), behind),
            None => {
                // Anything else is judged where it is, with room for how
                // far it moved meanwhile.
                let speed = world
                    .get(target)
                    .and_then(|i| i.property("AssemblyLinearVelocity"))
                    .and_then(Value::as_vector3)
                    .map_or(0.0, |v| f64::from(v.x.hypot(v.y).hypot(v.z)));
                let max_rewind = self.shield.policy().hits.max_rewind_seconds;
                self.shield
                    .record_position(target.to_bits(), self.clock, target_at);
                (
                    target.to_bits(),
                    reach_of(world, target, target) + speed * behind.min(max_rewind),
                    0.0,
                )
            }
        };
        let claim = HitClaim {
            target: key,
            target_radius: radius,
            shooter: shooter_at,
            hit,
            seconds_ago,
            max_range,
        };
        let Some(finding) = self.shield.check_hit(self.clock, &claim) else {
            return Ok(true);
        };
        if let Some(from) = connection {
            self.flag_with(world, scripts, from, finding, HIT_REFUSED);
        }
        Ok(false)
    }

    /// Drops a remote message the game's schema or cooldown refused: a
    /// NetworkFunction call is answered with an error so the device's
    /// `InvokeServer` doesn't wait forever, and the player is flagged at
    /// most once a second for each reason (the rule's `flag_every_seconds`).
    fn refuse_remote(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        from: u32,
        message: &WireMessage,
        finding: Finding,
    ) {
        let reason = if finding.reason == axcenity_shield::EVENT_TOO_FAST {
            axcenity_shield::EVENT_TOO_FAST
        } else {
            axcenity_shield::EVENT_REFUSED
        };
        if let WireKind::Invoke { call } = message.kind
            && let Session::Hosting(host) = &mut self.session
        {
            let answer = WireMessage {
                remote: message.remote,
                player: message.player,
                kind: WireKind::Reply {
                    call,
                    error: Some(format!(
                        "the server refused this call: your device {reason}"
                    )),
                },
                args: Vec::new(),
            };
            host.send_to(from, &Message::Remote { message: answer });
        }
        self.flag_with(world, scripts, from, finding, reason);
    }
}

/// A part's position, as Shield takes it.
fn position_of(world: &World, part: InstanceId) -> Option<[f64; 3]> {
    let at = world.get(part)?.property("Position")?.as_vector3()?;
    Some([f64::from(at.x), f64::from(at.y), f64::from(at.z)])
}

/// How far from `root` a hit on `model` (a character, or one part) may
/// land: the furthest corner of its parts.
pub(crate) fn reach_of(world: &World, model: InstanceId, root: InstanceId) -> f64 {
    let Some(centre) = position_of(world, root) else {
        return 0.0;
    };
    std::iter::once(model)
        .chain(world.descendants(model))
        .filter_map(|id| {
            let part = world.get(id)?;
            let at = part.property("Position")?.as_vector3()?;
            let size = part.property("Size")?.as_vector3()?;
            let half = 0.5 * f64::from(size.x.hypot(size.y).hypot(size.z));
            let (dx, dy, dz) = (
                f64::from(at.x) - centre[0],
                f64::from(at.y) - centre[1],
                f64::from(at.z) - centre[2],
            );
            Some(dx.hypot(dy).hypot(dz) + half)
        })
        .fold(0.0, f64::max)
}

/// `LevelService`'s levels as players are told them; `None` for a game
/// without levels.
fn level_state(scripts: &ScriptRuntime) -> Option<LevelState> {
    let levels = scripts.levels();
    levels.saved()?;
    Some(LevelState {
        current: levels.current().to_owned(),
        added: levels
            .added_models()
            .iter()
            .map(|(name, model)| (name.clone(), model.to_bits()))
            .collect(),
    })
}

fn follow_levels(scripts: &mut ScriptRuntime, levels: &LevelState, loaded: bool) {
    let added = levels
        .added
        .iter()
        .map(|(name, model)| (name.clone(), InstanceId::from_bits(*model)))
        .collect();
    scripts.follow_levels(&levels.current, added, loaded);
}

/// Where `player`'s character is: its PrimaryPart, else its
/// HumanoidRootPart, else its first part.
pub(crate) fn character_position(world: &World, player: InstanceId) -> Option<Vector3> {
    let character = world.get(player)?.property("Character")?.as_instance()?;
    let model = world.get(character)?;
    let root = model
        .property("PrimaryPart")
        .and_then(Value::as_instance)
        .or_else(|| world.find_first_child(character, "HumanoidRootPart"))
        .or_else(|| {
            world
                .descendants_iter(character)
                .find(|&id| world.get(id).is_some_and(|i| i.class().is_base_part()))
        })?;
    world.get(root)?.property("Position")?.as_vector3()
}

impl Network {
    /// Player `from` was flagged: logged, `Players.PlayerFlagged` fires,
    /// and they're kicked if it's their `kick_flags`th in a minute (MP3).
    fn flag(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        from: u32,
        reason: &'static str,
        observed: Option<axcenity_shield::Observation>,
    ) {
        let mut finding = crate::shield_rules::finding(reason);
        finding.observed = observed;
        self.flag_with(world, scripts, from, finding, reason);
    }

    /// A refused move flagged the player: its evidence says what was seen
    /// (Shield Phase 2a).
    fn flag_refusal(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        from: u32,
        refusal: Refusal,
    ) {
        let reason = refusal.reason;
        let finding = crate::shield_rules::refusal_finding(refusal);
        self.flag_with(world, scripts, from, finding, reason);
    }

    fn flag_with(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        from: u32,
        finding: Finding,
        reason: &'static str,
    ) {
        let Some(&player) = self.players.get(&from) else {
            return;
        };
        // At most once each `flag_every_seconds` (1 unless the game's
        // policy says) for each reason, however often it happens.
        if !self
            .shield
            .flag_due(from, &finding.rule.name, reason, self.clock)
        {
            return;
        }
        self.flag_count += 1;
        let Some(who) = self.player_ref(world, from) else {
            return;
        };
        let name = who.name.clone();
        let measured = finding
            .observed
            .as_ref()
            .map(|seen| {
                format!(
                    " (measured {} {} {}, {} allowed)",
                    seen.quantity,
                    two_places(seen.observed),
                    seen.unit,
                    two_places(seen.expected)
                )
            })
            .unwrap_or_default();
        self.log.push(format!(
            "warning: {name} was flagged: their device {reason}{measured}"
        ));
        let rule = finding.rule.name.clone();
        let action = self.shield.report(self.moment(), &who, finding);
        scripts.fire_player_flagged(world, player, reason, &rule);
        if let Some(action) = action {
            self.take_action(&name, action.clone(), reason, false);
            self.tell_scripts(world, scripts, player, &action, reason);
        }
    }

    /// Who the player on connection `from` is, for Shield's evidence.
    /// A player joined: what they left with last time is theirs again, if
    /// a key or Steam proved it's them (Shield Phase 4). Unproved players
    /// could claim anyone's UserId, so nothing carries to them.
    fn carry_over(&mut self, peer: &crate::handshake::Peer) {
        let identity = match &self.session {
            Session::Hosting(host) => host.identity_of(peer.id),
            _ => return,
        };
        let carry = match identity {
            Identity::Key | Identity::Steam if peer.user_id != 0 => Some(peer.user_id),
            _ => None,
        };
        let Some(key) = carry else {
            return;
        };
        self.carry_keys.insert(peer.id, key);
        let who = PlayerRef {
            connection: peer.id,
            user_id: peer.user_id,
            name: peer.name.clone(),
            identity,
        };
        let at = self.moment();
        let carried = self.shield.player_joined(at, &who, carry);
        if let Some(strikes) = self.departed_strikes.remove(&key) {
            self.checks.entry(peer.id).or_default().set_strikes(strikes);
        }
        if carried.flags > 0 {
            self.log.push(format!(
                "{} rejoined: {} flags from their last connection still count (Shield).",
                peer.name, carried.flags
            ));
        }
    }

    fn player_ref(&self, world: &World, from: u32) -> Option<PlayerRef> {
        let player = world.get(*self.players.get(&from)?)?;
        Some(PlayerRef {
            connection: from,
            user_id: player
                .property("UserId")
                .and_then(Value::as_number)
                .map_or(0, |id| id as u64),
            name: player.name().to_owned(),
            identity: match &self.session {
                Session::Hosting(host) => host.identity_of(from),
                _ => Identity::Unverified,
            },
        })
    }

    /// The connection `player` (a Player) plays on, when they're on
    /// another device.
    fn connection_of(&self, player: InstanceId) -> Option<u32> {
        self.players
            .iter()
            .find_map(|(&connection, &id)| (id == player).then_some(connection))
    }

    /// Lets `player`'s character do what `allowance` says beyond its
    /// controller's limits for `seconds` (a jetpack, a dash, a ghost
    /// power; Shield Phase 2a), recorded as Shield evidence. The host's
    /// own player isn't checked, so it needs none; anything that isn't a
    /// player in the game is an error.
    pub fn allow_movement(
        &mut self,
        world: &World,
        player: InstanceId,
        allowance: MovementAllowance,
        seconds: f64,
    ) -> Result<(), ShieldError> {
        match self.exception_for(world, player)? {
            Some(who) => self
                .shield
                .allow_movement(self.moment(), &who, allowance, seconds),
            None => Ok(()),
        }
    }

    /// Lets `player`'s character go further than a teleport once within
    /// `seconds` (the game teleports it on their device; Shield Phase 2a).
    pub fn expect_teleport(
        &mut self,
        world: &World,
        player: InstanceId,
        seconds: f64,
    ) -> Result<(), ShieldError> {
        match self.exception_for(world, player)? {
            Some(who) => self.shield.expect_teleport(self.moment(), &who, seconds),
            None => Ok(()),
        }
    }

    /// Who an exception for `player` is for: `None` for a Player on this
    /// device (never checked).
    fn exception_for(
        &self,
        world: &World,
        player: InstanceId,
    ) -> Result<Option<PlayerRef>, ShieldError> {
        if let Some(from) = self.connection_of(player) {
            return Ok(self.player_ref(world, from));
        }
        let is_player = world
            .get(player)
            .is_some_and(|instance| instance.class() == ClassName::Player);
        if is_player {
            Ok(None)
        } else {
            Err(ShieldError::InvalidAllowance(
                "Shield's exceptions are for Players".to_owned(),
            ))
        }
    }

    /// Now, for Shield: the network clock and the wall clock.
    fn moment(&self) -> Moment {
        let unix_ms = axcenity_platform::system_now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| {
                u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
            });
        Moment {
            game_seconds: self.clock,
            unix_ms,
        }
    }

    /// Chat sent on this device and Scripts' system messages, and
    /// `Player:Kick`s (Phase 67). Joined, messages go to the server;
    /// otherwise the server's `OnIncomingMessage` decides on them here.
    fn chat_and_kicks(&mut self, world: &mut World, scripts: &mut ScriptRuntime) {
        let sends = scripts.take_chat_sends();
        let system = scripts.take_system_messages();
        if let Session::Joined(join) = &mut self.session {
            for text in sends {
                join.send(&Message::Chat { text });
            }
        } else {
            let me = scripts.local_player();
            for text in sends {
                if let Some(text) = scripts.filter_chat(world, me, &text) {
                    self.deliver_chat(scripts, me, text);
                }
            }
            for text in system {
                self.deliver_chat(scripts, None, text);
            }
        }
        for (player, reason) in scripts.take_kicks() {
            if Some(player) == scripts.local_player() {
                self.log.push(format!("warning: kicked: {reason}"));
                self.kicked = Some(reason);
                continue;
            }
            let peer = self
                .players
                .iter()
                .find(|&(_, &p)| p == player)
                .map(|(&peer, _)| peer);
            if let (Some(peer), Session::Hosting(host)) = (peer, &mut self.session) {
                let name = world
                    .get(player)
                    .map(|p| p.name().to_owned())
                    .unwrap_or_default();
                self.log.push(format!("Kicked {name}: {reason}"));
                host.kick(peer, &reason);
            }
        }
    }

    /// A message for every device, from `player` (or a system message).
    fn deliver_chat(
        &mut self,
        scripts: &mut ScriptRuntime,
        player: Option<InstanceId>,
        text: String,
    ) {
        if let Session::Hosting(host) = &mut self.session {
            let message = Message::ChatLine {
                player: player.map_or(0, InstanceId::to_bits),
                text: text.clone(),
            };
            for &peer in self.players.keys() {
                host.send_to(peer, &message);
            }
        }
        scripts.receive_chat(player, text);
    }
}

/// `n` to two decimals at most, for a log line: 241, 12.35.
fn two_places(n: f64) -> String {
    let text = format!("{n:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// The seat this device's character sits in.
fn own_seat(world: &World, scripts: &ScriptRuntime) -> Option<InstanceId> {
    let character = character_of(world, scripts.local_player()?)?;
    world
        .all_below(world.workspace(), ClassName::is_seat)
        .into_iter()
        .find(|&seat| {
            world.get(seat).is_some_and(|s| {
                s.property("Occupant")
                    .and_then(Value::as_instance)
                    .and_then(|controller| world.get(controller))
                    .and_then(|controller| controller.parent())
                    == Some(character)
            })
        })
}

/// `Players.MaxPlayers`, at least 1.
fn max_players(world: &World) -> usize {
    world
        .get(world.players())
        .and_then(|players| players.property("MaxPlayers"))
        .and_then(Value::as_number)
        .map(|max| max.round().max(1.0) as usize)
        .unwrap_or(8)
}

/// The name of the player on this device, as the handshake sends it.
fn local_name(world: &World, scripts: &ScriptRuntime) -> String {
    scripts
        .local_player()
        .and_then(|player| world.get(player))
        .map(|player| player.name().to_owned())
        .unwrap_or_else(|| "Player".to_owned())
}

/// The account in `steam:<SteamID64>`, if `text` is one.
fn steam_host(text: &str) -> Option<axcenity_steam::SteamId> {
    let id = text.trim().strip_prefix("steam:")?.trim();
    id.parse::<u64>()
        .ok()
        .filter(|&id| id != 0)
        .map(axcenity_steam::SteamId)
}

/// Whether players' characters are moved by the server from their input
/// (`Players.CharacterAuthority` "Server", MP6a), not by their devices.
pub fn server_moves_characters(world: &World) -> bool {
    world
        .get(world.players())
        .and_then(|players| players.property("CharacterAuthority"))
        .and_then(Value::as_str)
        .is_some_and(|authority| authority.trim().eq_ignore_ascii_case("server"))
}

/// The character controller of `player`'s character.
fn controller_of(world: &World, player: InstanceId) -> Option<InstanceId> {
    let character = character_of(world, player)?;
    world
        .all_below(character, ClassName::is_character_controller)
        .into_iter()
        .next()
}
