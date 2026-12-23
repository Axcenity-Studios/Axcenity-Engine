---
date: 2026-12-23
history: Rendering: depth of field near-field spread, AutoFocus, drawn before TAA; pass chart order
pages: Engine-Systems/Rendering
by: Claude
---
- **Depth of field: foreground blur over the sharp field, AutoFocus, drawn before TAA** (`render` `depth_of_field.wgsl` `near_spread` and near layer, new `auto_focus.wgsl` + `lens.rs` `auto_focus_share`, `scene.rs` `focus_first`; `DepthOfFieldEffect.AutoFocus`; Paul 2026-12-23 "improved depth of field"; `docs/rendering/post.md`, `docs/rendering/temporal.md` Order). **Decision:** auto focus is computed and kept on the GPU (one-thread compute, storage buffer) rather than read back, so it never stalls and settles by real time; depth of field moves before native TAA (TAA averages its noise), staying before TAAU, which runs at output size. Tests: `renderer/tests/lens.rs`.
