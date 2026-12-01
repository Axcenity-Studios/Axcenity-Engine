//! Axcenity Shield: the engine's multiplayer security layer (ADR-0057,
//! `docs/research/shield.md`, `docs/architecture/shield.md`).
//!
//! A [`Shield`] belongs to a host that runs a server (`axcenity-server`, a
//! player hosting, the editor's Play). It holds the game's [`Policy`]
//! (`shield.json`), the checks registered with it ([`Rule`]s), the
//! [`Evidence`] it recorded, and what it decided to do about players
//! ([`Action`]s). The engine's network checks (`net`) take their limits
//! from its policy and report what they find with [`Shield::report`];
//! claims a registered rule decides go through [`Shield::check`]. A game
//! grants a player exceptions to the movement checks with
//! [`Shield::allow_movement`] and [`Shield::expect_teleport`], and lets a
//! player's balance grow past its rate with [`Shield::allow_gain`].
//!
//! Nothing here reads a clock, a socket or the World: the host passes the
//! time and the facts in, so the same inputs always give the same
//! decisions and events. Writing events out happens on a thread of its
//! own ([`ThreadSink`]).

pub mod abuse;
pub mod authority;
pub mod catalogue;
pub mod context;
pub mod enforcement;
pub mod event;
pub mod evidence;
pub mod hosting;
pub mod policy;
pub mod rules;
pub mod score;
pub mod telemetry;

pub use abuse::{
    ADDRESS_COOL_OFF, AddressGuard, CoolOff, CoolOffPolicy, JOIN_FULL, JOIN_MISMATCH,
    JOIN_NOT_A_REQUEST, JOIN_PASSWORD, JOIN_SILENT, JOIN_TOO_BIG, MOST_ADDRESSES, PROTOCOL_RULES,
    ProtocolRefusal,
};
pub use authority::{
    Arg, ArgSchema, CURRENCY_OVER_MAX, CURRENCY_TOO_FAST, CurrencyCheck, CurrencyLimits,
    EVENT_REFUSED, EVENT_TOO_FAST, EventSchema, HIT_REFUSED, HitClaim, ITEM_DUPLICATED,
    MovementAllowance,
};
pub use catalogue::{ENGINE_RULES, EngineRule, engine_rule, rule_id};
pub use context::{Hosting, Identity, PlayerRef, SessionRef, Transport};
pub use enforcement::Action;
pub use event::{
    Category, Confidence, EvidenceValue, Finding, Moment, Observation, Outcome, Retention, RuleId,
    SecurityEvent, Severity,
};
pub use evidence::Evidence;
pub use hosting::{JOIN_UNSECURED, JOIN_UNVERIFIED, JoinFacts, JoinRefusal, Link};
pub use policy::{
    Budget, DEFAULT_FLAG_EVERY_SECONDS, EnforcementPolicy, EvidencePolicy, FORMAT_VERSION,
    HitPolicy, LedgerPolicy, MovementPolicy, NetworkPolicy, POLICY_FILE, Policy, PolicyError,
    Profile, Requirements, RuleSetting, Traffic,
};
pub use rules::{Claim, Failure, Rule, RuleInput, ShieldError, Verdict};
pub use score::{SCORE_HALF_LIFE_SECONDS, weight};
pub use telemetry::{
    EVIDENCE_FOLDER, EventSink, EvidenceFile, MOST_EVIDENCE_FILE_BYTES, ThreadSink,
    remove_expired_evidence,
};

use authority::{
    Allowances, Cooldowns, History, Kept, Ledger, MOST_ALLOWANCE_SECONDS, MOST_GAIN,
    MOST_TELEPORT_WAIT,
};
use enforcement::Enforcement;
use rules::Registry;
use score::{Score, Scores};

/// The rule a rule's own failure to run is recorded under.
pub const RULE_ERROR: &str = "shield.rule-error";
/// The rule a game's movement exception is recorded under.
pub const ALLOW_MOVEMENT: &str = "shield.allow-movement";
/// The rule an expected teleport is recorded under.
pub const EXPECT_TELEPORT: &str = "shield.expect-teleport";
/// The rule a game's currency gain allowance is recorded under.
pub const ALLOW_GAIN: &str = "shield.allow-gain";
/// The rule a player's rejoin, with what carried over, is recorded under.
pub const REJOIN_CARRIED: &str = "shield.rejoin";
/// The most players who left a host keeps carry-over for.
pub const MOST_DEPARTED: usize = 4096;

const DAY_MS: u64 = 24 * 60 * 60 * 1000;

/// What Shield decided about a claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    /// Refused by `rule`, for `reason`.
    Reject {
        rule: RuleId,
        reason: String,
    },
}

/// What carried over to a player who rejoined ([`Shield::player_joined`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Carried {
    /// Flags still within the window.
    pub flags: usize,
    /// Currencies whose balance and rate carried over.
    pub balances: usize,
}

/// What a player who left takes with them, for when they rejoin.
struct Departed {
    left_at: f64,
    flags: Vec<f64>,
    balances: Vec<(String, Kept)>,
    score: Option<Score>,
}

/// One host's security layer.
#[derive(Default)]
pub struct Shield {
    policy: Policy,
    session: SessionRef,
    rules: Registry,
    evidence: Evidence,
    enforcement: Enforcement,
    /// Exceptions games granted players (Phase 2).
    allowances: Allowances,
    /// Players' event cooldowns (Phase 2b).
    cooldowns: Cooldowns,
    /// Where targets were, for hits (Phase 2b).
    history: History,
    /// Players' balances and the items held (Phase 2c).
    ledger: Ledger,
    /// Players who left, by the key they're known by (a proved UserId),
    /// for when they rejoin (Phase 4).
    departed: std::collections::BTreeMap<u64, Departed>,
    /// Each player's risk score (Phase 5).
    scores: Scores,
    /// When each player was last flagged for each reason (Phase 5).
    flagged: std::collections::BTreeMap<(u32, String), f64>,
    /// Actions from [`Shield::check`]s, until the host takes them.
    actions: Vec<Action>,
    sink: Option<ThreadSink>,
    next_event: u64,
}

impl Shield {
    pub fn new(policy: Policy, session: SessionRef) -> Shield {
        Shield {
            policy,
            session,
            ..Shield::default()
        }
    }

    pub fn policy(&self) -> &Policy {
        &self.policy
    }

    /// For a host's command-line settings (`--kick-flags`). Keep values
    /// valid ([`Policy::validate`]).
    pub fn policy_mut(&mut self) -> &mut Policy {
        &mut self.policy
    }

    /// A new policy; evidence, rules and counts stay.
    pub fn set_policy(&mut self, policy: Policy) {
        self.policy = policy;
        self.evidence.trim(self.policy.evidence.keep_events);
    }

    pub fn session(&self) -> &SessionRef {
        &self.session
    }

    /// The session from now on (the host started hosting).
    pub fn set_session(&mut self, session: SessionRef) {
        self.session = session;
    }

    /// Adds a rule. Each name registers once.
    pub fn register(&mut self, rule: Box<dyn Rule>) -> Result<(), ShieldError> {
        self.rules.register(rule)
    }

    /// Removes the rule named `name`; false when there was none.
    pub fn unregister(&mut self, name: &str) -> bool {
        self.rules.unregister(name)
    }

    /// The registered rules, in the order they run.
    pub fn rules(&self) -> Vec<RuleId> {
        self.rules.ids()
    }

    /// Rule names the policy has settings for that no registered rule
    /// and no engine rule has: probably a typo, worth a warning in the
    /// host's log. (A misspelt engine rule is refused when the policy is
    /// read.)
    pub fn settings_for_unknown_rules(&self) -> Vec<String> {
        self.policy
            .rules
            .keys()
            .filter(|name| !self.rules.knows(name) && engine_rule(name).is_none())
            .cloned()
            .collect()
    }

    /// Runs the registered rules of `claim`'s category, in order, and
    /// decides: the first rule that refuses it decides, and every refusal
    /// is recorded. A kick it leads to waits in [`Shield::take_actions`].
    pub fn check(&mut self, at: Moment, player: &PlayerRef, claim: &Claim) -> Decision {
        let mut decision = Decision::Allow;
        let mut findings = Vec::new();
        let input = rules::RuleInput {
            at,
            player,
            policy: &self.policy,
        };
        for (id, rule) in self.rules.for_category(claim.category) {
            if !input.policy.rule_enabled(&id.name) {
                continue;
            }
            match rule.check(&input, claim) {
                Ok(Verdict::Pass) => {}
                Ok(Verdict::Fail(failure)) => {
                    if decision == Decision::Allow {
                        decision = Decision::Reject {
                            rule: id.clone(),
                            reason: failure.reason.clone(),
                        };
                    }
                    let mut finding = Finding::new(
                        id.clone(),
                        claim.category,
                        failure.severity,
                        failure.confidence,
                        &failure.reason,
                    );
                    finding.observed = failure.observed;
                    finding.context = claim.facts.clone();
                    findings.push((finding, Outcome::Rejected));
                }
                Err(why) => {
                    let mut finding = Finding::new(
                        crate::catalogue::rule_id(RULE_ERROR),
                        Category::Shield,
                        Severity::Info,
                        Confidence::Certain,
                        &format!(
                            "rule {id} couldn't check a \"{}\" claim: {why}",
                            claim.action
                        ),
                    );
                    finding.context = claim.facts.clone();
                    findings.push((finding, Outcome::Allowed));
                }
            }
        }
        for (finding, outcome) in findings {
            if let Some(action) = self.record(at, player, finding, outcome) {
                self.actions.push(action);
            }
        }
        decision
    }

    /// Records what a check made elsewhere found (the host already acted
    /// on the claim), and returns what to do about the player, if anything.
    pub fn report(&mut self, at: Moment, player: &PlayerRef, finding: Finding) -> Option<Action> {
        self.record(at, player, finding, Outcome::Reported)
    }

    /// Kicks and other actions [`Shield::check`] decided on, oldest first.
    pub fn take_actions(&mut self) -> Vec<Action> {
        std::mem::take(&mut self.actions)
    }

    /// The player on `connection` left: their counts and exceptions go.
    pub fn forget_player(&mut self, connection: u32) {
        self.enforcement.forget(connection);
        self.scores.take(connection);
        self.flagged.retain(|(who, _), _| *who != connection);
        self.allowances.forget(connection);
        self.cooldowns.forget(connection);
        self.ledger.forget(connection);
    }

    /// The player on `connection` left at `at`. With `carry` (a key that
    /// proves it's them, such as a proved UserId), their flags and
    /// balances are kept for when they rejoin, so leaving doesn't start
    /// their count again (Phase 4). Their exceptions go either way.
    pub fn player_left(&mut self, at: Moment, connection: u32, carry: Option<u64>) {
        let flags = self.enforcement.take(connection);
        let balances = self.ledger.take(connection);
        let score = self.scores.take(connection);
        self.forget_player(connection);
        let Some(key) = carry else {
            return;
        };
        if !self.departed.contains_key(&key)
            && self.departed.len() >= MOST_DEPARTED
            && let Some(oldest) = self
                .departed
                .iter()
                .min_by(|a, b| a.1.left_at.total_cmp(&b.1.left_at))
                .map(|(&key, _)| key)
        {
            self.departed.remove(&oldest);
        }
        self.departed.insert(
            key,
            Departed {
                left_at: at.game_seconds,
                flags,
                balances,
                score,
            },
        );
    }

    /// `player` joined at `at`. With the `carry` key they left with
    /// before ([`Shield::player_left`]), what they left with is theirs
    /// again: flags still within the window count, and their balances
    /// carry on from where they were. A rejoin that carried anything is
    /// kept as evidence, Info.
    pub fn player_joined(&mut self, at: Moment, player: &PlayerRef, carry: Option<u64>) -> Carried {
        let Some(departed) = carry.and_then(|key| self.departed.remove(&key)) else {
            return Carried::default();
        };
        let carried = Carried {
            flags: self.enforcement.restore(
                &self.policy.enforcement,
                player.connection,
                departed.flags,
                at.game_seconds,
            ),
            balances: departed.balances.len(),
        };
        self.ledger.restore(player.connection, departed.balances);
        if let Some(score) = departed.score {
            self.scores.restore(player.connection, score);
        }
        if carried != Carried::default() {
            let note = Finding::new(
                crate::catalogue::rule_id(REJOIN_CARRIED),
                Category::Shield,
                Severity::Info,
                Confidence::Certain,
                &format!(
                    "rejoined: {} flags and {} balances carried over",
                    carried.flags, carried.balances
                ),
            )
            .with(
                "away_seconds",
                EvidenceValue::Number(at.game_seconds - departed.left_at),
            );
            self.record(at, player, note, Outcome::Allowed);
        }
        carried
    }

    /// Whether the player on `connection` may be flagged for `reason`
    /// (found by rule `rule`) at `now`: not within the rule's
    /// `flag_every_seconds` (1 unless the policy says) of the last flag
    /// for that reason. True notes the flag. Every host flag goes through
    /// it, so a device that keeps doing one thing is flagged at that
    /// pace, not once a message (Phase 5).
    pub fn flag_due(&mut self, connection: u32, rule: &str, reason: &str, now: f64) -> bool {
        let every = self.policy.flag_every_seconds(rule);
        let key = (connection, reason.to_owned());
        if self
            .flagged
            .get(&key)
            .is_some_and(|&last| now - last < every)
        {
            return false;
        }
        self.flagged.insert(key, now);
        true
    }

    /// The risk score of the player on `connection` at `now` (game
    /// seconds): their flags, weighed by severity and confidence, halving
    /// every [`SCORE_HALF_LIFE_SECONDS`]. 0 for a player never flagged.
    pub fn score(&self, connection: u32, now: f64) -> f64 {
        self.scores.at(connection, now)
    }

    /// Every player with a score, by connection.
    pub fn scores(&self, now: f64) -> Vec<(u32, f64)> {
        self.scores.all(now)
    }

    /// Players who left that carry-over is kept for.
    pub fn departed(&self) -> usize {
        self.departed.len()
    }

    /// Keeps a join request the host refused as evidence, with the
    /// address it came from (Phase 4). Info: they never got in.
    pub fn record_protocol_refusal(
        &mut self,
        at: Moment,
        address: Option<std::net::IpAddr>,
        refusal: &ProtocolRefusal,
    ) {
        let mut note = Finding::new(
            crate::catalogue::rule_id(refusal.rule),
            refusal.category,
            Severity::Info,
            Confidence::Certain,
            &refusal.for_host,
        );
        if let Some(address) = address {
            note = note.with("address", EvidenceValue::Text(address.to_string()));
        }
        let nobody = PlayerRef {
            connection: 0,
            user_id: 0,
            name: String::new(),
            identity: Identity::Unverified,
        };
        self.record(at, &nobody, note, Outcome::Rejected);
    }

    /// Notes where `target` (the host's key for it) is at `game_seconds`,
    /// for judging hits on it; the host does it every frame.
    pub fn record_position(&mut self, target: u64, game_seconds: f64, at: [f64; 3]) {
        self.history
            .record(target, game_seconds, at, &self.policy.hits);
    }

    /// Where `target` was at `game_seconds`, if that's still kept.
    pub fn position_at(&self, target: u64, game_seconds: f64) -> Option<[f64; 3]> {
        self.history.at(target, game_seconds)
    }

    /// `target` is gone (its character was removed).
    pub fn forget_target(&mut self, target: u64) {
        self.history.forget(target);
    }

    /// Keeps the history of only the targets `keep` says are still there.
    pub fn retain_targets(&mut self, keep: &dyn Fn(u64) -> bool) {
        self.history.retain(keep);
    }

    /// Judges a hit a device claims at `game_seconds`, against where the
    /// target was as its device showed it. `None` accepts it; a finding
    /// refuses it, for the host to report. Records nothing itself.
    pub fn check_hit(&self, game_seconds: f64, claim: &HitClaim) -> Option<Finding> {
        self.history.check(&self.policy.hits, game_seconds, claim)
    }

    /// Checks a NetworkEvent fire or NetworkFunction call from the player
    /// on `connection` against the game's schema for `path` (the remote's
    /// full name) and its cooldown, at `game_seconds`. `None` accepts it
    /// (an event with no schema always is); a finding refuses it, for the
    /// host to drop the message and report. Records nothing itself.
    pub fn check_event(
        &mut self,
        connection: u32,
        path: &str,
        args: &[Arg],
        game_seconds: f64,
    ) -> Option<Finding> {
        let schema = self.policy.events.get(path)?;
        let (rule, category, severity, confidence, reason, detail) =
            if let Some(why) = schema.problem(args) {
                (
                    "net.event.schema",
                    Category::Protocol,
                    Severity::Medium,
                    Confidence::High,
                    EVENT_REFUSED,
                    why,
                )
            } else {
                let cooldown = schema.cooldown_seconds?;
                if self
                    .cooldowns
                    .spend(connection, path, cooldown, game_seconds)
                {
                    return None;
                }
                (
                    "net.event.cooldown",
                    Category::Network,
                    Severity::Low,
                    Confidence::Medium,
                    EVENT_TOO_FAST,
                    format!("its cooldown is {cooldown} seconds"),
                )
            };
        Some(
            Finding::new(
                crate::catalogue::rule_id(rule),
                category,
                severity,
                confidence,
                reason,
            )
            .with("event", EvidenceValue::Text(path.to_owned()))
            .with("detail", EvidenceValue::Text(detail)),
        )
    }

    /// Lets `player`'s character do what `allowance` says, beyond its
    /// controller's limits, for `seconds` from `at` (a jetpack, a dash).
    /// Recorded as evidence, so a move it let through can be explained;
    /// it never counts against the player.
    pub fn allow_movement(
        &mut self,
        at: Moment,
        player: &PlayerRef,
        allowance: MovementAllowance,
        seconds: f64,
    ) -> Result<(), ShieldError> {
        check_seconds(seconds, MOST_ALLOWANCE_SECONDS)?;
        if let Some(problem) = allowance.problem() {
            return Err(ShieldError::InvalidAllowance(problem));
        }
        self.allowances.expire(at.game_seconds);
        self.allowances
            .grant(player.connection, allowance, at.game_seconds + seconds);
        let mut note = Finding::new(
            crate::catalogue::rule_id(ALLOW_MOVEMENT),
            Category::Movement,
            Severity::Info,
            Confidence::Certain,
            "the game allowed this player's character more movement",
        )
        .with("seconds", EvidenceValue::Number(seconds))
        .with("fly", EvidenceValue::Bool(allowance.fly))
        .with(
            "through_walls",
            EvidenceValue::Bool(allowance.through_walls),
        );
        if let Some(speed) = allowance.speed {
            note = note.with("speed", EvidenceValue::Number(speed));
        }
        self.record(at, player, note, Outcome::Allowed);
        Ok(())
    }

    /// Lets `player`'s character go further than a teleport in one update,
    /// once, within `seconds` from `at` (a game's own teleporter on their
    /// device). Recorded as evidence.
    pub fn expect_teleport(
        &mut self,
        at: Moment,
        player: &PlayerRef,
        seconds: f64,
    ) -> Result<(), ShieldError> {
        check_seconds(seconds, MOST_TELEPORT_WAIT)?;
        self.allowances
            .expect_teleport(player.connection, at.game_seconds + seconds);
        let note = Finding::new(
            crate::catalogue::rule_id(EXPECT_TELEPORT),
            Category::Movement,
            Severity::Info,
            Confidence::Certain,
            "the game expects this player's character to teleport",
        )
        .with("seconds", EvidenceValue::Number(seconds));
        self.record(at, player, note, Outcome::Allowed);
        Ok(())
    }

    /// What the player on `connection` may do beyond their controller's
    /// limits at `game_seconds`.
    pub fn movement_allowance(&self, connection: u32, game_seconds: f64) -> MovementAllowance {
        self.allowances.at(connection, game_seconds)
    }

    /// Whether the player on `connection` may teleport once now.
    pub fn teleport_expected(&self, connection: u32, game_seconds: f64) -> bool {
        self.allowances.teleport_expected(connection, game_seconds)
    }

    /// The player on `connection` teleported: their expected teleport is
    /// used. False when none was expected.
    pub fn take_teleport(&mut self, connection: u32, game_seconds: f64) -> bool {
        self.allowances.take_teleport(connection, game_seconds)
    }

    /// Checks `value`, the player on `connection`'s balance in `currency`
    /// at `game_seconds`, against the policy's `ledger`: the balance to
    /// keep, and why the one seen was refused, if it was. A currency the
    /// policy doesn't name is kept as it is. Records nothing itself.
    pub fn check_currency(
        &mut self,
        connection: u32,
        currency: &str,
        value: f64,
        game_seconds: f64,
    ) -> CurrencyCheck {
        self.ledger.check_currency(
            &self.policy.ledger,
            connection,
            currency,
            value,
            game_seconds,
        )
    }

    /// Lets `player`'s balance in `currency` grow by `amount` beyond the
    /// rate within `seconds` from `at` (a purchase, a reward the game
    /// gives at once). Recorded as evidence.
    pub fn allow_gain(
        &mut self,
        at: Moment,
        player: &PlayerRef,
        currency: &str,
        amount: f64,
        seconds: f64,
    ) -> Result<(), ShieldError> {
        check_seconds(seconds, MOST_ALLOWANCE_SECONDS)?;
        if !self.policy.ledger.currencies.contains_key(currency) {
            return Err(ShieldError::InvalidAllowance(format!(
                "\"{currency}\" isn't a currency in shield.json's ledger"
            )));
        }
        if !(amount.is_finite() && amount > 0.0 && amount <= MOST_GAIN) {
            return Err(ShieldError::InvalidAllowance(format!(
                "a gain is more than 0 and at most {MOST_GAIN}, not {amount}"
            )));
        }
        self.ledger.allow_gain(
            &self.policy.ledger,
            player.connection,
            currency,
            amount,
            at.game_seconds,
            at.game_seconds + seconds,
        );
        let note = Finding::new(
            crate::catalogue::rule_id(ALLOW_GAIN),
            Category::Economy,
            Severity::Info,
            Confidence::Certain,
            "the game allowed this player a gain beyond the rate",
        )
        .with("currency", EvidenceValue::Text(currency.to_owned()))
        .with("amount", EvidenceValue::Number(amount))
        .with("seconds", EvidenceValue::Number(seconds));
        self.record(at, player, note, Outcome::Allowed);
        Ok(())
    }

    /// The copies among the items players hold now, each given as its
    /// instance (the host's key) and its id: their places in `carried`,
    /// and why. The item held at the last check stays the item. Records
    /// nothing itself.
    pub fn check_items(&mut self, carried: &[(u64, &str)]) -> Vec<(usize, Finding)> {
        self.ledger.check_items(carried)
    }

    /// Keeps a join the policy's requirements refused as evidence (Phase
    /// 3). Info: they never got in, so it counts towards nothing.
    pub fn record_join_refusal(&mut self, at: Moment, player: &PlayerRef, refusal: &JoinRefusal) {
        let note = Finding::new(
            crate::catalogue::rule_id(refusal.rule),
            refusal.category,
            Severity::Info,
            Confidence::Certain,
            &refusal.for_host,
        );
        self.record(at, player, note, Outcome::Rejected);
    }

    pub fn evidence(&self) -> &Evidence {
        &self.evidence
    }

    /// Writes every event from now on to `sink` too.
    pub fn set_sink(&mut self, sink: ThreadSink) {
        self.sink = Some(sink);
    }

    /// Events the sink fell behind on.
    pub fn sink_dropped(&self) -> u64 {
        self.sink.as_ref().map_or(0, ThreadSink::dropped)
    }

    fn record(
        &mut self,
        at: Moment,
        player: &PlayerRef,
        finding: Finding,
        outcome: Outcome,
    ) -> Option<Action> {
        self.next_event += 1;
        let days = u64::from(self.policy.evidence.retention_days);
        let mut event = SecurityEvent {
            id: self.next_event,
            session: self.session.id.clone(),
            player: player.clone(),
            category: finding.category,
            rule: finding.rule,
            at,
            severity: finding.severity,
            confidence: finding.confidence,
            reason: finding.reason,
            observed: finding.observed,
            context: finding.context,
            outcome,
            policy_revision: self.policy.revision,
            retention: Retention {
                keep_until_unix_ms: Some(at.unix_ms.saturating_add(days * DAY_MS)),
            },
            score: None,
        };
        // Information, and Shield's notes about its own rules, never count
        // against a player.
        let counts = event.severity > Severity::Info && event.category != Category::Shield;
        if counts {
            event.score = Some(self.scores.add(
                player.connection,
                weight(event.severity, event.confidence),
                at.game_seconds,
            ));
        }
        if let Some(sink) = &self.sink {
            sink.send(&event);
        }
        let action = counts.then(|| {
            self.enforcement.flag(
                &self.policy.enforcement,
                player.connection,
                at.game_seconds,
                &event.reason,
            )
        });
        self.evidence.push(event, self.policy.evidence.keep_events);
        action.flatten()
    }
}

fn check_seconds(seconds: f64, most: f64) -> Result<(), ShieldError> {
    if seconds.is_finite() && seconds > 0.0 && seconds <= most {
        Ok(())
    } else {
        Err(ShieldError::InvalidAllowance(format!(
            "an exception lasts more than 0 and at most {most} seconds, not {seconds}"
        )))
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod abuse_tests;

#[cfg(test)]
mod authority_tests;

#[cfg(test)]
mod event_tests;

#[cfg(test)]
mod hit_tests;

#[cfg(test)]
mod ledger_tests;

#[cfg(test)]
mod hosting_tests;

#[cfg(test)]
mod detection_tests;
