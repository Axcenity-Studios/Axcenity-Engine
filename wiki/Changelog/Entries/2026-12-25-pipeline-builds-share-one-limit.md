---
date: 2026-12-25
by: Claude
---
- **All of a program's renderers share one pipeline build limit, set by free memory** (`crates/render/src/renderer/gpu.rs` `with_build_slot`, `builds_at_once`; `docs/rendering/performance.md`): the limit of one build per GB past 4 GB counted all of the computer's memory and held for each renderer alone, so the editor's first open with nothing cached, whose Scene view and pictures each start a renderer, went past 10 GB in 25 s on the PC. Now it counts the memory that's free when each renderer starts, and every build in the program waits for one of its slots.
