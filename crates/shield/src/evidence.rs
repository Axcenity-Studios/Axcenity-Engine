//! The events a Shield keeps in memory: the newest up to the policy's
//! `keep_events`, for the host, scripts and the editor to look through.
//! Writing them out is [`telemetry`](crate::telemetry)'s job.

use std::collections::VecDeque;

use crate::event::SecurityEvent;

#[derive(Debug, Default)]
pub struct Evidence {
    /// Oldest first.
    events: VecDeque<SecurityEvent>,
    /// Events pushed out by newer ones.
    evicted: u64,
}

impl Evidence {
    /// Keeps `event`, dropping the oldest past `keep`.
    pub(crate) fn push(&mut self, event: SecurityEvent, keep: usize) {
        self.events.push_back(event);
        self.trim(keep);
    }

    pub(crate) fn trim(&mut self, keep: usize) {
        while self.events.len() > keep.max(1) {
            self.events.pop_front();
            self.evicted += 1;
        }
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// How many older events were dropped to keep within the limit.
    pub fn evicted(&self) -> u64 {
        self.evicted
    }

    /// Newest first.
    pub fn recent(&self) -> impl Iterator<Item = &SecurityEvent> {
        self.events.iter().rev()
    }

    /// The events about one `UserId`, newest first.
    pub fn for_user(&self, user_id: u64) -> impl Iterator<Item = &SecurityEvent> {
        self.recent()
            .filter(move |event| event.player.user_id == user_id)
    }
}
