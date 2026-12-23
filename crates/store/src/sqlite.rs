//! The default backend: one SQLite file. Many server processes on one
//! computer can open the same file; SQLite's own locks and `BEGIN
//! IMMEDIATE` transactions make each call all-or-nothing between them.

use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use crate::{
    Backend, Expect, KEEP_VERSIONS, Lease, MAX_VALUE_BYTES, Record, Result, StoreError, check_name,
};

/// The schema's version, kept in `meta`.
const SCHEMA: i64 = 1;

/// How long a call waits for another process's transaction to finish.
const BUSY_WAIT: Duration = Duration::from_secs(10);

const TABLES: &str = "
CREATE TABLE IF NOT EXISTS meta (name TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS records (
    store TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL,
    version INTEGER NOT NULL, updated INTEGER NOT NULL,
    PRIMARY KEY (store, key));
CREATE TABLE IF NOT EXISTS history (
    store TEXT NOT NULL, key TEXT NOT NULL, version INTEGER NOT NULL,
    value TEXT NOT NULL, updated INTEGER NOT NULL,
    PRIMARY KEY (store, key, version));
CREATE TABLE IF NOT EXISTS leases (
    store TEXT NOT NULL, key TEXT NOT NULL, owner TEXT NOT NULL, expires INTEGER NOT NULL,
    PRIMARY KEY (store, key));
CREATE TABLE IF NOT EXISTS rankings (
    ranking TEXT NOT NULL, key TEXT NOT NULL, score REAL NOT NULL,
    PRIMARY KEY (ranking, key));
CREATE INDEX IF NOT EXISTS rankings_by_score ON rankings (ranking, score);
";

/// Games' lasting data in one SQLite file.
pub struct Sqlite {
    connection: Connection,
}

impl Sqlite {
    /// Opens (or makes) the file at `path`, and its folder.
    pub fn open(path: &Path) -> Result<Sqlite> {
        if let Some(folder) = path.parent() {
            axcenity_platform::fs::create_dir_all(folder)
                .map_err(|err| StoreError::Backend(format!("{}: {err}", folder.display())))?;
        }
        Self::with(Connection::open(path)?)
    }

    /// A database in memory, gone when it's dropped (tests, and the
    /// editor's Play without a save folder).
    pub fn in_memory() -> Result<Sqlite> {
        Self::with(Connection::open_in_memory()?)
    }

    fn with(connection: Connection) -> Result<Sqlite> {
        connection.busy_timeout(BUSY_WAIT)?;
        // Readers don't wait for a writer; a killed process loses nothing
        // that was committed.
        let _: String = connection.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
        connection.execute_batch("PRAGMA synchronous = NORMAL;")?;
        connection.execute_batch(TABLES)?;
        let schema: Option<String> = connection
            .query_row("SELECT value FROM meta WHERE name = 'schema'", [], |row| {
                row.get(0)
            })
            .optional()?;
        match schema.map(|text| text.parse::<i64>()) {
            None => {
                connection.execute(
                    "INSERT OR IGNORE INTO meta (name, value) VALUES ('schema', ?1)",
                    params![SCHEMA.to_string()],
                )?;
            }
            Some(Ok(version)) if version <= SCHEMA => {}
            Some(_) => {
                return Err(StoreError::Backend(
                    "the database was made by a newer Axcenity; it was left as it is".to_owned(),
                ));
            }
        }
        Ok(Sqlite { connection })
    }
}

/// A row's JSON text as a value, or [`StoreError::Damaged`].
fn parse(store: &str, key: &str, text: &str) -> Result<serde_json::Value> {
    serde_json::from_str(text).map_err(|_| {
        log::warn!("store `{store}`: the value of `{key}` is damaged");
        StoreError::Damaged {
            store: store.to_owned(),
            key: key.to_owned(),
        }
    })
}

fn record(store: &str, key: &str, (text, version, updated): (String, i64, i64)) -> Result<Record> {
    Ok(Record {
        value: parse(store, key, &text)?,
        version: version as u64,
        updated: updated as u64,
    })
}

impl Backend for Sqlite {
    fn get(&mut self, store: &str, key: &str) -> Result<Option<Record>> {
        check_name("store name", store)?;
        check_name("key", key)?;
        let row = self
            .connection
            .query_row(
                "SELECT value, version, updated FROM records WHERE store = ?1 AND key = ?2",
                params![store, key],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        row.map(|row| record(store, key, row)).transpose()
    }

    fn put(
        &mut self,
        store: &str,
        key: &str,
        value: &str,
        expected: Expect,
        now: u64,
    ) -> Result<u64> {
        check_name("store name", store)?;
        check_name("key", key)?;
        if value.len() > MAX_VALUE_BYTES {
            return Err(StoreError::TooBig { bytes: value.len() });
        }
        parse(store, key, value)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current: i64 = transaction.query_row(
            "SELECT COALESCE((SELECT version FROM records WHERE store = ?1 AND key = ?2), 0)",
            params![store, key],
            |row| row.get(0),
        )?;
        if let Expect::Version(version) = expected
            && version != current as u64
        {
            return Err(StoreError::Conflict {
                current: current as u64,
            });
        }
        // Versions keep counting up past a removal.
        let last: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM history WHERE store = ?1 AND key = ?2",
            params![store, key],
            |row| row.get(0),
        )?;
        let version = current.max(last) + 1;
        transaction.execute(
            "INSERT INTO records (store, key, value, version, updated) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (store, key) DO UPDATE SET value = ?3, version = ?4, updated = ?5",
            params![store, key, value, version, now as i64],
        )?;
        keep(&transaction, store, key, value, version, now)?;
        transaction.commit()?;
        Ok(version as u64)
    }

    fn increment(&mut self, store: &str, key: &str, by: f64, now: u64) -> Result<(f64, u64)> {
        check_name("store name", store)?;
        check_name("key", key)?;
        if !by.is_finite() {
            return Err(StoreError::BadName(format!("can't add {by}")));
        }
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row: Option<(String, i64)> = transaction
            .query_row(
                "SELECT value, version FROM records WHERE store = ?1 AND key = ?2",
                params![store, key],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let (old, current) = match row {
            Some((text, version)) => match parse(store, key, &text)? {
                serde_json::Value::Number(n) => (n.as_f64().unwrap_or(0.0), version),
                other => {
                    let kind = match other {
                        serde_json::Value::Null => "nothing",
                        serde_json::Value::Bool(_) => "a boolean",
                        serde_json::Value::String(_) => "a string",
                        serde_json::Value::Array(_) | serde_json::Value::Object(_) => "a table",
                        serde_json::Value::Number(_) => unreachable!(),
                    };
                    return Err(StoreError::NotANumber {
                        key: key.to_owned(),
                        kind: kind.to_owned(),
                    });
                }
            },
            None => (0.0, 0),
        };
        let new = old + by;
        let text = serde_json::Number::from_f64(new)
            .map(|n| {
                if new.fract() == 0.0 && new.abs() < 9.0e15 {
                    (new as i64).to_string()
                } else {
                    n.to_string()
                }
            })
            .ok_or_else(|| StoreError::BadName(format!("{new} isn't a number JSON can hold")))?;
        let last: i64 = transaction.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM history WHERE store = ?1 AND key = ?2",
            params![store, key],
            |row| row.get(0),
        )?;
        let version = current.max(last) + 1;
        transaction.execute(
            "INSERT INTO records (store, key, value, version, updated) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (store, key) DO UPDATE SET value = ?3, version = ?4, updated = ?5",
            params![store, key, text, version, now as i64],
        )?;
        keep(&transaction, store, key, &text, version, now)?;
        transaction.commit()?;
        Ok((new, version as u64))
    }

    fn remove(&mut self, store: &str, key: &str, now: u64) -> Result<Option<Record>> {
        check_name("store name", store)?;
        check_name("key", key)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row: Option<(String, i64, i64)> = transaction
            .query_row(
                "SELECT value, version, updated FROM records WHERE store = ?1 AND key = ?2",
                params![store, key],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let Some(row) = row else {
            return Ok(None);
        };
        transaction.execute(
            "DELETE FROM records WHERE store = ?1 AND key = ?2",
            params![store, key],
        )?;
        keep(&transaction, store, key, "null", row.1 + 1, now)?;
        transaction.commit()?;
        // A damaged value is still removed; what it was can't be said.
        Ok(record(store, key, row).ok())
    }

    fn versions(&mut self, store: &str, key: &str, limit: usize) -> Result<Vec<Record>> {
        check_name("store name", store)?;
        check_name("key", key)?;
        let mut statement = self.connection.prepare(
            "SELECT value, version, updated FROM history WHERE store = ?1 AND key = ?2
             ORDER BY version DESC LIMIT ?3",
        )?;
        let rows = statement.query_map(params![store, key, limit as i64], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?;
        let mut records = Vec::new();
        for row in rows {
            records.push(record(store, key, row?)?);
        }
        Ok(records)
    }

    fn lock(
        &mut self,
        store: &str,
        key: &str,
        owner: &str,
        seconds: f64,
        now: u64,
    ) -> Result<Lease> {
        check_name("store name", store)?;
        check_name("key", key)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let held: Option<(String, i64)> = transaction
            .query_row(
                "SELECT owner, expires FROM leases WHERE store = ?1 AND key = ?2",
                params![store, key],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        if let Some((holder, expires)) = held
            && holder != owner
            && expires as u64 > now
        {
            return Ok(Lease::Taken {
                owner: holder,
                expires: expires as u64,
            });
        }
        let expires = now + (seconds.max(0.0) * 1000.0) as u64;
        transaction.execute(
            "INSERT INTO leases (store, key, owner, expires) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (store, key) DO UPDATE SET owner = ?3, expires = ?4",
            params![store, key, owner, expires as i64],
        )?;
        transaction.commit()?;
        Ok(Lease::Held { expires })
    }

    fn unlock(&mut self, store: &str, key: &str, owner: &str) -> Result<bool> {
        let removed = self.connection.execute(
            "DELETE FROM leases WHERE store = ?1 AND key = ?2 AND owner = ?3",
            params![store, key, owner],
        )?;
        Ok(removed > 0)
    }

    fn set_score(&mut self, ranking: &str, key: &str, score: f64) -> Result<()> {
        check_name("ranking name", ranking)?;
        check_name("key", key)?;
        if !score.is_finite() {
            return Err(StoreError::BadName(format!(
                "a score must be a finite number, not {score}"
            )));
        }
        self.connection.execute(
            "INSERT INTO rankings (ranking, key, score) VALUES (?1, ?2, ?3)
             ON CONFLICT (ranking, key) DO UPDATE SET score = ?3",
            params![ranking, key, score],
        )?;
        Ok(())
    }

    fn score(&mut self, ranking: &str, key: &str) -> Result<Option<f64>> {
        Ok(self
            .connection
            .query_row(
                "SELECT score FROM rankings WHERE ranking = ?1 AND key = ?2",
                params![ranking, key],
                |row| row.get(0),
            )
            .optional()?)
    }

    fn remove_score(&mut self, ranking: &str, key: &str) -> Result<bool> {
        Ok(self.connection.execute(
            "DELETE FROM rankings WHERE ranking = ?1 AND key = ?2",
            params![ranking, key],
        )? > 0)
    }

    fn top(
        &mut self,
        ranking: &str,
        count: usize,
        skip: usize,
        descending: bool,
    ) -> Result<Vec<(String, f64)>> {
        let order = if descending { "DESC" } else { "ASC" };
        let mut statement = self.connection.prepare(&format!(
            "SELECT key, score FROM rankings WHERE ranking = ?1
             ORDER BY score {order}, key ASC LIMIT ?2 OFFSET ?3"
        ))?;
        let rows = statement.query_map(params![ranking, count as i64, skip as i64], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

/// Adds a value to the key's history and drops all but the newest
/// [`KEEP_VERSIONS`].
fn keep(
    transaction: &rusqlite::Transaction<'_>,
    store: &str,
    key: &str,
    value: &str,
    version: i64,
    now: u64,
) -> Result<()> {
    transaction.execute(
        "INSERT OR REPLACE INTO history (store, key, version, value, updated) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![store, key, version, value, now as i64],
    )?;
    transaction.execute(
        "DELETE FROM history WHERE store = ?1 AND key = ?2 AND version <= ?3",
        params![store, key, version - KEEP_VERSIONS as i64],
    )?;
    Ok(())
}
