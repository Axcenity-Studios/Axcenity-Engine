//! Axcenity Shield: the engine's multiplayer security layer (ADR-0057,
//! `docs/research/shield.md`, `docs/architecture/shield.md`).
//!
//! A [`Shield`] belongs to a host that runs a server (`axcenity-server`, a
//! player hosting, the editor's Play). It holds the game's [`Policy`]
//! (`shield.json`), the checks registered with it ([`Rule`]s), the
//! [`Evidence`] it recorded, and what it decided to do about players
//! ([`Action`]s). The engine's network checks (`net`) take their limits
//! from its policy and report what they find with [`Shield::report`];
//! claims a registered rule decides go through [`Shield::check`].
//!
//! Nothing here reads a clock, a socket or the World: the host passes the
//! time and the facts in, so the same inputs always give the same
//! decisions and events. Writing events out happens on a thread of its
//! own ([`ThreadSink`]).

pub mod context;
pub mod enforcement;
pub mod event;
pub mod evidence;
pub mod policy;
pub mod rules;
pub mod telemetry;

pub use context::{Hosting, Identity, PlayerRef, SessionRef, Transport};
pub use enforcement::Action;
pub use event::{
    Category, Confidence, EvidenceValue, Finding, Moment, Observation, Outcome, Retention, RuleId,
    SecurityEvent, Severity,
};
pub use evidence::Evidence;
pub use policy::{
    Budget, EnforcementPolicy, EvidencePolicy, FORMAT_VERSION, NetworkPolicy, POLICY_FILE, Policy,
    PolicyError, Profile, Requirements, RuleSetting, Traffic,
};
pub use rules::{Claim, Failure, Rule, RuleInput, ShieldError, Verdict};
pub use telemetry::{EventSink, ThreadSink};

use enforcement::Enforcement;
use rules::Registry;

/// The rule a rule's own failure to run is recorded under.
pub const RULE_ERROR: &str = "shield.rule-error";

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

/// One host's security layer.
#[derive(Default)]
pub struct Shield {
    policy: Policy,
    session: SessionRef,
    rules: Registry,
    evidence: Evidence,
    enforcement: Enforcement,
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

    /// Rule names the policy has settings for that no registered rule has:
    /// probably a typo, worth a warning in the host's log.
    pub fn settings_for_unknown_rules(&self) -> Vec<String> {
        self.policy
            .rules
            .keys()
            .filter(|name| !self.rules.knows(name))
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
                        RuleId::new(RULE_ERROR, 1),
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

    /// The player on `connection` left: their counts go.
    pub fn forget_player(&mut self, connection: u32) {
        self.enforcement.forget(connection);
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
        let event = SecurityEvent {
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
        };
        if let Some(sink) = &self.sink {
            sink.send(&event);
        }
        // Information, and Shield's notes about its own rules, never count
        // against a player.
        let counts = event.severity > Severity::Info && event.category != Category::Shield;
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

#[cfg(test)]
mod tests;
