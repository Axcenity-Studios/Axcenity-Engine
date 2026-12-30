---
date: 2026-12-30
history: A shown view builds lit pipelines in the background however it was made
pages: Engine-Systems/Rendering
by: Claude
---
- **A shown view builds other kinds' lit pipelines in the background however it was made** (`render/src/renderer/lit_pipelines.rs` `LitPipelines::build_wanted`). The background thread only started once the standard kind's plain `Opaque` pipeline was built, which only `prepare` builds: a scene of solid items draws with `Whole`. A Scene View made in its first frame (the editor opened on a folder at once, as the terrain tools' timing on the reference PC was) or whose samples changed before it drew never started it, so every kind was built in the frame that first drew it and the quiet slots never came: that run logged no pipeline built in the background, and its first Play still built three pipelines in the click. It now starts once any standard pipeline is built. Test `a_shown_view_builds_in_the_background_however_it_was_made`. `docs/rendering/performance.md`.
