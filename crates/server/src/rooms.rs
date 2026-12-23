//! A multi-room server (`--server-mode`): one process, one UDP socket and
//! token port (the `net::rooms::Router`, on the main thread), and rooms
//! that open and close as players come and go, each its own world,
//! Scripts, physics and `Network` on a thread of its own, started from the
//! one [`WorldTemplate`] the server loaded. Rooms share nothing but the
//! template (read-only), the asset caches, and Shield's bans, which the
//! main thread merges and hands back to every room; no room waits for
//! another.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use axcenity_core::bench::Laps;
use axcenity_net::rooms::{
    NewRoom, RoomId, RoomInfo, RoomPort, RoomRules, Router, RouterEvent, RouterSettings,
};
use axcenity_net::shield::{BanList, Policy};
use axcenity_net::{GameInfo, Network, TurnAway};
use axcenity_sim::{FrameCtx, Hosts, Schedule};
use serde_json::json;

use crate::output::{self, Level, Marker};
use crate::template::{RoomStart, WorldTemplate};
use crate::{Server, console, exchange, heartbeat, rate, rcon, status};

/// What every room's `Network` is set up with, as the one world's is.
#[derive(Clone)]
pub struct RoomSetup {
    pub game: GameInfo,
    pub policy: Policy,
    pub kick_flags: Option<usize>,
    pub content: Option<String>,
    pub blocked_content: BTreeMap<String, String>,
    /// The game's developer signature in words, and whether it holds.
    pub signature: (String, bool),
    pub spare_this_computer: bool,
    /// Where the certificate and players' keys are.
    pub data_folder: Option<PathBuf>,
    pub replay_folder: Option<PathBuf>,
    /// Shield's evidence files, one per room's session.
    pub evidence_folder: Option<PathBuf>,
    pub password: Option<String>,
    pub about: exchange::About,
    pub rates: rate::Rates,
}

/// What the main thread tells a room's thread.
enum ToThread {
    /// A console command, answered on the sender.
    Obey(console::Command, Sender<String>),
    /// Every room's bans, merged.
    Bans(BanList),
    /// The server stops: tell the players, save, and stop.
    ShutDown,
}

/// What a room's thread tells the main thread.
pub(crate) enum FromThread {
    /// Its bans changed (Shield banned someone, or a lift).
    Bans(BanList),
}

/// What a room's thread shows the main thread, each frame.
#[derive(Clone, Debug, Default)]
struct Seen {
    players: Vec<String>,
    max_players: usize,
    /// Its recent frames' work.
    frames: status::FrameTimes,
}

/// A room's thread, as the main thread keeps it.
pub(crate) struct RoomThread {
    info: RoomInfo,
    commands: Sender<ToThread>,
    seen: Arc<Mutex<Seen>>,
    thread: Option<JoinHandle<()>>,
}

impl RoomThread {
    fn seen(&self) -> Seen {
        self.seen
            .lock()
            .map(|seen| seen.clone())
            .unwrap_or_default()
    }
}

/// Everything rooms share: the template, their setup, Shield's bans as
/// the server keeps them, the frame times and where reports go.
pub(crate) struct Shared {
    template: Arc<WorldTemplate>,
    setup: Arc<RoomSetup>,
    turn_away: TurnAway,
    reports: Sender<(RoomId, FromThread)>,
}

#[cfg(test)]
impl Shared {
    /// Rooms of `template` with the Standard Shield policy, unsecured.
    pub(crate) fn for_tests(
        template: Arc<WorldTemplate>,
        reports: Sender<(RoomId, FromThreadForTests)>,
    ) -> Shared {
        let game = GameInfo {
            name: "Hello Part".to_owned(),
            version: "1.0".to_owned(),
        };
        Shared {
            template,
            setup: Arc::new(RoomSetup {
                game: game.clone(),
                policy: Policy::standard(),
                kick_flags: None,
                content: None,
                blocked_content: BTreeMap::new(),
                signature: ("unsigned".to_owned(), true),
                spare_this_computer: true,
                data_folder: None,
                replay_folder: None,
                evidence_folder: None,
                password: None,
                about: exchange::About {
                    source: "tests".to_owned(),
                    game: game.name,
                    content: None,
                    signature: None,
                },
                rates: rate::Rates::default(),
            }),
            turn_away: TurnAway::default(),
            reports,
        }
    }
}

#[cfg(test)]
pub(crate) type FromThreadForTests = FromThread;

#[cfg(test)]
impl RoomThread {
    /// Waits for the room's thread to stop (once the router closed it).
    pub(crate) fn join(mut self) -> std::thread::Result<()> {
        match self.thread.take() {
            Some(thread) => thread.join(),
            None => Ok(()),
        }
    }
}

/// Starts room `new`'s thread, for tests.
#[cfg(test)]
pub(crate) fn spawn_for_tests(shared: &Shared, new: NewRoom) -> RoomThread {
    spawn(shared, new, BanList::default()).unwrap()
}

/// Starts room `new`'s thread: it builds the room from the template and
/// hosts it over the router's port.
fn spawn(shared: &Shared, new: NewRoom, bans: BanList) -> std::io::Result<RoomThread> {
    let (commands, inbox) = mpsc::channel();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let info = new.info.clone();
    let template = shared.template.clone();
    let setup = shared.setup.clone();
    let turn_away = shared.turn_away.clone();
    let reports = shared.reports.clone();
    let shown = seen.clone();
    let room = new.info.clone();
    let thread = std::thread::Builder::new()
        .name(format!("room {}", short(&info.id)))
        .spawn(move || {
            let mut room = Room::start(
                &template, &setup, turn_away, bans, room, new.port, reports, shown,
            );
            room.run(&setup, inbox);
        })?;
    Ok(RoomThread {
        info,
        commands,
        seen,
        thread: Some(thread),
    })
}

/// A room ID's first part, for thread names and short lines.
fn short(id: &str) -> &str {
    id.split('-').next().unwrap_or(id)
}

/// One room, on its own thread.
struct Room {
    id: RoomId,
    server: Server,
    schedule: Schedule,
    reports: Sender<(RoomId, FromThread)>,
    seen: Arc<Mutex<Seen>>,
    bans_seen: u64,
    up: Instant,
}

impl Room {
    #[allow(clippy::too_many_arguments)]
    fn start(
        template: &WorldTemplate,
        setup: &RoomSetup,
        turn_away: TurnAway,
        bans: BanList,
        info: RoomInfo,
        port: RoomPort,
        reports: Sender<(RoomId, FromThread)>,
        seen: Arc<Mutex<Seen>>,
    ) -> Room {
        let start = RoomStart {
            id: Some(info.id.clone()),
            template: info.template.clone(),
        };
        let mut sim = template.sim(&start);
        let mut network = Network::new(setup.game.clone());
        network.set_hosting_kind(axcenity_net::shield::Hosting::Dedicated);
        network.set_shield_policy(setup.policy.clone());
        if let Some(flags) = setup.kick_flags {
            network.set_kick_flags(flags);
        }
        network.set_content(setup.content.clone());
        network.set_blocked_content(setup.blocked_content.clone());
        network.shield_mut().set_bans(bans);
        network.set_turn_away(turn_away);
        network.spare_this_computer(setup.spare_this_computer);
        network.set_data_folder(setup.data_folder.clone());
        network.set_replay_folder(setup.replay_folder.clone());
        network.host_routed(
            &mut sim.world,
            &mut sim.scripts,
            port,
            setup.password.clone(),
        );
        network.record_content_signature(&setup.signature.0, setup.signature.1);
        let mut evidence = None;
        if let Some(folder) = &setup.evidence_folder {
            match network.write_evidence(folder) {
                Ok(path) => evidence = Some(path),
                Err(err) => output::server(
                    Level::Warning,
                    &format!(
                        "room {}: Shield can't write evidence to {}: {err}; it's kept in memory only",
                        info.id,
                        folder.display()
                    ),
                ),
            }
        }
        let bans_seen = network.shield().ban_revision();
        let mut server = Server {
            sim,
            network,
            evidence,
            about: setup.about.clone(),
            imports: mpsc::channel(),
            room: Some(info.id.clone()),
        };
        crate::print_log(&mut server.network, server.room.as_deref());
        Room {
            id: info.id,
            server,
            schedule: Schedule::for_host(Hosts::SERVER),
            reports,
            seen,
            bans_seen,
            up: Instant::now(),
        }
    }

    /// Frames until the router closes the room or the server stops.
    fn run(&mut self, setup: &RoomSetup, inbox: Receiver<ToThread>) {
        let rates = setup.rates;
        let mut last = Instant::now();
        loop {
            let started = Instant::now();
            let rate = rates.current(self.server.network.is_hosting_nobody());
            let seconds = started.duration_since(last).as_secs_f64().min(0.1);
            last = started;
            let mut laps = Laps::start();
            self.schedule.run(
                &mut FrameCtx::new(seconds, Hosts::SERVER, &mut self.server),
                &mut laps,
            );
            for error in self.server.sim.assets.take_errors() {
                output::server(Level::Error, &format!("room {}: {error}", self.id));
            }
            loop {
                match inbox.try_recv() {
                    Ok(ToThread::Obey(command, answer)) => {
                        let mut out = String::new();
                        crate::commands::obey(
                            &command,
                            None,
                            &mut self.server,
                            self.up.elapsed().as_secs(),
                            rate,
                            None,
                            &mut out,
                        );
                        let _ = answer.send(out);
                    }
                    Ok(ToThread::Bans(bans)) => self.server.network.take_in_bans(&bans),
                    Ok(ToThread::ShutDown) | Err(TryRecvError::Disconnected) => {
                        crate::shut_down(&mut self.server, console::SHUTTING_DOWN);
                        return;
                    }
                    Err(TryRecvError::Empty) => break,
                }
            }
            crate::commands::take_in_imports(&mut self.server);
            let revision = self.server.network.shield().ban_revision();
            if revision != self.bans_seen {
                self.bans_seen = revision;
                let bans = self.server.network.shield().bans().clone();
                let _ = self.reports.send((self.id.clone(), FromThread::Bans(bans)));
            }
            // Its own lock, which only the main thread's status reads.
            if let Ok(mut seen) = self.seen.lock() {
                seen.players = crate::commands::player_names(&self.server.sim.world);
                seen.max_players = crate::max_players(&self.server.sim.world);
                seen.frames.note(started.elapsed());
            }
            if self.server.network.is_room_closed() {
                crate::shut_down(&mut self.server, "This room has closed.");
                return;
            }
            let next_task = self
                .server
                .sim
                .scripts
                .seconds_to_next_task()
                .map(Duration::from_secs_f64);
            let rest = rates.rest(started.elapsed(), rate, next_task);
            std::thread::sleep(rest.sleep);
            if let Err(err) = self.server.network.rest(rest.wait) {
                output::server(Level::Error, &format!("room {}: {err}", self.id));
            }
        }
    }
}

/// Where a console command's answer goes.
enum ReplyTo {
    Console,
    Rcon(rcon::Request),
}

impl ReplyTo {
    fn send(self, text: String) {
        match self {
            ReplyTo::Console => print!("{text}"),
            ReplyTo::Rcon(request) => {
                let text = if text.trim().is_empty() {
                    "ok".to_owned()
                } else {
                    text
                };
                request.answer(text);
            }
        }
    }
}

/// How rooms' answers to one command make one answer.
#[derive(Clone, Copy)]
enum Combine {
    /// The first room's that did it (`Kicking`, `Banned`, ...), else the
    /// first.
    Done(&'static str),
    /// Each room's lines, under the room's ID.
    Each,
    /// One answer for all (`say`).
    Once,
}

/// A command sent to rooms, waiting for their answers.
struct Pending {
    to: ReplyTo,
    combine: Combine,
    waiting: Vec<(RoomId, Receiver<String>)>,
    got: Vec<(RoomId, String)>,
    until: Instant,
}

impl Pending {
    /// Takes in what came; the combined answer once every room answered,
    /// or gave up on.
    fn poll(&mut self) -> Option<String> {
        let now = Instant::now();
        let mut still = Vec::new();
        for (room, answer) in self.waiting.drain(..) {
            match answer.try_recv() {
                Ok(text) => self.got.push((room, text)),
                Err(TryRecvError::Empty) if now < self.until => still.push((room, answer)),
                Err(_) => {}
            }
        }
        self.waiting = still;
        if !self.waiting.is_empty() {
            return None;
        }
        Some(match self.combine {
            Combine::Done(word) => self
                .got
                .iter()
                .find(|(_, text)| text.starts_with(word))
                .or(self.got.first())
                .map(|(_, text)| text.clone())
                .unwrap_or_else(|| "No room answered.\n".to_owned()),
            Combine::Once => self
                .got
                .first()
                .map(|(_, text)| text.clone())
                .unwrap_or_default(),
            Combine::Each => {
                let mut out = String::new();
                for (room, text) in &self.got {
                    for line in text.lines() {
                        out.push_str(&format!("room {room}: {line}\n"));
                    }
                }
                out
            }
        })
    }
}

/// How the multi-room server was asked to run.
pub struct Serve {
    pub mode: axcenity_net::rooms::ServerMode,
    pub rules: RoomRules,
    pub port: u16,
    /// The server certificate when secured (connect tokens, encryption).
    pub certificate: Option<axcenity_net::ServerCert>,
    pub health: Option<std::net::SocketAddr>,
    pub rcon: Option<(std::net::SocketAddr, String)>,
    pub master_url: Option<String>,
}

/// The rooms' server and its threads, on the main thread.
struct Host {
    router: Router,
    rooms: BTreeMap<RoomId, RoomThread>,
    shared: Shared,
    reports: Receiver<(RoomId, FromThread)>,
    /// Shield's bans as the server keeps them (its ban file, every room's
    /// merged): a `Network` that hosts nothing.
    keeper: Network,
    pending: Vec<Pending>,
    mode: axcenity_net::rooms::ServerMode,
}

/// Runs the multi-room server until it's stopped.
pub fn serve(
    template: WorldTemplate,
    setup: RoomSetup,
    mut keeper: Network,
    serve: Serve,
) -> Result<()> {
    let template = Arc::new(template);
    let turn_away = TurnAway::default();
    keeper.set_turn_away(turn_away.clone());
    let certificate = serve.certificate.clone();
    crate::print_log(&mut keeper, None);
    let rates = setup.rates;
    let router = Router::new(RouterSettings {
        game: setup.game.clone(),
        port: Some(serve.port),
        password: setup.password.clone(),
        certificate,
        turn_away: turn_away.clone(),
        rules: serve.rules.clone(),
    })
    .with_context(|| format!("can't host on port {} (UDP and TCP)", serve.port))?;
    let port = router.port().unwrap_or(serve.port);
    let (reports_in, reports) = mpsc::channel();
    let mut host = Host {
        router,
        rooms: BTreeMap::new(),
        shared: Shared {
            template,
            setup: Arc::new(setup),
            turn_away,
            reports: reports_in,
        },
        reports,
        keeper,
        pending: Vec::new(),
        mode: serve.mode,
    };
    let game = host.shared.setup.game.clone();
    let secured = match host.router.fingerprint() {
        Some(fingerprint) => format!(
            "secured, join link {}",
            axcenity_net::join_link(&format!("<address>:{port}"), fingerprint)
        ),
        None => "not secured (--insecure)".to_owned(),
    };
    output::server(
        Level::Info,
        &format!(
            "Hosting rooms of \"{}\" (version {}) on UDP port {port}, {secured}: {} mode, up to {} rooms of {} players, empty rooms close after {} s.",
            game.name,
            game.version,
            serve.mode.as_str(),
            serve.rules.max_rooms,
            serve.rules.players_per_room,
            serve.rules.idle_timeout.as_secs()
        ),
    );
    let console = console::Console::start().context("couldn't listen for the stop signals")?;
    output::server(Level::Info, "Type `help` for the console's commands.");
    let mut health = match serve.health {
        Some(address) => {
            let health = crate::health::Health::start(address, rates.tick)
                .with_context(|| format!("couldn't answer health checks on {address}"))?;
            output::server(
                Level::Info,
                &format!("Health check on http://{}/health", health.address()),
            );
            Some(health)
        }
        None => None,
    };
    let rcon = match &serve.rcon {
        Some((address, password)) => {
            let rcon = rcon::Rcon::start(*address, password.clone())
                .with_context(|| format!("couldn't listen for RCON on {address}"))?;
            output::server(Level::Info, &format!("RCON on {}", rcon.address()));
            Some(rcon)
        }
        None => None,
    };
    let heartbeat = match &serve.master_url {
        Some(url) => {
            let heartbeat = heartbeat::Heartbeat::start(url.clone(), host.beat(port))
                .context("couldn't start the heartbeat")?;
            output::server(
                Level::Info,
                &format!("Heartbeat to {url} every {} s", heartbeat::EVERY.as_secs()),
            );
            Some(heartbeat)
        }
        None => None,
    };
    // Rooms the mode opens at the start (a lobby, the persistent room).
    host.start_rooms();
    output::lifecycle(
        Marker::Ready,
        &format!("Serving \"{}\" on UDP port {port}", game.name),
        serde_json::Map::from_iter([
            ("port".to_owned(), json!(port)),
            ("game".to_owned(), json!(game.name)),
            ("server_mode".to_owned(), json!(serve.mode.as_str())),
        ]),
    );
    let up = Instant::now();
    let mut cpu = status::Cpu::new();
    let mut last = Instant::now();
    let mut last_beat = Instant::now();
    // The router passes packets on as they come and rooms' messages out a
    // few times a room's frame, so it adds little to the round trip.
    let slice = rate::Rates::frame(rates.tick) / 4;
    loop {
        let started = Instant::now();
        host.router.update(started.duration_since(last));
        last = started;
        for line in host.router.take_token_log() {
            output::network(&line);
        }
        host.start_rooms();
        host.router_events();
        host.take_reports();
        host.answer_pending();
        for command in console.commands() {
            host.obey(command, ReplyTo::Console, &console, up, &mut cpu);
        }
        for request in rcon.iter().flat_map(rcon::Rcon::requests) {
            match console::Command::parse(&request.line) {
                Some(command) => {
                    host.obey(command, ReplyTo::Rcon(request), &console, up, &mut cpu);
                }
                None => request.answer("Nothing to do.".to_owned()),
            }
        }
        if let Some(health) = &mut health {
            health.frame(started.elapsed(), host.players(), rates.tick);
        }
        if let Some(heartbeat) = &heartbeat
            && last_beat.elapsed() >= Duration::from_secs(1)
        {
            last_beat = Instant::now();
            heartbeat.update(host.beat(port));
        }
        if console.stopping() {
            host.shut_down();
            return Ok(());
        }
        let wait = slice.saturating_sub(started.elapsed());
        if let Err(err) = host.router.wait_for_packet(wait) {
            bail!("the game socket couldn't be made non-blocking again: {err}");
        }
    }
}

impl Host {
    /// Starts the threads of rooms the router opened.
    fn start_rooms(&mut self) {
        for new in self.router.take_new_rooms() {
            let info = new.info.clone();
            let bans = self.keeper.shield().bans().clone();
            match spawn(&self.shared, new, bans) {
                Ok(thread) => {
                    output::lifecycle(
                        Marker::RoomSpawned,
                        &format!(
                            "Room {} ({}, {}) opened",
                            info.id,
                            info.name,
                            kind_name(&info)
                        ),
                        room_fields(&info),
                    );
                    self.rooms.insert(info.id.clone(), thread);
                }
                Err(err) => {
                    output::server(
                        Level::Error,
                        &format!("couldn't start room {}: {err}", info.id),
                    );
                    self.router.close_room(&info.id);
                }
            }
        }
    }

    /// What the router did: rooms that closed lose their threads.
    fn router_events(&mut self) {
        for event in self.router.take_events() {
            match event {
                RouterEvent::Closed(room) => {
                    let Some(mut thread) = self.rooms.remove(&room) else {
                        continue;
                    };
                    if let Some(handle) = thread.thread.take()
                        && handle.join().is_err()
                    {
                        output::server(
                            Level::Error,
                            &format!("room {room} stopped with an error (see the crash report)"),
                        );
                    }
                    output::lifecycle(
                        Marker::RoomDestroyed,
                        &format!("Room {room} closed"),
                        room_fields(&thread.info),
                    );
                }
                RouterEvent::Closing(room) => {
                    output::server(Level::Info, &format!("Room {room} is closing."));
                }
                RouterEvent::Moved { from, to, .. } => {
                    output::network_in(Some(&from), &format!("A player moved to room {to}."));
                }
                RouterEvent::MoveRefused {
                    id,
                    room,
                    who,
                    reason,
                } => {
                    let who = who.unwrap_or_else(|| format!("connection {id}"));
                    output::network_in(
                        room.as_deref(),
                        &format!("{who} wasn't moved to another room: {reason}"),
                    );
                }
                RouterEvent::Refused { reason, .. } => {
                    output::network(&format!("warning: A player was turned away: {reason}"));
                }
                RouterEvent::Placed { .. } => {}
            }
        }
    }

    /// Rooms' bans, merged into the server's and handed back to every room.
    fn take_reports(&mut self) {
        let mut changed = false;
        while let Ok((_, FromThread::Bans(bans))) = self.reports.try_recv() {
            changed |= self.keeper.merge_bans(&bans);
        }
        crate::print_log(&mut self.keeper, None);
        if changed {
            self.share_bans();
        }
    }

    fn share_bans(&self) {
        let bans = self.keeper.shield().bans();
        for thread in self.rooms.values() {
            let _ = thread.commands.send(ToThread::Bans(bans.clone()));
        }
    }

    fn answer_pending(&mut self) {
        let mut still = Vec::new();
        for mut pending in self.pending.drain(..) {
            match pending.poll() {
                Some(answer) => pending.to.send(answer),
                None => still.push(pending),
            }
        }
        self.pending = still;
    }

    /// Sends `command` to `rooms`, answering once they all have.
    fn ask(&mut self, rooms: &[RoomId], command: console::Command, to: ReplyTo, combine: Combine) {
        let mut waiting = Vec::new();
        for room in rooms {
            let Some(thread) = self.rooms.get(room) else {
                continue;
            };
            let (answer, reply) = mpsc::channel();
            if thread
                .commands
                .send(ToThread::Obey(command.clone(), answer))
                .is_ok()
            {
                waiting.push((room.clone(), reply));
            }
        }
        if waiting.is_empty() {
            to.send("No room is open.\n".to_owned());
            return;
        }
        self.pending.push(Pending {
            to,
            combine,
            waiting,
            got: Vec::new(),
            until: Instant::now() + Duration::from_secs(2),
        });
    }

    /// The room with a player called (or numbered) `who`, else every room.
    fn rooms_with(&self, who: &str) -> Vec<RoomId> {
        let named: Vec<RoomId> = self
            .rooms
            .iter()
            .filter(|(_, thread)| {
                thread
                    .seen()
                    .players
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(who))
            })
            .map(|(id, _)| id.clone())
            .collect();
        if named.is_empty() {
            self.rooms.keys().cloned().collect()
        } else {
            named
        }
    }

    fn first_room(&self) -> Vec<RoomId> {
        self.rooms.keys().take(1).cloned().collect()
    }

    fn obey(
        &mut self,
        command: console::Command,
        to: ReplyTo,
        console: &console::Console,
        up: Instant,
        cpu: &mut status::Cpu,
    ) {
        use console::Command;
        use std::fmt::Write;
        let mut out = String::new();
        match &command {
            Command::Status => {
                if matches!(to, ReplyTo::Rcon(_)) {
                    let _ = writeln!(out, "{}", self.status_json(up, cpu));
                } else {
                    let _ = writeln!(
                        out,
                        "{} rooms open, {} player{} connected, up {}",
                        self.rooms.len(),
                        self.players(),
                        if self.players() == 1 { "" } else { "s" },
                        console::uptime(up.elapsed().as_secs()),
                    );
                }
            }
            Command::Players | Command::Rooms => {
                if self.rooms.is_empty() {
                    let _ = writeln!(out, "No room is open.");
                }
                for (id, thread) in &self.rooms {
                    let seen = thread.seen();
                    let _ = writeln!(
                        out,
                        "{id} ({}, {}): {}/{} player(s){}{}",
                        thread.info.name,
                        kind_name(&thread.info),
                        seen.players.len(),
                        seen.max_players,
                        if seen.players.is_empty() { "" } else { ": " },
                        seen.players.join(", ")
                    );
                }
            }
            Command::CreateRoom(template) => match self.router.create_room(template.clone()) {
                Ok(room) => {
                    self.start_rooms();
                    let _ = writeln!(out, "Opened room {room}.");
                }
                Err(err) => {
                    let _ = writeln!(out, "Can't open a room: {}", err.for_player());
                }
            },
            Command::CloseRoom(room) => {
                let found = self
                    .rooms
                    .keys()
                    .find(|id| *id == room || id.starts_with(room.as_str()))
                    .cloned();
                match found {
                    Some(id) if self.router.close_room(&id) => {
                        let _ = writeln!(out, "Closing room {id}.");
                    }
                    _ => {
                        let _ = writeln!(out, "There's no open room {room}.");
                    }
                }
            }
            Command::Kick { name, .. } => {
                let rooms = self.rooms_with(name);
                return self.ask(&rooms, command, to, Combine::Done("Kicking"));
            }
            Command::Redirect { who, .. } => {
                let rooms = self.rooms_with(who);
                return self.ask(&rooms, command, to, Combine::Done("Sending"));
            }
            Command::Ban { who, .. } => {
                // A name is banned where it's connected; a UserId or an
                // address by one room, whose ban every room then takes.
                let named = self.rooms_with(who);
                let rooms = if named.len() == 1 {
                    named
                } else {
                    self.first_room()
                };
                return self.ask(&rooms, command, to, Combine::Done("Banned"));
            }
            Command::Say(_) => {
                let rooms: Vec<RoomId> = self.rooms.keys().cloned().collect();
                return self.ask(&rooms, command, to, Combine::Once);
            }
            Command::Shield => {
                let rooms: Vec<RoomId> = self.rooms.keys().cloned().collect();
                return self.ask(&rooms, command, to, Combine::Each);
            }
            Command::Unban { ban, reason } => {
                match self.keeper.lift_ban(*ban, reason, "console") {
                    Ok(()) => {
                        let _ = writeln!(out, "Lifted ban {ban}: {reason}");
                        self.share_bans();
                    }
                    Err(why) => {
                        let _ = writeln!(out, "Can't lift ban {ban}: {why}.");
                    }
                }
                crate::print_log(&mut self.keeper, None);
            }
            Command::Bans => {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |since| since.as_millis() as u64);
                let bans: Vec<String> = self
                    .keeper
                    .shield()
                    .bans()
                    .in_force(now)
                    .map(|ban| ban.describe())
                    .collect();
                if bans.is_empty() {
                    let _ = writeln!(out, "No bans in force.");
                }
                for line in bans {
                    let _ = writeln!(out, "{line}");
                }
            }
            // Read by one room (the evidence files are every room's); its
            // bans are every room's.
            Command::History(_) | Command::Export(_) | Command::ImportBans(_) => {
                let rooms = self.first_room();
                return self.ask(&rooms, command, to, Combine::Once);
            }
            Command::Usage(usage) => {
                let _ = writeln!(out, "Usage: {usage}");
            }
            Command::Quit => console.ask_to_stop(),
            Command::Help => {
                let _ = writeln!(out, "{}", console::HELP);
            }
            Command::Unknown(text) => {
                let _ = writeln!(out, "Unknown command `{text}`. {}", console::HELP);
            }
        }
        to.send(out);
    }

    fn players(&self) -> usize {
        self.rooms
            .values()
            .map(|thread| thread.seen().players.len())
            .sum()
    }

    fn status_rooms(&self) -> Vec<status::Room> {
        self.rooms
            .iter()
            .map(|(id, thread)| {
                let seen = thread.seen();
                status::Room {
                    id: id.clone(),
                    name: thread.info.name.clone(),
                    players: seen.players.len(),
                    max_players: seen.max_players,
                }
            })
            .collect()
    }

    fn status_json(&self, up: Instant, cpu: &mut status::Cpu) -> serde_json::Value {
        let seen: Vec<Seen> = self.rooms.values().map(RoomThread::seen).collect();
        let frames = status::FrameTimes::together(seen.iter().map(|seen| &seen.frames));
        status::Status {
            server_mode: self.mode.as_str(),
            uptime_s: up.elapsed().as_secs(),
            tick_rate: self.shared.setup.rates.tick,
            frames: &frames,
            cpu_percent: cpu.percent(),
            memory_mb: status::memory_mb(),
            max_rooms: self.router.manager().rules().max_rooms,
            rooms: self.status_rooms(),
        }
        .json()
    }

    fn beat(&self, port: u16) -> heartbeat::Beat {
        let rooms = self.status_rooms();
        let game = &self.shared.setup.game;
        heartbeat::Beat {
            name: game.name.clone(),
            version: game.version.clone(),
            server_mode: self.mode.as_str().to_owned(),
            port,
            rooms_active: rooms.len(),
            room_slots_available: self.router.manager().room_slots_available(),
            players: rooms.iter().map(|room| room.players).sum(),
            max_players: rooms.iter().map(|room| room.max_players).sum(),
        }
    }

    /// Stops: every room tells its players, saves and stops, then the
    /// router closes what's left.
    fn shut_down(&mut self) {
        output::server(
            Level::Info,
            &format!(
                "Shutting down: closing {} room{} and saving.",
                self.rooms.len(),
                if self.rooms.len() == 1 { "" } else { "s" }
            ),
        );
        for thread in self.rooms.values() {
            let _ = thread.commands.send(ToThread::ShutDown);
        }
        // Their goodbyes go out through the router.
        let until = Instant::now() + Duration::from_secs(15);
        let mut last = Instant::now();
        while Instant::now() < until && !self.rooms.is_empty() {
            let now = Instant::now();
            self.router.update(now.duration_since(last));
            last = now;
            self.take_reports();
            self.router_events();
            let _ = self.router.wait_for_packet(Duration::from_millis(5));
        }
        self.router.close_all();
        for _ in 0..10 {
            let now = Instant::now();
            self.router.update(now.duration_since(last));
            last = now;
            self.take_reports();
            self.router_events();
            std::thread::sleep(Duration::from_millis(5));
        }
        self.router.shut_down();
        output::server(Level::Info, "Stopped.");
    }
}

fn kind_name(info: &RoomInfo) -> &'static str {
    match info.kind {
        axcenity_net::rooms::RoomKind::Lobby => "lobby",
        axcenity_net::rooms::RoomKind::Match => "match",
    }
}

fn room_fields(info: &RoomInfo) -> serde_json::Map<String, serde_json::Value> {
    let mut fields = serde_json::Map::from_iter([
        ("room".to_owned(), json!(info.id)),
        ("name".to_owned(), json!(info.name)),
        ("kind".to_owned(), json!(kind_name(info))),
    ]);
    if let Some(template) = &info.template {
        fields.insert("template".to_owned(), json!(template));
    }
    fields
}
