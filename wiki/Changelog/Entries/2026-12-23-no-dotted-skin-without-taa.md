---
date: 2026-12-23
history: Rendering: without TAA the shadow noise is even, so the headset's dotted skin and hand shadow are gone
pages: Engine-Systems/Rendering
by: Claude
---
- **No dotted skin or pixelated shadows without TAA** (`render` `lighting.wgsl` `shading_noise`, `SHADING_NOISE_EVEN`; Paul's Quest run: the hand's shadow looked pixelated and MakeHuman skin dotted): with MSAA, FXAA or no anti-aliasing (a VR headset draws with MSAA 4×), the shadow filters, contact shadows and lamp shadows give every pixel the same turn instead of a fixed per-pixel one that only TAA averages. TAA's picture is unchanged. Test `without_taa_soft_shadow_edges_are_smooth_not_dotted`; `player` `character_capture` gains `AXCENITY_CAPTURE_PASSES` and `AXCENITY_CAPTURE_DEBUG_VIEW`. `docs/rendering/shadows.md`.
