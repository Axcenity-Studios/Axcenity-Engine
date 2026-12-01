# `shield`

- Axcenity Shield (ADR-0057, `docs/research/shield.md`): the multiplayer security layer's policy (`policy.rs`, `shield.json`, profiles), security events and evidence (`event.rs`, `evidence.rs`), player and session context (`context.rs`), rule registration and checks (`rules.rs`), enforcement decisions (`enforcement.rs`) and the telemetry writer thread (`telemetry.rs`). `Shield` (`lib.rs`) ties them together. Behaviour: `docs/architecture/shield.md`.
- No engine crates and no I/O in checks: `net` passes facts and the clock in, and gets decisions back. Only `Policy::load` reads a file, and only `telemetry` starts a thread. No global state: each host owns its `Shield`.
- The Standard profile is exactly the engine's behaviour before Shield (`standard_profile_is_todays_behaviour` pins each number). A new policy field needs a default that keeps that, a validation, and a line in `docs/architecture/shield.md`.
