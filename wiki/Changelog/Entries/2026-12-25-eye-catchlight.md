---
date: 2026-12-25
---
- **A small round catchlight in Character Studio's eyes** (`render` `Highlights`, lighting.wgsl `catchlight`, editor `stage.rs`, player `character_capture.rs`): a light can keep its highlight off mirror-like surfaces (roughness under 0.12 to 0.25) or show only a highlight there and light nothing. The Studio and Neutral stages' softbox keeps out of the eyes, where its square read as a white patch over the iris (Paul 2026-12-24), and a small round lamp as high as the softbox and nearer ahead gives the iris's upper half its catchlight; the face's light is the softbox's alone. `docs/rendering/lights.md`.
