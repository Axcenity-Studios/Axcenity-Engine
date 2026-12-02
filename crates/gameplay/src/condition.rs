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
//! - `"of": "other"` tests the other Model given (the target, the shop
//!   keeper) instead of the subject.
//!
//! A condition is parsed once ([`Condition::parse`], errors name the bad
//! part) and checked against a World ([`Condition::check`]), which says
//! why not in words. Factions, items, stats and quests add leaves in their
//! own subphases (`docs/research/feature-expansion/ae-01-gameplay.md`).

use axcenity_core::{InstanceId, Value, World};
use serde_json::{Map, Value as Json};

/// A parsed condition.
#[derive(Clone, Debug, PartialEq)]
pub enum Condition {
    All(Vec<Condition>),
    Any(Vec<Condition>),
    Not(Box<Condition>),
    /// The Model has this tag or one under it.
    Tag {
        tag: String,
        of: Who,
    },
    /// The Model's attribute compares as asked.
    Attribute {
        name: String,
        test: Compare,
        of: Who,
    },
}

/// Whose tags and attributes a leaf reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Subject,
    Other,
}

/// How an attribute is compared.
#[derive(Clone, Debug, PartialEq)]
pub enum Compare {
    AtLeast(f64),
    AtMost(f64),
    Equals(Json),
}

impl Condition {
    /// Reads a condition from its JSON text.
    pub fn parse(text: &str) -> Result<Condition, String> {
        let json: Json = serde_json::from_str(text).map_err(|err| format!("isn't JSON: {err}"))?;
        Condition::from_json(&json)
    }

    /// Reads a condition from JSON already parsed.
    pub fn from_json(json: &Json) -> Result<Condition, String> {
        let Json::Object(fields) = json else {
            return Err(format!(
                "a condition is an object such as {{\"tag\": \"Stunned\"}}, not {json}"
            ));
        };
        let condition = leaf(fields)?;
        match fields.get("not") {
            None | Some(Json::Bool(false)) => Ok(condition),
            Some(Json::Bool(true)) => Ok(Condition::Not(Box::new(condition))),
            Some(other) => Err(format!("`not` beside a leaf is true or false, not {other}")),
        }
    }

    /// Whether it holds for `subject` (and `other`, for leaves that read
    /// it): `Ok`, or `Err` with why not, such as "it has the tag
    /// Status.Stunned".
    pub fn check(
        &self,
        world: &World,
        subject: InstanceId,
        other: Option<InstanceId>,
    ) -> Result<(), String> {
        match self {
            Condition::All(all) => all
                .iter()
                .try_for_each(|condition| condition.check(world, subject, other)),
            Condition::Any(any) => {
                let mut first = None;
                for condition in any {
                    match condition.check(world, subject, other) {
                        Ok(()) => return Ok(()),
                        Err(why) => {
                            first.get_or_insert(why);
                        }
                    }
                }
                Err(first.unwrap_or_else(|| "none of an empty `any` holds".to_owned()))
            }
            Condition::Not(inner) => match inner.check(world, subject, other) {
                Ok(()) => Err(inner.held()),
                Err(_) => Ok(()),
            },
            Condition::Tag { tag, of } => {
                let id = pick(*of, subject, other)?;
                if world.get(id).is_some_and(|i| i.has_tag_under(tag)) {
                    Ok(())
                } else {
                    Err(format!("{} hasn't the tag {tag}", whom(*of)))
                }
            }
            Condition::Attribute { name, test, of } => {
                let id = pick(*of, subject, other)?;
                let value = world.get(id).and_then(|i| i.attribute(name));
                compare(name, value, test, *of)
            }
        }
    }

    /// What holding means, for a `not` that failed: "it has the tag X".
    fn held(&self) -> String {
        match self {
            Condition::Tag { tag, of } => format!("{} has the tag {tag}", whom(*of)),
            Condition::Attribute { name, test, of } => {
                let what = match test {
                    Compare::AtLeast(n) => format!("is at least {n}"),
                    Compare::AtMost(n) => format!("is at most {n}"),
                    Compare::Equals(v) => format!("is {}", shown(v)),
                };
                format!("{} {name} {what}", whose(*of))
            }
            Condition::All(_) => "all of its conditions hold".to_owned(),
            Condition::Any(_) => "one of its conditions holds".to_owned(),
            Condition::Not(inner) => format!("not: {}", inner.held()),
        }
    }
}

fn leaf(fields: &Map<String, Json>) -> Result<Condition, String> {
    let of = match fields.get("of") {
        None => Who::Subject,
        Some(Json::String(s)) if s == "subject" => Who::Subject,
        Some(Json::String(s)) if s == "other" => Who::Other,
        Some(other) => return Err(format!("`of` is \"subject\" or \"other\", not {other}")),
    };
    let list = |key: &str, value: &Json| -> Result<Vec<Condition>, String> {
        match value {
            Json::Array(items) => items.iter().map(Condition::from_json).collect(),
            other => Err(format!("`{key}` is a list of conditions, not {other}")),
        }
    };
    if let Some(value) = fields.get("all") {
        return Ok(Condition::All(list("all", value)?));
    }
    if let Some(value) = fields.get("any") {
        return Ok(Condition::Any(list("any", value)?));
    }
    if let Some(value @ Json::Object(_)) = fields.get("not") {
        return Ok(Condition::Not(Box::new(Condition::from_json(value)?)));
    }
    if let Some(tag) = fields.get("tag") {
        let Json::String(tag) = tag else {
            return Err(format!("`tag` is a tag's name, not {tag}"));
        };
        return Ok(Condition::Tag {
            tag: tag.clone(),
            of,
        });
    }
    if let Some(name) = fields.get("attribute") {
        let Json::String(name) = name else {
            return Err(format!("`attribute` is an attribute's name, not {name}"));
        };
        let number = |key: &str| -> Result<Option<f64>, String> {
            match fields.get(key) {
                None => Ok(None),
                Some(json) => json
                    .as_f64()
                    .map(Some)
                    .ok_or_else(|| format!("`{key}` is a number, not {json}")),
            }
        };
        let test = if let Some(n) = number("atLeast")? {
            Compare::AtLeast(n)
        } else if let Some(n) = number("atMost")? {
            Compare::AtMost(n)
        } else if let Some(value) = fields.get("equals") {
            Compare::Equals(value.clone())
        } else {
            return Err(format!(
                "the attribute {name} needs `atLeast`, `atMost` or `equals`"
            ));
        };
        return Ok(Condition::Attribute {
            name: name.clone(),
            test,
            of,
        });
    }
    let keys: Vec<&str> = fields.keys().map(String::as_str).collect();
    Err(format!(
        "a condition needs one of all, any, not, tag or attribute; this one has {}",
        if keys.is_empty() {
            "nothing".to_owned()
        } else {
            keys.join(", ")
        }
    ))
}

fn pick(of: Who, subject: InstanceId, other: Option<InstanceId>) -> Result<InstanceId, String> {
    match of {
        Who::Subject => Ok(subject),
        Who::Other => other.ok_or_else(|| "it reads the other, and none was given".to_owned()),
    }
}

fn whom(of: Who) -> &'static str {
    match of {
        Who::Subject => "it",
        Who::Other => "the other",
    }
}

/// `whom`, owning something: "its", "the other's".
fn whose(of: Who) -> &'static str {
    match of {
        Who::Subject => "its",
        Who::Other => "the other's",
    }
}

fn shown(json: &Json) -> String {
    match json {
        Json::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn compare(name: &str, value: Option<&Value>, test: &Compare, of: Who) -> Result<(), String> {
    let who = whose(of);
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
