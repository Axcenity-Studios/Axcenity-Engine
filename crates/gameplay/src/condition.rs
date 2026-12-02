//! Conditions (feature expansion AE-01.1): one type for "may this happen?",
//! shared by abilities, quests, shops, recipes and AI. Written as JSON (a
//! data table cell, a string property) or a Lua table:
//!
//! ```json
//! { "all": [
//!   { "tag": "Status.Stunned", "not": true },
//!   { "attribute": "Mana", "atLeast": 20 },
//!   { "attribute": "Class", "equals": "Mage", "of": "other" }
//! ] }
//! ```
//!
//! - `all`, `any` (lists) and `not` (one condition, or `"not": true` beside
//!   a leaf) combine them.
//! - `tag` is true when the Model has the tag or one under it
//!   (`core::tag_is_under`).
//! - `attribute` compares a number, string or boolean attribute with
//!   `atLeast`, `atMost` or `equals`; a missing number attribute counts as
//!   0, as Effects count it.
//! - `faction` is true when the Model is in that faction
//!   ([`faction_of`](crate::faction::faction_of)).
//! - `relation` (`Friendly`, `Neutral` or `Hostile`) is true when the
//!   Model's faction regards the other Model's that way, or the faction
//!   named by `toward`.
//! - `"of": "other"` tests the other Model given (the target, the shop
//!   keeper) instead of the subject.
//!
//! The format (the `Condition` type and its parsing) is
//! `axcenity_assets::condition`, so a data table's cells can be checked
//! where there's no game. Here a condition is checked against a World
//! ([`Check::check`], or [`Check::check_in`] with the project's factions
//! table), which says why not in words; [`parsed`] keeps each text's parse.
//! Items, stats and quests add leaves in their own subphases
//! (`docs/research/feature-expansion/ae-01-gameplay.md`).

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use axcenity_assets::condition::shown;
pub use axcenity_assets::condition::{Compare, Condition, Relation, Who};
use axcenity_assets::{Assets, DataTable};
use axcenity_core::{InstanceId, Value, World};
use serde_json::Value as Json;

use crate::faction;

/// What a condition reads: the World, and the project's factions table,
/// read the first time a leaf needs it.
pub struct Facts<'a> {
    pub world: &'a World,
    assets: Option<&'a Assets>,
    factions: OnceCell<Result<Option<Arc<DataTable>>, String>>,
}

impl<'a> Facts<'a> {
    /// The World alone: no factions table, so every relation is Neutral
    /// unless a script changed it.
    pub fn new(world: &'a World) -> Self {
        Facts {
            world,
            assets: None,
            factions: OnceCell::new(),
        }
    }

    /// The World and the project's data tables.
    pub fn with_assets(world: &'a World, assets: &'a Assets) -> Self {
        Facts {
            assets: Some(assets),
            ..Facts::new(world)
        }
    }

    /// How faction `a` regards `b`.
    pub fn relation(&self, a: &str, b: &str) -> Result<Relation, String> {
        let table = self
            .factions
            .get_or_init(|| self.assets.map_or(Ok(None), faction::factions_table))
            .clone()?;
        faction::relation(self.world, table.as_deref(), a, b)
    }
}

/// The most condition texts [`parsed`] keeps; past it, it starts over.
const MAX_KEPT: usize = 1024;

thread_local! {
    /// Each condition text read so far, parsed (or why it can't be).
    static PARSED: RefCell<HashMap<String, Result<Rc<Condition>, String>>> =
        RefCell::new(HashMap::new());
}

/// The condition in `text`, parsed the first time and kept: Ability
/// `Requires` and `GameplayService:Check` read the same few texts often.
pub fn parsed(text: &str) -> Result<Rc<Condition>, String> {
    PARSED.with_borrow_mut(|kept| {
        if let Some(found) = kept.get(text) {
            return found.clone();
        }
        if kept.len() >= MAX_KEPT {
            kept.clear();
        }
        let read = Condition::parse(text).map(Rc::new);
        kept.insert(text.to_owned(), read.clone());
        read
    })
}

/// Checking a [`Condition`] against a World.
pub trait Check {
    /// Whether it holds for `subject` (and `other`, for leaves that read
    /// it): `Ok`, or `Err` with why not, such as "it has the tag
    /// Status.Stunned". With no factions table: see [`check_in`](Self::check_in).
    fn check(
        &self,
        world: &World,
        subject: InstanceId,
        other: Option<InstanceId>,
    ) -> Result<(), String>;

    /// [`check`](Self::check), reading `facts`.
    fn check_in(
        &self,
        facts: &Facts,
        subject: InstanceId,
        other: Option<InstanceId>,
    ) -> Result<(), String>;
}

impl Check for Condition {
    fn check(
        &self,
        world: &World,
        subject: InstanceId,
        other: Option<InstanceId>,
    ) -> Result<(), String> {
        self.check_in(&Facts::new(world), subject, other)
    }

    fn check_in(
        &self,
        facts: &Facts,
        subject: InstanceId,
        other: Option<InstanceId>,
    ) -> Result<(), String> {
        let world = facts.world;
        match self {
            Condition::All(all) => all
                .iter()
                .try_for_each(|condition| condition.check_in(facts, subject, other)),
            Condition::Any(any) => {
                let mut first = None;
                for condition in any {
                    match condition.check_in(facts, subject, other) {
                        Ok(()) => return Ok(()),
                        Err(why) => {
                            first.get_or_insert(why);
                        }
                    }
                }
                Err(first.unwrap_or_else(|| "none of an empty `any` holds".to_owned()))
            }
            Condition::Not(inner) => match inner.check_in(facts, subject, other) {
                Ok(()) => Err(inner.described()),
                Err(_) => Ok(()),
            },
            Condition::Tag { tag, of } => {
                let id = pick(*of, subject, other)?;
                if world.get(id).is_some_and(|i| i.has_tag_under(tag)) {
                    Ok(())
                } else {
                    Err(format!("{} hasn't the tag {tag}", of.whom()))
                }
            }
            Condition::Attribute { name, test, of } => {
                let id = pick(*of, subject, other)?;
                let value = world.get(id).and_then(|i| i.attribute(name));
                compare(name, value, test, *of)
            }
            Condition::Faction { faction, of } => {
                let id = pick(*of, subject, other)?;
                match faction::faction_of(world, id) {
                    Some(is) if is == *faction => Ok(()),
                    Some(is) => Err(format!("{} faction is {is}, not {faction}", of.whose())),
                    None => Err(format!("{} in no faction, not {faction}", of.is())),
                }
            }
            Condition::Relation {
                relation,
                toward,
                of,
            } => {
                let id = pick(*of, subject, other)?;
                let Some(mine) = faction::faction_of(world, id) else {
                    return Err(format!("{} in no faction", of.is()));
                };
                let theirs = match toward {
                    Some(toward) => toward.clone(),
                    None => {
                        let them = of.counterpart();
                        let id = pick(them, subject, other)?;
                        faction::faction_of(world, id)
                            .ok_or_else(|| format!("{} in no faction", them.is()))?
                    }
                };
                let now = facts.relation(&mine, &theirs)?;
                if now == *relation {
                    Ok(())
                } else {
                    Err(format!(
                        "{} {} toward {theirs}, not {}",
                        of.is(),
                        now.name(),
                        relation.name()
                    ))
                }
            }
        }
    }
}

fn pick(of: Who, subject: InstanceId, other: Option<InstanceId>) -> Result<InstanceId, String> {
    match of {
        Who::Subject => Ok(subject),
        Who::Other => other.ok_or_else(|| "it reads the other, and none was given".to_owned()),
    }
}

fn compare(name: &str, value: Option<&Value>, test: &Compare, of: Who) -> Result<(), String> {
    let who = of.whose();
    match test {
        Compare::AtLeast(at_least) => {
            let n = number_of(value);
            if n >= *at_least {
                Ok(())
            } else {
                Err(format!("{who} {name} is {n}, below {at_least}"))
            }
        }
        Compare::AtMost(at_most) => {
            let n = number_of(value);
            if n <= *at_most {
                Ok(())
            } else {
                Err(format!("{who} {name} is {n}, above {at_most}"))
            }
        }
        Compare::Equals(wanted) => {
            let same = match (wanted, value) {
                (Json::Number(_), None | Some(Value::Number(_))) => {
                    wanted.as_f64() == Some(number_of(value))
                }
                (Json::String(s), Some(Value::String(v))) => s == v,
                (Json::Bool(b), Some(Value::Bool(v))) => b == v,
                (Json::Bool(false), None) => true,
                _ => false,
            };
            if same {
                Ok(())
            } else {
                let now = match value {
                    Some(Value::String(v)) => v.clone(),
                    Some(Value::Bool(v)) => v.to_string(),
                    Some(Value::Number(v)) => v.to_string(),
                    Some(_) => "not a number, string or boolean".to_owned(),
                    None => "not set".to_owned(),
                };
                Err(format!("{who} {name} is {now}, not {}", shown(wanted)))
            }
        }
    }
}

/// A number attribute's value; a missing one counts as 0.
fn number_of(value: Option<&Value>) -> f64 {
    value.and_then(Value::as_number).unwrap_or(0.0)
}

#[cfg(test)]
#[path = "condition_tests.rs"]
mod tests;
