---
date: 2026-12-23
by: Claude
---
- **Three groups moved out of the animation runner's `animators.rs`** (`crates/anim/src/animators/`). It went from 2,705 lines to 2,270. Reading clips, state machines and retarget profiles is now `files.rs` (still exported from the crate root as before). Running a Ragdoll in an animated MeshPart is now `ragdoll_run.rs`. Motion matching's path prediction is now `matching.rs`. The code moved as it was: only module headers, `use super::*;` and `pub(super)` were added. No behaviour changed.
