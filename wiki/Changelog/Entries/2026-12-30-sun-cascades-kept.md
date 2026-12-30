---
date: 2026-12-30
---
- **A still sun's cascades are kept** (`render` `renderer/lamp_shadows.rs` `sun_cascade_print`, `scene.rs`): a cascade due to be drawn whose matrix and casters match what its layer was drawn from (the lamps' `fingerprint`, kept in `ShadowMap::drawn_from`), with nothing in it posed or swaying in the wind, keeps its layer. A cascade with anything moving is drawn whole as before (no still/moving split: it would need a second sun map, 256 MB at Ultra). `RenderStats::sun_cascades_kept`, `--bench`'s `sun cascades kept`; `AXCENITY_NO_SUN_SHADOW_KEEP=1` for the old way; `ScenePipeline::keep_still_cascades` off in tests that count cascade draws. `docs/rendering/performance.md`.
