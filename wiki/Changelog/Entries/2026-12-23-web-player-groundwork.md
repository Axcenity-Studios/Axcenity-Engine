---
date: 2026-12-23
history: ADR-0068 (web player on WebGPU with a platform file layer); System inventory and Dependencies list the web player; Known limitations gains its limits
pages: Architecture/Architecture-Decisions/ADR-0068-Web-Player-On-WebGPU-With-A-Platform-File-Layer, Architecture/Architecture-Decisions/ADR-Index, Architecture/System-Inventory, Reference/Dependencies, Roadmap/Known-Limitations
by: Claude
---
- **Games run in a web page on WebGPU** (`platform` `fs.rs`, `player-web`, `scripts/web/build.sh`): stage W1 of the browser plan. The player builds for `wasm32-unknown-unknown` with wgpu's WebGPU backend, Luau's C++ through wasi-sdk; the crates it links read files through `axcenity_platform::fs` (std's on desktop, in memory in a page) and use `web_time::Instant`, `system_now` and `process_id`. `scripts/check-targets.sh wasm32-unknown-unknown` lints the std calls a page can't make (`clippy.toml`). Hello Part drew in Chrome on an RX 9070 XT. **Decision:** [ADR-0068](../../Architecture/Architecture-Decisions/ADR-0068-Web-Player-On-WebGPU-With-A-Platform-File-Layer.md), `docs/architecture/portability.md`.
