//! Shield Phase 5's replay harness: a recorded game (a `.replay` file from
//! `ReplayService`) run through the server's movement checks under a
//! policy, to see what a change to `shield.json` would have refused,
//! flagged and kicked before it goes live (`axcenity-server
//! --shield-replay`).
//!
//! Each recorded frame, every player's character is put back where the
//! recording had it a frame before, and its move to where the recording
//! has it now goes through [`CharacterCheck`] as a device's update would,
//! then the character goes where the recording has it, refused or not, so
//! one refusal doesn't run on into the next. Flags go through a Shield of
//! the policy's own, with its flag cooldowns and kick.
//!
//! What a recording doesn't hold, the check can't know: whether a player
//! held Run (taken as held, so a WalkSpeed cheat at RunSpeed passes), the
//! game's own exceptions and expected teleports (`AllowMovement`,
//! `ExpectTeleport`) and a server Script's own moves of a character (both
//! show as refused moves), and the parts a player owned besides their
//! character (not checked).

use std::collections::{BTreeMap, BTreeSet};

use axcenity_assets::Assets;
use axcenity_core::{InstanceId, Value, World};
use axcenity_shield::{
    Action, Hosting, Identity, Moment, MovementAllowance, Observation, PlayerRef, Policy,
    SessionRef, Shield, Transport,
};

use crate::motion::{Motion, PartState};
use crate::ownership::{
    CharacterCheck, Owned, Sender, character_of, character_parts, controller_of, place,
};
use crate::replay::{Playback, Replay};
use crate::shield_rules::{refusal_finding, rule_name};

/// Refusals kept with what was seen, for each player.
const EXAMPLES: usize = 5;

/// What a policy made of a replay.
#[derive(Clone, Debug, PartialEq)]
pub struct ReplayCheck {
    /// The replay's first and last moments, in its own seconds.
    pub start: f64,
    pub end: f64,
    /// The policy's profile and revision.
    pub profile: String,
    pub revision: u32,
    /// Each player seen with a character, in the order first seen.
    pub players: Vec<PlayerCheck>,
}

/// What a policy made of one player's moves.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerCheck {
    pub name: String,
    pub user_id: u64,
    /// Updates checked.
    pub moves: usize,
    /// Refused updates, by reason (`Players.PlayerFlagged`'s words).
    pub refused: BTreeMap<&'static str, usize>,
    /// When they'd have been flagged, and for what.
    pub flags: Vec<(f64, &'static str)>,
    /// When they'd have been kicked (checking them stops there).
    pub kicked_at: Option<f64>,
    /// Their risk score at the end (or the kick).
    pub score: f64,
    /// The first few refusals, with what was seen.
    pub examples: Vec<Example>,
}

impl PlayerCheck {
    /// Refused updates, for every reason.
    pub fn refused(&self) -> usize {
        self.refused.values().sum()
    }
}

/// One refused update.
#[derive(Clone, Debug, PartialEq)]
pub struct Example {
    /// In the replay's own seconds.
    pub at: f64,
    pub reason: &'static str,
    pub observed: Option<Observation>,
}

/// A player, their character, and where its parts were.
type Before = (InstanceId, InstanceId, Vec<(InstanceId, PartState)>);

/// A player being followed through the replay.
struct Followed {
    connection: u32,
    check: CharacterCheck,
    character: InstanceId,
    report: PlayerCheck,
}

/// Runs `replay` of the game whose own world is `game` (for its Terrains)
/// through the movement checks under `policy`. An error for a replay that
/// can't be played.
pub fn check_replay(
    replay: Replay,
    game: &World,
    assets: &Assets,
    policy: &Policy,
) -> Result<ReplayCheck, String> {
    let times: Vec<f64> = replay.frames.iter().map(|frame| frame.time).collect();
    let mut playback = Playback::new(replay, game)?;
    let (start, end) = playback.span();
    let mut shield = Shield::new(
        policy.clone(),
        SessionRef::new("replay", Hosting::Unknown, Transport::Loopback),
    );
    let flag_every = |reason: &'static str| policy.flag_every_seconds(rule_name(reason));
    let no_assemblies = BTreeSet::new();
    let mut followed: BTreeMap<InstanceId, Followed> = BTreeMap::new();
    let mut order: Vec<InstanceId> = Vec::new();
    for &time in times.iter().skip(1) {
        // Where each character was a frame ago.
        let world = playback.world();
        let before: Vec<Before> = playback
            .players()
            .into_iter()
            .filter_map(|player| {
                let character = character_of(world, player)?;
                let parts = states(world, &character_parts(world, player));
                Some((player, character, parts))
            })
            .collect();
        playback.seek(time);
        let characters: Vec<InstanceId> = playback
            .players()
            .into_iter()
            .filter_map(|player| character_of(playback.world(), player))
            .collect();
        let world = playback.world_mut();
        for (player, character, was) in before {
            if character_of(world, player) != Some(character) {
                // Gone, or respawned: its next character starts afresh.
                if let Some(gone) = followed.get_mut(&player) {
                    gone.check = CharacterCheck::default();
                }
                continue;
            }
            let entry = followed.entry(player).or_insert_with(|| {
                order.push(player);
                Followed {
                    connection: order.len() as u32,
                    check: CharacterCheck::default(),
                    character,
                    report: PlayerCheck {
                        name: world
                            .get(player)
                            .map(|p| p.name().to_owned())
                            .unwrap_or_default(),
                        user_id: world
                            .get(player)
                            .and_then(|p| p.property("UserId"))
                            .and_then(Value::as_number)
                            .map_or(0, |id| id.max(0.0) as u64),
                        ..PlayerCheck::default()
                    },
                }
            });
            if entry.character != character {
                entry.character = character;
                entry.check = CharacterCheck::default();
            }
            if entry.report.kicked_at.is_some() {
                continue;
            }
            let ids: Vec<InstanceId> = was.iter().map(|&(id, _)| id).collect();
            let now = states(world, &ids);
            let seat = controller_of(world, character).and_then(|c| seat_of(world, c));
            for (id, state) in &was {
                place(world, *id, state);
            }
            let owned = Owned {
                motion: Motion {
                    time,
                    parts: now
                        .iter()
                        .map(|&(id, state)| (id.to_bits(), state))
                        .collect(),
                },
                running: true,
                seat,
                pushes: Vec::new(),
            };
            let sender = Sender {
                player,
                assemblies: &no_assemblies,
                characters: &characters,
                movement: &policy.movement,
                allowance: MovementAllowance::NONE,
                teleport: false,
                flag_every: &flag_every,
                // Frame by frame: a recording has no stalls of the server's.
                frame: 0.0,
            };
            let received = entry.check.receive(world, assets, &sender, &owned, time);
            for (id, state) in &now {
                place(world, *id, state);
            }
            let report = &mut entry.report;
            report.moves += 1;
            if let Some(refusal) = &received.refused {
                *report.refused.entry(refusal.reason).or_default() += 1;
                if report.examples.len() < EXAMPLES {
                    report.examples.push(Example {
                        at: time,
                        reason: refusal.reason,
                        observed: refusal.observed.clone(),
                    });
                }
            }
            let Some(refusal) = received.flag else {
                continue;
            };
            let reason = refusal.reason;
            let finding = refusal_finding(refusal);
            if !shield.flag_due(entry.connection, &finding.rule.name, reason, time) {
                continue;
            }
            report.flags.push((time, reason));
            let who = PlayerRef {
                connection: entry.connection,
                user_id: report.user_id,
                name: report.name.clone(),
                identity: Identity::Unverified,
            };
            let at = Moment {
                game_seconds: time,
                unix_ms: 0,
            };
            if let Some(Action::Kick { .. }) = shield.report(at, &who, finding) {
                report.kicked_at = Some(time);
                report.score = shield.score(entry.connection, time);
            }
        }
    }
    let players = order
        .into_iter()
        .filter_map(|player| followed.remove(&player))
        .map(|mut followed| {
            if followed.report.kicked_at.is_none() {
                followed.report.score = shield.score(followed.connection, end);
            }
            followed.report
        })
        .collect();
    Ok(ReplayCheck {
        start,
        end,
        profile: policy.profile.to_string(),
        revision: policy.revision,
        players,
    })
}

impl ReplayCheck {
    /// The report, a line each, for a terminal.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = vec![format!(
            "Shield replay check: {:.1} seconds under the {} profile (revision {}), {} player(s)",
            self.end - self.start,
            self.profile,
            self.revision,
            self.players.len()
        )];
        for player in &self.players {
            let refused = if player.refused.is_empty() {
                "0 refused".to_owned()
            } else {
                let each: Vec<String> = player
                    .refused
                    .iter()
                    .map(|(reason, count)| format!("{reason}: {count}"))
                    .collect();
                format!("{} refused ({})", player.refused(), each.join(", "))
            };
            let kicked = player
                .kicked_at
                .map(|at| format!(", kicked at {:.2} s", at - self.start))
                .unwrap_or_default();
            lines.push(format!(
                "  {} (UserId {}): {} moves checked, {refused}, {} flag(s){kicked}, risk score {:.1}",
                player.name,
                player.user_id,
                player.moves,
                player.flags.len(),
                player.score
            ));
            for example in &player.examples {
                let seen = example
                    .observed
                    .as_ref()
                    .map(|seen| {
                        format!(
                            " ({} {:.2} {}, at most {:.2})",
                            seen.quantity, seen.observed, seen.unit, seen.expected
                        )
                    })
                    .unwrap_or_default();
                lines.push(format!(
                    "    {:.2} s: {}{seen}",
                    example.at - self.start,
                    example.reason
                ));
            }
        }
        lines
    }
}

fn states(world: &World, parts: &[InstanceId]) -> Vec<(InstanceId, PartState)> {
    parts
        .iter()
        .filter_map(|&id| Some((id, PartState::of(world, id)?)))
        .collect()
}

/// The seat `controller` sits in, as a network ID.
fn seat_of(world: &World, controller: InstanceId) -> Option<u64> {
    world
        .all_below(world.workspace(), axcenity_core::ClassName::is_seat)
        .into_iter()
        .find(|&seat| {
            world
                .get(seat)
                .and_then(|s| s.property("Occupant"))
                .and_then(Value::as_instance)
                == Some(controller)
        })
        .map(InstanceId::to_bits)
}
