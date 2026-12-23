//! Games' lasting data, shared by every server of a game: what
//! `DatabaseService` keeps (Roblox parity RP-02, ADR-0061).
//!
//! - **Records**: a value (JSON text) under a store's name and a key, with a
//!   version that goes up by one at each change. A write can name the
//!   version it read ([`Expect::Version`]), and fails with
//!   [`StoreError::Conflict`] if another server changed it since, so two
//!   servers never lose each other's updates. The last [`KEEP_VERSIONS`]
//!   values of each key are kept.
//! - **Leases**: a server can hold a key for a while (a player's session),
//!   so a second server knows it's taken until the holder lets go or the
//!   lease runs out (a crashed server's lease frees itself).
//! - **Rankings**: a number for each key, read back in order (leaderboards).
//!
//! [`Sqlite`] keeps them in one file, which many server processes on one
//! computer can share. [`Worker`] runs a backend on a thread of its own, so
//! a frame never waits for the disk.

mod sqlite;
mod worker;

#[cfg(test)]
mod tests;

pub use sqlite::Sqlite;
pub use worker::{Op, Reply, Worker};

/// How many of a key's values are kept, newest first, for `GetVersions`.
pub const KEEP_VERSIONS: usize = 10;

/// The most a value may take, as JSON text: 4 MB.
pub const MAX_VALUE_BYTES: usize = 4_000_000;

/// The longest a store's, ranking's or key's name may be, in bytes.
pub const MAX_NAME_BYTES: usize = 200;

/// One value of a key.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    /// JSON text; `null` for a removal kept in the history.
    pub value: serde_json::Value,
    /// 1 for the first value, one more for each change after.
    pub version: u64,
    /// When it was written, in milliseconds since 1970 (UTC).
    pub updated: u64,
}

/// What a write expects to find.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expect {
    /// Whatever is there.
    Any,
    /// The key at this version; 0 means it has no value now.
    Version(u64),
}

/// Who holds a key, after asking for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lease {
    /// The asker holds it until `expires` (milliseconds since 1970).
    Held { expires: u64 },
    /// Someone else does.
    Taken { owner: String, expires: u64 },
}

#[derive(Debug, thiserror::Error, Clone, PartialEq)]
pub enum StoreError {
    #[error("it changed since it was read (it's at version {current} now)")]
    Conflict { current: u64 },
    #[error("the value takes {bytes} bytes as JSON; the most is {MAX_VALUE_BYTES}")]
    TooBig { bytes: usize },
    #[error("{0}")]
    BadName(String),
    #[error("the value of `{key}` in `{store}` is damaged and can't be read; it was left as it is")]
    Damaged { store: String, key: String },
    #[error("`{key}` holds {kind}, not a number")]
    NotANumber { key: String, kind: String },
    #[error("the database failed: {0}")]
    Backend(String),
}

impl From<rusqlite::Error> for StoreError {
    fn from(err: rusqlite::Error) -> Self {
        StoreError::Backend(err.to_string())
    }
}

pub type Result<T> = std::result::Result<T, StoreError>;

/// Where games' lasting data is kept. Every call is one transaction.
pub trait Backend: Send {
    /// The key's value now, if it has one.
    fn get(&mut self, store: &str, key: &str) -> Result<Option<Record>>;
    /// Writes `value` (JSON text) if the key is as `expected`; its new
    /// version.
    fn put(
        &mut self,
        store: &str,
        key: &str,
        value: &str,
        expected: Expect,
        now: u64,
    ) -> Result<u64>;
    /// Adds `by` to the number under the key (none counts as 0), in one
    /// transaction; the new number and its version. A value that isn't a
    /// number is [`StoreError::NotANumber`].
    fn increment(&mut self, store: &str, key: &str, by: f64, now: u64) -> Result<(f64, u64)>;
    /// Removes the key's value; what it was.
    fn remove(&mut self, store: &str, key: &str, now: u64) -> Result<Option<Record>>;
    /// The key's last values, newest first, at most `limit`.
    fn versions(&mut self, store: &str, key: &str, limit: usize) -> Result<Vec<Record>>;
    /// Holds the key for `owner` until `now + seconds` (again, for its
    /// holder), unless someone else holds it.
    fn lock(
        &mut self,
        store: &str,
        key: &str,
        owner: &str,
        seconds: f64,
        now: u64,
    ) -> Result<Lease>;
    /// Lets go of the key if `owner` holds it; whether it did.
    fn unlock(&mut self, store: &str, key: &str, owner: &str) -> Result<bool>;
    /// Sets the key's number in a ranking.
    fn set_score(&mut self, ranking: &str, key: &str, score: f64) -> Result<()>;
    /// The key's number in a ranking.
    fn score(&mut self, ranking: &str, key: &str) -> Result<Option<f64>>;
    /// Takes the key out of a ranking; whether it was in it.
    fn remove_score(&mut self, ranking: &str, key: &str) -> Result<bool>;
    /// The first `count` keys after `skip`, highest number first (or lowest
    /// when not `descending`), ties by key.
    fn top(
        &mut self,
        ranking: &str,
        count: usize,
        skip: usize,
        descending: bool,
    ) -> Result<Vec<(String, f64)>>;
}

/// Checks a store's, ranking's or key's name.
pub fn check_name(what: &str, name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(StoreError::BadName(format!("a {what} can't be empty")));
    }
    if name.len() > MAX_NAME_BYTES {
        return Err(StoreError::BadName(format!(
            "a {what} is at most {MAX_NAME_BYTES} bytes; this one is {}",
            name.len()
        )));
    }
    Ok(())
}

/// Milliseconds since 1970 by this computer's clock.
pub fn now() -> u64 {
    axcenity_platform::system_now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|time| time.as_millis() as u64)
        .unwrap_or(0)
}
