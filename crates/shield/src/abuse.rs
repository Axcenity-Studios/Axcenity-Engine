//! Network abuse (Shield Phase 4): join requests a host refused, kept as
//! protocol evidence, and addresses refused too often cooled off for a
//! while. The host classifies each refusal and passes the address and
//! clock in; nothing here touches a socket.

use std::collections::BTreeMap;
use std::net::IpAddr;

use serde::{Deserialize, Serialize};

use crate::event::Category;

/// A join request that wasn't one, or couldn't be read.
pub const JOIN_NOT_A_REQUEST: &str = "net.join.not-a-request";
/// A join request over the bounds (name, password, size).
pub const JOIN_TOO_BIG: &str = "net.join.too-big";
/// Another network protocol, other class defaults, game or version.
pub const JOIN_MISMATCH: &str = "net.join.mismatch";
/// A wrong or missing password.
pub const JOIN_PASSWORD: &str = "net.join.password";
/// The game was full.
pub const JOIN_FULL: &str = "net.join.full";
/// A connection that never said who it was.
pub const JOIN_SILENT: &str = "net.join.silent";
/// An address that keeps being refused, cooled off.
pub const ADDRESS_COOL_OFF: &str = "shield.address.cool-off";

/// Every rule a host records refused joins under (besides Phase 3's).
pub const PROTOCOL_RULES: [&str; 7] = [
    JOIN_NOT_A_REQUEST,
    JOIN_TOO_BIG,
    JOIN_MISMATCH,
    JOIN_PASSWORD,
    JOIN_FULL,
    JOIN_SILENT,
    ADDRESS_COOL_OFF,
];

/// The most addresses an [`AddressGuard`] keeps track of at once.
pub const MOST_ADDRESSES: usize = 16_384;
/// The most refusals a cool-off may wait for.
pub(crate) const MOST_REFUSALS: u32 = 10_000;
/// The longest window and cool-off, in seconds: a day.
pub(crate) const MOST_COOL_OFF_SECONDS: f64 = 86_400.0;

/// A join request the host refused, for the evidence.
#[derive(Clone, Debug, PartialEq)]
pub struct ProtocolRefusal {
    /// One of [`PROTOCOL_RULES`].
    pub rule: &'static str,
    pub category: Category,
    /// What the host logged.
    pub for_host: String,
}

/// When an address refused too often is turned away for a while
/// (`network.cool_off` in `shield.json`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CoolOffPolicy {
    /// Refusals within the window that start a cool-off; 0 never does.
    pub refusals: u32,
    pub window_seconds: f64,
    /// How long the address is turned away.
    pub seconds: f64,
}

impl CoolOffPolicy {
    /// Off: what hosts did before Shield.
    pub const OFF: CoolOffPolicy = CoolOffPolicy {
        refusals: 0,
        window_seconds: 60.0,
        seconds: 300.0,
    };

    /// Enhanced and Strict: ten refusals in a minute turn the address
    /// away for five minutes. No honest engine retries that fast.
    pub const GUARDED: CoolOffPolicy = CoolOffPolicy {
        refusals: 10,
        window_seconds: 60.0,
        seconds: 300.0,
    };

    /// Why this can't be used, with the field it's in.
    pub(crate) fn invalid(&self) -> Option<(&'static str, String)> {
        if self.refusals > MOST_REFUSALS {
            return Some((
                "refusals",
                format!("must be 0 to {MOST_REFUSALS}, not {}", self.refusals),
            ));
        }
        for (field, value) in [
            ("window_seconds", self.window_seconds),
            ("seconds", self.seconds),
        ] {
            if !(value.is_finite() && value > 0.0 && value <= MOST_COOL_OFF_SECONDS) {
                return Some((
                    field,
                    format!(
                        "must be more than 0 and at most a day ({MOST_COOL_OFF_SECONDS}), not {value}"
                    ),
                ));
            }
        }
        None
    }
}

impl Default for CoolOffPolicy {
    fn default() -> Self {
        CoolOffPolicy::OFF
    }
}

/// A cool-off that just started.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoolOff {
    pub address: IpAddr,
    /// Refusals within the window.
    pub refusals: usize,
    pub seconds: f64,
}

/// Each address's recent refusals, and the addresses cooling off.
#[derive(Debug)]
pub struct AddressGuard {
    refusals: BTreeMap<IpAddr, Vec<f64>>,
    /// Until when each address is turned away.
    cooling: BTreeMap<IpAddr, f64>,
    spare_this_computer: bool,
}

impl Default for AddressGuard {
    fn default() -> Self {
        AddressGuard {
            refusals: BTreeMap::new(),
            cooling: BTreeMap::new(),
            spare_this_computer: true,
        }
    }
}

impl AddressGuard {
    /// Whether this computer's own addresses (loopback) are never cooled
    /// off: true, so bots and a host's own tools always get in, unless a
    /// test turns it off.
    pub fn spare_this_computer(&mut self, spare: bool) {
        self.spare_this_computer = spare;
    }

    /// How many seconds `address` is still turned away for at `now`.
    pub fn cooling(&mut self, address: IpAddr, now: f64) -> Option<f64> {
        let until = *self.cooling.get(&address)?;
        if now >= until {
            self.cooling.remove(&address);
            return None;
        }
        Some(until - now)
    }

    /// Counts a refusal of `address` at `now`: the cool-off it starts, if
    /// it's the one too many.
    pub fn refused(
        &mut self,
        policy: &CoolOffPolicy,
        address: IpAddr,
        now: f64,
    ) -> Option<CoolOff> {
        if policy.refusals == 0
            || (self.spare_this_computer && address.is_loopback())
            || self.cooling(address, now).is_some()
        {
            return None;
        }
        if !self.refusals.contains_key(&address) && self.refusals.len() >= MOST_ADDRESSES {
            self.make_room(policy, now);
        }
        let times = self.refusals.entry(address).or_default();
        times.retain(|&at| now - at < policy.window_seconds);
        times.push(now);
        let count = times.len();
        if count < policy.refusals as usize {
            return None;
        }
        self.refusals.remove(&address);
        if self.cooling.len() >= MOST_ADDRESSES {
            self.cooling.retain(|_, &mut until| until > now);
        }
        if self.cooling.len() < MOST_ADDRESSES {
            self.cooling.insert(address, now + policy.seconds);
        }
        Some(CoolOff {
            address,
            refusals: count,
            seconds: policy.seconds,
        })
    }

    /// Addresses tracked now, refused or cooling.
    pub fn addresses(&self) -> usize {
        self.refusals.len() + self.cooling.len()
    }

    /// Forgets addresses whose refusals are all outside the window, and if
    /// that isn't enough, the half refused longest ago.
    fn make_room(&mut self, policy: &CoolOffPolicy, now: f64) {
        self.refusals.retain(|_, times| {
            times
                .last()
                .is_some_and(|&at| now - at < policy.window_seconds)
        });
        if self.refusals.len() < MOST_ADDRESSES {
            return;
        }
        let mut last: Vec<f64> = self
            .refusals
            .values()
            .filter_map(|times| times.last().copied())
            .collect();
        last.sort_by(f64::total_cmp);
        let median = last[last.len() / 2];
        self.refusals
            .retain(|_, times| times.last().is_some_and(|&at| at > median));
    }
}
