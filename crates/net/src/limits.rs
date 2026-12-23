//! How much a player's device may send the host (multiplayer readiness
//! MP3, decision D4 of `docs/research/multiplayer-readiness.md`), as
//! Collaborate's `limits.rs` does for editors.
//!
//! A budget is a *token bucket*: it holds up to `burst` tokens, refills at
//! `per_second`, and each message (or byte) takes some. A full bucket lets
//! a burst through, such as a script firing a RemoteEvent for each of 100
//! parts in one frame; only a device that keeps going faster than a game
//! client does runs it dry. Then the message is dropped and the player is
//! flagged (`SessionEvent::Flagged`): the host counts flags, fires
//! `Players.PlayerFlagged` and kicks a player flagged too often.
//!
//! The kinds, their reasons and the budgets are Axcenity Shield's
//! (`axcenity_shield::Traffic`, `NetworkPolicy`): the Standard profile's
//! numbers are MP3's, and a game's `shield.json` may change them.

use std::time::Duration;

pub use axcenity_shield::{Budget, NetworkPolicy, Traffic as Kind};

/// Each kind's budget under the Standard profile (what a host uses
/// unless its `shield.json` says otherwise).
pub fn budget(kind: Kind) -> Budget {
    NetworkPolicy::STANDARD.budget(kind)
}

#[derive(Clone, Copy, Debug)]
struct Bucket {
    tokens: f64,
    /// When it was last refilled, by the host's clock.
    at: Duration,
    /// How much was offered (taken or not) in the second that began at
    /// `since`, and in the second before it: what [`Limits::rate`] says
    /// a flagged player sent (Shield's evidence).
    since: Duration,
    this_second: f64,
    last_second: f64,
}

/// One player's buckets.
#[derive(Clone, Debug)]
pub struct Limits {
    buckets: [Bucket; Kind::ALL.len()],
}

impl Limits {
    /// Full buckets under `policy`, at `now`.
    pub fn new(now: Duration, policy: &NetworkPolicy) -> Limits {
        Limits {
            buckets: Kind::ALL.map(|kind| Bucket {
                tokens: policy.budget(kind).burst,
                at: now,
                since: now,
                this_second: 0.0,
                last_second: 0.0,
            }),
        }
    }

    /// Takes `amount` of `kind` at `now` under `policy`: false, and
    /// nothing taken, when the bucket doesn't hold that much.
    pub fn take(&mut self, kind: Kind, amount: f64, now: Duration, policy: &NetworkPolicy) -> bool {
        let budget = policy.budget(kind);
        let bucket = &mut self.buckets[kind as usize];
        let seconds = now.saturating_sub(bucket.at).as_secs_f64();
        bucket.tokens = (bucket.tokens + seconds * budget.per_second).min(budget.burst);
        bucket.at = now;
        bucket.roll(now);
        bucket.this_second += amount;
        if bucket.tokens < amount {
            return false;
        }
        bucket.tokens -= amount;
        true
    }

    /// How much of `kind` a second the device has been sending, taken or
    /// not, over about the last second at `now` (a sliding count: the
    /// second before counts for as much of it as hasn't gone by yet).
    pub fn rate(&self, kind: Kind, now: Duration) -> f64 {
        let mut bucket = self.buckets[kind as usize];
        bucket.roll(now);
        let gone = now.saturating_sub(bucket.since).as_secs_f64().min(1.0);
        bucket.this_second + bucket.last_second * (1.0 - gone)
    }
}

impl Bucket {
    /// Starts the next counting second once this one's over.
    fn roll(&mut self, now: Duration) {
        let seconds = now.saturating_sub(self.since).as_secs_f64();
        if seconds >= 2.0 {
            self.last_second = 0.0;
        } else if seconds >= 1.0 {
            self.last_second = self.this_second;
        } else {
            return;
        }
        self.this_second = 0.0;
        self.since = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_bucket_lets_a_burst_through_then_refills_at_its_rate() {
        let policy = NetworkPolicy::STANDARD;
        let mut limits = Limits::new(Duration::ZERO, &policy);
        let chat = budget(Kind::Chat);
        let mut sent = 0;
        while limits.take(Kind::Chat, 1.0, Duration::ZERO, &policy) {
            sent += 1;
        }
        assert_eq!(sent, chat.burst as usize);
        // Half a second later, one more message's worth.
        let half = Duration::from_millis(500);
        assert!(limits.take(Kind::Chat, 1.0, half, &policy));
        assert!(!limits.take(Kind::Chat, 1.0, half, &policy));
        // Other kinds have buckets of their own.
        assert!(limits.take(Kind::Console, 1.0, half, &policy));
    }

    #[test]
    fn a_games_policy_sets_the_budgets() {
        let mut policy = NetworkPolicy::STANDARD;
        policy.chat = Budget::new(10.0, 40.0);
        let mut limits = Limits::new(Duration::ZERO, &policy);
        let mut sent = 0;
        while limits.take(Kind::Chat, 1.0, Duration::ZERO, &policy) {
            sent += 1;
        }
        assert_eq!(sent, 40);
        // And refills at its rate: 10 a second.
        let second = Duration::from_secs(1);
        for _ in 0..10 {
            assert!(limits.take(Kind::Chat, 1.0, second, &policy));
        }
        assert!(!limits.take(Kind::Chat, 1.0, second, &policy));
    }

    #[test]
    fn every_kind_has_a_reason_and_room_for_what_a_game_client_sends() {
        for kind in Kind::ALL {
            assert!(!kind.reason().is_empty());
            let budget = budget(kind);
            assert!(budget.burst >= budget.per_second, "{kind:?}");
        }
        // 60 frames a second of motion for a character and its parts.
        assert!(budget(Kind::Datagram).per_second >= 120.0);
        assert!(budget(Kind::Bytes).per_second >= 64.0 * 1024.0);
    }

    #[test]
    fn the_rate_is_what_was_offered_over_the_last_second() {
        let policy = NetworkPolicy::STANDARD;
        let mut limits = Limits::new(Duration::ZERO, &policy);
        // 300 motion packets a second for 4 s: the bucket runs dry, and
        // the rate counts the dropped ones too.
        let mut dropped = 0;
        for frame in 0..1200u64 {
            let now = Duration::from_micros(frame * 1_000_000 / 300);
            if !limits.take(Kind::Datagram, 1.0, now, &policy) {
                dropped += 1;
            }
        }
        assert!(dropped > 0);
        let rate = limits.rate(Kind::Datagram, Duration::from_secs(4));
        assert!((rate - 300.0).abs() < 3.0, "{rate}");
        // Quiet for two seconds: nothing.
        assert_eq!(limits.rate(Kind::Datagram, Duration::from_secs(6)), 0.0);
    }
}
