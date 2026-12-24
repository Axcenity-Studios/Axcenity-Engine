//! Slow terrain work (generating, eroding) on a thread of its own, so the
//! editor keeps drawing. The work reports how far it got and stops early
//! when asked.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::JoinHandle;

/// What the work sees: whether it should stop, and where to say how far it got.
#[derive(Clone, Debug, Default)]
pub struct JobControl {
    cancelled: Arc<AtomicBool>,
    /// From 0 to 1, as the bits of an `f32`.
    progress: Arc<AtomicU32>,
}

impl JobControl {
    /// A control nobody cancels, for running work right here (tests, small terrains).
    pub fn new() -> Self {
        Self::default()
    }

    /// True once the job was cancelled: the work should stop and return `None`.
    pub fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// Says how far the work is, from 0 to 1.
    pub fn set_progress(&self, done: f32) {
        self.progress
            .store(done.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn progress(&self) -> f32 {
        f32::from_bits(self.progress.load(Ordering::Relaxed))
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

/// How a [`Job`] is doing ([`Job::poll`]).
#[derive(Debug, PartialEq, Eq)]
pub enum JobPoll<T> {
    /// Still working.
    Running,
    Done(T),
    /// It stopped because it was asked to ([`Job::cancel`]).
    Cancelled,
    /// Its thread couldn't start or the work panicked: why, for the
    /// person (REM-P2-02; before, this looked like a cancel).
    Failed(String),
}

/// Work running on another thread, which gives a `T` when it finishes
/// (`None` if it was cancelled).
pub struct Job<T> {
    control: JobControl,
    handle: Option<JoinHandle<Option<T>>>,
}

impl<T: Send + 'static> Job<T> {
    /// Starts `work` on a new thread.
    pub fn spawn(work: impl FnOnce(&JobControl) -> Option<T> + Send + 'static) -> Self {
        let control = JobControl::new();
        let theirs = control.clone();
        let handle = std::thread::Builder::new()
            .name("terrain job".to_owned())
            .spawn(move || work(&theirs))
            .ok();
        Self { control, handle }
    }

    /// From 0 to 1.
    pub fn progress(&self) -> f32 {
        self.control.progress()
    }

    /// Asks the work to stop. It gives `None` when it does.
    pub fn cancel(&self) {
        self.control.cancel();
    }

    pub fn is_finished(&self) -> bool {
        self.handle.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// How the work is doing; once it isn't [`JobPoll::Running`], the
    /// result is taken (later polls say `Failed`).
    pub fn poll(&mut self) -> JobPoll<T> {
        if !self.is_finished() {
            return JobPoll::Running;
        }
        let Some(handle) = self.handle.take() else {
            return JobPoll::Failed("the terrain work couldn't start a thread".to_owned());
        };
        match handle.join() {
            Ok(Some(result)) => JobPoll::Done(result),
            Ok(None) => JobPoll::Cancelled,
            Err(panic) => {
                let why = panic_message(panic.as_ref());
                JobPoll::Failed(why)
            }
        }
    }
}

/// What a panic said, when it said it as text.
fn panic_message(panic: &(dyn std::any::Any + Send)) -> String {
    panic
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "it stopped with an error".to_owned())
}

/// Runs `rows` rows of work on every core, each row by `row`, and returns
/// them in order, or `None` if cancelled. Progress goes from `from` to `to`.
pub fn parallel_rows<R: Send>(
    rows: usize,
    control: &JobControl,
    (from, to): (f32, f32),
    row: impl Fn(usize) -> R + Sync,
) -> Option<Vec<R>> {
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .clamp(1, 16)
        .min(rows.max(1));
    if threads <= 1 {
        // One core, or a web page, which has no threads: here, in order.
        let mut out = Vec::with_capacity(rows);
        for index in 0..rows {
            if control.cancelled() {
                return None;
            }
            out.push(row(index));
            control.set_progress(from + (to - from) * (index + 1) as f32 / rows as f32);
        }
        return Some(out);
    }
    let done = AtomicU32::new(0);
    let mut parts: Vec<Option<Vec<(usize, R)>>> = Vec::new();
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|thread| {
                let (row, done) = (&row, &done);
                scope.spawn(move || {
                    let mut out = Vec::new();
                    // Every `threads`th row, so each thread gets a fair share
                    // of slow and fast rows.
                    for index in (thread..rows).step_by(threads) {
                        if control.cancelled() {
                            return None;
                        }
                        out.push((index, row(index)));
                        let finished = done.fetch_add(1, Ordering::Relaxed) + 1;
                        if thread == 0 {
                            control
                                .set_progress(from + (to - from) * finished as f32 / rows as f32);
                        }
                    }
                    Some(out)
                })
            })
            .collect();
        // A row that panicked panics here too, so the job says it failed
        // instead of looking cancelled.
        parts = handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect();
    });
    let mut all: Vec<(usize, R)> = Vec::with_capacity(rows);
    for part in parts {
        all.extend(part?);
    }
    if all.len() != rows {
        return None;
    }
    all.sort_by_key(|(index, _)| *index);
    Some(all.into_iter().map(|(_, value)| value).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_gives_its_result_and_a_cancelled_one_gives_none() {
        let mut job = Job::spawn(|control| {
            control.set_progress(1.0);
            Some(42)
        });
        assert_eq!(finish(&mut job), JobPoll::Done(42));

        let mut cancelled = Job::spawn(|control: &JobControl| {
            while !control.cancelled() {
                std::thread::yield_now();
            }
            None::<u32>
        });
        cancelled.cancel();
        assert_eq!(finish(&mut cancelled), JobPoll::Cancelled);
    }

    fn finish<T: Send + 'static>(job: &mut Job<T>) -> JobPoll<T> {
        loop {
            match job.poll() {
                JobPoll::Running => std::thread::yield_now(),
                done => return done,
            }
        }
    }

    #[test]
    fn a_job_that_panics_says_it_failed_and_why() {
        let mut job = Job::spawn(|_: &JobControl| -> Option<u32> { panic!("the brush broke") });
        assert_eq!(
            finish(&mut job),
            JobPoll::Failed("the brush broke".to_owned())
        );
        // A row of parallel work that panics fails the job too, rather
        // than looking cancelled.
        let mut rows = Job::spawn(|control: &JobControl| {
            parallel_rows(8, control, (0.0, 1.0), |row| {
                assert!(row != 5, "row {row} broke");
                row
            })
        });
        assert_eq!(finish(&mut rows), JobPoll::Failed("row 5 broke".to_owned()));
    }

    #[test]
    fn rows_come_back_in_order() {
        let control = JobControl::new();
        let rows = parallel_rows(100, &control, (0.0, 1.0), |row| row * 2).unwrap();
        assert_eq!(rows, (0..100).map(|row| row * 2).collect::<Vec<_>>());
        control.cancel();
        assert!(parallel_rows(100, &control, (0.0, 1.0), |row| row).is_none());
    }
}
