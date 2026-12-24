---
date: 2026-12-24
by: Claude
---
- **Editor tests fit the default test-thread stack again** (`Cargo.toml`, editor `app.rs`): the whole editor test binary had aborted with a stack overflow unless `RUST_MIN_STACK` was raised, so later tests never reported. Two causes, both debug-build frames. `ClassName::own_properties` (core) is one match over every class's defaults, and unoptimized each value took its own stack slot: a 219 KB frame, called from `World::new`. Core now builds at `opt-level = 1` in dev, which brings it to about 5 KB. `EditorApp` was 326 KB, and debug-build tests copy it through several frames (`EditorApp::new` alone was 652 KB), so its seven biggest fields are boxed, as `animation` already was: the movie window, viewport, Model Studio, UI Designer, Assets panel, Graphics Benchmark and Material tab, 258 KB between them. The full editor test binary now runs through on the default 2 MB stack.
