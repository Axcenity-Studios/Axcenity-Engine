//! Rules: checks registered with a Shield, which it runs on claims of
//! their category. The engine's own network checks live in `net` (they
//! need the World and physics) and report what they find with
//! `Shield::report`; registered rules are for checks that need only the
//! claim, such as a game's own limits.

use std::collections::BTreeMap;

use crate::context::PlayerRef;
use crate::event::{Category, Confidence, EvidenceValue, Moment, Observation, RuleId, Severity};
use crate::policy::Policy;

/// Something a player's device asks the authority to accept: a category,
/// what it is (`dash`, `trade`), and the facts a rule needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Claim {
    pub category: Category,
    pub action: String,
    pub facts: BTreeMap<String, EvidenceValue>,
}

impl Claim {
    pub fn new(category: Category, action: &str) -> Claim {
        Claim {
            category,
            action: action.to_owned(),
            facts: BTreeMap::new(),
        }
    }

    pub fn fact(mut self, key: &str, value: EvidenceValue) -> Claim {
        self.facts.insert(key.to_owned(), value);
        self
    }

    /// The number `key`, if the claim has one.
    pub fn number(&self, key: &str) -> Option<f64> {
        match self.facts.get(key) {
            Some(EvidenceValue::Number(n)) => Some(*n),
            _ => None,
        }
    }
}

/// What a rule is given besides the claim.
pub struct RuleInput<'a> {
    pub at: Moment,
    pub player: &'a PlayerRef,
    pub policy: &'a Policy,
}

/// A rule's answer.
#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    Pass,
    Fail(Failure),
}

/// Why a rule refused a claim.
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    pub severity: Severity,
    pub confidence: Confidence,
    pub reason: String,
    pub observed: Option<Observation>,
}

impl Failure {
    pub fn new(severity: Severity, confidence: Confidence, reason: &str) -> Failure {
        Failure {
            severity,
            confidence,
            reason: reason.to_owned(),
            observed: None,
        }
    }

    pub fn observed(mut self, observation: Observation) -> Failure {
        self.observed = Some(observation);
        self
    }
}

/// A check Shield runs on claims of its category. It must be quick and
/// deterministic: no clocks (the time is in the input), no files, no
/// network. An `Err` means the rule couldn't decide (a claim missing a
/// fact): the claim goes through and the error is recorded.
pub trait Rule: Send {
    fn id(&self) -> RuleId;
    fn category(&self) -> Category;
    fn check(&mut self, input: &RuleInput, claim: &Claim) -> Result<Verdict, String>;
}

/// Why something couldn't be done.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ShieldError {
    #[error("a rule named \"{0}\" is already registered")]
    DuplicateRule(String),
    #[error("{0}")]
    BadRuleId(String),
    /// An exception a game asked for that Shield won't grant.
    #[error("{0}")]
    InvalidAllowance(String),
    /// A hit claim that names no shooter or target the host knows.
    #[error("{0}")]
    InvalidHit(String),
    /// A ban, restriction or lifting Shield won't make (Phase 6).
    #[error("{0}")]
    Enforcement(String),
}

/// The registered rules, in the order they were registered (the order
/// they run in, so checks are the same every time).
#[derive(Default)]
pub(crate) struct Registry {
    rules: Vec<(RuleId, Category, Box<dyn Rule>)>,
}

impl Registry {
    pub(crate) fn register(&mut self, rule: Box<dyn Rule>) -> Result<(), ShieldError> {
        let id = rule.id();
        RuleId::checked(&id.name, id.version).map_err(ShieldError::BadRuleId)?;
        if self.rules.iter().any(|(known, ..)| known.name == id.name) {
            return Err(ShieldError::DuplicateRule(id.name));
        }
        let category = rule.category();
        self.rules.push((id, category, rule));
        Ok(())
    }

    pub(crate) fn unregister(&mut self, name: &str) -> bool {
        let before = self.rules.len();
        self.rules.retain(|(id, ..)| id.name != name);
        self.rules.len() != before
    }

    pub(crate) fn ids(&self) -> Vec<RuleId> {
        self.rules.iter().map(|(id, ..)| id.clone()).collect()
    }

    pub(crate) fn knows(&self, name: &str) -> bool {
        self.rules.iter().any(|(id, ..)| id.name == name)
    }

    /// Each rule for `category`, with its ID.
    pub(crate) fn for_category(
        &mut self,
        category: Category,
    ) -> impl Iterator<Item = (&RuleId, &mut Box<dyn Rule>)> {
        self.rules
            .iter_mut()
            .filter(move |(_, of, _)| *of == category)
            .map(|(id, _, rule)| (&*id, rule))
    }
}
