//! Reading the computer about once a second on a thread of its own, only
//! while someone is looking.

use std::collections::VecDeque;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::{Card, HISTORY, INTERVAL, Reading, Sampler};

/// How long after the last [`Monitor::watch`] it keeps reading: a few
/// frames' gap (a hidden tab, a slow frame) doesn't stop it.
const WATCH_GRACE: Duration = Duration::from_secs(3);

/// Keeps the last [`HISTORY`] readings, taken every [`INTERVAL`] on its
/// own thread while [`watch`](Self::watch)ed. Made idle: its thread starts
/// at the first `watch`, and ends when the monitor is dropped.
#[derive(Default)]
pub struct Monitor {
    shared: Arc<Shared>,
    /// To the thread: the card, as the renderer learns it. Dropping it
    /// ends the thread.
    sender: Option<mpsc::Sender<Card>>,
    card: Card,
    /// Readings handed in by a test: no thread, ever.
    fixed: bool,
}

#[derive(Default)]
struct Shared {
    readings: Mutex<VecDeque<Reading>>,
    watched_until: Mutex<Option<Instant>>,
}

impl Monitor {
    /// A monitor that only ever shows `readings` (for tests and
    /// snapshots): it never reads the computer.
    pub fn with_readings(readings: impl IntoIterator<Item = Reading>) -> Self {
        let monitor = Self {
            fixed: true,
            ..Self::default()
        };
        lock(&monitor.shared.readings).extend(readings);
        monitor
    }

    /// Someone is looking: read for the next few seconds, starting the
    /// thread if it hasn't started.
    pub fn watch(&mut self) {
        if self.fixed {
            return;
        }
        *lock(&self.shared.watched_until) = Some(Instant::now() + WATCH_GRACE);
        if self.sender.is_none() {
            self.sender = Some(start(Arc::clone(&self.shared), self.card.clone()));
        }
    }

    /// The card the editor draws with.
    pub fn set_card(&mut self, card: Card) {
        if let Some(sender) = &self.sender {
            // A thread that ended (a panic in a system call) just stops
            // reading.
            let _ = sender.send(card.clone());
        }
        self.card = card;
    }

    pub fn card(&self) -> &Card {
        &self.card
    }

    /// The readings kept, oldest first.
    pub fn readings(&self) -> Vec<Reading> {
        lock(&self.shared.readings).iter().copied().collect()
    }

    /// Whether it is reading now.
    pub fn is_reading(&self) -> bool {
        lock(&self.shared.watched_until).is_some_and(|until| until > Instant::now())
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // A reading half-pushed when a thread panicked is still a whole one.
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Starts the reading thread; it ends when the returned sender is dropped.
fn start(shared: Arc<Shared>, card: Card) -> mpsc::Sender<Card> {
    let (sender, receiver) = mpsc::channel::<Card>();
    let spawned = std::thread::Builder::new()
        .name("usage monitor".into())
        .spawn(move || {
            // Made here, on its own thread: finding the disks and GPUs takes
            // a moment the first time.
            let mut sampler = Sampler::new(card);
            let mut reading = false;
            loop {
                let watched = lock(&shared.watched_until).is_some_and(|u| u > Instant::now());
                if watched {
                    if !reading {
                        // Rates start again rather than average over the
                        // pause.
                        sampler.restart();
                        reading = true;
                    }
                    let sample = sampler.sample();
                    let mut readings = lock(&shared.readings);
                    if readings.len() == HISTORY {
                        readings.pop_front();
                    }
                    readings.push_back(sample);
                } else {
                    reading = false;
                }
                let next = Instant::now() + INTERVAL;
                loop {
                    let left = next.saturating_duration_since(Instant::now());
                    match receiver.recv_timeout(left) {
                        Ok(card) => sampler.set_card(card),
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            }
        });
    if let Err(error) = spawned {
        eprintln!("Usage monitor: couldn't start its thread: {error}");
    }
    sender
}
