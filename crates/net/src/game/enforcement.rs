//! Shield Phase 6 on the host: carrying out what Shield decided (a
//! warning in the player's chat, a restriction, a kick, a ban), bans and
//! restrictions a host makes by hand (the server's console), and keeping
//! the bans: shared with the token port and saved to the host's ban file
//! when they change.

use std::path::Path;

use axcenity_core::{InstanceId, World};
use axcenity_script::ScriptRuntime;
use axcenity_shield::{Action, Ban, BanList, BanTarget, Category, Identity, ImportReport};

use super::{Network, Session};
use crate::handshake::Message;
use crate::wire::{WireKind, WireMessage};

impl Network {
    /// Carries out `action`, which Shield decided on for the player called
    /// `name` after a flag for `reason`, or a Script ordered for `reason`
    /// (`by_script`, Phase 8: its own words, which the player is told).
    pub(super) fn take_action(
        &mut self,
        name: &str,
        action: Action,
        reason: &str,
        by_script: bool,
    ) {
        let Session::Hosting(host) = &mut self.session else {
            return;
        };
        match action {
            Action::Warn {
                connection,
                message,
            } => {
                self.log.push(format!("Shield warned {name}: {message}"));
                host.send_to(
                    connection,
                    &Message::ChatLine {
                        player: 0,
                        text: message,
                    },
                );
            }
            Action::Restrict {
                category, seconds, ..
            } => {
                let why = if by_script {
                    format!("a Script's order: {reason}")
                } else {
                    format!("their device {reason}")
                };
                self.log.push(format!(
                    "Shield restricted {name}'s {} for {seconds} s: {why}",
                    format!("{category:?}").to_lowercase()
                ));
            }
            Action::Kick {
                connection, count, ..
            } => {
                if by_script {
                    self.log
                        .push(format!("Shield kicked {name}: a Script's order: {reason}"));
                    host.kick(connection, reason);
                } else {
                    self.log.push(format!(
                        "Kicked {name}: flagged {count} times in a minute ({reason})"
                    ));
                    host.kick(connection, &format!("Your device {reason}."));
                }
            }
            Action::Ban {
                connection, ban, ..
            } => {
                let told = self
                    .shield
                    .bans()
                    .get(ban)
                    .map_or_else(|| format!("Your device {reason}."), |ban| ban.to_player());
                let why = if by_script {
                    format!("a Script's order: {reason}")
                } else {
                    format!("their device {reason}")
                };
                self.log
                    .push(format!("Shield banned {name} (ban {ban}): {why}"));
                host.kick(connection, &told);
            }
        }
    }

    /// A message from the player on `from` while their network is
    /// restricted: dropped, and a call answered so it doesn't wait.
    pub(super) fn refuse_restricted(&mut self, from: u32, message: &WireMessage) {
        if let WireKind::Invoke { call } = message.kind
            && let Session::Hosting(host) = &mut self.session
        {
            let answer = WireMessage {
                remote: message.remote,
                player: message.player,
                kind: WireKind::Reply {
                    call,
                    error: Some(
                        "the server isn't taking calls from your device for now".to_owned(),
                    ),
                },
                args: Vec::new(),
            };
            host.send_to(from, &Message::Remote { message: answer });
        }
    }

    /// After Shield had its say this frame: its notes go to the log, and
    /// bans that changed are shared with the token port and saved.
    pub(super) fn after_shield(&mut self) {
        for note in self.shield.take_notes() {
            self.log.push(note);
        }
        let revision = self.shield.ban_revision();
        if revision == self.bans_seen {
            return;
        }
        self.bans_seen = revision;
        self.turn_away.set_bans(self.shield.bans());
        if let Some(path) = &self.ban_file
            && let Err(error) = self.shield.bans().save(path)
        {
            self.log.push(format!(
                "warning: Shield can't save its bans to {}: {error}; they hold until the host stops",
                path.display()
            ));
        }
    }

    /// Hosting: keeps Shield's bans in the file at `path` (Phase 6), read
    /// now and written at each change; `None` keeps them in memory only.
    /// How many are in force, or why the file doesn't read (a host should
    /// stop then: an empty list would let every banned player back in).
    pub fn set_ban_file(&mut self, path: Option<&Path>) -> Result<usize, String> {
        let Some(path) = path else {
            self.ban_file = None;
            return Ok(0);
        };
        let bans = BanList::load(path).map_err(|error| error.to_string())?;
        let now = self.moment().unix_ms;
        let in_force = bans.in_force(now).count();
        self.shield.set_bans(bans);
        self.ban_file = Some(path.to_owned());
        // Shared, not written back: it's what the file says.
        self.bans_seen = self.shield.ban_revision();
        self.turn_away.set_bans(self.shield.bans());
        Ok(in_force)
    }

    /// Hosting: keeps what checking the game's own developer signature
    /// found as evidence (Shield Phase 7): `detail` in words, and whether
    /// it holds (signed or unsigned, not broken).
    pub fn record_content_signature(&mut self, detail: &str, sound: bool) {
        let at = self.moment();
        self.shield.record_content_signature(at, detail, sound);
    }

    /// Keeps the HTTP requests server Scripts made or were refused since
    /// the last frame (RP-05) as Shield evidence, and logs each.
    pub(super) fn record_script_http(&mut self, scripts: &mut ScriptRuntime) {
        for request in scripts.take_http_log() {
            let detail = format!(
                "{} {}: {} ({} bytes, {} ms)",
                request.method, request.url, request.outcome, request.bytes, request.millis
            );
            if request.sent {
                log::info!("HTTP {detail}");
            } else {
                log::warn!("HTTP {detail}");
            }
            let at = self.moment();
            self.shield.record_script_http(at, &detail, request.sent);
        }
    }

    /// Hosting: who `text` names, to ban: a connected player by name (by
    /// the UserId their key or Steam proved), a UserId, or an address
    /// range (`192.0.2.7`, `192.0.2.0/24`).
    pub fn ban_target(&self, world: &World, text: &str) -> Result<BanTarget, String> {
        let text = text.trim();
        let Session::Hosting(host) = &self.session else {
            return Err("only a host bans players".to_owned());
        };
        let named = self
            .players
            .iter()
            .find(|&(_, &player)| world.get(player).is_some_and(|p| p.name() == text));
        if let Some((&peer, _)) = named {
            let who = self
                .player_ref(world, peer)
                .ok_or_else(|| format!("{text} is leaving"))?;
            if who.identity == Identity::Unverified || who.user_id == 0 {
                let address = host
                    .address_of_player(peer)
                    .map_or_else(|| "their address".to_owned(), |address| address.to_string());
                return Err(format!(
                    "nothing proved {text}'s UserId (they joined without a key or Steam), so it \
                     can't be banned: ban {address} instead"
                ));
            }
            return Ok(BanTarget::Player {
                user_id: who.user_id,
                name: who.name,
                identity: who.identity,
            });
        }
        if let Ok(user_id) = text.parse::<u64>() {
            // Not connected: taken as the UserId a key holds on this
            // server (its keys are kept with its data).
            return Ok(BanTarget::Player {
                user_id,
                name: format!("UserId {user_id}"),
                identity: Identity::Key,
            });
        }
        if let Ok(range) = text.parse() {
            return Ok(BanTarget::Addresses { range });
        }
        Err(format!(
            "nobody called `{text}` is connected, and it isn't a UserId or an address"
        ))
    }

    /// Hosting: bans `target` for `days` (or for good) for `reason`, as
    /// `by` decided: its number. Whoever it covers who's connected is
    /// taken out, told why.
    pub fn ban(
        &mut self,
        target: BanTarget,
        days: Option<f64>,
        reason: &str,
        by: &str,
    ) -> Result<u64, String> {
        let at = self.moment();
        let id = self
            .shield
            .ban(at, target.clone(), reason, by, days)
            .map_err(|error| error.to_string())?;
        let ban = self.shield.bans().get(id).expect("just made").clone();
        self.log.push(format!(
            "Shield banned {target} by {by}: {}",
            ban.describe()
        ));
        self.take_out(&target, &ban.to_player());
        self.after_shield();
        Ok(id)
    }

    /// Takes out the connected players `target` covers, telling them
    /// `message`.
    fn take_out(&mut self, target: &BanTarget, message: &str) {
        if let Session::Hosting(host) = &mut self.session {
            let covered: Vec<u32> = host
                .players()
                .into_iter()
                .filter(|peer| match target {
                    BanTarget::Player { user_id, .. } => peer.user_id == *user_id,
                    BanTarget::Addresses { range } => host
                        .address_of_player(peer.id)
                        .is_some_and(|address| range.contains(address)),
                })
                .map(|peer| peer.id)
                .collect();
            for peer in covered {
                host.kick(peer, message);
            }
        }
    }

    /// Hosting: takes in the bans another server's export or a Shield
    /// rule bundle holds (`source`, in words; Phase 10). Only players a
    /// Steam account proved, in force there and not imported before, are
    /// taken; whoever they cover who's connected is taken out.
    pub fn import_bans(&mut self, source: &str, bans: &[Ban]) -> ImportReport {
        let at = self.moment();
        let report = self.shield.import_bans(at, source, bans);
        for id in &report.added {
            let Some(ban) = self.shield.bans().get(*id).cloned() else {
                continue;
            };
            self.take_out(&ban.target, &ban.to_player());
        }
        if !report.added.is_empty() || !report.skipped.is_empty() {
            self.log.push(format!(
                "Shield imported {} ban(s) from {}; {} left out",
                report.added.len(),
                source.trim(),
                report.skipped.len()
            ));
        }
        self.after_shield();
        report
    }

    /// Takes in the bans and lifts in `other` (a room's copy of this list,
    /// on a multi-room server) that this one lacks, then shares and saves
    /// them as any change (`BanList::merge_from`). Whether anything changed.
    pub fn merge_bans(&mut self, other: &BanList) -> bool {
        let mut bans = self.shield.bans().clone();
        if !bans.merge_from(other) {
            return false;
        }
        self.shield.set_bans(bans);
        self.after_shield();
        true
    }

    /// A room of a multi-room server takes the server's bans (`server`,
    /// every room's merged): its own new ones are kept, and connected
    /// players a ban from another room covers are taken out.
    pub fn take_in_bans(&mut self, server: &BanList) {
        let now = self.moment().unix_ms;
        let before: Vec<BanTarget> = self
            .shield
            .bans()
            .in_force(now)
            .map(|ban| ban.target.clone())
            .collect();
        let mut bans = server.clone();
        bans.merge_from(self.shield.bans());
        if &bans == self.shield.bans() {
            return;
        }
        let new: Vec<Ban> = bans
            .in_force(now)
            .filter(|ban| !before.contains(&ban.target))
            .cloned()
            .collect();
        self.shield.set_bans(bans);
        for ban in new {
            self.take_out(&ban.target, &ban.to_player());
        }
        self.after_shield();
    }

    /// Hosting: lifts ban `id` for `reason`, as `by` decided. The ban is
    /// kept, with its lifting.
    pub fn lift_ban(&mut self, id: u64, reason: &str, by: &str) -> Result<(), String> {
        let at = self.moment();
        self.shield
            .lift_ban(at, id, reason, by)
            .map_err(|error| error.to_string())?;
        self.log
            .push(format!("Shield lifted ban {id} ({by}): {}", reason.trim()));
        self.after_shield();
        Ok(())
    }

    /// Hosting: restricts `player` (their Player) in `category` (movement
    /// or network) for `seconds`, as `by` decided.
    pub fn restrict_player(
        &mut self,
        world: &World,
        player: InstanceId,
        category: Category,
        seconds: f64,
        by: &str,
    ) -> Result<(), String> {
        let peer = self
            .players
            .iter()
            .find(|&(_, &p)| p == player)
            .map(|(&peer, _)| peer)
            .ok_or_else(|| "that isn't a connected player".to_owned())?;
        let who = self
            .player_ref(world, peer)
            .ok_or_else(|| "that player is leaving".to_owned())?;
        let at = self.moment();
        self.shield
            .restrict(at, &who, category, seconds, by)
            .map_err(|error| error.to_string())?;
        self.log.push(format!(
            "Shield restricted {}'s {} for {seconds} s ({by})",
            who.name,
            format!("{category:?}").to_lowercase()
        ));
        Ok(())
    }
}
