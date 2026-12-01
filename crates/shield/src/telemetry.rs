//! Writing events somewhere slow (a file, a log collector, later the Hub)
//! without ever holding a check: the Shield hands each event to a
//! bounded channel, and a thread of the sink's own writes it. A full
//! channel drops the event and counts it; the Shield's in-memory
//! [`Evidence`](crate::evidence::Evidence) still has it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::thread::JoinHandle;

use crate::event::SecurityEvent;

/// Where events go. Runs on the sink's own thread.
pub trait EventSink: Send + 'static {
    fn write(&mut self, event: &SecurityEvent);
    /// Called once when the Shield goes away, after the last event.
    fn flush(&mut self) {}
}

/// A sink on a thread of its own.
pub struct ThreadSink {
    sender: Option<SyncSender<SecurityEvent>>,
    thread: Option<JoinHandle<()>>,
    dropped: Arc<AtomicU64>,
}

impl ThreadSink {
    /// Starts `sink`'s thread, holding at most `capacity` events waiting.
    pub fn spawn(mut sink: impl EventSink, capacity: usize) -> ThreadSink {
        let (sender, receiver) = sync_channel::<SecurityEvent>(capacity.max(1));
        let thread = std::thread::Builder::new()
            .name("shield-telemetry".to_owned())
            .spawn(move || {
                for event in receiver {
                    sink.write(&event);
                }
                sink.flush();
            })
            .expect("the system can start a thread");
        ThreadSink {
            sender: Some(sender),
            thread: Some(thread),
            dropped: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Hands `event` over without waiting: false when the channel was full
    /// (and the drop counted).
    pub fn send(&self, event: &SecurityEvent) -> bool {
        let Some(sender) = &self.sender else {
            return false;
        };
        match sender.try_send(event.clone()) {
            Ok(()) => true,
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
                false
            }
        }
    }

    /// Events dropped because the sink fell behind.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }
}

impl Drop for ThreadSink {
    /// Lets the thread write what's waiting, then waits for it.
    fn drop(&mut self) {
        self.sender = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
