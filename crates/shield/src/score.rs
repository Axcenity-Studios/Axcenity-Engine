//! Each player's risk score (Shield Phase 5): every flag adds its weight,
//! by how bad it is and how sure the check was, and the total halves every
//! [`SCORE_HALF_LIFE_SECONDS`]. A player who keeps being flagged climbs; a
//! lag spike's flag fades. Phase 5 only keeps and shows it: what flags do
//! (the kick after `kick_after_flags`) is unchanged, and Phase 6's
//! enforcement policies may act on it.

use std::collections::BTreeMap;

use crate::event::{Confidence, Severity};

/// How long a score takes to halve, in game seconds.
pub const SCORE_HALF_LIFE_SECONDS: f64 = 300.0;

/// What one finding adds: 1 for Low, 3 for Medium, 9 for High, 27 for
/// Critical (Info adds nothing), times a quarter (Low confidence) up to
/// all of it (Certain).
pub fn weight(severity: Severity, confidence: Confidence) -> f64 {
    let bad = match severity {
        Severity::Info => 0.0,
        Severity::Low => 1.0,
        Severity::Medium => 3.0,
        Severity::High => 9.0,
        Severity::Critical => 27.0,
    };
    let sure = match confidence {
        Confidence::Low => 0.25,
        Confidence::Medium => 0.5,
        Confidence::High => 0.75,
        Confidence::Certain => 1.0,
    };
    bad * sure
}

/// A score as of a moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Score {
    value: f64,
    at: f64,
}

impl Score {
    /// What it has come down to at `now`.
    pub(crate) fn at(&self, now: f64) -> f64 {
        let since = (now - self.at).max(0.0);
        self.value * 0.5f64.powf(since / SCORE_HALF_LIFE_SECONDS)
    }

    fn add(&mut self, weight: f64, now: f64) -> f64 {
        self.value = self.at(now) + weight;
        self.at = now.max(self.at);
        self.value
    }
}

/// Each connected player's score.
#[derive(Debug, Default)]
pub(crate) struct Scores {
    scores: BTreeMap<u32, Score>,
}

impl Scores {
    /// Adds `weight` to `connection`'s score at `now`: the new score.
    pub(crate) fn add(&mut self, connection: u32, weight: f64, now: f64) -> f64 {
        self.scores.entry(connection).or_default().add(weight, now)
    }

    pub(crate) fn at(&self, connection: u32, now: f64) -> f64 {
        self.scores
            .get(&connection)
            .map_or(0.0, |score| score.at(now))
    }

    /// Every player with a score, by connection.
    pub(crate) fn all(&self, now: f64) -> Vec<(u32, f64)> {
        self.scores
            .iter()
            .map(|(&connection, score)| (connection, score.at(now)))
            .collect()
    }

    pub(crate) fn take(&mut self, connection: u32) -> Option<Score> {
        self.scores.remove(&connection)
    }

    pub(crate) fn restore(&mut self, connection: u32, score: Score) {
        self.scores.insert(connection, score);
    }
}
