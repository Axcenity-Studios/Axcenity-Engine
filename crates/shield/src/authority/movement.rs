//! Movement exceptions: a game with a jetpack, a dash or a grappling hook
//! lets a player's character go faster, fly or pass through walls for a
//! few seconds, or expects one teleport, instead of turning the checks
//! off for everyone (the audit's gap 2, `docs/research/shield.md`).

use std::collections::BTreeMap;

/// The longest one exception lasts, in seconds: a day.
pub(crate) const MOST_ALLOWANCE_SECONDS: f64 = 86_400.0;
/// The longest an expected teleport waits to be used, in seconds.
pub(crate) const MOST_TELEPORT_WAIT: f64 = 60.0;
/// The fastest speed an exception may allow, in units a second.
const MOST_SPEED: f64 = 100_000.0;

/// What a player's character may do beyond its controller's limits.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MovementAllowance {
    /// Units a second it may go across, when faster than its controller's
    /// `WalkSpeed` or `RunSpeed`.
    pub speed: Option<f64>,
    /// It may stay in the air and rise as fast as `speed` (or a jump).
    pub fly: bool,
    /// Its path and its owned parts' may go through anchored parts and
    /// Terrain.
    pub through_walls: bool,
}

impl MovementAllowance {
    /// Nothing beyond the controller's limits.
    pub const NONE: MovementAllowance = MovementAllowance {
        speed: None,
        fly: false,
        through_walls: false,
    };

    pub fn is_none(&self) -> bool {
        *self == MovementAllowance::NONE
    }

    /// Both at once: the faster speed, and whatever either allows.
    fn and(self, other: MovementAllowance) -> MovementAllowance {
        MovementAllowance {
            speed: match (self.speed, other.speed) {
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            },
            fly: self.fly || other.fly,
            through_walls: self.through_walls || other.through_walls,
        }
    }

    /// Why it can't be granted, if it can't.
    pub(crate) fn problem(&self) -> Option<String> {
        let speed = self.speed?;
        (!(speed.is_finite() && speed > 0.0 && speed <= MOST_SPEED)).then(|| {
            format!(
                "a speed must be more than 0 and at most {MOST_SPEED} units a second, not {speed}"
            )
        })
    }
}

/// Each player's exceptions and expected teleports, by connection.
#[derive(Default)]
pub(crate) struct Allowances {
    granted: BTreeMap<u32, Vec<(MovementAllowance, f64)>>,
    /// When each expected teleport stops waiting.
    teleports: BTreeMap<u32, f64>,
}

impl Allowances {
    pub(crate) fn grant(&mut self, connection: u32, allowance: MovementAllowance, until: f64) {
        let grants = self.granted.entry(connection).or_default();
        grants.push((allowance, until));
    }

    /// What `connection`'s character may do at `now`: every exception
    /// that hasn't run out, together.
    pub(crate) fn at(&self, connection: u32, now: f64) -> MovementAllowance {
        self.granted
            .get(&connection)
            .into_iter()
            .flatten()
            .filter(|(_, until)| now <= *until)
            .fold(MovementAllowance::NONE, |all, (allowance, _)| {
                all.and(*allowance)
            })
    }

    /// Drops what ran out by `now`, so a long game doesn't keep them.
    pub(crate) fn expire(&mut self, now: f64) {
        for grants in self.granted.values_mut() {
            grants.retain(|(_, until)| now <= *until);
        }
        self.granted.retain(|_, grants| !grants.is_empty());
        self.teleports.retain(|_, until| now <= *until);
    }

    pub(crate) fn expect_teleport(&mut self, connection: u32, until: f64) {
        self.teleports.insert(connection, until);
    }

    pub(crate) fn teleport_expected(&self, connection: u32, now: f64) -> bool {
        self.teleports
            .get(&connection)
            .is_some_and(|&until| now <= until)
    }

    /// Uses `connection`'s expected teleport: true when there was one.
    pub(crate) fn take_teleport(&mut self, connection: u32, now: f64) -> bool {
        self.teleports
            .remove(&connection)
            .is_some_and(|until| now <= until)
    }

    pub(crate) fn forget(&mut self, connection: u32) {
        self.granted.remove(&connection);
        self.teleports.remove(&connection);
    }
}
