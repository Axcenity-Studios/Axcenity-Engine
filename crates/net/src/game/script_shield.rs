//! Shield Phase 8 on the host: what a game's server Scripts ask of
//! `ShieldService`, given to the host's Shield through the same calls the
//! host's own code and console use (no second implementation), and what
//! Scripts are told back: each player's standing and every action taken.

use axcenity_core::{ClassName, InstanceId, World};
use axcenity_script::{
    MOST_SCRIPT_EVIDENCE, ScriptRuntime, ShieldCategory, ShieldEvidence, ShieldRequest,
    ShieldStanding,
};
use axcenity_shield::{
    ACTION, Action, Category, EvidenceValue, MovementAllowance, Order, SCRIPT, SecurityEvent,
};

use super::Network;

/// What Scripts were last told of players' standing.
#[derive(Debug, Default)]
pub(super) struct Shared {
    /// Evidence Shield had recorded then (kept and dropped).
    events: u64,
    /// The network clock then.
    at: Option<f64>,
    /// How many times standings were shared.
    times: u64,
}

/// How often standings are shared while nothing new is recorded (a score
/// fades and a restriction runs out with time), in seconds.
const SHARE_EVERY: f64 = 1.0;

impl Network {
    /// Does what Scripts asked of `ShieldService` since the last frame,
    /// in the order asked, then shares players' standing if a Script ever
    /// asked for the service. A request Shield refuses is a warning in
    /// the log, with why.
    pub(super) fn follow_shield_requests(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
    ) {
        for request in scripts.take_shield_requests() {
            let (method, result) = match request {
                ShieldRequest::AllowMovement {
                    player,
                    speed,
                    fly,
                    through_walls,
                    seconds,
                } => {
                    let allowance = MovementAllowance {
                        speed,
                        fly,
                        through_walls,
                    };
                    (
                        "AllowMovement",
                        self.allow_movement(world, player, allowance, seconds)
                            .map_err(|why| why.to_string()),
                    )
                }
                ShieldRequest::ExpectTeleport { player, seconds } => (
                    "ExpectTeleport",
                    self.expect_teleport(world, player, seconds)
                        .map_err(|why| why.to_string()),
                ),
                ShieldRequest::AllowGain {
                    player,
                    currency,
                    amount,
                    seconds,
                } => (
                    "AllowGain",
                    self.allow_gain(world, player, &currency, amount, seconds)
                        .map_err(|why| why.to_string()),
                ),
                ShieldRequest::ValidateHit {
                    call,
                    shooter,
                    target,
                    hit,
                    max_range,
                } => {
                    let judged = self.validate_hit(world, scripts, shooter, target, hit, max_range);
                    let valid = *judged.as_ref().unwrap_or(&false);
                    scripts.finish_hit_check(world, call, valid);
                    (
                        "ValidateHit",
                        judged.map(|_| ()).map_err(|why| why.to_string()),
                    )
                }
                ShieldRequest::Warn { player, message } => (
                    "Warn",
                    self.script_order(
                        world,
                        scripts,
                        player,
                        Order::Warn {
                            message: message.clone(),
                        },
                        &message,
                    ),
                ),
                ShieldRequest::Restrict {
                    player,
                    category,
                    seconds,
                    reason,
                } => {
                    let category = match category {
                        ShieldCategory::Movement => Category::Movement,
                        ShieldCategory::Network => Category::Network,
                    };
                    (
                        "Restrict",
                        self.script_order(
                            world,
                            scripts,
                            player,
                            Order::Restrict { category, seconds },
                            &reason,
                        ),
                    )
                }
                ShieldRequest::Kick { player, reason } => (
                    "Kick",
                    self.script_order(world, scripts, player, Order::Kick, &reason),
                ),
                ShieldRequest::Ban {
                    player,
                    reason,
                    days,
                } => (
                    "Ban",
                    self.script_order(world, scripts, player, Order::Ban { days }, &reason),
                ),
            };
            if let Err(why) = result {
                self.log
                    .push(format!("warning: ShieldService:{method}: {why}"));
            }
        }
        self.after_shield();
        self.share_standing(world, scripts);
    }

    /// A Script's order about `player`, given to Shield as decided by a
    /// Script, and carried out if Shield's safeguards let it.
    fn script_order(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        player: InstanceId,
        order: Order,
        reason: &str,
    ) -> Result<(), String> {
        let Some(connection) = self.connection_of(player) else {
            let is_player = world
                .get(player)
                .is_some_and(|instance| instance.class() == ClassName::Player);
            return Err(if is_player {
                "the host's own player isn't Shield's to act on (only players on other devices are)"
                    .to_owned()
            } else {
                "that isn't a connected player".to_owned()
            });
        };
        let who = self
            .player_ref(world, connection)
            .ok_or_else(|| "that player is leaving".to_owned())?;
        let at = self.moment();
        let action = self
            .shield
            .order(at, &who, order, reason, SCRIPT)
            .map_err(|why| why.to_string())?;
        if let Some(action) = action {
            self.take_action(&who.name, action.clone(), reason, true);
            self.tell_scripts(world, scripts, player, &action, reason);
        }
        Ok(())
    }

    /// Fires `ShieldService.ActionTaken` for `action`, taken against
    /// `player` for `reason`, with what decided it as Shield recorded.
    pub(super) fn tell_scripts(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
        player: InstanceId,
        action: &Action,
        reason: &str,
    ) {
        let connection = action.connection();
        let decided_by = self
            .shield
            .evidence()
            .recent()
            .find(|event| event.rule.name == ACTION && event.player.connection == connection)
            .and_then(|event| match event.context.get("decided_by") {
                Some(EvidenceValue::Text(by)) => Some(by.clone()),
                _ => None,
            })
            .unwrap_or_default();
        scripts.fire_shield_action(world, player, action.penalty().name(), reason, &decided_by);
    }

    /// Tells Scripts each player's standing, if one ever asked for
    /// `ShieldService`: when Shield recorded something new, else once a
    /// second.
    fn share_standing(&mut self, world: &World, scripts: &mut ScriptRuntime) {
        if !scripts.uses_shield() {
            return;
        }
        let evidence = self.shield.evidence();
        let events = evidence.len() as u64 + evidence.evicted();
        let now = self.clock;
        if self
            .standing
            .at
            .is_some_and(|at| events == self.standing.events && now - at < SHARE_EVERY)
        {
            return;
        }
        let standing = self
            .players
            .iter()
            .filter(|&(_, &player)| world.get(player).is_some())
            .map(|(&connection, &player)| {
                let evidence = self
                    .shield
                    .player_evidence(connection, MOST_SCRIPT_EVIDENCE)
                    .into_iter()
                    .map(evidence_line)
                    .collect();
                (
                    player,
                    ShieldStanding {
                        score: self.shield.score(connection, now),
                        restricted_movement: self.shield.restricted(
                            connection,
                            Category::Movement,
                            now,
                        ),
                        restricted_network: self.shield.restricted(
                            connection,
                            Category::Network,
                            now,
                        ),
                        evidence,
                    },
                )
            })
            .collect();
        scripts.set_shield_standing(standing);
        self.standing.events = events;
        self.standing.at = Some(now);
        self.standing.times += 1;
    }

    /// How many times Scripts were told players' standing (Phase 8): 0 in
    /// a game whose Scripts never asked for `ShieldService`.
    pub fn standings_shared(&self) -> u64 {
        self.standing.times
    }
}

fn evidence_line(event: &SecurityEvent) -> ShieldEvidence {
    ShieldEvidence {
        rule: event.rule.name.clone(),
        category: format!("{:?}", event.category),
        severity: format!("{:?}", event.severity),
        confidence: format!("{:?}", event.confidence),
        reason: event.reason.clone(),
        outcome: format!("{:?}", event.outcome),
        time: event.at.game_seconds,
    }
}
