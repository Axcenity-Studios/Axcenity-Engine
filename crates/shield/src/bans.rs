//! Bans (Shield Phase 6): who a host turns away, for how long, why, who
//! decided, and the evidence it rests on. A ban names a proved player (a
//! `UserId` a key or Steam proved, or a player in the host's own process)
//! or a range of addresses, for what keys can't cover. Bans are never
//! deleted: lifting one keeps it, with who lifted it and why.
//!
//! A host keeps its list in its data folder ([`BAN_FILE`]); this module
//! reads and writes it ([`BanList::load`], [`BanList::save`]). A list that
//! doesn't read is an error, never an empty list: that would let every
//! banned player back in.

use std::fmt;
use std::net::IpAddr;
use std::path::Path;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::context::Identity;
use crate::event::{Moment, SecurityEvent};

/// The file in a host's data folder that keeps its bans.
pub const BAN_FILE: &str = "shield-bans.json";
/// The newest ban file format this engine reads.
pub const BAN_FORMAT_VERSION: u32 = 1;
/// The most bans a list keeps. Past it, the oldest lifted or ended ones
/// go; one in force never does.
pub const MOST_BANS: usize = 100_000;
/// The most events a ban carries as its evidence.
pub const MOST_BAN_EVIDENCE: usize = 10;
/// The longest reason.
pub(crate) const MOST_REASON: usize = 500;
/// The widest ranges: an IPv4 /16 or an IPv6 /32. Wider takes in whole
/// providers.
const WIDEST_V4: u8 = 16;
const WIDEST_V6: u8 = 32;
const DAY_MS: f64 = 24.0 * 60.0 * 60.0 * 1000.0;

/// Addresses that share their first `prefix` bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AddressRange {
    /// With the bits past `prefix` zero.
    pub address: IpAddr,
    pub prefix: u8,
}

impl AddressRange {
    /// Whether `address` is in the range.
    pub fn contains(&self, address: IpAddr) -> bool {
        match (self.address, address) {
            (IpAddr::V4(range), IpAddr::V4(other)) => {
                masked(u128::from(u32::from(other)), 32, self.prefix)
                    == u128::from(u32::from(range))
            }
            (IpAddr::V6(range), IpAddr::V6(other)) => {
                masked(u128::from(other), 128, self.prefix) == u128::from(range)
            }
            _ => false,
        }
    }

    /// Whether it's a household's or a network's, not a provider's.
    pub fn is_narrow_enough(&self) -> bool {
        match self.address {
            IpAddr::V4(_) => self.prefix >= WIDEST_V4,
            IpAddr::V6(_) => self.prefix >= WIDEST_V6,
        }
    }
}

fn masked(bits: u128, width: u8, prefix: u8) -> u128 {
    if prefix == 0 {
        return 0;
    }
    let keep = u32::from(prefix.min(width));
    let mask = u128::MAX << (u32::from(width) - keep);
    let mask = if width == 128 {
        mask
    } else {
        mask & ((1u128 << width) - 1)
    };
    bits & mask
}

impl FromStr for AddressRange {
    type Err = String;

    /// `192.0.2.7`, `192.0.2.0/24`, `2001:db8::/48`.
    fn from_str(text: &str) -> Result<AddressRange, String> {
        let text = text.trim();
        let (address, prefix) = match text.split_once('/') {
            Some((address, prefix)) => (address, Some(prefix)),
            None => (text, None),
        };
        let address: IpAddr = address
            .parse()
            .map_err(|_| format!("\"{text}\" isn't an address, like 192.0.2.7 or 192.0.2.0/24"))?;
        let width = if address.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            None => width,
            Some(prefix) => prefix
                .parse::<u8>()
                .ok()
                .filter(|&bits| bits <= width)
                .ok_or_else(|| format!("\"{text}\": the bits after / are 0 to {width}"))?,
        };
        let address = match address {
            IpAddr::V4(v4) => {
                IpAddr::V4(std::net::Ipv4Addr::from(
                    masked(u128::from(u32::from(v4)), 32, prefix) as u32,
                ))
            }
            IpAddr::V6(v6) => IpAddr::V6(std::net::Ipv6Addr::from(masked(
                u128::from(v6),
                128,
                prefix,
            ))),
        };
        Ok(AddressRange { address, prefix })
    }
}

impl fmt::Display for AddressRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.address, self.prefix)
    }
}

impl Serialize for AddressRange {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for AddressRange {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

/// Who a ban turns away.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum BanTarget {
    /// A player by the `UserId` their identity proved.
    Player {
        user_id: u64,
        /// Their name when banned, for people to read.
        name: String,
        /// How it was proved.
        identity: Identity,
    },
    /// Everyone joining from these addresses.
    Addresses { range: AddressRange },
}

impl fmt::Display for BanTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BanTarget::Player {
                user_id,
                name,
                identity,
            } => write!(f, "{name} (UserId {user_id}, {identity:?} identity)"),
            BanTarget::Addresses { range } => write!(f, "addresses {range}"),
        }
    }
}

/// A lifted ban's lifting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lifted {
    pub by: String,
    pub reason: String,
    pub unix_ms: u64,
}

/// One ban.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ban {
    /// Its number in the list, from 1.
    pub id: u64,
    pub target: BanTarget,
    pub reason: String,
    /// What decided it: an enforcement step (`enforcement.steps[2]`), the
    /// console, a Script.
    pub decided_by: String,
    pub issued_unix_ms: u64,
    /// When it ends; `None` for good.
    pub until_unix_ms: Option<u64>,
    /// The session it was decided in.
    pub session: String,
    /// The events it rests on, carried with it so it outlives the evidence
    /// files' retention (at most [`MOST_BAN_EVIDENCE`]).
    #[serde(default)]
    pub evidence: Vec<SecurityEvent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifted: Option<Lifted>,
}

impl Ban {
    /// Whether it turns its target away at `now_ms`.
    pub fn in_force(&self, now_ms: u64) -> bool {
        self.lifted.is_none() && self.until_unix_ms.is_none_or(|until| now_ms < until)
    }

    /// What a player it turns away is told.
    pub fn to_player(&self) -> String {
        let until = match self.until_unix_ms {
            Some(until) => format!("until {}", utc_text(until)),
            None => "for good".to_owned(),
        };
        format!("You're banned from this game {until}: {}", self.reason)
    }

    /// One line about it, for a host's log and console.
    pub fn describe(&self) -> String {
        let until = match self.until_unix_ms {
            Some(until) => format!("until {}", utc_text(until)),
            None => "for good".to_owned(),
        };
        let state = match &self.lifted {
            Some(lifted) => format!(
                ", lifted by {} at {}: {}",
                lifted.by,
                utc_text(lifted.unix_ms),
                lifted.reason
            ),
            None => String::new(),
        };
        format!(
            "Ban {}: {} {until}, by {} at {}: {} ({} event(s) of evidence){state}",
            self.id,
            self.target,
            self.decided_by,
            utc_text(self.issued_unix_ms),
            self.reason,
            self.evidence.len(),
        )
    }
}

/// A ban to add ([`BanList::add`]).
#[derive(Clone, Debug)]
pub struct NewBan {
    pub target: BanTarget,
    pub reason: String,
    pub decided_by: String,
    pub at: Moment,
    /// How long; `None` for good.
    pub days: Option<f64>,
    pub session: String,
    pub evidence: Vec<SecurityEvent>,
}

/// Why a ban couldn't be added, lifted or read.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum BanError {
    #[error("{0}")]
    Invalid(String),
    #[error("{target} is banned already (ban {id})")]
    AlreadyBanned { target: String, id: u64 },
    #[error("there's no ban {0}")]
    NoSuchBan(u64),
    #[error("ban {0} was lifted already")]
    AlreadyLifted(u64),
    #[error("the ban list is full ({MOST_BANS} bans, all in force)")]
    Full,
    #[error("the ban file {path} doesn't read: {message}")]
    Unreadable { path: String, message: String },
}

/// What importing another server's bans did ([`BanList::import`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportReport {
    /// The new bans' numbers here.
    pub added: Vec<u64>,
    /// Each ban left out, and why, in words.
    pub skipped: Vec<String>,
}

/// Every ban a host keeps, oldest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BanList {
    bans: Vec<Ban>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BanFile {
    format_version: u32,
    bans: Vec<Ban>,
}

impl BanList {
    pub fn is_empty(&self) -> bool {
        self.bans.is_empty()
    }

    /// Every ban, lifted and ended ones too, oldest first.
    pub fn all(&self) -> &[Ban] {
        &self.bans
    }

    pub fn get(&self, id: u64) -> Option<&Ban> {
        self.bans.iter().find(|ban| ban.id == id)
    }

    /// The bans in force at `now_ms`.
    pub fn in_force(&self, now_ms: u64) -> impl Iterator<Item = &Ban> {
        self.bans.iter().filter(move |ban| ban.in_force(now_ms))
    }

    /// The ban in force on `UserId` `user_id` at `now_ms`, if any.
    pub fn for_player(&self, user_id: u64, now_ms: u64) -> Option<&Ban> {
        self.in_force(now_ms).find(|ban| {
            matches!(ban.target, BanTarget::Player { user_id: banned, .. } if banned == user_id)
        })
    }

    /// The ban in force on a range `address` is in at `now_ms`, if any.
    pub fn for_address(&self, address: IpAddr, now_ms: u64) -> Option<&Ban> {
        self.in_force(now_ms).find(
            |ban| matches!(&ban.target, BanTarget::Addresses { range } if range.contains(address)),
        )
    }

    /// Adds a ban: its number. A target already banned, an unproved
    /// player, a range too wide, no reason or a length that isn't one is
    /// refused.
    pub fn add(&mut self, new: NewBan) -> Result<u64, BanError> {
        let reason = new.reason.trim();
        if reason.is_empty() || reason.chars().count() > MOST_REASON {
            return Err(BanError::Invalid(format!(
                "a ban needs a reason, 1 to {MOST_REASON} characters"
            )));
        }
        if let Some(days) = new.days
            && !(days.is_finite() && days > 0.0 && days <= crate::policy::MOST_BAN_DAYS)
        {
            return Err(BanError::Invalid(format!(
                "a ban lasts more than 0 and at most {} days, or for good, not {days}",
                crate::policy::MOST_BAN_DAYS
            )));
        }
        match &new.target {
            BanTarget::Player {
                identity: Identity::Unverified,
                ..
            } => {
                return Err(BanError::Invalid(
                    "nothing proved who this player is: anyone can say their UserId, so it \
                     can't be banned (ban their address instead)"
                        .to_owned(),
                ));
            }
            BanTarget::Player { user_id: 0, .. } => {
                return Err(BanError::Invalid("UserId 0 is nobody's".to_owned()));
            }
            BanTarget::Addresses { range } if !range.is_narrow_enough() => {
                return Err(BanError::Invalid(format!(
                    "{range} is wider than a household or a network (at most /{WIDEST_V4} for IPv4, /{WIDEST_V6} for IPv6)"
                )));
            }
            _ => {}
        }
        let now = new.at.unix_ms;
        let already = match &new.target {
            BanTarget::Player { user_id, .. } => self.for_player(*user_id, now),
            BanTarget::Addresses { range } => self.in_force(now).find(|ban| {
                matches!(&ban.target, BanTarget::Addresses { range: other } if other == range)
            }),
        };
        if let Some(ban) = already {
            return Err(BanError::AlreadyBanned {
                target: new.target.to_string(),
                id: ban.id,
            });
        }
        if self.bans.len() >= MOST_BANS {
            let Some(oldest) = self.bans.iter().position(|ban| !ban.in_force(now)) else {
                return Err(BanError::Full);
            };
            self.bans.remove(oldest);
        }
        let id = self.bans.iter().map(|ban| ban.id).max().unwrap_or(0) + 1;
        let mut evidence = new.evidence;
        evidence.truncate(MOST_BAN_EVIDENCE);
        self.bans.push(Ban {
            id,
            target: new.target,
            reason: reason.to_owned(),
            decided_by: new.decided_by,
            issued_unix_ms: now,
            until_unix_ms: new
                .days
                .map(|days| now.saturating_add((days * DAY_MS).round() as u64)),
            session: new.session,
            evidence,
            lifted: None,
        });
        Ok(id)
    }

    /// Takes in the bans another server or a rule bundle (`source`, in
    /// words) holds, as they stand at `now_ms`.
    pub fn import(&mut self, source: &str, bans: &[Ban], now_ms: u64) -> ImportReport {
        let mut report = ImportReport::default();
        for ban in bans {
            let skip = |why: &str| format!("ban {} on {}: {why}", ban.id, ban.target);
            let user_id = match &ban.target {
                BanTarget::Player {
                    user_id,
                    identity: Identity::Steam,
                    ..
                } => *user_id,
                BanTarget::Player { .. } => {
                    report.skipped.push(skip(
                        "only a Steam account is the same player everywhere; a UserId a key \
                         proved means that player only on the server that saw the key",
                    ));
                    continue;
                }
                BanTarget::Addresses { .. } => {
                    report.skipped.push(skip(
                        "addresses aren't carried between servers: they change hands, and a \
                         network another server saw abuse from may be someone else's here",
                    ));
                    continue;
                }
            };
            if ban.lifted.is_some() {
                report.skipped.push(skip("it was lifted there"));
                continue;
            }
            if !ban.in_force(now_ms) {
                report.skipped.push(skip("it has ended"));
                continue;
            }
            // The same ban keeps its start, so it's known again even after
            // it was lifted here.
            if self.bans.iter().any(|ours| {
                ours.issued_unix_ms == ban.issued_unix_ms
                    && matches!(ours.target, BanTarget::Player { user_id: theirs, .. } if theirs == user_id)
            }) {
                report.skipped.push(skip("it was imported before"));
                continue;
            }
            if let Some(ours) = self.for_player(user_id, now_ms) {
                report.skipped.push(skip(&format!(
                    "they're banned here already (ban {})",
                    ours.id
                )));
                continue;
            }
            let reason = ban.reason.trim();
            let length = ban
                .until_unix_ms
                .map(|until| until.saturating_sub(ban.issued_unix_ms));
            if user_id == 0
                || reason.is_empty()
                || reason.chars().count() > MOST_REASON
                || length.is_some_and(|ms| ms as f64 > crate::policy::MOST_BAN_DAYS * DAY_MS + 1.0)
            {
                report
                    .skipped
                    .push(skip("it isn't a ban this engine would make"));
                continue;
            }
            if self.bans.len() >= MOST_BANS {
                match self.bans.iter().position(|ours| !ours.in_force(now_ms)) {
                    Some(oldest) => {
                        self.bans.remove(oldest);
                    }
                    None => {
                        report.skipped.push(skip("the ban list is full"));
                        continue;
                    }
                }
            }
            let id = self.bans.iter().map(|ours| ours.id).max().unwrap_or(0) + 1;
            let mut evidence = ban.evidence.clone();
            evidence.truncate(MOST_BAN_EVIDENCE);
            let mut decided_by: String = format!(
                "imported from {} (its ban {}, by {})",
                source.trim(),
                ban.id,
                ban.decided_by
            );
            if decided_by.chars().count() > MOST_REASON {
                decided_by = decided_by.chars().take(MOST_REASON).collect();
            }
            self.bans.push(Ban {
                id,
                target: ban.target.clone(),
                reason: reason.to_owned(),
                decided_by,
                issued_unix_ms: ban.issued_unix_ms,
                until_unix_ms: ban.until_unix_ms,
                session: ban.session.clone(),
                evidence,
                lifted: None,
            });
            report.added.push(id);
        }
        report
    }

    /// Lifts ban `id`, keeping it with who lifted it and why.
    pub fn lift(&mut self, id: u64, by: &str, reason: &str, at: Moment) -> Result<&Ban, BanError> {
        let reason = reason.trim();
        if reason.is_empty() || reason.chars().count() > MOST_REASON {
            return Err(BanError::Invalid(format!(
                "lifting a ban needs a reason, 1 to {MOST_REASON} characters"
            )));
        }
        let ban = self
            .bans
            .iter_mut()
            .find(|ban| ban.id == id)
            .ok_or(BanError::NoSuchBan(id))?;
        if ban.lifted.is_some() {
            return Err(BanError::AlreadyLifted(id));
        }
        ban.lifted = Some(Lifted {
            by: by.to_owned(),
            reason: reason.to_owned(),
            unix_ms: at.unix_ms,
        });
        Ok(ban)
    }

    /// Takes in what `other` (another room's copy of this list, on a
    /// multi-room server) has that this list lacks: bans it added, known by
    /// their session, time and target and given numbers here, and lifts of
    /// bans both hold. Whether anything changed.
    pub fn merge_from(&mut self, other: &BanList) -> bool {
        let same = |a: &Ban, b: &Ban| {
            a.session == b.session && a.issued_unix_ms == b.issued_unix_ms && a.target == b.target
        };
        let mut changed = false;
        for ban in &other.bans {
            if let Some(mine) = self.bans.iter_mut().find(|mine| same(mine, ban)) {
                if mine.lifted.is_none() && ban.lifted.is_some() {
                    mine.lifted = ban.lifted.clone();
                    changed = true;
                }
                continue;
            }
            let now = ban.issued_unix_ms;
            if self.bans.len() >= MOST_BANS {
                let Some(oldest) = self.bans.iter().position(|old| !old.in_force(now)) else {
                    continue;
                };
                self.bans.remove(oldest);
            }
            let id = self.bans.iter().map(|old| old.id).max().unwrap_or(0) + 1;
            self.bans.push(Ban { id, ..ban.clone() });
            changed = true;
        }
        changed
    }

    /// The bans in force at `now_ms`, without their evidence: what a host
    /// checks joins against.
    pub fn for_admission(&self, now_ms: u64) -> BanList {
        BanList {
            bans: self
                .in_force(now_ms)
                .map(|ban| Ban {
                    evidence: Vec::new(),
                    ..ban.clone()
                })
                .collect(),
        }
    }

    /// The list as its file holds it.
    pub fn to_json(&self) -> String {
        let file = BanFile {
            format_version: BAN_FORMAT_VERSION,
            bans: self.bans.clone(),
        };
        let mut text = serde_json::to_string_pretty(&file).expect("bans are plain data");
        text.push('\n');
        text
    }

    /// Reads a ban file's text.
    pub fn from_json(text: &str) -> Result<BanList, BanError> {
        let unreadable = |message: String| BanError::Unreadable {
            path: BAN_FILE.to_owned(),
            message,
        };
        let file: BanFile = serde_json::from_str(text).map_err(|e| unreadable(e.to_string()))?;
        if file.format_version == 0 || file.format_version > BAN_FORMAT_VERSION {
            return Err(unreadable(format!(
                "format_version {} isn't one this engine reads (1 to {BAN_FORMAT_VERSION}); update Axcenity",
                file.format_version
            )));
        }
        let mut ids: Vec<u64> = file.bans.iter().map(|ban| ban.id).collect();
        ids.sort_unstable();
        let count = ids.len();
        ids.dedup();
        if ids.len() != count || ids.first() == Some(&0) {
            return Err(unreadable(
                "two bans share a number, or one is 0".to_owned(),
            ));
        }
        Ok(BanList { bans: file.bans })
    }

    /// The bans in the file at `path`: none when there's no file.
    pub fn load(path: &Path) -> Result<BanList, BanError> {
        match axcenity_platform::fs::read_to_string(path) {
            Ok(text) => BanList::from_json(&text).map_err(|error| match error {
                BanError::Unreadable { message, .. } => BanError::Unreadable {
                    path: path.display().to_string(),
                    message,
                },
                other => other,
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(BanList::default()),
            Err(error) => Err(BanError::Unreadable {
                path: path.display().to_string(),
                message: error.to_string(),
            }),
        }
    }

    /// Writes the list to `path`, whole or not at all: a new file beside
    /// it, then renamed over it.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(folder) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            axcenity_platform::fs::create_dir_all(folder)?;
        }
        let mut writing = path.as_os_str().to_owned();
        writing.push(".writing");
        let writing = std::path::PathBuf::from(writing);
        axcenity_platform::fs::write(&writing, self.to_json())?;
        axcenity_platform::fs::rename(&writing, path)
    }
}

/// `2026-12-01 22:13 UTC` for milliseconds since 1970.
pub fn utc_text(unix_ms: u64) -> String {
    let seconds = unix_ms / 1000;
    let days = (seconds / 86_400) as i64;
    let (hour, minute) = ((seconds % 86_400) / 3600, (seconds % 3600) / 60);
    // Howard Hinnant's days-to-civil.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02} UTC")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_text_reads_like_a_date() {
        assert_eq!(utc_text(0), "1970-01-01 00:00 UTC");
        // 2026-12-01 22:13:42 UTC.
        assert_eq!(utc_text(1_796_163_222_000), "2026-12-01 22:13 UTC");
        assert_eq!(utc_text(951_782_400_000), "2000-02-29 00:00 UTC");
    }

    fn player_ban(user_id: u64, session: &str, unix_ms: u64) -> NewBan {
        NewBan {
            target: BanTarget::Player {
                user_id,
                name: format!("Player{user_id}"),
                identity: crate::Identity::Key,
            },
            reason: "flying".to_owned(),
            decided_by: "console".to_owned(),
            at: crate::Moment {
                game_seconds: 1.0,
                unix_ms,
            },
            days: None,
            session: session.to_owned(),
            evidence: Vec::new(),
        }
    }

    #[test]
    fn rooms_copies_of_a_list_merge_their_new_bans_and_lifts_once() {
        let mut server = BanList::default();
        server.add(player_ban(7, "a", 1_000)).unwrap();
        // Two rooms start from the server's list, and each bans someone.
        let mut room_a = server.clone();
        let mut room_b = server.clone();
        room_a.add(player_ban(8, "a", 2_000)).unwrap();
        room_b.add(player_ban(9, "b", 2_000)).unwrap();
        assert!(server.merge_from(&room_a));
        assert!(server.merge_from(&room_b));
        let users: Vec<u64> = server
            .all()
            .iter()
            .map(|ban| match &ban.target {
                BanTarget::Player { user_id, .. } => *user_id,
                BanTarget::Addresses { .. } => 0,
            })
            .collect();
        assert_eq!(users, [7, 8, 9]);
        let ids: Vec<u64> = server.all().iter().map(|ban| ban.id).collect();
        assert_eq!(ids, [1, 2, 3]);
        // Nothing new the second time.
        assert!(!server.merge_from(&room_a));
        // A lift in a room reaches the list; one the list made stays.
        let at = crate::Moment {
            game_seconds: 2.0,
            unix_ms: 3_000,
        };
        room_b.lift(1, "console", "appealed", at).unwrap();
        assert!(server.merge_from(&room_b));
        assert!(server.get(1).unwrap().lifted.is_some());
        let mut room = server.clone();
        room.merge_from(&room_a);
        assert!(room.get(1).unwrap().lifted.is_some());
    }
}
