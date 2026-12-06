//! A backend on a thread of its own: callers [`Worker::submit`] an
//! operation and [`Worker::poll`] for what's done, so a game's frame never
//! waits for the disk or another server's transaction.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use crate::{Backend, Expect, Lease, Record, Result, Sqlite, StoreError, now};

/// One thing to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Get {
        store: String,
        key: String,
    },
    Put {
        store: String,
        key: String,
        value: String,
        expected: Expect,
    },
    Increment {
        store: String,
        key: String,
        by: f64,
    },
    Remove {
        store: String,
        key: String,
    },
    Versions {
        store: String,
        key: String,
        limit: usize,
    },
    Lock {
        store: String,
        key: String,
        owner: String,
        seconds: f64,
    },
    Unlock {
        store: String,
        key: String,
        owner: String,
    },
    SetScore {
        ranking: String,
        key: String,
        score: f64,
    },
    Score {
        ranking: String,
        key: String,
    },
    RemoveScore {
        ranking: String,
        key: String,
    },
    Top {
        ranking: String,
        count: usize,
        skip: usize,
        descending: bool,
    },
}

/// What an [`Op`] gave.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    Record(Option<Record>),
    Version(u64),
    Number(f64, u64),
    Records(Vec<Record>),
    Lease(Lease),
    Done(bool),
    Score(Option<f64>),
    Scores(Vec<(String, f64)>),
}

fn run(backend: &mut dyn Backend, op: Op) -> Result<Reply> {
    Ok(match op {
        Op::Get { store, key } => Reply::Record(backend.get(&store, &key)?),
        Op::Put {
            store,
            key,
            value,
            expected,
        } => Reply::Version(backend.put(&store, &key, &value, expected, now())?),
        Op::Increment { store, key, by } => {
            let (number, version) = backend.increment(&store, &key, by, now())?;
            Reply::Number(number, version)
        }
        Op::Remove { store, key } => Reply::Record(backend.remove(&store, &key, now())?),
        Op::Versions { store, key, limit } => {
            Reply::Records(backend.versions(&store, &key, limit)?)
        }
        Op::Lock {
            store,
            key,
            owner,
            seconds,
        } => Reply::Lease(backend.lock(&store, &key, &owner, seconds, now())?),
        Op::Unlock { store, key, owner } => Reply::Done(backend.unlock(&store, &key, &owner)?),
        Op::SetScore {
            ranking,
            key,
            score,
        } => {
            backend.set_score(&ranking, &key, score)?;
            Reply::Done(true)
        }
        Op::Score { ranking, key } => Reply::Score(backend.score(&ranking, &key)?),
        Op::RemoveScore { ranking, key } => Reply::Done(backend.remove_score(&ranking, &key)?),
        Op::Top {
            ranking,
            count,
            skip,
            descending,
        } => Reply::Scores(backend.top(&ranking, count, skip, descending)?),
    })
}

/// A backend running on its own thread. Dropping it lets the thread finish
/// what it was given, then end.
pub struct Worker {
    jobs: Option<Sender<(u64, Op)>>,
    done: Receiver<(u64, Result<Reply>)>,
    next: u64,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Worker {
    /// A worker on the SQLite file at `path`, opened on its thread; if it
    /// can't be opened, every operation fails saying why.
    pub fn open(path: PathBuf) -> Worker {
        Self::start(move || Sqlite::open(&path).map(|db| Box::new(db) as Box<dyn Backend>))
    }

    /// A worker on a database in memory.
    pub fn in_memory() -> Worker {
        Self::start(|| Sqlite::in_memory().map(|db| Box::new(db) as Box<dyn Backend>))
    }

    /// A worker on the backend `make` opens, on its thread.
    pub fn start(make: impl FnOnce() -> Result<Box<dyn Backend>> + Send + 'static) -> Worker {
        let (jobs, inbox) = channel::<(u64, Op)>();
        let (outbox, done) = channel();
        let thread = std::thread::Builder::new()
            .name("axcenity-store".to_owned())
            .spawn(move || {
                let mut backend = make();
                for (id, op) in inbox {
                    let result = match &mut backend {
                        Ok(backend) => run(backend.as_mut(), op),
                        Err(err) => Err(err.clone()),
                    };
                    if outbox.send((id, result)).is_err() {
                        break;
                    }
                }
            })
            .ok();
        Worker {
            jobs: Some(jobs),
            done,
            next: 1,
            thread,
        }
    }

    /// Hands `op` to the thread; its number, for [`Self::poll`].
    pub fn submit(&mut self, op: Op) -> u64 {
        let id = self.next;
        self.next += 1;
        let sent = self
            .jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send((id, op)).is_ok());
        if !sent {
            log::warn!("the store's thread has stopped");
        }
        id
    }

    /// What's done since the last call, without waiting.
    pub fn poll(&self) -> Vec<(u64, Result<Reply>)> {
        let mut done = Vec::new();
        loop {
            match self.done.try_recv() {
                Ok(item) => done.push(item),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        done
    }

    /// Waits for operation `id` (tests and tools; never in a frame).
    pub fn wait(&self, id: u64) -> Result<Reply> {
        for (done, result) in self.done.iter() {
            if done == id {
                return result;
            }
        }
        Err(StoreError::Backend(
            "the store's thread has stopped".to_owned(),
        ))
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // Finish what was given (writes are never dropped), then stop.
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
