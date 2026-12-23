---
date: 2026-12-23
by: Claude
---
- **Four steps of the ray tracer's `prepare` became methods of their own** (`crates/render/src/renderer/ray_tracing.rs`). `RayTracing::prepare` went from 715 lines to 609. `queue_blas_builds` finds or makes each wanted item's BLAS and queues the new ones within the frame's triangle budget. `compact_and_mark_built` compacts earlier builds and marks this frame's built. `point_tlas_at` points the TLAS's instances at this frame's BLASes. `forget_unused` frees what nothing has wanted for a while. Each body moved as it was. No behaviour changed.
