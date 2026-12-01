//! NetworkEvent and NetworkFunction schemas (Shield Phase 2b): what a
//! game's own client sends with each, from `shield.json`'s `events`. The
//! engine already bounds a message's size, depth and rate (MP3); this
//! checks its meaning, the audit's gap 5 ("BuyItem(price)",
//! "Damage(target, 9999)"). An event with no schema is accepted as
//! before.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The most arguments a schema lists.
pub(crate) const MOST_ARGS: usize = 64;
/// The longest cooldown, in seconds.
const MOST_COOLDOWN: f64 = 3600.0;
/// Fires a cooldown lets arrive together: the network holds one up and
/// delivers it with the next.
const COOLDOWN_BURST: f64 = 2.0;

/// What `Players.PlayerFlagged` gets for an event its schema refuses.
pub const EVENT_REFUSED: &str = "sent a network event the game doesn't accept";
/// What `Players.PlayerFlagged` gets for an event fired faster than its
/// cooldown.
pub const EVENT_TOO_FAST: &str = "fired a network event faster than the game allows";

/// One NetworkEvent's or NetworkFunction's schema.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventSchema {
    /// Each argument in order. More arguments than these are refused.
    #[serde(default)]
    pub args: Vec<ArgSchema>,
    /// The game's client fires it at most once this often, in seconds:
    /// two may arrive together, but no more than one each cooldown on
    /// average.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cooldown_seconds: Option<f64>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// What one argument must be. `optional` lets it be nil or left out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum ArgSchema {
    /// Anything, nil too.
    Any,
    Boolean {
        #[serde(default, skip_serializing_if = "is_false")]
        optional: bool,
    },
    Number {
        #[serde(default, skip_serializing_if = "is_false")]
        optional: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max: Option<f64>,
        /// A whole number.
        #[serde(default, skip_serializing_if = "is_false")]
        integer: bool,
    },
    String {
        #[serde(default, skip_serializing_if = "is_false")]
        optional: bool,
        /// In bytes.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_length: Option<usize>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        one_of: Option<Vec<String>>,
    },
    Vector3 {
        #[serde(default, skip_serializing_if = "is_false")]
        optional: bool,
        /// Its length at most (1.01 for a direction).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_length: Option<f64>,
    },
    Instance {
        #[serde(default, skip_serializing_if = "is_false")]
        optional: bool,
        /// Its class exactly.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        class: Option<String>,
    },
    Table {
        #[serde(default, skip_serializing_if = "is_false")]
        optional: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_entries: Option<usize>,
    },
    #[serde(rename = "enumitem")]
    EnumItem {
        #[serde(default, skip_serializing_if = "is_false")]
        optional: bool,
        #[serde(default, rename = "enum", skip_serializing_if = "Option::is_none")]
        enum_name: Option<String>,
    },
}

/// An argument as a check sees it: `net` makes these from what arrived.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Nil,
    Bool(bool),
    Number(f64),
    String(String),
    Vector3([f64; 3]),
    /// `class` is `None` for an Instance the player can't reach (it
    /// arrives as nil in Scripts).
    Instance {
        class: Option<String>,
    },
    Table {
        entries: usize,
    },
    EnumItem {
        enum_name: String,
        item: String,
    },
    /// Anything else a message can carry (a Color3).
    Other,
}

impl Arg {
    fn kind(&self) -> &'static str {
        match self {
            Arg::Nil => "nil",
            Arg::Bool(_) => "a boolean",
            Arg::Number(_) => "a number",
            Arg::String(_) => "a string",
            Arg::Vector3(_) => "a Vector3",
            Arg::Instance { class: None } => "nil",
            Arg::Instance { .. } => "an Instance",
            Arg::Table { .. } => "a table",
            Arg::EnumItem { .. } => "an EnumItem",
            Arg::Other => "another kind of value",
        }
    }

    fn is_nil(&self) -> bool {
        matches!(self, Arg::Nil | Arg::Instance { class: None })
    }
}

impl ArgSchema {
    fn optional(&self) -> bool {
        match self {
            ArgSchema::Any => true,
            ArgSchema::Boolean { optional }
            | ArgSchema::Number { optional, .. }
            | ArgSchema::String { optional, .. }
            | ArgSchema::Vector3 { optional, .. }
            | ArgSchema::Instance { optional, .. }
            | ArgSchema::Table { optional, .. }
            | ArgSchema::EnumItem { optional, .. } => *optional,
        }
    }

    fn kind(&self) -> &'static str {
        match self {
            ArgSchema::Any => "anything",
            ArgSchema::Boolean { .. } => "a boolean",
            ArgSchema::Number { .. } => "a number",
            ArgSchema::String { .. } => "a string",
            ArgSchema::Vector3 { .. } => "a Vector3",
            ArgSchema::Instance { .. } => "an Instance",
            ArgSchema::Table { .. } => "a table",
            ArgSchema::EnumItem { .. } => "an EnumItem",
        }
    }

    /// Why `arg` doesn't fit, if it doesn't.
    fn problem(&self, arg: &Arg) -> Option<String> {
        if matches!(self, ArgSchema::Any) || (arg.is_nil() && self.optional()) {
            return None;
        }
        let wrong = || Some(format!("must be {}, not {}", self.kind(), arg.kind()));
        match (self, arg) {
            (ArgSchema::Boolean { .. }, Arg::Bool(_)) => None,
            (
                ArgSchema::Number {
                    min, max, integer, ..
                },
                Arg::Number(n),
            ) => {
                if !n.is_finite() {
                    return Some(format!("must be a finite number, not {n}"));
                }
                if *integer && n.fract() != 0.0 {
                    return Some(format!("must be a whole number, not {n}"));
                }
                let low = min.unwrap_or(f64::NEG_INFINITY);
                let high = max.unwrap_or(f64::INFINITY);
                (*n < low || *n > high).then(|| match (min, max) {
                    (Some(min), Some(max)) => {
                        format!("must be a number from {min} to {max}, not {n}")
                    }
                    (Some(min), None) => format!("must be at least {min}, not {n}"),
                    (None, _) => format!("must be at most {high}, not {n}"),
                })
            }
            (
                ArgSchema::String {
                    max_length, one_of, ..
                },
                Arg::String(text),
            ) => {
                if let Some(most) = max_length
                    && text.len() > *most
                {
                    return Some(format!(
                        "must be at most {most} bytes long, not {}",
                        text.len()
                    ));
                }
                let allowed = one_of.as_ref()?;
                (!allowed.contains(text)).then(|| {
                    let shown: String = text.chars().take(32).collect();
                    format!("must be one of {}, not \"{shown}\"", allowed.join(", "))
                })
            }
            (ArgSchema::Vector3 { max_length, .. }, Arg::Vector3([x, y, z])) => {
                let length = x.hypot(*y).hypot(*z);
                if !length.is_finite() {
                    return Some("must be a finite Vector3".to_owned());
                }
                let most = (*max_length)?;
                (length > most).then(|| format!("must be at most {most} long, not {length:.3}"))
            }
            (ArgSchema::Instance { class, .. }, Arg::Instance { class: Some(found) }) => {
                let wanted = class.as_ref()?;
                (wanted != found).then(|| format!("must be a {wanted}, not a {found}"))
            }
            (ArgSchema::Table { max_entries, .. }, Arg::Table { entries }) => {
                let most = (*max_entries)?;
                (*entries > most)
                    .then(|| format!("must have at most {most} entries, not {entries}"))
            }
            (
                ArgSchema::EnumItem { enum_name, .. },
                Arg::EnumItem {
                    enum_name: found, ..
                },
            ) => {
                let wanted = enum_name.as_ref()?;
                (wanted != found).then(|| format!("must be a {wanted}, not a {found}"))
            }
            _ => wrong(),
        }
    }

    /// Why the schema itself can't be used, if it can't.
    fn invalid(&self) -> Option<String> {
        match self {
            ArgSchema::Number { min, max, .. } => {
                for bound in [min, max].into_iter().flatten() {
                    if !bound.is_finite() {
                        return Some(format!("min and max must be finite, not {bound}"));
                    }
                }
                match (min, max) {
                    (Some(min), Some(max)) if min > max => {
                        Some(format!("min ({min}) is more than max ({max})"))
                    }
                    _ => None,
                }
            }
            ArgSchema::Vector3 {
                max_length: Some(most),
                ..
            } if !(most.is_finite() && *most > 0.0) => {
                Some(format!("max_length must be more than 0, not {most}"))
            }
            _ => None,
        }
    }
}

impl EventSchema {
    /// Why `args` don't fit, if they don't.
    pub fn problem(&self, args: &[Arg]) -> Option<String> {
        if args.len() > self.args.len() {
            return Some(format!(
                "takes at most {} arguments, not {}",
                self.args.len(),
                args.len()
            ));
        }
        self.args.iter().enumerate().find_map(|(n, schema)| {
            let arg = args.get(n).unwrap_or(&Arg::Nil);
            schema
                .problem(arg)
                .map(|why| format!("argument {} {why}", n + 1))
        })
    }

    /// Why the schema can't be used, with the field it's in.
    pub(crate) fn invalid(&self) -> Option<(String, String)> {
        if self.args.len() > MOST_ARGS {
            return Some((
                "args".to_owned(),
                format!("lists at most {MOST_ARGS} arguments"),
            ));
        }
        if let Some(cooldown) = self.cooldown_seconds
            && !(cooldown.is_finite() && cooldown > 0.0 && cooldown <= MOST_COOLDOWN)
        {
            return Some((
                "cooldown_seconds".to_owned(),
                format!("must be more than 0 and at most {MOST_COOLDOWN}, not {cooldown}"),
            ));
        }
        self.args
            .iter()
            .enumerate()
            .find_map(|(n, arg)| arg.invalid().map(|why| (format!("args[{}]", n + 1), why)))
    }
}

/// Each player's cooldowns, by connection and event.
#[derive(Default)]
pub(crate) struct Cooldowns {
    /// Fires left, and when they were counted.
    buckets: BTreeMap<(u32, String), (f64, f64)>,
}

impl Cooldowns {
    /// Spends one fire of `path` by `connection` at `now`: false when
    /// there's none left.
    pub(crate) fn spend(&mut self, connection: u32, path: &str, cooldown: f64, now: f64) -> bool {
        let (left, at) = self
            .buckets
            .entry((connection, path.to_owned()))
            .or_insert((COOLDOWN_BURST, now));
        let refilled = (*left + (now - *at).max(0.0) / cooldown).min(COOLDOWN_BURST);
        *at = now;
        if refilled >= 1.0 {
            *left = refilled - 1.0;
            true
        } else {
            *left = refilled;
            false
        }
    }

    pub(crate) fn forget(&mut self, connection: u32) {
        self.buckets.retain(|(who, _), _| *who != connection);
    }
}
