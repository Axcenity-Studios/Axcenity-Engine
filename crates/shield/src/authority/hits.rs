//! Hit validation with lag compensation (Shield Phase 2b). A player's
//! device draws other characters where they were a moment ago (their
//! motion arrives half a round trip late and is shown `motion::DELAY`
//! behind), so a fair hit is judged against where the target was then:
//! the host records where each target is every frame, and a claimed hit
//! is checked against the target's position rewound by that much, held to
//! the policy's longest rewind so a device can't claim lag it doesn't have.

use std::collections::{BTreeMap, VecDeque};

use crate::event::{Category, Confidence, EvidenceValue, Finding, Observation, Severity};
use crate::policy::HitPolicy;

/// What `Players.PlayerFlagged` gets for a refused hit.
pub const HIT_REFUSED: &str = "claimed a hit where its target wasn't";
/// Seconds of history kept beyond the longest rewind.
const KEPT_BEYOND: f64 = 0.25;

/// A hit a player's device says it made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitClaim {
    /// The target's key in the history (the host's choice: `net` uses the
    /// character's root part).
    pub target: u64,
    /// How far from the target's recorded position a hit on it may be:
    /// half its size.
    pub target_radius: f64,
    /// Where the shooter is, as the host has it.
    pub shooter: [f64; 3],
    /// Where the device says it hit.
    pub hit: [f64; 3],
    /// How far behind the host the shooter's device showed the target, in
    /// seconds (the host's measure: half the round trip and the display
    /// delay).
    pub seconds_ago: f64,
    /// The weapon's reach, if it has one.
    pub max_range: Option<f64>,
}

/// Where each target was, for the last moments.
#[derive(Default)]
pub(crate) struct History {
    targets: BTreeMap<u64, VecDeque<(f64, [f64; 3])>>,
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

impl History {
    pub(crate) fn record(&mut self, target: u64, time: f64, at: [f64; 3], policy: &HitPolicy) {
        let samples = self.targets.entry(target).or_default();
        if samples.back().is_some_and(|&(last, _)| time < last) {
            // Time went back (a new session): start again.
            samples.clear();
        }
        samples.push_back((time, at));
        let oldest = time - policy.max_rewind_seconds - KEPT_BEYOND;
        while samples.front().is_some_and(|&(t, _)| t < oldest) {
            samples.pop_front();
        }
    }

    /// Where `target` was at `time`, between the frames either side of it.
    pub(crate) fn at(&self, target: u64, time: f64) -> Option<[f64; 3]> {
        let samples = self.targets.get(&target)?;
        let &(first, _) = samples.front()?;
        if time < first {
            return None;
        }
        let after = samples.iter().position(|&(t, _)| t >= time);
        let Some(after) = after else {
            return samples.back().map(|&(_, at)| at);
        };
        let (t1, p1) = samples[after];
        if after == 0 || t1 == time {
            return Some(p1);
        }
        let (t0, p0) = samples[after - 1];
        let k = (time - t0) / (t1 - t0);
        Some([
            p0[0] + (p1[0] - p0[0]) * k,
            p0[1] + (p1[1] - p0[1]) * k,
            p0[2] + (p1[2] - p0[2]) * k,
        ])
    }

    pub(crate) fn forget(&mut self, target: u64) {
        self.targets.remove(&target);
    }

    pub(crate) fn retain(&mut self, keep: &dyn Fn(u64) -> bool) {
        self.targets.retain(|&target, _| keep(target));
    }

    /// Why `claim`, made at `now`, is refused, if it is.
    pub(crate) fn check(&self, policy: &HitPolicy, now: f64, claim: &HitClaim) -> Option<Finding> {
        let finding = |rule: &str| {
            Finding::new(
                crate::catalogue::rule_id(rule),
                Category::Combat,
                // Lag and loss make an honest device miss now and then.
                Severity::Low,
                Confidence::Medium,
                HIT_REFUSED,
            )
            .with("target", EvidenceValue::Instance(claim.target))
            .with("hit", EvidenceValue::Vector(claim.hit))
        };
        if let Some(range) = claim.max_range {
            let reach = distance(claim.shooter, claim.hit);
            if reach.is_nan() || reach > range {
                return Some(finding("net.hit.range").observed(Observation::new(
                    "distance from the shooter",
                    reach,
                    range,
                    "units",
                )));
            }
        }
        let ago = if claim.seconds_ago.is_finite() {
            claim.seconds_ago.clamp(0.0, policy.max_rewind_seconds)
        } else {
            0.0
        };
        let allowed = claim.target_radius.max(0.0) + policy.tolerance;
        let refused =
            finding("net.hit.position").with("rewound_seconds", EvidenceValue::Number(ago));
        let Some(was) = self.at(claim.target, now - ago) else {
            // Nothing recorded for it: not a target the host knows.
            return Some(refused.with("no_history", EvidenceValue::Bool(true)));
        };
        let missed = distance(was, claim.hit);
        (missed.is_nan() || missed > allowed).then(|| {
            refused.observed(Observation::new(
                "distance from the target",
                missed,
                allowed,
                "units",
            ))
        })
    }
}
