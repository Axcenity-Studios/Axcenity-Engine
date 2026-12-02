//! Shield Phase 9: what the editor's Security section needs to edit a
//! game's `shield.json` without weakening it by accident.
//!
//! [`PolicyDraft`] holds the file as written and the policy it makes. A
//! [`Change`] writes one setting into the file and reads the whole file
//! back through [`Policy::parse`], so a change the policy refuses is an
//! error naming its field and nothing is kept; settings the section
//! doesn't show are left as they were. [`weakened`] says in words what
//! going from one policy to another turns off or loosens, so the editor
//! can ask before it saves one.

use serde_json::{Map, Value};

use crate::authority::{ArgSchema, CurrencyLimits, EventSchema};
use crate::hosting::ContentCheck;
use crate::policy::{
    FORMAT_VERSION, Penalty, Policy, PolicyError, Profile, Requirements, Step, Traffic,
};

/// A `shield.json` being edited: the file's own keys, and the policy they
/// make (always one [`Policy::parse`] accepted).
#[derive(Clone, Debug, PartialEq)]
pub struct PolicyDraft {
    file: Map<String, Value>,
    policy: Policy,
}

/// One setting the Security section changes. Each is written into the
/// file as the developer's own, over the profile's.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Profile(Profile),
    DryRun(bool),
    KickAfterFlags(u32),
    FlagWindowSeconds(f64),
    MostActionsPerMinute(u32),
    /// The whole enforcement ladder.
    Steps(Vec<Step>),
    SecureConnections(bool),
    VerifiedIdentity(bool),
    ServerMovedCharacters(bool),
    MatchingContent(ContentCheck),
    /// A NetworkEvent's or NetworkFunction's schema, by its full name;
    /// `None` takes it out (the event is accepted as before Shield).
    Event {
        name: String,
        schema: Option<EventSchema>,
    },
    /// A currency's limits; `None` takes it out.
    Currency {
        name: String,
        limits: Option<CurrencyLimits>,
    },
    ItemIdAttribute(Option<String>),
    /// Forget every setting of the developer's own, so the profile's
    /// apply (the profile and revision stay).
    UseProfileSettings,
}

/// Keys that say which policy this is rather than set anything.
const OWN_KEYS: [&str; 3] = ["format_version", "profile", "revision"];
/// Sections whose keys are each a setting of their own.
const SECTIONS: [&str; 6] = [
    "network",
    "movement",
    "hits",
    "enforcement",
    "evidence",
    "requirements",
];

impl Default for PolicyDraft {
    fn default() -> Self {
        PolicyDraft::new()
    }
}

impl PolicyDraft {
    /// A project with no `shield.json`: Standard.
    pub fn new() -> PolicyDraft {
        let mut file = Map::new();
        file.insert("format_version".to_owned(), FORMAT_VERSION.into());
        PolicyDraft {
            file,
            policy: Policy::standard(),
        }
    }

    /// A `shield.json`'s text, checked as a host would.
    pub fn read(text: &str) -> Result<PolicyDraft, PolicyError> {
        let policy = Policy::parse(text)?;
        let file = serde_json::from_str(text).map_err(|error| PolicyError::Json {
            line: error.line(),
            column: error.column(),
            message: error.to_string(),
        })?;
        Ok(PolicyDraft { file, policy })
    }

    /// The policy the file makes.
    pub fn policy(&self) -> &Policy {
        &self.policy
    }

    /// The file to save: the same keys every time, with a line end.
    pub fn text(&self) -> String {
        let mut text = serde_json::to_string_pretty(&self.file).expect("JSON values write");
        text.push('\n');
        text
    }

    /// The developer's own settings, over the profile's, as `section.key`
    /// (or the section, for `rules`, `events` and `ledger`).
    pub fn own_settings(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (key, value) in &self.file {
            if OWN_KEYS.contains(&key.as_str()) {
                continue;
            }
            match value {
                Value::Object(inner) if SECTIONS.contains(&key.as_str()) => {
                    out.extend(inner.keys().map(|inner| format!("{key}.{inner}")));
                }
                _ => out.push(key.clone()),
            }
        }
        out
    }

    /// The draft with `change` made, if the policy accepts it.
    pub fn change(&self, change: Change) -> Result<PolicyDraft, PolicyError> {
        let mut file = self.file.clone();
        match &change {
            Change::Profile(profile) => set(&mut file, &["profile"], Some(profile.name().into())),
            Change::DryRun(on) => set(&mut file, &["enforcement", "dry_run"], Some((*on).into())),
            Change::KickAfterFlags(flags) => set(
                &mut file,
                &["enforcement", "kick_after_flags"],
                Some((*flags).into()),
            ),
            Change::FlagWindowSeconds(seconds) => set(
                &mut file,
                &["enforcement", "flag_window_seconds"],
                Some(json(seconds)),
            ),
            Change::MostActionsPerMinute(most) => set(
                &mut file,
                &["enforcement", "most_actions_per_minute"],
                Some((*most).into()),
            ),
            Change::Steps(steps) => set(&mut file, &["enforcement", "steps"], Some(json(steps))),
            Change::SecureConnections(on) => set(
                &mut file,
                &["requirements", "secure_connections"],
                Some((*on).into()),
            ),
            Change::VerifiedIdentity(on) => set(
                &mut file,
                &["requirements", "verified_identity"],
                Some((*on).into()),
            ),
            Change::ServerMovedCharacters(on) => set(
                &mut file,
                &["requirements", "server_moved_characters"],
                Some((*on).into()),
            ),
            Change::MatchingContent(check) => set(
                &mut file,
                &["requirements", "matching_content"],
                Some(check.name().into()),
            ),
            Change::Event { name, schema } => {
                set(&mut file, &["events", name], schema.as_ref().map(json))
            }
            Change::Currency { name, limits } => set(
                &mut file,
                &["ledger", "currencies", name],
                limits.as_ref().map(json),
            ),
            Change::ItemIdAttribute(name) => set(
                &mut file,
                &["ledger", "item_id_attribute"],
                name.clone().map(Value::String),
            ),
            Change::UseProfileSettings => file.retain(|key, _| OWN_KEYS.contains(&key.as_str())),
        }
        file.entry("format_version")
            .or_insert_with(|| FORMAT_VERSION.into());
        let text = serde_json::to_string(&file).expect("JSON values write");
        let policy = Policy::parse(&text)?;
        Ok(PolicyDraft { file, policy })
    }
}

/// The section's plain data as JSON, which can't fail.
fn json(value: &impl serde::Serialize) -> Value {
    serde_json::to_value(value).expect("plain data")
}

/// Writes `value` at `path` in `map`, making the sections it needs; `None`
/// removes it, and a section it leaves empty.
fn set(map: &mut Map<String, Value>, path: &[&str], value: Option<Value>) {
    let Some((key, rest)) = path.split_first() else {
        return;
    };
    if rest.is_empty() {
        match value {
            Some(value) => {
                map.insert((*key).to_owned(), value);
            }
            None => {
                map.remove(*key);
            }
        }
        return;
    }
    if value.is_none() && !map.contains_key(*key) {
        return;
    }
    let entry = map.entry(*key).or_insert_with(|| Value::Object(Map::new()));
    if !entry.is_object() {
        *entry = Value::Object(Map::new());
    }
    let Value::Object(inner) = entry else {
        return;
    };
    set(inner, rest, value);
    if inner.is_empty() {
        map.remove(*key);
    }
}

impl Profile {
    /// What the profile does, in words, for the profile picker.
    pub fn about(self) -> &'static str {
        match self {
            Profile::Basic => {
                "Budgets and protocol checks only: players are flagged, but Shield never \
                 kicks or bans. For trusted games among friends."
            }
            Profile::Standard => {
                "What the engine did before Shield: budgets, movement checks, and a kick \
                 after five flags in a minute."
            }
            Profile::Enhanced => {
                "Standard, and refuses unsecured joins from outside the local network, notes \
                 players whose content isn't the server's, keeps owned parts out of walls, \
                 turns away addresses refused too often, warns at the second flag and caps \
                 the actions it takes a minute."
            }
            Profile::Strict => {
                "Enhanced, and refuses players whose identity nothing proved or whose content \
                 isn't the server's, moves characters on the server, and bans a proved player \
                 for a day at a high risk score."
            }
            Profile::Custom => {
                "Standard's numbers, changed by your own settings below and in shield.json."
            }
        }
    }
}

/// A step of the enforcement ladder in words: "warn at 2 flags".
pub fn step_in_words(step: &Step) -> String {
    let category = step
        .category
        .map(|category| format!("{category:?}").to_lowercase());
    let action = match step.action {
        Penalty::Warn => "warn".to_owned(),
        Penalty::Kick => "kick".to_owned(),
        Penalty::Restrict => format!(
            "restrict {} for {} s",
            category.as_deref().unwrap_or("everything"),
            number(step.seconds.unwrap_or(0.0))
        ),
        Penalty::Ban => match step.days {
            None => "ban for good".to_owned(),
            Some(1.0) => "ban for 1 day".to_owned(),
            Some(days) => format!("ban for {} days", number(days)),
        },
    };
    let flags = step.flags.map(|flags| {
        let kind = category
            .as_deref()
            .map_or(String::new(), |c| format!("{c} "));
        let plural = if flags == 1 { "" } else { "s" };
        format!("{flags} {kind}flag{plural}")
    });
    let score = step
        .score
        .map(|score| format!("a risk score of {}", number(score)));
    let when = match (flags, score) {
        (Some(flags), Some(score)) => format!("{flags} and {score}"),
        (Some(one), None) | (None, Some(one)) => one,
        (None, None) => "nothing".to_owned(),
    };
    format!("{action} at {when}")
}

/// A number as a person writes it: 10, 1.15.
fn number(value: f64) -> String {
    format!("{value}")
}

/// What going from `before` to `after` turns off or loosens, a sentence
/// each; empty when nothing is weaker. Tightening says nothing.
pub fn weakened(before: &Policy, after: &Policy) -> Vec<String> {
    let mut out = Vec::new();
    requirements_weakened(before, after, &mut out);
    enforcement_weakened(before, after, &mut out);
    movement_weakened(before, after, &mut out);
    for kind in Traffic::ALL {
        let (was, now) = (before.network.budget(kind), after.network.budget(kind));
        if now.per_second > was.per_second || now.burst > was.burst {
            out.push(format!(
                "Lets players send more {}: {}/s with bursts of {}, not {}/s and {}.",
                kind.key(),
                number(now.per_second),
                number(now.burst),
                number(was.per_second),
                number(was.burst)
            ));
        }
    }
    let (was, now) = (&before.hits, &after.hits);
    if now.tolerance > was.tolerance {
        out.push(format!(
            "Accepts hits further from the target: {} units, not {}.",
            number(now.tolerance),
            number(was.tolerance)
        ));
    }
    if now.max_rewind_seconds > was.max_rewind_seconds {
        out.push(format!(
            "Judges hits further back for laggy shooters: {} s, not {} s.",
            number(now.max_rewind_seconds),
            number(was.max_rewind_seconds)
        ));
    }
    let (was, now) = (&before.cool_off, &after.cool_off);
    if was.refusals > 0 {
        if now.refusals == 0 {
            out.push("Stops turning away addresses refused too often.".to_owned());
        } else if now.refusals > was.refusals
            || now.window_seconds < was.window_seconds
            || now.seconds < was.seconds
        {
            out.push(format!(
                "Is slower turning away addresses refused too often: {} refusals in {} s for \
                 {} s, not {} in {} s for {} s.",
                now.refusals,
                number(now.window_seconds),
                number(now.seconds),
                was.refusals,
                number(was.window_seconds),
                number(was.seconds)
            ));
        }
    }
    let rules = before.rules.keys().chain(after.rules.keys());
    let mut said = std::collections::BTreeSet::new();
    for name in rules {
        if !said.insert(name) {
            continue;
        }
        if before.rule_enabled(name) && !after.rule_enabled(name) {
            out.push(format!("Turns off the rule {name}."));
        } else if after.flag_every_seconds(name) > before.flag_every_seconds(name) {
            out.push(format!(
                "Lets the rule {name} flag less often: every {} s, not {} s.",
                number(after.flag_every_seconds(name)),
                number(before.flag_every_seconds(name))
            ));
        }
    }
    events_weakened(before, after, &mut out);
    ledger_weakened(before, after, &mut out);
    out
}

fn requirements_weakened(before: &Policy, after: &Policy, out: &mut Vec<String>) {
    let (was, now) = (&before.requirements, &after.requirements);
    let lost = Requirements {
        secure_connections: was.secure_connections && !now.secure_connections,
        verified_identity: was.verified_identity && !now.verified_identity,
        server_moved_characters: was.server_moved_characters && !now.server_moved_characters,
        // Refusing is stronger than noting, and noting than nothing:
        // what's lost is what `before` did that `after` doesn't.
        matching_content: if strength(now.matching_content) < strength(was.matching_content) {
            was.matching_content
        } else {
            ContentCheck::Off
        },
    };
    out.extend(
        lost.in_words()
            .into_iter()
            .map(|words| format!("Stops {words}.")),
    );
}

fn strength(check: ContentCheck) -> u8 {
    match check {
        ContentCheck::Off => 0,
        ContentCheck::Record => 1,
        ContentCheck::Require => 2,
    }
}

fn enforcement_weakened(before: &Policy, after: &Policy, out: &mut Vec<String>) {
    let (was, now) = (&before.enforcement, &after.enforcement);
    if now.dry_run && !was.dry_run {
        out.push(
            "Turns on dry run: Shield records what it would do and does nothing to players."
                .to_owned(),
        );
    }
    if was.kick_after_flags > 0 {
        if now.kick_after_flags == 0 {
            out.push(format!(
                "Stops kicking players flagged {} times in {} s.",
                was.kick_after_flags,
                number(was.flag_window_seconds)
            ));
        } else if now.kick_after_flags > was.kick_after_flags {
            out.push(format!(
                "Kicks only after {} flags, not {}.",
                now.kick_after_flags, was.kick_after_flags
            ));
        }
    }
    if now.flag_window_seconds < was.flag_window_seconds {
        out.push(format!(
            "Counts flags over {} s, not {} s.",
            number(now.flag_window_seconds),
            number(was.flag_window_seconds)
        ));
    }
    if was.most_actions_per_minute > 0 && now.most_actions_per_minute == 0 {
        out.push(format!(
            "Removes the cap on actions a minute (it was {}), so a broken rule could act on \
             every player.",
            was.most_actions_per_minute
        ));
    }
    for step in &was.steps {
        if !now.steps.iter().any(|new| covers(new, step)) {
            out.push(format!(
                "No longer takes the step \"{}\" (or takes it later or more lightly).",
                step_in_words(step)
            ));
        }
    }
}

/// Whether `new` does at least what `old` did, at least as soon: the same
/// action on the same category, no condition `old` didn't have, each one
/// reached no later, and lasting no less.
fn covers(new: &Step, old: &Step) -> bool {
    fn sooner<T: PartialOrd>(new: Option<T>, old: Option<T>) -> bool {
        match (new, old) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(new), Some(old)) => new <= old,
        }
    }
    let lasts = match (new.days, old.days) {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(new), Some(old)) => new >= old,
    };
    new.action == old.action
        && new.category == old.category
        && sooner(new.flags, old.flags)
        && sooner(new.score, old.score)
        && new.seconds.unwrap_or(0.0) >= old.seconds.unwrap_or(0.0)
        && lasts
}

fn movement_weakened(before: &Policy, after: &Policy, out: &mut Vec<String>) {
    let (was, now) = (&before.movement, &after.movement);
    let mut more = |raised: bool, what: &str, now: f64, was: f64| {
        if raised {
            out.push(format!("{what}: {}, not {}.", number(now), number(was)));
        }
    };
    more(
        now.speed_tolerance > was.speed_tolerance,
        "Lets characters go faster before a move is refused (speed tolerance)",
        now.speed_tolerance,
        was.speed_tolerance,
    );
    more(
        now.teleport_distance > was.teleport_distance,
        "Lets characters move further in one update (teleport distance)",
        now.teleport_distance,
        was.teleport_distance,
    );
    more(
        now.owned_part_speed > was.owned_part_speed,
        "Lets owned parts go faster (units a second)",
        now.owned_part_speed,
        was.owned_part_speed,
    );
    more(
        now.strikes > was.strikes,
        "Waits for more refused moves before flagging (strikes)",
        f64::from(now.strikes),
        f64::from(was.strikes),
    );
    more(
        now.strikes_back_per_second > was.strikes_back_per_second,
        "Forgives refused moves faster (strikes back a second)",
        now.strikes_back_per_second,
        was.strikes_back_per_second,
    );
    if was.owned_part_walls && !now.owned_part_walls {
        out.push("Lets owned parts go through anchored parts and Terrain.".to_owned());
    }
}

fn events_weakened(before: &Policy, after: &Policy, out: &mut Vec<String>) {
    for (name, was) in &before.events {
        let Some(now) = after.events.get(name) else {
            out.push(format!(
                "Stops checking what {name} sends and how often: it's accepted as before Shield."
            ));
            continue;
        };
        if let Some(cooldown) = was.cooldown_seconds {
            match now.cooldown_seconds {
                None => out.push(format!("Lets {name} be fired as often as players like.")),
                Some(new) if new < cooldown => out.push(format!(
                    "Lets {name} be fired more often: every {} s, not {} s.",
                    number(new),
                    number(cooldown)
                )),
                Some(_) => {}
            }
        }
        // Fewer arguments are stricter; more, or different ones, may not
        // be.
        let common = was.args.len().min(now.args.len());
        if now.args.len() > was.args.len() || was.args[..common] != now.args[..common] {
            out.push(format!(
                "Accepts other arguments for {name}: check they're still as strict."
            ));
        }
    }
}

fn ledger_weakened(before: &Policy, after: &Policy, out: &mut Vec<String>) {
    let (was, now) = (&before.ledger, &after.ledger);
    for (name, limits) in &was.currencies {
        let Some(new) = now.currencies.get(name) else {
            out.push(format!("Stops checking the currency {name}."));
            continue;
        };
        let looser = |old: Option<f64>, new: Option<f64>| match (old, new) {
            (None, _) => false,
            (Some(_), None) => true,
            (Some(old), Some(new)) => new > old,
        };
        if looser(limits.max_gain_per_minute, new.max_gain_per_minute) {
            out.push(format!("Lets {name} grow faster a minute."));
        }
        if looser(limits.max, new.max) {
            out.push(format!("Lets {name} go higher."));
        }
    }
    match (&was.item_id_attribute, &now.item_id_attribute) {
        (Some(old), None) => out.push(format!(
            "Stops looking for copies of items (by their {old} attribute)."
        )),
        (Some(old), Some(new)) if old != new => out.push(format!(
            "Looks for copies of items by their {new} attribute, not {old}."
        )),
        _ => {}
    }
    if now.starting_seconds > was.starting_seconds {
        out.push(format!(
            "Takes any first gain as a starting balance for {} s, not {} s.",
            number(now.starting_seconds),
            number(was.starting_seconds)
        ));
    }
}

/// The argument kinds as the Security section types them.
const ARG_KINDS: [&str; 8] = [
    "any", "boolean", "number", "string", "vector3", "instance", "table", "enumitem",
];

/// An argument's kind, as typed.
fn arg_kind(arg: &ArgSchema) -> &'static str {
    match arg {
        ArgSchema::Any => "any",
        ArgSchema::Boolean { .. } => "boolean",
        ArgSchema::Number { .. } => "number",
        ArgSchema::String { .. } => "string",
        ArgSchema::Vector3 { .. } => "vector3",
        ArgSchema::Instance { .. } => "instance",
        ArgSchema::Table { .. } => "table",
        ArgSchema::EnumItem { .. } => "enumitem",
    }
}

fn arg_optional(arg: &ArgSchema) -> bool {
    match arg {
        ArgSchema::Any => false,
        ArgSchema::Boolean { optional }
        | ArgSchema::Number { optional, .. }
        | ArgSchema::String { optional, .. }
        | ArgSchema::Vector3 { optional, .. }
        | ArgSchema::Instance { optional, .. }
        | ArgSchema::Table { optional, .. }
        | ArgSchema::EnumItem { optional, .. } => *optional,
    }
}

/// An event's arguments as the section shows them: "number, string?" (`?`
/// lets one be nil or left out). Limits (a number's range, a string's
/// length) aren't shown; they stay in `shield.json`.
pub fn args_in_words(args: &[ArgSchema]) -> String {
    args.iter()
        .map(|arg| {
            let optional = if arg_optional(arg) { "?" } else { "" };
            format!("{}{optional}", arg_kind(arg))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The arguments typed as `text` ("number, string?"), each keeping its
/// limits from `old` while its kind stays the same; one of a new kind
/// starts with none.
pub fn args_from_words(text: &str, old: &[ArgSchema]) -> Result<Vec<ArgSchema>, String> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    text.split(',')
        .enumerate()
        .map(|(i, word)| {
            let word = word.trim().to_lowercase();
            let (kind, optional) = match word.strip_suffix('?') {
                Some(kind) => (kind.trim_end(), true),
                None => (word.as_str(), false),
            };
            if kind.is_empty() {
                return Err(format!("argument {} has no kind", i + 1));
            }
            if let Some(old) = old.get(i).filter(|old| arg_kind(old) == kind) {
                let mut arg = old.clone();
                set_optional(&mut arg, optional);
                return Ok(arg);
            }
            let arg = match kind {
                "any" => ArgSchema::Any,
                "boolean" => ArgSchema::Boolean { optional },
                "number" => ArgSchema::Number {
                    optional,
                    min: None,
                    max: None,
                    integer: false,
                },
                "string" => ArgSchema::String {
                    optional,
                    max_length: None,
                    one_of: None,
                },
                "vector3" => ArgSchema::Vector3 {
                    optional,
                    max_length: None,
                },
                "instance" => ArgSchema::Instance {
                    optional,
                    class: None,
                },
                "table" => ArgSchema::Table {
                    optional,
                    max_entries: None,
                },
                "enumitem" => ArgSchema::EnumItem {
                    optional,
                    enum_name: None,
                },
                other => {
                    return Err(format!(
                        "argument {} is \"{other}\"; the kinds are {}",
                        i + 1,
                        ARG_KINDS.join(", ")
                    ));
                }
            };
            Ok(arg)
        })
        .collect()
}

fn set_optional(arg: &mut ArgSchema, on: bool) {
    match arg {
        ArgSchema::Any => {}
        ArgSchema::Boolean { optional }
        | ArgSchema::Number { optional, .. }
        | ArgSchema::String { optional, .. }
        | ArgSchema::Vector3 { optional, .. }
        | ArgSchema::Instance { optional, .. }
        | ArgSchema::Table { optional, .. }
        | ArgSchema::EnumItem { optional, .. } => *optional = on,
    }
}
