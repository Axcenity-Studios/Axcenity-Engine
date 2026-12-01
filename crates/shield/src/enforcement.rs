//! What Shield decides to do about a player. Phase 1 keeps multiplayer
//! readiness MP3's one rule (a player flagged `kick_after_flags` times
//! within `flag_window_seconds` is kicked); Phase 6 adds the rest of the
//! enforcement policy.

use std::collections::BTreeMap;

use crate::policy::EnforcementPolicy;

/// Something the host should do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Disconnect the player on `connection`, telling them why.
    Kick {
        connection: u32,
        /// Flags within the window.
        count: usize,
        /// The last flag's reason, finishing "their device …".
        reason: String,
    },
}

/// When each player was flagged within the window.
#[derive(Debug, Default)]
pub(crate) struct Enforcement {
    flags: BTreeMap<u32, Vec<f64>>,
}

impl Enforcement {
    /// Counts a flag for `connection` at `now` (game seconds).
    pub(crate) fn flag(
        &mut self,
        policy: &EnforcementPolicy,
        connection: u32,
        now: f64,
        reason: &str,
    ) -> Option<Action> {
        let times = self.flags.entry(connection).or_default();
        times.retain(|&at| now - at < policy.flag_window_seconds);
        times.push(now);
        let count = times.len();
        if policy.kick_after_flags == 0 || count < policy.kick_after_flags as usize {
            return None;
        }
        self.flags.remove(&connection);
        Some(Action::Kick {
            connection,
            count,
            reason: reason.to_owned(),
        })
    }

    pub(crate) fn forget(&mut self, connection: u32) {
        self.flags.remove(&connection);
    }

    /// The player on `connection` left: when they were flagged.
    pub(crate) fn take(&mut self, connection: u32) -> Vec<f64> {
        self.flags.remove(&connection).unwrap_or_default()
    }

    /// The player flagged at `times` is back on `connection`: the flags
    /// still within the window at `now` count, as if they'd stayed.
    pub(crate) fn restore(
        &mut self,
        policy: &EnforcementPolicy,
        connection: u32,
        mut times: Vec<f64>,
        now: f64,
    ) -> usize {
        times.retain(|&at| now - at < policy.flag_window_seconds);
        let count = times.len();
        if count > 0 {
            self.flags.entry(connection).or_default().extend(times);
        }
        count
    }
}
