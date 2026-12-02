//! Conditions' format (feature expansion AE-01.1): one way to write "may
//! this happen?", shared by abilities, quests, shops, recipes and AI.
//! Written as JSON (a data table's `condition` cell, a string property such
//! as Ability `Requires`) or a Lua table:
//!
//! ```json
//! { "all": [
//!   { "tag": "Status.Stunned", "not": true },
//!   { "attribute": "Mana", "atLeast": 20 },
//!   { "relation": "Hostile", "toward": "Bandits" }
//! ] }
//! ```
//!
//! - `all`, `any` (lists) and `not` (one condition, or `"not": true` beside
//!   a leaf) combine them.
//! - `tag`: the Model has the tag or one under it.
//! - `attribute` with `atLeast`, `atMost` or `equals`.
//! - `faction`: the Model is in that faction.
//! - `relation` (`Friendly`, `Neutral` or `Hostile`), with an optional
//!   `toward`: how the Model's faction regards the other's, or that one.
//! - `"of": "other"` reads the other Model given instead of the subject.
//!
//! This is the format only: [`Condition::parse`] reads it and its errors
//! name the bad part, so a data table's cells can be checked where there's
//! no game (Asset Check, the Data Table tab). `gameplay::condition` checks a
//! condition against a World.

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
    /// The Model is in this faction.
    Faction {
        faction: String,
        of: Who,
    },
    /// The Model's faction regards the faction `toward` (or else the
    /// other side's) this way.
    Relation {
        relation: Relation,
        toward: Option<String>,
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

impl Who {
    /// "it", "the other".
    pub fn whom(self) -> &'static str {
        match self {
            Who::Subject => "it",
            Who::Other => "the other",
        }
    }

    /// "its", "the other's".
    pub fn whose(self) -> &'static str {
        match self {
            Who::Subject => "its",
            Who::Other => "the other's",
        }
    }

    /// "it's", "the other is".
    pub fn is(self) -> &'static str {
        match self {
            Who::Subject => "it's",
            Who::Other => "the other is",
        }
    }

    /// The other side: what a `relation` leaf compares with.
    pub fn counterpart(self) -> Who {
        match self {
            Who::Subject => Who::Other,
            Who::Other => Who::Subject,
        }
    }
}

/// How one faction regards another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    Friendly,
    Neutral,
    Hostile,
}

impl Relation {
    pub const ALL: [Relation; 3] = [Relation::Friendly, Relation::Neutral, Relation::Hostile];

    pub fn name(self) -> &'static str {
        match self {
            Relation::Friendly => "Friendly",
            Relation::Neutral => "Neutral",
            Relation::Hostile => "Hostile",
        }
    }

    pub fn from_name(name: &str) -> Option<Relation> {
        Relation::ALL.into_iter().find(|r| r.name() == name)
    }
}

/// "Friendly, Neutral or Hostile", for errors.
pub const RELATION_NAMES: &str = "Friendly, Neutral or Hostile";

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

    /// What holding means, in words: "it has the tag X" (what a failed
    /// `not` says).
    pub fn described(&self) -> String {
        match self {
            Condition::Tag { tag, of } => format!("{} has the tag {tag}", of.whom()),
            Condition::Attribute { name, test, of } => {
                let what = match test {
                    Compare::AtLeast(n) => format!("is at least {n}"),
                    Compare::AtMost(n) => format!("is at most {n}"),
                    Compare::Equals(v) => format!("is {}", shown(v)),
                };
                format!("{} {name} {what}", of.whose())
            }
            Condition::Faction { faction, of } => format!("{} in the faction {faction}", of.is()),
            Condition::Relation {
                relation,
                toward,
                of,
            } => {
                let them = match toward {
                    Some(toward) => toward.clone(),
                    None => of.counterpart().whom().to_owned(),
                };
                format!("{} {} toward {them}", of.is(), relation.name())
            }
            Condition::All(_) => "all of its conditions hold".to_owned(),
            Condition::Any(_) => "one of its conditions holds".to_owned(),
            Condition::Not(inner) => format!("not: {}", inner.described()),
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
    if let Some(name) = fields.get("faction") {
        let Json::String(faction) = name else {
            return Err(format!("`faction` is a faction's name, not {name}"));
        };
        return Ok(Condition::Faction {
            faction: faction.clone(),
            of,
        });
    }
    if let Some(value) = fields.get("relation") {
        let relation = value
            .as_str()
            .and_then(Relation::from_name)
            .ok_or_else(|| format!("`relation` is Friendly, Neutral or Hostile, not {value}"))?;
        let toward = match fields.get("toward") {
            None => None,
            Some(Json::String(name)) => Some(name.clone()),
            Some(other) => return Err(format!("`toward` is a faction's name, not {other}")),
        };
        return Ok(Condition::Relation {
            relation,
            toward,
            of,
        });
    }
    let keys: Vec<&str> = fields.keys().map(String::as_str).collect();
    Err(format!(
        "a condition needs one of all, any, not, tag, attribute, faction or relation; this one has {}",
        if keys.is_empty() {
            "nothing".to_owned()
        } else {
            keys.join(", ")
        }
    ))
}

/// A JSON value as words: a string without its quotes.
pub fn shown(json: &Json) -> String {
    match json {
        Json::String(s) => s.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
#[path = "condition_tests.rs"]
mod tests;
