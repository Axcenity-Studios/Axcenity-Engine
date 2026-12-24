---
date: 2026-12-24
history: Crate rules let terrain and avatar use platform, and avatar reach render-types' plain data
pages: Architecture/System-Dependencies
by: Claude
---
- **Crate rules** (`scripts/check-crates.py` `RULES`, [System Dependencies](../../Architecture/System-Dependencies.md) "Forbidden edges"): `terrain` and `avatar` may now reach `platform`, the std-only files and clocks every crate the player links uses since the web player groundwork, and `avatar` may reach `render-types`, plain data (`ClusterMesh`) that `assets` has built models with since VG1. Neither brings rendering, UI or Instances, so "algorithms only" and ADR-0033 still hold. With the crates table back in step this leaves `check-crates.py` with no errors.
