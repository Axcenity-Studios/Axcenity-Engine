//! Who a host turns away (Shield Phases 4 and 6), shared between the game
//! thread and the token port's threads: addresses cooling off after too
//! many refused joins, and the bans in force. The game thread writes it
//! (the host's `AddressGuard` decides cool-offs, Shield decides bans);
//! the token port reads it, so a cooled-off or banned address gets no
//! token, and the host reads it when a player joins. One lock, held for a
//! map lookup at a time, never across I/O.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use web_time::Instant;

use axcenity_shield::{Ban, BanList};

/// The most addresses kept cooling off at once (as `AddressGuard`).
const MOST_COOLING: usize = axcenity_shield::MOST_ADDRESSES;

#[derive(Default)]
struct Inner {
    /// Until when each address is turned away.
    cooling: HashMap<IpAddr, Instant>,
    /// The host's bans (those in force are checked at each join).
    bans: BanList,
}

/// Shared by a host and its token port.
#[derive(Clone, Default)]
pub struct TurnAway(Arc<Mutex<Inner>>);

impl TurnAway {
    /// `address` is turned away for `seconds` from now.
    pub fn cool_off(&self, address: IpAddr, seconds: f64) {
        let Ok(mut inner) = self.0.lock() else {
            return;
        };
        let now = Instant::now();
        if inner.cooling.len() >= MOST_COOLING {
            inner.cooling.retain(|_, until| *until > now);
        }
        if inner.cooling.len() < MOST_COOLING {
            let until = now + Duration::from_secs_f64(seconds.clamp(0.0, 86_400.0));
            inner.cooling.insert(address, until);
        }
    }

    /// How many seconds `address` is still cooling off for.
    pub fn cooling(&self, address: IpAddr) -> Option<f64> {
        let mut inner = self.0.lock().ok()?;
        let until = *inner.cooling.get(&address)?;
        let now = Instant::now();
        if now >= until {
            inner.cooling.remove(&address);
            return None;
        }
        Some((until - now).as_secs_f64())
    }

    /// The host's bans from now on.
    pub fn set_bans(&self, bans: &BanList) {
        let bans = bans.for_admission(unix_ms());
        if let Ok(mut inner) = self.0.lock() {
            inner.bans = bans;
        }
    }

    /// The ban in force on `address`'s range now, if any.
    pub fn address_ban(&self, address: IpAddr) -> Option<Ban> {
        let inner = self.0.lock().ok()?;
        inner.bans.for_address(address, unix_ms()).cloned()
    }

    /// The ban in force on `UserId` `user_id` now, if any.
    pub fn player_ban(&self, user_id: u64) -> Option<Ban> {
        let inner = self.0.lock().ok()?;
        inner.bans.for_player(user_id, unix_ms()).cloned()
    }
}

/// Milliseconds since 1970.
pub(crate) fn unix_ms() -> u64 {
    axcenity_platform::system_now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}
