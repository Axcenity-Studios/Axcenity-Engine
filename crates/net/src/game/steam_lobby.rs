//! Steam lobbies for games hosted on Steam (player-hosted SH4): a host
//! makes a friends-only lobby that names its game, version and account,
//! so friends join from an invite, Join Game in their friends list, or
//! `+connect_lobby <id>` when Steam starts the game for them. A player
//! who enters a lobby checks it's this game and version, then joins its
//! host with `steam:<id>`.

use axcenity_core::World;
use axcenity_script::ScriptRuntime;
use axcenity_steam::{LobbyEvent, SteamId};

use super::{Network, Session};

/// Lobby data: the game's name, its version, and the host's SteamID64.
const GAME_KEY: &str = "axcenity_game";
const VERSION_KEY: &str = "axcenity_version";
const HOST_KEY: &str = "axcenity_host";

/// Where this device is with lobbies.
#[derive(Debug, Default)]
pub(crate) struct Lobbies {
    /// Hosting: Steam was asked for a lobby that hasn't come yet.
    creating: bool,
    /// Hosting: the game's lobby.
    hosting: Option<SteamId>,
    /// Joining: the lobby being entered, before joining its host.
    entering: Option<SteamId>,
    /// Joined: the lobby of the game this device joined.
    joined: Option<SteamId>,
}

impl Network {
    /// Hosting on Steam: asks for the game's lobby.
    pub(super) fn open_lobby(&mut self, max_players: usize) {
        if let Some(steam) = &self.steam {
            self.lobbies.creating = true;
            steam.create_lobby(max_players as u32);
        }
    }

    /// The hosted game's lobby, once Steam made it.
    pub fn steam_lobby(&self) -> Option<SteamId> {
        self.lobbies.hosting
    }

    /// Stopping or leaving: out of every lobby, and friends no longer see
    /// a game to join.
    pub(super) fn leave_lobbies(&mut self) {
        let Some(steam) = &self.steam else {
            return;
        };
        let lobbies = std::mem::take(&mut self.lobbies);
        for lobby in [lobbies.hosting, lobbies.entering, lobbies.joined]
            .into_iter()
            .flatten()
        {
            steam.leave_lobby(lobby);
        }
        if lobbies.hosting.is_some() || lobbies.joined.is_some() {
            steam.clear_rich_presence();
        }
    }

    /// `steam-lobby:<id>`: enters the lobby; joining its host follows in
    /// a later receive.
    pub(super) fn join_lobby(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        lobby: SteamId,
    ) -> Result<(), String> {
        if self.steam.is_none() {
            return Err(
                "This game isn't running on Steam, so it can't join a Steam lobby.".to_owned(),
            );
        }
        self.disconnect(world, scripts);
        if let Some(steam) = &self.steam {
            steam.join_lobby(lobby);
        }
        self.lobbies.entering = Some(lobby);
        self.log.push(format!("Joining Steam lobby {lobby}..."));
        Ok(())
    }

    /// `NetworkService:InviteFriends()`: Steam's invite dialog for the
    /// game's lobby.
    pub(super) fn invite_friends(&mut self) {
        let Some(steam) = &self.steam else {
            self.log.push(
                "warning: InviteFriends needs the game to run on Steam (a Steam App ID in the \
                 project, and Steam running)."
                    .to_owned(),
            );
            return;
        };
        match self.lobbies.hosting.or(self.lobbies.joined) {
            Some(lobby) => steam.invite_friends(lobby),
            None => self.log.push(
                "warning: InviteFriends needs a game on Steam: host one, or join one from a \
                 lobby, first (a hosted game's lobby is ready a moment after Host)."
                    .to_owned(),
            ),
        }
    }

    /// What Steam said of lobbies since the last frame.
    pub(super) fn follow_lobbies(&mut self, world: &mut World, scripts: &mut ScriptRuntime) {
        let Some(steam) = self.steam.clone() else {
            return;
        };
        for event in steam.take_lobby_events() {
            match event {
                LobbyEvent::Created(result) => self.lobby_created(result),
                LobbyEvent::Entered { lobby, result } => {
                    if self.lobbies.entering == Some(lobby) {
                        self.lobbies.entering = None;
                        if let Err(reason) =
                            result.and_then(|()| self.join_lobby_host(world, scripts, lobby))
                        {
                            steam.leave_lobby(lobby);
                            self.log.push(format!("warning: {reason}"));
                            scripts.fire_connection_failed(world, &reason);
                        }
                    }
                }
                LobbyEvent::JoinRequested { lobby } => {
                    if [
                        self.lobbies.hosting,
                        self.lobbies.joined,
                        self.lobbies.entering,
                    ]
                    .contains(&Some(lobby))
                    {
                        continue;
                    }
                    self.log
                        .push("Steam: joining a friend's game...".to_owned());
                    if let Err(reason) = self.join_lobby(world, scripts, lobby) {
                        self.log.push(format!("warning: {reason}"));
                        scripts.fire_connection_failed(world, &reason);
                    }
                }
            }
        }
        // A joined game that ended (and won't be rejoined) leaves its lobby.
        if let Some(lobby) = self.lobbies.joined
            && matches!(self.session, Session::Offline)
            && self.rejoining.is_none()
        {
            self.lobbies.joined = None;
            steam.leave_lobby(lobby);
            steam.clear_rich_presence();
        }
    }

    fn lobby_created(&mut self, result: Result<SteamId, String>) {
        let Some(steam) = self.steam.clone() else {
            return;
        };
        let creating = std::mem::take(&mut self.lobbies.creating);
        match result {
            Ok(lobby) if creating && matches!(self.session, Session::Hosting(_)) => {
                steam.set_lobby_data(lobby, GAME_KEY, &self.game.name);
                steam.set_lobby_data(lobby, VERSION_KEY, &self.game.version);
                steam.set_lobby_data(lobby, HOST_KEY, &steam.user().to_string());
                steam.set_rich_presence("connect", &format!("+connect_lobby {lobby}"));
                steam.set_rich_presence("status", &format!("Hosting {}", self.game.name));
                self.lobbies.hosting = Some(lobby);
                self.log.push(format!(
                    "Steam lobby ready: friends join from an invite or their friends list \
                     (steam-lobby:{lobby})."
                ));
            }
            // Hosting stopped before Steam answered.
            Ok(lobby) => steam.leave_lobby(lobby),
            Err(reason) if creating => self.log.push(format!(
                "warning: {reason}; friends can still join with steam:{}",
                steam.user()
            )),
            Err(_) => {}
        }
    }

    /// In `lobby`: checks it's this game and version, then joins its host.
    fn join_lobby_host(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        lobby: SteamId,
    ) -> Result<(), String> {
        let Some(steam) = self.steam.clone() else {
            return Err("This game isn't running on Steam.".to_owned());
        };
        let game = steam.lobby_data(lobby, GAME_KEY);
        if game.is_empty() {
            return Err("That Steam lobby isn't an Axcenity game's.".to_owned());
        }
        if game != self.game.name {
            return Err(format!(
                "That Steam lobby is for \"{game}\", not \"{}\".",
                self.game.name
            ));
        }
        let version = steam.lobby_data(lobby, VERSION_KEY);
        if version != self.game.version {
            return Err(format!(
                "Version mismatch: the host runs version {version} of \"{game}\" and you have \
                 version {}.",
                self.game.version
            ));
        }
        let host = steam
            .lobby_data(lobby, HOST_KEY)
            .parse::<u64>()
            .ok()
            .filter(|&id| id != 0)
            .map(SteamId)
            .unwrap_or_else(|| steam.lobby_owner(lobby));
        if host == steam.user() {
            return Err("That Steam lobby is this game's own.".to_owned());
        }
        self.join(world, scripts, &format!("steam:{host}"), None)?;
        self.lobbies.joined = Some(lobby);
        steam.set_rich_presence("connect", &format!("+connect_lobby {lobby}"));
        steam.set_rich_presence("status", &format!("Playing {game}"));
        Ok(())
    }
}

/// The lobby in `steam-lobby:<id>`, if `text` is one.
pub(super) fn steam_lobby(text: &str) -> Option<SteamId> {
    let id = text.trim().strip_prefix("steam-lobby:")?.trim();
    id.parse::<u64>().ok().filter(|&id| id != 0).map(SteamId)
}
