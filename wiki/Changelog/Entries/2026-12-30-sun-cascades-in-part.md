---
date: 2026-12-30
---
- **Sun cascades drawn again only around what moves** (`render` `renderer/lamp_shadows.rs` `plan_sun`, `SunDraw::InPart`, `scene.rs`): sun views now sort their moving casters last, as lamps' do, and a cascade whose still casters and matrix are unchanged but has moving ones (a posed character, swaying plants) sets only the rectangle where they are and were back to the far depth (`gpu::create_shadow_clear_pipeline`) and draws the casters reaching it through a scissor; no second sun map. A part over 40% of the layer draws it whole. `RenderStats::sun_cascades_in_part`, `--bench`'s `sun cascades in part`. Plant touches now count as movement for lamps' views too. `docs/rendering/performance.md`.
