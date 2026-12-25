---
date: 2026-12-25
by: Claude
---
- **All of a program's renderers share one pipeline build limit, set by free memory** (`crates/render/src/renderer/gpu.rs` `with_build_slot`, `builds_at_once`; `docs/rendering/performance.md`): the limit of one build per GB past 4 GB counted all of the computer's memory and held for each renderer alone, so the editor's first open with nothing cached, whose Scene view and pictures each start a renderer, went past 10 GB in 25 s on the PC. Now it counts the memory that's free when each renderer starts, and every build in the program waits for one of its slots. Each build counts 1.5 GB of free memory (it was 1 GB): the editor's cold first open on the PC peaked at 12.0 to 12.5 GB with eight at once, 3.3 GB with two and 1.0 GB with one. The editor's loading screen and the Scene View's wait count those builds ("12 of 40", `axcenity_render::pipeline_builds`; `crates/editor/src/loading.rs`), since one or two at a time took over 90 s with only a sliding bar.
