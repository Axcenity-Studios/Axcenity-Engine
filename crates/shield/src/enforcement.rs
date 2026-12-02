//! What Shield decides to do about a player. MP3's rule stays (a player
//! flagged `kick_after_flags` times within `flag_window_seconds` is
//! kicked), and since Phase 6 a game's policy adds a ladder of steps
//! (`enforcement.steps`): warn, restrict, kick or ban, each taken by a
//! number of flags (of one category, if it says) or a risk score, once a
//! window. The strongest step due is taken. [`Shield`](crate::Shield)
//! carries the decision out: it checks the safeguards (a ban needs a
//! proved identity, a ban for good needs sure evidence from two rules,
//! the cap on actions a minute), and records every action as evidence.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::event::Category;
use crate::policy::{EnforcementPolicy, Penalty, Step};

/// Something the host should do.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Tell the player on `connection` `message` (Phase 6).
    Warn { connection: u32, message: String },
    /// Refuse what the player on `connection` sends in `category`
    /// (movement or network) for `seconds` ([`Shield::restricted`]
    /// says while it lasts; Phase 6).
    ///
    /// [`Shield::restricted`]: crate::Shield::restricted
    Restrict {
        connection: u32,
        category: Category,
        seconds: f64,
        /// The last flag's reason, finishing "their device …".
        reason: String,
    },
    /// Disconnect the player on `connection`, telling them why.
    Kick {
        connection: u32,
        /// Flags within the window.
        count: usize,
        /// The last flag's reason, finishing "their device …".
        reason: String,
    },
    /// Disconnect the player on `connection` and turn them away while ban
    /// `ban` is in force (Phase 6). The host saves its ban list.
    Ban {
        connection: u32,
        ban: u64,
        until_unix_ms: Option<u64>,
        /// The last flag's reason, finishing "their device …".
        reason: String,
    },
}

impl Action {
    pub fn connection(&self) -> u32 {
        match self {
            Action::Warn { connection, .. }
            | Action::Restrict { connection, .. }
            | Action::Kick { connection, .. }
            | Action::Ban { connection, .. } => *connection,
        }
    }

    pub fn penalty(&self) -> Penalty {
        match self {
            Action::Warn { .. } => Penalty::Warn,
            Action::Restrict { .. } => Penalty::Restrict,
            Action::Kick { .. } => Penalty::Kick,
            Action::Ban { .. } => Penalty::Ban,
        }
    }
}

/// A warning, restriction, kick or ban a game's server Script orders
/// (Shield Phase 8, `ShieldService`). [`Shield::order`] carries it out
/// through the ladder's safeguards. There's no order that lowers
/// protection: lifting a ban or turning a check off stays with the
/// host's console and `shield.json`.
///
/// [`Shield::order`]: crate::Shield::order
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// Tell the player `message` in their chat.
    Warn { message: String },
    /// Refuse what they send in `category` (movement or network) for
    /// `seconds`.
    Restrict { category: Category, seconds: f64 },
    /// Disconnect them.
    Kick,
    /// Ban them for `days`, or for good, which needs the same sure
    /// evidence as a ladder's ban for good.
    Ban { days: Option<f64> },
}

impl Order {
    pub fn penalty(&self) -> Penalty {
        match self {
            Order::Warn { .. } => Penalty::Warn,
            Order::Restrict { .. } => Penalty::Restrict,
            Order::Kick => Penalty::Kick,
            Order::Ban { .. } => Penalty::Ban,
        }
    }
}

/// A flag, as enforcement counts it.
#[derive(Clone, Debug)]
pub(crate) struct Flagged {
    pub at: f64,
    pub category: Category,
    /// The event's number.
    pub event: u64,
    pub rule: String,
    /// High or Certain confidence.
    pub sure: bool,
}

/// What enforcement knows of one player: their flags within the window,
/// when each step was last taken, and their restrictions.
#[derive(Clone, Debug, Default)]
pub(crate) struct Record {
    flags: Vec<Flagged>,
    fired: BTreeMap<usize, f64>,
    restrictions: BTreeMap<Category, f64>,
}

/// A step that's due.
#[derive(Clone, Debug)]
pub(crate) struct Decided {
    pub penalty: Penalty,
    /// `None` for `kick_after_flags`.
    pub step: Option<Step>,
    pub index: Option<usize>,
    /// Who ordered it, when it isn't the policy (a Script, Phase 8).
    pub by: Option<String>,
    /// The flags it counted.
    pub count: usize,
    pub evidence: Vec<u64>,
    /// Rules whose flags in the window were High or Certain confidence.
    pub sure_rules: usize,
}

impl Decided {
    /// What decided it, as the policy file names it.
    pub fn decided_by(&self) -> String {
        if let Some(by) = &self.by {
            return by.clone();
        }
        match self.index {
            Some(i) => format!("enforcement.steps[{i}]"),
            None => "enforcement.kick_after_flags".to_owned(),
        }
    }

    /// How strong it is: the penalty, then a ban's length (for good the
    /// longest).
    fn strength(&self) -> (Penalty, f64) {
        let days = self
            .step
            .as_ref()
            .and_then(|step| step.days)
            .unwrap_or(f64::INFINITY);
        (
            self.penalty,
            if self.penalty == Penalty::Ban {
                days
            } else {
                0.0
            },
        )
    }
}

/// Each player's record, and when actions were taken, for the cap.
#[derive(Debug, Default)]
pub(crate) struct Enforcement {
    players: BTreeMap<u32, Record>,
    /// When each action of the last minute was taken.
    taken: VecDeque<f64>,
    /// When the cap last held an action back and said so.
    pub(crate) capped_said_at: Option<f64>,
}

impl Enforcement {
    /// Counts `flagged` for `connection`, whose score is now `score`: the
    /// step that's due, if one is. The strongest due step wins.
    pub(crate) fn flag(
        &mut self,
        policy: &EnforcementPolicy,
        connection: u32,
        flagged: Flagged,
        score: f64,
    ) -> Option<Decided> {
        let window = policy.flag_window_seconds;
        let now = flagged.at;
        let category = flagged.category;
        let record = self.players.entry(connection).or_default();
        record.flags.retain(|flag| now - flag.at < window);
        record.flags.push(flagged);
        let sure_rules = record
            .flags
            .iter()
            .filter(|flag| flag.sure)
            .map(|flag| flag.rule.as_str())
            .collect::<BTreeSet<&str>>()
            .len();
        let ids = |of: Option<Category>| -> Vec<u64> {
            record
                .flags
                .iter()
                .filter(|flag| of.is_none_or(|c| flag.category == c))
                .map(|flag| flag.event)
                .collect()
        };
        let mut chosen: Option<Decided> = None;
        let mut consider = |decided: Decided| {
            if chosen
                .as_ref()
                .is_none_or(|best| decided.strength() > best.strength())
            {
                chosen = Some(decided);
            }
        };
        let count = record.flags.len();
        if policy.kick_after_flags > 0 && count >= policy.kick_after_flags as usize {
            consider(Decided {
                penalty: Penalty::Kick,
                step: None,
                index: None,
                by: None,
                count,
                evidence: ids(None),
                sure_rules,
            });
        }
        for (i, step) in policy.steps.iter().enumerate() {
            if step.category.is_some_and(|c| c != category) {
                continue;
            }
            if record.fired.get(&i).is_some_and(|&at| now - at < window) {
                continue;
            }
            let counted = ids(step.category);
            if step.flags.is_some_and(|n| counted.len() < n as usize) {
                continue;
            }
            if step.score.is_some_and(|least| score < least) {
                continue;
            }
            consider(Decided {
                penalty: step.action,
                step: Some(step.clone()),
                index: Some(i),
                by: None,
                count: counted.len(),
                evidence: counted,
                sure_rules,
            });
        }
        if let Some(i) = chosen.as_ref().and_then(|decided| decided.index) {
            record.fired.insert(i, now);
        }
        chosen
    }

    /// What enforcement holds against `connection` at `now`: its flags
    /// within `window`, their events, and the rules among them that were
    /// sure (for an order, which a flag didn't take).
    pub(crate) fn standing(
        &mut self,
        window: f64,
        connection: u32,
        now: f64,
    ) -> (usize, Vec<u64>, usize) {
        let Some(record) = self.players.get_mut(&connection) else {
            return (0, Vec::new(), 0);
        };
        record.flags.retain(|flag| now - flag.at < window);
        let sure_rules = record
            .flags
            .iter()
            .filter(|flag| flag.sure)
            .map(|flag| flag.rule.as_str())
            .collect::<BTreeSet<&str>>()
            .len();
        let evidence = record.flags.iter().map(|flag| flag.event).collect();
        (record.flags.len(), evidence, sure_rules)
    }

    /// Whether an action may be taken at `now` under a cap of `most` a
    /// minute (0 for none).
    pub(crate) fn within_cap(&mut self, most: u32, now: f64) -> bool {
        while self.taken.front().is_some_and(|&at| now - at >= 60.0) {
            self.taken.pop_front();
        }
        most == 0 || self.taken.len() < most as usize
    }

    /// `penalty` was taken against `connection` at `now` (or would have
    /// been, in a dry run): a kick or a ban starts their count again, as
    /// MP3's kick did.
    pub(crate) fn taken(&mut self, connection: u32, penalty: Penalty, now: f64, counts: bool) {
        if counts {
            self.taken.push_back(now);
        }
        if penalty >= Penalty::Kick
            && let Some(record) = self.players.get_mut(&connection)
        {
            record.flags.clear();
        }
    }

    pub(crate) fn restrict(&mut self, connection: u32, category: Category, until: f64) {
        let restrictions = &mut self.players.entry(connection).or_default().restrictions;
        let until = restrictions
            .get(&category)
            .map_or(until, |&was| was.max(until));
        restrictions.insert(category, until);
    }

    pub(crate) fn restricted(&self, connection: u32, category: Category, now: f64) -> bool {
        self.players
            .get(&connection)
            .and_then(|record| record.restrictions.get(&category))
            .is_some_and(|&until| now < until)
    }

    pub(crate) fn forget(&mut self, connection: u32) {
        self.players.remove(&connection);
    }

    /// The player on `connection` left: what enforcement knew of them.
    pub(crate) fn take(&mut self, connection: u32) -> Record {
        self.players.remove(&connection).unwrap_or_default()
    }

    /// The player with `record` is back on `connection`: the flags still
    /// within the window at `now` count, as if they'd stayed, and so do
    /// the steps taken and their restrictions. The flags that carried.
    pub(crate) fn restore(
        &mut self,
        policy: &EnforcementPolicy,
        connection: u32,
        mut record: Record,
        now: f64,
    ) -> usize {
        record
            .flags
            .retain(|flag| now - flag.at < policy.flag_window_seconds);
        record.restrictions.retain(|_, until| now < *until);
        let count = record.flags.len();
        let here = self.players.entry(connection).or_default();
        here.flags.extend(record.flags);
        here.fired.extend(record.fired);
        for (category, until) in record.restrictions {
            here.restrictions.insert(category, until);
        }
        count
    }
}
