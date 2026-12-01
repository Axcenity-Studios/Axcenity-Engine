//! What Shield records: security events, the findings checks make, and the
//! values they carry as evidence.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::context::PlayerRef;

/// When something happened: the host's game clock (what checks compare)
/// and the wall clock (what people read), both given by the host so a
/// check never reads a clock itself and a replay gives the same events.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Moment {
    /// Seconds on the host's game clock.
    pub game_seconds: f64,
    /// Milliseconds since 1970 (UTC).
    pub unix_ms: u64,
}

/// What kind of thing a rule checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    /// Characters' movement: speed, walls, flight, teleports, seats.
    Movement,
    /// Parts a device moves, forces and ownership.
    Physics,
    /// Weapons, hits, damage, cooldowns.
    Combat,
    /// Items: creating, moving, duplicating.
    Inventory,
    /// Currencies and trades.
    Economy,
    /// How much and how fast a device sends.
    Network,
    /// Messages that break the protocol: unreadable, wrong direction,
    /// wrong version.
    Protocol,
    /// Who a player is.
    Identity,
    /// Whether a device runs the game as built.
    Integrity,
    /// Shield's own workings (a rule that failed to run).
    Shield,
    /// A game's own rules.
    Custom,
}

/// How bad it is if the finding is right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Worth knowing; never counts towards enforcement.
    Info,
    Low,
    Medium,
    High,
    Critical,
}

/// How sure the check is that the player did it on purpose. A protocol
/// violation is `Certain`; a move refused for speed is `Medium`, since a
/// lag spike can cause one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Low,
    Medium,
    High,
    Certain,
}

/// A rule's name and version. Names are lowercase words joined by dots
/// (`net.movement.speed`, `game.dash`); a rule that changes what it
/// counts as a violation raises its version, so old evidence says which
/// version found it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RuleId {
    pub name: String,
    pub version: u32,
}

/// The longest rule name.
pub const MAX_RULE_NAME: usize = 64;

impl RuleId {
    /// A rule ID the engine itself writes: panics on a bad one, which is
    /// a bug in the engine (tests catch it).
    pub fn new(name: &str, version: u32) -> RuleId {
        RuleId::checked(name, version).unwrap_or_else(|why| panic!("{why}"))
    }

    /// A rule ID from a developer, checked.
    pub fn checked(name: &str, version: u32) -> Result<RuleId, String> {
        check_rule_name(name)?;
        if version == 0 {
            return Err(format!("rule \"{name}\" needs a version of 1 or more"));
        }
        Ok(RuleId {
            name: name.to_owned(),
            version,
        })
    }
}

impl fmt::Display for RuleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}@{}", self.name, self.version)
    }
}

/// Whether `name` is a rule name: 1 to 64 of `a-z`, `0-9`, `_` and `-`,
/// in words joined by single dots.
pub fn check_rule_name(name: &str) -> Result<(), String> {
    let fine = !name.is_empty()
        && name.len() <= MAX_RULE_NAME
        && name.split('.').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
        });
    if fine {
        Ok(())
    } else {
        Err(format!(
            "\"{name}\" isn't a rule name: use lowercase letters, digits, '_' and '-', in words joined by dots, at most {MAX_RULE_NAME} characters (like \"game.dash\")"
        ))
    }
}

/// A value kept as evidence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "lowercase")]
pub enum EvidenceValue {
    Bool(bool),
    Number(f64),
    Text(String),
    /// A position or direction.
    Vector([f64; 3]),
    /// An Instance, by its network ID.
    Instance(u64),
}

/// What a check measured against what it allows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Observation {
    /// What was measured, such as `speed`.
    pub quantity: String,
    pub observed: f64,
    /// The most (or the value) the rule allows.
    pub expected: f64,
    /// Its unit, such as `units/s`.
    pub unit: String,
}

impl Observation {
    pub fn new(quantity: &str, observed: f64, expected: f64, unit: &str) -> Observation {
        Observation {
            quantity: quantity.to_owned(),
            observed,
            expected,
            unit: unit.to_owned(),
        }
    }
}

/// What a check found: everything an event needs except who, when and
/// where, which Shield adds.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub rule: RuleId,
    pub category: Category,
    pub severity: Severity,
    pub confidence: Confidence,
    /// In words, finishing "their device …" (as `Players.PlayerFlagged`
    /// gives it).
    pub reason: String,
    pub observed: Option<Observation>,
    pub context: BTreeMap<String, EvidenceValue>,
}

impl Finding {
    pub fn new(
        rule: RuleId,
        category: Category,
        severity: Severity,
        confidence: Confidence,
        reason: &str,
    ) -> Finding {
        Finding {
            rule,
            category,
            severity,
            confidence,
            reason: reason.to_owned(),
            observed: None,
            context: BTreeMap::new(),
        }
    }

    pub fn observed(mut self, observation: Observation) -> Finding {
        self.observed = Some(observation);
        self
    }

    /// Adds a piece of the game's state at the time.
    pub fn with(mut self, key: &str, value: EvidenceValue) -> Finding {
        self.context.insert(key.to_owned(), value);
        self
    }
}

/// What came of a claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    /// A check made elsewhere reported it (`Shield::report`): the caller
    /// already decided what to do with the claim.
    Reported,
    /// Shield's rule refused the claim.
    Rejected,
    /// Recorded, and the claim was let through (a rule that failed to run).
    Allowed,
}

/// How long an event is kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Retention {
    /// When it may be deleted (ms since 1970), or never (`None`).
    pub keep_until_unix_ms: Option<u64>,
}

/// One security event, as kept and written.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SecurityEvent {
    /// Numbered from 1 in the order the Shield recorded them.
    pub id: u64,
    pub session: String,
    pub player: PlayerRef,
    pub category: Category,
    pub rule: RuleId,
    pub at: Moment,
    pub severity: Severity,
    pub confidence: Confidence,
    pub reason: String,
    pub observed: Option<Observation>,
    pub context: BTreeMap<String, EvidenceValue>,
    pub outcome: Outcome,
    /// The policy's `revision` when it was recorded.
    pub policy_revision: u32,
    pub retention: Retention,
    /// The player's risk score once this event counted (Phase 5); none
    /// for an event that doesn't count (information, Shield's own notes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
}

impl SecurityEvent {
    /// One line of JSON.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("an event is plain data")
    }

    pub fn from_json(text: &str) -> Result<SecurityEvent, serde_json::Error> {
        serde_json::from_str(text)
    }
}
