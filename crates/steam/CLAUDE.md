# `steam`

- `axcenity-steam` (player-hosted multiplayer SH2–SH4, ADR-0054): Steam for games, loaded at run time from the developer's copy of Valve's `steam_api` library (`find.rs`), never linked and never shipped by Axcenity. `ffi.rs` holds every `unsafe` line: the flat C functions and the struct layouts (8-byte packing on Windows, 4 elsewhere; `sdk_tests.rs` binds every function against a real SDK when `AXCENITY_STEAM_SDK` names one). Never commit Valve's library or SDK. Docs: `docs/architecture/networking.md` (Steam).
- `Backend` is what the engine uses: `real.rs` over `ffi.rs`, `fake.rs` (several accounts in one process) for tests. Add a call to both, and to `sdk_tests`' symbol list.
- Main thread only: callbacks are dispatched by hand once a frame (`Steam::run_frame`); nothing runs on Steam's threads. A missing library or Steam not running is an `Err` with a reason, never a panic.
