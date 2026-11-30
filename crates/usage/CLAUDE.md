# `usage`

- What the editor's process and the whole computer use (CPU, memory, GPU, video memory, disk) for the Profiler's Usage tab (`crates/editor/src/profiler/usage.rs`; described in `docs/architecture/play-mode.md`, Profiler). `Sampler` (`lib.rs`) reads once; `Monitor` (`monitor.rs`) reads every `INTERVAL` on its own thread, only while `watch`ed, and keeps `HISTORY` readings.
- Sources: `sysinfo` (CPU, memory, disks; GPU on Windows and macOS), the kernel's DRM `fdinfo` for the process's GPU on Linux (`drm.rs`, plain file reads), Metal's `currentAllocatedSize` on macOS (`metal.rs`). No `unsafe` here: a figure the system won't give without it (the card's VRAM in use on Windows) stays `None`.
- Never guess: unknown is `None`. Rates need two readings; `Sampler::restart` after a pause. Check the other platforms with a standalone copy (`cargo clippy --target x86_64-pc-windows-msvc` / `aarch64-apple-darwin`; the workspace-hack's C crates don't cross-build).
