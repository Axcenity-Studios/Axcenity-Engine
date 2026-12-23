//! Work on a texture's pixels done away from the frame: what ray tracing
//! reads of each base color texture (a cut-out's shrunk alpha, a
//! surface's average color) the first time it meets it.
//!
//! Reading a texture's pixels can mean decoding its file first (a cooked
//! texture keeps only its BC7 blocks until asked, `Image::rgba`), which
//! held frames up by 100 ms each time an item with a new texture came
//! within reach. A renderer whose frames are shown hands that work to a
//! thread of its own (not rayon's pool, which the frame's own parallel
//! steps wait on) and traces the item without it until it's done.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use rustc_hash::FxHashSet;

use crate::TextureSource;

/// Whether a shown renderer reads new textures away from the frame:
/// `AXCENITY_RAY_TEXTURES_IN_FRAME=1` reads them in it, as before RV1, to
/// compare in one build.
pub(super) fn jobs_on() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    !*OFF.get_or_init(|| std::env::var_os("AXCENITY_RAY_TEXTURES_IN_FRAME").is_some())
}

/// What a job does with its texture and argument.
type Work<T, A> = Arc<dyn Fn(&dyn TextureSource, A) -> T + Send + Sync>;

/// Textures being worked on one at a time on a thread, started the first
/// time one is asked for and ended when this is dropped. Each job may
/// carry an argument `A` for the work.
pub(super) struct TextureJobs<T, A = ()> {
    name: &'static str,
    work: Work<T, A>,
    /// The thread's queue, once started.
    queue: Option<Sender<(Arc<dyn TextureSource>, A)>>,
    send: Sender<(u64, T)>,
    done: Receiver<(u64, T)>,
    /// The keys of the textures queued and not yet taken back.
    working: FxHashSet<u64>,
}

impl<T: Send + 'static> TextureJobs<T> {
    /// Jobs doing `work`, on a thread named `name`.
    pub(super) fn new(name: &'static str, work: fn(&dyn TextureSource) -> T) -> Self {
        TextureJobs::with_argument(name, move |texture, ()| work(texture))
    }

    /// Queues `texture`, unless it already is (see
    /// [`start_with`](Self::start_with)).
    pub(super) fn start(&mut self, texture: &Arc<dyn TextureSource>) {
        self.start_with(texture, ());
    }
}

impl<T: Send + 'static, A: Send + 'static> TextureJobs<T, A> {
    /// Jobs doing `work` with each job's argument, on a thread named
    /// `name`.
    pub(super) fn with_argument(
        name: &'static str,
        work: impl Fn(&dyn TextureSource, A) -> T + Send + Sync + 'static,
    ) -> Self {
        let work: Work<T, A> = Arc::new(work);
        let (send, done) = mpsc::channel();
        Self {
            name,
            work,
            queue: None,
            send,
            done,
            working: FxHashSet::default(),
        }
    }

    /// Queues `texture` with `argument`, unless it already is. If the
    /// thread can't be started (or has stopped), the work is done here
    /// instead.
    pub(super) fn start_with(&mut self, texture: &Arc<dyn TextureSource>, argument: A) {
        if !self.working.insert(texture.key()) {
            return;
        }
        if self.queue.is_none() {
            let (queue, jobs) = mpsc::channel::<(Arc<dyn TextureSource>, A)>();
            let (send, work) = (self.send.clone(), self.work.clone());
            let started = std::thread::Builder::new()
                .name(self.name.into())
                .spawn(move || {
                    for (texture, argument) in jobs {
                        let done = work(texture.as_ref(), argument);
                        if send.send((texture.key(), done)).is_err() {
                            break;
                        }
                    }
                });
            match started {
                Ok(_) => self.queue = Some(queue),
                Err(error) => {
                    log::warn!("{}: no thread ({error}), working in the frame", self.name)
                }
            }
        }
        let unsent = match &self.queue {
            Some(queue) => queue
                .send((Arc::clone(texture), argument))
                .err()
                .map(|failed| failed.0.1),
            None => Some(argument),
        };
        if let Some(argument) = unsent {
            self.queue = None;
            let _ = self
                .send
                .send((texture.key(), (self.work)(texture.as_ref(), argument)));
        }
    }

    /// The work done since last asked, by texture key.
    pub(super) fn done(&mut self) -> Vec<(u64, T)> {
        let done: Vec<(u64, T)> = self.done.try_iter().collect();
        for (key, _) in &done {
            self.working.remove(key);
        }
        done
    }

    /// Whether `key`'s texture is queued and not yet taken back.
    pub(super) fn waits_for(&self, key: u64) -> bool {
        self.working.contains(&key)
    }

    /// How many textures are queued and not yet taken back.
    pub(super) fn waiting(&self) -> usize {
        self.working.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Square(u64);

    impl TextureSource for Square {
        fn key(&self) -> u64 {
            self.0
        }
        fn size(&self) -> (u32, u32) {
            (1, 1)
        }
        fn rgba(&self) -> &[u8] {
            &[1, 2, 3, 4]
        }
    }

    #[test]
    fn a_texture_is_worked_on_once_away_from_the_caller() {
        let mut jobs = TextureJobs::new("test texture jobs", |texture| texture.rgba()[3]);
        let texture: Arc<dyn TextureSource> = Arc::new(Square(7));
        jobs.start(&texture);
        jobs.start(&texture);
        assert!(jobs.waits_for(7));
        let mut done = Vec::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while done.is_empty() && std::time::Instant::now() < deadline {
            done = jobs.done();
            std::thread::yield_now();
        }
        assert_eq!(done, vec![(7, 4)]);
        assert_eq!(jobs.waiting(), 0);
        assert!(jobs.done().is_empty(), "queued twice, worked on once");
    }
}
