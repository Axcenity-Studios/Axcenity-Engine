//! One lock that every renderer holds while it hands work to the GPU's
//! queue (a submit, a buffer map) or compacts a BLAS, so renderers on
//! different threads of one device never do those at once.
//!
//! wgpu-core 30 takes two of its locks in opposite orders there:
//! `Queue::compact_blas` holds the pending writes and then waits for the
//! command indices, while `Queue::submit` (and `map_async`, which flushes
//! pending writes) holds the command indices and then waits for the
//! pending writes. One thread compacting while another submits deadlocks
//! both, with every other thread that touches the queue after them: the
//! editor froze on its loading screen when the Scene View compacted ray
//! tracing BLASes while the Assets panel drew its tile pictures on a
//! thread of their own (`docs/rendering/ray-tracing.md`).
//!
//! The lock is held only for the call itself, never across a wait for the
//! GPU, so a thread waits at most for another's submit.

use std::sync::{Mutex, MutexGuard, PoisonError};

static QUEUE: Mutex<()> = Mutex::new(());

/// Holds the queue lock until the guard is dropped: for work handed to the
/// GPU outside this crate (a test's or a tool's own submit) on a thread
/// other than the one that draws the main view.
pub fn hold_queue() -> MutexGuard<'static, ()> {
    // `()` holds nothing a panic could leave half-changed.
    QUEUE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `queue.submit(commands)`, holding the queue lock.
pub(crate) fn submit<I>(queue: &wgpu::Queue, commands: I) -> wgpu::SubmissionIndex
where
    I: IntoIterator<Item = wgpu::CommandBuffer>,
{
    // Finished before the lock: recording needs no queue.
    let commands: Vec<wgpu::CommandBuffer> = commands.into_iter().collect();
    let _held = hold_queue();
    queue.submit(commands)
}

/// `slice.map_async(mode, callback)`, holding the queue lock (a map flushes
/// the queue's pending writes, which takes its locks as a submit does).
pub(crate) fn map_async(
    slice: wgpu::BufferSlice<'_>,
    mode: wgpu::MapMode,
    callback: impl FnOnce(Result<(), wgpu::BufferAsyncError>) + wgpu::WasmNotSend + 'static,
) {
    let _held = hold_queue();
    slice.map_async(mode, callback);
}

/// `queue.compact_blas(blas)`, holding the queue lock.
pub(crate) fn compact_blas(queue: &wgpu::Queue, blas: &wgpu::Blas) -> wgpu::Blas {
    let _held = hold_queue();
    queue.compact_blas(blas)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lock_is_taken_again_after_a_panic_while_held() {
        let _ = std::thread::spawn(|| {
            let _held = hold_queue();
            panic!("a renderer panicked mid-submit");
        })
        .join();
        drop(hold_queue());
    }
}
