//! A game's security policy: a profile, and the developer's changes to it,
//! from `shield.json` at the project's root (packed with the game, so the
//! dedicated server and a player hosting read the same file). Numbers in
//! it aren't secrets: a cheat can't do more for knowing them.
//!
//! ```json
//! {
//!   "format_version": 1,
//!   "profile": "Standard",
//!   "revision": 3,
//!   "network": { "budgets": { "chat": { "per_second": 4, "burst": 12 } } },
//!   "movement": { "teleport_distance": 30, "owned_part_walls": true },
//!   "enforcement": { "kick_after_flags": 5, "flag_window_seconds": 60,
//!                    "steps": [{ "flags": 2, "action": "warn" }] },
//!   "evidence": { "keep_events": 1000, "retention_days": 14 },
//!   "events": { "SharedStorage.Shop.Buy": { "args": [{ "type": "string" }] } },
//!   "ledger": { "currencies": { "Coins": { "max_gain_per_minute": 600 } } },
//!   "rules": { "game.dash": { "enabled": false } }
//! }
//! ```
//!
//! Every field but `format_version` may be left out (the profile's value
//! stays). A misspelt field, an unknown profile or a value out of range is
//! an error, never a silent default: a typo shouldn't quietly weaken a game.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::abuse::CoolOffPolicy;
use crate::authority::{CurrencyLimits, EventSchema};
use crate::event::check_rule_name;

/// The policy file at a project's root.
pub const POLICY_FILE: &str = "shield.json";
/// The newest `format_version` this engine reads.
pub const FORMAT_VERSION: u32 = 1;
/// The most events a Shield keeps in memory.
pub const MOST_KEPT_EVENTS: usize = 1_000_000;
/// The longest a policy may ask events to be kept, in days.
pub const MOST_RETENTION_DAYS: u32 = 3650;
/// The largest budget number: far beyond any link.
const MOST_BUDGET: f64 = 1e12;
/// The largest speed or distance in a movement setting, in units (a
/// second): far beyond any game's.
const MOST_DISTANCE: f64 = 10_000.0;
const MOST_PART_SPEED: f64 = 100_000.0;
const MOST_STRIKES: u32 = 10_000;

/// A starting point for a policy. A developer's own settings always win
/// over the profile's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Profile {
    /// Budgets and protocol checks only: nothing kicks.
    Basic,
    /// What the engine did before Shield.
    #[default]
    Standard,
    /// Standard, with owned parts kept out of walls, and unsecured joins
    /// refused (from Phase 3).
    Enhanced,
    /// Enhanced, and unverified players refused and server-moved
    /// characters required (from Phase 3).
    Strict,
    /// Standard's numbers, changed by the developer.
    Custom,
}

impl Profile {
    pub const ALL: [Profile; 5] = [
        Profile::Basic,
        Profile::Standard,
        Profile::Enhanced,
        Profile::Strict,
        Profile::Custom,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Profile::Basic => "Basic",
            Profile::Standard => "Standard",
            Profile::Enhanced => "Enhanced",
            Profile::Strict => "Strict",
            Profile::Custom => "Custom",
        }
    }

    pub fn from_name(name: &str) -> Option<Profile> {
        Profile::ALL
            .into_iter()
            .find(|profile| profile.name() == name)
    }
}

impl fmt::Display for Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// What a player's device sends, each with a budget (multiplayer
/// readiness MP3; `net::limits` keeps the buckets).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Traffic {
    /// Every byte, on both channels.
    Bytes,
    /// NetworkEvent and NetworkFunction messages, and Ability activations.
    Remote,
    /// Chat messages.
    Chat,
    /// Game Console command lines.
    Console,
    /// `StreamAround` requests.
    Stream,
    /// Packets on the unreliable channel: motion of its character and the
    /// parts it owns.
    Datagram,
}

impl Traffic {
    pub const ALL: [Traffic; 6] = [
        Traffic::Bytes,
        Traffic::Remote,
        Traffic::Chat,
        Traffic::Console,
        Traffic::Stream,
        Traffic::Datagram,
    ];

    /// Why the player is flagged when it's over: what a script's
    /// `PlayerFlagged` handler gets.
    pub fn reason(self) -> &'static str {
        match self {
            Traffic::Bytes => "sent more data than a game client does",
            Traffic::Remote => "fired remote events faster than a game client does",
            Traffic::Chat => "sent chat messages too fast",
            Traffic::Console => "sent console commands too fast",
            Traffic::Stream => "asked for parts of the world too fast",
            Traffic::Datagram => "sent motion faster than a game client does",
        }
    }

    /// Its name in `shield.json` and in rule names (`net.rate.chat`).
    pub fn key(self) -> &'static str {
        match self {
            Traffic::Bytes => "bytes",
            Traffic::Remote => "remote",
            Traffic::Chat => "chat",
            Traffic::Console => "console",
            Traffic::Stream => "stream",
            Traffic::Datagram => "datagram",
        }
    }
}

/// How much of one kind a player may send: a token bucket that holds up
/// to `burst` and refills at `per_second`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub per_second: f64,
    pub burst: f64,
}

impl Budget {
    pub const fn new(per_second: f64, burst: f64) -> Budget {
        Budget { per_second, burst }
    }
}

/// Each kind of traffic's budget.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NetworkPolicy {
    pub bytes: Budget,
    pub remote: Budget,
    pub chat: Budget,
    pub console: Budget,
    pub stream: Budget,
    pub datagram: Budget,
}

impl NetworkPolicy {
    /// MP3a's budgets, with what a game client sends for comparison.
    pub const STANDARD: NetworkPolicy = NetworkPolicy {
        // A walking player sends about 13 KB/s (MP1's bots); remote calls
        // with tables of data can add a lot more for a moment.
        bytes: Budget::new(256.0 * 1024.0, 1024.0 * 1024.0),
        // A game that fires on every frame and every input stays well under.
        remote: Budget::new(240.0, 600.0),
        // Typed by a person.
        chat: Budget::new(2.0, 8.0),
        console: Budget::new(5.0, 20.0),
        // One per teleport or camera jump in a streaming game.
        stream: Budget::new(10.0, 30.0),
        // One own-character packet and one owned-parts packet a frame.
        datagram: Budget::new(180.0, 360.0),
    };

    pub fn budget(&self, kind: Traffic) -> Budget {
        match kind {
            Traffic::Bytes => self.bytes,
            Traffic::Remote => self.remote,
            Traffic::Chat => self.chat,
            Traffic::Console => self.console,
            Traffic::Stream => self.stream,
            Traffic::Datagram => self.datagram,
        }
    }

    fn budget_mut(&mut self, kind: Traffic) -> &mut Budget {
        match kind {
            Traffic::Bytes => &mut self.bytes,
            Traffic::Remote => &mut self.remote,
            Traffic::Chat => &mut self.chat,
            Traffic::Console => &mut self.console,
            Traffic::Stream => &mut self.stream,
            Traffic::Datagram => &mut self.datagram,
        }
    }
}

impl Default for NetworkPolicy {
    fn default() -> Self {
        NetworkPolicy::STANDARD
    }
}

/// How the server checks where a player's device says its character and
/// the parts it owns went (Phase 66, MP3b; `net::ownership` and
/// `net::movement`). A refused move is put back; strikes decide when
/// refusals flag the player.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MovementPolicy {
    /// How much faster than its speed a character may seem to go, for
    /// packets that arrive bunched together (1 to 4).
    pub speed_tolerance: f64,
    /// The furthest a character goes across or up in one update, in
    /// units; falling doesn't count.
    pub teleport_distance: f64,
    /// How fast a part a device owns may go across or up, in units a
    /// second.
    pub owned_part_speed: f64,
    /// Whether an owned part may not go through anchored parts and
    /// Terrain, as a character may not.
    pub owned_part_walls: bool,
    /// Refused moves before the player is flagged.
    pub strikes: u32,
    /// Strikes forgiven each second.
    pub strikes_back_per_second: f64,
}

impl MovementPolicy {
    /// The engine's numbers before Shield: a lag spike's round trip of
    /// refusals (18 at 300 ms) is forgiven, a cheat going twice as fast as
    /// it may is flagged within seconds.
    pub const STANDARD: MovementPolicy = MovementPolicy {
        speed_tolerance: 1.15,
        teleport_distance: 30.0,
        owned_part_speed: 400.0,
        owned_part_walls: false,
        strikes: 40,
        strikes_back_per_second: 4.0,
    };
}

impl Default for MovementPolicy {
    fn default() -> Self {
        MovementPolicy::STANDARD
    }
}

/// How claimed hits are judged (Phase 2b): against where the target was
/// as the shooter's device showed it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HitPolicy {
    /// The furthest back a hit is judged, in seconds: a device further
    /// behind than this (a round trip of about 0.8 s) has its hits judged
    /// as if it were this far.
    pub max_rewind_seconds: f64,
    /// Units a hit may be from the target's edge: rounding, and the frame
    /// between two recorded positions.
    pub tolerance: f64,
}

impl Default for HitPolicy {
    fn default() -> Self {
        HitPolicy {
            max_rewind_seconds: 0.5,
            tolerance: 2.0,
        }
    }
}

/// The longest `ledger.starting_seconds`.
const MOST_STARTING_SECONDS: f64 = 300.0;
/// The longest currency or attribute name.
const MOST_NAME: usize = 100;

/// The game's currencies and items (Phase 2c): how its Scripts may change
/// what players have. Empty (Standard) checks nothing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LedgerPolicy {
    /// Each currency's limits, by name: a Player attribute of that name,
    /// or a Value object of that name in the Player's `scoreboard` (or
    /// `leaderstats`) Folder.
    #[serde(default)]
    pub currencies: BTreeMap<String, CurrencyLimits>,
    /// The attribute that gives each item its own id (a serial number,
    /// not its kind): two items players hold with the same id are a copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_id_attribute: Option<String>,
    /// Seconds after a player's balance first shows in which its first
    /// gain, however large, is its starting balance (their save loading),
    /// within `max`. Later gains count against the rate.
    #[serde(default = "LedgerPolicy::default_starting_seconds")]
    pub starting_seconds: f64,
}

impl LedgerPolicy {
    fn default_starting_seconds() -> f64 {
        10.0
    }
}

impl Default for LedgerPolicy {
    fn default() -> Self {
        LedgerPolicy {
            currencies: BTreeMap::new(),
            item_id_attribute: None,
            starting_seconds: LedgerPolicy::default_starting_seconds(),
        }
    }
}

/// When flags turn into a kick (MP3's rule), and the game's enforcement
/// ladder (Phase 6).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnforcementPolicy {
    /// A player flagged this many times within the window is kicked; 0
    /// never kicks (scripts still hear every flag).
    pub kick_after_flags: u32,
    pub flag_window_seconds: f64,
    /// More steps, each taken once a window when its flags or score are
    /// reached; the strongest due one is taken (Phase 6). None in
    /// Standard.
    pub steps: Vec<Step>,
    /// Record what would have been done, and do nothing.
    pub dry_run: bool,
    /// The most actions Shield takes a minute, for every player together;
    /// past it, it stops and says so (a broken rule can't empty a server).
    /// 0 has no cap, as before Shield.
    pub most_actions_per_minute: u32,
}

impl Default for EnforcementPolicy {
    fn default() -> Self {
        EnforcementPolicy {
            kick_after_flags: 5,
            flag_window_seconds: 60.0,
            steps: Vec::new(),
            dry_run: false,
            most_actions_per_minute: 0,
        }
    }
}

/// What an enforcement step does, weakest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Penalty {
    /// Tell the player (a system line in their chat).
    Warn,
    /// Refuse what they send in one category for a while: movement (their
    /// character is held where the server has it) or network (their
    /// NetworkEvents and NetworkFunctions are dropped).
    Restrict,
    /// Take them out of the game.
    Kick,
    /// Kick them and turn them away when they come back: for `days`, or
    /// for good. Only a proved identity can be banned; anyone else is
    /// kicked.
    Ban,
}

impl Penalty {
    pub fn name(self) -> &'static str {
        match self {
            Penalty::Warn => "warn",
            Penalty::Restrict => "restrict",
            Penalty::Kick => "kick",
            Penalty::Ban => "ban",
        }
    }
}

/// One step of a game's enforcement ladder (`enforcement.steps`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// Flags within `flag_window_seconds` (of `category`, when given)
    /// that take this step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flags: Option<u32>,
    /// The risk score that takes this step. With `flags`, both must be
    /// reached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    /// Only flags of this category count, and only one of them takes the
    /// step. A restriction applies to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<crate::event::Category>,
    pub action: Penalty,
    /// How long a restriction lasts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    /// How long a ban lasts; left out, for good.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days: Option<f64>,
    /// What a warning tells the player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl Step {
    /// Why this step can't be used, with the field it's in.
    fn invalid(&self) -> Option<(&'static str, String)> {
        use crate::event::Category;
        if self.flags.is_none() && self.score.is_none() {
            return Some(("", "needs flags, a score, or both".to_owned()));
        }
        if let Some(flags) = self.flags
            && !(1..=MOST_STRIKES).contains(&flags)
        {
            return Some(("flags", format!("must be 1 to {MOST_STRIKES}, not {flags}")));
        }
        if let Some(score) = self.score
            && !(score.is_finite() && score > 0.0 && score <= MOST_SCORE)
        {
            return Some((
                "score",
                format!("must be more than 0 and at most {MOST_SCORE}, not {score}"),
            ));
        }
        if self.category == Some(Category::Shield) {
            return Some((
                "category",
                "Shield's own notes never count against a player".to_owned(),
            ));
        }
        match (self.action, self.seconds) {
            (Penalty::Restrict, None) => {
                return Some((
                    "seconds",
                    "a restriction needs how long it lasts".to_owned(),
                ));
            }
            (Penalty::Restrict, Some(seconds))
                if !(seconds.is_finite() && (1.0..=MOST_RESTRICT_SECONDS).contains(&seconds)) =>
            {
                return Some((
                    "seconds",
                    format!("must be 1 to {MOST_RESTRICT_SECONDS} (a day), not {seconds}"),
                ));
            }
            (Penalty::Restrict, Some(_)) => {}
            (_, Some(_)) => {
                return Some(("seconds", "only a restrict step lasts seconds".to_owned()));
            }
            (_, None) => {}
        }
        if self.action == Penalty::Restrict
            && !matches!(self.category, Some(Category::Movement | Category::Network))
        {
            return Some((
                "category",
                "a restriction is of movement or network".to_owned(),
            ));
        }
        match (self.action, self.days) {
            (Penalty::Ban, Some(days))
                if !(days.is_finite() && days > 0.0 && days <= MOST_BAN_DAYS) =>
            {
                return Some((
                    "days",
                    format!(
                        "must be more than 0 and at most {MOST_BAN_DAYS}, not {days} (leave it out for good)"
                    ),
                ));
            }
            (Penalty::Ban, _) | (_, None) => {}
            (_, Some(_)) => return Some(("days", "only a ban step lasts days".to_owned())),
        }
        match (self.action, &self.message) {
            (Penalty::Warn, Some(message)) if !fine_message(message) => Some((
                "message",
                format!(
                    "must be 1 to {MOST_MESSAGE} characters on one line, not {} characters",
                    message.chars().count()
                ),
            )),
            (Penalty::Warn, _) | (_, None) => None,
            (_, Some(_)) => Some(("message", "only a warn step has a message".to_owned())),
        }
    }
}

/// Whether `text` can be shown to a player as a warning.
pub(crate) fn fine_message(text: &str) -> bool {
    let count = text.trim().chars().count();
    (1..=MOST_MESSAGE).contains(&count) && !text.chars().any(char::is_control)
}

/// The most steps a ladder has.
pub const MOST_STEPS: usize = 32;
/// The highest score a step may wait for.
const MOST_SCORE: f64 = 1_000_000.0;
/// The longest a restriction lasts: a day.
pub const MOST_RESTRICT_SECONDS: f64 = 86_400.0;
/// The longest ban with an end: ten years.
pub const MOST_BAN_DAYS: f64 = 3650.0;
/// The longest warning.
pub(crate) const MOST_MESSAGE: usize = 200;
/// The highest `most_actions_per_minute`.
const MOST_ACTIONS_PER_MINUTE: u32 = 10_000;

/// What Shield keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidencePolicy {
    /// Events kept in memory, newest first.
    pub keep_events: usize,
    /// Days a written event is kept before it may be deleted.
    pub retention_days: u32,
}

impl Default for EvidencePolicy {
    fn default() -> Self {
        EvidencePolicy {
            keep_events: 1000,
            retention_days: 14,
        }
    }
}

/// What a session must have before players may join (enforced since
/// Phase 3: [`Requirements::check_join`](crate::hosting)).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Requirements {
    /// Refuse unsecured joins from outside the local network.
    pub secure_connections: bool,
    /// Refuse players whose identity nothing proved.
    pub verified_identity: bool,
    /// Require `Players.CharacterAuthority = "Server"`.
    pub server_moved_characters: bool,
    /// What to do about a player whose game content isn't the host's
    /// (Phase 7): nothing, keep it as evidence, or refuse them.
    pub matching_content: crate::hosting::ContentCheck,
}

/// One rule's setting.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleSetting {
    /// Whether a registered rule runs (on unless the file says).
    #[serde(default = "RuleSetting::on")]
    pub enabled: bool,
    /// The least time between two flags for the same reason, in seconds
    /// ([`DEFAULT_FLAG_EVERY_SECONDS`] when left out; Phase 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flag_every_seconds: Option<f64>,
}

impl RuleSetting {
    fn on() -> bool {
        true
    }
}

impl Default for RuleSetting {
    fn default() -> Self {
        RuleSetting {
            enabled: true,
            flag_every_seconds: None,
        }
    }
}

/// Seconds between two flags for the same reason unless a rule's setting
/// says: what hosts did before Shield.
pub const DEFAULT_FLAG_EVERY_SECONDS: f64 = 1.0;
/// The least a rule's `flag_every_seconds` may be.
pub const LEAST_FLAG_EVERY_SECONDS: f64 = 0.05;
/// The most a rule's `flag_every_seconds` may be: an hour.
pub const MOST_FLAG_EVERY_SECONDS: f64 = 3600.0;

/// A game's security policy, checked when made.
#[derive(Clone, Debug, PartialEq)]
pub struct Policy {
    pub profile: Profile,
    /// The developer's own number for this version of their policy,
    /// recorded on every event (0 when they gave none).
    pub revision: u32,
    pub network: NetworkPolicy,
    pub movement: MovementPolicy,
    pub hits: HitPolicy,
    pub enforcement: EnforcementPolicy,
    pub evidence: EvidencePolicy,
    pub requirements: Requirements,
    /// Settings for rules by name; a rule not named is on.
    pub rules: BTreeMap<String, RuleSetting>,
    /// NetworkEvent and NetworkFunction schemas, by the remote's full
    /// name (`SharedStorage.Shop.Buy`). One not named is accepted as
    /// before (Phase 2b).
    pub events: BTreeMap<String, EventSchema>,
    /// Currencies and items (Phase 2c).
    pub ledger: LedgerPolicy,
    /// When an address refused too often is turned away (Phase 4;
    /// `network.cool_off` in the file).
    pub cool_off: CoolOffPolicy,
}

impl Default for Policy {
    fn default() -> Self {
        Policy::standard()
    }
}

/// Why a policy can't be used.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum PolicyError {
    #[error("couldn't read `{path}`: {message}")]
    Read { path: String, message: String },
    #[error("`shield.json` isn't valid at line {line}, column {column}: {message}")]
    Json {
        line: usize,
        column: usize,
        message: String,
    },
    #[error(
        "`shield.json` has format_version {found}, which is newer than this engine reads ({supported}); update Axcenity"
    )]
    TooNew { found: u32, supported: u32 },
    #[error(
        "`shield.json` names the profile \"{0}\"; the profiles are Basic, Standard, Enhanced, Strict and Custom"
    )]
    UnknownProfile(String),
    #[error("`shield.json`'s {field}: {message}")]
    Invalid { field: String, message: String },
}

fn invalid(field: impl Into<String>, message: impl Into<String>) -> PolicyError {
    PolicyError::Invalid {
        field: field.into(),
        message: message.into(),
    }
}

impl Policy {
    /// The Standard profile: what the engine did before Shield.
    pub fn standard() -> Policy {
        Policy::profile(Profile::Standard)
    }

    /// A profile's policy, before any change of the developer's.
    pub fn profile(profile: Profile) -> Policy {
        let mut policy = Policy {
            profile,
            revision: 0,
            network: NetworkPolicy::STANDARD,
            movement: MovementPolicy::STANDARD,
            hits: HitPolicy::default(),
            enforcement: EnforcementPolicy::default(),
            evidence: EvidencePolicy::default(),
            requirements: Requirements::default(),
            rules: BTreeMap::new(),
            events: BTreeMap::new(),
            ledger: LedgerPolicy::default(),
            cool_off: CoolOffPolicy::OFF,
        };
        match profile {
            Profile::Standard | Profile::Custom => {}
            Profile::Basic => policy.enforcement.kick_after_flags = 0,
            Profile::Enhanced => {
                policy.requirements.secure_connections = true;
                policy.requirements.matching_content = crate::hosting::ContentCheck::Record;
                policy.movement.owned_part_walls = true;
                policy.cool_off = CoolOffPolicy::GUARDED;
                policy.enforcement.steps = vec![warning_step()];
                policy.enforcement.most_actions_per_minute = GUARDED_ACTIONS_PER_MINUTE;
            }
            Profile::Strict => {
                policy.movement.owned_part_walls = true;
                policy.cool_off = CoolOffPolicy::GUARDED;
                // Warned at the second flag; a day's ban for a proved
                // player whose score reaches two kicks' worth of flags
                // within minutes (ten Medium flags weigh 15).
                policy.enforcement.steps = vec![
                    warning_step(),
                    Step {
                        flags: None,
                        score: Some(15.0),
                        category: None,
                        action: Penalty::Ban,
                        seconds: None,
                        days: Some(1.0),
                        message: None,
                    },
                ];
                policy.enforcement.most_actions_per_minute = GUARDED_ACTIONS_PER_MINUTE;
                policy.requirements = Requirements {
                    secure_connections: true,
                    verified_identity: true,
                    server_moved_characters: true,
                    matching_content: crate::hosting::ContentCheck::Require,
                };
            }
        }
        policy
    }

    /// The policy in `folder`'s `shield.json`, or Standard when there's
    /// none.
    pub fn load(folder: &Path) -> Result<Policy, PolicyError> {
        let path = folder.join(POLICY_FILE);
        match axcenity_platform::fs::read_to_string(&path) {
            Ok(text) => Policy::parse(&text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Policy::standard()),
            Err(error) => Err(PolicyError::Read {
                path: path.display().to_string(),
                message: error.to_string(),
            }),
        }
    }

    /// Reads and checks a `shield.json`.
    pub fn parse(text: &str) -> Result<Policy, PolicyError> {
        let file: PolicyFile = serde_json::from_str(text).map_err(|error| PolicyError::Json {
            line: error.line(),
            column: error.column(),
            message: error.to_string(),
        })?;
        file.into_policy()
    }

    /// The policy as a `shield.json` that reads back the same: every
    /// value written out, so the file says exactly what applies.
    pub fn to_json(&self) -> String {
        let budgets = Traffic::ALL
            .into_iter()
            .map(|kind| (kind.key().to_owned(), self.network.budget(kind)))
            .collect();
        let file = PolicyFile {
            format_version: FORMAT_VERSION,
            profile: Some(self.profile.name().to_owned()),
            revision: Some(self.revision),
            network: Some(NetworkFile {
                budgets: Some(budgets),
                cool_off: Some(CoolOffFile {
                    refusals: Some(self.cool_off.refusals),
                    window_seconds: Some(self.cool_off.window_seconds),
                    seconds: Some(self.cool_off.seconds),
                }),
            }),
            movement: Some(MovementFile {
                speed_tolerance: Some(self.movement.speed_tolerance),
                teleport_distance: Some(self.movement.teleport_distance),
                owned_part_speed: Some(self.movement.owned_part_speed),
                owned_part_walls: Some(self.movement.owned_part_walls),
                strikes: Some(self.movement.strikes),
                strikes_back_per_second: Some(self.movement.strikes_back_per_second),
            }),
            hits: Some(HitFile {
                max_rewind_seconds: Some(self.hits.max_rewind_seconds),
                tolerance: Some(self.hits.tolerance),
            }),
            enforcement: Some(EnforcementFile {
                kick_after_flags: Some(self.enforcement.kick_after_flags),
                flag_window_seconds: Some(self.enforcement.flag_window_seconds),
                steps: Some(
                    self.enforcement
                        .steps
                        .iter()
                        .map(|step| serde_json::to_value(step).expect("a step is plain data"))
                        .collect(),
                ),
                dry_run: Some(self.enforcement.dry_run),
                most_actions_per_minute: Some(self.enforcement.most_actions_per_minute),
            }),
            evidence: Some(EvidenceFile {
                keep_events: Some(self.evidence.keep_events),
                retention_days: Some(self.evidence.retention_days),
            }),
            requirements: Some(RequirementsFile {
                secure_connections: Some(self.requirements.secure_connections),
                verified_identity: Some(self.requirements.verified_identity),
                server_moved_characters: Some(self.requirements.server_moved_characters),
                matching_content: Some(self.requirements.matching_content.name().to_owned()),
            }),
            rules: Some(self.rules.clone()),
            events: (!self.events.is_empty()).then(|| {
                self.events
                    .iter()
                    .map(|(path, schema)| {
                        let value = serde_json::to_value(schema).expect("a schema is plain data");
                        (path.clone(), value)
                    })
                    .collect()
            }),
            ledger: Some(self.ledger.clone()),
        };
        let mut text = serde_json::to_string_pretty(&file).expect("a policy is plain data");
        text.push('\n');
        text
    }

    /// Whether rule `name` runs.
    pub fn rule_enabled(&self, name: &str) -> bool {
        self.rules.get(name).is_none_or(|setting| setting.enabled)
    }

    /// The least time between two flags rule `name` raises for the same
    /// reason, in seconds.
    pub fn flag_every_seconds(&self, name: &str) -> f64 {
        self.rules
            .get(name)
            .and_then(|setting| setting.flag_every_seconds)
            .unwrap_or(DEFAULT_FLAG_EVERY_SECONDS)
    }

    /// What this policy's requirements make a host do, in words, for
    /// its log (Phase 3 enforces them all).
    pub fn requirements_in_words(&self) -> Vec<&'static str> {
        self.requirements.in_words()
    }

    /// Checks every value; [`Policy::parse`] does it for files, and a
    /// host that builds a policy in code should too.
    pub fn validate(&self) -> Result<(), PolicyError> {
        for kind in Traffic::ALL {
            let field = format!("network.budgets.{}", kind.key());
            let budget = self.network.budget(kind);
            if !(budget.per_second.is_finite()
                && budget.per_second > 0.0
                && budget.per_second <= MOST_BUDGET)
            {
                return Err(invalid(
                    format!("{field}.per_second"),
                    format!(
                        "must be more than 0 and at most {MOST_BUDGET}, not {}",
                        budget.per_second
                    ),
                ));
            }
            if !(budget.burst.is_finite() && budget.burst >= 1.0 && budget.burst <= MOST_BUDGET) {
                return Err(invalid(
                    format!("{field}.burst"),
                    format!(
                        "must be at least 1 and at most {MOST_BUDGET}, not {}",
                        budget.burst
                    ),
                ));
            }
            if budget.burst < budget.per_second {
                return Err(invalid(
                    format!("{field}.burst"),
                    format!(
                        "must hold at least a second's worth ({}), not {}",
                        budget.per_second, budget.burst
                    ),
                ));
            }
        }
        self.validate_movement()?;
        if let Some((field, message)) = self.cool_off.invalid() {
            return Err(invalid(format!("network.cool_off.{field}"), message));
        }
        let rewind = self.hits.max_rewind_seconds;
        if !(rewind.is_finite() && rewind > 0.0 && rewind <= 2.0) {
            return Err(invalid(
                "hits.max_rewind_seconds",
                format!("must be more than 0 and at most 2, not {rewind}"),
            ));
        }
        let tolerance = self.hits.tolerance;
        if !(tolerance.is_finite() && (0.0..=100.0).contains(&tolerance)) {
            return Err(invalid(
                "hits.tolerance",
                format!("must be 0 to 100, not {tolerance}"),
            ));
        }
        let window = self.enforcement.flag_window_seconds;
        if !(window.is_finite() && window > 0.0 && window <= 86_400.0) {
            return Err(invalid(
                "enforcement.flag_window_seconds",
                format!("must be more than 0 and at most a day (86400), not {window}"),
            ));
        }
        let enforcement = &self.enforcement;
        if enforcement.steps.len() > MOST_STEPS {
            return Err(invalid(
                "enforcement.steps",
                format!(
                    "at most {MOST_STEPS} steps, not {}",
                    enforcement.steps.len()
                ),
            ));
        }
        for (i, step) in enforcement.steps.iter().enumerate() {
            if let Some((field, message)) = step.invalid() {
                let field = if field.is_empty() {
                    format!("enforcement.steps[{i}]")
                } else {
                    format!("enforcement.steps[{i}].{field}")
                };
                return Err(invalid(field, message));
            }
        }
        if enforcement.most_actions_per_minute > MOST_ACTIONS_PER_MINUTE {
            return Err(invalid(
                "enforcement.most_actions_per_minute",
                format!(
                    "must be 0 (no cap) to {MOST_ACTIONS_PER_MINUTE}, not {}",
                    enforcement.most_actions_per_minute
                ),
            ));
        }
        let keep = self.evidence.keep_events;
        if keep == 0 || keep > MOST_KEPT_EVENTS {
            return Err(invalid(
                "evidence.keep_events",
                format!("must be 1 to {MOST_KEPT_EVENTS}, not {keep}"),
            ));
        }
        if self.evidence.retention_days > MOST_RETENTION_DAYS {
            return Err(invalid(
                "evidence.retention_days",
                format!(
                    "must be at most {MOST_RETENTION_DAYS}, not {}",
                    self.evidence.retention_days
                ),
            ));
        }
        for (name, setting) in &self.rules {
            check_rule_name(name).map_err(|message| invalid(format!("rules.{name}"), message))?;
            if crate::catalogue::engines_name(name) && crate::catalogue::engine_rule(name).is_none()
            {
                return Err(invalid(
                    format!("rules.{name}"),
                    "no engine rule has this name (net.* and shield.* are the engine's; a game's own rules are named anything else, like game.dash)",
                ));
            }
            if let Some(every) = setting.flag_every_seconds
                && !(every.is_finite()
                    && (LEAST_FLAG_EVERY_SECONDS..=MOST_FLAG_EVERY_SECONDS).contains(&every))
            {
                return Err(invalid(
                    format!("rules.{name}.flag_every_seconds"),
                    format!(
                        "must be {LEAST_FLAG_EVERY_SECONDS} to {MOST_FLAG_EVERY_SECONDS} seconds, not {every}"
                    ),
                ));
            }
        }
        for (path, schema) in &self.events {
            if path.is_empty() || path.len() > 512 {
                return Err(invalid(
                    format!("events.{path}"),
                    "an event is named by its full name, such as SharedStorage.Shop.Buy",
                ));
            }
            if let Some((field, message)) = schema.invalid() {
                return Err(invalid(format!("events.{path}.{field}"), message));
            }
        }
        self.validate_ledger()
    }
}

/// Enhanced and Strict: a warning at a player's second flag in a window,
/// before the kick at the fifth.
fn warning_step() -> Step {
    Step {
        flags: Some(2),
        score: None,
        category: None,
        action: Penalty::Warn,
        seconds: None,
        days: None,
        message: None,
    }
}

/// Enhanced's and Strict's cap on actions a minute: far more than one
/// server's cheaters, far fewer than a broken rule's.
const GUARDED_ACTIONS_PER_MINUTE: u32 = 30;

impl Policy {
    fn validate_ledger(&self) -> Result<(), PolicyError> {
        let ledger = &self.ledger;
        for (name, limits) in &ledger.currencies {
            if name.is_empty() || name.len() > MOST_NAME {
                return Err(invalid(
                    format!("ledger.currencies.{name}"),
                    format!(
                        "a currency is named by its attribute or Value object, 1 to {MOST_NAME} bytes"
                    ),
                ));
            }
            if let Some((field, message)) = limits.invalid() {
                return Err(invalid(format!("ledger.currencies.{name}{field}"), message));
            }
        }
        if let Some(name) = &ledger.item_id_attribute
            && (name.is_empty() || name.len() > MOST_NAME)
        {
            return Err(invalid(
                "ledger.item_id_attribute",
                format!("must be an attribute name, 1 to {MOST_NAME} bytes"),
            ));
        }
        let starting = ledger.starting_seconds;
        if !(starting.is_finite() && (0.0..=MOST_STARTING_SECONDS).contains(&starting)) {
            return Err(invalid(
                "ledger.starting_seconds",
                format!("must be 0 to {MOST_STARTING_SECONDS}, not {starting}"),
            ));
        }
        Ok(())
    }

    fn validate_movement(&self) -> Result<(), PolicyError> {
        let movement = &self.movement;
        let within = |field: &str, value: f64, low: f64, high: f64, low_included: bool| {
            let above = if low_included {
                value >= low
            } else {
                value > low
            };
            if value.is_finite() && above && value <= high {
                Ok(())
            } else {
                let from = if low_included {
                    format!("at least {low}")
                } else {
                    format!("more than {low}")
                };
                Err(invalid(
                    format!("movement.{field}"),
                    format!("must be {from} and at most {high}, not {value}"),
                ))
            }
        };
        // Under 1, an honest player's bunched packets would be refused.
        within("speed_tolerance", movement.speed_tolerance, 1.0, 4.0, true)?;
        within(
            "teleport_distance",
            movement.teleport_distance,
            0.0,
            MOST_DISTANCE,
            false,
        )?;
        within(
            "owned_part_speed",
            movement.owned_part_speed,
            0.0,
            MOST_PART_SPEED,
            false,
        )?;
        within(
            "strikes",
            f64::from(movement.strikes),
            1.0,
            f64::from(MOST_STRIKES),
            true,
        )?;
        within(
            "strikes_back_per_second",
            movement.strikes_back_per_second,
            0.0,
            1000.0,
            false,
        )
    }
}

// The file's shape: every field optional but the format, unknown fields
// refused.

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PolicyFile {
    format_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    revision: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    network: Option<NetworkFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    movement: Option<MovementFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hits: Option<HitFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    enforcement: Option<EnforcementFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    evidence: Option<EvidenceFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    requirements: Option<RequirementsFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rules: Option<BTreeMap<String, RuleSetting>>,
    /// Read one by one, so an error names the event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    events: Option<BTreeMap<String, serde_json::Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ledger: Option<LedgerPolicy>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NetworkFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    budgets: Option<BTreeMap<String, Budget>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cool_off: Option<CoolOffFile>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CoolOffFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    refusals: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    window_seconds: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    seconds: Option<f64>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MovementFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    speed_tolerance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    teleport_distance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    owned_part_speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    owned_part_walls: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    strikes: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    strikes_back_per_second: Option<f64>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HitFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max_rewind_seconds: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tolerance: Option<f64>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EnforcementFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kick_after_flags: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    flag_window_seconds: Option<f64>,
    /// Read one by one, so an error names the step.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    steps: Option<Vec<serde_json::Value>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dry_run: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    most_actions_per_minute: Option<u32>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EvidenceFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keep_events: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    retention_days: Option<u32>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RequirementsFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    secure_connections: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verified_identity: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    server_moved_characters: Option<bool>,
    /// Read as text so a wrong value names its field.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    matching_content: Option<String>,
}

impl PolicyFile {
    fn into_policy(self) -> Result<Policy, PolicyError> {
        if self.format_version == 0 {
            return Err(invalid("format_version", "must be 1 or more"));
        }
        if self.format_version > FORMAT_VERSION {
            return Err(PolicyError::TooNew {
                found: self.format_version,
                supported: FORMAT_VERSION,
            });
        }
        let profile = match self.profile {
            None => Profile::Standard,
            Some(name) => Profile::from_name(&name).ok_or(PolicyError::UnknownProfile(name))?,
        };
        let mut policy = Policy::profile(profile);
        if let Some(revision) = self.revision {
            policy.revision = revision;
        }
        let (budgets, cool_off) = match self.network {
            Some(network) => (network.budgets, network.cool_off),
            None => (None, None),
        };
        if let Some(file) = cool_off {
            let c = &mut policy.cool_off;
            c.refusals = file.refusals.unwrap_or(c.refusals);
            c.window_seconds = file.window_seconds.unwrap_or(c.window_seconds);
            c.seconds = file.seconds.unwrap_or(c.seconds);
        }
        if let Some(budgets) = budgets {
            for (key, budget) in budgets {
                let kind = Traffic::ALL
                    .into_iter()
                    .find(|kind| kind.key() == key)
                    .ok_or_else(|| {
                        let known: Vec<&str> = Traffic::ALL.iter().map(|kind| kind.key()).collect();
                        invalid(
                            format!("network.budgets.{key}"),
                            format!(
                                "isn't a kind of traffic; the kinds are {}",
                                known.join(", ")
                            ),
                        )
                    })?;
                *policy.network.budget_mut(kind) = budget;
            }
        }
        if let Some(file) = self.movement {
            let m = &mut policy.movement;
            m.speed_tolerance = file.speed_tolerance.unwrap_or(m.speed_tolerance);
            m.teleport_distance = file.teleport_distance.unwrap_or(m.teleport_distance);
            m.owned_part_speed = file.owned_part_speed.unwrap_or(m.owned_part_speed);
            m.owned_part_walls = file.owned_part_walls.unwrap_or(m.owned_part_walls);
            m.strikes = file.strikes.unwrap_or(m.strikes);
            m.strikes_back_per_second = file
                .strikes_back_per_second
                .unwrap_or(m.strikes_back_per_second);
        }
        if let Some(hits) = self.hits {
            let h = &mut policy.hits;
            h.max_rewind_seconds = hits.max_rewind_seconds.unwrap_or(h.max_rewind_seconds);
            h.tolerance = hits.tolerance.unwrap_or(h.tolerance);
        }
        if let Some(enforcement) = self.enforcement {
            if let Some(flags) = enforcement.kick_after_flags {
                policy.enforcement.kick_after_flags = flags;
            }
            if let Some(window) = enforcement.flag_window_seconds {
                policy.enforcement.flag_window_seconds = window;
            }
            if let Some(steps) = enforcement.steps {
                policy.enforcement.steps = steps
                    .into_iter()
                    .enumerate()
                    .map(|(i, value)| {
                        serde_json::from_value(value).map_err(|error| {
                            invalid(format!("enforcement.steps[{i}]"), error.to_string())
                        })
                    })
                    .collect::<Result<_, _>>()?;
            }
            if let Some(dry_run) = enforcement.dry_run {
                policy.enforcement.dry_run = dry_run;
            }
            if let Some(most) = enforcement.most_actions_per_minute {
                policy.enforcement.most_actions_per_minute = most;
            }
        }
        if let Some(evidence) = self.evidence {
            if let Some(keep) = evidence.keep_events {
                policy.evidence.keep_events = keep;
            }
            if let Some(days) = evidence.retention_days {
                policy.evidence.retention_days = days;
            }
        }
        if let Some(requirements) = self.requirements {
            let r = &mut policy.requirements;
            r.secure_connections = requirements
                .secure_connections
                .unwrap_or(r.secure_connections);
            r.verified_identity = requirements
                .verified_identity
                .unwrap_or(r.verified_identity);
            r.server_moved_characters = requirements
                .server_moved_characters
                .unwrap_or(r.server_moved_characters);
            if let Some(text) = requirements.matching_content {
                r.matching_content =
                    crate::hosting::ContentCheck::from_name(&text).ok_or_else(|| {
                        invalid(
                            "requirements.matching_content",
                            format!("is \"{text}\"; it's \"off\", \"record\" or \"require\""),
                        )
                    })?;
            }
        }
        if let Some(rules) = self.rules {
            policy.rules = rules;
        }
        for (path, value) in self.events.unwrap_or_default() {
            let schema = serde_json::from_value(value)
                .map_err(|error| invalid(format!("events.{path}"), error.to_string()))?;
            policy.events.insert(path, schema);
        }
        if let Some(ledger) = self.ledger {
            policy.ledger = ledger;
        }
        policy.validate()?;
        Ok(policy)
    }
}
