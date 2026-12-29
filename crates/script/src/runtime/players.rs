//! Joining, players arriving and leaving, the network requests scripts make
//! (`network.rs`, Phase 63), messages between devices (Phase 64), and the
//! per-frame players step (`players.rs`, Phase 47).

use crate::*;

impl ScriptRuntime {
    /// The player on this device joins the game, once: a Player Instance
    /// named `Player` goes into `Players`, and becomes `LocalPlayer`. It
    /// goes on the AutoAssignable Team with the fewest players, and
    /// `PlayerAdded` fires (Phase 47).
    pub(crate) fn join(&mut self, world: &mut World) {
        if self.client.local_player().is_some() || self.dedicated || self.client_only {
            return;
        }
        let player = world
            .create(ClassName::Player)
            .expect("Player is not a service");
        world.set_name(player, "Player").expect("just created");
        let _ = world.set_property(player, "UserId", Value::Number(self.user_id));
        let _ = world.set_property(player, "DisplayName", Value::String("Player".to_owned()));
        world
            .set_parent(player, Some(world.players()))
            .expect("both exist");
        self.client.set_local_player(player);
        players::assign_team(world, player);
        self.player_joining(world, player);
        self.player_events
            .push(players::PlayerEvent::Added { player });
        self.fire_changes(world);
    }

    /// A player on another device joins a hosted game (Phase 63): a Player
    /// named `name` goes into `Players`, with their `DisplayName` and
    /// `UserId` (Phase 64), on the AutoAssignable Team with the fewest
    /// players, and `PlayerAdded` fires. Their first character comes in
    /// the next [`step_players`](Self::step_players), as the local
    /// player's does; their own device moves it (Phase 66).
    pub fn add_remote_player(
        &mut self,
        world: &mut World,
        name: &str,
        display_name: &str,
        user_id: f64,
    ) -> InstanceId {
        self.add_arriving_player(world, name, display_name, user_id, None)
    }

    /// [`Self::add_remote_player`] for a player another room moved here
    /// with `arrival` (JSON text): `TravelService:GetArrivalData` has it
    /// when `PlayerAdded` fires (RP-04).
    pub fn add_arriving_player(
        &mut self,
        world: &mut World,
        name: &str,
        display_name: &str,
        user_id: f64,
        arrival: Option<String>,
    ) -> InstanceId {
        self.fire_changes(world);
        let player = world
            .create(ClassName::Player)
            .expect("Player is not a service");
        self.server.set_arrival_data(player, arrival);
        world.set_name(player, name).expect("just created");
        let _ = world.set_property(player, "UserId", Value::Number(user_id));
        let _ = world.set_property(
            player,
            "DisplayName",
            Value::String(display_name.to_owned()),
        );
        world
            .set_parent(player, Some(world.players()))
            .expect("both exist");
        players::assign_team(world, player);
        self.player_joining(world, player);
        self.player_events
            .push(players::PlayerEvent::Added { player });
        self.joined.push(player);
        self.fire_changes(world);
        player
    }

    /// Who owns each unanchored assembly now (Phase 66, see `ownership`):
    /// each owning Player with every part they simulate.
    pub fn owned_parts(&self, world: &World) -> BTreeMap<InstanceId, Vec<InstanceId>> {
        ownership::owned_parts(&self.ownership, world)
    }

    /// Lag compensation (Phase 81): a server hosting players notes where
    /// the parts that moved are at its `clock`, each frame, and how far
    /// back each player's shots are turned (their round trip plus the
    /// smoothing delay; 0 for its own player).
    pub fn record_lag(&mut self, world: &World, clock: f64, rewinds: &[(InstanceId, f64)]) {
        let mut lag = self.lag.0.borrow_mut();
        lag.record(world, clock);
        for &(player, seconds) in rewinds {
            lag.set_rewind(player, seconds);
        }
        lag.keep_players(world);
    }

    /// Lag compensation for game systems (hand combat C5): where part `id`
    /// was when `player`'s device last saw it (position, and orientation
    /// in degrees), if they're compensated and it has moved since. `None`
    /// means where it is now.
    pub fn seen_pose(&self, player: InstanceId, id: InstanceId) -> Option<(Vector3, Vector3)> {
        let lag = self.lag.0.borrow();
        let time = lag.seen_by(player)?;
        lag.pose_at(id, time)
    }

    /// A player on another device leaves: `PlayerRemoving` fires on both
    /// sides, then the Player (and its character) go. The player on this
    /// device never leaves this way.
    pub fn remove_player(&mut self, world: &mut World, player: InstanceId) {
        if self.local_player() == Some(player) || world.get(player).is_none() {
            return;
        }
        self.server.set_arrival_data(player, None);
        let user = world
            .get(player)
            .and_then(|p| p.property("UserId"))
            .and_then(Value::as_number)
            .map(|id| id.max(0.0) as u64);
        self.fire_changes(world);
        self.player_events
            .push(players::PlayerEvent::Removing { player });
        self.fire_changes(world);
        // What `PlayerRemoving` handlers kept for them is written now.
        if let Some(user) = user
            && let Err(err) = self.saves.0.borrow_mut().forget_player(user)
        {
            self.output.push(OutputLine {
                kind: OutputKind::Warning,
                text: format!("SaveService: {err}"),
                trace: Vec::new(),
                side: None,
            });
        }
    }

    /// A Player the server added arrived in this replica (Phase 64):
    /// `PlayerAdded` fires in its LocalScripts.
    pub fn add_replicated_player(&mut self, world: &mut World, player: InstanceId) {
        if !self.client_only || world.get(player).is_none() {
            return;
        }
        self.fire_changes(world);
        self.player_events
            .push(players::PlayerEvent::Added { player });
        self.fire_changes(world);
    }

    /// This device's player's `UserId`: the same each time on one install
    /// (Phase 64). Set it before scripts start.
    pub fn set_user_id(&mut self, user_id: f64) {
        self.user_id = user_id;
    }

    /// This device's player's `UserId`.
    pub fn user_id(&self) -> f64 {
        self.user_id
    }

    /// No player plays on this device: a dedicated server (Phase 63). Set
    /// it before scripts start.
    pub fn set_dedicated(&mut self) {
        self.dedicated = true;
    }

    /// True on a dedicated server, where no player plays
    /// ([`set_dedicated`](Self::set_dedicated)).
    pub fn is_dedicated(&self) -> bool {
        self.dedicated
    }

    /// True once [`become_client`](Self::become_client) made this device
    /// follow a server elsewhere.
    pub fn is_client_only(&self) -> bool {
        self.client_only
    }

    /// Updates `NetworkService.IsHost` and `NetworkService.IsConnected` on
    /// both server and client contexts.
    pub fn set_network_status(&mut self, is_host: bool, is_connected: bool) {
        self.server.set_network_status(is_host, is_connected);
        self.client.set_network_status(is_host, is_connected);
    }

    /// Sets `NetworkService.SteamRunning` on both contexts (SH4): whether
    /// the game runs on Steam, so a menu can offer Invite Friends.
    pub fn set_steam_running(&mut self, running: bool) {
        self.server.set_steam_running(running);
        self.client.set_steam_running(running);
    }

    /// Sets what `NetworkService:GetJoinInfo()` returns on both contexts,
    /// firing `JoinInfoChanged` where it changed (SH1).
    pub fn set_join_info(&mut self, world: &mut World, info: &crate::JoinInfo) {
        self.server.set_join_info(world, info);
        self.client.set_join_info(world, info);
    }

    /// This device joined a server elsewhere (Phase 64): every script
    /// stops, `world` becomes `replica` (the server's world as it sent it,
    /// see `World::empty_replica`), and `player` (the server's Player for
    /// this device) is `LocalPlayer`. From now on only LocalScripts run:
    /// start them (and the ModuleScripts first) again with
    /// [`start_script`](Self::start_script). The server gives out
    /// characters, so none spawns here.
    pub fn become_client(&mut self, world: &mut World, replica: World, player: InstanceId) {
        for started in std::mem::take(&mut self.started) {
            for side in [Side::Server, Side::Client] {
                self.context(side).stop_script(started.script);
            }
        }
        self.clones.clear();
        self.player_events.clear();
        self.players.started = true;
        self.client_only = true;
        for side in [Side::Server, Side::Client] {
            self.context(side)
                .lua
                .set_app_data(crate::system::Following);
        }
        *world = replica;
        world.record_changes();
        for side in [Side::Server, Side::Client] {
            self.context(side).forget_missing_instances(world);
        }
        self.client.set_local_player(player);
        self.fire_changes(world);
    }

    /// RemoteEvent and RemoteFunction messages for another device since
    /// the last call, oldest first: for Players who joined from elsewhere,
    /// or (on a replica) for the server. The host sends them in its
    /// network send step.
    pub fn take_remote_messages(&mut self) -> Vec<Message> {
        std::mem::take(&mut self.outgoing)
    }

    /// Messages that came from another device, which the host checked
    /// (the server sets each one's Player to whoever sent it). They arrive
    /// in the next [`step`](Self::step), as this device's own do.
    pub fn receive_remote_messages(&mut self, messages: Vec<Message>) {
        for message in messages {
            if prompt::is_prompt_request(&message.kind) {
                if message.to == Side::Server && !self.client_only {
                    self.remote_prompt_events.push(message);
                }
                continue;
            }
            if message.kind.is_for_systems() {
                // A player's ask of the server's systems, or (hand combat
                // C5) the server's systems telling this device's own
                // systems something about its player (`system::tell_player`).
                let here = match message.to {
                    Side::Server => !self.client_only,
                    Side::Client => self.client_only,
                };
                if here {
                    self.system_requested(&message);
                }
                continue;
            }
            self.transport.send(message);
        }
    }

    /// Renames the player on this device, as a server it joined named it
    /// (a second `Player` is `Player2`).
    pub fn rename_local_player(&mut self, world: &mut World, name: &str) {
        if let Some(player) = self.local_player() {
            let _ = world.set_name(player, name);
            self.fire_changes(world);
        }
    }

    /// The `NetworkService` calls scripts made since the last call, the
    /// Scripts' first, each in the order made (Phase 63). The host does
    /// them in its network step.
    pub fn take_network_requests(&mut self) -> Vec<NetworkRequest> {
        let mut requests = self.server.take_network_requests();
        requests.extend(self.client.take_network_requests());
        requests
    }

    /// The `ReplayService` calls scripts made since the last call, the
    /// Scripts' first (Phase 81). The host does them in its network send.
    pub fn take_replay_requests(&mut self) -> Vec<crate::ReplayRequest> {
        let mut requests = self.server.take_replay_requests();
        requests.extend(self.client.take_replay_requests());
        requests
    }

    /// The terrain chunks the Scripts changed (`terrain:Raise` and the
    /// other edits, SC3) since the last call. The host sends them to every
    /// player (`net::terrain_sync`); LocalScripts' edits stay on their own
    /// device.
    pub fn take_terrain_edits(&mut self) -> Vec<crate::TerrainChunk> {
        self.server.take_terrain_edits()
    }

    /// Every terrain chunk the Scripts changed since they started, for a
    /// player who joins later.
    pub fn all_terrain_edits(&self) -> Vec<crate::TerrainChunk> {
        self.server.all_terrain_edits()
    }

    /// Streaming (Phase 80), on a device following a server: `gone` is
    /// off this device now (`StreamingState` reads StreamedOut), and each
    /// of `arrived` that had gone fires `StreamedIn`.
    pub fn note_streaming(
        &mut self,
        world: &mut World,
        gone: &[InstanceId],
        arrived: &[InstanceId],
    ) {
        self.fire_changes(world);
        self.context(Side::Client)
            .note_streaming(world, gone, arrived);
        self.collect(Side::Client);
        self.fire_change_rounds(world);
    }

    /// A `RequestStreamAroundAsync`'s region is ready (or was all here):
    /// the script that asked carries on.
    pub fn finish_stream_around(&mut self, world: &mut World, request: u64) {
        self.fire_changes(world);
        for side in [Side::Server, Side::Client] {
            self.context(side).finish_stream_around(world, request);
            self.collect(side);
            self.fire_change_rounds(world);
        }
        self.fire_changes(world);
    }

    /// The host's answer to `FindLanGames`: every script waiting in it
    /// carries on with `games`, Scripts first.
    pub fn finish_lan_search(&mut self, world: &mut World, games: &[LanGame]) {
        self.fire_changes(world);
        for side in [Side::Server, Side::Client] {
            self.context(side).finish_lan_search(world, games);
            self.collect(side);
            self.fire_change_rounds(world);
        }
        self.fire_changes(world);
    }

    /// Fires `NetworkService.ConnectionFailed(reason)` on both sides:
    /// hosting or joining failed, a join was refused or a connection lost.
    /// Fires `Players.PlayerFlagged(player, reason)` in Scripts: the server
    /// caught what `player`'s device sent breaking a rule (multiplayer
    /// readiness MP3). The host decides how often.
    /// `ShieldService.PlayerFlagged(player, reason, rule)` fires too, with
    /// the rule's name (Shield Phase 8).
    pub fn fire_player_flagged(
        &mut self,
        world: &mut World,
        player: InstanceId,
        reason: &str,
        rule: &str,
    ) {
        self.fire_changes(world);
        self.context(Side::Server)
            .fire_player_flagged(world, player, reason, rule);
        self.collect(Side::Server);
        self.fire_changes(world);
    }

    /// Fires `ShieldService.ActionTaken(player, action, reason,
    /// decidedBy)` in Scripts: Shield warned, restricted, kicked or banned
    /// `player` (`action` is "warn", "restrict", "kick" or "ban"), as its
    /// ladder or a Script (`decided_by`) decided (Shield Phase 8).
    pub fn fire_shield_action(
        &mut self,
        world: &mut World,
        player: InstanceId,
        action: &str,
        reason: &str,
        decided_by: &str,
    ) {
        self.fire_changes(world);
        self.context(Side::Server)
            .fire_shield_action(world, player, action, reason, decided_by);
        self.collect(Side::Server);
        self.fire_changes(world);
    }

    /// The `ShieldService` calls Scripts made since the last call, in the
    /// order made (Shield Phase 8). The host gives them to Shield in its
    /// network step. ClientScripts can't reach the service.
    pub fn take_shield_requests(&mut self) -> Vec<crate::ShieldRequest> {
        self.server.take_shield_requests()
    }

    /// For game systems on the server: asks the host's Shield as a server
    /// Script's `ShieldService` call does (hand combat's lunges and
    /// knockbacks: `AllowMovement` for a joined player's character, which
    /// combat moves faster than it walks). The host does it in its network
    /// step, with the Scripts' calls.
    pub fn ask_shield(&mut self, request: crate::ShieldRequest) {
        self.server.ask_shield(request);
    }

    /// The `TravelService` calls Scripts made since the last call, in the
    /// order made (RP-04). The host moves or sends the players in its
    /// network step. ClientScripts can't reach the service.
    pub fn take_travel_requests(&mut self) -> Vec<crate::TravelRequest> {
        self.server.take_travel_requests()
    }

    /// `player` arrived from another room carrying `data` (JSON text), for
    /// `TravelService:GetArrivalData`; `None` forgets it.
    pub fn set_arrival_data(&mut self, player: InstanceId, data: Option<String>) {
        self.server.set_arrival_data(player, data);
    }

    /// Fires `TravelService.MoveFailed(player, reason)` in Scripts: a move
    /// they asked for can't be made, and the player stays (RP-04).
    pub fn fire_move_failed(&mut self, world: &mut World, player: InstanceId, reason: &str) {
        self.fire_changes(world);
        self.context(Side::Server)
            .fire_move_failed(world, player, reason);
        self.collect(Side::Server);
        self.fire_changes(world);
    }

    /// Whether a Script asked for `ShieldService`: until then a host
    /// needn't share standings.
    pub fn uses_shield(&self) -> bool {
        self.server.uses_shield()
    }

    /// Each player's standing with Shield, for `GetRiskScore`,
    /// `GetEvidence` and `IsRestricted`; players left out have none.
    pub fn set_shield_standing(&mut self, standing: Vec<(InstanceId, crate::ShieldStanding)>) {
        self.server.set_shield_standing(standing);
    }

    /// The host judged `ShieldService:ValidateHit` call `call`: the Script
    /// waiting in it carries on with `valid`.
    pub fn finish_hit_check(&mut self, world: &mut World, call: u64, valid: bool) {
        self.fire_changes(world);
        self.context(Side::Server)
            .finish_hit_check(world, call, valid);
        self.collect(Side::Server);
        self.fire_change_rounds(world);
        self.fire_changes(world);
    }

    /// Players the server's RemoteFunctions caught asking far more than a
    /// game client does since the last call (EA07-5): the host flags them
    /// with [`crate::BACKLOG_REASON`]'s words.
    pub fn take_remote_flags(&mut self) -> Vec<InstanceId> {
        self.context(Side::Server).take_remote_flags()
    }

    pub fn fire_connection_failed(&mut self, world: &mut World, reason: &str) {
        self.fire_changes(world);
        for side in [Side::Server, Side::Client] {
            self.context(side).fire_connection_failed(world, reason);
            self.collect(side);
            self.fire_change_rounds(world);
        }
        self.fire_changes(world);
    }

    /// Makes `character`, placed in the Workspace before Play, `player`'s,
    /// and keeps a copy of it (with no parent, so out of the game) to
    /// respawn as. Its scripts' copies start when a copy goes in.
    pub(crate) fn adopt(&mut self, world: &mut World, player: InstanceId, character: InstanceId) {
        if let Ok(template) = world.duplicate(character) {
            let originals = std::iter::once(character).chain(world.descendants_iter(character));
            let copies = std::iter::once(template).chain(world.descendants_iter(template));
            for (original, copy) in originals.zip(copies) {
                let code = self
                    .started
                    .iter()
                    .find(|started| started.script == original)
                    .map(|started| (started.path.clone(), started.source.clone()));
                if let Some((path, source)) = code {
                    self.clones.push(Started {
                        script: copy,
                        path,
                        source,
                    });
                }
            }
            self.server.set_respawn_template(template);
        }
        let _ = world.set_property(player, "Character", Value::Instance(Some(character)));
        self.player_events
            .push(players::PlayerEvent::CharacterAdded { player, character });
    }

    /// Fires the player events `LoadCharacter`, joining and respawns
    /// queued, on both sides: an old character is destroyed once its
    /// `CharacterRemoving` has fired.
    /// Fires `LevelLoaded` on both sides for each level loaded, after the
    /// changes the load made have fired.
    pub(crate) fn fire_level_events(&mut self, world: &mut World) {
        for _ in 0..MAX_CHANGE_ROUNDS {
            let loaded = std::mem::take(&mut self.levels.0.borrow_mut().loaded);
            if loaded.is_empty() {
                return;
            }
            for name in loaded {
                self.fire_change_rounds(world);
                for side in [Side::Server, Side::Client] {
                    self.context(side).fire_level_loaded(world, &name);
                    self.collect(side);
                    self.fire_change_rounds(world);
                }
                self.level_loads.push(name);
            }
        }
    }

    pub(crate) fn fire_player_events(&mut self, world: &mut World) {
        for _ in 0..MAX_CHANGE_ROUNDS {
            if self.player_events.is_empty() {
                return;
            }
            for event in std::mem::take(&mut self.player_events) {
                let (owner, name, arg) = match event {
                    players::PlayerEvent::Added { player } => {
                        (world.players(), "PlayerAdded", player)
                    }
                    players::PlayerEvent::Removing { player } => {
                        (world.players(), "PlayerRemoving", player)
                    }
                    players::PlayerEvent::CharacterRemoving { player, character } => {
                        (player, "CharacterRemoving", character)
                    }
                    players::PlayerEvent::CharacterAdded { player, character } => {
                        (player, "CharacterAdded", character)
                    }
                };
                for side in [Side::Server, Side::Client] {
                    self.context(side)
                        .fire_with_instance(world, owner, name, arg);
                    self.collect(side);
                    self.fire_change_rounds(world);
                }
                if let players::PlayerEvent::CharacterRemoving { character, .. } = event
                    && world.get(character).is_some_and(|c| c.parent().is_none())
                {
                    let _ = world.destroy(character);
                }
                if let players::PlayerEvent::Removing { player } = event {
                    self.context(Side::Server)
                        .forget_remote_player(world, player);
                    self.collect(Side::Server);
                    self.fire_change_rounds(world);
                    if let Some(Value::Instance(Some(character))) = world
                        .get(player)
                        .and_then(|instance| instance.property("Character"))
                        .cloned()
                    {
                        let _ = world.destroy(character);
                    }
                    let _ = world.destroy(player);
                }
            }
        }
    }

    /// Frame step 1, after the gameplay crate's `step_humanoids`
    /// (Phase 47). The first time, the player joins and gets a character:
    /// one already in the Workspace becomes theirs (and a copy of it, out
    /// of the game, is what they respawn as), or else, with
    /// `Players.CharacterAutoLoads` on, a copy of the StarterCharacter
    /// spawns. Then spawn ForceFields whose time is up go, and players
    /// whose `RespawnTime` has passed since their Humanoid died get a new
    /// character. `CharacterAdded` and the rest fire in Scripts and then in
    /// LocalScripts.
    pub fn step_players(&mut self, world: &mut World, seconds: f64) {
        self.fire_changes(world);
        let placed = if self.players.started {
            None
        } else {
            axcenity_character::player_character(world)
        };
        self.join(world);
        let auto_loads = |world: &World| {
            world
                .get(world.players())
                .and_then(|service| service.property("CharacterAutoLoads"))
                .and_then(Value::as_bool)
                != Some(false)
        };
        let mut due = Vec::new();
        if !self.players.started
            && let Some(player) = self.local_player()
        {
            self.players.started = true;
            match placed {
                Some(character) => self.adopt(world, player, character),
                None if auto_loads(world) => due.push(player),
                None => {}
            }
        }
        due.extend(self.players.step(world, seconds));
        due.extend(
            std::mem::take(&mut self.joined)
                .into_iter()
                .filter(|&player| world.contains(player)),
        );
        for player in due {
            if auto_loads(world) {
                self.server.load_character(world, player);
                self.collect(Side::Server);
            }
        }
        self.fire_changes(world);
    }

    /// Whether to draw the default leaderboard (`ui::leaderboard_items`):
    /// Tab shows and hides it. Its `Players.LeaderboardEnabled` is the
    /// leaderboard's own to check.
    pub fn leaderboard_shown(&self) -> bool {
        !self.players.leaderboard_hidden
    }

    /// The Player of whoever plays on this device, once they've joined.
    pub fn local_player(&self) -> Option<InstanceId> {
        self.client.local_player()
    }
}
