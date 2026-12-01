//! Item and currency ledger checks (Shield Phase 2c). A modified client
//! can't change a server's values itself; what it can do is fire a
//! NetworkEvent a game's Script trusts ("collect 999999", "give me a copy
//! of this"). These checks watch what that does: how fast and how high
//! each currency the game names in `shield.json` grows for a player, and
//! whether an item the game marks with a unique id exists twice. `net`
//! reads balances and carried items from the World each frame and puts
//! back what these say.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::event::{Category, Confidence, EvidenceValue, Finding, Observation, RuleId, Severity};
use crate::policy::LedgerPolicy;

/// What `Players.PlayerFlagged` gets for a balance that grew too fast.
pub const CURRENCY_TOO_FAST: &str = "gained currency faster than the game allows";
/// What `Players.PlayerFlagged` gets for a balance past the most.
pub const CURRENCY_OVER_MAX: &str = "held more currency than the game allows";
/// What `Players.PlayerFlagged` gets for holding a copy of an item.
pub const ITEM_DUPLICATED: &str = "held a copy of an item that already exists";

/// The most a single gain allowance may be.
pub(crate) const MOST_GAIN: f64 = 1e15;

/// One currency's limits in `shield.json`'s `ledger.currencies`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CurrencyLimits {
    /// How much a player's balance may grow in a minute, on average (a
    /// minute's worth may come at once).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_gain_per_minute: Option<f64>,
    /// The most a balance may be.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
}

impl CurrencyLimits {
    /// Why these limits can't be used, with the field it's in.
    pub(crate) fn invalid(&self) -> Option<(&'static str, String)> {
        if self.max_gain_per_minute.is_none() && self.max.is_none() {
            return Some((
                "",
                "names no limit: give max_gain_per_minute, max or both".to_owned(),
            ));
        }
        if let Some(rate) = self.max_gain_per_minute
            && !(rate.is_finite() && rate > 0.0 && rate <= MOST_GAIN)
        {
            return Some((
                ".max_gain_per_minute",
                format!("must be more than 0 and at most {MOST_GAIN}, not {rate}"),
            ));
        }
        if let Some(most) = self.max
            && !(most.is_finite() && (0.0..=MOST_GAIN).contains(&most))
        {
            return Some((".max", format!("must be 0 to {MOST_GAIN}, not {most}")));
        }
        None
    }
}

/// What a player's balance should be after [`Shield::check_currency`]
/// (crate::Shield::check_currency), and why it isn't what it was, if it
/// isn't.
#[derive(Clone, Debug, PartialEq)]
pub struct CurrencyCheck {
    /// The balance to keep: the one seen when it's allowed.
    pub value: f64,
    /// Why the balance seen was refused, for the host to report.
    pub finding: Option<Finding>,
}

/// One player's balance in one currency.
struct Balance {
    value: f64,
    /// When it was first seen, and last.
    since: f64,
    at: f64,
    /// Whether its starting gain (a save loading) was taken.
    started: bool,
    /// What it may still gain at the rate.
    budget: f64,
    /// What the game allowed beyond the rate, and until when.
    extra: f64,
    extra_until: f64,
}

/// Players' balances and the items held.
#[derive(Default)]
pub(crate) struct Ledger {
    balances: BTreeMap<(u32, String), Balance>,
    /// Each item id, and the instance that is the item.
    items: BTreeMap<String, u64>,
}

fn finding(rule: &str, category: Category, reason: &str) -> Finding {
    Finding::new(
        RuleId::new(rule, 1),
        category,
        // A game's own bug can hand a player too much: likely, not sure.
        Severity::Medium,
        Confidence::Medium,
        reason,
    )
}

impl Ledger {
    /// Checks `value`, `currency`'s balance for the player on
    /// `connection` at `now`.
    pub(crate) fn check_currency(
        &mut self,
        policy: &LedgerPolicy,
        connection: u32,
        currency: &str,
        value: f64,
        now: f64,
    ) -> CurrencyCheck {
        let Some(limits) = policy.currencies.get(currency) else {
            return CurrencyCheck {
                value,
                finding: None,
            };
        };
        let rate = limits.max_gain_per_minute.unwrap_or(f64::INFINITY);
        let balance = self
            .balances
            .entry((connection, currency.to_owned()))
            .or_insert(Balance {
                value: if value.is_finite() { value } else { 0.0 },
                since: now,
                at: now,
                started: false,
                budget: rate,
                extra: 0.0,
                extra_until: now,
            });
        let elapsed = (now - balance.at).max(0.0);
        balance.at = now;
        if limits.max_gain_per_minute.is_some() {
            balance.budget = (balance.budget + elapsed * rate / 60.0).min(rate);
        }
        if now > balance.extra_until {
            balance.extra = 0.0;
        }
        let gain_finding = |gained: f64, allowed: f64| {
            finding("net.ledger.gain", Category::Economy, CURRENCY_TOO_FAST)
                .with("currency", EvidenceValue::Text(currency.to_owned()))
                .observed(Observation::new("gain", gained, allowed, currency))
        };
        let starting = !balance.started && now - balance.since <= policy.starting_seconds;
        let mut kept = value;
        let mut refused = None;
        if !value.is_finite() {
            kept = balance.value;
            refused = Some(gain_finding(value, 0.0));
        } else if starting && value > balance.value {
            // Its first gain, early on: a save loading, not earned.
            balance.started = true;
        } else if value > balance.value {
            let gained = value - balance.value;
            let from_extra = gained.min(balance.extra);
            balance.extra -= from_extra;
            let rest = gained - from_extra;
            if rest <= balance.budget {
                balance.budget -= rest;
            } else {
                let allowed = from_extra + balance.budget;
                kept = balance.value + allowed;
                balance.budget = 0.0;
                refused = Some(gain_finding(gained, allowed));
            }
        }
        if let Some(most) = limits.max
            && kept > most
        {
            if refused.is_none() {
                refused = Some(
                    finding("net.ledger.max", Category::Economy, CURRENCY_OVER_MAX)
                        .with("currency", EvidenceValue::Text(currency.to_owned()))
                        .observed(Observation::new("balance", kept, most, currency)),
                );
            }
            kept = most;
        }
        balance.value = kept;
        CurrencyCheck {
            value: kept,
            finding: refused,
        }
    }

    /// Lets the player on `connection` gain `amount` of `currency` beyond
    /// the rate until `until`.
    pub(crate) fn allow_gain(
        &mut self,
        policy: &LedgerPolicy,
        connection: u32,
        currency: &str,
        amount: f64,
        now: f64,
        until: f64,
    ) {
        let rate = policy
            .currencies
            .get(currency)
            .and_then(|limits| limits.max_gain_per_minute)
            .unwrap_or(f64::INFINITY);
        let balance = self
            .balances
            .entry((connection, currency.to_owned()))
            .or_insert(Balance {
                value: 0.0,
                since: now,
                at: now,
                started: false,
                budget: rate,
                extra: 0.0,
                extra_until: now,
            });
        if now > balance.extra_until {
            balance.extra = 0.0;
        }
        balance.extra += amount;
        balance.extra_until = balance.extra_until.max(until);
    }

    /// The copies among `carried` (each item's instance and id): their
    /// places in it, and why. An item that was held before stays the item;
    /// among new ones, the first.
    pub(crate) fn check_items(&mut self, carried: &[(u64, &str)]) -> Vec<(usize, Finding)> {
        let before = std::mem::take(&mut self.items);
        let mut items: BTreeMap<String, u64> = carried
            .iter()
            .filter(|&&(instance, id)| before.get(id) == Some(&instance))
            .map(|&(instance, id)| (id.to_owned(), instance))
            .collect();
        let mut copies = Vec::new();
        for (index, &(instance, id)) in carried.iter().enumerate() {
            match items.get(id) {
                None => {
                    items.insert(id.to_owned(), instance);
                }
                Some(&original) if original == instance => {}
                Some(&original) => copies.push((
                    index,
                    finding("net.ledger.duplicate", Category::Inventory, ITEM_DUPLICATED)
                        .with("item", EvidenceValue::Text(id.to_owned()))
                        .with("original", EvidenceValue::Instance(original))
                        .with("copy", EvidenceValue::Instance(instance)),
                )),
            }
        }
        self.items = items;
        copies
    }

    pub(crate) fn forget(&mut self, connection: u32) {
        self.balances.retain(|(who, _), _| *who != connection);
    }
}
