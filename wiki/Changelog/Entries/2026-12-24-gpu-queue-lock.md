---
date: 2026-12-24
history: One lock round the renderers' GPU queue calls, after wgpu-core 30's compact_blas and submit deadlocked across threads
pages: Roadmap/Known-Limitations
by: Claude
---
- **Queue lock** (`render` `gpu_lock.rs`): every submit, buffer map, `on_submitted_work_done` and BLAS compaction the renderers make holds one process-wide lock for the call. wgpu-core 30 takes its pending-writes and command-index locks in opposite orders in `Queue::compact_blas` and `Queue::submit`, so the Scene View compacting ray tracing BLASes while the Assets panel's picture thread submitted froze the editor on Overgrown Street's loading screen (found on the Fedora PC, reproduced on lavapipe: `renderer/tests/queue_lock.rs`, whose ignored test shows the deadlock without the lock). Details: `docs/rendering/ray-tracing.md`.
